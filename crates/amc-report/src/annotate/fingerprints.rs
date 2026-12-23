//! Fingerprints of the anonymous sheets, to know whether a teacher wrote in
//! them. AMC ignores this database.

use std::{collections::HashMap, path::Path};

use amc_project::Project;
use rusqlite::{Connection, OpenFlags, params};
use sha2::{Digest, Sha256};

use super::versions::is_damaged;
use crate::{Error, Result};

const FILE: &str = "amcv2-anonymous.sqlite";

/// By name of file.
pub type Fingerprints = HashMap<String, Vec<u8>>;

/// If the database is missing or damaged, the files have no known fingerprint.
pub fn read(project: &Project) -> Fingerprints {
    let read = || -> rusqlite::Result<_> {
        let path = project.data_directory().join(FILE);
        let db = Connection::open_with_flags(path, OpenFlags::SQLITE_OPEN_READ_ONLY)?;
        let mut statement = db.prepare("SELECT file,digest FROM anonymous")?;
        let rows = statement.query_map([], |row| Ok((row.get(0)?, row.get(1)?)))?;
        rows.collect()
    };
    read().unwrap_or_default()
}

/// Stores those of the files that were just written.
pub fn store(project: &Project, files: &[&Path]) -> Result<()> {
    // Without a fingerprint, the time of the file is used.
    let digests: Vec<_> = files
        .iter()
        .filter_map(|file| {
            let name = file.file_name()?.to_string_lossy().into_owned();
            Some((name, of_file(file)?))
        })
        .collect();
    if digests.is_empty() {
        return Ok(());
    }
    let path = project.data_directory().join(FILE);
    match write(&path, &digests) {
        Err(error) if is_damaged(&error) => {
            std::fs::remove_file(&path).map_err(|source| Error::Io {
                path: path.clone(),
                source,
            })?;
            Ok(write(&path, &digests)?)
        }
        result => Ok(result?),
    }
}

fn write(path: &Path, digests: &[(String, Vec<u8>)]) -> rusqlite::Result<()> {
    let mut db = Connection::open(path)?;
    let db = db.transaction()?;
    db.execute(
        "CREATE TABLE IF NOT EXISTS anonymous (file TEXT PRIMARY KEY, digest BLOB NOT NULL)",
        [],
    )?;
    for (name, digest) in digests {
        db.execute(
            "INSERT OR REPLACE INTO anonymous (file,digest) VALUES (?,?)",
            params![name, digest],
        )?;
    }
    db.commit()
}

pub fn of_file(file: &Path) -> Option<Vec<u8>> {
    let content = std::fs::read(file).ok()?;
    Some(Sha256::digest(content).to_vec())
}

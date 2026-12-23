//! Topics with which AMCv2 annotated each sheet. AMC ignores this database.

use std::{collections::HashMap, path::Path};

use amc_project::Project;
use rusqlite::{Connection, ErrorCode, OpenFlags, params};

use crate::{Error, Result, topics::Version};

const FILE: &str = "amcv2-annotated.sqlite";

pub struct Versions {
    current: Version,
    /// Time of the file of each sheet, and fingerprint of the topics.
    stored: Stored,
    /// Whether the database cannot be read. All the sheets are then out of
    /// date, and it is made again with the next ones.
    damaged: bool,
}

impl Versions {
    /// Reads the database without creating it.
    pub fn read(project: &Project, current: Version) -> Result<Self> {
        let path = project.data_directory().join(FILE);
        let mut stored = HashMap::new();
        let mut damaged = false;
        if path.is_file() {
            match read(&path) {
                Ok(found) => stored = found,
                Err(error) if is_damaged(&error) => damaged = true,
                Err(error) => return Err(error.into()),
            }
        }
        Ok(Self {
            current,
            stored,
            damaged,
        })
    }

    /// Whether the topics changed since the file of a sheet was written. If AMC
    /// wrote it, only the time of the files that are still there tells it.
    pub fn changed(&self, sheet: (i64, i64), time: i64) -> bool {
        if self.damaged {
            return true;
        }
        match self.stored.get(&sheet) {
            Some((stored, topics)) if *stored == time => *topics != self.current.fingerprint,
            _ => time <= self.current.time,
        }
    }

    /// Stores the current topics for the files written at this time. The other
    /// files are only needed if the database was damaged: they stay out of date.
    pub fn store(
        &self,
        project: &Project,
        sheets: &[(i64, i64)],
        time: i64,
        others: impl Iterator<Item = ((i64, i64), i64)>,
    ) -> Result<()> {
        if sheets.is_empty() {
            return Ok(());
        }
        let path = project.data_directory().join(FILE);
        if self.damaged {
            std::fs::remove_file(&path).map_err(|source| Error::Io {
                path: path.clone(),
                source,
            })?;
        }
        let mut db = Connection::open(path)?;
        let db = db.transaction()?;
        db.execute(
            "CREATE TABLE IF NOT EXISTS annotated (student INTEGER, copy INTEGER, \
             timestamp INTEGER NOT NULL, topics BLOB NOT NULL, PRIMARY KEY (student,copy))",
            [],
        )?;
        let unknown: &[u8] = &[];
        let others = others.filter(|_| self.damaged);
        let others = others.map(|(sheet, time)| (sheet, time, unknown));
        let sheets = sheets
            .iter()
            .map(|s| (*s, time, &*self.current.fingerprint));
        for (sheet, time, topics) in others.chain(sheets) {
            db.execute(
                "INSERT OR REPLACE INTO annotated (student,copy,timestamp,topics) \
                 VALUES (?,?,?,?)",
                params![sheet.0, sheet.1, time, topics],
            )?;
        }
        Ok(db.commit()?)
    }
}

type Stored = HashMap<(i64, i64), (i64, Vec<u8>)>;

fn read(path: &Path) -> rusqlite::Result<Stored> {
    let db = Connection::open_with_flags(path, OpenFlags::SQLITE_OPEN_READ_ONLY)?;
    let mut statement = db.prepare("SELECT student,copy,timestamp,topics FROM annotated")?;
    let rows = statement.query_map([], |row| {
        let sheet = (row.get(0)?, row.get(1)?);
        Ok((sheet, (row.get(2)?, row.get(3)?)))
    })?;
    rows.collect()
}

/// Whether the content is wrong, unlike when another program uses the file. The
/// table is missing in an empty file, which has no error code of its own.
pub(super) fn is_damaged(error: &rusqlite::Error) -> bool {
    match error.sqlite_error_code() {
        Some(code) => matches!(
            code,
            ErrorCode::NotADatabase | ErrorCode::DatabaseCorrupt | ErrorCode::Unknown
        ),
        None => true,
    }
}

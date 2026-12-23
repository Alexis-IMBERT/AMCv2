//! Fingerprints of the files that AMCv2 printed. AMC ignores this database.

use std::path::Path;

use amc_project::Project;
use rusqlite::{Connection, OpenFlags, OptionalExtension, params};
use sha2::{Digest, Sha256};

use crate::Result;

const FILE: &str = "amcv2-printed.sqlite";

pub struct Registry(Connection);

impl Registry {
    pub fn create(project: &Project) -> Result<Self> {
        let db = Connection::open(project.data_directory().join(FILE))?;
        db.execute(
            "CREATE TABLE IF NOT EXISTS printed \
             (file TEXT PRIMARY KEY, fingerprint BLOB NOT NULL, timestamp INTEGER NOT NULL)",
            [],
        )?;
        Ok(Self(db))
    }

    /// Reads it without creating it.
    pub fn read(project: &Project) -> Result<Option<Self>> {
        let path = project.data_directory().join(FILE);
        if !path.is_file() {
            return Ok(None);
        }
        let db = Connection::open_with_flags(path, OpenFlags::SQLITE_OPEN_READ_ONLY)?;
        Ok(Some(Self(db)))
    }

    /// Stores the content of a file, with the time that the project has for it.
    pub fn store(&self, file: &Path, bytes: &[u8], time: i64) -> Result<()> {
        self.0.execute(
            "INSERT OR REPLACE INTO printed (file,fingerprint,timestamp) VALUES (?,?,?)",
            params![file.to_string_lossy(), fingerprint(bytes), time],
        )?;
        Ok(())
    }

    /// Whether a file still has the content that was printed, or `None` if it
    /// was not printed at this time. Any time is accepted by default.
    pub fn is_same(&self, file: &Path, time: Option<i64>) -> Option<bool> {
        let sql =
            "SELECT fingerprint FROM printed WHERE file=?1 AND timestamp=IFNULL(?2,timestamp)";
        let values = params![file.to_string_lossy(), time];
        let stored = self
            .0
            .query_row(sql, values, |row| row.get::<_, Vec<u8>>(0));
        let stored = match stored.optional() {
            Ok(stored) => stored?,
            // Nothing is known: this is the safe answer.
            Err(_) => return Some(false),
        };
        // A file that cannot be read is not the same.
        Some(std::fs::read(file).is_ok_and(|bytes| fingerprint(&bytes) == stored))
    }
}

fn fingerprint(bytes: &[u8]) -> Vec<u8> {
    Sha256::digest(bytes).to_vec()
}

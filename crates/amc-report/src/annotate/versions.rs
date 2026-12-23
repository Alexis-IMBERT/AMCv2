//! Topics with which AMCv2 annotated each sheet. AMC ignores this database.

use std::collections::HashMap;

use amc_project::Project;
use rusqlite::{Connection, OpenFlags, params};

use crate::{Result, topics::Version};

const FILE: &str = "amcv2-annotated.sqlite";

pub struct Versions {
    current: Version,
    /// Time of the file of each sheet, and fingerprint of the topics.
    stored: HashMap<(i64, i64), (i64, Vec<u8>)>,
}

impl Versions {
    /// Reads the database without creating it.
    pub fn read(project: &Project, current: Version) -> Result<Self> {
        let path = project.data_directory().join(FILE);
        let mut stored = HashMap::new();
        if path.is_file() {
            let db = Connection::open_with_flags(path, OpenFlags::SQLITE_OPEN_READ_ONLY)?;
            stored = db
                .prepare("SELECT student,copy,timestamp,topics FROM annotated")?
                .query_map([], |row| {
                    let sheet = (row.get(0)?, row.get(1)?);
                    Ok((sheet, (row.get(2)?, row.get(3)?)))
                })?
                .collect::<rusqlite::Result<_>>()?;
        }
        Ok(Self { current, stored })
    }

    /// Whether the topics changed since the file of a sheet was written. If AMC
    /// wrote it, only the time of the files that are still there tells it.
    pub fn changed(&self, sheet: (i64, i64), time: i64) -> bool {
        match self.stored.get(&sheet) {
            Some((stored, topics)) if *stored == time => *topics != self.current.fingerprint,
            _ => time <= self.current.time,
        }
    }

    /// Stores the current topics for the files written at this time.
    pub fn store(&self, project: &Project, sheets: &[(i64, i64)], time: i64) -> Result<()> {
        if sheets.is_empty() {
            return Ok(());
        }
        let mut db = Connection::open(project.data_directory().join(FILE))?;
        let db = db.transaction()?;
        db.execute(
            "CREATE TABLE IF NOT EXISTS annotated (student INTEGER, copy INTEGER, \
             timestamp INTEGER NOT NULL, topics BLOB NOT NULL, PRIMARY KEY (student,copy))",
            [],
        )?;
        for sheet in sheets {
            db.execute(
                "INSERT OR REPLACE INTO annotated (student,copy,timestamp,topics) \
                 VALUES (?,?,?,?)",
                params![sheet.0, sheet.1, time, self.current.fingerprint],
            )?;
        }
        Ok(db.commit()?)
    }
}

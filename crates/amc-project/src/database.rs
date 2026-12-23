use std::{fmt, path::Path, time::Duration};

use rusqlite::{Connection, OpenFlags, OptionalExtension};
use serde::Serialize;

use crate::{Error, Result};

/// How long to wait when AMC is writing to the same database.
const BUSY_TIMEOUT: Duration = Duration::from_secs(10);

/// One of the five SQLite databases of a project.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Module {
    Layout,
    Capture,
    Scoring,
    Association,
    Report,
}

impl Module {
    pub const ALL: [Self; 5] = [
        Self::Layout,
        Self::Capture,
        Self::Scoring,
        Self::Association,
        Self::Report,
    ];

    /// Prefix of the file name and of the table names.
    pub fn name(self) -> &'static str {
        match self {
            Self::Layout => "layout",
            Self::Capture => "capture",
            Self::Scoring => "scoring",
            Self::Association => "association",
            Self::Report => "report",
        }
    }

    /// Schema version this crate reads and writes.
    pub fn current_version(self) -> u32 {
        match self {
            Self::Layout => 12,
            Self::Capture => 6,
            Self::Scoring => 3,
            Self::Association => 2,
            Self::Report => 3,
        }
    }
}

impl fmt::Display for Module {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.name())
    }
}

/// State of a database compared with the supported version.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Status {
    Current,
    /// Readable once upgraded.
    Older,
    /// Written by a more recent AMC: must not be modified.
    Newer,
}

impl Status {
    pub(crate) fn new(module: Module, version: u32) -> Self {
        match version.cmp(&module.current_version()) {
            std::cmp::Ordering::Less => Self::Older,
            std::cmp::Ordering::Equal => Self::Current,
            std::cmp::Ordering::Greater => Self::Newer,
        }
    }
}

pub(crate) fn open(module: Module, path: &Path, writable: bool) -> Result<Connection> {
    if !path.is_file() {
        return Err(Error::Missing(module));
    }
    let access = if writable {
        OpenFlags::SQLITE_OPEN_READ_WRITE
    } else {
        OpenFlags::SQLITE_OPEN_READ_ONLY
    };
    let connection = Connection::open_with_flags(path, access | OpenFlags::SQLITE_OPEN_NO_MUTEX)
        .map_err(Error::sql(module))?;
    connection
        .busy_timeout(BUSY_TIMEOUT)
        .map_err(Error::sql(module))?;
    Ok(connection)
}

pub(crate) fn version(module: Module, connection: &Connection) -> Result<u32> {
    let sql = format!("SELECT value FROM {module}_variables WHERE name='version'");
    let version: Option<String> = connection
        .query_row(&sql, [], |row| row.get(0))
        .optional()
        .map_err(Error::sql(module))?;
    let version = version.unwrap_or_default();
    version
        .parse()
        .map_err(|_| Error::InvalidVersion { module, version })
}

/// Creates an empty database for the scans, in the current version.
pub(crate) fn create_capture(path: &Path) -> Result<()> {
    let sql = format!(
        "BEGIN IMMEDIATE;
         CREATE TABLE IF NOT EXISTS capture_variables (name TEXT UNIQUE, value TEXT);
         CREATE TABLE IF NOT EXISTS capture_page (src TEXT, student INTEGER, page INTEGER, copy INTEGER DEFAULT 0, timestamp_auto INTEGER DEFAULT 0, timestamp_manual INTEGER DEFAULT 0, a REAL, b REAL, c REAL, d REAL, e REAL, f REAL, mse REAL, layout_image TEXT, annotated TEXT, timestamp_annotate INTEGER, overwritten INTEGER DEFAULT 0, created_at INTEGER NOT NULL DEFAULT (unixepoch(current_timestamp)), PRIMARY KEY (student,page,copy));
         CREATE TABLE IF NOT EXISTS capture_zone (zoneid INTEGER PRIMARY KEY, student INTEGER, page INTEGER, copy INTEGER, type INTEGER, id_a INTEGER, id_b INTEGER, total INTEGER DEFAULT -1, black INTEGER DEFAULT -1, manual REAL DEFAULT -1, image TEXT, imagedata BLOB);
         CREATE TABLE IF NOT EXISTS capture_position (zoneid INTEGER, corner INTEGER, x REAL, y REAL, type INTEGER, PRIMARY KEY (zoneid,corner,type));
         CREATE TABLE IF NOT EXISTS capture_failed (filename TEXT UNIQUE, timestamp INTEGER);
         CREATE UNIQUE INDEX IF NOT EXISTS capture_index_zone ON capture_zone (student,page,copy,type,id_a,id_b);
         CREATE INDEX IF NOT EXISTS capture_index_zone_nopage ON capture_zone (student,copy,type,id_a,id_b);
         INSERT OR IGNORE INTO capture_variables (name,value) VALUES ('version','{}');
         COMMIT;",
        Module::Capture.current_version()
    );
    let connection = Connection::open(path).map_err(Error::sql(Module::Capture))?;
    connection
        .busy_timeout(BUSY_TIMEOUT)
        .and_then(|()| connection.execute_batch(&sql))
        .map_err(Error::sql(Module::Capture))
}

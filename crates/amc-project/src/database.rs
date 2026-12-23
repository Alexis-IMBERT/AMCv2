use std::{fmt, path::Path, time::Duration};

use rusqlite::{Connection, ErrorCode, OpenFlags, OptionalExtension};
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
    if !writable && is_interrupted(&connection) {
        // Any read rolls back what was not finished.
        open(module, path, true)?
            .query_row("SELECT COUNT(*) FROM sqlite_master", [], |_| Ok(()))
            .map_err(Error::sql(module))?;
    }
    Ok(connection)
}

/// Whether a program was stopped while it was writing. SQLite cannot read the
/// database until it can write to it.
fn is_interrupted(connection: &Connection) -> bool {
    let read = connection.query_row("SELECT COUNT(*) FROM sqlite_master", [], |_| Ok(()));
    read.is_err_and(|error| error.sqlite_error_code() == Some(ErrorCode::ReadOnly))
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

/// Creates an empty database in the current version.
pub(crate) fn create(module: Module, path: &Path) -> Result<()> {
    let sql = format!(
        "BEGIN IMMEDIATE;
         CREATE TABLE IF NOT EXISTS {module}_variables (name TEXT UNIQUE, value TEXT);
         {}
         INSERT OR IGNORE INTO {module}_variables (name,value) VALUES ('version','{}');
         COMMIT;",
        crate::schema::tables(module),
        module.current_version()
    );
    let connection = Connection::open(path).map_err(Error::sql(module))?;
    connection
        .busy_timeout(BUSY_TIMEOUT)
        .and_then(|()| connection.execute_batch(&sql))
        .map_err(Error::sql(module))
}

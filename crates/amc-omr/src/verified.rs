//! Pages that somebody looked at and accepted. AMC does not know this, and
//! ignores this database.

use std::{collections::HashMap, fs, path::Path};

use amc_project::{Module, Project, VERIFIED_PAGES};
use rusqlite::{Connection, ErrorCode, OpenFlags, OptionalExtension, params};

use crate::{Error, Page, Result, SheetPage, Thresholds};

/// What was accepted. Another scan or other thresholds may tick other boxes.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct Accepted {
    /// Time of the scan, or 0 for a page that was filled in by hand.
    pub scanned_at: i64,
    pub thresholds: Thresholds,
}

/// If the database is missing or damaged, no page was verified.
pub(crate) fn read(project: &Project) -> HashMap<SheetPage, Accepted> {
    let read = || -> rusqlite::Result<_> {
        let path = project.data_directory().join(VERIFIED_PAGES);
        let db = Connection::open_with_flags(path, OpenFlags::SQLITE_OPEN_READ_ONLY)?;
        let mut statement =
            db.prepare("SELECT student,page,copy,scanned_at,low,high FROM verified")?;
        let rows = statement.query_map([], |row| {
            let page = SheetPage {
                page: Page {
                    student: row.get(0)?,
                    page: row.get(1)?,
                },
                copy: row.get(2)?,
            };
            let accepted = Accepted {
                scanned_at: row.get(3)?,
                thresholds: Thresholds {
                    low: row.get(4)?,
                    high: row.get(5)?,
                },
            };
            Ok((page, accepted))
        })?;
        rows.collect()
    };
    read().unwrap_or_default()
}

/// Remembers that a page was looked at, until it is scanned again or the
/// thresholds change. Its boxes do not change.
pub fn set_verified(
    project: &Project,
    page: SheetPage,
    verified: bool,
    thresholds: Thresholds,
) -> Result<()> {
    let project = &*project.subject_of(page.page.student)?;
    let scanned_at = if project.module(Module::Capture)?.is_some() {
        project
            .current(Module::Capture)?
            .query_row(
                "SELECT MAX(IFNULL(timestamp_auto,0),0) FROM capture_page \
                 WHERE student=? AND page=? AND copy=? \
                 AND (timestamp_auto>0 OR timestamp_manual>0)",
                params![page.page.student, page.page.page, page.copy],
                |row| row.get(0),
            )
            .optional()?
    } else {
        None
    };
    let scanned_at = scanned_at.ok_or(Error::NotRead(page.page))?;
    let path = project.data_directory().join(VERIFIED_PAGES);
    let stored = verified.then_some(Accepted {
        scanned_at,
        thresholds,
    });
    match write(&path, page, stored) {
        Err(error) if is_damaged(&error) => {
            fs::remove_file(&path).map_err(|source| Error::Write {
                path: path.clone(),
                source: source.into(),
            })?;
            Ok(write(&path, page, stored)?)
        }
        result => Ok(result?),
    }
}

fn write(path: &Path, page: SheetPage, accepted: Option<Accepted>) -> rusqlite::Result<()> {
    let mut db = Connection::open(path)?;
    let db = db.transaction()?;
    db.execute(
        "CREATE TABLE IF NOT EXISTS verified (student INTEGER, page INTEGER, copy INTEGER, \
         scanned_at INTEGER NOT NULL, low REAL NOT NULL, high REAL NOT NULL, \
         PRIMARY KEY (student,page,copy))",
        [],
    )?;
    let Page {
        student,
        page: number,
    } = page.page;
    match accepted {
        Some(Accepted {
            scanned_at,
            thresholds: Thresholds { low, high },
        }) => db.execute(
            "INSERT OR REPLACE INTO verified (student,page,copy,scanned_at,low,high) \
             VALUES (?,?,?,?,?,?)",
            params![student, number, page.copy, scanned_at, low, high],
        )?,
        None => db.execute(
            "DELETE FROM verified WHERE student=? AND page=? AND copy=?",
            params![student, number, page.copy],
        )?,
    };
    db.commit()
}

fn is_damaged(error: &rusqlite::Error) -> bool {
    matches!(
        error.sqlite_error_code(),
        Some(ErrorCode::NotADatabase | ErrorCode::DatabaseCorrupt)
    )
}

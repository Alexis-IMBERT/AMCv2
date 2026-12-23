use amc_project::{Module, Project};
use rusqlite::{Connection, OptionalExtension};
use serde::Serialize;

use crate::Result;

/// Mark of a sheet, as it was last computed.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Mark {
    pub student: i64,
    /// Number of the photocopy, or 0.
    pub copy: i64,
    /// Sum of the scores, and that of a perfect sheet.
    pub total: f64,
    pub maximum: f64,
    pub mark: f64,
}

/// Marks of all sheets, of all the subjects of the project. There is none before the first scan: the one that AMC
/// then stores is that of a perfect sheet.
pub fn marks(project: &Project) -> Result<Vec<Mark>> {
    let mut marks = Vec::new();
    for subject in project.captured_subjects()? {
        marks.extend(subject_marks(&subject)?);
    }
    Ok(marks)
}

fn subject_marks(project: &Project) -> Result<Vec<Mark>> {
    if project.module(Module::Scoring)?.is_none() {
        return Ok(Vec::new());
    }
    let db = project.current(Module::Scoring)?;
    let sql = "SELECT value FROM scoring_variables WHERE name='fake'";
    let fake: Option<String> = db.query_row(sql, [], |row| row.get(0)).optional()?;
    if fake.as_deref() == Some("1") {
        return Ok(Vec::new());
    }
    stored_marks(&db)
}

pub(crate) fn stored_marks(db: &Connection) -> Result<Vec<Mark>> {
    let marks = db
        .prepare("SELECT student,copy,total,max,mark FROM scoring_mark ORDER BY student,copy")?
        .query_map([], |row| {
            Ok(Mark {
                student: row.get(0)?,
                copy: row.get(1)?,
                total: row.get(2)?,
                maximum: row.get(3)?,
                mark: row.get(4)?,
            })
        })?
        .collect::<rusqlite::Result<_>>()?;
    Ok(marks)
}

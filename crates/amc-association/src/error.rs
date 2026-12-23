use std::path::PathBuf;

use crate::Moved;

pub type Result<T> = std::result::Result<T, Error>;

#[derive(Debug, thiserror::Error)]
pub enum Error {
    #[error(transparent)]
    Project(#[from] amc_project::Error),
    #[error("cannot read or write the associations: {0}")]
    Sql(#[from] rusqlite::Error),
    #[error("cannot read the list of students {path}: {source}")]
    Io {
        path: PathBuf,
        source: std::io::Error,
    },
    #[error("the project has no list of students")]
    NoList,
    #[error("the list of students is empty")]
    EmptyList,
    #[error("unknown text encoding {0:?}")]
    Encoding(String),
    #[error("mistake in the list of students, line {line}: {reason}")]
    List { line: usize, reason: &'static str },
    #[error("the column of the list of students that identifies them is not chosen")]
    NoKey,
    #[error("the list of students has no column {0:?}")]
    UnknownColumn(String),
    #[error("the code that identifies the students on the sheets is not chosen")]
    NoCode,
    /// Other values of the column were associated by hand: a new automatic
    /// association with this column would erase them.
    #[error(
        "{manual} sheets are associated by hand with the column {stored:?} of the list of \
         students, not {wanted:?}: nothing was changed"
    )]
    OtherKey {
        stored: String,
        wanted: String,
        manual: i64,
    },
    #[error(
        "the new list gives other students for {} identifiers chosen by hand: nothing was changed",
        .0.len()
    )]
    OtherStudents(Vec<Moved>),
    #[error("there is no scanned sheet {student}:{copy}")]
    UnknownSheet { student: i64, copy: i64 },
    #[error("no student, or several, with the identifier {0:?} in the list")]
    NoSuchStudent(String),
}

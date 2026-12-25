use std::path::PathBuf;

use serde::Serialize;

use crate::Page;

pub type Result<T> = std::result::Result<T, Error>;

#[derive(Debug, thiserror::Error)]
pub enum Error {
    #[error(transparent)]
    Project(#[from] amc_project::Error),
    #[error("cannot read or write the captured data: {0}")]
    Sql(#[from] rusqlite::Error),
    #[error("cannot write {}: {source}", .path.display())]
    Write {
        path: PathBuf,
        source: Box<dyn std::error::Error + Send + Sync>,
    },
    #[error("invalid value for option {name}: {value:?}")]
    InvalidOption { name: &'static str, value: String },
    #[error("the subject has no page with corner marks: prepare the project first")]
    NoLayout,
    #[error("the layout of page {student}/{page} is incomplete")]
    IncompleteLayout { student: i64, page: i64 },
    #[error("some sheets may have been photocopied: this must be known before reading scans")]
    PhotocopyUnknown,
    #[error("page {}/{} is not in the subject", .0.student, .0.page)]
    NotInSubject(Page),
    #[error("page {}/{} was not read yet", .0.student, .0.page)]
    NotRead(Page),
    #[error("this page has no box {question}.{answer} to tick")]
    UnknownBox { question: i64, answer: i64 },
    #[error("sheet {0} was photocopied: give the number of the photocopy, from 1")]
    Photocopied(i64),
    #[error(transparent)]
    Grouping(#[from] GroupingError),
}

/// Why the pages of photocopied sheets cannot be grouped. The scans were not
/// read.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum GroupingError {
    #[error("{} scans are not recognized, starting with {}", .0.len(), .0[0].display())]
    Unrecognized(Vec<PathBuf>),
    #[error(
        "{} is page {student}/{page}, but the other pages of this sheet were already read more times", .scan.display()
    )]
    TooLate {
        scan: PathBuf,
        student: i64,
        page: i64,
    },
    #[error("sheets {0:?} do not have the same number of copies for all pages")]
    UnequalCopies(Vec<i64>),
    #[error("the name of {} does not start with the number of its original file", .0.display())]
    NoFileNumber(PathBuf),
}

/// Why a scan could not be read.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, thiserror::Error)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum Problem {
    #[error("cannot open the image: {message}")]
    Unreadable { message: String },
    #[error("only {found} corner marks were found")]
    MissingMarks {
        found: usize,
        /// The page seems to be blank.
        blank: bool,
    },
    #[error("page {page:?}, with check digit {check}, is not in the subject")]
    UnknownPage { page: Page, check: i64 },
    #[error(
        "sheet {} is in several subjects of the project: make the new subject again, and keep \
         the previous one, to give other numbers to its sheets", .page.student
    )]
    SeveralSubjects { page: Page },
    #[error("this page was already read for the same copy")]
    Duplicate,
}

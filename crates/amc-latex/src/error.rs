use std::path::PathBuf;

pub type Result<T> = std::result::Result<T, Error>;

/// Nothing is stored after an error.
#[derive(Debug, thiserror::Error)]
pub enum Error {
    #[error(transparent)]
    Project(#[from] amc_project::Error),
    #[error("cannot read or write the subject data: {0}")]
    Sql(#[from] rusqlite::Error),
    #[error("cannot read {}: {source}", .path.display())]
    Read {
        path: PathBuf,
        source: std::io::Error,
    },
    #[error("invalid length: {0:?}")]
    InvalidLength(String),
    #[error("invalid number: {0:?}")]
    InvalidNumber(String),
    #[error("invalid page identifier: {0:?}")]
    InvalidPage(String),
    #[error("page {page} has some corner marks, but not {mark}")]
    MissingMark { page: String, mark: &'static str },
}

use std::path::PathBuf;

pub type Result<T> = std::result::Result<T, Error>;

#[derive(Debug, thiserror::Error)]
pub enum Error {
    #[error(transparent)]
    Project(#[from] amc_project::Error),
    #[error(transparent)]
    Association(#[from] amc_association::Error),
    #[error("cannot read the marks: {0}")]
    Sql(#[from] rusqlite::Error),
    #[error("cannot write {path}: {source}")]
    Io {
        path: PathBuf,
        source: std::io::Error,
    },
    #[error("cannot make the spreadsheet: {0}")]
    Zip(#[from] zip::result::ZipError),
    #[error("cannot read {path}: {reason}")]
    Read { path: PathBuf, reason: String },
    #[error("cannot make the annotated sheets: {0}")]
    Pdf(String),
    #[error("the positions of the boxes are unknown: prepare the subject first")]
    NoLayout,
    #[error("no font is installed for the texts of the annotated sheets")]
    NoFont,
    #[error("no sheet was scanned")]
    NoSheets,
    #[error("there are no marks: compute them first")]
    NoMarks,
    #[error("text encoding {0:?} is unknown or cannot be written")]
    Encoding(String),
    #[error("invalid value for option {name}: {value:?}")]
    InvalidOption { name: &'static str, value: String },
}

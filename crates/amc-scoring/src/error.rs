use serde::Serialize;

pub type Result<T> = std::result::Result<T, Error>;

#[derive(Debug, thiserror::Error)]
pub enum Error {
    #[error(transparent)]
    Project(#[from] amc_project::Error),
    #[error("cannot read or write the scores: {0}")]
    Sql(#[from] rusqlite::Error),
    /// The marks were not changed.
    #[error("sheet {student}:{copy}, question {question}: {source}")]
    Unsupported {
        student: i64,
        copy: i64,
        question: String,
        source: Unsupported,
    },
    #[error("invalid value for option {name}: {value:?}")]
    InvalidOption { name: &'static str, value: String },
}

/// A formula that AMC may accept, but that this crate cannot evaluate.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
#[error("unsupported formula {formula:?}: {reason}")]
pub struct Unsupported {
    pub formula: String,
    pub reason: String,
}

/// A formula that is wrong for AMC too, such as a division by zero. It has no
/// value, or gives a syntax error to the question, as with AMC.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Warning {
    pub student: i64,
    pub copy: i64,
    pub question: String,
    pub message: String,
}

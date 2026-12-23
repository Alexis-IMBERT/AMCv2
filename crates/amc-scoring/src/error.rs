use amc_project::Subject;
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
    /// All marks would be 0.
    #[error(
        "the scoring strategy was not read from the source yet: use the command update-strategy"
    )]
    NoStrategy,
    /// The error is about a subject that was kept after another one was made.
    #[error("subject {number}: {source}")]
    KeptSubject { number: u32, source: Box<Error> },
    /// The pages of a student cannot be recognized.
    #[error("the subject has no code to write on each page (option \"multi\" of \\AMCcodeGrid)")]
    NoPageCode,
    #[error("the codes of the pages are not in the scoring strategy: read it again")]
    UnknownPageCode,
    #[error("invalid value for option {name}: {value:?}")]
    InvalidOption { name: &'static str, value: String },
}

impl Error {
    /// Tells which subject has the error, if it is not the current one.
    pub(crate) fn of(subject: &Subject) -> impl FnOnce(Self) -> Self {
        let number = subject.number();
        move |error| match number {
            Some(number) => Self::KeptSubject {
                number,
                source: Box::new(error),
            },
            None => error,
        }
    }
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

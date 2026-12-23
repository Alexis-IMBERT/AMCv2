use std::{fmt, io, path::PathBuf};

use serde::Serialize;

pub type Result<T> = std::result::Result<T, Error>;

#[derive(Debug, thiserror::Error)]
pub enum Error {
    #[error("cannot read {}: {source}", .path.display())]
    Read { path: PathBuf, source: io::Error },
    #[error("{}", lines(.0))]
    Mistakes(Vec<Mistake>),
}

/// Mistake in a source, for which AMC refuses to prepare the subject.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Mistake {
    pub file: PathBuf,
    /// Line where the mistake was found. For a question, it is the line that
    /// follows it.
    pub line: usize,
    pub kind: MistakeKind,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum MistakeKind {
    /// The file is not in UTF-8.
    Encoding,
    MissingFile(PathBuf),
    /// A file includes itself.
    IncludeLoop(PathBuf),
    /// Too many files include one another.
    IncludeDepth(PathBuf),
    UnknownOption(String),
    /// A question has less than two answers.
    TooFewAnswers,
    /// A question with one correct answer has another number of them.
    CorrectAnswers(usize),
    AnswerOutsideQuestion,
    /// A verbatim text follows nothing.
    VerbatimOutsideText,
    /// Value of the option `Pages`.
    Pages(String),
}

impl fmt::Display for MistakeKind {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Encoding => f.write_str("the file is not in UTF-8"),
            Self::MissingFile(path) => write!(f, "file not found: {}", path.display()),
            Self::IncludeLoop(path) => write!(f, "{} includes itself", path.display()),
            Self::IncludeDepth(path) => {
                write!(f, "too many nested files: {} is ignored", path.display())
            }
            Self::UnknownOption(name) => write!(f, "unknown option: {name}"),
            Self::TooFewAnswers => f.write_str("the previous question has less than two choices"),
            Self::CorrectAnswers(count) => write!(
                f,
                "the previous question is a simple question but has {count} correct choice(s)"
            ),
            Self::AnswerOutsideQuestion => f.write_str("choice outside a question"),
            Self::VerbatimOutsideText => f.write_str("verbatim text at the start of the file"),
            Self::Pages(value) => write!(f, "the value of Pages cannot be understood: {value:?}"),
        }
    }
}

impl fmt::Display for Mistake {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}:{}: {}", self.file.display(), self.line, self.kind)
    }
}

fn lines(mistakes: &[Mistake]) -> String {
    let lines: Vec<_> = mistakes.iter().map(Mistake::to_string).collect();
    lines.join("\n")
}

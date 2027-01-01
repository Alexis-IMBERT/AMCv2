use std::{io, path::PathBuf};

use crate::{Document, Mistake};

pub type Result<T> = std::result::Result<T, Error>;

/// Nothing is stored after an error.
#[derive(Debug, thiserror::Error)]
pub enum Error {
    #[error(transparent)]
    Project(#[from] amc_project::Error),
    #[error("cannot read or write the subject data: {0}")]
    Sql(#[from] rusqlite::Error),
    #[error("cannot read {}: {source}", .path.display())]
    Read { path: PathBuf, source: io::Error },
    #[error("invalid length: {0:?}")]
    InvalidLength(String),
    #[error("invalid number: {0:?}")]
    InvalidNumber(String),
    #[error("invalid page identifier: {0:?}")]
    InvalidPage(String),
    #[error("page {page} has some corner marks, but not {mark}")]
    MissingMark { page: String, mark: &'static str },
    #[error("cannot write {}: {source}", .path.display())]
    Write { path: PathBuf, source: io::Error },
    #[error(transparent)]
    Source(#[from] amc_txt::Error),
    #[error(transparent)]
    Typst(#[from] amc_typst::Error),
    #[error(
        "the sheets were not made with this source, but with {}: choose it again, or make the documents again",
        .name.as_deref().unwrap_or("another one")
    )]
    OtherSource {
        /// The one that made them, if it is known.
        name: Option<String>,
    },
    #[error(
        "the sheets were made with {0}, which is not in the project anymore: is the current source the same one, with another name?"
    )]
    MissingOriginal(String),
    #[error("the source is already in Typst")]
    AlreadyTypst,
    #[error("the source is not in Typst")]
    NotTypst,
    #[error("another program has changed the source")]
    SourceChanged,
    #[error("the project has no source file")]
    NoSource,
    #[error("the source file {} does not exist", .0.display())]
    MissingSource(PathBuf),
    #[error("sources in the format {0:?} cannot be prepared yet")]
    UnsupportedFormat(String),
    #[error("the project asks to write {}, which could replace another file", .0.display())]
    ForbiddenOutput(PathBuf),
    #[error("the previous documents could not be put back: they are in {}", .0.display())]
    NotRestored(PathBuf),
    #[error("invalid command: {0:?}")]
    InvalidCommand(String),
    #[error(
        "the project asks to run {0:?}, which can run other programs or write any file: allow it only if you trust the project"
    )]
    CommandNotAllowed(String),
    #[error("cannot run {command}: {source}")]
    Command { command: String, source: io::Error },
    #[error("no program was found to make a PDF file, such as dvipdfmx")]
    NoConverter,
    #[error("LaTeX did not write {}: does the source use the package automultiplechoice?", .0.display())]
    NoOutput(PathBuf),
    #[error("{} errors while LaTeX made the {document}:\n{}", .errors.len(), .errors.join("\n"))]
    Latex {
        document: Document,
        errors: Vec<String>,
    },
    #[error("{}", lines(.0))]
    Mistakes(Vec<Mistake>),
    #[error(
        "the sheets of the new subject have the same numbers as those of a previous one: the LaTeX package may be too old, or the source may choose the numbers"
    )]
    SameNumbers,
    #[error("the sheet numbers would be higher than what fits on the pages: use another project")]
    TooManySheets,
    #[error("some scans were already read: a new subject would erase them")]
    AlreadyCaptured,
    #[error(
        "{} has the same sheets, but other scans or students: move this folder elsewhere if you do not need it",
        .0.display()
    )]
    SameSubject(PathBuf),
    #[error("{} already exists, and is not empty", .0.display())]
    AlreadyThere(PathBuf),
    #[error("{} is not a name for a project on all systems", .0.display())]
    InvalidName(PathBuf),
    #[error("there is no example {0:?}")]
    UnknownModel(String),
    #[error("{} is neither a source (.tex, .typ or .txt) nor a ZIP archive", .0.display())]
    NotASource(PathBuf),
    #[error("cannot read the archive {}: {source}", .path.display())]
    Archive {
        path: PathBuf,
        source: zip::result::ZipError,
    },
    #[error("the archive {} is too large", .0.display())]
    LargeArchive(PathBuf),
    #[error("several files can be the source: {}", names(.0))]
    SeveralSources(Vec<PathBuf>),
}

fn names(files: &[PathBuf]) -> String {
    let names: Vec<_> = files.iter().map(|file| file.to_string_lossy()).collect();
    names.join(", ")
}

fn lines(mistakes: &[Mistake]) -> String {
    let lines: Vec<_> = mistakes.iter().map(Mistake::to_string).collect();
    lines.join("\n")
}

impl Error {
    pub(crate) fn write(path: impl Into<PathBuf>) -> impl FnOnce(io::Error) -> Self {
        let path = path.into();
        move |source| Self::Write { path, source }
    }
}

//! Subjects written in Typst.
//!
//! The library `amc.typ` draws the subjects, and says in the metadata of the
//! document where the boxes are and how to mark the questions. This crate writes
//! them as the LaTeX package of AMC does: the rest of the program does not need to
//! know how a subject was made.

mod output;
mod preview;
mod world;

use std::{
    collections::BTreeSet,
    path::{Path, PathBuf},
};

use typst::{
    WorldExt,
    diag::SourceDiagnostic,
    foundations::{Dict, IntoValue},
    syntax::DiagSpan,
};
use typst_layout::PagedDocument;

pub use preview::{Mistake, Preview, Spot, preview};
use world::Folder;

/// The library that the sources import, as `amc.typ`.
pub const LIBRARY: &str = include_str!("../typst/amc.typ");
/// Name of the library in the sources.
pub const LIBRARY_NAME: &str = "amc.typ";

pub type Result<T> = std::result::Result<T, Error>;

#[derive(Debug, thiserror::Error)]
pub enum Error {
    #[error("the source {} is not in the folder {}", .source_file.display(), .root.display())]
    Outside { source_file: PathBuf, root: PathBuf },
    /// Mistakes in the source, with their places.
    #[error("{}", .0.join("\n"))]
    Compilation(Vec<String>),
    #[error("the source does not use the library amc.typ, or has no exam")]
    NoExam,
}

/// What to make from a source.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    Subject,
    Solution,
    Catalog,
    /// The sheets of the students, with the correct answers.
    IndividualSolution,
}

impl Kind {
    fn name(self) -> &'static str {
        match self {
            Self::Subject => "subject",
            Self::Solution => "solution",
            Self::Catalog => "catalog",
            Self::IndividualSolution => "individual",
        }
    }
}

/// How to compile a source.
#[derive(Debug, Clone)]
pub struct Job<'a> {
    /// The source can only read the files of this folder.
    pub root: &'a Path,
    pub source: &'a Path,
    pub kind: Kind,
    /// Number of sheets, if it is not that of the source.
    pub sheets: Option<u32>,
    pub first_sheet: Option<i64>,
}

/// Content of the files that LaTeX would write.
#[derive(Debug, Clone)]
pub struct Output {
    pub pdf: Vec<u8>,
    /// Positions of the boxes.
    pub positions: String,
    /// Description of the questions.
    pub description: String,
    /// Files that the source reads.
    pub inputs: BTreeSet<PathBuf>,
    pub warnings: Vec<String>,
}

/// Compiles a source.
pub fn compile(job: &Job) -> Result<Output> {
    let mut folder = folder(job, None)?;
    let result = typst::compile::<PagedDocument>(&folder);
    let warnings = messages(&folder, &result.warnings);
    let document = result
        .output
        .map_err(|errors| Error::Compilation(messages(&folder, &errors)))?;
    let pdf = typst_pdf::pdf(&document, &typst_pdf::PdfOptions::default())
        .map_err(|errors| Error::Compilation(messages(&folder, &errors)))?;
    let (positions, description) = output::write(&document)?;
    Ok(Output {
        pdf,
        positions,
        description,
        inputs: folder.inputs(),
        warnings,
    })
}

fn folder(job: &Job, text: Option<String>) -> Result<Folder> {
    let mut inputs = Dict::new();
    let mut define = |name: &str, value: String| inputs.insert(name.into(), value.into_value());
    define("amc-document", job.kind.name().to_owned());
    if let Some(sheets) = job.sheets {
        define("amc-copies", sheets.to_string());
    }
    if let Some(first) = job.first_sheet {
        define("amc-first-copy", first.to_string());
    }
    Folder::new(job.root, job.source, text, inputs)
}

fn messages(folder: &Folder, diagnostics: &[SourceDiagnostic]) -> Vec<String> {
    let text = |diagnostic| match message(folder, diagnostic) {
        (Some((name, line)), message) => format!("{name}:{line}: {message}"),
        (None, message) => message,
    };
    diagnostics.iter().map(text).collect()
}

/// File and line of a mistake, and what it is.
fn message(folder: &Folder, diagnostic: &SourceDiagnostic) -> (Option<(String, usize)>, String) {
    // The place in the source, rather than in the library.
    let calls = diagnostic.trace.iter().map(|call| call.span.into());
    let mut places: Vec<_> = std::iter::once(diagnostic.span)
        .chain(calls)
        .filter_map(|span| place(folder, span))
        .collect();
    let own = places.iter().position(|(name, _)| name != LIBRARY_NAME);
    let place = (!places.is_empty()).then(|| places.swap_remove(own.unwrap_or(0)));
    let mut text = diagnostic.message.to_string();
    for hint in &diagnostic.hints {
        text.push_str(&format!(" ({})", hint.v));
    }
    (place, text)
}

fn place(folder: &Folder, span: DiagSpan) -> Option<(String, usize)> {
    let id = span.id()?;
    let range = folder.range(span)?;
    let source = typst::World::source(folder, id).ok()?;
    let line = source.lines().byte_to_line(range.start)?;
    Some((id.vpath().get_without_slash().to_owned(), line + 1))
}

//! Translation of the AMC-TXT format to LaTeX.
//!
//! The result is the text that AMC writes, so that the same source gives the
//! same subject.

mod error;
mod parse;
mod text;
mod values;
mod write;

use std::path::Path;

use serde::{Deserialize, Serialize};

pub use error::{Error, Mistake, MistakeKind, Result};

/// Language of the texts that the source does not give.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Language {
    #[default]
    English,
    French,
}

/// Source translated to LaTeX.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Translation {
    pub latex: String,
    /// LaTeX engine chosen by the source.
    pub engine: String,
    /// Whether the source has one sheet for each student of a list. The number
    /// of sheets must then not be given to LaTeX.
    pub nominative: bool,
    /// Lines with questions that are not in any group, which AMC leaves out.
    pub ignored: Vec<usize>,
}

/// Translates a file, and those that it includes.
pub fn translate(source: &Path, language: Language) -> Result<Translation> {
    let exam = parse::Exam::read(source)?;
    write::write(exam, language)
}

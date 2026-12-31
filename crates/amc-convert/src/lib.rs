//! Converts subjects of AMC, in LaTeX, to Typst.
//!
//! The source is never changed, and what has no equivalent is never dropped
//! silently: LaTeX draws it once for all, or the text says that something is
//! missing, and [`Conversion::notes`] has a line for each passage.

mod expression;
mod figures;
mod latex;
mod length;
mod lex;
mod markup;
mod math;
mod reader;
mod text;

pub use figures::{Drawn, Outcome, outcomes};

/// Why a passage must be read again.
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Reason {
    /// It is a picture made by LaTeX.
    Figure,
    /// It has no equivalent: a visible mark is in its place.
    Lost,
    /// An option or a length was dropped.
    Option,
    /// The letters are not the same ones.
    Changed,
    /// The numbers are drawn in another way.
    Random,
    /// The values of a file are now in the source, which does not follow the file.
    Copied,
    /// A definition of the preamble was dropped. It matters only if it was used.
    Preamble,
    /// A file was not found.
    File,
}

#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize)]
pub struct Note {
    pub line: u32,
    pub reason: Reason,
    pub latex: String,
}

/// A passage that LaTeX must draw.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Figure {
    pub line: u32,
    pub latex: String,
}

#[derive(Debug, Clone)]
pub struct Conversion {
    pub typst: String,
    pub notes: Vec<Note>,
    pub figures: Vec<Figure>,
    /// The definitions that the figures need.
    pub preamble: String,
}

/// Converts a LaTeX source. `load` reads the files that it names, from their paths
/// in the source.
pub fn convert(source: &str, load: &dyn Fn(&str) -> Option<String>) -> Conversion {
    let mut converter = latex::Converter::new(load);
    let typst = converter.document(source);
    Conversion {
        typst,
        notes: converter.notes,
        figures: converter.figures,
        preamble: converter.preamble,
    }
}

//! Preparation of subjects with LaTeX.
//!
//! The `automultiplechoice` package writes, next to the PDF file, the positions
//! of the boxes (`.xy`) and the description of the questions (`.amc`). This
//! crate checks these files and stores them in the databases of the project.

mod check;
mod compile;
mod convert;
mod create;
mod defects;
mod draft;
mod error;
mod files;
mod paths;
mod positions;
mod prepare;
mod sources;
mod strategy;
mod versions;

pub use amc_txt::Language;
pub use amc_typst::Preview;
pub use check::{Mistake, check};
pub use compile::{Document, Engine};
pub use convert::{Converted, Note, Reason, convert};
pub use create::{Model, Origin, create, is_portable, models};
pub use defects::{Defect, Page, defects};
pub use draft::{preview, save_source, source_text};
pub use error::{Error, Result};
pub use positions::{Layout, store_characters, store_corrected_pages, store_layout};
pub use prepare::{Prepared, Settings, is_other_source, missing_letters, prepare, update_strategy};
pub use sources::{other_sources, use_source};
pub use strategy::{Strategy, store_strategy};
pub use versions::{Kept, Style, sheet_numbers, style};

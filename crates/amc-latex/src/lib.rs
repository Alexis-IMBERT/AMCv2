//! Preparation of subjects with LaTeX.
//!
//! The `automultiplechoice` package writes, next to the PDF file, the positions
//! of the boxes (`.xy`) and the description of the questions (`.amc`). This
//! crate checks these files and stores them in the databases of the project.

mod check;
mod defects;
mod error;
mod files;
mod positions;
mod strategy;

pub use check::{Mistake, check};
pub use defects::{Defect, Page, defects};
pub use error::{Error, Result};
pub use positions::{Layout, store_characters, store_corrected_pages, store_layout};
pub use strategy::{Strategy, store_strategy};

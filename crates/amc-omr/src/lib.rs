//! Optical reading of answer sheets.
//!
//! A page is located on its scan with its four corner marks, recognized with
//! the binary numbers at its top, and the dark pixels of its boxes are counted.
//! The results are those of AMC, up to a few pixels.

mod bitmap;
mod capture;
mod components;
mod draw;
mod error;
mod forms;
mod geometry;
mod grouping;
mod import;
mod layout;
mod locate;
mod measure;
mod pdf;
mod read;
mod review;
mod scan;
mod settings;
mod store;
mod tiff_file;
mod verified;

pub use capture::{Outcome, Read, Reading, capture};
pub use error::{Error, GroupingError, Problem, Result};
pub use forms::FormPage;
pub use geometry::Transform;
pub use image::{ImageFormat, RgbImage};
pub use import::{Import, ImportProblem, ImportedFile, import};
pub use layout::Page;
pub use pdf::{draw_pdf_page, pdf_page_sizes};
pub use read::diagnose;
pub use review::{
    PageBoxes, ReadBox, ReadPage, ReadPages, SheetPage, Thresholds, name_image, page_boxes,
    read_pages, set_box, set_ticked, undo_ticked,
};
pub use scan::open as open_scan;
pub use settings::{Grouping, Settings};
pub use verified::set_verified;

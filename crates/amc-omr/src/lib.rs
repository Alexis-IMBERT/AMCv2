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
mod geometry;
mod grouping;
mod layout;
mod locate;
mod measure;
mod read;
mod scan;
mod settings;
mod store;
mod tiff_file;

pub use capture::{Outcome, Read, Reading, capture};
pub use error::{Error, GroupingError, Problem, Result};
pub use geometry::Transform;
pub use image::{ImageFormat, RgbImage};
pub use layout::Page;
pub use read::diagnose;
pub use settings::{Grouping, Settings};

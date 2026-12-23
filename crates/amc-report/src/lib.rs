//! What is made from the marks of a project. Only the CSV and ODS exports for
//! now.

mod csv;
mod error;
mod marks;
mod ods;
mod output;
mod questions;
mod settings;
mod spreadsheet;

pub use csv::export_csv;
pub use error::{Error, Result};
pub use ods::export_ods;
pub use output::Report;
pub use settings::{Csv, Flow, Format, GroupTotal, Language, Ods, Order, Settings, Ticked};

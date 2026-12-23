//! What is made from the marks of a project. Only the CSV export for now.

mod csv;
mod error;
mod marks;
mod settings;

pub use csv::{Report, export_csv};
pub use error::{Error, Result};
pub use settings::{Language, Order, Settings, Ticked};

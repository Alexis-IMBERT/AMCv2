//! The list of students, and the student who filled each sheet.
//!
//! The association is automatic when the students write a code on the sheet or
//! when each sheet is printed for a given student. It can always be corrected
//! by hand.

mod associate;
mod choose;
pub mod csv;
mod error;
mod settings;
mod students;

pub use associate::{
    Association, Problem, Report, Stored, Target, associate, associations, codes, set_association,
};
pub use choose::{Manual, Moved, choose};
pub use error::{Error, Result};
pub use settings::{Code, Settings};
pub use students::{Column, Student, Students, same_identifier};

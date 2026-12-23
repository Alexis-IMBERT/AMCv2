//! Scores of the questions and marks of the students.
//!
//! AMC evaluates scoring formulas as Perl code. This crate interprets the part
//! of Perl that makes sense in a formula, with the same results. Anything else
//! is reported as [`Error::Unsupported`]: a mark is never silently different.

mod directives;
mod engine;
mod environment;
mod error;
mod expression;
mod marking;
mod settings;
mod value;

pub use error::{Error, Result, Unsupported, Warning};
pub use marking::{Report, mark};
pub use settings::{Rounding, Settings};
pub use value::Value;

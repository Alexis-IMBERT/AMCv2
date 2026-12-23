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
mod gather;
mod marking;
mod marks;
mod settings;
mod value;

pub use error::{Error, Result, Unsupported, Warning};
pub use gather::{Duplicate, Gathered, LostAssociation, Move, SheetPage, gather};
pub use marking::{Report, has_strategy, is_outdated, mark};
pub use marks::{Mark, marks};
pub use settings::{Rounding, Settings};
pub use value::Value;

/// Value of a formula without variables. `None` if it is wrong for Perl too.
pub fn evaluate(formula: &str) -> std::result::Result<Option<Value>, Unsupported> {
    match expression::evaluate(formula) {
        Ok(value) => Ok(Some(value)),
        Err(expression::Failure::Invalid(_)) => Ok(None),
        Err(expression::Failure::Unsupported(reason)) => Err(Unsupported {
            formula: formula.into(),
            reason,
        }),
    }
}

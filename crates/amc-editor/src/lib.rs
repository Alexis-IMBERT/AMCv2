//! Reads and changes the questions of a subject written in Typst.
//!
//! The source is the only reference: [`Outline`] tells what it has, and [`apply`]
//! gives a new source where only one thing is written again. What this crate does
//! not know is some code that stays as it is.

mod edit;
mod outline;
mod rich;

pub use edit::{Change, apply};
pub use outline::{Answer, Content, Kind, Options, Outline, Part, Problem, Question, Value};
pub use rich::Piece;

pub type Result<T> = std::result::Result<T, Error>;

#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum Error {
    #[error("the source has mistakes")]
    Syntax,
    #[error("this part does not exist, or cannot be changed here")]
    NoPart,
    #[error("this code would change what is around it")]
    Unwritable,
    #[error("the name is empty")]
    NoName,
    #[error("there is already a question “{0}”")]
    SameName(String),
    #[error("this is not a number")]
    NotANumber,
    #[error("this part is in an element with other ones")]
    Shared,
}

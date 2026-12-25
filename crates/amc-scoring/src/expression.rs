//! Interpreter for the subset of Perl used in scoring formulas.

mod format;
mod functions;
mod node;
mod operators;
mod parser;
mod tokens;

use crate::value::Value;
use tokens::tokenize;

/// Why a formula has no value.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum Failure {
    /// Perl rejects the formula too.
    Invalid(String),
    /// Perl may accept the formula, but this interpreter does not know how.
    Unsupported(String),
}

const TWO_POW_64: f64 = 18_446_744_073_709_551_616.0;

type Result<T> = std::result::Result<T, Failure>;

pub(crate) fn evaluate(source: &str) -> Result<Value> {
    let tokens = tokenize(source)?;
    if tokens.is_empty() {
        return Ok(Value::Undef);
    }
    parser::parse(&tokens)?.value()
}

/// Replaces the variables by their value in the text of the formula.
///
/// Like AMC, this happens before the formula is read: with X=-2, `X**2` is
/// `-2**2`, that is -4.
pub(crate) fn substitute(formula: &str, name: &str, value: &Value) -> String {
    let replacement = match value {
        Value::Undef => "undef".into(),
        Value::False => "''".into(),
        Value::Text(text) if text.is_empty() => "''".into(),
        value => value.to_string(),
    };
    let characters: Vec<char> = formula.chars().collect();
    let name: Vec<char> = name.chars().collect();
    let word = |i: Option<usize>| {
        i.and_then(|i| characters.get(i))
            .is_some_and(|c| c.is_alphanumeric() || *c == '_')
    };
    let boundary = |i: usize| word(i.checked_sub(1)) != word(Some(i));
    // AMC uses the name as a regular expression: a dot matches anything.
    let matches = |i: usize| {
        characters.len() >= i + name.len()
            && name
                .iter()
                .zip(&characters[i..])
                .all(|(n, c)| n == c || (*n == '.' && *c != '\n'))
            && boundary(i)
            && boundary(i + name.len())
    };
    let mut result = String::new();
    let mut i = 0;
    while i < characters.len() {
        if !name.is_empty() && matches(i) {
            result.push_str(&replacement);
            i += name.len();
        } else {
            result.push(characters[i]);
            i += 1;
        }
    }
    result
}

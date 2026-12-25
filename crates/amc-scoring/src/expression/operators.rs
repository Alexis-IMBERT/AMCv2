//! Operators of Perl.

use std::cmp::Ordering;

use super::{
    Failure::{Invalid, Unsupported},
    Result, TWO_POW_64,
};
use crate::value::Value;

/// Whether the left side of a logical operator is the result.
pub(super) fn decides(operator: &str, left: &Value) -> bool {
    match operator {
        "&&" | "and" => !left.is_true(),
        "||" | "or" => left.is_true(),
        _ => left.is_defined(),
    }
}

/// Perl adds a sign to words, and changes the sign of `-word`.
pub(super) fn negate_text(text: &str) -> Option<String> {
    if text.starts_with(|c: char| c.is_alphabetic() || c == '_') {
        Some(format!("-{text}"))
    } else if Value::is_numeric_text(text) {
        None
    } else if let Some(text) = text.strip_prefix('-') {
        Some(format!("+{text}"))
    } else {
        text.strip_prefix('+').map(|text| format!("-{text}"))
    }
}

pub(super) fn negate(value: Value) -> Value {
    if let Value::Text(text) = &value
        && let Some(text) = negate_text(text)
    {
        return Value::Text(text);
    }
    let is_word = matches!(&value, Value::Text(text) if !Value::is_numeric_text(text));
    match value.integer() {
        Some(integer) if !is_word => Value::from_integer(-integer),
        _ => (-value.number()).into(),
    }
}

pub(super) fn binary(operator: &str, left: &Value, right: &Value) -> Result<Value> {
    let (a, b) = (left.number(), right.number());
    let integers = left.integer().zip(right.integer());
    // Exact on integers, unless the result is too large.
    let arithmetic = |exact: fn(i128, i128) -> Option<i128>, float: f64| {
        let exact = integers.and_then(|(a, b)| exact(a, b));
        exact.map_or(float.into(), Value::from_integer)
    };
    let compare = || match integers {
        Some((a, b)) => Some(a.cmp(&b)),
        None => a.partial_cmp(&b),
    };
    let texts = || left.to_string().cmp(&right.to_string());
    Ok(match operator {
        "+" => arithmetic(i128::checked_add, a + b),
        "-" => arithmetic(i128::checked_sub, a - b),
        "*" => arithmetic(i128::checked_mul, a * b),
        "/" if b == 0.0 => return Err(Invalid("division by zero".into())),
        "/" => divide(integers, a / b),
        "%" => modulus(left, right)?,
        "**" => power(integers, a.powf(b)),
        "." => Value::Text(format!("{left}{right}")),
        "x" => repeat(left, b)?,
        "xor" => (left.is_true() != right.is_true()).into(),
        "==" => (compare() == Some(Ordering::Equal)).into(),
        "!=" => (compare() != Some(Ordering::Equal)).into(),
        "<" => (compare() == Some(Ordering::Less)).into(),
        ">" => (compare() == Some(Ordering::Greater)).into(),
        "<=" => compare().is_some_and(Ordering::is_le).into(),
        ">=" => compare().is_some_and(Ordering::is_ge).into(),
        "<=>" => compare().map_or(Value::Undef, order),
        "eq" => texts().is_eq().into(),
        "ne" => texts().is_ne().into(),
        "lt" => texts().is_lt().into(),
        "gt" => texts().is_gt().into(),
        "le" => texts().is_le().into(),
        "ge" => texts().is_ge().into(),
        "cmp" => order(texts()),
        _ => return Err(Unsupported(format!("operator {operator}"))),
    })
}

/// Longest text that an operator or a function makes.
pub(super) const LONGEST: usize = 100_000;

fn repeat(text: &Value, times: f64) -> Result<Value> {
    let text = text.to_string();
    // Also without any for a negative or infinite number, or for what is not one.
    let times = if times.is_finite() { times as usize } else { 0 };
    if text.len().saturating_mul(times) > LONGEST {
        return Err(Unsupported("very long text".into()));
    }
    Ok(Value::Text(text.repeat(times)))
}

fn order(ordering: Ordering) -> Value {
    Value::Integer(ordering as i128)
}

/// Perl only divides integers exactly when floating point numbers cannot.
fn divide(integers: Option<(i128, i128)>, float: f64) -> Value {
    match integers {
        Some((a, b)) if a.abs() > 1 << 53 && a % b == 0 => Value::from_integer(a / b),
        _ => float.into(),
    }
}

fn power(integers: Option<(i128, i128)>, float: f64) -> Value {
    let Some((base, exponent)) = integers.filter(|(_, exponent)| *exponent >= 0) else {
        return float.into();
    };
    // Perl multiplies integers if the result fits in 64 bits for sure.
    let magnitude = base.unsigned_abs();
    let bits = i128::from(u128::BITS - magnitude.leading_zeros());
    if !magnitude.is_power_of_two()
        && bits * exponent <= 64
        && let Ok(exponent) = u32::try_from(exponent)
        && let Some(exact) = base.checked_pow(exponent)
    {
        return Value::from_integer(exact);
    }
    Value::from(float)
        .integer()
        .map_or(float.into(), Value::from_integer)
}

/// The result has the sign of the divisor.
///
/// Perl drops the decimals of the operands. If one of them is too large for an
/// integer, it rounds the divisor instead.
fn modulus(left: &Value, right: &Value) -> Result<Value> {
    let truncated = |value: &Value| {
        let number = value.number();
        let float = || (number.abs() < TWO_POW_64).then_some(number as i128);
        value.integer().or_else(float)
    };
    if let (Some(a), Some(b)) = (truncated(left), truncated(right)) {
        if b == 0 {
            return Err(Invalid("modulus zero".into()));
        }
        let remainder = a % b;
        let shift = remainder != 0 && (remainder < 0) != (b < 0);
        return Ok(Value::from_integer(remainder + if shift { b } else { 0 }));
    }
    let (a, b) = (left.number(), right.number());
    let b = (b.abs() + 0.5).floor().copysign(b);
    if b == 0.0 {
        return Err(Invalid("modulus zero".into()));
    }
    let remainder = a % b;
    if !remainder.is_finite() {
        return Err(Unsupported("modulus of an infinite number".into()));
    }
    let shift = remainder != 0.0 && (remainder < 0.0) != (b < 0.0);
    Ok((remainder + if shift { b } else { 0.0 }).into())
}

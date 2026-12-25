//! Perl scalar values.

use std::fmt;

use rusqlite::types::{FromSql, FromSqlResult, ValueRef};

/// Result of a formula, or value read from a database.
#[derive(Debug, Clone, PartialEq, Default)]
pub enum Value {
    #[default]
    Undef,
    /// Result of a false comparison: 0 as a number, but empty as a text.
    False,
    /// Between -2^63 and 2^64. Perl keeps large integers exact.
    Integer(i128),
    Number(f64),
    Text(String),
}

/// Largest integer for which all smaller ones are exact floating point numbers.
const EXACT: f64 = 9_007_199_254_740_992.0;

impl Value {
    /// Exact integer, or floating point number if it is too large for Perl.
    pub fn from_integer(number: i128) -> Self {
        if (i128::from(i64::MIN)..=i128::from(u64::MAX)).contains(&number) {
            Self::Integer(number)
        } else {
            Self::Number(number as f64)
        }
    }

    /// Value of an operand that Perl handles as an integer.
    pub fn integer(&self) -> Option<i128> {
        let float = |x: f64| (x.trunc() == x && x.abs() < EXACT).then_some(x as i128);
        match self {
            Self::Undef | Self::False => Some(0),
            Self::Integer(number) => Some(*number),
            Self::Number(number) => float(*number),
            Self::Text(text) => {
                let digits = number_prefix(text);
                match digits.parse().map(Self::from_integer) {
                    Ok(Self::Integer(number)) => Some(number),
                    _ => float(leading_number(text)),
                }
            }
        }
    }

    /// Whether the whole text is a number.
    pub fn is_numeric_text(text: &str) -> bool {
        let text = text.trim();
        !text.is_empty() && number_prefix(text) == text
    }

    pub fn number(&self) -> f64 {
        match self {
            Self::Undef | Self::False => 0.0,
            Self::Integer(number) => *number as f64,
            Self::Number(number) => *number,
            Self::Text(text) => leading_number(text),
        }
    }

    pub fn is_true(&self) -> bool {
        match self {
            Self::Undef | Self::False => false,
            Self::Integer(number) => *number != 0,
            Self::Number(number) => *number != 0.0,
            Self::Text(text) => !text.is_empty() && text != "0",
        }
    }

    pub fn is_defined(&self) -> bool {
        *self != Self::Undef
    }

    /// The number, rounded to some significant digits.
    pub fn rounded(&self, digits: usize) -> String {
        significant(self.number(), digits)
    }
}

impl FromSql for Value {
    fn column_result(column: ValueRef<'_>) -> FromSqlResult<Self> {
        Ok(match column {
            ValueRef::Null => Self::Undef,
            // Strategies such as `2` are stored as integers.
            ValueRef::Integer(number) => Self::Integer(number.into()),
            ValueRef::Real(number) => Self::Number(number),
            ValueRef::Text(bytes) | ValueRef::Blob(bytes) => {
                Self::Text(String::from_utf8_lossy(bytes).into_owned())
            }
        })
    }
}

impl From<f64> for Value {
    fn from(number: f64) -> Self {
        Self::Number(number)
    }
}

impl From<bool> for Value {
    fn from(value: bool) -> Self {
        if value { Self::Integer(1) } else { Self::False }
    }
}

impl fmt::Display for Value {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Undef | Self::False => Ok(()),
            Self::Integer(number) => write!(f, "{number}"),
            Self::Number(number) => f.write_str(&format_number(*number)),
            Self::Text(text) => f.write_str(text),
        }
    }
}

/// Number at the beginning of a text, or 0.
fn leading_number(text: &str) -> f64 {
    number_prefix(text).parse().unwrap_or(0.0)
}

/// Longest beginning of a text that is a number, possibly empty.
fn number_prefix(text: &str) -> &str {
    let text = text.trim_start();
    let bytes = text.as_bytes();
    let digits = |mut i: usize| {
        while bytes.get(i).is_some_and(u8::is_ascii_digit) {
            i += 1;
        }
        i
    };
    let start = usize::from(matches!(bytes.first(), Some(b'+' | b'-')));
    for name in ["infinity", "inf", "nan"] {
        let end = start + name.len();
        if text
            .get(start..end)
            .is_some_and(|w| w.eq_ignore_ascii_case(name))
            && !text[end..].starts_with(char::is_alphabetic)
        {
            return &text[..end];
        }
    }
    let mut end = digits(start);
    let mut count = end - start;
    if bytes.get(end) == Some(&b'.') {
        let fraction = digits(end + 1);
        count += fraction - end - 1;
        end = fraction;
    }
    if count == 0 {
        return "";
    }
    if matches!(bytes.get(end), Some(b'e' | b'E')) {
        let sign = usize::from(matches!(bytes.get(end + 1), Some(b'+' | b'-')));
        let exponent = digits(end + 1 + sign);
        if exponent > end + 1 + sign {
            end = exponent;
        }
    }
    &text[..end]
}

/// Formats like Perl, that is C's `%.15g`.
pub(crate) fn format_number(number: f64) -> String {
    significant(number, 15)
}

/// C's `%.*g`.
pub(crate) fn significant(number: f64, digits: usize) -> String {
    let digits = digits.max(1);
    if number == 0.0 {
        return "0".into();
    }
    if number.is_nan() {
        return "NaN".into();
    }
    if number.is_infinite() {
        return if number > 0.0 { "Inf" } else { "-Inf" }.into();
    }
    let scientific = format!("{number:.*e}", digits - 1);
    let (mantissa, exponent) = scientific.split_once('e').unwrap_or((&scientific, "0"));
    let exponent: i64 = exponent.parse().unwrap_or(0);
    let trim = |s: &str| -> String {
        if s.contains('.') {
            s.trim_end_matches('0').trim_end_matches('.').into()
        } else {
            s.into()
        }
    };
    let last = digits as i64 - 1;
    if (-4..=last).contains(&exponent) {
        let decimals = usize::try_from(last - exponent).unwrap_or(0);
        trim(&format!("{number:.decimals$}"))
    } else {
        let sign = if exponent < 0 { '-' } else { '+' };
        format!("{}e{sign}{:02}", trim(mantissa), exponent.abs())
    }
}

/// Precision of the numbers that AMC writes to its databases.
pub(crate) fn stored(number: f64) -> f64 {
    format_number(number).parse().unwrap_or(number)
}

//! Functions that a formula can call.

use super::{
    Failure::{Invalid, Unsupported},
    Result, TWO_POW_64,
    format::format,
};
use crate::value::{Value, format_number};

/// Functions available in formulas: some of Perl's, and AMC's own.
#[derive(Clone, Copy)]
pub(super) enum Function {
    /// Perl function with one argument.
    Builtin(fn(f64) -> Result<f64>),
    Integer,
    Absolute,
    /// Perl function that changes a text.
    Change(fn(&str) -> String),
    Length,
    Defined,
    ArcTangent,
    Format,
    Join,
    Part,
    Position,
    Min,
    Max,
    Round,
    RoundNear,
    RoundDifference,
    ValueDifference,
}

impl Function {
    pub fn find(name: &str) -> Option<Self> {
        Some(match name {
            "int" => Self::Integer,
            "abs" => Self::Absolute,
            "sqrt" => Self::Builtin(|x| {
                if x < 0.0 {
                    Err(Invalid("square root of a negative number".into()))
                } else {
                    Ok(x.sqrt())
                }
            }),
            "log" => Self::Builtin(|x| {
                if x <= 0.0 {
                    Err(Invalid("logarithm of a nonpositive number".into()))
                } else {
                    Ok(x.ln())
                }
            }),
            "exp" => Self::Builtin(|x| Ok(x.exp())),
            "sin" => Self::Builtin(|x| Ok(x.sin())),
            "cos" => Self::Builtin(|x| Ok(x.cos())),
            "lc" => Self::Change(str::to_lowercase),
            "uc" => Self::Change(str::to_uppercase),
            "lcfirst" => Self::Change(|text| change_first(text, |c| c.to_lowercase().collect())),
            "ucfirst" => Self::Change(|text| change_first(text, |c| c.to_uppercase().collect())),
            "length" => Self::Length,
            "defined" => Self::Defined,
            "atan2" => Self::ArcTangent,
            "sprintf" => Self::Format,
            "join" => Self::Join,
            "substr" => Self::Part,
            "index" => Self::Position,
            "min" => Self::Min,
            "max" => Self::Max,
            "amcround" => Self::Round,
            "amcroundnear" => Self::RoundNear,
            "amcrounddiff" => Self::RoundDifference,
            "amcvdifference" => Self::ValueDifference,
            _ => return None,
        })
    }

    /// Whether Perl computes the function in advance if its arguments are constant.
    pub fn is_builtin(self) -> bool {
        self.has_one_argument() && !matches!(self, Self::Defined)
            || matches!(self, Self::ArcTangent | Self::Format)
    }

    pub fn has_one_argument(self) -> bool {
        matches!(
            self,
            Self::Builtin(_) | Self::Integer | Self::Absolute | Self::Defined
        ) || self.reads_texts()
    }

    /// Whether the argument is a text, that does not need to be a number.
    pub fn reads_texts(self) -> bool {
        matches!(self, Self::Change(_) | Self::Length)
    }

    /// Number of arguments, from the first one, that cannot be several values.
    pub fn scalar_arguments(self) -> usize {
        match self {
            Self::Join => 1,
            Self::Min
            | Self::Max
            | Self::Round
            | Self::RoundNear
            | Self::RoundDifference
            | Self::ValueDifference => 0,
            _ => usize::MAX,
        }
    }

    /// Fewest and most arguments of the functions of Perl that have several ones.
    fn count(self) -> (usize, usize) {
        match self {
            Self::ArcTangent => (2, 2),
            Self::Part | Self::Position => (2, 3),
            Self::Format | Self::Join => (1, usize::MAX),
            _ => (0, usize::MAX),
        }
    }

    pub fn call(self, name: &str, arguments: &[Value]) -> Result<Value> {
        let number = |i: usize| arguments.get(i).map_or(0.0, Value::number);
        if self.has_one_argument() && arguments.len() != 1 {
            return Err(Unsupported(format!("{name} without argument")));
        }
        let (fewest, most) = self.count();
        if arguments.len() < fewest {
            return Err(Invalid(format!("not enough arguments for {name}")));
        }
        if arguments.len() > most {
            // `substr` can also change a text.
            return Err(Unsupported(format!(
                "{name} with {} arguments",
                arguments.len()
            )));
        }
        let texts = || arguments.iter().map(Value::to_string).collect::<Vec<_>>();
        Ok(match self {
            Self::Builtin(function) => function(number(0))?.into(),
            Self::Integer => truncate(&arguments[0]),
            Self::Absolute => match arguments[0].integer() {
                Some(integer) => Value::from_integer(integer.abs()),
                None => number(0).abs().into(),
            },
            Self::Change(change) => Value::Text(change(&arguments[0].to_string())),
            Self::Length if !arguments[0].is_defined() => Value::Undef,
            Self::Length => position(texts()[0].chars().count()),
            Self::Defined => arguments[0].is_defined().into(),
            Self::ArcTangent => number(0).atan2(number(1)).into(),
            Self::Format => Value::Text(format(&texts()[0], &arguments[1..])?),
            Self::Join => {
                let texts = texts();
                Value::Text(texts[1..].join(&texts[0]))
            }
            Self::Part => part(&texts()[0], number(1), arguments.get(2).map(Value::number)),
            Self::Position => {
                let texts = texts();
                let start = number(2).max(0.0) as usize;
                find(&texts[0], &texts[1], start).map_or(Value::Integer(-1), position)
            }
            Self::Min => best(arguments, |a, b| a < b),
            Self::Max => best(arguments, |a, b| a > b),
            Self::Round => {
                let rounded = round(number(0), number(1));
                Value::Text(if rounded.is_finite() {
                    format!("{rounded:.0}")
                } else {
                    format_number(rounded)
                })
            }
            Self::RoundNear => whole(round_near(number(0), number(1))),
            Self::RoundDifference => whole(round_difference(number(0), number(1), number(2))),
            Self::ValueDifference => {
                whole(value_difference(number(0), number(1), number(2), number(3)))
            }
        })
    }
}

fn position(position: usize) -> Value {
    Value::Integer(position as i128)
}

fn change_first(text: &str, change: fn(char) -> String) -> String {
    let mut characters = text.chars();
    let first = characters.next().map(change).unwrap_or_default();
    first + characters.as_str()
}

/// Part of a text, from a character that is counted from the end if it is negative.
/// A negative length is that of the end to leave out.
fn part(text: &str, start: f64, length: Option<f64>) -> Value {
    let characters: Vec<char> = text.chars().collect();
    let count = characters.len() as i64;
    let from = |place: f64| {
        let place = place as i64;
        if place < 0 {
            place.saturating_add(count)
        } else {
            place
        }
    };
    let start = from(start);
    let end = match length {
        None => count,
        Some(length) if length as i64 >= 0 => start.saturating_add(length as i64),
        Some(length) => from(length),
    };
    if start > count || (start < 0 && end < 0) {
        return Value::Undef;
    }
    let start = start.max(0);
    let end = end.clamp(start, count);
    Value::Text(characters[start as usize..end as usize].iter().collect())
}

/// Place of the first character of a text in another one.
fn find(text: &str, searched: &str, start: usize) -> Option<usize> {
    let count = text.chars().count();
    let offset = |i: usize| {
        text.char_indices()
            .nth(i)
            .map_or(text.len(), |(offset, _)| offset)
    };
    let start = start.min(count);
    let from = offset(start);
    let found = text[from..].find(searched)?;
    Some(start + text[from..from + found].chars().count())
}

fn truncate(value: &Value) -> Value {
    if let Some(integer) = value.integer() {
        return Value::from_integer(integer);
    }
    let number = value.number().trunc();
    if number.abs() < TWO_POW_64 {
        Value::from_integer(number as i128)
    } else {
        number.into()
    }
}

/// Functions of AMC that return integers.
fn whole(number: f64) -> Value {
    truncate(&number.into())
}

/// First of the best values, not converted to a number.
fn best(values: &[Value], better: fn(f64, f64) -> bool) -> Value {
    let mut values = values.iter();
    let first = values.next().unwrap_or(&Value::Undef);
    values
        .fold(first, |best, value| {
            if better(value.number(), best.number()) {
                value
            } else {
                best
            }
        })
        .clone()
}

// The functions below follow those of AMC::ScoringEnv.

/// Differs from `f64::max` if `b` is not a number.
fn highest(a: f64, b: f64) -> f64 {
    if b > a { b } else { a }
}

fn round(x: f64, digits: f64) -> f64 {
    (x * 10f64.powf(digits)).round_ties_even()
}

fn round_near(x: f64, digits: f64) -> f64 {
    let x = x * 10f64.powf(digits);
    ((x + 0.01).round_ties_even() - (x - 0.01).round_ties_even()).abs()
}

fn round_difference(target: f64, x: f64, digits: f64) -> f64 {
    let difference = (round(target, digits) - round(x, digits)).abs();
    let tolerance = highest(round_near(target, digits), round_near(x, digits));
    highest(0.0, difference - tolerance)
}

fn value_difference(target: f64, x: f64, digits: f64, exponent_digits: f64) -> f64 {
    if exponent_digits <= 0.0 {
        return round_difference(target, x, digits);
    }
    let scientific = format!("{target:.12e}");
    let (mantissa, exponent) = scientific.split_once('e').unwrap_or((&scientific, "0"));
    let mut mantissa: f64 = mantissa.parse().unwrap_or(0.0);
    let mut exponent: f64 = exponent.parse().unwrap_or(0.0);
    if round(mantissa.abs(), digits) >= 10f64.powf(digits + 1.0) {
        exponent += 1.0;
        mantissa /= 10.0;
    }
    round_difference(mantissa, x * 10f64.powf(-exponent), digits)
}

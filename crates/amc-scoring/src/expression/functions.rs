//! Functions that a formula can call.

use super::{
    Failure::{Invalid, Unsupported},
    Result, TWO_POW_64,
};
use crate::value::{Value, format_number};

/// Functions available in formulas: some of Perl's, and AMC's own.
#[derive(Clone, Copy)]
pub(super) enum Function {
    /// Perl function with one argument.
    Builtin(fn(f64) -> Result<f64>),
    Integer,
    Absolute,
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
            "min" => Self::Min,
            "max" => Self::Max,
            "amcround" => Self::Round,
            "amcroundnear" => Self::RoundNear,
            "amcrounddiff" => Self::RoundDifference,
            "amcvdifference" => Self::ValueDifference,
            _ => return None,
        })
    }

    pub fn is_builtin(self) -> bool {
        matches!(self, Self::Builtin(_) | Self::Integer | Self::Absolute)
    }

    pub fn call(self, name: &str, arguments: &[Value]) -> Result<Value> {
        let number = |i: usize| arguments.get(i).map_or(0.0, Value::number);
        if self.is_builtin() && arguments.len() != 1 {
            return Err(Unsupported(format!("{name} without argument")));
        }
        Ok(match self {
            Self::Builtin(function) => function(number(0))?.into(),
            Self::Integer => truncate(&arguments[0]),
            Self::Absolute => match arguments[0].integer() {
                Some(integer) => Value::from_integer(integer.abs()),
                None => number(0).abs().into(),
            },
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

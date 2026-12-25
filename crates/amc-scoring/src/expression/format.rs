//! `sprintf` of Perl.

use super::{Failure::Unsupported, Result, operators::LONGEST};
use crate::value::{Value, significant};

/// How to write a value.
#[derive(Default)]
struct Style {
    left: bool,
    zeros: bool,
    plus: bool,
    space: bool,
    width: usize,
    precision: Option<usize>,
}

/// Writes values in the places that `%` marks in a text. The missing ones are
/// undefined.
pub(super) fn format(model: &str, values: &[Value]) -> Result<String> {
    let mut result = String::new();
    let mut values = values.iter();
    let mut rest = model;
    while let Some((before, after)) = rest.split_once('%') {
        result.push_str(before);
        if let Some(after) = after.strip_prefix('%') {
            result.push('%');
            rest = after;
            continue;
        }
        let (style, after) = read_style(after)?;
        let mut characters = after.chars();
        let Some(kind) = characters.next() else {
            return Err(Unsupported("% at the end of a format".into()));
        };
        result += &write(kind, &style, values.next().unwrap_or(&Value::Undef))?;
        if result.len() > LONGEST {
            return Err(Unsupported("very long text".into()));
        }
        rest = characters.as_str();
    }
    Ok(result + rest)
}

fn read_style(source: &str) -> Result<(Style, &str)> {
    let mut style = Style::default();
    let mut rest = source;
    while let Some(flag) = rest.chars().next().filter(|c| "-0+ ".contains(*c)) {
        match flag {
            '-' => style.left = true,
            '0' => style.zeros = true,
            '+' => style.plus = true,
            _ => style.space = true,
        }
        rest = &rest[1..];
    }
    let number = |text: &str| -> Result<(usize, usize)> {
        let length = text.bytes().take_while(u8::is_ascii_digit).count();
        let number = match &text[..length] {
            "" => 0,
            digits => digits.parse().unwrap_or(usize::MAX),
        };
        if number > 500 {
            return Err(Unsupported("very long number in a format".into()));
        }
        Ok((number, length))
    };
    let (width, length) = number(rest)?;
    style.width = width;
    rest = &rest[length..];
    if let Some(after) = rest.strip_prefix('.') {
        let (precision, length) = number(after)?;
        style.precision = Some(precision);
        rest = &after[length..];
    }
    Ok((style, rest))
}

fn write(kind: char, style: &Style, value: &Value) -> Result<String> {
    let unsupported = || Unsupported(format!("this value with %{kind}"));
    let integer = || {
        let number = value.number();
        let integer = value.integer().unwrap_or(number as i128);
        // Perl gives other numbers to the largest ones.
        let fits = number.is_finite() && i64::try_from(integer).is_ok();
        fits.then_some(integer).ok_or_else(unsupported)
    };
    let positive = || u64::try_from(integer()?).map_err(|_| unsupported());
    let float = || {
        let number = value.number();
        number.is_finite().then_some(number).ok_or_else(unsupported)
    };
    let digits = |text: String| match style.precision {
        // Without any digit for a zero.
        Some(0) if text == "0" => String::new(),
        Some(precision) => format!("{text:0>precision$}"),
        None => text,
    };
    let precision = style.precision.unwrap_or(6);
    // The sign, or none, then what follows it.
    let (sign, text) = match kind {
        's' => {
            let text = value.to_string();
            let text = match style.precision {
                Some(precision) => text.chars().take(precision).collect(),
                None => text,
            };
            ("", text)
        }
        'd' | 'i' => {
            let integer = integer()?;
            let sign = signed(integer < 0, style);
            (sign, digits(integer.unsigned_abs().to_string()))
        }
        'u' => ("", digits(positive()?.to_string())),
        'x' => ("", digits(format!("{:x}", positive()?))),
        'X' => ("", digits(format!("{:X}", positive()?))),
        'o' => ("", digits(format!("{:o}", positive()?))),
        'b' => ("", digits(format!("{:b}", positive()?))),
        'e' | 'f' | 'g' => {
            let number = float()?;
            let size = number.abs();
            let text = match kind {
                'f' => format!("{size:.precision$}"),
                'g' => significant(size, precision),
                _ => {
                    let text = format!("{size:.precision$e}");
                    let (mantissa, exponent) = text.split_once('e').unwrap_or((&text, "0"));
                    let exponent: i32 = exponent.parse().unwrap_or(0);
                    let sign = if exponent < 0 { '-' } else { '+' };
                    format!("{mantissa}e{sign}{:02}", exponent.abs())
                }
            };
            (signed(number.is_sign_negative(), style), text)
        }
        _ => return Err(Unsupported(format!("%{kind} in a format"))),
    };
    let missing = style
        .width
        .saturating_sub(sign.len() + text.chars().count());
    let is_integer = !matches!(kind, 's' | 'e' | 'f' | 'g');
    Ok(if style.left {
        format!("{sign}{text}{}", " ".repeat(missing))
    } else if style.zeros && !(is_integer && style.precision.is_some()) {
        format!("{sign}{}{text}", "0".repeat(missing))
    } else {
        format!("{}{sign}{text}", " ".repeat(missing))
    })
}

fn signed(is_negative: bool, style: &Style) -> &'static str {
    match style {
        _ if is_negative => "-",
        Style { plus: true, .. } => "+",
        Style { space: true, .. } => " ",
        _ => "",
    }
}

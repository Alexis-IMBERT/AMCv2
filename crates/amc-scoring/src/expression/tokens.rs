//! Splits a formula into tokens.

use super::{
    Failure::{Invalid, Unsupported},
    Result,
};
use crate::value::Value;

#[derive(Debug, Clone, PartialEq)]
pub(super) enum Token {
    Value(Value),
    /// Only decimal digits, without leading zero.
    Digits(Value),
    Name(String),
    Operator(&'static str),
}

/// Longest operators first. The second list is known, but not supported.
const OPERATORS: [&str; 25] = [
    "<=>", "**", "&&", "||", "//", "==", "!=", "<=", ">=", "++", "--", "+", "-", "*", "/", "%",
    ".", "<", ">", "!", "?", ":", "(", ")", ",",
];
const UNSUPPORTED_OPERATORS: [&str; 14] = [
    "...", "..", "<<", ">>", "=~", "!~", "->", "=>", "::", "**=", "||=", "&&=", "//=", "$",
];
const ASSIGNMENTS: [&str; 7] = ["+=", "-=", "*=", "/=", "%=", ".=", "="];

const WORD_OPERATORS: [&str; 12] = [
    "eq", "ne", "lt", "gt", "le", "ge", "cmp", "and", "or", "not", "xor", "x",
];

/// Perl words that are neither variables nor unknown functions.
const PERL_WORDS: &str = " abs atan2 bless caller chomp chop chr cmp cos crypt defined delete die \
    do each else elsif eval exists exit exp eq for foreach ge gmtime goto grep gt hex if index int \
    join keys last lc lcfirst le length local localtime log lt m map my ne next no not oct or ord \
    our pack pop pos print printf push q qq qr qw qx quotemeta rand redo ref require return reverse \
    rindex s say scalar shift sin sleep sort splice split sprintf sqrt srand state sub substr system \
    time times tr uc ucfirst undef unless unpack unshift until use values wait wantarray warn while \
    x xor y and __FILE__ __LINE__ __PACKAGE__ __SUB__ __DATA__ __END__ ";

pub(super) fn is_word_operator(name: &str) -> bool {
    WORD_OPERATORS.contains(&name)
}

pub(super) fn is_perl_word(name: &str) -> bool {
    PERL_WORDS.split_whitespace().any(|word| word == name)
}

pub(super) fn tokenize(source: &str) -> Result<Vec<Token>> {
    let mut tokens = Vec::new();
    let mut rest = source;
    loop {
        rest = rest.trim_start();
        let Some(first) = rest.chars().next() else {
            return Ok(tokens);
        };
        // Perl reads `1 .5` as a concatenation, but `+ .5` as a number.
        let after_operand = match tokens.last() {
            Some(Token::Name(name)) => name != "undef" && !is_word_operator(name),
            Some(Token::Operator(operator)) => *operator == ")",
            Some(_) => true,
            None => false,
        };
        let decimal =
            first == '.' && !after_operand && rest[1..].starts_with(|c: char| c.is_ascii_digit());
        if first.is_ascii_digit() || decimal {
            let (number, length) = read_number(rest)?;
            let digits =
                rest[..length].bytes().all(|b| b.is_ascii_digit()) && (length == 1 || first != '0');
            tokens.push(if digits {
                Token::Digits(number)
            } else {
                Token::Value(number)
            });
            rest = &rest[length..];
        } else if first == ';'
            && rest
                .trim_end_matches([';', ' ', '\t', '\r', '\n'])
                .is_empty()
        {
            return Ok(tokens);
        } else if first == 'x'
            && after_operand
            && rest[1..].starts_with(|c: char| c.is_ascii_digit())
        {
            // `3x2` is `3 x 2`.
            tokens.push(Token::Name("x".into()));
            rest = &rest[1..];
        } else if first.is_alphabetic() || first == '_' {
            let end = rest
                .find(|c: char| !c.is_alphanumeric() && c != '_')
                .unwrap_or(rest.len());
            tokens.push(Token::Name(rest[..end].into()));
            rest = &rest[end..];
        } else if first == '\'' || first == '"' {
            let (text, length) = read_text(rest, first)?;
            tokens.push(Token::Value(Value::Text(text)));
            rest = &rest[length..];
        } else {
            let starts =
                |list: &[&'static str]| list.iter().copied().find(|op| rest.starts_with(op));
            if let Some(operator) = starts(&UNSUPPORTED_OPERATORS) {
                return Err(Unsupported(format!("operator {operator}")));
            }
            if let Some(operator) = starts(&OPERATORS) {
                // `+=` and the like start with a known operator.
                if starts(&ASSIGNMENTS).is_some_and(|a| a.len() > operator.len()) {
                    return Err(Invalid("assignment to a constant".into()));
                }
                tokens.push(Token::Operator(operator));
                rest = &rest[operator.len()..];
            } else if first == '=' {
                return Err(Invalid("assignment to a constant".into()));
            } else {
                return Err(Unsupported(format!("character {first:?}")));
            }
        }
    }
}

fn read_number(source: &str) -> Result<(Value, usize)> {
    let bytes = source.as_bytes();
    let digits = |mut i: usize| {
        while bytes
            .get(i)
            .is_some_and(|b| b.is_ascii_digit() || *b == b'_')
        {
            i += 1;
        }
        i
    };
    let mut end = digits(0);
    if bytes[0] == b'0' && end > 1 {
        // Perl reads a leading zero as octal.
        return i128::from_str_radix(&source[..end].replace('_', ""), 8)
            .map(|value| (Value::from_integer(value), end))
            .map_err(|_| Invalid(format!("illegal octal number {}", &source[..end])));
    }
    if bytes[0] == b'0' && matches!(bytes.get(1), Some(b'x' | b'X' | b'b' | b'B' | b'o')) {
        return Err(Unsupported("number in another base".into()));
    }
    let decimal = |text: &str| text.replace('_', "");
    let integer = decimal(&source[..end]).parse().map(Value::from_integer);
    let integer_end = end;
    if bytes.get(end) == Some(&b'.') && bytes.get(end + 1) != Some(&b'.') {
        let fraction = digits(end + 1);
        if bytes.get(fraction) == Some(&b'.')
            && bytes.get(fraction + 1).is_some_and(u8::is_ascii_digit)
        {
            return Err(Unsupported("version number".into()));
        }
        end = fraction;
    }
    if matches!(bytes.get(end), Some(b'e' | b'E')) {
        let sign = usize::from(matches!(bytes.get(end + 1), Some(b'+' | b'-')));
        let exponent = digits(end + 1 + sign);
        if exponent > end + 1 + sign {
            end = exponent;
        }
    }
    if end == integer_end
        && let Ok(integer) = integer
    {
        return Ok((integer, end));
    }
    let number: f64 = decimal(&source[..end])
        .parse()
        .map_err(|_| Unsupported(format!("number {}", &source[..end])))?;
    Ok((number.into(), end))
}

fn read_text(source: &str, quote: char) -> Result<(String, usize)> {
    let mut text = String::new();
    let mut characters = source.char_indices().skip(1);
    while let Some((i, c)) = characters.next() {
        match c {
            _ if c == quote => return Ok((text, i + 1)),
            '\\' if quote == '"' => match characters.next() {
                Some((_, 'n')) => text.push('\n'),
                Some((_, 't')) => text.push('\t'),
                Some((_, c)) if c.is_ascii_punctuation() => text.push(c),
                Some((_, c)) => return Err(Unsupported(format!("\\{c} in a text"))),
                None => break,
            },
            '$' | '@' if quote == '"' => {
                return Err(Unsupported(format!("character {c:?} in a text")));
            }
            '\\' => match characters.next() {
                Some((_, c @ ('\\' | '\''))) => text.push(c),
                Some((_, c)) => text.extend(['\\', c]),
                None => break,
            },
            _ => text.push(c),
        }
    }
    Err(Invalid("unterminated text".into()))
}

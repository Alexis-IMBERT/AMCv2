//! Pieces of Typst source.

use super::*;

/// Removes the braces around a whole value.
pub fn unbrace(tokens: Vec<Token>) -> Vec<Token> {
    let mut reader = Reader::default();
    reader.push(tokens.clone());
    let inside = reader.braced();
    reader.skip_blank();
    match inside {
        Some(inside) if reader.is_empty() => inside,
        _ => tokens,
    }
}

pub fn plain(value: &Option<Vec<Token>>) -> String {
    value
        .as_ref()
        .map(|v| lex::source(v).trim().to_owned())
        .unwrap_or_default()
}

pub fn boolean(text: &str) -> bool {
    text != "false"
}

/// A number as Typst reads it, or a text if it would lose digits.
pub fn number(text: &str) -> String {
    let text = text.trim().trim_start_matches('+');
    let digits = text.trim_start_matches('-');
    let is_number = !digits.is_empty()
        && digits.len() < 15
        && digits.chars().all(|c| c.is_ascii_digit() || c == '.')
        && digits.chars().filter(|c| *c == '.').count() <= 1
        && !digits.starts_with('.');
    if is_number {
        text.to_owned()
    } else {
        string(text)
    }
}

pub fn string(text: &str) -> String {
    format!(
        "\"{}\"",
        text.trim()
            .replace('\\', "\\\\")
            .replace('"', "\\\"")
            .replace('\n', " ")
    )
}

pub fn raw(text: &str) -> String {
    if text.contains('`') || text.is_empty() {
        return format!("#raw({})", string(text));
    }
    format!("`{text}`")
}

/// Arguments of a call: options on the first line, then the answers.
pub fn arguments(options: &[String], answers: &[String]) -> String {
    let mut out = options.join(", ");
    if answers.is_empty() {
        return out;
    }
    if !out.is_empty() {
        out.push(',');
    }
    for answer in answers {
        let comma = if answer.starts_with("//") { "" } else { "," };
        out += &format!("\n{}{comma}", indent(answer));
    }
    out + "\n"
}

pub fn minipage(width: &str, position: &str, inside: &str) -> String {
    let position = match position {
        "t" => ", align: top",
        "b" => ", align: bottom",
        _ => "",
    };
    format!("minipage({width}{position}){}", content(inside))
}

/// A frame, around a paragraph or a text.
pub fn frame(inside: &str) -> String {
    let inside = inside.trim();
    if let Some(rest) = inside.strip_prefix("#minipage(")
        && let Some((options, body)) = rest.split_once(')')
        && is_one_block(body)
    {
        return format!("minipage({options}, frame: true){body}");
    }
    format!("frame{}", content(inside))
}

/// Whether this is a single `[…]`.
pub fn is_one_block(text: &str) -> bool {
    let mut depth = 0;
    let mut escaped = false;
    for (i, c) in text.char_indices() {
        match c {
            '[' if !escaped => depth += 1,
            ']' if !escaped => depth -= 1,
            _ => {}
        }
        escaped = c == '\\' && !escaped;
        if depth == 0 {
            return i + 1 == text.len();
        }
    }
    false
}

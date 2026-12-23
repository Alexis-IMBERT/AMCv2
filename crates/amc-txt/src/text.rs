//! Translates the texts of a source.

use std::sync::LazyLock;

use regex::Regex;

use crate::{parse::Names, values::is_true};

/// Part of a text.
enum Part {
    /// Text that may still have marks of AMC-TXT.
    Text(String),
    Latex(String),
}

/// Translates texts, and collects what the start of the LaTeX file must have.
pub struct Translator {
    /// Whether the texts are written in LaTeX, except for the marks.
    pub plain_latex: bool,
    /// Kinds of marks that the source does not want.
    pub disabled: String,
    /// Definitions of the verbatim texts.
    pub definitions: Vec<String>,
}

static IMAGE: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"!(?:\{([^!\s]+)\})?(?:\[([^!\s]+)\])?([^!\s]+)!").expect("valid")
});
static CENTER: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"\bcenter\b").expect("valid"));

impl Translator {
    pub fn translate(&mut self, text: &str, names: &mut Names) -> String {
        let mut parts = vec![Part::Text(text.trim().to_owned())];
        if self.is_enabled("verbatim") {
            parts = split(parts, |text| {
                let (range, content) = tag(text, "verbatim")?;
                Some((range, self.verbatim(content, names)))
            });
        }
        if self.is_enabled("latex") {
            parts = split(parts, |text| {
                tag(text, "latex").map(|(range, content)| (range, content.to_owned()))
            });
        }
        if self.is_enabled("local_latex") {
            parts = split(parts, local_latex);
        }
        if self.is_enabled("images") {
            parts = split(parts, image);
        }
        if self.is_enabled("embf") {
            for (mark, command) in [
                ("_", "textit"),
                ("*", "textbf"),
                ("/", "underline"),
                ("|", "texttt"),
            ] {
                parts = split(parts, |text| bracket(text, mark, command));
            }
        }
        if self.is_enabled("title") {
            parts = split(parts, |text| bracket(text, "==", "AMCmakeTitle"));
        }
        let escapes = self.is_enabled("text") && !self.plain_latex;
        parts
            .into_iter()
            .map(|part| match part {
                Part::Text(text) if escapes => escape(&text),
                Part::Text(text) | Part::Latex(text) => text,
            })
            .collect()
    }

    fn is_enabled(&self, kind: &str) -> bool {
        // `local_latex` is one word, different from `latex`.
        let mut words = self
            .disabled
            .split(|c: char| !(c.is_alphanumeric() || c == '_'));
        !words.any(|word| word == kind)
    }

    fn verbatim(&mut self, text: &str, names: &mut Names) -> String {
        let name = names.next();
        let start = if text.starts_with('\n') { "" } else { "\n" };
        let end = if text.len() > 1 && text.ends_with('\n') || start.is_empty() && text == "\n" {
            ""
        } else {
            "\n"
        };
        self.definitions.push(format!(
            "\\begin{{SaveVerbatim}}{{AMCverb{name}}}{start}{text}{end}\\end{{SaveVerbatim}}"
        ));
        format!("\\UseVerbatim{{AMCverb{name}}}")
    }
}

type Found = (std::ops::Range<usize>, String);

/// Replaces parts of the texts by LaTeX code, from left to right.
fn split(parts: Vec<Part>, mut find: impl FnMut(&str) -> Option<Found>) -> Vec<Part> {
    let mut result = Vec::new();
    for part in parts {
        let Part::Text(text) = part else {
            result.push(part);
            continue;
        };
        let mut rest = text.as_str();
        while let Some((range, latex)) = find(rest) {
            result.push(Part::Text(rest[..range.start].to_owned()));
            result.push(Part::Latex(latex));
            rest = &rest[range.end..];
        }
        result.push(Part::Text(rest.to_owned()));
    }
    result
}

/// Finds `[name]…[/name]`.
fn tag<'a>(text: &'a str, name: &str) -> Option<(std::ops::Range<usize>, &'a str)> {
    let (open, close) = (format!("[{name}]"), format!("[/{name}]"));
    let start = text.find(&open)?;
    let content = &text[start + open.len()..];
    let length = content.find(&close)?;
    let end = start + open.len() + length + close.len();
    Some((start..end, &content[..length]))
}

/// Finds `[[…]]`, on one line.
fn local_latex(text: &str) -> Option<Found> {
    let mut from = 0;
    while let Some(start) = text[from..].find("[[").map(|start| from + start) {
        let content = &text[start + 2..];
        if let Some(length) = content.find("]]")
            && length > 0
            && !content[..length].contains('\n')
        {
            let end = start + 2 + length + 2;
            return Some((start..end, content[..length].to_owned()));
        }
        from = start + 1;
    }
    None
}

/// Finds `!{options}[options for LaTeX]path!`.
fn image(text: &str) -> Option<Found> {
    let c = IMAGE.captures(text)?;
    let part = |index| c.get(index).map_or("", |part| part.as_str());
    let options = if is_true(part(2)) {
        format!("[{}]", part(2))
    } else {
        String::new()
    };
    let mut latex = format!("\\includegraphics{options}{{{}}}", part(3));
    if CENTER.is_match(part(1)) {
        latex = format!("\\begin{{center}}{latex}\\end{{center}}");
    }
    Some((c.get_match().range(), latex))
}

/// Finds one end of `[mark … mark]`.
fn bracket(text: &str, mark: &str, command: &str) -> Option<Found> {
    let (open, close) = (format!("[{mark}"), format!("{mark}]"));
    let (start, latex) = match (text.find(&open), text.find(&close)) {
        (Some(open), Some(close)) if close < open => (close, "}".to_owned()),
        (Some(open), _) => (open, format!("\\{command}{{")),
        (None, Some(close)) => (close, "}".to_owned()),
        (None, None) => return None,
    };
    Some((start..start + open.len(), latex))
}

fn escape(text: &str) -> String {
    let mut latex = String::with_capacity(text.len());
    for c in text.chars() {
        match c {
            '\\' => latex.push_str(r"\(\backslash\)"),
            '~' => latex.push_str(r"\(\sim\)"),
            '*' => latex.push_str(r"\(\ast\)"),
            '&' | '{' | '}' | '#' | '_' | '%' => latex.extend(['\\', c]),
            '-' => latex.push_str("-{}"),
            '$' => latex.push_str(r"\textdollar{}"),
            '^' => latex.push_str(r"\textasciicircum{}"),
            _ => latex.push(c),
        }
    }
    latex
}

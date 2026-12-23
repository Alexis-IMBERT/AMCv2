//! Values of options, understood as Perl does.

use std::collections::HashMap;

/// Whether Perl takes a text as true.
pub fn is_true(text: &str) -> bool {
    !matches!(text, "" | "0")
}

/// Number at the start of a text, or 0.
pub fn number(text: &str) -> f64 {
    let text = text.trim_start();
    let mut number = 0.0;
    for (end, _) in text.char_indices().skip(1).chain([(text.len(), ' ')]) {
        let start = &text[..end];
        if !start.contains(|c: char| !c.is_ascii_digit() && !"+-.eE".contains(c))
            && let Ok(value) = start.parse()
        {
            number = value;
        }
    }
    number
}

/// Options given by the source.
#[derive(Debug, Clone, Default)]
pub struct Values(HashMap<String, String>);

impl Values {
    /// Reads `name=value,name`.
    pub fn parse(text: Option<&str>) -> Self {
        let mut values = Self::default();
        for option in text.unwrap_or_default().split(',') {
            match option.split_once('=') {
                Some((name, value)) if !name.is_empty() => values.set(name, value),
                _ => values.set(option, "1"),
            }
        }
        values
    }

    pub fn get(&self, name: &str) -> Option<&str> {
        self.0.get(name).map(String::as_str)
    }

    /// Value of an option, empty by default.
    pub fn text(&self, name: &str) -> &str {
        self.get(name).unwrap_or_default()
    }

    pub fn is_true(&self, name: &str) -> bool {
        is_true(self.text(name))
    }

    pub fn has_columns(&self) -> bool {
        number(self.text("columns")) > 1.0
    }

    pub fn set(&mut self, name: &str, value: &str) {
        self.0.insert(name.to_owned(), value.to_owned());
    }

    pub fn set_default(&mut self, name: &str, value: &str) {
        if !self.0.contains_key(name) {
            self.set(name, value);
        }
    }

    pub fn take(&mut self, name: &str) -> Option<String> {
        self.0.remove(name)
    }

    /// Text that the next lines of the source may complete.
    pub fn text_mut(&mut self, name: &str) -> &mut String {
        self.0.entry(name.to_owned()).or_default()
    }
}

/// Replaces the usual names of the false value by `0`.
pub fn boolean(text: &str) -> &str {
    let name = text.trim().to_lowercase();
    if matches!(name.as_str(), "no" | "false" | "0") {
        "0"
    } else {
        text
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_numbers_as_perl() {
        for (text, expected) in [
            ("", 0.0),
            ("8", 8.0),
            (" 2 columns", 2.0),
            ("1.5e1x", 15.0),
            ("-3-", -3.0),
            (".5", 0.5),
            ("inf", 0.0),
            ("é", 0.0),
        ] {
            assert_eq!(number(text), expected, "{text:?}");
        }
    }
}

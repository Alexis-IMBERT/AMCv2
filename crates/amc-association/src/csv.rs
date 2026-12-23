//! Fields separated by a character, read as AMC does.

use crate::{Error, Result};

const SEPARATORS: [char; 4] = [':', ',', ';', '\t'];

/// The separator that is the most frequent in the first line.
pub fn separator(text: &str) -> char {
    let line = text.lines().next().unwrap_or_default();
    let mut best = (SEPARATORS[0], 0);
    for separator in SEPARATORS {
        let count = line.matches(separator).count();
        if count > best.1 {
            best = (separator, count);
        }
    }
    best.0
}

/// Rows of a text. Spaces around the fields are removed, except inside quotes.
///
/// `first_line` is the number of the first line, for the messages.
pub fn rows(text: &str, separator: char, first_line: usize) -> Result<Vec<Vec<String>>> {
    let mut reader = Reader {
        rest: text,
        separator,
        line: first_line,
    };
    let mut rows = Vec::new();
    while !reader.rest.is_empty() {
        rows.push(reader.row()?);
    }
    Ok(rows)
}

struct Reader<'a> {
    rest: &'a str,
    separator: char,
    line: usize,
}

impl Reader<'_> {
    fn row(&mut self) -> Result<Vec<String>> {
        let mut fields = Vec::new();
        loop {
            self.skip_blanks();
            fields.push(if self.accept('"') {
                self.quoted()?
            } else {
                self.plain()?
            });
            if !self.accept(self.separator) {
                self.end_line();
                return Ok(fields);
            }
        }
    }

    fn plain(&mut self) -> Result<String> {
        let ends = [self.separator, '"', '\r', '\n'];
        let end = self.rest.find(ends).unwrap_or(self.rest.len());
        let (field, rest) = self.rest.split_at(end);
        self.rest = rest;
        if rest.starts_with('"') {
            return Err(self.mistake("a quote inside a field that does not start with a quote"));
        }
        Ok(field.trim_end_matches([' ', '\t']).to_owned())
    }

    /// Field after its first quote. Two quotes stand for one.
    fn quoted(&mut self) -> Result<String> {
        let start = self.line;
        let mut field = String::new();
        loop {
            let Some((text, rest)) = self.rest.split_once('"') else {
                self.line = start;
                return Err(self.mistake("a quote that is never closed"));
            };
            field += text;
            self.line += text.matches('\n').count();
            self.rest = rest;
            self.skip_blanks();
            if self.accept('"') {
                field.push('"');
            } else if self.rest.is_empty() || self.rest.starts_with([self.separator, '\r', '\n']) {
                return Ok(field);
            } else {
                return Err(self.mistake("text after a closing quote"));
            }
        }
    }

    fn skip_blanks(&mut self) {
        let separator = self.separator;
        let blank = |c| matches!(c, ' ' | '\t') && c != separator;
        self.rest = self.rest.trim_start_matches(blank);
    }

    fn accept(&mut self, character: char) -> bool {
        let rest = self.rest.strip_prefix(character);
        self.rest = rest.unwrap_or(self.rest);
        rest.is_some()
    }

    fn end_line(&mut self) {
        let carriage_return = self.accept('\r');
        if self.accept('\n') || carriage_return {
            self.line += 1;
        }
    }

    fn mistake(&self, reason: &'static str) -> Error {
        Error::List {
            line: self.line,
            reason,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn fields(text: &str) -> Vec<Vec<String>> {
        rows(text, separator(text), 1).unwrap()
    }

    #[test]
    fn finds_the_separator() {
        for (line, expected) in [
            ("a;b,c;d", ';'),
            ("a\tb", '\t'),
            ("a", ':'),
            ("a,b;c", ','),
            ("a:b\nc;d;e", ':'),
        ] {
            assert_eq!(separator(line), expected, "{line:?}");
        }
    }

    #[test]
    fn reads_fields() {
        assert_eq!(
            fields("a, b ,\" c \" ,\r\n\"x\"\"y\n,\",z\n\n,"),
            [
                vec!["a", "b", " c ", ""],
                vec!["x\"y\n,", "z"],
                vec![""],
                vec!["", ""],
            ]
        );
        assert_eq!(fields("a\t b\tc\rd"), [vec!["a", "b", "c"], vec!["d"]]);
    }

    #[test]
    fn refuses_misplaced_quotes() {
        for (text, expected) in [("a\nb\"c", 2), ("\"a\nb\"c", 2), ("a\n\"b\nc", 2)] {
            match rows(text, ',', 1) {
                Err(Error::List { line, .. }) => assert_eq!(line, expected, "{text:?}"),
                other => panic!("{text:?}: {other:?}"),
            }
        }
    }
}

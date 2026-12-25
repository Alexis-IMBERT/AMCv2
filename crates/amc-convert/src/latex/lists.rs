//! Lists of the package `datatool`: the rows of a CSV file.

use super::*;

/// Cuts a CSV file, whose values may be in quotes.
fn cut(source: &str, separator: char) -> List {
    let mut rows = vec![vec![String::new()]];
    let mut is_quoted = false;
    let mut chars = source.trim_start_matches('\u{feff}').chars().peekable();
    while let Some(c) = chars.next() {
        let row = rows.last_mut().unwrap();
        let value = row.last_mut().unwrap();
        match c {
            '"' if is_quoted && chars.peek() == Some(&'"') => {
                chars.next();
                value.push('"');
            }
            '"' if is_quoted || value.trim().is_empty() => is_quoted = !is_quoted,
            '\r' if !is_quoted => {}
            '\n' if !is_quoted => rows.push(vec![String::new()]),
            c if c == separator && !is_quoted => row.push(String::new()),
            c => value.push(c),
        }
    }
    rows.retain(|row| row.iter().any(|value| !value.trim().is_empty()));
    rows
}

/// Where a row is in its list.
struct Place {
    /// From 1.
    index: usize,
    is_last: bool,
}

impl Converter<'_> {
    pub(super) fn list_file(&mut self, command: &str) {
        if command == "DTLsetseparator" {
            let separator = lex::source(&self.reader.argument());
            self.list_separator = separator.trim().chars().next().unwrap_or(',');
            return;
        }
        let options = self.reader.optional().map(|o| lex::source(&o));
        let mut options = options.unwrap_or_default();
        let name = if command == "DTLread" {
            String::new()
        } else {
            self.reader.text_argument()
        };
        let file = self.reader.text_argument();
        options.retain(|c| c != ' ');
        let latex = format!("\\{command}[{options}]{{{name}}}{{{file}}}");
        let name = if name.is_empty() {
            let name = options.split("name=").nth(1).unwrap_or_default();
            name.split(',').next().unwrap_or_default().to_owned()
        } else {
            name
        };
        let Some(source) = (self.load)(&file) else {
            return self.note(Reason::File, &latex);
        };
        let mut rows = cut(&source, self.list_separator);
        if command == "DTLloadrawdb" {
            // Its values are not LaTeX.
            for value in rows.iter_mut().flatten() {
                *value = value.chars().fold(String::new(), |out, c| match c {
                    '%' | '$' | '&' | '#' | '_' | '{' | '}' => out + "\\" + &c.to_string(),
                    c => out + &c.to_string(),
                });
            }
        }
        if options.contains("noheader") {
            let headers = options.split("headers={").nth(1);
            let headers = headers.and_then(|h| h.split('}').next()).unwrap_or("");
            let count = rows.first().map_or(0, Vec::len);
            let mut names: Vec<_> = headers.split(',').map(str::to_owned).collect();
            names.resize(count, String::new());
            for (i, name) in names.iter_mut().enumerate() {
                if name.is_empty() {
                    *name = format!("Column{}", i + 1);
                }
            }
            rows.insert(0, names);
        }
        // The values are written in the translation: it does not follow the file.
        self.note(Reason::Changed, &latex);
        self.lists.insert(name, rows);
    }

    /// `\DTLforeach*{list}{\name=Column}{…}`: writes the body for each row.
    pub(super) fn each_row(&mut self, out: &mut Markup) {
        match self.rows_of_list() {
            Ok(tokens) => self.reader.push(tokens),
            Err(latex) => self.lost(&latex, out),
        }
    }

    /// The tokens that `\DTLforeach` makes, or its source if they are not known.
    pub(super) fn rows_of_list(&mut self) -> Result<Vec<Token>, String> {
        self.reader.take_char('*');
        let condition = self.reader.optional();
        let name = self.reader.text_argument();
        let columns = self.reader.argument();
        let body = self.reader.argument();
        let Some(list) = self.lists.get(&name).filter(|_| condition.is_none()) else {
            let condition = condition.map_or(String::new(), |c| format!("[{}]", lex::source(&c)));
            return Err(format!(
                "\\DTLforeach{condition}{{{name}}}{{{}}}{{{}}}",
                lex::source(&columns),
                lex::source(&body)
            ));
        };
        let list = list.clone();
        let Some((header, rows)) = list.split_first() else {
            return Ok(vec![]);
        };
        let columns: Vec<(String, Option<usize>)> = lex::source(&columns)
            .split(',')
            .filter_map(|part| {
                let (command, column) = part.split_once('=')?;
                let column = column.trim().trim_matches(['{', '}']);
                Some((
                    command.trim().trim_start_matches('\\').to_owned(),
                    header.iter().position(|h| h.trim() == column),
                ))
            })
            .collect();
        let line = self.reader.line;
        let mut out = vec![];
        for (i, row) in rows.iter().enumerate() {
            let values: HashMap<_, _> = columns
                .iter()
                .map(|(command, column)| {
                    let value = column.and_then(|c| row.get(c)).map_or("", |v| v.trim());
                    (command.clone(), lex::tokens(value, line, &[]))
                })
                .collect();
            let place = Place {
                index: i + 1,
                is_last: i + 1 == rows.len(),
            };
            out.extend(self.row(body.clone(), &values, &place));
        }
        Ok(out)
    }

    /// Replaces the values of a row, and what depends on its place.
    fn row(
        &mut self,
        body: Vec<Token>,
        values: &HashMap<String, Vec<Token>>,
        place: &Place,
    ) -> Vec<Token> {
        let rest = self.reader.swap(body);
        let mut out = vec![];
        while let Some(tok) = self.reader.peek().cloned() {
            let Tok::Cmd(name) = &tok else {
                self.reader.next();
                let line = self.reader.line;
                out.push(Token { tok, line });
                continue;
            };
            if let Some(value) = values.get(name) {
                self.reader.next();
                out.extend(value.iter().cloned());
                continue;
            }
            // Macros of the source may use the values.
            let is_needed = self.reader.macros.get(name).is_some_and(|found| {
                found.body.iter().any(|t| {
                    matches!(&t.tok, Tok::Cmd(n) if values.contains_key(n) || n.starts_with("DTL"))
                })
            });
            if is_needed && self.reader.expand() {
                continue;
            }
            self.reader.next();
            let line = self.reader.line;
            let is_true = match name.as_str() {
                "DTLiffirstrow" => place.index == 1,
                "DTLiflastrow" => place.is_last,
                "DTLifoddrow" => place.index % 2 == 1,
                "DTLifeq" | "DTLifstringeq" | "DTLifnumeq" => {
                    self.reader.take_char('*');
                    let mut side = || {
                        let tokens = self.reader.argument();
                        lex::source(&self.row(tokens, values, place))
                    };
                    side().trim() == side().trim()
                }
                "DTLcurrentindex" | "theDTLrowi" | "DTLrowi" => {
                    out.extend(lex::tokens(&place.index.to_string(), line, &[]));
                    continue;
                }
                _ => {
                    out.push(Token { tok, line });
                    continue;
                }
            };
            let yes = self.reader.argument();
            let no = self.reader.argument();
            let chosen = if is_true { yes } else { no };
            self.reader.push(chosen);
        }
        self.reader.restore(rest);
        out
    }

    /// `\DTLdisplaydb{list}`: a table.
    pub(super) fn show_list(&mut self, out: &mut Markup) {
        self.reader.optional();
        let name = self.reader.text_argument();
        let Some(list) = self.lists.get(&name).filter(|list| !list.is_empty()) else {
            return self.lost(&format!("\\DTLdisplaydb{{{name}}}"), out);
        };
        let rows: Vec<_> = list
            .iter()
            .enumerate()
            .map(|(i, row)| {
                let cells = row.iter().map(|value| {
                    if i == 0 {
                        format!("\\textbf{{{value}}}")
                    } else {
                        value.clone()
                    }
                });
                cells.collect::<Vec<_>>().join("&")
            })
            .collect();
        let latex = format!(
            "\\begin{{tabular}}{{{}}}{}\\end{{tabular}}",
            "l".repeat(list[0].len()),
            rows.join("\\\\")
        );
        self.reader.push(lex::tokens(&latex, self.reader.line, &[]));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn quotes_keep_the_separators() {
        let rows = cut("a,b\r\n\"1,2\",\"x \"\"y\"\"\"\n\n3,\n", ',');
        assert_eq!(rows, [["a", "b"], ["1,2", "x \"y\""], ["3", ""]]);
    }
}

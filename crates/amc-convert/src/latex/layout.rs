//! Environments, lists and tables.

use super::*;

impl Converter<'_> {
    pub(super) fn environment(&mut self, name: &str, out: &mut Markup) {
        if self.reader.expand_environment(name) {
            return;
        }
        if self.amc_environment(name, out) {
            return;
        }
        let base = name.trim_end_matches('*');
        match base {
            "center" | "flushleft" | "flushright" => {
                let tokens = self.reader.environment_body(name);
                let inside = self.run(tokens);
                let function = match base {
                    "center" => "centered",
                    "flushright" => "centered(to: right)",
                    _ => "centered(to: left)",
                };
                out.block(&format!("{function}{}", content(&inside)));
            }
            "itemize" | "enumerate" | "description" | "compactitem" | "compactenum" | "tasks" => {
                self.list(name, out)
            }
            "quote" | "quotation" | "verse" => {
                let tokens = self.reader.environment_body(name);
                let inside = self.run(tokens);
                out.block(&format!("pad(x: 2.5em, y: 0.8em){}", content(&inside)));
            }
            "minipage" => {
                let position = self
                    .reader
                    .optional()
                    .map(|p| lex::source(&p))
                    .unwrap_or_default();
                self.reader.optional();
                self.reader.optional();
                let width = self.length_argument(name).unwrap_or("100%".into());
                let tokens = self.reader.environment_body(name);
                let questions = self.list_depth;
                self.list_depth += 1;
                let inside = self.run(tokens);
                self.list_depth = questions;
                out.code(&minipage(&width, position.trim(), &inside));
            }
            "multicols" => {
                let count = self.reader.text_argument();
                self.reader.optional();
                let tokens = self.reader.environment_body(name);
                let inside = self.run(tokens);
                // The answers of a question have their own columns.
                let trimmed = inside.trim();
                if trimmed.starts_with(ANSWERS[0])
                    && trimmed.ends_with(ANSWERS[1])
                    && let Some(question) = self.questions.last_mut()
                    && let Some(Answers::Choices { options, .. }) = question.answers.last_mut()
                {
                    options.push(format!("columns: {count}, down: true"));
                    out.line();
                    out.formula(trimmed);
                    return out.line();
                }
                out.block(&format!("balanced({count}){}", content(&inside)));
            }
            "tabular" | "tabularx" | "tabulary" | "longtable" | "supertabular" => {
                self.table(name, out)
            }
            "table" | "figure" | "wrapfigure" => {
                self.reader.optional();
                if name == "wrapfigure" {
                    self.note(Reason::Option, "\\begin{wrapfigure}");
                    self.reader.argument();
                    self.reader.argument();
                }
                let tokens = self.reader.environment_body(name);
                let inside = self.run(tokens);
                out.block(&format!("centered(to: left){}", content(&inside)));
            }
            "equation" | "displaymath" | "align" | "gather" | "eqnarray" | "math" | "multline"
            | "alignat" | "flalign" => {
                let tokens = self.reader.environment_body(name);
                let line = self.reader.line;
                let wrapped = lex::source(&tokens);
                let source = format!("\\begin{{{name}}}{wrapped}\\end{{{name}}}");
                self.show_formula(lex::tokens(&source, line, &[]), base != "math", out);
            }
            "small" | "footnotesize" | "large" | "Large" | "bf" | "it" | "em" | "tt"
            | "itshape" | "bfseries" | "scriptsize" | "normalsize" | "centering" => {
                let tokens = self.reader.environment_body(name);
                let mut all = vec![Token {
                    tok: Tok::Cmd(name.to_owned()),
                    line: self.reader.line,
                }];
                all.extend(tokens);
                let inside = self.run(all);
                out.markup(&inside);
            }
            "document" | "sloppypar" | "samepage" | "landscape" | "spacing" | "titlepage"
            | "abstract" | "otherlanguage" => {
                if base == "spacing" || base == "otherlanguage" {
                    self.reader.argument();
                }
                let tokens = self.reader.environment_body(name);
                let inside = self.run(tokens);
                out.markup(&inside);
            }
            _ => {
                let tokens = self.reader.environment_body(name);
                let figure = self.figure(format!(
                    "\\begin{{{name}}}{}\\end{{{name}}}",
                    lex::source(&tokens)
                ));
                out.markup(&figure);
            }
        }
    }

    pub(super) fn list(&mut self, name: &str, out: &mut Markup) {
        let options = self
            .reader
            .optional()
            .map(|o| lex::source(&o))
            .unwrap_or_default();
        let body = self.reader.environment_body(name);
        // Cuts the body at its own \item.
        let mut items: Vec<Vec<Token>> = vec![];
        let mut depth = 0;
        let mut braces = 0;
        for token in body {
            match &token.tok {
                Tok::Cmd(n) if n == "begin" => depth += 1,
                Tok::Cmd(n) if n == "end" => depth -= 1,
                Tok::Open => braces += 1,
                Tok::Close => braces -= 1,
                Tok::Cmd(n) if n == "item" && depth == 0 && braces == 0 => {
                    items.push(vec![]);
                    continue;
                }
                _ => {}
            }
            if let Some(item) = items.last_mut() {
                item.push(token);
            }
        }
        self.list_depth += 1;
        out.line();
        let mut lines = vec![];
        for item in items {
            let rest = self.reader.swap(item);
            let label = self.reader.optional();
            let inside = self.rest();
            self.reader.restore(rest);
            let inside = inside.trim();
            let label = label.map(|l| self.run(l));
            let text = indent(inside).trim_start().to_owned();
            lines.push(match (&label, name) {
                (Some(label), _) => format!("/ {}: {text}", label.trim()),
                (None, "enumerate" | "compactenum") => format!("+ {text}"),
                (None, "description") => format!("/ : {text}"),
                (None, _) => format!("- {text}"),
            });
        }
        self.list_depth -= 1;
        let pattern = options.split("label=").nth(1).unwrap_or(&options);
        let kind = [
            ("alph", "a"),
            ("Alph", "A"),
            ("roman", "i"),
            ("Roman", "I"),
            ("arabic", "1"),
        ]
        .iter()
        .find(|(n, _)| pattern.contains(&format!("\\{n}*")));
        let list = lines.join("\n");
        match kind {
            Some((n, letter)) if name == "enumerate" => {
                let pattern = pattern
                    .split(',')
                    .next()
                    .unwrap_or("")
                    .trim_matches(['{', '}']);
                let pattern = pattern.replace(&format!("\\{n}*"), letter);
                let is_simple = !pattern.contains('\\');
                let pattern = if is_simple {
                    pattern
                } else {
                    format!("{letter})")
                };
                out.block(&format!(
                    "[\n  #set enum(numbering: {})\n{}\n]",
                    string(&pattern),
                    indent(&list)
                ));
            }
            _ => {
                out.formula(&list);
                out.line();
            }
        }
    }

    pub(super) fn table(&mut self, name: &str, out: &mut Markup) {
        let mut width = None;
        if name != "tabular" && name != "longtable" && name != "supertabular" {
            width = self.length_argument(name);
        }
        self.reader.optional();
        let columns = self.reader.argument();
        let body = self.reader.environment_body(name);
        let latex = format!(
            "\\begin{{{name}}}{{{}}}{}\\end{{{name}}}",
            lex::source(&columns),
            lex::source(&body)
        );
        let Some((widths, aligns, bars)) = self.columns(columns) else {
            let figure = self.figure(latex);
            return out.markup(&figure);
        };
        let mut rows: Vec<Vec<String>> = vec![vec![]];
        let mut lines = vec![];
        let mut cell = vec![];
        let mut depth = 0;
        let mut cells: Vec<Vec<Vec<Token>>> = vec![vec![]];
        for token in body {
            match &token.tok {
                Tok::Open => depth += 1,
                Tok::Close => depth -= 1,
                Tok::Cmd(n) if n == "begin" => depth += 1,
                Tok::Cmd(n) if n == "end" => depth -= 1,
                Tok::Char('&') if depth == 0 => {
                    cells.last_mut().unwrap().push(std::mem::take(&mut cell));
                    continue;
                }
                Tok::Cmd(n) if (n == "\\" || n == "tabularnewline") && depth == 0 => {
                    cells.last_mut().unwrap().push(std::mem::take(&mut cell));
                    cells.push(vec![]);
                    continue;
                }
                _ => {}
            }
            cell.push(token);
        }
        cells.last_mut().unwrap().push(cell);
        for row in cells {
            let index = rows.len() - 1;
            let mut column = 0;
            for cell in row {
                let rest = self.reader.swap(cell);
                loop {
                    self.reader.skip_blank();
                    match self.reader.peek().cloned() {
                        Some(Tok::Cmd(n))
                            if [
                                "hline",
                                "toprule",
                                "midrule",
                                "bottomrule",
                                "endhead",
                                "endfirsthead",
                            ]
                            .contains(&n.as_str()) =>
                        {
                            self.reader.next();
                            if n.ends_with('e') {
                                lines.push((index, None));
                            }
                        }
                        Some(Tok::Cmd(n)) if n == "cline" || n == "cmidrule" => {
                            self.reader.next();
                            lines.push((index, Some(self.reader.text_argument())));
                        }
                        _ => break,
                    }
                }
                if self.reader.is_command("multicolumn") {
                    self.reader.next();
                    let count = self.reader.text_argument();
                    let align = lex::source(&self.reader.argument());
                    let inside = self.argument();
                    let align = align
                        .chars()
                        .find_map(|c| "lcr".find(c))
                        .map_or("center", |i| ["left", "center", "right"][i]);
                    rows[index].push(format!(
                        "table.cell(colspan: {count}, align: {align}){}",
                        content(&inside)
                    ));
                    column += count.parse().unwrap_or(1);
                } else {
                    let inside = self.rest();
                    if !(inside.trim().is_empty()
                        && column == 0
                        && self.reader.is_empty()
                        && widths.len() > 1
                        && rows[index].is_empty())
                        || !inside.trim().is_empty()
                    {
                        rows[index].push(content(&inside));
                    } else {
                        rows[index].push("[]".into());
                    }
                    column += 1;
                }
                self.reader.restore(rest);
            }
            rows.push(vec![]);
        }
        rows.pop();
        // The last line has only the lines that are drawn below the table.
        if rows.last().is_some_and(|row| row.iter().all(|c| c == "[]")) {
            rows.pop();
        }
        let mut arguments = vec![];
        let is_auto = widths.iter().all(|w| w == "auto");
        arguments.push(if is_auto {
            format!("columns: {}", widths.len())
        } else {
            format!("columns: ({},)", widths.join(", "))
        });
        if aligns.iter().any(|a| *a != "left") {
            let is_same = aligns.iter().all(|a| a == &aligns[0]);
            arguments.push(if is_same {
                format!("align: {}", aligns[0])
            } else {
                format!("align: ({},)", aligns.join(", "))
            });
        }
        let all_bars = bars.len() == widths.len() + 1;
        let all_lines =
            (0..=rows.len()).all(|i| lines.iter().any(|(l, part)| *l == i && part.is_none()));
        let mut text = String::new();
        if all_bars && all_lines {
            arguments.push("stroke: 0.4pt".into());
        } else {
            arguments.push("stroke: none".into());
            for bar in &bars {
                text += &format!("  table.vline(x: {bar}, stroke: 0.4pt),\n");
            }
            for (line, part) in &lines {
                let range = part.as_ref().and_then(|p| p.split_once('-')).map_or(
                    String::new(),
                    |(a, b)| {
                        format!(
                            ", start: {}, end: {b}",
                            a.trim().parse::<usize>().unwrap_or(1) - 1
                        )
                    },
                );
                text += &format!("  table.hline(y: {line}{range}, stroke: 0.4pt),\n");
            }
        }
        for row in rows {
            let is_code = row.iter().any(|c| c.contains('\n'));
            text += &if is_code {
                indent(&(row.join(",\n") + ","))
            } else {
                format!("  {},", row.join(", "))
            };
            text.push('\n');
        }
        let width = width.map_or(String::new(), |w| format!("width: {w}, "));
        out.code(&format!(
            "tabular({width}{},\n{text})",
            arguments.join(", ")
        ));
    }

    /// Widths, alignments and vertical lines of a table.
    pub(super) fn columns(
        &mut self,
        tokens: Vec<Token>,
    ) -> Option<(Vec<String>, Vec<&'static str>, Vec<usize>)> {
        let mut widths = vec![];
        let mut aligns = vec![];
        let mut bars = vec![];
        let mut stack = tokens;
        let rest = self.reader.swap(std::mem::take(&mut stack));
        let mut result = Some(());
        while let Some(tok) = self.reader.next() {
            match tok {
                Tok::Char('|') => {
                    if bars.last() != Some(&widths.len()) {
                        bars.push(widths.len());
                    }
                }
                Tok::Char(c @ ('l' | 'c' | 'r')) => {
                    widths.push("auto".into());
                    aligns.push(match c {
                        'l' => "left",
                        'c' => "center",
                        _ => "right",
                    });
                }
                Tok::Char('X' | 'L' | 'C' | 'R' | 'J') => {
                    widths.push("1fr".into());
                    aligns.push("left");
                }
                Tok::Char('p' | 'm' | 'b') => {
                    let width = length::parse(&lex::source(&self.reader.argument()))
                        .unwrap_or("auto".into());
                    widths.push(width);
                    aligns.push("left");
                }
                Tok::Char('@' | '!' | '>' | '<') => {
                    self.reader.argument();
                }
                Tok::Char('*') => {
                    let count: usize = self.reader.text_argument().parse().unwrap_or(1);
                    let inside = self.reader.argument();
                    for _ in 0..count.min(100) {
                        self.reader.push(inside.clone());
                    }
                }
                Tok::Space(_) | Tok::Par => {}
                _ => result = None,
            }
        }
        self.reader.restore(rest);
        result
            .filter(|()| !widths.is_empty())
            .map(|()| (widths, aligns, bars))
    }

    // -----------------------------------------------------------------------
    // Commands of AMC
}

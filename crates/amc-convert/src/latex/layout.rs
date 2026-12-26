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
        self.draw_environment(name, base, out);
        let has_lines = [
            "center",
            "flushleft",
            "flushright",
            "itemize",
            "enumerate",
            "description",
            "quote",
            "quotation",
            "equation",
            "displaymath",
            "align",
            "gather",
            "multicols",
        ];
        let is_indented = self
            .lengths
            .get("parindent")
            .is_none_or(|l| l != "0pt" && l != "0");
        if has_lines.contains(&base)
            && is_indented
            && matches!(self.reader.peek_after_spaces(), Some(t) if *t != Tok::Par)
        {
            // The paragraph goes on.
            self.reader.push(vec![Token {
                tok: Tok::Cmd("noindent".into()),
                line: self.reader.line,
            }]);
        }
    }

    fn draw_environment(&mut self, name: &str, base: &str, out: &mut Markup) {
        match base {
            "center" | "flushleft" | "flushright" => {
                let tokens = self.reader.environment_body(name);
                let inside = self.run(tokens);
                let mut options = vec![];
                match base {
                    "center" => {}
                    "flushright" => options.push("to: right".to_owned()),
                    _ => options.push("to: left".to_owned()),
                }
                let size = self.size / self.document_size;
                // LaTeX adds some space between two paragraphs.
                let is_between = out.out.ends_with("\n\n")
                    || out
                        .out
                        .trim_end()
                        .lines()
                        .last()
                        .is_some_and(|l| l.starts_with("#insert-group("));
                let space = match is_between {
                    false => 0.8,
                    true if self.points <= 10. => 1.,
                    true => 1.09,
                };
                if size != 1. || space != 0.8 {
                    // The space is that of the document.
                    options.push(format!("space: {}em", length::number(space / size)));
                }
                let options = if options.is_empty() {
                    String::new()
                } else {
                    format!("({})", options.join(", "))
                };
                out.block(&format!("centered{options}{}", content(&inside)));
            }
            "itemize" | "enumerate" | "description" | "compactitem" | "compactenum" | "tasks" => {
                self.list(name, out)
            }
            "quote" | "quotation" | "verse" => {
                let tokens = self.reader.environment_body(name);
                let inside = self.run(tokens);
                let space = if self.settings.has("french-lists") {
                    "0.344em"
                } else {
                    "0.8em"
                };
                out.block(&format!("pad(x: 2.5em, y: {space}){}", content(&inside)));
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
                let in_line = std::mem::take(&mut self.in_line);
                let inside = self.run(tokens);
                self.in_line = in_line;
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
        // What comes before the first one: a style for all of them.
        let mut start = vec![];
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
            match items.last_mut() {
                Some(item) => item.push(token),
                None => start.push(token),
            }
        }
        let spacing = self.list_spacing(name, &options, &mut start);
        if !start
            .iter()
            .all(|t| matches!(t.tok, Tok::Space(_) | Tok::Par | Tok::Comment(_)))
        {
            for item in &mut items {
                // After its label.
                let rest = self.reader.swap(std::mem::take(item));
                let label = self.reader.optional();
                *item = self.reader.take();
                self.reader.restore(rest);
                item.splice(0..0, start.iter().cloned());
                if let Some(label) = label {
                    let line = self.reader.line;
                    let char = |c| Token {
                        tok: Tok::Char(c),
                        line,
                    };
                    let label = [vec![char('[')], label, vec![char(']')]].concat();
                    item.splice(0..0, label);
                }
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
        let mut settings = String::new();
        if let Some((spacing, is_tight)) = spacing {
            let function = match name {
                "enumerate" | "compactenum" => "enum",
                "description" => "terms",
                _ => "list",
            };
            settings = format!("  #set {function}(spacing: {spacing})\n");
            if is_tight {
                settings += &format!("  #show {function}: set block(above: 0pt, below: 0pt)\n");
            }
        }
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
                    "[\n{settings}  #set enum(numbering: {})\n{}\n]",
                    string(&pattern),
                    indent(&list)
                ));
            }
            _ if !settings.is_empty() => {
                out.block(&format!("[\n{settings}{}\n]", indent(&list)));
            }
            _ => {
                out.formula(&list);
                out.line();
            }
        }
    }

    /// The space between the items of a list, if the source changes it, and whether
    /// there is none around the list. Drops the lengths from the tokens before the
    /// first item.
    fn list_spacing(
        &mut self,
        name: &str,
        options: &str,
        start: &mut Vec<Token>,
    ) -> Option<(String, bool)> {
        let mut item = None;
        let mut paragraph = None;
        let mut out = vec![];
        let rest = self.reader.swap(std::mem::take(start));
        while let Some(tok) = self.reader.next() {
            let line = self.reader.line;
            let (command, value) = match &tok {
                Tok::Cmd(name) if name == "setlength" => {
                    let target = lex::source(&self.reader.argument());
                    let value = lex::source(&self.reader.argument());
                    (target.trim().trim_start_matches('\\').to_owned(), value)
                }
                Tok::Cmd(name) if ["itemsep", "parsep", "topsep"].contains(&name.as_str()) => {
                    (name.clone(), self.length_tokens())
                }
                _ => {
                    out.push(Token { tok, line });
                    continue;
                }
            };
            match command.as_str() {
                "itemsep" => item = length::parse(&value),
                "parsep" => paragraph = length::parse(&value),
                // The space between the paragraphs of an item is that between items.
                "parskip" => {}
                _ => {
                    self.note(
                        Reason::Option,
                        &format!("\\setlength{{\\{command}}}{{{value}}}"),
                    );
                }
            }
        }
        self.reader.restore(rest);
        *start = out;
        if name.starts_with("compact") {
            return Some(("0pt".into(), true));
        }
        for option in options.split(',').map(str::trim) {
            match option.split_once('=') {
                None if option == "nosep" => return Some(("0pt".into(), true)),
                None if option == "noitemsep" => return Some(("0pt".into(), false)),
                Some(("itemsep", value)) => item = length::parse(value),
                Some(("parsep", value)) => paragraph = length::parse(value),
                _ => {}
            }
        }
        if item.is_none() && paragraph.is_none() {
            return None;
        }
        let is_french = self.settings.has("french-lists");
        let (usual_item, usual_paragraph) = match name {
            "itemize" if is_french => ("0pt", "0pt"),
            _ if is_french => ("0.172em", "0.172em"),
            _ => ("0.4em", "0.4em"),
        };
        let item = item.unwrap_or(usual_item.into());
        let paragraph = paragraph.unwrap_or(usual_paragraph.into());
        let spacing = match (item.starts_with('0') && item.len() <= 3, paragraph.as_str()) {
            (true, _) => paragraph,
            (_, "0pt") => item,
            _ => format!("{item} + {paragraph}"),
        };
        Some((spacing, false))
    }

    pub(super) fn table(&mut self, name: &str, out: &mut Markup) {
        let mut width = None;
        if name != "tabular" && name != "longtable" && name != "supertabular" {
            width = self.length_argument(name);
        }
        self.reader.optional();
        let columns = self.reader.argument();
        let body = self.reader.environment_body(name);
        let is_flush = lex::source(&columns).trim().starts_with("@{}")
            && lex::source(&columns).trim().ends_with("@{}");
        let latex = format!(
            "\\begin{{{name}}}{{{}}}{}\\end{{{name}}}",
            lex::source(&columns),
            lex::source(&body)
        );
        let Some((widths, aligns, bars)) = self.columns(columns) else {
            let figure = self.figure(latex);
            return out.markup(&figure);
        };
        let body = self.table_body(body);
        let mut rows: Vec<Vec<String>> = vec![vec![]];
        // Spaces below the rows.
        let mut skips: Vec<String> = vec![];
        let mut lines = vec![];
        let mut cell = vec![];
        let mut depth = 0;
        let mut cells: Vec<Vec<Vec<Token>>> = vec![vec![]];
        let rest = self.reader.swap(body);
        while let Some(tok) = self.reader.next() {
            let line = self.reader.line;
            let token = Token { tok, line };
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
                    self.reader.take_char('*');
                    if let Some(length) = self.reader.optional() {
                        let length = length::parse(&lex::source(&length));
                        skips.resize(cells.len() - 1, "0pt".into());
                        skips.push(length.unwrap_or("0pt".into()));
                    }
                    cells.push(vec![]);
                    continue;
                }
                _ => {}
            }
            cell.push(token);
        }
        self.reader.restore(rest);
        cells.last_mut().unwrap().push(cell);
        // How many rows below still belong to a cell, for each column.
        let mut spans: HashMap<usize, usize> = HashMap::new();
        for row in cells {
            let index = rows.len() - 1;
            let mut column = 0;
            let mut row_fill = None;
            for cell in row {
                let mut fill = None;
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
                        Some(Tok::Cmd(n)) if n == "rowcolor" || n == "cellcolor" => {
                            self.reader.next();
                            let color = Some(self.color_argument());
                            // What stays on the sides.
                            self.reader.optional();
                            self.reader.optional();
                            if n == "rowcolor" {
                                row_fill = color;
                            } else {
                                fill = color;
                            }
                        }
                        _ => break,
                    }
                }
                let fill = fill.or(row_fill.clone());
                if self.reader.is_command("multicolumn") {
                    self.reader.next();
                    let count = self.reader.text_argument();
                    let align = lex::source(&self.reader.argument());
                    let inside = self.argument();
                    let align = align
                        .chars()
                        .find_map(|c| "lcr".find(c))
                        .map_or("center", |i| ["left", "center", "right"][i]);
                    let fill = fill.map_or(String::new(), |fill| format!(", fill: {fill}"));
                    rows[index].push(format!(
                        "table.cell(colspan: {count}, align: {align}{fill}){}",
                        content(&inside)
                    ));
                    column += count.parse().unwrap_or(1);
                } else if self.reader.is_command("multirow") {
                    self.reader.next();
                    self.reader.optional();
                    let count = self.reader.text_argument();
                    let count = count.trim_start_matches('-').parse().unwrap_or(1);
                    self.reader.optional();
                    self.reader.argument();
                    self.reader.optional();
                    let inside = self.argument();
                    let fill = fill.map_or(String::new(), |fill| format!(", fill: {fill}"));
                    rows[index].push(format!(
                        "table.cell(rowspan: {count}, align: {} + horizon{fill}){}",
                        aligns.get(column).unwrap_or(&"left"),
                        content(&inside)
                    ));
                    spans.insert(column, count);
                    column += 1;
                } else {
                    let inside = self.rest();
                    if inside.trim().is_empty() && spans.get(&column).is_some_and(|n| *n > 0) {
                        column += 1;
                        self.reader.restore(rest);
                        continue;
                    }
                    let fill =
                        fill.map_or(String::new(), |fill| format!("table.cell(fill: {fill})"));
                    if !(inside.trim().is_empty()
                        && column == 0
                        && self.reader.is_empty()
                        && widths.len() > 1
                        && rows[index].is_empty())
                        || !inside.trim().is_empty()
                    {
                        rows[index].push(fill + &content(&inside));
                    } else {
                        rows[index].push(fill + "[]");
                    }
                    column += 1;
                }
                self.reader.restore(rest);
            }
            for left in spans.values_mut() {
                *left = left.saturating_sub(1);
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
        if is_flush {
            arguments.push("flush: true".into());
        }
        if !skips.is_empty() {
            arguments.push(format!("skips: ({},)", skips.join(", ")));
        }
        let stretch = self.reader.macros.get("arraystretch");
        let stretch = stretch.map(|found| lex::source(&found.body).trim().to_owned());
        if let Some(stretch) = stretch.filter(|s| s.parse::<f64>().is_ok_and(|s| s != 1.)) {
            arguments.push(format!("stretch: {stretch}"));
        }
        if let Some((first, [odd, even])) = &self.row_colors {
            arguments.push(format!(
                "fill: (_, y) => if y >= {} {{ if calc.even(y) {{ {odd} }} else {{ {even} }} }}",
                first.saturating_sub(1)
            ));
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

    /// The body of a table, where the rows that macros make are written.
    fn table_body(&mut self, body: Vec<Token>) -> Vec<Token> {
        let makes_cells = |tokens: &[Token]| {
            tokens.iter().any(|t| match &t.tok {
                Tok::Char(c) => *c == '&',
                Tok::Cmd(name) => ["\\", "hline", "DTLforeach"].contains(&name.as_str()),
                _ => false,
            })
        };
        let rest = self.reader.swap(body);
        let mut out = vec![];
        let mut depth = 0;
        while let Some(tok) = self.reader.peek().cloned() {
            if let Tok::Cmd(name) = &tok
                && depth == 0
            {
                let is_needed = |found: &Macro| makes_cells(&found.body);
                if self.reader.macros.get(name).is_some_and(is_needed) && self.reader.expand() {
                    continue;
                }
                if name == "DTLforeach" {
                    self.reader.next();
                    match self.rows_of_list() {
                        Ok(tokens) => self.reader.push(tokens),
                        Err(latex) => {
                            // It cannot be read again: it is shown in a cell.
                            let mut cell = Markup::default();
                            self.lost(&latex, &mut cell);
                            out.push(Token {
                                tok: Tok::Verb(format!("\u{e005}{}", &cell.out[1..])),
                                line: self.reader.line,
                            });
                        }
                    }
                    continue;
                }
            }
            match &tok {
                Tok::Open => depth += 1,
                Tok::Close => depth -= 1,
                Tok::Cmd(name) if name == "begin" => depth += 1,
                Tok::Cmd(name) if name == "end" => depth -= 1,
                _ => {}
            }
            self.reader.next();
            let line = self.reader.line;
            out.push(Token { tok, line });
        }
        self.reader.restore(rest);
        out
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

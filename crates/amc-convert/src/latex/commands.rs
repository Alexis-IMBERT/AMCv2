//! The commands of the text.

use super::switches::Kind;
use super::*;

/// Commands and environments that start a line of text.
const STARTS_TEXT: &[&str] = &[
    "emph",
    "underline",
    "fbox",
    "framebox",
    "makebox",
    "parbox",
    "includegraphics",
    "bf",
    "it",
    "em",
    "bfseries",
    "itshape",
    "\\begin{minipage}",
    "\\begin{tabular}",
];

/// How many groups may contain each other: each one takes room on the stack, which
/// would otherwise overflow and stop the whole program. Switches follow each other
/// and do not count. Typst refuses sooner: from about 25 sizes in each other, or 10
/// tables or minipages.
const MOST_NESTED: usize = 100;

impl Converter<'_> {
    /// Converts these tokens, that make a group.
    pub(super) fn run(&mut self, tokens: Vec<Token>) -> String {
        let rest = self.reader.swap(tokens);
        let state = (self.size, self.is_typewriter, self.has_boxed_answers);
        self.depth += 1;
        let out = self.rest();
        self.depth -= 1;
        (self.size, self.is_typewriter, self.has_boxed_answers) = state;
        self.reader.restore(rest);
        out
    }

    /// Converts all that is left in the current group.
    pub(super) fn rest(&mut self) -> String {
        let mut out = Markup::default();
        self.rest_into(&mut out);
        out.out
    }

    /// The same, but it stops where a switch around this ends.
    pub(super) fn rest_into(&mut self, out: &mut Markup) {
        if self.reader.is_empty() || self.switches.is_ending() {
            return;
        }
        if self.nested == MOST_NESTED {
            let rest = self.reader.take();
            return self.lost(&lex::source(&rest), out);
        }
        self.nested += 1;
        while !self.reader.is_empty() && !self.switches.is_ending() {
            if !self.reader.expand() {
                self.step(out);
            }
        }
        self.nested -= 1;
    }

    pub(super) fn step(&mut self, out: &mut Markup) {
        let Some(tok) = self.reader.next() else {
            return;
        };
        match tok {
            Tok::Space(end) => out.space(end),
            Tok::Par => {
                out.paragraph();
                self.restore_indent(out);
            }
            Tok::Char(c) => self.char(c, out),
            Tok::Param(n) => out.str(&format!("#{n}")),
            Tok::Close | Tok::Open if tok == Tok::Close => {}
            Tok::Open => {
                let tokens = self.reader.group();
                // What a group changes ends with it.
                let is_global = tokens
                    .iter()
                    .any(|t| matches!(&t.tok, Tok::Cmd(name) if name == "global"));
                let conditions = self.conditions.clone();
                let indent = self.lengths.get("parindent").cloned();
                let ends_paragraph = tokens
                    .iter()
                    .rfind(|t| !matches!(t.tok, Tok::Space(_) | Tok::Comment(_)))
                    .is_some_and(|t| t.tok == Tok::Par || t.tok == Tok::Cmd("par".into()));
                let inside = self.run(tokens);
                if !is_global {
                    self.conditions = conditions;
                    if self.has_exam && self.lengths.get("parindent") != indent.as_ref() {
                        let normal = if self.has_columns { "1em" } else { "1.5em" };
                        self.next_indent = Some(indent.clone().unwrap_or(normal.into()));
                        match indent {
                            Some(indent) => self.lengths.insert("parindent".into(), indent),
                            None => self.lengths.remove("parindent"),
                        };
                    }
                }
                out.markup(&inside);
                if ends_paragraph {
                    self.restore_indent(out);
                }
            }
            Tok::Dollar(is_display) => self.formula(is_display, out),
            Tok::Comment(comment) => {
                out.line();
                out.formula(&format!("// {comment}"));
                out.line();
            }
            Tok::Verb(name) if name.starts_with('\u{e005}') => out.code(&name[3..]),
            Tok::Verb(text) => out.formula(&raw(&text)),
            Tok::Raw(name, body) => self.raw_environment(&name, &body, out),
            Tok::Cmd(name) => self.command(&name, out),
            Tok::Close => {}
        }
    }

    fn restore_indent(&mut self, out: &mut Markup) {
        if let Some(indent) = self.next_indent.take() {
            out.block(&format!("set par(first-line-indent: {indent})"));
        }
    }

    pub(super) fn char(&mut self, c: char, out: &mut Markup) {
        let next = match self.reader.peek() {
            Some(Tok::Char(c)) => Some(*c),
            Some(Tok::Space(_) | Tok::Par) => Some(' '),
            None => None,
            // As in `-{}2`.
            Some(Tok::Open) if c == '-' => None,
            Some(_) => Some('x'),
        };
        match (c, next) {
            ('~' | '\u{a0}', _) => out.space_char('~'),
            ('`', Some('`')) | ('\'', Some('\'')) => {
                self.reader.next();
                out.char(if c == '`' { '“' } else { '”' }, None);
            }
            ('<', Some('<')) if self.is_french => {
                self.reader.next();
                self.reader.skip_spaces();
                out.str("«\u{a0}");
            }
            ('>', Some('>')) if self.is_french => {
                self.reader.next();
                out.trim_end();
                out.str("\u{a0}»");
            }
            // The French typography of babel.
            (':' | ';' | '!' | '?', next)
                if self.is_french && !self.is_typewriter && !matches!(next, Some('/')) =>
            {
                out.trim_spaces();
                if !out.is_empty() && !out.out.ends_with(['~', '!', '?', '(', '\n']) {
                    out.space_char('~');
                }
                out.char(c, next);
            }
            _ => out.char(c, next),
        }
    }

    pub(super) fn formula(&mut self, is_display: bool, out: &mut Markup) {
        let mut tokens = vec![];
        let mut depth = 0;
        while let Some(tok) = self.reader.next() {
            match tok {
                Tok::Open => depth += 1,
                Tok::Close => depth -= 1,
                Tok::Dollar(_) if depth == 0 => break,
                _ => {}
            }
            tokens.push(Token {
                tok,
                line: self.reader.line,
            });
        }
        self.show_formula(tokens, is_display, out);
    }

    pub(super) fn show_formula(&mut self, tokens: Vec<Token>, is_display: bool, out: &mut Markup) {
        let source = lex::source(&tokens);
        match math::convert(&mut self.reader, tokens, &self.variables) {
            Ok(formula) if formula.trim().is_empty() => {}
            Ok(formula) if is_display => {
                out.line();
                let formula = formula.trim();
                out.formula(&if formula.contains('\n') {
                    format!("$\n{}\n$", indent(formula))
                } else {
                    format!("$ {formula} $")
                });
                out.line();
            }
            Ok(formula) => out.formula(&format!("${}$", formula.trim())),
            Err(_) => {
                let figure = self.figure(if is_display {
                    format!("$\\displaystyle {source}$")
                } else {
                    format!("${source}$")
                });
                if is_display {
                    out.block(&format!("centered[{figure}]"));
                } else {
                    out.markup(&figure);
                }
            }
        }
    }

    pub(super) fn raw_environment(&mut self, name: &str, body: &str, out: &mut Markup) {
        match name.trim_end_matches('*') {
            "comment" => {
                out.line();
                for line in body.trim_matches('\n').lines() {
                    out.formula(&format!("// {line}\n"));
                }
            }
            "verbatim" | "Verbatim" | "lstlisting" | "minted" => {
                let mut body = body;
                let mut language = String::new();
                if let Some(options) = body
                    .trim_start_matches(' ')
                    .strip_prefix('[')
                    .and_then(|b| b.split_once(']'))
                {
                    language = options.0.split("language=").nth(1).unwrap_or("").to_owned();
                    language = language
                        .split([',', ' ', ']'])
                        .next()
                        .unwrap_or("")
                        .trim_matches(['{', '}'])
                        .into();
                    body = options.1;
                }
                if name == "minted"
                    && let Some((lang, code)) = body.trim_start_matches('{').split_once('}')
                {
                    language = lang.to_owned();
                    body = code;
                }
                let fence = if body.contains("```") { "````" } else { "```" };
                let language = language.to_lowercase();
                out.line();
                out.formula(&format!(
                    "{fence}{language}\n{}\n{fence}",
                    body.trim_matches('\n').trim_end()
                ));
                out.line();
            }
            "SaveVerbatim" => {
                if let Some((name, text)) =
                    body.trim_start().trim_start_matches('{').split_once('}')
                {
                    self.saved
                        .insert(name.to_owned(), text.trim_matches('\n').to_owned());
                }
            }
            "ExplSyntaxOn" => self.note(Reason::Preamble, &format!("\\ExplSyntaxOn{body}")),
            "filecontents" | "luacode" | "pycode" => {
                self.note(Reason::Lost, &format!("\\begin{{{name}}}{body}"))
            }
            _ => {
                let figure = self.figure(format!("\\begin{{{name}}}{body}\\end{{{name}}}"));
                out.markup(&figure);
            }
        }
    }

    pub(super) fn wrapped(&mut self, markup: &str, function: &str, out: &mut Markup) {
        // Settings and definitions are not text.
        out.markup(&wrap(markup, function));
    }

    pub(super) fn argument(&mut self) -> String {
        let tokens = self.reader.argument();
        self.run(tokens)
    }

    pub(super) fn color(&mut self, name: &str) -> String {
        match text::named_color(name, &self.colors) {
            Some(color) => text::show_color(color),
            None => {
                self.note(Reason::Option, &format!("\\color{{{name}}}"));
                "black".into()
            }
        }
    }

    pub(super) fn color_argument(&mut self) -> String {
        match self.reader.optional() {
            Some(model) => {
                let model = lex::source(&model);
                let value = self.reader.text_argument();
                text::color_model(&model, &value).map_or("black".into(), text::show_color)
            }
            None => {
                let name = self.reader.text_argument();
                self.color(&name)
            }
        }
    }

    /// A length argument, or nothing after a note.
    pub(super) fn length_argument(&mut self, name: &str) -> Option<String> {
        let tokens = self.reader.argument();
        let value = self.reader.plain(tokens);
        let known = self
            .lengths
            .get(value.trim().trim_start_matches('\\'))
            .cloned();
        let length = length::parse(&value).or(known);
        if length.is_none() {
            self.note(Reason::Option, &format!("\\{name}{{{value}}}"));
        }
        length
    }

    /// The argument of a box: one line, or some paragraphs.
    fn boxed(&mut self, in_line: bool) -> String {
        let outer = std::mem::replace(&mut self.in_line, in_line);
        let inside = self.argument();
        self.in_line = outer;
        inside
    }

    pub(super) fn vertical(&mut self, length: &str, out: &mut Markup) {
        if self.in_line {
            return;
        }
        out.block(&format!("v({length})"));
    }

    pub(super) fn command(&mut self, name: &str, out: &mut Markup) {
        if self.amc_command(name, out) {
            return;
        }
        let size = SIZES
            .iter()
            .find(|(n, _)| *n == name)
            .map(|(_, size)| *size);
        let size = size.or_else(|| {
            (name == "fontsize").then(|| {
                let points = self.reader.text_argument();
                self.reader.argument();
                length::points(&points).map_or(self.size, |points| points / self.points)
            })
        });
        if let Some(size) = size {
            if self.depth == 0 && !self.has_exam {
                // For the whole document.
                self.size = size;
                self.document_size = size;
                return;
            }
            return self.switch(switches::Switch::Size(size), out);
        }
        if self.is_switch(name, out) {
            return;
        }
        match name {
            "begin" => {
                let name = self.reader.text_argument();
                self.environment(&name, out);
            }
            "end" => {
                self.reader.argument();
            }
            "begingroup" | "bgroup" => {
                let tokens = self.group_of_commands();
                self.reader.push(tokens);
            }
            "textsf" => {
                self.note(Reason::Changed, "\\textsf");
                let inside = self.argument();
                out.markup(&inside);
            }
            "maketitle" => self.title(out),
            "textbf" => self.styled(&[(Kind::Weight, "strong")], out),
            "textit" | "textsl" => self.styled(&[(Kind::Shape, "emph")], out),
            "emph" => {
                let shape = if self.is_italic { "upright" } else { "emph" };
                self.styled(&[(Kind::Shape, shape)], out);
            }
            "textmd" => self.styled(&[(Kind::Weight, "medium")], out),
            "textup" => self.styled(&[(Kind::Shape, "upright")], out),
            "textnormal" => self.styled(&[(Kind::Weight, "medium"), (Kind::Shape, "upright")], out),
            "underline" | "uline" | "ul" => self.function("underline", out),
            "texttt" => {
                let is_typewriter = std::mem::replace(&mut self.is_typewriter, true);
                self.function("typewriter", out);
                self.is_typewriter = is_typewriter;
            }
            "textsc" => self.function("smallcaps", out),
            "sout" | "st" => self.function("strike", out),
            "textsuperscript" | "up@" | "fup" => self.function("super", out),
            "textsubscript" => self.function("sub", out),
            "ieme" | "iere" | "iemes" | "ieres" | "iers" | "ier" => {
                let text = match name {
                    "ieme" => "e",
                    "iemes" => "es",
                    "iere" => "re",
                    "ieres" => "res",
                    "iers" => "ers",
                    _ => "er",
                };
                out.code(&format!("super[{text}]"));
            }
            "textcolor" => {
                let color = self.color_argument();
                self.function(&format!("text(fill: {color})"), out);
            }
            "colorbox" => {
                let color = self.color_argument();
                let inside = self.boxed(true);
                self.wrapped(&inside, &format!("frame(stroke: none, fill: {color})"), out);
            }
            "fcolorbox" => {
                let color = self.color_argument();
                let fill = self.color_argument();
                let inside = self.boxed(true);
                let function = format!("frame(stroke: 0.4pt + {color}, fill: {fill})");
                self.wrapped(&inside, &function, out);
            }
            "textrm" | "mbox" | "hbox" | "text" => {
                let inside = match name {
                    "mbox" | "hbox" => self.boxed(true),
                    _ => self.argument(),
                };
                if name.ends_with("box") && inside.trim().contains(' ') && !inside.contains('\n') {
                    out.code(&format!("box[{}]", inside.trim()));
                } else {
                    out.markup(&inside);
                }
            }
            "vbox" | "vtop" | "phantom" | "hphantom" => {
                let inside = self.argument();
                if name.ends_with("phantom") {
                    out.code(&format!("hide{}", content(&inside)));
                } else if name == "vtop" && inside.trim().starts_with("#student-code(") {
                    // Its first line is on the line of the text, not its last one.
                    out.markup(&inside.replacen(
                        ", vertical: false)",
                        ", vertical: false, top: true)",
                        1,
                    ));
                } else {
                    out.markup(&inside);
                }
            }
            "fbox" => self.framed(out),
            "framebox" | "makebox" => {
                let width = self.reader.optional().map(|w| lex::source(&w));
                let align = self
                    .reader
                    .optional()
                    .map(|a| lex::source(&a))
                    .unwrap_or_default();
                let width = width
                    .and_then(|w| length::parse(&w))
                    .unwrap_or("auto".into());
                let align = match align.trim() {
                    "l" => "left",
                    "r" => "right",
                    _ => "center",
                };
                let stroke = if name == "makebox" {
                    ", stroke: none, inset: 0pt"
                } else {
                    ""
                };
                let inside = self.boxed(true);
                let inside = if align == "center" {
                    inside
                } else {
                    format!("#align({align}){}", content(&inside))
                };
                out.code(&format!(
                    "frame(width: {width}{stroke}){}",
                    content(&inside)
                ));
            }
            "parbox" => {
                let position = self
                    .reader
                    .optional()
                    .map(|p| lex::source(&p))
                    .unwrap_or_default();
                self.reader.optional();
                self.reader.optional();
                let width = self.length_argument(name).unwrap_or("100%".into());
                let inside = self.boxed(false);
                out.code(&minipage(&width, position.trim(), &inside));
            }
            "raisebox" => {
                let height = self.length_argument(name).unwrap_or("0pt".into());
                self.reader.optional();
                self.reader.optional();
                self.function(&format!("text(baseline: -{height})").replace("--", ""), out);
            }
            "rotatebox" | "scalebox" | "resizebox" => {
                let latex = self.unknown_source(name);
                let figure = self.figure(latex);
                out.markup(&figure);
            }
            "\\" | "newline" | "linebreak" => {
                self.reader.take_char('*');
                if let Some(length) = self.reader.optional() {
                    let length = length::parse(&lex::source(&length)).unwrap_or("0pt".into());
                    self.vertical(&length, out);
                } else if self.reader.peek_after_spaces() == Some(&Tok::Par) {
                    // An empty line, then a paragraph.
                    out.trim_spaces();
                    out.formula(" \\\n~");
                } else if out
                    .out
                    .trim_end()
                    .lines()
                    .last()
                    .is_some_and(|l| l.starts_with("#v("))
                    && !out.out.ends_with("\n\n")
                {
                    // The space was in the line that ends here, and has already cut it.
                } else if self.reader.peek_after_spaces().is_some() {
                    out.trim_spaces();
                    out.formula(" \\");
                    out.line();
                }
                self.reader.skip_spaces();
                // LaTeX drops these spaces at the start of a line.
                loop {
                    let has_star =
                        self.reader.after_spaces(2).last().map(|t| &t.tok) == Some(&Tok::Char('*'));
                    if self.reader.is_command("hspace") && !has_star {
                        self.reader.next();
                        self.reader.argument();
                    } else if self.reader.is_command("hskip") {
                        self.reader.next();
                        self.length_tokens();
                    } else {
                        break;
                    }
                    self.reader.skip_spaces();
                }
            }
            "par" | "endgraf" => out.paragraph(),
            "noindent" => {
                if self.questions.is_empty() && self.list_depth == 0 {
                    out.line();
                    let next = self.reader.peek_after_spaces();
                    let is_text = match next {
                        Some(Tok::Char(_) | Tok::Dollar(_) | Tok::Open) => true,
                        Some(Tok::Cmd(name)) if name == "begin" => {
                            let latex = lex::source(&self.reader.after_spaces(20));
                            STARTS_TEXT.iter().any(|start| latex.starts_with(start))
                        }
                        Some(Tok::Cmd(name)) => {
                            name.starts_with("text")
                                || STARTS_TEXT.contains(&&name[..])
                                || SIZES.iter().any(|(size, _)| size == name)
                        }
                        _ => false,
                    };
                    if is_text {
                        out.code("no-indent");
                        out.space(false);
                    }
                }
            }
            "vspace" | "vskip" | "addvspace" => {
                let length = if name == "vskip" {
                    let value = self.length_tokens();
                    length::parse(&value)
                } else {
                    self.reader.take_char('*');
                    self.length_argument(name)
                };
                // In a paragraph, the space comes after the line: two rows of
                // dots share it.
                while out
                    .out
                    .trim_end_matches([' ', '\n'])
                    .ends_with("#name-dots")
                    && !out.out.ends_with("\n\n")
                    && self.reader.peek_after_spaces() == Some(&Tok::Cmd("dotfill".into()))
                {
                    self.reader.skip_spaces();
                    self.reader.next();
                    out.trim_spaces();
                    out.code("name-dots");
                }
                if let Some(length) = length {
                    self.vertical(&length, out);
                }
            }
            "hspace" | "hskip" | "kern" => {
                let length = if name == "hspace" {
                    self.reader.take_char('*');
                    self.length_argument(name)
                } else {
                    let value = self.length_tokens();
                    length::parse(&value)
                };
                if let Some(length) = length {
                    out.code(&format!("h({length})"));
                }
            }
            "hfill" | "hfil" | "hss" => out.code("h(1fr)"),
            "vfill" | "vfil" | "vss" => self.vertical("1fr", out),
            "dotfill" => out.code("name-dots"),
            "hrulefill" => out.code("name-line"),
            "smallskip" => self.vertical("3pt", out),
            "medskip" => self.vertical("6pt", out),
            "bigskip" => self.vertical("12pt", out),
            "smallbreak" | "medbreak" | "bigbreak" => {
                out.paragraph();
                let length = match name {
                    "smallbreak" => "3pt",
                    "medbreak" => "6pt",
                    _ => "12pt",
                };
                self.vertical(length, out);
                out.paragraph();
            }
            "hrule" | "rule" => {
                if name == "rule" {
                    self.reader.optional();
                    let width = self.length_argument(name).unwrap_or("100%".into());
                    let height = self.length_argument(name).unwrap_or("0.4pt".into());
                    out.code(&format!(
                        "box(width: {width}, height: {height}, fill: black)"
                    ));
                } else {
                    while let Some(Tok::Char(c)) = self.reader.peek()
                        && c.is_ascii_alphanumeric()
                    {
                        self.reader.next();
                    }
                    out.block("separator");
                }
            }
            "newpage" | "pagebreak" if self.has_columns => {
                self.reader.optional();
                out.block("colbreak(weak: true)");
            }
            "newpage" | "clearpage" | "pagebreak" => {
                self.reader.optional();
                out.block("pagebreak(weak: true)");
            }
            "cleardoublepage" if self.conditions.contains_key("@twoside") => {
                out.block("next-sheet-of-paper()")
            }
            "cleardoublepage" => out.block("pagebreak(weak: true)"),
            "nopagebreak" | "goodbreak" | "filbreak" | "samepage" | "columnbreak" => {
                self.reader.optional();
                if name == "columnbreak" {
                    out.block("colbreak(weak: true)");
                }
            }
            "section" | "subsection" | "subsubsection" | "paragraph" => {
                let is_star = self.reader.take_char('*');
                self.reader.optional();
                let title = self.argument();
                let title = title.trim().replace('\n', " ");
                let level = ["section", "subsection", "subsubsection", "paragraph"]
                    .iter()
                    .position(|n| *n == name)
                    .unwrap()
                    + 1;
                out.line();
                if is_star || level > 3 {
                    out.formula(&format!("{} {title}", "=".repeat(level)));
                } else {
                    out.code(&format!(
                        "heading(level: {level}, numbering: \"1.1\")[{title}]"
                    ));
                }
                out.line();
            }
            "setmainfont" | "setromanfont" => {
                self.reader.optional();
                let font = self.reader.text_argument();
                self.reader.optional();
                if font.starts_with("Linux Libertine") || font.starts_with("Libertinus") {
                    self.settings.set("font", "\"Libertinus Serif\"");
                } else if !font.starts_with("Latin Modern") && !font.starts_with("lmroman") {
                    self.settings.set(
                        "font",
                        format!("({}, \"New Computer Modern\")", string(&font)),
                    );
                }
            }
            "UseVerbatim" => {
                self.reader.optional();
                let name = self.reader.text_argument();
                match self.saved.get(&name).cloned() {
                    Some(text) => self.raw_environment("verbatim", &text, out),
                    None => self.lost(&format!("\\UseVerbatim{{{name}}}"), out),
                }
            }
            "LUseVerbatim" | "BUseVerbatim" | "UseVerb" => {
                self.reader.optional();
                let name = self.reader.text_argument();
                match self.saved.get(&name).cloned() {
                    Some(text) if text.contains('\n') => {
                        self.raw_environment("verbatim", &text, out)
                    }
                    Some(text) => out.formula(&raw(&text)),
                    None => self.lost(&format!("\\UseVerbatim{{{name}}}"), out),
                }
            }
            "AMClocalized" => {
                let name = self.reader.text_argument();
                match name.as_str() {
                    "namesurname" => out.code("name-label"),
                    _ => {
                        let figure = self.figure(format!("\\AMClocalized{{{name}}}"));
                        out.markup(&figure);
                    }
                }
            }
            "footnote" => self.function("footnote", out),
            "url" | "href" | "nolinkurl" => {
                let address = lex::source(&self.reader.argument());
                let address = address.replace("\\", "");
                if name == "href" {
                    self.function(&format!("link({})", string(&address)), out);
                } else {
                    out.code(&format!("link({})[{}]", string(&address), raw(&address)));
                }
            }
            "includegraphics" => self.picture(out),
            "ensuremath" => {
                let tokens = self.reader.argument();
                self.show_formula(tokens, false, out);
            }
            "(" | "[" => {
                let end = if name == "(" { ")" } else { "]" };
                let mut tokens = vec![];
                while let Some(tok) = self.reader.next() {
                    if tok == Tok::Cmd(end.into()) {
                        break;
                    }
                    tokens.push(Token {
                        tok,
                        line: self.reader.line,
                    });
                }
                self.show_formula(tokens, name == "[", out);
            }
            "SI" | "si" | "num" | "qty" | "unit" | "ang" | "ce" => {
                let latex = self.unknown_source(name);
                let tokens = lex::tokens(&latex, self.reader.line, &[]);
                self.show_formula(tokens, false, out);
            }
            "today" => out.code("today"),
            "thepage" => out.code("context here().page()"),
            "ref" | "cref" | "Cref" | "autoref" | "eqref" | "pageref" | "cite" => {
                let labels = lex::source(&self.reader.argument());
                let names: Option<Vec<_>> = labels
                    .split(',')
                    .map(|l| {
                        l.trim()
                            .strip_prefix("\\AMCstudentlabel{")?
                            .strip_suffix('}')
                            .map(string)
                    })
                    .collect();
                let function = match name {
                    "pageref" => "mark-page",
                    "cref" | "Cref" | "autoref" => "mark-title",
                    _ => "mark-number",
                };
                match names {
                    Some(names) => out.code(&format!("{function}({})", names.join(", "))),
                    None => self.lost(&format!("\\{name}{{{labels}}}"), out),
                }
            }
            "foreach" if self.each() => {}
            "DTLforeach" => self.each_row(out),
            "DTLdisplaydb" | "DTLdisplaylongdb" => self.show_list(out),
            "rowcolors" => {
                self.reader.take_char('*');
                self.reader.optional();
                let first = self.reader.text_argument().parse().unwrap_or(1);
                let mut color = || {
                    let name = self.reader.text_argument();
                    if name.is_empty() {
                        "none".into()
                    } else {
                        self.color(&name)
                    }
                };
                self.row_colors = Some((first, [color(), color()]));
            }
            "foreach" | "multido" | "loop" | "whiledo" => {
                let latex = self.unknown_source(name);
                self.lost(&latex, out);
            }
            "item" => {}
            "stepcounter" | "refstepcounter" => {
                self.reader.argument();
            }
            "setcounter" | "addtocounter" => {
                let counter = self.reader.text_argument();
                let value = self.reader.text_argument();
                if !["page", "section", "tocdepth", "secnumdepth"].contains(&counter.as_str()) {
                    self.note(Reason::Option, &format!("\\{name}{{{counter}}}{{{value}}}"));
                }
            }
            "write" | "immediate" | "openout" | "closeout" => {
                self.reader.braced();
            }
            _ if name.starts_with("if") => self.condition(name, out),
            "else" | "fi" | "or" => {}
            _ if self.setting(name, out) => {}
            _ => {
                if let Some(text) = text::character(name, &mut self.reader) {
                    return out.str(&text);
                }
                if self.variables.iter().any(|v| v == name) {
                    return out.code(name);
                }
                if let Some((student, columns)) = &self.student
                    && columns.iter().any(|c| c == name)
                {
                    let code = format!("{student}.{name}");
                    return out.code(&code);
                }
                // A symbol of formulas out of a formula.
                let token = Token {
                    tok: Tok::Cmd(name.to_owned()),
                    line: self.reader.line,
                };
                if let Ok(formula) = math::convert(&mut self.reader, vec![token], &self.variables)
                    && !formula.contains("\"\"")
                    && !formula.is_empty()
                {
                    return out.formula(&format!("${formula}$"));
                }
                let latex = self.unknown_source(name);
                if NOT_DRAWN.iter().any(|n| name.starts_with(n)) || self.is_empty_command(name) {
                    return self.note(Reason::Option, &latex);
                }
                let figure = self.figure(latex);
                out.markup(&figure);
            }
        }
    }

    /// The tokens up to `\endgroup`, as a group.
    fn group_of_commands(&mut self) -> Vec<Token> {
        let mut depth = 0;
        let mut inside = vec![];
        let line = self.reader.line;
        while let Some(tok) = self.reader.next() {
            if let Tok::Cmd(name) = &tok {
                match name.as_str() {
                    "begingroup" | "bgroup" => depth += 1,
                    "endgroup" | "egroup" if depth == 0 => break,
                    "endgroup" | "egroup" => depth -= 1,
                    _ => {}
                }
            }
            inside.push(Token {
                tok,
                line: self.reader.line,
            });
        }
        let brace = |tok| vec![Token { tok, line }];
        [brace(Tok::Open), inside, brace(Tok::Close)].concat()
    }

    /// `\maketitle`, as the class article draws it.
    fn title(&mut self, out: &mut Markup) {
        let mut lines = vec![];
        for (name, size, space) in [
            ("title", 1.728, "1.5em"),
            ("author", 1.2, "1em"),
            ("date", 1.2, "1.5em"),
        ] {
            let text = match self.titles.remove(name) {
                Some(mut text) => {
                    // Several authors.
                    for token in &mut text {
                        if token.tok == Tok::Cmd("and".into()) {
                            token.tok = Tok::Cmd("quad".into());
                        }
                    }
                    self.run(text)
                }
                None if name == "date" => "#today".into(),
                None => continue,
            };
            let text = text.trim();
            if !text.is_empty() {
                lines.push(format!(
                    "#text(size: {}em){}",
                    length::number(size / self.size),
                    content(text)
                ));
            }
            lines.push(format!("#v({space})"));
        }
        out.paragraph();
        out.block("v(2em)");
        out.block(&format!(
            "centered{}",
            content(&(lines.join("\n\n") + "\n"))
        ));
        out.paragraph();
    }

    /// Whether a command that is not known only changes settings.
    pub(super) fn is_empty_command(&self, name: &str) -> bool {
        name.starts_with("set")
            || name.starts_with("new")
            || name.ends_with("setup")
            || name.ends_with("style")
    }

    /// Something that has no equivalent, not even a figure.
    pub(super) fn lost(&mut self, latex: &str, out: &mut Markup) {
        self.note(Reason::Lost, latex);
        out.code(&format!("todo({})", string(latex)));
    }

    pub(super) fn function(&mut self, function: &str, out: &mut Markup) {
        let inside = self.argument();
        self.wrapped(&inside, function, out);
    }

    /// `\fbox`, whose width is that of the paragraph in it.
    pub(super) fn framed(&mut self, out: &mut Markup) {
        let inside = self.boxed(true);
        out.code(&frame(&inside));
    }

    /// `\foreach \x/\y [count=\n] in {1,...,5} {…}`: writes the body for each value.
    /// Changes nothing if it is another syntax.
    pub(super) fn each(&mut self) -> bool {
        let mut tried = vec![];
        let mut take = |converter: &mut Self| {
            let token = Token {
                tok: converter.reader.peek()?.clone(),
                line: converter.reader.line,
            };
            converter.reader.next();
            tried.push(token.clone());
            Some(token.tok)
        };
        let mut names = vec![];
        let mut count = None;
        let mut depth = 0;
        let mut values = vec![vec![]];
        let found = loop {
            match take(self) {
                Some(Tok::Cmd(name)) if depth == 0 => names.push(name),
                Some(Tok::Cmd(name)) if depth == 1 => count = Some((name, 1)),
                Some(Tok::Char('[')) => depth += 1,
                Some(Tok::Char(']')) => depth -= 1,
                Some(Tok::Char(c)) if depth == 1 && c.is_ascii_digit() => {
                    if let Some((_, first)) = &mut count {
                        *first = c.to_digit(10).unwrap_or(1);
                    }
                }
                Some(Tok::Char('i')) if depth == 0 => {}
                Some(Tok::Char('n')) if depth == 0 => {
                    while matches!(self.reader.peek(), Some(Tok::Space(_))) {
                        take(self);
                    }
                    while self.reader.expand() {}
                    break self.reader.peek() == Some(&Tok::Open);
                }
                Some(Tok::Char(_) | Tok::Space(_) | Tok::Open | Tok::Close) => {}
                _ => break false,
            }
        };
        if !found || names.is_empty() {
            self.reader.push(tried);
            return false;
        }
        let mut depth = 0;
        for token in self.reader.argument() {
            match token.tok {
                Tok::Char(',') if depth == 0 => {
                    values.push(vec![]);
                    continue;
                }
                Tok::Open => depth += 1,
                Tok::Close => depth -= 1,
                _ => {}
            }
            values.last_mut().unwrap().push(token);
        }
        let texts: Vec<String> = values
            .iter()
            .map(|v| lex::source(v).trim().to_owned())
            .collect();
        let line = self.reader.line;
        let mut all = vec![];
        for (i, text) in texts.iter().enumerate() {
            let number = |i: usize| texts.get(i).and_then(|t| t.parse::<i64>().ok());
            if text != "..." {
                all.push(values[i].clone());
                continue;
            }
            // The step is that of the two values before it.
            let bounds = i.checked_sub(1).and_then(number).zip(number(i + 1));
            let Some((from, to)) = bounds.filter(|(a, b)| a.abs_diff(*b) < 1000) else {
                continue;
            };
            let sign = if to < from { -1 } else { 1 };
            let step = i
                .checked_sub(2)
                .and_then(number)
                .map_or(sign, |before| from - before);
            let mut value = from + step;
            while step != 0 && (to - value) * step > 0 {
                all.push(lex::tokens(&value.to_string(), line, &[]));
                value += step;
            }
        }
        self.reader.skip_spaces();
        let body = self.reader.argument();
        let mut out = vec![];
        for (i, value) in all.into_iter().enumerate() {
            let mut parts: Vec<Vec<Token>> = value
                .split(|t| names.len() > 1 && t.tok == Tok::Char('/'))
                .map(<[Token]>::to_vec)
                .collect();
            parts.resize(names.len(), parts.last().cloned().unwrap_or_default());
            for token in &body {
                let Tok::Cmd(name) = &token.tok else {
                    out.push(token.clone());
                    continue;
                };
                if let Some(k) = names.iter().position(|n| n == name) {
                    out.extend(
                        parts[k]
                            .iter()
                            .filter(|t| !matches!(t.tok, Tok::Space(_)))
                            .cloned(),
                    );
                } else if let Some((_, first)) = count.as_ref().filter(|(n, _)| n == name) {
                    out.extend(lex::tokens(&(*first as usize + i).to_string(), line, &[]));
                } else {
                    out.push(token.clone());
                }
            }
        }
        self.reader.push(out);
        true
    }

    pub(super) fn picture(&mut self, out: &mut Markup) {
        self.reader.take_char('*');
        let options = self.reader.optional().unwrap_or_default();
        let mut file = self.reader.text_argument();
        if !file.rsplit('/').next().is_some_and(|f| f.contains('.')) {
            let known = ["pdf", "png", "jpg", "jpeg", "svg"]
                .iter()
                .map(|e| format!("{file}.{e}"))
                .find(|f| (self.load)(f).is_some());
            file = known.unwrap_or(file);
        }
        if file.ends_with(".eps") || file.ends_with(".ps") || !file.contains('.') {
            let figure = self.figure(format!(
                "\\includegraphics[{}]{{{file}}}",
                lex::source(&options)
            ));
            return out.markup(&figure);
        }
        let mut arguments = vec![string(&file)];
        for (name, value) in self.keys(options) {
            let value = plain(&value);
            match name.as_str() {
                "width" | "height" => {
                    if let Some(length) = length::parse(&value) {
                        arguments.push(format!("{name}: {length}"));
                    }
                }
                "scale" => arguments.push(format!("scale: {value}")),
                "page" => arguments.push(format!("page: {value}")),
                "keepaspectratio" => {}
                _ => self.note(
                    Reason::Option,
                    &format!("\\includegraphics[{name}={value}]{{{file}}}"),
                ),
            }
        }
        out.code(&format!("picture({})", arguments.join(", ")));
    }

    /// `\ifnum`, `\iffoo`…: keeps the part that LaTeX would show.
    pub(super) fn condition(&mut self, name: &str, out: &mut Markup) {
        let name = &name[2..];
        let known = match name {
            "num" | "odd" => {
                let mut test = String::new();
                loop {
                    while self.reader.expand() {}
                    match self.reader.peek().cloned() {
                        Some(Tok::Char(c)) if c.is_ascii_digit() || "<>=-".contains(c) => {
                            test.push(c)
                        }
                        // A space ends the second number.
                        Some(Tok::Space(_))
                            if !test.contains(['<', '>', '='])
                                || test.ends_with(['<', '>', '=']) => {}
                        _ => break,
                    }
                    self.reader.next();
                }
                let numbers: Vec<i64> = test
                    .split(['<', '>', '='])
                    .filter_map(|n| n.parse().ok())
                    .collect();
                match (numbers.as_slice(), name) {
                    ([a], "odd") => Some(a % 2 != 0),
                    ([a, b], _) if test.contains('<') => Some(a < b),
                    ([a, b], _) if test.contains('>') => Some(a > b),
                    ([a, b], _) => Some(a == b),
                    _ => None,
                }
            }
            "AMC@catalog" => {
                self.note(Reason::Option, "\\ifAMC@catalog");
                Some(false)
            }
            "AMC@correc" | "AMC@ensemble" | "AMC@correchead" => None,
            _ => self.conditions.get(name).copied(),
        };
        let mut parts = [vec![], vec![]];
        let mut part = 0;
        let mut depth = 0;
        while let Some(tok) = self.reader.next() {
            if let Tok::Cmd(command) = &tok {
                match command.as_str() {
                    "fi" if depth == 0 => break,
                    "exemplairepair" => depth += 1,
                    "else" if depth == 0 => {
                        part = 1;
                        continue;
                    }
                    "fi" => depth -= 1,
                    _ if command.starts_with("if") && command != "ifthenelse" => depth += 1,
                    _ => {}
                }
            }
            parts[part].push(Token {
                tok,
                line: self.reader.line,
            });
        }
        let [yes, no] = parts;
        match (known, name) {
            (Some(value), _) => self.reader.push(if value { yes } else { no }),
            (None, "exemplairepair") => {
                // Despite its name, it is true for the odd numbers.
                let odd = self.run(yes);
                let even = self.run(no);
                out.code(&format!(
                    "by-parity(odd: {}, even: {})",
                    content(&odd),
                    content(&even)
                ));
            }
            (None, "AMC@correc" | "AMC@correchead") => {
                let yes = self.run(yes);
                let no = self.run(no);
                if !yes.trim().is_empty() {
                    out.code(&format!("solution-only{}", content(&yes)));
                }
                if !no.trim().is_empty() {
                    out.code(&format!("subject-only{}", content(&no)));
                }
            }
            _ => {
                let latex = format!(
                    "\\if{name} {}\\else {}\\fi",
                    lex::source(&yes),
                    lex::source(&no)
                );
                self.lost(&latex, out);
            }
        }
    }

    // -----------------------------------------------------------------------
    // Environments
}

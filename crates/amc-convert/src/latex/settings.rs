//! What the preamble changes: options, lengths and macros of AMC.

use super::*;

impl Converter<'_> {
    /// Commands of the preamble, that a document may also have in its body.
    pub(super) fn setting(&mut self, name: &str, out: &mut Markup) -> bool {
        match name {
            "documentclass" | "LoadClass" => {
                let options = self
                    .reader
                    .optional()
                    .map(|o| lex::source(&o))
                    .unwrap_or_default();
                let class = self.reader.text_argument();
                let is_european = options.contains("paper") || class.starts_with("scr");
                if !is_european {
                    self.settings.set("paper", "\"us-letter\"");
                }
                for option in options.split(',').map(str::trim) {
                    match option {
                        "a4paper" | "10pt" | "" => {}
                        "11pt" | "12pt" => {
                            self.points = if option == "11pt" { 11. } else { 12. };
                            self.settings.set("size", option);
                        }
                        "landscape" => self.settings.set("flipped", "true"),
                        _ if paper_name(option).is_some() => {
                            self.settings
                                .set("paper", string(paper_name(option).unwrap_or_default()));
                        }
                        "twoside" => {
                            self.conditions.insert("@twoside".into(), true);
                        }
                        "french" | "francais" => self.is_french = true,
                        "twocolumn" => {
                            self.has_columns = true;
                            self.settings.set("columns", "2");
                        }
                        _ => {}
                    }
                }
                if !["article", "scrartcl", "extarticle", "report", "minimal"]
                    .contains(&class.as_str())
                {
                    self.note(Reason::Preamble, &format!("\\documentclass{{{class}}}"));
                }
            }
            "usepackage" | "RequirePackage" => self.package(),
            "newcommand"
            | "renewcommand"
            | "providecommand"
            | "DeclareRobustCommand"
            | "newcommandx" => {
                if let Some((command, found)) = self.reader.new_command() {
                    let is_new =
                        name == "providecommand" && self.reader.macros.contains_key(&command);
                    if !is_new {
                        self.define(command, found);
                    }
                }
            }
            "def" | "gdef" | "edef" | "xdef" => {
                if let Some((command, found)) = self.reader.definition() {
                    self.define(command, found);
                }
            }
            "let" => {
                self.reader.skip_spaces();
                let new = self.reader.next();
                self.reader.take_char('=');
                let old = self.reader.next();
                if let (Some(Tok::Cmd(new)), Some(old)) = (new, old) {
                    let found = match &old {
                        Tok::Cmd(old) => self.reader.macros.get(old).cloned(),
                        _ => None,
                    };
                    let line = self.reader.line;
                    let found = found.unwrap_or_else(|| Macro {
                        body: vec![Token { tok: old, line }],
                        ..Macro::default()
                    });
                    self.reader.macros.insert(new, found);
                }
            }
            "DeclareMathOperator" => {
                let star = if self.reader.take_char('*') { "*" } else { "" };
                let command = self.reader.argument();
                let body = lex::source(&self.reader.argument());
                if let Some(Tok::Cmd(command)) = command.first().map(|t| t.tok.clone()) {
                    let body = lex::tokens(
                        &format!("\\operatorname{star}{{{body}}}"),
                        self.reader.line,
                        &[],
                    );
                    self.reader.macros.insert(
                        command,
                        Macro {
                            body,
                            ..Macro::default()
                        },
                    );
                }
            }
            "newenvironment" | "renewenvironment" => {
                let (name, found) = self.reader.new_environment(false);
                self.reader.environments.insert(name, found);
            }
            "NewEnviron" | "RenewEnviron" => {
                let (name, found) = self.reader.new_environment(true);
                self.reader.environments.insert(name, found);
            }
            "newif" => {
                if let Some(Tok::Cmd(name)) = self.reader.next() {
                    self.conditions
                        .insert(name.trim_start_matches("if").to_owned(), false);
                }
            }
            "definecolor" => {
                let name = self.reader.text_argument();
                let model = self.reader.text_argument();
                let value = self.reader.text_argument();
                if let Some(color) = text::color_model(&model, &value) {
                    self.colors.insert(name, color);
                }
            }
            "colorlet" => {
                let name = self.reader.text_argument();
                let value = self.reader.text_argument();
                if let Some(color) = text::named_color(&value, &self.colors) {
                    self.colors.insert(name, color);
                }
            }
            "newlength" | "newcounter" | "newdimen" | "newcount" | "newsavebox" | "newtoks"
            | "newskip" => {
                self.reader.argument();
                self.reader.optional();
            }
            "setlength" | "addtolength" => {
                let target = lex::source(&self.reader.argument());
                let value = lex::source(&self.reader.argument());
                self.set_length(
                    target.trim().trim_start_matches('\\'),
                    &value,
                    name == "addtolength",
                    out,
                );
            }
            "geometry" => {
                let options = self.reader.argument();
                self.geometry(options);
            }
            "input" | "include" => {
                let file = match self.reader.braced() {
                    Some(file) => lex::source(&file),
                    None => {
                        let mut file = String::new();
                        while let Some(Tok::Char(c)) = self.reader.peek().cloned() {
                            file.push(c);
                            self.reader.next();
                        }
                        file
                    }
                };
                let file = file.trim();
                match (self.load)(file).or_else(|| (self.load)(&format!("{file}.tex"))) {
                    Some(source) if self.inputs < INPUT_DEPTH => {
                        self.inputs += 1;
                        let line = self.reader.line;
                        let mut tokens = lex::tokens(&source, 1, &self.raw);
                        tokens.iter_mut().for_each(|t| t.line = line);
                        self.reader.push(tokens);
                    }
                    _ => self.note(Reason::File, &format!("\\{name}{{{file}}}")),
                }
            }
            "AMCrandomseed" => {
                let seed = self.reader.text_argument();
                if self.has_exam {
                    out.block(&format!("random-seed({seed})"))
                } else {
                    self.settings.set("seed", seed)
                }
            }
            "scoringDefaultS" | "baremeDefautS" | "scoringDefaultM" | "baremeDefautM" => {
                let value = self.reader.text_argument();
                let kind = if name.ends_with('S') {
                    "single"
                } else {
                    "multiple"
                };
                self.settings
                    .merge("scoring", &[format!("{kind}: {}", string(&value))]);
            }
            "AMCnumericOpts" => {
                let options = self.reader.argument();
                let options = self.numeric_options(options);
                self.settings.merge("numeric", &options);
            }
            "AMCopenOpts" => {
                let options = self.reader.argument();
                let options = self.open_options(options);
                self.settings.merge("open", &options);
            }
            "AMCboxStyle" | "AMCboxDimensions" => {
                let options = self.reader.argument();
                let options = self.box_options(options);
                self.settings.merge("box-style", &options);
            }
            "AMCtext" => {
                let name = self.reader.text_argument();
                let text = self.argument();
                let key = match name.as_str() {
                    "none" => "none-correct",
                    "namesurname" => "name",
                    "explain" => "explanation",
                    "corrected" => "solution",
                    "catalog" => "catalog",
                    // Those of the documents that are not for an exam.
                    "draft" | "message" => return true,
                    _ => {
                        self.note(
                            Reason::Option,
                            &format!("\\AMCtext{{{name}}}{{{}}}", text.trim()),
                        );
                        return true;
                    }
                };
                self.settings
                    .merge("texts", &[format!("{key}: {}", content(text.trim()))]);
            }
            "AMCboxColor" => {
                let color = self.reader.text_argument();
                let color = self.color(&color);
                self.settings
                    .merge("box-style", &[format!("color: {color}")]);
            }
            "AMCsetFoot" => {
                let foot = self.reader.argument();
                let foot = self.run(foot);
                self.settings.set("footer", content(&foot));
            }
            "AMCstudentslistfile" => {
                let file = self.reader.text_argument();
                let key = self.reader.text_argument();
                self.settings.set("students-list", string(&file));
                self.settings.set("students-key", string(&key));
            }
            "AMCidsPosition" => {
                let options = self.reader.argument();
                for (key, value) in self.keys(options) {
                    if key == "pos" {
                        self.settings.set("id-position", string(&plain(&value)));
                    } else {
                        self.note(Reason::Option, &format!("\\AMCidsPosition{{{key}}}"));
                    }
                }
            }
            "AMCBoxedAnswers" => {
                self.has_boxed_answers = true;
                if self.depth == 0 && !self.has_exam {
                    self.settings.set("boxed-answers", "true");
                }
            }
            "AMCbloc" => self.settings.set("box", "true"),
            "AMCnobloc" => self.settings.set("box", "false"),
            "AMCquestionNumberfalse" | "AMCquestionNumbertrue" => {
                self.conditions
                    .insert("AMCquestionNumber".into(), name.ends_with("true"));
            }
            "AMCinterIrep" | "AMCinterBrep" | "AMCinterBquest" | "AMCinterIquest"
            | "AMCpostOquest" | "AMCpostNquest" | "AMChorizAnswerSep" | "AMChorizBoxSep"
            | "AMCformHSpace" | "AMCformVSpace" | "parindent" | "parskip" | "AMCcodeHspace"
            | "AMCcodeVspace" | "multicolsep" | "columnsep" | "columnseprule" | "baselineskip"
            | "topskip" | "tabcolsep" | "arrayrulewidth" | "fboxsep" | "fboxrule" => {
                let value = self.length_tokens();
                self.set_length(name, &value, false, out);
            }
            "AtBeginDocument" => {
                let tokens = self.reader.argument();
                self.start.extend(tokens);
            }
            "AtEndDocument" => {
                let tokens = self.reader.argument();
                self.end.extend(tokens);
            }
            "date" | "author" | "title" => {
                self.reader.optional();
                let text = self.reader.argument();
                self.titles.insert(name.to_owned(), text);
            }
            "frenchsetup" | "frenchbsetup" => {
                let options = lex::source(&self.reader.argument());
                let has = |name: &str| {
                    options
                        .split(',')
                        .map(|o| o.replace(' ', ""))
                        .any(|o| o == name || o == format!("{name}=true"))
                };
                if has("StandardLists") || has("StandardLayout") {
                    self.settings.remove("french-lists");
                } else {
                    self.note(Reason::Preamble, &format!("\\{name}{{{options}}}"));
                }
            }
            "DTLloaddb" | "DTLloadrawdb" | "DTLsetseparator" | "DTLread" => self.list_file(name),
            "FPeval"
            | "FPset"
            | "pgfmathsetmacro"
            | "pgfmathtruncatemacro"
            | "FPrandom"
            | "pgfmathrandominteger" => {
                self.computation(name, out);
            }
            "FPseed" | "pgfmathsetseed" => {
                if name == "FPseed" {
                    self.length_tokens();
                } else {
                    self.reader.argument();
                }
            }
            _ if IGNORED.contains(&name) => {}
            _ => {
                if let Some((_, count)) = IGNORED_WITH.iter().find(|(n, _)| *n == name) {
                    self.reader.take_char('*');
                    self.reader.optional();
                    for _ in 0..*count {
                        self.reader.argument();
                    }
                    return true;
                }
                for (suffix, value) in [("true", true), ("false", false)] {
                    if let Some(condition) = name.strip_suffix(suffix)
                        && self.conditions.contains_key(condition)
                        && !condition.is_empty()
                    {
                        self.conditions.insert(condition.to_owned(), value);
                        return true;
                    }
                }
                return false;
            }
        }
        true
    }

    /// `\FPeval\name{…}` and the same with other packages.
    pub(super) fn computation(&mut self, command: &str, out: &mut Markup) {
        let name = lex::source(&self.reader.argument());
        let name = name.trim().trim_start_matches('\\').to_owned();
        let value = match command {
            "FPrandom" => "random".into(),
            "pgfmathrandominteger" => {
                let from = lex::source(&self.reader.argument());
                format!("random({from},{})", lex::source(&self.reader.argument()))
            }
            "pgfmathtruncatemacro" => format!("trunc({},0)", lex::source(&self.reader.argument())),
            _ => lex::source(&self.reader.argument()),
        };
        match expression::convert(&value, &self.variables, self.draws + 1) {
            Some(found) if name.chars().all(|c| c.is_ascii_alphabetic()) => {
                if found.draws > 0 {
                    // They are drawn in another way: the numbers are not the same.
                    self.note(Reason::Changed, &format!("\\{command}\\{name}"));
                }
                self.draws += found.draws;
                if !self.variables.contains(&name) {
                    self.variables.push(name.clone());
                }
                self.reader.macros.remove(&name);
                // The arguments of the question may use it.
                let code = format!("let {name} = {}", found.code);
                match self.questions.last_mut() {
                    Some(question) => question.definitions.push(code),
                    None => out.block(&code),
                }
            }
            _ => self.lost(&format!("\\{command}\\{name}{{{value}}}"), out),
        }
    }

    /// The tokens of a length after its name, such as `=2ex plus 1ex`.
    pub(super) fn length_tokens(&mut self) -> String {
        let mut value = String::new();
        self.reader.take_char('=');
        self.reader.skip_spaces();
        loop {
            match self.reader.peek() {
                Some(Tok::Char(c)) if c.is_ascii_alphanumeric() || "+-.".contains(*c) => {
                    value.push(*c)
                }
                Some(Tok::Space(false)) if value.ends_with(char::is_alphabetic) => {
                    let next = self.reader.peek_after_spaces();
                    if !matches!(next, Some(Tok::Char('p' | 'm'))) {
                        break;
                    }
                    value.push(' ');
                }
                Some(Tok::Cmd(name))
                    if value.is_empty() || value.ends_with(|c: char| c.is_ascii_digit()) =>
                {
                    value += &format!("\\{name}");
                    self.reader.next();
                    break;
                }
                _ => break,
            }
            self.reader.next();
        }
        value
    }

    pub(super) fn package(&mut self) {
        let options = self.reader.optional().unwrap_or_default();
        let names = self.reader.text_argument();
        for name in names.split(',').map(str::trim) {
            match name {
                "automultiplechoice" => self.amc_options(options.clone()),
                "babel" => {
                    let languages = lex::source(&options);
                    self.is_french |=
                        languages.contains("french") || languages.contains("francais");
                    // Its last language, or its main one, decides.
                    let main = languages.split("main=").nth(1).unwrap_or(&languages);
                    let main = if languages.contains("main=") {
                        main.split(',').next()
                    } else {
                        main.split(',').rfind(|l| !l.trim().is_empty())
                    };
                    let is_main = main.map_or(self.is_french, |l| {
                        ["french", "francais", "frenchb", "acadian"].contains(&l.trim())
                    });
                    if is_main {
                        self.settings.set("french-lists", "true");
                    }
                }
                "geometry" => self.geometry(options.clone()),
                "enumitem" | "paralist" => self.has_spaced_lists = true,
                "libertine" | "libertinus" => self.settings.set("font", "\"Libertinus Serif\""),
                "fancyhdr" | "times" | "mathptmx" | "helvet" | "lmodern" | "" => {}
                _ => {}
            }
        }
    }

    pub(super) fn amc_options(&mut self, options: Vec<Token>) {
        for (name, value) in self.keys(options) {
            let value = plain(&value);
            match name.as_str() {
                "francais" => self.settings.set("lang", "\"fr\""),
                "lang" => self.settings.set("lang", string(&value.to_lowercase())),
                "box" | "bloc" => self.settings.set("box", "true"),
                "completemulti" => self.settings.set("complete-multiple", "true"),
                "separateanswersheet" | "ensemble" => self.settings.set("separate", "true"),
                "noshuffle" | "ordre" => self.settings.set("shuffle", "false"),
                "noshufflegroups" => self.settings.set("shuffle-groups", "false"),
                "fullgroups" => self.settings.set("full-groups", "true"),
                "insidebox" => self.settings.set("inside-box", "true"),
                "outsidebox" => self.settings.set("outside-box", "true"),
                "digits" | "chiffres" => self.settings.set("letters", "\"1\""),
                "postcorrect" => self.settings.set("postcorrect", "true"),
                "automarks" => self.settings.set("auto-marks", "true"),
                "asbox" => self.settings.set("sheet-box", "true"),
                "answers" | "correc" | "indivanswers" | "correcindiv" | "init" | "calibration"
                | "catalog" | "" => {}
                _ => self.note(
                    Reason::Option,
                    &format!("\\usepackage[{name}]{{automultiplechoice}}"),
                ),
            }
        }
    }

    pub(super) fn geometry(&mut self, options: Vec<Token>) {
        let mut margins = vec![];
        let mut paper = [None, None];
        for (name, value) in self.keys(options) {
            let value = plain(&value);
            let name = if name == "paper" { value.clone() } else { name };
            let Some(length) = length::parse(&value).filter(|_| !value.is_empty()) else {
                match name.as_str() {
                    "a4paper" => self.settings.remove("paper"),
                    name if paper_name(name).is_some() => {
                        self.settings
                            .set("paper", string(paper_name(name).unwrap_or_default()));
                    }
                    "landscape" => self.settings.set("flipped", "true"),
                    _ => self.note(Reason::Option, &format!("\\geometry{{{name}={value}}}")),
                }
                continue;
            };
            let sides: &[&str] = match name.as_str() {
                "hmargin" => &["left", "right"],
                "vmargin" => &["top", "bottom"],
                "margin" => &["left", "right", "top", "bottom"],
                "left" | "lmargin" | "inner" => &["left"],
                "right" | "rmargin" | "outer" => &["right"],
                "top" | "tmargin" => &["top"],
                "bottom" | "bmargin" => &["bottom"],
                "headsep" => {
                    self.settings.set("head-space", length);
                    continue;
                }
                "footskip" => {
                    self.settings.set("foot-space", length);
                    continue;
                }
                "headheight" | "marginparwidth" | "marginparsep" => continue,
                "paperwidth" | "paperheight" => {
                    paper[usize::from(name == "paperheight")] = Some(length);
                    continue;
                }
                _ => {
                    self.note(Reason::Option, &format!("\\geometry{{{name}={value}}}"));
                    continue;
                }
            };
            margins.extend(sides.iter().map(|side| format!("{side}: {length}")));
        }
        if let [Some(width), Some(height)] = paper {
            self.settings.set("paper", format!("({width}, {height})"));
        }
        if !margins.is_empty() {
            self.settings.merge("margin", &margins);
        }
    }

    pub(super) fn set_length(&mut self, name: &str, value: &str, is_added: bool, out: &mut Markup) {
        let Some(length) = length::parse(value).filter(|_| !is_added) else {
            return self.note(
                Reason::Option,
                &format!("\\setlength{{\\{name}}}{{{value}}}"),
            );
        };
        self.lengths.insert(name.to_owned(), length.clone());
        let option = match name {
            "parindent" => {
                if self.has_exam {
                    out.block(&format!("set par(first-line-indent: {length})"));
                } else {
                    self.settings.set("indent", length);
                }
                return;
            }
            "parskip" => "paragraph",
            "AMCinterIrep" => "answer",
            "AMCinterBrep" => "boxed-answer",
            "AMCinterBquest" => "question",
            "AMCinterIquest" => "loose-question",
            "AMCpostOquest" => "after-open",
            "AMCpostNquest" => "after-numeric",
            "AMChorizAnswerSep" => "between-answers",
            "AMChorizBoxSep" => "after-box",
            "AMCformHSpace" => "sheet-answer",
            "AMCformVSpace" => "sheet-question",
            "AMCcodeHspace" => "code-column",
            "AMCcodeVspace" => "code-row",
            "columnsep" => "columns",
            "fboxsep" | "fboxrule" | "multicolsep" | "columnseprule" | "tabcolsep"
            | "arrayrulewidth" | "topskip" => return,
            _ => {
                return self.note(
                    Reason::Option,
                    &format!("\\setlength{{\\{name}}}{{{value}}}"),
                );
            }
        };
        self.settings
            .merge("spacing", &[format!("{option}: {length}")]);
    }

    /// Remembers a macro, or reads what it changes in AMC.
    pub(super) fn define(&mut self, name: String, found: Macro) {
        let marks = |tokens: &[Token], names: &[&str]| -> Vec<Token> {
            let arguments: Vec<Vec<Token>> = names
                .iter()
                .map(|n| {
                    vec![Token {
                        tok: Tok::Verb(format!("\u{e005}{n}")),
                        line: 0,
                    }]
                })
                .collect();
            crate::reader::replace(tokens, &arguments, 0)
        };
        let line_height = |converter: &mut Self, tokens| converter.run(tokens).trim().to_owned();
        match name.as_str() {
            "AMCbeginQuestion" if found.body.is_empty() => {
                self.conditions.insert("AMCquestionNumber".into(), false);
            }
            "AMCbeginQuestion" => {
                let body = line_height(self, marks(&found.body, &["number", "symbol"]));
                self.settings.set(
                    "question-format",
                    format!("(number, symbol) => {}", content(&(body + " "))),
                );
            }
            "AMCformQuestion" => {
                let body = line_height(self, marks(&found.body, &["number"]));
                self.settings
                    .set("sheet-format", format!("number => {}", content(&body)));
            }
            "AMCformBeforeQuestion" => {
                let body = lex::source(&found.body);
                let length = body
                    .split("\\vspace{")
                    .nth(1)
                    .and_then(|t| t.split('}').next())
                    .and_then(length::parse);
                match length {
                    Some(length) => self
                        .settings
                        .merge("spacing", &[format!("sheet-question: {length}")]),
                    None if body.trim().trim_start_matches("\\par").trim().is_empty() => {}
                    None => self.note(Reason::Option, &format!("\\def\\{name}{{{body}}}")),
                }
            }
            "AMCformAnswer" => {
                let body = lex::source(&found.body);
                let length = body
                    .split("\\hspace{")
                    .nth(1)
                    .and_then(|t| t.split('}').next())
                    .and_then(length::parse);
                match length {
                    Some(length) => self
                        .settings
                        .merge("spacing", &[format!("sheet-answer: {length}")]),
                    None => self.note(Reason::Option, &format!("\\def\\{name}{{{body}}}")),
                }
            }
            "AMCchoiceLabel" => {
                let body = lex::source(&found.body);
                let pattern = [
                    ("Alph", "A"),
                    ("alph", "a"),
                    ("arabic", "1"),
                    ("Roman", "I"),
                    ("roman", "i"),
                ]
                .iter()
                .find(|(n, _)| body.trim() == format!("\\{n}{{#1}}"));
                match pattern {
                    Some((_, letter)) => self.settings.set("letters", string(letter)),
                    None if body.trim().is_empty() => self.settings.set("letters", "none"),
                    None => self.note(Reason::Option, &format!("\\def\\{name}#1{{{body}}}")),
                }
            }
            "AMCchoiceLabelFormat" | "AMCoutsideLabelFormat" => {
                let body = line_height(self, marks(&found.body, &["letter"]));
                let option = if name.contains("outside") {
                    "outside-format"
                } else {
                    "letter-format"
                };
                self.settings
                    .set(option, format!("letter => {}", content(&body)));
            }
            "AMCanswer" => {
                let body = line_height(self, marks(&found.body, &["square", "body"]));
                self.settings.set(
                    "answer-format",
                    format!("(square, body) => {}", content(&(body + " "))),
                );
            }
            "AMCbeginAnswer" | "AMCendAnswer" if found.body.is_empty() => {}
            "AMCdecimalPoint" => {
                let body = self.run(found.body);
                self.settings
                    .merge("numeric", &[format!("point: {}", content(&body))]);
            }
            "AMCexponent" => {
                let body = self.run(found.body);
                self.settings
                    .merge("numeric", &[format!("exponent-text: {}", content(&body))]);
            }
            "AMCotextReserved" => {
                let body = self.run(found.body);
                self.settings
                    .merge("open", &[format!("reserved: {}", content(&body))]);
            }
            "AMCntextGoto" | "AMCotextGoto" | "AMCbotextGoto" => {
                let body = self.run(found.body);
                let kind = match name.as_bytes()[3] {
                    b'n' => "numeric",
                    b'o' => "open",
                    _ => "box",
                };
                self.settings
                    .merge("notes", &[format!("{kind}: {}", content(&body))]);
            }
            "multiSymbole" => {
                let body = self.run(found.body);
                self.settings.set("symbol", content(&body));
            }
            "AMCIntervalFormat" => {
                let body = self.run(marks(&found.body, &["from", "to"]));
                self.settings.set(
                    "interval-format",
                    format!("(from, to) => {}", content(&body)),
                );
            }
            _ => {
                self.reader.macros.insert(name, found);
            }
        }
    }

    // -----------------------------------------------------------------------
    // Body
}

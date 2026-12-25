//! The questions and the sheets.

use super::*;

impl Converter<'_> {
    pub(super) fn amc_environment(&mut self, name: &str, out: &mut Markup) -> bool {
        match name {
            "question" | "questionmult" | "questionmultx" => self.question(name, out),
            "reponses" | "choices" | "reponseshoriz" | "choiceshoriz" | "reponsesperso"
            | "choicescustom" => {
                self.choices(name, out);
            }
            "examcopy" | "copieexamen" => {
                let copies = self
                    .reader
                    .optional()
                    .map_or("5".into(), |c| lex::source(&c));
                let body = self.reader.environment_body(name);
                self.exam(&copies, body, out);
            }
            _ => return false,
        }
        true
    }

    pub(super) fn exam(&mut self, copies: &str, body: Vec<Token>, out: &mut Markup) {
        let count = copies.trim().parse::<u32>().unwrap_or_else(|_| {
            self.note(Reason::Option, &format!("\\onecopy{{{copies}}}"));
            1
        });
        self.has_exam = true;
        let draws = std::mem::take(&mut self.draws);
        let mut inside = self.run(body).trim().to_owned();
        if std::mem::replace(&mut self.draws, draws) > 0 {
            inside = format!("#randomized(random => {})", content(&(inside + "\n")));
        }
        out.paragraph();
        out.formula(&format!("{}{}{}", EXAM[0], self.exams.len(), EXAM[1]));
        out.paragraph();
        self.exams.push((count, inside));
    }

    pub(super) fn question(&mut self, environment: &str, out: &mut Markup) {
        let symbol = self.reader.optional();
        let name = self.reader.text_argument();
        let body = self.reader.environment_body(environment);
        let is_apart = starts_with_paragraph(&body);
        self.has_common |= !self.has_exam && self.list_depth == 0;
        self.questions.push(Question::default());
        let inside = self.run(body);
        let mut question = self.questions.pop().unwrap();
        let symbol = symbol.map(|s| self.run(s));
        // A paragraph that ends just after the number of the question.
        let is_apart = is_apart && self.conditions.get("AMCquestionNumber") != Some(&false);
        let mut inside = inside.trim().to_owned();
        let mut options = vec![];
        let mut answers = vec![];
        let mark = |i: usize| format!("{}{i}{}", ANSWERS[0], ANSWERS[1]);
        let is_simple = question.answers.len() == 1 && inside.ends_with(&mark(0));
        let mut function = "question";
        let mut target = None;
        if is_simple && !matches!(question.answers[0], Answers::Other(_)) {
            match question.answers.pop().unwrap() {
                Answers::Choices {
                    options: more,
                    answers: list,
                } => {
                    options.extend(more);
                    answers = list;
                    inside.truncate(inside.len() - mark(0).len());
                }
                Answers::Numeric {
                    target: number,
                    options: more,
                } if environment == "questionmultx" => {
                    function = "numeric";
                    target = Some(number);
                    options.extend(more);
                    inside.truncate(inside.len() - mark(0).len());
                }
                numeric => question.answers.push(numeric),
            }
        }
        for (i, list) in question.answers.into_iter().enumerate() {
            let code = match list {
                Answers::Other(code) => code,
                Answers::Numeric { target, options } => {
                    format!(
                        "numeric-answer({})",
                        [vec![target], options].concat().join(", ")
                    )
                }
                Answers::Choices { options, answers } => {
                    format!("choices({})", arguments(&options, &answers))
                }
            };
            inside = inside.replace(&mark(i), &format!("#{code}"));
        }
        let mut settings = vec![];
        if function == "question" {
            if environment != "question" {
                settings.push("multiple: true".into());
            }
            if environment == "questionmultx" {
                settings.push("symbol: none".into());
            } else if let Some(symbol) = symbol {
                settings.push(format!("symbol: {}", content(&symbol)));
            }
        }
        if question.survey {
            settings.push("survey: true".into());
        }
        if !question.scoring.is_empty() {
            settings.push(format!("scoring: {}", string(&question.scoring.join(","))));
        }
        if self.conditions.get("AMCquestionNumber") == Some(&false) {
            settings.push("numbered: false".into());
        }
        settings.extend(question.options);
        settings.extend(options);
        if let Some(explanation) = question.explanation {
            settings.push(format!("explanation: {}", content(&explanation)));
        }
        let mut first = vec![string(&name)];
        first.extend(target);
        first.extend(settings);
        for definition in question.definitions {
            out.block(&definition);
        }
        let code = format!("{function}({})", arguments(&first, &answers));
        let start = if is_apart { "\n  #parbreak()" } else { "" };
        out.block(&format!("{code}[{start}\n{}\n]", indent(inside.trim())));
    }

    /// The boxes of a question, whose place is marked in its text.
    pub(super) fn add_answers(&mut self, answers: Answers, out: &mut Markup) {
        let Some(question) = self.questions.last_mut() else {
            return;
        };
        question.answers.push(answers);
        let mark = format!("{}{}{}", ANSWERS[0], question.answers.len() - 1, ANSWERS[1]);
        out.line();
        out.formula(&mark);
        out.line();
    }

    pub(super) fn choices(&mut self, environment: &str, out: &mut Markup) {
        let order = self
            .reader
            .optional()
            .map(|o| lex::source(&o))
            .unwrap_or_default();
        let body = self.reader.environment_body(environment);
        let mut options = vec![];
        if order.trim() == "o" {
            options.push("shuffle: false".into());
        }
        if environment.ends_with("horiz") {
            options.push("layout: \"horizontal\"".into());
        } else if environment.ends_with("custom") || environment.ends_with("perso") {
            options.push("layout: \"custom\"".into());
        }
        if self.has_boxed_answers && !environment.ends_with("horiz") {
            options.push("boxed: true".into());
        }
        let (answers, last) = self.answers(body);
        if !last.is_empty() {
            options.push(format!("last: (\n{},\n)", indent(&last.join(",\n"))));
        }
        self.add_answers(Answers::Choices { options, answers }, out);
    }

    /// Reads answers, then those that stay at the end.
    pub(super) fn answers(&mut self, body: Vec<Token>) -> (Vec<String>, Vec<String>) {
        let rest = self.reader.swap(body);
        let mut lists = [vec![], vec![]];
        let mut list = 0;
        let mut other = Markup::default();
        while let Some(tok) = self.reader.peek().cloned() {
            if self.reader.expand() {
                continue;
            }
            match tok {
                Tok::Cmd(name)
                    if ["bonne", "correctchoice", "mauvaise", "wrongchoice"]
                        .contains(&name.as_str()) =>
                {
                    self.reader.next();
                    let label = self.reader.optional();
                    let label = label.map(|l| self.run(l)).filter(|l| !l.trim().is_empty());
                    self.answer_scoring = Some(vec![]);
                    let body = self.argument();
                    while matches!(self.reader.peek_after_spaces(), Some(Tok::Cmd(n)) if n == "scoring" || n == "bareme")
                    {
                        self.reader.skip_spaces();
                        self.reader.next();
                        let scoring = self.reader.text_argument();
                        self.answer_scoring.as_mut().unwrap().push(scoring);
                    }
                    let scoring = self.answer_scoring.take().unwrap_or_default();
                    let mut options = vec![];
                    if let Some(label) = label {
                        let label = label.trim();
                        let is_text = !label.contains(['#', '$', '\\', '*', '_']);
                        options.push(format!(
                            "label: {}",
                            if is_text {
                                string(label)
                            } else {
                                content(label)
                            }
                        ));
                    }
                    if !scoring.is_empty() {
                        options.push(format!("scoring: {}", string(&scoring.join(","))));
                    }
                    let function = if name.starts_with(['b', 'c']) {
                        "good"
                    } else {
                        "bad"
                    };
                    let options = if options.is_empty() {
                        String::new()
                    } else {
                        format!("({})", options.join(", "))
                    };
                    let body = body.trim();
                    lists[list].push(format!("{function}{options}{}", content(body)));
                }
                Tok::Cmd(name) if name == "lastchoices" || name == "alafin" => {
                    self.reader.next();
                    list = 1;
                }
                Tok::Cmd(name) if name == "AMCIntervals" || name == "choixIntervalles" => {
                    self.reader.next();
                    let numbers: Vec<_> = (0..4)
                        .map(|_| {
                            let number = self.reader.text_argument();
                            self.number(&number)
                        })
                        .collect();
                    lists[list].push(format!("..intervals({})", numbers.join(", ")));
                }
                Tok::Open => {
                    self.reader.next();
                    let group = self.reader.group();
                    self.reader.push(group);
                }
                Tok::Comment(comment) => {
                    self.reader.next();
                    // After the comma of the previous answer.
                    lists[list].push(format!("// {comment}"));
                }
                Tok::Cmd(name) if name == "setlength" || name == "vspace" || name == "itemsep" => {
                    self.reader.next();
                    let latex = self.unknown_source(&name);
                    self.note(Reason::Option, &latex);
                }
                _ => self.step(&mut other),
            }
        }
        self.reader.restore(rest);
        if !other.is_empty() {
            self.note(Reason::Lost, other.out.trim());
        }
        let [answers, last] = lists;
        (answers, last)
    }

    pub(super) fn amc_command(&mut self, name: &str, out: &mut Markup) -> bool {
        match name {
            "onecopy" | "exemplaire" => {
                let copies = self.reader.text_argument();
                let body = self.reader.argument();
                self.exam(&copies, body, out);
            }
            "element" => {
                let group = self.reader.text_argument();
                let draws = std::mem::take(&mut self.draws);
                let has_common = self.has_common;
                let inside = self.argument();
                self.has_common = has_common;
                let is_random = std::mem::replace(&mut self.draws, draws) > 0;
                out.block(&if is_random {
                    format!(
                        "element({}, random => {})",
                        string(&group),
                        content(&format!("{inside}\n"))
                    )
                } else {
                    format!("element({}){}", string(&group), content(&inside))
                });
            }
            "shufflegroup" | "melangegroupe" | "cleargroup" => {
                let group = self.reader.text_argument();
                let function = if name == "cleargroup" {
                    "clear-group"
                } else {
                    "shuffle-group"
                };
                out.block(&format!("{function}({})", string(&group)));
            }
            "shufflegroupslice" => {
                let group = self.reader.text_argument();
                let from = self.reader.text_argument();
                let to = self.reader.text_argument();
                out.block(&format!(
                    "shuffle-group({}, from: {from}, to: {to})",
                    string(&group)
                ));
            }
            "insertgroup" | "restituegroupe" | "insertgroupfrom" | "copygroup"
            | "copygroupfrom" => {
                let count = self.reader.optional().map(|c| self.reader.plain(c));
                let group = self.reader.text_argument();
                let mut arguments = vec![string(&group)];
                if name.starts_with("copy") {
                    arguments.push(string(&self.reader.text_argument()));
                }
                arguments.extend(count.filter(|c| c != "-1").map(|c| format!("count: {c}")));
                if name.ends_with("from") {
                    arguments.push(format!("from: {}", self.reader.text_argument()));
                }
                self.has_common |=
                    !self.has_exam && self.list_depth == 0 && !name.starts_with("copy");
                let function = if name.starts_with("copy") {
                    "copy-group"
                } else {
                    "insert-group"
                };
                out.block(&format!("{function}({})", arguments.join(", ")));
            }
            "setdefaultgroupmode" | "setgroupmode" => {
                let group = (name == "setgroupmode").then(|| self.reader.text_argument());
                let mode = self.reader.text_argument();
                let mode = match mode.as_str() {
                    "withreplacement" => "with-replacement",
                    "withoutreplacement" => "without-replacement",
                    mode => mode,
                };
                match group {
                    Some(group) => out.block(&format!(
                        "group-mode({}, group: {})",
                        string(mode),
                        string(&group)
                    )),
                    None if !self.has_exam => self.settings.set("group-mode", string(mode)),
                    None => out.block(&format!("group-mode({})", string(mode))),
                }
            }
            "scoring" | "bareme" => {
                let scoring = self.reader.text_argument();
                if let Some(answer) = &mut self.answer_scoring {
                    answer.push(scoring);
                } else if let Some(question) = self.questions.last_mut() {
                    question.scoring.push(scoring);
                } else {
                    out.block(&format!("scoring-message({})", string(&scoring)));
                }
            }
            "explain" => {
                let explanation = self.argument();
                if let Some(question) = self.questions.last_mut() {
                    question.explanation = Some(explanation.trim().to_owned());
                }
            }
            "explaincontext" => self.function("solution-only", out),
            "QuestionIndicative" => {
                if let Some(question) = self.questions.last_mut() {
                    question.survey = true;
                }
            }
            "AMCnoCompleteMulti" | "AMCcompleteMulti" => {
                let value = name == "AMCcompleteMulti";
                if let Some(question) = self.questions.last_mut() {
                    question.options.push(format!("complete: {value}"));
                } else {
                    self.settings.set("complete-multiple", value.to_string());
                }
            }
            "AMCdontScan" | "AMCdontAnnotate" | "AMCreTick" => {
                if let Some(question) = self.questions.last_mut() {
                    let option = match name {
                        "AMCdontScan" => "scan: false",
                        "AMCdontAnnotate" => "annotate: false",
                        _ => "retick: true",
                    };
                    question.options.push(option.into());
                }
            }
            "multiSymbole" => out.code("multiple-symbol"),
            "AMCnumericChoices" | "AMCnumericChoicesPlain" => {
                let target = self.reader.text_argument();
                let options = self.reader.argument();
                let options = self.numeric_options(options);
                let target = if target.trim().is_empty() {
                    "none".into()
                } else {
                    self.number(&target)
                };
                self.add_answers(Answers::Numeric { target, options }, out);
            }
            "AMCOpen" | "AMCOpenX" => {
                let options = self.reader.argument();
                let options = self.open_options(options);
                let body = self.reader.argument();
                let (answers, last) = self.answers(body);
                let code = format!(
                    "open-answer({})",
                    arguments(&options, &[answers, last].concat())
                );
                self.add_answers(Answers::Other(code), out);
            }
            "AMCBoxOnly" => {
                let options = self.reader.argument();
                let mut named = vec![];
                for (key, value) in self.keys(options) {
                    match key.as_str() {
                        "help" => named.push(format!("help: {}", content(&self.run_value(value)))),
                        "ordered" => named.push("ordered: true".into()),
                        _ => {}
                    }
                }
                let body = self.reader.argument();
                let (answers, _) = self.answers(body);
                let code = format!("box-only({})", arguments(&named, &answers));
                self.add_answers(Answers::Other(code), out);
            }
            "AMCexternalQuestion" => {
                let name = self.reader.text_argument();
                let maximum = self.reader.text_argument();
                out.block(&format!("external-question({}, {maximum})", string(&name)));
            }
            "AMCcode" | "AMCcodeH" | "AMCcodeGridInt" | "AMCcodeGrid" => {
                let options = self
                    .reader
                    .optional()
                    .map(|o| lex::source(&o))
                    .unwrap_or_default();
                let code = self.reader.text_argument();
                let digits = self.reader.text_argument();
                let mut arguments = vec![string(&code)];
                if name == "AMCcodeGrid" {
                    let columns: Vec<_> = digits.split(',').map(|c| string(c.trim())).collect();
                    arguments.push(format!("characters: ({},)", columns.join(", ")));
                } else {
                    arguments.push(format!("digits: {digits}"));
                }
                let options: Vec<_> = options.split(',').map(str::trim).collect();
                if name == "AMCcodeH"
                    || options.contains(&"h")
                    || options.contains(&"vertical=false")
                {
                    arguments.push("vertical: false".into());
                }
                for option in ["top", "multi"] {
                    if options.contains(&option)
                        || options.contains(&format!("{option}=true").as_str())
                    {
                        arguments.push(format!("{option}: true"));
                    }
                }
                out.at_margin();
                out.code(&format!("student-code({})", arguments.join(", ")));
            }
            "namefield" | "champnom" => {
                let id = self.reader.optional().map(|o| lex::source(&o));
                let inside = self.argument();
                let id = id.map_or(String::new(), |id| format!("(id: {})", string(id.trim())));
                out.at_margin();
                out.code(&format!("name-field{id}{}", content(&inside)));
            }
            "namefielddots" => out.code("name-dots"),
            "AMCdebutFormulaire" | "AMCformBegin" => out.block("answer-sheet-start(to: none)"),
            "AMCcleardoublepage" => {
                self.reader.skip_blank();
                while matches!(
                    self.reader.peek(),
                    Some(Tok::Comment(_) | Tok::Space(_) | Tok::Par)
                ) {
                    self.step(out);
                }
                if !(self.reader.is_command("AMCdebutFormulaire")
                    || self.reader.is_command("AMCformBegin"))
                {
                    out.block("next-sheet-of-paper()");
                } else {
                    self.reader.next();
                    out.block("answer-sheet-start(to: \"odd\")");
                }
            }
            "AMCaddpagesto" => {
                let pages = self.reader.text_argument();
                if pages.parse::<u32>().is_ok() {
                    out.block(&format!("add-pages({pages})"));
                } else {
                    self.lost(&format!("\\AMCaddpagesto{{{pages}}}"), out);
                }
            }
            "AMCform" | "formulaire" => out.block("answer-sheet()"),
            "AMCformS" => out.block("answer-sheet(keep: true)"),
            "AMCformFilter" => {
                let filter = lex::source(&self.reader.argument());
                let kinds: Vec<_> = filter
                    .split("\\AMCifcategory")
                    .skip(1)
                    .filter_map(|part| part.trim().trim_start_matches('{').split('}').next())
                    .map(string)
                    .collect();
                // Such as `!(\AMCifcategory{plain} || \AMCifcategory{numeric})`.
                let filter = filter.trim();
                let is_opposite =
                    filter.starts_with("!(") && filter.ends_with(')') || kinds.len() == 1;
                let is_opposite = is_opposite && filter.starts_with('!');
                if filter.contains('&')
                    || filter.trim_start_matches('!').contains('!')
                    || kinds.is_empty()
                {
                    self.note(Reason::Option, &format!("\\AMCformFilter{{{filter}}}"));
                }
                let option = if is_opposite { "except" } else { "only" };
                out.block(&format!("answer-sheet({option}: ({},))", kinds.join(", ")));
            }
            "AMCtableForm" => {
                let options = self.reader.optional().unwrap_or_default();
                let mut table = vec![];
                for (key, value) in self.keys(options) {
                    let text = plain(&value);
                    let length = || length::parse(&text).unwrap_or("auto".into());
                    table.push(match key.as_str() {
                        "nanswers" => format!("answers: {text}"),
                        "ncols" => format!("columns: {text}"),
                        "idwidth" => format!("title-width: {}", length()),
                        "columnsep" => format!("gutter: {}", length()),
                        "columnseprule" => format!("rule: {}", length()),
                        "headers" => format!("headers: {}", boolean(&text)),
                        "inside" => format!("inside: {}", boolean(&text)),
                        "idtext" => format!("prefix: {}", content(&self.run_value(value))),
                        "idtitle" => format!("title: {}", content(&self.run_value(value))),
                        _ => continue,
                    });
                }
                let table = if table.is_empty() {
                    "true".into()
                } else {
                    format!("({})", table.join(", "))
                };
                out.block(&format!("answer-sheet(table: {table})"));
            }
            "AMCsection" | "AMCsubsection" => {
                let is_star = self.reader.take_char('*');
                let title = self.argument();
                let mut options = vec![];
                if name == "AMCsubsection" {
                    options.push("level: 2");
                }
                if !is_star {
                    options.push("numbered: true");
                }
                let options = if options.is_empty() {
                    String::new()
                } else {
                    format!("({})", options.join(", "))
                };
                out.block(&format!("exam-section{options}{}", content(title.trim())));
            }
            "AMCnumero" => {
                let number = self.reader.text_argument();
                out.block(&format!("number-from({number})"));
            }
            "AMCassociation" => {
                let file = self.reader.optional().map(|f| lex::source(&f));
                let id = self.argument();
                let file = file.map_or(String::new(), |f| format!(", file: {}", string(&f)));
                out.block(&format!(
                    "association({}{file})",
                    id.trim().trim_start_matches('#')
                ));
            }
            "exemplairepair" => {
                // It works as a test: \exemplairepair even\else odd\fi.
                self.condition("ifexemplairepair", out);
            }
            "AMClabel" | "AMCqlabel" => {
                let label = self.reader.text_argument();
                out.code(&format!("mark({})", string(&label)));
            }
            "AMCref" | "AMCqref" => {
                let label = self.reader.text_argument();
                out.code(&format!("mark-number({})", string(&label)));
            }
            "AMCpageref" => {
                let label = self.reader.text_argument();
                out.code(&format!("mark-page({})", string(&label)));
            }
            "csvreader" => self.students(out),
            _ => return false,
        }
        true
    }

    /// `\csvreader[head to column names]{list.csv}{}{…}`: a subject for each student.
    pub(super) fn students(&mut self, out: &mut Markup) {
        let options = self
            .reader
            .optional()
            .map(|o| lex::source(&o))
            .unwrap_or_default();
        let file = self.reader.text_argument();
        let columns = self.reader.argument();
        let body = self.reader.argument();
        let Some(list) = (self.load)(&file).filter(|_| !self.has_exam) else {
            let latex = format!("\\csvreader{{{file}}}{{}}{{{}}}", lex::source(&body));
            return self.lost(&latex, out);
        };
        let header = list
            .lines()
            .next()
            .unwrap_or("")
            .trim_start_matches('\u{feff}');
        let separator = if options.contains("semicolon") {
            ';'
        } else if options.contains("tab") {
            '\t'
        } else {
            ','
        };
        let mut names: Vec<String> = header
            .split(separator)
            .map(|c| c.trim().trim_matches('"').to_owned())
            .collect();
        // The columns take the place of what the source has for the other documents.
        for name in &names {
            self.reader.macros.remove(name);
        }
        // Names given by the source: `id=\number`.
        for (column, command) in self.keys(columns) {
            if let Some(Tok::Cmd(command)) = command.and_then(|c| c.first().map(|t| t.tok.clone()))
            {
                names.push(command.clone());
                let index = column
                    .parse::<usize>()
                    .ok()
                    .and_then(|i| names.get(i.wrapping_sub(1)).cloned());
                let body = lex::tokens(&format!("\\{} ", index.unwrap_or(column)), 1, &[]);
                self.reader.macros.insert(
                    command,
                    Macro {
                        body,
                        ..Macro::default()
                    },
                );
            }
        }
        self.student = Some(("student".into(), names));
        let delimiter = if separator == ',' {
            String::new()
        } else {
            format!(", delimiter: {separator:?}")
        };
        self.students = Some("students".into());
        let groups = std::mem::take(&mut out.out);
        let inside = self.run(body);
        out.formula(&format!(
            "#let students = csv({}, row-type: dictionary{delimiter})\n\n",
            string(&file)
        ));
        let groups = groups.trim();
        let groups = if groups.is_empty() {
            String::new()
        } else {
            format!(
                "\n{},",
                indent(&format!("groups: {}", content(&format!("{groups}\n"))))
            )
        };
        out.formula(&format!(
            "#exam(\u{e004},{groups}\n  student => {},\n)",
            content(&format!("{}\n", inside.trim())).replace('\n', "\n  ")
        ));
        self.student = None;
    }

    // -----------------------------------------------------------------------
    // Options

    /// `name=value` pairs.
    pub(super) fn keys(&mut self, tokens: Vec<Token>) -> Vec<(String, Option<Vec<Token>>)> {
        let mut pairs = vec![];
        let mut name = String::new();
        let mut value: Option<Vec<Token>> = None;
        let mut depth = 0;
        let mut push = |name: &mut String, value: &mut Option<Vec<Token>>| {
            let name = std::mem::take(name).trim().to_owned();
            if !name.is_empty() {
                pairs.push((name, value.take().map(unbrace)));
            }
            *value = None;
        };
        for token in tokens {
            match &token.tok {
                Tok::Open => depth += 1,
                Tok::Close => depth -= 1,
                Tok::Char(',') if depth == 0 => {
                    push(&mut name, &mut value);
                    continue;
                }
                Tok::Char('=') if depth == 0 && value.is_none() => {
                    value = Some(vec![]);
                    continue;
                }
                Tok::Comment(_) => continue,
                _ => {}
            }
            match &mut value {
                Some(value) => value.push(token),
                None => name += &lex::source(&[token]),
            }
        }
        push(&mut name, &mut value);
        pairs
    }

    pub(super) fn run_value(&mut self, value: Option<Vec<Token>>) -> String {
        self.run(value.unwrap_or_default()).trim().to_owned()
    }

    pub(super) fn numeric_options(&mut self, options: Vec<Token>) -> Vec<String> {
        let mut out = vec![];
        for (key, value) in self.keys(options) {
            let tokens = value.clone().unwrap_or_default();
            let text = self.reader.plain(tokens);
            let length = || length::parse(&text).unwrap_or("0pt".into());
            out.push(match key.as_str() {
                "digits" | "decimals" | "base" | "exponent" | "exact" | "approx" => {
                    format!("{key}: {text}")
                }
                "digitcols" => format!("digit-columns: {text}"),
                "vheadunitindex" => format!("head-unit: {text}"),
                "scoreexact" => format!("score-exact: {}", number(&text)),
                "scoreapprox" => format!("score-approx: {}", number(&text)),
                "scorewrong" => format!("score-wrong: {}", number(&text)),
                "scoring" => format!("compute-score: {}", boolean(&text)),
                "sign" | "strict" | "vertical" | "reverse" | "significant" => {
                    format!("{key}: {}", boolean(&text))
                }
                "plussign" => format!("plus-sign: {}", boolean(&text)),
                "exposign" => format!("exponent-sign: {}", boolean(&text)),
                "expovertical" => format!("exponent-vertical: {}", boolean(&text)),
                "ignoreblank" => format!("ignore-blank: {}", boolean(&text)),
                "nozero" => format!("no-zero: {}", boolean(&text)),
                "vhead" => format!("head: {}", boolean(&text)),
                "keepas" => format!("keep-as: {}", string(&text)),
                "alsocorrect" => format!("also-correct: {}", string(&text)),
                "hspace" | "vspace" => format!("{key}: {}", length()),
                "borderwidth" => format!("border-width: {}", length()),
                "arrayborderwidth" => format!("array-width: {}", length()),
                "bordercol" => format!("border: {}", self.color(&text)),
                "arraybordercol" => format!("array-border: {}", self.color(&text)),
                "backgroundcol" => format!("background: {}", self.color(&text)),
                "Tsign" => format!("sign-text: {}", content(&self.run_value(value))),
                "Tpoint" => format!("point: {}", content(&self.run_value(value))),
                "Texponent" => format!("exponent-text: {}", content(&self.run_value(value))),
                "Tvhead" => {
                    let titles: Vec<_> = text
                        .split(',')
                        .map(|t| content(&self.run(lex::tokens(t, 1, &[]))))
                        .collect();
                    format!("head-texts: ({},)", titles.join(", "))
                }
                _ => {
                    self.note(Reason::Option, &format!("\\AMCnumericOpts{{{key}={text}}}"));
                    continue;
                }
            });
        }
        out
    }

    /// A number, or the computation that makes it.
    pub(super) fn number(&mut self, text: &str) -> String {
        let simple = number(text);
        if !simple.starts_with('"') || simple.trim_matches('"').parse::<f64>().is_ok() {
            return simple;
        }
        match expression::convert(text, &self.variables, 1) {
            Some(found) => found.code,
            None => {
                self.note(Reason::Lost, text);
                format!("none /* {} */", text.replace("*/", "* /"))
            }
        }
    }

    pub(super) fn open_options(&mut self, options: Vec<Token>) -> Vec<String> {
        let mut out = vec![];
        for (key, value) in self.keys(options) {
            let tokens = value.clone().unwrap_or_default();
            let text = self.reader.plain(tokens);
            let length = || length::parse(&text).unwrap_or("0pt".into());
            out.push(match key.as_str() {
                "lines" => format!("lines: {text}"),
                "lineheight" => format!("line-height: {}", length()),
                "hspace" => format!("space: {}", length()),
                "width" => format!("width: {}", length()),
                "dots" | "scan" | "retick" | "annotate" => format!("{key}: {}", boolean(&text)),
                "lineup" => format!("in-line: {}", boolean(&text)),
                "boxmargin" => format!("margin: {}", length()),
                "boxframerule" => format!("frame-width: {}", length()),
                "framerule" => format!("border-width: {}", length()),
                "backgroundcol" => format!("background: {}", self.color(&text)),
                "foregroundcol" => format!("foreground: {}", self.color(&text)),
                "boxframerulecol" => format!("frame: {}", self.color(&text)),
                "framerulecol" => format!("border: {}", self.color(&text)),
                "Treserved" => format!("reserved: {}", content(&self.run_value(value))),
                "answer" => format!("solution: {}", content(&self.run_value(value))),
                "question" => match value {
                    Some(_) => format!("label: {}", content(&self.run_value(value))),
                    None => "label: auto".into(),
                },
                "lineuptext" => format!("before: {}", content(&self.run_value(value))),
                "contentcommand" => {
                    let body = self.reader.macros.get(&text).map(|m| m.body.clone());
                    let body = body.map(|b| self.run(b)).unwrap_or_default();
                    format!("content: {}", content(&body))
                }
                _ => {
                    self.note(Reason::Option, &format!("\\AMCopenOpts{{{key}={text}}}"));
                    continue;
                }
            });
        }
        out
    }

    pub(super) fn box_options(&mut self, options: Vec<Token>) -> Vec<String> {
        let mut out = vec![];
        for (key, value) in self.keys(options) {
            let text = plain(&value);
            let length = || length::parse(&text).unwrap_or("0pt".into());
            out.push(match key.as_str() {
                "size" | "width" | "height" | "rule" | "down" => format!("{key}: {}", length()),
                "outsidesep" => format!("outside-space: {}", length()),
                "color" => format!("color: {}", self.color(&text)),
                "shape" if text == "square" || text == "oval" => {
                    format!("shape: {}", string(&text))
                }
                "cross" => format!("cross: {}", boolean(&text)),
                "crosschar" => format!("cross-character: {}", content(&self.run_value(value))),
                _ => {
                    self.note(Reason::Option, &format!("\\AMCboxStyle{{{key}={text}}}"));
                    continue;
                }
            });
        }
        out
    }
}

//! Writes the LaTeX code of an exam.

use std::process::{Command, Stdio};

use crate::{
    Error, Language, Mistake, MistakeKind, Result, Translation,
    parse::{Answer, Exam, Group, Names, Question},
    text::Translator,
    values::{Values, boolean, is_true, number},
};

const BOOLEANS: [&str; 10] = [
    "latex",
    "xltxtra",
    "shufflequestions",
    "questionblocks",
    "completemulti",
    "separateanswersheet",
    "automarks",
    "arabic",
    "manualduplex",
    "singlesided",
];
/// Digits of a code that can be on one line of boxes.
const HORIZONTAL_DIGITS: f64 = 6.0;
/// Letters of the boxes, instead of A, B, C…
const ARABIC_LETTERS: [&str; 28] = [
    "أ", "ب", "ج", "د", "ه", "و", "ز", "ح", "ط", "ي", "ك", "ل", "م", "ن", "س", "ع", "ف", "ص", "ق",
    "ر", "ش", "ت", "ث", "خ", "ذ", "ض", "ظ", "غ",
];
const TITLE_DEFINITION: &str = r"\def\AMCmakeTitle#1{\par\noindent\hrule\vspace{1ex}{\hspace*{\fill}\Large\bf #1\hspace*{\fill}}\vspace{1ex}\par\noindent\hrule\par\vspace{1ex}}";

struct Writer {
    options: Values,
    names: Names,
    texts: Translator,
    /// Questions that got a number instead of a name.
    unnamed: usize,
    /// Whether the text is in Arabic, with an old version of `bidi`.
    old_bidi: bool,
}

pub fn write(exam: Exam, language: Language) -> Result<Translation> {
    let Exam {
        mut options,
        mut groups,
        questions,
        needs_space,
        names,
        ignored,
        pages,
    } = exam;
    set_options(&mut options, language);
    let pages = read_pages(&options).ok_or_else(|| {
        let kind = MistakeKind::Pages(options.text("pages").to_owned());
        let (file, line) = pages;
        Error::Mistakes(vec![Mistake { file, line, kind }])
    })?;

    let bidi = options.is_true("arabic").then(bidi_year).flatten();
    let mut writer = Writer {
        texts: Translator {
            plain_latex: options.is_true("latex"),
            disabled: options.text("disable").to_owned(),
            definitions: Vec::new(),
        },
        options,
        names,
        unnamed: 0,
        old_bidi: bidi.is_some_and(|year| year < 2011),
    };

    let mut body = String::new();
    for group in &mut groups {
        group.name(&mut writer.names);
        let used: Vec<_> = group.questions.iter().map(|q| &questions[*q]).collect();
        body += &writer.elements(group, &used);
        body += &writer.group_definition(group, &used);
    }
    body += &writer.copy(&groups, pages);
    let start = writer.start();

    let mut packages = Vec::new();
    for (package, needed) in [
        ("csvsimple", writer.is_true("preassociation")),
        ("fancyvrb", !writer.texts.definitions.is_empty()),
        ("needspace", needs_space),
        (
            "pdfpages",
            writer.is_true("pdf-begincopy") || writer.is_true("pdf-endcopy"),
        ),
    ] {
        if needed {
            packages.push(format!("\\usepackage{{{package}}}\n"));
        }
    }
    let definitions = writer.texts.definitions.join("\n");
    Ok(Translation {
        latex: format!(
            "{}{}{start}{definitions}\n{body}",
            writer.classes(bidi),
            packages.concat()
        ),
        engine: writer.text("latexengine").to_owned(),
        nominative: writer.is_true("preassociation"),
        ignored,
    })
}

/// Completes the options of the source, as AMC does.
fn set_options(options: &mut Values, language: Language) {
    for name in BOOLEANS {
        if let Some(value) = options.get(name) {
            let value = boolean(value).to_owned();
            options.set(name, &value);
        }
    }
    let font = |name| std::env::var(name).ok().filter(|font| is_true(font));
    let mut font_name = font("AMC_TXT_DEFAULTFONT").unwrap_or("Linux Libertine O".into());
    let (mut engine, mut xltxtra) = ("xelatex", "1");
    match options.text("lang") {
        "AR" => {
            for (name, text) in [("l-question", "السؤال"), ("l-none", "لا توجد اجابة صحيحة")]
            {
                if !options.is_true(name) {
                    options.set(name, text);
                }
            }
            options.set("arabic", "1");
        }
        "JA" => {
            (engine, xltxtra) = ("platex+dvipdf", "");
            font_name.clear();
        }
        _ => {}
    }
    let student = match language {
        Language::English => {
            "Please code your student number opposite, and write your name in the box below."
        }
        Language::French => {
            "Veuillez coder votre numéro d'étudiant ci-contre et écrire votre nom dans la case \
             ci-dessous."
        }
    };
    let arabic_font = font("AMC_TXT_DEFAULTFONT_ARABIC").unwrap_or("Rasheeq".into());
    for (name, value) in [
        ("latexengine", engine),
        ("xltxtra", xltxtra),
        ("questionblocks", "1"),
        ("shufflequestions", "1"),
        ("completemulti", "1"),
        ("font", &font_name),
        ("arabicfont", &arabic_font),
        ("l-student", student),
        ("columns", "1"),
        ("namefieldlinespace", ".5em"),
        ("titlewidth", ".47\\linewidth"),
        ("randomseed", "1527384"),
        ("code", "0"),
        ("preassociationkey", "id"),
        ("preassociationname", "\\name{} \\surname{}"),
        ("answersheetcolumns", "1"),
    ] {
        options.set_default(name, value);
    }
}

/// Pages of the questions and of the whole sheet, empty if the source does not
/// give them. Returns `None` if they cannot be understood.
fn read_pages(options: &Values) -> Option<(String, String)> {
    let is_number = |text: &str| text.chars().all(|c| c.is_ascii_digit());
    let pages = options.text("pages");
    if !is_true(pages) {
        return Some(Default::default());
    }
    if options.is_true("separateanswersheet")
        && let Some((questions, answers)) = pages.split_once('+')
    {
        let (questions, answers) = (questions.trim(), answers.trim());
        if !is_number(questions) || !is_number(answers) {
            return None;
        }
        let questions = if is_true(questions) { questions } else { "0" };
        let total = number(questions) + number(answers);
        return Some((questions.to_owned(), total.to_string()));
    }
    let pages = pages.trim();
    (is_number(pages) && !pages.is_empty()).then(|| (String::new(), pages.to_owned()))
}

/// Year of the LaTeX package `bidi`, whose names changed in 2011.
///
/// `kpsewhich` is part of LaTeX and the project chooses neither this program
/// nor its arguments: it runs even for a project that is not trusted.
fn bidi_year() -> Option<u32> {
    let output = Command::new("kpsewhich")
        .arg("bidi.sty")
        .stdin(Stdio::null())
        .output()
        .ok()?;
    let path = String::from_utf8(output.stdout).ok()?;
    let package = std::fs::read(path.trim()).ok()?;
    let package = String::from_utf8_lossy(&package);
    let (_, date) = package.split_once("\\bididate{")?;
    date.split_once('/')?.0.parse().ok()
}

impl Writer {
    fn text(&self, option: &str) -> &str {
        self.options.text(option)
    }

    fn is_true(&self, option: &str) -> bool {
        self.options.is_true(option)
    }

    fn has_code(&self) -> bool {
        number(self.text("code")) > 0.0
    }

    fn translate(&mut self, text: &str) -> String {
        self.texts.translate(text, &mut self.names)
    }

    fn translate_option(&mut self, option: &str) -> String {
        let text = self.text(option).to_owned();
        self.translate(&text)
    }

    /// Bold font, which Arabic fonts often do not have.
    fn bold<'a>(&self, arabic: &'a str, other: &'a str) -> &'a str {
        if self.is_true("arabic") {
            arabic
        } else {
            other
        }
    }

    /// Start or end of an Arabic text.
    fn arabic(&self, action: &str) -> String {
        if self.is_true("arabic") {
            format!("\\{action}{{arab}}")
        } else {
            String::new()
        }
    }

    /// Same as [`Self::arabic`], for the old versions of `bidi` or for the
    /// others.
    fn arabic_if(&self, action: &str, old: bool) -> String {
        if self.old_bidi == old {
            self.arabic(action)
        } else {
            String::new()
        }
    }

    fn scoring(&self, scoring: &str, kind: char, answers: &[Answer]) -> String {
        let mut scoring = scoring;
        let given = !scoring.is_empty() || answers.iter().any(|a| !a.scoring.is_empty());
        if scoring.is_empty() {
            scoring = match kind {
                'm' => self.text("defaultscoringm"),
                's' => self.text("defaultscorings"),
                _ => "",
            };
        }
        if scoring.is_empty() && !given && kind == 'm' {
            scoring = "haut=2";
        }
        if scoring.is_empty() {
            String::new()
        } else {
            format!("\\scoring{{{scoring}}}")
        }
    }

    fn answer(&mut self, answer: &Answer) -> String {
        let kind = if answer.correct { "correct" } else { "wrong" };
        let letter = match answer.letter.as_str() {
            "" => String::new(),
            letter => format!("[{letter}]"),
        };
        format!(
            "\\{kind}choice{letter}{{{}}}{}\n",
            self.translate(&answer.text),
            self.scoring(&answer.scoring, 'a', &[])
        )
    }

    fn question(&mut self, question: &Question) -> String {
        let values = &question.values;
        let mut latex = self.arabic_if("begin", true);
        let text = |writer: &mut Self| {
            if question.is_latex {
                question.text.clone()
            } else {
                writer.translate(&question.text)
            }
        };
        if values.is_true("textonly") {
            latex += &text(self);
            latex.push('\n');
            return latex + &self.arabic_if("end", true);
        }
        let name = ["id", "name"].iter().find(|name| values.is_true(name));
        let name = name.map_or_else(
            || {
                self.unnamed += 1;
                format!("Q{:03}", self.unnamed)
            },
            |name| values.text(name).to_owned(),
        );
        let (kind, scoring) = if values.is_true("multiple") {
            ("questionmult", 'm')
        } else {
            ("question", 's')
        };
        let horizontal = if values.is_true("horiz") { "horiz" } else { "" };
        let columns = values.has_columns();
        let open = values.text("open");

        latex += &format!(
            "\\begin{{{kind}}}{{{name}}}{}\n{}\n",
            self.scoring(values.text("scoring"), scoring, &question.answers),
            text(self)
        );
        if values.is_true("indicative") {
            latex += "\\QuestionIndicative\n";
        }
        if open.is_empty() {
            if columns {
                latex += &format!("\\begin{{multicols}}{{{}}}\n", values.text("columns"));
            }
            let order = if values.is_true("ordered") { "[o]" } else { "" };
            latex += &format!("\\begin{{choices{horizontal}}}{order}\n");
        } else {
            latex += &format!("\\AMCOpen{{{open}}}{{");
        }
        for answer in &question.answers {
            latex += &self.answer(answer);
        }
        if open.is_empty() {
            latex += &format!("\\end{{choices{horizontal}}}\n");
            if columns {
                latex += "\\end{multicols}\n";
            }
        } else {
            latex += "}\n";
        }
        latex + &format!("\\end{{{kind}}}{}\n", self.arabic_if("end", true))
    }

    /// Questions that LaTeX can shuffle.
    fn elements(&mut self, group: &Group, questions: &[&Question]) -> String {
        let mut latex = String::new();
        let mut questions = questions
            .iter()
            .filter(|q| !q.values.is_true("first") && !q.values.is_true("last"))
            .peekable();
        while let Some(question) = questions.next() {
            latex += &format!("\\element{{{}}}{{\n", group.name);
            latex += &self.question(question);
            while let Some(next) = questions.next_if(|q| q.values.is_true("next")) {
                latex.push('\n');
                latex += &self.question(next);
            }
            latex += "}\n";
        }
        latex
    }

    /// Command that prints a group.
    fn group_definition(&mut self, group: &Group, questions: &[&Question]) -> String {
        let values = &group.values;
        let is_custom = values.is_true("custom");
        let columns = values.has_columns();
        let mut latex = format!("\\def\\insertPlainGroup{}{{", group.name);
        if values.is_true("needspace") {
            latex += &format!("\\needspace{{{}}}\n", values.text("needspace"));
        }
        if is_true(&group.header) {
            latex += &format!("\\noindent {}", self.translate(&group.header));
            if !is_custom && !columns {
                latex += "\\vspace{1.5ex}\\par\n";
            }
        }
        if columns {
            latex += &format!("\\begin{{multicols}}{{{}}}", values.text("columns"));
        }
        for question in questions.iter().filter(|q| q.values.is_true("first")) {
            latex += &self.question(question);
            latex.push('\n');
        }
        let count = values.get("numquestions").map(|count| format!("[{count}]"));
        latex += &format!(
            "\\insertgroup{}{{{}}}",
            count.unwrap_or_default(),
            group.name
        );
        for question in questions.iter().filter(|q| q.values.is_true("last")) {
            latex.push('\n');
            latex += &self.question(question);
        }
        if columns {
            latex += "\\end{multicols}";
        }
        if is_true(&group.footer) {
            latex += &self.translate(&group.footer);
            if !is_custom && !values.is_true("cut") {
                latex += "\\vspace{1.5ex}\\par\n";
            }
        }
        latex + "}\n"
    }

    /// Code that makes one sheet, and end of the file.
    fn copy(&mut self, groups: &[Group], pages: (String, String)) -> String {
        let (question_pages, all_pages) = pages;
        let include = |path: &str| {
            format!("\\includepdf[pages=-,pagecommand={{\\thispagestyle{{empty}}}}]{{{path}}}\n")
        };
        let nominative = self.is_true("preassociation");
        let separate = self.is_true("separateanswersheet");
        let mut latex = if nominative {
            format!(
                "\\AMCstudentslistfile{{{}}}{{{}}}\n\\def\\CopyModel{{\n\\onecopy{{1}}{{\n",
                self.text("preassociation"),
                self.text("preassociationkey")
            )
        } else {
            "\\onecopy{5}{\n".to_owned()
        };
        if self.is_true("pdf-begincopy") {
            latex += &include(self.text("pdf-begincopy"));
        }
        latex += self.text("latex-begincopy");

        latex += &self.arabic("begin");
        latex += &self.title(false);
        if !separate {
            latex += &self.student();
        }
        latex += &self.presentation("presentation");

        for group in groups {
            let shuffle = group.values.get("shuffle");
            let shuffle = shuffle.unwrap_or(self.text("shufflequestions"));
            if is_true(boolean(shuffle)) {
                latex += &format!("\\shufflegroup{{{}}}\n", group.name);
            }
        }

        latex += &self.arabic_if("begin", false);
        let main = groups.iter().find(|group| group.id == "_main_");
        let main = main.map_or("", |group| &group.name);
        let main = format!("\\insertPlainGroup{main}\n");
        latex += &if self.options.has_columns() {
            format!(
                "\\begin{{multicols}}{{{}}}\n{main}\\end{{multicols}}\n",
                self.text("columns")
            )
        } else {
            format!("\\vspace{{2ex}}\n\n{main}")
        };
        latex += &self.arabic_if("end", false);
        if separate {
            latex += &self.answer_sheet(&question_pages);
        }

        latex += self.text("latex-endcopy");
        if self.is_true("pdf-endcopy") {
            latex += &include(self.text("pdf-endcopy"));
        }
        if is_true(&all_pages) {
            latex += &format!("\\AMCaddpagesto{{{all_pages}}}\n");
        }
        if self.is_true("manualduplex") {
            latex += "\\AMCcleardoublepage\n";
        }
        latex += &if nominative {
            format!(
                "\\AMCassociation{{\\{}}}\n}}\n}}\n\\csvreader[head to column names]{{{}}}{{}}{{\\CopyModel}}\n",
                self.text("preassociationkey"),
                self.text("preassociation")
            )
        } else {
            "}\n".to_owned()
        };
        latex + "\\end{document}\n"
    }

    /// Text and line before the questions.
    fn presentation(&mut self, option: &str) -> String {
        let mut latex = String::new();
        if self.is_true(option) {
            latex += &self.translate_option(option);
            latex += "\n\n";
        }
        latex += "\\vspace{4mm}\\noindent\\hrule\n";
        latex + &self.arabic("end") + "\n\n"
    }

    /// Sheet with the boxes, separate from the questions.
    fn answer_sheet(&mut self, question_pages: &str) -> String {
        let mut latex = String::new();
        if is_true(question_pages) {
            latex += &format!("\n\\AMCaddpagesto{{{question_pages}}}");
        }
        latex += if self.is_true("singlesided") {
            "\n\\clearpage\n\n"
        } else {
            "\n\\AMCcleardoublepage\n\n"
        };
        latex += "\\AMCformBegin\n";
        latex += &self.arabic("begin");
        latex += &self.title(true);
        latex += &self.student();
        latex += &self.presentation("answersheetpresentation");

        let columns = self.text("answersheetcolumns").trim_end_matches(';');
        // Without any column, AMC does not print the boxes.
        let parts = columns.split(';').filter(|_| !columns.is_empty());
        for part in parts.map(str::trim) {
            let (filter, columns) = part.rsplit_once(':').unwrap_or(("", part));
            let has_columns = number(columns) > 1.0;
            latex += &self.arabic("begin");
            if has_columns {
                latex += &format!("\\begin{{multicols}}{{{columns}}}\n");
            }
            if is_true(filter) {
                let excluded = filter.strip_prefix('!');
                let categories: Vec<_> = excluded
                    .unwrap_or(filter)
                    .split(',')
                    .map(|category| format!("\\AMCifcategory{{{}}}", category.trim()))
                    .collect();
                let categories = categories.join(" || ");
                latex += &if excluded.is_some() {
                    format!("\\AMCformFilter{{!({categories})}}\n")
                } else {
                    format!("\\AMCformFilter{{{categories}}}\n")
                };
            } else {
                latex += "\\AMCform\n";
            }
            if has_columns {
                latex += "\\end{multicols}\n";
            }
            latex += &self.arabic("end");
            latex += "\n\n";
        }
        latex
    }

    /// Title over the whole page.
    fn title(&mut self, answer_sheet: bool) -> String {
        let separate = self.is_true("separateanswersheet");
        let option = match (separate, answer_sheet) {
            (true, false) => "title",
            (true, true) if self.has_code() => "answersheettitle",
            (false, _) if self.has_code() => "title",
            _ => return String::new(),
        };
        self.centered_title(option)
    }

    fn centered_title(&mut self, option: &str) -> String {
        if !self.is_true(option) {
            return String::new();
        }
        format!(
            "\\begin{{center}}{} {}\\end{{center}}\n\n",
            self.bold("\\Large", "\\bf\\large"),
            self.translate_option(option)
        )
    }

    fn name_field(&self, lines: usize) -> String {
        let given = self.text("namefieldlines");
        let lines = if is_true(given) {
            number(given).max(0.0) as usize
        } else {
            lines
        };
        let content = if self.is_true("preassociation") {
            format!(
                "\\vspace*{{1mm}}\\AMClocalized{{namesurname}}\\vspace*{{2mm}}\\newline\\hspace*{{.5em}}{{\\Large\\bf {}}}",
                self.text("preassociationname")
            )
        } else {
            let label = if self.is_true("l-name") {
                self.text("l-name")
            } else {
                "\\AMClocalized{namesurname}"
            };
            let space = self.text("namefieldlinespace");
            label.to_owned() + &format!("\n\n\\vspace*{{{space}}}\\dotfill").repeat(lines)
        };
        format!(
            "\\namefield{{\\fbox{{\\begin{{minipage}}{{.9\\linewidth}}{content}\n\\vspace*{{1mm}}\n\\end{{minipage}}\n}}}}"
        )
    }

    /// Where the students write their name, and their number.
    fn student(&mut self) -> String {
        let width = |default| match self.text("namefieldwidth") {
            width if is_true(width) => width.to_owned(),
            _ => str::to_owned(default),
        };
        if !self.has_code() {
            let width = width(".47\\linewidth");
            let title = if self.is_true("separateanswersheet") {
                "answersheettitle"
            } else {
                "title"
            };
            return format!(
                "\\begin{{minipage}}{{{}}}\n{}\\end{{minipage}}\\hfill\n\\begin{{minipage}}{{{width}}}\n{}\\end{{minipage}}\\vspace{{4mm}}\n\n",
                self.text("titlewidth").to_owned(),
                self.centered_title(title),
                self.name_field(1)
            );
        }
        let digits = self.text("code");
        let arabic = self.is_true("arabic");
        let vertical = match self.text("codedigitsdirection").chars().next() {
            Some('v' | 'V') => true,
            Some('h' | 'H') => false,
            _ => number(digits) > HORIZONTAL_DIGITS,
        };
        let code = match (vertical, arabic) {
            (true, true) => format!("\\LR{{\\AMCcode{{student.number}}{{{digits}}}}}"),
            (true, false) => format!("\\AMCcode{{student.number}}{{{digits}}}"),
            (false, _) => {
                format!("\\hbox{{\\vtop{{\\AMCcodeH{{student.number}}{{{digits}}}}}}}")
            }
        };
        format!(
            "{{\\setlength{{\\parindent}}{{0pt}}\\hspace*{{\\fill}}{code}\\hspace*{{\\fill}}\\begin{{minipage}}[{}]{{{}}}$\\long{}arrow{{}}$\\hspace{{0pt plus 1cm}}{}\\vspace{{3ex}}\n\n\\hfill{}\\hfill\\vspace{{5ex}}\\end{{minipage}}\\hspace*{{\\fill}}\n\n}}\\vspace{{4mm}}\n",
            if vertical { "b" } else { "t" },
            width("5.8cm"),
            if arabic { "right" } else { "left" },
            self.text("l-student"),
            self.name_field(2)
        )
    }

    /// Class and packages.
    fn classes(&self, bidi: Option<u32>) -> String {
        let mut latex = String::new();
        let given = self.text("packageoptions");
        let mut options: Vec<_> = given.split(',').map(str::to_owned).collect();
        options.retain(|option| !option.is_empty() && is_true(given));
        if self.is_true("questionblocks") {
            options.push("bloc".into());
        }
        for option in ["completemulti", "separateanswersheet", "automarks"] {
            if self.is_true(option) {
                options.push(option.into());
            }
        }
        if self.is_true("lang") {
            options.push(format!("lang={}", self.text("lang").to_uppercase()));
        }
        let arabic = self.is_true("arabic");
        if arabic {
            let year = bidi.map(|year| year.to_string()).unwrap_or_default();
            latex += &format!("% bidi YEAR {year}\n");
        }
        let options = match options.join(",") {
            options if options.is_empty() => options,
            options => format!("[{options}]"),
        };
        latex += "\\documentclass{article}\n";
        if arabic && self.old_bidi {
            latex += "\\usepackage{bidi}\n";
        }
        if self.is_true("xltxtra") {
            latex += "\\usepackage{xltxtra}\n";
        }
        if arabic && self.old_bidi {
            latex += "\\usepackage{arabxetex}\n";
        }
        let columns = if arabic && self.old_bidi {
            "fmultico"
        } else {
            "multicol"
        };
        latex + &format!("\\usepackage{options}{{automultiplechoice}}\n\\usepackage{{{columns}}}\n")
    }

    /// End of the preamble, and definitions at the start of the document.
    fn start(&mut self) -> String {
        let arabic = self.is_true("arabic");
        let mut latex = String::new();
        if self.is_true("font") {
            latex += &format!("\\setmainfont{{{}}}\n", self.text("font"));
        }
        if arabic && self.is_true("arabicfont") {
            latex += &format!(
                "\\newfontfamily{{\\arabicfont}}[Script=Arabic,Scale=1]{{{}}}\n",
                self.text("arabicfont")
            );
        }
        if self.is_true("papersize") {
            let paper = self.text("papersize").to_lowercase();
            latex += &format!("\\geometry{{paper={paper}paper}}\n");
        }
        latex += self.text("latex-preambule");
        if arabic && !self.old_bidi {
            latex += "\\usepackage{arabxetex}\n";
        }
        latex += &format!(
            "\\begin{{document}}\n{TITLE_DEFINITION}\n\\AMCrandomseed{{{}}}\n",
            self.text("randomseed")
        );
        latex += &self.box_color();
        for (option, definition) in [
            ("l-none", "\\AMCtext{none}{"),
            ("l-opentext", "\\def\\AMCotextGoto{\\par "),
            ("l-openreserved", "\\def\\AMCotextReserved{"),
        ] {
            if self.is_true(option) {
                latex += &format!("{definition}{}}}\n", self.translate_option(option));
            }
        }
        if self.is_true("l-question") {
            let (bold, label) = (self.bold("\\Large", "\\bf"), self.text("l-question"));
            latex += &format!(
                "\\def\\AMCbeginQuestion#1#2{{\\noindent{{{bold} {label} #1}} #2\\hspace{{1em}}}}\n\\def\\AMCformQuestion#1{{{{{bold} {label} #1 :}}}}\n"
            );
        }
        if arabic {
            latex += "\\def\\AMCchoiceLabel#1{\\csname ArabicAlphabet\\Alph{#1}\\endcsname}\n";
            let names = ('A'..='Z').map(String::from);
            let names = names.chain(["AA".to_owned(), "AB".to_owned()]);
            for (name, letter) in names.zip(ARABIC_LETTERS) {
                latex += &format!("\\def\\ArabicAlphabet{name}{{{letter}}}\n");
            }
        }
        latex + self.text("latex-begindocument")
    }

    fn box_color(&self) -> String {
        let color = self.text("boxcolor");
        if !is_true(color) {
            return String::new();
        }
        let component = |index: usize| {
            let digits = color.strip_prefix('#').filter(|digits| digits.len() == 6)?;
            u8::from_str_radix(digits.get(index..index + 2)?, 16).ok()
        };
        let definition = if color.starts_with("\\definecolor{amcboxcolor}") {
            color.to_owned()
        } else if let (Some(red), Some(green), Some(blue)) =
            (component(0), component(2), component(4))
        {
            let [red, green, blue] = [red, green, blue].map(|c| f64::from(c) / 256.0);
            format!("\\definecolor{{amcboxcolor}}{{rgb}}{{{red:.2},{green:.2},{blue:.2}}}\n")
        } else {
            format!("\\definecolor{{amcboxcolor}}{{named}}{{{color}}}\n")
        };
        definition + "\\AMCboxColor{amcboxcolor}\n"
    }
}

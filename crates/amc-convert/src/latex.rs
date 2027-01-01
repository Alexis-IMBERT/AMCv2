//! Subjects of AMC: from LaTeX to Typst.

mod commands;
mod layout;
mod lists;
mod questions;
mod settings;
mod switches;
mod write;

use std::collections::HashMap;

use crate::length;
use crate::lex::{self, Tok, Token};
use crate::markup::{Markup, content, indent, wrap};
use crate::reader::{Macro, Reader};
pub use write::string;
use write::{arguments, boolean, frame, minipage, number, plain, raw, unbrace};

use crate::{Figure, Note, Reason, expression, math, text};

/// Marks around the number of answers, then of a figure, whose places are known
/// before what they show.
const ANSWERS: [char; 2] = ['\u{e000}', '\u{e001}'];
/// Tokens to read, at most, to find a definition.
const LONGEST_DEFINITION: usize = 2000;
pub const FIGURE: [char; 2] = ['\u{e002}', '\u{e003}'];

const INPUT_DEPTH: usize = 20;

const EXAM: [char; 2] = ['\u{e006}', '\u{e007}'];

type List = Vec<Vec<String>>;

/// Something with boxes in a question.
enum Answers {
    Choices {
        options: Vec<String>,
        answers: Vec<String>,
    },
    Numeric {
        target: String,
        options: Vec<String>,
    },
    Other(String),
}

#[derive(Default)]
struct Question {
    scoring: Vec<String>,
    explanation: Option<String>,
    survey: bool,
    answers: Vec<Answers>,
    options: Vec<String>,
    /// Computed variables, that come before the question.
    definitions: Vec<String>,
}

/// An option of `exam`, in the order where they are written.
#[derive(Default)]
pub struct Settings {
    all: Vec<(String, String)>,
    /// Entries of those that are dictionaries.
    entries: HashMap<String, Vec<String>>,
}

/// Name in Typst of a paper size of LaTeX.
fn paper_name(option: &str) -> Option<&'static str> {
    Some(match option {
        "a0paper" => "a0",
        "a1paper" => "a1",
        "a2paper" => "a2",
        "a3paper" => "a3",
        "a5paper" => "a5",
        "a6paper" => "a6",
        "b4paper" => "iso-b4",
        "b5paper" => "iso-b5",
        "letterpaper" => "us-letter",
        "legalpaper" => "us-legal",
        "executivepaper" => "us-executive",
        _ => return None,
    })
}

/// Cuts the text out of the sheets: definitions of groups and variables, which are for
/// all of them, then what is drawn.
fn definitions(text: &str) -> (String, Option<String>) {
    const STARTS: &[&str] = &[
        "//",
        "#element(",
        "#let ",
        "#set ",
        "#shuffle-group(",
        "#group-mode(",
        "#clear-group(",
        "#copy-group(",
        "#random-seed(",
        "#scoring-message(",
    ];
    let mut parts = [String::new(), String::new()];
    let mut current = 1;
    let mut is_drawn = false;
    for line in text.lines() {
        let is_inside = line.is_empty() || line.starts_with([' ', ')', ']', '}']);
        if !is_inside {
            current = usize::from(!STARTS.iter().any(|start| line.starts_with(start)));
            is_drawn |= current == 1 && !line.starts_with("#pagebreak");
        }
        parts[current] += &format!("{line}\n");
    }
    let [definitions, drawn] = parts;
    (definitions, is_drawn.then_some(drawn))
}

/// Whether a blank line comes before the text of a question, which then starts below
/// its number.
fn starts_with_paragraph(tokens: &[Token]) -> bool {
    let mut depth = 0;
    let mut can_have_argument = false;
    for token in tokens {
        match &token.tok {
            Tok::Close => depth -= 1,
            Tok::Open if depth > 0 || can_have_argument => depth += 1,
            _ if depth > 0 => {}
            Tok::Space(_) | Tok::Comment(_) => {}
            Tok::Par => return true,
            Tok::Cmd(name) => {
                can_have_argument =
                    matches!(name.as_str(), "scoring" | "bareme" | "QuestionIndicative");
                if !can_have_argument {
                    return false;
                }
            }
            _ => return false,
        }
    }
    false
}

impl Settings {
    fn set(&mut self, name: &str, value: impl Into<String>) {
        let value = value.into();
        match self.all.iter_mut().find(|(n, _)| n == name) {
            Some((_, old)) => *old = value,
            None => self.all.push((name.into(), value)),
        }
    }

    fn has(&self, name: &str) -> bool {
        self.all.iter().any(|(n, _)| n == name)
    }

    fn remove(&mut self, name: &str) {
        self.all.retain(|(n, _)| n != name);
    }

    /// Adds entries to an option that is a dictionary.
    fn merge(&mut self, name: &str, entries: &[String]) {
        let all = self.entries.entry(name.to_owned()).or_default();
        for entry in entries {
            let key = entry.split(':').next().unwrap_or("").to_owned() + ":";
            all.retain(|e| !e.starts_with(&key));
            all.push(entry.clone());
        }
        let value = format!("({})", all.join(", "));
        self.set(name, value);
    }
}

pub struct Converter<'a> {
    reader: Reader,
    load: &'a dyn Fn(&str) -> Option<String>,
    inputs: usize,
    raw: Vec<String>,
    pub settings: Settings,
    pub notes: Vec<Note>,
    pub figures: Vec<Figure>,
    /// What LaTeX needs to draw the figures.
    pub preamble: String,
    questions: Vec<Question>,
    /// Strategy of the answer that is being read.
    answer_scoring: Option<Vec<String>>,
    colors: HashMap<String, [f64; 3]>,
    conditions: HashMap<String, bool>,
    /// Texts of `SaveVerbatim`.
    saved: HashMap<String, String>,
    /// Size of the text, compared to that of the document.
    size: f64,
    is_french: bool,
    /// The text is in a typewriter font, where babel adds no space.
    is_typewriter: bool,
    is_bold: bool,
    is_italic: bool,
    /// `\AMCBoxedAnswers` was read in this group.
    has_boxed_answers: bool,
    /// Size of the text of the document, compared to that of its class.
    document_size: f64,
    /// Its other letters, as Typst rules.
    document_rules: Vec<(switches::Kind, String)>,
    /// A package keeps some space in the lists in French.
    has_spaced_lists: bool,
    /// Pages with two columns.
    has_columns: bool,
    /// Size of the text of the document in LaTeX.
    points: f64,
    switches: switches::Switches,
    /// Groups that are open.
    depth: usize,
    /// Groups and switches that are being read, one inside the other.
    nested: usize,
    /// What `\AtBeginDocument` and `\AtEndDocument` keep.
    start: Vec<Token>,
    end: Vec<Token>,
    /// Title, author and date.
    titles: HashMap<String, Vec<Token>>,
    /// Lists of `datatool`: names of the columns, then the rows.
    lists: HashMap<String, List>,
    list_separator: char,
    /// `\rowcolors`: its first row, then the colors of odd and even rows.
    row_colors: Option<(usize, [String; 2])>,
    has_exam: bool,
    /// Name of the variable for the columns of a list of students.
    student: Option<(String, Vec<String>)>,
    students: Option<String>,
    lengths: HashMap<String, String>,
    /// The indent of the paragraphs after the current one, when a group that
    /// changed it is over.
    next_indent: Option<String>,
    /// In a box of one line, which loses its vertical spaces.
    in_line: bool,
    list_depth: usize,
    /// Macros that the source computes.
    variables: Vec<String>,
    /// How many random numbers the current element draws.
    draws: usize,
    /// A question is out of the sheets and of the groups.
    has_common: bool,
    /// Number of sheets and content of each `\onecopy`.
    exams: Vec<(u32, String)>,
}

const SIZES: &[(&str, f64)] = &[
    ("tiny", 0.5),
    ("scriptsize", 0.7),
    ("footnotesize", 0.8),
    ("small", 0.9),
    ("normalsize", 1.),
    ("large", 1.2),
    ("Large", 1.44),
    ("LARGE", 1.728),
    ("huge", 2.074),
    ("Huge", 2.488),
];

/// Commands that change nothing here.
const IGNORED: &[&str] = &[
    "relax",
    "protect",
    "ignorespaces",
    "unskip",
    "null",
    "strut",
    "sloppy",
    "fussy",
    "frenchspacing",
    "selectfont",
    "leavevmode",
    "egroup",
    "endgroup",
    "nobreak",
    "allowbreak",
    "indent",
    "raggedbottom",
    "raggedcolumns",
    "flushcolumns",
    "flushbottom",
    "makeatletter",
    "makeatother",
    "global",
    "long",
    "outer",
    "AMCstartAnswers",
    "restoregeometry",
    "xspace",
    "unitlength",
    "NoAutoSpaceBeforeFDP",
    "shorthandoff",
    "onehalfspacing",
    "singlespacing",
    "AMCnoScoreZone",
    "tableofcontents",
    "FloatBarrier",
    "mathversion",
    "boldmath",
    "unboldmath",
];

/// Commands that change nothing here, with their arguments.
const IGNORED_WITH: &[(&str, usize)] = &[
    ("pagestyle", 1),
    ("thispagestyle", 1),
    ("label", 1),
    ("index", 1),
    ("hyphenation", 1),
    ("vphantom", 1),
    ("pagenumbering", 1),
    ("DeclareUnicodeCharacter", 2),
    ("inputencoding", 1),
    ("usetikzlibrary", 1),
    ("message", 1),
    ("typeout", 1),
    ("graphicspath", 1),
    ("AMCsetScoreZone", 1),
    ("AMCsetScoreZoneAnswerSheet", 1),
    ("selectlanguage", 1),
    ("bibliographystyle", 1),
    ("hypersetup", 1),
    ("sisetup", 1),
    ("lstset", 1),
    ("tikzset", 1),
    ("captionsetup", 1),
    ("pgfplotsset", 1),
    ("setlist", 1),
    ("theoremstyle", 1),
];

/// Starts of commands that draw nothing, and that have no equivalent.
const NOT_DRAWN: &[&str] = &[
    "fancy",
    "newgeometry",
    "newwrite",
    "openout",
    "closeout",
    "fancypagestyle",
    "divide",
    "advance",
    "multiply",
    "columnseprule",
    "FPmessages",
    "font",
    "UTF",
    "Declare",
    "Restore",
    "Save",
    "AMCidsPosition",
    "RTL",
    "XeTeX",
    "directlua",
    "addto",
    "patch",
    "Provides",
    "makeat",
    "define",
    "Hy",
    "restore",
];

impl<'a> Converter<'a> {
    pub fn new(load: &'a dyn Fn(&str) -> Option<String>) -> Self {
        Converter {
            reader: Reader::default(),
            load,
            inputs: 0,
            raw: vec![],
            settings: Settings::default(),
            notes: vec![],
            figures: vec![],
            preamble: String::new(),
            questions: vec![],
            answer_scoring: None,
            colors: HashMap::new(),
            saved: HashMap::new(),
            conditions: HashMap::from([("true".into(), true), ("false".into(), false)]),
            size: 1.,
            is_french: false,
            is_typewriter: false,
            is_bold: false,
            is_italic: false,
            has_boxed_answers: false,
            document_size: 1.,
            document_rules: vec![],
            has_spaced_lists: false,
            has_columns: false,
            points: 10.,
            switches: switches::Switches::default(),
            depth: 0,
            nested: 0,
            start: vec![],
            end: vec![],
            titles: HashMap::new(),
            lists: HashMap::new(),
            list_separator: ',',
            row_colors: None,
            has_exam: false,
            student: None,
            students: None,
            lengths: HashMap::new(),
            next_indent: None,
            in_line: false,
            list_depth: 0,
            variables: vec![],
            draws: 0,
            exams: vec![],
            has_common: false,
        }
    }

    /// The whole source.
    pub fn document(&mut self, source: &str) -> String {
        for command in [
            "lstnewenvironment{",
            "newtcblisting{",
            "DefineVerbatimEnvironment{",
        ] {
            for part in source.split(command).skip(1) {
                self.raw.extend(part.split('}').next().map(str::to_owned));
            }
        }
        self.reader.push(lex::tokens(source, 1, &self.raw));
        self.read_preamble(source);
        let known: HashMap<String, String> = self
            .reader
            .macros
            .iter()
            .map(|(name, found)| (name.clone(), found.source(name)))
            .collect();
        let is_indented = !self.lengths.contains_key("parindent");
        let mut body = self.rest();
        // The figures may need what comes after the preamble.
        let mut added: Vec<String> = self
            .reader
            .macros
            .iter()
            .map(|(name, found)| (name, found.source(name)))
            .filter(|(name, found)| known.get(*name) != Some(found))
            .map(|(_, found)| found)
            .collect();
        added.sort();
        self.preamble += &added.concat();
        let total: u32 = self.exams.iter().map(|(count, _)| count).sum();
        self.settings.set("copies", total.max(1).to_string());
        if self.students.is_some() {
            // One sheet for each student: the text around it has its place already.
            for (i, (_, inside)) in self.exams.iter().enumerate() {
                body = body.replace(&format!("{}{i}{}", EXAM[0], EXAM[1]), inside);
            }
        } else if total > 0 {
            body = self.sheets(&body, total);
        }
        // Without this option, AMC lets a question go on to the next page.
        if !self.settings.has("box") {
            self.settings.set("box", "false");
        }
        // LaTeX starts its paragraphs with a space, unless it is told otherwise.
        if is_indented {
            let indent = if self.has_columns { "1em" } else { "1.5em" };
            self.settings.set("indent", indent);
        }
        let mut out = String::from("#import \"amc.typ\": *\n\n");
        let mut rules = String::new();
        for (_, rule) in &self.document_rules {
            rules += &format!("#set {rule}\n\n");
        }
        if let Some(students) = &self.students {
            // A document for each student.
            out += &rules;
            out += &body.replace("\u{e004}", &self.show_settings(Some(students)));
        } else {
            out += &format!("#show: exam{}\n\n", self.show_settings(None));
            if self.document_size != 1. {
                // The boxes and the spaces keep the size of the class.
                let size = length::number(self.document_size);
                out += &format!("#set text(size: {size}em)\n\n");
            }
            out += &rules;
            out += body.trim_start_matches('\n');
        }
        let mut lines = 0;
        // At most one empty line.
        let out: Vec<&str> = out
            .lines()
            .map(str::trim_end)
            .filter(|line| {
                lines = if line.is_empty() { lines + 1 } else { 0 };
                lines < 2
            })
            .collect();
        out.join("\n").trim_end().to_owned() + "\n"
    }

    /// Puts the content of each `\onecopy` at its place. LaTeX prints what is out of
    /// them once.
    fn sheets(&mut self, body: &str, total: u32) -> String {
        let block = |function: &str, text: &str| {
            format!(
                "#{function}{}\n\n",
                content(&(text.trim().to_owned() + "\n"))
            )
        };
        let mut parts = body.split(EXAM[0]);
        let before = parts.next().unwrap_or_default();
        let mut out = if self.has_common {
            block("common-subject", before)
        } else {
            let (definitions, drawn) = definitions(before);
            let drawn = drawn.map_or(String::new(), |text| block("before-sheets", &text));
            definitions + "\n" + &drawn
        };
        let mut first = 1;
        let last = self.exams.len() - 1;
        for (i, (count, inside)) in std::mem::take(&mut self.exams).into_iter().enumerate() {
            out += &if count == total {
                inside
            } else {
                block(
                    &format!("only-sheets(from: {first}, to: {})", first + count - 1),
                    &inside,
                )
            };
            first += count;
            let after = parts.next().and_then(|part| part.split_once(EXAM[1]));
            let (definitions, drawn) = definitions(after.map_or("", |(_, text)| text));
            out += &format!("\n\n{definitions}\n");
            if let Some(text) = drawn {
                // On the page of the sheet that comes next.
                out += &if i == last {
                    block("after-sheets", &text)
                } else {
                    block(&format!("only-sheets(from: {first}, to: {first})"), &text)
                };
            }
        }
        out
    }

    fn show_settings(&self, students: Option<&str>) -> String {
        // LaTeX starts its paragraphs with a space, unless it is told otherwise.
        let settings = self
            .settings
            .all
            .iter()
            .filter(|(name, _)| students.is_none() || name != "copies");
        let mut options: Vec<String> = settings.map(|(n, v)| format!("{n}: {v}")).collect();
        options.extend(students.map(|s| format!("students: {s}")));
        if students.is_some() {
            return format!("\n  {}", options.join(",\n  "));
        }
        let short = options.join(", ");
        match options.len() {
            0 => String::new(),
            _ if short.len() < 80 => format!(".with({short})"),
            _ => format!(".with(\n  {},\n)", options.join(",\n  ")),
        }
    }

    fn note(&mut self, reason: Reason, latex: &str) {
        let latex: String = latex.trim().chars().take(400).collect();
        let line = self.reader.line;
        if !self
            .notes
            .iter()
            .any(|n| n.line == line && n.latex == latex)
        {
            self.notes.push(Note {
                line,
                reason,
                latex,
            });
        }
    }

    /// A passage that only LaTeX can draw.
    fn figure(&mut self, latex: String) -> String {
        self.note(Reason::Figure, &latex);
        self.figures.push(Figure {
            latex,
            line: self.reader.line,
        });
        format!("{}{}{}", FIGURE[0], self.figures.len() - 1, FIGURE[1])
    }

    // -----------------------------------------------------------------------
    // Preamble

    fn read_preamble(&mut self, source: &str) {
        let Some(start) = source.find("\\begin{document}") else {
            return;
        };
        self.preamble = source[..start].to_owned();
        let mut out = Markup::default();
        while let Some(tok) = self.reader.peek() {
            match tok {
                Tok::Cmd(name) if name == "begin" => {
                    self.reader.next();
                    let name = self.reader.text_argument();
                    if name == "document" {
                        break;
                    }
                    self.reader.environment_body(&name);
                }
                Tok::Cmd(_) => {
                    let Some(Tok::Cmd(name)) = self.reader.next() else {
                        unreachable!()
                    };
                    // The document starts with the usual letters.
                    if switches::is_font(&name) {
                        continue;
                    }
                    if !self.setting(&name, &mut out) && !self.reader.macros.contains_key(&name) {
                        let latex = self.unknown_source(&name);
                        self.note(Reason::Preamble, &latex);
                    }
                }
                Tok::Raw(..) => {
                    let Some(Tok::Raw(name, text)) = self.reader.next() else {
                        unreachable!()
                    };
                    if name != "comment" {
                        self.note(Reason::Preamble, &format!("\\begin{{{name}}}{text}"));
                    }
                }
                _ => {
                    self.reader.next();
                }
            }
        }
        // The document ends at \end{document}.
        let mut body = vec![];
        let tokens = self.reader.take();
        self.reader.push(tokens);
        body.append(&mut self.usual_letters());
        body.append(&mut self.start);
        body.extend(self.reader.environment_body("document"));
        body.append(&mut self.end);
        self.reader.take();
        self.read_definitions(&body);
        if self.has_spaced_lists && self.settings.has("french-lists") {
            self.settings.set("french-lists", "\"spaced\"");
        }
        let has_title = body
            .iter()
            .any(|t| matches!(&t.tok, Tok::Cmd(name) if name == "maketitle"));
        if !has_title {
            let mut titles: Vec<_> = std::mem::take(&mut self.titles).into_iter().collect();
            titles.sort_by(|a, b| a.0.cmp(&b.0));
            for (name, text) in titles {
                self.note(
                    Reason::Preamble,
                    &format!("\\{name}{{{}}}", lex::source(&text)),
                );
            }
        }
        self.reader.push(body);
    }

    /// What `\begin{document}` does if the source has other usual letters.
    fn usual_letters(&mut self) -> Vec<Token> {
        let mut letters = Vec::new();
        for name in ["familydefault", "seriesdefault", "shapedefault"] {
            let Some(found) = self.reader.macros.get(name) else {
                continue;
            };
            let command = match lex::source(&found.body).trim() {
                "\\sfdefault" => "sffamily",
                "\\ttdefault" => "ttfamily",
                "\\bfdefault" => "bfseries",
                "\\itdefault" => "itshape",
                "\\sldefault" => "slshape",
                "\\scdefault" => "scshape",
                "\\rmdefault" | "\\mddefault" | "\\updefault" => continue,
                font => {
                    let latex = format!("\\renewcommand{{\\{name}}}{{{font}}}");
                    self.note(Reason::Preamble, &latex);
                    continue;
                }
            };
            let line = found.body.first().map_or(self.reader.line, |t| t.line);
            letters.push((command, line));
        }
        if let Some(found) = self.reader.macros.get("normalsize") {
            let line = found.body.first().map_or(self.reader.line, |t| t.line);
            letters.push(("normalsize", line));
        }
        let command = |(name, line): (&str, u32)| Token {
            tok: Tok::Cmd(name.to_owned()),
            line,
        };
        letters.into_iter().map(command).collect()
    }

    /// An element is only used later: it may need macros that come after it.
    fn read_definitions(&mut self, body: &[Token]) {
        let mut depth = 0;
        for (i, token) in body.iter().enumerate() {
            match &token.tok {
                Tok::Open => depth += 1,
                Tok::Close => depth -= 1,
                Tok::Cmd(name) if depth == 0 => {
                    let mut reader = Reader::default();
                    let rest = &body[i + 1..];
                    reader.push(rest[..rest.len().min(LONGEST_DEFINITION)].to_vec());
                    let found = match name.as_str() {
                        "def" | "gdef" => reader.definition(),
                        "newcommand" | "providecommand" => reader.new_command(),
                        _ => None,
                    };
                    if let Some((name, found)) = found {
                        self.reader.macros.entry(name).or_insert(found);
                    }
                }
                _ => {}
            }
        }
    }

    /// The command and the arguments that follow it.
    fn unknown_source(&mut self, name: &str) -> String {
        let mut out = format!("\\{name}");
        loop {
            match self.reader.peek() {
                Some(Tok::Char('*')) if out.len() == name.len() + 1 => {
                    self.reader.next();
                    out.push('*');
                }
                Some(Tok::Char('[')) => {
                    let argument = self.reader.optional().unwrap_or_default();
                    out += &format!("[{}]", lex::source(&argument));
                }
                Some(Tok::Open) => {
                    let argument = self.reader.argument();
                    out += &format!("{{{}}}", lex::source(&argument));
                }
                _ => return out,
            }
        }
    }
}

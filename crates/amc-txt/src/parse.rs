//! Reads the questions of a source.

use std::{
    fs,
    path::{Path, PathBuf},
};

use regex::Regex;

use crate::{
    Error, Mistake, MistakeKind, Result,
    values::{Values, is_true},
};

/// Files that can include one another. More is a mistake of the source.
const MAXIMUM_DEPTH: usize = 50;

const OPTIONS: [&str; 46] = [
    "Title",
    "Presentation",
    "Code",
    "Lang",
    "Font",
    "BoxColor",
    "PaperSize",
    "AnswerSheetTitle",
    "AnswerSheetPresentation",
    "AnswerSheetColumns",
    "CompleteMulti",
    "SeparateAnswerSheet",
    "AutoMarks",
    "DefaultScoringM",
    "DefaultScoringS",
    "L-Question",
    "L-None",
    "L-Name",
    "L-Student",
    "LaTeX",
    "LaTeX-Preambule",
    "LaTeX-BeginDocument",
    "LaTeX-BeginCopy",
    "LaTeX-EndCopy",
    "PDF-BeginCopy",
    "PDF-EndCopy",
    "LaTeXEngine",
    "xltxtra",
    "ShuffleQuestions",
    "Columns",
    "QuestionBlocks",
    "Arabic",
    "ArabicFont",
    "Disable",
    "ManualDuplex",
    "SingleSided",
    "L-OpenText",
    "L-OpenReserved",
    "CodeDigitsDirection",
    "PackageOptions",
    "NameFieldWidth",
    "NameFieldLines",
    "NameFieldLinespace",
    "TitleWidth",
    "Pages",
    "RandomSeed",
];
const PREASSOCIATION_OPTIONS: [&str; 3] =
    ["PreAssociation", "PreAssociationKey", "PreAssociationName"];
/// Name of the group of the questions that are not in another one.
const MAIN: &str = "_main_";

pub struct Answer {
    pub correct: bool,
    pub letter: String,
    pub scoring: String,
    pub text: String,
}

/// Question, or call of a group from the main one.
pub struct Question {
    pub values: Values,
    pub text: String,
    /// Whether the text is LaTeX code.
    pub is_latex: bool,
    pub answers: Vec<Answer>,
}

pub struct Group {
    pub id: String,
    /// Name in the LaTeX code, once it is chosen.
    pub name: String,
    pub values: Values,
    pub header: String,
    pub footer: String,
    parent: Option<usize>,
    /// Positions in [`Exam::questions`].
    pub questions: Vec<usize>,
}

/// Content of a source.
pub struct Exam {
    pub options: Values,
    pub groups: Vec<Group>,
    pub questions: Vec<Question>,
    pub needs_space: bool,
    pub names: Names,
    /// Lines with questions outside all the groups.
    pub ignored: Vec<usize>,
    /// File and line of the option `Pages`.
    pub pages: (PathBuf, usize),
}

/// Makes names that are not used yet.
#[derive(Default)]
pub struct Names(usize);

impl Names {
    pub fn next(&mut self) -> String {
        self.0 += 1;
        let mut number = self.0;
        let mut letters = Vec::new();
        while number > 0 {
            letters.push(char::from(b'A' + (number % 26) as u8));
            number /= 26;
        }
        letters.iter().rev().collect()
    }
}

impl Group {
    /// Name of the group in the LaTeX code.
    pub fn name(&mut self, names: &mut Names) -> &str {
        if !is_true(&self.name) {
            let letters = |id: &str| !id.is_empty() && id.chars().all(|c| c.is_ascii_alphabetic());
            self.name = if letters(&self.id) {
                self.id.clone()
            } else {
                format!("gr{}", names.next())
            };
        }
        &self.name
    }
}

/// Text completed by the next lines.
#[derive(Clone)]
enum Follow {
    Nothing,
    /// A text that is not used.
    Unused,
    Option(String),
    Header(usize),
    Footer(usize),
    Question(usize),
    /// Positions of the question and of the answer.
    Answer(usize, usize),
}

struct Expressions {
    comment: Regex,
    include: Regex,
    option: Regex,
    unknown: Regex,
    group: Regex,
    question: Regex,
    answer: Regex,
}

fn regex(expression: &str) -> Regex {
    Regex::new(expression).expect("the expression is valid")
}

impl Expressions {
    fn new() -> Self {
        let names: Vec<_> = OPTIONS.into_iter().chain(PREASSOCIATION_OPTIONS).collect();
        Self {
            comment: regex(r"^\s*#"),
            include: regex(r"(?i)^\s*IncludeFile:\s*(.*)"),
            option: regex(&format!(r"(?i)^\s*({}):\s*(.*)", names.join("|"))),
            unknown: regex(r"(?i)^([a-z0-9-]+):"),
            group: regex(r"^\s*\*([()])(?:\[([^\]]*)\])?\s*(.*)"),
            question: regex(r"^\s*(\*{1,2})(?:<([^>]*)>)?(?:\[([^\]]*)\])?(?:\{([^}]*)\})?\s*(.*)"),
            answer: regex(r"^\s*([+-])(?:\[([^\]]*)\])?(?:\{([^}]*)\})?\s*(.*)"),
        }
    }
}

struct Reader {
    exam: Exam,
    expressions: Expressions,
    mistakes: Vec<Mistake>,
    /// Files being read, each one included by the previous one.
    files: Vec<PathBuf>,
    line: usize,
    follow: Follow,
    group: Option<usize>,
    question: Option<usize>,
}

impl Exam {
    pub fn read(source: &Path) -> Result<Self> {
        let mut reader = Reader {
            exam: Self {
                options: Values::default(),
                groups: Vec::new(),
                questions: Vec::new(),
                needs_space: false,
                names: Names::default(),
                ignored: Vec::new(),
                pages: (source.to_owned(), 0),
            },
            expressions: Expressions::new(),
            mistakes: Vec::new(),
            files: Vec::new(),
            line: 0,
            follow: Follow::Nothing,
            group: None,
            question: None,
        };
        reader.group = Some(reader.find_group(MAIN, None, Values::default(), ""));
        reader.read_file(source)?;
        reader.files.push(source.to_owned());
        reader.check_answers();
        if reader.mistakes.is_empty() {
            Ok(reader.exam)
        } else {
            Err(Error::Mistakes(reader.mistakes))
        }
    }
}

impl Reader {
    fn mistake(&mut self, kind: MistakeKind) {
        self.mistakes.push(Mistake {
            file: self.files.last().cloned().unwrap_or_default(),
            line: self.line,
            kind,
        });
    }

    fn read_file(&mut self, path: &Path) -> Result<()> {
        let content = fs::read(path).map_err(|source| Error::Read {
            path: path.to_owned(),
            source,
        })?;
        self.files.push(path.to_owned());
        let content = content.strip_prefix(b"\xEF\xBB\xBF").unwrap_or(&content);
        let content = content.strip_suffix(b"\n").unwrap_or(content);
        let mut verbatim = false;
        // An empty file has no line.
        let lines = content.split(|byte| *byte == b'\n');
        for (index, line) in lines.enumerate().filter(|_| !content.is_empty()) {
            self.line = index + 1;
            let Ok(line) = std::str::from_utf8(line) else {
                self.mistake(MistakeKind::Encoding);
                break;
            };
            if verbatim {
                self.append("\n");
                self.append(line);
                verbatim = !line.to_ascii_lowercase().contains("[/verbatim]");
            } else if line.contains("[verbatim]") && !line.contains("[/verbatim]") {
                if matches!(self.follow, Follow::Nothing) {
                    self.mistake(MistakeKind::VerbatimOutsideText);
                }
                self.append(line);
                verbatim = true;
            } else {
                self.read_line(line)?;
            }
        }
        self.clean_up();
        self.files.pop();
        Ok(())
    }

    fn read_line(&mut self, line: &str) -> Result<()> {
        let part = |captures: &regex::Captures, index| {
            captures.get(index).map(|part| part.as_str().to_owned())
        };
        if self.expressions.comment.is_match(line) {
            return Ok(());
        }
        if let Some(c) = self.expressions.include.captures(line) {
            let name = c[1].trim_end().to_owned();
            self.include(&name)?;
            self.append("\n");
            return Ok(());
        }
        if let Some(c) = self.expressions.option.captures(line) {
            let name = c[1].to_lowercase();
            self.exam.options.set(&name, &c[2]);
            if name == "pages" {
                let file = self.files.last().cloned().unwrap_or_default();
                self.exam.pages = (file, self.line);
            }
            self.set_follow(Follow::Option(name));
            self.check_answers();
            self.question = None;
            return Ok(());
        }
        if let Some(c) = self.expressions.unknown.captures(line) {
            let name = c[1].to_owned();
            self.mistake(MistakeKind::UnknownOption(name));
        }
        if let Some(c) = self.expressions.group.captures(line) {
            let values = Values::parse(part(&c, 2).as_deref());
            let text = c[3].to_owned();
            if &c[1] == "(" {
                self.open_group(values, &text);
            } else {
                self.close_group(text);
            }
            return Ok(());
        }
        if let Some(c) = self.expressions.question.captures(line) {
            let multiple = if c[1].len() == 2 { "1" } else { "" };
            let (open, scoring) = (part(&c, 2), part(&c, 4));
            let mut values = Values::parse(part(&c, 3).as_deref());
            values.set_default("multiple", multiple);
            values.set_default("open", &open.unwrap_or_default());
            values.set_default("scoring", &scoring.unwrap_or_default());
            let text = c[5].to_owned();
            self.check_answers();
            self.add_question(values, text);
            return Ok(());
        }
        if let Some(c) = self.expressions.answer.captures(line) {
            let Some(question) = self.question else {
                self.mistake(MistakeKind::AnswerOutsideQuestion);
                return Ok(());
            };
            let answer = Answer {
                correct: &c[1] == "+",
                letter: part(&c, 2).unwrap_or_default(),
                scoring: part(&c, 3).unwrap_or_default(),
                text: c[4].to_owned(),
            };
            let answers = &mut self.exam.questions[question].answers;
            answers.push(answer);
            let position = answers.len() - 1;
            self.set_follow(Follow::Answer(question, position));
            return Ok(());
        }
        self.append("\n");
        self.append(line);
        Ok(())
    }

    fn include(&mut self, name: &str) -> Result<()> {
        let folder = self.files.last().and_then(|file| file.parent());
        let path = folder.unwrap_or(Path::new("")).join(name);
        if !path.is_file() {
            self.mistake(MistakeKind::MissingFile(path));
            return Ok(());
        }
        if self.files.len() >= MAXIMUM_DEPTH {
            self.mistake(MistakeKind::IncludeDepth(path));
            return Ok(());
        }
        let same = |file: &PathBuf| {
            let (file, path) = (file.canonicalize(), path.canonicalize());
            file.is_ok_and(|file| path.is_ok_and(|path| path == file))
        };
        if self.files.iter().any(same) {
            self.mistake(MistakeKind::IncludeLoop(path));
            return Ok(());
        }
        let line = self.line;
        self.read_file(&path)?;
        self.line = line;
        Ok(())
    }

    fn open_group(&mut self, values: Values, text: &str) {
        self.exam.needs_space |= values.is_true("needspace");
        let id = values.text("group").to_owned();
        let group = self.find_group(&id, self.group, values, text);
        self.group = Some(group);
        self.set_follow(Follow::Header(group));
    }

    fn close_group(&mut self, text: String) {
        let Some(group) = self.group else {
            self.set_follow(Follow::Unused);
            return;
        };
        self.clean_up();
        self.exam.groups[group].footer = text;
        self.follow = Follow::Footer(group);
        self.group = self.exam.groups[group].parent;
    }

    fn add_question(&mut self, mut values: Values, text: String) {
        let group = match values.get("group") {
            Some(id) if is_true(id) => {
                let id = id.to_owned();
                Some(self.find_group(&id, None, Values::default(), ""))
            }
            _ => self.group,
        };
        let question = self.exam.questions.len();
        self.exam.questions.push(Question {
            text: values.take("text").unwrap_or(text),
            values,
            is_latex: false,
            answers: Vec::new(),
        });
        match group {
            Some(group) => self.exam.groups[group].questions.push(question),
            None => self.exam.ignored.push(self.line),
        }
        self.question = Some(question);
        self.set_follow(Follow::Question(question));
    }

    /// Position of a group, which is created if needed. The other arguments
    /// are only for a new group.
    fn find_group(
        &mut self,
        id: &str,
        parent: Option<usize>,
        mut values: Values,
        header: &str,
    ) -> usize {
        let id = if is_true(id) {
            if let Some(group) = self.exam.groups.iter().position(|group| group.id == id) {
                return group;
            }
            id.to_owned()
        } else {
            format!("unnamed{}", self.exam.names.next())
        };
        let mut call = Question {
            text: String::new(),
            values: values.clone(),
            is_latex: true,
            answers: Vec::new(),
        };
        let header = values.take("header").unwrap_or_else(|| header.to_owned());
        let mut group = Group {
            id: values.take("id").unwrap_or_else(|| id.clone()),
            name: values.take("name").unwrap_or_default(),
            header,
            footer: values.take("footer").unwrap_or_default(),
            values,
            parent,
            questions: Vec::new(),
        };
        // The main group prints the other ones.
        if id != MAIN {
            call.text = format!("\\insertPlainGroup{}", group.name(&mut self.exam.names));
            if let Some(text) = call.values.take("text") {
                call.text = text;
                call.is_latex = false;
            }
            call.values.set_default("textonly", "1");
            let main = self.find_group(MAIN, None, Values::default(), "");
            self.exam.groups[main]
                .questions
                .push(self.exam.questions.len());
            self.exam.questions.push(call);
        }
        self.exam.groups.push(group);
        self.exam.groups.len() - 1
    }

    fn check_answers(&mut self) {
        let Some(question) = self.question else {
            return;
        };
        let question = &self.exam.questions[question];
        let correct = question.answers.iter().filter(|a| a.correct).count();
        let any = question.values.is_true("multiple") || question.values.is_true("indicative");
        if question.answers.len() < 2 {
            self.mistake(MistakeKind::TooFewAnswers);
        } else if !any && correct != 1 {
            self.mistake(MistakeKind::CorrectAnswers(correct));
        }
    }

    fn followed(&mut self) -> Option<&mut String> {
        let exam = &mut self.exam;
        match &self.follow {
            Follow::Nothing | Follow::Unused => None,
            Follow::Option(name) => Some(exam.options.text_mut(name)),
            Follow::Header(group) => Some(&mut exam.groups[*group].header),
            Follow::Footer(group) => Some(&mut exam.groups[*group].footer),
            Follow::Question(question) => Some(&mut exam.questions[*question].text),
            Follow::Answer(question, answer) => {
                Some(&mut exam.questions[*question].answers[*answer].text)
            }
        }
    }

    fn append(&mut self, text: &str) {
        if let Some(followed) = self.followed() {
            followed.push_str(text);
        }
    }

    fn clean_up(&mut self) {
        if let Some(followed) = self.followed() {
            *followed = followed.trim().to_owned();
        }
    }

    /// Ends a text, and chooses the next one.
    fn set_follow(&mut self, follow: Follow) {
        self.clean_up();
        self.follow = follow;
    }
}

//! Marks as a spreadsheet with formulas, like `AMC::Export::ods`.

use std::{
    collections::{HashMap, HashSet},
    path::Path,
};

use amc_project::{Module, Project};
use amc_scoring::Value;
use rusqlite::{Connection, OptionalExtension, params};

use crate::{
    Flow, GroupTotal, Language, Ods, Report, Result, Settings,
    csv::title,
    marks::{Marks, Row, Thresholds, variable},
    merged::Merged,
    output::{default_file, write},
    questions::{Exam, Question, ZONE_BOX, code_values, indicative, letter},
    spreadsheet::{
        Cell, Content, Document, Sheet, column_ranges, digits, escape, fixed, reference, row_ranges,
    },
    topics::{Outcome, Source, Topics},
};

const HEADERS: usize = 2;
const QUESTION_WIDTH: f64 = 1.0;

/// Writes the marks of a project to `file`, by default in its `exports`
/// folder.
pub fn export_ods(project: &Project, settings: &Settings, file: Option<&Path>) -> Result<Report> {
    let merged = Merged::read(project)?;
    let project = merged.as_deref().unwrap_or(project);
    let ods = &settings.ods;
    let words = Words::new(settings.language);
    let marks = Marks::read(project, settings, false)?;
    let scoring = project.current(Module::Scoring)?;
    let mut exam = Exam::read(project, &scoring, false)?;
    if let Some(merged) = &merged {
        merged.label(&mut exam.questions, settings.language);
    }
    let marking = Marking::read(&scoring)?;
    let (counted, indicative) = split(&scoring, exam.questions)?;
    let topics = Topics::read(project)?;

    let mut table = MarksTable {
        ods,
        words: &words,
        marks: &marks,
        marking: &marking,
        scoring: &scoring,
        columns: columns(ods, &topics, &counted, &indicative, &exam.codes, &marks),
        topics: &topics,
        sheet: Sheet::new(if ods.sheet.is_empty() {
            words.marks
        } else {
            &ods.sheet
        }),
        maximum_row: 0,
        null_row: None,
    };
    table.fill(settings.language)?;
    let (topic_styles, conditional_styles) = table.topic_styles();
    let mut sheets = vec![table.sheet];

    let flows = [
        (ods.statistics, &counted, words.statistics, false),
        (
            ods.indicative_statistics,
            &indicative,
            words.indicative_statistics,
            true,
        ),
    ];
    if flows.iter().any(|(flow, ..)| flow.is_some()) {
        let statistics = Statistics::read(project, &scoring)?;
        for (flow, questions, name, indicative) in flows {
            if let Some(flow) = flow {
                let mut sheet = Sheet::new(name);
                statistics.fill(&mut sheet, &words, flow, questions, indicative);
                sheets.push(sheet);
            }
        }
    }
    sheets.push(legend(&words, ods.statistics.is_some()));
    distinguish(&mut sheets);

    let decimals = marking.decimals().to_string();
    let document = Document {
        title: ods.title.clone(),
        styles: include_str!("ods/styles.xml")
            .replace("{decimals}", &decimals)
            .replace("{topics}", &topic_styles),
        conditional_styles,
        sheets,
    };
    let file = match file {
        Some(file) => file.to_owned(),
        None => default_file(project, marks.fake, "ods"),
    };
    write(&file, &document.to_bytes()?)?;
    Ok(Report {
        topic_problems: topics.problems,
        ..Report::new(&marks, file)
    })
}

/// The code of the exam may be the name of another sheet.
fn distinguish(sheets: &mut [Sheet]) {
    let (first, others) = sheets.split_at_mut(1);
    let name = &mut first[0].name;
    let same = |name: &str| {
        others
            .iter()
            .any(|o| o.name.to_lowercase() == name.to_lowercase())
    };
    while same(name) {
        name.push('_');
    }
}

/// How the mark is computed from the scores.
struct Marking {
    maximum: f64,
    /// Mark without any point.
    null: f64,
    floor: Option<f64>,
    /// Whether the mark cannot be above the maximum.
    ceiling: bool,
    /// Function and step.
    rounding: Option<(&'static str, f64)>,
}

impl Marking {
    fn read(scoring: &Connection) -> Result<Self> {
        let variable = |name| variable(scoring, name);
        let number = |value: &Value| Value::Text(value.to_string().replacen(',', ".", 1)).number();
        let grain = number(&variable("granularity")?);
        let function = match variable("rounding")?.to_string().bytes().next() {
            Some(b'i') => Some("ROUNDDOWN"),
            Some(b'n') => Some("ROUND"),
            Some(b's') => Some("ROUNDUP"),
            _ => None,
        };
        let floor = variable("mark_floor")?;
        let has_letters = |value: &Value| value.to_string().contains(char::is_alphabetic);
        Ok(Self {
            maximum: number(&variable("mark_max")?),
            null: number(&variable("mark_null")?),
            floor: Some(floor)
                .filter(|floor| !floor.to_string().is_empty() && !has_letters(floor))
                .map(|floor| number(&floor)),
            ceiling: variable("ceiling")?.is_true(),
            rounding: function
                .map(|f| (f, grain))
                .filter(|(_, grain)| *grain > 0.0),
        })
    }

    /// Decimals to show in the marks.
    fn decimals(&self) -> usize {
        match self.rounding {
            None => 3,
            Some((_, grain)) => {
                let grain = grain.to_string();
                grain
                    .split_once('.')
                    .map_or(0, |(_, decimals)| decimals.len())
            }
        }
    }

    /// Result of the formula of a mark.
    fn mark(&self, total: f64, maximum: f64) -> f64 {
        let points = if self.maximum > 0.0 {
            total / maximum * (self.maximum - self.null)
        } else {
            total
        };
        let points = match self.rounding {
            Some((function, grain)) => {
                let steps: f64 = digits(points / grain);
                grain
                    * match function {
                        "ROUNDDOWN" => steps.trunc(),
                        "ROUNDUP" => steps.abs().ceil().copysign(steps),
                        _ => steps.round(),
                    }
            }
            None => points,
        };
        let mut mark = self.null + points;
        if self.maximum > 0.0 && self.ceiling {
            mark = mark.min(self.maximum);
        }
        self.floor.map_or(mark, |floor| mark.max(floor))
    }

    /// Formula of a mark, from the names of the cells.
    fn formula(&self, total: &str, maximum: &str, best: &str, null: Option<&str>) -> String {
        let rounded = |points: String| {
            let points = match self.rounding {
                Some((function, grain)) => format!("{function}({points}/{grain};0)*{grain}"),
                None => points,
            };
            match null {
                Some(null) => format!("{null}+{points}"),
                None => points,
            }
        };
        let floored = |mark: String| match self.floor {
            Some(floor) => format!("MAX({floor};{mark})"),
            None => mark,
        };
        let scale = match null {
            Some(null) => format!("({best}-{null})"),
            None => best.to_owned(),
        };
        let mut mark = rounded(format!("{total}/{maximum}*{scale}"));
        if self.ceiling {
            mark = format!("MIN({best};{mark})");
        }
        // Without a maximum, the mark is the total.
        let free = floored(rounded(total.to_owned()));
        format!("IF({best}>0;{};{free})", floored(mark))
    }
}

/// Questions that count in the mark, and indicative ones. A question can be
/// both, on different sheets.
fn split(scoring: &Connection, questions: Vec<Question>) -> Result<(Vec<Question>, Vec<Question>)> {
    let kinds = |indicative: bool| -> Result<HashSet<i64>> {
        let sql = "SELECT DISTINCT question FROM scoring_question WHERE indicative=?";
        let mut statement = scoring.prepare(sql)?;
        let rows = statement.query_map([indicative], |row| row.get(0))?;
        Ok(rows.collect::<rusqlite::Result<_>>()?)
    };
    let (counted, indicative) = (kinds(false)?, kinds(true)?);
    let mut result = (Vec::new(), Vec::new());
    for question in questions {
        if indicative.contains(&question.id) {
            result.1.push(Question {
                id: question.id,
                title: question.title.clone(),
            });
        }
        if counted.contains(&question.id) {
            result.0.push(question);
        }
    }
    Ok(result)
}

/// Column of the main table.
enum Column {
    /// Of the student.
    Student(String),
    Mark,
    Total,
    Maximum,
    /// Value of a topic, from its position.
    Topic(usize),
    /// Level of a topic.
    Level(usize),
    Question {
        id: i64,
        title: String,
    },
    /// Sum of the previous columns, which are the questions of a group.
    Group {
        name: String,
        questions: usize,
    },
    /// Question that does not count in the mark.
    Indicative {
        id: i64,
        title: String,
    },
    Code(String),
}

fn columns(
    ods: &Ods,
    topics: &Topics,
    counted: &[Question],
    indicative: &[Question],
    codes: &[String],
    marks: &Marks,
) -> Vec<Column> {
    let mut columns: Vec<_> = ods.columns.iter().cloned().map(Column::Student).collect();
    if marks.several_sheets {
        columns.push(Column::Student("copy.version".into()));
    }
    columns.extend([Column::Mark, Column::Total, Column::Maximum]);
    let exported = topics.in_exam();
    columns.extend(exported.iter().copied().map(Column::Topic));
    let with_levels = exported
        .into_iter()
        .filter(|topic| !topics.all[*topic].levels.is_empty());
    columns.extend(with_levels.map(Column::Level));

    let group = |question: &Question| -> Option<String> {
        ods.group_total?;
        // As in AMC, the name is not empty.
        let start = question.title.chars().next()?.len_utf8();
        let end = question.title[start..].find(&ods.group_separator)?;
        Some(question.title[..start + end].to_owned())
    };
    for questions in counted.chunk_by(|a, b| group(a) == group(b)) {
        columns.extend(questions.iter().map(|question| Column::Question {
            id: question.id,
            title: question.title.clone(),
        }));
        if let Some(name) = group(&questions[0]) {
            columns.push(Column::Group {
                name,
                questions: questions.len(),
            });
        }
    }
    columns.extend(indicative.iter().map(|question| Column::Indicative {
        id: question.id,
        title: question.title.clone(),
    }));
    columns.extend(codes.iter().cloned().map(Column::Code));
    columns
}

struct Score {
    score: Value,
    maximum: Value,
    /// Letter that tells why this score was given.
    why: String,
}

impl Score {
    /// Scores of a sheet, for each question.
    fn read(scoring: &Connection, (student, copy): (i64, i64)) -> Result<HashMap<i64, Self>> {
        let mut statement = scoring.prepare_cached(
            "SELECT question,score,max,why FROM scoring_score WHERE student=? AND copy=?",
        )?;
        let rows = statement.query_map([student, copy], |row| {
            let score = Score {
                score: row.get(1)?,
                maximum: row.get(2)?,
                why: row.get::<_, Value>(3)?.to_string().to_lowercase(),
            };
            Ok((row.get(0)?, score))
        })?;
        Ok(rows.collect::<rusqlite::Result<_>>()?)
    }
}

/// What the students got in a column.
#[derive(Default)]
struct Results {
    /// Rows with a value.
    rows: Vec<usize>,
    sum: f64,
    /// Highest score that can be had in a group, if it is always the same.
    maximum: Option<f64>,
    different: bool,
}

impl Results {
    fn add(&mut self, row: usize, value: f64) {
        self.rows.push(row);
        self.sum += value;
    }

    fn mean(&self) -> f64 {
        self.sum / self.rows.len() as f64
    }
}

struct MarksTable<'a> {
    ods: &'a Ods,
    words: &'a Words,
    marks: &'a Marks,
    marking: &'a Marking,
    scoring: &'a Connection,
    topics: &'a Topics,
    columns: Vec<Column>,
    sheet: Sheet,
    maximum_row: usize,
    null_row: Option<usize>,
}

impl MarksTable<'_> {
    fn fill(&mut self, language: Language) -> Result<()> {
        if !self.ods.title.is_empty() {
            self.sheet.set(0, 0, Cell::text("Title", &self.ods.title));
            self.sheet.set_height(0, 0.8);
        }
        let mark = self.position(&Column::Mark);
        let mut row = HEADERS;
        self.headers(row, language);
        if self.marking.null != 0.0 {
            row += 1;
            self.null_row = Some(row);
            self.special_row(row, self.words.null);
            let null = Content::Number(self.marking.null);
            self.sheet.set(row, mark, Cell::new("Mark", null));
        }
        row += 1;
        self.maximum_row = row;
        self.special_row(row, self.words.maximum);
        let maximum = Content::Number(self.marking.maximum);
        self.sheet.set(row, mark, Cell::new("Mark", maximum));
        row += 1;
        let mean_row = row;
        self.special_row(row, self.words.mean);
        if self.ods.filter {
            row += 1;
            for (column, kind) in self.columns.iter().enumerate() {
                let cell = match self.title(kind, language) {
                    (_, title, false) => Cell::text("FilterHeader", title),
                    _ => Cell::new("FilterHeader", Content::Empty),
                };
                self.sheet.set(row, column, cell);
            }
            let last = (row + self.marks.rows.len(), self.columns.len() - 1);
            self.sheet.filter = Some(((row, 0), last));
        }
        let mut results: Vec<_> = self.columns.iter().map(|_| Results::default()).collect();
        for (index, student) in self.marks.rows.iter().enumerate() {
            self.student(row + 1 + index, student, &mut results)?;
        }
        self.summary(mean_row, &results)
    }

    fn position(&self, column: &Column) -> usize {
        let kind = std::mem::discriminant(column);
        let mut columns = self.columns.iter();
        let position = columns.position(|column| std::mem::discriminant(column) == kind);
        position.unwrap_or_default()
    }

    /// Style and text of a title, and whether it is vertical.
    fn title(&self, column: &Column, language: Language) -> (&'static str, String, bool) {
        match column {
            Column::Student(name) => ("Header", title(name, &self.marks.key, language), false),
            Column::Mark => ("Header", self.words.mark.into(), false),
            Column::Total => ("Header", self.words.total.into(), false),
            Column::Maximum => ("Header", self.words.best.into(), false),
            Column::Topic(topic) | Column::Level(topic) => {
                let title = self.topics.all[*topic].id.clone();
                ("TopicHeader", title, true)
            }
            Column::Question { title, .. } => ("VerticalHeader", title.clone(), true),
            Column::Group { name, .. } => ("GroupHeader", format!("<{name}>"), true),
            Column::Indicative { title, .. } => ("IndicativeHeader", title.clone(), true),
            Column::Code(code) => ("IndicativeHeader", code.clone(), true),
        }
    }

    fn headers(&mut self, row: usize, language: Language) {
        let mut height: f64 = 0.7;
        for (index, column) in self.columns.iter().enumerate() {
            let (style, title, vertical) = self.title(column, language);
            let width = match column {
                Column::Student(name) => {
                    let values = self
                        .marks
                        .rows
                        .iter()
                        .map(|row| text_size(&row.column(name)));
                    values.fold(text_size(&title), f64::max)
                }
                Column::Mark => 1.5,
                Column::Total => text_size(&title).max(1.2),
                Column::Maximum => text_size(&title).max(1.0),
                Column::Topic(_) => 1.5,
                _ => QUESTION_WIDTH,
            };
            if vertical {
                height = height.max(text_size(&title));
            }
            self.sheet.set_width(index, width);
            if self.is_hidden(column) {
                self.sheet.hide(index);
            }
            self.sheet.set(row, index, Cell::text(style, title));
        }
        self.sheet.set_height(row, height);
    }

    /// Name of a row before those of the students.
    fn special_row(&mut self, row: usize, name: &str) {
        let cell = Cell {
            covers: 1,
            ..Cell::text("Label", name)
        };
        self.sheet.set(row, self.position(&Column::Total), cell);
    }

    fn student(&mut self, row: usize, student: &Row, results: &mut [Results]) -> Result<()> {
        let (scores, indicative, codes, outcomes) = match student.sheet {
            Some(sheet) => (
                Score::read(self.scoring, sheet)?,
                indicative(self.scoring, sheet.0)?,
                code_values(self.scoring, sheet)?,
                self.topics.outcomes(sheet)?,
            ),
            None => Default::default(),
        };
        let not_applicable = || Cell::new("NotApplicable", Content::Empty);
        // Columns that make the total.
        let mut counted: Vec<usize> = Vec::new();
        let mut total = 0.0;
        for (index, column) in self.columns.iter().enumerate() {
            let cell = match column {
                Column::Student(name) => {
                    let style = match name.as_str() {
                        "student.key" => "Identifier",
                        "student.copy" | "copy.version" => "Sheet",
                        _ => "Label",
                    };
                    Cell::text(style, student.column(name))
                }
                // These two depend on the scores.
                Column::Mark | Column::Total => continue,
                _ if student.sheet.is_none() => match column {
                    Column::Code(_) => Cell::new("Indicative", Content::Empty),
                    _ => not_applicable(),
                },
                Column::Maximum => Cell::new("Score", number(&student.maximum)),
                Column::Topic(topic) | Column::Level(topic) => match &outcomes[*topic] {
                    None => not_applicable(),
                    Some(outcome) if matches!(column, Column::Topic(_)) => {
                        self.topic(row, *topic, outcome)
                    }
                    Some(outcome) => self.level(row, *topic, outcome),
                },
                Column::Question { id, .. } | Column::Indicative { id, .. }
                    if indicative.contains(id) =>
                {
                    let score = scores.get(id).map_or(Content::Empty, |s| number(&s.score));
                    Cell::new("Indicative", score)
                }
                // Its score is in another column.
                Column::Indicative { .. } => not_applicable(),
                Column::Question { id, .. } => match scores.get(id) {
                    Some(score) if score.score.is_defined() => {
                        counted.push(index);
                        total += score.score.number();
                        results[index].add(row, score.score.number());
                        let style = if score.why.contains('c') {
                            "Cancelled"
                        } else if score.why.contains('v') {
                            "NoAnswer"
                        } else if score.why.contains('e') {
                            "Invalid"
                        } else {
                            "Score"
                        };
                        Cell::new(style, number(&score.score))
                    }
                    _ => not_applicable(),
                },
                Column::Group { questions, .. } => {
                    let first = counted.partition_point(|column| *column < index - questions);
                    let columns = &counted[first..];
                    if columns.is_empty() {
                        not_applicable()
                    } else {
                        let scores = columns.iter().filter_map(|column| {
                            let Column::Question { id, .. } = &self.columns[*column] else {
                                return None;
                            };
                            scores.get(id)
                        });
                        let (sum, maximum) = scores.fold((0.0, 0.0), |(sum, maximum), score| {
                            (sum + score.score.number(), maximum + score.maximum.number())
                        });
                        self.group(row, columns, sum, maximum, &mut results[index])
                    }
                }
                Column::Code(code) => {
                    let value = codes.get(code).map_or("", String::as_str);
                    Cell::text("Indicative", value)
                }
            };
            self.sheet.set(row, index, cell);
        }

        let position = self.position(&Column::Mark);
        let total_position = self.position(&Column::Total);
        if student.sheet.is_none() {
            let mark = Cell::text("Label", student.mark.to_string());
            self.sheet.set(row, position, mark);
            self.sheet.set(row, total_position, not_applicable());
            return Ok(());
        }
        // With some scoring strategies, the total is not this sum. The mark is
        // always that of the project.
        let same = |a: f64, b: f64| (a - b).abs() < 1e-9;
        let summed = !counted.is_empty() && same(total, student.total.number());
        let total = Cell {
            formula: summed.then(|| format!("SUM({})", row_ranges(row, &counted))),
            ..Cell::new("Score", number(&student.total))
        };
        self.sheet.set(row, total_position, total);
        let formula = self.marking.formula(
            &reference(row, total_position),
            &reference(row, self.position(&Column::Maximum)),
            &fixed(self.maximum_row, position),
            self.null_row.map(|null| fixed(null, position)).as_deref(),
        );
        let maximum = student.maximum.number();
        let computed = maximum != 0.0
            && same(
                self.marking.mark(student.total.number(), maximum),
                student.mark.number(),
            );
        let mark = Cell {
            formula: computed.then_some(formula),
            ..Cell::new("Mark", number(&student.mark))
        };
        self.sheet.set(row, position, mark);
        results[position].add(row, student.mark.number());
        Ok(())
    }

    fn topic(&self, row: usize, topic: usize, outcome: &Outcome) -> Cell {
        let position = |source| {
            let position = self.columns.iter().position(|column| match column {
                Column::Question { id, .. } | Column::Indicative { id, .. } => {
                    source == Source::Question(*id)
                }
                Column::Topic(topic) => source == Source::Topic(*topic),
                _ => false,
            })?;
            let is_percentage = match source {
                Source::Topic(topic) => self.topics.all[topic].is_percentage(),
                Source::Question(_) => false,
            };
            Some((position, is_percentage))
        };
        let topic_read = &self.topics.all[topic];
        let content = if topic_read.is_percentage() {
            Content::Percentage(outcome.value / 100.0)
        } else {
            Content::Number(outcome.value)
        };
        let style = if topic_read.levels.is_empty() {
            format!("Topic{topic}")
        } else {
            format!("TopicLevel{topic}")
        };
        Cell {
            formula: topic_read.formula(outcome, row, position),
            ..Cell::new(style, content)
        }
    }

    fn level(&self, row: usize, topic: usize, outcome: &Outcome) -> Cell {
        let value = self.columns.iter().position(|column| match column {
            Column::Topic(other) => *other == topic,
            _ => false,
        });
        let levels = &self.topics.all[topic].levels;
        let content = match outcome.level.map(|level| &levels[level]) {
            None => Content::Text("?".into()),
            Some(level) => match level.code_number() {
                Some(number) => Content::Number(number),
                None => Content::Text(level.code.to_string()),
            },
        };
        Cell {
            formula: value.map(|column| {
                let value = reference(row, column);
                self.topics.all[topic].level_formula(&value)
            }),
            ..Cell::new(format!("Level{topic}"), content)
        }
    }

    /// Whether the topics say to hide a column. The values are shown if there
    /// is no level to replace them.
    fn is_hidden(&self, column: &Column) -> bool {
        let (values, levels) = self.topics.visible_columns();
        match column {
            Column::Topic(topic) => {
                let has_levels = !self.topics.all[*topic].levels.is_empty();
                !(values || (levels && !has_levels))
            }
            Column::Level(_) => !levels,
            _ => false,
        }
    }

    /// Styles of the topics, and those that depend on the values: the cells
    /// have the color of the level.
    fn topic_styles(&self) -> (String, String) {
        let (mut styles, mut conditional) = (String::new(), String::new());
        let background = |color: &str| {
            format!("<style:table-cell-properties fo:background-color=\"{color}\"/></style:style>")
        };
        let start = |name: &str, parent: &str| {
            format!(
                "<style:style style:name=\"{name}\" style:family=\"table-cell\" \
                 style:parent-style-name=\"{parent}\""
            )
        };
        let first = self.sheet_row();
        for (position, column) in self.columns.iter().enumerate() {
            let (Column::Topic(index) | Column::Level(index)) = column else {
                continue;
            };
            let topic = &self.topics.all[*index];
            let is_value = matches!(column, Column::Topic(_));
            let (name, all) = if is_value {
                (format!("Topic{index}"), format!("TopicLevel{index}"))
            } else {
                ("Level".to_owned(), format!("Level{index}"))
            };
            if is_value {
                let (kind, unit) = if topic.is_percentage() {
                    ("percentage", "<number:text>%</number:text>")
                } else {
                    ("number", "")
                };
                styles += &format!(
                    "<number:{kind}-style style:name=\"N-{name}\">\
                     <number:number number:decimal-places=\"{0}\" \
                     number:min-decimal-places=\"{0}\" number:min-integer-digits=\"1\"/>\
                     {unit}</number:{kind}-style>",
                    topic.value_decimals()
                );
                styles += &start(&name, "Topic");
                styles += &format!(" style:data-style-name=\"N-{name}\"/>");
            }
            if topic.levels.is_empty() {
                continue;
            }
            conditional += &start(&all, &name);
            conditional.push('>');
            let cell = reference(first, position);
            let address = escape(&self.sheet.address((first, position)));
            for (number, level) in topic.levels.iter().enumerate() {
                let style = format!("{all}-{number}");
                let color = level
                    .color
                    .map_or("#eaeaea".into(), |color| color.to_string());
                styles += &start(&style, &name);
                styles += &format!(">{}", background(&color));
                let condition = if is_value {
                    topic.level_condition(level, &cell)
                } else {
                    format!("{cell}={}", level.formula_code())
                };
                conditional += &format!(
                    "<style:map style:condition=\"is-true-formula({})\" \
                     style:apply-style-name=\"{style}\" \
                     style:base-cell-address=\"{address}\"/>",
                    escape(&condition)
                );
            }
            conditional += "</style:style>";
        }
        (styles, conditional)
    }

    /// First row of the students.
    fn sheet_row(&self) -> usize {
        self.maximum_row + 2 + usize::from(self.ods.filter)
    }

    fn group(
        &self,
        row: usize,
        columns: &[usize],
        sum: f64,
        maximum: f64,
        results: &mut Results,
    ) -> Cell {
        let formula = format!("SUM({})", row_ranges(row, columns));
        let percentage = self.ods.group_total == Some(GroupTotal::Percentage);
        if percentage && maximum == 0.0 {
            return Cell::new("NotApplicable", Content::Empty);
        }
        let known = *results.maximum.get_or_insert(maximum);
        // The sums of the same scores in another order can differ a little.
        results.different |= (known - maximum).abs() > 1e-9;
        if percentage {
            results.add(row, sum / maximum);
            Cell {
                formula: Some(format!("{formula}/{maximum}")),
                ..Cell::new("GroupRate", Content::Percentage(sum / maximum))
            }
        } else {
            results.add(row, sum);
            Cell {
                formula: Some(formula),
                ..Cell::new("Group", Content::Number(sum))
            }
        }
    }

    /// Highest and mean scores.
    fn summary(&mut self, mean_row: usize, results: &[Results]) -> Result<()> {
        let highest = |question: i64| -> Result<Option<f64>> {
            let sql = "SELECT MAX(max) FROM scoring_score WHERE question=?";
            let highest: Value = self.scoring.query_row(sql, [question], |row| row.get(0))?;
            Ok(highest.is_defined().then(|| highest.number()))
        };
        for (index, (column, results)) in self.columns.iter().zip(results).enumerate() {
            let (style, mean_style, maximum) = match column {
                Column::Mark => ("", "Mark", None),
                Column::Question { id, .. } => ("Score", "Rate", highest(*id)?),
                Column::Indicative { id, .. } => ("Score", "", highest(*id)?),
                Column::Group { .. } => match (self.ods.group_total, results.different) {
                    _ if results.rows.is_empty() => ("NotApplicable", "NotApplicable", None),
                    (Some(GroupTotal::Percentage), _) => ("GroupMaximum", "GroupRate", Some(1.0)),
                    (_, false) => ("Group", "GroupRate", results.maximum),
                    (_, true) => ("NotApplicable", "NotApplicable", None),
                },
                _ => continue,
            };
            let mut mean = Cell::new(mean_style, Content::Empty);
            let average = || format!("AVERAGE({})", column_ranges(index, &results.rows));
            if matches!(column, Column::Mark) {
                if !results.rows.is_empty() {
                    mean.content = Content::Number(results.mean());
                    mean.formula = Some(average());
                }
            } else {
                let content = match maximum {
                    None => Content::Empty,
                    Some(maximum) if style == "GroupMaximum" => Content::Percentage(maximum),
                    Some(maximum) => Content::Number(maximum),
                };
                self.sheet
                    .set(self.maximum_row, index, Cell::new(style, content));
                if matches!(column, Column::Indicative { .. }) {
                    continue;
                }
                let maximum = maximum.filter(|maximum| *maximum != 0.0);
                if let (Some(maximum), false) = (maximum, results.rows.is_empty()) {
                    mean.content = Content::Percentage(results.mean() / maximum);
                    let maximum = reference(self.maximum_row, index);
                    mean.formula = Some(format!("{}/{maximum}", average()));
                }
            }
            self.sheet.set(mean_row, index, mean);
        }
        Ok(())
    }
}

/// Approximate width of a text, in centimetres.
fn text_size(text: &str) -> f64 {
    0.22 * text.chars().count() as f64 + 0.3
}

fn number(value: &Value) -> Content {
    if value.is_defined() {
        Content::Number(value.number())
    } else {
        Content::Empty
    }
}

/// Number of sheets for each question and each box.
struct Statistics {
    /// All sheets, without an answer, with an invalid answer.
    questions: HashMap<i64, [i64; 3]>,
    boxes: HashMap<i64, Vec<BoxCount>>,
}

struct BoxCount {
    name: Option<String>,
    number: i64,
    ticked: i64,
    /// Style that tells whether the answer is correct.
    style: &'static str,
}

impl Statistics {
    fn read(project: &Project, scoring: &Connection) -> Result<Self> {
        let thresholds = Thresholds::read(scoring)?;
        let mut whys: HashMap<(i64, i64, i64), String> = HashMap::new();
        let mut questions: HashMap<i64, [i64; 3]> = HashMap::new();
        let mut statement =
            scoring.prepare("SELECT student,copy,question,why FROM scoring_score")?;
        let mut rows = statement.query([])?;
        while let Some(row) = rows.next()? {
            let why = row.get::<_, Value>(3)?.to_string();
            let counts = questions.entry(row.get(2)?).or_default();
            counts[0] += 1;
            counts[1] += i64::from(why == "V");
            counts[2] += i64::from(why == "E");
            whys.insert((row.get(0)?, row.get(1)?, row.get(2)?), why);
        }

        // The box of number 0, "none of the above", comes last.
        let capture = project.current(Module::Capture)?;
        let mut statement = capture.prepare(
            "SELECT id_a,id_b,student,copy,CASE WHEN manual>=0 THEN manual WHEN total<=0 THEN 0 \
             WHEN black>=?1*total AND black<=?2*total THEN 1 ELSE 0 END \
             FROM capture_zone WHERE type=?3 ORDER BY id_a,id_b=0,id_b",
        )?;
        let mut rows = statement.query(params![thresholds.low, thresholds.high, ZONE_BOX])?;
        let mut boxes: HashMap<i64, Vec<BoxCount>> = HashMap::new();
        while let Some(row) = rows.next()? {
            let (question, number) = (row.get(0)?, row.get(1)?);
            let Some(why) = whys.get(&(row.get(2)?, row.get(3)?, question)) else {
                continue;
            };
            let boxes = boxes.entry(question).or_default();
            if boxes.last().is_none_or(|last| last.number != number) {
                boxes.push(BoxCount {
                    name: None,
                    number,
                    ticked: 0,
                    style: "Label",
                });
            }
            let valid = !matches!(why.as_str(), "V" | "E");
            if valid && row.get::<_, Value>(4)?.is_true() {
                boxes.last_mut().into_iter().for_each(|b| b.ticked += 1);
            }
        }

        let layout = project.current(Module::Layout)?;
        let mut name =
            layout.prepare("SELECT char FROM layout_char WHERE question=? AND answer=?")?;
        let mut correct = scoring.prepare(
            "SELECT MIN(correct),MAX(correct) FROM scoring_answer WHERE question=? AND answer=?",
        )?;
        for (question, boxes) in &mut boxes {
            for count in boxes {
                let key = [*question, count.number];
                let known: Option<Value> = name.query_row(key, |row| row.get(0)).optional()?;
                count.name = known.map(|name| name.to_string());
                let range: (Option<i64>, Option<i64>) =
                    correct.query_row(key, |row| Ok((row.get(0)?, row.get(1)?)))?;
                count.style = match range {
                    (None, _) | (_, None) => "Label",
                    (_, Some(0)) => "Wrong",
                    (Some(1), _) => "Correct",
                    _ => "Variable",
                };
            }
        }
        Ok(Self { questions, boxes })
    }

    fn fill(
        &self,
        sheet: &mut Sheet,
        words: &Words,
        flow: Flow,
        questions: &[Question],
        indicative: bool,
    ) {
        let (mut top, mut left) = (0, 0);
        for question in questions {
            let height = self.question(sheet, words, (top, left), question, indicative);
            match flow {
                Flow::Vertical => top += height + 1,
                Flow::Horizontal => {
                    sheet.set_width(left + 4, 0.4);
                    left += 5;
                }
            }
        }
    }

    /// Returns the number of rows.
    fn question(
        &self,
        sheet: &mut Sheet,
        words: &Words,
        (top, left): (usize, usize),
        question: &Question,
        indicative: bool,
    ) -> usize {
        let style = if indicative {
            "IndicativeQuestion"
        } else {
            "Question"
        };
        let header = Cell {
            covers: 3,
            ..Cell::text(style, question.title.as_str())
        };
        sheet.set(top, left, header);
        let names = [
            words.r#box,
            words.number,
            words.among_all,
            words.among_answers,
        ];
        for (column, name) in names.into_iter().enumerate() {
            sheet.set(top + 1, left + column, Cell::text("StatisticsHeader", name));
        }

        let [all, empty, invalid] = self
            .questions
            .get(&question.id)
            .copied()
            .unwrap_or_default();
        let cell = |row: usize| reference(top + row, left + 1);
        let mut line = |row: usize, style, name: &str, count: i64| {
            sheet.set(top + row, left, Cell::text(style, name));
            let count = Content::Number(count as f64);
            sheet.set(top + row, left + 1, Cell::new("Sheet", count));
        };
        line(2, "Label", words.all, all);
        line(3, "NoAnswerLabel", words.no_answer_short, empty);
        line(4, "InvalidLabel", words.invalid_short, invalid);
        let boxes = self.boxes.get(&question.id).map_or(&[][..], Vec::as_slice);
        for (index, count) in boxes.iter().enumerate() {
            let name = match (&count.name, count.number) {
                (_, 0) => words.none.to_owned(),
                (Some(name), _) if !name.is_empty() => name.clone(),
                (_, number) => letter(usize::try_from(number - 1).unwrap_or(index)),
            };
            let style = if indicative { "Label" } else { count.style };
            line(5 + index, style, &name, count.ticked);
        }

        let mut rate = |row: usize, column: usize, count: i64, formula: String, among: i64| {
            let cell = if among > 0 {
                Cell {
                    formula: Some(formula),
                    ..Cell::new("Rate", Content::Percentage(count as f64 / among as f64))
                }
            } else {
                Cell::new("Rate", Content::Empty)
            };
            sheet.set(top + row, left + column, cell);
        };
        let counts = [empty, invalid].into_iter();
        let counts = counts.chain(boxes.iter().map(|count| count.ticked));
        for (row, count) in (3..).zip(counts) {
            rate(row, 2, count, format!("{}/{}", cell(row), cell(2)), all);
            if row >= 5 {
                let answers = format!("({}-{}-{})", cell(2), cell(3), cell(4));
                let formula = format!("{}/{answers}", cell(row));
                rate(row, 3, count, formula, all - empty - invalid);
            }
        }
        5 + boxes.len()
    }
}

/// Meaning of the colours.
fn legend(words: &Words, statistics: bool) -> Sheet {
    let mut sheet = Sheet::new(words.legend);
    sheet.printed = false;
    let title = Cell {
        covers: 1,
        ..Cell::text("Title", words.legend)
    };
    sheet.set(0, 0, title);
    sheet.set_height(0, 0.8);
    sheet.set_width(1, 6.0);
    let mut colours = vec![
        ("NotApplicable", words.not_applicable),
        ("NoAnswer", words.no_answer),
        ("Cancelled", words.cancelled),
        ("Invalid", words.invalid),
    ];
    if statistics {
        colours.push(("Correct", words.correct));
        colours.push(("Wrong", words.wrong));
    }
    colours.push(("Indicative", words.indicative));
    for (row, (style, name)) in (2..).zip(colours) {
        sheet.set(row, 0, Cell::new(style, Content::Empty));
        sheet.set(row, 1, Cell::text("", name));
    }
    sheet
}

/// Texts of the document.
struct Words {
    mark: &'static str,
    total: &'static str,
    best: &'static str,
    null: &'static str,
    maximum: &'static str,
    mean: &'static str,
    marks: &'static str,
    statistics: &'static str,
    indicative_statistics: &'static str,
    legend: &'static str,
    r#box: &'static str,
    number: &'static str,
    among_all: &'static str,
    among_answers: &'static str,
    all: &'static str,
    no_answer_short: &'static str,
    invalid_short: &'static str,
    none: &'static str,
    not_applicable: &'static str,
    no_answer: &'static str,
    cancelled: &'static str,
    invalid: &'static str,
    correct: &'static str,
    wrong: &'static str,
    indicative: &'static str,
}

impl Words {
    fn new(language: Language) -> Self {
        match language {
            Language::English => Self {
                mark: "Mark",
                total: "Score",
                best: "Max",
                null: "null",
                maximum: "max",
                mean: "mean",
                marks: "Marks",
                statistics: "Questions statistics",
                indicative_statistics: "Indicative questions statistics",
                legend: "Legend",
                r#box: "Box",
                number: "Nb",
                among_all: "/all",
                among_answers: "/expr",
                all: "ALL",
                no_answer_short: "NA",
                invalid_short: "INVALID",
                none: "NONE",
                not_applicable: "Non applicable",
                no_answer: "No answer",
                cancelled: "Cancelled",
                invalid: "Invalid answer",
                correct: "Correct answer",
                wrong: "Wrong answer",
                indicative: "Indicative",
            },
            Language::French => Self {
                mark: "Note",
                total: "Score",
                best: "Max",
                null: "nul",
                maximum: "max",
                mean: "moyenne",
                marks: "Notes",
                statistics: "Statistiques des questions",
                indicative_statistics: "Statistiques des questions indicatives",
                legend: "Légende",
                r#box: "Case",
                number: "Nb",
                among_all: "/tous",
                among_answers: "/expr",
                all: "TOTAL",
                no_answer_short: "NONREP",
                invalid_short: "INVALIDE",
                none: "AUCUNE",
                not_applicable: "Non applicable",
                no_answer: "Sans réponse",
                cancelled: "Annulées",
                invalid: "Réponse invalide",
                correct: "Bonne réponse",
                wrong: "Mauvaise réponse",
                indicative: "Indicative",
            },
        }
    }
}

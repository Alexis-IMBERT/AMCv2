//! Topics: results of the students for some groups of questions, described in
//! the file `topics.yml` of the project. Like `AMC::Topics`.

mod formula;
mod results;
mod yaml;

use std::collections::HashMap;

use amc_project::{Module, Project};
use amc_scoring::Value;
use regex::Regex;
use rusqlite::Connection;

use self::yaml::{Loader, Node, with_configurations};
use crate::{Color, Result, annotate::files, questions::Exam};

pub use results::{Outcome, Source};

const FILE: &str = "topics.yml";
const FORMAT: &str = "⬤ %{name}: %{message} (%{value})";

pub struct Topics {
    pub all: Vec<Topic>,
    preferences: Preferences,
    /// What is wrong in the files.
    pub problems: Vec<String>,
    pub version: Version,
    scoring: Connection,
    layout: Connection,
}

/// Tells whether the files of the topics changed.
#[derive(Clone)]
pub struct Version {
    /// When those that are there were modified: 0 without topics. This does not
    /// tell that a file was removed.
    pub time: i64,
    pub fingerprint: Vec<u8>,
}

pub struct Topic {
    pub id: String,
    name: String,
    /// Those of the exam.
    questions: Vec<i64>,
    subtopics: Pattern,
    pub levels: Vec<Level>,
    aggregate: Aggregate,
    key: Key,
    scale: Scale,
    /// Whether the value is written with the maximum: `3/4`.
    with_maximum: bool,
    format: String,
    /// Text that replaces the result on the sheets.
    text: String,
    color: Option<Color>,
    floor: Option<f64>,
    ceiling: Option<f64>,
    decimals: Decimals,
    ratio_decimals: Decimals,
    percentage_decimals: Decimals,
    question_color: Option<Color>,
}

pub struct Level {
    minimum: Option<f64>,
    maximum: Option<f64>,
    /// Its number by default.
    pub code: Value,
    has_code: bool,
    message: String,
    pub color: Option<Color>,
}

struct Preferences {
    interval: String,
    decimal_separator: String,
    percentage_suffix: String,
    skip_indicative: bool,
    answered_only: bool,
    show_values: bool,
    show_levels: bool,
}

/// How the scores of the questions make one.
#[derive(Debug, Clone, PartialEq)]
enum Aggregate {
    SumScores,
    SumRatios,
    MaxScore,
    MinScore,
    MaxRatio,
    MinRatio,
    /// Number of scores between two limits.
    Count(f64, f64),
    /// Number of questions with, or without, one of these reasons.
    CountReasons(Vec<String>, bool),
}

#[derive(Debug, Clone, Copy, PartialEq)]
enum Key {
    Score,
    Ratio,
}

/// What is made from the score or from the ratio.
#[derive(Debug, Clone, PartialEq)]
enum Scale {
    Percentage,
    Linear {
        factor: f64,
        offset: f64,
        /// Multiple to which the result is rounded, and its decimals.
        step: Option<(f64, usize)>,
    },
}

#[derive(Debug, Clone, Copy, PartialEq)]
struct Decimals {
    count: usize,
    /// Whether to keep the zeros at the end.
    fixed: bool,
}

/// Names with `*` and `?`, or regular expressions that start with `^`.
#[derive(Default)]
struct Pattern(Vec<Regex>);

impl Pattern {
    fn read(node: Option<&Node>) -> Result<Self, String> {
        let mut expressions = Vec::new();
        for item in node.map_or(&[][..], Node::items) {
            let name = item.text().ok_or("a name is expected")?;
            if name.is_empty() {
                continue;
            }
            let expression = if name.starts_with('^') {
                name.clone()
            } else {
                let mut expression = String::from("^");
                for c in name.chars() {
                    match c {
                        '*' => expression += ".*",
                        '?' => expression.push('.'),
                        c => expression += &regex::escape(c.encode_utf8(&mut [0; 4])),
                    }
                }
                expression + "$"
            };
            let expression = Regex::new(&expression);
            expressions.push(expression.map_err(|_| format!("{name:?} is not supported"))?);
        }
        Ok(Self(expressions))
    }

    fn is_empty(&self) -> bool {
        self.0.is_empty()
    }

    fn matches(&self, name: &str) -> bool {
        self.0.iter().any(|expression| expression.is_match(name))
    }
}

/// Reads the values of a topic, a level or the preferences.
struct Fields<'a> {
    node: &'a Node,
    /// What they are the values of, for the problems.
    owner: String,
    problems: &'a mut Vec<String>,
}

impl Fields<'_> {
    fn problem(&mut self, text: &str) {
        self.problems.push(format!("{}: {text}", self.owner));
    }

    fn read<T>(&mut self, key: &str, read: impl Fn(&Node) -> Option<T>) -> Option<T> {
        let node = self.node.get(key)?;
        let value = read(node);
        if value.is_none() {
            self.problem(&format!("invalid value for {key:?}"));
        }
        value
    }

    fn text(&mut self, key: &str) -> Option<String> {
        self.read(key, Node::text)
    }

    fn color(&mut self, key: &str) -> Option<Color> {
        if self.text(key)?.is_empty() {
            return None;
        }
        self.read(key, |node| Color::parse(&node.text()?))
    }

    fn check_names(&mut self, known: &[&str]) {
        let Node::Map(entries) = self.node else {
            self.problem("names are missing");
            return;
        };
        for (name, _) in entries {
            if !known.contains(&name.as_str()) {
                self.problem(&format!("{name:?} is unknown"));
            }
        }
    }
}

impl Topics {
    pub fn read(project: &Project) -> Result<Self> {
        let scoring = project.current(Module::Scoring)?;
        let layout = project.current(Module::Layout)?;
        let (node, mut problems, version) = load(project);
        let questions = match node {
            Node::Null => Vec::new(),
            _ => Exam::read(project, &scoring, false)?.questions,
        };
        let titles: Vec<_> = questions.into_iter().map(|q| (q.id, q.title)).collect();
        let (all, preferences) = interpret(&node, &titles, &mut problems);
        Ok(Self {
            all,
            preferences,
            problems,
            version,
            scoring,
            layout,
        })
    }

    /// Positions of the topics that have questions in the exam. The others are
    /// not exported.
    pub fn in_exam(&self) -> Vec<usize> {
        let mut found: Vec<usize> = Vec::new();
        for (index, topic) in self.all.iter().enumerate() {
            let has_subtopic = found
                .iter()
                .any(|other| topic.subtopics.matches(&self.all[*other].id));
            if !topic.questions.is_empty() || has_subtopic {
                found.push(index);
            }
        }
        found
    }

    /// Color for the scores of each question.
    pub fn question_colors(&self) -> HashMap<i64, Color> {
        let mut colors = HashMap::new();
        for topic in &self.all {
            if let Some(color) = topic.question_color {
                colors.extend(topic.questions.iter().map(|question| (*question, color)));
            }
        }
        colors
    }

    /// Whether the spreadsheets show the values, and the levels.
    pub fn visible_columns(&self) -> (bool, bool) {
        let preferences = &self.preferences;
        (preferences.show_values, preferences.show_levels)
    }
}

/// Version of the topics that a project has now.
pub fn version(project: &Project) -> Version {
    load(project).2
}

/// Reads the files, with their problems.
fn load(project: &Project) -> (Node, Vec<String>, Version) {
    let mut loader = Loader::default();
    let file = project.directory().join(FILE);
    let node = if file.is_file() {
        loader.load(&file)
    } else {
        Node::Null
    };
    let times = loader.files.iter().map(|file| files::seconds(file));
    let version = Version {
        time: times.max().unwrap_or(0),
        fingerprint: loader.fingerprint(),
    };
    (node, loader.problems, version)
}

fn interpret(
    node: &Node,
    questions: &[(i64, String)],
    problems: &mut Vec<String>,
) -> (Vec<Topic>, Preferences) {
    if let Node::Map(entries) = node {
        for (name, _) in entries {
            if !["conf", "include", "preferences", "topics"].contains(&name.as_str()) {
                problems.push(format!("{name:?} is unknown"));
            }
        }
    }
    let preferences = Preferences::read(node.get("preferences"), problems);
    let mut topics = Vec::new();
    let mut left_out = Vec::new();
    let mut total = 0;
    let list = match node.get("topics") {
        Some(Node::List(list)) => list.as_slice(),
        Some(_) => {
            problems.push("the topics must be a list".into());
            &[]
        }
        None => {
            if *node != Node::Null {
                problems.push("there are no topics".into());
            }
            &[]
        }
    };
    for (index, topic) in list.iter().enumerate() {
        let mut found = Vec::new();
        let completed = with_configurations(topic, node, &mut total, &mut found);
        let (topic, failure) = match completed {
            Ok(completed) => (completed, None),
            Err(reason) => (topic.clone(), Some(reason)),
        };
        let id = topic.get("id").and_then(Node::text);
        let id = id.filter(|id| !id.is_empty());
        let id = id.unwrap_or_else(|| format!("_topic{}", index + 1));
        let owner = format!("topic {id}");
        problems.extend(found.iter().map(|problem| format!("{owner}: {problem}")));
        let topic = match failure {
            None => Topic::read(&topic, id.clone(), questions, problems),
            Some(reason) => Err(reason),
        };
        match topic {
            Ok(topic) => topics.push(topic),
            Err(reason) => {
                problems.push(format!("{owner} is left out: {reason}"));
                left_out.push(id);
            }
        }
    }
    check_subtopics(&topics, &left_out, problems);
    (topics, preferences)
}

/// Only the topics that come first can be the subtopics of another one.
fn check_subtopics(topics: &[Topic], left_out: &[String], problems: &mut Vec<String>) {
    for (index, topic) in topics.iter().enumerate() {
        let is_subtopic = |other: &&Topic| topic.subtopics.matches(&other.id);
        let late: Vec<_> = topics[index + 1..].iter().filter(is_subtopic).collect();
        let owner = format!("topic {}", topic.id);
        if !late.is_empty() {
            let names: Vec<_> = late.iter().map(|other| other.id.as_str()).collect();
            let names = names.join(", ");
            problems.push(format!(
                "{owner}: these subtopics are ignored, because they come after it: {names}"
            ));
        } else if !topic.subtopics.is_empty() && !topics[..index].iter().any(|t| is_subtopic(&t)) {
            let is_left_out = left_out.iter().any(|id| topic.subtopics.matches(id));
            let reason = if is_left_out { "left out" } else { "not found" };
            problems.push(format!("{owner}: its subtopics are {reason}"));
        }
    }
}

impl Preferences {
    fn read(node: Option<&Node>, problems: &mut Vec<String>) -> Self {
        let empty = Node::Map(Vec::new());
        let mut fields = Fields {
            node: node.unwrap_or(&empty),
            owner: "preferences".into(),
            problems,
        };
        fields.check_names(&[
            "answered_only",
            "decimal_separator",
            "intervalsep",
            "odscolumns",
            "pc_suffix",
            "skip_indicatives",
        ]);
        let columns = fields.read("odscolumns", |node| {
            let names: Option<Vec<_>> = node.items().iter().map(Node::text).collect();
            Some(names?.join(","))
        });
        let columns = columns.unwrap_or_else(|| "value".into());
        let shown = |name| columns.split(',').any(|column| column.trim() == name);
        Self {
            show_values: shown("value"),
            show_levels: shown("level"),
            interval: fields.text("intervalsep").unwrap_or_else(|| "-".into()),
            decimal_separator: fields
                .text("decimal_separator")
                .unwrap_or_else(|| ".".into()),
            percentage_suffix: fields.text("pc_suffix").unwrap_or_else(|| " %".into()),
            skip_indicative: fields
                .read("skip_indicatives", Node::boolean)
                .unwrap_or(true),
            answered_only: fields.read("answered_only", Node::boolean).unwrap_or(false),
        }
    }
}

impl Topic {
    /// Fails if the results would be wrong.
    fn read(
        node: &Node,
        id: String,
        questions: &[(i64, String)],
        problems: &mut Vec<String>,
    ) -> Result<Self, String> {
        let mut fields = Fields {
            node,
            owner: format!("topic {id}"),
            problems,
        };
        fields.check_names(&[
            "aggregate",
            "annotate_color",
            "ceil",
            "color",
            "conf",
            "decimals",
            "decimalspc",
            "decimalsratio",
            "exclude_questions",
            "floor",
            "format",
            "id",
            "levels",
            "name",
            "questions",
            "subtopics",
            "text",
            "value",
        ]);
        let pattern = |key: &str| {
            let pattern = Pattern::read(node.get(key));
            pattern.map_err(|reason| format!("{key}: {reason}"))
        };
        let (wanted, excluded) = (pattern("questions")?, pattern("exclude_questions")?);
        let selected = questions
            .iter()
            .filter(|(_, title)| wanted.matches(title) && !excluded.matches(title));

        let text = |key: &str, default: &str| {
            let text = node.get(key).map(Node::text);
            let text = text.unwrap_or_default().unwrap_or_default();
            if text.is_empty() {
                default.to_owned()
            } else {
                text
            }
        };
        let limit = |key: &str| match node.get(key).map(Node::number) {
            Some(None) => Err(format!("{key} must be a number")),
            limit => Ok(limit.flatten()),
        };
        let decimals = |key: &str, default: usize| {
            let Some(value) = node.get(key) else {
                return Ok(Decimals {
                    count: default,
                    fixed: false,
                });
            };
            Decimals::read(&value.text().unwrap_or_default())
                .ok_or_else(|| format!("{key} must be a number from 0 to 10"))
        };
        let value = text("value", "ratio:pc");
        let (key, scale) = scale(&value).ok_or_else(|| format!("unknown value {value:?}"))?;
        let aggregate_name = text("aggregate", "sumscores");
        let aggregate = aggregate(&aggregate_name)
            .ok_or_else(|| format!("unknown aggregate {aggregate_name:?}"))?;

        let mut levels = Vec::new();
        for (index, level) in node
            .get("levels")
            .map_or(&[][..], Node::items)
            .iter()
            .enumerate()
        {
            let owner = format!("topic {id}, level {}", index + 1);
            levels.push(Level::read(level, index + 1, owner, fields.problems)?);
        }
        Ok(Self {
            name: fields.text("name").unwrap_or_else(|| id.clone()),
            questions: selected.map(|(question, _)| *question).collect(),
            subtopics: pattern("subtopics")?,
            levels,
            aggregate,
            key,
            scale,
            with_maximum: value == "score",
            format: fields.text("format").unwrap_or_else(|| FORMAT.into()),
            text: fields.text("text").unwrap_or_default(),
            color: fields.color("color"),
            floor: limit("floor")?,
            ceiling: limit("ceil")?,
            decimals: decimals("decimals", 0)?,
            ratio_decimals: decimals("decimalsratio", 2)?,
            percentage_decimals: decimals("decimalspc", 0)?,
            question_color: fields.color("annotate_color"),
            id,
        })
    }

    /// Whether the value is a percentage.
    pub fn is_percentage(&self) -> bool {
        self.scale == Scale::Percentage
    }

    /// Decimals of the value.
    pub fn value_decimals(&self) -> usize {
        match (&self.scale, self.key) {
            (Scale::Percentage, _) => self.percentage_decimals.count,
            (
                Scale::Linear {
                    step: Some((_, decimals)),
                    ..
                },
                _,
            ) => *decimals,
            (_, Key::Ratio) => self.ratio_decimals.count,
            (_, Key::Score) => self.decimals.count,
        }
    }

    /// The first level that contains a value.
    fn level(&self, value: f64) -> Option<usize> {
        self.levels.iter().position(|level| {
            level.minimum.is_none_or(|minimum| value >= minimum)
                && level.maximum.is_none_or(|maximum| value < maximum)
        })
    }
}

impl Level {
    fn read(
        node: &Node,
        number: usize,
        owner: String,
        problems: &mut Vec<String>,
    ) -> Result<Self, String> {
        let limit = |key: &str| match node.get(key).map(Node::number) {
            Some(None) => Err(format!("{key} must be a number in level {number}")),
            limit => Ok(limit.flatten()),
        };
        let mut fields = Fields {
            node,
            owner,
            problems,
        };
        fields.check_names(&["code", "color", "max", "message", "min"]);
        let code = fields.read("code", Node::value);
        Ok(Self {
            minimum: limit("min")?,
            maximum: limit("max")?,
            has_code: code.is_some(),
            code: code.unwrap_or(Value::Integer(number as i128)),
            message: fields.text("message").unwrap_or_default(),
            color: fields.color("color"),
        })
    }
}

impl Decimals {
    /// Reads `2`, or `2!` to keep the zeros.
    fn read(text: &str) -> Option<Self> {
        let number = text.strip_suffix('!');
        let count = number.unwrap_or(text).trim().parse().ok()?;
        (count <= 10).then_some(Self {
            count,
            fixed: number.is_some(),
        })
    }

    fn write(self, number: f64) -> String {
        let text = format!("{number:.*}", self.count);
        let text = if self.fixed || self.count == 0 {
            &text
        } else {
            text.trim_end_matches('0').trim_end_matches('.')
        };
        // Zero has no sign.
        match text.strip_prefix('-') {
            Some(rest) if rest.bytes().all(|b| matches!(b, b'0' | b'.')) => rest.to_owned(),
            _ => text.to_owned(),
        }
    }
}

/// Reads `sumscores`, `count(1,2)`, `countwhy(!V,E)`...
fn aggregate(text: &str) -> Option<Aggregate> {
    let arguments = |name: &str| {
        let rest = text.strip_prefix(name)?.strip_prefix('(')?;
        rest.strip_suffix(')')
    };
    if let Some(limits) = arguments("count") {
        let (low, high) = limits.split_once(',').unwrap_or((limits, limits));
        let number = |text: &str| Value::is_numeric_text(text).then(|| text.trim().parse().ok());
        return Some(Aggregate::Count(number(low)??, number(high)??));
    }
    if let Some(reasons) = arguments("countwhy") {
        let without = reasons.strip_prefix('!');
        // `0` is a question without any special reason.
        let reasons = without.unwrap_or(reasons).split(',').map(|reason| {
            let reason = reason.trim().trim_start_matches('0');
            let known = reason.is_empty() || matches!(reason, "V" | "E" | "F" | "P" | "X");
            known.then(|| reason.to_owned())
        });
        return Some(Aggregate::CountReasons(
            reasons.collect::<Option<_>>()?,
            without.is_none(),
        ));
    }
    Some(match text {
        "sumscores" => Aggregate::SumScores,
        "sumratios" => Aggregate::SumRatios,
        "maxscore" => Aggregate::MaxScore,
        "minscore" => Aggregate::MinScore,
        "maxratio" => Aggregate::MaxRatio,
        "minratio" => Aggregate::MinRatio,
        _ => return None,
    })
}

/// Reads `score`, `ratio:pc`, `ratio:20`, `ratio:20:0.5`, `ratio:1-5` or
/// `ratio:1-5:0.5`.
fn scale(text: &str) -> Option<(Key, Scale)> {
    let (key, rest) = match text.split_once(':') {
        Some((key, rest)) => (key, Some(rest)),
        None => (text, None),
    };
    let key = match key {
        "score" => Key::Score,
        "ratio" => Key::Ratio,
        _ => return None,
    };
    let number = |text: &str| -> Option<f64> {
        let digits = text.bytes().all(|b| b.is_ascii_digit() || b == b'.');
        (digits && text.starts_with(|c: char| c.is_ascii_digit())).then(|| text.parse().ok())?
    };
    let scale = match rest {
        None | Some("") => Scale::Linear {
            factor: 1.0,
            offset: 0.0,
            step: None,
        },
        Some("pc") => Scale::Percentage,
        Some(rest) => {
            let (range, step) = match rest.split_once(':') {
                Some((range, step)) => (range, Some(step)),
                None => (rest, None),
            };
            let step = match step {
                Some(step) => {
                    let decimals = step.split_once('.').map_or(0, |(_, d)| d.len());
                    let step = number(step).filter(|step| *step > 0.0)?;
                    Some((step, decimals))
                }
                None => None,
            };
            let (factor, offset) = match range.split_once('-') {
                Some((low, high)) => {
                    let (low, high) = (number(low)?, number(high)?);
                    (high - low, low)
                }
                None => (number(range)?, 0.0),
            };
            Scale::Linear {
                factor,
                offset,
                step,
            }
        }
    };
    Some((key, scale))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn matches_names_like_amc() {
        let matches = |pattern: &str, name: &str| {
            let node = Node::Quoted(pattern.into());
            Pattern::read(Some(&node)).unwrap().matches(name)
        };
        assert!(matches("a:*", "a:b") && !matches("a:*", "ba:b"));
        assert!(matches("a?", "ab") && !matches("a?", "a"));
        assert!(matches("a.b", "a.b") && !matches("a.b", "acb"));
        assert!(matches("^a|b$", "ab") && matches("^a", "abc"));
        assert!(!matches("", "") && !Pattern::default().matches("a"));
        assert!(Pattern::read(Some(&Node::Quoted("^(?=a)".into()))).is_err());
    }

    #[test]
    fn reads_values_and_aggregates() {
        let linear = |factor, offset, step| {
            Some(Scale::Linear {
                factor,
                offset,
                step,
            })
        };
        for (text, expected) in [
            ("ratio", linear(1.0, 0.0, None)),
            ("ratio:pc", Some(Scale::Percentage)),
            ("score:2.5", linear(2.5, 0.0, None)),
            ("ratio:20:0.25", linear(20.0, 0.0, Some((0.25, 2)))),
            ("ratio:1-5:1", linear(4.0, 1.0, Some((1.0, 0)))),
            ("ratio:x", None),
            ("ratio:20:0", None),
            ("mark", None),
        ] {
            assert_eq!(scale(text).map(|(_, scale)| scale), expected, "{text}");
        }
        assert_eq!(aggregate("count(2)"), Some(Aggregate::Count(2.0, 2.0)));
        assert_eq!(aggregate("count(-1,.5)"), Some(Aggregate::Count(-1.0, 0.5)));
        let reasons = vec![String::new(), "V".into()];
        let expected = Some(Aggregate::CountReasons(reasons, false));
        assert_eq!(aggregate("countwhy(!0,V)"), expected);
        for text in ["count()", "count(a)", "countwhy(Z)", "maxscores"] {
            assert_eq!(aggregate(text), None, "{text}");
        }
    }

    #[test]
    fn writes_decimals_like_amc() {
        let write = |decimals: &str, number| Decimals::read(decimals).unwrap().write(number);
        assert_eq!(write("2", 1.5), "1.5");
        assert_eq!(write("2", 10.0), "10");
        assert_eq!(write("2!", 1.5), "1.50");
        assert_eq!(write("0", 12.5), "12");
        assert_eq!(write("0", 100.0), "100");
        assert_eq!(write("1", -0.01), "0");
        assert!(Decimals::read("-1").is_none() && Decimals::read("99").is_none());
    }

    #[test]
    fn reports_what_is_wrong() {
        let mut problems = Vec::new();
        let list = |items| Node::Map(vec![("topics".into(), Node::List(items))]);
        let topic = |entries: &[(&str, &str)]| {
            let entry = |(key, value): &(&str, &str)| ((*key).into(), Node::Plain((*value).into()));
            Node::Map(entries.iter().map(entry).collect())
        };
        let node = list(vec![
            topic(&[("id", "a"), ("aggregate", "mean")]),
            topic(&[("id", "b"), ("color", "reddish"), ("other", "1")]),
            topic(&[("conf", "missing")]),
            topic(&[("id", "c"), ("subtopics", "?")]),
            topic(&[("id", "d"), ("subtopics", "e*")]),
            topic(&[("id", "e1")]),
            topic(&[("id", "f"), ("subtopics", "x")]),
            topic(&[("id", "g"), ("subtopics", "a")]),
        ]);
        let (topics, _) = interpret(&node, &[], &mut problems);
        let ids: Vec<_> = topics.iter().map(|topic| topic.id.as_str()).collect();
        assert_eq!(ids, ["b", "_topic3", "c", "d", "e1", "f", "g"]);
        let expected = [
            "topic a is left out: unknown aggregate \"mean\"",
            "topic b: \"other\" is unknown",
            "topic b: invalid value for \"color\"",
            "topic _topic3: configuration \"missing\" is unknown",
            "topic c: these subtopics are ignored, because they come after it: d, f, g",
            "topic d: these subtopics are ignored, because they come after it: e1",
            "topic f: its subtopics are not found",
            "topic g: its subtopics are left out",
        ];
        assert_eq!(problems, expected);
    }
}

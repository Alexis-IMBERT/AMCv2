//! Results of a sheet for the topics.

use std::collections::{BTreeSet, HashSet};

use amc_scoring::Value;
use rusqlite::{OptionalExtension, params};

use super::{Aggregate, Decimals, Key, Scale, Topic, Topics};
use crate::{Color, Result, questions::indicative as indicative_questions};

/// Result of a topic.
#[derive(Debug, Clone, PartialEq)]
pub struct Outcome {
    /// Before the value is made from them.
    pub score: f64,
    pub maximum: f64,
    /// Rounded value.
    pub text: String,
    /// The same as a number. A percentage is between 0 and 100.
    pub value: f64,
    /// Value of a perfect sheet.
    best: f64,
    /// Position of the level.
    pub level: Option<usize>,
    /// Numbers of the questions, all written or with intervals.
    numbers: (String, String),
    unanswered: bool,
    /// What the score is made of.
    pub(super) parts: Vec<Part>,
}

/// Score of a question or value of another topic.
#[derive(Debug, Clone, PartialEq)]
pub struct Part {
    pub source: Source,
    pub score: f64,
    pub maximum: f64,
    reason: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Source {
    Question(i64),
    /// Position of the topic.
    Topic(usize),
}

impl Topics {
    /// Results of a sheet for all the topics. There is none if no question
    /// counts.
    pub fn outcomes(&self, sheet: (i64, i64)) -> Result<Vec<Option<Outcome>>> {
        let mut outcomes: Vec<Option<Outcome>> = Vec::new();
        if self.all.is_empty() {
            return Ok(outcomes);
        }
        let indicative = if self.preferences.skip_indicative {
            indicative_questions(&self.scoring, sheet.0)?
        } else {
            HashSet::new()
        };
        for topic in &self.all {
            let mut parts = Vec::new();
            let mut numbers = Vec::new();
            for question in &topic.questions {
                if indicative.contains(question) {
                    continue;
                }
                if let Some(part) = self.part(sheet, *question)? {
                    parts.push(part);
                    numbers.extend(self.number(sheet.0, *question)?);
                }
            }
            for (index, outcome) in outcomes.iter().enumerate() {
                if let Some(outcome) = outcome
                    && topic.subtopics.matches(&self.all[index].id)
                {
                    parts.push(Part {
                        source: Source::Topic(index),
                        score: outcome.value,
                        maximum: outcome.best,
                        reason: String::new(),
                    });
                }
            }
            let mut outcome = topic.outcome(parts);
            if let Some(outcome) = &mut outcome {
                outcome.numbers = intervals(&numbers, &self.preferences.interval);
            }
            outcomes.push(outcome);
        }
        Ok(outcomes)
    }

    /// Score of a question, if it counts.
    fn part(&self, (student, copy): (i64, i64), question: i64) -> Result<Option<Part>> {
        let mut statement = self.scoring.prepare_cached(
            "SELECT score,max,why FROM scoring_score WHERE student=? AND copy=? AND question=?",
        )?;
        let score = statement
            .query_row([student, copy, question], |row| {
                Ok((row.get(0)?, row.get(1)?, row.get(2)?))
            })
            .optional()?;
        let score = score.map(|(score, maximum, reason): (Value, Value, Value)| Part {
            source: Source::Question(question),
            score: if score.is_defined() {
                score.number()
            } else {
                f64::NAN
            },
            maximum: maximum.number(),
            reason: reason.to_string(),
        });
        Ok(score.filter(|part| !part.score.is_nan() && part.reason != "C"))
    }

    /// Number of a question on the paper.
    fn number(&self, student: i64, question: i64) -> Result<Option<String>> {
        let mut statement = self.layout.prepare_cached(
            "SELECT number FROM layout_questionnum WHERE student=? AND question=?",
        )?;
        let number = statement.query_row(params![student, question], |row| row.get::<_, Value>(0));
        let number = number.optional()?.filter(Value::is_defined);
        Ok(number.map(|number| number.to_string()))
    }

    /// Lines to write on a sheet, with their color.
    pub fn lines(&self, sheet: (i64, i64)) -> Result<Vec<(String, Option<Color>)>> {
        let mut lines = Vec::new();
        for (topic, outcome) in self.all.iter().zip(self.outcomes(sheet)?) {
            let (text, color) = match outcome {
                _ if !topic.text.is_empty() => (topic.text.clone(), topic.color),
                Some(outcome) if !(outcome.unanswered && self.preferences.answered_only) => {
                    let level = outcome.level.map(|level| &topic.levels[level]);
                    let color = level.and_then(|level| level.color);
                    (self.message(topic, &outcome), color)
                }
                _ => continue,
            };
            let text = text.lines().filter(|line| !line.trim().is_empty());
            lines.extend(text.map(|line| (line.to_owned(), color)));
        }
        Ok(lines)
    }

    fn message(&self, topic: &Topic, outcome: &Outcome) -> String {
        let decimal = |text: &str| text.replacen('.', &self.preferences.decimal_separator, 1);
        let raw = |number: f64, decimals: Decimals| decimal(&decimals.write(topic.limited(number)));
        let level = outcome.level.map(|level| &topic.levels[level]);
        let mut value = decimal(&outcome.text);
        if topic.is_percentage() {
            value += &self.preferences.percentage_suffix;
        }
        // The message of a level can contain the other names.
        let mut message = topic
            .format
            .replace("%{message}", level.map_or("", |level| &level.message));
        if topic.with_maximum {
            message = message.replace("%{value}", "%{score}/%{max}");
        }
        for (name, value) in [
            ("score", raw(outcome.score, topic.decimals)),
            ("max", raw(outcome.maximum, topic.decimals)),
            (
                "ratio",
                raw(outcome.score / outcome.maximum, topic.ratio_decimals),
            ),
            ("value", value),
            ("id", topic.id.clone()),
            ("name", topic.name.clone()),
            ("nums:s", outcome.numbers.0.clone()),
            ("nums:c", outcome.numbers.1.clone()),
        ] {
            message = message.replace(&format!("%{{{name}}}"), &value);
        }
        if let (Some(level), Some(index)) = (level, outcome.level) {
            if level.has_code {
                message = message.replace("%{code}", &level.code.to_string());
            }
            message = message.replace("%{i}", &(index + 1).to_string());
        }
        message
    }
}

impl Topic {
    fn outcome(&self, mut parts: Vec<Part>) -> Option<Outcome> {
        let unanswered = parts
            .iter()
            .all(|part| part.reason == "V" && matches!(part.source, Source::Question(_)));
        let ratios = matches!(
            self.aggregate,
            Aggregate::SumRatios | Aggregate::MaxRatio | Aggregate::MinRatio
        );
        if ratios {
            parts.retain(|part| part.maximum > 0.0);
        }
        if parts.is_empty() {
            return None;
        }
        let (score, maximum) = aggregated(&self.aggregate, &parts);
        if maximum <= 0.0 {
            return None;
        }
        let ratio = score / maximum;
        let raw = match self.key {
            Key::Score => score,
            Key::Ratio => ratio,
        };
        let text = self.rounded(self.limited(self.scaled(raw)));
        let value = text.parse().unwrap_or(0.0);
        let best = match self.key {
            Key::Score => maximum,
            Key::Ratio => 1.0,
        };
        Some(Outcome {
            score,
            maximum,
            level: self.level(value),
            value,
            text,
            best: self.limited(self.scaled(best)),
            numbers: Default::default(),
            unanswered,
            parts,
        })
    }

    fn scaled(&self, number: f64) -> f64 {
        match self.scale {
            Scale::Percentage => number * 100.0,
            Scale::Linear { factor, offset, .. } => number * factor + offset,
        }
    }

    fn limited(&self, number: f64) -> f64 {
        let number = self.ceiling.map_or(number, |ceiling| number.min(ceiling));
        self.floor.map_or(number, |floor| number.max(floor))
    }

    fn rounded(&self, number: f64) -> String {
        match (&self.scale, self.key) {
            (Scale::Percentage, _) => self.percentage_decimals.write(number),
            (
                Scale::Linear {
                    step: Some((step, decimals)),
                    ..
                },
                _,
            ) => {
                let decimals = Decimals {
                    count: *decimals,
                    fixed: false,
                };
                decimals.write((number / step).round_ties_even() * step)
            }
            (_, Key::Ratio) => self.ratio_decimals.write(number),
            (_, Key::Score) => self.decimals.write(number),
        }
    }
}

/// Score and maximum.
fn aggregated(aggregate: &Aggregate, parts: &[Part]) -> (f64, f64) {
    let scores = parts.iter().map(|part| part.score);
    let maxima = parts.iter().map(|part| part.maximum);
    let ratios = parts.iter().map(|part| part.score / part.maximum);
    let count = parts.len() as f64;
    let (lowest, highest) = (f64::INFINITY, f64::NEG_INFINITY);
    match aggregate {
        Aggregate::SumScores => (scores.sum(), maxima.sum()),
        Aggregate::SumRatios => (ratios.sum(), count),
        Aggregate::MaxScore => (
            scores.fold(highest, f64::max),
            maxima.fold(highest, f64::max),
        ),
        Aggregate::MinScore => (scores.fold(lowest, f64::min), maxima.fold(lowest, f64::min)),
        Aggregate::MaxRatio => (ratios.fold(highest, f64::max), 1.0),
        Aggregate::MinRatio => (ratios.fold(lowest, f64::min), 1.0),
        Aggregate::Count(low, high) => {
            let counted = scores.filter(|score| score >= low && score <= high);
            (counted.count() as f64, count)
        }
        Aggregate::CountReasons(reasons, with) => {
            let counted = parts
                .iter()
                .filter(|part| reasons.contains(&part.reason) == *with);
            (counted.count() as f64, count)
        }
    }
}

/// Order of the numbers: `2`, `10`, then `1.2`, `1.10`, then the others.
#[derive(PartialEq, Eq, PartialOrd, Ord)]
enum Order {
    Number(u64),
    Pair(u64, u64),
    Text(String),
}

impl Order {
    fn new(text: &str) -> Self {
        let digit = |c: char| c.is_ascii_digit();
        if let Ok(number) = text.parse() {
            return Self::Number(number);
        }
        let first = text.trim_end_matches(digit).trim_end_matches(|c| !digit(c));
        let last = &text[text.trim_end_matches(digit).len()..];
        match (first.parse(), last.parse()) {
            (Ok(first), Ok(last)) => Self::Pair(first, last),
            _ => Self::Text(text.to_owned()),
        }
    }
}

/// Writes `1, 2, 3, 5` and `1-3, 5`.
fn intervals(numbers: &[String], separator: &str) -> (String, String) {
    let unique: BTreeSet<_> = numbers.iter().map(|n| (Order::new(n), n)).collect();
    let numbers: Vec<&str> = unique.iter().map(|(_, number)| number.as_str()).collect();
    let last = |text: &str| -> Option<u64> {
        let text = text.trim_end();
        let digits = text.trim_end_matches(|c: char| c.is_ascii_digit()).len();
        text[digits..].parse().ok()
    };
    let follows = |a: &&str, b: &&str| {
        let (a, b) = (last(a), last(b));
        a.is_some() && a.and_then(|a| a.checked_add(1)) == b
    };
    let groups = numbers.chunk_by(follows).map(|group| match group {
        [first, .., last] if group.len() > 2 || first.parse::<u64>().is_err() => {
            format!("{first}{separator}{last}")
        }
        group => group.join(", "),
    });
    let groups: Vec<_> = groups.collect();
    (numbers.join(", "), groups.join(", "))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn writes_intervals() {
        let write = |numbers: &[&str]| {
            let numbers: Vec<_> = numbers.iter().map(|n| (*n).to_owned()).collect();
            intervals(&numbers, "-")
        };
        let (all, short) = write(&["10", "2", "1", "3", "5", "6", "10"]);
        assert_eq!(
            (all.as_str(), short.as_str()),
            ("1, 2, 3, 5, 6, 10", "1-3, 5, 6, 10")
        );
        assert_eq!(write(&["1.10", "1.9", "2.1"]).1, "1.9-1.10, 2.1");
        assert_eq!(write(&["b", "a"]).1, "a, b");
        assert_eq!(write(&[]).1, "");
    }
}

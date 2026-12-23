//! Marks as a table of texts, like `AMC::Export::CSV`.

use std::{collections::HashMap, path::Path};

use amc_project::{Module, Project};
use amc_scoring::Value;
use encoding_rs::{Encoding, UTF_8};
use rusqlite::{Connection, params};

use crate::{
    Csv, Error, Language, Result, Settings, Ticked,
    marks::{Marks, Thresholds},
    merged::Merged,
    output::{Report, default_file, write},
    questions::{Exam, ZONE_BOX, code_values, letter},
    topics::Topics,
};

/// Writes the marks of a project to `file`, by default in its `exports`
/// folder.
pub fn export_csv(project: &Project, settings: &Settings, file: Option<&Path>) -> Result<Report> {
    let merged = Merged::read(project)?;
    let project = merged.as_deref().unwrap_or(project);
    let csv = &settings.csv;
    let encoding = encoding(&csv.encoding)?;
    let marks = Marks::read(project, settings, csv.ticked.is_some())?;
    let scoring = project.current(Module::Scoring)?;
    let capture = project.current(Module::Capture)?;
    let Exam {
        codes,
        mut questions,
    } = Exam::read(project, &scoring, csv.ticked.is_some())?;
    let thresholds = Thresholds::read(&scoring)?;
    let topics = Topics::read(project)?;
    let exported = topics.in_exam();
    if let Some(merged) = &merged {
        merged.label(&mut questions, settings.language);
    }

    let mut table = Table::new(csv, &settings.decimal_separator);
    let mut columns = csv.columns.clone();
    if marks.several_sheets {
        columns.push("copy.version".into());
    }
    for column in &columns {
        table.text(&title(column, &marks.key, settings.language));
    }
    table.text(match settings.language {
        Language::English => "Mark",
        Language::French => "Note",
    });
    for question in &questions {
        table.text(&question.title);
        if csv.ticked.is_some() {
            table.text(&format!("TICKED:{}", question.title));
        }
    }
    for code in &codes {
        table.text(code);
    }
    for index in &exported {
        let topic = &topics.all[*index];
        for column in ["score", "max", "value"] {
            table.text(&format!("{}:{column}", topic.id));
        }
        if !topic.levels.is_empty() {
            table.text(&format!("{}:level", topic.id));
        }
    }
    table.end_row();

    for row in &marks.rows {
        for column in &columns {
            table.text(&row.column(column));
        }
        table.number(&row.mark);
        let (scores, values, boxes) = match row.sheet {
            Some(sheet) => (
                scores(&scoring, sheet)?,
                code_values(&scoring, sheet)?,
                match csv.ticked {
                    Some(_) => boxes(&capture, sheet, &thresholds)?,
                    None => HashMap::new(),
                },
            ),
            None => Default::default(),
        };
        for question in &questions {
            table.number(scores.get(&question.id).unwrap_or(&Value::Undef));
            if let Some(format) = csv.ticked {
                let boxes = boxes.get(&question.id).map_or(&[][..], Vec::as_slice);
                table.text(&ticked(boxes, format));
            }
        }
        for code in &codes {
            table.text(values.get(code).map_or("", String::as_str));
        }
        let outcomes = match row.sheet {
            Some(sheet) => topics.outcomes(sheet)?,
            None => Vec::new(),
        };
        for index in &exported {
            let topic = &topics.all[*index];
            let outcome = outcomes.get(*index).and_then(Option::as_ref);
            let score = outcome.map_or(Value::Undef, |o| Value::Number(o.score));
            let maximum = outcome.map_or(Value::Undef, |o| Value::Number(o.maximum));
            let value = outcome.map_or(Value::Undef, |o| Value::Text(o.text.clone()));
            for number in [score, maximum, value] {
                table.number(&number);
            }
            if !topic.levels.is_empty() {
                let level = outcome.map(|outcome| match outcome.level {
                    Some(level) => topic.levels[level].code.to_string(),
                    None => "?".into(),
                });
                table.text(&level.unwrap_or_default());
            }
        }
        table.end_row();
    }

    let file = match file {
        Some(file) => file.to_owned(),
        None => default_file(project, marks.fake, "csv"),
    };
    let (bytes, replaced) = encode(&table.content, encoding);
    write(&file, &bytes)?;
    Ok(Report {
        replaced,
        topic_problems: topics.problems,
        ..Report::new(&marks, file)
    })
}

/// Text of the file.
struct Table<'a> {
    settings: &'a Csv,
    decimal: &'a str,
    content: String,
    /// Whether the current row is still empty.
    start: bool,
}

impl<'a> Table<'a> {
    fn new(settings: &'a Csv, decimal: &'a str) -> Self {
        Self {
            settings,
            decimal,
            content: String::new(),
            start: true,
        }
    }

    fn text(&mut self, text: &str) {
        if !self.start {
            self.content += &self.settings.separator;
        }
        self.start = false;
        self.content.push('"');
        self.content += &text.replace('"', "\"\"");
        self.content.push('"');
    }

    fn number(&mut self, number: &Value) {
        self.text(&number.to_string().replacen('.', self.decimal, 1));
    }

    fn end_row(&mut self) {
        self.content.push('\n');
        self.start = true;
    }
}

pub fn title(column: &str, key: &str, language: Language) -> String {
    match (column, language) {
        ("student.key", _) => format!("A:{key}"),
        ("student.name", Language::English) => "Name".into(),
        ("student.name", Language::French) => "Nom".into(),
        ("student.copy", Language::English) => "Exam".into(),
        ("student.copy", Language::French) => "Copie".into(),
        ("copy.version", _) => "version".into(),
        _ => column.to_owned(),
    }
}

fn scores(scoring: &Connection, sheet: (i64, i64)) -> Result<HashMap<i64, Value>> {
    let mut statement = scoring
        .prepare_cached("SELECT question,score FROM scoring_score WHERE student=? AND copy=?")?;
    let rows = statement.query_map([sheet.0, sheet.1], |row| Ok((row.get(0)?, row.get(1)?)))?;
    Ok(rows.collect::<rusqlite::Result<_>>()?)
}

/// Number of each box of a sheet and whether it is ticked, for each question.
fn boxes(
    capture: &Connection,
    sheet: (i64, i64),
    thresholds: &Thresholds,
) -> Result<HashMap<i64, Vec<(i64, bool)>>> {
    let mut statement = capture.prepare_cached(
        "SELECT id_a,id_b,CASE WHEN manual>=0 THEN manual WHEN total<=0 THEN 0 \
         WHEN black>=?1*total AND black<=?2*total THEN 1 ELSE 0 END \
         FROM capture_zone WHERE student=?3 AND copy=?4 AND type=?5 ORDER BY id_a,id_b",
    )?;
    let mut rows = statement.query(params![
        thresholds.low,
        thresholds.high,
        sheet.0,
        sheet.1,
        ZONE_BOX
    ])?;
    let mut boxes: HashMap<_, Vec<_>> = HashMap::new();
    while let Some(row) = rows.next()? {
        let ticked = row.get::<_, Value>(2)?.is_true();
        boxes
            .entry(row.get(0)?)
            .or_default()
            .push((row.get(1)?, ticked));
    }
    Ok(boxes)
}

/// The box of number 0, "none of the above", comes last with the digits.
fn ticked(boxes: &[(i64, bool)], format: Ticked) -> String {
    let (none, others): (Vec<_>, Vec<_>) = boxes.iter().partition(|(number, _)| *number == 0);
    match format {
        Ticked::Digits => {
            let digits = others.iter().chain(&none);
            let digits: Vec<_> = digits.map(|(_, on)| if *on { "1" } else { "0" }).collect();
            digits.join(";")
        }
        Ticked::Letters => {
            let mut letters = String::new();
            if none.iter().any(|(_, on)| *on) {
                letters.push('0');
            }
            for (position, (_, on)) in others.iter().enumerate() {
                if *on {
                    letters += &letter(position);
                }
            }
            letters
        }
    }
}

fn encoding(name: &str) -> Result<&'static Encoding> {
    let label = match name.to_ascii_lowercase().as_str() {
        "macroman" => "macintosh".into(),
        label => label.to_owned(),
    };
    Encoding::for_label(label.as_bytes())
        .filter(|encoding| encoding.output_encoding() == *encoding)
        .ok_or_else(|| Error::Encoding(name.to_owned()))
}

fn encode(text: &str, encoding: &'static Encoding) -> (Vec<u8>, usize) {
    let (bytes, _, replaced) = encoding.encode(text);
    if encoding == UTF_8 || !replaced {
        return (bytes.into_owned(), 0);
    }
    let mut count = 0;
    let known: String = text
        .chars()
        .map(|c| {
            if encoding.encode(c.encode_utf8(&mut [0; 4])).2 {
                count += 1;
                '?'
            } else {
                c
            }
        })
        .collect();
    (encoding.encode(&known).0.into_owned(), count)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn numbers_boxes_with_letters() {
        let letters = [0, 25, 26, 27, 52, 701, 702].map(letter);
        assert_eq!(letters, ["A", "Z", "Aa", "Ab", "Ba", "Zz", "Aaa"]);
    }

    #[test]
    fn writes_the_box_none_of_the_above() {
        let boxes = [(0, true), (1, false), (2, true)];
        assert_eq!(ticked(&boxes, Ticked::Digits), "0;1;1");
        assert_eq!(ticked(&boxes, Ticked::Letters), "0B");
    }

    #[test]
    fn replaces_missing_characters() {
        let encoding = encoding("ISO-8859-1").unwrap();
        assert_eq!(encode("é東", encoding), (vec![0xe9, b'?'], 1));
        assert!(super::encoding("UTF-16LE").is_err());
    }
}

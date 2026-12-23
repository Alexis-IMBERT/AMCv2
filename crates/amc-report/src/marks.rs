//! Marks of the students, in the order of the export.

use std::{
    cmp::Ordering,
    collections::{HashMap, HashSet},
};

use amc_association::{Stored, Student, Students};
use amc_project::{Module, Project};
use amc_scoring::Value;
use icu_collator::{
    Collator, CollatorBorrowed,
    options::{AlternateHandling, CollatorOptions, Strength},
};
use rusqlite::{Connection, OptionalExtension};

use crate::{Error, Language, Order, Result, Settings};

/// Mark of a student who has no sheet.
const ABSENT: &str = "ABS";

/// A sheet, or a student without a sheet.
pub struct Row {
    pub sheet: Option<(i64, i64)>,
    /// Identifier of the student, as it is stored.
    pub key: Option<String>,
    pub name: String,
    pub student: Option<Student>,
    /// Number of the sheet among those of the student, from 1.
    pub version: Option<usize>,
    pub mark: Value,
    pub total: Value,
    pub maximum: Value,
    /// When the first page was read.
    pub creation: Value,
}

pub struct Marks {
    pub rows: Vec<Row>,
    /// Column of the list that identifies the students.
    pub key: String,
    /// Whether some students have several sheets.
    pub several_sheets: bool,
    /// Whether no sheet was scanned: the marks are those of perfect sheets.
    pub fake: bool,
}

impl Marks {
    /// `with_corrected` keeps the sheet filled by the teacher.
    pub fn read(project: &Project, settings: &Settings, with_corrected: bool) -> Result<Self> {
        let scoring = project.current(Module::Scoring)?;
        let stored = Stored::read(project)?;
        let list = match settings.students.list {
            Some(_) => Some(Students::read(&settings.students)?),
            None => None,
        };
        let key = settings.students.key.clone().or(stored.key.clone());
        let key = key.unwrap_or_default();
        let fake = variable(&scoring, "fake")?.is_true();
        let corrected = match with_corrected {
            true => None,
            false => corrected(&scoring)?,
        };

        let mut creations = creations(project)?;
        let mut rows = Vec::new();
        let mut keys = HashSet::new();
        let mut several_sheets = false;
        let mut statement = scoring.prepare(
            "SELECT student,copy,total,max,mark FROM scoring_mark ORDER BY student,copy",
        )?;
        let mut marks = statement.query([])?;
        let mut marked = false;
        while let Some(mark) = marks.next()? {
            marked = true;
            let sheet: (i64, i64) = (mark.get(0)?, mark.get(1)?);
            if corrected == Some(sheet) {
                continue;
            }
            let identifier = stored.identifier(sheet);
            let student = identifier
                .and_then(|identifier| list.as_ref()?.find(&key, identifier))
                .cloned();
            if let Some(identifier) = identifier {
                several_sheets |= !keys.insert(identifier.to_owned());
            }
            keys.extend(student.as_ref().and_then(|s| s.value(&key)).map(Into::into));
            rows.push(Row {
                sheet: Some(sheet),
                key: identifier.map(Into::into),
                name: match &student {
                    Some(student) => student.name.clone(),
                    None if fake => perfect_student(settings.language, sheet.0),
                    None => "?".into(),
                },
                student,
                version: None,
                mark: mark.get(4)?,
                total: mark.get(2)?,
                maximum: mark.get(3)?,
                creation: creations.remove(&sheet).unwrap_or_default(),
            });
        }
        if !marked {
            return Err(Error::NoMarks);
        }
        if several_sheets {
            number_sheets(&mut rows);
        }

        if let Some(list) = list.filter(|_| settings.absent) {
            let absent = list.students.into_iter().filter(|student| {
                let identifier = student.value(&key);
                identifier.is_none_or(|identifier| !keys.contains(identifier))
            });
            rows.extend(absent.map(|student| Row {
                sheet: None,
                key: student.value(&key).map(Into::into),
                name: student.name.clone(),
                student: Some(student),
                version: None,
                mark: Value::Text(ABSENT.into()),
                total: Value::Undef,
                maximum: Value::Undef,
                creation: Value::Undef,
            }));
        }
        sort(&mut rows, settings.order);
        Ok(Self {
            rows,
            key,
            several_sheets,
            fake,
        })
    }
}

impl Row {
    /// Sheet without a mark.
    pub fn unmarked(sheet: (i64, i64)) -> Self {
        Self {
            sheet: Some(sheet),
            key: None,
            name: "?".into(),
            student: None,
            version: None,
            mark: Value::Undef,
            total: Value::Undef,
            maximum: Value::Undef,
            creation: Value::Undef,
        }
    }

    /// Value of a column chosen by the user.
    pub fn column(&self, name: &str) -> String {
        let number = |number: Option<i64>| number.map(|n| n.to_string()).unwrap_or_default();
        let known = match name {
            "student.copy" => match self.sheet {
                Some((student, 0)) => student.to_string(),
                Some((student, copy)) => format!("{student}:{copy}"),
                None => String::new(),
            },
            "student.key" => self.key.clone().unwrap_or_default(),
            "student.name" => self.name.clone(),
            "student.line" => match &self.student {
                Some(student) => student.line.to_string(),
                None => "?".into(),
            },
            "copy.version" => self.version.map(|v| v.to_string()).unwrap_or_default(),
            "student" => number(self.sheet.map(|sheet| sheet.0)),
            "copy" => number(self.sheet.map(|sheet| sheet.1)),
            "mark" => self.mark.to_string(),
            "total" => self.total.to_string(),
            "max" => self.maximum.to_string(),
            "creation" => self.creation.to_string(),
            _ => String::new(),
        };
        if !matches!(known.as_str(), "" | "0") {
            return known;
        }
        let student = self.student.as_ref();
        let value = student.and_then(|student| student.value(name));
        value.unwrap_or_default().to_owned()
    }

    #[cfg(test)]
    pub fn test(sheet: (i64, i64)) -> Self {
        Self {
            mark: Value::Number(12.34),
            total: Value::Number(6.17),
            maximum: Value::Integer(10),
            ..Self::unmarked(sheet)
        }
    }

    fn line(&self) -> usize {
        self.student.as_ref().map_or(0, |student| student.line)
    }
}

pub fn variable(db: &Connection, name: &str) -> Result<Value> {
    let sql = "SELECT value FROM scoring_variables WHERE name=?";
    let value = db.query_row(sql, [name], |row| row.get(0)).optional()?;
    Ok(value.unwrap_or_default())
}

/// Darkness of the ticked boxes when the marks were computed.
pub struct Thresholds {
    pub low: f64,
    pub high: f64,
}

impl Thresholds {
    pub fn read(scoring: &Connection) -> Result<Self> {
        let high = variable(scoring, "darkness_threshold_up")?;
        Ok(Self {
            low: variable(scoring, "darkness_threshold")?.number(),
            high: if high.is_defined() {
                high.number()
            } else {
                1.0
            },
        })
    }
}

/// The sheet with the correct answers, if the teacher filled one.
pub fn corrected(scoring: &Connection) -> Result<Option<(i64, i64)>> {
    let student = variable(scoring, "postcorrect_student")?;
    let copy = variable(scoring, "postcorrect_copy")?;
    // Without such a sheet, the variable is empty or missing.
    let sheet = (student.number() as i64, copy.number() as i64);
    Ok((sheet.0 > 0).then_some(sheet))
}

fn creations(project: &Project) -> Result<HashMap<(i64, i64), Value>> {
    let capture = project.current(Module::Capture)?;
    let mut statement = capture
        .prepare("SELECT student,copy,MIN(created_at) FROM capture_page GROUP BY student,copy")?;
    let rows = statement.query_map([], |row| Ok(((row.get(0)?, row.get(1)?), row.get(2)?)))?;
    Ok(rows.collect::<rusqlite::Result<_>>()?)
}

/// Numbers the sheets of each student, from the first that was read.
fn number_sheets(rows: &mut [Row]) {
    let time = |row: &Row| row.creation.number();
    rows.sort_by(|a, b| a.key.cmp(&b.key).then(time(a).total_cmp(&time(b))));
    let mut last = None;
    let mut version = 0;
    for row in rows {
        let key = row.key.clone();
        version = if key.is_some() && key == last {
            version + 1
        } else {
            1
        };
        row.version = Some(version);
        last = key;
    }
}

fn sort(rows: &mut [Row], order: Order) {
    // Alphabetical order, whatever the system. Letters count first, then
    // accents and case, then spaces and punctuation.
    let mut options = CollatorOptions::default();
    options.strength = Some(Strength::Quaternary);
    options.alternate_handling = Some(AlternateHandling::Shifted);
    let collator: Option<CollatorBorrowed> = Collator::try_new(Default::default(), options).ok();
    let name = |a: &Row, b: &Row| {
        match &collator {
            Some(collator) => collator.compare(&a.name, &b.name),
            None => Ordering::Equal,
        }
        .then_with(|| a.name.cmp(&b.name))
    };
    let line = |a: &Row, b: &Row| a.line().cmp(&b.line());
    let version = |a: &Row, b: &Row| a.version.cmp(&b.version);
    let sheet = |a: &Row, b: &Row| a.sheet.cmp(&b.sheet);
    let mark = |a: &Row, b: &Row| a.mark.number().total_cmp(&b.mark.number());
    let by_name = |a: &Row, b: &Row| name(a, b).then(line(a, b)).then(version(a, b));
    let by_mark = |a: &Row, b: &Row| name(a, b).then(version(a, b)).then(line(a, b));
    rows.sort_by(|a, b| {
        match order {
            Order::Name => by_name(a, b),
            Order::Sheet => sheet(a, b).then(line(a, b)),
            Order::Line => line(a, b).then(version(a, b)),
            Order::LowestMark => mark(a, b).then(by_mark(a, b)),
            Order::HighestMark => mark(b, a).then(by_mark(a, b)),
        }
        .then(sheet(a, b))
    });
}

fn perfect_student(language: Language, number: i64) -> String {
    match language {
        Language::English => format!("Perfect student {number}"),
        Language::French => format!("Étudiant parfait {number}"),
    }
}

//! Scores given outside of the project, for the anonymous sheets.

use std::{
    collections::{HashMap, HashSet},
    path::Path,
};

use amc_association::csv;
use amc_project::{Module, Project};
use amc_scoring::Value;
use encoding_rs::WINDOWS_1252;
use rusqlite::{OptionalExtension, params};
use serde::Serialize;

use crate::{Error, Result};

/// Column with the anonymous identifiers.
const IDENTIFIER: &str = "aID";

/// Result of [`read_external`].
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize)]
pub struct External {
    /// Scores that were stored.
    pub scores: usize,
    /// Sheets of the file that were recognized.
    pub sheets: usize,
    pub unknown_identifiers: Vec<String>,
    /// Columns that are not the name of a question.
    pub unknown_questions: Vec<String>,
    /// Scores that are not stored, because the question already has another.
    pub existing: Vec<Score>,
    /// Texts that are not a number.
    pub invalid: Vec<Score>,
}

/// Score of the file, as it is written.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Score {
    pub identifier: String,
    pub question: String,
    pub score: String,
}

/// Reads the scores of a CSV file with the anonymous identifiers, and a column
/// for each question. The marks are not computed.
///
/// `replace` is for the scores that are already in the project.
pub fn read_external(project: &Project, file: &Path, replace: bool) -> Result<External> {
    let (columns, rows) = read(file)?;
    let position = columns.iter().position(|column| column == IDENTIFIER);
    let position = position.ok_or_else(|| Error::NoIdentifiers(file.to_owned()))?;

    project.create(Module::Association)?;
    let mut db = project.writable(Module::Scoring, &[Module::Association, Module::Layout])?;
    let db = db.transaction()?;
    let mut names = HashMap::new();
    // The names of the scoring strategy come last, to be preferred.
    for sql in [
        "SELECT name,question FROM layout_question",
        "SELECT title,question FROM scoring_title",
    ] {
        let mut statement = db.prepare(sql)?;
        let mut rows = statement.query([])?;
        while let Some(row) = rows.next()? {
            names.insert(row.get::<_, Value>(0)?.to_string(), row.get::<_, i64>(1)?);
        }
    }
    let mut result = External::default();
    let mut questions = Vec::new();
    for (column, name) in columns.iter().enumerate() {
        match names.get(name) {
            _ if column == position || name.is_empty() => {}
            Some(question) => questions.push((column, name, *question)),
            None => result.unknown_questions.push(name.clone()),
        }
    }
    if questions.is_empty() {
        return Err(Error::NoQuestions(file.to_owned()));
    }

    let mut read = HashSet::new();
    for row in &rows {
        let identifier = row.get(position).map_or("", |identifier| identifier.trim());
        if identifier.is_empty() {
            continue;
        }
        // The case only matters if it makes a difference between two sheets.
        let sheet: Option<(i64, i64)> = db
            .query_row(
                "SELECT student,copy FROM association_anonymize AS a \
                 WHERE anonymousid=?1 COLLATE NOCASE AND (anonymousid=?1 OR \
                 (SELECT COUNT(*) FROM association_anonymize AS b \
                  WHERE b.anonymousid=?1 COLLATE NOCASE)=1)",
                [identifier],
                |row| Ok((row.get(0)?, row.get(1)?)),
            )
            .optional()?;
        let Some((student, copy)) = sheet else {
            result.unknown_identifiers.push(identifier.to_owned());
            continue;
        };
        result.sheets += 1;
        for (column, name, question) in &questions {
            let text = row.get(*column).map_or("", |text| text.trim());
            if text.is_empty() {
                continue;
            }
            let score = || Score {
                identifier: identifier.to_owned(),
                question: (*name).clone(),
                score: text.to_owned(),
            };
            let Some(number) = number(text) else {
                result.invalid.push(score());
                continue;
            };
            let key = [student, copy, *question];
            let stored: Option<Value> = db
                .query_row(
                    "SELECT score FROM scoring_external WHERE student=? AND copy=? AND question=?",
                    key,
                    |row| row.get(0),
                )
                .optional()?;
            let stored = stored.filter(|stored| !stored.to_string().is_empty());
            // A sheet can also be twice in the file.
            let first = read.insert(key);
            match stored {
                Some(stored) if stored.number() == number => continue,
                Some(_) if !replace || !first => {
                    result.existing.push(score());
                    continue;
                }
                _ => {}
            }
            db.execute(
                "INSERT OR REPLACE INTO scoring_external (student,copy,question,score) \
                 VALUES (?,?,?,?)",
                params![student, copy, question, number],
            )?;
            result.scores += 1;
        }
    }
    db.commit()?;
    Ok(result)
}

/// Deletes all the external scores. Returns their number. The marks are not
/// computed.
pub fn forget_external(project: &Project) -> Result<usize> {
    let db = project.writable(Module::Scoring, &[])?;
    Ok(db.execute("DELETE FROM scoring_external", [])?)
}

/// Whether a file made for the scores has none yet.
pub fn is_empty(file: &Path) -> bool {
    let Ok((columns, rows)) = read(file) else {
        return false;
    };
    let identifier = columns.iter().position(|column| column == IDENTIFIER);
    let empty = |row: &Vec<String>| {
        let mut others = row
            .iter()
            .enumerate()
            .filter(|(i, _)| Some(*i) != identifier);
        others.all(|(_, text)| text.trim().is_empty())
    };
    identifier.is_some() && rows.iter().all(empty)
}

/// Names of the columns, and rows. A spreadsheet can have changed the
/// separator and the encoding.
fn read(file: &Path) -> Result<(Vec<String>, Vec<Vec<String>>)> {
    let error = |reason| Error::Read {
        path: file.to_owned(),
        reason,
    };
    let bytes = std::fs::read(file).map_err(|source| error(source.to_string()))?;
    let text = match std::str::from_utf8(&bytes) {
        Ok(text) => text.trim_start_matches('\u{feff}').to_owned(),
        Err(_) => WINDOWS_1252.decode(&bytes).0.into_owned(),
    };
    let first = text.lines().next().unwrap_or_default();
    // The most frequent, and the first one if they are as frequent.
    let separators = ['\t', ',', ';'].into_iter();
    let separator = separators
        .max_by_key(|separator| first.matches(*separator).count())
        .unwrap_or(';');
    let rows = csv::rows(&text, separator, 1).map_err(|mistake| match mistake {
        amc_association::Error::List { line, reason } => error(format!("line {line}: {reason}")),
        mistake => mistake.into(),
    })?;
    let mut rows = rows.into_iter();
    let columns = rows.next().unwrap_or_default();
    let columns = columns.iter().map(|name| name.trim().to_owned()).collect();
    Ok((columns, rows.collect()))
}

/// Number with a point or a comma.
fn number(text: &str) -> Option<f64> {
    let digits = |c: char| c.is_ascii_digit() || matches!(c, '.' | ',' | '-' | '+');
    let number: f64 = text.replace(',', ".").parse().ok()?;
    text.chars().all(digits).then_some(number)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_numbers() {
        assert_eq!(number("1,5"), Some(1.5));
        assert_eq!(number("-0.25"), Some(-0.25));
        for text in ["1.5 pt", "12/20", "abs", "inf", "1e3", "1,000.5"] {
            assert_eq!(number(text), None, "{text}");
        }
    }
}

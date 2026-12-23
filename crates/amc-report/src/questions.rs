//! Questions and codes of the exam.

use std::collections::{HashMap, HashSet};

use amc_project::{Module, Project};
use amc_scoring::Value;
use rusqlite::{Connection, OptionalExtension};

use crate::Result;

/// Type of the boxes to tick among the zones of a page.
pub const ZONE_BOX: i64 = 4;

pub struct Question {
    pub id: i64,
    pub title: String,
}

pub struct Exam {
    /// Codes that the students can write on the sheets.
    pub codes: Vec<String>,
    /// In the order of the export.
    pub questions: Vec<Question>,
}

impl Exam {
    /// The digits of the codes are questions too. They are only useful with
    /// the ticked boxes.
    pub fn read(project: &Project, scoring: &Connection, with_digits: bool) -> Result<Self> {
        let codes = codes(scoring)?;
        let mut questions = questions(scoring)?;
        if !with_digits {
            let brackets = digits_in_brackets(project)?;
            questions.retain(|question| !is_digit(&question.title, &codes, brackets));
        }
        Ok(Self { codes, questions })
    }
}

fn codes(scoring: &Connection) -> Result<Vec<String>> {
    let mut statement =
        scoring.prepare("SELECT code FROM scoring_code GROUP BY code ORDER BY code")?;
    let codes = statement.query_map([], |row| Ok(row.get::<_, Value>(0)?.to_string()))?;
    Ok(codes.collect::<rusqlite::Result<_>>()?)
}

/// Questions sorted by title. Those whose title is a number are sorted by
/// number.
fn questions(scoring: &Connection) -> Result<Vec<Question>> {
    let mut statement =
        scoring.prepare("SELECT question,title FROM scoring_title ORDER BY title")?;
    let rows = statement.query_map([], |row| {
        Ok(Question {
            id: row.get(0)?,
            title: row.get::<_, Value>(1)?.to_string(),
        })
    })?;
    let is_number = |title: &str| {
        let digit = |c: char| c.is_ascii_digit() || c.is_whitespace();
        title.chars().all(digit)
    };
    let before = |a: &str, b: &str| {
        if is_number(a) && is_number(b) {
            let number = |title: &str| Value::Text(title.to_owned()).number();
            number(a) < number(b)
        } else {
            a < b
        }
    };
    // This is not a total order: 9 < 10 < 1a < 9. The sort of the standard
    // library could panic.
    let mut questions: Vec<Question> = Vec::new();
    for question in rows {
        let question = question?;
        let after = |other: &Question| !before(&question.title, &other.title);
        let position = questions.iter().rposition(after).map_or(0, |i| i + 1);
        questions.insert(position, question);
    }
    Ok(questions)
}

fn digits_in_brackets(project: &Project) -> Result<bool> {
    let layout = project.current(Module::Layout)?;
    let sql = "SELECT value FROM layout_variables WHERE name='build:codedigit'";
    let kind: Option<Value> = layout.query_row(sql, [], |row| row.get(0)).optional()?;
    Ok(kind.is_some_and(|kind| kind.to_string() == "squarebrackets"))
}

/// Whether a question is a digit of a code: `code[1]`, or `code.1` before AMC
/// 1.5.
fn is_digit(title: &str, codes: &[String], brackets: bool) -> bool {
    let digits = |text: &str| !text.is_empty() && text.bytes().all(|b| b.is_ascii_digit());
    let end = |rest: &str| {
        let digit = if brackets {
            rest.strip_prefix('[').and_then(|r| r.strip_suffix(']'))
        } else {
            rest.strip_prefix('.')
        };
        digit.is_some_and(digits)
    };
    let mut rests = codes.iter().filter_map(|code| title.strip_prefix(code));
    rests.any(end)
}

/// `A` to `Z`, then `Aa`, `Ab`...
pub fn letter(position: usize) -> String {
    let mut letters = Vec::new();
    let mut rest = position + 1;
    while rest > 0 {
        letters.push(char::from(b'a' + ((rest - 1) % 26) as u8));
        rest = (rest - 1) / 26;
    }
    if let Some(first) = letters.last_mut() {
        first.make_ascii_uppercase();
    }
    letters.iter().rev().collect()
}

/// Sheet with the same questions, whose scoring strategies are stored.
pub fn strategy(scoring: &Connection, student: i64) -> Result<i64> {
    let mut statement = scoring.prepare_cached("SELECT see FROM scoring_alias WHERE student=?")?;
    let mut seen = vec![student];
    let mut current = student;
    while let Some(Some(next)) = statement
        .query_row([current], |row| row.get::<_, Option<i64>>(0))
        .optional()?
    {
        current = next;
        if seen.contains(&next) {
            break;
        }
        seen.push(next);
    }
    Ok(current)
}

/// Questions that do not count in the mark of a sheet.
pub fn indicative(scoring: &Connection, student: i64) -> Result<HashSet<i64>> {
    let sql = "SELECT question FROM scoring_question WHERE student=? AND indicative<>0";
    let mut statement = scoring.prepare_cached(sql)?;
    let questions = statement.query_map([strategy(scoring, student)?], |row| row.get(0))?;
    Ok(questions.collect::<rusqlite::Result<_>>()?)
}

/// Value of each code read on a sheet.
pub fn code_values(scoring: &Connection, sheet: (i64, i64)) -> Result<HashMap<String, String>> {
    let mut statement =
        scoring.prepare_cached("SELECT code,value FROM scoring_code WHERE student=? AND copy=?")?;
    let rows = statement.query_map([sheet.0, sheet.1], |row| {
        let (code, value): (Value, Value) = (row.get(0)?, row.get(1)?);
        Ok((code.to_string(), value.to_string()))
    })?;
    Ok(rows.collect::<rusqlite::Result<_>>()?)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn recognizes_digits_of_codes() {
        let codes = ["id".to_owned()];
        assert!(is_digit("id[12]", &codes, true));
        assert!(is_digit("id.1", &codes, false));
        for title in ["id.1", "id[a]", "id[]", "idea[1]"] {
            assert!(!is_digit(title, &codes, true), "{title}");
        }
    }
}

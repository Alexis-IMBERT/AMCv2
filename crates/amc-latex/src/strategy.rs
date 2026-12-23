//! Questions, correct answers and scoring strategies.

use std::{collections::HashMap, path::Path};

use amc_project::{Module, Project};
use rusqlite::{OptionalExtension, Transaction, params};
use serde::Serialize;

use crate::{
    Error, Result,
    check::find_mistakes,
    files::{self, Message, annotations_outdated, now, update},
};

/// What was stored.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize)]
pub struct Strategy {
    pub sheets: usize,
    pub questions: usize,
}

#[derive(Default)]
struct Question {
    multiple: bool,
    indicative: bool,
    strategy: String,
}

/// Replaces the questions and the strategies of a project with those of a
/// `.amc` file, written by LaTeX for this purpose. They must have no mistake.
pub fn store_strategy(project: &Project, path: &Path) -> Result<Strategy> {
    let messages = files::messages(&files::read(path)?)?;
    let mistakes = find_mistakes(&messages);
    if !mistakes.is_empty() {
        return Err(Error::Mistakes(mistakes));
    }
    update(project, Module::Scoring, &[Module::Capture], |db| {
        clear(db)?;
        let result = store(db, &messages)?;
        variable(db, "extracted", &now().to_string())?;
        annotations_outdated(db)?;
        Ok(result)
    })
}

/// Erases the questions and the strategies.
pub(crate) fn clear(db: &Transaction) -> Result<()> {
    db.execute_batch(
        "DELETE FROM scoring_variables WHERE name!='version';
         UPDATE scoring_default SET strategy='';
         DELETE FROM scoring_title;
         DELETE FROM scoring_main;
         DELETE FROM scoring_question;
         DELETE FROM scoring_answer;
         DELETE FROM scoring_alias;",
    )?;
    Ok(())
}

fn variable(db: &Transaction, name: &str, value: &str) -> Result<()> {
    db.execute(
        "INSERT OR REPLACE INTO scoring_variables (name,value) VALUES (?,?)",
        [name, value],
    )?;
    Ok(())
}

fn store(db: &Transaction, messages: &[Message]) -> Result<Strategy> {
    let mut result = Strategy::default();
    // Questions of all sheets, and their positions by number for this sheet.
    let mut questions = vec![Question::default()];
    let mut known: HashMap<i64, usize> = HashMap::new();
    let mut current = 0;
    // Sheet 0 describes the questions once for all sheets.
    let mut common = HashMap::new();
    let mut described = false;
    let mut skip = false;
    let mut sheet = 0;
    let mut question = None;
    let mut previous_question = None;
    let mut answer = None;
    for message in messages {
        if let Message::Sheet(number) = message {
            if sheet == 0 {
                common = known;
            }
            known = HashMap::new();
            sheet = *number;
            skip = false;
            result.sheets += 1;
        }
        if skip {
            continue;
        }
        match message {
            Message::Question(number) => {
                question = Some(*number);
                answer = None;
                // It may have been started elsewhere in the subject.
                current = *known.get(number).unwrap_or(&questions.len());
                if current == questions.len() {
                    questions.push(Question::default());
                }
            }
            Message::EndOfQuestion => {
                if let Some(number) = question {
                    let data = &questions[current];
                    db.prepare_cached(
                        "INSERT OR REPLACE INTO scoring_question \
                         (student,question,type,indicative,strategy) VALUES (?,?,?,?,?)",
                    )?
                    .execute(params![
                        sheet,
                        number,
                        question_type(data.multiple),
                        data.indicative,
                        data.strategy
                    ])?;
                    known.insert(number, current);
                    previous_question = question.take();
                }
                answer = None;
            }
            Message::Name(number, name) => {
                let sql = "UPDATE scoring_title SET title=?2 WHERE question=?1";
                if db.prepare_cached(sql)?.execute(params![number, name])? == 0 {
                    db.execute(
                        "INSERT INTO scoring_title (question,title) VALUES (?,?)",
                        params![number, name],
                    )?;
                    result.questions += 1;
                }
            }
            Message::Multiple => questions[current].multiple = true,
            Message::Indicative => questions[current].indicative = true,
            Message::Answer(number, correct) => {
                answer = Some(*number);
                // Outside a question, `check` reports a mistake.
                if let Some(question) = question.or(previous_question) {
                    db.prepare_cached(
                        "INSERT OR REPLACE INTO scoring_answer \
                         (student,question,answer,correct,strategy) VALUES (?,?,?,?,'')",
                    )?
                    .execute(params![sheet, question, number, correct])?;
                }
            }
            Message::SameAs(other) => {
                db.execute(
                    "INSERT INTO scoring_alias (student,see) VALUES (?,?)",
                    [sheet, *other],
                )?;
                sheet = *other;
                if sheet == 0 {
                    known.clone_from(&common);
                }
                // The first one gives the questions, the others are the same.
                skip = described;
                described = true;
            }
            Message::Strategy(strategy) => {
                // LaTeX needs this character to be escaped.
                let strategy = strategy.replace(r"\%", "%");
                match (question, answer) {
                    // As in AMC, the strategy of the "none of the above" answer,
                    // which has number 0, goes to the question.
                    (Some(question), Some(answer)) if answer != 0 => {
                        db.prepare_cached(
                            "UPDATE scoring_answer SET strategy=strategy||?1 \
                             WHERE student=?2 AND question=?3 AND answer=?4",
                        )?
                        .execute(params![
                            format!(",{strategy}"),
                            sheet,
                            question,
                            answer
                        ])?;
                    }
                    (Some(_), _) => append(&mut questions[current].strategy, &strategy),
                    (None, _) => add_main_strategy(db, sheet, strategy)?,
                }
            }
            Message::Default { multiple, strategy } => {
                db.execute(
                    "UPDATE scoring_default SET strategy=? WHERE type=?",
                    params![strategy, question_type(*multiple)],
                )?;
            }
            Message::Variable(name, value) => {
                let name = match name.as_str() {
                    "postcorrect" => "postcorrect_flag",
                    name => name,
                };
                variable(db, name, value)?;
            }
            Message::Total(_) | Message::Sheet(_) | Message::Partial => {}
        }
    }
    Ok(result)
}

fn question_type(multiple: bool) -> i64 {
    if multiple { 2 } else { 1 }
}

fn append(strategies: &mut String, strategy: &str) {
    if !matches!(strategies.as_str(), "" | "0") {
        strategies.push(',');
        strategies.push_str(strategy);
    } else {
        strategy.clone_into(strategies);
    }
}

/// Adds a strategy for a whole sheet, or for all of them outside a sheet.
fn add_main_strategy(db: &Transaction, sheet: i64, strategy: String) -> Result<()> {
    let sheet = if sheet <= 0 { -1 } else { sheet };
    let previous: Option<String> = db
        .query_row(
            "SELECT strategy FROM scoring_main WHERE student=?",
            [sheet],
            |row| row.get(0),
        )
        .optional()?;
    match previous {
        Some(previous) => db.execute(
            "UPDATE scoring_main SET strategy=? WHERE student=?",
            params![format!("{previous},{strategy}"), sheet],
        )?,
        None => db.execute(
            "INSERT INTO scoring_main (student,strategy) VALUES (?,?)",
            params![sheet, strategy],
        )?,
    };
    Ok(())
}

//! Files written by the LaTeX package.

use std::{
    path::Path,
    time::{SystemTime, UNIX_EPOCH},
};

use amc_project::{Module, Project};
use regex::Regex;
use rusqlite::{Transaction, TransactionBehavior};

use crate::{Error, Result};

/// Content of a file. Names may have been written in another encoding.
pub(crate) fn read(path: &Path) -> Result<String> {
    let bytes = std::fs::read(path).map_err(|source| Error::Read {
        path: path.to_owned(),
        source,
    })?;
    Ok(String::from_utf8_lossy(&bytes).into_owned())
}

/// Compiles an expression that is part of the program.
pub(crate) fn regex(expression: &str) -> Regex {
    Regex::new(expression).expect("the expression is valid")
}

pub(crate) fn integer(text: &str) -> Result<i64> {
    text.parse()
        .map_err(|_| Error::InvalidNumber(text.to_owned()))
}

pub(crate) fn now() -> i64 {
    let time = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default();
    i64::try_from(time.as_secs()).unwrap_or(i64::MAX)
}

/// Time of the last change of a file.
pub(crate) fn modified(path: &Path) -> i64 {
    let time = std::fs::metadata(path)
        .and_then(|metadata| metadata.modified())
        .ok()
        .and_then(|time| time.duration_since(UNIX_EPOCH).ok());
    time.and_then(|time| i64::try_from(time.as_secs()).ok())
        .unwrap_or_default()
}

/// Runs an action on databases, or changes none of them if there is an error.
/// Those that do not exist are created first, and stay empty after an error.
pub(crate) fn update<T>(
    project: &Project,
    module: Module,
    attached: &[Module],
    action: impl FnOnce(&Transaction) -> Result<T>,
) -> Result<T> {
    for module in std::iter::once(&module).chain(attached) {
        project.create(*module)?;
    }
    let mut db = project.writable(module, attached)?;
    let transaction = db.transaction_with_behavior(TransactionBehavior::Immediate)?;
    let result = action(&transaction)?;
    transaction.commit()?;
    Ok(result)
}

/// Tells AMC that the annotated sheets are out of date.
pub(crate) fn annotations_outdated(db: &Transaction) -> Result<()> {
    db.execute(
        "INSERT OR REPLACE INTO capture_variables (name,value) \
         VALUES ('annotate_source_change',?)",
        [now().to_string()],
    )?;
    Ok(())
}

/// `message` command written by the package.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum Message {
    /// Number of sheets.
    Total(String),
    Sheet(i64),
    /// The current sheet is the same as another one.
    SameAs(i64),
    /// Name of a question.
    Name(i64, String),
    Question(i64),
    /// The answers of the question are given later.
    Partial,
    EndOfQuestion,
    Multiple,
    Indicative,
    Answer(i64, bool),
    Strategy(String),
    /// Default strategy, for simple or multiple questions.
    Default {
        multiple: bool,
        strategy: String,
    },
    Variable(String, String),
}

/// Messages of a `.amc` file, in order.
pub(crate) fn messages(content: &str) -> Result<Vec<Message>> {
    // Values may contain braces: they end with the last one of the line.
    let message = regex(r"\\message\{(.+)\}");
    let numbers = regex(r"^(ETU|BR|Q)=([0-9]+)$");
    let name = regex(r"^NUM=([0-9]+)=(.+)$");
    let answer = regex(r"^REP=([0-9]+):([BM])$");
    let variable = regex(r"^VAR:([0-9a-zA-Z.:-]+)=(.+)$");
    let mut messages = Vec::new();
    for line in content.lines() {
        let Some(captures) = message.captures(line) else {
            continue;
        };
        let text = &captures[1];
        messages.push(match text {
            "QPART" => Message::Partial,
            "FQ" => Message::EndOfQuestion,
            "MULT" => Message::Multiple,
            "INDIC" => Message::Indicative,
            _ => {
                if let Some(c) = numbers.captures(text) {
                    let number = integer(&c[2])?;
                    match &c[1] {
                        "ETU" => Message::Sheet(number),
                        "BR" => Message::SameAs(number),
                        _ => Message::Question(number),
                    }
                } else if let Some(c) = name.captures(text) {
                    Message::Name(integer(&c[1])?, c[2].into())
                } else if let Some(c) = answer.captures(text) {
                    Message::Answer(integer(&c[1])?, &c[2] == "B")
                } else if let Some(c) = variable.captures(text) {
                    Message::Variable(c[1].into(), c[2].into())
                } else if let Some(total) = text.strip_prefix("TOTAL=") {
                    Message::Total(total.into())
                } else if let Some(strategy) = text.strip_prefix("B=") {
                    Message::Strategy(strategy.into())
                } else if let Some(strategy) = text.strip_prefix("BDS=") {
                    Message::Default {
                        multiple: false,
                        strategy: strategy.into(),
                    }
                } else if let Some(strategy) = text.strip_prefix("BDM=") {
                    Message::Default {
                        multiple: true,
                        strategy: strategy.into(),
                    }
                } else {
                    continue;
                }
            }
        });
    }
    Ok(messages)
}

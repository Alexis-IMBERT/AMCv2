//! Sheets that do not show who the student is, for another teacher who gives
//! the scores of the questions without boxes.

use std::{
    collections::HashMap,
    path::{Path, PathBuf},
};

use amc_project::{Module, Project};
use amc_scoring::Value;
use md5::{Digest, Md5};
use rusqlite::{OptionalExtension, params};
use serde::Serialize;

use super::{
    Annotated, Annotation, Existing, Problem, ProblemKind, Sheet, State, Work,
    draw::Artist,
    files::Files,
    plan::{self, Anonymous, Reader},
    texts, write_files,
};
use crate::{
    Error, Result, Settings, external,
    marks::{Marks, Row, corrected, variable},
    output,
    questions::code_values,
};

/// File to fill with the scores.
const SCORES: &str = "external.csv";

/// Stands for the identifier of a sheet in the header.
const IDENTIFIER: &str = "%(aID)";

const LETTERS: &[u8] = b"ABCDEFGHJKLMNPQRSTUVWXYZ";
const DIGITS: &[u8] = b"0123456789";

/// How the sheets are made anonymous.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Anonymity {
    /// Model of the identifiers. `l` is a random letter, `d` a random digit,
    /// `e` the same without 0, and `s` and `n` are a letter and a digit that
    /// depend on the others.
    pub model: String,
    /// Text at the top of the sheets, as for the annotated ones, where
    /// `%(aID)` is the identifier.
    pub header: String,
    /// Whether the text is on all the pages.
    pub all_pages: bool,
    /// Whether to write the sheets with a scan that is not located, where the
    /// name may be visible.
    pub unlocated: bool,
    /// Except with [`Existing::Replace`], a file in which somebody wrote is
    /// never replaced.
    pub existing: Existing,
}

impl Default for Anonymity {
    fn default() -> Self {
        Self {
            model: "edddds".into(),
            header: IDENTIFIER.into(),
            all_pages: true,
            unlocated: false,
            existing: Existing::Update,
        }
    }
}

impl Anonymity {
    /// Preferences of the user.
    pub fn from_project(project: &Project) -> Self {
        let options = project.options();
        let default = Self::default();
        let text = |name, default| options.text(name).map_or(default, str::to_owned);
        Self {
            model: text("anonymous_model", default.model),
            header: text("anonymous_header", default.header),
            all_pages: options
                .text("anonymous_header_allpages")
                .map_or(default.all_pages, |value| !matches!(value, "" | "0")),
            unlocated: default.unlocated,
            existing: default.existing,
        }
    }
}

/// Result of [`anonymize`].
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Anonymized {
    #[serde(flatten)]
    pub annotated: Annotated,
    /// File to fill with the scores of the questions without boxes, if there
    /// are some. A file with scores is never replaced.
    pub scores: Option<PathBuf>,
}

/// Writes the anonymous sheets, for all the scanned sheets by default. The
/// marks are not needed.
pub fn anonymize(
    project: &Project,
    settings: &Settings,
    annotation: &Annotation,
    anonymity: &Anonymity,
    sheets: Option<&[(i64, i64)]>,
) -> Result<Anonymized> {
    project.create(Module::Scoring)?;
    let mut scanned = plan::scanned_sheets(project)?;
    // The correct answers of the teacher are not to be marked.
    if let Some(corrected) = corrected(&project.current(Module::Scoring)?)? {
        scanned.remove(&corrected);
    }
    let chosen = |sheet: &(i64, i64)| sheets.is_none_or(|sheets| sheets.contains(sheet));
    if !scanned.iter().any(chosen) {
        return Err(Error::NoSheets);
    }
    let rows = rows(project, settings, anonymity, scanned.iter().copied())?;
    let annotation = Annotation {
        whole_subject: false,
        solution: false,
        ..annotation.clone()
    };
    let subject = super::subject(project)?;
    let reader = Reader::new(project, &annotation, subject.is_some())?;
    let artist = Artist {
        annotation: &annotation,
        paper: reader.paper,
        subject,
        solution: None,
    };

    let identifiers = identifiers(project, &anonymity.model, scanned.iter().copied())?;
    let questions = questions_without_boxes(project)?;
    let headers = headers(project, &annotation, anonymity, &rows, &identifiers)?;
    let directory = directory(project);
    let files = Files::anonymous(project, &directory)?;
    let rows: Vec<_> = rows
        .iter()
        .filter_map(|row| Some((row.sheet.filter(chosen)?, row)))
        .collect();
    let names = files.choose(
        rows.iter()
            .map(|(sheet, _)| {
                let name = texts::clean(&identifiers[sheet], annotation.ascii_names);
                (*sheet, format!("{name}.pdf"))
            })
            .collect(),
        anonymity.existing == Existing::Keep,
    );
    let mut result = Annotated {
        sheets: Vec::new(),
        problems: Vec::new(),
        former_files: Vec::new(),
        topic_problems: Vec::new(),
    };
    let mut works = Vec::new();
    for ((sheet, row), name) in rows.into_iter().zip(names) {
        let keep = match anonymity.existing {
            Existing::Replace => false,
            Existing::Update => files.is_recent(sheet, &name, None),
            Existing::Keep => files.is_there(sheet, &name),
        };
        let mut problems = Vec::new();
        if !has_identity_area(project, sheet.0)? {
            problems.push(ProblemKind::NothingHidden);
        }
        let anonymous = Anonymous {
            header: &headers[&sheet],
            everywhere: anonymity.all_pages,
            questions: &questions,
        };
        let mut found = Vec::new();
        let pages = reader.pages(row, Some(&anonymous), &mut found)?;
        let is_unlocated = |kind: &ProblemKind| matches!(kind, ProblemKind::UnlocatedPage { .. });
        let withheld = !anonymity.unlocated && found.iter().any(is_unlocated);
        let file = directory.join(&name);
        if withheld && file.exists() {
            problems.push(ProblemKind::UnsafeFile { file: file.clone() });
        }
        let update = anonymity.existing == Existing::Update;
        let modified = !keep && update && files.is_modified(sheet, &name);
        let state = if keep || modified {
            if modified {
                problems.push(ProblemKind::ModifiedFile);
            }
            // The other problems were told when it was written.
            problems.extend(found.into_iter().filter(is_unlocated));
            State::Unchanged
        } else {
            problems.append(&mut found);
            if withheld {
                State::Withheld
            } else if pages.is_empty() {
                State::Empty
            } else {
                works.push(Work { row, sheet, pages });
                State::Written
            }
        };
        result
            .problems
            .extend(problems.into_iter().map(|kind| Problem {
                student: sheet.0,
                copy: sheet.1,
                kind,
            }));
        result.sheets.push(Sheet {
            student: sheet.0,
            copy: sheet.1,
            file,
            state,
        });
    }
    // The file does not say whose sheet it is.
    write_files(&artist, files, &works, |_| None, &mut result)?;
    let scores = if questions.is_empty() {
        None
    } else {
        let mut identifiers: Vec<_> = identifiers.values().map(String::as_str).collect();
        identifiers.sort_unstable();
        let names: Vec<_> = questions.iter().map(|(_, name)| name.as_str()).collect();
        Some(write_scores(&directory, &identifiers, &names)?)
    };
    Ok(Anonymized {
        annotated: result,
        scores,
    })
}

/// Where the anonymous sheets are.
fn directory(project: &Project) -> PathBuf {
    project.directory().join("anonymous")
}

/// All the scanned sheets. The marks and the students are only read if the
/// header needs them.
fn rows(
    project: &Project,
    settings: &Settings,
    anonymity: &Anonymity,
    sheets: impl Iterator<Item = (i64, i64)>,
) -> Result<Vec<Row>> {
    let mut known = HashMap::new();
    if anonymity.header.replace(IDENTIFIER, "").contains('%') {
        let settings = Settings {
            absent: false,
            ..settings.clone()
        };
        let marks = match Marks::read(project, &settings, true) {
            Err(Error::NoMarks) => Vec::new(),
            marks => marks?.rows,
        };
        known.extend(marks.into_iter().filter_map(|row| Some((row.sheet?, row))));
    }
    let row = |sheet| known.remove(&sheet).unwrap_or_else(|| Row::unmarked(sheet));
    Ok(sheets.map(row).collect())
}

/// Text at the top of each sheet.
fn headers(
    project: &Project,
    annotation: &Annotation,
    anonymity: &Anonymity,
    rows: &[Row],
    identifiers: &HashMap<(i64, i64), String>,
) -> Result<HashMap<(i64, i64), String>> {
    let scoring = project.current(Module::Scoring)?;
    let highest: Value = variable(&scoring, "mark_max")?;
    let mut headers = HashMap::new();
    for row in rows {
        let Some(sheet) = row.sheet else {
            continue;
        };
        let codes = code_values(&scoring, sheet)?;
        let code = |name: &str| codes.get(name).cloned().unwrap_or_default();
        // An identifier can have any character of its model.
        let parts = anonymity.header.split(IDENTIFIER);
        let parts: Vec<_> = parts
            .map(|part| texts::replace_fields(part, row, &highest, "", code, annotation.digits))
            .collect();
        let header = parts.join(&identifiers[&sheet]).trim().to_owned();
        headers.insert(sheet, header);
    }
    Ok(headers)
}

/// Whether the subject says where the students write who they are.
fn has_identity_area(project: &Project, student: i64) -> Result<bool> {
    let layout = project.current(Module::Layout)?;
    let sql = "SELECT EXISTS(SELECT 1 FROM layout_zone WHERE student=? AND flags&1=1)";
    Ok(layout.query_row(sql, [student], |row| row.get(0))?)
}

/// Questions that another program or teacher marks, in the order of their
/// names.
fn questions_without_boxes(project: &Project) -> Result<Vec<(i64, String)>> {
    let layout = project.current(Module::Layout)?;
    let mut statement = layout.prepare(
        "SELECT question,name FROM layout_question AS q WHERE NOT EXISTS \
         (SELECT 1 FROM layout_box AS b WHERE b.question=q.question AND b.role=1) \
         ORDER BY name",
    )?;
    let questions = statement.query_map([], |row| {
        Ok((row.get(0)?, row.get::<_, Value>(1)?.to_string()))
    })?;
    Ok(questions.collect::<rusqlite::Result<_>>()?)
}

/// Identifiers of the sheets. Those that exist never change.
fn identifiers(
    project: &Project,
    model: &str,
    sheets: impl Iterator<Item = (i64, i64)>,
) -> Result<HashMap<(i64, i64), String>> {
    /// As AMC.
    const TRIES: usize = 100;

    project.create(Module::Association)?;
    let mut db = project.writable(Module::Association, &[])?;
    let db = db.transaction()?;
    let mut identifiers = HashMap::new();
    for (student, copy) in sheets {
        let known: Option<Option<String>> = db
            .query_row(
                "SELECT anonymousid FROM association_anonymize WHERE student=? AND copy=?",
                [student, copy],
                |row| row.get(0),
            )
            .optional()?;
        let identifier = match known.flatten().filter(|known| !known.is_empty()) {
            Some(identifier) => identifier,
            None => {
                let mut free = None;
                for _ in 0..TRIES {
                    let identifier = identifier(model, random)?;
                    let used: bool = db.query_row(
                        "SELECT EXISTS(SELECT 1 FROM association_anonymize \
                         WHERE anonymousid=? COLLATE NOCASE)",
                        [&identifier],
                        |row| row.get(0),
                    )?;
                    if !used && !identifier.trim().is_empty() {
                        free = Some(identifier);
                        break;
                    }
                }
                let identifier = free.ok_or_else(|| Error::ShortIdentifiers(model.to_owned()))?;
                db.execute(
                    "INSERT OR REPLACE INTO association_anonymize (student,copy,anonymousid) \
                     VALUES (?,?,?)",
                    params![student, copy, identifier],
                )?;
                identifier
            }
        };
        identifiers.insert((student, copy), identifier);
    }
    db.commit()?;
    Ok(identifiers)
}

/// Index from 0, below a number.
fn random(count: usize) -> Result<usize> {
    let number = getrandom::u32().map_err(|error| Error::Random(error.to_string()))?;
    Ok(number as usize % count)
}

/// Identifier from a model, with the same check characters as AMC.
fn identifier(model: &str, mut random: impl FnMut(usize) -> Result<usize>) -> Result<String> {
    let mut start = String::new();
    for character in model.chars() {
        let choices = match character {
            'l' => LETTERS,
            'd' => DIGITS,
            'e' => &DIGITS[1..],
            _ => {
                start.push(character);
                continue;
            }
        };
        start.push(choices[random(choices.len())?].into());
    }
    // AMC only removes the first character that is not in these ranges.
    let kept = |c: char| c.is_ascii_uppercase() || c.is_ascii_digit();
    let mut text = start.clone();
    if let Some(position) = text.find(|c| !kept(c)) {
        text.remove(position);
    }
    let digest = Md5::digest(text.as_bytes());
    let mut digest = digest.iter();
    let mut check = |choices: &[u8]| {
        let byte = digest.next().copied().unwrap_or(0);
        char::from(choices[usize::from(byte) % choices.len()])
    };
    let characters = start.chars().map(|character| match character {
        's' => check(LETTERS),
        'n' => check(DIGITS),
        _ => character,
    });
    Ok(characters.collect())
}

/// Writes a file with a line for each sheet and a column for each question.
/// If it already has scores, another file is written.
fn write_scores(directory: &Path, identifiers: &[&str], questions: &[&str]) -> Result<PathBuf> {
    let quoted = |text: &&str| {
        if text.contains([',', ';', '\t', '"', ' ', '\r', '\n']) {
            format!("\"{}\"", text.replace('"', "\"\""))
        } else {
            (*text).to_owned()
        }
    };
    let mut content = String::from("aID");
    for question in questions {
        content.push(',');
        content += &quoted(question);
    }
    content.push('\n');
    for identifier in identifiers {
        content += &quoted(identifier);
        content += &",".repeat(questions.len());
        content.push('\n');
    }
    let mut file = directory.join(SCORES);
    let mut number = 1;
    while file.exists() && !external::is_empty(&file) {
        number += 1;
        file = directory.join(SCORES.replace('.', &format!("-{number}.")));
    }
    output::write(&file, content.as_bytes())?;
    Ok(file)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn makes_the_identifiers_of_amc() {
        let mut number = 0;
        let mut next = |count| {
            number += 1;
            Ok(number % count)
        };
        // Given by AMC for these letters and digits.
        assert_eq!(identifier("edddds", &mut next).unwrap(), "22345K");
        assert_eq!(identifier("A-ld-sn", &mut next).unwrap(), "A-G7-S3");
    }
}

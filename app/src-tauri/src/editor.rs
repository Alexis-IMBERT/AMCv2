//! Changes of a source in Typst. The window keeps its text until it is saved.

use std::path::PathBuf;

use amc_editor::{Change, Outline};
use amc_latex::{Preview, Settings};
use serde::Serialize;

use crate::commands::{Failure, Result, open, text};

/// A source, and what it has.
#[derive(Serialize)]
pub struct Draft {
    source: String,
    outline: Outline,
    /// The part that has just changed.
    part: Option<usize>,
}

impl Draft {
    fn new(source: String, part: Option<usize>) -> Self {
        Self {
            outline: Outline::new(&source),
            source,
            part,
        }
    }
}

#[tauri::command(async)]
pub fn open_draft(project: PathBuf) -> Result<Draft> {
    let settings = Settings::from_project(&open(&project)?).map_err(text)?;
    let source = amc_latex::source_text(&settings).map_err(text)?;
    Ok(Draft::new(source, None))
}

/// What a source has, after the user wrote in it.
#[tauri::command(async)]
pub fn read_draft(source: String) -> Draft {
    Draft::new(source, None)
}

#[tauri::command(async)]
pub fn change_draft(source: &str, change: Change) -> std::result::Result<Draft, Failure> {
    use amc_editor::Error;
    let changed = amc_editor::apply(source, &change);
    let (source, part) = changed.map_err(|error| {
        let message = text(&error);
        let code = match error {
            Error::SameName(_) => "same-name",
            Error::NoName => "no-name",
            Error::NotANumber => "not-a-number",
            Error::Unwritable => "unwritable",
            Error::Shared => "shared",
            Error::Syntax | Error::NoPart => return message.into(),
        };
        Failure::new(code, message)
    })?;
    Ok(Draft::new(source, part))
}

/// The first sheet, with the correct answers if they are asked.
#[tauri::command(async)]
pub fn preview_draft(project: PathBuf, source: String, answers: bool) -> Result<Preview> {
    let project = open(&project)?;
    let settings = Settings::from_project(&project).map_err(text)?;
    amc_latex::preview(&project, &settings, source, answers).map_err(text)
}

/// Writes the source, if its file is still `old`.
#[tauri::command(async)]
pub fn save_draft(project: PathBuf, old: &str, new: &str) -> std::result::Result<(), Failure> {
    let settings = Settings::from_project(&open(&project)?).map_err(Failure::from)?;
    Ok(amc_latex::save_source(&settings, old, new)?)
}

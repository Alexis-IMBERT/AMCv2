//! The list of students, and who filled each sheet.

use std::path::PathBuf;

use amc_association::{Association, Code, Error, Manual, Moved, Settings, Target};
use amc_project::{Module, Project};
use serde::Serialize;
use tauri::ipc::Response;

use crate::commands::{Result, jpeg, open, text};

#[derive(Serialize)]
pub struct Students {
    list: Option<PathBuf>,
    /// Column that identifies the students.
    key: Option<String>,
    code: Option<String>,
    several_sheets: bool,
    /// Codes that can be chosen.
    codes: Vec<String>,
    columns: Vec<amc_association::Column>,
    students: Vec<Student>,
    sheets: Vec<Association>,
    /// Why the list cannot be read.
    list_error: Option<String>,
}

#[derive(Serialize)]
pub struct Student {
    identifier: String,
    name: String,
}

#[tauri::command(async)]
pub fn students(project: PathBuf) -> Result<Students> {
    read(&open(&project)?)
}

fn read(project: &Project) -> Result<Students> {
    let settings = Settings::from_project(project);
    let codes = amc_association::codes(project).map_err(text)?;
    let mut result = Students {
        list: settings.list.clone(),
        key: settings.key.clone(),
        code: settings.code.as_ref().map(|code| code.name().to_owned()),
        several_sheets: settings.several_sheets,
        codes: codes.iter().map(|code| code.name().to_owned()).collect(),
        columns: Vec::new(),
        students: Vec::new(),
        sheets: Vec::new(),
        list_error: None,
    };
    if settings.list.is_none() {
        return Ok(result);
    }
    let list = match amc_association::Students::read(&settings) {
        Ok(list) => list,
        Err(error) => {
            result.list_error = Some(error.to_string());
            return Ok(result);
        }
    };
    if let Ok(key) = list.key(&settings) {
        let identified = list.students.iter().filter_map(|student| {
            let identifier = student.value(key).filter(|value| !value.is_empty())?;
            Some(Student {
                identifier: identifier.to_owned(),
                name: student.name.clone(),
            })
        });
        result.students = identified.collect();
        if project.module(Module::Capture).map_err(text)?.is_some() {
            result.sheets = amc_association::associations(project, &settings).map_err(text)?;
        }
    }
    result.columns = list.columns;
    Ok(result)
}

/// Why choices made by hand prevent a change.
#[derive(Serialize)]
#[serde(tag = "conflict", rename_all = "snake_case")]
pub enum Conflict {
    /// They were made with another column.
    OtherKey { stored: String, manual: i64 },
    /// The new list gives other students for the same identifiers.
    OtherStudents { moved: Vec<Moved> },
}

/// Either the new content, or why nothing was changed.
#[derive(Serialize)]
#[serde(untagged)]
pub enum Chosen {
    Changed(Students),
    Refused(Conflict),
}

/// Changes the options of the project. `keep` tells what to do with the students
/// chosen by hand, once the user knows about the conflict.
#[tauri::command(async)]
pub fn choose_students(
    project: PathBuf,
    list: Option<PathBuf>,
    key: Option<String>,
    code: Option<String>,
    several_sheets: bool,
    keep: Option<bool>,
) -> Result<Chosen> {
    let mut project = open(&project)?;
    let settings = Settings {
        list,
        key,
        code: code.as_deref().map(Code::parse),
        several_sheets,
        ..Settings::from_project(&project)
    };
    let manual = match keep {
        None => Manual::Check,
        Some(true) => Manual::Keep,
        Some(false) => Manual::Erase,
    };
    match amc_association::choose(&mut project, &settings, manual) {
        Ok(()) => Ok(Chosen::Changed(read(&project)?)),
        Err(Error::OtherKey { stored, manual, .. }) => {
            Ok(Chosen::Refused(Conflict::OtherKey { stored, manual }))
        }
        Err(Error::OtherStudents(moved)) => Ok(Chosen::Refused(Conflict::OtherStudents { moved })),
        Err(error) => Err(text(error)),
    }
}

#[tauri::command(async)]
pub fn associate(project: PathBuf) -> Result<amc_association::Report> {
    let project = open(&project)?;
    let settings = Settings::from_project(&project);
    amc_association::associate(&project, &settings).map_err(text)
}

/// Without a student, `unknown` tells whether the list does not have the student
/// or the automatic association must be used.
#[tauri::command(async)]
pub fn set_association(
    project: PathBuf,
    student: i64,
    copy: i64,
    identifier: Option<String>,
    unknown: bool,
) -> Result<Students> {
    let project = open(&project)?;
    let settings = Settings::from_project(&project);
    let target = match identifier {
        Some(identifier) => Target::Student(identifier),
        None if unknown => Target::Unknown,
        None => Target::Automatic,
    };
    amc_association::set_association(&project, &settings, (student, copy), &target)
        .map_err(text)?;
    read(&project)
}

/// Area where the student wrote a name, as a JPEG file. Empty if there is none.
#[tauri::command(async)]
pub fn name_image(project: PathBuf, student: i64, copy: i64) -> Result<Response> {
    let project = open(&project)?;
    let image = amc_omr::name_image(&project, student, copy).map_err(text)?;
    let image = image.map(|image| jpeg(&amc_omr::open_scan(&image)?));
    Ok(Response::new(image.transpose()?.unwrap_or_default()))
}

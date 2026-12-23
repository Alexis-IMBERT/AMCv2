use std::collections::BTreeSet;

use amc_project::Project;
use serde::Serialize;

use crate::{Code, Error, Result, Settings, Stored, Students, associate};

/// What to do with the students chosen by hand, when the list changes.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Manual {
    /// Changes nothing if some choices would be lost or give other students.
    Check,
    /// Keeps the identifiers, even if the list gives them to other students.
    Keep,
    Erase,
}

/// An identifier chosen by hand that another list gives to another student.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Moved {
    pub identifier: String,
    /// Name in the previous list, if it can still be read.
    pub before: Option<String>,
    /// Name in the new list, if it has only one student with this identifier.
    pub after: Option<String>,
}

/// Stores in the project the list, the column, the code and whether a student
/// can have several sheets.
///
/// The list must be readable. If it does not have the column, another one must
/// be chosen later: none is stored.
pub fn choose(project: &mut Project, settings: &Settings, choices: Manual) -> Result<()> {
    let students = settings.list.as_ref().map(|_| Students::read(settings));
    let students = students.transpose()?;
    let stored = Stored::read(project)?;
    let manual = stored
        .sheets
        .values()
        .filter(|(_, manual)| manual.is_some());
    let manual = manual.count();
    // The column may have been forgotten, but not the choices made with it.
    let known = stored.key.as_deref().filter(|_| manual > 0);
    let key = settings.key.as_deref().or(known);
    let wanted = key.unwrap_or_default();
    let in_list = |key: &&str| students.as_ref().is_some_and(|list| list.has_column(key));
    let key = key.filter(in_list).unwrap_or_default();
    if manual > 0 && choices != Manual::Erase {
        // What was chosen by hand would be searched in the wrong column.
        if let Some(stored) = stored.key.as_ref().filter(|stored| *stored != key) {
            return Err(Error::OtherKey {
                stored: stored.clone(),
                wanted: wanted.to_owned(),
                manual: i64::try_from(manual).unwrap_or(i64::MAX),
            });
        }
        if let (Manual::Check, Some(students)) = (choices, &students) {
            let moved = moved(
                &Settings::from_project(project),
                settings,
                &stored,
                key,
                students,
            );
            if !moved.is_empty() {
                return Err(Error::OtherStudents(moved));
            }
        }
    }
    let list = settings.list.as_ref();
    let list = list.map(|list| project.shortcuts().shorten(list));
    let options = [
        ("listeetudiants", &*list.unwrap_or_default()),
        ("liste_key", key),
        ("assoc_code", settings.code.as_ref().map_or("", Code::name)),
        (
            "multiple_copies",
            if settings.several_sheets { "1" } else { "" },
        ),
    ];
    if manual > 0 && choices == Manual::Erase {
        associate::erase_manual(project, |project| Ok(project.set_options(&options)?))
    } else {
        Ok(project.set_options(&options)?)
    }
}

/// Identifiers chosen by hand that do not give the same student in both lists.
fn moved(
    previous: &Settings,
    settings: &Settings,
    stored: &Stored,
    key: &str,
    students: &Students,
) -> Vec<Moved> {
    if previous.list == settings.list {
        return Vec::new();
    }
    let old = Students::read(previous).ok();
    let name = |list: &Students, identifier| {
        let student = list.find(key, identifier)?;
        Some(student.name.clone())
    };
    let chosen: BTreeSet<_> = stored
        .sheets
        .iter()
        .filter(|(_, (_, manual))| manual.is_some())
        .filter_map(|(sheet, _)| stored.identifier(*sheet))
        .collect();
    chosen
        .into_iter()
        .map(|identifier| Moved {
            identifier: identifier.to_owned(),
            before: old.as_ref().and_then(|list| name(list, identifier)),
            after: name(students, identifier),
        })
        .filter(|moved| match (&moved.before, &moved.after) {
            (Some(before), after) => after.as_ref() != Some(before),
            // Nothing is known about the previous student.
            (None, after) => old.is_none() && after.is_none(),
        })
        .collect()
}

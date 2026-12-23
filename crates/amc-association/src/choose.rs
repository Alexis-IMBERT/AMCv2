use std::collections::BTreeSet;

use amc_project::Project;
use serde::Serialize;

use crate::{Code, Error, Result, Settings, Stored, Student, Students, associate};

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
    // What was chosen by hand in each subject.
    let mut chosen = Vec::new();
    for subject in project.subjects()? {
        let mut stored = Stored::read(&subject)?;
        stored.sheets.retain(|_, (_, manual)| manual.is_some());
        if !stored.sheets.is_empty() {
            chosen.push(stored);
        }
    }
    let manual: usize = chosen.iter().map(|stored| stored.sheets.len()).sum();
    // The column may have been forgotten, but not the choices made with it.
    let known = chosen.iter().find_map(|stored| stored.key.as_deref());
    let key = settings.key.as_deref().or(known);
    let wanted = key.unwrap_or_default();
    let in_list = |key: &&str| students.as_ref().is_some_and(|list| list.has_column(key));
    let key = key.filter(in_list).unwrap_or_default();
    if manual > 0 && choices != Manual::Erase {
        // What was chosen by hand would be searched in the wrong column.
        let mut stored = chosen.iter().filter_map(|stored| stored.key.as_ref());
        if let Some(stored) = stored.find(|stored| *stored != key) {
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
                &chosen,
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
    if manual == 0 || choices != Manual::Erase {
        return Ok(project.set_options(&options)?);
    }
    let previous = options.map(|(name, _)| {
        let value = project.options().text(name).unwrap_or_default();
        (name, value.to_owned())
    });
    let previous = previous.each_ref().map(|(name, value)| (*name, &**value));
    let erased = associate::erase_manual(project, |project| Ok(project.set_options(&options)?));
    if erased.is_err() {
        // The choices are still there, but the options may be stored.
        project.set_options(&previous)?;
    }
    erased
}

/// Identifiers chosen by hand that do not give the same student in both lists.
fn moved(
    previous: &Settings,
    settings: &Settings,
    stored: &[Stored],
    key: &str,
    students: &Students,
) -> Vec<Moved> {
    if previous.list == settings.list {
        return Vec::new();
    }
    let old = Students::read(previous).ok();
    let name = |student: &Student| student.name.clone();
    let chosen: BTreeSet<_> = stored
        .iter()
        .flat_map(|stored| {
            let sheets = stored.sheets.keys();
            sheets.filter_map(|sheet| stored.identifier(*sheet))
        })
        .collect();
    chosen
        .into_iter()
        .filter_map(|identifier| {
            let before = old.as_ref().and_then(|list| list.find(key, identifier));
            let after = students.find(key, identifier);
            let same = match (&old, before, after) {
                (Some(old), Some(before), Some(after)) => {
                    is_same(old, before, students, after, key)
                }
                // The identifier is in neither list.
                (Some(_), None, None) => true,
                // Nothing tells that this is the student who was chosen.
                _ => false,
            };
            (!same).then(|| Moved {
                identifier: identifier.to_owned(),
                before: before.map(name),
                after: after.map(name),
            })
        })
        .collect()
}

/// Whether two lists give the same student for an identifier. If several
/// students have this name, the other columns must be the same too.
fn is_same(old: &Students, before: &Student, new: &Students, after: &Student, key: &str) -> bool {
    let several = |list: &Students| {
        let same = |student: &&Student| student.name == before.name;
        list.students.iter().filter(same).nth(1).is_some()
    };
    let mut common = old.columns.iter().map(|column| &*column.name);
    let mut same_row = || {
        common.all(|column| {
            column == key || !new.has_column(column) || before.value(column) == after.value(column)
        })
    };
    before.name == after.name && (!(several(old) || several(new)) || same_row())
}

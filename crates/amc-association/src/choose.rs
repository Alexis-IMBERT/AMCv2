use amc_project::Project;

use crate::{Code, Error, Result, Settings, Stored, Students};

/// Stores in the project the list, the column, the code and whether a student
/// can have several sheets.
///
/// The list must be readable. If it does not have the column, another one must
/// be chosen later: none is stored.
pub fn choose(project: &mut Project, settings: &Settings) -> Result<()> {
    let students = settings.list.as_ref().map(|_| Students::read(settings));
    let students = students.transpose()?;
    let in_list = |key: &&str| students.as_ref().is_some_and(|list| list.has_column(key));
    let key = settings.key.as_deref().filter(in_list).unwrap_or_default();
    let stored = Stored::read(project)?;
    let manual = stored
        .sheets
        .values()
        .filter(|(_, manual)| manual.is_some());
    let manual = manual.count();
    // What was chosen by hand would be searched in the wrong column.
    if let Some(stored) = stored.key.filter(|stored| stored != key)
        && !key.is_empty()
        && manual > 0
    {
        return Err(Error::OtherKey {
            stored,
            wanted: key.to_owned(),
            manual: i64::try_from(manual).unwrap_or(i64::MAX),
        });
    }
    let list = settings.list.as_ref();
    let list = list.map(|list| project.shortcuts().shorten(list));
    project.set_options(&[
        ("listeetudiants", &list.unwrap_or_default()),
        ("liste_key", key),
        ("assoc_code", settings.code.as_ref().map_or("", Code::name)),
        (
            "multiple_copies",
            if settings.several_sheets { "1" } else { "" },
        ),
    ])?;
    Ok(())
}

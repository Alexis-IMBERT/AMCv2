//! The source while it is changed in the application.

use std::{fs, io::Write, path::PathBuf};

use amc_project::Project;

use crate::{Error, Result, Settings, prepare::root};

/// The text of the source, which must be in Typst.
pub fn source_text(settings: &Settings) -> Result<String> {
    let path = &settings.source;
    if !settings.is_typst() {
        return Err(Error::NotTypst);
    }
    // The other characters would be lost when the file is written.
    fs::read_to_string(path).map_err(|source| Error::Read {
        path: path.clone(),
        source,
    })
}

/// Writes the source, unless its file is no longer `old`.
pub fn save_source(settings: &Settings, old: &str, new: &str) -> Result<()> {
    if source_text(settings)? != old {
        return Err(Error::SourceChanged);
    }
    let write = |path: PathBuf| Error::write(path);
    // A link stays a link.
    let path = settings.source.canonicalize();
    let path = path.map_err(write(settings.source.clone()))?;
    let folder = path.parent().unwrap_or(&path);
    let mut file = tempfile::NamedTempFile::new_in(folder).map_err(write(path.clone()))?;
    let rights = path.metadata().map_err(write(path.clone()))?.permissions();
    file.write_all(new.as_bytes())
        .and_then(|()| file.as_file().set_permissions(rights))
        .and_then(|()| file.as_file().sync_all())
        .map_err(write(path.clone()))?;
    file.persist(&path)
        .map_err(|error| Error::write(&path)(error.error))?;
    Ok(())
}

/// The first sheet that `text` would make.
pub fn preview(
    project: &Project,
    settings: &Settings,
    text: String,
    with_answers: bool,
) -> Result<amc_typst::Preview> {
    let job = amc_typst::Job {
        root: root(project, settings),
        source: &settings.source,
        kind: if with_answers {
            amc_typst::Kind::IndividualSolution
        } else {
            amc_typst::Kind::Subject
        },
        sheets: Some(1),
        first_sheet: None,
    };
    Ok(amc_typst::preview(&job, text)?)
}

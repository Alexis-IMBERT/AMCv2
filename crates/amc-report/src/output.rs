//! Files of the exports.

use std::io::Write;
use std::path::{Path, PathBuf};

use amc_project::Project;
use serde::Serialize;

use crate::{Error, Result, marks::Marks};

/// Result of [`crate::export_csv`] and [`crate::export_ods`].
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Report {
    pub file: PathBuf,
    /// Sheets with a mark.
    pub sheets: usize,
    /// Students of the list who were added without a sheet.
    pub absent: usize,
    /// Characters that the encoding does not have, replaced with `?`. An ODS
    /// file can contain all of them.
    pub replaced: usize,
    /// Whether no sheet was scanned: the marks are those of perfect sheets.
    pub fake: bool,
    /// Whether the project has topics. They are not exported yet.
    pub topics_ignored: bool,
    /// Whether LibreOffice has the former file open: it still shows it.
    pub open: bool,
}

impl Report {
    pub(crate) fn new(project: &Project, marks: &Marks, file: PathBuf) -> Self {
        let sheets = marks.rows.iter().filter(|row| row.sheet.is_some()).count();
        let name = file.file_name().unwrap_or_default().to_string_lossy();
        Self {
            sheets,
            absent: marks.rows.len() - sheets,
            replaced: 0,
            fake: marks.fake,
            topics_ignored: has_topics(project),
            open: file.with_file_name(format!(".~lock.{name}#")).exists(),
            file,
        }
    }
}

pub fn has_topics(project: &Project) -> bool {
    project.directory().join("topics.yml").is_file()
}

/// File with the code of the exam, or the name of the project.
pub fn default_file(project: &Project, fake: bool, extension: &str) -> PathBuf {
    let code = project.options().text("code_examen").unwrap_or_default();
    let directory = project.directory();
    let name = directory.file_name().unwrap_or_default().to_string_lossy();
    let name = if code.is_empty() { &name } else { code };
    // The code comes from the project: it must not lead to another folder.
    let special = |c: char| c.is_control() || r#"/\:*?"<>|"#.contains(c);
    let suffix = if fake { "_0" } else { "" };
    let file = format!("{}{suffix}.{extension}", name.replace(special, "_"));
    directory.join("exports").join(file)
}

/// Replaces the file at once: it is never half written.
pub fn write(file: &Path, bytes: &[u8]) -> Result<()> {
    let error = |source| Error::Io {
        path: file.to_owned(),
        source,
    };
    let directory = match file.parent() {
        Some(parent) if parent != Path::new("") => parent,
        _ => Path::new("."),
    };
    std::fs::create_dir_all(directory).map_err(error)?;
    let mut temporary = tempfile::NamedTempFile::new_in(directory).map_err(error)?;
    temporary.write_all(bytes).map_err(error)?;
    temporary.persist(file).map_err(|e| error(e.error))?;
    Ok(())
}

//! The files of a project that can be its source.

use std::{
    fs,
    path::{Path, PathBuf},
};

use amc_project::Project;

use crate::{Error, Result, Settings, files::read, prepare};

/// Languages, with the names that AMC gives them in the options.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Language {
    Latex,
    Typst,
    Text,
}

impl Language {
    pub fn filter(self) -> &'static str {
        match self {
            Self::Latex => "latex",
            Self::Typst => "typst",
            Self::Text => "plain",
        }
    }

    /// The usual language of the files with this extension.
    pub fn of(file: &Path) -> Option<Self> {
        let extension = file.extension()?.to_str()?.to_ascii_lowercase();
        match &*extension {
            "tex" => Some(Self::Latex),
            "typ" => Some(Self::Typst),
            "txt" => Some(Self::Text),
            _ => None,
        }
    }
}

/// The language of a file that is a whole subject, or that may be one in AMC-TXT.
pub(crate) fn whole_subject(file: &Path) -> Result<Option<Language>> {
    let Some(language) = Language::of(file) else {
        return Ok(None);
    };
    let is_whole = match language {
        Language::Latex => {
            let is_code = |line: &str| {
                let code = line.split('%').next().unwrap_or_default();
                code.contains("\\documentclass") || code.contains("\\documentstyle")
            };
            read(file)?.lines().any(is_code)
        }
        Language::Typst => {
            let content = read(file)?;
            let is_library = file
                .file_name()
                .is_some_and(|n| n == amc_typst::LIBRARY_NAME);
            let calls = ["exam.with(", "#exam(", "#exam["];
            let is_call = |line: &str| {
                let is_comment = line.trim_start().starts_with("//");
                !is_comment && calls.iter().any(|call| line.contains(call))
            };
            !is_library && content.lines().any(is_call)
        }
        Language::Text => true,
    };
    Ok(is_whole.then_some(language))
}

/// Files of a folder that are whole subjects, except those that the programs wrote.
pub(crate) fn subjects(directory: &Path, settings: &Settings) -> Result<Vec<PathBuf>> {
    // Many projects have other texts, such as the list of the students.
    let is_exam = |text: &str| {
        let starts = |mark| text.lines().any(|line| line.trim_start().starts_with(mark));
        starts('*') && starts('+')
    };
    let made = settings.filtered_source.file_name();
    let mut subjects = Vec::new();
    for entry in fs::read_dir(directory).map_err(Error::write(directory))? {
        let entry = entry.map_err(Error::write(directory))?;
        let (name, path) = (entry.file_name(), entry.path());
        let is_made = Some(&*name) == made || name.to_string_lossy().starts_with("amc-compiled");
        if is_made || !path.is_file() {
            continue;
        }
        let is_subject = match whole_subject(&path) {
            Ok(Some(Language::Text)) => read(&path).is_ok_and(|text| is_exam(&text)),
            Ok(language) => language.is_some(),
            Err(_) => false,
        };
        if is_subject {
            subjects.push(path);
        }
    }
    subjects.sort();
    Ok(subjects)
}

/// Names of the other files of the project that could be its source, such as a
/// translation, or the original one.
pub fn other_sources(project: &Project, settings: &Settings) -> Result<Vec<String>> {
    let subjects = subjects(project.directory(), settings)?;
    let others = subjects.iter().filter(|path| **path != settings.source);
    // The options are written in Unicode.
    Ok(others
        .filter_map(|path| Some(path.file_name()?.to_str()?.to_owned()))
        .collect())
}

/// Makes one of the other sources that of the project. The documents, the scans and
/// the marks do not change until the subject is made again.
pub fn use_source(project: &mut Project, name: &str) -> Result<()> {
    let settings = Settings::from_project(project)?;
    let path = project.directory().join(name);
    let language = Language::of(&path)
        .filter(|_| {
            other_sources(project, &settings).is_ok_and(|all| all.iter().any(|n| n == name))
        })
        .ok_or_else(|| Error::NotASource(PathBuf::from(name)))?;
    prepare::keep_made_from(project, &settings)?;
    let source = format!("%PROJET/{name}");
    project.set_options(&[("texsrc", &source), ("filter", language.filter())])?;
    Ok(())
}

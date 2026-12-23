use std::path::PathBuf;

use amc_project::Project;

/// What identifies the student on a sheet.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Code {
    /// A code that the student writes or that is printed.
    Named(String),
    /// Each sheet was printed for a given student.
    Printed,
}

impl Code {
    const PRINTED: &'static str = "<preassoc>";

    pub fn parse(name: &str) -> Self {
        match name {
            Self::PRINTED => Self::Printed,
            name => Self::Named(name.to_owned()),
        }
    }

    pub fn name(&self) -> &str {
        match self {
            Self::Named(name) => name,
            Self::Printed => Self::PRINTED,
        }
    }
}

/// How the students are identified. AMC stores these choices in the project.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Settings {
    /// List of students.
    pub list: Option<PathBuf>,
    /// Encoding of the list.
    pub encoding: String,
    /// Columns that can contain the surname. The first ones have priority.
    pub surname_columns: Vec<String>,
    /// Columns that can contain the first name.
    pub name_columns: Vec<String>,
    /// Column that identifies the students.
    pub key: Option<String>,
    pub code: Option<Code>,
    /// Whether a student can have several sheets.
    pub several_sheets: bool,
}

impl Settings {
    pub fn from_project(project: &Project) -> Self {
        let options = project.options();
        let text = |name| options.text(name).filter(|value| !value.is_empty());
        let columns = |defaults: [&str; 2], option| {
            let added = text(option).unwrap_or_default().split(',').map(str::trim);
            let added = added.filter(|name| !matches!(*name, "" | "0"));
            defaults.into_iter().chain(added).map(Into::into).collect()
        };
        Self {
            list: text("listeetudiants").map(|path| project.shortcuts().resolve(path)),
            encoding: text("encodage_liste").unwrap_or("UTF-8").to_owned(),
            surname_columns: columns(["nom", "surname"], "csv_surname_headers"),
            name_columns: columns(["prenom", "name"], "csv_name_headers"),
            key: text("liste_key").map(Into::into),
            code: text("assoc_code").map(Code::parse),
            several_sheets: text("multiple_copies").is_some_and(|value| value != "0"),
        }
    }
}

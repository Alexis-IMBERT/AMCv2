use amc_project::Project;

use crate::{Error, Result};

/// Language of the titles.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Language {
    #[default]
    English,
    French,
}

/// Order of the students.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Order {
    #[default]
    Name,
    /// Number of the sheet.
    Sheet,
    /// Position in the list of students.
    Line,
    LowestMark,
    HighestMark,
}

/// How the ticked boxes are written.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Ticked {
    /// `0;1;0`, one digit for each box.
    Digits,
    /// `B`, the letters of the ticked boxes.
    Letters,
}

/// How the marks are exported. AMC stores these choices in the project.
#[derive(Debug, Clone)]
pub struct Settings {
    pub students: amc_association::Settings,
    pub language: Language,
    pub order: Order,
    /// Whether to add the students of the list without a sheet.
    pub absent: bool,
    /// Columns before the mark: `student.copy`, `student.key`, `student.name`
    /// or a column of the list of students.
    pub columns: Vec<String>,
    pub ticked: Option<Ticked>,
    pub separator: String,
    pub decimal_separator: String,
    pub encoding: String,
}

impl Settings {
    pub fn from_project(project: &Project) -> Result<Self> {
        let options = project.options();
        let text = |name| options.text(name).filter(|value| !value.is_empty());
        let invalid = |name, value: &str| Error::InvalidOption {
            name,
            value: value.to_owned(),
        };
        let order = text("export_sort").unwrap_or("n");
        let columns = options.text("export_csv_columns");
        let columns = columns.unwrap_or("student.copy,student.key,student.name");
        let columns = columns.split(',').filter(|column| !column.is_empty());
        Ok(Self {
            students: amc_association::Settings::from_project(project),
            language: Language::default(),
            order: match order.trim().to_ascii_lowercase().as_str() {
                "n" => Order::Name,
                "i" => Order::Sheet,
                "l" => Order::Line,
                "m" => Order::LowestMark,
                "r" => Order::HighestMark,
                _ => return Err(invalid("export_sort", order)),
            },
            absent: text("export_include_abs").is_some_and(|value| value != "0"),
            columns: columns.map(Into::into).collect(),
            ticked: match text("export_csv_ticked") {
                None => None,
                Some("01") => Some(Ticked::Digits),
                Some("AB") => Some(Ticked::Letters),
                Some(value) => return Err(invalid("export_csv_ticked", value)),
            },
            separator: match text("export_csv_separateur").unwrap_or(";") {
                name if name.eq_ignore_ascii_case("tab") => "\t".into(),
                separator => separator.into(),
            },
            decimal_separator: text("delimiteur_decimal").unwrap_or(",").into(),
            encoding: text("encodage_csv").unwrap_or("UTF-8").into(),
        })
    }
}

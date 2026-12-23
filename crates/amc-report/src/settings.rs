use amc_project::Project;

use crate::{Error, Font, Result};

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

/// Kinds of files that can be exported.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Format {
    Csv,
    Ods,
    /// Names and marks, in a PDF file.
    List,
}

impl Format {
    /// Format chosen in the project. AMC has others.
    pub fn from_project(project: &Project) -> Option<Self> {
        match project.options().text("format_export") {
            None | Some("" | "ods") => Some(Self::Ods),
            Some("CSV") => Some(Self::Csv),
            Some("List") => Some(Self::List),
            Some(_) => None,
        }
    }
}

/// Direction in which the tables of statistics follow each other.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Flow {
    Horizontal,
    Vertical,
}

/// Column added after the questions of a group. The titles of these questions
/// have the same beginning.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum GroupTotal {
    Sum,
    Percentage,
}

/// How the marks are exported. AMC stores these choices in the project.
#[derive(Debug, Clone)]
pub struct Settings {
    pub students: amc_association::Settings,
    pub language: Language,
    pub order: Order,
    /// Whether to add the students of the list without a sheet.
    pub absent: bool,
    /// Replaces the point in the CSV and PDF files.
    pub decimal_separator: String,
    pub csv: Csv,
    pub ods: Ods,
    pub list: List,
}

/// Settings of the CSV files.
#[derive(Debug, Clone)]
pub struct Csv {
    /// Columns before the mark: `student.copy`, `student.key`, `student.name`
    /// or a column of the list of students.
    pub columns: Vec<String>,
    pub ticked: Option<Ticked>,
    pub separator: String,
    pub encoding: String,
}

/// Settings of the spreadsheets.
#[derive(Debug, Clone)]
pub struct Ods {
    /// Columns before the mark, as in [`Csv::columns`].
    pub columns: Vec<String>,
    /// Name of the exam.
    pub title: String,
    /// Name of the sheet with the marks. There is a default one.
    pub sheet: String,
    /// Statistics of the questions.
    pub statistics: Option<Flow>,
    /// Statistics of the indicative questions, which do not count in the mark.
    pub indicative_statistics: Option<Flow>,
    pub group_total: Option<GroupTotal>,
    /// End of the name of the group in the title of a question.
    pub group_separator: String,
    /// Whether to add a row to filter the students.
    pub filter: bool,
}

/// Settings of the lists in PDF.
#[derive(Debug, Clone, PartialEq)]
pub struct List {
    /// Name of the exam.
    pub title: String,
    /// Number of columns of students on a page.
    pub columns: u32,
    pub paper: Paper,
    pub right_to_left: bool,
    pub font: Font,
}

/// Size of the pages.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Paper {
    A3,
    A4,
    Letter,
    Legal,
}

impl Settings {
    pub fn from_project(project: &Project) -> Result<Self> {
        let options = project.options();
        let text = |name| options.text(name).filter(|value| !value.is_empty());
        let boolean = |name| text(name).is_some_and(|value| value != "0");
        let invalid = |name, value: &str| Error::InvalidOption {
            name,
            value: value.to_owned(),
        };
        let columns = |name| -> Vec<String> {
            let columns = options.text(name);
            let columns = columns.unwrap_or("student.copy,student.key,student.name");
            let columns = columns.split(',').filter(|column| !column.is_empty());
            columns.map(Into::into).collect()
        };
        let flow = |name| match text(name) {
            None => Ok(None),
            Some("h") => Ok(Some(Flow::Horizontal)),
            Some("v") => Ok(Some(Flow::Vertical)),
            Some(value) => Err(invalid(name, value)),
        };
        let order = text("export_sort").unwrap_or("n");
        let group_separator = text("export_ods_groupsep");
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
            absent: boolean("export_include_abs"),
            decimal_separator: text("delimiteur_decimal").unwrap_or(",").into(),
            list: List {
                title: text("nom_examen").unwrap_or_default().into(),
                columns: match text("export_ncols") {
                    None => List::default().columns,
                    Some(value) => {
                        let columns = value.trim().parse();
                        columns.map_err(|_| invalid("export_ncols", value))?
                    }
                },
                paper: match text("export_pagesize").unwrap_or("a4") {
                    size if size.eq_ignore_ascii_case("a3") => Paper::A3,
                    size if size.eq_ignore_ascii_case("letter") => Paper::Letter,
                    size if size.eq_ignore_ascii_case("legal") => Paper::Legal,
                    _ => Paper::A4,
                },
                right_to_left: boolean("annote_rtl"),
                ..List::default()
            },
            csv: Csv {
                columns: columns("export_csv_columns"),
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
                encoding: text("encodage_csv").unwrap_or("UTF-8").into(),
            },
            ods: Ods {
                columns: columns("export_ods_columns"),
                title: text("nom_examen").unwrap_or_default().into(),
                sheet: text("code_examen").unwrap_or_default().into(),
                statistics: flow("export_ods_stats")?,
                indicative_statistics: flow("export_ods_statsindic")?,
                group_total: match options.text("export_ods_group") {
                    // Older projects only have the separator.
                    None => group_separator.map(|_| GroupTotal::Sum),
                    Some("" | "0") => None,
                    Some("1") => Some(GroupTotal::Sum),
                    Some("2") => Some(GroupTotal::Percentage),
                    Some(value) => return Err(invalid("export_ods_group", value)),
                },
                group_separator: group_separator.unwrap_or(":").into(),
                filter: boolean("export_ods_filter"),
            },
        })
    }
}

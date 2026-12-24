//! Prints the sheets of the subject one by one, like `AMC-imprime`.

mod pdf;
mod printer;
mod registry;
mod windows;

use std::{
    collections::{BTreeSet, HashMap, HashSet},
    io::Write,
    ops::{ControlFlow, RangeInclusive},
    path::{Path, PathBuf},
    time::{SystemTime, UNIX_EPOCH},
};

use amc_association::Students;
use amc_project::{Module, Options, Project, Value};
use rusqlite::{Connection, params};
use serde::Serialize;

pub use printer::{Printer, PrinterOption, printers};

use crate::{
    Error, Language, Result,
    annotate::{files::seconds, texts::clean},
};
use pdf::{Passwords, Subject};
pub use registry::Registry;

/// Type of the printed sheets among the reports.
pub const PRINTED: i64 = 3;

/// Ends of the names of the files: a whole sheet, the questions before the
/// answer sheet, the answer sheet, and what follows it.
const SUFFIXES: [&str; 4] = ["", "-0S", "-1A", "-2S"];

/// How to print the sheets.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Printing {
    pub destination: Destination,
    /// Sheets to print. All by default.
    pub sheets: Option<BTreeSet<i64>>,
    pub answer_sheet: AnswerSheet,
    /// PDF file with all the sheets.
    pub subject: PathBuf,
    /// Start of the names of the files and of the print jobs.
    pub prefix: String,
    /// Password to open the files. The printers do not need it.
    pub password: Option<String>,
    /// Column of the list of students with another password for each student.
    pub password_column: Option<String>,
    pub students: amc_association::Settings,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Destination {
    /// One PDF file for each sheet, in this folder.
    Folder {
        path: PathBuf,
        /// Whether to replace the files that this project did not register:
        /// they can be the sheets of another exam.
        replace: bool,
    },
    Printer {
        /// That of the system by default.
        name: Option<String>,
        /// Such as `sides=two-sided-long-edge`.
        options: Vec<(String, String)>,
    },
    /// Program that prints a file: `%f` is its path and `%e` the number of the
    /// sheet.
    Command(String),
}

/// What to do with the pages where the students answer, when they are not the
/// first ones.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum AnswerSheet {
    /// Same order as in the subject.
    #[default]
    Standard,
    /// Printed first.
    First,
    /// Printed separately from the questions.
    Separate,
}

/// What was printed.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Printed {
    pub sheets: Vec<PrintedSheet>,
    /// Why the printing stopped before the end.
    pub stopped: Option<Stopped>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct PrintedSheet {
    pub student: i64,
    /// Files that were written. Empty with a printer.
    pub files: Vec<PathBuf>,
}

/// Some pages of this sheet can be printed already.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Stopped {
    pub student: i64,
    pub reason: String,
}

impl Printing {
    /// Choices that AMC stores in the project, or in the preferences of the
    /// user.
    pub fn from_project(project: &Project, destination: Destination, language: Language) -> Self {
        let options = project.options();
        let text = |name| options.text(name).filter(|value| !value.is_empty());
        let subject = text("doc_question").unwrap_or("DOC-sujet.pdf");
        let password = text("pdf_password_use").filter(|value| *value != "0");
        let password = password.and_then(|_| text("pdf_password"));
        Self {
            destination,
            sheets: None,
            answer_sheet: match options
                .preferred_group("options_impression")
                .and_then(|options| options.text("print_answersheet"))
            {
                Some("first") => AnswerSheet::First,
                Some("split") => AnswerSheet::Separate,
                _ => AnswerSheet::Standard,
            },
            subject: project.shortcuts().resolve(subject),
            prefix: text("code_examen").map_or_else(
                || match language {
                    Language::English => "sheet".into(),
                    Language::French => "copie".into(),
                },
                Into::into,
            ),
            password: password.map(Into::into),
            password_column: text("pdf_password_key").map(Into::into),
            students: amc_association::Settings::from_project(project),
        }
    }
}

/// Printer that the user of AMC chose, with its options. Both come from the
/// preferences, as in AMC, or from the project if they do not name a printer.
///
/// A project can come from somebody else: it never chooses a file to write. On
/// Windows, the options of CUPS other than `sides` mean nothing.
pub fn preferred_printer(project: &Project) -> Option<(String, Vec<(String, String)>)> {
    let options = project.options();
    let is_named = |name: &&str| !name.is_empty();
    let (name, general) = match options.preferred("imprimante").filter(is_named) {
        Some(name) => (name, options.preferred_group("options_impression")),
        None => {
            let name = options.text("imprimante").filter(is_named)?;
            (name, options.group("options_impression"))
        }
    };
    let printers = general.and_then(|general| general.group("printer"));
    let own = printers.and_then(|printers| printers.group(name));
    let mut chosen: Vec<(String, String)> = Vec::new();
    for (key, value) in [general, own].into_iter().flatten().flat_map(Options::iter) {
        let Value::Text(value) = value else {
            continue;
        };
        let is_option = !matches!(key, "repertoire" | "print_answersheet" | "printer");
        let is_option = is_option && key != windows::OUTPUT_FILE;
        let is_option = is_option && (key == "sides" || !cfg!(windows));
        if is_option && !key.starts_with('_') && !matches!(value.as_str(), "" | "0") {
            chosen.retain(|(other, _)| other != key);
            chosen.push((key.to_owned(), value.clone()));
        }
    }
    Some((name.to_owned(), chosen))
}

/// Sheet of the subject.
struct Sheet {
    student: i64,
    pages: RangeInclusive<usize>,
    /// Pages with boxes to fill or the name of the student.
    answers: Option<RangeInclusive<usize>>,
    /// Student of this sheet, when the subject gives them.
    identifier: Option<String>,
    /// Name without extension.
    name: String,
}

impl Sheet {
    /// Pages of each file, with the end of its name.
    fn parts(&self, answer_sheet: AnswerSheet) -> Vec<(&'static str, Vec<RangeInclusive<usize>>)> {
        let (first, last) = (*self.pages.start(), *self.pages.end());
        let Some(answers) = self
            .answers
            .clone()
            .filter(|_| answer_sheet != AnswerSheet::Standard)
        else {
            return vec![(SUFFIXES[0], vec![first..=last])];
        };
        let before = first..=answers.start() - 1;
        let after = answers.end() + 1..=last;
        let mut parts = match answer_sheet {
            AnswerSheet::Separate => vec![
                (SUFFIXES[1], vec![before]),
                (SUFFIXES[2], vec![answers]),
                (SUFFIXES[3], vec![after]),
            ],
            _ => vec![(SUFFIXES[0], vec![answers, after, before])],
        };
        for (_, ranges) in &mut parts {
            ranges.retain(|range| !range.is_empty());
        }
        parts.retain(|(_, ranges)| !ranges.is_empty());
        parts
    }
}

/// Pages of the subject in the order in which [`print`] would print them, with
/// the number of their sheet.
pub fn printed_pages(project: &Project, printing: &Printing) -> Result<Vec<(i64, usize)>> {
    let mut pages = Vec::new();
    for sheet in sheets(project, printing)? {
        let parts = sheet.parts(printing.answer_sheet);
        let ranges = parts.into_iter().flat_map(|(_, ranges)| ranges);
        pages.extend(ranges.flatten().map(|page| (sheet.student, page)));
    }
    Ok(pages)
}

/// Prints the sheets. `progress` is called after each of them, and can stop before
/// the next one.
///
/// The files are registered in the project, so that they can be sent to the
/// students.
pub fn print(
    project: &Project,
    printing: &Printing,
    mut progress: impl FnMut(&PrintedSheet) -> ControlFlow<()>,
) -> Result<Printed> {
    let sheets = sheets(project, printing)?;
    let subject = Subject::read(&printing.subject)?;
    let last = sheets.iter().map(|sheet| *sheet.pages.end()).max();
    if last.is_some_and(|last| last > subject.page_count()) {
        return Err(Error::OtherSubject(printing.subject.clone()));
    }
    let output = Output::new(project, printing)?;
    output.check(&sheets, printing)?;
    let mut printed = Printed {
        sheets: Vec::new(),
        stopped: None,
    };
    for sheet in sheets {
        match output.print(&subject, &sheet, printing) {
            Ok(files) => {
                let sheet = PrintedSheet {
                    student: sheet.student,
                    files,
                };
                let next = progress(&sheet);
                printed.sheets.push(sheet);
                if next.is_break() {
                    break;
                }
            }
            Err(error) => {
                printed.stopped = Some(Stopped {
                    student: sheet.student,
                    reason: error.to_string(),
                });
                break;
            }
        }
    }
    if !printed.sheets.is_empty() {
        let layout = project.writable(Module::Layout, &[])?;
        layout.execute(
            "INSERT OR REPLACE INTO layout_variables (name,value) VALUES ('print_timestamp',?)",
            [now()],
        )?;
    }
    Ok(printed)
}

/// Where the sheets go.
enum Output<'a> {
    Folder {
        path: PathBuf,
        report: Box<Connection>,
        registry: Box<Registry>,
        replace: bool,
        /// Passwords of the students, by identifier.
        passwords: HashMap<String, String>,
    },
    Printer {
        name: Option<&'a str>,
        options: &'a [(String, String)],
    },
    Command(Vec<String>),
}

impl<'a> Output<'a> {
    fn new(project: &Project, printing: &'a Printing) -> Result<Self> {
        Ok(match &printing.destination {
            Destination::Folder { path, replace } => {
                let failed = |source| Error::Io {
                    path: path.clone(),
                    source,
                };
                std::fs::create_dir_all(path).map_err(failed)?;
                project.create(Module::Report)?;
                Self::Folder {
                    // AMC reads it from another folder.
                    path: std::path::absolute(path).map_err(failed)?,
                    report: Box::new(project.writable(Module::Report, &[])?),
                    registry: Box::new(Registry::create(project)?),
                    replace: *replace,
                    passwords: passwords(printing)?,
                }
            }
            Destination::Printer { name, options } => Self::Printer {
                name: name.as_deref(),
                options,
            },
            Destination::Command(command) => {
                let words = shlex::split(command).filter(|words| !words.is_empty());
                let words = words.filter(|words| words.iter().any(|word| word.contains("%f")));
                Self::Command(words.ok_or_else(|| Error::InvalidCommand(command.clone()))?)
            }
        })
    }

    /// Refuses to replace files that can be those of another exam.
    fn check(&self, sheets: &[Sheet], printing: &Printing) -> Result<()> {
        let Self::Folder {
            path,
            report,
            registry,
            replace: false,
            ..
        } = self
        else {
            return Ok(());
        };
        let mut statement =
            report.prepare("SELECT file,timestamp FROM report_student WHERE type=?")?;
        let registered = statement.query_map([PRINTED], |row| Ok((row.get(0)?, row.get(1)?)))?;
        let registered: HashMap<String, i64> = registered.collect::<rusqlite::Result<_>>()?;
        for sheet in sheets {
            for (suffix, _) in sheet.parts(printing.answer_sheet) {
                let file = path.join(format!("{}{suffix}.pdf", sheet.name));
                let own = registry.is_same(&file, None)?.unwrap_or_else(|| {
                    // Without a fingerprint, AMC can have printed it.
                    let time = registered.get(&*file.to_string_lossy());
                    time.is_some_and(|time| seconds(&file) <= *time)
                });
                if file.exists() && !own {
                    return Err(Error::OtherFile(file));
                }
            }
        }
        Ok(())
    }

    fn print(&self, subject: &Subject, sheet: &Sheet, printing: &Printing) -> Result<Vec<PathBuf>> {
        let parts = sheet.parts(printing.answer_sheet);
        let mut files = Vec::new();
        for (suffix, pages) in &parts {
            let name = format!("{}{suffix}", sheet.name);
            match self {
                Self::Folder {
                    path,
                    passwords,
                    report,
                    registry,
                    ..
                } => {
                    let own = sheet.identifier.as_ref().and_then(|id| passwords.get(id));
                    let passwords = printing.password.as_ref().map(|password| Passwords {
                        user: password.clone(),
                        owner: own.cloned().unwrap_or_default(),
                    });
                    let bytes = subject.extract(pages, passwords.as_ref())?;
                    let file = path.join(format!("{name}.pdf"));
                    forget(report, &file)?;
                    replace(&file, &bytes)?;
                    // The clock of a network folder can be late or early.
                    let time = seconds(&file).max(now());
                    registry.store(&file, &bytes, time)?;
                    // Only a whole sheet can be sent to a student.
                    if parts.len() == 1 {
                        register(report, sheet.student, &file, time)?;
                    }
                    files.push(file);
                }
                Self::Printer {
                    name: printer,
                    options,
                } => {
                    let file = temporary(&subject.extract(pages, None)?)?;
                    printer::print(*printer, options, &name, file.path())?;
                }
                Self::Command(words) => {
                    let file = temporary(&subject.extract(pages, None)?)?;
                    let number = format!("{:04}{suffix}", sheet.student);
                    let path = file.path().to_string_lossy();
                    let mut words = words
                        .iter()
                        .map(|word| word.replace("%e", &number).replace("%f", &path));
                    let mut command = amc_project::command(words.next().unwrap_or_default());
                    printer::output(command.args(words))?;
                }
            }
        }
        Ok(files)
    }
}

/// File with the content of a sheet, removed after use.
fn temporary(bytes: &[u8]) -> Result<tempfile::NamedTempFile> {
    let write = || {
        let mut file = tempfile::Builder::new().suffix(".pdf").tempfile()?;
        file.write_all(bytes)?;
        file.flush()?;
        Ok(file)
    };
    write().map_err(|source| Error::Io {
        path: std::env::temp_dir(),
        source,
    })
}

/// Writes a file. If this fails, the former one does not change.
fn replace(path: &Path, bytes: &[u8]) -> Result<()> {
    let write = || {
        let directory = path.parent().unwrap_or(Path::new("."));
        let mut file = tempfile::Builder::new().tempfile_in(directory)?;
        file.write_all(bytes)?;
        file.persist(path).map_err(|error| error.error)?;
        Ok(())
    };
    write().map_err(|source| Error::Io {
        path: path.to_owned(),
        source,
    })
}

/// Forgets the sheet that has this file, before writing another content.
fn forget(report: &Connection, file: &Path) -> Result<()> {
    report.execute(
        "DELETE FROM report_student WHERE type=? AND file=?",
        params![PRINTED, file.to_string_lossy()],
    )?;
    Ok(())
}

/// Stores the file of a sheet.
fn register(report: &Connection, student: i64, file: &Path, time: i64) -> Result<()> {
    report.execute(
        "INSERT OR REPLACE INTO report_student \
         (type,student,copy,file,timestamp,mail_status,mail_message,mail_timestamp) \
         VALUES (?,?,0,?,?,0,'',0)",
        params![PRINTED, student, file.to_string_lossy(), time],
    )?;
    Ok(())
}

fn now() -> i64 {
    let time = SystemTime::now().duration_since(UNIX_EPOCH);
    time.map_or(0, |time| time.as_secs() as i64)
}

/// Sheets to print, in the order of their numbers.
fn sheets(project: &Project, printing: &Printing) -> Result<Vec<Sheet>> {
    let layout = match project.current(Module::Layout) {
        Err(amc_project::Error::Missing(_)) => return Err(Error::NoLayout),
        layout => layout?,
    };
    // An answer box has the role 1.
    let mut statement = layout.prepare(
        "SELECT p.student,MIN(p.subjectpage),MAX(p.subjectpage), \
         MIN(CASE WHEN a.page IS NULL THEN NULL ELSE p.subjectpage END), \
         MAX(CASE WHEN a.page IS NULL THEN NULL ELSE p.subjectpage END), \
         (SELECT id FROM layout_association AS s WHERE s.student=p.student), \
         (SELECT filename FROM layout_association AS s WHERE s.student=p.student) \
         FROM layout_page AS p LEFT JOIN ( \
           SELECT student,page FROM layout_box WHERE role=1 \
           UNION SELECT student,page FROM layout_zone WHERE zone='__n' \
         ) AS a ON a.student=p.student AND a.page=p.page \
         GROUP BY p.student HAVING MIN(p.subjectpage)>0 ORDER BY p.student",
    )?;
    let rows = statement.query_map([], |row| {
        let range = |first, last| -> rusqlite::Result<_> {
            let page = |index| -> rusqlite::Result<_> {
                let page: Option<i64> = row.get(index)?;
                Ok(page.and_then(|page| usize::try_from(page).ok()))
            };
            Ok(page(first)?
                .zip(page(last)?)
                .map(|(first, last)| first..=last))
        };
        let student: i64 = row.get(0)?;
        let name: Option<String> = row.get(6)?;
        let identifier: Option<String> = row.get(5)?;
        let Some(pages) = range(1, 2)? else {
            return Ok(None);
        };
        Ok(Some(Sheet {
            student,
            pages,
            answers: range(3, 4)?,
            identifier: identifier.filter(|id| !id.is_empty()),
            name: name.unwrap_or_default(),
        }))
    })?;
    let rows = rows.filter_map(Result::transpose);
    let mut sheets = rows.collect::<rusqlite::Result<Vec<_>>>()?;
    if sheets.is_empty() {
        return Err(Error::NoLayout);
    }
    // The names do not depend on the sheets that are printed this time.
    let mut used = HashSet::new();
    for sheet in &mut sheets {
        let number = format!("{:04}", sheet.student);
        let wanted = sheet.name.trim();
        let wanted = wanted.strip_suffix(".pdf").unwrap_or(wanted);
        let mut name = clean(wanted, false);
        if wanted.is_empty() {
            name = clean(&format!("{}-{number}", printing.prefix), false);
        }
        // Some systems do not distinguish the case.
        let all = |name: &str| SUFFIXES.map(|suffix| format!("{name}{suffix}").to_lowercase());
        while all(&name).iter().any(|name| used.contains(name)) {
            name = format!("{name}-{number}");
        }
        used.extend(all(&name));
        sheet.name = name;
    }
    if let Some(wanted) = &printing.sheets {
        let known: HashSet<_> = sheets.iter().map(|sheet| sheet.student).collect();
        if let Some(unknown) = wanted.iter().find(|sheet| !known.contains(sheet)) {
            return Err(Error::UnknownSheet(*unknown));
        }
        sheets.retain(|sheet| wanted.contains(&sheet.student));
    }
    Ok(sheets)
}

/// Password of each student, if the list has some.
fn passwords(printing: &Printing) -> Result<HashMap<String, String>> {
    let column = printing.password_column.as_ref();
    let Some(column) = column.filter(|_| printing.password.is_some()) else {
        return Ok(HashMap::new());
    };
    let list = Students::read(&printing.students)?;
    let key = list.key(&printing.students)?;
    if !list.has_column(column) {
        return Err(amc_association::Error::UnknownColumn(column.clone()).into());
    }
    let passwords = list.students.iter().filter_map(|student| {
        let password = student.value(column)?;
        Some((student.value(key)?.to_owned(), password.to_owned()))
    });
    Ok(passwords.collect())
}

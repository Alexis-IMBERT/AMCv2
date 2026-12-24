//! Sheets of the students with their scores, in PDF files.

mod anonymous;
mod color;
mod draw;
pub(crate) mod files;
mod fingerprints;
mod geometry;
mod plan;
mod settings;
pub(crate) mod text;
pub(crate) mod texts;
pub(crate) mod versions;

use std::path::PathBuf;

use amc_project::Project;
use rayon::prelude::*;
use serde::Serialize;

pub use anonymous::{Anonymity, Anonymized, anonymize};
pub use color::Color;
pub use settings::{Annotation, Existing, Font, Position, ScanFormat, Shape, Symbol, Symbols};

use self::{
    draw::{Artist, Missing, Source},
    plan::{Background, Page, Reader},
    text::Writer,
};
use crate::{
    Error, Language, Result, Settings,
    marks::{Marks, Row},
    output,
};

/// Result of [`annotate`].
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Annotated {
    pub sheets: Vec<Sheet>,
    pub problems: Vec<Problem>,
    /// Former files of these sheets, which now have another name. They are
    /// not removed.
    pub former_files: Vec<PathBuf>,
    /// What is wrong in the topics of the project.
    pub topic_problems: Vec<String>,
}

/// File of a sheet.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Sheet {
    pub student: i64,
    pub copy: i64,
    pub file: PathBuf,
    pub state: State,
}

impl Sheet {
    /// Name of the file.
    fn name(&self) -> String {
        let name = self.file.file_name().unwrap_or_default();
        name.to_string_lossy().into_owned()
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum State {
    Written,
    /// The file was already there: see [`Existing`].
    Unchanged,
    /// There is no page to write.
    Empty,
    /// Not written, because the name could be visible on an anonymous sheet:
    /// see [`ProblemKind::UnlocatedPage`].
    Withheld,
    /// See [`ProblemKind::NotWritten`].
    Failed,
}

/// Something that is missing on a sheet.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Problem {
    pub student: i64,
    pub copy: i64,
    #[serde(flatten)]
    pub kind: ProblemKind,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(tag = "problem", rename_all = "snake_case")]
pub enum ProblemKind {
    /// Neither the scan nor the subject is there.
    MissingPage { page: i64 },
    /// The page is not in the subject or in the individual solution.
    MissingSourcePage { page: i64 },
    /// The page is left out.
    UnreadableScan { file: PathBuf, reason: String },
    /// The text for the score of a question needs more of Perl.
    UnsupportedText { text: String, reason: String },
    /// The individual solution was not made.
    MissingSolution,
    /// The subject has no area for the name: nothing is hidden on an anonymous
    /// sheet.
    NothingHidden,
    /// The scan is not located: what is hidden on an anonymous sheet may not be
    /// at the right place. The sheet is not written, unless this is asked for.
    UnlocatedPage { page: i64 },
    /// A former file of a sheet that is not located is still there: the name may
    /// be visible.
    UnsafeFile { file: PathBuf },
    /// There is no scan, and the subject has the name of the student. The page
    /// is left out of an anonymous sheet.
    NamedPage { page: i64 },
    /// The pages or the subject changed, but somebody wrote in the anonymous
    /// sheet, which is left as it is.
    ModifiedFile,
    /// The file could not be written. The others are.
    NotWritten { reason: String },
}

/// Pages of a sheet, and where they go.
struct Work<'a> {
    row: &'a Row,
    sheet: (i64, i64),
    pages: Vec<Page>,
}

/// Number of annotated sheets that are already there, and may be replaced.
pub fn existing_sheets(project: &Project) -> Result<usize> {
    files::existing(project)
}

/// Writes the annotated sheets, for all the scanned sheets by default. Those of
/// a subject that was kept are in its own folder.
pub fn annotate(
    project: &Project,
    settings: &Settings,
    annotation: &Annotation,
    sheets: Option<&[(i64, i64)]>,
) -> Result<Annotated> {
    let mut all: Option<Annotated> = None;
    for subject in project.captured_subjects()? {
        let annotated = match annotate_subject(&subject, settings, annotation, sheets) {
            // The other subjects may have some.
            Err(Error::NoSheets) => continue,
            annotated => annotated?,
        };
        match &mut all {
            None => all = Some(annotated),
            Some(all) => {
                all.sheets.extend(annotated.sheets);
                all.problems.extend(annotated.problems);
                all.former_files.extend(annotated.former_files);
                for problem in annotated.topic_problems {
                    if !all.topic_problems.contains(&problem) {
                        all.topic_problems.push(problem);
                    }
                }
            }
        }
    }
    all.ok_or(Error::NoSheets)
}

fn annotate_subject(
    project: &Project,
    settings: &Settings,
    annotation: &Annotation,
    sheets: Option<&[(i64, i64)]>,
) -> Result<Annotated> {
    let settings = Settings {
        absent: false,
        ..settings.clone()
    };
    let marks = Marks::read(project, &settings, false)?;
    let mut rows = plan::scanned(project, &marks)?;
    if let Some(sheets) = sheets {
        rows.retain(|row| row.sheet.is_some_and(|sheet| sheets.contains(&sheet)));
    }
    if rows.is_empty() {
        return Err(Error::NoSheets);
    }

    let subject = subject(project)?;
    let solution = if annotation.solution {
        source(project, "doc_indiv_solution", "DOC-indiv-solution.pdf")?
    } else {
        None
    };
    let drawn = Annotation {
        solution: solution.is_some(),
        ..annotation.clone()
    };
    let reader = Reader::new(project, &drawn, subject.is_some())?;
    let artist = Artist {
        annotation: &drawn,
        paper: reader.paper,
        subject,
        solution,
    };

    let directory = files::directory(project);
    let files = files::Files::annotated(project, &directory, reader.topics.version.clone())?;
    let mut result = Annotated {
        sheets: Vec::new(),
        problems: Vec::new(),
        former_files: Vec::new(),
        topic_problems: reader.topics.problems.clone(),
    };
    let names = if annotation.single_file {
        let name = match (settings.language, sheets.is_some()) {
            (Language::English, false) => "All_students.pdf",
            (Language::English, true) => "Selected_students.pdf",
            (Language::French, false) => "Tous_etudiants.pdf",
            (Language::French, true) => "Etudiants_selectionnes.pdf",
        };
        vec![name.to_owned(); rows.len()]
    } else {
        let has_list = settings.students.list.is_some();
        let names = rows.iter().map(|row| {
            let model = &annotation.file_name;
            texts::file_name(model, row, has_list, annotation.ascii_names)
        });
        let sheets = rows.iter().filter_map(|row| row.sheet);
        files.choose(
            sheets.zip(names).collect(),
            annotation.existing == Existing::Keep,
        )
    };

    let mut works = Vec::new();
    for (row, name) in rows.iter().zip(names) {
        let sheet = row.sheet.unwrap_or_default();
        let file = directory.join(&name);
        let keep = match annotation.existing {
            _ if annotation.single_file => false,
            Existing::Replace => false,
            Existing::Update => files.is_recent(sheet, &name, settings.students.list.as_deref()),
            Existing::Keep => files.is_there(sheet, &name),
        };
        let mut state = State::Unchanged;
        if !keep {
            let mut problems = Vec::new();
            if annotation.solution && !drawn.solution {
                problems.push(ProblemKind::MissingSolution);
            }
            let pages = reader.pages(row, None, &mut problems)?;
            result
                .problems
                .extend(problems.into_iter().map(|kind| Problem {
                    student: sheet.0,
                    copy: sheet.1,
                    kind,
                }));
            state = if pages.is_empty() {
                State::Empty
            } else {
                State::Written
            };
            works.push(Work { row, sheet, pages });
        }
        result.sheets.push(Sheet {
            student: sheet.0,
            copy: sheet.1,
            file,
            state,
        });
    }

    let title = title(project, settings.language);
    if annotation.single_file {
        let file = result.sheets.first().map(|sheet| sheet.file.clone());
        if let Some(file) = file {
            let mut document = artist.document(Some((title, String::new())));
            let mut writer = Writer::new();
            let mut empty = true;
            for work in &works {
                let (pages, problems) = draw_sheet(&artist, work, &mut document, &mut writer)?;
                result.problems.extend(problems);
                empty &= pages == 0;
            }
            if empty {
                result
                    .sheets
                    .iter_mut()
                    .for_each(|s| s.state = State::Empty);
            } else {
                output::write(&file, &finish(document)?)?;
            }
        }
        return Ok(result);
    }

    let about = |row: &Row| Some((title.clone(), description(row)));
    write_files(&artist, files, &works, about, &mut result)?;
    Ok(result)
}

/// Writes the file of each sheet, and registers it.
fn write_files(
    artist: &Artist,
    mut files: files::Files,
    works: &[Work],
    about: impl Fn(&Row) -> Option<(String, String)> + Sync,
    result: &mut Annotated,
) -> Result<()> {
    let targets: std::collections::HashMap<_, _> = result
        .sheets
        .iter()
        .map(|sheet| ((sheet.student, sheet.copy), sheet.file.clone()))
        .collect();
    files.release(&result.sheets)?;
    let written: Vec<_> = works
        .par_iter()
        .map_init(Writer::new, |writer, work| {
            let mut write = || -> Result<_> {
                let mut document = artist.document(about(work.row));
                let (pages, problems) = draw_sheet(artist, work, &mut document, writer)?;
                if pages > 0 {
                    output::write(&targets[&work.sheet], &finish(document)?)?;
                }
                Ok((pages > 0, problems))
            };
            (work.sheet, write())
        })
        .collect();
    let mut failure = None;
    for (sheet, outcome) in written {
        let state = match outcome {
            Ok((has_file, problems)) => {
                result.problems.extend(problems);
                if has_file {
                    State::Written
                } else {
                    State::Empty
                }
            }
            Err(error) => {
                result.problems.push(Problem {
                    student: sheet.0,
                    copy: sheet.1,
                    kind: ProblemKind::NotWritten {
                        reason: error.to_string(),
                    },
                });
                failure.get_or_insert(error);
                State::Failed
            }
        };
        let same = |other: &&mut Sheet| (other.student, other.copy) == sheet;
        if let Some(sheet) = result.sheets.iter_mut().find(same) {
            sheet.state = state;
        }
    }
    // The cause is the same for all of them.
    if let Some(error) = failure
        && result.sheets.iter().all(|s| s.state == State::Failed)
    {
        return Err(error);
    }
    result.former_files = files.store(&result.sheets)?;
    Ok(())
}

/// Adds the pages of a sheet to a document. Returns their number.
fn draw_sheet(
    artist: &Artist,
    work: &Work,
    document: &mut krilla::Document,
    writer: &mut Writer,
) -> Result<(usize, Vec<Problem>)> {
    let mut problems = Vec::new();
    let mut count = 0;
    let mut header = None;
    for page in &work.pages {
        let mut problem = |kind| {
            problems.push(Problem {
                student: work.sheet.0,
                copy: work.sheet.1,
                kind,
            });
        };
        let scan = match &page.background {
            Background::Scan(file, position) => match artist.scan(file, &page.hidden, *position) {
                Ok(scan) => Some(scan),
                Err(reason) => {
                    problem(ProblemKind::UnreadableScan {
                        file: file.clone(),
                        reason,
                    });
                    let own = page.header.as_ref().filter(|header| header.area.is_none());
                    header = own.or(header);
                    continue;
                }
            },
            _ => None,
        };
        match artist.draw(document, page, header.take(), scan.as_ref(), writer) {
            Ok(()) => count += 1,
            Err(Missing::Page(page)) => problem(ProblemKind::MissingSourcePage { page }),
            Err(Missing::Font) => return Err(Error::NoFont),
        }
    }
    Ok((count, problems))
}

fn subject(project: &Project) -> Result<Option<Source>> {
    source(project, "doc_question", "DOC-sujet.pdf")
}

/// Opens a PDF file of the project, if it was made.
fn source(project: &Project, option: &str, default: &str) -> Result<Option<Source>> {
    let path = project.options().text(option);
    let path = path.filter(|path| !path.is_empty()).unwrap_or(default);
    let path = project.shortcuts().resolve(path);
    Source::open(&path).map_err(|reason| Error::Read { path, reason })
}

fn finish(document: krilla::Document) -> Result<Vec<u8>> {
    let bytes = document.finish();
    bytes.map_err(|error| Error::Pdf(error.to_string()))
}

fn title(project: &Project, language: Language) -> String {
    let title = match language {
        Language::English => "Annotated paper",
        Language::French => "Copie annotée",
    };
    match project.options().text("code_examen") {
        None | Some("") => title.into(),
        Some(code) => format!("{code} - {title}"),
    }
}

fn description(row: &Row) -> String {
    let version = match row.version {
        Some(version) if version > 1 => format!(" v{version}"),
        _ => String::new(),
    };
    format!("[{}] {}{version}", row.column("student.copy"), row.name)
}

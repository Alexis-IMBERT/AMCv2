//! What the window asks to the core. Each call opens the project again: AMC or
//! the command line may have changed it.

use std::{
    collections::HashMap,
    io::Cursor,
    path::{Path, PathBuf},
};

use amc_omr::{Page, PageBoxes, ReadPages, SheetPage, Thresholds};
use amc_project::{Preferences, Project, Status, Summary, Upgraded};
use image::{DynamicImage, codecs::jpeg::JpegEncoder};
use serde::{Deserialize, Serialize};
use tauri::ipc::{Channel, Response};

/// The window shows the text of the errors.
pub type Result<T> = std::result::Result<T, String>;

/// Resolution of the pages of the subject.
const DENSITY: f64 = 150.0;
const JPEG_QUALITY: u8 = 85;

#[derive(Serialize)]
pub struct Overview {
    name: String,
    /// Number of the subject, if it was kept after another one was made.
    kept: Option<String>,
    directory: PathBuf,
    summary: Summary,
    /// Whether the databases must be upgraded before anything else.
    outdated: bool,
    /// Annotated sheets that exist, and those that were sent by email.
    annotated: usize,
    sent: i64,
}

#[derive(Serialize)]
pub struct Reading {
    #[serde(flatten)]
    read: ReadPages,
    /// Pages above one of these limits should be looked at.
    sensitivity_limit: f64,
    error_limit: f64,
}

#[derive(Serialize)]
pub struct SheetMark {
    #[serde(flatten)]
    mark: amc_scoring::Mark,
    name: Option<String>,
}

#[derive(Serialize)]
pub struct Marks {
    marks: Vec<SheetMark>,
    /// Whether they must be computed again: something changed since.
    outdated: bool,
    /// Why this is not known.
    check_error: Option<String>,
    /// Why the names of the students are unknown.
    names_error: Option<String>,
}

pub fn text(error: impl std::fmt::Display + std::fmt::Debug) -> String {
    let message = error.to_string();
    crate::feedback::remember(&error, &message);
    message
}

pub fn open(project: &Path) -> Result<Project> {
    let project = Project::open(project).map_err(text)?;
    Ok(match Preferences::of_user(None).map_err(text)? {
        Some(preferences) => project.with_preferences(preferences),
        None => project,
    })
}

fn thresholds(project: &Project) -> Result<Thresholds> {
    let settings = amc_scoring::Settings::from_options(project.options()).map_err(text)?;
    Ok(Thresholds {
        low: settings.threshold,
        high: settings.threshold_up,
    })
}

fn sheet_page(student: i64, page: i64, copy: i64) -> SheetPage {
    SheetPage {
        page: Page { student, page },
        copy,
    }
}

#[tauri::command(async)]
pub fn overview(project: PathBuf) -> Result<Overview> {
    let project = open(&project)?;
    let mut summary = project.summary().map_err(text)?;
    for version in project.versions().map_err(text)? {
        let kept = version.project.summary().map_err(text)?;
        summary.captured_pages += kept.captured_pages;
        summary.failed_scans += kept.failed_scans;
        summary.associated += kept.associated;
        // Without any scan, the only mark is that of a perfect sheet.
        if kept.captured_pages > 0 {
            summary.marks += kept.marks;
        }
    }
    let directory = project.directory().to_owned();
    // A subject that was kept is in `versions/1`, in the folder of its exam.
    let versions = directory.parent().filter(|path| path.ends_with("versions"));
    let exam = versions.and_then(Path::parent).unwrap_or(&directory);
    let name = |path: &Path| {
        let name = path.file_name().unwrap_or(path.as_os_str());
        name.to_string_lossy().into_owned()
    };
    let outdated = summary.modules.iter().any(|m| m.status == Status::Older);
    let (annotated, sent) = if outdated {
        (0, 0)
    } else {
        let annotated = amc_report::existing_sheets(&project).map_err(text)?;
        (annotated, amc_report::sent_sheets(&project).map_err(text)?)
    };
    Ok(Overview {
        name: name(exam),
        kept: versions.map(|_| name(&directory)),
        outdated,
        annotated,
        sent,
        directory,
        summary,
    })
}

/// Examples that can start a project.
#[tauri::command(async)]
pub fn models() -> Vec<amc_latex::Model> {
    amc_latex::models()
}

/// Folder where AMC makes the projects of this user, if there is one.
#[tauri::command(async)]
pub fn projects_folder() -> Option<PathBuf> {
    let preferences = Preferences::of_user(None).ok()??;
    let folder = PathBuf::from(preferences.options().text("rep_projets")?);
    folder.is_dir().then_some(folder)
}

/// Makes a project in a new folder, from an example or from a file. Returns its
/// folder.
#[tauri::command(async)]
pub fn create_project(
    folder: PathBuf,
    name: &str,
    model: Option<&str>,
    file: Option<PathBuf>,
) -> std::result::Result<PathBuf, Failure> {
    let origin = match (model, &file) {
        (Some(model), _) => amc_latex::Origin::Model(model),
        (None, Some(file)) => amc_latex::Origin::File(file),
        (None, None) => return Err("choose an example or a file".to_owned().into()),
    };
    let name = name.trim();
    if !amc_latex::is_portable(name) {
        return Err(amc_latex::Error::InvalidName(name.into()).into());
    }
    let project = amc_latex::create(&folder.join(name), origin)?;
    Ok(project.directory().to_owned())
}

#[tauri::command(async)]
pub fn upgrade(project: PathBuf) -> Result<Vec<Upgraded>> {
    open(&project)?.upgrade().map_err(text)
}

#[tauri::command(async)]
pub fn read_pages(project: PathBuf) -> Result<Reading> {
    let project = open(&project)?;
    let limit = |name, default| {
        let value = project.options().text(name);
        let value = value.and_then(|value| value.replace(',', ".").parse().ok());
        value.unwrap_or(default)
    };
    Ok(Reading {
        read: amc_omr::read_pages(&project, thresholds(&project)?).map_err(text)?,
        sensitivity_limit: limit("seuil_sens", 8.0),
        error_limit: limit("seuil_eqm", 3.0),
    })
}

#[tauri::command(async)]
pub fn page_boxes(project: PathBuf, student: i64, page: i64, copy: i64) -> Result<PageBoxes> {
    let project = open(&project)?;
    let page = sheet_page(student, page, copy);
    amc_omr::page_boxes(&project, page, thresholds(&project)?).map_err(text)
}

/// Scan of a page or, if there is none, page of the subject, as a JPEG file.
#[tauri::command(async)]
pub fn page_image(project: PathBuf, student: i64, page: i64, copy: i64) -> Result<Response> {
    let project = open(&project)?;
    let subject = project.subject_of(student).map_err(text)?;
    let page = sheet_page(student, page, copy);
    let boxes = amc_omr::page_boxes(&project, page, thresholds(&project)?).map_err(text)?;
    let image = match boxes.scan {
        Some(scan) => amc_omr::open_scan(&scan)?,
        None => subject_page(&subject, boxes.subject_page)?,
    };
    jpeg(&image).map(Response::new)
}

fn subject_page(project: &Project, number: i64) -> Result<DynamicImage> {
    let settings = amc_latex::Settings::from_project(project).map_err(text)?;
    let subject = settings.document(amc_latex::Document::Subject);
    let subject = subject.ok_or("the project has no subject")?;
    let number = usize::try_from(number).map_err(text)?;
    amc_omr::draw_pdf_page(subject, number, DENSITY)
}

pub fn jpeg(image: &DynamicImage) -> Result<Vec<u8>> {
    let mut file = Cursor::new(Vec::new());
    let encoder = JpegEncoder::new_with_quality(&mut file, JPEG_QUALITY);
    image.to_rgb8().write_with_encoder(encoder).map_err(text)?;
    Ok(file.into_inner())
}

/// Changes a box by hand. The window may show a former state of the others:
/// they stay as they are in the project.
#[tauri::command(async)]
pub fn set_box(
    project: PathBuf,
    student: i64,
    page: i64,
    copy: i64,
    question: i64,
    answer: i64,
    ticked: bool,
) -> Result<()> {
    let project = open(&project)?;
    let page = sheet_page(student, page, copy);
    let thresholds = thresholds(&project)?;
    amc_omr::set_box(&project, page, (question, answer), ticked, thresholds).map_err(text)
}

#[tauri::command(async)]
pub fn undo_ticked(project: PathBuf, student: i64, page: i64, copy: i64) -> Result<()> {
    amc_omr::undo_ticked(&open(&project)?, sheet_page(student, page, copy)).map_err(text)
}

/// Tells that somebody accepted what was read on a page, or not anymore.
#[tauri::command(async)]
pub fn set_verified(
    project: PathBuf,
    student: i64,
    page: i64,
    copy: i64,
    verified: bool,
) -> Result<()> {
    let project = open(&project)?;
    let thresholds = thresholds(&project)?;
    amc_omr::set_verified(
        &project,
        sheet_page(student, page, copy),
        verified,
        thresholds,
    )
    .map_err(text)
}

#[tauri::command(async)]
pub fn marks(project: PathBuf) -> Result<Marks> {
    stored_marks(&open(&project)?)
}

/// Stores the marks. The scoring strategy is first read if it never was.
#[tauri::command(async)]
pub fn compute_marks(project: PathBuf) -> Result<Marks> {
    let project = open(&project)?;
    let settings = amc_scoring::Settings::from_options(project.options()).map_err(text)?;
    for subject in project.captured_subjects().map_err(text)? {
        if !amc_scoring::has_strategy(&subject).map_err(text)? {
            read_strategy(&subject, false)?;
        }
    }
    amc_scoring::mark(&project, &settings).map_err(text)?;
    stored_marks(&project)
}

/// Reads the scoring strategy of the source again, then computes the marks.
#[tauri::command(async)]
pub fn update_strategy(project: PathBuf, renamed: bool) -> Result<Marks> {
    read_strategy(&open(&project)?, renamed)?;
    compute_marks(project)
}

/// Starts of the errors for a source that did not make the sheets, before the name
/// of the one that did, and which may be missing.
const OTHER_SOURCE: &str = "other-source:";
const MISSING_SOURCE: &str = "missing-source:";

/// Runs LaTeX. A source that needs other programs is refused.
fn read_strategy(project: &Project, renamed: bool) -> Result<()> {
    let mut settings = amc_latex::Settings::from_project(project).map_err(text)?;
    settings.renamed = renamed;
    amc_latex::update_strategy(project, &settings, &mut |_| {}).map_err(|error| {
        let message = text(&error);
        match error {
            // The window explains what to do, in its language.
            amc_latex::Error::OtherSource { name } => {
                format!("{OTHER_SOURCE}{}", name.unwrap_or_default())
            }
            amc_latex::Error::MissingOriginal(name) => format!("{MISSING_SOURCE}{name}"),
            _ => message,
        }
    })?;
    Ok(())
}

fn is_outdated(project: &Project, settings: &amc_scoring::Settings) -> amc_scoring::Result<bool> {
    for subject in project.captured_subjects()? {
        if !amc_scoring::has_strategy(&subject)? {
            return Ok(true);
        }
    }
    amc_scoring::is_outdated(project, settings)
}

fn stored_marks(project: &Project) -> Result<Marks> {
    let settings = amc_association::Settings::from_project(project);
    let mut names = HashMap::new();
    let mut names_error = None;
    if settings.list.is_some() {
        match amc_association::associations(project, &settings) {
            Ok(associations) => {
                names.extend(
                    associations
                        .into_iter()
                        .map(|a| ((a.student, a.copy), a.name)),
                );
            }
            Err(error) => names_error = Some(error.to_string()),
        }
    }
    let marks = amc_scoring::marks(project).map_err(text)?;
    let settings = amc_scoring::Settings::from_options(project.options()).map_err(text)?;
    let outdated = match marks.is_empty() {
        true => Ok(false),
        false => is_outdated(project, &settings),
    };
    let (outdated, check_error) = match outdated {
        Ok(outdated) => (outdated, None),
        Err(error) => (false, Some(error.to_string())),
    };
    let with_name = |mark: amc_scoring::Mark| SheetMark {
        name: names.remove(&(mark.student, mark.copy)).flatten(),
        mark,
    };
    Ok(Marks {
        marks: marks.into_iter().map(with_name).collect(),
        outdated,
        check_error,
        names_error,
    })
}

/// Error that the window may solve by asking something.
#[derive(Debug, Serialize)]
pub struct Failure {
    code: Option<&'static str>,
    message: String,
}

impl Failure {
    pub fn new(code: &'static str, error: impl std::fmt::Display) -> Self {
        Self {
            code: Some(code),
            message: error.to_string(),
        }
    }
}

impl From<String> for Failure {
    fn from(message: String) -> Self {
        Self {
            code: None,
            message,
        }
    }
}

impl From<amc_omr::Error> for Failure {
    fn from(error: amc_omr::Error) -> Self {
        let message = text(&error);
        let code = match error {
            amc_omr::Error::PhotocopyUnknown => Some("photocopies"),
            _ => None,
        };
        Self { code, message }
    }
}

impl From<amc_latex::Error> for Failure {
    fn from(error: amc_latex::Error) -> Self {
        let message = text(&error);
        let code = match error {
            amc_latex::Error::CommandNotAllowed(_) => Some("commands"),
            amc_latex::Error::AlreadyCaptured => Some("captured"),
            amc_latex::Error::SameSubject(_) => Some("same"),
            amc_latex::Error::AlreadyThere(_) => Some("there"),
            amc_latex::Error::InvalidName(_) => Some("name"),
            amc_latex::Error::LargeArchive(_) => Some("large"),
            amc_latex::Error::Archive { .. } => Some("archive"),
            amc_latex::Error::SeveralSources(_) => Some("several"),
            amc_latex::Error::NoSource => Some("source"),
            amc_latex::Error::SourceChanged => Some("changed"),
            _ => None,
        };
        Self { code, message }
    }
}

#[derive(Serialize)]
pub struct Imported {
    read: usize,
    replaced: usize,
    /// Pages of the subjects that were kept, among those that were read.
    kept: usize,
    unrecognized: usize,
    /// Files, or pages, that were left out, and why.
    problems: Vec<String>,
}

/// Reads scans or forms. The files themselves do not change. `photocopied`
/// tells whether several students have the same sheet, if it is not known yet.
#[tauri::command(async)]
pub fn import_scans(
    project: PathBuf,
    files: Vec<PathBuf>,
    photocopied: Option<bool>,
) -> std::result::Result<Imported, Failure> {
    let project = open(&project)?;
    let mut settings = amc_omr::Settings::from_options(project.options())?;
    settings.photocopied = photocopied.or(settings.photocopied);
    let import = amc_omr::import(&project, &settings, &files)?;
    let mut imported = Imported {
        read: 0,
        replaced: 0,
        kept: 0,
        unrecognized: 0,
        problems: Vec::new(),
    };
    for reading in &import.readings {
        match &reading.outcome {
            amc_omr::Outcome::Read(read) => {
                imported.read += 1;
                imported.replaced += usize::from(read.replaced);
                imported.kept += usize::from(reading.kept_subject.is_some());
            }
            amc_omr::Outcome::Failed(problem) => {
                imported.unrecognized += 1;
                // The scans that are not recognized are shown, but not why.
                if let amc_omr::Problem::SeveralSubjects { .. } = problem {
                    imported.problems.push(problem.to_string());
                }
            }
        }
    }
    for file in &import.files {
        imported.read += file.form.len();
        imported.replaced += file.form.iter().filter(|page| page.replaced).count();
        let kept = file.form.iter().filter(|page| page.kept_subject.is_some());
        imported.kept += kept.count();
        let name = file.file.file_name().unwrap_or(file.file.as_os_str());
        let name = name.to_string_lossy();
        imported
            .problems
            .extend(file.problems.iter().map(|problem| {
                let page = problem.page.map(|page| format!(" ({page})"));
                format!("{name}{}: {}", page.unwrap_or_default(), problem.message)
            }));
    }
    Ok(imported)
}

/// Source of the project and documents made from it.
#[derive(Serialize)]
pub struct Subject {
    source: PathBuf,
    /// Whether it is written in Typst.
    typst: bool,
    /// Names of the other files that could be the source.
    others: Vec<String>,
    sheets: u32,
    documents: Vec<Document>,
    /// Whether the source changed since the subject was made.
    outdated: bool,
    /// Letters that are not printed, because the fonts do not have them.
    missing_letters: Vec<String>,
    /// Subjects that were replaced, and can still be marked.
    kept: Vec<KeptSubject>,
}

#[derive(Serialize)]
pub struct KeptSubject {
    number: u32,
    directory: PathBuf,
    first_sheet: i64,
    last_sheet: i64,
}

/// What to do with a subject when another one is made.
#[derive(Clone, Copy, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Previous {
    Keep,
    Replace,
}

#[derive(Serialize)]
pub struct Document {
    kind: amc_latex::Document,
    exists: bool,
}

const DOCUMENTS: [amc_latex::Document; 4] = [
    amc_latex::Document::Subject,
    amc_latex::Document::Solution,
    amc_latex::Document::IndividualSolution,
    amc_latex::Document::Catalog,
];

#[tauri::command(async)]
pub fn subject(project: PathBuf) -> Result<Subject> {
    let project = open(&project)?;
    let settings = amc_latex::Settings::from_project(&project).map_err(text)?;
    let mut kept = Vec::new();
    for version in project.versions().map_err(text)? {
        let (first_sheet, last_sheet) = amc_latex::sheet_numbers(&version.project).map_err(text)?;
        kept.push(KeptSubject {
            number: version.number,
            directory: version.project.directory().to_owned(),
            first_sheet,
            last_sheet,
        });
    }
    let time = |path: &Path| path.metadata().and_then(|file| file.modified()).ok();
    let made = settings
        .document(amc_latex::Document::Subject)
        .and_then(time);
    let documents = DOCUMENTS.map(|kind| Document {
        kind,
        exists: settings.document(kind).is_some_and(Path::is_file),
    });
    Ok(Subject {
        documents: documents.into(),
        outdated: made.is_some_and(|made| time(&settings.source).is_some_and(|time| time > made))
            || amc_latex::is_other_source(&project, &settings).map_err(text)?,
        typst: settings.is_typst(),
        others: amc_latex::other_sources(&project, &settings).map_err(text)?,
        missing_letters: amc_latex::missing_letters(&project).map_err(text)?,
        sheets: settings.sheets,
        source: settings.source,
        kept,
    })
}

#[derive(Serialize)]
pub struct Prepared {
    subject: Subject,
    /// Why the scoring strategy could not be read. The documents are there.
    strategy_error: Option<String>,
}

/// Makes the documents, reads the scoring strategy, and sends each line of
/// LaTeX to the window. If there is a subject, `previous` must tell what to do
/// with it.
#[tauri::command(async)]
pub fn prepare(
    project: PathBuf,
    allow_commands: bool,
    previous: Option<Previous>,
    log: Channel<String>,
) -> std::result::Result<Prepared, Failure> {
    let opened = open(&project)?;
    let mut settings = amc_latex::Settings::from_project(&opened)?;
    settings.allow_commands = allow_commands;
    settings.erase_captures = matches!(previous, Some(Previous::Replace));
    settings.keep_previous = matches!(previous, Some(Previous::Keep));
    let summary = opened.summary().map_err(text)?;
    if previous.is_none()
        && summary.captured_pages + summary.failed_scans == 0
        && summary.sheets > 0
    {
        return Err(Failure {
            code: Some("previous"),
            message: "there is already a subject".to_owned(),
        });
    }
    let mut send = |line: &str| {
        // The window may be closed.
        let _ = log.send(line.to_owned());
    };
    amc_latex::prepare(&opened, &settings, &mut send)?;
    let strategy = amc_latex::update_strategy(&opened, &settings, &mut send);
    Ok(Prepared {
        subject: subject(project)?,
        strategy_error: strategy.err().map(text),
    })
}

/// A source in Typst made from that of the project.
#[derive(Serialize)]
pub struct Converted {
    /// Name of the new file, in the folder of the original one.
    name: String,
    /// What must be read again.
    notes: Vec<amc_latex::Note>,
    subject: Subject,
}

/// Translates the source to Typst. The project keeps the original one.
#[tauri::command(async)]
pub fn convert_source(
    project: PathBuf,
    allow_commands: bool,
    log: Channel<String>,
) -> std::result::Result<Converted, Failure> {
    let opened = open(&project)?;
    let mut settings = amc_latex::Settings::from_project(&opened)?;
    settings.allow_commands = allow_commands;
    let mut send = |line: &str| {
        // The window may be closed.
        let _ = log.send(line.to_owned());
    };
    let converted = amc_latex::convert(&opened, &settings, &mut send)?;
    let name = converted.source.file_name().unwrap_or_default();
    Ok(Converted {
        name: name.to_string_lossy().into_owned(),
        notes: converted.notes,
        subject: subject(project)?,
    })
}

/// Makes another file of the project its source. Nothing else changes.
#[tauri::command(async)]
pub fn use_source(project: PathBuf, name: &str) -> Result<Subject> {
    let mut opened = open(&project)?;
    amc_latex::use_source(&mut opened, name).map_err(text)?;
    subject(project)
}

/// Opens a document, or the source if none is given, with the usual program of
/// the system.
#[tauri::command(async)]
pub fn open_document(project: PathBuf, document: Option<usize>) -> Result<()> {
    let project = open(&project)?;
    let settings = amc_latex::Settings::from_project(&project).map_err(text)?;
    let Some(index) = document else {
        return open_file(&settings.source, &["tex", "txt", "typ"]);
    };
    let kind = DOCUMENTS.get(index).ok_or("unknown document")?;
    let path = settings.document(*kind);
    let path = path.ok_or("the project has no such document")?;
    open_file(path, &["pdf"])
}

pub fn open_file(path: &Path, extensions: &[&str]) -> Result<()> {
    tauri_plugin_opener::open_path(checked(path, extensions)?, None::<&str>).map_err(text)
}

/// The project, which can come from somebody else, chooses the path: it must
/// not start a program. A link can have another extension than its file, so the
/// file itself is checked and opened.
fn checked(path: &Path, extensions: &[&str]) -> Result<PathBuf> {
    let refused = || format!("{} cannot be opened", path.display());
    let file = dunce::canonicalize(path).map_err(|_| refused())?;
    let extension = file.extension().unwrap_or_default().to_ascii_lowercase();
    let known = extensions.iter().any(|allowed| extension == *allowed);
    if file.is_file() && known {
        Ok(file)
    } else {
        Err(refused())
    }
}

#[cfg(test)]
mod tests {
    use super::checked;

    #[test]
    fn opens_only_documents() {
        let folder = tempfile::tempdir().unwrap();
        let project = folder.path().join("exam");
        std::fs::create_dir(&project).unwrap();
        for file in ["exam/a.PDF", "exam/run.command", "other.pdf"] {
            std::fs::write(folder.path().join(file), "").unwrap();
        }
        let check = |name: &str| checked(&project.join(name), &["pdf"]);
        assert!(check("a.PDF").is_ok());
        assert!(check("run.command").is_err());
        assert!(check("missing.pdf").is_err());
        // AMC lets the documents be anywhere.
        assert!(check("../other.pdf").is_ok());
        #[cfg(unix)]
        for (target, link) in [("run.command", "b.pdf"), ("a.PDF", "c.pdf")] {
            std::os::unix::fs::symlink(target, project.join(link)).unwrap();
            assert_eq!(check(link).is_ok(), link == "c.pdf", "{link}");
        }
    }
}

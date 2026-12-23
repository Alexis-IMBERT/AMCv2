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
use serde::Serialize;
use tauri::ipc::Response;

/// The window shows the text of the errors.
type Result<T> = std::result::Result<T, String>;

/// Resolution of the pages of the subject.
const DENSITY: f64 = 150.0;
const JPEG_QUALITY: u8 = 85;

#[derive(Serialize)]
pub struct Overview {
    name: String,
    directory: PathBuf,
    summary: Summary,
    /// Whether the databases must be upgraded before anything else.
    outdated: bool,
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
    /// Why the names of the students are unknown.
    names_error: Option<String>,
}

fn text(error: impl std::fmt::Display) -> String {
    error.to_string()
}

fn open(project: &Path) -> Result<Project> {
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
    let summary = project.summary().map_err(text)?;
    let directory = project.directory().to_owned();
    let name = directory.file_name().unwrap_or(directory.as_os_str());
    Ok(Overview {
        name: name.to_string_lossy().into_owned(),
        outdated: summary.modules.iter().any(|m| m.status == Status::Older),
        directory,
        summary,
    })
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
    let page = sheet_page(student, page, copy);
    let boxes = amc_omr::page_boxes(&project, page, thresholds(&project)?).map_err(text)?;
    let image = match boxes.scan {
        Some(scan) => amc_omr::open_scan(&scan)?,
        None => subject_page(&project, boxes.subject_page)?,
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

fn jpeg(image: &DynamicImage) -> Result<Vec<u8>> {
    let mut file = Cursor::new(Vec::new());
    let encoder = JpegEncoder::new_with_quality(&mut file, JPEG_QUALITY);
    image.to_rgb8().write_with_encoder(encoder).map_err(text)?;
    Ok(file.into_inner())
}

#[tauri::command(async)]
pub fn set_ticked(
    project: PathBuf,
    student: i64,
    page: i64,
    copy: i64,
    ticked: Vec<(i64, i64)>,
) -> Result<()> {
    let page = sheet_page(student, page, copy);
    amc_omr::set_ticked(&open(&project)?, page, &ticked).map_err(text)
}

#[tauri::command(async)]
pub fn undo_ticked(project: PathBuf, student: i64, page: i64, copy: i64) -> Result<()> {
    amc_omr::undo_ticked(&open(&project)?, sheet_page(student, page, copy)).map_err(text)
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
    let mut report = amc_scoring::mark(&project, &settings);
    if matches!(report, Err(amc_scoring::Error::NoStrategy)) {
        read_strategy(&project)?;
        report = amc_scoring::mark(&project, &settings);
    }
    report.map_err(text)?;
    stored_marks(&project)
}

/// Reads the scoring strategy of the source again, then computes the marks.
#[tauri::command(async)]
pub fn update_strategy(project: PathBuf) -> Result<Marks> {
    read_strategy(&open(&project)?)?;
    compute_marks(project)
}

/// Runs LaTeX. A source that needs other programs is refused.
fn read_strategy(project: &Project) -> Result<()> {
    let settings = amc_latex::Settings::from_project(project).map_err(text)?;
    amc_latex::update_strategy(project, &settings, &mut |_| {}).map_err(text)?;
    Ok(())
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
        false => amc_scoring::is_outdated(project, &settings),
    };
    let with_name = |mark: amc_scoring::Mark| SheetMark {
        name: names.remove(&(mark.student, mark.copy)).flatten(),
        mark,
    };
    Ok(Marks {
        marks: marks.into_iter().map(with_name).collect(),
        outdated: match outdated {
            Err(amc_scoring::Error::NoStrategy) => true,
            // The reason is shown when the marks are computed.
            outdated => outdated.unwrap_or(false),
        },
        names_error,
    })
}

//! Files made from the marks.

use std::path::{Path, PathBuf};

use amc_project::Project;
use amc_report::{Annotated, Annotation, Language, Report, Settings};

use crate::commands::{Result, open, open_file, text};

pub fn settings(project: &Project, language: &str) -> Result<Settings> {
    let mut settings = Settings::from_project(project).map_err(text)?;
    settings.language = self::language(language);
    Ok(settings)
}

pub fn language(name: &str) -> Language {
    match name {
        "fr" => Language::French,
        _ => Language::English,
    }
}

/// Whether the project adds the students without a sheet to the exports.
#[tauri::command(async)]
pub fn exports_absent(project: PathBuf) -> Result<bool> {
    let settings = Settings::from_project(&open(&project)?).map_err(text)?;
    Ok(settings.absent)
}

/// Writes the marks with the options of the project. `absent` adds the students
/// without a sheet.
#[tauri::command(async)]
pub fn export(project: PathBuf, format: &str, absent: bool, language: &str) -> Result<Report> {
    let project = open(&project)?;
    let mut settings = settings(&project, language)?;
    settings.absent = absent;
    let export = match format {
        "ods" => amc_report::export_ods,
        "csv" => amc_report::export_csv,
        "pdf" => amc_report::export_list,
        _ => return Err(format!("unknown format {format:?}")),
    };
    export(&project, &settings, None).map_err(text)
}

/// Number of annotated sheets that are there, and may be replaced.
#[tauri::command(async)]
pub fn annotated_count(project: PathBuf) -> Result<usize> {
    amc_report::existing_sheets(&open(&project)?).map_err(text)
}

/// Writes the sheets with their scores, with the options of the project.
#[tauri::command(async)]
pub fn annotate(project: PathBuf, language: &str) -> Result<Annotated> {
    let project = open(&project)?;
    let settings = settings(&project, language)?;
    let annotation = Annotation::from_project(&project, settings.language).map_err(text)?;
    amc_report::annotate(&project, &settings, &annotation, None).map_err(text)
}

/// Opens a file with the usual program of the system.
#[tauri::command(async)]
pub fn open_result(file: &Path) -> Result<()> {
    open_file(file, &["ods", "csv", "pdf", "txt"])
}

/// Shows a file in its folder.
#[tauri::command(async)]
pub fn show_result(file: &Path) -> Result<()> {
    tauri_plugin_opener::reveal_item_in_dir(file).map_err(text)
}

//! Import of any file that holds answers: scans of several pages, in any
//! direction, and forms.

use std::{
    collections::{HashMap, HashSet},
    fs,
    path::{Path, PathBuf},
    process::Command,
};

use amc_project::Project;
use image::{DynamicImage, ImageFormat};
use rayon::prelude::*;
use serde::Serialize;

use crate::{
    Error, FormPage, Outcome, Page, Problem, Reading, Result, Settings, capture, forms,
    layout::{Layout, Orientation},
    pdf::{self, PageImage},
    read::identify_among,
    scan,
    store::Store,
    tiff_file,
};

/// What was found in files.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Import {
    pub files: Vec<ImportedFile>,
    /// Result for each scan, in the order of the files.
    pub readings: Vec<Reading>,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct ImportedFile {
    pub file: PathBuf,
    /// Pages read from a form. If there are some, the file is not a scan.
    pub form: Vec<FormPage>,
    /// Images of the pages, in the project.
    pub scans: Vec<PathBuf>,
    pub problems: Vec<ImportProblem>,
}

/// Why a file, or a page, was left out.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct ImportProblem {
    /// Number of the page, from 1, or `None` for the whole file.
    pub page: Option<usize>,
    pub message: String,
}

/// A subject of the project: the current one, or one that was kept when another
/// one was made.
struct Subject<'a> {
    /// `None` for the current one.
    kept: Option<u32>,
    project: &'a Project,
    store: Store<'a>,
    settings: Settings,
}

impl<'a> Subject<'a> {
    fn new(kept: Option<u32>, project: &'a Project, settings: &Settings) -> Result<Self> {
        Ok(Self {
            kept,
            project,
            store: Store::open(project)?,
            settings: settings.clone(),
        })
    }

    fn scans_directory(&self) -> PathBuf {
        self.project.directory().join("scans")
    }
}

/// Reads the answers of any files: images, PDF, PostScript, forms.
///
/// Pages are copied to the folder `scans` of the project, one image for each,
/// then read: the files themselves do not change. Copies that are not used, such
/// as blank pages between photocopies, are deleted at the end.
///
/// The number of a sheet tells its subject: pages of a subject that was kept are
/// stored with it.
pub fn import(project: &Project, settings: &Settings, files: &[PathBuf]) -> Result<Import> {
    let files = unique(files);
    let versions = project.versions()?;
    let mut subjects = vec![Subject::new(None, project, settings)?];
    let photocopied = subjects[0].store.is_photocopied(settings)?;
    subjects[0].settings.photocopied = Some(photocopied);
    for version in &versions {
        let mut subject = Subject::new(Some(version.number), &version.project, settings)?;
        let known = match subject.store.is_photocopied(settings) {
            Err(Error::PhotocopyUnknown) => photocopied,
            known => known?,
        };
        subject.settings.photocopied = Some(known);
        subjects.push(subject);
    }
    let shared = shared_pages(&subjects)?;
    let mut imported = Vec::new();
    let mut remaining = Vec::new();
    // Forms are stored one after the other, so that copies are numbered in the
    // order of the files.
    for (index, file) in files.into_iter().enumerate() {
        let mut result = ImportedFile {
            file,
            form: Vec::new(),
            scans: Vec::new(),
            problems: Vec::new(),
        };
        let mut problem = |message| {
            result.problems.push(ImportProblem {
                page: None,
                message,
            });
        };
        match Source::open(&result.file, settings) {
            Ok(source) => {
                if let Source::Pdf(pdf) = &source {
                    let sheets = forms::sheets(pdf);
                    if let Some(page) = shared.iter().find(|page| sheets.contains(&page.student)) {
                        problem(Problem::SeveralSubjects { page: *page }.to_string());
                    } else {
                        for subject in &mut subjects {
                            let photocopied = subject.settings.photocopied == Some(true);
                            let store = &mut subject.store;
                            let pages = forms::read(pdf, subject.project, store, photocopied)?;
                            result.form.extend(pages.into_iter().map(|page| FormPage {
                                kept_subject: subject.kept,
                                ..page
                            }));
                        }
                    }
                }
                if result.form.is_empty() && result.problems.is_empty() {
                    // The content is read again later: it may be large.
                    remaining.push(index);
                }
            }
            Err(message) => problem(message),
        }
        imported.push(result);
    }

    let copier = Copier {
        directory: subjects[0].scans_directory(),
        orientation: orientation(&subjects)?,
        settings,
    };
    if !remaining.is_empty() {
        fs::create_dir_all(&copier.directory).map_err(write_error(&copier.directory))?;
    }
    let copies = remaining
        .par_iter()
        .map(|index| copier.copy(index + 1, &imported[*index].file))
        .collect::<Vec<_>>();
    // Everything that was written is known here, even after an error.
    let mut failure = None;
    for (index, copies) in remaining.into_iter().zip(copies) {
        for (page, copy) in copies {
            match copy {
                Ok(scan) => imported[index].scans.push(scan),
                Err(Failure::Read(message)) => {
                    imported[index]
                        .problems
                        .push(ImportProblem { page, message });
                }
                Err(Failure::Write(error)) => failure = Some(error),
            }
        }
    }
    let readings = match failure {
        Some(error) => Err(error),
        None => read_all(&mut subjects, &shared, &mut imported),
    };
    // Pages that were read are kept, even if a later scan replaces them.
    let read: HashSet<&Path> = readings
        .iter()
        .flatten()
        .filter(|reading| matches!(reading.outcome, Outcome::Read(_)))
        .map(|reading| reading.scan.as_path())
        .collect();
    for scan in imported.iter().flat_map(|file| &file.scans) {
        let mut used = read.contains(scan.as_path());
        for subject in &subjects {
            used = used || subject.store.uses(scan)?;
        }
        if !used {
            fs::remove_file(scan).map_err(write_error(scan))?;
        }
    }
    Ok(Import {
        files: imported,
        readings: readings?,
    })
}

/// Pages that have the same code in several subjects. This only happens if a
/// subject was made by AMC, which always starts with the same number.
fn shared_pages(subjects: &[Subject]) -> Result<HashSet<Page>> {
    let mut shared = HashSet::new();
    if subjects.len() > 1 {
        let mut seen = HashSet::new();
        for subject in subjects {
            let codes = Layout::codes(subject.project)?;
            let again = codes.iter().filter(|code| !seen.insert(**code));
            shared.extend(again.map(|(page, _)| *page));
        }
    }
    Ok(shared)
}

/// Direction of the pages, if it is the same in all the subjects.
fn orientation(subjects: &[Subject]) -> Result<Option<Orientation>> {
    let mut orientations = subjects.iter().map(|s| Layout::orientation(s.project));
    let first = orientations.next().transpose()?.flatten();
    for other in orientations {
        if other? != first {
            return Ok(None);
        }
    }
    Ok(first)
}

/// Reads each scan with its subject.
fn read_all(
    subjects: &mut [Subject],
    shared: &HashSet<Page>,
    imported: &mut [ImportedFile],
) -> Result<Vec<Reading>> {
    let scans: Vec<_> = imported.iter().flat_map(|f| f.scans.clone()).collect();
    if scans.is_empty() {
        return Ok(Vec::new());
    }
    if subjects.len() == 1 {
        return capture(subjects[0].project, &subjects[0].settings, &scans);
    }
    let layouts = subjects.iter().map(|subject| Layout::open(subject.project));
    let layouts = layouts.collect::<Result<Vec<_>>>()?;
    let settings = subjects[0].settings.clone();
    let pages = scans
        .par_iter()
        .map(|scan| identify_among(scan, &layouts, &settings))
        .collect::<Result<Vec<_>>>()?;

    let mut sorted = vec![Vec::new(); subjects.len()];
    let mut readings: HashMap<PathBuf, Reading> = HashMap::new();
    let files = imported.iter_mut().flat_map(|file| &mut file.scans);
    for (scan, pages) in files.zip(&pages) {
        let found: Vec<_> = (0..)
            .zip(pages)
            .filter(|(_, page)| page.is_some())
            .collect();
        let several = found.iter().find_map(|(_, page)| {
            let page = page.filter(|page| found.len() > 1 || shared.contains(page))?;
            Some(Problem::SeveralSubjects { page })
        });
        if let Some(problem) = several {
            subjects[0].store.write(|writer| {
                writer.failed(scan)?;
                writer.changed()
            })?;
            let reading = Reading {
                scan: scan.clone(),
                kept_subject: None,
                outcome: Outcome::Failed(problem),
            };
            readings.insert(scan.clone(), reading);
            continue;
        }
        // The current subject tells why a page is not recognized.
        let index = found.first().map_or(0, |(index, _)| *index);
        if index > 0 {
            *scan = move_scan(scan, &subjects[index].scans_directory())?;
        }
        sorted[index].push(scan.clone());
    }
    for (subject, scans) in subjects.iter().zip(sorted) {
        if !scans.is_empty() {
            for reading in capture(subject.project, &subject.settings, &scans)? {
                let reading = Reading {
                    kept_subject: subject.kept,
                    ..reading
                };
                readings.insert(reading.scan.clone(), reading);
            }
        }
    }
    let scans = imported.iter().flat_map(|file| &file.scans);
    Ok(scans.filter_map(|scan| readings.remove(scan)).collect())
}

fn move_scan(scan: &Path, directory: &Path) -> Result<PathBuf> {
    fs::create_dir_all(directory).map_err(write_error(directory))?;
    let name = scan.file_name().unwrap_or_default().to_string_lossy();
    let path = reserve(directory, &name)?;
    // Both are in the folder of the project.
    fs::rename(scan, &path).map_err(write_error(&path))?;
    Ok(path)
}

/// Files without those that are given again.
pub(crate) fn unique(files: &[PathBuf]) -> Vec<PathBuf> {
    let mut seen = HashSet::new();
    files
        .iter()
        .filter(|file| seen.insert(fs::canonicalize(file).unwrap_or_else(|_| file.to_path_buf())))
        .map(|file| std::path::absolute(file).unwrap_or_else(|_| file.clone()))
        .collect()
}

enum Source {
    Pdf(hayro::hayro_syntax::Pdf),
    /// TIFF file and the positions of its pages.
    Tiff(Vec<u8>, Vec<u32>),
    Image(Vec<u8>),
}

impl Source {
    fn open(path: &Path, settings: &Settings) -> std::result::Result<Self, String> {
        let mut file = fs::read(path).map_err(|error| error.to_string())?;
        if is_postscript(&file) {
            file = postscript_to_pdf(path)?;
        }
        if pdf::is_pdf(&file) {
            return pdf::open(file, &settings.pdf_password).map(Self::Pdf);
        }
        let pages = tiff_file::pages(&file);
        if pages.len() > 1 {
            return Ok(Self::Tiff(file, pages));
        }
        match scan::size(&file) {
            Ok(_) => Ok(Self::Image(file)),
            Err(message) => Err(message),
        }
    }
}

fn is_postscript(file: &[u8]) -> bool {
    // The second one is for files with a preview.
    file.starts_with(b"%!PS") || file.starts_with(&[0xc5, 0xd0, 0xd3, 0xc6])
}

/// PostScript is a programming language: this needs Ghostscript.
fn postscript_to_pdf(path: &Path) -> std::result::Result<Vec<u8>, String> {
    // Ghostscript takes a relative path that starts with a dash for an option.
    let path = std::path::absolute(path).map_err(|e| e.to_string())?;
    let names = if cfg!(windows) {
        ["gswin64c", "gswin32c"].as_slice()
    } else {
        &["gs"]
    };
    for name in names {
        let output = Command::new(name)
            .args(["-q", "-dSAFER", "-dBATCH", "-dNOPAUSE", "-sDEVICE=pdfwrite"])
            .args(["-sstdout=%stderr", "-sOutputFile=-"])
            .arg(&path)
            .output();
        match output {
            Ok(output) if output.status.success() => return Ok(output.stdout),
            Ok(_) => return Err("Ghostscript cannot read this file".into()),
            Err(_) => {}
        }
    }
    Err("Ghostscript must be installed to read PostScript files".into())
}

enum Failure {
    Read(String),
    Write(Error),
}

/// Number of a page if there are several, and its copy.
type Copy = (Option<usize>, std::result::Result<PathBuf, Failure>);

struct Copier<'a> {
    directory: PathBuf,
    orientation: Option<Orientation>,
    settings: &'a Settings,
}

impl Copier<'_> {
    /// Copies the pages of a file. `index` is the number of the file.
    fn copy(&self, index: usize, path: &Path) -> Vec<Copy> {
        let name = path.file_name().unwrap_or_default().to_string_lossy();
        let name = format!("{index}_{}", simple_name(&name));
        let count;
        let page: &(dyn Fn(usize) -> std::result::Result<PageImage, String> + Sync);
        let from_pdf;
        let from_tiff;
        match Source::open(path, self.settings) {
            Err(message) => return vec![(None, Err(Failure::Read(message)))],
            Ok(Source::Image(file)) => return vec![(None, self.copy_image(&name, file))],
            Ok(Source::Pdf(pdf)) => {
                count = pdf.pages().len();
                let density = self.settings.pdf_density;
                from_pdf = move |i: usize| pdf::page_image(&pdf.pages()[i], density);
                page = &from_pdf;
            }
            Ok(Source::Tiff(file, positions)) => {
                count = positions.len();
                from_tiff = move |i: usize| {
                    scan::decode(&tiff_file::page(&file, positions[i])).map(PageImage::Pixels)
                };
                page = &from_tiff;
            }
        }
        if count == 0 {
            return vec![(None, Err(Failure::Read("the file has no page".into())))];
        }
        let stem = name
            .rsplit_once('.')
            .map_or(name.as_str(), |(stem, _)| stem);
        (0..count)
            .into_par_iter()
            .map(|i| {
                let name = format!("{stem}-{:03}", i + 1);
                let copy = match page(i) {
                    Err(message) => Err(Failure::Read(message)),
                    Ok(PageImage::Jpeg(file)) => self.copy_image(&format!("{name}.jpg"), file),
                    Ok(PageImage::Pixels(image)) => {
                        self.write(&format!("{name}.png"), &self.turn(image), ImageFormat::Png)
                    }
                };
                (Some(i + 1), copy)
            })
            .collect()
    }

    /// Copies an image file of one page, without decoding it if possible.
    fn copy_image(&self, name: &str, file: Vec<u8>) -> std::result::Result<PathBuf, Failure> {
        let (width, height) = scan::size(&file).map_err(Failure::Read)?;
        if !self.must_turn(width, height) {
            let path = reserve(&self.directory, name).map_err(Failure::Write)?;
            return match fs::write(&path, file) {
                Ok(()) => Ok(path),
                Err(error) => Err(abandon(&path, error.into())),
            };
        }
        let format = image::guess_format(&file).unwrap_or(ImageFormat::Png);
        let image = scan::decode(&file).map_err(Failure::Read)?;
        self.write(name, &self.turn(image), format)
    }

    fn must_turn(&self, width: u32, height: u32) -> bool {
        let actual = Orientation::new(height.into(), width.into());
        self.orientation.is_some() && actual.is_some() && self.orientation != actual
    }

    /// Turns a page that is on its side. The marks tell later if it is upside
    /// down.
    fn turn(&self, image: DynamicImage) -> DynamicImage {
        if self.must_turn(image.width(), image.height()) {
            image.rotate90()
        } else {
            image
        }
    }

    fn write(
        &self,
        name: &str,
        image: &DynamicImage,
        format: ImageFormat,
    ) -> std::result::Result<PathBuf, Failure> {
        let path = reserve(&self.directory, name).map_err(Failure::Write)?;
        match scan::write(image, format, &path) {
            Ok(()) => Ok(path),
            Err(error) => Err(abandon(&path, error)),
        }
    }
}

/// Creates an empty file, whose name is not used by previous scans.
fn reserve(directory: &Path, name: &str) -> Result<PathBuf> {
    let (stem, extension) = match name.rsplit_once('.') {
        Some((stem, extension)) => (stem, format!(".{extension}")),
        None => (name, String::new()),
    };
    let mut path = directory.join(name);
    for i in 1.. {
        match fs::File::create_new(&path) {
            Ok(_) => break,
            Err(error) if error.kind() == std::io::ErrorKind::AlreadyExists => {
                path = directory.join(format!("{stem}_{i:04}{extension}"));
            }
            Err(error) => return Err(write_error(&path)(error)),
        }
    }
    Ok(path)
}

/// Deletes an incomplete file.
fn abandon(path: &Path, source: Box<dyn std::error::Error + Send + Sync>) -> Failure {
    // What matters is the first error.
    let _ = fs::remove_file(path);
    Failure::Write(Error::Write {
        path: path.to_owned(),
        source,
    })
}

fn write_error(path: &Path) -> impl FnOnce(std::io::Error) -> Error {
    move |source| Error::Write {
        path: path.to_owned(),
        source: source.into(),
    }
}

/// Name that is valid on all systems, and that AMC accepts.
fn simple_name(name: &str) -> String {
    /// Leaves room for the numbers.
    const MAX_LENGTH: usize = 100;

    let simple: String = name
        .chars()
        .map(|c| match c {
            'a'..='z' | 'A'..='Z' | '0'..='9' | '.' | '-' => c,
            _ => '_',
        })
        .collect();
    simple[simple.len().saturating_sub(MAX_LENGTH)..].to_owned()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn simplifies_names() {
        assert_eq!(simple_name("Contrôle n°1 (a).pdf"), "Contr_le_n_1__a_.pdf");
        let long = simple_name(&format!("{}.pdf", "é".repeat(300)));
        assert!(long.len() == 100 && long.ends_with("_.pdf"));
    }
}

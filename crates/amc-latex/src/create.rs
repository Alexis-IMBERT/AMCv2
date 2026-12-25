//! New projects, from an example, a source file or an archive.

use std::{
    fs::{self, File},
    io::{self, Read},
    path::{Path, PathBuf},
};

use amc_project::Project;
use serde::Serialize;

use crate::{Error, Result, files::read};

/// Folders that AMC makes in its projects.
const FOLDERS: [&str; 6] = [
    "data",
    "scans",
    "exports",
    "cr/zooms",
    "cr/corrections/jpg",
    "cr/corrections/pdf",
];
const OPTIONS: &str = "options.xml";
const EMPTY: &str = "<?xml version=\"1.0\" encoding=\"UTF-8\" standalone=\"yes\"?>\n\
                     <projetAMC>\n</projetAMC>\n";
/// Largest content of an archive: a small file can contain a lot of zeros.
const MAX_SIZE: u64 = 1 << 30;

/// Where the source of a new project comes from.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Origin<'a> {
    /// Identifier of one of the [`models`].
    Model(&'a str),
    /// A LaTeX or AMC-TXT file, or a ZIP archive of all the files of the source,
    /// or of a project. They are copied.
    File(&'a Path),
}

/// An example of AMC, which can be the start of a source.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Model {
    pub id: &'static str,
    /// Code of the language: `en` or `fr`.
    pub language: &'static str,
    pub title: String,
    pub description: String,
}

struct Files {
    id: &'static str,
    description: &'static str,
    files: &'static [(&'static str, &'static [u8])],
}

macro_rules! model {
    ($id:literal, $($file:literal),+) => {
        Files {
            id: $id,
            description: include_str!(concat!("../models/", $id, "/description.xml")),
            files: &[$(($file, include_bytes!(concat!("../models/", $id, "/", $file)))),+],
        }
    };
}

const MODELS: &[Files] = &[
    model!("en/simple", "options.xml", "simple.tex"),
    model!("en/simple-txt", "options.xml", "simple-txt.txt"),
    model!("en/separate", "options.xml", "separate.tex"),
    model!("en/groups", "groups.tex", "options.xml"),
    model!("en/scoring", "options.xml", "scoring.tex"),
    model!("en/topics-latex", "options.xml", "source.tex", "topics.yml"),
    model!(
        "en/Nominative-sheets",
        "Nominative-sheets.tex",
        "list.csv",
        "options.xml"
    ),
    model!(
        "en/Nominative-sheets-separateanswersheet",
        "Nominative-sheets-separateanswers.tex",
        "list.csv",
        "options.xml"
    ),
    model!(
        "en/simple-txt-nominative-sheets",
        "options.xml",
        "simple-txt-nominative-sheets.txt",
        "students.csv"
    ),
    model!("fr/simple", "options.xml", "simple.tex"),
    model!("fr/simple-txt", "options.xml", "simple-txt.txt"),
    model!("fr/ensemble", "ensemble.tex", "options.xml"),
    model!("fr/groupes", "groupes.tex", "options.xml"),
    model!("fr/bareme", "bareme.tex", "options.xml"),
    model!("fr/topics-latex", "options.xml", "source.tex", "topics.yml"),
    model!(
        "fr/Pre-remplies",
        "Preremplies.tex",
        "liste.csv",
        "options.xml"
    ),
    model!(
        "fr/Pre-remplies-ensemble",
        "Preremplies-ensemble.tex",
        "liste.csv",
        "options.xml"
    ),
    model!(
        "fr/simple-txt-copies-preremplies",
        "liste.csv",
        "options.xml",
        "simple-txt-copies-preremplies.txt"
    ),
];

/// Examples that come with AMC.
pub fn models() -> Vec<Model> {
    let models = MODELS.iter().map(|model| {
        let text = |name| {
            let (_, rest) = model.description.split_once(&format!("<{name}>"))?;
            let (text, _) = rest.split_once(&format!("</{name}>"))?;
            Some(text.split_whitespace().collect::<Vec<_>>().join(" "))
        };
        Model {
            id: model.id,
            language: &model.id[..2],
            title: text("title").unwrap_or_default(),
            description: text("text").unwrap_or_default(),
        }
    });
    models.collect()
}

/// Makes a project in a folder that must not exist, or be empty. There is no
/// folder after an error.
pub fn create(directory: &Path, origin: Origin) -> Result<Project> {
    let is_valid = |path: &Path| {
        let name = path.file_name();
        name.is_some_and(|name| name.to_str().is_some_and(is_portable))
    };
    // Windows removes the dots at the end of the absolute path. There is no name
    // in a path such as `.`.
    if directory.file_name().is_some() && !is_valid(directory) {
        return Err(Error::InvalidName(directory.to_owned()));
    }
    let directory = std::path::absolute(directory).map_err(Error::write(directory))?;
    if !is_valid(&directory) {
        return Err(Error::InvalidName(directory));
    }
    match fs::read_dir(&directory).map(|mut entries| entries.next().is_none()) {
        Ok(true) => {}
        Err(error) if error.kind() == io::ErrorKind::NotFound => {}
        Err(error) if directory.is_dir() => return Err(Error::write(directory)(error)),
        _ => return Err(Error::AlreadyThere(directory)),
    }
    let parent = directory.parent().unwrap_or(&directory).to_owned();
    fs::create_dir_all(&parent).map_err(Error::write(&parent))?;
    let new = tempfile::Builder::new()
        .prefix(".amcv2-")
        .tempdir_in(&parent)
        .map_err(Error::write(&parent))?;

    let source = match origin {
        Origin::Model(id) => {
            let model = MODELS.iter().find(|model| model.id == id);
            let model = model.ok_or_else(|| Error::UnknownModel(id.to_owned()))?;
            for (name, content) in model.files {
                let file = new.path().join(name);
                fs::write(&file, content).map_err(Error::write(&file))?;
            }
            None
        }
        Origin::File(file) if has_extension(file, "zip") => {
            extract(file, new.path())?;
            None
        }
        Origin::File(file) => {
            if !["tex", "txt", "typ"].iter().any(|e| has_extension(file, e)) {
                return Err(Error::NotASource(file.to_owned()));
            }
            let name = file.file_name().unwrap_or_default();
            let copy = new.path().join(name);
            fs::copy(file, &copy).map_err(|source| Error::Read {
                path: file.to_owned(),
                source,
            })?;
            Some(PathBuf::from(name))
        }
    };
    let options = new.path().join(OPTIONS);
    if !options.is_file() {
        fs::write(&options, EMPTY).map_err(Error::write(&options))?;
    }
    let mut project = Project::open(new.path())?;
    if !has_source(&project) {
        let source = match source {
            Some(source) => source,
            None => main_source(new.path())?,
        };
        let filter = if has_extension(&source, "txt") {
            "plain"
        } else if has_extension(&source, "typ") {
            "typst"
        } else {
            "latex"
        };
        let source = format!("%PROJET/{}", source.to_string_lossy());
        project.set_options(&[("texsrc", &*source), ("filter", filter)])?;
    }
    for folder in FOLDERS {
        let folder = new.path().join(folder);
        fs::create_dir_all(&folder).map_err(Error::write(&folder))?;
    }

    // Windows does not replace a folder, even an empty one.
    match fs::remove_dir(&directory) {
        Err(error) if error.kind() != io::ErrorKind::NotFound => {
            return Err(Error::write(directory)(error));
        }
        _ => {}
    }
    fs::rename(new.path(), &directory).map_err(Error::write(&directory))?;
    // The folder has another name: there is nothing to remove.
    let _ = new.keep();
    // The other users of the computer may have access to the parent folder.
    share(&directory, &parent);
    Ok(Project::open(&directory)?)
}

/// Whether a folder can have this name on all systems. The project may be
/// shared. Otherwise, a path made with it can be in another folder.
pub fn is_portable(name: &str) -> bool {
    let forbidden = |c: char| c.is_control() || r#"/\:*?"<>|"#.contains(c);
    // Windows keeps these names for devices, whatever the extension is.
    let start = name.split('.').next().unwrap_or_default().trim_end();
    let start = start.to_ascii_uppercase();
    let is_port = |device: &str| {
        let number = start.strip_prefix(device).unwrap_or_default();
        number.len() == 1 && number.bytes().all(|b| b.is_ascii_digit())
    };
    let is_device = matches!(&*start, "CON" | "PRN" | "AUX" | "NUL");
    !name.is_empty()
        && !(is_device || is_port("COM") || is_port("LPT"))
        && !name.contains(forbidden)
        && !name.starts_with('.')
        && !name.ends_with(['.', ' '])
}

fn has_extension(file: &Path, wanted: &str) -> bool {
    let extension = file.extension();
    extension.is_some_and(|extension| extension.eq_ignore_ascii_case(wanted))
}

/// Whether the options, which can come from an archive, give a source that is
/// there. It must be in the project: another one would not move with it.
fn has_source(project: &Project) -> bool {
    let source = project.options().text("texsrc");
    let source = source.filter(|source| !source.is_empty());
    source.is_some_and(|source| {
        let source = project.shortcuts().resolve(source).canonicalize();
        let folder = project.directory().canonicalize();
        matches!((source, folder), (Ok(source), Ok(folder))
            if source.is_file() && source.starts_with(&folder))
    })
}

/// The only LaTeX file that is a whole document, or the only file in Typst with an
/// exam, or the only AMC-TXT file.
fn main_source(directory: &Path) -> Result<PathBuf> {
    let mut latex = Vec::new();
    let mut typst = Vec::new();
    let mut texts = Vec::new();
    for entry in fs::read_dir(directory).map_err(Error::write(directory))? {
        let entry = entry.map_err(Error::write(directory))?;
        let name = PathBuf::from(entry.file_name());
        if has_extension(&name, "tex") {
            let content = read(&entry.path())?;
            let is_code = |line: &str| {
                let code = line.split('%').next().unwrap_or_default();
                code.contains("\\documentclass") || code.contains("\\documentstyle")
            };
            if content.lines().any(is_code) {
                latex.push(name);
            }
        } else if has_extension(&name, "typ") {
            let content = read(&entry.path())?;
            if content.contains("exam.with(") || content.contains("#exam(") {
                typst.push(name);
            }
        } else if has_extension(&name, "txt") {
            texts.push(name);
        }
    }
    let found = [latex, typst, texts]
        .into_iter()
        .find(|found| !found.is_empty());
    let mut sources = found.unwrap_or_default();
    sources.sort();
    match (sources.pop(), sources.is_empty()) {
        (Some(source), true) => Ok(source),
        (None, _) => Err(Error::NoSource),
        (Some(last), false) => {
            sources.push(last);
            Err(Error::SeveralSources(sources))
        }
    }
}

/// Extracts an archive. The folders that contain everything are left out.
fn extract(file: &Path, directory: &Path) -> Result<()> {
    let invalid = |source| Error::Archive {
        path: file.to_owned(),
        source,
    };
    let opened = File::open(file).map_err(|source| Error::Read {
        path: file.to_owned(),
        source,
    })?;
    let mut archive = zip::ZipArchive::new(opened).map_err(invalid)?;
    let mut entries = Vec::new();
    for index in 0..archive.len() {
        let entry = archive.by_index(index).map_err(invalid)?;
        // A name that leads to another folder is left out, like a link and
        // what the systems add.
        let Some(name) = entry.enclosed_name() else {
            continue;
        };
        let hidden = name.iter().any(|part| {
            let part = part.to_string_lossy();
            part.starts_with('.') || part == "__MACOSX"
        });
        if entry.is_file() && !hidden {
            entries.push((index, name));
        }
    }
    let mut root = entries.first().and_then(|(_, name)| name.parent());
    while let Some(folder) = root {
        if entries.iter().all(|(_, name)| name.starts_with(folder)) {
            break;
        }
        root = folder.parent();
    }
    let root = root.unwrap_or(Path::new("")).to_owned();
    let mut left = MAX_SIZE;
    for (index, name) in entries {
        let entry = archive.by_index(index).map_err(invalid)?;
        let target = directory.join(name.strip_prefix(&root).unwrap_or(&name));
        let folder = target.parent().unwrap_or(directory);
        fs::create_dir_all(folder).map_err(Error::write(folder))?;
        // On some systems, `A.txt` would replace `a.txt`.
        let mut output = File::create_new(&target).map_err(Error::write(&target))?;
        let size = io::copy(&mut entry.take(left + 1), &mut output);
        let size = size.map_err(|error| invalid(error.into()))?;
        left = left
            .checked_sub(size)
            .ok_or_else(|| Error::LargeArchive(file.to_owned()))?;
    }
    Ok(())
}

/// Gives a folder the same permissions as another one: a temporary folder is
/// private.
#[cfg(unix)]
fn share(folder: &Path, like: &Path) {
    if let Ok(like) = fs::metadata(like) {
        use std::os::unix::fs::PermissionsExt;
        // Neither the owner of the files nor the sticky bit of `/tmp`.
        let mode = like.permissions().mode() & 0o755 | 0o700;
        let _ = fs::set_permissions(folder, fs::Permissions::from_mode(mode));
    }
}

#[cfg(not(unix))]
fn share(_folder: &Path, _like: &Path) {}

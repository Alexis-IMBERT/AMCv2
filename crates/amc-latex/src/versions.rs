//! Subjects kept when a project gets a new one.
//!
//! The sheets of a subject can only be read and marked with its own positions
//! and strategies. A subject that was handed out is thus kept in the folder
//! `versions/1` of the project, then `versions/2`..., as a complete project that
//! AMC can open.
//!
//! The source has often changed since the subject was made. Its files are
//! copied to `versions/source` when they are compiled, for the time when the
//! subject is kept.

use std::{
    fs, io,
    path::{Component, Path, PathBuf},
};

use amc_project::{Module, Project};
use rusqlite::OptionalExtension;
use serde::Serialize;

use crate::{
    Error, Result, Settings,
    files::{modified, read},
};

/// Files of the source of the current subject, and the positions made from it.
const SOURCE: &str = "source";
const FILES: &str = "files";
const POSITIONS: &str = "positions.xy";
/// Folders of this program that are not copied.
const TEMPORARY: &str = ".amcv2-";

/// The previous subject, kept in the project.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Kept {
    pub directory: PathBuf,
    /// Whether the source of this subject was known. Without it, the sheets can
    /// be read and marked, but the strategies cannot be changed.
    pub has_source: bool,
}

/// Highest number of a sheet in all the subjects kept with the project, or 0.
pub(crate) fn last_kept(project: &Project) -> Result<i64> {
    let mut last = 0;
    for version in project.versions()? {
        last = last.max(sheet_numbers(&version.project)?.1);
    }
    Ok(last)
}

/// First and last number of the sheets of a subject, or 0 without any.
pub fn sheet_numbers(project: &Project) -> Result<(i64, i64)> {
    let db = match project.database(Module::Layout) {
        Err(amc_project::Error::Missing(_)) => return Ok((0, 0)),
        db => db?,
    };
    let sql = "SELECT MIN(student),MAX(student) FROM layout_page";
    let numbers = db.query_row(sql, [], |row| Ok((row.get(0)?, row.get(1)?)));
    let (first, last): (Option<i64>, Option<i64>) = numbers.optional()?.unwrap_or_default();
    Ok((first.unwrap_or(0), last.unwrap_or(0)))
}

/// Remembers the files of the source, `inputs`, that made the current subject.
pub(crate) fn remember_source(
    project: &Project,
    settings: &Settings,
    inputs: &[PathBuf],
) -> Result<()> {
    let versions = project.versions_directory();
    fs::create_dir_all(&versions).map_err(Error::write(&versions))?;
    let new = tempfile::Builder::new()
        .prefix(TEMPORARY)
        .tempdir_in(&versions)
        .map_err(Error::write(&versions))?;
    let files = new.path().join(FILES);
    for input in inputs.iter().chain([&settings.source]) {
        copy_file(input, &files.join(in_version(project, input)))?;
    }
    copy_file(&settings.positions, &new.path().join(POSITIONS))?;
    let current = versions.join(SOURCE);
    match fs::remove_dir_all(&current) {
        Err(error) if error.kind() != io::ErrorKind::NotFound => {
            return Err(Error::write(&current)(error));
        }
        _ => {}
    }
    fs::rename(new.path(), &current).map_err(Error::write(&current))?;
    // The folder has another name: there is nothing to remove.
    let _ = new.keep();
    Ok(())
}

/// Copies the current subject, with its scans and its marks, to a new version.
pub(crate) fn store(project: &Project, settings: &Settings) -> Result<Kept> {
    let versions = project.versions_directory();
    fs::create_dir_all(&versions).map_err(Error::write(&versions))?;
    let last = project.versions()?.last().map_or(0, |last| last.number);
    let target = versions.join((last + 1).to_string());
    let new = tempfile::Builder::new()
        .prefix(TEMPORARY)
        .tempdir_in(&versions)
        .map_err(Error::write(&versions))?;

    let data = project.data_directory();
    let source = in_version(project, &settings.source);
    copy_folder(project.directory(), new.path(), &|path| {
        let name = path.file_name().unwrap_or_default().to_string_lossy();
        path == versions
            || path == data
            // The source may already be that of the next subject.
            || path == settings.source
            || path.parent() == Some(project.directory()) && name.starts_with(TEMPORARY)
    })?;
    copy_source(project, settings, &source, new.path())?;
    let has_source = new.path().join(&source).is_file();
    let copied = new.path().join("data");
    fs::create_dir_all(&copied).map_err(Error::write(&copied))?;
    for module in Module::ALL {
        match project.copy_database(module, &copied.join(format!("{module}.sqlite"))) {
            Err(amc_project::Error::Missing(_)) => {}
            result => result?,
        }
    }

    move_options(project, new.path())?;
    let mut options = vec![("data", "%PROJET/data".to_owned())];
    let source = Path::new("%PROJET").join(source);
    options.push(("texsrc", source.to_string_lossy().replace('\\', "/")));
    let reports = project.report_directory();
    if !reports.starts_with(project.directory()) {
        if reports.is_dir() {
            copy_folder(&reports, &new.path().join("cr"), &|_| false)?;
        }
        options.push(("cr", "%PROJET/cr".to_owned()));
    }
    let options: Vec<_> = options.iter().map(|(k, v)| (*k, v.as_str())).collect();
    Project::open(new.path())?.set_options(&options)?;

    fs::rename(new.path(), &target).map_err(Error::write(&target))?;
    let _ = new.keep();
    Ok(Kept {
        directory: target,
        has_source,
    })
}

/// Copies the source of the current subject. If it is not known, the version
/// has none: another source would give wrong strategies.
fn copy_source(project: &Project, settings: &Settings, source: &Path, to: &Path) -> Result<()> {
    let remembered = project.versions_directory().join(SOURCE);
    let same = |path: &Path| Some(fs::read(path).ok()? == fs::read(&settings.positions).ok()?);
    if same(&remembered.join(POSITIONS)) == Some(true) {
        return copy_folder(&remembered.join(FILES), to, &|_| false);
    }
    // Made by AMC, or by an older version of this program.
    let unchanged = settings.source.is_file()
        && settings.positions.is_file()
        && modified(&settings.source) < modified(&settings.positions);
    if unchanged {
        copy_file(&settings.source, &to.join(source))?;
    }
    Ok(())
}

/// Path in the copies of a file of the project. Files that are elsewhere are
/// put at the root.
fn in_version(project: &Project, path: &Path) -> PathBuf {
    let inside = path.strip_prefix(project.directory()).ok();
    let inside = inside.map(Path::to_owned);
    inside.unwrap_or_else(|| path.file_name().unwrap_or_default().into())
}

/// Files that LaTeX read in the project, from the list that it wrote.
pub(crate) fn inputs(project: &Project, directory: &Path, list: &Path) -> Vec<PathBuf> {
    // Some engines do not write it.
    let Ok(content) = read(list) else {
        return Vec::new();
    };
    let lines = |kind: &str| -> Vec<PathBuf> {
        let lines = content.lines().filter_map(|line| line.strip_prefix(kind));
        lines.map(|path| plain(Path::new(path))).collect()
    };
    let working = lines("PWD ").pop().unwrap_or_default();
    // The system may give another name to the current folder.
    let place = |path: PathBuf| {
        let relative = path.strip_prefix(&working).unwrap_or(&path);
        plain(&directory.join(relative))
    };
    let written: Vec<_> = lines("OUTPUT ").into_iter().map(place).collect();
    let mut inputs: Vec<_> = lines("INPUT ").into_iter().map(place).collect();
    inputs.sort();
    inputs.dedup();
    let versions = project.versions_directory();
    inputs.retain(|path| {
        path.starts_with(project.directory())
            && !path.starts_with(&versions)
            && !written.contains(path)
            && path.is_file()
    });
    inputs
}

/// The path without `.` and `..`.
fn plain(path: &Path) -> PathBuf {
    let mut plain = PathBuf::new();
    for part in path.components() {
        match part {
            Component::CurDir => {}
            Component::ParentDir if plain.file_name().is_some() => {
                plain.pop();
            }
            part => plain.push(part),
        }
    }
    plain
}

/// `%PROJETS` is the folder that contains the project: it is not the same for
/// the copy.
fn move_options(project: &Project, copy: &Path) -> Result<()> {
    let path = copy.join("options.xml");
    let content = read(&path)?;
    let parent = project.directory().parent();
    let parent = project
        .shortcuts()
        .shorten(parent.unwrap_or(Path::new("/")));
    let parent = parent.replace('&', "&amp;").replace('<', "&lt;");
    let moved = content.replace(">%PROJETS/", &format!(">{parent}/"));
    if moved != content {
        fs::write(&path, moved).map_err(Error::write(&path))?;
    }
    Ok(())
}

fn copy_folder(from: &Path, to: &Path, skipped: &dyn Fn(&Path) -> bool) -> Result<()> {
    let read = |path: &Path| {
        let path = path.to_owned();
        move |source| Error::Read { path, source }
    };
    fs::create_dir_all(to).map_err(Error::write(to))?;
    for entry in fs::read_dir(from).map_err(read(from))? {
        let entry = entry.map_err(read(from))?;
        let (path, copy) = (entry.path(), to.join(entry.file_name()));
        if skipped(&path) {
            continue;
        }
        let kind = entry.file_type().map_err(read(&path))?;
        if kind.is_symlink() && path.is_dir() {
            // Its content may be large, or contain the project.
            let folder = path.canonicalize().map_err(read(&path))?;
            link_folder(&folder, &copy).map_err(Error::write(&copy))?;
        } else if path.is_dir() {
            copy_folder(&path, &copy, skipped)?;
        } else if path.is_file() {
            copy_file(&path, &copy)?;
        }
    }
    Ok(())
}

fn copy_file(from: &Path, to: &Path) -> Result<()> {
    if let Some(directory) = to.parent() {
        fs::create_dir_all(directory).map_err(Error::write(directory))?;
    }
    fs::copy(from, to).map_err(Error::write(to))?;
    // The dates tell whether some files are older than others.
    if let Ok(date) = fs::metadata(from).and_then(|file| file.modified()) {
        let file = fs::File::options().write(true).open(to);
        let _ = file.and_then(|file| file.set_modified(date));
    }
    Ok(())
}

#[cfg(unix)]
fn link_folder(folder: &Path, link: &Path) -> io::Result<()> {
    std::os::unix::fs::symlink(folder, link)
}

#[cfg(windows)]
fn link_folder(folder: &Path, link: &Path) -> io::Result<()> {
    std::os::windows::fs::symlink_dir(folder, link)
}

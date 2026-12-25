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

use amc_project::{Module, Project, VERIFIED_PAGES};
use rusqlite::OptionalExtension;
use serde::Serialize;
use tempfile::TempDir;

use crate::{
    Error, Result, Settings,
    files::{modified, read},
    prepare::is_other_language,
    sources::{Language, other_sources, subjects},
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
    /// Whether the subject is still in the project too: the folder was made now.
    #[serde(skip)]
    pub(crate) is_copy: bool,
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

/// What the source chose, and that changes how the sheets are read.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize)]
pub struct Style {
    /// Letters in the boxes make them darker: students must fill them.
    pub letters_in_boxes: bool,
    /// The correct answers come from a sheet filled by the teacher.
    pub postcorrect: bool,
}

/// Style of the subject that was prepared last.
pub fn style(project: &Project) -> Result<Style> {
    let db = match project.database(Module::Layout) {
        Err(amc_project::Error::Missing(_)) => return Ok(Style::default()),
        db => db?,
    };
    let sql = "SELECT value='yes' FROM layout_variables WHERE name='build:'||?";
    let is_set = |name| {
        let value = db.query_row(sql, [name], |row| row.get::<_, Option<bool>>(0));
        value.optional().map(|value| value.flatten() == Some(true))
    };
    // As AMC does.
    let separate = is_set("ensemble")? && !is_set("outsidebox")?;
    Ok(Style {
        letters_in_boxes: separate || is_set("insidebox")?,
        postcorrect: is_set("postcorrect")?,
    })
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
    replace(new, &versions.join(SOURCE))
}

/// Gives its final name to a folder. The previous one is still there after an
/// error.
fn replace(new: TempDir, target: &Path) -> Result<()> {
    let parent = target.parent().unwrap_or(target);
    let previous = tempfile::Builder::new()
        .prefix(TEMPORARY)
        .tempdir_in(parent)
        .map_err(Error::write(parent))?;
    let old = previous.path().join("old");
    match fs::rename(target, &old) {
        Err(error) if error.kind() != io::ErrorKind::NotFound => {
            return Err(Error::write(target)(error));
        }
        _ => {}
    }
    if let Err(error) = fs::rename(new.path(), target) {
        if old.exists() && fs::rename(&old, target).is_err() {
            // It is not removed with the temporary folder.
            let _ = previous.keep();
        }
        return Err(Error::write(target)(error));
    }
    // The folder has another name: there is nothing to remove.
    let _ = new.keep();
    Ok(())
}

/// Copies the current subject, with its scans and its marks, to a new version.
pub(crate) fn store(project: &Project, settings: &Settings) -> Result<Kept> {
    let versions = project.versions_directory();
    fs::create_dir_all(&versions).map_err(Error::write(&versions))?;
    let kept = project.versions()?;
    // The current subject can already be there, if the program was stopped
    // before it was replaced, or if AMC made the same one again.
    let mut same = None;
    for version in kept.iter().rev() {
        let same_files = has_same_positions(&version.project, settings);
        if same_files || has_same_sheets(project, &version.project)? {
            same = Some((version, same_files));
            break;
        }
    }
    // If only the sheets are the same, the program was stopped while it replaced
    // the subject: the files can be those of the next one.
    if let Some((same, same_files)) = same
        && !(same_files && has_all_data(project, &same.project)?)
    {
        let directory = same.project.directory().to_owned();
        if has_data(project)? && !has_all_data(&same.project, project)? {
            return Err(Error::SameSubject(directory));
        }
        let source = Settings::from_project(&same.project)?.source;
        return Ok(Kept {
            directory,
            has_source: source.is_file(),
            is_copy: false,
        });
    }
    let mut number = kept.last().map_or(1, |last| last.number + 1);
    while versions.join(number.to_string()).exists() {
        number += 1;
    }
    let number = same.map_or(number, |(same, _)| same.number);
    let target = versions.join(number.to_string());
    let new = tempfile::Builder::new()
        .prefix(TEMPORARY)
        .tempdir_in(&versions)
        .map_err(Error::write(&versions))?;

    let data = project.data_directory();
    let source = made_from(project, settings)?;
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
    let verified = data.join(VERIFIED_PAGES);
    if verified.is_file() {
        fs::copy(&verified, copied.join(VERIFIED_PAGES)).map_err(Error::write(&copied))?;
    }

    move_options(project, new.path())?;
    let mut options = vec![("data", "%PROJET/data".to_owned())];
    if source != in_version(project, &settings.source)
        && let Some(language) = Language::of(&source)
    {
        options.push(("filter", language.filter().to_owned()));
    }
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

    replace(new, &target)?;
    Ok(Kept {
        directory: target,
        has_source,
        is_copy: true,
    })
}

/// What cannot be computed again: the pages that were read or corrected, the
/// students, and the scores that come from elsewhere. The condition tells whether
/// the row `a` replaces `b`.
const DATA: [(Module, &str, &str); 3] = [
    (
        Module::Capture,
        "capture_page",
        "a.student=b.student AND a.page=b.page AND a.copy=b.copy \
         AND a.timestamp_auto>=b.timestamp_auto AND a.timestamp_manual>=b.timestamp_manual",
    ),
    (
        Module::Association,
        "association_association",
        "a.student=b.student AND a.copy=b.copy \
         AND (b.manual IS NULL OR a.manual IS NOT NULL)",
    ),
    (
        Module::Scoring,
        "scoring_external",
        "a.student=b.student AND a.copy=b.copy AND a.question=b.question",
    ),
];

fn count(project: &Project, module: Module, sql: &str, other: Option<&Project>) -> Result<i64> {
    let db = match project.current(module) {
        Err(amc_project::Error::Missing(_)) => return Ok(0),
        db => db?,
    };
    if let Some(other) = other {
        let path = other.database_path(module);
        db.execute("ATTACH ? AS other", [path.to_string_lossy()])?;
    }
    Ok(db.query_row(sql, [], |row| row.get(0))?)
}

/// Whether something was read or chosen for the current subject.
fn has_data(project: &Project) -> Result<bool> {
    for (module, table, _) in DATA {
        let sql = format!("SELECT COUNT(*) FROM {table}");
        if count(project, module, &sql, None)? > 0 {
            return Ok(true);
        }
    }
    Ok(false)
}

/// Whether the project has all that a subject that was kept contains, or
/// something more recent.
fn has_all_data(project: &Project, version: &Project) -> Result<bool> {
    for (module, table, same) in DATA {
        let all = format!("SELECT COUNT(*) FROM {table}");
        let missing = match project.current(module) {
            Err(amc_project::Error::Missing(_)) => count(version, module, &all, None)?,
            db => {
                drop(db?);
                let sql = format!(
                    "SELECT COUNT(*) FROM main.{table} AS b \
                     WHERE NOT EXISTS (SELECT 1 FROM other.{table} AS a WHERE {same})"
                );
                count(version, module, &sql, Some(project))?
            }
        };
        if missing > 0 {
            return Ok(false);
        }
    }
    Ok(true)
}

/// Whether a subject that was kept has the positions of the current one.
fn has_same_positions(version: &Project, settings: &Settings) -> bool {
    let kept = Settings::from_project(version);
    let kept = kept.ok().and_then(|kept| fs::read(kept.positions).ok());
    kept.is_some() && kept == fs::read(&settings.positions).ok()
}

/// Whether the database has the sheets of a subject that was kept.
fn has_same_sheets(project: &Project, version: &Project) -> Result<bool> {
    for table in ["layout_box", "layout_mark", "layout_question"] {
        let sql = format!(
            "SELECT (SELECT COUNT(*) FROM \
             (SELECT * FROM main.{table} EXCEPT SELECT * FROM other.{table})) \
             + (SELECT COUNT(*) FROM \
             (SELECT * FROM other.{table} EXCEPT SELECT * FROM main.{table}))"
        );
        if count(project, Module::Layout, &sql, Some(version))? > 0 {
            return Ok(false);
        }
    }
    Ok(true)
}

/// Removes from the project the annotated sheets of a subject that is now kept,
/// if the copies are the same. They would not be updated anymore.
pub(crate) fn remove_annotated(project: &Project, kept: &Kept) -> Result<()> {
    let version = Project::open(&kept.directory)?;
    for folder in ["corrections/pdf", "corrections/jpg"] {
        let copies = version.report_directory().join(folder);
        let Ok(entries) = fs::read_dir(&copies) else {
            continue;
        };
        for entry in entries.flatten() {
            let file = project.report_directory().join(folder);
            let file = file.join(entry.file_name());
            let content = fs::read(&file).ok();
            if content.is_some() && content == fs::read(entry.path()).ok() {
                fs::remove_file(&file).map_err(Error::write(&file))?;
            }
        }
    }
    Ok(())
}

/// Path in the copies of the source of the current subject. The project may already
/// have another one, such as its translation.
fn made_from(project: &Project, settings: &Settings) -> Result<PathBuf> {
    let source = in_version(project, &settings.source);
    if let Some(files) = remembered(project, settings) {
        if files.join(&source).is_file() {
            return Ok(source);
        }
        if let Some(name) = subjects(&files, settings)?
            .first()
            .and_then(|p| p.file_name())
        {
            return Ok(name.into());
        }
    } else if is_other_language(project, settings)? {
        // Made by AMC.
        let unchanged = |name: &String| {
            let path = project.directory().join(name);
            Language::of(&path).is_some_and(|l| (l == Language::Typst) != settings.is_typst())
                && modified(&path) < modified(&settings.positions)
        };
        let mut others = other_sources(project, settings)?;
        others.retain(unchanged);
        if others.len() > 1 {
            // A translation has the name of the original source, sometimes with a number.
            let name = settings
                .source
                .file_stem()
                .unwrap_or_default()
                .to_string_lossy();
            let stem = |other: &str| {
                other
                    .rsplit_once('.')
                    .map_or("", |(stem, _)| stem)
                    .to_owned()
            };
            others.retain(|other| name.starts_with(&stem(other)));
        }
        if let [other] = others.as_slice() {
            return Ok(other.into());
        }
    }
    Ok(source)
}

/// Files of the source that made the current subject, if they are known.
fn remembered(project: &Project, settings: &Settings) -> Option<PathBuf> {
    let directory = project.versions_directory().join(SOURCE);
    let same = fs::read(directory.join(POSITIONS)).ok()? == fs::read(&settings.positions).ok()?;
    same.then(|| directory.join(FILES))
}

/// Copies the source of the current subject. If it is not known, the version
/// has none: another source would give wrong strategies.
fn copy_source(project: &Project, settings: &Settings, source: &Path, to: &Path) -> Result<()> {
    if let Some(files) = remembered(project, settings) {
        return copy_folder(&files, to, &|_| false);
    }
    // Made by AMC, or by an older version of this program.
    let unchanged = in_version(project, &settings.source) == source
        && settings.source.is_file()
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

//! Files that a preparation may write.
//!
//! A project may come from someone else: its options must not replace the
//! source, nor files that belong to something else.

use std::{
    io,
    path::{Component, Path, PathBuf},
};

use amc_project::Project;

use crate::{Engine, Error, Result, Settings, compile::OUTPUTS};

/// Name of the files written by LaTeX.
pub(crate) const DEFAULT_JOB: &str = "amc-compiled";

/// Folders where the files of a compilation may be.
pub(crate) fn output_directories(source: &Path, build: &Path, engine: &Engine) -> Vec<PathBuf> {
    let given = engine.output_directory().map(|path| source.join(path));
    let known = [source.to_owned(), build.to_owned()];
    known.into_iter().chain(given).collect()
}

/// Checks the paths of all the files to write.
pub(crate) fn check(project: &Project, settings: &Settings, engine: &Engine) -> Result<()> {
    let refused = |path: &Path| Err(Error::ForbiddenOutput(path.to_owned()));
    let job = &settings.job;
    if job.is_empty() || job.contains(['/', '\\', ':']) || job.starts_with(['.', '-']) {
        return refused(Path::new(job));
    }
    // LaTeX also writes next to the source, where only the usual name is
    // known to be free.
    if job != DEFAULT_JOB && !is_inside(project, &settings.source) {
        return refused(Path::new(job));
    }
    if !is_inside(project, &settings.build_directory) {
        return refused(&settings.build_directory);
    }

    let mut used = vec![identity(&settings.source)];
    let documents = settings.documents.values().map(|path| (path, "pdf"));
    let others = [
        (&settings.positions, "xy"),
        (&settings.filtered_source, "tex"),
    ];
    for (path, extension) in documents.chain(others) {
        let expected = path
            .extension()
            .is_some_and(|e| e.eq_ignore_ascii_case(extension));
        let identity = identity(path);
        if !expected || !is_inside(project, path) || path.is_dir() || used.contains(&identity) {
            return refused(path);
        }
        used.push(identity);
    }

    // Files that LaTeX writes, deleted before each compilation.
    for source in [&settings.source, &settings.filtered_source] {
        let source = source.parent().unwrap_or(Path::new(""));
        let outputs = output_directories(source, &settings.build_directory, engine)
            .into_iter()
            .flat_map(|directory| {
                OUTPUTS.map(|extension| directory.join(format!("{job}.{extension}")))
            });
        for path in outputs.chain([source.join(format!("{job}-config.tex"))]) {
            if used.contains(&identity(&path)) {
                return refused(&path);
            }
        }
    }
    Ok(())
}

/// Whether a path is in the folder of the project, links included.
pub(crate) fn is_inside(project: &Project, path: &Path) -> bool {
    let Ok(directory) = project.directory().canonicalize() else {
        return false;
    };
    // A system may understand `..` in several ways after a link.
    !path.components().any(|part| part == Component::ParentDir)
        && resolve(path).is_ok_and(|path| path.starts_with(directory))
}

/// Follows the links of the part of a path that exists.
fn resolve(path: &Path) -> io::Result<PathBuf> {
    match path.canonicalize() {
        Err(error) if error.kind() == io::ErrorKind::NotFound => {
            // A link to nothing would create a file elsewhere.
            if path.symlink_metadata().is_ok() {
                return Err(error);
            }
            match (path.parent(), path.file_name()) {
                (Some(parent), Some(name)) => Ok(resolve(parent)?.join(name)),
                _ => Err(error),
            }
        }
        result => result,
    }
}

/// Text that is the same for two paths of one file. Some systems ignore case.
fn identity(path: &Path) -> String {
    let path = resolve(path).unwrap_or_else(|_| path.to_owned());
    path.to_string_lossy().to_lowercase()
}

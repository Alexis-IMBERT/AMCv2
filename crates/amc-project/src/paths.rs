use std::path::{Path, PathBuf};

/// Folders behind the shortcuts AMC writes in its files: `%PROJET`,
/// `%PROJETS` and `%HOME`.
#[derive(Debug, Clone)]
pub struct Shortcuts {
    project: PathBuf,
    projects: PathBuf,
    home: Option<PathBuf>,
}

impl Shortcuts {
    /// `project` must be absolute.
    pub fn new(project: &Path) -> Self {
        Self {
            project: project.to_owned(),
            projects: project.parent().unwrap_or(project).to_owned(),
            home: std::env::home_dir(),
        }
    }

    /// Converts a path read from an AMC file to a real path. A path without a
    /// shortcut is relative to the project.
    pub fn resolve(&self, path: &str) -> PathBuf {
        if path.starts_with('/') || Path::new(path).is_absolute() {
            return path.into();
        }
        let (first, rest) = path.split_once('/').unwrap_or((path, ""));
        let (base, rest) = match first {
            "%PROJET" => (&self.project, rest),
            "%PROJETS" => (&self.projects, rest),
            "%HOME" if self.home.is_some() => (self.home.as_ref().unwrap(), rest),
            _ => (&self.project, path),
        };
        // AMC always writes `/`, whatever the system.
        let parts = rest.split('/').filter(|part| !part.is_empty());
        parts.fold(base.clone(), |path, part| path.join(part))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn resolves_shortcuts() {
        let root = std::env::temp_dir();
        let project = root.join("exam");
        let shortcuts = Shortcuts {
            project: project.clone(),
            projects: root.clone(),
            home: Some(root.join("home")),
        };
        for (path, expected) in [
            ("%PROJET/source.tex", project.join("source.tex")),
            ("%PROJET//scans/1.png", project.join("scans").join("1.png")),
            ("%PROJET", project.clone()),
            ("%PROJETS/other/a.csv", root.join("other").join("a.csv")),
            ("%HOME/a.csv", root.join("home").join("a.csv")),
            ("data", project.join("data")),
            ("%OTHER/a", project.join("%OTHER").join("a")),
            ("/abs/a.csv", PathBuf::from("/abs/a.csv")),
        ] {
            assert_eq!(shortcuts.resolve(path), expected, "{path}");
        }
    }
}

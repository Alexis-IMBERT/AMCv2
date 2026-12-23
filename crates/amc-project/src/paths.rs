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

    /// Converts a path to the form AMC writes in its databases.
    pub fn shorten(&self, path: &Path) -> String {
        let bases = [
            ("%PROJET", Some(&self.project)),
            ("%HOME", self.home.as_ref()),
        ];
        let relative = bases
            .into_iter()
            .filter_map(|(name, base)| Some((name, path.strip_prefix(base?).ok()?)))
            .find(|(_, rest)| rest.components().next().is_some());
        let Some((name, rest)) = relative else {
            return path.to_string_lossy().into_owned();
        };
        rest.components().fold(name.into(), |path: String, part| {
            path + "/" + &part.as_os_str().to_string_lossy()
        })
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

    #[test]
    fn shortens_paths() {
        let root = std::env::temp_dir().join("home");
        let shortcuts = Shortcuts {
            project: root.join("exams").join("exam"),
            projects: root.join("exams"),
            home: Some(root.clone()),
        };
        for path in ["%PROJET/scans/1.png", "%HOME/exams/other/a.png"] {
            assert_eq!(shortcuts.shorten(&shortcuts.resolve(path)), path);
        }
        let elsewhere = std::env::temp_dir().join("a.png");
        assert_eq!(shortcuts.shorten(&elsewhere), elsewhere.to_string_lossy());
    }
}

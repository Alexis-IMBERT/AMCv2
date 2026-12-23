use std::path::{Path, PathBuf};

use crate::{Error, Options, Result};

/// Folder of AMC in that of the user.
const FOLDER: &str = ".AMC.d";
const FOLDER_VARIABLE: &str = "AMC_USERCONFDIR";
const DEFAULT_PROFILE: &str = "default";

/// Choices of the user of AMC for all the projects. They are never changed.
///
/// AMC can have several profiles, each one with its own file.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Preferences {
    options: Options,
    path: PathBuf,
}

impl Preferences {
    /// Preferences of this user, or `None` if AMC was never used. By default,
    /// the profile is the last one that AMC used.
    pub fn of_user(profile: Option<&str>) -> Result<Option<Self>> {
        let folder = std::env::var_os(FOLDER_VARIABLE).filter(|folder| !folder.is_empty());
        let folder = folder.map(PathBuf::from);
        let folder = folder.or_else(|| Some(std::env::home_dir()?.join(FOLDER)));
        folder.map_or(Ok(None), |folder| Self::in_folder(&folder, profile))
    }

    /// The same, in a given folder. A profile that is asked for must exist.
    pub fn in_folder(folder: &Path, profile: Option<&str>) -> Result<Option<Self>> {
        let last = match profile {
            Some(_) => None,
            None => read(&folder.join("state.xml"))?,
        };
        let last = last.as_ref().and_then(|state| state.text("profile"));
        let name = profile.or(last).filter(|name| !name.is_empty());
        let name = name.unwrap_or(DEFAULT_PROFILE);
        if name.contains(['/', '\\']) {
            return Err(Error::UnknownProfile(name.to_owned()));
        }
        let path = folder.join(format!("cf.{name}.xml"));
        match read(&path)? {
            Some(options) => Ok(Some(Self { options, path })),
            None if profile.is_some() => Err(Error::UnknownProfile(name.to_owned())),
            None => Ok(None),
        }
    }

    /// File of the profile.
    pub fn path(&self) -> &Path {
        &self.path
    }

    pub fn options(&self) -> &Options {
        &self.options
    }

    /// Password that AMC stored for the SMTP server.
    pub fn smtp_password(&self) -> Option<String> {
        let content = std::fs::read_to_string(self.path.with_extension("p_SMTP")).ok()?;
        // AMC adds characters to hide its length.
        let password = content.lines().next()?;
        (!password.is_empty()).then(|| password.to_owned())
    }
}

/// `None` if there is nothing in the file.
fn read(path: &Path) -> Result<Option<Options>> {
    match std::fs::metadata(path) {
        Ok(metadata) if metadata.is_file() && metadata.len() > 0 => Options::read(path).map(Some),
        Err(error) if error.kind() != std::io::ErrorKind::NotFound => Err(Error::io(path)(error)),
        _ => Ok(None),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn finds_the_profile() {
        let folder = tempfile::tempdir().unwrap();
        let write = |name: &str, text: &str| std::fs::write(folder.path().join(name), text);
        let sender = |profile| {
            let preferences = Preferences::in_folder(folder.path(), profile).unwrap()?;
            preferences.options.text("email_sender").map(str::to_owned)
        };
        assert_eq!(sender(None), None);
        write("cf.default.xml", "<p><email_sender>a</email_sender></p>").unwrap();
        write("cf.other.xml", "<p><email_sender>b</email_sender></p>").unwrap();
        write("cf.other.p_SMTP", "secret\n**********").unwrap();
        assert_eq!(sender(None).as_deref(), Some("a"));
        write("state.xml", "<AMCState><profile>other</profile></AMCState>").unwrap();
        assert_eq!(sender(None).as_deref(), Some("b"));
        assert_eq!(sender(Some("default")).as_deref(), Some("a"));
        let password = |profile| {
            let preferences = Preferences::in_folder(folder.path(), profile).unwrap();
            preferences.unwrap().smtp_password()
        };
        assert_eq!(password(None).as_deref(), Some("secret"));
        assert_eq!(password(Some("default")), None);
        for name in ["none", "../other"] {
            let result = Preferences::in_folder(folder.path(), Some(name));
            assert!(matches!(result, Err(Error::UnknownProfile(_))));
        }
    }
}

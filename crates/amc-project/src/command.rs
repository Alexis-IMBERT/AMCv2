use std::{ffi::OsStr, process::Command};

/// Program to run. On Windows, it opens no console window over the application.
/// On macOS, it is also looked for where `TeX` and Homebrew put theirs: an
/// application opened from the Finder does not get the `PATH` of the terminal.
pub fn command(program: impl AsRef<OsStr>) -> Command {
    let command = Command::new(program);
    #[cfg(windows)]
    let command = {
        use std::os::windows::process::CommandExt;

        const CREATE_NO_WINDOW: u32 = 0x0800_0000;
        let mut command = command;
        command.creation_flags(CREATE_NO_WINDOW);
        command
    };
    #[cfg(target_os = "macos")]
    let command = {
        let mut command = command;
        if let Some(path) = mac::search_path(std::env::var_os("PATH")) {
            command.env("PATH", path);
        }
        command
    };
    command
}

#[cfg(any(target_os = "macos", all(test, unix)))]
mod mac {
    use std::{
        env,
        ffi::OsString,
        path::{Path, PathBuf},
    };

    const FOLDERS: [&str; 3] = ["/Library/TeX/texbin", "/opt/homebrew/bin", "/usr/local/bin"];

    /// The folders of `path`, which keep the priority, then the missing ones.
    pub fn search_path(path: Option<OsString>) -> Option<OsString> {
        let path = path.unwrap_or_else(|| "/usr/bin:/bin:/usr/sbin:/sbin".into());
        let mut folders: Vec<PathBuf> = env::split_paths(&path).collect();
        for folder in FOLDERS.map(Path::new) {
            if !folders.iter().any(|known| known == folder) {
                folders.push(folder.to_owned());
            }
        }
        env::join_paths(folders).ok()
    }
}

#[cfg(all(test, unix))]
mod tests {
    use super::mac::search_path;

    #[test]
    fn adds_the_folders_of_tex_and_homebrew_after_the_known_ones() {
        let path = |text: &str| search_path(Some(text.into())).unwrap();
        assert_eq!(
            path("/usr/bin:/bin"),
            "/usr/bin:/bin:/Library/TeX/texbin:/opt/homebrew/bin:/usr/local/bin"
        );
        assert_eq!(
            path("/usr/local/bin:/usr/bin"),
            "/usr/local/bin:/usr/bin:/Library/TeX/texbin:/opt/homebrew/bin"
        );
    }

    /// The program itself, not only its children, is found in the added folders.
    #[cfg(target_os = "macos")]
    #[test]
    fn finds_a_program_through_the_path_given_to_it() {
        use std::os::unix::fs::PermissionsExt;

        let folder = tempfile::tempdir().unwrap();
        let program = folder.path().join("amcv2-only-here");
        std::fs::write(&program, "#!/bin/sh\nexit 0\n").unwrap();
        std::fs::set_permissions(&program, PermissionsExt::from_mode(0o755)).unwrap();
        let status = super::command("amcv2-only-here")
            .env("PATH", folder.path())
            .status();
        assert!(status.unwrap().success());
    }
}

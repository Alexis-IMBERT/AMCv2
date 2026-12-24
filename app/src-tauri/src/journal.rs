//! Journal of what the application does, to find out why something went wrong.
//! It is only written when the user asks for it, and stays on this computer.

use std::{
    fs::{self, File},
    io::Write,
    path::{Path, PathBuf},
    sync::{Mutex, PoisonError},
};

use tauri::{AppHandle, Manager, Runtime, State};

use crate::commands::{Result, text};

/// The former part is kept in another file, and the one before is erased.
const LIMIT: u64 = 20_000_000;

/// Two lines are never written at the same time.
#[derive(Default)]
pub struct Journal(Mutex<()>);

fn path<R: Runtime>(app: &AppHandle<R>) -> Result<PathBuf> {
    Ok(app
        .path()
        .app_log_dir()
        .map_err(text)?
        .join("journal.jsonl"))
}

/// Adds a line. The window removes the passwords.
#[tauri::command(async)]
pub fn write_journal(app: AppHandle, line: &str, journal: State<Journal>) -> Result<()> {
    let _guard = journal.0.lock().unwrap_or_else(PoisonError::into_inner);
    write(&path(&app)?, line, LIMIT).map_err(text)
}

fn write(path: &Path, line: &str, limit: u64) -> std::io::Result<()> {
    if let Some(folder) = path.parent() {
        fs::create_dir_all(folder)?;
    }
    if fs::metadata(path).is_ok_and(|file| file.len() > limit) {
        fs::rename(path, path.with_extension("old.jsonl"))?;
    }
    let mut options = File::options();
    options.append(true).create(true);
    // It has the names of the students.
    #[cfg(unix)]
    std::os::unix::fs::OpenOptionsExt::mode(&mut options, 0o600);
    options
        .open(path)?
        .write_all(format!("{}\n", line.replace(['\n', '\r'], " ")).as_bytes())
}

#[tauri::command(async)]
pub fn journal_file(app: AppHandle) -> Result<PathBuf> {
    path(&app)
}

#[cfg(test)]
mod tests {
    use super::write;

    #[test]
    fn keeps_the_last_lines() {
        let folder = tempfile::tempdir().unwrap();
        let path = folder.path().join("logs/journal.jsonl");
        for line in ["a", "b\nc", "d"] {
            write(&path, line, 5).unwrap();
        }
        let read = |name| std::fs::read_to_string(path.with_extension(name)).unwrap();
        assert_eq!(
            (read("old.jsonl"), read("jsonl")),
            ("a\nb c\n".into(), "d\n".into())
        );
    }
}

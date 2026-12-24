//! Long work that the user can stop.

use std::{
    collections::HashSet,
    path::{Path, PathBuf},
    sync::{Mutex, MutexGuard, PoisonError},
};

use tauri::State;

/// Projects whose work must stop. The others go on.
#[derive(Default)]
pub struct Stopping(Mutex<HashSet<PathBuf>>);

impl Stopping {
    fn lock(&self) -> MutexGuard<'_, HashSet<PathBuf>> {
        self.0.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// Forgets what was asked before some new work.
    pub fn start(&self, project: &Path) {
        self.lock().remove(project);
    }

    pub fn is_asked(&self, project: &Path) -> bool {
        self.lock().contains(project)
    }
}

/// Stops the work of a project after the sheet or the email in progress.
#[tauri::command]
pub fn stop(project: PathBuf, stopping: State<Stopping>) {
    stopping.lock().insert(project);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn stops_one_project_only() {
        let stopping = Stopping::default();
        let [first, second] = ["first", "second"].map(Path::new);
        stopping.start(first);
        stopping.lock().insert(first.into());
        stopping.start(second);
        assert!(stopping.is_asked(first) && !stopping.is_asked(second));
        stopping.start(first);
        assert!(!stopping.is_asked(first));
    }
}

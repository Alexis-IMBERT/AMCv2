//! Long work that the user can stop.

use std::{
    collections::HashSet,
    sync::{Mutex, MutexGuard, PoisonError},
};

use tauri::State;

/// Work that must stop. The window gives a name to each printing or sending, so
/// that nothing else stops, and that asking before the start is not too early.
#[derive(Default)]
pub struct Stopping(Mutex<HashSet<String>>);

impl Stopping {
    fn lock(&self) -> MutexGuard<'_, HashSet<String>> {
        self.0.lock().unwrap_or_else(PoisonError::into_inner)
    }

    pub fn is_asked(&self, work: &str) -> bool {
        self.lock().contains(work)
    }
}

/// Stops some work after the sheet or the email in progress.
#[tauri::command]
pub fn stop(work: String, stopping: State<Stopping>) {
    stopping.lock().insert(work);
}

//! New versions of the application. The window has no access to the network: it
//! asks here, and nothing is downloaded nor installed before the user agrees.

use std::{
    path::Path,
    sync::{Arc, Mutex, PoisonError},
    time::Duration,
};

use serde::Serialize;
use tauri::{AppHandle, State, ipc::Channel, utils::config::BundleType, utils::platform};
use tauri_plugin_updater::{Error, Update, UpdaterExt};

use crate::commands::{Result, text};

const RELEASE: &str = "https://github.com/Alexis-IMBERT/AMCv2/releases/latest";
const PATIENCE: Duration = Duration::from_secs(20);

/// The version that was found, and its file once it is downloaded.
#[derive(Default)]
pub struct Updates(Mutex<Option<(Update, Vec<u8>)>>);

#[derive(Serialize)]
pub struct NewVersion {
    version: String,
    /// Otherwise the user must download it, or use a package manager.
    can_install: bool,
    /// The application was opened where nothing can be written.
    must_move: bool,
}

/// Whether the application may replace itself. The files of a package belong to
/// the package manager.
fn replaces_itself(bundle: Option<BundleType>) -> bool {
    matches!(
        bundle,
        Some(BundleType::App | BundleType::Nsis | BundleType::AppImage)
    )
}

/// Whether macOS runs the application from its disk image, or from the read-only
/// copy that it makes of one that was not moved after its download.
fn is_read_only(executable: &Path) -> bool {
    let has = |name: &str| executable.components().any(|part| part.as_os_str() == name);
    cfg!(target_os = "macos") && (executable.starts_with("/Volumes") || has("AppTranslocation"))
}

/// Asks GitHub whether there is a newer version.
#[tauri::command]
pub async fn look_for_update(
    app: AppHandle,
    updates: State<'_, Updates>,
) -> Result<Option<NewVersion>> {
    // An update without a file for this system is an error, which has no version.
    let newer = Arc::new(Mutex::new(None));
    let seen = Arc::clone(&newer);
    let updater = app
        .updater_builder()
        .timeout(PATIENCE)
        // Of the download, which has no other limit.
        .configure_client(|client| client.read_timeout(PATIENCE))
        .version_comparator(move |current, release| {
            let is_newer = release.version > current;
            if is_newer {
                let mut seen = seen.lock().unwrap_or_else(PoisonError::into_inner);
                *seen = Some(release.version.to_string());
            }
            is_newer
        })
        .build()
        .map_err(text)?;
    let found = match updater.check().await {
        // Its files are not there yet.
        Err(Error::ReleaseNotFound) => return Err("unpublished".into()),
        Err(Error::TargetNotFound(_) | Error::TargetsNotFound(_)) => None,
        found => found.map_err(text)?,
    };
    let newer = newer.lock().unwrap_or_else(PoisonError::into_inner).take();
    let found = found.filter(|_| replaces_itself(platform::bundle_type()));
    let must_move =
        found.is_some() && std::env::current_exe().is_ok_and(|file| is_read_only(&file));
    let found = found.filter(|_| !must_move);
    let can_install = found.is_some();
    *updates.0.lock().unwrap_or_else(PoisonError::into_inner) =
        found.map(|update| (update, Vec::new()));
    Ok(newer.map(|version| NewVersion {
        version,
        can_install,
        must_move,
    }))
}

/// Downloads the version that was found. The part that is done goes from 0 to 1.
#[tauri::command]
pub async fn download_update(progress: Channel<f64>, updates: State<'_, Updates>) -> Result<()> {
    let found = |updates: &Updates| {
        let found = updates.0.lock().unwrap_or_else(PoisonError::into_inner);
        found.as_ref().map(|(update, _)| update.clone())
    };
    let update = found(&updates).ok_or("no new version")?;
    let mut done = 0;
    let mut shown = 0;
    let advance = |length: usize, total: Option<u64>| {
        done += length as u64;
        let Some(total) = total.filter(|total| *total > 0) else {
            return;
        };
        let percent = done.min(total) * 100 / total;
        if percent > shown {
            shown = percent;
            // The window may be closed.
            let _ = progress.send(percent as f64 / 100.0);
        }
    };
    // The signature is verified at the end.
    let file = update.download(advance, || ()).await.map_err(text)?;
    *updates.0.lock().unwrap_or_else(PoisonError::into_inner) = Some((update, file));
    Ok(())
}

/// Replaces the application by the version that was downloaded, and starts it.
#[tauri::command(async)]
pub fn install_update(app: AppHandle, updates: State<Updates>) -> Result<()> {
    let updates = updates.0.lock().unwrap_or_else(PoisonError::into_inner);
    let Some((update, file)) = updates.as_ref().filter(|(_, file)| !file.is_empty()) else {
        return Err("no new version".into());
    };
    // On Windows, this stops the application, and the installer starts the new one.
    update.install(file).map_err(text)?;
    app.restart();
}

/// Shows the last version, with its changes, in the browser.
#[tauri::command(async)]
pub fn open_release() -> Result<()> {
    tauri_plugin_opener::open_url(RELEASE, None::<&str>).map_err(text)
}

#[cfg(test)]
mod tests {
    use super::{BundleType, is_read_only, replaces_itself};

    #[test]
    fn a_package_is_left_to_its_manager() {
        assert!(replaces_itself(Some(BundleType::AppImage)));
        assert!(!replaces_itself(Some(BundleType::Deb)));
        assert!(!replaces_itself(Some(BundleType::Rpm)));
        assert!(!replaces_itself(None));
    }

    #[test]
    fn a_disk_image_is_read_only() {
        for (folder, expected) in [
            ("/Volumes/AMCv2", true),
            ("/private/var/folders/ab/T/AppTranslocation/12-34/d", true),
            ("/Applications", false),
        ] {
            let executable = format!("{folder}/AMCv2.app/Contents/MacOS/amcv2-app");
            assert_eq!(
                is_read_only(executable.as_ref()),
                expected && cfg!(target_os = "macos")
            );
        }
    }
}

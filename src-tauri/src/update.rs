//! New versions come from the releases repository. Only an installer signed with the owner's key is ever run.

use crate::{session::{Music, Session}, subtitles::Jobs};
use serde::Serialize;
use tauri::{AppHandle, Emitter, Manager};
use tauri_plugin_updater::{Update, UpdaterExt};

async fn find(app: &AppHandle) -> Result<Option<Update>, String> {
    let handle = app.clone();
    let updater = app
        .updater_builder()
        // the installer cannot replace files that are in use, and this process ends right after starting it
        .on_before_exit(move || {
            handle.state::<Jobs>().stop(None);
            handle.state::<Session>().close();
            handle.state::<Music>().0.close();
            handle.cleanup_before_exit();
        })
        .build()
        .map_err(|e| e.to_string())?;
    updater.check().await.map_err(|e| e.to_string())
}

#[tauri::command]
pub fn app_version(app: AppHandle) -> String {
    app.package_info().version.to_string()
}

#[derive(Serialize)]
pub struct Newer {
    version: String,
    /// What changed, as written for the release.
    notes: String,
}

/// The version that can be had, when it is newer than this one.
#[tauri::command]
pub async fn check_update(app: AppHandle) -> Result<Option<Newer>, String> {
    Ok(find(&app).await?.map(|update| Newer { version: update.version, notes: update.body.unwrap_or_default() }))
}

/// Fetches it, telling the pages how far along it is, then hands over to the installer.
#[tauri::command]
pub async fn install_update(app: AppHandle) -> Result<(), String> {
    let Some(update) = find(&app).await? else { return Ok(()) };
    let (mut got, mut shown, pages) = (0u64, u64::MAX, app.clone());
    update
        .download_and_install(
            move |chunk, total| {
                got += chunk as u64;
                let percent = total.filter(|t| *t > 0).map_or(0, |t| got * 100 / t);
                if percent != shown {
                    shown = percent;
                    let _ = pages.emit_to("controls", "update-progress", percent);
                }
            },
            || {},
        )
        .await
        .map_err(|e| e.to_string())
}

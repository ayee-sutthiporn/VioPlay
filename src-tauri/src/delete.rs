//! Deleting films: always into the Recycle Bin, so it can be undone. A drive without one is left alone.

use crate::{library::{change_catalog, roots}, session::{data_folder, Session}};
use std::{os::windows::ffi::OsStrExt, path::{Component, Path, PathBuf, Prefix}};
use tauri::{State, WebviewWindow};
use vioplay_core::{ai_subtitles, catalog::Entry, delete, folders, playlist};
use windows_sys::Win32::{
    Storage::FileSystem::GetDriveTypeW,
    UI::Shell::{SHFileOperationW, FOF_ALLOWUNDO, FOF_NOCONFIRMATION, FOF_NOERRORUI, FOF_SILENT, FOF_WANTNUKEWARNING, FO_DELETE, SHFILEOPSTRUCTW},
};

const FIXED_DRIVE: u32 = 3;

/// Network shares and memory sticks delete for good.
fn has_recycle_bin(path: &Path) -> bool {
    let Some(Component::Prefix(prefix)) = path.components().next() else { return false };
    let Prefix::Disk(letter) = prefix.kind() else { return false };
    let drive: Vec<u16> = format!("{}:\\", letter as char).encode_utf16().chain([0]).collect();
    unsafe { GetDriveTypeW(drive.as_ptr()) == FIXED_DRIVE }
}

/// Windows still asks before it would delete for good: a file too large for the bin, or a bin turned off.
fn recycle(files: &[PathBuf], window: isize) -> bool {
    // each path ends with a zero, and the list with one more
    let from: Vec<u16> = files.iter().flat_map(|f| f.as_os_str().encode_wide().chain([0])).chain([0]).collect();
    let mut operation: SHFILEOPSTRUCTW = unsafe { std::mem::zeroed() };
    operation.hwnd = window as _;
    operation.wFunc = FO_DELETE;
    operation.pFrom = from.as_ptr();
    operation.fFlags = (FOF_ALLOWUNDO | FOF_NOCONFIRMATION | FOF_SILENT | FOF_NOERRORUI | FOF_WANTNUKEWARNING) as _;
    unsafe { SHFileOperationW(&mut operation) == 0 && operation.fAnyOperationsAborted == 0 }
}

/// Only films inside the chosen folders, whatever the page asks for.
fn ours(path: &Path, chosen: &[PathBuf]) -> bool {
    playlist::is_video(path) && !path.components().any(|c| c == Component::ParentDir) && folders::holding(chosen, path).is_some()
}

/// The files that would go, to show before anything happens.
#[tauri::command]
pub async fn delete_preview(session: State<'_, Session>, paths: Vec<String>) -> Result<Vec<String>, String> {
    let chosen = roots(&session)?;
    Ok(paths
        .iter()
        .map(PathBuf::from)
        .filter(|p| ours(p, &chosen))
        .flat_map(|p| delete::with_film(&p))
        .map(|f| f.to_string_lossy().into_owned())
        .collect())
}

#[tauri::command]
pub async fn delete_films(
    window: WebviewWindow,
    session: State<'_, Session>,
    jobs: State<'_, crate::subtitles::Jobs>,
    paths: Vec<String>,
) -> Result<(), String> {
    let chosen = roots(&session)?;
    let films: Vec<PathBuf> = paths.iter().map(PathBuf::from).filter(|p| ours(p, &chosen)).collect();
    if films.iter().any(|f| !has_recycle_bin(f)) {
        return Err("ไดรฟ์นี้ไม่มีถังรีไซเคิล จึงไม่ลบให้ (ลบเองใน File Explorer ได้)".into());
    }
    let window = window.hwnd().map_or(0, |h| h.0 as isize);
    let store = data_folder().join("subtitles");
    let mut failed = 0;
    for film in films {
        jobs.stop(Some(&film));
        let playing = film.clone();
        session.ask(move |player| {
            if player.current() == Some(playing.as_path()) {
                player.close();
            }
        });
        // both are found by the file's size, so before it goes
        let made = ai_subtitles::existing(&store, &film);
        session.forget_picture(&film);
        let files = delete::with_film(&film);
        let gone = tauri::async_runtime::spawn_blocking(move || recycle(&files, window)).await.map_err(|e| e.to_string())?;
        if !gone || film.exists() {
            failed += 1;
            continue;
        }
        if let Some(subtitle) = made {
            let _ = std::fs::remove_file(subtitle);
        }
        change_catalog(|c| c.set(&film.to_string_lossy(), Entry::default()))?;
        crate::tmdb::forget(&[film.to_string_lossy().into_owned()]);
    }
    match failed {
        0 => Ok(()),
        n => Err(format!("ลบไม่ได้ {n} ไฟล์ (ไฟล์อาจเปิดอยู่)")),
    }
}

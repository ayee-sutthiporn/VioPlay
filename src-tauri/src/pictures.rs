//! Pictures for the cards and for the seek bar, handed to the page as data URLs.

use crate::{secret::Room, session::{data_folder, libvlc_folder, Session}};
use base64::{engine::general_purpose::STANDARD, Engine as _};
use std::{
    fs,
    path::{Path, PathBuf},
    sync::{Arc, Mutex},
};
use tauri::State;
use vioplay_core::{pictures, secret};
use vioplay_vlc::{ffmpeg, Capture};

/// Cards and the seek bar each have their own, so a pointer on the bar never waits behind a folder of cards.
#[derive(Default)]
pub struct Pictures {
    cards: Arc<Mutex<Option<Capture>>>,
    preview: Arc<Mutex<Option<Capture>>>,
}

/// FFmpeg beside the app, else whatever the system finds.
/// ffmpeg or ffprobe: the one installed beside the app, or else the one on the PATH.
pub(crate) fn tool(name: &str) -> PathBuf {
    std::env::current_exe()
        .ok()
        .and_then(|exe| exe.parent().map(|f| f.join(format!("{name}.exe"))))
        .filter(|f| f.is_file())
        .unwrap_or_else(|| name.into())
}

fn take(capture: &Mutex<Option<Capture>>, video: &Path, at_ms: i64) -> Option<Vec<u8>> {
    let found = capture.lock().ok().and_then(|mut capture| {
        if capture.is_none() {
            *capture = Capture::new(&libvlc_folder()).ok();
        }
        capture.as_ref()?.jpeg(video, at_ms)
    });
    found.or_else(|| ffmpeg::jpeg(&tool("ffmpeg"), video, at_ms))
}

fn url(jpeg: Vec<u8>) -> String {
    format!("data:image/jpeg;base64,{}", STANDARD.encode(jpeg))
}

/// The card's picture: a tenth of the way in, kept in the cache folder.
#[tauri::command]
pub async fn picture(
    session: State<'_, Session>,
    state: State<'_, Pictures>,
    room: State<'_, Room>,
    path: String,
) -> Result<Option<String>, String> {
    let video = PathBuf::from(path);
    if !room.allows(&video) {
        return Ok(None);
    }
    let at = session.read_lengths(vec![video.clone()]).await?.first().copied().flatten().unwrap_or(0) / 10;
    let capture = state.cards.clone();
    tauri::async_runtime::spawn_blocking(move || {
        // a picture of a film put away is never written to the disk
        if secret::is_secret(&video) {
            return take(&capture, &video, at).map(url);
        }
        let file = pictures::cached(&data_folder().join("cache").join("pictures"), &video, at)?;
        if let Ok(jpeg) = fs::read(&file) {
            return Some(url(jpeg));
        }
        let jpeg = take(&capture, &video, at)?;
        if let Some(folder) = file.parent() {
            let _ = fs::create_dir_all(folder).and_then(|_| fs::write(&file, &jpeg));
        }
        Some(url(jpeg))
    })
    .await
    .map_err(|e| e.to_string())
}

/// The picture at one second of the film that is playing. Not written to disk.
#[tauri::command]
pub async fn preview(session: State<'_, Session>, state: State<'_, Pictures>, at_ms: i64) -> Result<Option<String>, String> {
    let Some(video) = session.ask(|player| player.current().map(Path::to_path_buf)).flatten() else { return Ok(None) };
    let capture = state.preview.clone();
    tauri::async_runtime::spawn_blocking(move || take(&capture, &video, at_ms).map(url)).await.map_err(|e| e.to_string())
}

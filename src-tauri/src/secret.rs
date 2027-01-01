//! The room behind the password. It stays open only in memory, until it is left or the app ends.

use crate::{
    library::{change_catalog, roots, with_progress, CardView},
    session::{data_folder, Session},
};
use serde::Serialize;
use std::{
    path::{Path, PathBuf},
    sync::atomic::{AtomicBool, Ordering},
};
use tauri::State;
use vioplay_core::{ai_subtitles, catalog::Entry, folders, library, playlist, secret, store, stow};

#[derive(Default)]
pub struct Room(AtomicBool);

impl Room {
    fn is_open(&self) -> bool {
        self.0.load(Ordering::SeqCst)
    }

    /// What may be played or pictured now: films put away only while the room is open.
    pub(crate) fn allows(&self, video: &Path) -> bool {
        playlist::is_video(video) || playlist::is_audio(video) || (secret::is_secret(video) && self.is_open())
    }
}

#[derive(Serialize)]
pub struct RoomState {
    password_set: bool,
    open: bool,
}

fn lock_file() -> PathBuf {
    data_folder().join("secret.json")
}

fn subtitle_store() -> PathBuf {
    data_folder().join("subtitles")
}

/// The AI subtitle kept for a film put away or about to be. A film only renamed was known by its plain name.
fn made(video: &Path) -> Option<PathBuf> {
    let size = std::fs::metadata(video).ok()?.len();
    Some(ai_subtitles::file(&subtitle_store(), &secret::plain(video), size)).filter(|p| p.is_file())
}

#[tauri::command]
pub fn secret_state(room: State<Room>) -> RoomState {
    RoomState { password_set: store::load::<secret::Lock>(&lock_file()).is_set(), open: room.is_open() }
}

/// The first password given becomes the password.
#[tauri::command]
pub async fn secret_unlock(room: State<'_, Room>, password: String) -> Result<bool, String> {
    let right = tauri::async_runtime::spawn_blocking(move || {
        let mut lock: secret::Lock = store::load(&lock_file());
        let changed = if lock.is_set() {
            if !lock.opens(&password) {
                return Ok(false);
            }
            lock.upgrade(&password)
        } else {
            // a file that cannot be read must not be taken for "no password yet"
            if lock_file().exists() || !lock.set(&password) {
                return Ok(false);
            }
            true
        };
        if changed {
            store::save(&lock_file(), &lock).map_err(|e| e.kind().to_string())?;
        }
        secret::open_room(&password);
        Ok::<_, String>(true)
    })
    .await
    .map_err(|e| e.to_string())??;
    if right {
        room.0.store(true, Ordering::SeqCst);
    }
    Ok(right)
}

#[tauri::command]
pub async fn secret_lock(
    room: State<'_, Room>,
    session: State<'_, Session>,
    music: State<'_, crate::session::Music>,
    jobs: State<'_, crate::subtitles::Jobs>,
) -> Result<(), String> {
    room.0.store(false, Ordering::SeqCst);
    jobs.stop_secret();
    for player in [session.inner(), &music.0] {
        player.ask(|player| {
            if player.current().is_some_and(secret::is_secret) {
                player.close();
            }
        });
    }
    secret::shut_room();
    Ok(())
}

#[tauri::command]
pub async fn secret_cards(room: State<'_, Room>, session: State<'_, Session>) -> Result<Vec<CardView>, String> {
    if !room.is_open() {
        return Ok(Vec::new());
    }
    let chosen = roots(&session)?;
    let history = session.ask(|p| p.history.clone()).unwrap_or_default();
    // folders put there before their names were hidden get numbers now that the room can tell what is what
    if let Ok(lock) = sealing_lock() {
        let at = chosen.clone();
        let moved = blocking(move || at.iter().flat_map(|root| stow::conceal_names(root, &lock)).collect::<Vec<_>>()).await?;
        for (from, to) in moved {
            let _ = ai_subtitles::moved(&subtitle_store(), &from, &to);
            session.forget_picture(&from);
            session.moved(from, to);
        }
    }
    let history = session.ask(|p| p.history.clone()).unwrap_or(history);
    blocking(move || with_progress(library::put_away_in(&chosen), &history)).await
}

/// The chosen folder the film is in: it goes into that folder's hidden one, never across drives.
fn root(chosen: &[PathBuf], film: &Path) -> PathBuf {
    folders::holding(chosen, film).or_else(|| chosen.first()).cloned().unwrap_or_default()
}

/// Moves a film put away into the hidden folder; what the app keeps about it follows.
async fn stowed(root: &Path, film: &Path, lock: std::sync::Arc<secret::Lock>) -> Result<Option<PathBuf>, String> {
    let (folder, from) = (root.to_path_buf(), film.to_path_buf());
    let Ok(kept) = blocking(move || stow::into(&folder, &from, &lock)).await? else { return Ok(None) };
    let _ = ai_subtitles::moved(&subtitle_store(), film, &kept);
    Ok(Some(kept))
}

fn failures(failed: usize) -> Result<(), String> {
    match failed {
        0 => Ok(()),
        n => Err(format!("ย้ายไม่ได้ {n} ไฟล์ (ไฟล์อาจเปิดอยู่ หรือมีชื่อซ้ำ)")),
    }
}

async fn blocking<T: Send + 'static>(work: impl FnOnce() -> T + Send + 'static) -> Result<T, String> {
    tauri::async_runtime::spawn_blocking(work).await.map_err(|e| e.to_string())
}

fn sealing_lock() -> Result<secret::Lock, String> {
    let lock: secret::Lock = store::load(&lock_file());
    match lock.can_seal() {
        true => Ok(lock),
        false => Err("กด Ctrl + Shift + H เพื่อตั้งหรือใส่รหัสผ่านก่อนหนึ่งครั้ง".into()),
    }
}

/// Encrypts the films, moves them into the hidden folder, then takes what the app knew about them off the main page. No password is asked for.
#[tauri::command]
pub async fn put_away(
    session: State<'_, Session>,
    jobs: State<'_, crate::subtitles::Jobs>,
    key: String,
    paths: Vec<String>,
) -> Result<(), String> {
    let lock = std::sync::Arc::new(sealing_lock()?);
    let chosen = roots(&session)?;
    let (mut failed, mut left) = (0, 0);
    // a series whose episodes are all put away one by one must not stay known either
    let series = paths.iter().filter_map(|p| Path::new(p).parent()).filter(|f| !chosen.iter().any(|root| root == f));
    let named: Vec<String> = series.map(|f| f.to_string_lossy().into_owned()).chain(paths.clone()).chain([key.clone()]).collect();
    crate::tmdb::forget(&named);
    for path in paths.iter().map(PathBuf::from) {
        jobs.stop(Some(&path));
        session.forget_picture(&path);
        let root = root(&chosen, &path);
        let (from, sealing) = (path.clone(), lock.clone());
        match blocking(move || secret::hide(&from, made(&from).as_deref(), &sealing)).await? {
            Ok(hidden) => {
                change_catalog(|c| c.set(&path.to_string_lossy(), Entry::default()))?;
                let kept = stowed(&root, &hidden, lock.clone()).await?;
                left += usize::from(kept.is_none());
                session.moved(path, kept.unwrap_or(hidden));
            }
            Err(_) => failed += 1,
        }
    }
    if failed == 0 {
        change_catalog(|c| c.set(&key, Entry::default()))?;
    }
    failures(failed)?;
    match left {
        0 => Ok(()),
        n => Err(format!("เก็บแล้ว แต่ย้ายเข้าโฟลเดอร์ห้องลับไม่ได้ {n} ไฟล์ (เปิดห้องลับ คลิกขวาเพื่อย้ายอีกครั้ง)")),
    }
}

/// Encrypts films that were put away when that only renamed them.
#[tauri::command]
pub async fn encrypt(room: State<'_, Room>, session: State<'_, Session>, paths: Vec<String>) -> Result<(), String> {
    if !room.is_open() {
        return Ok(());
    }
    let lock = std::sync::Arc::new(sealing_lock()?);
    let chosen = roots(&session)?;
    let mut failed = 0;
    for path in paths.iter().map(PathBuf::from).filter(|p| secret::is_secret(p)) {
        let root = root(&chosen, &path);
        let (from, sealing) = (path.clone(), lock.clone());
        match blocking(move || secret::hide(&from, made(&from).as_deref(), &sealing)).await? {
            Ok(hidden) => {
                let kept = stowed(&root, &hidden, lock.clone()).await?;
                session.moved(path, kept.unwrap_or(hidden));
            }
            Err(_) => failed += 1,
        }
    }
    failures(failed)
}

/// Moves films put away before there was a hidden folder into it.
#[tauri::command]
pub async fn stow_films(
    room: State<'_, Room>,
    session: State<'_, Session>,
    jobs: State<'_, crate::subtitles::Jobs>,
    paths: Vec<String>,
) -> Result<(), String> {
    if !room.is_open() {
        return Ok(());
    }
    let lock = std::sync::Arc::new(sealing_lock()?);
    let chosen = roots(&session)?;
    let mut failed = 0;
    for path in paths.iter().map(PathBuf::from).filter(|p| secret::is_secret(p)) {
        jobs.stop(Some(&path));
        session.forget_picture(&path);
        match stowed(&root(&chosen, &path), &path, lock.clone()).await? {
            Some(kept) => session.moved(path, kept),
            None => failed += 1,
        }
    }
    failures(failed)
}

#[tauri::command]
pub async fn take_out(
    room: State<'_, Room>,
    session: State<'_, Session>,
    jobs: State<'_, crate::subtitles::Jobs>,
    paths: Vec<String>,
) -> Result<(), String> {
    if !room.is_open() {
        return Ok(());
    }
    let chosen = roots(&session)?;
    let mut failed = 0;
    for path in paths.iter().map(PathBuf::from) {
        jobs.stop(Some(&path));
        // one made in the room is read while the film still has its key
        let sealed = ai_subtitles::existing(&subtitle_store(), &path).zip(ai_subtitles::text(&subtitle_store(), &path));
        session.forget_picture(&path);
        // back to where it was, then back under its own name
        let root = root(&chosen, &path);
        let (folder, from) = (root.clone(), path.clone());
        let Ok(back) = blocking(move || stow::out(&folder, &from)).await? else {
            failed += 1;
            continue;
        };
        let from = back.clone();
        match blocking(move || secret::reveal(&from)).await? {
            Ok(shown) => {
                // it came out beside the film: take it back into the app's folder
                let beside = shown.with_file_name(format!("{}.{}", playlist::title(&shown), ai_subtitles::MARKER));
                if let Ok(text) = std::fs::read_to_string(&beside) {
                    if ai_subtitles::save(&subtitle_store(), &shown, &text).is_ok() {
                        let _ = std::fs::remove_file(&beside);
                    }
                }
                if let Some((file, text)) = sealed {
                    if ai_subtitles::save(&subtitle_store(), &shown, &text).is_ok() {
                        let _ = std::fs::remove_file(file);
                    }
                }
                session.moved(path, shown)
            }
            Err(_) => {
                // it stays put away, so it goes back into the hidden folder
                if back != path {
                    let _ = sealing_lock().map(|lock| stow::into(&root, &back, &lock));
                }
                failed += 1
            }
        }
    }
    failures(failed)
}

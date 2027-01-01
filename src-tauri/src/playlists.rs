//! The listener's playlists, as the pages see them. Kept in `playlists.json`; only paths, never a song itself.

use crate::{
    secret::Room,
    session::{data_folder, Music, Session},
};
use serde::Serialize;
use std::{
    collections::HashMap,
    path::PathBuf,
    sync::{Mutex, MutexGuard, PoisonError},
};
use tauri::{AppHandle, Emitter, Manager, State};
use vioplay_core::{playlist, playlists::Playlists, store};

pub struct Lists {
    kept: Mutex<Playlists>,
    /// Who sings each song asked about, read once a run.
    artists: Mutex<HashMap<PathBuf, Option<String>>>,
}

fn file() -> PathBuf {
    data_folder().join("playlists.json")
}

impl Lists {
    pub fn load() -> Lists {
        let mut kept: Playlists = store::load(&file());
        kept.tidy();
        Lists { kept: Mutex::new(kept), artists: Mutex::default() }
    }

    fn lock(&self) -> MutexGuard<'_, Playlists> {
        self.kept.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// The player's thread says which song is on.
    pub fn heard(&self, song: &str, from: &str) {
        let mut kept = self.lock();
        if kept.heard(song.as_ref(), from) {
            let _ = store::save(&file(), &*kept);
        }
    }
}

/// Changes the playlists, saves them and tells every window.
fn change<T>(app: &AppHandle, change: impl FnOnce(&mut Playlists) -> T) -> Result<T, String> {
    let lists = app.state::<Lists>();
    let done = {
        let mut kept = lists.lock();
        let done = change(&mut kept);
        store::save(&file(), &*kept).map_err(|_| "บันทึกเพลย์ลิสต์ไม่ได้".to_string())?;
        done
    };
    let _ = app.emit("playlists-changed", ());
    Ok(done)
}

/// The songs of a list that can be played now.
fn playable(room: &Room, songs: &[PathBuf]) -> Vec<PathBuf> {
    songs.iter().filter(|s| playlist::is_audio(s) && room.allows(s) && s.is_file()).cloned().collect()
}

/// A playlist being played follows what is done to it.
fn follow(app: &AppHandle, name: &str) {
    let Some(songs) = app.state::<Lists>().lock().get(name).map(|l| l.songs.clone()) else { return };
    let files = playable(&app.state::<Room>(), &songs);
    let name = name.to_string();
    app.state::<Music>().0.send(move |player, now| player.requeue(&name, files, now));
}

#[derive(Serialize)]
pub struct Song {
    path: PathBuf,
    name: String,
}

#[derive(Serialize)]
pub struct Shown {
    name: String,
    songs: Vec<Song>,
}

#[tauri::command]
pub fn get_playlists(lists: State<Lists>) -> Vec<Shown> {
    let song = |path: &PathBuf| Song { path: path.clone(), name: playlist::title(path) };
    lists.lock().lists.iter().map(|l| Shown { name: l.name.clone(), songs: l.songs.iter().map(song).collect() }).collect()
}

#[tauri::command]
pub fn playlist_create(app: AppHandle, name: String) -> Result<String, String> {
    change(&app, |all| all.create(&name))?.map_err(Into::into)
}

#[tauri::command]
pub fn playlist_rename(app: AppHandle, old: String, new: String) -> Result<String, String> {
    let new = change(&app, |all| all.rename(&old, &new))??;
    let renamed = new.clone();
    app.state::<Music>().0.send(move |player, _| player.relist(&old, &renamed));
    Ok(new)
}

#[tauri::command]
pub fn playlist_delete(app: AppHandle, name: String) -> Result<(), String> {
    change(&app, |all| all.delete(&name))
}

#[tauri::command]
pub fn playlist_add(app: AppHandle, name: String, paths: Vec<PathBuf>) -> Result<(), String> {
    change(&app, |all| all.add(&name, &paths))?;
    follow(&app, &name);
    Ok(())
}

#[tauri::command]
pub fn playlist_remove(app: AppHandle, name: String, path: PathBuf) -> Result<(), String> {
    change(&app, |all| all.remove(&name, &path))?;
    follow(&app, &name);
    Ok(())
}

#[tauri::command]
pub fn playlist_move(app: AppHandle, name: String, path: PathBuf, to: usize) -> Result<(), String> {
    change(&app, |all| all.move_song(&name, &path, to))?;
    follow(&app, &name);
    Ok(())
}

#[tauri::command]
pub fn playlist_sort(app: AppHandle, name: String) -> Result<(), String> {
    change(&app, |all| all.sort(&name))?;
    follow(&app, &name);
    Ok(())
}

fn play(session: &Session, room: &Room, lists: &Lists, name: String, song: PathBuf) -> Result<(), String> {
    if !(room.allows(&song) && song.is_file()) {
        return Err("ไม่พบไฟล์".into());
    }
    let songs = lists.lock().get(&name).map(|l| l.songs.clone());
    match songs {
        Some(songs) => {
            let files = playable(room, &songs);
            session.send(move |player, now| player.open_list(&name, files, &song, now));
        }
        None => session.send(move |player, now| player.open(&song, now)),
    }
    Ok(())
}

#[tauri::command]
pub fn play_playlist(
    music: State<Music>, room: State<Room>, lists: State<Lists>, name: String, path: PathBuf,
) -> Result<(), String> {
    play(&music.0, &room, &lists, name, path)
}

/// Opens the music window on what is playing, or else goes on with the music of last time. False when there is none, so
/// that a file has to be chosen.
#[tauri::command]
pub async fn music_resume(app: AppHandle) -> Result<bool, String> {
    tauri::async_runtime::spawn_blocking(move || {
        let (music, room, lists) = (app.state::<Music>(), app.state::<Room>(), app.state::<Lists>());
        if music.0.ask(|player| player.current().is_some()) != Some(true) {
            let found = lists.lock().resume(|s| playlist::is_audio(s) && s.is_file() && room.allows(s));
            if !found.is_some_and(|(name, song)| play(&music.0, &room, &lists, name, song).is_ok()) {
                return false;
            }
        }
        crate::windows::show_music(&app);
        true
    })
    .await
    .map_err(|e| e.to_string())
}

/// The artist written in each file, for the second line of the song list.
#[tauri::command]
pub async fn track_artists(app: AppHandle, paths: Vec<PathBuf>) -> Result<Vec<Option<String>>, String> {
    tauri::async_runtime::spawn_blocking(move || {
        let (lists, room) = (app.state::<Lists>(), app.state::<Room>());
        paths
            .into_iter()
            .map(|path| {
                if !(playlist::is_audio(&path) && room.allows(&path) && path.is_file()) {
                    return None;
                }
                let known = lists.artists.lock().ok().and_then(|a| a.get(&path).cloned());
                known.unwrap_or_else(|| {
                    let artist = crate::music::tags_of(&path).artist;
                    if let Ok(mut artists) = lists.artists.lock() {
                        artists.insert(path, artist.clone());
                    }
                    artist
                })
            })
            .collect()
    })
    .await
    .map_err(|e| e.to_string())
}

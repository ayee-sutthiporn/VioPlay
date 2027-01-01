//! The player lives on a thread of its own: libVLC's `stop` can deadlock when it is called from the thread that owns the
//! video window. Commands post closures to that thread; it reports back with a `snapshot` event.

use serde::Serialize;
use std::{
    path::{Path, PathBuf},
    sync::{
        mpsc::{self, RecvTimeoutError, Sender},
        Mutex,
    },
    time::{Duration, Instant, SystemTime, UNIX_EPOCH},
};
use tauri::{AppHandle, Emitter, Manager, State, WebviewWindow};
use vioplay_core::{
    import,
    lengths::Lengths,
    pictures,
    player::{Player, Snapshot},
    playlist,
    settings::{Prefs, Settings},
    store,
};
use vioplay_core::settings::EngineOptions;
use vioplay_vlc::{AudioDevice, VlcEngine};
use crate::{playlists::Lists, secret::Room};

type Action = Box<dyn FnOnce(&mut Player<VlcEngine>, u64) + Send>;

enum Message {
    Do(Action),
    Quit(Sender<()>),
}

#[derive(Serialize, Clone, Default)]
struct View {
    #[serde(flatten)]
    snapshot: Snapshot,
    playlist_open: bool,
    playlist_width: f64,
    fullscreen: bool,
    maximized: bool,
    error: Option<String>,
}

/// Films and songs each have a player of their own, so that both can go at once. `Session` is the film's; this is the
/// songs'. It keeps its own volume and order of play, and writes neither the settings nor the places in films.
pub struct Music(pub Session);

#[derive(Clone, Copy, PartialEq)]
pub enum Role {
    Film,
    Music,
}

/// The player that the window asking belongs to.
pub(crate) fn of(window: &WebviewWindow) -> &Session {
    match window.label() {
        crate::shape::PLAYER | crate::shape::LIST | crate::mini::LABEL => &window.state::<Music>().inner().0,
        _ => window.state::<Session>().inner(),
    }
}

pub struct Session {
    role: Role,
    tx: Option<Sender<Message>>,
    libvlc: PathBuf,
    /// Set when the player could not start; the window then only shows why.
    error: Option<String>,
    files: std::sync::Arc<Mutex<Vec<PathBuf>>>,
    lengths: std::sync::Arc<Mutex<Lengths>>,
}

pub(crate) fn libvlc_folder() -> PathBuf {
    if let Some(folder) = std::env::var_os("VIOPLAY_LIBVLC") {
        return folder.into();
    }
    let exe = std::env::current_exe().unwrap_or_default();
    let beside = exe.parent().map(|p| p.join("libvlc")).unwrap_or_default();
    if beside.join("libvlc.dll").exists() {
        return beside;
    }
    exe.ancestors().map(|a| a.join("vendor").join("libvlc")).find(|f| f.join("libvlc.dll").exists()).unwrap_or(beside)
}

pub(crate) fn data_folder() -> PathBuf {
    PathBuf::from(std::env::var_os("APPDATA").unwrap_or_default()).join("VioPlay")
}

/// What the viewer chose for this player: each has its own file.
fn write_prefs(data: &Path, player: &Player<VlcEngine>, role: Role) {
    let name = if role == Role::Music { "music.json" } else { "player.json" };
    let _ = store::save(&data.join(name), &player.prefs);
}

fn write(data: &Path, player: &Player<VlcEngine>, role: Role) {
    write_prefs(data, player, role);
    if role == Role::Music {
        return;
    }
    let _ = store::save(&data.join("settings.json"), &player.settings);
    let _ = store::save(&data.join("history.json"), &player.history);
}

impl Session {
    pub fn start(app: AppHandle, video: isize, role: Role) -> Session {
        let libvlc = libvlc_folder();
        let files = std::sync::Arc::new(Mutex::new(Vec::new()));
        let (tx, rx) = mpsc::channel::<Message>();
        let (ready, started) = mpsc::channel();
        let (folder, listed) = (libvlc.clone(), files.clone());
        std::thread::spawn(move || {
            let data = data_folder();
            if let Some(appdata) = data.parent().filter(|_| role == Role::Film) {
                import::from_old(&appdata.join("MyPlayer"), &data);
            }
            let mut settings: Settings = store::load(&data.join("settings.json"));
            settings.clamp();
            // the songs' player begins with what was set while there was only one
            let kept = data.join("music.json");
            let kept = if role == Role::Music && kept.is_file() { kept } else { data.join("player.json") };
            let prefs: Prefs = store::load(&kept);
            let engine = match VlcEngine::with_options(&folder, video, &settings.engine_options(prefs.hdr_to_sdr)) {
                Ok(engine) => engine,
                Err(_) => return ready.send(false).unwrap_or_default(),
            };
            let _ = ready.send(true);
            let mut player = Player::new(engine, settings, prefs, store::load(&data.join("history.json")));
            player.subtitle_store = Some(data.join("subtitles"));
            // so that shuffling differs from run to run
            player.seed = SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |t| t.as_nanos() as u64);
            let clock = Instant::now();
            let mut heard = String::new();
            loop {
                let message = rx.recv_timeout(Duration::from_millis(200));
                let now = clock.elapsed().as_millis() as u64;
                match message {
                    Ok(Message::Do(action)) => action(&mut player, now),
                    Ok(Message::Quit(done)) => {
                        player.remember();
                        write(&data, &player, role);
                        let _ = done.send(());
                        break;
                    }
                    Err(RecvTimeoutError::Disconnected) => break,
                    Err(RecvTimeoutError::Timeout) => {}
                }
                let snapshot = player.tick(now);
                if snapshot.save {
                    write(&data, &player, role);
                }
                if snapshot.music && snapshot.path != heard {
                    heard.clone_from(&snapshot.path);
                    app.state::<Lists>().heard(&heard, &snapshot.list);
                }
                if let Ok(mut listed) = listed.lock() {
                    listed.clone_from(&player.files().to_vec());
                }
                let main = app.get_webview_window("main").filter(|_| role == Role::Film);
                let view = View {
                    playlist_open: player.prefs.playlist_open,
                    playlist_width: player.prefs.playlist_width,
                    fullscreen: main.as_ref().and_then(|w| w.is_fullscreen().ok()).unwrap_or(false),
                    maximized: main.as_ref().and_then(|w| w.is_maximized().ok()).unwrap_or(false),
                    error: None,
                    snapshot,
                };
                if role == Role::Film {
                    let _ = app.emit_to("controls", "snapshot", view);
                    continue;
                }
                if crate::mini::shown(&app) {
                    let _ = app.emit_to(crate::mini::LABEL, "snapshot", view.clone());
                }
                let _ = app.emit_to(crate::shape::LIST, "snapshot", view.clone());
                let _ = app.emit_to(crate::shape::PLAYER, "snapshot", view);
            }
        });
        let running = started.recv().unwrap_or(false);
        Session {
            role,
            tx: running.then_some(tx),
            libvlc,
            error: (!running).then(|| "ไม่พบ libVLC".to_string()),
            files,
            lengths: std::sync::Arc::new(Mutex::new(store::load(&data_folder().join("cache").join("lengths.json")))),
        }
    }

    pub(crate) fn send(&self, action: impl FnOnce(&mut Player<VlcEngine>, u64) + Send + 'static) {
        if let Some(tx) = &self.tx {
            let _ = tx.send(Message::Do(Box::new(action)));
        }
    }

    /// A choice of the viewer's: done, and written down at once.
    pub(crate) fn change(&self, action: impl FnOnce(&mut Player<VlcEngine>) + Send + 'static) {
        let role = self.role;
        self.send(move |player, _| {
            action(player);
            write_prefs(&data_folder(), player, role);
        });
    }

    /// Runs `question` on the player thread and waits for the answer; None when there is no player.
    pub(crate) fn ask<T: Send + 'static>(&self, question: impl FnOnce(&mut Player<VlcEngine>) -> T + Send + 'static) -> Option<T> {
        let (tx, rx) = mpsc::channel();
        self.send(move |player, _| {
            let _ = tx.send(question(player));
        });
        rx.recv_timeout(Duration::from_secs(2)).ok()
    }

    /// Lengths of files, read once each on a second engine that never plays anything, and kept between runs.
    pub(crate) async fn read_lengths(&self, files: Vec<PathBuf>) -> Result<Vec<Option<i64>>, String> {
        let (cache, libvlc) = (self.lengths.clone(), self.libvlc.clone());
        tauri::async_runtime::spawn_blocking(move || {
            let mut engine = None;
            let mut added = false;
            let found = files
                .iter()
                .map(|file| {
                    if let Some(known) = cache.lock().ok().and_then(|c| c.get(file)) {
                        return Some(known);
                    }
                    let length = if playlist::is_audio(file) {
                        crate::music::duration_ms(file)
                    } else {
                        if engine.is_none() {
                            engine = VlcEngine::new(&libvlc, 0, &[]).ok();
                        }
                        engine.as_ref().and_then(|e| e.duration_ms(file))
                    };
                    if let (Some(length), Ok(mut cache)) = (length, cache.lock()) {
                        cache.put(file, length);
                        added = true;
                    }
                    length
                })
                .collect();
            if added {
                if let Ok(cache) = cache.lock() {
                    let _ = store::save(&data_folder().join("cache").join("lengths.json"), &*cache);
                }
            }
            found
        })
        .await
        .map_err(|e| e.to_string())
    }

    /// Removes the card picture of a film from the disk, before the film is renamed.
    pub(crate) fn forget_picture(&self, video: &Path) {
        let Ok(mut known) = self.lengths.lock() else { return };
        let at = known.get(video).unwrap_or(0) / 10;
        if let Some(file) = pictures::cached(&data_folder().join("cache").join("pictures"), video, at) {
            let _ = std::fs::remove_file(file);
        }
        known.forget(video);
        let _ = store::save(&data_folder().join("cache").join("lengths.json"), &*known);
    }

    /// A film was renamed: its place goes with it.
    pub(crate) fn moved(&self, from: PathBuf, to: PathBuf) {
        self.ask(move |player| {
            player.history.rename(&from, &to);
            let _ = store::save(&data_folder().join("history.json"), &player.history);
        });
    }

    /// Stops what is playing; the player stays ready for the next.
    pub(crate) fn stop(&self) {
        let role = self.role;
        self.send(move |player, _| {
            player.close();
            write(&data_folder(), player, role);
        });
    }

    /// Records where the film is before the app goes away.
    pub fn close(&self) {
        let (done, finished) = mpsc::channel();
        if self.tx.as_ref().is_some_and(|tx| tx.send(Message::Quit(done)).is_ok()) {
            let _ = finished.recv_timeout(Duration::from_secs(3));
        }
    }
}

/// A song goes to the music window and a film to the film window, wherever it was asked for.
#[tauri::command]
pub async fn open_path(window: WebviewWindow, path: String) -> Result<(), String> {
    let (app, from_film) = (window.app_handle().clone(), window.label() == "controls");
    tauri::async_runtime::spawn_blocking(move || crate::windows::open(&app, path.into(), from_film))
        .await
        .map_err(|e| e.to_string())
}

#[tauri::command]
pub fn toggle(window: WebviewWindow) {
    let session = of(&window);
    session.send(|player, _| player.toggle());
}

#[tauri::command]
pub fn seek_to(window: WebviewWindow, ms: i64) {
    let session = of(&window);
    session.send(move |player, _| player.seek_to(ms));
}

#[tauri::command]
pub fn seek_by(window: WebviewWindow, ms: i64) {
    let session = of(&window);
    session.send(move |player, _| player.seek_by(ms));
}

#[tauri::command]
pub fn set_volume(window: WebviewWindow, percent: i32) {
    let session = of(&window);
    session.send(move |player, _| player.set_volume(percent));
}

#[tauri::command]
pub fn toggle_mute(window: WebviewWindow) {
    let session = of(&window);
    session.send(|player, _| player.toggle_mute());
}

#[tauri::command]
pub fn set_rate(window: WebviewWindow, rate: f32) {
    let session = of(&window);
    session.send(move |player, _| player.set_rate(rate));
}

#[tauri::command]
pub fn select_audio(session: State<Session>, id: i32) {
    session.send(move |player, _| player.select_audio(id));
}

#[tauri::command]
pub fn select_subtitle(session: State<Session>, id: i32) {
    session.send(move |player, _| player.select_subtitle(id));
}

#[tauri::command]
pub fn step(window: WebviewWindow, offset: i32) {
    let session = of(&window);
    session.send(move |player, now| player.step(offset, now));
}

#[tauri::command]
pub fn jump(window: WebviewWindow, index: usize) {
    let session = of(&window);
    session.send(move |player, now| player.jump(index, now));
}

#[tauri::command]
pub fn set_shuffle(window: WebviewWindow, on: bool) {
    let session = of(&window);
    session.change(move |player| player.set_shuffle(on));
}

#[tauri::command]
pub fn set_repeat(window: WebviewWindow, mode: String) {
    let session = of(&window);
    session.change(move |player| player.set_repeat(&mode));
}

#[tauri::command]
pub fn set_playlist(session: State<Session>, open: bool, width: f64) {
    session.send(move |player, _| {
        player.prefs.playlist_open = open;
        player.prefs.playlist_width = width;
        player.prefs.clamp();
        let _ = store::save(&data_folder().join("player.json"), &player.prefs);
    });
}

#[tauri::command]
pub async fn get_settings(session: State<'_, Session>) -> Result<Settings, String> {
    let (tx, rx) = mpsc::channel();
    session.send(move |player, _| {
        let _ = tx.send(player.settings.clone());
    });
    Ok(rx.recv_timeout(Duration::from_secs(2)).unwrap_or_default())
}

#[tauri::command]
pub fn set_settings(window: WebviewWindow, session: State<Session>, music: State<Music>, mut settings: Settings) {
    settings.clamp();
    let (folder, video) = (session.libvlc.clone(), video_window(&window));
    let for_songs = settings.clone();
    session.send(move |player, now| {
        settings.main_folder = player.settings.main_folder.clone();
        settings.folders = player.settings.folders.clone();
        apply(player, settings, &folder, video, now);
        let _ = store::save(&data_folder().join("settings.json"), &player.settings);
    });
    let folder = music.0.libvlc.clone();
    music.0.send(move |player, now| apply(player, for_songs, &folder, 0, now));
    // the other window takes up the new language and steps
    let _ = window.emit("settings-changed", ());
}

fn apply(player: &mut Player<VlcEngine>, settings: Settings, folder: &Path, video: isize, now: u64) {
    let before = player.settings.engine_options(player.prefs.hdr_to_sdr);
    player.settings = settings;
    let after = player.settings.engine_options(player.prefs.hdr_to_sdr);
    if after != before {
        renew(player, folder, video, &after, now);
    }
    player.set_volume_limit();
}

fn video_window(window: &WebviewWindow) -> isize {
    window.state::<crate::windows::Video>().0
}

fn renew(player: &mut Player<VlcEngine>, folder: &Path, video: isize, options: &EngineOptions, now: u64) {
    if let Ok(engine) = VlcEngine::with_options(folder, video, options) {
        player.replace_engine(engine, now);
    }
}

#[tauri::command]
pub fn set_hdr_to_sdr(window: WebviewWindow, session: State<Session>, on: bool) {
    let (folder, video) = (session.libvlc.clone(), video_window(&window));
    session.send(move |player, now| {
        player.prefs.hdr_to_sdr = on;
        let options = player.settings.engine_options(on);
        renew(player, &folder, video, &options, now);
    });
}

#[tauri::command]
pub fn delay_subtitle(session: State<Session>, ms: i64) {
    session.send(move |player, _| player.delay_subtitle(ms));
}

#[tauri::command]
pub fn delay_audio(session: State<Session>, ms: i64) {
    session.send(move |player, _| player.delay_audio(ms));
}

#[tauri::command]
pub fn set_aspect(session: State<Session>, aspect: String) {
    session.send(move |player, _| player.set_aspect(&aspect));
}

#[tauri::command]
pub fn set_picture_mode(session: State<Session>, mode: String) {
    session.send(move |player, _| player.set_picture_mode(&mode));
}

#[tauri::command]
pub fn set_adjust(session: State<Session>, adjust: [f32; 4]) {
    session.send(move |player, _| player.set_adjust(adjust));
}

#[tauri::command]
pub fn set_audio_mode(window: WebviewWindow, mode: String) {
    of(&window).change(move |player| player.set_audio_mode(&mode));
}

#[tauri::command]
pub fn add_subtitle(session: State<Session>, path: String) {
    let path = PathBuf::from(path);
    if playlist::is_subtitle(&path) && path.is_file() {
        session.send(move |player, _| player.add_subtitle(&path));
    }
}

#[tauri::command]
pub async fn audio_devices(session: State<'_, Session>) -> Result<Vec<AudioDevice>, String> {
    Ok(session.ask(|player| player.engine.audio_devices()).unwrap_or_default())
}

#[tauri::command]
pub fn toggle_fullscreen(window: WebviewWindow) {
    if let Some(main) = window.get_webview_window("main") {
        let full = main.is_fullscreen().unwrap_or(false);
        let _ = main.set_fullscreen(!full);
    }
}

#[tauri::command]
pub fn drag_window(window: WebviewWindow) {
    // the controls lie over the film's window: that is the one to move
    let moved = if window.label() == "controls" { window.get_webview_window("main") } else { Some(window) };
    if let Some(moved) = moved.filter(|w| !w.is_fullscreen().unwrap_or(false)) {
        let _ = moved.start_dragging();
    }
}

#[tauri::command]
pub fn startup_file() -> Option<String> {
    // a song has already gone to the music window
    std::env::args().nth(1).filter(|path| !playlist::is_audio(Path::new(path)))
}

#[tauri::command]
pub fn startup_error(session: State<Session>) -> Option<String> {
    session.error.clone()
}

#[tauri::command]
pub fn close_player(window: WebviewWindow) {
    let session = of(&window);
    session.stop();
}

/// The songs of the queue, so that one of them can be put in a playlist.
#[tauri::command]
pub fn queue_paths(window: WebviewWindow) -> Vec<PathBuf> {
    let session = of(&window);
    session.files.lock().map(|f| f.clone()).unwrap_or_default()
}

/// Lengths of the songs of a playlist that is not being played.
#[tauri::command]
pub async fn song_lengths(session: State<'_, Session>, room: State<'_, Room>, paths: Vec<PathBuf>) -> Result<Vec<Option<i64>>, String> {
    let paths = paths.into_iter().map(|p| if playlist::is_audio(&p) && room.allows(&p) { p } else { PathBuf::new() });
    session.read_lengths(paths.collect()).await
}

/// Lengths of the files in the playlist. The film's player keeps them all, so that one file is written by one hand.
#[tauri::command]
pub async fn durations(window: WebviewWindow) -> Result<Vec<Option<i64>>, String> {
    let files = of(&window).files.lock().map(|f| f.clone()).unwrap_or_default();
    window.state::<Session>().read_lengths(files).await
}

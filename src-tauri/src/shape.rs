//! The shapes of the app's windows while a song plays: the tall player, and the song list when it is pulled out into a
//! window of its own. That window belongs to the player, so Windows minimises and closes it with it; here it is kept
//! against the player's side, and dragged. No lock is held while a window is being changed: changing one raises events
//! on the windows' thread, which may want the same lock.

use crate::session::data_folder;
use serde::{Deserialize, Serialize};
use std::{
    path::PathBuf,
    sync::{
        atomic::{AtomicBool, Ordering},
        Mutex, MutexGuard, PoisonError,
    },
    thread,
    time::{Duration, Instant},
};
use tauri::{
    AppHandle, Emitter, LogicalSize, Manager, PhysicalPosition, PhysicalSize, State, WebviewUrl, WebviewWindow,
    WebviewWindowBuilder, WindowEvent,
};
use vioplay_core::{
    dock::{self, Rect, Side},
    store,
};
use windows_sys::Win32::UI::{
    Input::KeyboardAndMouse::{GetAsyncKeyState, VK_LBUTTON, VK_RBUTTON},
    WindowsAndMessaging::{GetSystemMetrics, SM_SWAPBUTTON},
};

const LIST: &str = "songs";
const SMALLEST: (f64, f64) = (360.0, 660.0);
/// The smallest of the video window, as in tauri.conf.json.
const SMALLEST_VIDEO: (f64, f64) = (640.0, 360.0);
/// How near an edge has to come to snap, in logical pixels.
const NEAR: f64 = 28.0;

/// What is remembered between runs, sizes in logical pixels and places in screen pixels.
#[derive(Clone, Copy, Serialize, Deserialize)]
#[serde(default)]
struct Kept {
    /// The player with the list inside it.
    width: f64,
    height: f64,
    /// Where the list is, and its own window when it has one.
    side: Side,
    list_x: i32,
    list_y: i32,
    list_width: f64,
    list_height: f64,
    /// The player without the list.
    head: f64,
}

impl Default for Kept {
    fn default() -> Self {
        Kept { width: 420.0, height: 860.0, side: Side::Inside, list_x: 0, list_y: 0, list_width: 420.0, list_height: 560.0, head: 330.0 }
    }
}

/// What the window was before it took the shape of a music player.
#[derive(Clone, Copy)]
struct Before {
    size: PhysicalSize<u32>,
    maximized: bool,
}

pub struct Shape {
    before: Mutex<Option<Before>>,
    kept: Mutex<Kept>,
    dragging: AtomicBool,
}

fn file() -> PathBuf {
    data_folder().join("window.json")
}

fn lock<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(PoisonError::into_inner)
}

impl Shape {
    pub fn load() -> Shape {
        Shape { before: Mutex::new(None), kept: Mutex::new(store::load(&file())), dragging: AtomicBool::new(false) }
    }

    fn kept(&self) -> Kept {
        *lock(&self.kept)
    }

    fn music(&self) -> bool {
        lock(&self.before).is_some()
    }

    fn change(&self, change: impl FnOnce(&mut Kept)) {
        let mut kept = lock(&self.kept);
        change(&mut kept);
        let _ = store::save(&file(), &*kept);
    }
}

fn player(app: &AppHandle) -> Option<WebviewWindow> {
    app.get_webview_window("main")
}

fn list(app: &AppHandle) -> Option<WebviewWindow> {
    app.get_webview_window(LIST)
}

fn scale(window: &WebviewWindow) -> f64 {
    window.scale_factor().unwrap_or(1.0)
}

/// What is seen of the player: its frame has an unseen border for resizing around it.
fn seen(window: &WebviewWindow) -> Option<Rect> {
    let (at, size) = (window.inner_position().ok()?, window.inner_size().ok()?);
    Some(Rect { x: at.x, y: at.y, width: size.width as i32, height: size.height as i32 })
}

fn screen(window: &WebviewWindow) -> Option<Rect> {
    let monitor = window.current_monitor().ok()??;
    let area = monitor.work_area();
    Some(Rect { x: area.position.x, y: area.position.y, width: area.size.width as i32, height: area.size.height as i32 })
}

fn put(window: &WebviewWindow, at: Rect) {
    let _ = window.set_position(PhysicalPosition::new(at.x, at.y));
}

/// Writes down the size of the player, and of the list, as the viewer left them.
fn remember(app: &AppHandle) {
    let shape = app.state::<Shape>();
    let apart = shape.kept().side.apart();
    if let Some(main) = player(app).filter(|w| !w.is_maximized().unwrap_or(true) && !w.is_minimized().unwrap_or(true)) {
        if let Ok(size) = main.inner_size() {
            let size = size.to_logical::<f64>(scale(&main));
            shape.change(|k| {
                k.width = size.width;
                if !apart {
                    k.height = size.height;
                }
            });
        }
    }
    let Some(list) = list(app).filter(|w| w.is_visible().unwrap_or(false) && !w.is_minimized().unwrap_or(true)) else { return };
    if let (Ok(at), Ok(size)) = (list.outer_position(), list.outer_size()) {
        let size = size.to_logical::<f64>(scale(&list));
        shape.change(|k| (k.list_x, k.list_y, k.list_width, k.list_height) = (at.x, at.y, size.width, size.height));
    }
}

/// Gives the player a size, no larger than the screen and wholly on it.
fn place(main: &WebviewWindow, mut size: PhysicalSize<u32>) {
    let Some(area) = screen(main) else {
        let _ = main.set_size(size);
        return;
    };
    size.width = size.width.min(area.width as u32);
    size.height = size.height.min(area.height as u32);
    let _ = main.set_size(size);
    if let Ok(at) = main.outer_position() {
        let now = dock::onto(area, Rect { x: at.x, y: at.y, width: size.width as i32, height: size.height as i32 });
        put(main, now);
    }
}

/// With the list inside it the player is tall and free to resize; without, it is as high as what is left.
fn tall(main: &WebviewWindow, kept: Kept) {
    let scale = scale(main);
    let apart = kept.side.apart();
    let _ = main.set_max_size(None::<LogicalSize<f64>>);
    let lowest = if apart { kept.head } else { SMALLEST.1 };
    let _ = main.set_min_size(Some(LogicalSize::new(SMALLEST.0, lowest)));
    if apart && main.is_maximized().unwrap_or(false) {
        let _ = main.unmaximize();
    }
    let _ = main.set_maximizable(!apart);
    let height = if apart { kept.head } else { kept.height.max(SMALLEST.1) };
    place(main, LogicalSize::new(kept.width.max(SMALLEST.0), height).to_physical(scale));
    if apart {
        let _ = main.set_max_size(Some(LogicalSize::new(10_000.0, kept.head)));
    }
}

fn tell(app: &AppHandle, apart: bool) {
    let _ = app.emit_to("controls", "songs-apart", apart);
}

/// The list's window, made the first time it is wanted. Not to be called on the windows' own thread: it would wait for itself.
fn window(app: &AppHandle) -> Option<WebviewWindow> {
    if let Some(window) = list(app) {
        return Some(window);
    }
    let main = player(app)?;
    let window = WebviewWindowBuilder::new(app, LIST, WebviewUrl::App("index.html".into()))
        .title("VioPlay")
        .owner(&main)
        .ok()?
        .decorations(false)
        .shadow(false)
        .skip_taskbar(true)
        .visible(false)
        .min_inner_size(280.0, 220.0)
        .build()
        .ok()?;
    let handle = app.clone();
    window.on_window_event(move |event| match event {
        // resized against the player's left side, it has to move to stay against it
        WindowEvent::Resized(_) if !handle.state::<Shape>().dragging.load(Ordering::Relaxed) => follow(&handle),
        WindowEvent::CloseRequested { api, .. } => {
            api.prevent_close();
            merge(&handle);
        }
        _ => {}
    });
    Some(window)
}

/// Shows the list's window where it was left.
pub fn show(app: &AppHandle) {
    let shape = app.state::<Shape>();
    let kept = shape.kept();
    if !kept.side.apart() || !shape.music() {
        return;
    }
    let (Some(window), Some(main)) = (window(app), player(app)) else { return };
    let _ = window.set_size(LogicalSize::new(kept.list_width, kept.list_height));
    let size = LogicalSize::new(kept.list_width, kept.list_height).to_physical::<i32>(scale(&main));
    let free = Rect { x: kept.list_x, y: kept.list_y, width: size.width, height: size.height };
    let beside = seen(&main).and_then(|p| Some((p, dock::beside(p, kept.side, size.width, size.height)?)));
    let at = match beside {
        Some((player, list)) => on_screen_together(&main, player, list),
        None => screen(&window).map_or(free, |s| dock::onto(s, free)),
    };
    put(&window, at);
    let _ = window.show();
}

/// A list beside a player that stands at the edge of the screen would be off it: the two are moved over together.
/// Answers where the list then is.
fn on_screen_together(main: &WebviewWindow, player: Rect, list: Rect) -> Rect {
    let Some(screen) = screen(main) else { return list };
    let pair = Rect {
        x: player.x.min(list.x),
        y: player.y,
        width: player.width + list.width,
        height: player.height.max(list.height),
    };
    let moved = dock::onto(screen, pair);
    let (over, down) = (moved.x - pair.x, moved.y - pair.y);
    if let (true, Ok(at)) = ((over, down) != (0, 0), main.outer_position()) {
        let _ = main.set_position(PhysicalPosition::new(at.x + over, at.y + down));
    }
    Rect { x: list.x + over, y: list.y + down, ..list }
}

/// The player moved or changed size: a list against its side goes with it.
pub fn follow(app: &AppHandle) {
    let Some(shape) = app.try_state::<Shape>() else { return };
    let side = shape.kept().side;
    let Some(main) = player(app) else { return };
    // without its list the player is only as high as its top: maximised it would be out of shape
    if side.apart() && shape.music() && main.is_maximized().unwrap_or(false) {
        let _ = main.unmaximize();
    }
    let Some(window) = list(app) else { return };
    if !window.is_visible().unwrap_or(false) || main.is_minimized().unwrap_or(true) {
        return;
    }
    if let (Some(player), Ok(size)) = (seen(&main), window.outer_size()) {
        if let Some(at) = dock::beside(player, side, size.width as i32, size.height as i32) {
            put(&window, at);
        }
    }
}

/// The list goes back inside the player.
fn merge(app: &AppHandle) {
    let shape = app.state::<Shape>();
    remember(app);
    shape.change(|k| k.side = Side::Inside);
    if let Some(window) = list(app) {
        let _ = window.hide();
    }
    if let (true, Some(main)) = (shape.music(), player(app)) {
        tall(&main, shape.kept());
    }
    tell(app, false);
}

/// The list leaves the player, keeping the size it had; the caller says where it goes.
fn part(app: &AppHandle, side: Side) -> Option<WebviewWindow> {
    let shape = app.state::<Shape>();
    if !shape.music() {
        return None;
    }
    let window = window(app)?;
    remember(app); // while the list is still inside, the player's full height is the one to keep
    shape.change(|k| k.side = side);
    let kept = shape.kept();
    let _ = window.set_size(LogicalSize::new(kept.list_width, kept.list_height));
    tall(&player(app)?, kept);
    tell(app, true);
    Some(window)
}

fn button_held() -> bool {
    unsafe {
        let button = if GetSystemMetrics(SM_SWAPBUTTON) != 0 { VK_RBUTTON } else { VK_LBUTTON };
        GetAsyncKeyState(button as i32) < 0
    }
}

/// Carries the list's window with the pointer until the button is let go, holding it to the player's sides as it comes
/// near, and then leaves it where it is.
fn carry(app: &AppHandle) {
    let shape = app.state::<Shape>();
    let Some(main) = player(app) else { return };
    let near = (NEAR * scale(&main)).round() as i32;
    let window = match list(app).filter(|w| w.is_visible().unwrap_or(false)) {
        Some(window) => window,
        None => {
            // pulled out of the player: it appears under the pointer, held by its heading
            let Some(window) = part(app, Side::Free) else { return };
            if let (Ok(pointer), Ok(size)) = (app.cursor_position(), window.outer_size()) {
                let lift = (16.0 * scale(&window)) as i32;
                let _ = window.set_position(PhysicalPosition::new(pointer.x as i32 - size.width as i32 / 2, pointer.y as i32 - lift));
            }
            let _ = window.show();
            window
        }
    };
    let (Ok(pointer), Ok(at)) = (app.cursor_position(), window.outer_position()) else { return };
    let grip = (pointer.x as i32 - at.x, pointer.y as i32 - at.y);
    let started = Instant::now();
    while button_held() && started.elapsed() < Duration::from_secs(60) {
        if let (Ok(pointer), Ok(size), Some(player)) = (app.cursor_position(), window.outer_size(), seen(&main)) {
            let free = Rect { x: pointer.x as i32 - grip.0, y: pointer.y as i32 - grip.1, width: size.width as i32, height: size.height as i32 };
            let side = dock::snap(player, free, near);
            let shown = match side {
                Side::Inside => Some(Rect { x: player.x, y: player.y + player.height, ..free }),
                side => dock::beside(player, side, free.width, free.height),
            };
            put(&window, shown.unwrap_or(free));
        }
        thread::sleep(Duration::from_millis(10));
    }
    let (Ok(at), Ok(size), Some(player)) = (window.outer_position(), window.outer_size(), seen(&main)) else { return };
    let dropped = Rect { x: at.x, y: at.y, width: size.width as i32, height: size.height as i32 };
    match dock::snap(player, dropped, near) {
        Side::Inside => merge(app),
        side => {
            shape.change(|k| k.side = side);
            remember(app);
            follow(app);
        }
    }
}

/// The app is closing while the music player is up.
pub fn closing(app: &AppHandle) {
    if app.try_state::<Shape>().is_some_and(|s| s.music()) {
        remember(app);
    }
}

#[tauri::command]
pub fn set_music_window(app: AppHandle, shape: State<Shape>, on: bool) {
    let Some(main) = player(&app) else { return };
    let before = *lock(&shape.before);
    match (on, before) {
        (true, None) => {
            let _ = main.set_fullscreen(false);
            let maximized = main.is_maximized().unwrap_or(false);
            if maximized {
                let _ = main.unmaximize();
            }
            let Ok(size) = main.inner_size() else { return };
            *lock(&shape.before) = Some(Before { size, maximized });
            tall(&main, shape.kept());
            // the list's window may have to be made, which this thread cannot wait for
            tauri::async_runtime::spawn_blocking(move || show(&app));
        }
        (false, Some(was)) => {
            remember(&app);
            *lock(&shape.before) = None;
            if let Some(window) = list(&app) {
                let _ = window.hide();
            }
            if main.is_maximized().unwrap_or(false) {
                let _ = main.unmaximize();
            }
            let _ = main.set_max_size(None::<LogicalSize<f64>>);
            let _ = main.set_maximizable(true);
            let _ = main.set_min_size(Some(LogicalSize::new(SMALLEST_VIDEO.0, SMALLEST_VIDEO.1)));
            place(&main, was.size);
            if was.maximized {
                let _ = main.maximize();
            }
        }
        _ => {}
    }
}

#[tauri::command]
pub fn songs_apart(shape: State<Shape>) -> bool {
    shape.kept().side.apart()
}

/// The heading of the list was dragged: out of the player, or around the screen.
#[tauri::command]
pub async fn songs_drag(app: AppHandle) -> Result<(), String> {
    if app.state::<Shape>().dragging.swap(true, Ordering::SeqCst) {
        return Ok(());
    }
    let carried = app.clone();
    let done = tauri::async_runtime::spawn_blocking(move || carry(&carried)).await;
    app.state::<Shape>().dragging.store(false, Ordering::SeqCst);
    done.map_err(|e| e.to_string())
}

/// Out to the player's side without dragging.
#[tauri::command]
pub async fn songs_pop(app: AppHandle) -> Result<(), String> {
    tauri::async_runtime::spawn_blocking(move || {
        if part(&app, Side::Right).is_some() {
            show(&app);
        }
    })
    .await
    .map_err(|e| e.to_string())
}

#[tauri::command]
pub fn songs_dock(app: AppHandle) {
    merge(&app);
}

/// The page says how high the player is without the list.
#[tauri::command]
pub fn fit_player(app: AppHandle, shape: State<Shape>, height: f64) {
    if !height.is_finite() {
        return;
    }
    shape.change(|k| k.head = height.clamp(200.0, 700.0));
    let kept = shape.kept();
    if let (true, true, Some(main)) = (shape.music(), kept.side.apart(), player(&app)) {
        tall(&main, kept);
    }
}

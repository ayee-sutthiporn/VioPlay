//! The windows of the songs: the tall music player, and the song list when it is pulled out into a window of its own.
//! A list put at the player's side is no window: the player lays itself out across, with the list in it. That window belongs to the player, so Windows minimises and closes it with it; here it is kept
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

pub const PLAYER: &str = "music";
pub const LIST: &str = "songs";
const SMALLEST: (f64, f64) = (360.0, 660.0);
/// The smallest of the player laid out across, with the list beside the song.
const SMALLEST_WIDE: (f64, f64) = (760.0, 500.0);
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
    /// Where the player was left, in screen pixels.
    at: Option<(i32, i32)>,
    /// Laid out across instead of down, with a size of its own.
    wide: bool,
    wide_width: f64,
    wide_height: f64,
    /// Across, the list is on the left of the song.
    list_left: bool,
}

impl Kept {
    /// Across, the list is always inside; where it was pulled out to is kept for the tall player.
    fn apart(&self) -> bool {
        !self.wide && self.side.apart()
    }
}

impl Default for Kept {
    fn default() -> Self {
        Kept { width: 420.0, height: 860.0, side: Side::Inside, list_x: 0, list_y: 0, list_width: 420.0, list_height: 560.0, head: 330.0, at: None, wide: false, wide_width: 920.0, wide_height: 540.0, list_left: false }
    }
}

pub struct Shape {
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
        let mut kept: Kept = store::load(&file());
        // before 0.12 a list at the side was a window stuck to the player
        if matches!(kept.side, Side::Left | Side::Right) {
            (kept.wide, kept.list_left, kept.side) = (true, kept.side == Side::Left, Side::Inside);
        }
        Shape { kept: Mutex::new(kept), dragging: AtomicBool::new(false) }
    }

    fn kept(&self) -> Kept {
        *lock(&self.kept)
    }

    fn change(&self, change: impl FnOnce(&mut Kept)) {
        let mut kept = lock(&self.kept);
        change(&mut kept);
        let _ = store::save(&file(), &*kept);
    }
}

fn player(app: &AppHandle) -> Option<WebviewWindow> {
    app.get_webview_window(PLAYER)
}

fn up(app: &AppHandle) -> bool {
    player(app).is_some_and(|w| w.is_visible().unwrap_or(false))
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
    let Kept { wide, .. } = shape.kept();
    let apart = shape.kept().apart();
    let seen = player(app).filter(|w| w.is_visible().unwrap_or(false) && !w.is_minimized().unwrap_or(true));
    if let Some(main) = seen {
        if let Ok(size) = main.inner_size() {
            let size = size.to_logical::<f64>(scale(&main));
            shape.change(|k| {
                if wide {
                    (k.wide_width, k.wide_height) = (size.width, size.height);
                    return;
                }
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
    let apart = kept.apart();
    let _ = main.set_max_size(None::<LogicalSize<f64>>);
    let lowest = if apart { kept.head } else { SMALLEST.1 };
    let smallest = if kept.wide { SMALLEST_WIDE } else { (SMALLEST.0, lowest) };
    let _ = main.set_min_size(Some(LogicalSize::new(smallest.0, smallest.1)));
    if main.is_maximized().unwrap_or(false) {
        let _ = main.unmaximize();
    }
    // the music player is a small window: it is never blown up to the whole screen
    let _ = main.set_maximizable(false);
    let height = if apart { kept.head } else { kept.height.max(SMALLEST.1) };
    let size = if kept.wide {
        LogicalSize::new(kept.wide_width.max(SMALLEST_WIDE.0), kept.wide_height.max(SMALLEST_WIDE.1))
    } else {
        LogicalSize::new(kept.width.max(SMALLEST.0), height)
    };
    place(main, size.to_physical(scale));
    if apart {
        let _ = main.set_max_size(Some(LogicalSize::new(10_000.0, kept.head)));
    }
}

/// How the music player is laid out, for its page.
#[derive(Serialize, Clone, Copy)]
pub struct Layout {
    apart: bool,
    wide: bool,
    left: bool,
}

fn layout(kept: Kept) -> Layout {
    Layout { apart: kept.apart(), wide: kept.wide, left: kept.list_left }
}

fn tell(app: &AppHandle) {
    let _ = app.emit_to(PLAYER, "player-layout", layout(app.state::<Shape>().kept()));
}

/// The music player's window, made the first time it is wanted. Not to be called on the windows' own thread.
fn build(app: &AppHandle) -> Option<WebviewWindow> {
    let window = WebviewWindowBuilder::new(app, PLAYER, WebviewUrl::App("index.html".into()))
        .title("VioPlay")
        .decorations(false)
        .maximizable(false)
        .center()
        .visible(false)
        .build()
        .ok()?;
    let handle = app.clone();
    window.on_window_event(move |event| match event {
        WindowEvent::Moved(_) => {
            // minimised, Windows parks it far off the screen: that is not a place to remember
            let at = player(&handle).filter(|_| up(&handle)).and_then(|w| w.outer_position().ok());
            if let Some(at) = at.filter(|at| at.x > -30_000) {
                handle.state::<Shape>().change(|k| k.at = Some((at.x, at.y)));
            }
        }
        WindowEvent::Resized(_) => keep_small(&handle),
        WindowEvent::CloseRequested { api, .. } => {
            api.prevent_close();
            crate::windows::close_music(&handle);
        }
        _ => {}
    });
    Some(window)
}

/// Brings the music player up, with its list where it was left. Not to be called on the windows' own thread.
pub fn open(app: &AppHandle) {
    let window = match player(app) {
        Some(window) => window,
        None => {
            let Some(window) = build(app) else { return };
            let kept = app.state::<Shape>().kept();
            if let Some((x, y)) = kept.at {
                let _ = window.set_position(PhysicalPosition::new(x, y));
            }
            tall(&window, kept);
            window
        }
    };
    if !window.is_visible().unwrap_or(false) {
        tall(&window, app.state::<Shape>().kept());
        let _ = window.show();
    }
    let _ = window.unminimize();
    let _ = window.set_focus();
    show(app);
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
    window.on_window_event(move |event| {
        if let WindowEvent::CloseRequested { api, .. } = event {
            api.prevent_close();
            merge(&handle);
        }
    });
    Some(window)
}

/// Shows the list's window where it was left.
pub fn show(app: &AppHandle) {
    let shape = app.state::<Shape>();
    let kept = shape.kept();
    if !kept.apart() || !up(app) {
        return;
    }
    let (Some(window), Some(main)) = (window(app), player(app)) else { return };
    let _ = window.set_size(LogicalSize::new(kept.list_width, kept.list_height));
    let size = LogicalSize::new(kept.list_width, kept.list_height).to_physical::<i32>(scale(&main));
    let free = Rect { x: kept.list_x, y: kept.list_y, width: size.width, height: size.height };
    put(&window, screen(&window).map_or(free, |s| dock::onto(s, free)));
    let _ = window.show();
}

/// The music player is a small window: it is never blown up to the whole screen.
fn keep_small(app: &AppHandle) {
    if let Some(main) = player(app).filter(|w| w.is_maximized().unwrap_or(false)) {
        let _ = main.unmaximize();
    }
}

/// The list goes back inside the player.
fn merge(app: &AppHandle) {
    let shape = app.state::<Shape>();
    remember(app); // in the layout it still has
    shape.change(|k| (k.side, k.wide) = (Side::Inside, false));
    if let Some(window) = list(app) {
        let _ = window.hide();
    }
    if let Some(main) = player(app) {
        tall(&main, shape.kept());
    }
    tell(app);
}

/// The list takes its place beside the song, on the side it was dropped at or else on the one it had.
fn widen(app: &AppHandle, left: Option<bool>) {
    let shape = app.state::<Shape>();
    let was = shape.kept();
    let Some(main) = player(app).filter(|_| !was.wide || left.is_some_and(|l| l != was.list_left)) else { return };
    remember(app);
    shape.change(|k| (k.wide, k.side, k.list_left) = (true, Side::Inside, left.unwrap_or(k.list_left)));
    let kept = shape.kept();
    if let Some(window) = list(app) {
        let _ = window.hide();
    }
    // a list put on the left grows the window that way
    if let (true, false, Ok(at), Ok(size)) = (kept.list_left, was.wide, main.outer_position(), main.inner_size()) {
        let grown = (kept.wide_width * scale(&main)) as i32 - size.width as i32;
        let _ = main.set_position(PhysicalPosition::new(at.x - grown.max(0), at.y));
    }
    tall(&main, kept);
    tell(app);
}

/// The list leaves the player, keeping the size it had; the caller says where it goes.
fn part(app: &AppHandle, side: Side) -> Option<WebviewWindow> {
    let shape = app.state::<Shape>();
    if !up(app) {
        return None;
    }
    let window = window(app)?;
    remember(app); // while the list is still inside, the player's full height is the one to keep
    shape.change(|k| (k.side, k.wide) = (side, false));
    let kept = shape.kept();
    let _ = window.set_size(LogicalSize::new(kept.list_width, kept.list_height));
    tall(&player(app)?, kept);
    tell(app);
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
        Side::Free => remember(app),
        side => widen(app, Some(side == Side::Left)),
    }
}

/// The music player is about to go.
pub fn closing(app: &AppHandle) {
    if app.try_state::<Shape>().is_some() {
        remember(app);
    }
}

#[tauri::command]
pub fn player_layout(shape: State<Shape>) -> Layout {
    layout(shape.kept())
}

/// Lays the player out across, or down again with the list inside. Each keeps the size it was left at.
#[tauri::command]
pub async fn set_player_wide(app: AppHandle, on: bool) -> Result<(), String> {
    tauri::async_runtime::spawn_blocking(move || {
        if on {
            return widen(&app, None);
        }
        if app.state::<Shape>().kept().wide {
            merge(&app);
        }
    })
    .await
    .map_err(|e| e.to_string())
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

/// To the player's side without dragging.
#[tauri::command]
pub async fn songs_pop(app: AppHandle) -> Result<(), String> {
    tauri::async_runtime::spawn_blocking(move || widen(&app, None)).await.map_err(|e| e.to_string())
}

#[tauri::command]
pub fn songs_dock(app: AppHandle) {
    merge(&app);
}

/// The page says how high the player is without the list.
#[tauri::command]
pub fn fit_player(app: AppHandle, shape: State<Shape>, height: f64) {
    // across, the top is as high as the window
    if !height.is_finite() || shape.kept().wide {
        return;
    }
    shape.change(|k| k.head = height.clamp(200.0, 700.0));
    let kept = shape.kept();
    if let (true, Some(main)) = (kept.apart(), player(&app)) {
        tall(&main, kept);
    }
}

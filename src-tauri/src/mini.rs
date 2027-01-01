//! The small player that floats over other windows while a song plays, as a bar or a round bubble. The big windows are
//! hidden meanwhile; the music is the player thread's and goes on by itself.

use crate::{session::data_folder, shape};
use serde::{Deserialize, Serialize};
use std::{path::PathBuf, sync::Mutex};
use tauri::{AppHandle, LogicalSize, Manager, PhysicalPosition, State, WebviewUrl, WebviewWindow, WebviewWindowBuilder, WindowEvent};
use vioplay_core::{
    dock::{self, Rect},
    store,
};

pub const LABEL: &str = "mini";
/// From the screen's corner the first time, in logical pixels.
const MARGIN: f64 = 16.0;

#[derive(Serialize, Deserialize, Clone, Default)]
#[serde(default)]
struct Kept {
    bubble: bool,
    /// Let other windows cover it. It floats above them unless the pin is taken out.
    loose: bool,
    /// Where it was left, in screen pixels.
    at: Option<(i32, i32)>,
}

pub struct Mini(Mutex<Kept>);

fn file() -> PathBuf {
    data_folder().join("mini.json")
}

impl Mini {
    pub fn load() -> Mini {
        Mini(Mutex::new(store::load(&file())))
    }

    fn kept(&self) -> Kept {
        self.0.lock().map(|k| k.clone()).unwrap_or_default()
    }

    fn change(&self, change: impl FnOnce(&mut Kept)) {
        if let Ok(mut kept) = self.0.lock() {
            change(&mut kept);
            let _ = store::save(&file(), &*kept);
        }
    }
}

fn size(bubble: bool) -> LogicalSize<f64> {
    if bubble {
        LogicalSize::new(150.0, 150.0)
    } else {
        LogicalSize::new(360.0, 96.0)
    }
}

pub fn shown(app: &AppHandle) -> bool {
    app.get_webview_window(LABEL).is_some_and(|w| w.is_visible().unwrap_or(false))
}

/// Puts the window at a size and wholly on the screen, where it was left or else in the lower right corner.
fn place(window: &WebviewWindow, bubble: bool, at: Option<(i32, i32)>) {
    let scale = window.scale_factor().unwrap_or(1.0);
    let wanted = size(bubble).to_physical::<i32>(scale);
    let _ = window.set_size(size(bubble));
    let monitor = window.current_monitor().ok().flatten().or_else(|| window.primary_monitor().ok().flatten());
    let Some(area) = monitor.map(|m| *m.work_area()) else { return };
    let screen = Rect { x: area.position.x, y: area.position.y, width: area.size.width as i32, height: area.size.height as i32 };
    let margin = (MARGIN * scale) as i32;
    let (x, y) = at.unwrap_or((screen.x + screen.width - wanted.width - margin, screen.y + screen.height - wanted.height - margin));
    let now = dock::onto(screen, Rect { x, y, width: wanted.width, height: wanted.height });
    let _ = window.set_position(PhysicalPosition::new(now.x, now.y));
}

/// Made the first time it is wanted. Not to be called on the windows' own thread: it would wait for itself.
fn window(app: &AppHandle) -> Option<WebviewWindow> {
    if let Some(window) = app.get_webview_window(LABEL) {
        return Some(window);
    }
    let window = WebviewWindowBuilder::new(app, LABEL, WebviewUrl::App("index.html".into()))
        .title("VioPlay")
        .transparent(true)
        .decorations(false)
        .shadow(false)
        .resizable(false)
        .maximizable(false)
        .always_on_top(!app.state::<Mini>().kept().loose)
        .visible(false)
        .build()
        .ok()?;
    let handle = app.clone();
    window.on_window_event(move |event| match event {
        // minimised, Windows parks it far off the screen: that is not a place to remember
        WindowEvent::Moved(at) if shown(&handle) && at.x > -30_000 => handle.state::<Mini>().change(|k| k.at = Some((at.x, at.y))),
        // closing the small player ends the music
        WindowEvent::CloseRequested { api, .. } => {
            api.prevent_close();
            crate::windows::close_music(&handle);
        }
        _ => {}
    });
    Some(window)
}

/// The music windows give way to the small one. Answers whether it is a bubble.
#[tauri::command]
pub async fn mini_open(app: AppHandle) -> Result<bool, String> {
    tauri::async_runtime::spawn_blocking(move || {
        let kept = app.state::<Mini>().kept();
        let small = window(&app).ok_or("เปิดมินิเพลเยอร์ไม่ได้")?;
        place(&small, kept.bubble, kept.at);
        let _ = small.unminimize();
        small.show().map_err(|_| "เปิดมินิเพลเยอร์ไม่ได้")?;
        let _ = small.set_focus();
        for label in [shape::LIST, shape::PLAYER] {
            if let Some(big) = app.get_webview_window(label) {
                let _ = big.hide();
            }
        }
        Ok::<_, &str>(kept.bubble)
    })
    .await
    .map_err(|e| e.to_string())?
    .map_err(Into::into)
}

/// Back to the music window. Nothing happens when the small one is not up.
#[tauri::command]
pub async fn mini_close(app: AppHandle) -> Result<(), String> {
    tauri::async_runtime::spawn_blocking(move || restore(&app)).await.map_err(|e| e.to_string())
}

/// Not to be called on the windows' own thread.
pub fn restore(app: &AppHandle) {
    if !shown(app) {
        return;
    }
    // the small one goes after the big one is up, so that the app is never without a window
    shape::open(app);
    if let Some(small) = app.get_webview_window(LABEL) {
        let _ = small.hide();
    }
}

#[derive(Serialize)]
pub struct Shown {
    bubble: bool,
    pinned: bool,
}

#[tauri::command]
pub fn mini_shape(mini: State<Mini>) -> Shown {
    let kept = mini.kept();
    Shown { bubble: kept.bubble, pinned: !kept.loose }
}

/// Puts the pin in or takes it out. Answers whether it is in.
#[tauri::command]
pub fn mini_pin(app: AppHandle, mini: State<Mini>) -> bool {
    let loose = !mini.kept().loose;
    mini.change(|k| k.loose = loose);
    if let Some(small) = app.get_webview_window(LABEL) {
        let _ = small.set_always_on_top(!loose);
    }
    !loose
}

/// Bar or bubble; the window changes about the same corner that is nearest the edge of the screen.
#[tauri::command]
pub async fn mini_switch(app: AppHandle) -> Result<bool, String> {
    tauri::async_runtime::spawn_blocking(move || {
        let mini = app.state::<Mini>();
        let bubble = !mini.kept().bubble;
        mini.change(|k| k.bubble = bubble);
        if let Some(small) = app.get_webview_window(LABEL) {
            let at = small.outer_position().ok().zip(small.outer_size().ok()).map(|(at, old)| {
                let new = size(bubble).to_physical::<i32>(small.scale_factor().unwrap_or(1.0));
                let right = small
                    .current_monitor()
                    .ok()
                    .flatten()
                    .is_some_and(|m| at.x + old.width as i32 / 2 > m.position().x + m.size().width as i32 / 2);
                let x = if right { at.x + old.width as i32 - new.width } else { at.x };
                (x, at.y + old.height as i32 - new.height)
            });
            place(&small, bubble, at);
        }
        bubble
    })
    .await
    .map_err(|e| e.to_string())
}

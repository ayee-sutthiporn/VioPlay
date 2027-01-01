//! Films and songs have windows of their own: closing one leaves the other, and closing the last one ends the app.
//!
//! The picture is drawn into a child of the main window. The controls live in a second, see-through window that the main
//! window owns and that is kept exactly over its client area: a web view cannot be layered over VLC inside one window.

use crate::{mini, secret::Room, session::{Music, Session}, shape};
use std::path::{Path, PathBuf};
use tauri::{App, AppHandle, Emitter, Manager, WebviewUrl, WebviewWindow, WebviewWindowBuilder, WindowEvent};
use vioplay_core::playlist;
use windows_sys::Win32::UI::WindowsAndMessaging::*;

/// The height of the title bar in TitleBar.svelte.
const TITLE_BAR: f64 = 32.0;

/// The child window libVLC draws into.
pub struct Video(pub isize);

pub fn setup(app: &mut App) -> Result<isize, Box<dyn std::error::Error>> {
    let main = app.get_webview_window("main").expect("main window");
    let parent = main.hwnd()?.0 as *mut core::ffi::c_void;
    let size = main.inner_size()?;
    let class: Vec<u16> = "STATIC\0".encode_utf16().collect();
    let video = unsafe {
        CreateWindowExW(
            0, class.as_ptr(), std::ptr::null(), WS_CHILD | WS_VISIBLE | WS_CLIPSIBLINGS,
            0, 0, size.width as i32, size.height as i32,
            parent, std::ptr::null_mut(), std::ptr::null_mut(), std::ptr::null(),
        )
    } as isize;

    // started on a song, only the music window comes up
    let film = !std::env::args().nth(1).is_some_and(|path| playlist::is_audio(Path::new(&path)));
    let controls = WebviewWindowBuilder::new(app, "controls", WebviewUrl::App("index.html".into()))
        .owner(&main)?
        .transparent(true)
        .decorations(false)
        .shadow(false)
        .resizable(false)
        .skip_taskbar(true)
        .visible(film)
        .build()?;
    fit(&main, &controls, video);
    if film {
        main.show()?;
        controls.set_focus()?;
    }

    let (host, overlay, handle) = (main.clone(), controls.clone(), app.handle().clone());
    main.on_window_event(move |event| match event {
        WindowEvent::Moved(_) | WindowEvent::Resized(_) | WindowEvent::ScaleFactorChanged { .. } => {
            fit(&host, &overlay, video);
        }
        WindowEvent::Focused(true) => {
            let _ = overlay.set_focus();
        }
        WindowEvent::CloseRequested { api, .. } => {
            api.prevent_close();
            close_film(&handle);
        }
        _ => {}
    });
    let handle = app.handle().clone();
    controls.on_window_event(move |event| {
        if let WindowEvent::CloseRequested { api, .. } = event {
            api.prevent_close();
            close_film(&handle);
        }
    });
    Ok(video)
}

fn seen(app: &AppHandle, label: &str) -> bool {
    app.get_webview_window(label).is_some_and(|w| w.is_visible().unwrap_or(false))
}

#[tauri::command]
pub fn show_film_window(app: AppHandle) {
    show_film(&app);
}

/// Brings the film window up, as it was.
pub fn show_film(app: &AppHandle) {
    let (Some(main), Some(controls)) = (app.get_webview_window("main"), app.get_webview_window("controls")) else { return };
    let _ = main.show();
    let _ = main.unminimize();
    let _ = controls.show();
    fit(&main, &controls, app.state::<Video>().0);
    let _ = controls.set_focus();
}

/// Brings the music window up, unless the small player is standing in for it. Not to be called on the windows' own thread.
pub fn show_music(app: &AppHandle) {
    if !mini::shown(app) {
        shape::open(app);
    }
}

/// A file to be played, wherever it was asked for. Not to be called on the windows' own thread.
pub fn open(app: &AppHandle, path: PathBuf, from_film: bool) {
    if !(app.state::<Room>().allows(&path) && path.is_file()) {
        return;
    }
    if playlist::is_audio(&path) {
        show_music(app);
        app.state::<Music>().0.send(move |player, now| player.open(&path, now));
        return;
    }
    show_film(app);
    if from_film {
        app.state::<Session>().send(move |player, now| player.open(&path, now));
    } else {
        // the film page has to turn to its player first; it then asks for the file itself
        let _ = app.emit_to("controls", "open-file", path.to_string_lossy());
    }
}

/// The film window is closed: with music on, only the film ends.
pub fn close_film(app: &AppHandle) {
    if !(seen(app, shape::PLAYER) || mini::shown(app)) {
        return quit(app);
    }
    for label in ["controls", "main"] {
        if let Some(window) = app.get_webview_window(label) {
            let _ = window.hide();
        }
    }
    app.state::<Session>().stop();
    // the page goes back to the library, and out of the secret room
    let _ = app.emit_to("controls", "film-closed", ());
}

/// The music window (or the small player) is closed: with a film window up, only the music ends.
pub fn close_music(app: &AppHandle) {
    if !seen(app, "main") {
        return quit(app);
    }
    shape::closing(app);
    for label in [shape::LIST, shape::PLAYER, mini::LABEL] {
        if let Some(window) = app.get_webview_window(label) {
            let _ = window.hide();
        }
    }
    app.state::<Music>().0.stop();
}

/// The windows go at once; the tidying up happens aside. It must not run on the thread of the windows: the player asks
/// that thread about the window between its messages, and each would wait for the other until the time ran out.
fn quit(app: &AppHandle) {
    crate::shape::closing(app);
    for window in app.webview_windows().values() {
        let _ = window.hide();
    }
    let app = app.clone();
    std::thread::spawn(move || {
        // a job must not leave ffmpeg or claude running, nor its files behind
        if let Some(jobs) = app.try_state::<crate::subtitles::Jobs>() {
            jobs.stop(None);
        }
        if let Some(session) = app.try_state::<Session>() {
            session.close();
        }
        if let Some(music) = app.try_state::<Music>() {
            music.0.close();
        }
        app.exit(0);
    });
}

fn fit(main: &WebviewWindow, controls: &WebviewWindow, video: isize) {
    let (Ok(position), Ok(size)) = (main.inner_position(), main.inner_size()) else { return };
    if main.is_minimized().unwrap_or(false) || size.width == 0 {
        return;
    }
    // the pages draw a title bar over the top of the window, so the picture starts under it, except in full screen
    let bar = if main.is_fullscreen().unwrap_or(false) { 0 } else { (TITLE_BAR * main.scale_factor().unwrap_or(1.0)).round() as i32 };
    unsafe {
        SetWindowPos(video as _, HWND_TOP, 0, bar, size.width as i32, (size.height as i32 - bar).max(0), SWP_NOACTIVATE);
    }
    let _ = controls.set_position(position);
    let _ = controls.set_size(size);
}

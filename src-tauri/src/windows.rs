//! The picture is drawn into a child of the main window. The controls live in a second, see-through window that the main
//! window owns and that is kept exactly over its client area: a web view cannot be layered over VLC inside one window.

use tauri::{App, AppHandle, Manager, WebviewUrl, WebviewWindow, WebviewWindowBuilder, WindowEvent};
use windows_sys::Win32::UI::WindowsAndMessaging::*;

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

    let controls = WebviewWindowBuilder::new(app, "controls", WebviewUrl::App("index.html".into()))
        .owner(&main)?
        .transparent(true)
        .decorations(false)
        .shadow(false)
        .resizable(false)
        .skip_taskbar(true)
        .build()?;
    fit(&main, &controls, video);
    controls.set_focus()?;

    let (host, overlay, handle) = (main.clone(), controls.clone(), app.handle().clone());
    main.on_window_event(move |event| match event {
        WindowEvent::Moved(_) | WindowEvent::Resized(_) | WindowEvent::ScaleFactorChanged { .. } => fit(&host, &overlay, video),
        WindowEvent::Focused(true) => {
            let _ = overlay.set_focus();
        }
        WindowEvent::CloseRequested { api, .. } => {
            api.prevent_close();
            quit(&handle);
        }
        _ => {}
    });
    keep_title_active(parent as isize, &controls);
    let handle = app.handle().clone();
    controls.on_window_event(move |event| {
        if let WindowEvent::CloseRequested { api, .. } = event {
            api.prevent_close();
            quit(&handle);
        }
    });
    Ok(video)
}

/// The keyboard focus is in the controls window, which would leave the title bar greyed out as if another program were in
/// front. The frame is repainted as active for as long as either of the two windows is.
fn keep_title_active(main: isize, controls: &WebviewWindow) {
    controls.on_window_event(move |event| {
        if let WindowEvent::Focused(focused) = event {
            // focus may be moving to the main window itself (a click on the title bar): leave the frame to Windows then
            let active = *focused || unsafe { GetForegroundWindow() } == main as _;
            unsafe { SendMessageW(main as _, WM_NCACTIVATE, active as usize, 0) };
        }
    });
}

/// The windows go at once; the tidying up happens aside. It must not run on the thread of the windows: the player asks
/// that thread about the window between its messages, and each would wait for the other until the time ran out.
fn quit(app: &AppHandle) {
    for window in app.webview_windows().values() {
        let _ = window.hide();
    }
    let app = app.clone();
    std::thread::spawn(move || {
        // a job must not leave ffmpeg or claude running, nor its files behind
        if let Some(jobs) = app.try_state::<crate::subtitles::Jobs>() {
            jobs.stop(None);
        }
        if let Some(session) = app.try_state::<crate::session::Session>() {
            session.close();
        }
        app.exit(0);
    });
}

fn fit(main: &WebviewWindow, controls: &WebviewWindow, video: isize) {
    let (Ok(position), Ok(size)) = (main.inner_position(), main.inner_size()) else { return };
    if main.is_minimized().unwrap_or(false) || size.width == 0 {
        return;
    }
    unsafe {
        SetWindowPos(video as _, HWND_TOP, 0, 0, size.width as i32, size.height as i32, SWP_NOACTIVATE);
    }
    let _ = controls.set_position(position);
    let _ = controls.set_size(size);
}

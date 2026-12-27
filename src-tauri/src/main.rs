#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod library;
mod session;
mod windows;

use tauri::Manager;

fn main() {
    tauri::Builder::default()
        .plugin(tauri_plugin_dialog::init())
        .setup(|app| {
            let video = windows::setup(app)?;
            app.manage(session::Session::start(app.handle().clone(), video));
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            session::open_path, session::toggle, session::seek_to, session::seek_by, session::set_volume,
            session::toggle_mute, session::set_rate, session::select_audio, session::select_subtitle, session::step,
            session::cancel_next, session::set_playlist, session::get_settings, session::set_settings,
            session::toggle_fullscreen, session::drag_window, session::startup_file, session::startup_error,
            session::durations, session::close_player, library::get_library, library::set_main_folder,
            library::edit_categories, library::lengths
        ])
        .run(tauri::generate_context!())
        .expect("error while running VioPlay");
}

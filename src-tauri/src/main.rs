#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod windows;

fn main() {
    tauri::Builder::default()
        .plugin(tauri_plugin_dialog::init())
        .setup(|app| {
            windows::setup(app)?;
            Ok(())
        })
        .run(tauri::generate_context!())
        .expect("error while running VioPlay");
}

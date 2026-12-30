//! The "open videos with VioPlay" and "open songs with VioPlay" switches in the settings.

use crate::session::data_folder;
use std::path::Path;
use vioplay_core::association;
use windows_sys::Win32::UI::Shell::{SHChangeNotify, SHCNE_ASSOCCHANGED, SHCNF_IDLIST};

macro_rules! icons {
    ($($kind:literal),*) => { [$((concat!($kind, ".ico"), include_bytes!(concat!("../icons/filetypes/", $kind, ".ico")) as &[u8])),*] };
}
const ICONS: [(&str, &[u8]); 12] = icons!("mp4", "mkv", "avi", "mov", "mp3", "flac", "m4a", "aac", "wav", "ogg", "opus", "wma");

fn kinds(music: bool) -> &'static [&'static str] {
    if music { &association::AUDIO } else { &association::EXTENSIONS }
}

#[tauri::command]
pub fn association_state(music: bool) -> bool {
    std::env::current_exe().is_ok_and(|exe| association::registered(association::SOFTWARE, &exe, kinds(music)))
}

/// Writes the icons that are missing or from an older version; true when any was.
fn write_icons(folder: &Path) -> std::io::Result<bool> {
    std::fs::create_dir_all(folder)?;
    let mut written = false;
    for (name, bytes) in ICONS {
        let file = folder.join(name);
        if std::fs::read(&file).ok().as_deref() != Some(bytes) {
            std::fs::write(file, bytes)?;
            written = true;
        }
    }
    Ok(written)
}

/// Explorer redraws the file icons.
fn redraw() {
    unsafe { SHChangeNotify(SHCNE_ASSOCCHANGED as i32, SHCNF_IDLIST, std::ptr::null(), std::ptr::null()) };
}

/// At start: an app already offered to Windows brings what Explorer shows of its files up to date.
pub fn refresh_icons() {
    if association_state(false) || association_state(true) {
        let icons = write_icons(&data_folder().join("icons")).unwrap_or(false);
        let _ = association::thumbnails(association::SOFTWARE);
        if icons {
            redraw();
        }
    }
}

#[tauri::command]
pub fn set_association(on: bool, music: bool) -> Result<(), String> {
    let done = (|| -> std::io::Result<()> {
        if !on {
            return association::unregister(association::SOFTWARE, kinds(music));
        }
        let icons = data_folder().join("icons");
        write_icons(&icons)?;
        association::register(association::SOFTWARE, &std::env::current_exe()?, &icons, kinds(music))
    })();
    redraw();
    done.map_err(|e| e.kind().to_string())
}

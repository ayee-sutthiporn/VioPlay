//! The "open videos with VioPlay" switch in the settings.

use crate::session::data_folder;
use std::path::Path;
use vioplay_core::association;
use windows_sys::Win32::UI::Shell::{SHChangeNotify, SHCNE_ASSOCCHANGED, SHCNF_IDLIST};

const ICONS: [(&str, &[u8]); 8] = [
    ("mp4-badge.ico", include_bytes!("../icons/filetypes/mp4-badge.ico")),
    ("mkv-badge.ico", include_bytes!("../icons/filetypes/mkv-badge.ico")),
    ("avi-badge.ico", include_bytes!("../icons/filetypes/avi-badge.ico")),
    ("mov-badge.ico", include_bytes!("../icons/filetypes/mov-badge.ico")),
    ("mp4.ico", include_bytes!("../icons/filetypes/mp4.ico")),
    ("mkv.ico", include_bytes!("../icons/filetypes/mkv.ico")),
    ("avi.ico", include_bytes!("../icons/filetypes/avi.ico")),
    ("mov.ico", include_bytes!("../icons/filetypes/mov.ico")),
];

#[tauri::command]
pub fn association_state() -> bool {
    std::env::current_exe().is_ok_and(|exe| association::registered(association::SOFTWARE, &exe))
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
    if association_state() {
        let icons = write_icons(&data_folder().join("icons")).unwrap_or(false);
        let _ = association::thumbnails(association::SOFTWARE);
        if icons {
            redraw();
        }
    }
}

#[tauri::command]
pub fn set_association(on: bool) -> Result<(), String> {
    let done = (|| -> std::io::Result<()> {
        if !on {
            return association::unregister(association::SOFTWARE);
        }
        let icons = data_folder().join("icons");
        write_icons(&icons)?;
        association::register(association::SOFTWARE, &std::env::current_exe()?, &icons)
    })();
    redraw();
    done.map_err(|e| e.kind().to_string())
}

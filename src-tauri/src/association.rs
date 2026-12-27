//! The "open videos with VioPlay" switch in the settings.

use crate::session::data_folder;
use vioplay_core::association;
use windows_sys::Win32::UI::Shell::{SHChangeNotify, SHCNE_ASSOCCHANGED, SHCNF_IDLIST};

const ICONS: [(&str, &[u8]); 4] = [
    ("mp4.ico", include_bytes!("../icons/filetypes/mp4.ico")),
    ("mkv.ico", include_bytes!("../icons/filetypes/mkv.ico")),
    ("avi.ico", include_bytes!("../icons/filetypes/avi.ico")),
    ("mov.ico", include_bytes!("../icons/filetypes/mov.ico")),
];

#[tauri::command]
pub fn association_state() -> bool {
    std::env::current_exe().is_ok_and(|exe| association::registered(association::SOFTWARE, &exe))
}

#[tauri::command]
pub fn set_association(on: bool) -> Result<(), String> {
    let done = (|| -> std::io::Result<()> {
        if !on {
            return association::unregister(association::SOFTWARE);
        }
        let icons = data_folder().join("icons");
        std::fs::create_dir_all(&icons)?;
        for (name, bytes) in ICONS {
            std::fs::write(icons.join(name), bytes)?;
        }
        association::register(association::SOFTWARE, &std::env::current_exe()?, &icons)
    })();
    // Explorer redraws the file icons
    unsafe { SHChangeNotify(SHCNE_ASSOCCHANGED as i32, SHCNF_IDLIST, std::ptr::null(), std::ptr::null()) };
    done.map_err(|e| e.kind().to_string())
}

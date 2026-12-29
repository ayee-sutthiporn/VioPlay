use std::{env, fs, path::Path};

/// The app's own TMDB key is kept outside the repository, and built into the program when it is there.
fn main() {
    println!("cargo:rerun-if-env-changed=VIOPLAY_TMDB_BASE");
    if let Some(home) = env::var_os("USERPROFILE") {
        let folder = Path::new(&home).join(".vioplay");
        if folder.is_dir() {
            println!("cargo:rerun-if-changed={}", folder.display());
        }
        let key = fs::read_to_string(folder.join("tmdb.key")).unwrap_or_default();
        let key = key.trim();
        if !key.is_empty() && key.chars().all(|c| c.is_ascii_alphanumeric() || "._-".contains(c)) {
            println!("cargo:rustc-env=VIOPLAY_TMDB_KEY={key}");
        }
    }
    tauri_build::build()
}

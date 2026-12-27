# VioPlay Phase 1 (Player) Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** A Windows video player written in Rust + Tauri with the behaviour of section 4 of the spec.

**Architecture:** `core` holds all player rules behind an `Engine` trait and is tested with a fake. `vlc` implements `Engine` over libVLC 3. `src-tauri` owns two windows (video host + see-through controls) and runs the player on its own thread; the UI sends commands and receives snapshots.

**Tech Stack:** Rust 1.99 (`x86_64-pc-windows-gnu`), Tauri 2.13, libVLC 3 (libloading), Svelte 5 + TypeScript + Vite, Node 24.

**Spec:** `docs/superpowers/specs/2026-12-27-vioplay-rust-design.md`

## Global Constraints

- Windows only. Project root `e:\02_Projects\2026\VioPlay`. Nothing under `..\MyPlayer` is ever written.
- File types: `.mp4 .mkv .avi .mov`; external subtitles `.srt .ass`.
- Volume 0–100. Rate 0.25–2.0. Seek step default 5 s; Ctrl+arrows 60 s. Volume step 5.
- Preferred languages default: audio `tha, eng`; subtitle `tha`.
- Resume: from the saved position unless it is at or past 95% of the length. Position saved every 10 s and on close.
- Next episode starts after a 10 s countdown; any user action cancels it.
- Keys are matched by `KeyboardEvent.code`, never by character (Thai layout).
- UI text is Thai. Logs never contain file names or paths.
- Data in `%APPDATA%\VioPlay`; files are written as `.tmp` then renamed.
- Test videos are generated with ffmpeg; never use files from the user's folders.
- Commit messages end with `Co-Authored-By: Claude Sonnet 5.6 <noreply@anthropic.com>`. Never push.

## File Structure

```
Cargo.toml                 workspace: core, vlc, src-tauri
core/src/lib.rs            module list
core/src/store.rs          JSON load/save
core/src/settings.rs       Settings, Prefs
core/src/history.rs        positions and resume rule
core/src/language.rs       language codes, track choice
core/src/playlist.rs       folder listing, natural order, subtitle files
core/src/player.rs         Engine trait, Player<E>, Snapshot
vlc/src/lib.rs             VlcEngine, duration_ms
vlc/tests/engine.rs        real playback on a generated video
src-tauri/src/main.rs      entry
src-tauri/src/windows.rs   video host + controls window, geometry sync
src-tauri/src/session.rs   player thread, messages, commands
ui/src/App.svelte          layout, keyboard, wheel, drag
ui/src/lib/api.ts          typed commands and snapshot
ui/src/lib/ControlBar.svelte
ui/src/lib/Playlist.svelte
ui/src/lib/SettingsPanel.svelte
scripts/fetch-libvlc.ps1   copies libVLC into vendor/
```

---

### Task 1: Workspace, two windows, and the window gate

**Files:**
- Create: `Cargo.toml`, `scripts/fetch-libvlc.ps1`, `src-tauri/{Cargo.toml,build.rs,tauri.conf.json,capabilities/default.json,icons/icon.ico}`, `src-tauri/src/{main.rs,windows.rs}`, `ui/{package.json,vite.config.ts,index.html,blank.html,src/main.ts,src/App.svelte}`
- Reference (read only): `e:\02_Projects\2026\vioplay-tauri-spike\src\main.rs`

**Interfaces:**
- Produces: `windows::setup(app: &mut tauri::App) -> Result<isize, Box<dyn std::error::Error>>` returning the video host HWND. Window labels `main` (host) and `controls`.

- [ ] **Step 1: Workspace files**

`Cargo.toml`
```toml
[workspace]
members = ["src-tauri"]
resolver = "2"

[profile.release]
strip = true
lto = true
codegen-units = 1
```

`src-tauri/Cargo.toml`
```toml
[package]
name = "vioplay"
version = "0.1.0"
edition = "2021"

[build-dependencies]
tauri-build = { version = "2", features = [] }

[dependencies]
tauri = { version = "2", features = ["custom-protocol"] }
tauri-plugin-dialog = "2"
serde = { version = "1", features = ["derive"] }
windows-sys = { version = "0.59", features = ["Win32_Foundation", "Win32_UI_WindowsAndMessaging"] }
```

`src-tauri/build.rs`
```rust
fn main() {
    tauri_build::build()
}
```

`src-tauri/tauri.conf.json`
```json
{
  "$schema": "https://schema.tauri.app/config/2",
  "productName": "VioPlay",
  "identifier": "local.vioplay.app",
  "build": { "frontendDist": "../ui/dist" },
  "app": {
    "windows": [{ "label": "main", "title": "VioPlay", "url": "blank.html", "width": 1100, "height": 650, "minWidth": 640, "minHeight": 360 }]
  },
  "bundle": { "active": false, "icon": ["icons/icon.ico"] }
}
```

`src-tauri/capabilities/default.json`
```json
{ "identifier": "default", "windows": ["main", "controls"], "permissions": ["core:default", "dialog:default"] }
```

Copy `..\MyPlayer\src\MyPlayer.App\Assets\MyPlayer.ico` to `src-tauri/icons/icon.ico`.

`scripts/fetch-libvlc.ps1`
```powershell
$source = Join-Path $PSScriptRoot '..\..\MyPlayer\src\MyPlayer.App\bin\Debug\net10.0-windows\libvlc\win-x64'
$target = Join-Path $PSScriptRoot '..\vendor\libvlc'
if (-not (Test-Path (Join-Path $source 'libvlc.dll'))) { throw "libVLC not found. Build MyPlayer first: $source" }
New-Item -ItemType Directory -Force $target | Out-Null
Copy-Item (Join-Path $source '*') $target -Recurse -Force
```
Append `vendor/` to `.gitignore`.

- [ ] **Step 2: Front end**

`ui/package.json`
```json
{
  "name": "vioplay-ui",
  "private": true,
  "type": "module",
  "scripts": { "build": "vite build", "check": "svelte-check --tsconfig ./tsconfig.json", "test": "vitest run" },
  "dependencies": { "@tauri-apps/api": "^2", "@tauri-apps/plugin-dialog": "^2" },
  "devDependencies": {
    "@sveltejs/vite-plugin-svelte": "^5", "svelte": "^5", "svelte-check": "^4",
    "typescript": "^5", "vite": "^6", "vitest": "^3"
  }
}
```

`ui/vite.config.ts`
```ts
import { defineConfig } from "vite";
import { svelte } from "@sveltejs/vite-plugin-svelte";
import { resolve } from "node:path";

export default defineConfig({
  plugins: [svelte()],
  build: { rollupOptions: { input: { main: resolve(__dirname, "index.html"), blank: resolve(__dirname, "blank.html") } } },
});
```

`ui/tsconfig.json`
```json
{ "compilerOptions": { "target": "ES2022", "module": "ESNext", "moduleResolution": "bundler", "strict": true, "types": ["svelte"] }, "include": ["src"] }
```

`ui/index.html`
```html
<!DOCTYPE html>
<html lang="th"><head><meta charset="utf-8"><title>VioPlay</title></head>
<body style="margin:0;background:transparent"><div id="app"></div><script type="module" src="/src/main.ts"></script></body></html>
```

`ui/blank.html`
```html
<!DOCTYPE html>
<html><head><meta charset="utf-8"></head><body style="margin:0;background:#000"></body></html>
```

`ui/src/main.ts`
```ts
import { mount } from "svelte";
import App from "./App.svelte";

mount(App, { target: document.getElementById("app")! });
```

`ui/src/App.svelte` (placeholder for the window gate)
```svelte
<div class="probe">ทดสอบหน้าต่างควบคุม</div>

<style>
  .probe { position: fixed; left: 24px; right: 24px; bottom: 20px; padding: 14px; border-radius: 20px;
           background: rgba(20, 18, 40, 0.72); color: #fff; font: 14px "Segoe UI", sans-serif; text-align: center; }
</style>
```

- [ ] **Step 3: Windows**

`src-tauri/src/windows.rs`
```rust
//! The picture is drawn into a child of the main window. The controls live in a second, see-through window that the main
//! window owns and that is kept exactly over its client area: a web view cannot be layered over VLC inside one window.

use tauri::{App, AppHandle, Manager, WebviewUrl, WebviewWindow, WebviewWindowBuilder, WindowEvent};
use windows_sys::Win32::UI::WindowsAndMessaging::*;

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
        WindowEvent::CloseRequested { .. } => quit(&handle),
        _ => {}
    });
    let handle = app.handle().clone();
    controls.on_window_event(move |event| {
        if let WindowEvent::CloseRequested { .. } = event {
            quit(&handle);
        }
    });
    Ok(video)
}

fn quit(app: &AppHandle) {
    app.exit(0);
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
```

`src-tauri/src/main.rs`
```rust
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
```

- [ ] **Step 4: Build and run**

Run: `powershell -File scripts/fetch-libvlc.ps1; cd ui; npm install; npm run build; cd ..; cargo build --release; .\target\release\vioplay.exe`
Expected: a black window with the translucent bar "ทดสอบหน้าต่างควบคุม" at the bottom.

- [ ] **Step 5: GATE — window checklist (spec §3)**

Check each and record the result in `docs/window-checklist.md`: move; resize from every edge; minimise and restore from the taskbar; maximise and restore; Alt+Tab away and back; drag to a monitor with another scale (mark "not tested" if there is only one); Alt+F4 closes the whole app; no second taskbar button.
Full screen is checked again in Task 7. **If any item cannot be made to work, stop and report to the user before Task 2.**

- [ ] **Step 6: Commit**

```bash
git add -A && git commit -m "feat: two-window shell for video and controls"
```

---

### Task 2: core — store, settings, preferences, history

**Files:**
- Create: `core/Cargo.toml`, `core/src/{lib.rs,store.rs,settings.rs,history.rs}`
- Modify: `Cargo.toml` (members `["core", "src-tauri"]`)

**Interfaces:**
- Produces: `store::load<T: Default + DeserializeOwned>(&Path) -> T`, `store::save<T: Serialize>(&Path, &T) -> io::Result<()>`; `Settings { seek_step_seconds: u32, audio_languages: Vec<String>, subtitle_languages: Vec<String>, auto_resume: bool, auto_next: bool }`; `Prefs { volume: u8, muted: bool, rate: f32, subtitles_on: Option<bool>, subtitle_language: Option<String>, audio_language: Option<String>, playlist_open: bool, playlist_width: f64 }`, `Prefs::clamp(&mut self)`; `History::start_ms(&self, &Path, length_ms: i64, auto_resume: bool) -> i64`, `History::record(&mut self, &Path, position_ms: i64, length_ms: i64)`.

`core/Cargo.toml`
```toml
[package]
name = "vioplay-core"
version = "0.1.0"
edition = "2021"

[dependencies]
serde = { version = "1", features = ["derive"] }
serde_json = "1"

[dev-dependencies]
tempfile = "3"
```

`core/src/lib.rs`
```rust
pub mod history;
pub mod settings;
pub mod store;
```

- [ ] **Step 1: Write the failing tests** (at the bottom of each module)

```rust
// store.rs
#[cfg(test)]
mod tests {
    use super::*;
    use crate::settings::Settings;

    #[test]
    fn saves_and_loads_without_leaving_a_temporary_file() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("sub").join("settings.json");
        let mut settings = Settings::default();
        settings.seek_step_seconds = 30;
        save(&path, &settings).unwrap();
        assert_eq!(load::<Settings>(&path).seek_step_seconds, 30);
        assert_eq!(std::fs::read_dir(path.parent().unwrap()).unwrap().count(), 1);
    }

    #[test]
    fn a_broken_or_missing_file_gives_defaults() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("settings.json");
        assert_eq!(load::<Settings>(&path).seek_step_seconds, 5);
        std::fs::write(&path, "{ not json").unwrap();
        assert_eq!(load::<Settings>(&path).seek_step_seconds, 5);
    }
}
```

```rust
// settings.rs
#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn defaults_match_the_spec() {
        let s = Settings::default();
        assert_eq!((s.seek_step_seconds, s.auto_resume, s.auto_next), (5, true, true));
        assert_eq!(s.audio_languages, ["tha", "eng"]);
        assert_eq!(s.subtitle_languages, ["tha"]);
        assert_eq!(Prefs::default().volume, 100);
    }

    #[test]
    fn out_of_range_preferences_are_pulled_back() {
        let mut p = Prefs { volume: 180, rate: 9.0, playlist_width: 5.0, ..Prefs::default() };
        p.clamp();
        assert_eq!((p.volume, p.rate, p.playlist_width), (100, 2.0, 240.0));
    }
}
```

```rust
// history.rs
#[cfg(test)]
mod tests {
    use super::*;
    use std::path::Path;

    #[test]
    fn resumes_unless_nearly_finished_or_turned_off() {
        let mut h = History::default();
        let film = Path::new(r"C:\v\Film.mp4");
        assert_eq!(h.start_ms(film, 100_000, true), 0);
        h.record(film, 40_000, 100_000);
        assert_eq!(h.start_ms(Path::new(r"c:\V\film.MP4"), 100_000, true), 40_000);
        assert_eq!(h.start_ms(film, 100_000, false), 0);
        h.record(film, 95_000, 100_000);
        assert_eq!(h.start_ms(film, 100_000, true), 0);
    }
}
```

- [ ] **Step 2: Run** `cargo test -p vioplay-core` — Expected: compile errors (types not defined).

- [ ] **Step 3: Implement**

```rust
// store.rs
use serde::{de::DeserializeOwned, Serialize};
use std::{fs, io, path::Path};

pub fn load<T: Default + DeserializeOwned>(path: &Path) -> T {
    fs::read(path).ok().and_then(|bytes| serde_json::from_slice(&bytes).ok()).unwrap_or_default()
}

pub fn save<T: Serialize>(path: &Path, value: &T) -> io::Result<()> {
    if let Some(folder) = path.parent() {
        fs::create_dir_all(folder)?;
    }
    let temporary = path.with_extension("tmp");
    fs::write(&temporary, serde_json::to_vec_pretty(value)?)?;
    fs::rename(&temporary, path)
}
```

```rust
// settings.rs
use serde::{Deserialize, Serialize};

#[derive(Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct Settings {
    pub seek_step_seconds: u32,
    pub audio_languages: Vec<String>,
    pub subtitle_languages: Vec<String>,
    pub auto_resume: bool,
    pub auto_next: bool,
}

impl Default for Settings {
    fn default() -> Self {
        Settings {
            seek_step_seconds: 5,
            audio_languages: vec!["tha".into(), "eng".into()],
            subtitle_languages: vec!["tha".into()],
            auto_resume: true,
            auto_next: true,
        }
    }
}

#[derive(Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct Prefs {
    pub volume: u8,
    pub muted: bool,
    pub rate: f32,
    /// None until the viewer picks a subtitle or Off: the preferred languages then decide.
    pub subtitles_on: Option<bool>,
    pub subtitle_language: Option<String>,
    pub audio_language: Option<String>,
    pub playlist_open: bool,
    pub playlist_width: f64,
}

impl Default for Prefs {
    fn default() -> Self {
        Prefs {
            volume: 100, muted: false, rate: 1.0, subtitles_on: None, subtitle_language: None,
            audio_language: None, playlist_open: false, playlist_width: 340.0,
        }
    }
}

impl Prefs {
    pub fn clamp(&mut self) {
        self.volume = self.volume.min(100);
        self.rate = if self.rate.is_finite() { self.rate.clamp(0.25, 2.0) } else { 1.0 };
        self.playlist_width = self.playlist_width.clamp(240.0, 640.0);
    }
}
```

```rust
// history.rs
use serde::{Deserialize, Serialize};
use std::{collections::HashMap, path::Path};

const RESTART_THRESHOLD: f64 = 0.95;

#[derive(Clone, Copy, Serialize, Deserialize)]
pub struct Entry {
    pub position_ms: i64,
    pub length_ms: i64,
}

#[derive(Default, Serialize, Deserialize)]
#[serde(default)]
pub struct History {
    files: HashMap<String, Entry>,
}

impl History {
    fn key(path: &Path) -> String {
        path.to_string_lossy().to_lowercase()
    }

    pub fn start_ms(&self, path: &Path, length_ms: i64, auto_resume: bool) -> i64 {
        let Some(entry) = self.files.get(&Self::key(path)) else { return 0 };
        let length = if length_ms > 0 { length_ms } else { entry.length_ms };
        let finished = length > 0 && entry.position_ms as f64 >= length as f64 * RESTART_THRESHOLD;
        if !auto_resume || finished { 0 } else { entry.position_ms.max(0) }
    }

    pub fn record(&mut self, path: &Path, position_ms: i64, length_ms: i64) {
        self.files.insert(Self::key(path), Entry { position_ms: position_ms.max(0), length_ms });
    }
}
```

- [ ] **Step 4: Run** `cargo test -p vioplay-core` — Expected: 5 passed.
- [ ] **Step 5: Commit** `git add -A && git commit -m "feat: settings, preferences and watch history"`

---

### Task 3: core — languages and playlist

**Files:** Create `core/src/{language.rs,playlist.rs}`; add `pub mod language; pub mod playlist;` to `lib.rs`.

**Interfaces:**
- Produces: `language::normalize(&str) -> String`; `language::choose(tracks: &[Track], preferred: &[String]) -> Option<i32>`; `Track { id: i32, label: String, language: Option<String> }` (Serialize, Clone); `playlist::is_video(&Path) -> bool`; `playlist::videos_beside(&Path) -> Vec<PathBuf>`; `playlist::subtitles_for(&Path) -> Vec<PathBuf>`.

- [ ] **Step 1: Failing tests**

```rust
// language.rs
#[cfg(test)]
mod tests {
    use super::*;

    fn track(id: i32, language: &str) -> Track {
        Track { id, label: String::new(), language: Some(language.into()) }
    }

    #[test]
    fn codes_of_one_language_match() {
        assert_eq!(normalize("th-TH"), "tha");
        assert_eq!(normalize("Thai"), "tha");
        assert_eq!(normalize("en"), "eng");
    }

    #[test]
    fn the_first_preferred_language_that_exists_wins() {
        let tracks = [track(1, "jpn"), track(2, "en"), track(3, "th")];
        let preferred = vec!["tha".to_string(), "eng".to_string()];
        assert_eq!(choose(&tracks, &preferred), Some(3));
        assert_eq!(choose(&tracks[..2], &preferred), Some(2));
        assert_eq!(choose(&tracks[..1], &preferred), None);
    }
}
```

```rust
// playlist.rs
#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;

    fn names(paths: &[PathBuf]) -> Vec<String> {
        paths.iter().map(|p| p.file_name().unwrap().to_string_lossy().into_owned()).collect()
    }

    #[test]
    fn lists_the_videos_of_the_folder_in_natural_order() {
        let dir = tempfile::tempdir().unwrap();
        for name in ["E10.mp4", "E2.MKV", "E1.mp4", "notes.txt"] {
            fs::write(dir.path().join(name), b"x").unwrap();
        }
        assert_eq!(names(&videos_beside(&dir.path().join("E2.MKV"))), ["E1.mp4", "E2.MKV", "E10.mp4"]);
    }

    #[test]
    fn a_subtitle_belongs_to_the_longest_video_name_it_fits() {
        let dir = tempfile::tempdir().unwrap();
        for name in ["Show.E1.mp4", "Show.E1.5.mp4", "Show.E1.srt", "Show.E1.th.ass", "Show.E1.5.srt"] {
            fs::write(dir.path().join(name), b"x").unwrap();
        }
        assert_eq!(names(&subtitles_for(&dir.path().join("Show.E1.mp4"))), ["Show.E1.srt", "Show.E1.th.ass"]);
    }
}
```

- [ ] **Step 2: Run** `cargo test -p vioplay-core` — Expected: compile errors.

- [ ] **Step 3: Implement**

```rust
// language.rs
use serde::Serialize;

#[derive(Clone, Serialize, PartialEq, Debug)]
pub struct Track {
    pub id: i32,
    pub label: String,
    pub language: Option<String>,
}

const GROUPS: &[&[&str]] = &[
    &["tha", "th", "thai", "ไทย"], &["eng", "en", "english"], &["jpn", "ja", "japanese"], &["kor", "ko", "korean"],
    &["zho", "zh", "chi", "chinese"], &["fra", "fr", "fre", "french"], &["deu", "de", "ger", "german"],
    &["spa", "es", "spanish"], &["ita", "it", "italian"], &["rus", "ru", "russian"], &["vie", "vi", "vietnamese"],
    &["ind", "id", "indonesian"], &["msa", "ms", "may", "malay"], &["hin", "hi", "hindi"], &["por", "pt", "portuguese"],
    &["lao", "lo"], &["khm", "km", "khmer"], &["mya", "my", "bur", "burmese"],
];

pub fn normalize(code: &str) -> String {
    let base = code.trim().split(['-', '_']).next().unwrap_or("").to_lowercase();
    GROUPS.iter().find(|g| g.contains(&base.as_str())).map_or(base, |g| g[0].to_string())
}

pub fn choose(tracks: &[Track], preferred: &[String]) -> Option<i32> {
    preferred.iter().find_map(|wanted| {
        let wanted = normalize(wanted);
        tracks.iter().find(|t| t.language.as_deref().map(normalize) == Some(wanted.clone())).map(|t| t.id)
    })
}
```

```rust
// playlist.rs
use std::{cmp::Ordering, fs, path::{Path, PathBuf}};

fn extension_in(path: &Path, allowed: &[&str]) -> bool {
    path.extension().and_then(|e| e.to_str()).is_some_and(|e| allowed.iter().any(|a| e.eq_ignore_ascii_case(a)))
}

pub fn is_video(path: &Path) -> bool {
    extension_in(path, &["mp4", "mkv", "avi", "mov"])
}

fn stem(path: &Path) -> String {
    path.file_stem().map(|s| s.to_string_lossy().to_lowercase()).unwrap_or_default()
}

/// Digits compare as numbers, so E2 comes before E10.
fn natural(a: &str, b: &str) -> Ordering {
    let (mut a, mut b) = (a.chars().peekable(), b.chars().peekable());
    loop {
        match (a.peek().copied(), b.peek().copied()) {
            (None, None) => return Ordering::Equal,
            (None, _) => return Ordering::Less,
            (_, None) => return Ordering::Greater,
            (Some(x), Some(y)) if x.is_ascii_digit() && y.is_ascii_digit() => {
                let take = |it: &mut std::iter::Peekable<std::str::Chars>| {
                    let mut n = String::new();
                    while let Some(c) = it.peek().copied().filter(char::is_ascii_digit) {
                        n.push(c);
                        it.next();
                    }
                    n.trim_start_matches('0').to_string()
                };
                let (m, n) = (take(&mut a), take(&mut b));
                match m.len().cmp(&n.len()).then_with(|| m.cmp(&n)) {
                    Ordering::Equal => {}
                    other => return other,
                }
            }
            (Some(x), Some(y)) => match x.to_lowercase().cmp(y.to_lowercase()) {
                Ordering::Equal => {
                    a.next();
                    b.next();
                }
                other => return other,
            },
        }
    }
}

fn files_beside(video: &Path) -> Vec<PathBuf> {
    let Some(folder) = video.parent() else { return Vec::new() };
    let Ok(entries) = fs::read_dir(folder) else { return Vec::new() };
    let mut files: Vec<PathBuf> = entries.flatten().map(|e| e.path()).filter(|p| p.is_file()).collect();
    files.sort_by(|a, b| natural(&a.to_string_lossy(), &b.to_string_lossy()));
    files
}

pub fn videos_beside(video: &Path) -> Vec<PathBuf> {
    files_beside(video).into_iter().filter(|p| is_video(p)).collect()
}

pub fn subtitles_for(video: &Path) -> Vec<PathBuf> {
    let files = files_beside(video);
    let name = stem(video);
    let fits = |subtitle: &str, video: &str| subtitle == video || subtitle.starts_with(&format!("{video}."));
    let videos: Vec<String> = files.iter().filter(|p| is_video(p)).map(|p| stem(p)).collect();
    files
        .into_iter()
        .filter(|p| extension_in(p, &["srt", "ass"]))
        .filter(|p| {
            let s = stem(p);
            fits(&s, &name) && !videos.iter().any(|v| v.len() > name.len() && fits(&s, v))
        })
        .collect()
}
```

- [ ] **Step 4: Run** `cargo test -p vioplay-core` — Expected: 9 passed.
- [ ] **Step 5: Commit** `git add -A && git commit -m "feat: track language choice and folder playlist"`

---

### Task 4: core — the player

**Files:** Create `core/src/player.rs`; add `pub mod player;`.

**Interfaces:**
- Consumes: Task 2 and 3 types.
- Produces:
```rust
pub enum State { Idle, Opening, Playing, Paused, Ended, Failed }
pub struct Status { pub state: State, pub time_ms: i64, pub length_ms: i64 }
pub trait Engine {
    fn open(&mut self, path: &Path, start_ms: i64, subtitles: &[PathBuf]);
    fn set_paused(&mut self, paused: bool);
    fn stop(&mut self);
    fn seek(&mut self, ms: i64);
    fn set_volume(&mut self, percent: u8, muted: bool);
    fn set_rate(&mut self, rate: f32);
    fn audio_tracks(&mut self) -> Vec<Track>;
    fn subtitle_tracks(&mut self) -> Vec<Track>;
    fn set_audio(&mut self, id: i32);
    fn set_subtitle(&mut self, id: i32); // -1 = off
    fn status(&mut self) -> Status;
}
pub struct Player<E: Engine> { pub engine: E, pub settings: Settings, pub prefs: Prefs, pub history: History, .. }
impl<E: Engine> Player<E> {
    pub fn new(engine: E, settings: Settings, prefs: Prefs, history: History) -> Self;
    pub fn open(&mut self, path: &Path, now_ms: u64);
    pub fn toggle(&mut self);
    pub fn seek_to(&mut self, ms: i64);
    pub fn seek_by(&mut self, ms: i64);
    pub fn set_volume(&mut self, percent: i32);
    pub fn toggle_mute(&mut self);
    pub fn set_rate(&mut self, rate: f32);
    pub fn select_audio(&mut self, id: i32);
    pub fn select_subtitle(&mut self, id: i32);
    pub fn step(&mut self, offset: i32, now_ms: u64); // previous/next in the folder
    pub fn cancel_next(&mut self);
    pub fn tick(&mut self, now_ms: u64) -> Snapshot;
    pub fn remember(&mut self); // records the position of the open file
}
pub struct Snapshot { state, time_ms, length_ms, title, volume, muted, rate, audio, audio_id, subtitles, subtitle_id,
                      playlist: Vec<Item { name, current }>, next_in_seconds: Option<u64>, save: bool }
```
`Snapshot.save` is true when the caller should write history and prefs to disk (every 10 s while a file is open).

- [ ] **Step 1: Failing tests** — in `player.rs`, with a `Fake` engine that stores `calls: Vec<String>`, a settable `status`, `audio`, `subtitles`:

```rust
#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;

    #[derive(Default)]
    struct Fake { calls: Vec<String>, state: Option<State>, time: i64, length: i64, audio: Vec<Track>, subs: Vec<Track> }

    impl Engine for Fake {
        fn open(&mut self, path: &Path, start_ms: i64, _: &[PathBuf]) {
            self.calls.push(format!("open {} {start_ms}", path.file_name().unwrap().to_string_lossy()));
            self.state = Some(State::Playing);
        }
        fn set_paused(&mut self, p: bool) { self.state = Some(if p { State::Paused } else { State::Playing }); }
        fn stop(&mut self) { self.calls.push("stop".into()); }
        fn seek(&mut self, ms: i64) { self.calls.push(format!("seek {ms}")); self.time = ms; }
        fn set_volume(&mut self, v: u8, m: bool) { self.calls.push(format!("volume {v} {m}")); }
        fn set_rate(&mut self, _: f32) {}
        fn audio_tracks(&mut self) -> Vec<Track> { self.audio.clone() }
        fn subtitle_tracks(&mut self) -> Vec<Track> { self.subs.clone() }
        fn set_audio(&mut self, id: i32) { self.calls.push(format!("audio {id}")); }
        fn set_subtitle(&mut self, id: i32) { self.calls.push(format!("subtitle {id}")); }
        fn status(&mut self) -> Status {
            Status { state: self.state.unwrap_or(State::Idle), time_ms: self.time, length_ms: self.length }
        }
    }

    fn track(id: i32, language: &str) -> Track { Track { id, label: language.into(), language: Some(language.into()) } }

    fn folder() -> (tempfile::TempDir, PathBuf, PathBuf) {
        let dir = tempfile::tempdir().unwrap();
        let (a, b) = (dir.path().join("E1.mp4"), dir.path().join("E2.mp4"));
        fs::write(&a, b"x").unwrap();
        fs::write(&b, b"x").unwrap();
        (dir, a, b)
    }

    fn player() -> Player<Fake> {
        Player::new(Fake { length: 100_000, ..Fake::default() }, Settings::default(), Prefs::default(), History::default())
    }

    #[test]
    fn opens_where_it_was_left() {
        let (_dir, a, _) = folder();
        let mut p = player();
        p.history.record(&a, 40_000, 100_000);
        p.open(&a, 0);
        assert!(p.engine.calls.contains(&"open E1.mp4 40000".to_string()));
    }

    #[test]
    fn applies_the_preferred_tracks_once_they_appear() {
        let (_dir, a, _) = folder();
        let mut p = player();
        p.open(&a, 0);
        p.tick(100);
        p.engine.audio = vec![track(1, "eng"), track(2, "tha")];
        p.engine.subs = vec![track(3, "tha")];
        p.tick(200);
        p.tick(300);
        assert_eq!(p.engine.calls.iter().filter(|c| *c == "audio 2").count(), 1);
        assert!(p.engine.calls.contains(&"subtitle 3".to_string()));
    }

    #[test]
    fn subtitles_turned_off_stay_off_for_the_next_file() {
        let (_dir, a, b) = folder();
        let mut p = player();
        p.engine.subs = vec![track(3, "tha")];
        p.open(&a, 0);
        p.tick(100);
        p.select_subtitle(-1);
        p.engine.calls.clear();
        p.open(&b, 200);
        p.tick(300);
        assert!(p.engine.calls.contains(&"subtitle -1".to_string()));
    }

    #[test]
    fn volume_stays_between_0_and_100_and_unmutes() {
        let mut p = player();
        p.toggle_mute();
        p.set_volume(130);
        assert_eq!((p.prefs.volume, p.prefs.muted), (100, false));
        p.set_volume(-5);
        assert_eq!(p.prefs.volume, 0);
    }

    #[test]
    fn seeking_stays_inside_the_film() {
        let (_dir, a, _) = folder();
        let mut p = player();
        p.open(&a, 0);
        p.seek_by(-5_000);
        p.seek_by(500_000);
        assert!(p.engine.calls.contains(&"seek 0".to_string()));
        assert!(p.engine.calls.contains(&"seek 100000".to_string()));
    }

    #[test]
    fn the_next_episode_starts_after_ten_seconds_unless_cancelled() {
        let (_dir, a, _) = folder();
        let mut p = player();
        p.open(&a, 0);
        p.engine.state = Some(State::Ended);
        assert_eq!(p.tick(1_000).next_in_seconds, Some(10));
        assert_eq!(p.tick(6_000).next_in_seconds, Some(5));
        p.tick(11_000);
        assert!(p.engine.calls.iter().any(|c| c.starts_with("open E2.mp4")));

        p.open(&a, 20_000);
        p.engine.state = Some(State::Ended);
        p.tick(21_000);
        p.cancel_next();
        assert_eq!(p.tick(40_000).next_in_seconds, None);
    }

    #[test]
    fn asks_to_be_saved_every_ten_seconds() {
        let (_dir, a, _) = folder();
        let mut p = player();
        p.open(&a, 0);
        p.engine.time = 7_000;
        assert!(!p.tick(9_000).save);
        assert!(p.tick(10_000).save);
        assert_eq!(p.history.start_ms(&a, 100_000, true), 7_000);
        assert!(!p.tick(12_000).save);
    }
}
```

- [ ] **Step 2: Run** `cargo test -p vioplay-core player` — Expected: compile errors.

- [ ] **Step 3: Implement** (above the tests)

```rust
use crate::{history::History, language::{self, Track}, playlist, settings::{Prefs, Settings}};
use serde::Serialize;
use std::path::{Path, PathBuf};

const SAVE_EVERY_MS: u64 = 10_000;
const NEXT_AFTER_MS: u64 = 10_000;

#[derive(Clone, Copy, PartialEq, Debug, Serialize, Default)]
#[serde(rename_all = "lowercase")]
pub enum State { #[default] Idle, Opening, Playing, Paused, Ended, Failed }

#[derive(Clone, Copy)]
pub struct Status { pub state: State, pub time_ms: i64, pub length_ms: i64 }

pub trait Engine {
    fn open(&mut self, path: &Path, start_ms: i64, subtitles: &[PathBuf]);
    fn set_paused(&mut self, paused: bool);
    fn stop(&mut self);
    fn seek(&mut self, ms: i64);
    fn set_volume(&mut self, percent: u8, muted: bool);
    fn set_rate(&mut self, rate: f32);
    fn audio_tracks(&mut self) -> Vec<Track>;
    fn subtitle_tracks(&mut self) -> Vec<Track>;
    fn set_audio(&mut self, id: i32);
    fn set_subtitle(&mut self, id: i32);
    fn status(&mut self) -> Status;
}

#[derive(Serialize, Clone)]
pub struct Item { pub name: String, pub current: bool }

#[derive(Serialize, Clone, Default)]
pub struct Snapshot {
    pub state: State,
    pub time_ms: i64,
    pub length_ms: i64,
    pub title: String,
    pub volume: u8,
    pub muted: bool,
    pub rate: f32,
    pub audio: Vec<Track>,
    pub audio_id: Option<i32>,
    pub subtitles: Vec<Track>,
    pub subtitle_id: i32,
    pub playlist: Vec<Item>,
    pub next_in_seconds: Option<u64>,
    pub save: bool,
}

pub struct Player<E: Engine> {
    pub engine: E,
    pub settings: Settings,
    pub prefs: Prefs,
    pub history: History,
    files: Vec<PathBuf>,
    current: Option<PathBuf>,
    tracks_applied: bool,
    audio_id: Option<i32>,
    subtitle_id: i32,
    next_at: Option<u64>,
    ended: bool,
    saved_at: u64,
}

impl<E: Engine> Player<E> {
    pub fn new(engine: E, settings: Settings, mut prefs: Prefs, history: History) -> Self {
        prefs.clamp();
        Player {
            engine, settings, prefs, history, files: Vec::new(), current: None, tracks_applied: false,
            audio_id: None, subtitle_id: -1, next_at: None, ended: false, saved_at: 0,
        }
    }

    pub fn open(&mut self, path: &Path, now_ms: u64) {
        self.remember();
        self.files = playlist::videos_beside(path);
        let start = self.history.start_ms(path, 0, self.settings.auto_resume);
        self.current = Some(path.to_path_buf());
        self.tracks_applied = false;
        self.audio_id = None;
        self.subtitle_id = -1;
        self.next_at = None;
        self.ended = false;
        self.saved_at = now_ms;
        self.engine.open(path, start, &playlist::subtitles_for(path));
        self.engine.set_volume(self.prefs.volume, self.prefs.muted);
        self.engine.set_rate(self.prefs.rate);
    }

    pub fn toggle(&mut self) {
        self.cancel_next();
        match self.engine.status().state {
            State::Playing => self.engine.set_paused(true),
            State::Paused => self.engine.set_paused(false),
            State::Ended => {
                if let Some(path) = self.current.clone() {
                    self.open(&path, self.saved_at);
                }
            }
            _ => {}
        }
    }

    pub fn seek_to(&mut self, ms: i64) {
        self.cancel_next();
        let length = self.engine.status().length_ms;
        self.engine.seek(if length > 0 { ms.clamp(0, length) } else { ms.max(0) });
    }

    pub fn seek_by(&mut self, ms: i64) {
        let now = self.engine.status().time_ms;
        self.seek_to(now.saturating_add(ms));
    }

    pub fn set_volume(&mut self, percent: i32) {
        self.cancel_next();
        self.prefs.volume = percent.clamp(0, 100) as u8;
        self.prefs.muted = false;
        self.engine.set_volume(self.prefs.volume, false);
    }

    pub fn toggle_mute(&mut self) {
        self.cancel_next();
        self.prefs.muted = !self.prefs.muted;
        self.engine.set_volume(self.prefs.volume, self.prefs.muted);
    }

    pub fn set_rate(&mut self, rate: f32) {
        self.cancel_next();
        self.prefs.rate = rate;
        self.prefs.clamp();
        self.engine.set_rate(self.prefs.rate);
    }

    pub fn select_audio(&mut self, id: i32) {
        self.cancel_next();
        if let Some(track) = self.engine.audio_tracks().into_iter().find(|t| t.id == id) {
            self.prefs.audio_language = track.language;
            self.audio_id = Some(id);
            self.engine.set_audio(id);
        }
    }

    pub fn select_subtitle(&mut self, id: i32) {
        self.cancel_next();
        self.prefs.subtitles_on = Some(id >= 0);
        if let Some(track) = self.engine.subtitle_tracks().into_iter().find(|t| t.id == id) {
            self.prefs.subtitle_language = track.language;
        }
        self.subtitle_id = id;
        self.engine.set_subtitle(id);
    }

    pub fn step(&mut self, offset: i32, now_ms: u64) {
        if let Some(path) = self.neighbour(offset) {
            self.open(&path, now_ms);
        }
    }

    fn neighbour(&self, offset: i32) -> Option<PathBuf> {
        let current = self.current.as_ref()?;
        let index = self.files.iter().position(|f| f == current)? as i64 + offset as i64;
        usize::try_from(index).ok().and_then(|i| self.files.get(i)).cloned()
    }

    pub fn cancel_next(&mut self) {
        self.next_at = None;
    }

    pub fn remember(&mut self) {
        let status = self.engine.status();
        if let Some(path) = &self.current {
            if status.time_ms > 0 {
                self.history.record(path, status.time_ms, status.length_ms);
            }
        }
    }

    fn apply_tracks(&mut self) {
        let audio = self.engine.audio_tracks();
        let subtitles = self.engine.subtitle_tracks();
        if audio.is_empty() && subtitles.is_empty() {
            return; // not known yet
        }
        self.tracks_applied = true;
        let remembered: Vec<String> = self.prefs.audio_language.iter().cloned().collect();
        let id = language::choose(&audio, &remembered)
            .or_else(|| language::choose(&audio, &self.settings.audio_languages))
            .or_else(|| audio.first().map(|t| t.id));
        if let Some(id) = id {
            self.audio_id = Some(id);
            self.engine.set_audio(id);
        }

        let remembered: Vec<String> = self.prefs.subtitle_language.iter().cloned().collect();
        let preferred = language::choose(&subtitles, &remembered)
            .or_else(|| language::choose(&subtitles, &self.settings.subtitle_languages));
        self.subtitle_id = match self.prefs.subtitles_on {
            Some(false) => -1,
            Some(true) => preferred.or_else(|| subtitles.first().map(|t| t.id)).unwrap_or(-1),
            None => preferred.unwrap_or(-1),
        };
        self.engine.set_subtitle(self.subtitle_id);
    }

    pub fn tick(&mut self, now_ms: u64) -> Snapshot {
        let status = self.engine.status();
        if !self.tracks_applied && status.state == State::Playing {
            self.apply_tracks();
        }

        let mut save = false;
        if self.current.is_some() && now_ms.saturating_sub(self.saved_at) >= SAVE_EVERY_MS {
            self.remember();
            self.saved_at = now_ms;
            save = true;
        }

        if status.state == State::Ended && !self.ended {
            self.ended = true;
            if let Some(path) = &self.current {
                self.history.record(path, status.length_ms, status.length_ms);
            }
            save = true;
            if self.settings.auto_next && self.neighbour(1).is_some() {
                self.next_at = Some(now_ms + NEXT_AFTER_MS);
            }
        }

        if self.next_at.is_some_and(|at| now_ms >= at) {
            self.next_at = None;
            self.step(1, now_ms);
        }

        Snapshot {
            state: status.state,
            time_ms: status.time_ms,
            length_ms: status.length_ms,
            title: self.current.as_ref().and_then(|p| p.file_stem()).map(|s| s.to_string_lossy().into_owned()).unwrap_or_default(),
            volume: self.prefs.volume,
            muted: self.prefs.muted,
            rate: self.prefs.rate,
            audio: self.engine.audio_tracks(),
            audio_id: self.audio_id,
            subtitles: self.engine.subtitle_tracks(),
            subtitle_id: self.subtitle_id,
            playlist: self.files.iter().map(|f| Item {
                name: f.file_stem().map(|s| s.to_string_lossy().into_owned()).unwrap_or_default(),
                current: Some(f) == self.current.as_ref(),
            }).collect(),
            next_in_seconds: self.next_at.map(|at| at.saturating_sub(now_ms).div_ceil(1000)),
            save,
        }
    }
}
```
Note: `open` calls `remember()` before switching, so after `Ended` the finished position (100%) is kept because `time_ms` equals the length; the `Fake` in the tests keeps `time` as set.

- [ ] **Step 4: Run** `cargo test -p vioplay-core` — Expected: 16 passed.
- [ ] **Step 5: Commit** `git add -A && git commit -m "feat: player rules behind an engine trait"`

---

### Task 5: vlc — the real engine

**Files:** Create `vlc/{Cargo.toml,src/lib.rs,tests/engine.rs}`; add `"vlc"` to the workspace members.

**Interfaces:**
- Consumes: `vioplay_core::player::{Engine, State, Status}`, `vioplay_core::language::Track`.
- Produces: `VlcEngine::new(folder: &Path, hwnd: isize, extra_args: &[&str]) -> Result<VlcEngine, String>` (`hwnd == 0` = no window, for `duration_ms` only; VLC's dummy video output crashes, so the engine test draws into a hidden window); `VlcEngine::duration_ms(&self, path: &Path) -> Option<i64>`.

`vlc/Cargo.toml`
```toml
[package]
name = "vioplay-vlc"
version = "0.1.0"
edition = "2021"

[dependencies]
vioplay-core = { path = "../core" }
libloading = "0.8"

[dev-dependencies]
tempfile = "3"
```

- [ ] **Step 1: Failing test** `vlc/tests/engine.rs`

```rust
use std::{path::{Path, PathBuf}, process::Command, thread::sleep, time::{Duration, Instant}};
use vioplay_core::player::{Engine, State};
use vioplay_vlc::VlcEngine;

fn libvlc() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../vendor/libvlc")
}

fn make_video(dir: &Path) -> PathBuf {
    std::fs::write(dir.join("in.srt"), "1\n00:00:00,000 --> 00:00:20,000\nhello\n").unwrap();
    let out = dir.join("test clip ทดสอบ.mkv");
    let status = Command::new("ffmpeg")
        .args(["-y", "-v", "error", "-f", "lavfi", "-i", "testsrc2=size=320x180:rate=25", "-f", "lavfi", "-i", "sine", "-i"])
        .arg(dir.join("in.srt"))
        .args(["-t", "20", "-map", "0:v", "-map", "1:a", "-map", "2", "-c:v", "libx264", "-preset", "ultrafast",
               "-c:a", "aac", "-c:s", "srt", "-metadata:s:a:0", "language=tha", "-metadata:s:s:0", "language=tha"])
        .arg(&out)
        .status()
        .expect("ffmpeg");
    assert!(status.success());
    out
}

fn wait(mut done: impl FnMut() -> bool) {
    let start = Instant::now();
    while !done() {
        assert!(start.elapsed() < Duration::from_secs(10), "timed out");
        sleep(Duration::from_millis(50));
    }
}

#[test]
fn plays_from_a_start_time_with_tagged_tracks_and_seeks() {
    let dir = tempfile::tempdir().unwrap();
    let video = make_video(dir.path());
    let mut engine = VlcEngine::new(&libvlc(), 0, &["--vout=dummy", "--aout=dummy"]).unwrap();

    assert!((19_000..=21_000).contains(&engine.duration_ms(&video).unwrap()));
    engine.open(&video, 8_000, &[]);
    wait(|| engine.status().state == State::Playing && engine.status().time_ms >= 8_000);
    wait(|| !engine.audio_tracks().is_empty() && !engine.subtitle_tracks().is_empty());
    assert_eq!(engine.audio_tracks()[0].language.as_deref(), Some("tha"));
    engine.seek(15_000);
    wait(|| engine.status().time_ms >= 15_000);
    wait(|| engine.status().state == State::Ended);
    engine.stop();
}
```

- [ ] **Step 2: Run** `cargo test -p vioplay-vlc` — Expected: compile error (no `VlcEngine`).

- [ ] **Step 3: Implement** `vlc/src/lib.rs`

Structure: load `libvlccore.dll` then `libvlc.dll` as in the spike's `vlc.rs`, resolve each symbol once into a struct of function pointers, and implement `Engine`. Args: `--no-video-title-show`, `--no-sub-autodetect-file`, `--quiet`, plus `extra_args`.

```rust
use libloading::Library;
use std::{ffi::{c_char, c_float, c_int, c_uint, c_void, CStr, CString}, path::{Path, PathBuf}, thread::sleep, time::Duration};
use vioplay_core::{language::Track, player::{Engine, State, Status}};

type P = *mut c_void;

#[repr(C)]
struct Description { id: c_int, name: *const c_char, next: *const Description }

#[repr(C)]
struct MediaTrack {
    codec: u32, fourcc: u32, id: c_int, kind: c_int, profile: c_int, level: c_int,
    details: P, bitrate: c_uint, language: *const c_char, description: *const c_char,
}

macro_rules! api {
    ($($name:ident: fn($($t:ty),*) $(-> $r:ty)?;)*) => {
        #[allow(non_snake_case)]
        struct Api { $($name: unsafe extern "C" fn($($t),*) $(-> $r)?,)* }
        impl Api {
            unsafe fn load(lib: &Library) -> Result<Self, libloading::Error> {
                Ok(Api { $($name: *lib.get(concat!(stringify!($name), "\0").as_bytes())?,)* })
            }
        }
    };
}

api! {
    libvlc_new: fn(c_int, *const *const c_char) -> P;
    libvlc_release: fn(P);
    libvlc_media_new_path: fn(P, *const c_char) -> P;
    libvlc_media_add_option: fn(P, *const c_char);
    libvlc_media_release: fn(P);
    libvlc_media_parse_with_options: fn(P, c_int, c_int) -> c_int;
    libvlc_media_get_parsed_status: fn(P) -> c_int;
    libvlc_media_get_duration: fn(P) -> i64;
    libvlc_media_tracks_get: fn(P, *mut *mut *mut MediaTrack) -> c_uint;
    libvlc_media_tracks_release: fn(*mut *mut MediaTrack, c_uint);
    libvlc_media_player_new: fn(P) -> P;
    libvlc_media_player_release: fn(P);
    libvlc_media_player_set_hwnd: fn(P, P);
    libvlc_media_player_set_media: fn(P, P);
    libvlc_media_player_get_media: fn(P) -> P;
    libvlc_media_player_play: fn(P) -> c_int;
    libvlc_media_player_set_pause: fn(P, c_int);
    libvlc_media_player_stop: fn(P);
    libvlc_media_player_get_state: fn(P) -> c_int;
    libvlc_media_player_get_time: fn(P) -> i64;
    libvlc_media_player_set_time: fn(P, i64);
    libvlc_media_player_get_length: fn(P) -> i64;
    libvlc_media_player_set_rate: fn(P, c_float) -> c_int;
    libvlc_audio_set_volume: fn(P, c_int) -> c_int;
    libvlc_audio_set_mute: fn(P, c_int);
    libvlc_audio_get_track_description: fn(P) -> *mut Description;
    libvlc_audio_set_track: fn(P, c_int) -> c_int;
    libvlc_video_get_spu_description: fn(P) -> *mut Description;
    libvlc_video_set_spu: fn(P, c_int) -> c_int;
    libvlc_video_set_subtitle_file: fn(P, *const c_char) -> c_int;
    libvlc_track_description_list_release: fn(*mut Description);
}

pub struct VlcEngine {
    api: Api,
    instance: P,
    player: P,
    subtitles: Vec<PathBuf>,
    volume: (u8, bool),
    rate: f32,
    just_opened: bool,
    _libraries: [Library; 2],
}

// Used from one thread at a time: the app keeps it on the player thread.
unsafe impl Send for VlcEngine {}

fn c_path(path: &Path) -> CString {
    CString::new(path.to_string_lossy().as_bytes()).unwrap_or_default()
}

unsafe fn text(value: *const c_char) -> Option<String> {
    (!value.is_null()).then(|| CStr::from_ptr(value).to_string_lossy().into_owned())
}

impl VlcEngine {
    pub fn new(folder: &Path, hwnd: isize, extra_args: &[&str]) -> Result<Self, String> {
        unsafe {
            let core = Library::new(folder.join("libvlccore.dll")).map_err(|e| e.to_string())?;
            let library = Library::new(folder.join("libvlc.dll")).map_err(|e| e.to_string())?;
            let api = Api::load(&library).map_err(|e| e.to_string())?;
            let args: Vec<CString> = ["--no-video-title-show", "--no-sub-autodetect-file", "--quiet"]
                .iter().chain(extra_args).map(|a| CString::new(*a).unwrap()).collect();
            let pointers: Vec<*const c_char> = args.iter().map(|a| a.as_ptr()).collect();
            let instance = (api.libvlc_new)(pointers.len() as c_int, pointers.as_ptr());
            if instance.is_null() {
                return Err("libvlc_new failed".into());
            }
            let player = (api.libvlc_media_player_new)(instance);
            if hwnd != 0 {
                (api.libvlc_media_player_set_hwnd)(player, hwnd as P);
            }
            Ok(VlcEngine { api, instance, player, subtitles: Vec::new(), volume: (100, false), rate: 1.0, just_opened: false, _libraries: [library, core] })
        }
    }

    pub fn duration_ms(&self, path: &Path) -> Option<i64> {
        unsafe {
            let media = (self.api.libvlc_media_new_path)(self.instance, c_path(path).as_ptr());
            if media.is_null() {
                return None;
            }
            (self.api.libvlc_media_parse_with_options)(media, 0, 5_000);
            for _ in 0..120 {
                if (self.api.libvlc_media_get_parsed_status)(media) != 0 {
                    break;
                }
                sleep(Duration::from_millis(50));
            }
            let duration = (self.api.libvlc_media_get_duration)(media);
            (self.api.libvlc_media_release)(media);
            (duration > 0).then_some(duration)
        }
    }

    /// (track id, language) of the open media.
    unsafe fn languages(&self) -> Vec<(c_int, String)> {
        let media = (self.api.libvlc_media_player_get_media)(self.player);
        if media.is_null() {
            return Vec::new();
        }
        let mut list: *mut *mut MediaTrack = std::ptr::null_mut();
        let count = (self.api.libvlc_media_tracks_get)(media, &mut list);
        let found = (0..count as usize)
            .filter_map(|i| {
                let track = &**list.add(i);
                text(track.language).map(|language| (track.id, language))
            })
            .collect();
        if count > 0 {
            (self.api.libvlc_media_tracks_release)(list, count);
        }
        (self.api.libvlc_media_release)(media);
        found
    }

    unsafe fn tracks(&self, head: *mut Description) -> Vec<Track> {
        let languages = self.languages();
        let mut tracks = Vec::new();
        let mut node = head as *const Description;
        while !node.is_null() {
            let id = (*node).id;
            if id >= 0 {
                tracks.push(Track {
                    id,
                    label: text((*node).name).unwrap_or_default(),
                    language: languages.iter().find(|(i, _)| *i == id).map(|(_, l)| l.clone()),
                });
            }
            node = (*node).next;
        }
        if !head.is_null() {
            (self.api.libvlc_track_description_list_release)(head);
        }
        tracks
    }
}

impl Engine for VlcEngine {
    fn open(&mut self, path: &Path, start_ms: i64, subtitles: &[PathBuf]) {
        unsafe {
            (self.api.libvlc_media_player_stop)(self.player);
            let media = (self.api.libvlc_media_new_path)(self.instance, c_path(path).as_ptr());
            if media.is_null() {
                return;
            }
            if start_ms > 0 {
                let option = CString::new(format!(":start-time={:.3}", start_ms as f64 / 1000.0)).unwrap();
                (self.api.libvlc_media_add_option)(media, option.as_ptr());
            }
            (self.api.libvlc_media_player_set_media)(self.player, media);
            (self.api.libvlc_media_release)(media);
            (self.api.libvlc_media_player_play)(self.player);
        }
        self.subtitles = subtitles.to_vec(); // added once playback has started
        self.just_opened = true;
    }

    fn set_paused(&mut self, paused: bool) {
        unsafe { (self.api.libvlc_media_player_set_pause)(self.player, paused as c_int) }
    }

    fn stop(&mut self) {
        unsafe { (self.api.libvlc_media_player_stop)(self.player) }
    }

    fn seek(&mut self, ms: i64) {
        unsafe { (self.api.libvlc_media_player_set_time)(self.player, ms) }
    }

    fn set_volume(&mut self, percent: u8, muted: bool) {
        self.volume = (percent, muted);
        unsafe {
            (self.api.libvlc_audio_set_volume)(self.player, percent as c_int);
            (self.api.libvlc_audio_set_mute)(self.player, muted as c_int);
        }
    }

    fn set_rate(&mut self, rate: f32) {
        self.rate = rate;
        unsafe { (self.api.libvlc_media_player_set_rate)(self.player, rate) };
    }

    fn audio_tracks(&mut self) -> Vec<Track> {
        unsafe {
            let head = (self.api.libvlc_audio_get_track_description)(self.player);
            self.tracks(head)
        }
    }

    fn subtitle_tracks(&mut self) -> Vec<Track> {
        unsafe {
            let head = (self.api.libvlc_video_get_spu_description)(self.player);
            self.tracks(head)
        }
    }

    fn set_audio(&mut self, id: i32) {
        unsafe { (self.api.libvlc_audio_set_track)(self.player, id) };
    }

    fn set_subtitle(&mut self, id: i32) {
        unsafe { (self.api.libvlc_video_set_spu)(self.player, id) };
    }

    fn status(&mut self) -> Status {
        // libvlc_state_t: 0 nothing, 1 opening, 2 buffering, 3 playing, 4 paused, 5 stopped, 6 ended, 7 error
        let state = match unsafe { (self.api.libvlc_media_player_get_state)(self.player) } {
            1 | 2 => State::Opening,
            3 => State::Playing,
            4 => State::Paused,
            6 => State::Ended,
            7 => State::Failed,
            _ => State::Idle,
        };
        if state == State::Playing && std::mem::take(&mut self.just_opened) {
            for file in std::mem::take(&mut self.subtitles) {
                unsafe { (self.api.libvlc_video_set_subtitle_file)(self.player, c_path(&file).as_ptr()) };
            }
            // audio output exists only now: apply what was asked before it did
            let ((percent, muted), rate) = (self.volume, self.rate);
            self.set_volume(percent, muted);
            self.set_rate(rate);
        }
        unsafe {
            Status {
                state,
                time_ms: (self.api.libvlc_media_player_get_time)(self.player).max(0),
                length_ms: (self.api.libvlc_media_player_get_length)(self.player).max(0),
            }
        }
    }
}

impl Drop for VlcEngine {
    fn drop(&mut self) {
        unsafe {
            (self.api.libvlc_media_player_stop)(self.player);
            (self.api.libvlc_media_player_release)(self.player);
            (self.api.libvlc_release)(self.instance);
        }
    }
}
```
Volume and rate set before the audio output exists can be lost, which is why `status` applies them again once playback has started.

- [ ] **Step 4: Run** `cargo test -p vioplay-vlc` — Expected: 1 passed. If the language or ids differ from `libvlc_media_tracks_get`, fix the mapping here, not in `core`.
- [ ] **Step 5: Commit** `git add -A && git commit -m "feat: libVLC engine"`

---

### Task 6: src-tauri — player thread and commands

**Files:** Create `src-tauri/src/session.rs`; modify `main.rs`, `src-tauri/Cargo.toml` (add `vioplay-core = { path = "../core" }`, `vioplay-vlc = { path = "../vlc" }`).

**Interfaces:**
- Produces commands (all return immediately): `open_path(path: String)`, `toggle()`, `seek_to(ms: i64)`, `seek_by(ms: i64)`, `set_volume(percent: i32)`, `toggle_mute()`, `set_rate(rate: f32)`, `select_audio(id: i32)`, `select_subtitle(id: i32)`, `step(offset: i32)`, `cancel_next()`, `set_playlist(open: bool, width: f64)`, `get_settings() -> Settings`, `set_settings(settings: Settings)`, `toggle_fullscreen()`, `drag_window()`, `startup_file() -> Option<String>`, `durations() -> Vec<Option<i64>>`. Event `snapshot` (payload `Snapshot` + `prefs.playlist_open`, `prefs.playlist_width`, `fullscreen`, `error: Option<String>`) every 200 ms.

- [ ] **Step 1:** A dedicated thread owns the player: libVLC's `stop` can deadlock when called from the thread that owns the video window.

```rust
pub enum Message {
    Do(Box<dyn FnOnce(&mut Player<VlcEngine>, u64) + Send>),
    Quit(std::sync::mpsc::Sender<()>),
}

pub struct Session { pub tx: std::sync::mpsc::Sender<Message> }

impl Session {
    pub fn send(&self, action: impl FnOnce(&mut Player<VlcEngine>, u64) + Send + 'static) {
        let _ = self.tx.send(Message::Do(Box::new(action)));
    }

    pub fn start(app: tauri::AppHandle, video: isize, libvlc: PathBuf, data: PathBuf) -> Result<Session, String> {
        let (tx, rx) = std::sync::mpsc::channel();
        let (ready, started) = std::sync::mpsc::channel();
        std::thread::spawn(move || {
            let engine = match VlcEngine::new(&libvlc, video, &[]) {
                Ok(engine) => engine,
                Err(error) => return ready.send(Err(error)).unwrap_or_default(),
            };
            let _ = ready.send(Ok(()));
            let mut player = Player::new(
                engine,
                store::load(&data.join("settings.json")),
                store::load(&data.join("player.json")),
                store::load(&data.join("history.json")),
            );
            let clock = std::time::Instant::now();
            loop {
                let message = rx.recv_timeout(Duration::from_millis(200));
                let now = clock.elapsed().as_millis() as u64;
                match message {
                    Ok(Message::Do(action)) => action(&mut player, now),
                    Ok(Message::Quit(done)) => {
                        player.remember();
                        write(&data, &player);
                        let _ = done.send(());
                        break;
                    }
                    Err(RecvTimeoutError::Disconnected) => break,
                    Err(RecvTimeoutError::Timeout) => {}
                }
                let snapshot = player.tick(now);
                if snapshot.save {
                    write(&data, &player);
                }
                let _ = app.emit_to("controls", "snapshot", /* snapshot with prefs, fullscreen */ &snapshot);
            }
        });
        started.recv().map_err(|e| e.to_string())??;
        Ok(Session { tx })
    }
}

fn write(data: &Path, player: &Player<VlcEngine>) {
    let _ = store::save(&data.join("settings.json"), &player.settings);
    let _ = store::save(&data.join("player.json"), &player.prefs);
    let _ = store::save(&data.join("history.json"), &player.history);
}
```

Each command is one line, for example:
```rust
#[tauri::command]
pub fn set_volume(session: State<Session>, percent: i32) {
    session.send(move |player, _| player.set_volume(percent));
}
```
`open_path` ignores paths for which `playlist::is_video` is false. `toggle_fullscreen` and `drag_window` act on the `main` window (`set_fullscreen(!is_fullscreen())`, `start_dragging()`). `durations` runs on a blocking task with its own `VlcEngine::new(.., 0, &[])` and caches by path.

- [ ] **Step 2:** libVLC folder: `VIOPLAY_LIBVLC`, else `<exe dir>/libvlc`, else the first `vendor/libvlc` found walking up from the exe. Missing → the snapshot event carries `error: "ไม่พบ libVLC"` and the app stays open. Data folder: `%APPDATA%\VioPlay`.

- [ ] **Step 3:** In `main.rs`, `windows::quit` sends `Message::Quit` and waits up to 3 s before `app.exit(0)`.

- [ ] **Step 4: Verify** `cargo build --release`, then run with a generated test video as the argument after temporarily sending `player.open` for the first argument from `setup`. Expected: the picture plays inside the window; closing and reopening resumes.
- [ ] **Step 5: Commit** `git add -A && git commit -m "feat: player thread and commands"`

---

### Task 7: UI — controls, keyboard, wheel, window

**Files:** Create `ui/src/lib/{api.ts,keys.ts,keys.test.ts,ControlBar.svelte}`; rewrite `ui/src/App.svelte`.

**Interfaces:**
- Consumes: Task 6 commands and `snapshot` event.
- Produces: `keys.action(code: string, ctrl: boolean, step: number): [command: string, args: object] | null`.

- [ ] **Step 1: Failing test** `ui/src/lib/keys.test.ts`

```ts
import { expect, test } from "vitest";
import { action } from "./keys";

test("keys are matched by position, so a Thai layout works", () => {
  expect(action("KeyM", false, 5)).toEqual(["toggle_mute", {}]);
  expect(action("Space", false, 5)).toEqual(["toggle", {}]);
});

test("arrows use the seek step, with Ctrl a minute", () => {
  expect(action("ArrowRight", false, 10)).toEqual(["seek_by", { ms: 10000 }]);
  expect(action("ArrowLeft", true, 10)).toEqual(["seek_by", { ms: -60000 }]);
  expect(action("KeyM", true, 5)).toBeNull();
});
```

- [ ] **Step 2:** `npm test` — Expected: fails, `./keys` missing.

- [ ] **Step 3:** `ui/src/lib/keys.ts`

```ts
export type Action = [string, Record<string, unknown>] | null;

export function action(code: string, ctrl: boolean, step: number): Action {
  if (code === "ArrowLeft" || code === "ArrowRight") {
    return ["seek_by", { ms: (code === "ArrowLeft" ? -1 : 1) * (ctrl ? 60 : step) * 1000 }];
  }
  if (ctrl) return code === "KeyO" ? ["pick_file", {}] : null;
  const plain: Record<string, Action> = {
    Space: ["toggle", {}], KeyM: ["toggle_mute", {}], KeyF: ["toggle_fullscreen", {}], Home: ["seek_to", { ms: 0 }],
    ArrowUp: ["volume_by", { step: 5 }], ArrowDown: ["volume_by", { step: -5 }],
    KeyA: ["cycle_audio", {}], KeyS: ["cycle_subtitle", {}], Escape: ["escape", {}],
  };
  return plain[code] ?? null;
}
```
`volume_by`, `cycle_audio`, `cycle_subtitle`, `escape` and `pick_file` are handled in `App.svelte` from the latest snapshot (`set_volume(volume + step)`, next track id wrapping with -1 = off for subtitles, leave full screen, the dialog plugin's `open` filtered to the four types then `open_path`).

Subtitle and audio delay keys (G H J K in the old app) are not in spec §4 and are left out.

- [ ] **Step 4:** `ControlBar.svelte`: seek range (value follows `time_ms` unless dragging, `seek_to` on change), times `m:ss` / `h:mm:ss`, play/pause, previous/next, volume range with the number beside it and a mute button, rate select (0.25, 0.5, 0.75, 1, 1.25, 1.5, 2), audio and subtitle selects (with "ปิดซับ" = -1), playlist, open-file, settings and full-screen buttons. It hides after 3 s without pointer movement while playing. Style: the spike's bar (`rgba(20,18,40,.72)`, radius 20 px, buttons gradient `#7c5cff → #4f8cff`).

`App.svelte` behaviour:
- `keydown` on `window` → `action(e.code, e.ctrlKey, settings.seek_step_seconds)`; ignore events from inputs of type text and when `e.altKey`.
- `wheel`: vertical → volume ±5 per event with non-zero `deltaY`; horizontal → add `deltaX` and `seek_by(±step)` for every 100 px accumulated.
- Pointer down on the picture and moved more than 4 px → `drag_window`; double click → `toggle_fullscreen`; single click does nothing.
- On mount: `get_settings`, then `startup_file` → `open_path` when it returns a path.
- `tauri://drag-drop` → `open_path` for the first video.
- "กำลังเล่นตอนถัดไปใน N วินาที" with a ยกเลิก button (`cancel_next`) when `next_in_seconds` is not null.
- `error` or `state === "failed"` → "เปิดวิดีโอนี้ไม่ได้".

- [ ] **Step 5: Verify** `npm test && npm run check && npm run build`, `cargo build --release`, then run with a test video and check: every button and key above (with the Thai keyboard layout active), both wheels, dragging, full screen in and out (**the full-screen part of the Task 1 gate**). Record in `docs/window-checklist.md`.
- [ ] **Step 6: Commit** `git add -A && git commit -m "feat: player controls, keyboard and wheel"`

---

### Task 8: UI — playlist, settings, and the final check

**Files:** Create `ui/src/lib/{Playlist.svelte,SettingsPanel.svelte}`, `README.md`; modify `App.svelte`.

- [ ] **Step 1:** `Playlist.svelte`: right-hand panel, rows "`N. name`" with duration from `durations()` (called once when the list of names changes), current row highlighted and scrolled into view, click → `step(index - current)`, left edge draggable between 240 and 640 px, `set_playlist(open, width)` when toggled and when the drag ends.
- [ ] **Step 2:** `SettingsPanel.svelte`: seek step (1–120), preferred audio and subtitle languages (comma separated), resume automatically, play the next episode automatically; "บันทึก" → `set_settings`.
- [ ] **Step 3:** `README.md`: the build commands of Task 1 Step 4 and where data is stored.
- [ ] **Step 4: Verify** `cargo test`, `npm test`, `npm run check`, `npm run build`, `cargo build --release`. With two generated test videos in one folder (the second with a `.th.srt` beside it): resume, next-episode countdown and cancel, subtitles off staying off for the next file, playlist width and volume kept after restart.
- [ ] **Step 5: Commit** `git add -A && git commit -m "feat: playlist and player settings"`
- [ ] **Step 6:** Report to the user what was checked, what was not (other monitor scale if only one), and ask them to try it before planning phase 2.

//! What the music player needs from a track: what it says about itself and how its sound moves. ffmpeg only reads the
//! file and answers on a pipe; nothing is written to disk.

use crate::{pictures, secret::Room};
use base64::{engine::general_purpose::STANDARD, Engine as _};
use serde::Serialize;
use std::{
    collections::HashMap,
    io::Read,
    os::windows::process::CommandExt,
    path::{Path, PathBuf},
    process::{Child, Command, Stdio},
    sync::{LazyLock, Mutex},
};
use tauri::State;
use vioplay_core::{
    music::{self, Analyzer, Outline, Tags},
    playlist,
};

const CREATE_NO_WINDOW: u32 = 0x0800_0000;
/// Two hours of one track are analysed; past that the bars rest.
const LONGEST: &str = "7200";

fn run(tool: &str, before: &[&str], track: &Path, after: &[&str]) -> Option<Child> {
    Command::new(pictures::tool(tool))
        .args(before)
        .arg(track)
        .args(after)
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .creation_flags(CREATE_NO_WINDOW)
        .spawn()
        .ok()
}

fn output(tool: &str, before: &[&str], track: &Path, after: &[&str]) -> Option<Vec<u8>> {
    let done = run(tool, before, track, after)?.wait_with_output().ok()?;
    (done.status.success() && !done.stdout.is_empty()).then_some(done.stdout)
}

/// The picture inside the file, or else the one of its folder, small.
fn cover(track: &Path, side: u32) -> Option<String> {
    let scale = format!("scale={side}:{side}:force_original_aspect_ratio=decrease");
    let shrink = ["-an", "-frames:v", "1", "-vf", &scale, "-f", "image2pipe", "-vcodec", "mjpeg", "-"];
    let from = |picture: &Path| output("ffmpeg", &["-v", "quiet", "-nostdin", "-i"], picture, &shrink);
    let jpeg = from(track).or_else(|| from(&music::folder_cover(track)?))?;
    Some(format!("data:image/jpeg;base64,{}", STANDARD.encode(jpeg)))
}

fn song(room: &Room, path: String) -> Result<PathBuf, String> {
    let path = PathBuf::from(path);
    let ok = playlist::is_audio(&path) && room.allows(&path) && path.is_file();
    ok.then_some(path).ok_or_else(|| "ไม่พบไฟล์".into())
}

/// libVLC only estimates the length of some songs (an mp3 with a cover inside), so ffprobe is asked.
pub(crate) fn duration_ms(track: &Path) -> Option<i64> {
    let asked = ["-v", "quiet", "-of", "csv=p=0", "-show_entries", "format=duration"];
    music::length_ms(&String::from_utf8_lossy(&output("ffprobe", &asked, track, &[])?))
}

pub(crate) fn tags_of(track: &Path) -> Tags {
    let asked = ["-v", "quiet", "-of", "json", "-show_entries", "format_tags:stream_tags"];
    let found = output("ffprobe", &asked, track, &[]).map(|json| music::tags(&String::from_utf8_lossy(&json)));
    found.unwrap_or_default()
}

#[derive(Serialize)]
pub struct Track {
    #[serde(flatten)]
    tags: Tags,
    cover: Option<String>,
}

#[tauri::command]
pub async fn track_info(room: State<'_, Room>, path: String) -> Result<Track, String> {
    let path = song(&room, path)?;
    tauri::async_runtime::spawn_blocking(move || {
        Track { tags: tags_of(&path), cover: cover(&path, 360) }
    })
    .await
    .map_err(|e| e.to_string())
}

/// The cover for a row of the song list, read once a run.
#[tauri::command]
pub async fn track_thumb(room: State<'_, Room>, path: String) -> Result<Option<String>, String> {
    static KNOWN: LazyLock<Mutex<HashMap<PathBuf, Option<String>>>> = LazyLock::new(Mutex::default);
    let path = song(&room, path)?;
    if let Some(known) = KNOWN.lock().ok().and_then(|k| k.get(&path).cloned()) {
        return Ok(known);
    }
    tauri::async_runtime::spawn_blocking(move || {
        let found = cover(&path, 72);
        if let Ok(mut known) = KNOWN.lock() {
            known.insert(path, found.clone());
        }
        found
    })
    .await
    .map_err(|e| e.to_string())
}

/// The sound of a track, one channel of 16 bit numbers, handed over piece by piece.
fn listen(track: &Path, rate: u32, mut take: impl FnMut(&[i16])) -> Option<()> {
    let rate = rate.to_string();
    let after = ["-vn", "-ac", "1", "-ar", &rate, "-t", LONGEST, "-f", "s16le", "-"];
    let mut child = run("ffmpeg", &["-v", "quiet", "-nostdin", "-i"], track, &after)?;
    let mut sound = child.stdout.take()?;
    let (mut buffer, mut held) = ([0u8; 16 * 1024], 0);
    loop {
        let read = match sound.read(&mut buffer[held..]) {
            Ok(0) | Err(_) => break,
            Ok(read) => held + read,
        };
        let samples: Vec<i16> = buffer[..read].chunks_exact(2).map(|b| i16::from_le_bytes([b[0], b[1]])).collect();
        take(&samples);
        // a sample cut in half waits for its other byte
        held = read % 2;
        if held == 1 {
            buffer[0] = buffer[read - 1];
        }
    }
    let _ = child.wait();
    Some(())
}

/// The small waveform for a row of the song list, worked out once a run.
#[tauri::command]
pub async fn track_outline(room: State<'_, Room>, path: String) -> Result<Option<String>, String> {
    static KNOWN: LazyLock<Mutex<HashMap<PathBuf, Option<String>>>> = LazyLock::new(Mutex::default);
    let path = song(&room, path)?;
    if let Some(known) = KNOWN.lock().ok().and_then(|k| k.get(&path).cloned()) {
        return Ok(known);
    }
    tauri::async_runtime::spawn_blocking(move || {
        let mut outline = Outline::default();
        let found = listen(&path, music::ROW_RATE, |samples| outline.feed(samples))
            .map(|()| outline.finish())
            .filter(|points| !points.is_empty())
            .map(|points| STANDARD.encode(points));
        if let Ok(mut known) = KNOWN.lock() {
            known.insert(path, found.clone());
        }
        found
    })
    .await
    .map_err(|e| e.to_string())
}

fn analyse(track: &Path) -> Option<music::Picture> {
    let mut analyzer = Analyzer::default();
    listen(track, music::SAMPLE_RATE, |samples| analyzer.feed(samples))?;
    Some(analyzer.finish()).filter(|picture| !picture.bars.is_empty())
}

/// `vioplay_core::music::Picture` as text the page can take.
#[derive(Serialize)]
pub struct Waves {
    bars: String,
    wave: String,
    peaks: String,
}

/// The waves of the whole track, to be drawn as it plays.
#[tauri::command]
pub async fn track_waves(room: State<'_, Room>, path: String) -> Result<Option<Waves>, String> {
    let path = song(&room, path)?;
    let encode = |p: music::Picture| Waves { bars: STANDARD.encode(p.bars), wave: STANDARD.encode(p.wave), peaks: STANDARD.encode(p.peaks) };
    tauri::async_runtime::spawn_blocking(move || analyse(&path).map(encode))
        .await
        .map_err(|e| e.to_string())
}

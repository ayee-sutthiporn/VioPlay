//! What the viewer chose last must be what libVLC really does, not only what the controls say.
use std::{path::{Path, PathBuf}, process::Command, thread::sleep, time::Duration};
use vioplay_core::{history::History, player::Player, settings::{Prefs, Settings}};
use vioplay_vlc::VlcEngine;
use windows_sys::Win32::UI::WindowsAndMessaging::*;

/// Silent clips with a subtitle track inside and a .srt beside, so that nothing is heard while testing.
fn clips(dir: &Path) -> Vec<PathBuf> {
    std::fs::write(dir.join("in.txt"), "1\n00:00:00,000 --> 00:00:20,000\nhello\n").unwrap();
    ["E01", "E02"].iter().map(|name| {
        let out = dir.join(format!("{name}.mkv"));
        let status = Command::new("ffmpeg")
            .args(["-y", "-v", "error", "-f", "lavfi", "-i", "testsrc2=size=320x180:rate=25", "-f", "lavfi", "-i", "anullsrc", "-f", "srt", "-i"])
            .arg(dir.join("in.txt"))
            .args(["-t", "20", "-map", "0:v", "-map", "1:a", "-map", "2", "-c:v", "libx264", "-preset", "ultrafast", "-c:a", "aac", "-c:s", "srt"])
            .arg(&out).status().expect("ffmpeg");
        assert!(status.success());
        std::fs::copy(dir.join("in.txt"), dir.join(format!("{name}.srt"))).unwrap();
        out
    }).collect()
}

fn hidden_window() -> isize {
    let (send, receive) = std::sync::mpsc::channel();
    std::thread::spawn(move || unsafe {
        let class: Vec<u16> = "STATIC\0".encode_utf16().collect();
        let window = CreateWindowExW(0, class.as_ptr(), std::ptr::null(), WS_POPUP, 0, 0, 320, 180,
            std::ptr::null_mut(), std::ptr::null_mut(), std::ptr::null_mut(), std::ptr::null());
        send.send(window as isize).unwrap();
        let mut message = std::mem::zeroed::<MSG>();
        while GetMessageW(&mut message, std::ptr::null_mut(), 0, 0) > 0 {
            DispatchMessageW(&message);
        }
    });
    receive.recv().unwrap()
}

#[test]
fn volume_and_subtitles_off_hold_for_every_film() {
    let dir = tempfile::tempdir().unwrap();
    let videos = clips(dir.path());
    let libvlc = Path::new(env!("CARGO_MANIFEST_DIR")).join("../vendor/libvlc");
    let settings = Settings::default();
    let engine = VlcEngine::with_options(&libvlc, hidden_window(), &settings.engine_options(false)).unwrap();
    let prefs = Prefs { volume: 30, subtitles_on: Some(false), ..Prefs::default() };
    let mut player = Player::new(engine, settings, prefs, History::default());
    let mut seen = Vec::new();
    for (film, video) in videos.iter().enumerate() {
        player.open(video, 0);
        for tick in 0..25 {
            sleep(Duration::from_millis(200));
            player.tick(tick * 200);
            seen.push((film, tick, player.engine.heard_and_shown()));
        }
    }
    let settled: Vec<_> = seen.iter().filter(|(_, tick, _)| *tick >= 10).collect();
    assert!(settled.iter().all(|(_, _, got)| *got == (30, -1)), "{seen:?}");
}

use std::{path::{Path, PathBuf}, process::Command, thread::sleep, time::{Duration, Instant}};
use vioplay_core::{player::{Engine, State}, settings::Settings};
use vioplay_vlc::VlcEngine;
use windows_sys::Win32::UI::WindowsAndMessaging::*;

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

/// A window that is never shown, pumping messages on its own thread as the app's main window does.
fn hidden_window() -> isize {
    let (send, receive) = std::sync::mpsc::channel();
    std::thread::spawn(move || unsafe {
        let class: Vec<u16> = "STATIC\0".encode_utf16().collect();
        let window = CreateWindowExW(
            0, class.as_ptr(), std::ptr::null(), WS_POPUP, 0, 0, 320, 180,
            std::ptr::null_mut(), std::ptr::null_mut(), std::ptr::null_mut(), std::ptr::null(),
        );
        send.send(window as isize).unwrap();
        let mut message = std::mem::zeroed::<MSG>();
        while GetMessageW(&mut message, std::ptr::null_mut(), 0, 0) > 0 {
            DispatchMessageW(&message);
        }
    });
    receive.recv().unwrap()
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
    let mut engine = VlcEngine::new(&libvlc(), hidden_window(), &["--aout=dummy"]).unwrap();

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

#[test]
fn opens_a_path_written_with_forward_slashes() {
    let dir = tempfile::tempdir().unwrap();
    let video = PathBuf::from(make_video(dir.path()).to_string_lossy().replace('\\', "/"));
    let subtitle = PathBuf::from(dir.path().join("in.srt").to_string_lossy().replace('\\', "/"));
    let mut engine = VlcEngine::new(&libvlc(), hidden_window(), &["--aout=dummy"]).unwrap();

    assert!(engine.duration_ms(&video).is_some(), "length not read");
    engine.open(&video, 0, &[subtitle]);
    wait(|| engine.status().state == State::Playing && engine.status().time_ms > 0);
    // one track in the file, one from the file beside it
    wait(|| {
        engine.status();
        engine.subtitle_tracks().len() == 2
    });
    engine.stop();
}

#[test]
fn a_file_that_is_not_a_video_fails() {
    let dir = tempfile::tempdir().unwrap();
    let broken = dir.path().join("broken.mp4");
    std::fs::write(&broken, "not a video").unwrap();
    let mut engine = VlcEngine::new(&libvlc(), hidden_window(), &["--aout=dummy"]).unwrap();
    engine.open(&broken, 0, &[]);
    wait(|| engine.status().state == State::Failed);
    engine.stop();
}

#[test]
fn takes_the_viewer_options_and_reports_chapters() {
    let dir = tempfile::tempdir().unwrap();
    let video = make_video(dir.path());
    let chapters = dir.path().join("chapters.txt");
    let chapter = |from: i32| format!("[CHAPTER]\nTIMEBASE=1/1000\nSTART={from}\nEND={}\n", from + 5_000);
    std::fs::write(&chapters, format!(";FFMETADATA1\n{}{}{}", chapter(0), chapter(5_000), chapter(10_000))).unwrap();
    let marked = dir.path().join("marked.mkv");
    let status = Command::new("ffmpeg")
        .args(["-y", "-v", "error", "-i"]).arg(&video).arg("-i").arg(&chapters)
        .args(["-map", "0", "-map_chapters", "1", "-c", "copy"]).arg(&marked)
        .status().expect("ffmpeg");
    assert!(status.success());

    let mut options = Settings::default().engine_options(true);
    options.subtitle_color = "#FFFF00".into();
    let mut engine = VlcEngine::with_options(&libvlc(), hidden_window(), &options).unwrap();
    engine.set_aspect("fill");
    engine.set_equalizer(Some((10.0, [1.0; 10])));
    engine.set_volume(0, true);
    engine.open(&marked, 0, &[]);
    wait(|| engine.status().state == State::Playing && engine.status().time_ms > 500);
    wait(|| !engine.chapters().is_empty());
    assert_eq!(engine.chapters(), [0, 5_000, 10_000]);
    engine.set_delays(500, -500);
    engine.set_aspect("4:3");
    assert!(engine.set_adjust([0.8, 1.0, 1.0, 1.0])); // a running picture has to be opened again for it
    let before = engine.status().time_ms;
    wait(|| engine.status().state == State::Playing && engine.status().time_ms > before + 500);
    engine.set_equalizer(None);
    assert!(engine.audio_devices().iter().all(|d| !d.id.is_empty()));
    engine.stop();
}

//! Every third of the test video has its own colour, so a picture from the wrong time shows.

use std::{path::{Path, PathBuf}, process::Command};
use vioplay_vlc::{ffmpeg, Capture};

fn libvlc() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../vendor/libvlc")
}

fn colours(dir: &Path) -> PathBuf {
    let out = dir.join("สามสี test.mkv");
    let mut command = Command::new("ffmpeg");
    command.args(["-y", "-v", "error"]);
    for colour in ["red", "lime", "blue"] {
        command.args(["-f", "lavfi", "-i", &format!("color={colour}:size=640x480:rate=25:duration=10")]);
    }
    command.args(["-filter_complex", "[0][1][2]concat=n=3", "-c:v", "libx264", "-g", "250", "-pix_fmt", "yuv420p"]).arg(&out);
    assert!(command.status().expect("ffmpeg").success());
    out
}

/// Which of red, green, blue fills the picture.
fn colour(jpeg: &[u8], dir: &Path) -> usize {
    let file = dir.join("check.jpg");
    std::fs::write(&file, jpeg).unwrap();
    let raw = Command::new("ffmpeg").args(["-v", "error", "-i"]).arg(&file)
        .args(["-vf", "scale=1:1", "-f", "rawvideo", "-pix_fmt", "rgb24", "-"]).output().unwrap().stdout;
    (0..3).max_by_key(|&i| raw[i]).unwrap()
}

#[test]
fn libvlc_captures_the_time_asked_for() {
    let dir = tempfile::tempdir().unwrap();
    let video = colours(dir.path());
    let capture = Capture::new(&libvlc()).unwrap();
    for (second, expected) in [(5, 0), (15, 1), (25, 2), (9, 0), (21, 2)] {
        let jpeg = capture.jpeg(&video, second * 1000).expect("picture");
        assert_eq!(colour(&jpeg, dir.path()), expected, "at {second} s");
    }
    assert!(capture.jpeg(&dir.path().join("gone.mp4"), 1000).is_none());
}

#[test]
fn ffmpeg_captures_the_time_asked_for() {
    let dir = tempfile::tempdir().unwrap();
    let video = colours(dir.path());
    for (second, expected) in [(5, 0), (15, 1), (25, 2)] {
        let jpeg = ffmpeg::jpeg(Path::new("ffmpeg"), &video, second * 1000).expect("picture");
        assert_eq!(colour(&jpeg, dir.path()), expected, "at {second} s");
    }
    assert!(ffmpeg::jpeg(Path::new("ffmpeg"), &dir.path().join("gone.mp4"), 1000).is_none());
}

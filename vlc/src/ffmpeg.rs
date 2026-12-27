//! The second way to a picture, for files libVLC cannot give one from.

use std::{
    io::Read,
    os::windows::process::CommandExt,
    path::Path,
    process::{Command, Stdio},
    thread,
    time::{Duration, Instant},
};

const CREATE_NO_WINDOW: u32 = 0x0800_0000;
const WAIT: Duration = Duration::from_secs(10);

pub fn jpeg(ffmpeg: &Path, video: &Path, at_ms: i64) -> Option<Vec<u8>> {
    if !video.is_file() {
        return None;
    }
    let mut child = Command::new(ffmpeg)
        .args(["-v", "quiet", "-nostdin", "-ss", &format!("{:.3}", at_ms.max(0) as f64 / 1000.0), "-i"])
        .arg(video)
        .args(["-frames:v", "1", "-vf", "scale=320:180:force_original_aspect_ratio=decrease", "-f", "image2pipe", "-vcodec", "mjpeg", "-"])
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .creation_flags(CREATE_NO_WINDOW)
        .spawn()
        .ok()?;
    let mut output = child.stdout.take()?;
    let reader = thread::spawn(move || {
        let mut bytes = Vec::new();
        output.read_to_end(&mut bytes).ok().map(|_| bytes)
    });
    let start = Instant::now();
    while matches!(child.try_wait(), Ok(None)) {
        if start.elapsed() > WAIT {
            let _ = child.kill();
        }
        thread::sleep(Duration::from_millis(10));
    }
    let succeeded = child.wait().is_ok_and(|s| s.success());
    let bytes = reader.join().ok().flatten()?;
    (succeeded && !bytes.is_empty()).then_some(bytes)
}

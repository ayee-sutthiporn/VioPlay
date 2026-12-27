//! The work of making one subtitle: ffmpeg reads the one that is there, the caller's translator does the words.

use crate::{ai_subtitles, playlist, srt, translate::{self, Failure}};
use serde::Serialize;
use serde_json::Value;
use std::{
    fs,
    io::{Read, Write},
    path::{Path, PathBuf},
    process::{Command, Stdio},
    sync::atomic::{AtomicBool, Ordering},
    time::{Duration, Instant},
};

#[derive(Serialize, Clone)]
pub struct Source {
    pub id: String,
    pub label: String,
}

pub struct Work<'a> {
    pub ffmpeg: &'a Path,
    pub video: &'a Path,
    pub source: &'a str,
    pub temp: &'a Path,
    pub store: &'a Path,
}

fn reader(mut from: impl Read + Send + 'static) -> std::thread::JoinHandle<String> {
    std::thread::spawn(move || {
        let mut bytes = Vec::new();
        let _ = from.read_to_end(&mut bytes);
        String::from_utf8_lossy(&bytes).into_owned()
    })
}

pub fn run(mut command: Command, input: &str, stop: &AtomicBool) -> Result<String, Failure> {
    let name = Path::new(command.get_program()).file_stem().unwrap_or_default().to_string_lossy().into_owned();
    #[cfg(windows)]
    std::os::windows::process::CommandExt::creation_flags(&mut command, 0x0800_0000); // no console window
    let mut child = command
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .map_err(|_| Failure::Unavailable(format!("ไม่พบ {name}")))?;
    let (out, err) = (reader(child.stdout.take().expect("piped")), reader(child.stderr.take().expect("piped")));
    let (mut stdin, input) = (child.stdin.take().expect("piped"), input.to_string());
    std::thread::spawn(move || stdin.write_all(input.as_bytes()));
    let started = Instant::now();
    let status = loop {
        if stop.load(Ordering::SeqCst) || started.elapsed() > Duration::from_secs(600) {
            let _ = child.kill();
            let _ = child.wait();
            return Err(if stop.load(Ordering::SeqCst) { Failure::Stopped } else { Failure::Unavailable(format!("{name} ไม่ตอบ")) });
        }
        match child.try_wait() {
            Ok(Some(status)) => break status,
            Ok(None) => std::thread::sleep(Duration::from_millis(100)),
            Err(_) => return Err(Failure::Unavailable(format!("{name} ทำงานไม่สำเร็จ"))),
        }
    };
    let (out, err) = (out.join().unwrap_or_default(), err.join().unwrap_or_default());
    // claude reports its own errors as JSON on stdout
    if status.success() || out.trim_start().starts_with('{') {
        Ok(out)
    } else {
        let last = err.lines().rev().find(|l| !l.trim().is_empty()).unwrap_or_default();
        Err(Failure::Unavailable(format!("{name}: {last}")))
    }
}

pub fn sources(ffprobe: &Path, video: &Path, stop: &AtomicBool) -> Result<Vec<Source>, Failure> {
    let mut command = Command::new(ffprobe);
    command.args(["-v", "error", "-of", "json", "-select_streams", "s", "-show_entries", "stream=index,codec_name:stream_tags=language,title"]).arg(video);
    let reply: Value = serde_json::from_str(&run(command, "", stop)?).map_err(|_| Failure::Bad)?;
    let text = ["subrip", "ass", "ssa", "mov_text", "webvtt"];
    let mut found: Vec<Source> = reply["streams"]
        .as_array()
        .into_iter()
        .flatten()
        .filter(|s| s["codec_name"].as_str().is_some_and(|c| text.contains(&c)))
        .filter_map(|s| {
            let words: Vec<&str> = [&s["tags"]["language"], &s["tags"]["title"]].iter().filter_map(|v| v.as_str()).collect();
            Some(Source { id: format!("embedded:{}", s["index"].as_u64()?), label: format!("ในไฟล์ {}", words.join(" ")).trim().to_string() })
        })
        .collect();
    found.extend(playlist::subtitles_for(video).into_iter().filter(|f| !ai_subtitles::is_ai(video, f)).map(|f| Source {
        id: format!("file:{}", f.to_string_lossy()),
        label: f.file_name().unwrap_or_default().to_string_lossy().into_owned(),
    }));
    Ok(found)
}

/// ffmpeg turns whatever the source is into SRT, so one reader serves them all.
fn extract(work: &Work, stop: &AtomicBool) -> Result<Vec<srt::Cue>, Failure> {
    let (input, stream) = match work.source.split_once(':') {
        Some(("embedded", index)) => (work.video.to_path_buf(), format!("0:{}", index.parse::<u32>().map_err(|_| Failure::Bad)?)),
        Some(("file", path)) if playlist::is_subtitle(Path::new(path)) => (PathBuf::from(path), "0:s:0".to_string()),
        _ => return Err(Failure::Unavailable("ใช้ซับนี้ไม่ได้".into())),
    };
    let out = work.temp.join("source.srt");
    let mut command = Command::new(work.ffmpeg);
    command.args(["-v", "error", "-y", "-i"]).arg(input).args(["-map", &stream, "-c:s", "srt"]).arg(&out);
    run(command, "", stop)?;
    let cues = srt::parse(&fs::read_to_string(out).map_err(|_| Failure::Unavailable("อ่านซับไม่ได้".into()))?);
    if cues.is_empty() {
        return Err(Failure::Unavailable("ซับนี้ไม่มีข้อความ".into()));
    }
    Ok(cues)
}

pub fn make(
    work: &Work,
    ask: &mut dyn FnMut(&str) -> Result<Vec<(usize, String)>, Failure>,
    progress: &mut dyn FnMut(usize, usize),
    stop: &AtomicBool,
) -> Result<PathBuf, Failure> {
    let failed = |_| Failure::Unavailable("เขียนไฟล์ไม่ได้".into());
    fs::create_dir_all(work.temp).map_err(failed)?;
    let done = (|| {
        let mut cues = extract(work, stop)?;
        let lines: Vec<String> = cues.iter().map(|c| c.text.clone()).collect();
        let thai = translate::translate(
            &lines,
            &mut |user| if stop.load(Ordering::SeqCst) { Err(Failure::Stopped) } else { ask(user) },
            progress,
        )?;
        cues.iter_mut().zip(thai).for_each(|(cue, text)| cue.text = text);
        if stop.load(Ordering::SeqCst) {
            return Err(Failure::Stopped);
        }
        ai_subtitles::save(work.store, work.video, &srt::write(&cues)).map_err(failed)
    })();
    let _ = fs::remove_dir_all(work.temp);
    done
}

#[cfg(test)]
mod tests {
    use super::*;

    fn film(dir: &Path) -> PathBuf {
        std::fs::write(dir.join("in.srt"), "1\n00:00:00,100 --> 00:00:00,900\nHello\n\n").unwrap();
        let film = dir.join("film.mkv");
        let done = Command::new("ffmpeg")
            .args(["-v", "error", "-f", "lavfi", "-i", "color=d=1:s=64x64", "-i"]).arg(dir.join("in.srt"))
            .args(["-c:s", "srt"]).arg(&film).status().unwrap();
        assert!(done.success());
        std::fs::remove_file(dir.join("in.srt")).unwrap();
        film
    }

    #[test]
    fn an_embedded_subtitle_is_translated_into_the_store() {
        let dir = tempfile::tempdir().unwrap();
        let (video, stop) = (film(dir.path()), AtomicBool::new(false));
        let found = sources(Path::new("ffprobe"), &video, &stop).unwrap();
        assert!(found[0].id.starts_with("embedded:"));
        let (temp, store) = (dir.path().join("temp"), dir.path().join("store"));
        let work = Work { ffmpeg: Path::new("ffmpeg"), video: &video, source: &found[0].id, temp: &temp, store: &store };
        let made = make(&work, &mut |_| Ok(vec![(0, "สวัสดี".into())]), &mut |_, _| {}, &stop).unwrap();
        let text = std::fs::read_to_string(made).unwrap();
        assert!(text.contains("00:00:00,100") && text.contains("สวัสดี"));
        assert!(!temp.exists());
    }

    #[test]
    fn stopping_or_failing_leaves_the_old_one_and_no_temporary_files() {
        let dir = tempfile::tempdir().unwrap();
        let (video, stop) = (film(dir.path()), AtomicBool::new(false));
        let (temp, store) = (dir.path().join("temp"), dir.path().join("store"));
        ai_subtitles::save(&store, &video, "old").unwrap();
        let source = sources(Path::new("ffprobe"), &video, &stop).unwrap().remove(0).id;
        let work = Work { ffmpeg: Path::new("ffmpeg"), video: &video, source: &source, temp: &temp, store: &store };
        let got = make(&work, &mut |_| { stop.store(true, Ordering::SeqCst); Err(Failure::Stopped) }, &mut |_, _| {}, &stop);
        assert_eq!(got, Err(Failure::Stopped));
        assert_eq!(std::fs::read_to_string(ai_subtitles::existing(&store, &video).unwrap()).unwrap(), "old");
        assert!(!temp.exists());
    }
}

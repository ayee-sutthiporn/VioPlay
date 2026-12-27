//! The work of making one subtitle: ffmpeg reads the one that is there, or whisper listens to the sound, and the caller's
//! translator does the words.

use crate::{ai_subtitles, playlist, secret, srt, stream::Stream, translate::{self, Failure}};
use serde::Serialize;
use serde_json::Value;
use std::{
    fs,
    io::{BufRead, BufReader, Read, Write},
    path::{Path, PathBuf},
    process::{Child, Command, ExitStatus, Stdio},
    sync::{
        atomic::{AtomicBool, Ordering},
        mpsc,
    },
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
    /// whisper-cli and its model, needed only to make subtitles from the sound.
    pub whisper: Option<(&'a Path, &'a Path)>,
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Step {
    Listening,
    Translating,
}

fn reader(mut from: impl Read + Send + 'static) -> std::thread::JoinHandle<String> {
    std::thread::spawn(move || {
        let mut bytes = Vec::new();
        let _ = from.read_to_end(&mut bytes);
        String::from_utf8_lossy(&bytes).into_owned()
    })
}

fn name(command: &Command) -> String {
    Path::new(command.get_program()).file_stem().unwrap_or_default().to_string_lossy().into_owned()
}

fn start(command: &mut Command) -> Result<Child, Failure> {
    #[cfg(windows)]
    std::os::windows::process::CommandExt::creation_flags(command, 0x0800_0000); // no console window
    command
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .map_err(|_| Failure::Unavailable(format!("ไม่พบ {}", name(command))))
}

/// Waits for a program, killing it when the job is stopped or it takes longer than `limit`.
fn wait(child: &mut Child, name: &str, stop: &AtomicBool, limit: Duration, tick: &mut dyn FnMut()) -> Result<ExitStatus, Failure> {
    let started = Instant::now();
    loop {
        tick();
        if stop.load(Ordering::SeqCst) || started.elapsed() > limit {
            let _ = child.kill();
            let _ = child.wait();
            return Err(if stop.load(Ordering::SeqCst) { Failure::Stopped } else { Failure::Unavailable(format!("{name} ไม่ตอบ")) });
        }
        match child.try_wait() {
            Ok(Some(status)) => return Ok(status),
            Ok(None) => std::thread::sleep(Duration::from_millis(100)),
            Err(_) => return Err(Failure::Unavailable(format!("{name} ทำงานไม่สำเร็จ"))),
        }
    }
}

fn complaint(name: &str, errors: &str) -> Failure {
    let last = errors.lines().rev().find(|l| !l.trim().is_empty()).unwrap_or_default();
    Failure::Unavailable(format!("{name}: {last}"))
}

pub fn run(mut command: Command, input: &str, stop: &AtomicBool) -> Result<String, Failure> {
    let name = name(&command);
    let mut child = start(command.stdin(Stdio::piped()))?;
    let (out, err) = (reader(child.stdout.take().expect("piped")), reader(child.stderr.take().expect("piped")));
    let (mut stdin, input) = (child.stdin.take().expect("piped"), input.to_string());
    std::thread::spawn(move || stdin.write_all(input.as_bytes()));
    let status = wait(&mut child, &name, stop, Duration::from_secs(600), &mut || {})?;
    let (out, err) = (out.join().unwrap_or_default(), err.join().unwrap_or_default());
    // claude reports its own errors as JSON on stdout
    if status.success() || out.trim_start().starts_with('{') {
        Ok(out)
    } else {
        Err(complaint(&name, &err))
    }
}

/// What ffmpeg is given to read a film: its path, or for an encrypted one an address that lasts as long as the `Stream`.
fn media(video: &Path) -> Result<(PathBuf, Option<Stream>), Failure> {
    let Some(meta) = secret::meta(video) else { return Ok((video.to_path_buf(), None)) };
    let stream = Stream::start(video, meta).map_err(|_| Failure::Unavailable("เปิดหนังที่เข้ารหัสไม่ได้".into()))?;
    Ok((PathBuf::from(&stream.url), Some(stream)))
}

pub fn sources(ffprobe: &Path, video: &Path, stop: &AtomicBool) -> Result<Vec<Source>, Failure> {
    let (input, _stream) = media(video)?;
    let mut command = Command::new(ffprobe);
    command.args(["-v", "error", "-of", "json", "-show_entries", "stream=index,codec_type,codec_name:stream_tags=language,title"]).arg(input);
    let reply: Value = serde_json::from_str(&run(command, "", stop)?).map_err(|_| Failure::Bad)?;
    let text = ["subrip", "ass", "ssa", "mov_text", "webvtt"];
    let streams = reply["streams"].as_array().cloned().unwrap_or_default();
    let tracks = |kind: &str, id: &str, label: &str| -> Vec<Source> {
        streams
            .iter()
            .filter(|s| s["codec_type"] == kind && (kind != "subtitle" || s["codec_name"].as_str().is_some_and(|c| text.contains(&c))))
            .filter_map(|s| {
                let words: Vec<&str> = [&s["tags"]["language"], &s["tags"]["title"]].iter().filter_map(|v| v.as_str()).collect();
                Some(Source { id: format!("{id}:{}", s["index"].as_u64()?), label: format!("{label} {}", words.join(" ")).trim().to_string() })
            })
            .collect()
    };
    let mut found = tracks("subtitle", "embedded", "ในไฟล์");
    found.extend(playlist::subtitles_for(video).into_iter().filter(|f| !ai_subtitles::is_ai(video, f)).map(|f| Source {
        id: format!("file:{}", f.to_string_lossy()),
        label: secret::real_name(video, &f).unwrap_or_else(|| f.file_name().unwrap_or_default().to_string_lossy().into_owned()),
    }));
    // last: it is the slow way
    found.extend(tracks("audio", "speech", "ฟังจากเสียง"));
    Ok(found)
}

/// ffmpeg turns whatever the source is into SRT, so one reader serves them all. It writes to a pipe: the words of a film
/// in the secret room must not reach the disk.
fn extract(work: &Work, stop: &AtomicBool) -> Result<Vec<srt::Cue>, Failure> {
    let unusable = || Failure::Unavailable("ใช้ซับนี้ไม่ได้".into());
    let mut command = Command::new(work.ffmpeg);
    command.args(["-v", "error"]);
    let (mut piped, mut stream) = (String::new(), "0:s:0".to_string());
    let _served = match work.source.split_once(':') {
        Some(("embedded", index)) => {
            let (input, served) = media(work.video)?;
            command.arg("-i").arg(input);
            stream = format!("0:{}", index.parse::<u32>().map_err(|_| Failure::Bad)?);
            served
        }
        Some(("file", path)) => {
            let path = Path::new(path);
            // an encrypted subtitle is handed over from memory
            if let Some((name, data)) = secret::real_name(work.video, path).and_then(|_| secret::read_subtitle(work.video, path)) {
                let format = if name.to_lowercase().ends_with(".ass") { "ass" } else { "srt" };
                piped = String::from_utf8(data).map_err(|_| Failure::Unavailable("อ่านซับไม่ได้".into()))?;
                command.args(["-f", format, "-i", "pipe:0"]);
            } else if playlist::is_subtitle(path) {
                command.arg("-i").arg(path);
            } else {
                return Err(unusable());
            }
            None
        }
        _ => return Err(unusable()),
    };
    command.args(["-map", &stream, "-c:s", "srt", "-f", "srt", "pipe:1"]);
    let cues = srt::parse(&run(command, &piped, stop)?);
    if cues.is_empty() {
        return Err(Failure::Unavailable("ซับนี้ไม่มีข้อความ".into()));
    }
    Ok(cues)
}

/// The sound goes from ffmpeg to whisper through a pipe and the words come back through another: nothing of the film is
/// written to disk. Returns what was heard and the language it was in.
fn listen(
    work: &Work,
    track: &str,
    progress: &mut dyn FnMut(Step, usize, usize),
    stop: &AtomicBool,
) -> Result<(Vec<srt::Cue>, String), Failure> {
    let (whisper, model) = work.whisper.ok_or_else(|| Failure::Unavailable("ไม่พบ whisper-cli หรือโมเดลถอดเสียง".into()))?;
    let track = format!("0:{}", track.parse::<u32>().map_err(|_| Failure::Bad)?);
    let (input, _served) = media(work.video)?;
    progress(Step::Listening, 0, 100);

    let mut command = Command::new(work.ffmpeg);
    command.args(["-v", "error", "-i"]).arg(input).args(["-map", &track, "-ac", "1", "-ar", "16000", "-c:a", "pcm_s16le", "-f", "wav", "pipe:1"]);
    let mut ffmpeg = start(command.stdin(Stdio::null()))?;
    let sound = ffmpeg.stdout.take().expect("piped");
    let ffmpeg_errors = reader(ffmpeg.stderr.take().expect("piped"));

    let mut command = Command::new(whisper);
    // whisper reads its arguments in the old Windows encoding: it gets the model's bare name and starts in its folder.
    // -of without a format writes no file, and keeps the lines and the progress coming.
    command.current_dir(model.parent().ok_or(Failure::Bad)?);
    command.arg("-m").arg(model.file_name().ok_or(Failure::Bad)?).args(["-l", "auto", "-pp", "-of", "unused", "-f", "-"]);
    let mut child = match start(command.stdin(Stdio::from(sound))) {
        Ok(child) => child,
        Err(error) => {
            let _ = ffmpeg.kill();
            return Err(error);
        }
    };
    drop(command);
    let words = reader(child.stdout.take().expect("piped"));
    let (tx, rx) = mpsc::channel();
    let errors = BufReader::new(child.stderr.take().expect("piped"));
    std::thread::spawn(move || errors.lines().map_while(Result::ok).for_each(|line| drop(tx.send(line))));

    let (mut language, mut last) = (String::new(), String::new());
    let mut hear = |line: String| {
        if let Some((_, found)) = line.split_once("auto-detected language: ") {
            language = found.split_whitespace().next().unwrap_or_default().to_string();
        }
        if let Some((_, percent)) = line.split_once("progress =") {
            if let Ok(percent) = percent.trim().trim_end_matches('%').parse::<usize>() {
                progress(Step::Listening, percent.min(100), 100);
            }
        }
        if !line.trim().is_empty() {
            last = line;
        }
    };
    let status = wait(&mut child, "whisper-cli", stop, Duration::from_secs(6 * 3600), &mut || rx.try_iter().for_each(&mut hear));
    let _ = ffmpeg.kill();
    let _ = ffmpeg.wait();
    let status = status?;
    rx.iter().for_each(&mut hear);
    let cues = srt::parse_live(&words.join().unwrap_or_default());
    if status.success() && !cues.is_empty() {
        return Ok((cues, language));
    }
    let sound_errors = ffmpeg_errors.join().unwrap_or_default();
    // ffmpeg complaining about the pipe only means that whisper left first
    Err(if !sound_errors.trim().is_empty() && !sound_errors.contains("pipe") {
        complaint("ffmpeg", &sound_errors)
    } else if status.success() {
        Failure::Unavailable("ไม่ได้ยินคำพูด".into())
    } else {
        complaint("whisper-cli", &last)
    })
}

pub fn make(
    work: &Work,
    ask: &mut dyn FnMut(&str) -> Result<Vec<(usize, String)>, Failure>,
    progress: &mut dyn FnMut(Step, usize, usize),
    stop: &AtomicBool,
) -> Result<PathBuf, Failure> {
    let failed = |_| Failure::Unavailable("เขียนไฟล์ไม่ได้".into());
    fs::create_dir_all(work.temp).map_err(failed)?;
    let done = (|| {
        let (mut cues, language) = match work.source.split_once(':') {
            Some(("speech", track)) => listen(work, track, progress, stop)?,
            _ => (extract(work, stop)?, String::new()),
        };
        // what was said in Thai needs no translating
        if language != "th" {
            let lines: Vec<String> = cues.iter().map(|c| c.text.clone()).collect();
            progress(Step::Translating, 0, lines.len());
            let thai = translate::translate(
                &lines,
                &mut |user| if stop.load(Ordering::SeqCst) { Err(Failure::Stopped) } else { ask(user) },
                &mut |done, total| progress(Step::Translating, done, total),
            )?;
            cues.iter_mut().zip(thai).for_each(|(cue, text)| cue.text = text);
        }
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
        let work = Work { ffmpeg: Path::new("ffmpeg"), video: &video, source: &found[0].id, temp: &temp, store: &store, whisper: None };
        let made = make(&work, &mut |_| Ok(vec![(0, "สวัสดี".into())]), &mut |_, _, _| {}, &stop).unwrap();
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
        let work = Work { ffmpeg: Path::new("ffmpeg"), video: &video, source: &source, temp: &temp, store: &store, whisper: None };
        let got = make(&work, &mut |_| { stop.store(true, Ordering::SeqCst); Err(Failure::Stopped) }, &mut |_, _, _| {}, &stop);
        assert_eq!(got, Err(Failure::Stopped));
        assert_eq!(std::fs::read_to_string(ai_subtitles::existing(&store, &video).unwrap()).unwrap(), "old");
        assert!(!temp.exists());
    }

    fn spoken(dir: &Path, language: &str) -> (PathBuf, PathBuf) {
        let film = dir.join("talk.mkv");
        let done = Command::new("ffmpeg").args(["-v", "error", "-f", "lavfi", "-i", "sine=d=1"]).arg(&film).status().unwrap();
        assert!(done.success());
        let whisper = dir.join("whisper.cmd");
        let script = [
            "@echo off",
            "echo [00:00:00.100 --^> 00:00:00.900]   heard words",
            &format!("echo whisper_full_with_state: auto-detected language: {language} (p = 0.99) 1>&2"),
            "echo whisper_print_progress_callback: progress =  50%% 1>&2",
        ];
        std::fs::write(&whisper, script.join("\r\n")).unwrap();
        (film, whisper)
    }

    #[test]
    fn what_is_heard_is_translated_unless_it_is_already_thai() {
        for (language, expected, asked_for) in [("en", "คำแปล", 1), ("th", "heard words", 0)] {
            let dir = tempfile::tempdir().unwrap();
            let (video, whisper) = spoken(dir.path(), language);
            let stop = AtomicBool::new(false);
            let source = sources(Path::new("ffprobe"), &video, &stop).unwrap().remove(0);
            assert!(source.id.starts_with("speech:") && source.label.starts_with("ฟังจากเสียง"), "{}", source.label);
            let (temp, store) = (dir.path().join("temp"), dir.path().join("store"));
            let work = Work { ffmpeg: Path::new("ffmpeg"), video: &video, source: &source.id, temp: &temp, store: &store,
                              whisper: Some((&whisper, &dir.path().join("model.bin"))) };
            let (mut asked, mut steps) = (0, Vec::new());
            let made = make(&work, &mut |_| { asked += 1; Ok(vec![(0, "คำแปล".into())]) }, &mut |s, d, t| steps.push((s, d, t)), &stop).unwrap();
            let text = std::fs::read_to_string(made).unwrap();
            assert!(text.contains(expected) && text.contains("00:00:00,100"), "{text}");
            assert_eq!(asked, asked_for, "{language}");
            assert!(steps.contains(&(Step::Listening, 50, 100)), "{steps:?}");
            assert!(!temp.exists());
        }
    }
}

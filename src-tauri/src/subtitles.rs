//! One subtitle is made at a time, on a thread of its own.

use crate::{secret::Room, session::{data_folder, Session}};
use serde::Serialize;
use std::{
    path::{Path, PathBuf},
    process::Command,
    sync::{atomic::{AtomicBool, Ordering}, mpsc, Arc, Mutex},
    time::Duration,
};
use tauri::{AppHandle, Emitter, State};
use vioplay_core::{ai, ai_subtitles, settings::Settings, secret, subtitle_job::{self, Source, Work}, translate::{self, Failure}};

#[derive(Default)]
pub struct Jobs(Arc<Mutex<Option<(PathBuf, Arc<AtomicBool>)>>>);

impl Jobs {
    /// Stops the job (only the one for `only`, when given) and waits until it has cleaned up.
    pub(crate) fn stop(&self, only: Option<&Path>) {
        self.stop_if(|video| only.is_none_or(|p| p == video));
    }

    /// The room is being left: nothing of it may carry on, or show on the main page.
    pub(crate) fn stop_secret(&self) {
        self.stop_if(secret::is_secret);
    }

    fn stop_if(&self, wanted: impl Fn(&Path) -> bool) {
        match self.0.lock().ok().and_then(|j| j.clone()) {
            Some((video, stop)) if wanted(&video) => stop.store(true, Ordering::SeqCst),
            _ => return,
        }
        while self.0.lock().is_ok_and(|j| j.is_some()) {
            std::thread::sleep(Duration::from_millis(50));
        }
    }
}

#[derive(Serialize, Clone, Default)]
struct Progress {
    done: usize,
    total: usize,
    finished: bool,
    cancelled: bool,
    error: Option<String>,
}

pub(crate) fn temp() -> PathBuf {
    data_folder().join("cache").join("subtitle-job")
}

fn store() -> PathBuf {
    data_folder().join("subtitles")
}

/// The program beside the app, else whatever the system finds.
fn program(name: &str) -> PathBuf {
    std::env::current_exe()
        .ok()
        .and_then(|exe| exe.parent().map(|f| f.join(format!("{name}.exe"))))
        .filter(|p| p.is_file())
        .unwrap_or_else(|| name.into())
}

type Ask = Box<dyn FnMut(&str) -> Result<Vec<(usize, String)>, Failure> + Send>;

fn ollama(settings: &Settings, stop: Arc<AtomicBool>) -> Result<Ask, String> {
    let endpoint = ai::local_endpoint(&settings.ai_endpoint).ok_or("ที่อยู่ Ollama ต้องเป็นเครื่องนี้เท่านั้น")?;
    let model = settings.subtitle_ollama_model.clone().filter(|m| !m.trim().is_empty()).ok_or("เลือกโมเดล Ollama สำหรับแปลในตั้งค่าก่อน")?;
    if translate::is_cloud(&model) {
        return Err("โมเดลแบบ cloud ส่งข้อความออกนอกเครื่อง เลือกโมเดลในเครื่อง".into());
    }
    Ok(Box::new(move |user| {
        let body = translate::ollama_request(&model, user).to_string();
        let url = format!("{endpoint}/api/chat");
        let (tx, rx) = mpsc::channel();
        // the request runs aside, so that cancelling does not wait for a slow model
        std::thread::spawn(move || {
            let agent = ureq::AgentBuilder::new().redirects(0).timeout(Duration::from_secs(600)).build();
            let reply = agent.post(&url).set("Content-Type", "application/json").send_string(&body);
            let _ = tx.send(reply.ok().and_then(|r| r.into_string().ok()));
        });
        loop {
            if stop.load(Ordering::SeqCst) {
                return Err(Failure::Stopped);
            }
            match rx.recv_timeout(Duration::from_millis(100)) {
                Ok(Some(reply)) => return translate::ollama_items(&reply),
                Err(mpsc::RecvTimeoutError::Timeout) => {}
                _ => return Err(Failure::Unavailable("Ollama ไม่ตอบ ตรวจว่าเปิดอยู่และมีโมเดลที่เลือก".into())),
            }
        }
    }))
}

fn claude(settings: &Settings, stop: Arc<AtomicBool>) -> Ask {
    let model = settings.subtitle_claude_model.clone();
    Box::new(move |user| {
        let mut command = Command::new("claude");
        // an empty folder: no CLAUDE.md, no project settings
        command.args(translate::claude_args(&model)).current_dir(temp());
        let reply = subtitle_job::run(command, user, &stop)?;
        translate::claude_items(&reply)
    })
}

fn message(failure: Failure, claude: bool) -> Option<String> {
    let text = match failure {
        Failure::Stopped => return None,
        Failure::Bad => "ผู้แปลตอบไม่ครบหรือไม่ยอมแปล".to_string(),
        Failure::Unavailable(why) => why,
    };
    Some(if claude { format!("{text} (ลองเปลี่ยนผู้แปลเป็น Ollama ในตั้งค่า)") } else { text })
}

/// A film of the main page, or one in the room while it is open.
fn usable(room: &Room, path: String) -> Result<PathBuf, String> {
    let video = PathBuf::from(path);
    if !room.allows(&video) || !video.is_file() {
        return Err("ใช้กับไฟล์นี้ไม่ได้".into());
    }
    // one only renamed has no key to keep a subtitle under
    if secret::is_secret(&video) && secret::meta(&video).is_none() {
        return Err("กด \"เข้ารหัส\" ให้หนังเรื่องนี้ก่อน".into());
    }
    Ok(video)
}

#[tauri::command]
pub async fn subtitle_sources(room: State<'_, Room>, path: String) -> Result<Vec<Source>, String> {
    let video = usable(&room, path)?;
    tauri::async_runtime::spawn_blocking(move || {
        subtitle_job::sources(&program("ffprobe"), &video, &AtomicBool::new(false))
            .map_err(|f| message(f, false).unwrap_or_default())
    })
    .await
    .map_err(|e| e.to_string())?
}

#[tauri::command]
pub fn subtitle_start(
    app: AppHandle,
    session: State<Session>,
    jobs: State<Jobs>,
    room: State<Room>,
    path: String,
    source: String,
) -> Result<(), String> {
    let video = usable(&room, path)?;
    let settings = session.ask(|p| p.settings.clone()).ok_or("ตัวเล่นไม่พร้อม")?;
    let mut slot = jobs.0.lock().map_err(|e| e.to_string())?;
    if slot.is_some() {
        return Err("กำลังทำซับเรื่องอื่นอยู่".into());
    }
    let stop = Arc::new(AtomicBool::new(false));
    let remote = settings.translator == "claude";
    let mut ask = if remote { claude(&settings, stop.clone()) } else { ollama(&settings, stop.clone())? };
    *slot = Some((video.clone(), stop.clone()));
    let running = jobs.0.clone();
    std::thread::spawn(move || {
        let tell = |p: Progress| drop(app.emit_to("controls", "subtitle-job", p));
        tell(Progress::default());
        let (ffmpeg, temp, store) = (program("ffmpeg"), temp(), store());
        let work = Work { ffmpeg: &ffmpeg, video: &video, source: &source, temp: &temp, store: &store };
        let done = subtitle_job::make(&work, &mut *ask, &mut |done, total| tell(Progress { done, total, ..Progress::default() }), &stop);
        if let Ok(mut slot) = running.lock() {
            *slot = None;
        }
        let cancelled = done == Err(Failure::Stopped);
        tell(Progress { finished: true, cancelled, error: done.err().and_then(|f| message(f, remote)), ..Progress::default() });
    });
    Ok(())
}

#[tauri::command]
pub fn subtitle_cancel(jobs: State<Jobs>) {
    if let Some((_, stop)) = jobs.0.lock().ok().and_then(|j| j.clone()) {
        stop.store(true, Ordering::SeqCst);
    }
}

#[tauri::command]
pub fn subtitle_exists(room: State<Room>, path: String) -> bool {
    usable(&room, path).is_ok_and(|video| ai_subtitles::exists(&store(), &video))
}

#[tauri::command]
pub fn subtitle_delete(room: State<Room>, path: String) -> Result<(), String> {
    ai_subtitles::delete(&store(), &usable(&room, path)?).map_err(|e| e.kind().to_string())
}

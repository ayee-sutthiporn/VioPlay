use crate::{ai_subtitles, history::History, language::{self, Track}, picture, playlist, settings::{self, Prefs, Settings}, sounds::Sound};
use serde::Serialize;
use std::path::{Path, PathBuf};

const SAVE_EVERY_MS: u64 = 10_000;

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
    /// Positive shows the subtitles, or plays the sound, later.
    fn set_delays(&mut self, subtitle_ms: i64, audio_ms: i64);
    /// One of `picture::ASPECTS`.
    fn set_aspect(&mut self, aspect: &str);
    /// True when the film now open cannot show this as it is, and has to be opened again.
    fn set_adjust(&mut self, adjust: [f32; 4]) -> bool;
    fn set_equalizer(&mut self, preset: Option<(f32, [f32; 10])>);
    /// Where each chapter starts, in ms.
    fn chapters(&mut self) -> Vec<i64>;
    fn add_subtitle(&mut self, file: &Path);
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
    pub save: bool,
    pub max_volume: u8,
    pub aspect: String,
    pub adjust: [f32; 4],
    pub picture_mode: String,
    pub audio_mode: String,
    /// What the equalizer is set to, for the sliders.
    pub sound: Sound,
    pub hdr_to_sdr: bool,
    pub hdr: bool,
    pub subtitle_delay_ms: i64,
    pub audio_delay_ms: i64,
    pub chapters: Vec<i64>,
    /// The open file is a song: the music player is shown.
    pub music: bool,
    pub path: String,
    pub shuffle: bool,
    pub repeat: String,
    /// The playlist being played; empty when the songs are those of a folder.
    pub list: String,
}

pub struct Player<E: Engine> {
    pub engine: E,
    pub settings: Settings,
    pub prefs: Prefs,
    pub history: History,
    files: Vec<PathBuf>,
    current: Option<PathBuf>,
    /// How many audio and subtitle tracks the last choice was made from: subtitle files turn up late.
    chosen_from: (usize, usize),
    audio_id: Option<i32>,
    subtitle_id: i32,
    ended: bool,
    saved_at: u64,
    delays: (i64, i64),
    /// A subtitle file was just handed over: show the next track that appears.
    added: bool,
    /// Where the app keeps the subtitles it made.
    pub subtitle_store: Option<PathBuf>,
    /// The last subtitle handed over was one of those.
    ai_last: bool,
    /// The film was reopened while paused: hold it again once it runs.
    pause_again: bool,
    /// The positions in `files`, in the order they are played.
    order: Vec<usize>,
    /// The playlist `files` came from, when not from the folder.
    listed: Option<String>,
    /// Where the shuffling starts from; the app gives a different one each run.
    pub seed: u64,
}

impl<E: Engine> Player<E> {
    pub fn new(engine: E, settings: Settings, mut prefs: Prefs, history: History) -> Self {
        prefs.clamp();
        Player {
            engine, settings, prefs, history, files: Vec::new(), current: None, chosen_from: (0, 0),
            audio_id: None, subtitle_id: -1, ended: false, saved_at: 0, delays: (0, 0), added: false,
            subtitle_store: None, ai_last: false, pause_again: false, order: Vec::new(), seed: 0, listed: None,
        }
    }

    pub fn open(&mut self, path: &Path, now_ms: u64) {
        self.remember();
        self.listed = None;
        let files = playlist::videos_beside(path);
        self.start(path, files, now_ms);
    }

    /// Plays a playlist from one of its songs.
    pub fn open_list(&mut self, name: &str, files: Vec<PathBuf>, path: &Path, now_ms: u64) {
        self.remember();
        self.listed = Some(name.to_string());
        self.start(path, files, now_ms);
        self.arrange(now_ms);
    }

    /// Another file of what is already queued: a playlist stays as it is, a folder is read again.
    fn goto(&mut self, path: &Path, now_ms: u64) {
        if self.listed.is_some() {
            self.remember();
            let files = self.files.clone();
            self.start(path, files, now_ms);
        } else {
            self.open(path, now_ms);
        }
    }

    /// The playlist being played changed: the queue follows it, the song goes on.
    pub fn requeue(&mut self, name: &str, files: Vec<PathBuf>, now_ms: u64) {
        if self.listed.as_deref() == Some(name) {
            self.files = files;
            self.arrange(now_ms);
        }
    }

    pub fn relist(&mut self, old: &str, new: &str) {
        if self.listed.as_deref() == Some(old) {
            self.listed = Some(new.to_string());
        }
    }

    fn start(&mut self, path: &Path, files: Vec<PathBuf>, now_ms: u64) {
        // a song starts from the top: going on where it broke off is for films
        let start = if playlist::is_audio(path) { 0 } else { self.history.start_ms(path, 0, self.settings.auto_resume) };
        self.current = Some(path.to_path_buf());
        if files != self.files {
            self.files = files;
            self.arrange(now_ms);
        }
        self.delays = (0, 0);
        self.saved_at = now_ms;
        self.load(path, start);
    }

    fn load(&mut self, path: &Path, start: i64) {
        self.added = false;
        self.pause_again = false;
        self.chosen_from = (0, 0);
        self.audio_id = None;
        self.subtitle_id = -1;
        self.ended = false;
        self.engine.set_aspect(&self.prefs.aspect);
        self.engine.set_adjust(self.prefs.adjust);
        self.apply_sound();
        self.engine.set_delays(self.delays.0, self.delays.1);
        let mut subtitles = playlist::subtitles_for(path);
        if let Some(made) = self.subtitle_store.as_deref().and_then(|s| ai_subtitles::existing(s, path)) {
            subtitles.push(made);
        }
        // the engine adds them in this order, so ours is the last track
        self.ai_last = subtitles.last().is_some_and(|f| ai_subtitles::is_ai(path, f));
        self.engine.open(path, start, &subtitles);
        self.engine.set_volume(self.prefs.volume, self.prefs.muted);
        // the speed chosen for films does not apply to songs
        self.engine.set_rate(if self.music() { 1.0 } else { self.prefs.rate });
    }

    fn music(&self) -> bool {
        self.current.as_deref().is_some_and(playlist::is_audio)
    }

    /// Lays out the playing order; shuffled, the current song comes first so that all the others are still to come.
    fn arrange(&mut self, now_ms: u64) {
        self.order = (0..self.files.len()).collect();
        if !self.prefs.shuffle || !self.music() {
            return;
        }
        let mut state = (self.seed ^ now_ms).wrapping_add(0x9E37_79B9_7F4A_7C15) | 1;
        for i in (1..self.order.len()).rev() {
            state ^= state << 13;
            state ^= state >> 7;
            state ^= state << 17;
            self.order.swap(i, (state % (i as u64 + 1)) as usize);
        }
        let current = self.files.iter().position(|f| Some(f) == self.current.as_ref());
        if let Some(at) = self.order.iter().position(|&i| Some(i) == current) {
            self.order.swap(0, at);
        }
    }

    pub fn set_shuffle(&mut self, on: bool) {
        self.prefs.shuffle = on;
        self.arrange(self.saved_at);
    }

    pub fn set_repeat(&mut self, mode: &str) {
        if settings::REPEATS.contains(&mode) {
            self.prefs.repeat = mode.into();
        }
    }

    /// The song or episode picked from the list.
    pub fn jump(&mut self, index: usize, now_ms: u64) {
        if let Some(path) = self.files.get(index).cloned() {
            self.goto(&path, now_ms);
            self.arrange(now_ms);
        }
    }

    /// Some settings only take effect on a new engine: the film carries on where it was.
    pub fn replace_engine(&mut self, engine: E, now_ms: u64) {
        let at = self.engine.status().time_ms;
        self.remember();
        self.engine = engine;
        self.saved_at = now_ms;
        if let Some(path) = self.current.clone() {
            self.load(&path, at);
        }
    }

    pub fn delay_subtitle(&mut self, by_ms: i64) {
        self.delays.0 += by_ms;
        self.engine.set_delays(self.delays.0, self.delays.1);
    }

    pub fn delay_audio(&mut self, by_ms: i64) {
        self.delays.1 += by_ms;
        self.engine.set_delays(self.delays.0, self.delays.1);
    }

    pub fn set_aspect(&mut self, aspect: &str) {
        if picture::ASPECTS.contains(&aspect) {
            self.prefs.aspect = aspect.into();
            self.engine.set_aspect(aspect);
        }
    }

    pub fn set_picture_mode(&mut self, mode: &str) {
        if let Some(adjust) = picture::picture_preset(mode) {
            self.prefs.picture_mode = mode.into();
            self.prefs.adjust = adjust;
            self.show_adjust();
        }
    }

    pub fn set_adjust(&mut self, adjust: [f32; 4]) {
        self.prefs.picture_mode = "custom".into();
        self.prefs.adjust = picture::clamp_adjust(adjust);
        self.show_adjust();
    }

    fn show_adjust(&mut self) {
        if !self.engine.set_adjust(self.prefs.adjust) {
            return;
        }
        if let Some(path) = self.current.clone() {
            let status = self.engine.status();
            self.load(&path, status.time_ms);
            self.pause_again = status.state == State::Paused;
        }
    }

    pub fn set_audio_mode(&mut self, mode: &str) {
        let preset = picture::audio_preset(mode);
        if preset.is_some() || mode == "normal" {
            self.prefs.audio_mode = mode.into();
            self.apply_sound();
        }
    }

    /// Sliders moved by hand, or a saved sound chosen.
    pub fn set_sound(&mut self, name: Option<&str>, sound: Sound) {
        self.prefs.audio_mode = name.map_or_else(|| "custom".into(), |name| format!("mine:{name}"));
        self.prefs.sound = sound.clamped();
        self.apply_sound();
    }

    /// A saved sound was saved again, renamed or (None) removed: the one in use follows. A removed one stays as it sounds.
    pub fn sound_changed(&mut self, name: &str, now: Option<(&str, Sound)>) {
        if self.prefs.audio_mode.strip_prefix("mine:") != Some(name) {
            return;
        }
        match now {
            Some((name, sound)) => self.set_sound(Some(name), sound),
            None => self.prefs.audio_mode = "custom".into(),
        }
    }

    fn sound(&self) -> Option<Sound> {
        let mode = self.prefs.audio_mode.as_str();
        if mode == "custom" || mode.starts_with("mine:") {
            return Some(self.prefs.sound);
        }
        picture::audio_preset(mode).map(|(preamp, bands)| Sound { preamp, bands })
    }

    fn apply_sound(&mut self) {
        let sound = self.sound();
        self.engine.set_equalizer(sound.map(|s| (s.preamp, s.bands)));
    }

    pub fn add_subtitle(&mut self, file: &Path) {
        if self.current.is_some() {
            self.prefs.subtitles_on = Some(true);
            self.added = true;
            self.engine.add_subtitle(file);
        }
    }

    pub fn current(&self) -> Option<&Path> {
        self.current.as_deref()
    }

    /// The videos of the open file's folder, in playing order.
    pub fn files(&self) -> &[PathBuf] {
        &self.files
    }

    pub fn toggle(&mut self) {
        match self.engine.status().state {
            State::Playing => self.engine.set_paused(true),
            State::Paused => self.engine.set_paused(false),
            State::Ended => {
                if let Some(path) = self.current.clone() {
                    self.goto(&path, self.saved_at);
                }
            }
            _ => {}
        }
    }

    pub fn seek_to(&mut self, ms: i64) {
        let length = self.engine.status().length_ms;
        self.engine.seek(if length > 0 { ms.clamp(0, length) } else { ms.max(0) });
    }

    pub fn seek_by(&mut self, ms: i64) {
        let now = self.engine.status().time_ms;
        self.seek_to(now.saturating_add(ms));
    }

    pub fn set_volume(&mut self, percent: i32) {
        self.prefs.volume = percent.clamp(0, self.settings.max_volume as i32) as u8;
        self.prefs.muted = false;
        self.engine.set_volume(self.prefs.volume, false);
    }

    /// Pulls the volume back when the allowed maximum is lowered.
    pub fn set_volume_limit(&mut self) {
        if self.prefs.volume > self.settings.max_volume {
            self.prefs.volume = self.settings.max_volume;
            self.engine.set_volume(self.prefs.volume, self.prefs.muted);
        }
    }

    pub fn toggle_mute(&mut self) {
        self.prefs.muted = !self.prefs.muted;
        self.engine.set_volume(self.prefs.volume, self.prefs.muted);
    }

    pub fn set_rate(&mut self, rate: f32) {
        self.prefs.rate = rate;
        self.prefs.clamp();
        self.engine.set_rate(self.prefs.rate);
    }

    pub fn select_audio(&mut self, id: i32) {
        if let Some(track) = self.engine.audio_tracks().into_iter().find(|t| t.id == id) {
            self.prefs.audio_language = track.language;
            self.audio_id = Some(id);
            self.engine.set_audio(id);
        }
    }

    pub fn select_subtitle(&mut self, id: i32) {
        self.prefs.subtitles_on = Some(id >= 0);
        if let Some(track) = self.engine.subtitle_tracks().into_iter().find(|t| t.id == id) {
            self.prefs.subtitle_language = track.language;
        }
        self.subtitle_id = id;
        self.engine.set_subtitle(id);
    }

    pub fn step(&mut self, offset: i32, now_ms: u64) {
        if let Some(path) = self.neighbour(offset) {
            self.goto(&path, now_ms);
        }
    }

    fn neighbour(&self, offset: i32) -> Option<PathBuf> {
        let current = self.current.as_ref()?;
        let Some(index) = self.files.iter().position(|f| f == current) else {
            // taken out of the playlist while it played: on from either end
            return if offset > 0 { self.files.first() } else { self.files.last() }.cloned();
        };
        let mut at = self.order.iter().position(|&i| i == index)? as i64 + offset as i64;
        if self.music() && self.prefs.repeat != "off" {
            at = at.rem_euclid(self.order.len() as i64);
        }
        usize::try_from(at).ok().and_then(|i| self.order.get(i)).and_then(|&i| self.files.get(i)).cloned()
    }

    pub fn remember(&mut self) {
        let status = self.engine.status();
        if let Some(path) = self.current.as_ref().filter(|p| !playlist::is_audio(p)) {
            if status.time_ms > 0 {
                self.history.record(path, status.time_ms, status.length_ms);
            }
        }
    }

    /// Leaves the film: the place is remembered and nothing is loaded any more.
    pub fn close(&mut self) {
        self.remember();
        self.engine.stop();
        self.current = None;
        self.files.clear();
        self.listed = None;
    }

    fn apply_tracks(&mut self) {
        let audio = self.engine.audio_tracks();
        let subtitles = self.engine.subtitle_tracks();
        if (audio.len(), subtitles.len()) == self.chosen_from {
            return;
        }
        if self.added && subtitles.len() > self.chosen_from.1 {
            self.added = false;
            self.chosen_from = (audio.len(), subtitles.len());
            self.subtitle_id = subtitles.last().map_or(-1, |t| t.id);
            self.engine.set_subtitle(self.subtitle_id);
            return;
        }
        self.chosen_from = (audio.len(), subtitles.len());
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
        if self.ai_last && self.prefs.subtitles_on != Some(false) {
            self.subtitle_id = subtitles.last().map_or(-1, |t| t.id);
        }
        self.engine.set_subtitle(self.subtitle_id);
    }

    pub fn tick(&mut self, now_ms: u64) -> Snapshot {
        let status = self.engine.status();
        if status.state == State::Playing {
            self.apply_tracks();
            if std::mem::take(&mut self.pause_again) {
                self.engine.set_paused(true);
            }
        }

        let mut save = false;
        if self.current.is_some() && now_ms.saturating_sub(self.saved_at) >= SAVE_EVERY_MS {
            self.remember();
            self.saved_at = now_ms;
            save = true;
        }

        if status.state == State::Ended && !self.ended {
            self.ended = true;
            save = true;
            if !self.music() {
                if let Some(path) = &self.current {
                    self.history.record(path, status.length_ms, status.length_ms);
                }
                if self.settings.auto_next {
                    self.step(1, now_ms); // nothing happens after the last one
                }
            } else if self.prefs.repeat == "one" {
                if let Some(path) = self.current.clone() {
                    self.goto(&path, now_ms);
                }
            } else {
                self.step(1, now_ms);
            }
        }

        Snapshot {
            state: status.state,
            time_ms: status.time_ms,
            length_ms: status.length_ms,
            title: self.current.as_deref().map(playlist::title).unwrap_or_default(),
            volume: self.prefs.volume,
            muted: self.prefs.muted,
            rate: self.prefs.rate,
            audio: self.engine.audio_tracks(),
            audio_id: self.audio_id,
            subtitles: self.engine.subtitle_tracks(),
            subtitle_id: self.subtitle_id,
            playlist: self.files.iter().map(|f| Item {
                name: playlist::title(f),
                current: Some(f) == self.current.as_ref(),
            }).collect(),
            save,
            max_volume: self.settings.max_volume,
            aspect: self.prefs.aspect.clone(),
            adjust: self.prefs.adjust,
            picture_mode: self.prefs.picture_mode.clone(),
            audio_mode: self.prefs.audio_mode.clone(),
            sound: self.sound().unwrap_or_default(),
            hdr_to_sdr: self.prefs.hdr_to_sdr,
            hdr: self.current.as_ref().and_then(|p| p.file_name()).is_some_and(|n| picture::looks_hdr(&n.to_string_lossy())),
            subtitle_delay_ms: self.delays.0,
            audio_delay_ms: self.delays.1,
            chapters: self.engine.chapters(),
            music: self.music(),
            path: self.current.as_ref().map(|p| p.to_string_lossy().into_owned()).unwrap_or_default(),
            list: self.listed.clone().unwrap_or_default(),
            shuffle: self.prefs.shuffle,
            repeat: self.prefs.repeat.clone(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;

    #[derive(Default)]
    struct Fake { calls: Vec<String>, state: Option<State>, time: i64, length: i64, audio: Vec<Track>, subs: Vec<Track>, reopen: bool }

    impl Engine for Fake {
        fn open(&mut self, path: &Path, start_ms: i64, _: &[PathBuf]) {
            self.calls.push(format!("open {} {start_ms}", path.file_name().unwrap().to_string_lossy()));
            self.state = Some(State::Playing);
        }
        fn set_paused(&mut self, p: bool) { self.calls.push(format!("paused {p}")); self.state = Some(if p { State::Paused } else { State::Playing }); }
        fn stop(&mut self) { self.calls.push("stop".into()); }
        fn seek(&mut self, ms: i64) { self.calls.push(format!("seek {ms}")); self.time = ms; }
        fn set_volume(&mut self, v: u8, m: bool) { self.calls.push(format!("volume {v} {m}")); }
        fn set_rate(&mut self, r: f32) { self.calls.push(format!("rate {r}")); }
        fn audio_tracks(&mut self) -> Vec<Track> { self.audio.clone() }
        fn subtitle_tracks(&mut self) -> Vec<Track> { self.subs.clone() }
        fn set_audio(&mut self, id: i32) { self.calls.push(format!("audio {id}")); }
        fn set_subtitle(&mut self, id: i32) { self.calls.push(format!("subtitle {id}")); }
        fn set_delays(&mut self, s: i64, a: i64) { self.calls.push(format!("delays {s} {a}")); }
        fn set_aspect(&mut self, a: &str) { self.calls.push(format!("aspect {a}")); }
        fn set_adjust(&mut self, a: [f32; 4]) -> bool { self.calls.push(format!("adjust {a:?}")); self.reopen }
        fn set_equalizer(&mut self, e: Option<(f32, [f32; 10])>) { self.calls.push(format!("equalizer {}", e.map_or(0.0, |e| e.0))); }
        fn chapters(&mut self) -> Vec<i64> { Vec::new() }
        fn add_subtitle(&mut self, file: &Path) { self.calls.push(format!("add {}", file.file_name().unwrap().to_string_lossy())); }
        fn status(&mut self) -> Status {
            Status { state: self.state.unwrap_or(State::Idle), time_ms: self.time, length_ms: self.length }
        }
    }

    fn track(id: i32, language: &str) -> Track { Track { id, label: language.into(), language: Some(language.into()) } }

    fn album(count: usize) -> (tempfile::TempDir, Vec<PathBuf>) {
        let dir = tempfile::tempdir().unwrap();
        let songs: Vec<PathBuf> = (1..=count).map(|i| dir.path().join(format!("{i:02}.mp3"))).collect();
        for song in &songs {
            fs::write(song, b"x").unwrap();
        }
        (dir, songs)
    }

    #[test]
    fn a_playlist_keeps_its_own_order_until_a_file_is_opened() {
        let (_dir, songs) = album(4);
        let mut p = player();
        let list = vec![songs[2].clone(), songs[0].clone()];
        p.open_list("mine", list.clone(), &songs[2], 0);
        assert_eq!(p.tick(0).list, "mine");
        assert_eq!(end(&mut p), "01.mp3");
        p.step(1, 0); // repeat is off: the list ends here
        assert_eq!(p.current(), Some(songs[0].as_path()));
        p.jump(0, 0);
        assert_eq!(p.files(), list);
        p.requeue("mine", vec![songs[0].clone(), songs[1].clone()], 0);
        p.step(1, 0); // the song that was taken out goes on to the first
        assert_eq!(p.current(), Some(songs[0].as_path()));
        p.open(&songs[3], 0);
        assert_eq!((p.files().len(), p.tick(0).list), (4, String::new()));
    }

    fn end(p: &mut Player<Fake>) -> String {
        p.engine.state = Some(State::Ended);
        p.tick(1_000);
        let now = p.current().unwrap().file_name().unwrap().to_string_lossy().into_owned();
        if p.engine.state == Some(State::Ended) { format!("stopped on {now}") } else { now }
    }

    #[test]
    fn a_song_starts_from_the_top_at_normal_speed_and_is_not_kept_in_the_history() {
        let (_dir, songs) = album(2);
        let mut p = player();
        p.prefs.rate = 1.5;
        p.history.record(&songs[0], 40_000, 100_000);
        p.open(&songs[0], 0);
        assert!(p.engine.calls.contains(&"open 01.mp3 0".to_string()));
        assert!(p.engine.calls.contains(&"rate 1".to_string()));
        p.engine.time = 70_000;
        p.remember();
        assert_eq!(p.history.start_ms(&songs[0], 0, true), 40_000);
        let shown = p.tick(0);
        assert!(shown.music);
        assert_eq!(shown.path, songs[0].to_string_lossy());
    }

    #[test]
    fn songs_follow_one_another_and_repeat_as_chosen() {
        let (_dir, songs) = album(3);
        let mut p = player();
        p.settings.auto_next = false; // that switch is about episodes
        p.open(&songs[0], 0);
        assert_eq!(end(&mut p), "02.mp3");
        assert_eq!(end(&mut p), "03.mp3");
        assert_eq!(end(&mut p), "stopped on 03.mp3");

        p.set_repeat("all");
        p.open(&songs[2], 0);
        assert_eq!(end(&mut p), "01.mp3");
        p.step(-1, 0);
        assert_eq!(p.current(), Some(songs[2].as_path()));

        p.set_repeat("one");
        assert_eq!(end(&mut p), "03.mp3");
        p.step(1, 0);
        assert_eq!(p.current(), Some(songs[0].as_path())); // asking for the next one still moves on

        p.set_repeat("sometimes");
        assert_eq!(p.prefs.repeat, "one");
    }

    #[test]
    fn shuffle_plays_every_song_once_and_a_chosen_song_is_still_the_chosen_one() {
        let (_dir, songs) = album(12);
        let mut p = player();
        p.seed = 7;
        p.open(&songs[0], 0);
        p.set_shuffle(true);
        let mut heard = vec!["01.mp3".to_string()];
        loop {
            let now = end(&mut p);
            if now.starts_with("stopped") {
                break;
            }
            heard.push(now);
        }
        let in_order: Vec<String> = (1..=12).map(|i| format!("{i:02}.mp3")).collect();
        assert_eq!(heard.len(), 12, "{heard:?}");
        assert_ne!(heard, in_order);
        heard.sort();
        assert_eq!(heard, in_order);

        p.jump(4, 0);
        assert_eq!(p.current(), Some(songs[4].as_path()));
        p.set_shuffle(false);
        assert_eq!(end(&mut p), "06.mp3");
    }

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
    fn picks_a_subtitle_file_that_appears_after_the_other_tracks() {
        let (_dir, a, _) = folder();
        let mut p = player();
        p.engine.audio = vec![track(1, "tha")];
        p.open(&a, 0);
        p.tick(100);
        p.engine.subs = vec![track(3, "tha")];
        assert_eq!(p.tick(200).subtitle_id, 3);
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
    fn the_next_episode_starts_at_once() {
        let (_dir, a, b) = folder();
        let mut p = player();
        p.open(&a, 0);
        p.engine.state = Some(State::Ended);
        p.engine.calls.clear();
        assert!(p.tick(1_000).save);
        assert!(p.engine.calls.iter().any(|c| c.starts_with("open E2.mp4")));
        assert_eq!(p.current(), Some(b.as_path()));

        p.settings.auto_next = false;
        p.open(&a, 2_000);
        p.engine.state = Some(State::Ended);
        p.tick(3_000);
        assert_eq!(p.current(), Some(a.as_path()));
    }

    #[test]
    fn an_adjustment_the_running_film_cannot_show_reopens_it_where_it_was() {
        let (_dir, a, _) = folder();
        let mut p = player();
        p.open(&a, 0);
        p.engine.time = 40_000;
        p.engine.reopen = true;
        p.engine.calls.clear();
        p.set_picture_mode("bright");
        assert!(p.engine.calls.contains(&"open E1.mp4 40000".to_string()), "{:?}", p.engine.calls);

        // a paused film stays paused
        p.engine.state = Some(State::Paused);
        p.engine.calls.clear();
        p.set_adjust([1.2, 1.0, 1.0, 1.0]);
        p.tick(100);
        assert!(p.engine.calls.contains(&"paused true".to_string()), "{:?}", p.engine.calls);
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

    #[test]
    fn closing_remembers_the_place_and_stops() {
        let (_dir, a, _) = folder();
        let mut p = player();
        p.open(&a, 0);
        p.engine.time = 30_000;
        p.close();
        assert_eq!(p.history.get(&a).unwrap().position_ms, 30_000);
        assert!(p.engine.calls.contains(&"stop".to_string()));
        let snapshot = p.tick(100);
        assert_eq!((snapshot.title.as_str(), snapshot.playlist.len()), ("", 0));
    }

    #[test]
    fn delays_add_up_and_start_again_with_the_next_file() {
        let (_dir, a, b) = folder();
        let mut p = player();
        p.open(&a, 0);
        p.delay_subtitle(100);
        p.delay_subtitle(100);
        p.delay_audio(-100);
        assert_eq!(p.engine.calls.last().unwrap(), "delays 200 -100");
        assert_eq!((p.tick(1).subtitle_delay_ms, p.tick(2).audio_delay_ms), (200, -100));
        p.open(&b, 3);
        assert_eq!(p.tick(4).subtitle_delay_ms, 0);
    }

    #[test]
    fn the_chosen_picture_and_sound_apply_to_the_next_file_too() {
        let (_dir, a, b) = folder();
        let mut p = player();
        p.open(&a, 0);
        p.set_picture_mode("cinema");
        p.set_audio_mode("loud");
        p.set_aspect("4:3");
        p.engine.calls.clear();
        p.open(&b, 1);
        for wanted in ["aspect 4:3", "adjust [0.92, 1.12, 1.08, 1.0]", "equalizer 8"] {
            assert!(p.engine.calls.contains(&wanted.to_string()), "{wanted} {:?}", p.engine.calls);
        }
    }

    #[test]
    fn a_sound_set_by_hand_or_saved_applies_to_the_next_file_and_follows_its_name() {
        let (_dir, a, b) = folder();
        let mut p = player();
        p.open(&a, 0);
        let sound = Sound { preamp: 3.0, ..Sound::default() };
        p.set_sound(None, sound);
        assert_eq!((p.prefs.audio_mode.as_str(), p.engine.calls.last().unwrap().as_str()), ("custom", "equalizer 3"));
        p.set_sound(Some("Cans"), sound);
        p.engine.calls.clear();
        p.open(&b, 1);
        assert!(p.engine.calls.contains(&"equalizer 3".to_string()), "{:?}", p.engine.calls);
        assert_eq!(p.tick(2).sound, sound);
        p.sound_changed("Cans", Some(("Buds", Sound { preamp: 2.0, ..sound })));
        let preamp = p.tick(3).sound.preamp;
        assert_eq!((p.prefs.audio_mode.as_str(), preamp), ("mine:Buds", 2.0));
        p.sound_changed("Buds", None);
        let preamp = p.tick(4).sound.preamp;
        assert_eq!((p.prefs.audio_mode.as_str(), preamp), ("custom", 2.0));
        p.set_audio_mode("normal");
        assert_eq!(p.tick(5).sound, Sound::default());
    }

    #[test]
    fn moving_a_slider_makes_the_picture_custom_and_stays_in_range() {
        let mut p = player();
        p.set_adjust([9.0, 1.1, 1.0, f32::NAN]);
        assert_eq!((p.prefs.picture_mode.as_str(), p.prefs.adjust), ("custom", [1.5, 1.1, 1.0, 1.0]));
        p.set_picture_mode("nonsense");
        assert_eq!(p.prefs.picture_mode, "custom");
    }

    #[test]
    fn volume_may_pass_100_only_when_the_settings_allow_it() {
        let mut p = player();
        p.settings.max_volume = 150;
        p.set_volume(180);
        assert_eq!(p.prefs.volume, 150);
        p.settings.max_volume = 100;
        p.set_volume_limit();
        assert_eq!(p.prefs.volume, 100);
    }

    #[test]
    fn a_dropped_subtitle_is_the_one_shown() {
        let (_dir, a, _) = folder();
        let mut p = player();
        p.engine.subs = vec![track(3, "tha")];
        p.open(&a, 0);
        p.tick(100);
        p.select_subtitle(-1);
        p.add_subtitle(Path::new("x.srt"));
        p.engine.subs.push(track(7, "eng"));
        assert_eq!(p.tick(200).subtitle_id, 7);
        assert!(p.engine.calls.contains(&"subtitle 7".to_string()));
    }

    #[test]
    fn a_new_engine_carries_on_from_the_same_place() {
        let (_dir, a, _) = folder();
        let mut p = player();
        p.open(&a, 0);
        p.engine.time = 33_000;
        p.replace_engine(Fake::default(), 1);
        assert!(p.engine.calls.contains(&"open E1.mp4 33000".to_string()));
    }

    #[test]
    fn an_ai_subtitle_is_chosen_unless_subtitles_are_off() {
        let dir = tempfile::tempdir().unwrap();
        let (store, film) = (dir.path().join("s"), dir.path().join("a.mp4"));
        fs::write(&film, "film").unwrap();
        crate::ai_subtitles::save(&store, &film, "x").unwrap();
        for (on, expected) in [(None, "subtitle 2"), (Some(false), "subtitle -1")] {
            let mut p = player();
            p.subtitle_store = Some(store.clone());
            p.prefs.subtitles_on = on;
            p.engine.subs = vec![track(1, "tha"), track(2, "und")];
            p.open(&film, 0);
            p.tick(1);
            assert_eq!(p.engine.calls.iter().rfind(|c| c.starts_with("subtitle")).unwrap(), expected);
        }
    }
}

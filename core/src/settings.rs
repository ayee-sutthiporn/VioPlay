use serde::{Deserialize, Serialize};

fn thai() -> String {
    "th".into()
}

#[derive(Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct Settings {
    /// "auto" follows Windows, else "th", "en" or "zh". A file from before there was a choice stays Thai.
    #[serde(default = "thai")]
    pub language: String,
    pub seek_step_seconds: u32,
    pub audio_languages: Vec<String>,
    pub subtitle_languages: Vec<String>,
    pub auto_resume: bool,
    pub auto_next: bool,
    /// The one folder of older versions, read while `folders` is empty.
    pub main_folder: Option<String>,
    pub folders: Vec<String>,
    /// Off until the viewer turns it on: the titles of films leave the computer.
    pub tmdb_enabled: bool,
    /// The viewer's own TMDB key; empty uses the one the app was built with.
    pub tmdb_key: String,
    /// Above 100 boosts the sound.
    pub max_volume: u8,
    /// "auto", "on" or "off"
    pub hardware_decoding: String,
    pub subtitle_font: String,
    pub subtitle_size: u32,
    pub subtitle_color: String,
    pub subtitle_outline_color: String,
    pub subtitle_outline: u32,
    pub subtitle_margin: u32,
    pub audio_device: Option<String>,
    pub passthrough: bool,
    pub ai_enabled: bool,
    pub ai_endpoint: String,
    pub ai_model: Option<String>,
    /// Claude searches the web for a title's Thai name; the title and year then leave this computer.
    pub ai_web_names: bool,
    /// "ollama" or "claude": who translates subtitles.
    pub translator: String,
    pub subtitle_ollama_model: Option<String>,
    pub subtitle_claude_model: String,
    /// The model whisper listens with; None is the one that comes with the app.
    pub whisper_model: Option<String>,
}

impl Default for Settings {
    fn default() -> Self {
        Settings {
            language: "auto".into(),
            seek_step_seconds: 5,
            audio_languages: vec!["tha".into(), "eng".into()],
            subtitle_languages: vec!["tha".into()],
            auto_resume: true,
            auto_next: true,
            main_folder: None,
            folders: Vec::new(),
            tmdb_enabled: false,
            tmdb_key: String::new(),
            max_volume: 100,
            hardware_decoding: "auto".into(),
            subtitle_font: "Leelawadee UI".into(),
            subtitle_size: 100,
            subtitle_color: "#FFFFFF".into(),
            subtitle_outline_color: "#000000".into(),
            subtitle_outline: 2,
            subtitle_margin: 40,
            audio_device: None,
            passthrough: false,
            ai_enabled: false,
            ai_endpoint: "http://localhost:11434".into(),
            ai_model: None,
            ai_web_names: false,
            translator: "ollama".into(),
            subtitle_ollama_model: None,
            subtitle_claude_model: "sonnet".into(),
            whisper_model: None,
        }
    }
}

/// What can only be given to a new engine.
#[derive(Clone, PartialEq, Debug)]
pub struct EngineOptions {
    pub hardware_decoding: String,
    pub subtitle_font: String,
    pub subtitle_size: u32,
    pub subtitle_color: String,
    pub subtitle_outline_color: String,
    pub subtitle_outline: u32,
    pub subtitle_margin: u32,
    pub audio_device: Option<String>,
    pub passthrough: bool,
    pub hdr_to_sdr: bool,
}

impl Settings {
    pub fn engine_options(&self, hdr_to_sdr: bool) -> EngineOptions {
        EngineOptions {
            hardware_decoding: self.hardware_decoding.clone(),
            subtitle_font: self.subtitle_font.clone(),
            subtitle_size: self.subtitle_size,
            subtitle_color: self.subtitle_color.clone(),
            subtitle_outline_color: self.subtitle_outline_color.clone(),
            subtitle_outline: self.subtitle_outline,
            subtitle_margin: self.subtitle_margin,
            audio_device: self.audio_device.clone(),
            passthrough: self.passthrough,
            hdr_to_sdr,
        }
    }

    pub fn clamp(&mut self) {
        let colour = |c: &str| c.len() == 7 && c.starts_with('#') && c[1..].chars().all(|d| d.is_ascii_hexdigit());
        self.seek_step_seconds = self.seek_step_seconds.clamp(1, 120);
        self.max_volume = self.max_volume.clamp(100, 200);
        self.subtitle_size = self.subtitle_size.clamp(50, 200);
        self.subtitle_outline = self.subtitle_outline.min(6);
        self.subtitle_margin = self.subtitle_margin.min(300);
        if !colour(&self.subtitle_color) {
            self.subtitle_color = "#FFFFFF".into();
        }
        if !colour(&self.subtitle_outline_color) {
            self.subtitle_outline_color = "#000000".into();
        }
        if self.subtitle_font.trim().is_empty() {
            self.subtitle_font = "Leelawadee UI".into();
        }
        self.tmdb_key = self.tmdb_key.trim().to_string();
        if self.translator != "claude" {
            self.translator = "ollama".into();
        }
        if self.subtitle_claude_model.trim().is_empty() || self.subtitle_claude_model.starts_with('-') {
            self.subtitle_claude_model = "sonnet".into();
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
    pub aspect: String,
    pub adjust: [f32; 4],
    pub picture_mode: String,
    pub audio_mode: String,
    /// The values when the mode is "custom" or a saved one ("mine:<name>").
    pub sound: crate::sounds::Sound,
    pub hdr_to_sdr: bool,
    /// Songs only: play them in a mixed-up order.
    pub shuffle: bool,
    /// Songs only: "off", "all" or "one".
    pub repeat: String,
}

impl Default for Prefs {
    fn default() -> Self {
        Prefs {
            volume: 100, muted: false, rate: 1.0, subtitles_on: None, subtitle_language: None,
            audio_language: None, playlist_open: false, playlist_width: 340.0,
            aspect: "auto".into(), adjust: [1.0; 4], picture_mode: "standard".into(), audio_mode: "normal".into(), sound: Default::default(), hdr_to_sdr: false,
            shuffle: false, repeat: "off".into(),
        }
    }
}

pub const REPEATS: [&str; 3] = ["off", "all", "one"];

impl Prefs {
    pub fn clamp(&mut self) {
        self.volume = self.volume.min(200);
        self.adjust = crate::picture::clamp_adjust(self.adjust);
        self.sound = self.sound.clamped();
        self.rate = if self.rate.is_finite() { self.rate.clamp(0.25, 2.0) } else { 1.0 };
        self.playlist_width = self.playlist_width.clamp(240.0, 640.0);
        if !REPEATS.contains(&self.repeat.as_str()) {
            self.repeat = "off".into();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn settings_from_before_there_were_languages_stay_thai_and_new_ones_follow_windows() {
        let old: Settings = serde_json::from_str(r#"{"seek_step_seconds":10}"#).unwrap();
        assert_eq!(old.language, "th");
        assert_eq!(Settings::default().language, "auto");
        let chosen: Settings = serde_json::from_str(r#"{"language":"zh"}"#).unwrap();
        assert_eq!(chosen.language, "zh");
    }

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
        let mut p = Prefs { volume: 250, rate: 9.0, playlist_width: 5.0, ..Prefs::default() };
        p.clamp();
        assert_eq!((p.volume, p.rate, p.playlist_width), (200, 2.0, 240.0));
    }

    #[test]
    fn an_unknown_translator_becomes_the_local_one() {
        let mut s = Settings { translator: "x".into(), subtitle_claude_model: " ".into(), ..Settings::default() };
        s.clamp();
        assert_eq!((s.translator.as_str(), s.subtitle_claude_model.as_str()), ("ollama", "sonnet"));
    }
}

use serde::{Deserialize, Serialize};

#[derive(Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct Settings {
    pub seek_step_seconds: u32,
    pub audio_languages: Vec<String>,
    pub subtitle_languages: Vec<String>,
    pub auto_resume: bool,
    pub auto_next: bool,
    pub main_folder: Option<String>,
}

impl Default for Settings {
    fn default() -> Self {
        Settings {
            seek_step_seconds: 5,
            audio_languages: vec!["tha".into(), "eng".into()],
            subtitle_languages: vec!["tha".into()],
            auto_resume: true,
            auto_next: true,
            main_folder: None,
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
}

impl Default for Prefs {
    fn default() -> Self {
        Prefs {
            volume: 100, muted: false, rate: 1.0, subtitles_on: None, subtitle_language: None,
            audio_language: None, playlist_open: false, playlist_width: 340.0,
        }
    }
}

impl Prefs {
    pub fn clamp(&mut self) {
        self.volume = self.volume.min(100);
        self.rate = if self.rate.is_finite() { self.rate.clamp(0.25, 2.0) } else { 1.0 };
        self.playlist_width = self.playlist_width.clamp(240.0, 640.0);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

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
        let mut p = Prefs { volume: 180, rate: 9.0, playlist_width: 5.0, ..Prefs::default() };
        p.clamp();
        assert_eq!((p.volume, p.rate, p.playlist_width), (100, 2.0, 240.0));
    }
}

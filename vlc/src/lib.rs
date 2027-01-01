mod capture;
mod serve;
mod source;
pub mod ffmpeg;

pub use capture::Capture;

use libloading::Library;
use std::{ffi::{c_char, c_float, c_int, c_uint, c_void, CStr, CString}, path::{Path, PathBuf}, thread::sleep, time::Duration};
use vioplay_core::{language::Track, player::{Engine, State, Status}, secret, settings::EngineOptions};
use windows_sys::Win32::{Foundation::RECT, UI::WindowsAndMessaging::GetClientRect};

type P = *mut c_void;

#[repr(C)]
struct Description { id: c_int, name: *const c_char, next: *const Description }

#[repr(C)]
struct MediaTrack {
    codec: u32, fourcc: u32, id: c_int, kind: c_int, profile: c_int, level: c_int,
    details: P, bitrate: c_uint, language: *const c_char, description: *const c_char,
}

#[repr(C)]
struct Chapter { time: i64, duration: i64, name: *const c_char }

#[repr(C)]
struct Device { next: *const Device, id: *const c_char, description: *const c_char }

#[derive(serde::Serialize)]
pub struct AudioDevice { pub id: String, pub name: String }

macro_rules! api {
    ($($name:ident: fn($($t:ty),*) $(-> $r:ty)?;)*) => {
        #[allow(non_snake_case)]
        struct Api { $($name: unsafe extern "C" fn($($t),*) $(-> $r)?,)* }
        impl Api {
            unsafe fn load(lib: &Library) -> Result<Self, libloading::Error> {
                Ok(Api { $($name: *lib.get(concat!(stringify!($name), "\0").as_bytes())?,)* })
            }
        }
    };
}

api! {
    libvlc_new: fn(c_int, *const *const c_char) -> P;
    libvlc_release: fn(P);
    libvlc_media_player_add_slave: fn(P, c_int, *const c_char, c_int) -> c_int;
    libvlc_media_add_option: fn(P, *const c_char);
    libvlc_media_release: fn(P);
    libvlc_media_parse_with_options: fn(P, c_int, c_int) -> c_int;
    libvlc_media_get_parsed_status: fn(P) -> c_int;
    libvlc_media_get_duration: fn(P) -> i64;
    libvlc_media_tracks_get: fn(P, *mut *mut *mut MediaTrack) -> c_uint;
    libvlc_media_tracks_release: fn(*mut *mut MediaTrack, c_uint);
    libvlc_media_player_new: fn(P) -> P;
    libvlc_media_player_release: fn(P);
    libvlc_media_player_set_hwnd: fn(P, P);
    libvlc_media_player_set_media: fn(P, P);
    libvlc_media_player_get_media: fn(P) -> P;
    libvlc_media_player_play: fn(P) -> c_int;
    libvlc_media_player_set_pause: fn(P, c_int);
    libvlc_media_player_stop: fn(P);
    libvlc_media_player_get_state: fn(P) -> c_int;
    libvlc_media_player_get_time: fn(P) -> i64;
    libvlc_media_player_set_time: fn(P, i64);
    libvlc_media_player_get_length: fn(P) -> i64;
    libvlc_media_player_set_rate: fn(P, c_float) -> c_int;
    libvlc_audio_set_volume: fn(P, c_int) -> c_int;
    libvlc_audio_get_volume: fn(P) -> c_int;
    libvlc_video_get_spu: fn(P) -> c_int;
    libvlc_audio_set_mute: fn(P, c_int);
    libvlc_audio_get_track_description: fn(P) -> *mut Description;
    libvlc_audio_set_track: fn(P, c_int) -> c_int;
    libvlc_video_get_spu_description: fn(P) -> *mut Description;
    libvlc_video_set_spu: fn(P, c_int) -> c_int;
    libvlc_video_set_subtitle_file: fn(P, *const c_char) -> c_int;
    libvlc_track_description_list_release: fn(*mut Description);
    libvlc_video_set_spu_delay: fn(P, i64) -> c_int;
    libvlc_audio_set_delay: fn(P, i64) -> c_int;
    libvlc_video_set_aspect_ratio: fn(P, *const c_char);
    libvlc_video_set_adjust_int: fn(P, c_uint, c_int);
    libvlc_video_set_adjust_float: fn(P, c_uint, c_float);
    libvlc_audio_equalizer_new: fn() -> P;
    libvlc_audio_equalizer_release: fn(P);
    libvlc_audio_equalizer_set_preamp: fn(P, c_float) -> c_int;
    libvlc_audio_equalizer_set_amp_at_index: fn(P, c_float, c_uint) -> c_int;
    libvlc_media_player_set_equalizer: fn(P, P) -> c_int;
    libvlc_media_player_get_full_chapter_descriptions: fn(P, c_int, *mut *mut *mut Chapter) -> c_int;
    libvlc_chapter_descriptions_release: fn(*mut *mut Chapter, c_uint);
    libvlc_audio_output_device_enum: fn(P) -> *mut Device;
    libvlc_audio_output_device_list_release: fn(*mut Device);
    libvlc_audio_output_device_set: fn(P, *const c_char, *const c_char);
}

pub struct VlcEngine {
    api: Api,
    instance: P,
    player: P,
    subtitles: Vec<PathBuf>,
    /// The film that is loaded, and what an encrypted one is read through.
    film: PathBuf,
    source: Option<Box<source::Source>>,
    volume: (u8, bool),
    rate: f32,
    just_opened: bool,
    played: bool,
    hwnd: isize,
    delays: (i64, i64),
    aspect: String,
    adjust: [f32; 4],
    /// The picture filter is only switched on once something differs from the default: it costs processing.
    adjusting: bool,
    equalizer: Option<(f32, [f32; 10])>,
    /// Added as a media option to every file.
    decoding: &'static str,
    device: Option<CString>,
    _libraries: [Library; 2],
}

// Used from one thread at a time: the app keeps it on the player thread.
unsafe impl Send for VlcEngine {}

/// libVLC on Windows does not open a path written with `/`.
fn c_path(path: &Path) -> CString {
    CString::new(path.to_string_lossy().replace('/', "\\")).unwrap_or_default()
}

unsafe fn text(value: *const c_char) -> Option<String> {
    (!value.is_null()).then(|| CStr::from_ptr(value).to_string_lossy().into_owned())
}

impl VlcEngine {
    pub fn new(folder: &Path, hwnd: isize, extra_args: &[&str]) -> Result<Self, String> {
        unsafe {
            let core = Library::new(folder.join("libvlccore.dll")).map_err(|e| e.to_string())?;
            let library = Library::new(folder.join("libvlc.dll")).map_err(|e| e.to_string())?;
            let api = Api::load(&library).map_err(|e| e.to_string())?;
            let args: Vec<CString> = ["--no-video-title-show", "--no-sub-autodetect-file", "--quiet"]
                .iter().chain(extra_args).map(|a| CString::new(*a).unwrap()).collect();
            let pointers: Vec<*const c_char> = args.iter().map(|a| a.as_ptr()).collect();
            let instance = (api.libvlc_new)(pointers.len() as c_int, pointers.as_ptr());
            if instance.is_null() {
                return Err("libvlc_new failed".into());
            }
            let player = (api.libvlc_media_player_new)(instance);
            if hwnd != 0 {
                (api.libvlc_media_player_set_hwnd)(player, hwnd as P);
            }
            Ok(VlcEngine {
                api, instance, player, subtitles: Vec::new(), film: PathBuf::new(), source: None, volume: (100, false), rate: 1.0, just_opened: false, played: false,
                hwnd, delays: (0, 0), aspect: "auto".into(), adjust: [1.0; 4], adjusting: false, equalizer: None, decoding: "any",
                device: None, _libraries: [library, core],
            })
        }
    }

    /// The engine for playing, built from the viewer's settings.
    pub fn with_options(folder: &Path, hwnd: isize, options: &EngineOptions) -> Result<Self, String> {
        let colour = |c: &str| u32::from_str_radix(c.trim_start_matches('#'), 16).unwrap_or(0);
        let mut args = vec![
            format!("--freetype-font={}", options.subtitle_font),
            format!("--sub-text-scale={}", options.subtitle_size),
            format!("--freetype-color={}", colour(&options.subtitle_color)),
            format!("--freetype-outline-color={}", colour(&options.subtitle_outline_color)),
            format!("--freetype-outline-thickness={}", options.subtitle_outline),
            format!("--sub-margin={}", options.subtitle_margin),
        ];
        if options.passthrough {
            args.push("--spdif".into());
        }
        if options.hdr_to_sdr {
            args.push("--d3d11-hdr-mode=never".into());
        }
        let args: Vec<&str> = args.iter().map(String::as_str).collect();
        let mut engine = Self::new(folder, hwnd, &args)?;
        engine.decoding = match options.hardware_decoding.as_str() {
            "on" => "d3d11va",
            "off" => "none",
            _ => "any",
        };
        engine.device = options.audio_device.as_ref().and_then(|d| CString::new(d.as_str()).ok());
        Ok(engine)
    }

    pub fn audio_devices(&self) -> Vec<AudioDevice> {
        unsafe {
            let head = (self.api.libvlc_audio_output_device_enum)(self.player);
            let mut found = Vec::new();
            let mut node = head as *const Device;
            while !node.is_null() {
                if let (Some(id), Some(name)) = (text((*node).id), text((*node).description)) {
                    if !id.is_empty() {
                        found.push(AudioDevice { id, name });
                    }
                }
                node = (*node).next;
            }
            if !head.is_null() {
                (self.api.libvlc_audio_output_device_list_release)(head);
            }
            found
        }
    }

    unsafe fn apply_aspect(&self) {
        let ratio = match self.aspect.as_str() {
            "auto" => None,
            "fill" => {
                let mut area = RECT { left: 0, top: 0, right: 0, bottom: 0 };
                (GetClientRect(self.hwnd as _, &mut area) != 0 && area.bottom > 0).then(|| format!("{}:{}", area.right, area.bottom))
            }
            ratio => Some(ratio.to_string()),
        };
        let ratio = ratio.and_then(|r| CString::new(r).ok());
        (self.api.libvlc_video_set_aspect_ratio)(self.player, ratio.as_ref().map_or(std::ptr::null(), |r| r.as_ptr()));
    }

    // libvlc_video_adjust_option_t: 0 enable, 1 contrast, 2 brightness, 3 hue, 4 saturation, 5 gamma
    unsafe fn adjust_values(&self) {
        let [brightness, contrast, saturation, gamma] = self.adjust;
        for (option, value) in [(2, brightness), (1, contrast), (4, saturation), (5, gamma)] {
            (self.api.libvlc_video_set_adjust_float)(self.player, option, value);
        }
    }

    /// An encrypted subtitle is handed over from memory; any other by its path.
    fn load_subtitle(&self, file: &Path) {
        let Some((name, text)) = secret::read_subtitle(&self.film, file) else {
            unsafe { (self.api.libvlc_video_set_subtitle_file)(self.player, c_path(file).as_ptr()) };
            return;
        };
        if let Some(address) = serve::offer(&serve::ending(&name), text).and_then(|a| CString::new(a).ok()) {
            unsafe { (self.api.libvlc_media_player_add_slave)(self.player, 0, address.as_ptr(), 0) };
        }
    }

    unsafe fn apply_delays(&self) {
        (self.api.libvlc_video_set_spu_delay)(self.player, self.delays.0 * 1000);
        (self.api.libvlc_audio_set_delay)(self.player, self.delays.1 * 1000);
    }

    pub fn duration_ms(&self, path: &Path) -> Option<i64> {
        unsafe {
            let (media, source) = source::media(&self._libraries[0], self.instance, path);
            if media.is_null() {
                return None;
            }
            // media read through callbacks counts as not local, and is only parsed when that is asked for too
            (self.api.libvlc_media_parse_with_options)(media, source.is_some() as c_int, 5_000);
            for _ in 0..120 {
                if (self.api.libvlc_media_get_parsed_status)(media) != 0 {
                    break;
                }
                sleep(Duration::from_millis(50));
            }
            let duration = (self.api.libvlc_media_get_duration)(media);
            let done = (self.api.libvlc_media_get_parsed_status)(media) != 0;
            (self.api.libvlc_media_release)(media);
            if !done {
                std::mem::forget(source); // still being read
            }
            (duration > 0).then_some(duration)
        }
    }

    /// (track id, language) of the open media.
    unsafe fn languages(&self) -> Vec<(c_int, String)> {
        let media = (self.api.libvlc_media_player_get_media)(self.player);
        if media.is_null() {
            return Vec::new();
        }
        let mut list: *mut *mut MediaTrack = std::ptr::null_mut();
        let count = (self.api.libvlc_media_tracks_get)(media, &mut list);
        let found = (0..count as usize)
            .filter_map(|i| {
                let track = &**list.add(i);
                text(track.language).map(|language| (track.id, language))
            })
            .collect();
        if count > 0 {
            (self.api.libvlc_media_tracks_release)(list, count);
        }
        (self.api.libvlc_media_release)(media);
        found
    }

    unsafe fn tracks(&self, head: *mut Description) -> Vec<Track> {
        let languages = self.languages();
        let mut tracks = Vec::new();
        let mut node = head as *const Description;
        while !node.is_null() {
            let id = (*node).id;
            if id >= 0 {
                tracks.push(Track {
                    id,
                    label: text((*node).name).unwrap_or_default(),
                    language: languages.iter().find(|(i, _)| *i == id).map(|(_, l)| l.clone()),
                });
            }
            node = (*node).next;
        }
        if !head.is_null() {
            (self.api.libvlc_track_description_list_release)(head);
        }
        tracks
    }
}

impl VlcEngine {
    /// What libVLC is really doing: (volume, subtitle track).
    pub fn heard_and_shown(&self) -> (i32, i32) {
        unsafe { ((self.api.libvlc_audio_get_volume)(self.player), (self.api.libvlc_video_get_spu)(self.player)) }
    }
}

impl Engine for VlcEngine {
    fn open(&mut self, path: &Path, start_ms: i64, subtitles: &[PathBuf]) {
        unsafe {
            (self.api.libvlc_media_player_stop)(self.player);
            serve::clear();
            let (media, source) = source::media(&self._libraries[0], self.instance, path);
            if media.is_null() {
                return;
            }
            if start_ms > 0 {
                let option = CString::new(format!(":start-time={:.3}", start_ms as f64 / 1000.0)).unwrap();
                (self.api.libvlc_media_add_option)(media, option.as_ptr());
            }
            if vioplay_core::playlist::is_audio(path) {
                // a cover inside the file is not a film to draw
                (self.api.libvlc_media_add_option)(media, c":no-video".as_ptr());
            }
            // the adjust filter cannot work on pictures that stay on the graphics card (they come out green or black)
            let hardware = if self.adjust == [1.0; 4] { self.decoding } else { "none" };
            let decoding = CString::new(format!(":avcodec-hw={hardware}")).unwrap();
            (self.api.libvlc_media_add_option)(media, decoding.as_ptr());
            // switched on before the film starts, the picture filter needs no pause
            self.adjusting = self.adjust != [1.0; 4];
            (self.api.libvlc_video_set_adjust_int)(self.player, 0, self.adjusting as c_int);
            if self.adjusting {
                self.adjust_values();
            }
            (self.api.libvlc_media_player_set_media)(self.player, media);
            (self.api.libvlc_media_release)(media);
            (self.api.libvlc_media_player_play)(self.player);
            // only now does the player no longer use the one before
            self.source = source;
        }
        self.film = path.to_path_buf();
        self.subtitles = subtitles.to_vec(); // added once playback has started
        self.just_opened = true;
        self.played = false;
    }

    fn set_paused(&mut self, paused: bool) {
        unsafe { (self.api.libvlc_media_player_set_pause)(self.player, paused as c_int) }
    }

    fn stop(&mut self) {
        unsafe { (self.api.libvlc_media_player_stop)(self.player) }
    }

    fn seek(&mut self, ms: i64) {
        unsafe { (self.api.libvlc_media_player_set_time)(self.player, ms) }
    }

    fn set_volume(&mut self, percent: u8, muted: bool) {
        self.volume = (percent, muted);
        unsafe {
            (self.api.libvlc_audio_set_volume)(self.player, percent as c_int);
            (self.api.libvlc_audio_set_mute)(self.player, muted as c_int);
        }
    }

    fn set_rate(&mut self, rate: f32) {
        self.rate = rate;
        unsafe { (self.api.libvlc_media_player_set_rate)(self.player, rate) };
    }

    fn audio_tracks(&mut self) -> Vec<Track> {
        unsafe {
            let head = (self.api.libvlc_audio_get_track_description)(self.player);
            self.tracks(head)
        }
    }

    fn subtitle_tracks(&mut self) -> Vec<Track> {
        unsafe {
            let head = (self.api.libvlc_video_get_spu_description)(self.player);
            self.tracks(head)
        }
    }

    fn set_audio(&mut self, id: i32) {
        unsafe { (self.api.libvlc_audio_set_track)(self.player, id) };
    }

    fn set_subtitle(&mut self, id: i32) {
        unsafe { (self.api.libvlc_video_set_spu)(self.player, id) };
    }

    fn status(&mut self) -> Status {
        // libvlc_state_t: 0 nothing, 1 opening, 2 buffering, 3 playing, 4 paused, 5 stopped, 6 ended, 7 error
        let state = match unsafe { (self.api.libvlc_media_player_get_state)(self.player) } {
            1 | 2 => State::Opening,
            3 => State::Playing,
            4 => State::Paused,
            6 => State::Ended,
            7 => State::Failed,
            _ => State::Idle,
        };
        if state == State::Playing && std::mem::take(&mut self.just_opened) {
            for file in std::mem::take(&mut self.subtitles) {
                self.load_subtitle(&file);
            }
            // audio output exists only now: apply what was asked before it did
            let ((percent, muted), rate) = (self.volume, self.rate);
            self.set_volume(percent, muted);
            self.set_rate(rate);
            unsafe {
                self.apply_delays();
                self.apply_aspect();
                if self.adjusting {
                    self.adjust_values();
                }
                if let Some(device) = &self.device {
                    (self.api.libvlc_audio_output_device_set)(self.player, std::ptr::null(), device.as_ptr());
                }
            }
        }
        self.played |= state == State::Playing;
        let (time_ms, length_ms) = unsafe {
            (
                (self.api.libvlc_media_player_get_time)(self.player).max(0),
                (self.api.libvlc_media_player_get_length)(self.player).max(0),
            )
        };
        // libVLC calls a file it could not read "ended", not "error"
        let state = if state == State::Ended && !self.played && length_ms == 0 { State::Failed } else { state };
        Status { state, time_ms, length_ms }
    }

    fn set_delays(&mut self, subtitle_ms: i64, audio_ms: i64) {
        self.delays = (subtitle_ms, audio_ms);
        unsafe { self.apply_delays() }
    }

    fn set_aspect(&mut self, aspect: &str) {
        self.aspect = aspect.into();
        unsafe { self.apply_aspect() }
    }

    fn set_adjust(&mut self, adjust: [f32; 4]) -> bool {
        self.adjust = adjust;
        unsafe {
            let state = (self.api.libvlc_media_player_get_state)(self.player);
            if !self.adjusting {
                // `open` switches the filter on: libVLC does not reliably take it up under a running picture, and
                // never with one decoded on the graphics card
                return adjust != [1.0; 4] && (3..=4).contains(&state);
            }
            self.adjust_values();
            if state == 4 {
                // a paused picture is only drawn again after a seek
                let at = (self.api.libvlc_media_player_get_time)(self.player);
                (self.api.libvlc_media_player_set_time)(self.player, at);
            }
        }
        false
    }

    fn set_equalizer(&mut self, preset: Option<(f32, [f32; 10])>) {
        if self.equalizer == preset {
            return;
        }
        self.equalizer = preset;
        unsafe {
            let Some((preamp, bands)) = preset else {
                (self.api.libvlc_media_player_set_equalizer)(self.player, std::ptr::null_mut());
                return;
            };
            let equalizer = (self.api.libvlc_audio_equalizer_new)();
            // libVLC takes 12 dB off whatever goes through its equalizer: 12 here is the sound as it was
            (self.api.libvlc_audio_equalizer_set_preamp)(equalizer, (preamp + 12.0).clamp(-20.0, 20.0));
            for (band, value) in bands.iter().enumerate() {
                (self.api.libvlc_audio_equalizer_set_amp_at_index)(equalizer, *value, band as c_uint);
            }
            (self.api.libvlc_media_player_set_equalizer)(self.player, equalizer);
            (self.api.libvlc_audio_equalizer_release)(equalizer); // the player keeps a copy
        }
    }

    fn chapters(&mut self) -> Vec<i64> {
        unsafe {
            let mut list: *mut *mut Chapter = std::ptr::null_mut();
            let count = (self.api.libvlc_media_player_get_full_chapter_descriptions)(self.player, -1, &mut list);
            if count <= 0 || list.is_null() {
                return Vec::new();
            }
            let found = (0..count as usize).map(|i| (**list.add(i)).time).collect();
            (self.api.libvlc_chapter_descriptions_release)(list, count as c_uint);
            found
        }
    }

    fn add_subtitle(&mut self, file: &Path) {
        unsafe { (self.api.libvlc_video_set_subtitle_file)(self.player, c_path(file).as_ptr()) };
    }
}

impl Drop for VlcEngine {
    fn drop(&mut self) {
        unsafe {
            (self.api.libvlc_media_player_stop)(self.player);
            (self.api.libvlc_media_player_release)(self.player);
            (self.api.libvlc_release)(self.instance);
        }
    }
}

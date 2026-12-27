use libloading::Library;
use std::{ffi::{c_char, c_float, c_int, c_uint, c_void, CStr, CString}, path::{Path, PathBuf}, thread::sleep, time::Duration};
use vioplay_core::{language::Track, player::{Engine, State, Status}};

type P = *mut c_void;

#[repr(C)]
struct Description { id: c_int, name: *const c_char, next: *const Description }

#[repr(C)]
struct MediaTrack {
    codec: u32, fourcc: u32, id: c_int, kind: c_int, profile: c_int, level: c_int,
    details: P, bitrate: c_uint, language: *const c_char, description: *const c_char,
}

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
    libvlc_media_new_path: fn(P, *const c_char) -> P;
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
    libvlc_audio_set_mute: fn(P, c_int);
    libvlc_audio_get_track_description: fn(P) -> *mut Description;
    libvlc_audio_set_track: fn(P, c_int) -> c_int;
    libvlc_video_get_spu_description: fn(P) -> *mut Description;
    libvlc_video_set_spu: fn(P, c_int) -> c_int;
    libvlc_video_set_subtitle_file: fn(P, *const c_char) -> c_int;
    libvlc_track_description_list_release: fn(*mut Description);
}

pub struct VlcEngine {
    api: Api,
    instance: P,
    player: P,
    subtitles: Vec<PathBuf>,
    volume: (u8, bool),
    rate: f32,
    just_opened: bool,
    played: bool,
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
            Ok(VlcEngine { api, instance, player, subtitles: Vec::new(), volume: (100, false), rate: 1.0, just_opened: false, played: false, _libraries: [library, core] })
        }
    }

    pub fn duration_ms(&self, path: &Path) -> Option<i64> {
        unsafe {
            let media = (self.api.libvlc_media_new_path)(self.instance, c_path(path).as_ptr());
            if media.is_null() {
                return None;
            }
            (self.api.libvlc_media_parse_with_options)(media, 0, 5_000);
            for _ in 0..120 {
                if (self.api.libvlc_media_get_parsed_status)(media) != 0 {
                    break;
                }
                sleep(Duration::from_millis(50));
            }
            let duration = (self.api.libvlc_media_get_duration)(media);
            (self.api.libvlc_media_release)(media);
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

impl Engine for VlcEngine {
    fn open(&mut self, path: &Path, start_ms: i64, subtitles: &[PathBuf]) {
        unsafe {
            (self.api.libvlc_media_player_stop)(self.player);
            let media = (self.api.libvlc_media_new_path)(self.instance, c_path(path).as_ptr());
            if media.is_null() {
                return;
            }
            if start_ms > 0 {
                let option = CString::new(format!(":start-time={:.3}", start_ms as f64 / 1000.0)).unwrap();
                (self.api.libvlc_media_add_option)(media, option.as_ptr());
            }
            (self.api.libvlc_media_player_set_media)(self.player, media);
            (self.api.libvlc_media_release)(media);
            (self.api.libvlc_media_player_play)(self.player);
        }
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
                unsafe { (self.api.libvlc_video_set_subtitle_file)(self.player, c_path(&file).as_ptr()) };
            }
            // audio output exists only now: apply what was asked before it did
            let ((percent, muted), rate) = (self.volume, self.rate);
            self.set_volume(percent, muted);
            self.set_rate(rate);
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

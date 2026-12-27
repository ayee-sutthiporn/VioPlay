//! One picture at a time, decoded into memory by a player of its own. The player starts at the wanted time
//! (`:start-time`) rather than seeking: libVLC reports a seek's new time before the picture has changed.

use libloading::Library;
use std::{
    ffi::{c_char, c_int, c_uint, c_void, CString},
    path::Path,
    sync::{atomic::{AtomicBool, Ordering}, Mutex},
    thread::sleep,
    time::{Duration, Instant},
};

type P = *mut c_void;
type Lock = unsafe extern "C" fn(P, *mut P) -> P;
type Display = unsafe extern "C" fn(P, P);
type Setup = unsafe extern "C" fn(*mut P, *mut c_char, *mut c_uint, *mut c_uint, *mut c_uint, *mut c_uint) -> c_uint;

const BOUNDS: (u32, u32) = (320, 180);
const WAIT: Duration = Duration::from_secs(5);

struct Api {
    new: unsafe extern "C" fn(c_int, *const *const c_char) -> P,
    release: unsafe extern "C" fn(P),
    media_new_path: unsafe extern "C" fn(P, *const c_char) -> P,
    media_add_option: unsafe extern "C" fn(P, *const c_char),
    media_release: unsafe extern "C" fn(P),
    player_new: unsafe extern "C" fn(P) -> P,
    player_release: unsafe extern "C" fn(P),
    set_media: unsafe extern "C" fn(P, P),
    play: unsafe extern "C" fn(P) -> c_int,
    stop: unsafe extern "C" fn(P),
    state: unsafe extern "C" fn(P) -> c_int,
    callbacks: unsafe extern "C" fn(P, Lock, Option<Display>, Option<Display>, P),
    format_callbacks: unsafe extern "C" fn(P, Setup, Option<unsafe extern "C" fn(P)>),
}

/// What the decoder writes into.
#[derive(Default)]
struct Frame {
    size: Mutex<(u32, u32, u32)>, // width, height, pitch
    pixels: Mutex<Vec<u8>>,
    shown: AtomicBool,
    taken: Mutex<Option<Vec<u8>>>,
}

unsafe extern "C" fn setup(opaque: *mut P, chroma: *mut c_char, width: *mut c_uint, height: *mut c_uint,
                           pitches: *mut c_uint, lines: *mut c_uint) -> c_uint {
    let frame = &*(*opaque as *const Frame);
    let scale = (BOUNDS.0 as f64 / (*width).max(1) as f64).min(BOUNDS.1 as f64 / (*height).max(1) as f64);
    let w = (((*width as f64 * scale) as u32).max(2)) & !1;
    let h = (((*height as f64 * scale) as u32).max(2)) & !1;
    let pitch = (w * 4).div_ceil(32) * 32;
    let rows = h.div_ceil(32) * 32;
    std::ptr::copy_nonoverlapping(b"RV32".as_ptr() as *const c_char, chroma, 4);
    (*width, *height, *pitches, *lines) = (w, h, pitch, rows);
    if let (Ok(mut size), Ok(mut pixels)) = (frame.size.lock(), frame.pixels.lock()) {
        *size = (w, h, pitch);
        *pixels = vec![0; pitch as usize * rows as usize];
    }
    1
}

unsafe extern "C" fn lock(opaque: P, planes: *mut P) -> P {
    let frame = &*(opaque as *const Frame);
    if let Ok(mut pixels) = frame.pixels.lock() {
        *planes = pixels.as_mut_ptr() as P;
    }
    std::ptr::null_mut()
}

unsafe extern "C" fn display(opaque: P, _: P) {
    let frame = &*(opaque as *const Frame);
    if !frame.shown.swap(true, Ordering::SeqCst) {
        if let (Ok(pixels), Ok(mut taken)) = (frame.pixels.lock(), frame.taken.lock()) {
            *taken = Some(pixels.clone());
        }
    }
}

pub struct Capture {
    api: Api,
    instance: P,
    _libraries: [Library; 2],
}

// libVLC instances may be used from any thread; each call below makes and frees its own player.
unsafe impl Send for Capture {}

impl Capture {
    pub fn new(folder: &Path) -> Result<Self, String> {
        unsafe {
            let core = Library::new(folder.join("libvlccore.dll")).map_err(|e| e.to_string())?;
            let library = Library::new(folder.join("libvlc.dll")).map_err(|e| e.to_string())?;
            macro_rules! symbol {
                ($name:literal) => {
                    *library.get(concat!($name, "\0").as_bytes()).map_err(|e| e.to_string())?
                };
            }
            let api = Api {
                new: symbol!("libvlc_new"),
                release: symbol!("libvlc_release"),
                media_new_path: symbol!("libvlc_media_new_path"),
                media_add_option: symbol!("libvlc_media_add_option"),
                media_release: symbol!("libvlc_media_release"),
                player_new: symbol!("libvlc_media_player_new"),
                player_release: symbol!("libvlc_media_player_release"),
                set_media: symbol!("libvlc_media_player_set_media"),
                play: symbol!("libvlc_media_player_play"),
                stop: symbol!("libvlc_media_player_stop"),
                state: symbol!("libvlc_media_player_get_state"),
                callbacks: symbol!("libvlc_video_set_callbacks"),
                format_callbacks: symbol!("libvlc_video_set_format_callbacks"),
            };
            let args = ["--quiet", "--no-audio", "--no-spu", "--no-sub-autodetect-file"].map(|a| CString::new(a).unwrap());
            let pointers: Vec<*const c_char> = args.iter().map(|a| a.as_ptr()).collect();
            let instance = (api.new)(pointers.len() as c_int, pointers.as_ptr());
            if instance.is_null() {
                return Err("libvlc_new failed".into());
            }
            Ok(Capture { api, instance, _libraries: [library, core] })
        }
    }

    /// A JPEG of the picture at `at_ms`, at most 320x180; None when the file gives none.
    pub fn jpeg(&self, path: &Path, at_ms: i64) -> Option<Vec<u8>> {
        if !path.is_file() {
            return None;
        }
        let name = CString::new(path.to_string_lossy().replace('/', "\\")).ok()?;
        let option = CString::new(format!(":start-time={:.3}", at_ms.max(0) as f64 / 1000.0)).ok()?;
        let frame = Box::new(Frame::default());
        let opaque = &*frame as *const Frame as P;
        unsafe {
            let media = (self.api.media_new_path)(self.instance, name.as_ptr());
            if media.is_null() {
                return None;
            }
            (self.api.media_add_option)(media, option.as_ptr());
            let player = (self.api.player_new)(self.instance);
            (self.api.callbacks)(player, lock, None, Some(display), opaque);
            // the setup callback receives a copy of `opaque` that it may replace
            (self.api.format_callbacks)(player, setup, None);
            (self.api.set_media)(player, media);
            (self.api.media_release)(media);
            (self.api.play)(player);
            let start = Instant::now();
            while !frame.shown.load(Ordering::SeqCst) && start.elapsed() < WAIT {
                if matches!((self.api.state)(player), 6 | 7) {
                    break; // ended or error without a picture
                }
                sleep(Duration::from_millis(5));
            }
            (self.api.stop)(player); // no callback runs after this returns
            (self.api.player_release)(player);
        }
        let pixels = frame.taken.lock().ok()?.take()?;
        let (width, height, pitch) = *frame.size.lock().ok()?;
        let rows: Vec<u8> = pixels.chunks(pitch as usize).take(height as usize).flat_map(|r| r[..width as usize * 4].iter().copied()).collect();
        let mut jpeg = Vec::new();
        jpeg_encoder::Encoder::new(&mut jpeg, 80)
            .encode(&rows, width as u16, height as u16, jpeg_encoder::ColorType::Bgra)
            .ok()?;
        Some(jpeg)
    }
}

impl Drop for Capture {
    fn drop(&mut self) {
        unsafe { (self.api.release)(self.instance) }
    }
}

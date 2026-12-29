//! The room behind the password: films whose names end in `.vpd`. A film put away is encrypted at both ends (see
//! `vault`) under a random name, and its subtitles whole. Films put away earlier were only renamed and still work.

use crate::{
    ai_subtitles, playlist,
    vault::{self, Meta},
};
use chacha20::{
    cipher::{KeyIvInit, StreamCipher},
    XChaCha20,
};
use argon2::{
    password_hash::{rand_core::OsRng, PasswordHash, PasswordHasher, PasswordVerifier, SaltString},
    Argon2,
};
use crypto_box::{PublicKey, SecretKey};
use serde::{Deserialize, Serialize};
use std::{
    collections::HashMap,
    fs,
    io::{self, Write},
    path::{Path, PathBuf},
    sync::{Mutex, MutexGuard},
};

pub const EXTENSION: &str = "vpd";
const SUBTITLE_EXTENSION: &str = "vps";
pub const SHORTEST_PASSWORD: usize = 4;

/// What is known while the room is open; all of it is gone once it is shut.
#[derive(Default)]
struct Opened {
    password: Option<String>,
    keys: HashMap<[u8; vault::SALT], SecretKey>,
    films: HashMap<PathBuf, Meta>,
}

static OPENED: Mutex<Option<Opened>> = Mutex::new(None);

fn opened() -> MutexGuard<'static, Option<Opened>> {
    OPENED.lock().unwrap_or_else(|e| e.into_inner())
}

fn derive(password: &str, salt: &[u8; vault::SALT]) -> Option<SecretKey> {
    let mut key = [0; 32];
    Argon2::default().hash_password_into(password.as_bytes(), salt, &mut key).ok()?;
    Some(SecretKey::from(key))
}

pub fn open_room(password: &str) {
    *opened() = Some(Opened { password: Some(password.to_string()), ..Opened::default() });
}

pub fn shut_room() {
    *opened() = None;
}

/// Tests that open the room take turns: there is only one.
#[cfg(test)]
pub fn one_room() -> MutexGuard<'static, ()> {
    static TURN: Mutex<()> = Mutex::new(());
    TURN.lock().unwrap_or_else(|e| e.into_inner())
}

/// The number a folder of films put away goes by: the same every time for the same place, and no list of likely
/// names can be tried against it without the lock file.
pub fn folder_name(lock: &Lock, place: &str) -> Option<String> {
    let (_, salt) = lock.seal_key()?;
    let mut name = [0; 8];
    Argon2::default().hash_password_into(place.to_lowercase().as_bytes(), &salt, &mut name).ok()?;
    Some(hex(name))
}

/// A name only the room can read back. Sealing it asks for no password.
pub fn seal_name(lock: &Lock, name: &str) -> Option<Vec<u8>> {
    let (public, salt) = lock.seal_key()?;
    let sealed = public.seal(&mut crypto_box::aead::OsRng, name.as_bytes()).ok()?;
    Some([salt.to_vec(), sealed].concat())
}

/// None while the room is shut or its password does not fit.
pub fn open_name(sealed: &[u8]) -> Option<String> {
    let (salt, sealed) = sealed.split_at_checked(vault::SALT)?;
    let salt: [u8; vault::SALT] = salt.try_into().ok()?;
    let mut guard = opened();
    let room = guard.as_mut()?;
    if !room.keys.contains_key(&salt) {
        let key = derive(room.password.as_deref()?, &salt)?;
        room.keys.insert(salt, key);
    }
    String::from_utf8(room.keys.get(&salt)?.unseal(sealed).ok()?).ok()
}

/// What an encrypted film holds, while the room is open and its password fits.
pub fn meta(path: &Path) -> Option<Meta> {
    if !has_extension(path) {
        return None;
    }
    let mut guard = opened();
    let room = guard.as_mut()?;
    if let Some(known) = room.films.get(path) {
        return Some(known.clone());
    }
    let trailer = vault::trailer(path)?;
    if !room.keys.contains_key(&trailer.salt) {
        let key = derive(room.password.as_deref()?, &trailer.salt)?;
        room.keys.insert(trailer.salt, key);
    }
    let meta = trailer.open(room.keys.get(&trailer.salt)?)?;
    room.films.insert(path.to_path_buf(), meta.clone());
    Some(meta)
}

fn forget(path: &Path) {
    if let Some(room) = opened().as_mut() {
        room.films.remove(path);
    }
}

fn has_extension(path: &Path) -> bool {
    path.extension().is_some_and(|e| e.eq_ignore_ascii_case(EXTENSION))
}

/// The name an encrypted film is given: sixteen hex digits.
fn is_random_name(stem: &str) -> bool {
    stem.len() == 16 && stem.bytes().all(|b| b.is_ascii_hexdigit())
}

/// A film put away that still carries its own name: it may or may not be encrypted.
fn is_named(path: &Path) -> bool {
    has_extension(path) && playlist::is_video(&path.with_extension(""))
}

pub fn is_secret(path: &Path) -> bool {
    is_named(path) || (has_extension(path) && path.file_stem().is_some_and(|s| is_random_name(&s.to_string_lossy())))
}

/// The name the film had before it was put away; any other path, or one that cannot be read now, as it is.
pub fn plain(path: &Path) -> PathBuf {
    if let Some(meta) = meta(path) {
        return path.with_file_name(meta.name);
    }
    if is_named(path) { path.with_extension("") } else { path.to_path_buf() }
}

/// What the app's own files call a film: the path, except that a film put away is only a number, so no file names it.
pub fn key(path: &Path) -> String {
    let lower = path.to_string_lossy().to_lowercase();
    if !is_secret(path) {
        return lower;
    }
    format!("secret:{:016x}", hash(&lower))
}

/// FNV-1a: the same on every run, which the standard library's hasher does not promise.
pub fn hash(text: &str) -> u64 {
    text.bytes().fold(0xcbf2_9ce4_8422_2325_u64, |h, b| (h ^ u64::from(b)).wrapping_mul(0x100_0000_01b3))
}

/// The name an encrypted subtitle of `video` had, while the room is open.
pub fn real_name(video: &Path, file: &Path) -> Option<String> {
    let name = file.file_name()?.to_string_lossy().into_owned();
    meta(video)?.subtitles.into_iter().find(|(disk, _)| *disk == name).map(|(_, real)| real)
}

/// The subtitle files of an encrypted film.
pub fn subtitles(video: &Path) -> Option<Vec<PathBuf>> {
    let meta = meta(video)?;
    Some(meta.subtitles.iter().map(|(disk, _)| video.with_file_name(disk)).filter(|p| p.is_file()).collect())
}

const NONCE: usize = 24;

/// Text only this film's key opens, under a nonce of its own: it may be written again and again.
pub fn seal_text(video: &Path, text: &[u8]) -> Option<Vec<u8>> {
    let meta = meta(video)?;
    let nonce: [u8; NONCE] = vault::random();
    let mut data = text.to_vec();
    XChaCha20::new(&meta.key.into(), &nonce.into()).apply_keystream(&mut data);
    Some([nonce.to_vec(), data].concat())
}

pub fn open_text(video: &Path, sealed: &[u8]) -> Option<Vec<u8>> {
    let meta = meta(video)?;
    let (nonce, data) = sealed.split_at_checked(NONCE)?;
    let nonce: [u8; NONCE] = nonce.try_into().ok()?;
    let mut data = data.to_vec();
    XChaCha20::new(&meta.key.into(), &nonce.into()).apply_keystream(&mut data);
    Some(data)
}

/// An encrypted subtitle of `video`: its real name and its text.
pub fn read_subtitle(video: &Path, file: &Path) -> Option<(String, Vec<u8>)> {
    let meta = meta(video)?;
    let name = file.file_name()?.to_string_lossy();
    // one the app made while the film was in the room
    if name.ends_with(ai_subtitles::SEALED) {
        return Some((format!("x.{}", ai_subtitles::MARKER), open_text(video, &fs::read(file).ok()?)?));
    }
    let number = meta.subtitles.iter().position(|(disk, real)| *disk == name && disk != real)?;
    let mut data = fs::read(file).ok()?;
    meta.apply_subtitle(number, &mut data);
    Some((meta.subtitles[number].1.clone(), data))
}

fn exists(path: &Path) -> io::Result<()> {
    if path.try_exists()? {
        return Err(io::ErrorKind::AlreadyExists.into());
    }
    Ok(())
}

/// Never writes over a file that is already there.
fn rename(from: &Path, to: &Path) -> io::Result<()> {
    exists(to)?;
    fs::rename(from, to)
}

fn write_new(path: &Path, data: &[u8]) -> io::Result<()> {
    let mut file = fs::OpenOptions::new().write(true).create_new(true).open(path)?;
    file.write_all(data)?;
    file.sync_all()
}

fn with_extension_added(path: &Path) -> PathBuf {
    let mut name = path.as_os_str().to_os_string();
    name.push(".");
    name.push(EXTENSION);
    PathBuf::from(name)
}

fn hex(bytes: [u8; 8]) -> String {
    bytes.iter().map(|b| format!("{b:02x}")).collect()
}

/// Another film in the folder that goes by the same name would lose the subtitle too.
fn shared(video: &Path) -> bool {
    let title = playlist::title(video).to_lowercase();
    let Some(entries) = video.parent().and_then(|f| fs::read_dir(f).ok()) else { return false };
    entries
        .flatten()
        .map(|e| e.path())
        .any(|p| p != video && (playlist::is_video(&p) || is_secret(&p)) && playlist::title(&p).to_lowercase() == title)
}

/// Encrypts a film and its subtitles under a random name. Takes a film, or one put away that was only renamed.
/// `ai` is the subtitle the app made for this film: it goes in beside the film, encrypted, and leaves the app's folder.
pub fn hide(video: &Path, ai: Option<&Path>, lock: &Lock) -> io::Result<PathBuf> {
    hide_with(video, ai, lock, vault::BLOCK)
}

fn hide_with(video: &Path, ai: Option<&Path>, lock: &Lock, block: u64) -> io::Result<PathBuf> {
    let (public, salt) = lock.seal_key().ok_or(io::ErrorKind::PermissionDenied)?;
    if !playlist::is_video(video) && !is_named(video) {
        return Err(io::ErrorKind::InvalidInput.into());
    }
    let name = plain(video).file_name().ok_or(io::ErrorKind::InvalidInput)?.to_string_lossy().into_owned();
    let ai_name = format!("{}.{}", Path::new(&name).file_stem().unwrap_or_default().to_string_lossy(), crate::ai_subtitles::MARKER);
    if is_named(video) {
        vault::recover(video)?;
    }
    let beside = playlist::subtitles_for(video);
    let keep = shared(video);
    if vault::trailer(video).is_some() {
        let hidden = video.with_file_name(format!("{}.{EXTENSION}", hex(vault::random())));
        rename(video, &hidden)?;
        return Ok(hidden);
    }
    let named = if is_named(video) { video.to_path_buf() } else { with_extension_added(video) };
    if named != video {
        rename(video, &named)?;
    }
    let id = hex(vault::random());
    let mut sources: Vec<(PathBuf, String, bool)> = beside
        .into_iter()
        .map(|file| {
            let real = file.file_name().unwrap_or_default().to_string_lossy().into_owned();
            (file, real, keep)
        })
        .collect();
    // ours leaves the app's folder even when the others are shared with another film
    sources.extend(ai.map(|file| (file.to_path_buf(), ai_name, false)));
    let subtitles = sources
        .iter()
        .enumerate()
        .map(|(n, (_, real, _))| (format!("{id}.{n}.{SUBTITLE_EXTENSION}"), real.clone()))
        .collect();
    let meta = Meta::new(name, subtitles, block);
    let sealed = (|| {
        for (n, ((file, ..), (disk, real))) in sources.iter().zip(&meta.subtitles).enumerate() {
            if disk != real {
                let mut data = fs::read(file)?;
                meta.apply_subtitle(n, &mut data);
                write_new(&named.with_file_name(disk), &data)?;
            }
        }
        vault::seal(&named, &meta, &public, &salt)
    })();
    if let Err(error) = sealed {
        // a change that was written down but not finished stays where the room will find and finish it
        if vault::recover(&named).is_ok() && vault::trailer(&named).is_none() {
            for (disk, _) in &meta.subtitles {
                let _ = fs::remove_file(named.with_file_name(disk));
            }
            if named != video {
                let _ = rename(&named, video);
            }
        }
        return Err(error);
    }
    // one another film uses too stays for it: this film has taken a copy
    for (file, _, keep) in &sources {
        if !keep {
            fs::remove_file(file)?;
        }
    }
    let hidden = named.with_file_name(format!("{id}.{EXTENSION}"));
    rename(&named, &hidden)?;
    Ok(hidden)
}

/// Gives a film back under its own name. An encrypted one needs the room open.
pub fn reveal(video: &Path) -> io::Result<PathBuf> {
    if !is_secret(video) {
        return Err(io::ErrorKind::InvalidInput.into());
    }
    vault::recover(video)?;
    if vault::trailer(video).is_none() {
        if !is_named(video) {
            return Err(io::ErrorKind::InvalidData.into());
        }
        let shown = video.with_extension("");
        rename(video, &shown)?;
        return Ok(shown);
    }
    let meta = meta(video).ok_or(io::ErrorKind::PermissionDenied)?;
    let shown = video.with_file_name(&meta.name);
    exists(&shown)?;
    // back under its own name first: from here on nothing depends on what the encryption remembers
    let named = with_extension_added(&shown);
    if named != video {
        rename(video, &named)?;
    }
    forget(video);
    for (n, (disk, real)) in meta.subtitles.iter().enumerate() {
        let (from, to) = (named.with_file_name(disk), named.with_file_name(real));
        if disk != real && from.is_file() {
            let mut data = fs::read(&from)?;
            meta.apply_subtitle(n, &mut data);
            if fs::read(&to).ok().as_ref() != Some(&data) {
                write_new(&to, &data)?;
            }
        }
    }
    vault::unseal(&named, &meta)?;
    forget(&named);
    rename(&named, &shown)?;
    for (disk, _) in meta.subtitles.iter().filter(|(disk, real)| disk != real) {
        let _ = fs::remove_file(shown.with_file_name(disk));
    }
    Ok(shown)
}

#[derive(Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Lock {
    hash: Option<String>,
    salt: Option<[u8; vault::SALT]>,
    public: Option<[u8; 32]>,
}

impl Lock {
    pub fn is_set(&self) -> bool {
        self.hash.is_some()
    }

    /// False when the password is too short or one is already there.
    pub fn set(&mut self, password: &str) -> bool {
        if self.is_set() || password.chars().count() < SHORTEST_PASSWORD {
            return false;
        }
        let salt = SaltString::generate(&mut OsRng);
        self.hash = Argon2::default().hash_password(password.as_bytes(), &salt).ok().map(|h| h.to_string());
        self.upgrade(password);
        self.is_set()
    }

    /// Adds what encrypting needs, to a lock made before films were encrypted. True when something changed.
    pub fn upgrade(&mut self, password: &str) -> bool {
        if self.public.is_some() || !self.opens(password) {
            return false;
        }
        let salt = vault::random();
        let Some(key) = derive(password, &salt) else { return false };
        self.salt = Some(salt);
        self.public = Some(*key.public_key().as_bytes());
        true
    }

    fn seal_key(&self) -> Option<(PublicKey, [u8; vault::SALT])> {
        Some((PublicKey::from(self.public?), self.salt?))
    }

    /// False until the room has been entered once.
    pub fn can_seal(&self) -> bool {
        self.seal_key().is_some()
    }

    pub fn opens(&self, password: &str) -> bool {
        self.hash
            .as_deref()
            .and_then(|h| PasswordHash::new(h).ok())
            .is_some_and(|h| Argon2::default().verify_password(password.as_bytes(), &h).is_ok())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_a_video_or_a_random_name_with_the_extension_is_secret() {
        for yes in [r"C:\v\a.mkv.VPD", r"C:\v\0123456789abcdef.vpd"] {
            assert!(is_secret(Path::new(yes)), "{yes}");
        }
        for other in [r"C:\v\a.mkv", r"C:\v\a.vpd", r"C:\v\a.txt.vpd", r"C:\v\0123456789abcdef.srt"] {
            assert!(!is_secret(Path::new(other)), "{other}");
        }
        assert_eq!(plain(Path::new(r"C:\v\a.mkv.vpd")), Path::new(r"C:\v\a.mkv"));
        assert_eq!(plain(Path::new(r"C:\v\a.vpd")), Path::new(r"C:\v\a.vpd"));
    }

    // one test for everything that needs the room, which there is only one of
    #[test]
    fn a_film_is_encrypted_with_its_subtitles_and_comes_back_as_it_was() {
        let _turn = one_room();
        let dir = tempfile::tempdir().unwrap();
        let at = |name: &str| dir.path().join(name);
        let film: Vec<u8> = (0..300).map(|i| i as u8).collect();
        fs::write(at("Film.mp4"), &film).unwrap();
        fs::write(at("Film.th.srt"), "words of the film").unwrap();
        fs::write(at("Old.mkv.vpd"), &film).unwrap();
        let mut lock = Lock::default();
        assert!(hide_with(&at("Film.mp4"), None, &lock, 64).is_err());
        assert!(at("Film.mp4").exists());
        assert!(lock.set("open sesame") && lock.can_seal());

        // putting away needs no open room
        let hidden = hide_with(&at("Film.mp4"), None, &lock, 64).unwrap();
        assert!(is_secret(&hidden) && hidden.exists() && !at("Film.mp4").exists() && !at("Film.th.srt").exists());
        let names: Vec<String> = fs::read_dir(dir.path()).unwrap().map(|e| e.unwrap().file_name().to_string_lossy().into_owned()).collect();
        assert!(!names.iter().any(|n| n.contains("Film")), "{names:?}");
        for name in &names {
            assert!(!fs::read(at(name)).unwrap().windows(9).any(|w| w == b"words of " || w == b"Film.th.s"), "{name}");
        }
        assert_eq!(plain(&hidden), hidden);
        assert!(reveal(&hidden).is_err());

        open_room("wrong");
        assert!(meta(&hidden).is_none());
        open_room("open sesame");
        assert_eq!(plain(&hidden), at("Film.mp4"));
        assert_eq!(playlist::title(&hidden), "Film");
        let subtitles = playlist::subtitles_for(&hidden);
        assert_eq!(subtitles.len(), 1);
        assert_eq!(read_subtitle(&hidden, &subtitles[0]).unwrap(), ("Film.th.srt".to_string(), b"words of the film".to_vec()));
        assert_eq!(playlist::videos_beside(&hidden).len(), 2);

        fs::write(at("Film.mp4"), "newer").unwrap();
        assert!(reveal(&hidden).is_err() && hidden.exists());
        fs::remove_file(at("Film.mp4")).unwrap();
        assert_eq!(reveal(&hidden).unwrap(), at("Film.mp4"));
        assert_eq!(fs::read(at("Film.mp4")).unwrap(), film);
        assert_eq!(fs::read_to_string(at("Film.th.srt")).unwrap(), "words of the film");
        assert_eq!(fs::read_dir(dir.path()).unwrap().count(), 3);

        // one put away before there was encryption
        let sealed = hide_with(&at("Old.mkv.vpd"), None, &lock, 64).unwrap();
        assert!(!at("Old.mkv.vpd").exists() && vault::trailer(&sealed).is_some());
        assert_eq!(reveal(&sealed).unwrap(), at("Old.mkv"));
        assert_eq!(fs::read(at("Old.mkv")).unwrap(), film);

        fs::write(at("made.srt"), "machine").unwrap();
        let hidden = hide_with(&at("Film.mp4"), Some(&at("made.srt")), &lock, 64).unwrap();
        let carried = playlist::subtitles_for(&hidden);
        assert_eq!(real_name(&hidden, carried.last().unwrap()).unwrap(), "Film.vioplay-ai.th.srt");
        reveal(&hidden).unwrap();
        assert_eq!(fs::read_to_string(at("Film.vioplay-ai.th.srt")).unwrap(), "machine");

        // subtitles made for a film while it is in the room
        a_subtitle_made_in_the_room(&dir.path().join("made"), &lock);
        shut_room();
    }

    /// Run with the room open.
    fn a_subtitle_made_in_the_room(dir: &Path, lock: &Lock) {
        use crate::{ai_subtitles, subtitle_job::{self, Work}};
        use std::{process::Command, sync::atomic::AtomicBool};
        fs::create_dir_all(dir).unwrap();
        fs::write(dir.join("in.srt"), "1\n00:00:00,100 --> 00:00:00,900\nplain words inside\n\n").unwrap();
        let film = dir.join("Hidden.mkv");
        let done = Command::new("ffmpeg")
            .args(["-v", "error", "-f", "lavfi", "-i", "testsrc=d=1:s=64x64", "-i"]).arg(dir.join("in.srt"))
            .args(["-c:s", "srt"]).arg(&film).status().unwrap();
        assert!(done.success());
        fs::rename(dir.join("in.srt"), dir.join("Hidden.srt")).unwrap();
        let hidden = hide_with(&film, None, lock, 64).unwrap();
        let before = fs::read(&hidden).unwrap();

        let stop = AtomicBool::new(false);
        let found = subtitle_job::sources(Path::new("ffprobe"), &hidden, &stop).unwrap();
        assert_eq!(found.iter().map(|s| s.label.as_str()).collect::<Vec<_>>(), ["ในไฟล์", "Hidden.srt"]);
        let (temp, store) = (dir.join("temp"), dir.join("store"));
        for source in &found {
            let work = Work { ffmpeg: Path::new("ffmpeg"), video: &hidden, source: &source.id, temp: &temp, store: &store, whisper: None };
            let mut asked = String::new();
            let made = subtitle_job::make(&work, &mut |u| { asked = u.into(); Ok(vec![(0, "คำแปลลับ".into())]) }, &mut |_, _, _| {}, &stop).unwrap();
            assert!(asked.contains("plain words inside"));
            let on_disk = fs::read(&made).unwrap();
            assert!(!on_disk.windows(12).any(|w| w == "คำแปลลับ".as_bytes().get(..12).unwrap()));
            assert_eq!(ai_subtitles::existing(&store, &hidden), Some(made.clone()));
            assert!(ai_subtitles::is_ai(&hidden, &made));
            let (name, text) = read_subtitle(&hidden, &made).unwrap();
            assert!(name.ends_with(".th.srt") && String::from_utf8(text).unwrap().contains("คำแปลลับ"));
        }
        assert_eq!(fs::read(&hidden).unwrap(), before, "the film is not touched");
        ai_subtitles::delete(&store, &hidden).unwrap();
        assert!(ai_subtitles::existing(&store, &hidden).is_none());

        // one carried in when the film was put away is replaced by a new one, and can be deleted
        let shown = reveal(&hidden).unwrap();
        fs::write(dir.join("carried.srt"), "carried words").unwrap();
        let hidden = hide_with(&shown, Some(&dir.join("carried.srt")), lock, 64).unwrap();
        let carried = |film: &Path| subtitles(film).unwrap().into_iter().filter(|f| ai_subtitles::is_ai(film, f)).count();
        assert!(carried(&hidden) == 1 && ai_subtitles::exists(&store, &hidden));
        ai_subtitles::save(&store, &hidden, "new").unwrap();
        assert_eq!(carried(&hidden), 0);
        ai_subtitles::delete(&store, &hidden).unwrap();
        assert!(!ai_subtitles::exists(&store, &hidden));
    }

    #[test]
    fn a_film_only_renamed_is_given_back_and_a_subtitle_two_films_share_stays() {
        let dir = tempfile::tempdir().unwrap();
        let at = |name: &str| dir.path().join(name);
        fs::write(at("a.mp4.vpd"), "film").unwrap();
        assert_eq!(reveal(&at("a.mp4.vpd")).unwrap(), at("a.mp4"));
        assert!(reveal(&at("a.mp4")).is_err());
        fs::write(at("a.mkv"), "other").unwrap();
        fs::write(at("a.srt"), "subtitle").unwrap();
        let mut lock = Lock::default();
        assert!(lock.set("1234"));
        hide_with(&at("a.mp4"), None, &lock, 64).unwrap();
        assert_eq!(fs::read_to_string(at("a.srt")).unwrap(), "subtitle");
        let carried = fs::read_dir(dir.path()).unwrap().filter(|e| e.as_ref().unwrap().path().extension().unwrap() == "vps").count();
        assert_eq!(carried, 1, "the film takes a copy of its own");
        assert!(hide_with(&at("a.srt"), None, &lock, 64).is_err());
    }

    #[test]
    fn a_password_is_set_once_and_only_it_opens() {
        let mut lock = Lock::default();
        assert!(!lock.is_set() && !lock.opens("") && !lock.set("abc"));
        assert!(lock.set("รหัสลับ"));
        assert!(lock.is_set() && lock.opens("รหัสลับ") && !lock.opens("รหัสลับ ") && !lock.set("another"));
        let saved = serde_json::to_string(&lock).unwrap();
        assert!(!saved.contains("รหัสลับ"));
        let mut loaded: Lock = serde_json::from_str(&saved).unwrap();
        assert!(loaded.opens("รหัสลับ") && loaded.can_seal() && !loaded.upgrade("รหัสลับ"));
        // a lock from before encryption
        loaded.public = None;
        assert!(!loaded.can_seal() && !loaded.upgrade("wrong") && loaded.upgrade("รหัสลับ") && loaded.can_seal());
    }

    #[test]
    fn an_ai_subtitle_goes_in_encrypted_and_stays_if_that_fails() {
        let dir = tempfile::tempdir().unwrap();
        let at = |name: &str| dir.path().join(name);
        fs::write(at("Film.mp4"), "film").unwrap();
        fs::write(at("made.srt"), "words from the machine").unwrap();
        let mut lock = Lock::default();
        assert!(hide_with(&at("Film.mp4"), Some(&at("made.srt")), &lock, 64).is_err());
        assert!(at("made.srt").exists());
        assert!(lock.set("1234"));
        hide_with(&at("Film.mp4"), Some(&at("made.srt")), &lock, 64).unwrap();
        assert!(!at("made.srt").exists());
        for entry in fs::read_dir(dir.path()).unwrap() {
            let entry = entry.unwrap();
            assert!(!entry.file_name().to_string_lossy().contains("Film"));
            assert!(!fs::read(entry.path()).unwrap().windows(9).any(|w| w == b"words fro"));
        }
    }
}

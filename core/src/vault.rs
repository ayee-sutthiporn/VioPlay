//! Encrypting the two ends of a file in place. Only the first and last `BLOCK` bytes change, so the time does not grow
//! with the film; what lies between stays readable to someone who goes looking for it.
//!
//! An encrypted file is the film at its old length, followed by
//! `[sealed meta][salt 16][sealed length u32][film length u64]["VPD1"]`.
//! The meta (real names, the film's own key) is sealed to the room's public key: putting away needs no password.

use chacha20::{
    cipher::{KeyIvInit, StreamCipher, StreamCipherSeek},
    XChaCha20,
};
use crypto_box::{aead::OsRng, PublicKey, SecretKey};
use password_hash::rand_core::RngCore;
use serde::{Deserialize, Serialize};
use std::{
    fs::{File, OpenOptions},
    io::{self, Read, Seek, SeekFrom, Write},
    path::Path,
    sync::{Mutex, MutexGuard},
};

pub const BLOCK: u64 = 8 << 20;
pub const SALT: usize = 16;
const TAIL_MAGIC: &[u8; 4] = b"VPD1";
const TRAILER_END: u64 = SALT as u64 + 4 + 8 + 4;
const JOURNAL_MAGIC: &[u8; 4] = b"VPDJ";
const MARK: u64 = 8 * 5 + 1 + 4;

/// One change to a film at a time: recovering one that is still being written would throw it away.
static CHANGING: Mutex<()> = Mutex::new(());

fn changing() -> MutexGuard<'static, ()> {
    CHANGING.lock().unwrap_or_else(|e| e.into_inner())
}

#[derive(Clone, Serialize, Deserialize)]
pub struct Meta {
    /// The film's real file name.
    pub name: String,
    /// (name on disk, real name) of each subtitle; the two are equal for one left as it was.
    pub subtitles: Vec<(String, String)>,
    pub key: [u8; 32],
    pub nonce: [u8; 24],
    pub block: u64,
}

impl Meta {
    pub fn new(name: String, subtitles: Vec<(String, String)>, block: u64) -> Meta {
        Meta { name, subtitles, key: random(), nonce: random(), block }
    }

    /// The two stretches that are encrypted, as (start, length).
    fn spans(&self, length: u64) -> [(u64, u64); 2] {
        let head = self.block.min(length);
        let tail = self.block.min(length - head);
        [(0, head), (length - tail, tail)]
    }

    /// Encrypts or decrypts `data`, which begins at `at` in a film of `length` bytes.
    fn apply(&self, data: &mut [u8], at: u64, length: u64) {
        for (start, size) in self.spans(length) {
            let (from, to) = (at.max(start), (at + data.len() as u64).min(start + size));
            if from < to {
                let mut cipher = XChaCha20::new(&self.key.into(), &self.nonce.into());
                cipher.seek(from);
                cipher.apply_keystream(&mut data[(from - at) as usize..(to - at) as usize]);
            }
        }
    }

    /// Whole-file encryption for subtitle number `number`, with a key stream of its own.
    pub fn apply_subtitle(&self, number: usize, data: &mut [u8]) {
        let mut nonce = self.nonce;
        nonce[0] ^= 0x80;
        nonce[1] ^= number as u8;
        XChaCha20::new(&self.key.into(), &nonce.into()).apply_keystream(data);
    }
}

pub fn random<const N: usize>() -> [u8; N] {
    let mut bytes = [0; N];
    OsRng.fill_bytes(&mut bytes);
    bytes
}

pub struct Trailer {
    pub salt: [u8; SALT],
    pub length: u64,
    sealed: Vec<u8>,
}

impl Trailer {
    pub fn open(&self, key: &SecretKey) -> Option<Meta> {
        serde_json::from_slice(&key.unseal(&self.sealed).ok()?).ok()
    }
}

fn read_at(file: &mut File, at: u64, size: u64) -> io::Result<Vec<u8>> {
    let mut data = vec![0; size as usize];
    file.seek(SeekFrom::Start(at))?;
    file.read_exact(&mut data)?;
    Ok(data)
}

fn write_at(file: &mut File, at: u64, data: &[u8]) -> io::Result<()> {
    file.seek(SeekFrom::Start(at))?;
    file.write_all(data)
}

/// None for a file that is not encrypted.
pub fn trailer(path: &Path) -> Option<Trailer> {
    let mut file = File::open(path).ok()?;
    let size = file.metadata().ok()?.len();
    let end = read_at(&mut file, size.checked_sub(TRAILER_END)?, TRAILER_END).ok()?;
    if &end[SALT + 12..] != TAIL_MAGIC {
        return None;
    }
    let sealed = u64::from(u32::from_le_bytes(end[SALT..SALT + 4].try_into().ok()?));
    let length = u64::from_le_bytes(end[SALT + 4..SALT + 12].try_into().ok()?);
    if length.checked_add(sealed)?.checked_add(TRAILER_END)? != size {
        return None;
    }
    Some(Trailer { salt: end[..SALT].try_into().ok()?, length, sealed: read_at(&mut file, length, sealed).ok()? })
}

/// What a change to a film writes: its two ends, what follows it, and how long it is.
struct Change {
    head: Vec<u8>,
    tail: Vec<u8>,
    trailer: Vec<u8>,
    length: u64,
}

struct Mark {
    journal: u64,
    head: u64,
    tail: u64,
    trailer: u64,
    length: u64,
    /// The file's size before the journal was added.
    before: u64,
    ready: bool,
}

impl Mark {
    fn bytes(&self) -> Vec<u8> {
        let mut bytes: Vec<u8> = [self.journal, self.head, self.tail, self.trailer, self.before]
            .iter()
            .flat_map(|n| n.to_le_bytes())
            .collect();
        bytes.push(self.ready as u8);
        bytes.extend_from_slice(JOURNAL_MAGIC);
        bytes
    }

    fn read(file: &mut File) -> io::Result<Option<Mark>> {
        let size = file.metadata()?.len();
        let Some(at) = size.checked_sub(MARK) else { return Ok(None) };
        let bytes = read_at(file, at, MARK)?;
        if &bytes[41..] != JOURNAL_MAGIC {
            return Ok(None);
        }
        let n = |i: usize| u64::from_le_bytes(bytes[i * 8..i * 8 + 8].try_into().expect("eight bytes"));
        Ok(Some(Mark { journal: n(0), head: n(1), tail: n(2), trailer: n(3), before: n(4), length: 0, ready: bytes[40] == 1 }))
    }
}

/// Writes the new ends beside the old ones first, so a change cut short at any point can be finished or forgotten.
fn prepare(file: &mut File, change: &Change) -> io::Result<()> {
    let before = file.metadata()?.len();
    let journal = before.max(change.length + change.trailer.len() as u64);
    let (head, tail, trailer) = (change.head.len() as u64, change.tail.len() as u64, change.trailer.len() as u64);
    // the film's length goes first in the journal
    let mark_at = journal + 8 + head + tail + trailer;
    let mut mark = Mark { journal, head, tail, trailer, length: change.length, before, ready: false };
    write_at(file, mark_at, &mark.bytes())?;
    file.sync_data()?;
    write_at(file, journal, &mark.length.to_le_bytes())?;
    for part in [&change.head, &change.tail, &change.trailer] {
        file.write_all(part)?;
    }
    file.sync_data()?;
    mark.ready = true;
    write_at(file, mark_at, &mark.bytes())?;
    file.sync_data()
}

/// Finishes a change that was cut short, or forgets one that had not been written down in full. Harmless otherwise.
pub fn recover(path: &Path) -> io::Result<()> {
    let _alone = changing();
    finish(path)
}

fn finish(path: &Path) -> io::Result<()> {
    let mut file = File::open(path)?;
    if Mark::read(&mut file)?.is_none() {
        return Ok(());
    }
    let mut file = OpenOptions::new().read(true).write(true).open(path)?;
    let Some(mark) = Mark::read(&mut file)? else { return Ok(()) };
    if !mark.ready {
        file.set_len(mark.before)?;
        return file.sync_all();
    }
    let length = u64::from_le_bytes(read_at(&mut file, mark.journal, 8)?.try_into().expect("eight bytes"));
    let head = read_at(&mut file, mark.journal + 8, mark.head)?;
    let tail = read_at(&mut file, mark.journal + 8 + mark.head, mark.tail)?;
    let trailer = read_at(&mut file, mark.journal + 8 + mark.head + mark.tail, mark.trailer)?;
    write_at(&mut file, 0, &head)?;
    write_at(&mut file, length - mark.tail, &tail)?;
    write_at(&mut file, length, &trailer)?;
    file.sync_data()?;
    file.set_len(length + mark.trailer)?;
    file.sync_all()
}

fn change(path: &Path, meta: &Meta, length: u64, trailer: Vec<u8>) -> io::Result<()> {
    let _alone = changing();
    let mut file = OpenOptions::new().read(true).write(true).open(path)?;
    let [head, tail] = meta.spans(length).map(|(start, size)| -> io::Result<Vec<u8>> {
        let mut data = read_at(&mut file, start, size)?;
        meta.apply(&mut data, start, length);
        Ok(data)
    });
    let (head, tail, before) = (head?, tail?, file.metadata()?.len());
    if let Err(error) = prepare(&mut file, &Change { head, tail, trailer, length }) {
        // nothing of the film has been touched yet: take the half-written journal off again
        let _ = file.set_len(before);
        return Err(error);
    }
    drop(file);
    finish(path)
}

/// Encrypts a film in place.
pub fn seal(path: &Path, meta: &Meta, public: &PublicKey, salt: &[u8; SALT]) -> io::Result<()> {
    recover(path)?;
    if trailer(path).is_some() {
        return Err(io::ErrorKind::AlreadyExists.into());
    }
    let length = std::fs::metadata(path)?.len();
    let sealed = public
        .seal(&mut OsRng, &serde_json::to_vec(meta)?)
        .map_err(|_| io::Error::from(io::ErrorKind::InvalidData))?;
    let mut end = sealed.clone();
    end.extend_from_slice(salt);
    end.extend_from_slice(&(sealed.len() as u32).to_le_bytes());
    end.extend_from_slice(&length.to_le_bytes());
    end.extend_from_slice(TAIL_MAGIC);
    change(path, meta, length, end)
}

/// Gives the film back byte for byte.
pub fn unseal(path: &Path, meta: &Meta) -> io::Result<()> {
    recover(path)?;
    let length = trailer(path).ok_or(io::ErrorKind::InvalidData)?.length;
    change(path, meta, length, Vec::new())
}

/// The film as it was, decrypted while it is read and never written anywhere.
pub struct Reader {
    file: File,
    meta: Meta,
    length: u64,
    at: u64,
}

impl Reader {
    pub fn open(path: &Path, meta: Meta) -> io::Result<Reader> {
        let length = trailer(path).ok_or(io::ErrorKind::InvalidData)?.length;
        Ok(Reader { file: File::open(path)?, meta, length, at: 0 })
    }

    pub fn length(&self) -> u64 {
        self.length
    }
}

impl Read for Reader {
    fn read(&mut self, into: &mut [u8]) -> io::Result<usize> {
        let room = self.length.saturating_sub(self.at).min(into.len() as u64) as usize;
        self.file.seek(SeekFrom::Start(self.at))?;
        let got = self.file.read(&mut into[..room])?;
        self.meta.apply(&mut into[..got], self.at, self.length);
        self.at += got as u64;
        Ok(got)
    }
}

impl Seek for Reader {
    fn seek(&mut self, to: SeekFrom) -> io::Result<u64> {
        let at = match to {
            SeekFrom::Start(at) => Some(at),
            SeekFrom::End(by) => self.length.checked_add_signed(by),
            SeekFrom::Current(by) => self.at.checked_add_signed(by),
        };
        self.at = at.ok_or(io::ErrorKind::InvalidInput)?;
        Ok(self.at)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;

    fn key() -> SecretKey {
        SecretKey::from([7; 32])
    }

    fn film(dir: &Path, size: usize) -> (std::path::PathBuf, Vec<u8>) {
        let path = dir.join("f");
        let data: Vec<u8> = (0..size).map(|i| (i * 31 % 251) as u8).collect();
        fs::write(&path, &data).unwrap();
        (path, data)
    }

    fn sealed(path: &Path) -> Meta {
        let meta = Meta::new("Real Name.mp4".into(), Vec::new(), 64);
        seal(path, &meta, &key().public_key(), &[3; SALT]).unwrap();
        meta
    }

    #[test]
    fn only_the_ends_change_and_everything_comes_back() {
        let dir = tempfile::tempdir().unwrap();
        for size in [0, 1, 64, 100, 128, 129, 1000] {
            let (path, data) = film(dir.path(), size);
            let meta = sealed(&path);
            let disk = fs::read(&path).unwrap();
            if size >= 1 {
                assert_ne!(disk[..size.min(64)], data[..size.min(64)], "{size}");
            }
            if size > 128 {
                assert_eq!(disk[64..size - 64], data[64..size - 64], "{size}");
                assert_ne!(disk[size - 64..size], data[size - 64..], "{size}");
            }
            assert!(!disk.windows(9).any(|w| w == b"Real Name"));
            let trailer = trailer(&path).unwrap();
            assert_eq!((trailer.length, trailer.salt), (size as u64, [3; SALT]));
            assert_eq!(trailer.open(&key()).unwrap().name, "Real Name.mp4");
            assert!(trailer.open(&SecretKey::from([8; 32])).is_none());
            assert!(seal(&path, &meta, &key().public_key(), &[3; SALT]).is_err());

            let mut read = Vec::new();
            Reader::open(&path, meta.clone()).unwrap().read_to_end(&mut read).unwrap();
            assert_eq!(read, data, "{size}");
            unseal(&path, &meta).unwrap();
            assert_eq!(fs::read(&path).unwrap(), data, "{size}");
        }
    }

    #[test]
    fn reading_from_anywhere_gives_the_film() {
        let dir = tempfile::tempdir().unwrap();
        let (path, data) = film(dir.path(), 500);
        let mut reader = Reader::open(&path, {
            sealed(&path)
        })
        .unwrap();
        assert_eq!(reader.length(), 500);
        for (at, size) in [(0, 10), (60, 10), (200, 50), (430, 20), (490, 10)] {
            let mut part = vec![0; size];
            reader.seek(SeekFrom::Start(at)).unwrap();
            reader.read_exact(&mut part).unwrap();
            assert_eq!(part, data[at as usize..at as usize + size], "{at}");
        }
        reader.seek(SeekFrom::Start(500)).unwrap();
        assert_eq!(reader.read(&mut [0; 8]).unwrap(), 0);
    }

    #[test]
    fn a_change_cut_short_is_finished_or_forgotten() {
        let dir = tempfile::tempdir().unwrap();
        let (path, data) = film(dir.path(), 500);
        let meta = sealed(&path);
        let encrypted = fs::read(&path).unwrap();
        // written down in full, then stopped before or while touching the film: opening it again finishes the job
        for spoil in [0, 40] {
            fs::write(&path, &data).unwrap();
            let mut file = OpenOptions::new().read(true).write(true).open(&path).unwrap();
            let head = encrypted[..64].to_vec();
            let tail = encrypted[436..500].to_vec();
            prepare(&mut file, &Change { head, tail, trailer: encrypted[500..].to_vec(), length: 500 }).unwrap();
            write_at(&mut file, 0, &vec![0; spoil]).unwrap();
            drop(file);
            recover(&path).unwrap();
            assert_eq!(fs::read(&path).unwrap(), encrypted, "{spoil}");
        }
        // stopped while still writing it down: the film is left as it was
        fs::write(&path, &data).unwrap();
        let mark = Mark { journal: 700, head: 64, tail: 64, trailer: 10, length: 500, before: 500, ready: false };
        write_at(&mut OpenOptions::new().write(true).open(&path).unwrap(), 846, &mark.bytes()).unwrap();
        recover(&path).unwrap();
        assert_eq!(fs::read(&path).unwrap(), data);
        // and a change that takes the encryption off again survives the same way
        fs::write(&path, &encrypted).unwrap();
        let mut file = OpenOptions::new().read(true).write(true).open(&path).unwrap();
        prepare(&mut file, &Change { head: data[..64].to_vec(), tail: data[436..].to_vec(), trailer: Vec::new(), length: 500 }).unwrap();
        write_at(&mut file, 0, &[0; 30]).unwrap();
        drop(file);
        recover(&path).unwrap();
        assert_eq!(fs::read(&path).unwrap(), data);
        let _ = meta;
    }
}

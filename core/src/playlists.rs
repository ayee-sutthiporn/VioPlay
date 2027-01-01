//! The song lists the listener makes and names, and the song heard last. Only paths are kept: nothing here ever touches
//! a song's file. Songs of the secret room are never written down.

use crate::{playlist, secret};
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};

const LONGEST_NAME: usize = 40;

#[derive(Serialize, Deserialize, Clone, Default)]
#[serde(default)]
pub struct Named {
    pub name: String,
    pub songs: Vec<PathBuf>,
    /// The listener put the songs in this order; otherwise they go by name.
    pub manual: bool,
}

/// A name as it is looked up in a dictionary: Thai writes some vowels before the consonant they are read after.
fn sort_key(song: &Path) -> String {
    let mut name: Vec<char> = playlist::title(song).to_lowercase().chars().collect();
    let mut i = 0;
    while i + 1 < name.len() {
        if ('\u{0e40}'..='\u{0e44}').contains(&name[i]) {
            name.swap(i, i + 1);
            i += 1;
        }
        i += 1;
    }
    name.into_iter().collect()
}

fn by_name(songs: &mut [PathBuf]) {
    songs.sort_by(|a, b| playlist::natural(&sort_key(a), &sort_key(b)));
}

#[derive(Serialize, Deserialize, Clone, Default)]
#[serde(default)]
pub struct Playlists {
    pub lists: Vec<Named>,
    pub last: Option<PathBuf>,
    /// The list the last song was played from; empty for a folder.
    pub from: String,
}

impl Playlists {
    pub fn get(&self, name: &str) -> Option<&Named> {
        self.lists.iter().find(|l| l.name == name)
    }

    fn get_mut(&mut self, name: &str) -> Option<&mut Named> {
        self.lists.iter_mut().find(|l| l.name == name)
    }

    /// The name as it will be kept, when it can be used for a list.
    fn usable(&self, name: &str, instead_of: Option<&str>) -> Result<String, &'static str> {
        let name = name.trim();
        if name.is_empty() || name.chars().count() > LONGEST_NAME {
            return Err("ชื่อเพลย์ลิสต์ต้องมี 1–40 ตัวอักษร");
        }
        let taken = self.lists.iter().any(|l| l.name.eq_ignore_ascii_case(name) && Some(l.name.as_str()) != instead_of);
        (!taken).then(|| name.to_string()).ok_or("มีเพลย์ลิสต์ชื่อนี้แล้ว")
    }

    pub fn create(&mut self, name: &str) -> Result<String, &'static str> {
        let name = self.usable(name, None)?;
        self.lists.push(Named { name: name.clone(), ..Named::default() });
        Ok(name)
    }

    pub fn rename(&mut self, old: &str, new: &str) -> Result<String, &'static str> {
        let new = self.usable(new, Some(old))?;
        if let Some(list) = self.get_mut(old) {
            list.name = new.clone();
            if self.from == old {
                self.from = new.clone();
            }
        }
        Ok(new)
    }

    pub fn delete(&mut self, name: &str) {
        self.lists.retain(|l| l.name != name);
    }

    /// Adds the songs that are not in the list yet, in the order given.
    pub fn add(&mut self, name: &str, songs: &[PathBuf]) {
        let Some(list) = self.get_mut(name) else { return };
        for song in songs.iter().filter(|s| playlist::is_audio(s) && !secret::is_secret(s)) {
            if !list.songs.contains(song) {
                list.songs.push(song.clone());
            }
        }
        if !list.manual {
            by_name(&mut list.songs);
        }
    }

    /// Puts a song at another place in its list; the order is the listener's from then on.
    pub fn move_song(&mut self, name: &str, song: &Path, to: usize) {
        let Some(list) = self.get_mut(name) else { return };
        let Some(from) = list.songs.iter().position(|s| s == song) else { return };
        let moved = list.songs.remove(from);
        list.songs.insert(to.min(list.songs.len()), moved);
        list.manual = true;
    }

    /// Back to the order of the names.
    pub fn sort(&mut self, name: &str) {
        if let Some(list) = self.get_mut(name) {
            list.manual = false;
            by_name(&mut list.songs);
        }
    }

    /// Lists kept before they were sorted are put in order.
    pub fn tidy(&mut self) {
        for list in self.lists.iter_mut().filter(|l| !l.manual) {
            by_name(&mut list.songs);
        }
    }

    pub fn remove(&mut self, name: &str, song: &Path) {
        if let Some(list) = self.get_mut(name) {
            list.songs.retain(|s| s != song);
        }
    }

    /// Writes down the song now heard; true when that changed anything.
    pub fn heard(&mut self, song: &Path, from: &str) -> bool {
        if secret::is_secret(song) || (self.last.as_deref() == Some(song) && self.from == from) {
            return false;
        }
        self.last = Some(song.to_path_buf());
        self.from = from.to_string();
        true
    }

    /// What to play when the listener comes back: the list and song of last time, or else the first list with a song
    /// that is still there. An empty list name means the song's folder.
    pub fn resume(&self, there: impl Fn(&Path) -> bool) -> Option<(String, PathBuf)> {
        if let Some(last) = self.last.as_deref().filter(|s| there(s)) {
            let listed = self.get(&self.from).is_some_and(|l| l.songs.iter().any(|s| s == last));
            return Some((if listed { self.from.clone() } else { String::new() }, last.to_path_buf()));
        }
        self.lists.iter().find_map(|l| l.songs.iter().find(|s| there(s)).map(|s| (l.name.clone(), s.clone())))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn songs(names: &[&str]) -> Vec<PathBuf> {
        names.iter().map(PathBuf::from).collect()
    }

    #[test]
    fn names_are_trimmed_and_never_doubled() {
        let mut all = Playlists::default();
        assert_eq!(all.create("  ขับรถ  ").unwrap(), "ขับรถ");
        all.create("Work").unwrap();
        assert!(all.create("work").is_err());
        assert!(all.create("   ").is_err());
        assert!(all.create(&"x".repeat(41)).is_err());
        assert!(all.rename("Work", "ขับรถ").is_err());
        assert_eq!(all.rename("Work", "WORK").unwrap(), "WORK");
        all.delete("ขับรถ");
        assert_eq!(all.lists.len(), 1);
    }

    #[test]
    fn only_songs_are_added_and_only_once() {
        let mut all = Playlists::default();
        all.create("a").unwrap();
        all.add("a", &songs(&["1.mp3", "film.mp4", "2.flac", "1.mp3"]));
        assert_eq!(all.get("a").unwrap().songs, songs(&["1.mp3", "2.flac"]));
        all.remove("a", Path::new("1.mp3"));
        assert_eq!(all.get("a").unwrap().songs, songs(&["2.flac"]));
    }

    #[test]
    fn songs_go_by_name_until_the_listener_moves_one() {
        let mut all = Playlists::default();
        all.create("a").unwrap();
        all.add("a", &songs(&["x/10.mp3", "y/2.mp3", "z/เก.mp3", "z/ขา.mp3"]));
        assert_eq!(all.get("a").unwrap().songs, songs(&["y/2.mp3", "x/10.mp3", "z/เก.mp3", "z/ขา.mp3"]));
        all.move_song("a", Path::new("z/ขา.mp3"), 0);
        all.add("a", &songs(&["1.mp3"]));
        assert_eq!(all.get("a").unwrap().songs, songs(&["z/ขา.mp3", "y/2.mp3", "x/10.mp3", "z/เก.mp3", "1.mp3"]));
        all.move_song("a", Path::new("z/ขา.mp3"), 99);
        assert_eq!(all.get("a").unwrap().songs.last().unwrap(), Path::new("z/ขา.mp3"));
        all.sort("a");
        assert_eq!(all.get("a").unwrap().songs, songs(&["1.mp3", "y/2.mp3", "x/10.mp3", "z/เก.mp3", "z/ขา.mp3"]));
    }

    #[test]
    fn coming_back_goes_on_with_the_last_song_or_a_list() {
        let mut all = Playlists::default();
        assert!(all.resume(|_| true).is_none());
        all.create("a").unwrap();
        all.add("a", &songs(&["1.mp3", "2.mp3"]));
        assert_eq!(all.resume(|_| true).unwrap(), ("a".into(), "1.mp3".into()));
        assert!(all.heard(Path::new("2.mp3"), "a"));
        assert!(!all.heard(Path::new("2.mp3"), "a"));
        assert_eq!(all.resume(|_| true).unwrap(), ("a".into(), "2.mp3".into()));
        // taken out of the list, it is played from its folder
        all.remove("a", Path::new("2.mp3"));
        assert_eq!(all.resume(|_| true).unwrap(), (String::new(), "2.mp3".into()));
        // gone from the disk, the list's first song that is there
        assert_eq!(all.resume(|s| s != Path::new("2.mp3")).unwrap(), ("a".into(), "1.mp3".into()));
    }
}

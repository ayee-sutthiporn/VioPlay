//! Where a card's picture is kept. The name changes with the file, so an old picture is never shown for a new film.

use std::{
    collections::hash_map::DefaultHasher,
    fs,
    hash::{Hash, Hasher},
    path::{Path, PathBuf},
    time::UNIX_EPOCH,
};

pub fn cached(folder: &Path, video: &Path, at_ms: i64) -> Option<PathBuf> {
    let data = fs::metadata(video).ok()?;
    let modified = data.modified().ok()?.duration_since(UNIX_EPOCH).ok()?.as_secs();
    let mut hash = DefaultHasher::new();
    (video.to_string_lossy().to_lowercase(), data.len(), modified, at_ms).hash(&mut hash);
    Some(folder.join(format!("{:016x}.jpg", hash.finish())))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_changed_file_or_another_time_gets_another_name() {
        let dir = tempfile::tempdir().unwrap();
        let film = dir.path().join("a.mp4");
        std::fs::write(&film, "1").unwrap();
        let cache = dir.path().join("cache");
        let first = cached(&cache, &film, 1_000).unwrap();
        assert_eq!(cached(&cache, &film, 1_000).unwrap(), first);
        assert_ne!(cached(&cache, &film, 2_000).unwrap(), first);
        std::fs::write(&film, "1234").unwrap();
        assert_ne!(cached(&cache, &film, 1_000).unwrap(), first);
        assert!(cached(&cache, &dir.path().join("gone.mp4"), 0).is_none());
    }
}

//! Subtitles the app made, kept in its own folder.

use crate::secret;
use std::{fs, io, path::{Path, PathBuf}};

pub const MARKER: &str = "vioplay-ai.th.srt";

pub fn file(store: &Path, video: &Path, size: u64) -> PathBuf {
    store.join(format!("{:016x}-{size}.{MARKER}", secret::hash(&video.to_string_lossy().to_lowercase())))
}

fn now(store: &Path, video: &Path) -> io::Result<PathBuf> {
    Ok(file(store, video, fs::metadata(video)?.len()))
}

pub fn existing(store: &Path, video: &Path) -> Option<PathBuf> {
    now(store, video).ok().filter(|p| p.is_file())
}

pub fn save(store: &Path, video: &Path, text: &str) -> io::Result<PathBuf> {
    let target = now(store, video)?;
    fs::create_dir_all(store)?;
    let temporary = target.with_extension("tmp");
    fs::write(&temporary, text)?;
    fs::rename(&temporary, &target)?;
    Ok(target)
}

pub fn delete(store: &Path, video: &Path) -> io::Result<()> {
    match existing(store, video) {
        Some(found) => fs::remove_file(found),
        None => Ok(()),
    }
}

/// An encrypted subtitle is known by the name it had.
pub fn is_ai(video: &Path, subtitle: &Path) -> bool {
    let name = secret::real_name(video, subtitle).or_else(|| subtitle.file_name().map(|n| n.to_string_lossy().into_owned()));
    name.is_some_and(|n| n.ends_with(MARKER))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn kept_by_path_and_size_without_the_title() {
        let dir = tempfile::tempdir().unwrap();
        let (store, film) = (dir.path().join("subtitles"), dir.path().join("Film.mp4"));
        std::fs::write(&film, "1234").unwrap();
        assert!(existing(&store, &film).is_none());
        let saved = save(&store, &film, "one").unwrap();
        assert!(!saved.to_string_lossy().to_lowercase().contains("film"));
        assert_eq!(save(&store, &film, "two").unwrap(), saved);
        assert_eq!(std::fs::read_to_string(existing(&store, &film).unwrap()).unwrap(), "two");
        assert!(is_ai(&film, &saved) && !is_ai(&film, &dir.path().join("Film.th.srt")));
        std::fs::write(&film, "another film").unwrap();
        assert!(existing(&store, &film).is_none());
    }
}

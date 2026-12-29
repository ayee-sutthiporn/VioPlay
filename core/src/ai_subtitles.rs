//! Subtitles the app made, kept in its own folder.

use crate::secret;
use std::{fs, io, path::{Path, PathBuf}};

pub const MARKER: &str = "vioplay-ai.th.srt";
/// One made for a film in the secret room: encrypted with the film's own key.
pub const SEALED: &str = "vioplay-ai.vps";

pub fn file(store: &Path, video: &Path, size: u64) -> PathBuf {
    let kind = if secret::is_secret(video) { SEALED } else { MARKER };
    store.join(format!("{:016x}-{size}.{kind}", secret::hash(&video.to_string_lossy().to_lowercase())))
}

fn now(store: &Path, video: &Path) -> io::Result<PathBuf> {
    Ok(file(store, video, fs::metadata(video)?.len()))
}

pub fn existing(store: &Path, video: &Path) -> Option<PathBuf> {
    now(store, video).ok().filter(|p| p.is_file())
}

/// The film is somewhere else now: what was made for it follows.
pub fn moved(store: &Path, from: &Path, to: &Path) -> io::Result<()> {
    let size = fs::metadata(to)?.len();
    let old = file(store, from, size);
    if old.is_file() {
        fs::rename(old, file(store, to, size))?;
    }
    Ok(())
}

/// The ones that went in beside a film when it was put away.
fn carried(video: &Path) -> Vec<PathBuf> {
    secret::subtitles(video).unwrap_or_default().into_iter().filter(|f| is_ai(video, f)).collect()
}

/// There is one to delete, wherever it is kept.
pub fn exists(store: &Path, video: &Path) -> bool {
    existing(store, video).is_some() || !carried(video).is_empty()
}

/// The text of the one in the app's folder.
pub fn text(store: &Path, video: &Path) -> Option<String> {
    let data = fs::read(existing(store, video)?).ok()?;
    let data = if secret::is_secret(video) { secret::open_text(video, &data)? } else { data };
    String::from_utf8(data).ok()
}

/// For a film in the secret room this needs the room open, and leaves nothing readable.
pub fn save(store: &Path, video: &Path, text: &str) -> io::Result<PathBuf> {
    let target = now(store, video)?;
    let data = if secret::is_secret(video) {
        secret::seal_text(video, text.as_bytes()).ok_or(io::ErrorKind::PermissionDenied)?
    } else {
        text.as_bytes().to_vec()
    };
    fs::create_dir_all(store)?;
    let temporary = target.with_extension("tmp");
    fs::write(&temporary, data)?;
    fs::rename(&temporary, &target)?;
    // the new one replaces whatever came in with the film
    for old in carried(video) {
        fs::remove_file(old)?;
    }
    Ok(target)
}

pub fn delete(store: &Path, video: &Path) -> io::Result<()> {
    for found in existing(store, video).into_iter().chain(carried(video)) {
        fs::remove_file(found)?;
    }
    Ok(())
}

/// An encrypted subtitle is known by the name it had.
pub fn is_ai(video: &Path, subtitle: &Path) -> bool {
    let name = secret::real_name(video, subtitle).or_else(|| subtitle.file_name().map(|n| n.to_string_lossy().into_owned()));
    name.is_some_and(|n| n.ends_with(MARKER) || n.ends_with(SEALED))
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
        save(&store, &film, "three").unwrap();
        let elsewhere = dir.path().join("Moved.mp4");
        std::fs::rename(&film, &elsewhere).unwrap();
        moved(&store, &film, &elsewhere).unwrap();
        assert_eq!(text(&store, &elsewhere).unwrap(), "three");
    }
}

//! Which files go when a film is deleted.

use crate::playlist;
use std::path::{Path, PathBuf};

/// The film and the subtitles that carry its name. Those another film could use stay.
pub fn with_film(video: &Path) -> Vec<PathBuf> {
    let name = playlist::title(video).to_lowercase();
    // Film.mp4 and Film.mkv share Film.srt
    let shared = playlist::videos_beside(video)
        .iter()
        .any(|other| other != video && playlist::title(other).to_lowercase() == name);
    let mut files = vec![video.to_path_buf()];
    if !shared {
        files.extend(playlist::subtitles_for(video));
    }
    files
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;

    fn names(paths: &[PathBuf]) -> Vec<String> {
        paths.iter().map(|p| p.file_name().unwrap().to_string_lossy().into_owned()).collect()
    }

    #[test]
    fn takes_its_own_subtitles_and_no_one_elses() {
        let dir = tempfile::tempdir().unwrap();
        for name in ["Show.E1.mp4", "Show.E1.5.mp4", "Show.E1.srt", "Show.E1.th.ass", "Show.E1.5.srt", "other.srt", "Show.E1.nfo"] {
            fs::write(dir.path().join(name), b"x").unwrap();
        }
        assert_eq!(names(&with_film(&dir.path().join("Show.E1.mp4"))), ["Show.E1.mp4", "Show.E1.srt", "Show.E1.th.ass"]);
    }

    #[test]
    fn subtitles_stay_while_a_film_of_the_same_name_does() {
        let dir = tempfile::tempdir().unwrap();
        for name in ["Film.mp4", "Film.mkv", "Film.srt"] {
            fs::write(dir.path().join(name), b"x").unwrap();
        }
        assert_eq!(names(&with_film(&dir.path().join("Film.mp4"))), ["Film.mp4"]);
    }
}

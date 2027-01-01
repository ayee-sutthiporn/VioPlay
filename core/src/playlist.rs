use crate::secret;
use std::{cmp::Ordering, fs, path::{Path, PathBuf}};

fn extension_in(path: &Path, allowed: &[&str]) -> bool {
    path.extension().and_then(|e| e.to_str()).is_some_and(|e| allowed.iter().any(|a| e.eq_ignore_ascii_case(a)))
}

pub fn is_subtitle(path: &Path) -> bool {
    path.extension().is_some_and(|e| ["srt", "ass"].iter().any(|x| e.eq_ignore_ascii_case(x)))
}

pub fn is_video(path: &Path) -> bool {
    extension_in(path, &["mp4", "mkv", "avi", "mov"])
}

pub const AUDIO: [&str; 8] = ["mp3", "flac", "m4a", "aac", "wav", "ogg", "opus", "wma"];

pub fn is_audio(path: &Path) -> bool {
    extension_in(path, &AUDIO)
}

/// What the viewer reads for a file.
pub fn title(path: &Path) -> String {
    secret::plain(path).file_stem().map(|s| s.to_string_lossy().into_owned()).unwrap_or_default()
}

fn stem(path: &Path) -> String {
    title(path).to_lowercase()
}

/// Digits compare as numbers, so E2 comes before E10.
pub(crate) fn natural(a: &str, b: &str) -> Ordering {
    let (mut a, mut b) = (a.chars().peekable(), b.chars().peekable());
    loop {
        match (a.peek().copied(), b.peek().copied()) {
            (None, None) => return Ordering::Equal,
            (None, _) => return Ordering::Less,
            (_, None) => return Ordering::Greater,
            (Some(x), Some(y)) if x.is_ascii_digit() && y.is_ascii_digit() => {
                let take = |it: &mut std::iter::Peekable<std::str::Chars>| {
                    let mut n = String::new();
                    while let Some(c) = it.peek().copied().filter(char::is_ascii_digit) {
                        n.push(c);
                        it.next();
                    }
                    n.trim_start_matches('0').to_string()
                };
                let (m, n) = (take(&mut a), take(&mut b));
                match m.len().cmp(&n.len()).then_with(|| m.cmp(&n)) {
                    Ordering::Equal => {}
                    other => return other,
                }
            }
            (Some(x), Some(y)) => match x.to_lowercase().cmp(y.to_lowercase()) {
                Ordering::Equal => {
                    a.next();
                    b.next();
                }
                other => return other,
            },
        }
    }
}

fn files_beside(video: &Path) -> Vec<PathBuf> {
    let Some(folder) = video.parent() else { return Vec::new() };
    let Ok(entries) = fs::read_dir(folder) else { return Vec::new() };
    let mut files: Vec<PathBuf> = entries.flatten().map(|e| e.path()).filter(|p| p.is_file()).collect();
    files.sort_by(|a, b| natural(&a.to_string_lossy(), &b.to_string_lossy()));
    files
}

/// Episodes by season and number first, everything else by name.
pub fn episode_order(a: &Path, b: &Path) -> Ordering {
    let key = |p: &Path| crate::episode::number(&stem(p)).map_or((1, 0, 0), |(season, episode)| (0, season, episode));
    key(a).cmp(&key(b)).then_with(|| natural(&a.to_string_lossy(), &b.to_string_lossy()))
}

pub fn videos_beside(video: &Path) -> Vec<PathBuf> {
    // films put away list each other, and are never listed with the rest
    // and songs list the songs of their folder
    let same_room = if secret::is_secret(video) { secret::is_secret } else if is_audio(video) { is_audio } else { is_video };
    let mut videos: Vec<PathBuf> = files_beside(video).into_iter().filter(|p| same_room(p)).collect();
    videos.sort_by(|a, b| episode_order(a, b));
    videos
}

pub fn subtitles_for(video: &Path) -> Vec<PathBuf> {
    if let Some(own) = secret::subtitles(video) {
        return own;
    }
    let files = files_beside(video);
    let name = stem(video);
    let fits = |subtitle: &str, video: &str| subtitle == video || subtitle.starts_with(&format!("{video}."));
    let videos: Vec<String> = files.iter().filter(|p| is_video(p) || secret::is_secret(p)).map(|p| stem(p)).collect();
    files
        .into_iter()
        .filter(|p| extension_in(p, &["srt", "ass"]))
        .filter(|p| {
            let s = stem(p);
            fits(&s, &name) && !videos.iter().any(|v| v.len() > name.len() && fits(&s, v))
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;

    #[test]
    fn songs_list_the_songs_of_the_folder_and_films_leave_them_out() {
        let dir = tempfile::tempdir().unwrap();
        for name in ["2 b.MP3", "10 c.flac", "1 a.opus", "film.mp4", "cover.jpg"] {
            fs::write(dir.path().join(name), b"x").unwrap();
        }
        assert_eq!(names(&videos_beside(&dir.path().join("2 b.MP3"))), ["1 a.opus", "2 b.MP3", "10 c.flac"]);
        assert_eq!(names(&videos_beside(&dir.path().join("film.mp4"))), ["film.mp4"]);
    }

    fn names(paths: &[PathBuf]) -> Vec<String> {
        paths.iter().map(|p| p.file_name().unwrap().to_string_lossy().into_owned()).collect()
    }

    #[test]
    fn lists_the_videos_of_the_folder_in_natural_order() {
        let dir = tempfile::tempdir().unwrap();
        for name in ["E10.mp4", "E2.MKV", "E1.mp4", "notes.txt"] {
            fs::write(dir.path().join(name), b"x").unwrap();
        }
        assert_eq!(names(&videos_beside(&dir.path().join("E2.MKV"))), ["E1.mp4", "E2.MKV", "E10.mp4"]);
    }

    #[test]
    fn a_subtitle_belongs_to_the_longest_video_name_it_fits() {
        let dir = tempfile::tempdir().unwrap();
        for name in ["Show.E1.mp4", "Show.E1.5.mp4", "Show.E1.srt", "Show.E1.th.ass", "Show.E1.5.srt"] {
            fs::write(dir.path().join(name), b"x").unwrap();
        }
        assert_eq!(names(&subtitles_for(&dir.path().join("Show.E1.mp4"))), ["Show.E1.srt", "Show.E1.th.ass"]);
    }

    #[test]
    fn a_film_put_away_keeps_its_subtitles_and_only_lists_others_put_away() {
        let dir = tempfile::tempdir().unwrap();
        for name in ["Show.E1.mp4.vpd", "Show.E2.mp4.vpd", "Plain.mp4", "Show.E1.srt", "Show.E1.th.ass", "Show.E2.srt"] {
            fs::write(dir.path().join(name), b"x").unwrap();
        }
        let first = dir.path().join("Show.E1.mp4.vpd");
        assert_eq!(names(&subtitles_for(&first)), ["Show.E1.srt", "Show.E1.th.ass"]);
        assert_eq!(names(&videos_beside(&first)), ["Show.E1.mp4.vpd", "Show.E2.mp4.vpd"]);
        assert_eq!(names(&videos_beside(&dir.path().join("Plain.mp4"))), ["Plain.mp4"]);
        assert_eq!(title(&first), "Show.E1");
    }

    #[test]
    fn episodes_come_in_episode_order_even_when_the_names_do_not() {
        let dir = tempfile::tempdir().unwrap();
        for name in ["Show EP02.mp4", "Show Episode 1.mp4", "Extra.mp4"] {
            std::fs::write(dir.path().join(name), "").unwrap();
        }
        let found: Vec<String> = videos_beside(&dir.path().join("Extra.mp4"))
            .iter().map(|p| p.file_name().unwrap().to_string_lossy().into_owned()).collect();
        assert_eq!(found, ["Show Episode 1.mp4", "Show EP02.mp4", "Extra.mp4"]);
    }
}

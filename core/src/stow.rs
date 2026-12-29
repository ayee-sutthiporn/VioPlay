//! Where films put away are kept: a hidden folder under the main folder that repeats its layout, so that a film taken
//! out goes back where it was without anything having to remember it.

use crate::{playlist, secret};
use std::{fs, io, path::{Path, PathBuf}};

pub const FOLDER: &str = "_vault";

/// The place the film would have had if it had never been moved into the hidden folder.
pub fn original(root: &Path, film: &Path) -> PathBuf {
    film.strip_prefix(root.join(FOLDER)).map_or_else(|_| film.to_path_buf(), |rest| root.join(rest))
}

/// Moves a film put away, and its subtitles, into the hidden folder. One outside the main folder stays.
pub fn into(root: &Path, film: &Path) -> io::Result<PathBuf> {
    let vault = root.join(FOLDER);
    let Ok(rest) = film.strip_prefix(root) else { return Ok(film.to_path_buf()) };
    if film.starts_with(&vault) {
        return Ok(film.to_path_buf());
    }
    if !vault.is_dir() {
        fs::create_dir(&vault)?;
        conceal(&vault)?;
    }
    carry(film, &vault.join(rest))
}

/// Moves it back to where it was, still put away.
pub fn out(root: &Path, film: &Path) -> io::Result<PathBuf> {
    let vault = root.join(FOLDER);
    if !film.starts_with(&vault) {
        return Ok(film.to_path_buf());
    }
    let shown = carry(film, &original(root, film))?;
    // only an empty folder can be removed this way
    let mut folder = film.parent();
    while let Some(empty) = folder.filter(|f| *f != vault && fs::remove_dir(f).is_ok()) {
        folder = empty.parent();
    }
    Ok(shown)
}

/// What belongs to the film and must go where it goes.
fn companions(film: &Path) -> Vec<PathBuf> {
    let Some(folder) = film.parent() else { return Vec::new() };
    let prefix = format!("{}.", film.file_stem().unwrap_or_default().to_string_lossy());
    let mut found: Vec<PathBuf> = fs::read_dir(folder)
        .into_iter()
        .flatten()
        .flatten()
        .map(|e| e.path())
        .filter(|p| {
            let name = p.file_name().unwrap_or_default().to_string_lossy().into_owned();
            name.starts_with(&prefix) && name.ends_with(".vps")
        })
        .collect();
    match secret::subtitles(film) {
        // the room is open: the film says which files are its own
        Some(own) => found.extend(own),
        // one only renamed still has its subtitles lying beside it in the clear
        None if film.with_extension("").extension().is_some() => {
            let others: Vec<String> = fs::read_dir(folder)
                .into_iter()
                .flatten()
                .flatten()
                .map(|e| e.path())
                .filter(|p| p != film && (playlist::is_video(p) || secret::is_secret(p)))
                .map(|p| playlist::title(&p).to_lowercase())
                .collect();
            if !others.contains(&playlist::title(film).to_lowercase()) {
                found.extend(playlist::subtitles_for(film));
            }
        }
        None => {}
    }
    found.sort();
    found.dedup();
    found
}

/// Moves the film with what belongs to it: all of it, or nothing.
fn carry(film: &Path, to: &Path) -> io::Result<PathBuf> {
    let folder = to.parent().ok_or(io::ErrorKind::InvalidInput)?;
    let mut moves: Vec<(PathBuf, PathBuf)> =
        companions(film).into_iter().filter_map(|from| Some((from.clone(), folder.join(from.file_name()?)))).collect();
    moves.push((film.to_path_buf(), to.to_path_buf()));
    for (_, target) in &moves {
        if target.try_exists()? {
            return Err(io::ErrorKind::AlreadyExists.into());
        }
    }
    fs::create_dir_all(folder)?;
    for (done, (from, target)) in moves.iter().enumerate() {
        if let Err(error) = fs::rename(from, target) {
            for (from, target) in &moves[..done] {
                let _ = fs::rename(target, from);
            }
            return Err(error);
        }
    }
    Ok(to.to_path_buf())
}

#[cfg(windows)]
fn conceal(folder: &Path) -> io::Result<()> {
    use std::os::windows::{ffi::OsStrExt, fs::MetadataExt};
    use windows_sys::Win32::Storage::FileSystem::{SetFileAttributesW, FILE_ATTRIBUTE_HIDDEN};
    let attributes = fs::metadata(folder)?.file_attributes() | FILE_ATTRIBUTE_HIDDEN;
    let path: Vec<u16> = folder.as_os_str().encode_wide().chain([0]).collect();
    // SAFETY: the path is a NUL-terminated string that outlives the call
    match unsafe { SetFileAttributesW(path.as_ptr(), attributes) } {
        0 => Err(io::Error::last_os_error()),
        _ => Ok(()),
    }
}

#[cfg(not(windows))]
fn conceal(_: &Path) -> io::Result<()> {
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn lock() -> secret::Lock {
        let mut lock = secret::Lock::default();
        assert!(lock.set("stow tests"));
        lock
    }

    fn names(folder: &Path) -> Vec<String> {
        let mut found: Vec<String> = fs::read_dir(folder).map(|d| d.map(|e| e.unwrap().file_name().to_string_lossy().into_owned()).collect()).unwrap_or_default();
        found.sort();
        found
    }

    #[test]
    fn a_film_goes_into_the_hidden_folder_with_its_subtitles_and_comes_back() {
        let dir = tempfile::tempdir().unwrap();
        let (root, show) = (dir.path(), dir.path().join("Show"));
        fs::create_dir(&show).unwrap();
        fs::write(show.join("EP01.mp4"), "film").unwrap();
        fs::write(show.join("EP01.th.srt"), "words").unwrap();
        fs::write(show.join("EP02.mp4"), "other").unwrap();
        let hidden = secret::hide(&show.join("EP01.mp4"), None, &lock()).unwrap();

        let stowed = into(root, &hidden).unwrap();
        let kept = root.join(FOLDER).join("Show");
        assert_eq!(stowed, kept.join(hidden.file_name().unwrap()));
        assert_eq!(names(&show), ["EP02.mp4"]);
        assert_eq!(names(&kept).len(), 2, "{:?}", names(&kept));
        assert_eq!(original(root, &stowed), hidden);
        assert_eq!(into(root, &stowed).unwrap(), stowed, "already there");
        #[cfg(windows)]
        {
            use std::os::windows::fs::MetadataExt;
            assert!(fs::metadata(root.join(FOLDER)).unwrap().file_attributes() & 2 != 0, "hidden");
        }

        assert_eq!(out(root, &stowed).unwrap(), hidden);
        assert_eq!(names(&show).len(), 3);
        assert!(names(&root.join(FOLDER)).is_empty(), "emptied folders go away");
        assert_eq!(out(root, &hidden).unwrap(), hidden, "not in there");
    }

    #[test]
    fn nothing_is_written_over_and_nothing_is_left_half_moved() {
        let dir = tempfile::tempdir().unwrap();
        let root = dir.path();
        fs::write(root.join("a.mp4.vpd"), "film").unwrap();
        fs::write(root.join("a.srt"), "words").unwrap();
        fs::create_dir_all(root.join(FOLDER)).unwrap();
        fs::write(root.join(FOLDER).join("a.srt"), "someone else's").unwrap();
        assert!(into(root, &root.join("a.mp4.vpd")).is_err());
        assert!(root.join("a.mp4.vpd").exists() && root.join("a.srt").exists());
        assert_eq!(fs::read_to_string(root.join(FOLDER).join("a.srt")).unwrap(), "someone else's");
    }

    #[test]
    fn a_film_only_renamed_takes_the_subtitles_no_other_film_uses() {
        let dir = tempfile::tempdir().unwrap();
        let root = dir.path();
        for name in ["a.mp4.vpd", "a.srt", "b.mp4.vpd", "b.mkv", "b.srt"] {
            fs::write(root.join(name), "x").unwrap();
        }
        into(root, &root.join("a.mp4.vpd")).unwrap();
        into(root, &root.join("b.mp4.vpd")).unwrap();
        assert_eq!(names(&root.join(FOLDER)), ["a.mp4.vpd", "a.srt", "b.mp4.vpd"]);
        assert!(root.join("b.srt").exists());
    }

    #[test]
    fn a_film_outside_the_main_folder_stays() {
        let (dir, other) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
        let film = other.path().join("a.mp4.vpd");
        fs::write(&film, "x").unwrap();
        assert_eq!(into(dir.path(), &film).unwrap(), film);
        assert!(film.exists() && !dir.path().join(FOLDER).exists());
    }
}

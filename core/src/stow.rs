//! Where films put away are kept: a hidden folder under the main folder that repeats its layout, so that a film taken
//! out goes back where it was without anything having to remember it. The folders in there go by numbers; each holds
//! its real name, sealed so that only the open room can read it.

use crate::{playlist, secret};
use std::{
    fs, io,
    path::{Component, Path, PathBuf},
    sync::{Mutex, MutexGuard},
};

pub const FOLDER: &str = "_vault";

/// The file in a numbered folder that holds its real name.
const NAME: &str = "_name";

/// One change to the hidden folder at a time.
static CHANGING: Mutex<()> = Mutex::new(());

fn changing() -> MutexGuard<'static, ()> {
    CHANGING.lock().unwrap_or_else(|e| e.into_inner())
}

fn numbered(folder: &Path) -> bool {
    let name = folder.file_name().unwrap_or_default().to_string_lossy();
    name.len() == 16 && name.bytes().all(|b| b.is_ascii_hexdigit()) && folder.join(NAME).is_file()
}

/// Where a film in the hidden folder came from; None when a folder's name cannot be read now.
fn real(root: &Path, film: &Path) -> Option<PathBuf> {
    let vault = root.join(FOLDER);
    let Ok(rest) = film.strip_prefix(&vault) else { return Some(film.to_path_buf()) };
    let (mut disk, mut shown) = (vault, root.to_path_buf());
    for part in rest.parent()?.components() {
        disk.push(part);
        if !numbered(&disk) {
            shown.push(part);
            continue;
        }
        let name = secret::open_name(&fs::read(disk.join(NAME)).ok()?)?;
        // a name, never a path
        if !matches!(Path::new(&name).components().collect::<Vec<_>>()[..], [Component::Normal(_)]) {
            return None;
        }
        shown.push(name);
    }
    shown.push(rest.file_name()?);
    Some(shown)
}

/// The folder whose hidden one holds the film: not always `root`, when the viewer chose a folder above it since.
fn home<'a>(root: &'a Path, film: &'a Path) -> &'a Path {
    film.ancestors().find(|a| a.file_name().is_some_and(|n| n == FOLDER)).and_then(Path::parent).unwrap_or(root)
}

/// The place the film would have had if it had never been moved into the hidden folder.
pub fn original(root: &Path, film: &Path) -> PathBuf {
    real(home(root, film), film).unwrap_or_else(|| film.to_path_buf())
}

/// The numbered folder that stands for `place`, a folder relative to the main one; made if need be.
fn covered(vault: &Path, place: &Path, lock: &secret::Lock) -> io::Result<PathBuf> {
    let (mut disk, mut seen) = (vault.to_path_buf(), PathBuf::new());
    for part in place.components() {
        seen.push(part);
        disk.push(secret::folder_name(lock, &seen.to_string_lossy()).ok_or(io::ErrorKind::PermissionDenied)?);
        if !disk.join(NAME).is_file() {
            let sealed = secret::seal_name(lock, &part.as_os_str().to_string_lossy()).ok_or(io::ErrorKind::PermissionDenied)?;
            fs::create_dir_all(&disk)?;
            fs::write(disk.join(NAME), sealed)?;
        }
    }
    Ok(disk)
}

/// Removes the folders in the hidden one that hold nothing any more, from `folder` upwards.
fn tidy(vault: &Path, folder: Option<&Path>) {
    let mut folder = folder;
    while let Some(current) = folder.filter(|f| *f != vault && f.starts_with(vault)) {
        let holds_only_its_name = fs::read_dir(current).is_ok_and(|entries| entries.flatten().all(|e| e.file_name() == NAME));
        if !holds_only_its_name {
            return;
        }
        let _ = fs::remove_file(current.join(NAME));
        if fs::remove_dir(current).is_err() {
            return;
        }
        folder = current.parent();
    }
}

/// An emptied folder left where a film was would still give its name away.
fn clear(root: &Path, folder: Option<&Path>) {
    let mut folder = folder;
    // only an empty folder can be removed this way
    while let Some(empty) = folder.filter(|f| *f != root && f.starts_with(root) && fs::remove_dir(f).is_ok()) {
        folder = empty.parent();
    }
}

/// Moves a film put away, and its subtitles, into the hidden folder. One outside the main folder stays.
pub fn into(root: &Path, film: &Path, lock: &secret::Lock) -> io::Result<PathBuf> {
    let _turn = changing();
    let vault = root.join(FOLDER);
    let Ok(rest) = film.strip_prefix(root) else { return Ok(film.to_path_buf()) };
    if film.components().any(|c| c.as_os_str() == FOLDER) {
        return Ok(film.to_path_buf());
    }
    if !vault.is_dir() {
        fs::create_dir(&vault)?;
        conceal(&vault)?;
    }
    let folder = covered(&vault, rest.parent().unwrap_or(Path::new("")), lock)?;
    let name = film.file_name().ok_or(io::ErrorKind::InvalidInput)?;
    let kept = carry(film, &folder.join(name)).inspect_err(|_| tidy(&vault, Some(&folder)))?;
    clear(root, film.parent());
    Ok(kept)
}

/// Moves it back to where it was, still put away. Needs the room open.
pub fn out(root: &Path, film: &Path) -> io::Result<PathBuf> {
    let _turn = changing();
    let root = home(root, film);
    let vault = root.join(FOLDER);
    if !film.starts_with(&vault) {
        return Ok(film.to_path_buf());
    }
    let shown = carry(film, &real(root, film).ok_or(io::ErrorKind::PermissionDenied)?)?;
    tidy(&vault, film.parent());
    Ok(shown)
}

/// Gives numbers to the folders in the hidden one that still go by their names. Needs the room open. What moved is
/// returned as (from, to); a film that cannot move now is left for the next time.
pub fn conceal_names(root: &Path, lock: &secret::Lock) -> Vec<(PathBuf, PathBuf)> {
    let _turn = changing();
    let vault = root.join(FOLDER);
    let (mut folders, mut films) = (vec![(vault.clone(), false)], Vec::new());
    while let Some((folder, named)) = folders.pop() {
        let Ok(entries) = fs::read_dir(folder) else { continue };
        for entry in entries.flatten() {
            let Ok(kind) = entry.file_type() else { continue };
            let path = entry.path();
            if kind.is_dir() {
                let named = named || !numbered(&path);
                folders.push((path, named));
            } else if named && secret::is_secret(&path) {
                films.push(path);
            }
        }
    }
    films.sort();
    let mut moved = Vec::new();
    for film in films {
        let Some(was) = real(root, &film) else { continue };
        let Some(place) = was.parent().and_then(|p| p.strip_prefix(root).ok()) else { continue };
        let Ok(folder) = covered(&vault, place, lock) else { continue };
        let Some(name) = film.file_name() else { continue };
        match carry(&film, &folder.join(name)) {
            Ok(kept) => {
                tidy(&vault, film.parent());
                clear(root, was.parent());
                moved.push((film, kept));
            }
            Err(_) => tidy(&vault, Some(&folder)),
        }
    }
    moved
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

    /// There is only one room, so the tests that open it take turns.
    fn open() -> std::sync::MutexGuard<'static, ()> {
        let turn = secret::one_room();
        secret::open_room("stow tests");
        turn
    }

    fn only_folder(at: &Path) -> PathBuf {
        let mut found: Vec<PathBuf> = fs::read_dir(at).unwrap().map(|e| e.unwrap().path()).filter(|p| p.is_dir()).collect();
        assert_eq!(found.len(), 1, "{found:?}");
        found.remove(0)
    }

    fn names(folder: &Path) -> Vec<String> {
        let mut found: Vec<String> = fs::read_dir(folder).map(|d| d.map(|e| e.unwrap().file_name().to_string_lossy().into_owned()).collect()).unwrap_or_default();
        found.sort();
        found
    }

    #[test]
    fn a_film_goes_into_the_hidden_folder_under_names_that_say_nothing_and_comes_back() {
        let _turn = open();
        let dir = tempfile::tempdir().unwrap();
        let (root, show) = (dir.path(), dir.path().join("Show"));
        let season = show.join("ซีซั่น หนึ่ง");
        fs::create_dir_all(&season).unwrap();
        for name in ["EP01.mp4", "EP01.th.srt", "EP02.mp4"] {
            fs::write(season.join(name), "x").unwrap();
        }
        let lock = lock();
        let first = secret::hide(&season.join("EP01.mp4"), None, &lock).unwrap();
        let second = secret::hide(&season.join("EP02.mp4"), None, &lock).unwrap();

        // putting away asks for no password: nothing is read back to do it
        secret::shut_room();
        let stowed = into(root, &first, &lock).unwrap();
        let other = into(root, &second, &lock).unwrap();
        assert_eq!(stowed.parent(), other.parent(), "one folder for one series");
        assert!(!show.exists(), "emptied folders must not keep the names in sight");
        let outer = only_folder(&root.join(FOLDER));
        let inner = only_folder(&outer);
        assert_eq!(stowed.parent(), Some(inner.as_path()));
        for folder in [&outer, &inner] {
            let name = folder.file_name().unwrap().to_string_lossy().into_owned();
            assert!(name.len() == 16 && name.bytes().all(|b| b.is_ascii_hexdigit()), "{name}");
            let kept = fs::read(folder.join(NAME)).unwrap();
            assert!(!kept.windows(4).any(|w| w == b"Show" || w == "ซีซั่น".as_bytes().get(..4).unwrap()));
        }
        assert_eq!(into(root, &stowed, &lock).unwrap(), stowed, "already there");
        assert!(out(root, &stowed).is_err() && stowed.exists(), "a shut room does not know where it goes");
        #[cfg(windows)]
        {
            use std::os::windows::fs::MetadataExt;
            assert!(fs::metadata(root.join(FOLDER)).unwrap().file_attributes() & 2 != 0, "hidden");
        }

        secret::open_room("stow tests");
        assert_eq!(original(root, &stowed), first);
        assert_eq!(out(root, &stowed).unwrap(), first);
        assert_eq!(out(root, &other).unwrap(), second);
        assert_eq!(names(&season).len(), 3);
        assert!(names(&root.join(FOLDER)).is_empty(), "emptied folders go away");
        assert_eq!(out(root, &first).unwrap(), first, "not in there");
    }

    #[test]
    fn a_film_stays_findable_when_a_folder_above_its_own_is_chosen_instead() {
        let _turn = open();
        let dir = tempfile::tempdir().unwrap();
        let (drive, root) = (dir.path(), dir.path().join("Films"));
        fs::create_dir_all(root.join("Show")).unwrap();
        fs::write(root.join(r"Show\a.mp4"), "x").unwrap();
        let lock = lock();
        let film = secret::hide(&root.join(r"Show\a.mp4"), None, &lock).unwrap();
        let stowed = into(&root, &film, &lock).unwrap();

        assert_eq!(into(drive, &stowed, &lock).unwrap(), stowed, "not moved from one hidden folder to another");
        assert_eq!(original(drive, &stowed), film);
        assert_eq!(out(drive, &stowed).unwrap(), film);
    }

    #[test]
    fn folders_already_in_there_lose_their_names() {
        let _turn = open();
        let dir = tempfile::tempdir().unwrap();
        let (root, vault) = (dir.path(), dir.path().join(FOLDER));
        fs::create_dir_all(vault.join(r"Show\S1")).unwrap();
        fs::write(vault.join(r"Show\S1\a.mp4.vpd"), "film").unwrap();
        fs::write(vault.join(r"Show\S1\a.srt"), "words").unwrap();
        fs::create_dir_all(root.join(r"Show\S1")).unwrap();
        let lock = lock();

        let moved = conceal_names(root, &lock);
        let folder = only_folder(&only_folder(&vault));
        assert_eq!(moved, [(vault.join(r"Show\S1\a.mp4.vpd"), folder.join("a.mp4.vpd"))]);
        assert!(!vault.join("Show").exists() && folder.join("a.srt").exists());
        assert!(!root.join("Show").exists(), "the empty folder it came from goes");
        assert_eq!(original(root, &moved[0].1), root.join(r"Show\S1\a.mp4.vpd"));
        assert!(conceal_names(root, &lock).is_empty(), "once is enough");

        // one left in the clear joins the folder that already stands for it
        fs::create_dir_all(vault.join("Show")).unwrap();
        fs::write(vault.join(r"Show\b.mp4.vpd"), "film").unwrap();
        let joined = conceal_names(root, &lock);
        assert_eq!(joined, [(vault.join(r"Show\b.mp4.vpd"), folder.parent().unwrap().join("b.mp4.vpd"))]);
        assert!(!vault.join("Show").exists());
    }

    #[test]
    fn nothing_is_written_over_and_nothing_is_left_half_moved() {
        let dir = tempfile::tempdir().unwrap();
        let root = dir.path();
        fs::write(root.join("a.mp4.vpd"), "film").unwrap();
        fs::write(root.join("a.srt"), "words").unwrap();
        fs::create_dir_all(root.join(FOLDER)).unwrap();
        fs::write(root.join(FOLDER).join("a.srt"), "someone else's").unwrap();
        assert!(into(root, &root.join("a.mp4.vpd"), &lock()).is_err());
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
        into(root, &root.join("a.mp4.vpd"), &lock()).unwrap();
        into(root, &root.join("b.mp4.vpd"), &lock()).unwrap();
        assert_eq!(names(&root.join(FOLDER)), ["a.mp4.vpd", "a.srt", "b.mp4.vpd"]);
        assert!(root.join("b.srt").exists());
    }

    #[test]
    fn a_film_outside_the_main_folder_stays() {
        let (dir, other) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
        let film = other.path().join("a.mp4.vpd");
        fs::write(&film, "x").unwrap();
        assert_eq!(into(dir.path(), &film, &lock()).unwrap(), film);
        assert!(film.exists() && !dir.path().join(FOLDER).exists());
    }
}

//! The folders the films are looked for in. None of them holds another, so no film is listed twice.

use std::path::{Path, PathBuf};

fn lower(path: &Path) -> PathBuf {
    PathBuf::from(path.to_string_lossy().to_lowercase())
}

/// Whether `path` is `folder` or somewhere inside it, the way Windows compares names.
fn within(folder: &Path, path: &Path) -> bool {
    lower(path).starts_with(lower(folder))
}

/// What the viewer chose, else the one folder of an older version, else `otherwise`.
pub fn chosen(folders: &[String], main: Option<&str>, otherwise: &Path) -> Vec<PathBuf> {
    let mut list = Vec::new();
    for folder in folders {
        add(&mut list, Path::new(folder));
    }
    if list.is_empty() {
        list.push(main.map_or_else(|| otherwise.to_path_buf(), PathBuf::from));
    }
    list
}

/// Adds `folder`, taking out those inside it. False when one already chosen holds it.
pub fn add(list: &mut Vec<PathBuf>, folder: &Path) -> bool {
    if holding(list, folder).is_some() {
        return false;
    }
    list.retain(|inside| !within(folder, inside));
    list.push(folder.to_path_buf());
    true
}

/// The chosen folder that holds `path`.
pub fn holding<'a>(list: &'a [PathBuf], path: &Path) -> Option<&'a PathBuf> {
    list.iter().find(|folder| within(folder, path))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn paths(names: &[&str]) -> Vec<PathBuf> {
        names.iter().map(PathBuf::from).collect()
    }

    #[test]
    fn an_older_setting_of_one_folder_is_still_read() {
        let videos = Path::new(r"C:\Users\a\Videos");
        assert_eq!(chosen(&[], None, videos), paths(&[r"C:\Users\a\Videos"]));
        assert_eq!(chosen(&[], Some(r"D:\Films"), videos), paths(&[r"D:\Films"]));
        assert_eq!(chosen(&[r"E:\A".into(), r"F:\B".into()], Some(r"D:\Films"), videos), paths(&[r"E:\A", r"F:\B"]));
    }

    #[test]
    fn a_folder_is_listed_once_and_never_beside_one_that_holds_it() {
        let mut list = paths(&[r"D:\Films\Anime", r"E:\More"]);
        assert!(!add(&mut list, Path::new(r"e:\more\")));
        assert!(!add(&mut list, Path::new(r"E:\More\inside")));
        assert!(add(&mut list, Path::new(r"D:\Films")));
        assert_eq!(list, paths(&[r"E:\More", r"D:\Films"]));
        // a name that only starts the same is another folder
        assert!(add(&mut list, Path::new(r"D:\Films2")));
        assert_eq!(holding(&list, Path::new(r"d:\films\x.mp4")), Some(&PathBuf::from(r"D:\Films")));
        assert_eq!(holding(&list, Path::new(r"C:\x.mp4")), None);
    }
}

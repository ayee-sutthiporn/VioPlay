use crate::secret;
use serde::{Deserialize, Serialize};
use std::{collections::HashMap, fs, path::Path, time::UNIX_EPOCH};

#[derive(Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Lengths {
    files: HashMap<String, (u64, u64, i64)>, // size, modified (s), length (ms)
}

fn stamp(path: &Path) -> Option<(u64, u64)> {
    let data = fs::metadata(path).ok()?;
    let modified = data.modified().ok()?.duration_since(UNIX_EPOCH).ok()?.as_secs();
    Some((data.len(), modified))
}

/// A film put away is not named in the file.
fn name(path: &Path) -> String {
    if secret::is_secret(path) { secret::key(path) } else { path.to_string_lossy().into_owned() }
}

impl Lengths {
    pub fn forget(&mut self, path: &Path) {
        self.files.remove(&name(path));
    }

    pub fn get(&self, path: &Path) -> Option<i64> {
        let (size, modified) = stamp(path)?;
        self.files.get(&name(path)).filter(|e| (e.0, e.1) == (size, modified)).map(|e| e.2)
    }

    pub fn put(&mut self, path: &Path, length_ms: i64) {
        if let Some((size, modified)) = stamp(path) {
            self.files.insert(name(path), (size, modified, length_ms));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn forgets_a_length_when_the_file_changes() {
        let dir = tempfile::tempdir().unwrap();
        let file = dir.path().join("a.mp4");
        std::fs::write(&file, "1").unwrap();
        let mut known = Lengths::default();
        known.put(&file, 5_000);
        assert_eq!(known.get(&file), Some(5_000));
        std::fs::write(&file, "1234").unwrap();
        assert_eq!(known.get(&file), None);
    }

    #[test]
    fn can_forget_and_never_names_a_film_put_away() {
        let dir = tempfile::tempdir().unwrap();
        let (file, hidden) = (dir.path().join("film.mp4"), dir.path().join("film.mp4.vpd"));
        std::fs::write(&file, "1").unwrap();
        std::fs::write(&hidden, "1").unwrap();
        let mut known = Lengths::default();
        known.put(&file, 5_000);
        known.forget(&file);
        known.put(&hidden, 6_000);
        assert_eq!((known.get(&file), known.get(&hidden)), (None, Some(6_000)));
        assert!(!serde_json::to_string(&known).unwrap().contains("film"));
    }
}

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

impl Lengths {
    pub fn get(&self, path: &Path) -> Option<i64> {
        let (size, modified) = stamp(path)?;
        self.files.get(&*path.to_string_lossy()).filter(|e| (e.0, e.1) == (size, modified)).map(|e| e.2)
    }

    pub fn put(&mut self, path: &Path, length_ms: i64) {
        if let Some((size, modified)) = stamp(path) {
            self.files.insert(path.to_string_lossy().into_owned(), (size, modified, length_ms));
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
}

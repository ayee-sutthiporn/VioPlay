use serde::{Deserialize, Serialize};
use std::{collections::HashMap, path::Path};

const RESTART_THRESHOLD: f64 = 0.95;

#[derive(Clone, Copy, Serialize, Deserialize)]
pub struct Entry {
    pub position_ms: i64,
    pub length_ms: i64,
}

#[derive(Clone, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct History {
    files: HashMap<String, Entry>,
}

impl History {
    fn key(path: &Path) -> String {
        path.to_string_lossy().to_lowercase()
    }

    pub fn start_ms(&self, path: &Path, length_ms: i64, auto_resume: bool) -> i64 {
        let Some(entry) = self.files.get(&Self::key(path)) else { return 0 };
        let length = if length_ms > 0 { length_ms } else { entry.length_ms };
        let finished = length > 0 && entry.position_ms as f64 >= length as f64 * RESTART_THRESHOLD;
        if !auto_resume || finished { 0 } else { entry.position_ms.max(0) }
    }

    pub fn get(&self, path: &Path) -> Option<Entry> {
        self.files.get(&Self::key(path)).copied()
    }

    pub fn record(&mut self, path: &Path, position_ms: i64, length_ms: i64) {
        self.files.insert(Self::key(path), Entry { position_ms: position_ms.max(0), length_ms });
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::Path;

    #[test]
    fn resumes_unless_nearly_finished_or_turned_off() {
        let mut h = History::default();
        let film = Path::new(r"C:\v\Film.mp4");
        assert_eq!(h.start_ms(film, 100_000, true), 0);
        h.record(film, 40_000, 100_000);
        assert_eq!(h.start_ms(Path::new(r"c:\V\film.MP4"), 100_000, true), 40_000);
        assert_eq!(h.start_ms(film, 100_000, false), 0);
        h.record(film, 95_000, 100_000);
        assert_eq!(h.start_ms(film, 100_000, true), 0);
    }
}

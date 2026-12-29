//! Films taken off the list. Their files stay where they are.

use serde::{Deserialize, Serialize};
use std::{collections::HashSet, path::PathBuf};

#[derive(Clone, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Removed {
    pub files: Vec<String>,
}

impl Removed {
    pub fn add(&mut self, paths: &[String]) {
        self.restore(paths);
        self.files.extend_from_slice(paths);
    }

    pub fn restore(&mut self, paths: &[String]) {
        let gone: HashSet<String> = paths.iter().map(|p| p.to_lowercase()).collect();
        self.files.retain(|f| !gone.contains(&f.to_lowercase()));
    }

    /// Drops the removed ones from what was found.
    pub fn leave_out(&self, found: &mut Vec<PathBuf>) {
        let gone: HashSet<String> = self.files.iter().map(|f| f.to_lowercase()).collect();
        found.retain(|f| !gone.contains(&f.to_string_lossy().to_lowercase()));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn removed_films_are_left_out_until_restored_whatever_the_case() {
        let mut removed = Removed::default();
        removed.add(&[r"D:\v\A.mp4".into(), r"D:\v\B.mp4".into()]);
        removed.add(&[r"d:\v\a.MP4".into()]);
        assert_eq!(removed.files.len(), 2);
        let mut found = vec![PathBuf::from(r"D:\V\a.mp4"), PathBuf::from(r"D:\v\C.mp4")];
        removed.leave_out(&mut found);
        assert_eq!(found, [PathBuf::from(r"D:\v\C.mp4")]);
        removed.restore(&[r"d:\v\A.mp4".into()]);
        assert_eq!(removed.files, [r"D:\v\B.mp4"]);
    }
}

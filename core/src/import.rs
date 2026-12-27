//! First run: take the main folder and the categories from the old app. The old files are only read.

use crate::{settings::Settings, store};
use std::{fs, path::Path};

pub fn from_old(old: &Path, new: &Path) {
    let target = new.join("settings.json");
    let mut settings: Settings = store::load(&target);
    if settings.main_folder.is_none() {
        let folder = fs::read(old.join("settings.json"))
            .ok()
            .and_then(|bytes| serde_json::from_slice::<serde_json::Value>(&bytes).ok())
            .and_then(|v| v.get("mainFolder").and_then(|f| f.as_str()).map(str::to_string));
        if folder.is_some() {
            settings.main_folder = folder;
            let _ = store::save(&target, &settings);
        }
    }
    let categories = new.join("categories.json");
    if !categories.exists() && old.join("categories.json").is_file() {
        let _ = fs::create_dir_all(new);
        let _ = fs::copy(old.join("categories.json"), categories);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{settings::Settings, store};

    #[test]
    fn takes_folder_and_categories_once_and_changes_nothing_old() {
        let (old, new) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
        let settings = "{ \"mainFolder\": \"D:\\\\films\", \"other\": 1 }";
        std::fs::write(old.path().join("settings.json"), settings).unwrap();
        std::fs::write(old.path().join("categories.json"), "// mine\n{}").unwrap();
        from_old(old.path(), new.path());
        assert_eq!(store::load::<Settings>(&new.path().join("settings.json")).main_folder.as_deref(), Some(r"D:\films"));
        assert_eq!(std::fs::read_to_string(new.path().join("categories.json")).unwrap(), "// mine\n{}");
        assert_eq!(std::fs::read_to_string(old.path().join("settings.json")).unwrap(), settings);

        std::fs::write(new.path().join("categories.json"), "changed").unwrap();
        from_old(old.path(), new.path());
        assert_eq!(std::fs::read_to_string(new.path().join("categories.json")).unwrap(), "changed");
    }
}

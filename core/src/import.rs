//! First run: take the main folder and the categories from the old app. The old files are only read.

use crate::{settings::Settings, store};
use std::{fs, path::Path};

pub fn from_old(old: &Path, new: &Path) {
    let target = new.join("settings.json");
    let mut settings: Settings = store::load(&target);
    let was = fs::read(old.join("settings.json"))
        .ok()
        .and_then(|bytes| serde_json::from_slice::<serde_json::Value>(&bytes).ok())
        .unwrap_or_default();
    let text = |name: &str| was[name].as_str().map(str::to_string);
    let mut taken = false;
    if settings.main_folder.is_none() && text("mainFolder").is_some() {
        settings.main_folder = text("mainFolder");
        taken = true;
    }
    if settings.ai_model.is_none() && text("aiModel").is_some() {
        settings.ai_model = text("aiModel");
        settings.ai_enabled = was["aiEnabled"].as_bool().unwrap_or(false);
        settings.ai_endpoint = text("aiEndpoint").unwrap_or(settings.ai_endpoint);
        taken = true;
    }
    if taken {
        let _ = store::save(&target, &settings);
    }
    // the names and categories given in the old app, in a file of the same shape
    let catalog = new.join("catalog.json");
    if !catalog.exists() && old.join("public-library.json").is_file() {
        let _ = fs::create_dir_all(new);
        let _ = fs::copy(old.join("public-library.json"), catalog);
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
        let settings = "{ \"mainFolder\": \"D:\\\\films\", \"aiEnabled\": true, \"aiModel\": \"m\" }";
        std::fs::write(old.path().join("public-library.json"), "{}").unwrap();
        std::fs::write(old.path().join("settings.json"), settings).unwrap();
        std::fs::write(old.path().join("categories.json"), "// mine\n{}").unwrap();
        from_old(old.path(), new.path());
        assert_eq!(store::load::<Settings>(&new.path().join("settings.json")).main_folder.as_deref(), Some(r"D:\films"));
        assert_eq!(std::fs::read_to_string(new.path().join("categories.json")).unwrap(), "// mine\n{}");
        assert_eq!(std::fs::read_to_string(new.path().join("catalog.json")).unwrap(), "{}");
        let taken = store::load::<Settings>(&new.path().join("settings.json"));
        assert_eq!((taken.ai_enabled, taken.ai_model.as_deref()), (true, Some("m")));
        assert_eq!(std::fs::read_to_string(old.path().join("settings.json")).unwrap(), settings);

        std::fs::write(new.path().join("categories.json"), "changed").unwrap();
        from_old(old.path(), new.path());
        assert_eq!(std::fs::read_to_string(new.path().join("categories.json")).unwrap(), "changed");
    }
}

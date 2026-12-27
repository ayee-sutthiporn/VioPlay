use serde::{de::DeserializeOwned, Serialize};
use std::{fs, io, path::Path};

pub fn load<T: Default + DeserializeOwned>(path: &Path) -> T {
    fs::read(path).ok().and_then(|bytes| serde_json::from_slice(&bytes).ok()).unwrap_or_default()
}

pub fn save<T: Serialize>(path: &Path, value: &T) -> io::Result<()> {
    if let Some(folder) = path.parent() {
        fs::create_dir_all(folder)?;
    }
    let temporary = path.with_extension("tmp");
    fs::write(&temporary, serde_json::to_vec_pretty(value)?)?;
    fs::rename(&temporary, path)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::settings::Settings;

    #[test]
    fn saves_and_loads_without_leaving_a_temporary_file() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("sub").join("settings.json");
        let mut settings = Settings::default();
        settings.seek_step_seconds = 30;
        save(&path, &settings).unwrap();
        assert_eq!(load::<Settings>(&path).seek_step_seconds, 30);
        assert_eq!(std::fs::read_dir(path.parent().unwrap()).unwrap().count(), 1);
    }

    #[test]
    fn a_broken_or_missing_file_gives_defaults() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("settings.json");
        assert_eq!(load::<Settings>(&path).seek_step_seconds, 5);
        std::fs::write(&path, "{ not json").unwrap();
        assert_eq!(load::<Settings>(&path).seek_step_seconds, 5);
    }
}

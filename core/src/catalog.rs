//! Names and categories the viewer (or the AI) gave to cards. Kept by the app; the films are never touched.

use serde::{Deserialize, Serialize};
use std::collections::HashMap;

#[derive(Clone, Default, Serialize, Deserialize, PartialEq, Debug)]
pub struct Entry {
    /// The capitals are how the .NET app wrote its file.
    #[serde(default, alias = "Name", skip_serializing_if = "Option::is_none")]
    pub name: Option<String>,
    #[serde(default, alias = "Category", skip_serializing_if = "Option::is_none")]
    pub category: Option<String>,
}

/// Keyed by the path of the film or series folder, in lower case: Windows does not care about case.
#[derive(Clone, Default, Serialize, Deserialize)]
#[serde(transparent)]
pub struct Catalog {
    entries: HashMap<String, Entry>,
}

impl Catalog {
    pub fn get(&self, key: &str) -> Entry {
        let key = key.to_lowercase();
        self.entries.iter().find(|(k, _)| k.to_lowercase() == key).map(|(_, e)| e.clone()).unwrap_or_default()
    }

    /// Blank values mean "as the files say"; an entry with nothing left is dropped.
    pub fn set(&mut self, key: &str, entry: Entry) {
        let tidy = |v: Option<String>| v.map(|v| v.trim().to_string()).filter(|v| !v.is_empty());
        let entry = Entry { name: tidy(entry.name), category: tidy(entry.category) };
        let lower = key.to_lowercase();
        self.entries.retain(|k, _| k.to_lowercase() != lower);
        if entry != Entry::default() {
            self.entries.insert(lower, entry);
        }
    }

    pub fn categories(&self) -> impl Iterator<Item = &str> {
        self.entries.values().filter_map(|e| e.category.as_deref())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_the_old_file_and_ignores_case_in_paths() {
        let mut c: Catalog = serde_json::from_str(r#"{"C:\\Films\\A.mp4":{"Name":"เอ","Category":null}}"#).unwrap();
        assert_eq!(c.get(r"c:\films\a.mp4").name.as_deref(), Some("เอ"));
        c.set(r"C:\films\a.mp4", Entry { name: Some("  ".into()), category: None });
        assert_eq!(c.get(r"C:\Films\A.mp4"), Entry::default());
    }
}

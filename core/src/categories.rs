//! categories.json is the user's file: only read, apart from writing a first version that does not exist yet.

use serde::{Deserialize, Serialize};
use std::{fs, io::{self, Write}, path::Path};

#[derive(Clone, Serialize, Deserialize, Debug)]
pub struct Rule {
    #[serde(alias = "Name")]
    pub name: String,
    #[serde(default, rename = "match", alias = "Match")]
    pub words: Vec<String>,
    #[serde(default, alias = "Hidden")]
    pub hidden: bool,
}

#[derive(Default, Serialize, Deserialize)]
struct Document {
    #[serde(default, alias = "Categories")]
    categories: Vec<Rule>,
}

const HEADER: &str = "// VioPlay categories — after editing, press \"Reload categories\" on the main page (no file or folder is touched)
// name   the category (the order here is the order on the main page)
// match  text that, found in the path below the main folder or in the title, puts a video here; the first rule wins
// hidden true = left out of \"All\" (press the category to see it)
";

pub fn load(path: &Path) -> Result<Vec<Rule>, String> {
    let text = match fs::read_to_string(path) {
        Ok(text) => text,
        Err(e) if e.kind() == io::ErrorKind::NotFound => return Ok(Vec::new()),
        Err(e) => return Err(e.to_string()),
    };
    let document: Document = json5::from_str(text.trim_start_matches('\u{FEFF}')).map_err(|e| e.to_string())?;
    Ok(document
        .categories
        .into_iter()
        .filter(|r| !r.name.trim().is_empty())
        .map(|r| Rule {
            name: r.name.trim().to_string(),
            words: r.words.iter().map(|w| w.trim().replace('/', "\\")).filter(|w| !w.is_empty()).collect(),
            hidden: r.hidden,
        })
        .collect())
}

pub fn create(path: &Path, rules: &[Rule]) -> io::Result<()> {
    if let Some(folder) = path.parent() {
        fs::create_dir_all(folder)?;
    }
    let mut file = fs::OpenOptions::new().write(true).create_new(true).open(path)?;
    file.write_all(HEADER.as_bytes())?;
    let document = Document { categories: rules.to_vec() };
    file.write_all(&serde_json::to_vec_pretty(&document)?)
}

pub fn matching<'a>(rules: &'a [Rule], relative_path: &str, title: &str) -> Option<&'a Rule> {
    let (path, title) = (relative_path.to_lowercase(), title.to_lowercase());
    rules.iter().find(|r| {
        r.words.iter().any(|w| {
            let word = w.to_lowercase();
            path.contains(&word) || title.contains(&word)
        })
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_the_old_format_with_comments_and_trailing_commas() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("categories.json");
        std::fs::write(&path, "\u{FEFF}// หมวด\n{ \"categories\": [\n { \"name\": \"Anime\", \"match\": [\"02_Anime\", \"a/b\"], },\n { \"name\": \"ซ่อน\", \"match\": [\"old\"], \"hidden\": true },\n ], }").unwrap();
        let rules = load(&path).unwrap();
        assert_eq!(rules.len(), 2);
        assert_eq!(rules[0].words, ["02_Anime", r"a\b"]);
        assert!(rules[1].hidden);
        assert_eq!(matching(&rules, r"02_anime\x.mp4", "x").unwrap().name, "Anime");
        assert_eq!(matching(&rules, r"x.mp4", "My OLD film").unwrap().name, "ซ่อน");
        assert!(matching(&rules, "x.mp4", "x").is_none());
    }

    #[test]
    fn missing_is_empty_broken_is_an_error_and_create_never_overwrites() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("categories.json");
        assert!(load(&path).unwrap().is_empty());
        create(&path, &[Rule { name: "Movie".into(), words: vec![], hidden: false }]).unwrap();
        assert_eq!(load(&path).unwrap()[0].name, "Movie");
        assert!(create(&path, &[]).is_err());
        std::fs::write(&path, "{ broken").unwrap();
        assert!(load(&path).is_err());
    }
}

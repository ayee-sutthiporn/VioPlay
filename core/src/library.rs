//! The main page: what is in the folder, as cards. Nothing here changes a file.

use crate::{catalog::Catalog, categories::{self, Rule}, playlist, secret, stow, title::sort_key};
use regex::Regex;
use serde::Serialize;
use std::{collections::{BTreeMap, HashMap}, fs, path::{Path, PathBuf}, sync::LazyLock};

#[derive(Clone, Serialize)]
pub struct Video { pub path: String, pub title: String }

#[derive(Clone, Serialize)]
pub struct Card {
    pub key: String,
    pub title: String,
    pub category: Option<String>,
    pub hidden: bool,
    pub series: bool,
    pub videos: Vec<Video>,
    /// The title the files give, whatever the card is called now.
    pub file_title: String,
    pub named: bool,
}

static NUMBERED: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"^\d+_(.+)$").expect("pattern"));
static QUALITY_OR_SEASON: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"(?i)^(\d{3,4}p|4k|8k|uhd|hd|season ?\d+|s\d+)$").expect("pattern"));

/// The cards of several folders as one list.
pub fn gather(found: &[(PathBuf, Vec<PathBuf>)], rules: &[Rule], catalog: &Catalog) -> Vec<Card> {
    let mut cards: Vec<Card> = found.iter().flat_map(|(root, files)| group(root, files, rules, catalog)).collect();
    arrange(&mut cards, rules);
    cards
}

/// Categories in the file's order then by name, the uncategorized last; series before single films.
fn arrange(cards: &mut [Card], rules: &[Rule]) {
    // two drives may spell one category differently: it is still one, spelled as in the folder chosen first
    let mut spelled: HashMap<String, String> = HashMap::new();
    for card in cards.iter_mut() {
        if let Some(name) = &mut card.category {
            *name = spelled.entry(name.to_lowercase()).or_insert_with(|| name.clone()).clone();
        }
    }
    cards.sort_by_cached_key(|c| {
        let rank = c.category.as_ref().and_then(|n| rules.iter().position(|r| r.name.eq_ignore_ascii_case(n))).unwrap_or(rules.len());
        (c.category.is_none(), rank, c.category.as_deref().map(sort_key), !c.series, sort_key(&c.title))
    });
}

pub fn scan(root: &Path) -> Option<Vec<PathBuf>> {
    files(root, playlist::is_video)
}

/// Windows keeps deleted films and its own things in these, on every drive.
fn skipped(folder: &Path) -> bool {
    let name = name(folder);
    name.eq_ignore_ascii_case("$RECYCLE.BIN") || name.eq_ignore_ascii_case("System Volume Information")
}

/// The films put away in several folders, as one list.
pub fn put_away_in(roots: &[PathBuf]) -> Vec<Card> {
    let mut cards: Vec<Card> = roots.iter().flat_map(|root| put_away(root)).collect();
    arrange(&mut cards, &[]);
    cards
}

/// The cards of the films put away: by folder like the main page, with no names or categories of the app's.
pub fn put_away(root: &Path) -> Vec<Card> {
    let hidden = files(root, secret::is_secret).unwrap_or_default();
    for film in &hidden {
        let _ = crate::vault::recover(film);
    }
    // grouped by where each came from, so the hidden folder is not a series of its own
    let shown: Vec<PathBuf> = hidden.iter().map(|p| stow::original(root, &secret::plain(p))).collect();
    let mut taken = vec![false; shown.len()];
    let mut cards = group(root, &shown, &[], &Catalog::default());
    for card in &mut cards {
        for video in &mut card.videos {
            if let Some(found) = (0..shown.len()).find(|&n| !taken[n] && shown[n].to_string_lossy() == video.path.as_str()) {
                taken[found] = true;
                video.path = hidden[found].to_string_lossy().into_owned();
            }
        }
        if !card.series {
            card.key = card.videos[0].path.clone();
        }
    }
    cards
}

/// Links and junctions are not followed, so a folder that points back at itself cannot loop.
fn files(root: &Path, wanted: fn(&Path) -> bool) -> Option<Vec<PathBuf>> {
    if !root.is_dir() {
        return None;
    }
    let (mut folders, mut videos) = (vec![root.to_path_buf()], Vec::new());
    while let Some(folder) = folders.pop() {
        let Ok(entries) = fs::read_dir(folder) else { continue };
        for entry in entries.flatten() {
            let Ok(kind) = entry.file_type() else { continue };
            if kind.is_dir() {
                if !skipped(&entry.path()) {
                    folders.push(entry.path());
                }
            } else if kind.is_file() && wanted(&entry.path()) {
                videos.push(entry.path());
            }
        }
    }
    Some(videos)
}

fn name(path: &Path) -> String {
    path.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default()
}

fn video(path: &Path) -> Video {
    let title = path.file_stem().map(|s| s.to_string_lossy().into_owned()).unwrap_or_default();
    Video { path: path.to_string_lossy().into_owned(), title }
}

/// "02_Anime" directly under the main folder sorts its content: it names a category and is not a series itself.
fn folder_category(root: &Path, folder: &Path) -> Option<String> {
    let first = folder.strip_prefix(root).ok()?.components().next()?.as_os_str().to_string_lossy().into_owned();
    NUMBERED.captures(&first).map(|c| c[1].to_string())
}

fn series_title(root: &Path, folder: &Path) -> String {
    match folder.parent() {
        Some(parent) if parent != root && QUALITY_OR_SEASON.is_match(&name(folder)) => format!("{} — {}", name(parent), name(folder)),
        _ => name(folder),
    }
}

pub fn group(root: &Path, files: &[PathBuf], rules: &[Rule], catalog: &Catalog) -> Vec<Card> {
    let mut folders: BTreeMap<PathBuf, Vec<PathBuf>> = BTreeMap::new();
    for file in files {
        if let Some(folder) = file.parent() {
            folders.entry(folder.to_path_buf()).or_default().push(file.clone());
        }
    }

    let card = |path: &Path, title: String, folder: &Path, series: bool, videos: Vec<Video>| {
        let relative = path.strip_prefix(root).unwrap_or(path).to_string_lossy().into_owned();
        let rule = categories::matching(rules, &relative, &title);
        Card {
            key: path.to_string_lossy().into_owned(),
            category: rule.map(|r| r.name.clone()).or_else(|| folder_category(root, folder)),
            hidden: rule.is_some_and(|r| r.hidden),
            file_title: title.clone(),
            named: false,
            title,
            series,
            videos,
        }
    };

    let mut cards = Vec::new();
    for (folder, mut inside) in folders {
        let is_top = folder == root;
        let is_category = folder.parent() == Some(root) && NUMBERED.is_match(&name(&folder));
        if inside.len() > 1 && !is_top && !is_category {
            inside.sort_by(|a, b| playlist::episode_order(a, b));
            let videos = inside.iter().map(|p| video(p)).collect();
            cards.push(card(&folder, series_title(root, &folder), &folder, true, videos));
        } else {
            for file in inside {
                let one = video(&file);
                cards.push(card(&file, one.title.clone(), &folder, false, vec![one]));
            }
        }
    }

    // what was decided in the app wins over the files and the rules
    for card in &mut cards {
        let entry = catalog.get(&card.key);
        if let Some(name) = entry.name {
            card.title = name;
            card.named = true;
        }
        if let Some(category) = entry.category {
            card.hidden = rules.iter().any(|r| r.hidden && r.name.to_lowercase() == category.to_lowercase());
            card.category = Some(category);
        }
        if card.series {
            for video in &mut card.videos {
                if let Some(name) = catalog.get(&video.path).name {
                    video.title = name;
                }
            }
        }
    }

    arrange(&mut cards, rules);
    cards
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{catalog::Entry, categories::Rule};

    fn files(names: &[&str]) -> Vec<PathBuf> {
        names.iter().map(|n| Path::new(r"C:\films").join(n)).collect()
    }

    #[test]
    fn films_of_several_folders_share_one_list_and_one_set_of_categories() {
        let one = |root: &str, names: &[&str]| (PathBuf::from(root), names.iter().map(|n| Path::new(root).join(n)).collect());
        let cards = gather(&[
            one(r"D:\a", &[r"01_Anime\Zed.mp4", "solo.mp4"]),
            one(r"E:\b", &[r"01_anime\Alpha.mp4", r"Show\s1.mp4", r"Show\s2.mp4"]),
        ], &[], &Catalog::default());
        let titles: Vec<(&str, Option<&str>)> = cards.iter().map(|c| (c.title.as_str(), c.category.as_deref())).collect();
        assert_eq!(titles, [("Alpha", Some("Anime")), ("Zed", Some("Anime")), ("Show", None), ("solo", None)]);
    }

    #[test]
    fn what_is_in_the_recycle_bin_is_not_a_film() {
        let dir = tempfile::tempdir().unwrap();
        for file in [r"kept.mp4", r"$RECYCLE.BIN\S-1\$R1.mp4", r"System Volume Information\x.mp4"] {
            let path = dir.path().join(file);
            std::fs::create_dir_all(path.parent().unwrap()).unwrap();
            std::fs::write(path, b"x").unwrap();
        }
        assert_eq!(scan(dir.path()).unwrap(), [dir.path().join("kept.mp4")]);
    }

    #[test]
    fn a_folder_with_two_videos_is_a_series_and_numbered_top_folders_are_categories() {
        let cards = group(Path::new(r"C:\films"), &files(&[
            r"solo.mp4", r"loose\one.mp4", r"Show\Show EP02.mp4", r"Show\Show EP01.mp4",
            r"02_Anime\a.mp4", r"02_Anime\b.mp4", r"Big\Season 1\x1.mp4", r"Big\Season 1\x2.mp4",
        ]), &[], &Catalog::default());
        let titles: Vec<(&str, bool, Option<&str>)> =
            cards.iter().map(|c| (c.title.as_str(), c.series, c.category.as_deref())).collect();
        assert_eq!(titles, [
            ("a", false, Some("Anime")), ("b", false, Some("Anime")),
            ("Big — Season 1", true, None), ("Show", true, None), ("one", false, None), ("solo", false, None),
        ]);
        assert_eq!(cards[3].videos[0].title, "Show EP01");
    }

    #[test]
    fn rules_win_over_folders_and_give_the_order() {
        let rules = [
            Rule { name: "หนัง".into(), words: vec!["b".into()], hidden: false },
            Rule { name: "Secretive".into(), words: vec!["a".into()], hidden: true },
        ];
        let cards = group(Path::new(r"C:\films"), &files(&["a.mp4", "b.mp4", "c.mp4"]), &rules, &Catalog::default());
        assert_eq!(cards.iter().map(|c| (c.title.as_str(), c.hidden)).collect::<Vec<_>>(), [("b", false), ("a", true), ("c", false)]);
    }

    #[test]
    fn the_name_of_the_main_folder_never_counts() {
        let rules = [Rule { name: "No".into(), words: vec!["films".into()], hidden: false }];
        assert_eq!(group(Path::new(r"C:\films"), &files(&["a.mp4"]), &rules, &Catalog::default())[0].category, None);
    }

    #[test]
    fn scans_sub_folders_and_skips_other_files() {
        let dir = tempfile::tempdir().unwrap();
        std::fs::create_dir(dir.path().join("sub")).unwrap();
        for name in ["a.MKV", "note.txt", r"sub\b.mp4"] {
            std::fs::write(dir.path().join(name), "").unwrap();
        }
        assert_eq!(scan(dir.path()).unwrap().len(), 2);
        assert!(scan(&dir.path().join("gone")).is_none());
    }

    #[test]
    fn films_put_away_are_listed_only_on_their_own() {
        let dir = tempfile::tempdir().unwrap();
        std::fs::create_dir(dir.path().join("Show")).unwrap();
        for name in ["a.mp4", "b.mp4.vpd", r"Show\1.mp4.vpd", r"Show\2.mp4.vpd"] {
            std::fs::write(dir.path().join(name), "").unwrap();
        }
        assert_eq!(scan(dir.path()).unwrap().len(), 1);
        let cards = put_away(dir.path());
        assert_eq!(cards.iter().map(|c| (c.title.as_str(), c.series)).collect::<Vec<_>>(), [("Show", true), ("b", false)]);
        assert!(cards[1].videos[0].path.ends_with("b.mp4.vpd") && cards[1].key.ends_with("b.mp4.vpd"));
        assert!(cards[0].key.ends_with("Show") && cards[0].videos[1].path.ends_with("2.mp4.vpd"));
    }

    #[test]
    fn films_in_the_hidden_folder_are_listed_as_from_where_they_came() {
        let dir = tempfile::tempdir().unwrap();
        for folder in [r"_vault\Show", "Show"] {
            std::fs::create_dir_all(dir.path().join(folder)).unwrap();
        }
        for name in [r"_vault\a.mp4.vpd", r"_vault\Show\1.mp4.vpd", r"Show\2.mp4.vpd"] {
            std::fs::write(dir.path().join(name), "").unwrap();
        }
        let cards = put_away(dir.path());
        assert_eq!(cards.iter().map(|c| (c.title.as_str(), c.series)).collect::<Vec<_>>(), [("Show", true), ("a", false)]);
        assert!(cards[0].videos[0].path.ends_with(r"_vault\Show\1.mp4.vpd"));
        assert!(cards[0].videos[1].path.ends_with(r"Show\2.mp4.vpd") && !cards[0].videos[1].path.contains("_vault"));
        assert!(cards[1].key.ends_with(r"_vault\a.mp4.vpd") && cards[1].videos[0].path == cards[1].key);
    }

    #[test]
    fn names_and_categories_given_in_the_app_win() {
        let rules = [Rule { name: "Old".into(), words: vec![], hidden: true }];
        let mut catalog = Catalog::default();
        catalog.set(r"C:\films\b.mp4", Entry { name: Some("เรื่องบี".into()), category: Some("Old".into()) });
        catalog.set(r"C:\films\Show\1.mp4", Entry { name: Some("ตอนแรก".into()), category: None });
        let cards = group(Path::new(r"C:\films"), &files(&["a.mp4", "b.mp4", r"Show\1.mp4", r"Show\2.mp4"]), &rules, &catalog);
        let found: Vec<(&str, bool, bool)> = cards.iter().map(|c| (c.title.as_str(), c.named, c.hidden)).collect();
        assert_eq!(found, [("เรื่องบี", true, true), ("Show", false, false), ("a", false, false)]);
        assert_eq!((cards[0].file_title.as_str(), cards[1].videos[0].title.as_str()), ("b", "ตอนแรก"));
    }
}

# VioPlay Phase 2 (Main Page) Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** The app opens on a main page that lists the films of one folder by category and series, and plays them in the phase 1 player.

**Architecture:** All library rules (scan, series, categories, episode order, first-run import) live in `core` and are tested without a window. `src-tauri` gathers a `Page` value and hands it to the UI. The main page is an opaque layer in the existing controls window; it stays mounted while the player is showing, so scroll positions survive.

**Tech Stack:** As phase 1, plus `regex` and `json5` in `core`.

**Spec:** `docs/superpowers/specs/2026-12-27-vioplay-rust-design.md` (sections 5, 7, 8, 9)

## Global Constraints

- Branch `phase2-library`, created from `phase1-player`. Never push.
- Nothing under `..\MyPlayer` or `%APPDATA%\MyPlayer` is written; the old data is only read.
- **Film files and folders are never edited, moved or deleted.**
- File types: `.mp4 .mkv .avi .mov`.
- `categories.json` keeps the old format: `{"categories":[{"name","match":[],"hidden"}]}`, comments and trailing commas allowed, higher rule wins. An unreadable file is never overwritten.
- A category shows at most 2 rows that slide sideways. One chosen category shows all its cards, wrapped.
- UI text is Thai. Logs never contain file names or paths.
- Data in `%APPDATA%\VioPlay`; JSON written as `.tmp` then renamed.
- Every test run of the app redirects `APPDATA` to a scratch folder whose `main_folder` points at generated videos. Never scan the user's folders.
- Commit messages end with `Co-Authored-By: Claude Sonnet 5.6 <noreply@anthropic.com>`.

## Not in this phase

Card pictures (spec §6, phase 3: cards show a plain tile with the title), renaming cards, moving a card to a category by hand, AI, secret room.

## File Structure

```
core/src/episode.rs        season/episode number from a file name
core/src/title.rs          sort key that puts Thai leading vowels after their consonant
core/src/categories.rs     categories.json: load, create, match
core/src/library.rs        scan a folder, group into cards, order them
core/src/lengths.rs        video lengths remembered by path + size + time
core/src/import.rs         first-run copy from the old app (read only)
core/src/playlist.rs       (modify) episode order
core/src/player.rs         (modify) close()
core/src/history.rs        (modify) get(), Clone
core/src/settings.rs       (modify) main_folder
src-tauri/src/library.rs   commands for the main page
src-tauri/src/session.rs   (modify) ask(), close_player, lengths cache
ui/src/lib/sections.ts     filter + sections (pure)
ui/src/lib/Library.svelte  header, category chips, sections, series page
ui/src/lib/Cards.svelte    one row block or wrapped grid of cards
ui/src/App.svelte          (modify) screen switching, keys
```

---

### Task 1: Episode order

**Files:** Create `core/src/episode.rs`, `core/src/title.rs`; modify `core/src/lib.rs`, `core/src/playlist.rs`, `core/Cargo.toml`.

**Interfaces:**
- Produces: `episode::number(name: &str) -> Option<(u32, u32)>` (season, episode); `title::sort_key(name: &str) -> String`; `playlist::episode_order(a: &Path, b: &Path) -> Ordering`. `playlist::videos_beside` returns that order.

- [ ] **Step 1:** `git switch -c phase2-library`; add to `core/Cargo.toml` dependencies `regex = "1"` and `json5 = "0.4"`; add `pub mod episode; pub mod title;` to `lib.rs`.
- [ ] **Step 2:** Write the tests first.

`core/src/episode.rs`:

```rust
#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_the_usual_spellings() {
        for (name, expected) in [
            ("Show S01E02", (1, 2)), ("show_s1e2", (1, 2)), ("Show S02 - E10 Finale", (2, 10)), ("Show 3x07 HDTV", (3, 7)),
            ("Show Season 2 Episode 3", (2, 3)), ("Show EP02", (1, 2)), ("Show E02", (1, 2)), ("Show Ep.02", (1, 2)),
            ("S01E02", (1, 2)), ("ตอนที่ 2", (1, 2)), ("เรื่องดัง ตอน 12", (1, 12)), ("เรื่องดัง ซีซั่นที่ 3 ตอนที่ 1", (3, 1)),
        ] {
            assert_eq!(number(name), Some(expected), "{name}");
        }
    }

    #[test]
    fn leaves_years_sizes_codecs_and_sequels_alone() {
        for name in ["Movie 2026", "Movie 1080p x264", "Movie 1920x1080", "Movie 5.1x265", "Rocky 2", "Show - 02",
                     "Se7en", "Plan E 3", "ตอนพิเศษ", "ตอนที่ ๒"] {
            assert_eq!(number(name), None, "{name}");
        }
    }
}
```

`core/src/title.rs`:

```rust
#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn thai_sorts_by_consonant_not_by_leading_vowel() {
        let mut names = vec!["ขนม", "เกม", "Zoo", "apple", "คน"];
        names.sort_by_key(|n| sort_key(n));
        assert_eq!(names, ["apple", "Zoo", "เกม", "ขนม", "คน"]);
    }
}
```

In `core/src/playlist.rs` tests:

```rust
#[test]
fn episodes_come_in_episode_order_even_when_the_names_do_not() {
    let dir = tempfile::tempdir().unwrap();
    for name in ["Show EP02.mp4", "Show Episode 1.mp4", "Extra.mp4"] {
        std::fs::write(dir.path().join(name), "").unwrap();
    }
    let found: Vec<String> = videos_beside(&dir.path().join("Extra.mp4"))
        .iter().map(|p| p.file_name().unwrap().to_string_lossy().into_owned()).collect();
    assert_eq!(found, ["Show Episode 1.mp4", "Show EP02.mp4", "Extra.mp4"]);
}
```

- [ ] **Step 3:** `cargo test -p vioplay-core` → fails: `number`, `sort_key` not found.
- [ ] **Step 4:** Implement.

`core/src/episode.rs` (above the tests):

```rust
//! Season and episode from a file name. A bare trailing number ("Show - 02") is deliberately not an episode.

use regex::Regex;
use std::sync::LazyLock;

fn pattern(text: &str) -> Regex {
    Regex::new(text).expect("episode pattern")
}

static SEASON_EPISODE: LazyLock<Regex> =
    LazyLock::new(|| pattern(r"(?i)(?:^|[^a-z0-9])s([0-9]{1,2})[ ._-]{0,3}e([0-9]{1,4})(?:[^0-9]|$)"));
static CROSS: LazyLock<Regex> =
    LazyLock::new(|| pattern(r"(?i)(?:^|[^a-z0-9])([0-9]{1,2})x([0-9]{1,3})(?:[^a-z0-9]|$)"));
static ENGLISH: LazyLock<Regex> =
    LazyLock::new(|| pattern(r"(?i)(?:^|[^a-z0-9])(?P<mark>(?:(?:episode|ep)[ ._-]{0,2}|e)(?P<e>[0-9]{1,4}))(?:[^0-9]|$)"));
static THAI: LazyLock<Regex> = LazyLock::new(|| pattern(r"(?P<mark>ตอน(?:ที่)?[ ]*(?P<e>[0-9]{1,4}))(?:[^0-9]|$)"));
static SEASON_BEFORE: LazyLock<Regex> = LazyLock::new(|| {
    pattern(r"(?i)(?:(?:^|[^a-z0-9])(?:season[ ._-]{0,2}|s)|ซีซ[ั่]*น(?:ที่)?[ ]*)([0-9]{1,2})[ ._,:-]*$")
});

pub fn number(name: &str) -> Option<(u32, u32)> {
    for pattern in [&SEASON_EPISODE, &CROSS] {
        for found in pattern.captures_iter(name) {
            let episode = &found[2];
            if episode != "264" && episode != "265" {
                return Some((found[1].parse().ok()?, episode.parse().ok()?));
            }
        }
    }
    let found = ENGLISH.captures(name).or_else(|| THAI.captures(name))?;
    let before = &name[..found.name("mark")?.start()];
    let season = SEASON_BEFORE.captures(before).and_then(|s| s[1].parse().ok()).unwrap_or(1);
    Some((season, found["e"].parse().ok()?))
}
```

`core/src/title.rs`:

```rust
/// Lower case, with each Thai leading vowel (เ แ โ ใ ไ) moved behind the consonant it is read after.
pub fn sort_key(name: &str) -> String {
    let mut chars: Vec<char> = name.to_lowercase().chars().collect();
    let mut i = 0;
    while i + 1 < chars.len() {
        if ('\u{0E40}'..='\u{0E44}').contains(&chars[i]) {
            chars.swap(i, i + 1);
            i += 1;
        }
        i += 1;
    }
    chars.into_iter().collect()
}
```

`core/src/playlist.rs`: add, and end `videos_beside` with this sort:

```rust
/// Episodes by season and number first, everything else by name.
pub fn episode_order(a: &Path, b: &Path) -> Ordering {
    let key = |p: &Path| crate::episode::number(&stem(p)).map_or((1, 0, 0), |(season, episode)| (0, season, episode));
    key(a).cmp(&key(b)).then_with(|| natural(&a.to_string_lossy(), &b.to_string_lossy()))
}

pub fn videos_beside(video: &Path) -> Vec<PathBuf> {
    let mut videos: Vec<PathBuf> = files_beside(video).into_iter().filter(|p| is_video(p)).collect();
    videos.sort_by(|a, b| episode_order(a, b));
    videos
}
```

- [ ] **Step 5:** `cargo test -p vioplay-core` → pass. Commit `feat: episode order`.

### Task 2: Categories

**Files:** Create `core/src/categories.rs`; modify `core/src/lib.rs` (`pub mod categories;`).

**Interfaces:**
- Produces: `Rule { name: String, words: Vec<String> /* "match" */, hidden: bool }`, `load(path) -> Result<Vec<Rule>, String>`, `create(path, &[Rule]) -> io::Result<()>`, `matching(rules, relative_path, title) -> Option<&Rule>`.

- [ ] **Step 1:** Tests.

```rust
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
```

- [ ] **Step 2:** `cargo test -p vioplay-core categories` → fails to compile.
- [ ] **Step 3:** Implement.

```rust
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

const HEADER: &str = "// หมวดหนังของ VioPlay — แก้แล้วกด \"โหลดหมวดใหม่\" ในหน้าหลัก (ไฟล์หนังและโฟลเดอร์ไม่ถูกแตะ)
// name   ชื่อหมวด (ลำดับในไฟล์นี้ = ลำดับบนหน้าหลัก)
// match  คำที่ถ้ามีใน path (นับจากโฟลเดอร์หลัก) หรือชื่อเรื่อง จะเข้าหมวดนี้ หมวดที่อยู่บนชนะ
// hidden true = ไม่แสดงในหน้า \"ทั้งหมด\" (กดปุ่มหมวดเพื่อดู)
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
```

- [ ] **Step 4:** tests pass. Commit `feat: categories.json`.

### Task 3: Scan and group

**Files:** Create `core/src/library.rs`; modify `core/src/lib.rs`.

**Interfaces:**
- Consumes: `categories::{Rule, matching}`, `playlist::{is_video, episode_order}`, `title::sort_key`.
- Produces: `scan(root) -> Option<Vec<PathBuf>>` (None = folder missing); `group(root, files, rules) -> Vec<Card>`;
  `Card { key: String, title: String, category: Option<String>, hidden: bool, series: bool, videos: Vec<Video> }`, `Video { path: String, title: String }`.

- [ ] **Step 1:** Tests.

```rust
#[cfg(test)]
mod tests {
    use super::*;
    use crate::categories::Rule;

    fn files(names: &[&str]) -> Vec<PathBuf> {
        names.iter().map(|n| Path::new(r"C:\films").join(n)).collect()
    }

    #[test]
    fn a_folder_with_two_videos_is_a_series_and_numbered_top_folders_are_categories() {
        let cards = group(Path::new(r"C:\films"), &files(&[
            r"solo.mp4", r"loose\one.mp4", r"Show\Show EP02.mp4", r"Show\Show EP01.mp4",
            r"02_Anime\a.mp4", r"02_Anime\b.mp4", r"Big\Season 1\x1.mp4", r"Big\Season 1\x2.mp4",
        ]), &[]);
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
        let cards = group(Path::new(r"C:\films"), &files(&["a.mp4", "b.mp4", "c.mp4"]), &rules);
        assert_eq!(cards.iter().map(|c| (c.title.as_str(), c.hidden)).collect::<Vec<_>>(), [("b", false), ("a", true), ("c", false)]);
    }

    #[test]
    fn the_name_of_the_main_folder_never_counts() {
        let rules = [Rule { name: "No".into(), words: vec!["films".into()], hidden: false }];
        assert_eq!(group(Path::new(r"C:\films"), &files(&["a.mp4"]), &rules)[0].category, None);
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
}
```

- [ ] **Step 2:** fails to compile.
- [ ] **Step 3:** Implement.

```rust
//! The main page: what is in the folder, as cards. Nothing here changes a file.

use crate::{categories::{self, Rule}, playlist, title::sort_key};
use regex::Regex;
use serde::Serialize;
use std::{collections::BTreeMap, fs, path::{Path, PathBuf}, sync::LazyLock};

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
}

static NUMBERED: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"^\d+_(.+)$").expect("pattern"));
static QUALITY_OR_SEASON: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"(?i)^(\d{3,4}p|4k|8k|uhd|hd|season ?\d+|s\d+)$").expect("pattern"));

/// Links and junctions are not followed, so a folder that points back at itself cannot loop.
pub fn scan(root: &Path) -> Option<Vec<PathBuf>> {
    if !root.is_dir() {
        return None;
    }
    let (mut folders, mut videos) = (vec![root.to_path_buf()], Vec::new());
    while let Some(folder) = folders.pop() {
        let Ok(entries) = fs::read_dir(folder) else { continue };
        for entry in entries.flatten() {
            let Ok(kind) = entry.file_type() else { continue };
            if kind.is_dir() {
                folders.push(entry.path());
            } else if kind.is_file() && playlist::is_video(&entry.path()) {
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

pub fn group(root: &Path, files: &[PathBuf], rules: &[Rule]) -> Vec<Card> {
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

    // categories in the file's order then by name, the uncategorized last; series before single films
    cards.sort_by_cached_key(|c| {
        let rank = c.category.as_ref().and_then(|n| rules.iter().position(|r| r.name.eq_ignore_ascii_case(n))).unwrap_or(rules.len());
        (c.category.is_none(), rank, c.category.as_deref().map(sort_key), !c.series, sort_key(&c.title))
    });
    cards
}
```

- [ ] **Step 4:** tests pass. Commit `feat: scan and group the main folder`.

### Task 4: Remembered data

**Files:** Create `core/src/lengths.rs`, `core/src/import.rs`; modify `lib.rs`, `settings.rs`, `history.rs`, `player.rs`.

**Interfaces:**
- Produces: `Settings.main_folder: Option<String>`; `History: Clone`, `History::get(&Path) -> Option<Entry>`; `Player::close(&mut self)`;
  `lengths::Lengths: Default + Serialize + Deserialize`, `get(&Path) -> Option<i64>`, `put(&Path, i64)`;
  `import::from_old(old: &Path, new: &Path)`.

- [ ] **Step 1:** Tests.

`player.rs`:

```rust
#[test]
fn closing_remembers_the_place_and_stops() {
    let (_dir, a, _) = folder();
    let mut p = player();
    p.open(&a, 0);
    p.engine.time = 30_000;
    p.close();
    assert_eq!(p.history.get(&a).unwrap().position_ms, 30_000);
    assert!(p.engine.calls.contains(&"stop".to_string()));
    let snapshot = p.tick(100);
    assert_eq!((snapshot.title.as_str(), snapshot.playlist.len()), ("", 0));
}
```

`lengths.rs`:

```rust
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
```

`import.rs`:

```rust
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
```

- [ ] **Step 2:** fails to compile.
- [ ] **Step 3:** Implement.

`settings.rs`: add field `pub main_folder: Option<String>,` and `main_folder: None,` in `Default`.

`history.rs`: derive `Clone` on `History`; add
```rust
pub fn get(&self, path: &Path) -> Option<Entry> {
    self.files.get(&Self::key(path)).copied()
}
```

`player.rs`:
```rust
/// Leaves the film: the place is remembered and nothing is loaded any more.
pub fn close(&mut self) {
    self.remember();
    self.engine.stop();
    self.current = None;
    self.files.clear();
    self.next_at = None;
}
```

`lengths.rs`:
```rust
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
```

`import.rs`:
```rust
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
```

- [ ] **Step 4:** `cargo test -p vioplay-core` passes. Commit `feat: main folder, lengths cache, first-run import`.

### Task 5: Commands for the main page

**Files:** Create `src-tauri/src/library.rs`; modify `session.rs`, `main.rs`.

**Interfaces:**
- Produces (commands): `get_library() -> Page`, `set_main_folder(path)`, `edit_categories()`, `lengths(paths) -> Vec<Option<i64>>`, `close_player()`.
  `Page { folder: String, missing: bool, cards: Vec<CardView>, error: Option<String> }`; `CardView` = `Card` flattened plus `progress: Vec<f32>` (one per video, 0..1).

- [ ] **Step 1:** `session.rs`:
  - make `data_folder()` `pub(crate)`;
  - in the player thread, call `vioplay_core::import::from_old(&appdata.join("MyPlayer"), &data)` **before** `store::load`, where `appdata` is `data.parent()`;
  - add

```rust
/// Runs `question` on the player thread and waits for the answer; None when there is no player.
pub(crate) fn ask<T: Send + 'static>(&self, question: impl FnOnce(&mut Player<VlcEngine>) -> T + Send + 'static) -> Option<T> {
    let (tx, rx) = mpsc::channel();
    self.send(move |player, _| {
        let _ = tx.send(question(player));
    });
    rx.recv_timeout(Duration::from_secs(2)).ok()
}

#[tauri::command]
pub fn close_player(session: State<Session>) {
    session.send(|player, _| {
        player.close();
        write(&data_folder(), player);
    });
}
```

  - in `set_settings`, keep the folder: `settings.main_folder = player.settings.main_folder.clone();` inside the closure before assigning;
  - replace the `durations` field with `lengths: Arc<Mutex<Lengths>>` loaded from `data_folder().join("cache").join("lengths.json")`, and move the body of `durations` into

```rust
/// Lengths of files, read once each on a second engine that never plays anything, and kept between runs.
pub(crate) async fn read_lengths(&self, files: Vec<PathBuf>) -> Result<Vec<Option<i64>>, String> {
    let (cache, libvlc) = (self.lengths.clone(), self.libvlc.clone());
    tauri::async_runtime::spawn_blocking(move || {
        let mut engine = None;
        let mut added = false;
        let found = files
            .iter()
            .map(|file| {
                if let Some(known) = cache.lock().ok().and_then(|c| c.get(file)) {
                    return Some(known);
                }
                if engine.is_none() {
                    engine = VlcEngine::new(&libvlc, 0, &[]).ok();
                }
                let length = engine.as_ref().and_then(|e| e.duration_ms(file));
                if let (Some(length), Ok(mut cache)) = (length, cache.lock()) {
                    cache.put(file, length);
                    added = true;
                }
                length
            })
            .collect();
        if added {
            if let Ok(cache) = cache.lock() {
                let _ = store::save(&data_folder().join("cache").join("lengths.json"), &*cache);
            }
        }
        found
    })
    .await
    .map_err(|e| e.to_string())
}
```

  `durations` becomes `session.read_lengths(files).await`.

- [ ] **Step 2:** `src-tauri/src/library.rs`:

```rust
use crate::session::{data_folder, Session};
use serde::Serialize;
use std::path::{Path, PathBuf};
use tauri::State;
use vioplay_core::{categories::{self, Rule}, library::{self, Card}, store};

#[derive(Serialize)]
pub struct CardView {
    #[serde(flatten)]
    card: Card,
    progress: Vec<f32>,
}

#[derive(Serialize)]
pub struct Page {
    folder: String,
    missing: bool,
    cards: Vec<CardView>,
    error: Option<String>,
}

fn main_folder(chosen: Option<String>) -> PathBuf {
    chosen.map(PathBuf::from).unwrap_or_else(|| PathBuf::from(std::env::var_os("USERPROFILE").unwrap_or_default()).join("Videos"))
}

fn categories_file() -> PathBuf {
    data_folder().join("categories.json")
}

#[tauri::command]
pub async fn get_library(session: State<'_, Session>) -> Result<Page, String> {
    let (chosen, history) = session.ask(|p| (p.settings.main_folder.clone(), p.history.clone())).unwrap_or_default();
    tauri::async_runtime::spawn_blocking(move || {
        let root = main_folder(chosen);
        let (rules, error) = match categories::load(&categories_file()) {
            Ok(rules) => (rules, None),
            Err(error) => (Vec::new(), Some(format!("อ่าน categories.json ไม่ได้: {error}"))),
        };
        let files = library::scan(&root);
        let cards = library::group(&root, files.as_deref().unwrap_or(&[]), &rules)
            .into_iter()
            .map(|card| {
                let progress = card
                    .videos
                    .iter()
                    .map(|v| {
                        history
                            .get(Path::new(&v.path))
                            .filter(|e| e.length_ms > 0)
                            .map_or(0.0, |e| (e.position_ms as f32 / e.length_ms as f32).clamp(0.0, 1.0))
                    })
                    .collect();
                CardView { card, progress }
            })
            .collect();
        Page { folder: root.to_string_lossy().into_owned(), missing: files.is_none(), cards, error }
    })
    .await
    .map_err(|e| e.to_string())
}

#[tauri::command]
pub fn set_main_folder(session: State<Session>, path: String) {
    if Path::new(&path).is_dir() {
        session.ask(move |player| {
            player.settings.main_folder = Some(path);
            let _ = store::save(&data_folder().join("settings.json"), &player.settings);
        });
    }
}

/// Opens categories.json in Notepad, first writing one with the categories on the page when there is none.
#[tauri::command]
pub fn edit_categories(names: Vec<String>) -> Result<(), String> {
    let path = categories_file();
    if !path.exists() {
        let rules: Vec<Rule> = names.into_iter().map(|name| Rule { words: vec![name.clone()], name, hidden: false }).collect();
        categories::create(&path, &rules).map_err(|e| e.kind().to_string())?;
    }
    std::process::Command::new("notepad").arg(&path).spawn().map(drop).map_err(|e| e.kind().to_string())
}

#[tauri::command]
pub async fn lengths(session: State<'_, Session>, paths: Vec<String>) -> Result<Vec<Option<i64>>, String> {
    session.read_lengths(paths.into_iter().map(PathBuf::from).collect()).await
}
```

- [ ] **Step 3:** `main.rs`: `mod library;`, register `session::close_player, library::get_library, library::set_main_folder, library::edit_categories, library::lengths`.
- [ ] **Step 4:** `cargo test` passes, `cargo build --release` succeeds. Commit `feat: commands for the main page`.

### Task 6: The main page

**Files:** Create `ui/src/lib/{sections.ts,sections.test.ts,Cards.svelte,Library.svelte}`; modify `ui/src/lib/api.ts`, `ui/src/App.svelte`.

**Interfaces:**
- Consumes: the commands of Task 5.
- Produces: `Library` props `{ hidden: boolean; onPlay(path: string): void; onSettings(): void; onOpenFile(): void }`, exported methods `reload()` and `back(): void` (leaves an open series).

- [ ] **Step 1:** `api.ts`: add

```ts
export interface Video { path: string; title: string }
export interface Card {
  key: string; title: string; category: string | null; hidden: boolean; series: boolean; videos: Video[]; progress: number[];
}
export interface Page { folder: string; missing: boolean; cards: Card[]; error: string | null }
export const emptyPage: Page = { folder: "", missing: false, cards: [], error: null };
```

- [ ] **Step 2:** `sections.test.ts` (write first, run `npm test`, see it fail):

```ts
import { expect, test } from "vitest";
import { chips, sections } from "./sections";
import type { Card } from "./api";

const card = (title: string, category: string | null, hidden = false): Card =>
  ({ key: title, title, category, hidden, series: false, videos: [], progress: [] });
const cards = [card("a", "A"), card("b", "A"), card("s", "S", true), card("z", null)];

test("everything is grouped by category and leaves hidden ones out", () => {
  expect(sections(cards, null).map((s) => [s.title, s.cards.length])).toEqual([["A (2)", 2], ["ไม่มีหมวด (1)", 1]]);
});

test("one category is a single untitled block, hidden or not", () => {
  expect(sections(cards, "S")).toEqual([{ title: null, cards: [cards[2]] }]);
  expect(sections(cards, "")[0].cards).toEqual([cards[3]]);
});

test("chips follow the page order", () => {
  expect(chips(cards)).toEqual([["ทั้งหมด", null], ["A", "A"], ["S", "S"], ["ไม่มีหมวด", ""]]);
});
```

`sections.ts`:

```ts
import type { Card } from "./api";

export interface Section { title: string | null; cards: Card[] }
const NONE = "ไม่มีหมวด";

/** filter: null = everything, "" = no category. */
export function sections(cards: Card[], filter: string | null): Section[] {
  if (filter !== null) return [{ title: null, cards: cards.filter((c) => (c.category ?? "") === filter) }];
  const groups = new Map<string, Card[]>();
  for (const card of cards.filter((c) => !c.hidden)) {
    const name = card.category ?? NONE;
    groups.set(name, [...(groups.get(name) ?? []), card]);
  }
  return [...groups].map(([name, found]) => ({ title: `${name} (${found.length})`, cards: found }));
}

export function chips(cards: Card[]): [string, string | null][] {
  const names = [...new Set(cards.map((c) => c.category).filter((c): c is string => c !== null))];
  const none: [string, string][] = cards.some((c) => c.category === null) ? [[NONE, ""]] : [];
  return [["ทั้งหมด", null], ...names.map((n): [string, string] => [n, n]), ...none];
}
```

- [ ] **Step 3:** `Cards.svelte`:

```svelte
<script lang="ts">
  import { clock } from "./api";

  export interface Tile { key: string; title: string; note: string; progress: number; pick: () => void }
  let { tiles, lengths, slide }: { tiles: Tile[]; lengths: Record<string, number | null>; slide: boolean } = $props();
  let row: HTMLElement;
  const move = (direction: number) => row.scrollBy({ left: direction * Math.max(row.clientWidth - 120, 120), behavior: "smooth" });
</script>

<div class="block">
  <div class={["cards", { slide }]} bind:this={row}>
    {#each tiles as tile (tile.key)}
      <button class="card" title={tile.title} onclick={tile.pick}>
        <span class="picture">
          <span class="play">▶</span>
          <span class="note">{tile.note || (lengths[tile.key] ? clock(lengths[tile.key]!) : "")}</span>
          {#if tile.progress > 0}<span class="progress" style:width="{tile.progress * 100}%"></span>{/if}
        </span>
        <span class="title">{tile.title}</span>
      </button>
    {/each}
  </div>
  {#if slide}
    <button class="arrow left" title="เลื่อนซ้าย" onclick={() => move(-1)}>‹</button>
    <button class="arrow right" title="เลื่อนขวา" onclick={() => move(1)}>›</button>
  {/if}
</div>

<style>
  .block { position: relative; }
  .cards { display: flex; flex-wrap: wrap; gap: 12px; }
  /* two rows, then on to the side */
  .cards.slide { display: grid; grid-auto-flow: column; grid-template-rows: repeat(2, auto); justify-content: start;
                 overflow-x: auto; scrollbar-width: none; }
  .card { width: 220px; padding: 0; border: 0; background: transparent; color: #fff; text-align: left; cursor: pointer; }
  .picture { position: relative; display: block; height: 124px; border-radius: 20px; overflow: hidden;
             background: linear-gradient(135deg, #2b2752, #1a1a2b); }
  .card:hover .picture { outline: 2px solid #7c5cff; outline-offset: -2px; }
  .play { position: absolute; inset: 0; display: grid; place-items: center; font-size: 30px; opacity: 0.6; }
  .note { position: absolute; right: 10px; bottom: 10px; padding: 2px 8px; border-radius: 10px; background: #000c; font-size: 12px; }
  .note:empty { display: none; }
  .progress { position: absolute; left: 0; bottom: 0; height: 4px; background: #7c5cff; }
  .title { display: block; margin-top: 6px; overflow: hidden; white-space: nowrap; text-overflow: ellipsis; }
  .arrow { position: absolute; top: 45%; width: 36px; height: 36px; border: 1px solid #fff4; border-radius: 18px; color: #fff;
           background: #101018d0; font-size: 22px; cursor: pointer; opacity: 0; }
  .block:hover .arrow { opacity: 1; }
  .left { left: 4px; }
  .right { right: 4px; }
</style>
```

- [ ] **Step 4:** `Library.svelte`:

```svelte
<script lang="ts">
  import { tick } from "svelte";
  import { open } from "@tauri-apps/plugin-dialog";
  import { emptyPage, send, type Card, type Page } from "./api";
  import { chips, sections } from "./sections";
  import Cards from "./Cards.svelte";

  let { hidden, onPlay, onSettings, onOpenFile }:
    { hidden: boolean; onPlay: (path: string) => void; onSettings: () => void; onOpenFile: () => void } = $props();
  let page = $state<Page>(emptyPage);
  let filter = $state<string | null>(null);
  let openKey = $state<string | null>(null);
  let lengths = $state<Record<string, number | null>>({});
  let scroller: HTMLElement;
  const scrolled: Record<string, number> = {};
  const series = $derived(page.cards.find((c) => c.key === openKey) ?? null);

  export async function reload() {
    page = (await send("get_library")) as Page;
    if (filter !== null && !chips(page.cards).some(([, f]) => f === filter)) filter = null;
    readLengths(page.cards.filter((c) => !c.series).map((c) => c.videos[0].path));
  }
  export function back() { openKey = null; }

  // a few at a time, so the first cards get their time without waiting for the whole folder
  async function readLengths(paths: string[]) {
    const missing = paths.filter((p) => !(p in lengths));
    for (let i = 0; i < missing.length; i += 20) {
      const batch = missing.slice(i, i + 20);
      const found = (await send("lengths", { paths: batch })) as (number | null)[];
      batch.forEach((path, n) => (lengths[path] = found[n]));
    }
  }

  async function choose(next: string | null) {
    scrolled[filter ?? "*"] = scroller.scrollTop;
    filter = next;
    openKey = null;
    await tick();
    scroller.scrollTop = scrolled[next ?? "*"] ?? 0;
  }

  async function pickFolder() {
    const path = await open({ directory: true, defaultPath: page.folder });
    if (typeof path === "string") { await send("set_main_folder", { path }); await reload(); }
  }

  const tile = (card: Card) => ({
    key: card.series ? card.key : card.videos[0].path,
    title: card.title,
    note: card.series ? `${card.videos.length} ตอน` : "",
    progress: card.series ? card.progress.filter((p) => p >= 0.95).length / card.videos.length : card.progress[0],
    pick: () => {
      if (!card.series) return onPlay(card.videos[0].path);
      openKey = card.key;
      readLengths(card.videos.map((v) => v.path));
    },
  });
  const episodes = (card: Card) =>
    card.videos.map((v, i) => ({ key: v.path, title: v.title, note: "", progress: card.progress[i], pick: () => onPlay(v.path) }));
</script>

<div class={["library", { hidden }]}>
  <header>
    <span class="logo">VioPlay</span>
    <button onclick={pickFolder}>เลือกโฟลเดอร์</button>
    <button onclick={onOpenFile}>เปิดไฟล์</button>
    <button onclick={reload}>สแกนใหม่</button>
    <button onclick={onSettings}>ตั้งค่า</button>
  </header>
  <nav>
    {#each chips(page.cards) as [name, value]}
      <button class={{ chosen: filter === value }} onclick={() => choose(value)}>{name}</button>
    {/each}
    <span class="space"></span>
    <button onclick={() => send("edit_categories", { names: chips(page.cards).map(([, f]) => f).filter(Boolean) })}>แก้หมวด</button>
    <button onclick={reload}>โหลดหมวดใหม่</button>
  </nav>
  {#if page.error}<p class="problem">{page.error}</p>{/if}

  <div class="body">
    <main bind:this={scroller} class={{ hidden: series !== null }}>
      {#if page.missing}<p class="empty">ไม่พบโฟลเดอร์หลัก กด "เลือกโฟลเดอร์"</p>
      {:else if page.folder && page.cards.length === 0}<p class="empty">ยังไม่มีวิดีโอในโฟลเดอร์นี้</p>{/if}
      {#each sections(page.cards, filter) as section (section.title)}
        {#if section.title}<h2>{section.title}</h2>{/if}
        <Cards tiles={section.cards.map(tile)} {lengths} slide={section.title !== null} />
      {/each}
    </main>
    {#if series}
      <main>
        <h2><button onclick={back}>‹ กลับ</button> {series.title}</h2>
        <Cards tiles={episodes(series)} {lengths} slide={false} />
      </main>
    {/if}
  </div>
</div>

<style>
  .library { position: fixed; inset: 0; display: flex; flex-direction: column; padding: 0 32px; background: #12101f; }
  /* hidden, not removed: the page stays where it was scrolled to */
  .hidden { visibility: hidden; }
  header, nav { display: flex; flex-wrap: wrap; align-items: center; gap: 8px; padding: 12px 0 0; }
  .logo { flex: 1; font-size: 22px; font-weight: 600; }
  .space { flex: 1; }
  header button, nav button, h2 button { border: 0; border-radius: 16px; padding: 7px 16px; color: #fff; background: #26223f; cursor: pointer; }
  nav button.chosen { background: #7c5cff; }
  .body { position: relative; flex: 1; margin-top: 12px; }
  main { position: absolute; inset: 0; overflow-y: auto; padding-bottom: 24px; }
  h2 { margin: 12px 0 10px; font-size: 18px; }
  .empty { margin-top: 20vh; text-align: center; opacity: 0.7; }
  .problem { color: #ffb4b4; }
</style>
```

- [ ] **Step 5:** `App.svelte`:
  - `let screen = $state<"starting" | "library" | "player">("starting"); let library: ReturnType<typeof Library>;`
  - `function play(path: string) { screen = "player"; send("open_path", { path }); wake(); }` — `pickFile`, drag-drop and `startup_file` call `play`.
  - `async function toLibrary() { showSettings = false; if (view.fullscreen) await send("toggle_fullscreen"); await send("close_player"); screen = "library"; library.reload(); }`
  - on mount: `send("startup_file").then((path) => { if (path) play(path as string); else screen = "library"; library.reload(); });`
  - `keydown`, after the settings-panel block: `if (screen !== "player") { if (e.code === "Escape" || e.code === "Backspace") library.back(); else if (e.ctrlKey && e.code === "KeyO") pickFile(); return; }`
  - in the `escape` branch: `if (view.fullscreen) send("toggle_fullscreen"); else toLibrary();`
  - `wheel`: first line `if (screen !== "player") return;`
  - markup: render `.picture`, notice, countdown, playlist and `ControlBar` only when `screen === "player"`; add a back button (top left, `title="กลับหน้าหลัก"`, text `‹ หน้าหลัก`, shown when `visible`); always render `<Library bind:this={library} hidden={screen !== "library"} onPlay={play} onSettings={() => (showSettings = true)} onOpenFile={pickFile} />` **before** `SettingsPanel` so the panel is on top.
- [ ] **Step 6:** `npm test && npm run check && npm run build`, `cargo build --release`. Commit `feat: main page`.

### Task 7: Verify the app and document it

**Files:** Modify `README.md`, `docs/window-checklist.md`. Test scripts stay in the scratchpad.

- [ ] **Step 1:** Generate with ffmpeg (short, quiet) in a scratch folder: `solo.mp4`, `02_Anime/a.mp4`, `Show/Show EP02.mkv`, `Show/Show EP01.mkv`, and 30 copies of `solo.mp4` named `many NN.mp4`. Seed `%APPDATA%\MyPlayer\settings.json` (`{"mainFolder":"..."}`) and `categories.json` inside the redirected `APPDATA`; add `{"volume":10}` as `VioPlay\player.json`.
- [ ] **Step 2:** Drive the release exe through the WebView2 debug port (`WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS=--remote-debugging-port=9223`, as in phase 1) and check each:
  1. opens on the main page with the folder taken from the old settings; old files unchanged (compare bytes);
  2. chips and sections match the categories; a hidden category is absent from "ทั้งหมด";
  3. a category row is two cards high and its arrow slides it;
  4. series card says `2 ตอน`; opening it lists EP01 then EP02; `Backspace` returns;
  5. a single card shows its length; clicking plays it;
  6. after playing 5 s and pressing `Escape`, the card shows a progress bar and no sound or picture remains;
  7. scroll the page, play, return: same scroll position (also inside a series);
  8. a broken `categories.json` shows the message and the file is unchanged;
  9. a missing main folder shows the message;
  10. starting with a file argument opens the player; `Escape` goes to the main page;
  11. resize small (640x360) and full screen from the player then back: page fills the window (screenshot).
- [ ] **Step 3:** Run `cargo test`, `npm test`, `npm run check`. Rerun the phase 1 end-to-end checks (they now start in the player through the file argument).
- [ ] **Step 4:** README: main page, `categories.json`, data files (`categories.json`, `cache\`). Checklist: note what was and was not checked. Commit `docs: main page`.
- [ ] **Step 5:** Report to the user and ask them to try it with their own folder before planning phase 3 (pictures).

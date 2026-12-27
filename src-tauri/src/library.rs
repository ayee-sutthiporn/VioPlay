use crate::{secret::Room, session::{data_folder, Session}};
use serde::Serialize;
use std::{path::{Path, PathBuf}, sync::Mutex};
use tauri::State;
use vioplay_core::{catalog::{Catalog, Entry}, categories::{self, Rule}, history::History, library::{self, Card}, store};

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
    /// Every category a card can be moved to.
    categories: Vec<String>,
}

pub(crate) fn with_progress(cards: Vec<Card>, history: &History) -> Vec<CardView> {
    cards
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
        .collect()
}

/// One writer of catalog.json at a time.
static CATALOG: Mutex<()> = Mutex::new(());

fn catalog_file() -> PathBuf {
    data_folder().join("catalog.json")
}

pub(crate) fn load_catalog() -> Catalog {
    store::load(&catalog_file())
}

/// Reads catalog.json, changes it and writes it back.
pub(crate) fn change_catalog(change: impl FnOnce(&mut Catalog)) -> Result<(), String> {
    let _one = CATALOG.lock().map_err(|e| e.to_string())?;
    let mut catalog = load_catalog();
    change(&mut catalog);
    store::save(&catalog_file(), &catalog).map_err(|e| e.kind().to_string())
}

/// What the viewer chose for a card: None leaves that part as the files say.
#[tauri::command]
pub fn set_card(key: String, name: Option<String>, category: Option<String>) -> Result<(), String> {
    change_catalog(|c| c.set(&key, Entry { name, category }))
}

#[tauri::command]
pub fn card_entry(key: String) -> Entry {
    load_catalog().get(&key)
}

pub(crate) fn main_folder(chosen: Option<String>) -> PathBuf {
    chosen.map(PathBuf::from).unwrap_or_else(|| PathBuf::from(std::env::var_os("USERPROFILE").unwrap_or_default()).join("Videos"))
}

fn categories_file() -> PathBuf {
    data_folder().join("categories.json")
}

/// The parser's own message is long and in English; the line number is what helps to mend the file.
fn broken(error: &str) -> String {
    let line = error.split("--> ").nth(1).and_then(|rest| rest.split(':').next());
    match line {
        Some(line) => format!("อ่าน categories.json ไม่ได้ (บรรทัด {line})"),
        None => "อ่าน categories.json ไม่ได้".to_string(),
    }
}

#[tauri::command]
pub async fn get_library(session: State<'_, Session>) -> Result<Page, String> {
    let (chosen, history) = session.ask(|p| (p.settings.main_folder.clone(), p.history.clone())).unwrap_or_default();
    tauri::async_runtime::spawn_blocking(move || {
        let root = main_folder(chosen);
        let (rules, error) = match categories::load(&categories_file()) {
            Ok(rules) => (rules, None),
            Err(error) => (Vec::new(), Some(broken(&error))),
        };
        let files = library::scan(&root);
        let catalog = load_catalog();
        let mut names: Vec<String> = rules.iter().map(|r| r.name.clone()).chain(catalog.categories().map(str::to_string)).collect();
        let cards = library::group(&root, files.as_deref().unwrap_or(&[]), &rules, &catalog)
            ;
        let cards = with_progress(cards, &history);
        names.extend(cards.iter().filter_map(|c| c.card.category.clone()));
        names.extend(["Movie", "Anime", "Series"].map(str::to_string));
        names.sort_by_key(|n| n.to_lowercase());
        names.dedup_by_key(|n| n.to_lowercase());
        Page { folder: root.to_string_lossy().into_owned(), missing: files.is_none(), cards, error, categories: names }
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
pub async fn lengths(session: State<'_, Session>, room: State<'_, Room>, paths: Vec<String>) -> Result<Vec<Option<i64>>, String> {
    let files: Vec<PathBuf> = paths.into_iter().map(PathBuf::from).collect();
    if !files.iter().all(|f| room.allows(f)) {
        return Ok(vec![None; files.len()]);
    }
    session.read_lengths(files).await
}

use crate::{secret::Room, session::{data_folder, Session}};
use serde::Serialize;
use std::{path::{Path, PathBuf}, sync::Mutex};
use tauri::State;
use vioplay_core::{catalog::{Catalog, Entry}, categories::{self, Rule}, folders, history::History, library::{self, Card}, removed::Removed, settings::Settings, store};

#[derive(Serialize)]
pub struct CardView {
    #[serde(flatten)]
    card: Card,
    progress: Vec<f32>,
}

#[derive(Serialize)]
pub struct Page {
    folders: Vec<String>,
    /// Chosen folders that are not there now: a drive not plugged in.
    missing: Vec<String>,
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

fn videos_folder() -> PathBuf {
    PathBuf::from(std::env::var_os("USERPROFILE").unwrap_or_default()).join("Videos")
}

const NOT_READY: &str = "ตัวเล่นไม่พร้อม";

fn chosen_by(settings: &Settings) -> Vec<PathBuf> {
    folders::chosen(&settings.folders, settings.main_folder.as_deref(), &videos_folder())
}

/// The folders the films are in. No answer is never taken for "none chosen": the list could be written over.
/// Every command that comes here is async: the player thread may be waiting for the main one.
pub(crate) fn roots(session: &Session) -> Result<Vec<PathBuf>, String> {
    session.ask(|p| chosen_by(&p.settings)).ok_or_else(|| NOT_READY.to_string())
}

fn removed_file() -> PathBuf {
    data_folder().join("removed.json")
}

fn text(paths: &[PathBuf]) -> Vec<String> {
    paths.iter().map(|p| p.to_string_lossy().into_owned()).collect()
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
    let chosen = roots(&session)?;
    let history = session.ask(|p| p.history.clone()).unwrap_or_default();
    tauri::async_runtime::spawn_blocking(move || {
        let (rules, error) = match categories::load(&categories_file()) {
            Ok(rules) => (rules, None),
            Err(error) => (Vec::new(), Some(broken(&error))),
        };
        let removed: Removed = store::load(&removed_file());
        let (mut found, mut missing) = (Vec::new(), Vec::new());
        for root in &chosen {
            match library::scan(root) {
                Some(mut files) => {
                    removed.leave_out(&mut files);
                    found.push((root.clone(), files));
                }
                None => missing.push(root.clone()),
            }
        }
        let catalog = load_catalog();
        let mut names: Vec<String> = rules.iter().map(|r| r.name.clone()).chain(catalog.categories().map(str::to_string)).collect();
        let cards = with_progress(library::gather(&found, &rules, &catalog), &history);
        names.extend(cards.iter().filter_map(|c| c.card.category.clone()));
        names.extend(["Movie", "Anime", "Series"].map(str::to_string));
        names.sort_by_key(|n| n.to_lowercase());
        names.dedup_by_key(|n| n.to_lowercase());
        Page { folders: text(&chosen), missing: text(&missing), cards, error, categories: names }
    })
    .await
    .map_err(|e| e.to_string())
}

#[tauri::command]
pub async fn film_folders(session: State<'_, Session>) -> Result<Vec<String>, String> {
    Ok(text(&roots(&session)?))
}

/// Changes the list and saves it in one step on the player thread.
fn change_folders<T: Send + 'static>(
    session: &Session,
    change: impl FnOnce(&mut Vec<PathBuf>) -> Option<T> + Send + 'static,
) -> Result<Option<T>, String> {
    session
        .ask(move |player| {
            let mut list = chosen_by(&player.settings);
            let done = change(&mut list);
            if done.is_some() {
                player.settings.folders = text(&list);
                let _ = store::save(&data_folder().join("settings.json"), &player.settings);
            }
            done
        })
        .ok_or_else(|| NOT_READY.to_string())
}

#[tauri::command]
pub async fn add_folder(session: State<'_, Session>, path: String) -> Result<(), String> {
    if !Path::new(&path).is_dir() {
        return Ok(());
    }
    // the Videos folder nobody chose gives way when there is nothing in it
    let empty = library::scan(&videos_folder()).is_none_or(|films| films.is_empty());
    let untouched = session.ask(|p| p.settings.folders.is_empty() && p.settings.main_folder.is_none()).ok_or(NOT_READY)?;
    let added = change_folders(&session, move |list| {
        if empty && untouched {
            list.clear();
        }
        folders::add(list, Path::new(&path)).then_some(())
    })?;
    added.ok_or_else(|| "โฟลเดอร์นี้อยู่ในรายการแล้ว".to_string())
}

/// The last one stays: the app always has somewhere to look.
#[tauri::command]
pub async fn remove_folder(session: State<'_, Session>, path: String) -> Result<(), String> {
    change_folders(&session, move |list| {
        list.retain(|f| f.to_string_lossy() != path);
        (!list.is_empty()).then_some(())
    })?;
    Ok(())
}

fn change_removed(change: impl FnOnce(&mut Removed)) -> Result<(), String> {
    let mut removed: Removed = store::load(&removed_file());
    change(&mut removed);
    store::save(&removed_file(), &removed).map_err(|e| e.kind().to_string())
}

#[tauri::command]
pub fn hide_films(paths: Vec<String>) -> Result<(), String> {
    change_removed(|r| r.add(&paths))
}

#[tauri::command]
pub fn removed_films() -> Vec<String> {
    store::load::<Removed>(&removed_file()).files
}

#[tauri::command]
pub fn restore_films(paths: Vec<String>) -> Result<(), String> {
    change_removed(|r| r.restore(&paths))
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

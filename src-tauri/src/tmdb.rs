//! Asks TMDB about the films on the main page, when the viewer turns that on. Only the title and year of a film are sent;
//! nothing about a film in the secret room ever is.

use crate::{library::roots, session::{data_folder, Session}};
use base64::{engine::general_purpose::STANDARD, Engine as _};
use serde::Serialize;
use std::{fs, io::Read, path::{Path, PathBuf}, sync::Mutex, time::Duration};
use tauri::State;
use vioplay_core::{folders, secret, store, tmdb::{self, Cache, Details, Entry, Groups, Info, Person, Query}};

// a test build asks a server of its own instead
const API: &str = match option_env!("VIOPLAY_TMDB_BASE") {
    Some(base) => base,
    None => "https://api.themoviedb.org",
};
const IMAGES: &str = match option_env!("VIOPLAY_TMDB_BASE") {
    Some(base) => base,
    None => "https://image.tmdb.org",
};
const BUILT_IN: Option<&str> = option_env!("VIOPLAY_TMDB_KEY");
const NO_ANSWER: &str = "ติดต่อ TMDB ไม่ได้";
const BAD_KEY: &str = "TMDB ไม่รับคีย์ ตรวจคีย์ในตั้งค่า";

/// The sizes pictures are asked in: the card's poster, the page's backdrop, a face.
const SIZES: [&str; 3] = ["w342", "w1280", "w185"];

/// One writer of the cache at a time.
static CACHE: Mutex<()> = Mutex::new(());

#[derive(Serialize)]
pub struct View {
    #[serde(flatten)]
    info: Info,
    /// The poster for the card, as a data URL.
    picture: Option<String>,
    /// What the main page sorts the card by, as far as it is known.
    groups: Groups,
}

/// Details are kept by this; the number goes up when more is read from them.
fn stamp(language: &str) -> String {
    format!("3|{language}")
}

fn folder() -> PathBuf {
    data_folder().join("cache").join("tmdb")
}

fn cache_file() -> PathBuf {
    folder().join("info.json")
}

fn change<T>(change: impl FnOnce(&mut Cache) -> T) -> T {
    let _one = CACHE.lock();
    let mut cache: Cache = store::load(&cache_file());
    let result = change(&mut cache);
    let _ = store::save(&cache_file(), &cache);
    result
}

/// None while the viewer has not turned it on, or there is no key to use.
fn key(session: &Session) -> Option<String> {
    let (on, own) = session.ask(|p| (p.settings.tmdb_enabled, p.settings.tmdb_key.clone()))?;
    let key = if own.is_empty() { BUILT_IN.unwrap_or_default().to_string() } else { own };
    (on && !key.is_empty()).then_some(key)
}

#[tauri::command]
pub async fn tmdb_ready(session: State<'_, Session>) -> Result<bool, String> {
    Ok(key(&session).is_some())
}

#[tauri::command]
pub fn tmdb_built_in() -> bool {
    BUILT_IN.is_some()
}

/// A film put away, or in the hidden folder, or outside the chosen folders, is none of TMDB's business.
pub(crate) fn allowed(session: &Session, card: &str) -> bool {
    let card = Path::new(card);
    !secret::is_secret(card)
        && !card.components().any(|c| c.as_os_str() == "_vault")
        && roots(session).is_ok_and(|chosen| folders::holding(&chosen, card).is_some())
}

/// Errors are never passed on as they are: the address they name can hold the key.
fn get(url: &str, key: &str) -> Result<ureq::Response, String> {
    let agent = ureq::AgentBuilder::new().redirects(0).timeout(Duration::from_secs(10)).build();
    // a "read access token" goes in a header, the shorter "API key" in the address
    let request = if key.contains('.') {
        agent.get(url).set("Authorization", &format!("Bearer {key}"))
    } else {
        agent.get(url).query("api_key", key)
    };
    match request.call() {
        Ok(response) if response.status() == 200 => Ok(response),
        Err(ureq::Error::Status(401, _)) => Err(BAD_KEY.into()),
        _ => Err(NO_ANSWER.into()),
    }
}

fn search(key: &str, query: &Query, language: &str) -> Result<Vec<Info>, String> {
    let text = get(&tmdb::search_url(API, query, language), key)?.into_string().map_err(|_| NO_ANSWER)?;
    tmdb::results(&text, query.tv).ok_or_else(|| NO_ANSWER.into())
}

/// A film without a summary in the viewer's language gets the English one.
fn summarised(key: &str, query: &Query, language: &str, mut info: Info) -> Info {
    if info.overview.is_empty() && language != "en-US" {
        if let Ok(english) = search(key, query, "en-US") {
            info.overview = english.into_iter().find(|e| e.id == info.id).map(|e| e.overview).unwrap_or_default();
        }
    }
    info
}

/// A picture of TMDB's, from the cache or fetched into it.
fn image(path: &str, size: &str) -> Option<String> {
    let name = tmdb::image_name(path)?;
    let file = folder().join(format!("{size}-{name}"));
    let bytes = match fs::read(&file) {
        Ok(bytes) => bytes,
        Err(_) => {
            let mut bytes = Vec::new();
            // the image server takes no key
            let agent = ureq::AgentBuilder::new().redirects(0).timeout(Duration::from_secs(10)).build();
            let response = agent.get(&format!("{IMAGES}/t/p/{size}/{name}")).call().ok().filter(|r| r.status() == 200)?;
            response.into_reader().take(4 * 1024 * 1024).read_to_end(&mut bytes).ok()?;
            fs::create_dir_all(folder()).ok()?;
            fs::write(&file, &bytes).ok()?;
            bytes
        }
    };
    let kind = if name.ends_with(".png") { "png" } else { "jpeg" };
    Some(format!("data:image/{kind};base64,{}", STANDARD.encode(bytes)))
}

fn discard(pictures: Vec<String>) {
    for picture in pictures {
        for size in SIZES {
            let _ = fs::remove_file(folder().join(format!("{size}-{picture}")));
        }
        // as version 0.5 named them
        let _ = fs::remove_file(folder().join(picture));
    }
}

fn keep(card: &str, entry: Entry) {
    discard(change(|c| c.set(card, entry)));
}

fn view(card: &str, info: Info, language: &str) -> View {
    let picture = info.poster.as_deref().and_then(|p| image(p, "w342"));
    let cache: Cache = store::load(&cache_file());
    let groups = tmdb::groups(&info.genres, cache.details(card, &stamp(language)), language);
    View { info, picture, groups }
}

/// The details of a card already known; asked once a language.
fn detailed(key: &str, card: &str, info: &Info, language: &str) -> Result<Details, String> {
    let cache: Cache = store::load(&cache_file());
    if let Some(kept) = cache.details(card, &stamp(language)) {
        return Ok(kept.clone());
    }
    let url = tmdb::details_url(API, info.id, info.tv, language);
    let text = get(&url, key)?.into_string().map_err(|_| NO_ANSWER)?;
    let found = tmdb::details(&text, info.tv).ok_or(NO_ANSWER)?;
    change(|c| c.keep_details(card, info.id, &stamp(language), found.clone()));
    Ok(found)
}

async fn blocking<T: Send + 'static>(work: impl FnOnce() -> T + Send + 'static) -> Result<T, String> {
    tauri::async_runtime::spawn_blocking(work).await.map_err(|e| e.to_string())
}

/// What TMDB knows about a card. `title` is what the files call it, or what the viewer renamed it to.
#[tauri::command]
pub async fn film_info(
    session: State<'_, Session>,
    card: String,
    title: String,
    file: String,
    series: bool,
    language: String,
) -> Result<Option<View>, String> {
    let Some(key) = key(&session).filter(|_| allowed(&session, &card)) else { return Ok(None) };
    blocking(move || {
        let tries = tmdb::queries_for(&title, &file, series);
        let Some(query) = tries.first() else { return Ok(None) };
        // the number goes up when the way of searching changes: what was not found is then asked again
        let asked = format!("5|{language}|{}|{}|{}", query.tv, query.year.unwrap_or(0), query.text);
        let known = change(|c| c.known(&card, &asked));
        let info = match known {
            Some(info) => info,
            None => {
                let mut info = None;
                for attempt in &tries {
                    let mut found = search(&key, attempt, &language)?;
                    // a title cut short also names the films before it: only the year asked for will do
                    if attempt.text != query.text && attempt.year.is_some() {
                        found.retain(|i| i.year == attempt.year);
                    }
                    info = tmdb::best(found, query.year).map(|i| summarised(&key, attempt, &language, i));
                    if info.is_some() {
                        break;
                    }
                }
                keep(&card, Entry { info: info.clone(), by_hand: false, asked, details: None });
                info
            }
        };
        Ok(info.map(|i| view(&card, i, &language)))
    })
    .await?
}

/// What the viewer can choose from when the first guess is wrong.
#[tauri::command]
pub async fn film_search(session: State<'_, Session>, text: String, tv: bool, language: String) -> Result<Vec<Info>, String> {
    let Some(key) = key(&session) else { return Ok(Vec::new()) };
    blocking(move || {
        let query = Query { text: text.trim().to_string(), year: None, tv };
        if query.text.is_empty() {
            return Ok(Vec::new());
        }
        Ok(search(&key, &query, &language)?.into_iter().take(8).collect())
    })
    .await?
}

/// The viewer's choice, or that none fits (None). It is not asked about again.
#[tauri::command]
pub async fn film_choose(session: State<'_, Session>, card: String, info: Option<Info>, language: String) -> Result<Option<View>, String> {
    if key(&session).is_none() || !allowed(&session, &card) {
        return Ok(None);
    }
    blocking(move || {
        keep(&card, Entry { info: info.clone(), by_hand: true, asked: String::new(), details: None });
        info.map(|i| view(&card, i, &language))
    })
    .await
}

/// Everything a card is sorted by; None for a card TMDB does not know.
#[tauri::command]
pub async fn film_groups(session: State<'_, Session>, card: String, language: String) -> Result<Option<Groups>, String> {
    let Some(key) = key(&session).filter(|_| allowed(&session, &card)) else { return Ok(None) };
    blocking(move || {
        let cache: Cache = store::load(&cache_file());
        let Some(info) = cache.info(&card) else { return Ok(None) };
        let details = detailed(&key, &card, info, &language)?;
        Ok(Some(tmdb::groups(&info.genres, Some(&details), &language)))
    })
    .await?
}

#[derive(Serialize)]
pub struct Page {
    runtime: Option<u32>,
    genres: Vec<&'static str>,
    directors: Vec<String>,
    cast: Vec<Person>,
}

/// Cast, director and length, for a card already known; asked once a language.
#[tauri::command]
pub async fn film_details(session: State<'_, Session>, card: String, language: String) -> Result<Option<Page>, String> {
    let Some(key) = key(&session).filter(|_| allowed(&session, &card)) else { return Ok(None) };
    blocking(move || {
        let cache: Cache = store::load(&cache_file());
        let Some(info) = cache.info(&card) else { return Ok(None) };
        let details = detailed(&key, &card, info, &language)?;
        let genres = details.genres.iter().filter_map(|g| tmdb::genre_name(*g, &language)).collect();
        Ok(Some(Page { runtime: details.runtime, genres, directors: details.directors, cast: details.cast }))
    })
    .await?
}

/// What TMDB calls a card it knows: the title in the viewer's language, the original one, and the year.
pub(crate) struct Official {
    pub title: String,
    pub original: String,
    pub year: Option<u32>,
}

pub(crate) fn official(session: &Session, card: &str, language: &str) -> Option<Official> {
    let key = key(session).filter(|_| allowed(session, card))?;
    let cache: Cache = store::load(&cache_file());
    let info = cache.info(card)?;
    // without the details the title alone will do
    let original = detailed(&key, card, info, language).map(|d| d.original).unwrap_or_default();
    Some(Official { title: info.title.clone(), original, year: info.year })
}

#[tauri::command]
pub async fn film_image(session: State<'_, Session>, path: String, size: String) -> Result<Option<String>, String> {
    let Some(size) = SIZES.into_iter().find(|s| *s == size).filter(|_| key(&session).is_some()) else { return Ok(None) };
    blocking(move || image(&path, size)).await
}

/// A film put away or deleted leaves nothing behind that names it.
pub(crate) fn forget(cards: &[String]) {
    if !cache_file().is_file() {
        return;
    }
    discard(change(|c| cards.iter().flat_map(|card| c.forget(card)).collect()));
}

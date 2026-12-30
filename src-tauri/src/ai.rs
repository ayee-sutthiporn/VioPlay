//! Asks the local model about one batch of cards and writes its answers to catalog.json. The page drives the batches, so
//! stopping is just not asking for the next one.

use crate::{library::change_catalog, session::Session, subtitles::temp, tmdb::{allowed, official}};
use serde::Deserialize;
use std::{process::Command, sync::atomic::AtomicBool, time::Duration};
use tauri::State;
use vioplay_core::{ai, naming, settings::Settings, subtitle_job, tmdb, translate::{self, Failure}};

#[derive(Deserialize)]
pub struct Named {
    key: String,
    name: String,
    /// What TMDB knows the card by.
    #[serde(default)]
    card: Option<String>,
}

const NOT_SET: &str = "เปิดใช้ AI และเลือกโมเดลในตั้งค่าก่อน";
const NO_ANSWER: &str = "AI ไม่ตอบ ตรวจว่า Ollama เปิดอยู่และมีโมเดลที่เลือก";

fn agent() -> ureq::Agent {
    // a large model partly on the CPU writes about a token a second
    ureq::AgentBuilder::new().redirects(0).timeout(Duration::from_secs(600)).build()
}

fn model(session: &Session) -> Result<(String, String), String> {
    let settings = session.ask(|p| p.settings.clone()).unwrap_or_default();
    let endpoint = ai::local_endpoint(&settings.ai_endpoint).ok_or("ที่อยู่ Ollama ต้องเป็นเครื่องนี้เท่านั้น")?;
    let model = settings.ai_model.filter(|m| settings.ai_enabled && !m.trim().is_empty()).ok_or(NOT_SET)?;
    Ok((endpoint, model))
}

fn ask(endpoint: &str, mut body: serde_json::Value) -> Option<String> {
    let url = format!("{endpoint}/api/chat");
    let send = |body: &serde_json::Value| agent().post(&url).set("Content-Type", "application/json").send_string(&body.to_string());
    let response = match send(&body) {
        // an Ollama that does not know "think" gets a second try
        Err(ureq::Error::Status(400, _)) => {
            body.as_object_mut()?.remove("think");
            send(&body)
        }
        other => other,
    };
    response.ok().filter(|r| r.status() == 200)?.into_string().ok()
}

/// Puts each card into one of `categories`, unless the viewer chose one meanwhile.
#[tauri::command]
pub async fn ai_sort(session: State<'_, Session>, items: Vec<Named>, categories: Vec<String>) -> Result<(), String> {
    let (endpoint, model) = model(&session)?;
    tauri::async_runtime::spawn_blocking(move || {
        let names: Vec<String> = items.iter().map(|i| i.name.clone()).collect();
        let reply = ask(&endpoint, ai::sort_request(&model, &names, &categories)).ok_or(NO_ANSWER)?;
        let found = ai::answers(&reply, "category", names.len()).ok_or(NO_ANSWER)?;
        change_catalog(|catalog| {
            for (item, answer) in items.iter().zip(found) {
                let mut entry = catalog.get(&item.key);
                if let Some(category) = answer.filter(|a| categories.contains(a) && entry.category.is_none()) {
                    entry.category = Some(category);
                    catalog.set(&item.key, entry);
                }
            }
        })
    })
    .await
    .map_err(|e| e.to_string())?
}

/// Claude searching the web, for the titles TMDB has no Thai name for. An empty answer is "not found".
fn web(settings: &Settings, titles: &[(String, Option<u32>)]) -> Result<Vec<Option<String>>, String> {
    let folder = temp();
    std::fs::create_dir_all(&folder).map_err(|e| e.to_string())?;
    let mut command = Command::new("claude");
    command.args(naming::web_args(&settings.subtitle_claude_model)).current_dir(folder);
    let items = subtitle_job::run(command, &naming::web_question(titles), &AtomicBool::new(false))
        .and_then(|reply| translate::claude_items(&reply))
        .map_err(|failure| match failure {
            Failure::Unavailable(text) => format!("Claude CLI: {text}"),
            _ => "Claude CLI ตอบไม่ได้".to_string(),
        })?;
    let mut found = vec![None; titles.len()];
    for (id, text) in items {
        if let Some(slot) = found.get_mut(id) {
            *slot = Some(text).filter(|t| !t.trim().is_empty());
        }
    }
    Ok(found)
}

fn rename(items: &[Named], names: &[Option<String>], replace: bool) -> Result<usize, String> {
    let mut changed = 0;
    change_catalog(|catalog| {
        for (item, name) in items.iter().zip(names) {
            let mut entry = catalog.get(&item.key);
            if let Some(title) = name.as_deref().and_then(|a| ai::renamed(a, &item.name, entry.name.as_deref(), replace)) {
                entry.name = Some(title);
                catalog.set(&item.key, entry);
                changed += 1;
            }
        }
    })?;
    Ok(changed)
}

/// Gives each card a readable title. `replace` is for the one card the viewer asked about. Returns how many got
/// another name.
///
/// In turn: TMDB's title in the viewer's language; Claude's web search, when turned on; TMDB's title as it is; the
/// local model. A card with no `card` is in a hidden category and is told to the local model only.
#[tauri::command]
pub async fn ai_name(session: State<'_, Session>, items: Vec<Named>, replace: bool, language: String) -> Result<usize, String> {
    let settings = session.ask(|p| p.settings.clone()).unwrap_or_default();
    let thai = language.starts_with("th");
    let mut names: Vec<Option<String>> = vec![None; items.len()];
    // kept back until it is known whether the web has something better
    let mut fallback = names.clone();
    let (mut asked, mut titles) = (Vec::new(), Vec::new());
    for (i, item) in items.iter().enumerate() {
        let Some(card) = item.card.as_deref().filter(|c| allowed(&session, c)) else { continue };
        let found = official(&session, card, &language);
        if let Some(film) = &found {
            let name = naming::display(&film.title, &film.original, film.year, &item.name);
            if !thai || naming::has_thai(&film.title) {
                names[i] = Some(name);
                continue;
            }
            fallback[i] = Some(name);
        }
        let title = match &found {
            Some(film) if !film.original.is_empty() => Some((film.original.clone(), film.year)),
            _ => tmdb::query(&item.name, false).map(|q| (q.text, q.year)),
        };
        if let Some(title) = title.filter(|_| settings.ai_web_names && thai) {
            asked.push(i);
            titles.push(title);
        }
    }
    let local = model(&session);
    tauri::async_runtime::spawn_blocking(move || {
        let mut trouble = None;
        if !titles.is_empty() {
            match web(&settings, &titles) {
                Ok(found) => asked.iter().zip(found).for_each(|(i, name)| names[*i] = name),
                Err(e) => trouble = Some(e),
            }
        }
        for (name, spare) in names.iter_mut().zip(fallback) {
            *name = name.take().or(spare);
        }
        let rest: Vec<usize> = (0..items.len()).filter(|i| names[*i].is_none()).collect();
        if !rest.is_empty() {
            let answered = local.and_then(|(endpoint, model)| {
                let files: Vec<String> = rest.iter().map(|i| items[*i].name.clone()).collect();
                let reply = ask(&endpoint, ai::name_request(&model, &files)).ok_or(NO_ANSWER)?;
                Ok(ai::answers(&reply, "title", files.len()).ok_or(NO_ANSWER)?)
            });
            match answered {
                Ok(found) => rest.iter().zip(found).for_each(|(i, name)| names[*i] = name),
                Err(e) => trouble = trouble.or(Some(e)),
            }
        }
        // what was found is kept even when something else failed
        let changed = rename(&items, &names, replace)?;
        match trouble {
            Some(e) => Err(e),
            None => Ok(changed),
        }
    })
    .await
    .map_err(|e| e.to_string())?
}

/// The card takes TMDB's name. Returns 0 when it had it already, or TMDB does not know it.
#[tauri::command]
pub async fn film_name(session: State<'_, Session>, item: Named, language: String) -> Result<usize, String> {
    let name = item.card.as_deref().and_then(|c| official(&session, c, &language))
        .map(|f| naming::display(&f.title, &f.original, f.year, &item.name));
    rename(&[item], &[name], true)
}

/// The models the local Ollama has.
#[tauri::command]
pub async fn ai_models(endpoint: String) -> Result<Vec<String>, String> {
    let endpoint = ai::local_endpoint(&endpoint).ok_or("ที่อยู่ Ollama ต้องเป็นเครื่องนี้เท่านั้น")?;
    tauri::async_runtime::spawn_blocking(move || {
        let reply = agent().get(&format!("{endpoint}/api/tags")).timeout(Duration::from_secs(10)).call().ok().and_then(|r| r.into_string().ok());
        let tags: serde_json::Value = reply.and_then(|r| serde_json::from_str(&r).ok()).ok_or(NO_ANSWER)?;
        Ok(tags["models"].as_array().into_iter().flatten().filter_map(|m| m["name"].as_str().map(str::to_string)).collect())
    })
    .await
    .map_err(|e| e.to_string())?
}

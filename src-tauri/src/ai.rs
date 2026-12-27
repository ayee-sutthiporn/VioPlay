//! Asks the local model about one batch of cards and writes its answers to catalog.json. The page drives the batches, so
//! stopping is just not asking for the next one.

use crate::{library::change_catalog, session::Session};
use serde::Deserialize;
use std::time::Duration;
use tauri::State;
use vioplay_core::ai;

#[derive(Deserialize)]
pub struct Named {
    key: String,
    name: String,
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

/// Gives each card a readable title. `replace` is for the one card the viewer asked about.
#[tauri::command]
pub async fn ai_name(session: State<'_, Session>, items: Vec<Named>, replace: bool) -> Result<(), String> {
    let (endpoint, model) = model(&session)?;
    tauri::async_runtime::spawn_blocking(move || {
        let names: Vec<String> = items.iter().map(|i| i.name.clone()).collect();
        let reply = ask(&endpoint, ai::name_request(&model, &names)).ok_or(NO_ANSWER)?;
        let found = ai::answers(&reply, "title", names.len()).ok_or(NO_ANSWER)?;
        change_catalog(|catalog| {
            for (item, answer) in items.iter().zip(found) {
                let mut entry = catalog.get(&item.key);
                if let Some(title) = answer.and_then(|a| ai::clean_title(&a, &item.name)).filter(|_| replace || entry.name.is_none()) {
                    entry.name = Some(title);
                    catalog.set(&item.key, entry);
                }
            }
        })
    })
    .await
    .map_err(|e| e.to_string())?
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

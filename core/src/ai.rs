//! What is said to a local Ollama model, and what is taken from its answer. Nothing here talks to the network.

use serde_json::{json, Value};

pub const SORT_PROMPT: &str = "You sort video files into categories from their file or folder names. For every id answer the single best category from the allowed list. Animated Japanese shows are anime, live-action episodic shows are series, single films are movies. Answer Unknown when you cannot tell. Answer only in JSON matching the schema.";

pub const NAME_PROMPT: &str = "You turn video file or folder names into clean display titles for a Thai user. Write \"ชื่อไทย (English or original title)\", followed by (year) only when the year is in the name. Remove resolution, source, codec, language tags, release group and episode numbers. Keep season, part and movie numbers, and keep a trailing 4K or 1080p that follows a dash. If the name already has a Thai title, use that one. If you are not sure of the Thai title, answer with the cleaned original title alone: never invent one. If the name is not the title of a film or show, repeat it unchanged. Answer only in JSON matching the schema.";

/// The names are file names as they are, so only a model on this machine may see them: returns its base address.
pub fn local_endpoint(address: &str) -> Option<String> {
    let rest = address.trim().strip_prefix("http://")?;
    let authority = rest.split(['/', '?', '#']).next()?;
    if authority.contains('@') {
        return None;
    }
    let host = match authority.strip_prefix('[') {
        Some(v6) => v6.split_once(']')?.0,
        None => authority.split(':').next()?,
    };
    let port = authority.rsplit_once(':').map(|(_, p)| p).filter(|p| !p.contains(']'));
    let port_ok = port.is_none_or(|p| p.parse::<u16>().is_ok());
    (port_ok && (host.eq_ignore_ascii_case("localhost") || host == "127.0.0.1" || host == "::1")).then(|| format!("http://{authority}"))
}

fn numbered(names: &[String]) -> String {
    names.iter().enumerate().map(|(i, n)| format!("{i}: {n}")).collect::<Vec<_>>().join("\n")
}

fn request(model: &str, system: &str, user: String, field: &str, schema: Value) -> Value {
    json!({
        "model": model, "stream": false, "keep_alive": "2m", "think": false, "options": { "temperature": 0 },
        "format": { "type": "object", "required": ["items"], "properties": { "items": { "type": "array", "items": {
            "type": "object", "required": ["id", field], "properties": { "id": { "type": "integer" }, field: schema } } } } },
        "messages": [ { "role": "system", "content": system }, { "role": "user", "content": user } ],
    })
}

pub fn sort_request(model: &str, names: &[String], categories: &[String]) -> Value {
    let mut allowed = categories.to_vec();
    allowed.push("Unknown".into());
    let user = format!("Allowed categories: {}\n{}", categories.join(", "), numbered(names));
    request(model, SORT_PROMPT, user, "category", json!({ "type": "string", "enum": allowed }))
}

pub fn name_request(model: &str, names: &[String]) -> Value {
    request(model, NAME_PROMPT, numbered(names), "title", json!({ "type": "string" }))
}

/// The answer's `field` for each of `count` ids, or None when the reply is not what was asked for.
pub fn answers(reply: &str, field: &str, count: usize) -> Option<Vec<Option<String>>> {
    let envelope: Value = serde_json::from_str(reply).ok()?;
    let content: Value = serde_json::from_str(envelope["message"]["content"].as_str()?).ok()?;
    let mut found = vec![None; count];
    for item in content["items"].as_array()? {
        if let (Some(id), Some(value)) = (item["id"].as_u64(), item[field].as_str()) {
            if let Some(slot) = found.get_mut(id as usize) {
                *slot = Some(value.to_string());
            }
        }
    }
    Some(found)
}

/// One line of a sensible length that actually differs from the name.
pub fn clean_title(answer: &str, name: &str) -> Option<String> {
    let mut title = answer.split_whitespace().collect::<Vec<_>>().join(" ");
    if let Some((start, quality)) = title.rsplit_once(" - ") {
        let asked_for = format!("- {quality}").to_lowercase();
        if ["4k", "1080p", "2160p", "720p"].contains(&quality.to_lowercase().as_str()) && !name.to_lowercase().contains(&asked_for) {
            title = start.to_string();
        }
    }
    (!title.is_empty() && title.chars().count() <= 150 && title != name).then_some(title)
}

/// What to call the card from now on; None when its name stays as it is.
pub fn renamed(answer: &str, file_name: &str, current: Option<&str>, replace: bool) -> Option<String> {
    clean_title(answer, file_name).filter(|title| (replace || current.is_none()) && current != Some(title.as_str()))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_this_machine_may_be_asked() {
        assert_eq!(local_endpoint(" http://localhost:11434/api ").as_deref(), Some("http://localhost:11434"));
        assert_eq!(local_endpoint("http://[::1]:11434").as_deref(), Some("http://[::1]:11434"));
        assert_eq!(local_endpoint("http://127.0.0.1").as_deref(), Some("http://127.0.0.1"));
        for bad in ["https://localhost", "http://example.com", "http://localhost.evil.com", "http://localhost@evil.com",
                    "http://127.0.0.1:x", "localhost:11434"] {
            assert_eq!(local_endpoint(bad), None, "{bad}");
        }
    }

    #[test]
    fn answers_go_to_their_ids_and_nonsense_is_none() {
        let reply = r#"{"message":{"content":"{\"items\":[{\"id\":1,\"title\":\"B\"},{\"id\":9,\"title\":\"x\"}]}"}}"#;
        assert_eq!(answers(reply, "title", 2), Some(vec![None, Some("B".into())]));
        assert_eq!(answers("{}", "title", 2), None);
        assert_eq!(clean_title("  A\n film ", "a.film"), Some("A film".into()));
        assert_eq!(clean_title("same", "same"), None);
        // a quality the file name did not set apart is the model's own addition
        assert_eq!(clean_title("Film (2026) - 1080p", "Film.2026.1080p.x264"), Some("Film (2026)".into()));
        assert_eq!(clean_title("Film (2026) - 4K", "Film (2026) - 4K"), None);
        assert_eq!(clean_title("หนัง - 4K", "Film (2026) - 4K"), Some("หนัง - 4K".into()));
    }

    #[test]
    fn a_new_name_is_one_the_card_does_not_have_already() {
        assert_eq!(renamed("New", "a.file", None, false), Some("New".into()));
        assert_eq!(renamed("New", "a.file", Some("Old"), true), Some("New".into()));
        assert_eq!(renamed("New", "a.file", Some("Old"), false), None);
        assert_eq!(renamed(" Old ", "a.file", Some("Old"), true), None);
        assert_eq!(renamed("a.file", "a.file", Some("Old"), true), None);
    }

    #[test]
    fn sorting_allows_only_the_known_categories_or_unknown() {
        let body = sort_request("m", &["x".into()], &["Anime".into()]);
        assert_eq!(body["format"]["properties"]["items"]["items"]["properties"]["category"]["enum"], json!(["Anime", "Unknown"]));
        assert_eq!(body["messages"][1]["content"], "Allowed categories: Anime\n0: x");
    }
}

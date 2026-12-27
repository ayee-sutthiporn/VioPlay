use serde::Serialize;

#[derive(Clone, Serialize, PartialEq, Debug)]
pub struct Track {
    pub id: i32,
    pub label: String,
    pub language: Option<String>,
}

const GROUPS: &[&[&str]] = &[
    &["tha", "th", "thai", "ไทย"], &["eng", "en", "english"], &["jpn", "ja", "japanese"], &["kor", "ko", "korean"],
    &["zho", "zh", "chi", "chinese"], &["fra", "fr", "fre", "french"], &["deu", "de", "ger", "german"],
    &["spa", "es", "spanish"], &["ita", "it", "italian"], &["rus", "ru", "russian"], &["vie", "vi", "vietnamese"],
    &["ind", "id", "indonesian"], &["msa", "ms", "may", "malay"], &["hin", "hi", "hindi"], &["por", "pt", "portuguese"],
    &["lao", "lo"], &["khm", "km", "khmer"], &["mya", "my", "bur", "burmese"],
];

pub fn normalize(code: &str) -> String {
    let base = code.trim().split(['-', '_']).next().unwrap_or("").to_lowercase();
    GROUPS.iter().find(|g| g.contains(&base.as_str())).map_or(base, |g| g[0].to_string())
}

pub fn choose(tracks: &[Track], preferred: &[String]) -> Option<i32> {
    preferred.iter().find_map(|wanted| {
        let wanted = normalize(wanted);
        tracks.iter().find(|t| t.language.as_deref().map(normalize) == Some(wanted.clone())).map(|t| t.id)
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn track(id: i32, language: &str) -> Track {
        Track { id, label: String::new(), language: Some(language.into()) }
    }

    #[test]
    fn codes_of_one_language_match() {
        assert_eq!(normalize("th-TH"), "tha");
        assert_eq!(normalize("Thai"), "tha");
        assert_eq!(normalize("en"), "eng");
    }

    #[test]
    fn the_first_preferred_language_that_exists_wins() {
        let tracks = [track(1, "jpn"), track(2, "en"), track(3, "th")];
        let preferred = vec!["tha".to_string(), "eng".to_string()];
        assert_eq!(choose(&tracks, &preferred), Some(3));
        assert_eq!(choose(&tracks[..2], &preferred), Some(2));
        assert_eq!(choose(&tracks[..1], &preferred), None);
    }
}

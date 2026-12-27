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

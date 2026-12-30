//! What TMDB is asked about a card, and what it answers. The asking itself is the app's.

use crate::episode;
use regex::Regex;
use serde::{Deserialize, Serialize};
use std::{collections::BTreeMap, sync::LazyLock};

#[derive(Debug, PartialEq)]
pub struct Query {
    pub text: String,
    pub year: Option<u32>,
    pub tv: bool,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Info {
    pub id: u64,
    pub tv: bool,
    pub title: String,
    #[serde(default)]
    pub overview: String,
    pub year: Option<u32>,
    #[serde(default)]
    pub rating: f32,
    pub poster: Option<String>,
    pub backdrop: Option<String>,
    /// TMDB's numbers, the leading one first.
    #[serde(default)]
    pub genres: Vec<u32>,
}

/// The same list TMDB serves, which lacks names in some languages.
const GENRES: [(u32, [&str; 3]); 27] = [
    (28, ["แอ็กชัน", "Action", "动作"]),
    (12, ["ผจญภัย", "Adventure", "冒险"]),
    (16, ["แอนิเมชัน", "Animation", "动画"]),
    (35, ["ตลก", "Comedy", "喜剧"]),
    (80, ["อาชญากรรม", "Crime", "犯罪"]),
    (99, ["สารคดี", "Documentary", "纪录"]),
    (18, ["ดราม่า", "Drama", "剧情"]),
    (10751, ["ครอบครัว", "Family", "家庭"]),
    (14, ["แฟนตาซี", "Fantasy", "奇幻"]),
    (36, ["ประวัติศาสตร์", "History", "历史"]),
    (27, ["สยองขวัญ", "Horror", "恐怖"]),
    (10402, ["ดนตรี", "Music", "音乐"]),
    (9648, ["ลึกลับ", "Mystery", "悬疑"]),
    (10749, ["โรแมนติก", "Romance", "爱情"]),
    (878, ["ไซไฟ", "Science Fiction", "科幻"]),
    (10770, ["หนังโทรทัศน์", "TV Movie", "电视电影"]),
    (53, ["ระทึกขวัญ", "Thriller", "惊悚"]),
    (10752, ["สงคราม", "War", "战争"]),
    (37, ["คาวบอย", "Western", "西部"]),
    (10759, ["แอ็กชันผจญภัย", "Action & Adventure", "动作冒险"]),
    (10762, ["เด็ก", "Kids", "儿童"]),
    (10763, ["ข่าว", "News", "新闻"]),
    (10764, ["เรียลลิตี้", "Reality", "真人秀"]),
    (10765, ["ไซไฟและแฟนตาซี", "Sci-Fi & Fantasy", "科幻奇幻"]),
    (10766, ["ละคร", "Soap", "肥皂剧"]),
    (10767, ["ทอล์กโชว์", "Talk", "脱口秀"]),
    (10768, ["สงครามและการเมือง", "War & Politics", "战争政治"]),
];

const ANIME: [&str; 3] = ["อนิเมะ", "Anime", "日本动画"];
/// By original language: the nearest TMDB says about where every title is from.
const ORIGINS: [(&str, [&str; 3]); 11] = [
    ("th", ["ไทย", "Thai", "泰国"]),
    ("en", ["ฝรั่ง", "English", "英语"]),
    ("ja", ["ญี่ปุ่น", "Japanese", "日本"]),
    ("ko", ["เกาหลี", "Korean", "韩国"]),
    ("zh", ["จีน", "Chinese", "华语"]),
    ("cn", ["จีน", "Chinese", "华语"]),
    ("hi", ["อินเดีย", "Indian", "印度"]),
    ("fr", ["ฝรั่งเศส", "French", "法国"]),
    ("es", ["สเปน", "Spanish", "西班牙语"]),
    ("de", ["เยอรมัน", "German", "德国"]),
    ("id", ["อินโดนีเซีย", "Indonesian", "印尼"]),
];

fn column(language: &str) -> usize {
    match language.get(..2) {
        Some("th") => 0,
        Some("zh") => 2,
        _ => 1,
    }
}

/// What a genre is called, in the language the app asks TMDB in.
pub fn genre_name(id: u32, language: &str) -> Option<&'static str> {
    let column = column(language);
    GENRES.iter().find(|(known, _)| *known == id).map(|(_, names)| names[column])
}

#[derive(Clone, Serialize, Deserialize)]
pub struct Entry {
    /// None: TMDB had nothing, or the viewer said none of it fits.
    pub info: Option<Info>,
    /// Chosen by the viewer: never asked again.
    pub by_hand: bool,
    pub asked: String,
    /// The language they are in, and the details.
    #[serde(default)]
    pub details: Option<(String, Details)>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Person {
    pub name: String,
    #[serde(default)]
    pub role: String,
    pub photo: Option<String>,
}

/// What only a film's own page shows.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Details {
    pub runtime: Option<u32>,
    pub genres: Vec<u32>,
    pub directors: Vec<String>,
    pub cast: Vec<Person>,
    /// The language it was made in, as TMDB writes it ("ja").
    #[serde(default)]
    pub language: String,
    /// The title in that language.
    #[serde(default)]
    pub original: String,
    /// The set of films it is one of.
    #[serde(default)]
    pub collection: Option<String>,
    #[serde(default)]
    pub keywords: Vec<String>,
}

/// What the main page sorts one card by.
#[derive(Debug, Default, PartialEq, Serialize)]
pub struct Groups {
    pub genres: Vec<&'static str>,
    /// Anime, or the country whose language it was made in.
    pub origin: Option<&'static str>,
    pub collection: Option<String>,
    pub keywords: Vec<String>,
    /// Animated, whether a film or a show.
    pub cartoon: bool,
}

/// Shows have genres of their own that are two of a film's in one; the page sorts both alike.
fn parts(genre: u32) -> Vec<u32> {
    match genre {
        10759 => vec![28, 12],
        10765 => vec![878, 14],
        10768 => vec![10752],
        other => vec![other],
    }
}

const ANIMATION: u32 = 16;

/// Without details only the genres are known.
pub fn groups(genres: &[u32], details: Option<&Details>, language: &str) -> Groups {
    let origin = details.and_then(|d| {
        if d.language == "ja" && genres.contains(&ANIMATION) {
            return Some(ANIME[column(language)]);
        }
        ORIGINS.iter().find(|(code, _)| *code == d.language).map(|(_, names)| names[column(language)])
    });
    let mut names = Vec::new();
    for name in genres.iter().flat_map(|g| parts(*g)).filter_map(|g| genre_name(g, language)) {
        if !names.contains(&name) {
            names.push(name);
        }
    }
    Groups {
        genres: names,
        cartoon: genres.contains(&ANIMATION),
        origin,
        collection: details.and_then(|d| d.collection.clone()),
        keywords: details.map(|d| d.keywords.clone()).unwrap_or_default(),
    }
}

pub fn details_url(base: &str, id: u64, tv: bool, language: &str) -> String {
    let (kind, credits) = if tv { ("tv", "aggregate_credits") } else { ("movie", "credits") };
    format!("{base}/3/{kind}/{id}?language={language}&append_to_response={credits},keywords")
}

/// The answer about one film or show; None when it is not one.
pub fn details(json: &str, tv: bool) -> Option<Details> {
    let value: serde_json::Value = serde_json::from_str(json).ok()?;
    value["id"].as_u64()?;
    let list = |v: &serde_json::Value| v.as_array().cloned().unwrap_or_default();
    let text = |v: &serde_json::Value| v.as_str().filter(|s| !s.is_empty()).map(str::to_string);
    let number = |v: &serde_json::Value| v.as_u64().and_then(|n| u32::try_from(n).ok()).filter(|n| *n > 0);
    let credits = &value[if tv { "aggregate_credits" } else { "credits" }];
    let directors = if tv {
        list(&value["created_by"]).iter().filter_map(|p| text(&p["name"])).collect()
    } else {
        list(&credits["crew"]).iter().filter(|p| p["job"] == "Director").filter_map(|p| text(&p["name"])).collect()
    };
    let cast = list(&credits["cast"])
        .iter()
        .filter_map(|p| {
            // a show lists every part a person played in it
            let role = if tv { &p["roles"][0]["character"] } else { &p["character"] };
            Some(Person { name: text(&p["name"])?, role: text(role).unwrap_or_default(), photo: text(&p["profile_path"]) })
        })
        .take(12)
        .collect();
    Some(Details {
        runtime: number(if tv { &value["episode_run_time"][0] } else { &value["runtime"] }),
        genres: list(&value["genres"]).iter().filter_map(|g| number(&g["id"])).collect(),
        directors,
        cast,
        language: text(&value["original_language"]).unwrap_or_default(),
        original: text(&value[if tv { "original_name" } else { "original_title" }]).unwrap_or_default(),
        collection: text(&value["belongs_to_collection"]["name"]),
        // films and shows list them under different names
        keywords: list(&value["keywords"][if tv { "results" } else { "keywords" }]).iter().filter_map(|k| text(&k["name"])).collect(),
    })
}

/// What is known already, by the card's path in lower case.
#[derive(Clone, Default, Serialize, Deserialize)]
#[serde(transparent)]
pub struct Cache {
    entries: BTreeMap<String, Entry>,
}

static BRACKETS: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"\[[^\]]*\]|\{[^}]*\}").expect("pattern"));
/// Where the title stops and what is said about the file begins.
static TAGS: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"(?i)\b(480p|720p|1080p|2160p|4k|uhd|blu-?ray|brrip|bdrip|web-?dl|webrip|hdtv|dvdrip|hdrip|x26[45]|h26[45]|hevc|remux|season \d+|s\d{1,2}(e\d+)?|ep ?\d+|e\d{2,})\b|พากย์|ซับไทย|บรรยายไทย|ตอนที่|ซีซั่น")
        .expect("pattern")
});
static PAIR: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"^\s*([^(\[{]+?)\s*\(([^()]*[^\d\s()][^()]*)\)").expect("pattern"));
static NUMBER: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"\d+").expect("pattern"));

/// The title and year in a file or folder name; None when nothing is left to search for.
pub fn query(name: &str, series: bool) -> Option<Query> {
    let tv = series || episode::number(name).is_some();
    // "Show — Season 2" is how a card of one season is called
    let name = name.split(" — ").next().unwrap_or(name);
    let mut text = BRACKETS.replace_all(name, " ").replace(['.', '_'], " ").trim().to_string();
    // a number the name begins with is the title's own
    let year = NUMBER
        .find_iter(&text)
        .filter(|n| n.start() > 0 && n.len() == 4 && (n.as_str().starts_with("19") || n.as_str().starts_with("20")))
        .last()
        .map(|n| (n.start(), n.as_str().parse().ok()));
    if let Some((at, _)) = year {
        text.truncate(at);
    }
    if let Some(tag) = TAGS.find(&text) {
        text.truncate(tag.start());
    }
    let text = text.replace(['(', ')'], " ").split_whitespace().collect::<Vec<_>>().join(" ");
    let text = text.trim_matches([' ', '-', ',']).to_string();
    (text.chars().count() > 1).then(|| Query { text, year: year.and_then(|(_, y)| y), tv })
}

/// What to try in turn until something is found.
pub fn queries(name: &str, series: bool) -> Vec<Query> {
    let Some(full) = query(name, series) else { return Vec::new() };
    let again = |text: &str, year| Query { text: text.to_string(), year, tv: full.tv };
    let mut tries = Vec::new();
    if full.year.is_some() {
        tries.push(again(&full.text, None));
        if let Some((start, _)) = full.text.split_once(" - ") {
            tries.push(again(start, full.year));
        }
    }
    // "ชื่อไทย (Original title) (year)", as cards are named: each title is searched by itself
    if let Some(pair) = PAIR.captures(name) {
        for text in [&pair[2], &pair[1]] {
            if let Some(found) = query(text, full.tv) {
                tries.push(again(&found.text, full.year));
            }
        }
    }
    tries.insert(0, full);
    tries
}

/// The card's name first, which the viewer may have set to put a match right; then what its files call it.
pub fn queries_for(name: &str, file: &str, series: bool) -> Vec<Query> {
    let mut tries = queries(name, series);
    for query in queries(file, series) {
        if !tries.contains(&query) {
            tries.push(query);
        }
    }
    tries
}

pub fn search_url(base: &str, query: &Query, language: &str) -> String {
    let escaped: String = query
        .text
        .bytes()
        .map(|b| if b.is_ascii_alphanumeric() || b"-_.~".contains(&b) { (b as char).to_string() } else { format!("%{b:02X}") })
        .collect();
    let (kind, year_name) = if query.tv { ("tv", "first_air_date_year") } else { ("movie", "year") };
    let year = query.year.map(|y| format!("&{year_name}={y}")).unwrap_or_default();
    format!("{base}/3/search/{kind}?query={escaped}&include_adult=false&language={language}{year}")
}

/// The answer to a search; None when it is not one.
pub fn results(json: &str, tv: bool) -> Option<Vec<Info>> {
    let value: serde_json::Value = serde_json::from_str(json).ok()?;
    let text = |v: &serde_json::Value| v.as_str().filter(|s| !s.is_empty()).map(str::to_string);
    let found = value.get("results")?.as_array()?;
    Some(
        found
            .iter()
            .filter_map(|r| {
                Some(Info {
                    id: r["id"].as_u64()?,
                    tv,
                    title: text(&r[if tv { "name" } else { "title" }])?,
                    overview: text(&r["overview"]).unwrap_or_default(),
                    year: r[if tv { "first_air_date" } else { "release_date" }].as_str().and_then(|d| d.get(..4)?.parse().ok()),
                    rating: r["vote_average"].as_f64().unwrap_or(0.0) as f32,
                    poster: text(&r["poster_path"]),
                    backdrop: text(&r["backdrop_path"]),
                    genres: r["genre_ids"].as_array().into_iter().flatten().filter_map(|g| g.as_u64()?.try_into().ok()).collect(),
                })
            })
            .collect(),
    )
}

/// The first of the year asked for, else the first.
pub fn best(found: Vec<Info>, year: Option<u32>) -> Option<Info> {
    let at = year.and_then(|y| found.iter().position(|i| i.year == Some(y))).unwrap_or(0);
    found.into_iter().nth(at)
}

/// The file name of a picture, only if it can be nothing but a file name.
pub fn image_name(path: &str) -> Option<&str> {
    let name = path.strip_prefix('/')?;
    let (stem, kind) = name.split_once('.')?;
    let plain = !stem.is_empty() && stem.chars().all(|c| c.is_ascii_alphanumeric() || c == '_' || c == '-');
    (plain && matches!(kind, "jpg" | "png")).then_some(name)
}

impl Cache {
    /// What was found for the card, unless it has to be asked again.
    pub fn known(&self, key: &str, asked: &str) -> Option<Option<Info>> {
        let entry = self.entries.get(&key.to_lowercase())?;
        (entry.by_hand || entry.asked == asked).then(|| entry.info.clone())
    }

    /// Returns the pictures the card had that nothing uses now.
    pub fn set(&mut self, key: &str, entry: Entry) -> Vec<String> {
        let old = self.entries.insert(key.to_lowercase(), entry);
        self.unused(old.iter().flat_map(pictures).collect())
    }

    /// Keeps the details with the card, if it is still about the same film.
    pub fn keep_details(&mut self, key: &str, id: u64, language: &str, details: Details) {
        if let Some(entry) = self.entries.get_mut(&key.to_lowercase()) {
            if entry.info.as_ref().is_some_and(|i| i.id == id) {
                entry.details = Some((language.to_string(), details));
            }
        }
    }

    pub fn details(&self, key: &str, language: &str) -> Option<&Details> {
        let (kept, details) = self.entries.get(&key.to_lowercase())?.details.as_ref()?;
        (kept == language).then_some(details)
    }

    fn unused(&self, mut pictures_of_gone: Vec<String>) -> Vec<String> {
        let used: Vec<String> = self.entries.values().flat_map(pictures).collect();
        pictures_of_gone.retain(|p| !used.contains(p));
        pictures_of_gone.sort();
        pictures_of_gone.dedup();
        pictures_of_gone
    }

    /// What was found for the card, however it was asked.
    pub fn info(&self, key: &str) -> Option<&Info> {
        self.entries.get(&key.to_lowercase())?.info.as_ref()
    }

    /// Forgets the card and whatever is inside it. Returns the pictures nothing else uses.
    pub fn forget(&mut self, key: &str) -> Vec<String> {
        let key = key.to_lowercase();
        let inside = format!("{key}\\");
        let mut gone = Vec::new();
        self.entries.retain(|k, entry| {
            let forgotten = *k == key || k.starts_with(&inside);
            if forgotten {
                gone.extend(pictures(entry));
            }
            !forgotten
        });
        self.unused(gone)
    }
}

/// The file names of every picture a card can have on disk.
fn pictures(entry: &Entry) -> Vec<String> {
    let film = entry.info.iter().flat_map(|i| [&i.poster, &i.backdrop]).flatten();
    let faces = entry.details.iter().flat_map(|(_, d)| d.cast.iter().filter_map(|p| p.photo.as_ref()));
    film.chain(faces).filter_map(|p| image_name(p).map(str::to_string)).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn q(text: &str, year: Option<u32>, tv: bool) -> Option<Query> {
        Some(Query { text: text.into(), year, tv })
    }

    #[test]
    fn the_title_and_year_are_cut_out_of_a_file_name() {
        assert_eq!(query("The.Long.Road.2019.1080p.BluRay.x264-GRP", false), q("The Long Road", Some(2019), false));
        assert_eq!(query("Night Train (2004) [พากย์ไทย]", false), q("Night Train", Some(2004), false));
        assert_eq!(query("[Group] Blue Sky 720p", false), q("Blue Sky", None, false));
        assert_eq!(query("2001 A Voyage 1968", false), q("2001 A Voyage", Some(1968), false));
        assert_eq!(query("1917", false), q("1917", None, false));
        assert_eq!(query("Show — Season 2", true), q("Show", None, true));
        assert_eq!(query("Show.S01E02.720p.WEB-DL", false), q("Show", None, true));
        assert_eq!(query("เรื่องดัง ตอนที่ 3", false), q("เรื่องดัง", None, true));
        assert_eq!(query("Charlotte's Web", false), q("Charlotte's Web", None, false));
        assert_eq!(query("1080p", false), None);
        assert_eq!(query("[x]", false), None);
    }

    #[test]
    fn a_long_title_is_tried_again_shorter() {
        let found = queries("[Movie] Paper Kite Monogatari - Umi no Uta-hen (2026) [JT]", false);
        let tried: Vec<(&str, Option<u32>)> = found.iter().map(|q| (q.text.as_str(), q.year)).collect();
        // the year in a file name may be another than TMDB's; a title cut short is only trusted with its year
        assert_eq!(tried, [("Paper Kite Monogatari - Umi no Uta-hen", Some(2026)), ("Paper Kite Monogatari - Umi no Uta-hen", None),
                           ("Paper Kite Monogatari", Some(2026))]);
        assert_eq!(queries("Night - Day", false).len(), 1);
        assert!(queries("1080p", false).is_empty());
    }

    #[test]
    fn a_name_with_both_titles_is_searched_by_each() {
        let tried: Vec<(String, Option<u32>)> = queries("ว่าว (Paper Kite) (2019)", false).into_iter().map(|q| (q.text, q.year)).collect();
        for wanted in [("Paper Kite", Some(2019)), ("ว่าว", Some(2019))] {
            assert!(tried.contains(&(wanted.0.to_string(), wanted.1)), "{wanted:?} in {tried:?}");
        }
        assert!(queries("ว่าว (Paper Kite)", false).iter().any(|q| q.text == "Paper Kite" && q.year.is_none()));
    }

    #[test]
    fn a_renamed_card_that_finds_nothing_is_searched_by_its_file() {
        let tried: Vec<String> = queries_for("My own words", "Paper.Kite.2019.1080p", false).into_iter().map(|q| q.text).collect();
        assert_eq!(tried, ["My own words", "Paper Kite", "Paper Kite"]);
        assert_eq!(queries_for("Sky", "Sky", false).len(), 1);
    }

    #[test]
    fn the_search_address_carries_no_key_and_escapes_the_title() {
        let url = search_url("http://h", &Query { text: "A & B ก".into(), year: Some(2001), tv: false }, "th-TH");
        assert_eq!(url, "http://h/3/search/movie?query=A%20%26%20B%20%E0%B8%81&include_adult=false&language=th-TH&year=2001");
        let url = search_url("http://h", &Query { text: "S".into(), year: Some(2001), tv: true }, "en-US");
        assert_eq!(url, "http://h/3/search/tv?query=S&include_adult=false&language=en-US&first_air_date_year=2001");
    }

    #[test]
    fn reads_films_and_shows_and_prefers_the_year() {
        let films = r#"{"results":[
            {"id":1,"title":"One","release_date":"1990-05-01","vote_average":6.25,"poster_path":"/a.jpg","backdrop_path":null},
            {"id":2,"title":"Two","release_date":"2004-01-01","overview":"o"}]}"#;
        let found = results(films, false).unwrap();
        assert_eq!((found[0].year, found[0].rating, found[0].poster.as_deref()), (Some(1990), 6.25, Some("/a.jpg")));
        assert_eq!(best(found.clone(), Some(2004)).unwrap().id, 2);
        assert_eq!(best(found.clone(), Some(1800)).unwrap().id, 1);
        let shows = results(r#"{"results":[{"id":3,"name":"Three","first_air_date":""}]}"#, true).unwrap();
        assert_eq!((shows[0].title.as_str(), shows[0].year, shows[0].tv), ("Three", None, true));
        assert_eq!(best(Vec::new(), None), None);
        assert_eq!(results(r#"{"status_message":"Invalid API key"}"#, false), None);
    }

    #[test]
    fn a_genre_has_a_name_in_each_language_of_the_app() {
        let found = results(r#"{"results":[{"id":1,"title":"One","genre_ids":[878,28]}]}"#, false).unwrap();
        assert_eq!(found[0].genres, [878, 28]);
        assert_eq!(genre_name(878, "th-TH"), Some("ไซไฟ"));
        assert_eq!(genre_name(878, "en-US"), Some("Science Fiction"));
        assert_eq!(genre_name(10759, "zh-CN"), Some("动作冒险"));
        assert_eq!(genre_name(1, "th-TH"), None);
    }

    #[test]
    fn reads_what_a_film_is_sorted_by() {
        let film = details(r#"{"id":7,"original_language":"ja","belongs_to_collection":{"name":"Kite Collection"},
            "keywords":{"keywords":[{"name":"isekai"},{"name":""}]}}"#, false).unwrap();
        assert_eq!((film.language.as_str(), film.collection.as_deref()), ("ja", Some("Kite Collection")));
        assert_eq!(film.keywords, ["isekai"]);
        let show = details(r#"{"id":8,"original_language":"ko","keywords":{"results":[{"name":"time travel"}]}}"#, true).unwrap();
        assert_eq!((show.collection.as_deref(), show.keywords.as_slice()), (None, &["time travel".to_string()][..]));
        let found = groups(&[16, 35], Some(&film), "th-TH");
        assert_eq!((found.genres.as_slice(), found.origin), (&["แอนิเมชัน", "ตลก"][..], Some("อนิเมะ")));
        assert_eq!(found.collection.as_deref(), Some("Kite Collection"));
        assert_eq!(groups(&[18], Some(&film), "en-US").origin, Some("Japanese"));
        assert_eq!(groups(&[16], Some(&show), "zh-CN").origin, Some("韩国"));
        assert_eq!(groups(&[18], Some(&Details { language: "xx".into(), ..Details::default() }), "en-US").origin, None);
        assert_eq!(groups(&[18, 1], None, "en-US"), Groups { genres: vec!["Drama"], ..Groups::default() });
    }

    #[test]
    fn a_show_is_sorted_by_the_same_genres_as_a_film() {
        let found = groups(&[10759, 28, 10765, 16], None, "en-US");
        assert_eq!(found.genres, ["Action", "Adventure", "Science Fiction", "Fantasy", "Animation"]);
        assert!(found.cartoon);
        assert!(!groups(&[10768], None, "en-US").cartoon);
    }

    #[test]
    fn reads_the_cast_and_crew_of_films_and_shows() {
        assert_eq!(details_url("http://h", 7, false, "th-TH"), "http://h/3/movie/7?language=th-TH&append_to_response=credits,keywords");
        assert_eq!(details_url("http://h", 8, true, "en-US"), "http://h/3/tv/8?language=en-US&append_to_response=aggregate_credits,keywords");
        let cast: Vec<String> = (0..20).map(|n| format!(r#"{{"name":"a{n}","character":"c{n}","profile_path":"/p{n}.jpg"}}"#)).collect();
        let film = format!(r#"{{"id":7,"runtime":101,"genres":[{{"id":18}}],"credits":{{"cast":[{}],
            "crew":[{{"name":"Dee","job":"Director"}},{{"name":"Pat","job":"Producer"}}]}}}}"#, cast.join(","));
        let found = details(&film, false).unwrap();
        assert_eq!((found.runtime, found.genres.as_slice(), found.directors.as_slice()), (Some(101), &[18][..], &["Dee".to_string()][..]));
        assert_eq!(found.cast.len(), 12);
        assert_eq!(found.cast[0], Person { name: "a0".into(), role: "c0".into(), photo: Some("/p0.jpg".into()) });
        let show = details(r#"{"id":8,"episode_run_time":[24],"created_by":[{"name":"Sam"}],
            "aggregate_credits":{"cast":[{"name":"Bo","roles":[{"character":"Hero"}],"profile_path":null}]}}"#, true).unwrap();
        assert_eq!((show.runtime, show.directors.as_slice()), (Some(24), &["Sam".to_string()][..]));
        assert_eq!(show.cast[0], Person { name: "Bo".into(), role: "Hero".into(), photo: None });
        assert_eq!(details(r#"{"status_message":"no"}"#, false), None);
    }

    #[test]
    fn details_stay_with_their_film_and_their_faces_go_with_it() {
        let info = |id: u64| Info { id, tv: false, title: "t".into(), overview: String::new(), year: None, rating: 0.0,
                                    poster: Some(format!("/{id}.jpg")), backdrop: None, genres: Vec::new() };
        let of = |id| Entry { info: Some(info(id)), by_hand: false, asked: String::new(), details: None };
        let face = |photo: &str| Details { cast: vec![Person { name: "a".into(), role: String::new(), photo: Some(photo.into()) }], ..Details::default() };
        let mut cache = Cache::default();
        assert!(cache.set(r"D:\a.mp4", of(1)).is_empty());
        cache.set(r"D:\b.mp4", of(2));
        cache.keep_details(r"D:\A.mp4", 1, "th-TH", face("/shared.jpg"));
        cache.keep_details(r"D:\b.mp4", 2, "th-TH", face("/shared.jpg"));
        cache.keep_details(r"D:\b.mp4", 99, "th-TH", face("/other.jpg"));
        assert_eq!(cache.details(r"D:\b.mp4", "th-TH"), Some(&face("/shared.jpg")));
        assert_eq!(cache.details(r"D:\b.mp4", "en-US"), None);
        // chosen again: the old poster goes, the face another card shows stays
        assert_eq!(cache.set(r"D:\a.mp4", of(3)), ["1.jpg"]);
        assert_eq!(cache.forget(r"D:\b.mp4"), ["2.jpg", "shared.jpg"]);
    }

    #[test]
    fn a_picture_path_cannot_leave_its_folder() {
        assert_eq!(image_name("/aB3_x-9.jpg"), Some("aB3_x-9.jpg"));
        for bad in ["/../x.jpg", "/a/b.jpg", "a.jpg", "/a.exe", "/.jpg", "/c:x.jpg", "/a.b.jpg"] {
            assert_eq!(image_name(bad), None, "{bad}");
        }
    }

    #[test]
    fn answers_are_kept_until_the_question_changes_and_go_with_the_film() {
        let info = |backdrop: &str| Info { id: 1, tv: false, title: "t".into(), overview: String::new(), year: None, rating: 0.0,
                                           poster: Some("/p.jpg".into()), backdrop: Some(backdrop.into()), genres: Vec::new() };
        let mut cache = Cache::default();
        cache.set(r"D:\v\Show", Entry { info: Some(info("/a.jpg")), by_hand: false, asked: "x".into(), details: None });
        cache.set(r"D:\v\Show\e1.mp4", Entry { info: None, by_hand: false, asked: "y".into(), details: None });
        cache.set(r"D:\v\Show 2.mp4", Entry { info: Some(info("/b.jpg")), by_hand: true, asked: "z".into(), details: None });
        assert_eq!(cache.known(r"d:\V\show", "x"), Some(Some(info("/a.jpg"))));
        assert_eq!(cache.info(r"D:\V\SHOW"), Some(&info("/a.jpg")));
        assert_eq!(cache.known(r"D:\v\Show", "other"), None);
        assert_eq!(cache.known(r"D:\v\Show 2.mp4", "other"), Some(Some(info("/b.jpg"))));
        // the poster is still the other card's too
        assert_eq!(cache.forget(r"D:\v\Show"), ["a.jpg"]);
        assert_eq!(cache.known(r"D:\v\Show\e1.mp4", "y"), None);
        assert!(cache.known(r"D:\v\Show 2.mp4", "z").is_some());
    }
}

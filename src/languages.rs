//! Languages of the interface, the overlays and the phrases that are read: one JSON file per language.
//!
//! To add one, copy `src/web/languages/es.json`, translate it and add it to `BUILT_IN`. Without compiling, it
//! also works in the `languages` folder of the settings, where it wins over the built-in one. Nothing else has
//! to be touched: the file brings the interface, the phrases, their variables, the chat commands, the overlays
//! and the word lists. Whatever it lacks comes out in English.

use crate::config::Phrases;
use crate::paths;
use serde_json::{Map, Value, json};
use std::fs;
use std::sync::OnceLock;

/// Only the word lists, which take little and nobody looks at: see `tools/word_lists.py`.
const WORD_LISTS: &str = include_str!("web/languages/word-lists.json");

/// The language of the code: its texts are the keys of the others, and whatever they lack comes out in it.
pub const BASE: &str = "en";
const BUILT_IN: [(&str, &str); 3] =
    [("es", include_str!("web/languages/es.json")), ("en", include_str!("web/languages/en.json")), ("pt", include_str!("web/languages/pt.json"))];

/// "es", "pt-br"... Nothing that can leave the folder.
fn valid(code: &str) -> bool {
    let mut parts = code.split('-');
    let ok = |p: &str, length: std::ops::RangeInclusive<usize>| length.contains(&p.len()) && p.bytes().all(|b| b.is_ascii_lowercase());
    ok(parts.next().unwrap_or_default(), 2..=3) && parts.next().is_none_or(|p| ok(p, 2..=4)) && parts.next().is_none()
}

fn read(code: &str) -> Option<Map<String, Value>> {
    if !valid(code) {
        return None;
    }
    let own = fs::read(paths::config().join("languages").join(code).with_extension("json")).ok().and_then(|d| serde_json::from_slice(&d).ok());
    own.or_else(|| serde_json::from_str(BUILT_IN.iter().find(|(c, _)| *c == code)?.1).ok())
}

fn word_lists() -> Map<String, Value> {
    serde_json::from_str(WORD_LISTS).unwrap_or_default()
}

/// One part of a language ("texts", "overlay" or "phrases"), complete.
fn group(code: &str, which: &str) -> Map<String, Value> {
    let from = |code: &str| match read(code).and_then(|mut m| m.remove(which)) {
        Some(Value::Object(m)) => m,
        _ => Map::new(),
    };
    let mut everything = from(BASE);
    if code != BASE {
        everything.extend(from(code).into_iter().filter(|(_, v)| v.as_str().is_some_and(|v| !v.is_empty())));
    }
    everything
}

/// Those with a translated interface.
fn for_interface() -> Vec<String> {
    with_group("texts")
}

fn with_group(which: &str) -> Vec<String> {
    let own = fs::read_dir(paths::config().join("languages")).into_iter().flatten().flatten().filter_map(|e| {
        let name = e.file_name().into_string().ok()?;
        name.strip_suffix(".json").map(String::from)
    });
    let mut everyone: Vec<_> = BUILT_IN.iter().map(|(c, _)| c.to_string()).chain(own).collect();
    everyone.sort();
    everyone.dedup();
    everyone.retain(|c| c == BASE || read(c).is_some_and(|m| m.contains_key(which)));
    everyone
}

/// `requested`: the one the user chose or those of their browser, as they come: "pt-BR,pt;q=0.9,en".
fn choose(requested: &str, available: &[String]) -> String {
    let codes = requested.split(',').map(|p| p.split(';').next().unwrap_or_default().trim().to_lowercase());
    let chosen = codes.flat_map(|c| [c.clone(), c.split('-').next().unwrap_or_default().into()]).find(|c| available.contains(c));
    chosen.unwrap_or_else(|| BASE.into())
}

/// What every page loads before anything else.
pub fn script(requested: &str) -> String {
    let available = for_interface();
    let ui_language = choose(requested, &available);
    format!("const uiLanguage = {}, LANGUAGES = {}, TEXTS = {};\n", json!(ui_language), json!(available), Value::from(group(&ui_language, "texts")))
}

pub fn overlay(code: &str) -> Value {
    group(code, "overlay").into()
}

/// Languages with their own word lists for moderation.
pub fn moderated() -> Vec<String> {
    let mut all = with_group("moderation");
    all.extend(word_lists().into_iter().map(|(code, _)| code));
    all.sort();
    all.dedup();
    all
}

/// Those lists, by level. What a language lacks does not come out in English here: they are other words.
pub fn moderation(language: &str) -> Value {
    read(language).and_then(|mut m| m.remove("moderation")).or_else(|| word_lists().remove(language)).unwrap_or_default()
}

/// A single text from one part.
pub fn text(code: &str, which: &str, name: &str) -> String {
    group(code, which).get(name).and_then(Value::as_str).unwrap_or_default().into()
}

/// A text of the interface, for what is not a page: the menu on Windows.
#[cfg(windows)]
pub fn interface(requested: &str, name: &str) -> String {
    let t = text(&choose(requested, &for_interface()), "texts", name);
    if t.is_empty() { name.into() } else { t }
}

/// What a language brings from the factory and the user can change.
#[derive(Clone, Debug, PartialEq, Default)]
pub struct Factory {
    pub phrases: Phrases,
    pub goal: String,
    pub end: String,
    /// What a nick made only of emojis is called.
    pub someone: String,
    pub song_command: String,
    pub remove_command: String,
    /// What loyalty points are called.
    pub points: String,
    /// And a single one.
    pub point: String,
    pub points_command: String,
    pub top_command: String,
    pub shop_command: String,
    pub give_command: String,
}

pub fn factory(code: &str) -> Factory {
    let (phrases, commands) = (group(code, "phrases"), group(code, "commands"));
    let text = |g: &Map<String, Value>, k: &str| g.get(k).and_then(Value::as_str).unwrap_or_default().to_string();
    Factory {
        goal: text(&phrases, "goal"),
        end: text(&phrases, "end"),
        someone: text(&phrases, "someone"),
        song_command: text(&commands, "song"),
        remove_command: text(&commands, "remove"),
        points: text(&phrases, "points"),
        point: text(&phrases, "point"),
        points_command: text(&commands, "points"),
        top_command: text(&commands, "top"),
        shop_command: text(&commands, "shop"),
        give_command: text(&commands, "give"),
        phrases: serde_json::from_value(phrases.into()).unwrap_or_default(),
    }
}

/// For the panel to restore the factory phrases of a language, named like the settings, and to offer its variables.
/// `words`: what every variable is called in any language. `shop`: the commands of what the panel offers for points.
pub fn default_phrases(code: &str) -> Value {
    let f = factory(code);
    let words: Map<String, Value> = words("variables").into_iter().map(|(word, name)| (word, name.into())).collect();
    json!({"phrases": f.phrases, "goal_message": f.goal, "end_message": f.end, "variables": group(code, "variables"), "words": words, "shop": group(code, "shop")})
}

/// (word, name) of a part in every language at once. Read only the first time.
type Words = Vec<(String, String)>;

fn words(which: &str) -> Words {
    let pairs = with_group(which).into_iter().flat_map(|code| group(&code, which));
    let mut words: Words = pairs.filter_map(|(name, word)| Some((word.as_str()?.to_string(), name))).collect();
    words.sort();
    words.dedup();
    words.shrink_to_fit();
    words
}

fn find(words: &'static Words, word: &str) -> Option<&'static str> {
    words.iter().find(|(w, _)| w == word).map(|(_, name)| name.as_str())
}

/// "regalo" -> "gift". The variables of a phrase work in any language, whatever the live's is.
pub fn variable(word: &str) -> Option<&'static str> {
    static WORDS: OnceLock<Words> = OnceLock::new();
    find(WORDS.get_or_init(|| words("variables")), word)
}

/// "!saltar" -> "skip". Also in any language: a live's moderators do not always share one.
pub fn command(word: &str) -> Option<&'static str> {
    static WORDS: OnceLock<Words> = OnceLock::new();
    find(WORDS.get_or_init(|| words("commands")), word)
}

#[cfg(test)]
impl crate::config::Config {
    /// The factory settings for a live in that language.
    pub fn for_language(code: &str) -> Self {
        let mut c = Self { language: code.into(), ..Self::default() };
        c.switch_from(BASE);
        c
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::config::Config;
    use std::collections::HashSet;

    #[test]
    fn picks_the_users_language() {
        let available = ["en", "es", "pt"].map(String::from);
        for (requested, expected) in [("pt", "pt"), ("es-MX,es;q=0.9,en;q=0.8", "es"), ("ja,PT-BR;q=0.9", "pt"), ("ja", "en"), ("", "en")] {
            assert_eq!(choose(requested, &available), expected, "{requested}");
        }
        assert!(["es", "pt-br", "zh-hant"].into_iter().all(valid));
        assert!(!["", "e", "../es", "es/x", "ES", "es-", "es-mx-x", "español"].into_iter().any(valid));
    }

    #[test]
    fn factory_values() {
        // Written twice so that no file has to be read when the settings are complete.
        let c = Config::default();
        let written = Factory {
            phrases: c.phrases,
            goal: c.goal_message,
            end: c.timer.end_message,
            someone: c.someone,
            song_command: c.songs.command,
            remove_command: c.songs.remove_command,
            points: c.points.name,
            point: c.points.one,
            points_command: c.points.command,
            top_command: c.points.top_command,
            shop_command: c.points.shop_command,
            give_command: c.points.give_command,
        };
        assert_eq!(factory("en"), written);
        assert_eq!(factory("xx"), written);
    }

    /// Each language has its own words for variables and commands, and all of them are always understood.
    #[test]
    fn words_of_every_language() {
        for (word, name) in [("gift", "gift"), ("regalo", "gift"), ("presente", "gift"), ("cantidad", "count"), ("nick", "nick")] {
            assert_eq!(variable(word), Some(name), "{word}");
        }
        assert_eq!((variable("nada"), command("!saltar"), command("!skip"), command("skip")), (None, Some("skip"), Some("skip"), None));
        for (code, _) in BUILT_IN {
            // A word can't mean one thing here and another there.
            for (name, word) in group(code, "variables") {
                assert_eq!(variable(word.as_str().unwrap()), Some(name.as_str()), "{code}: {word}");
            }
            for (name, word) in group(code, "commands") {
                assert_eq!(command(word.as_str().unwrap()), Some(name.as_str()), "{code}: {word}");
            }
            for (name, phrase) in group(code, "phrases") {
                for piece in phrase.as_str().unwrap().split('{').skip(1) {
                    let word = piece.split(['}', '|']).next().unwrap();
                    // The ones of the games are filled in apart.
                    let of_games = ["points", "result", "team", "item", "option", "percent", "answer", "other", "command"].contains(&word);
                    assert!(variable(word).is_some() || of_games, "{code}, {name}: {word}");
                }
            }
        }
    }

    /// Every built-in language has everything, and nothing that is no longer used.
    #[test]
    fn languages_are_complete() {
        let keys = |code: &str, which: &str| -> HashSet<String> {
            read(code).unwrap().get(which).map(|g| g.as_object().unwrap().keys().cloned().collect()).unwrap_or_default()
        };
        for (code, _) in BUILT_IN {
            for which in ["phrases", "variables", "commands", "shop", "overlay", "songs"] {
                assert_eq!(keys(code, which), keys(BASE, which), "{code}: {which}");
            }
            let texts = keys(code, "texts");
            if !texts.is_empty() {
                let es = keys("es", "texts");
                assert!(texts == es, "{code}: {:?}", texts.symmetric_difference(&es).collect::<Vec<_>>());
            }
        }
    }

    #[test]
    fn overlays_are_translated() {
        let page = include_str!("web/overlay.html");
        let keys = page.split(" t(\"").chain(page.split("(t(\"")).skip(1).filter_map(|p| p.split_once("\")")).map(|(k, _)| k);
        let known = group(BASE, "overlay");
        assert!(keys.clone().count() > 10);
        for key in keys.filter(|k| k.len() < 20) {
            assert!(known.contains_key(key), "not translated: {key}");
        }
    }

    /// What the readers of each platform tell, which starts in lower case because the name of the platform goes before.
    #[test]
    fn what_the_platforms_tell_is_translated() {
        let es = group("es", "texts");
        for source in [include_str!("twitch.rs"), include_str!("youtube.rs"), include_str!("kick.rs")] {
            let code = source.split("#[cfg(test)]").next().unwrap();
            let sentence = |t: &&str| t.starts_with(|c: char| c.is_ascii_lowercase()) && t.contains(' ') && t.ends_with('.');
            let told: Vec<_> =
                code.lines().filter(|l| !l.trim_start().starts_with("//")).flat_map(|l| l.split('"').skip(1).step_by(2)).filter(sentence).collect();
            assert!(told.len() > 5);
            for text in told {
                let key = text.replace("{channel}", "{}");
                assert!(es.contains_key(&key), "not translated: {text}");
            }
        }
    }

    /// What the app writes, in English, is translated by the pages: see `fromApp`.
    #[test]
    fn what_the_app_says_is_translated() {
        /// For whoever writes programs or commands; and a joke that is in Spanish.
        const NOT_SEEN: [&str; 2] = ["Send the body with Content-Length: ", "Hola, amigos de YouTube."];
        let holes = |text: &str| -> String {
            let mut parts = text.split('{');
            let first = parts.next().unwrap_or_default().to_string();
            parts.fold(first, |all, p| all + "{}" + p.split_once('}').map_or(p, |(_, after)| after))
        };
        let mut es: Vec<_> = group("es", "texts").keys().map(|k| holes(k)).collect();
        // The usual phrases, which each language has as its own.
        es.extend(group("en", "phrases").values().filter_map(Value::as_str).map(holes));
        let known = |text: &str| es.iter().any(|k| k == text);
        // The reason goes after a colon, and is translated apart.
        let in_parts =
            |text: &str| text.split_once(": ").is_some_and(|(what, why)| (what == "{}" || known(&format!("{what}: {{}}"))) && (why == "{}" || known(why)));
        let (mut seen, mut missing) = (0, vec![]);
        for file in std::fs::read_dir(concat!(env!("CARGO_MANIFEST_DIR"), "/src")).unwrap().map(|f| f.unwrap().path()) {
            let Some(code) = std::fs::read_to_string(&file).ok().filter(|_| file.extension().is_some_and(|e| e == "rs")) else { continue };
            // On Windows, git ends the lines its own way.
            let code = code.replace('\r', "");
            let code = code.split("\n#[cfg(test)]\nmod ").next().unwrap();
            // What is only for a console, or for the one who opens the app from there.
            let console = file.ends_with("lib.rs") || file.ends_with("android.rs");
            let lines = code.lines().map(str::trim).filter(|l| !l.starts_with("//") && !l.contains("console(") && (!console || l.contains("told(")));
            for text in lines.flat_map(|l| l.split('"').skip(1).step_by(2)) {
                let words = text.split(' ').count();
                let sentence = words > 1 && text.ends_with(['.', '…', '?', '!']) || words > 3 && text.ends_with("}") || text.ends_with("})");
                if !sentence || !text.starts_with(|c: char| c.is_uppercase() || c == '{' || c == '“') || NOT_SEEN.iter().any(|n| text.starts_with(n)) {
                    continue;
                }
                let text = holes(text);
                if text.contains(char::is_alphabetic) && !known(&text) && !in_parts(&text) {
                    missing.push(format!("{}: {text}", file.file_name().unwrap().display()));
                }
                seen += 1;
            }
        }
        assert!(missing.is_empty() && seen > 150, "of {seen}, not translated: {missing:#?}");
    }

    #[test]
    fn pages_are_translated() {
        let es = group("es", "texts");
        let pages = [
            include_str!("web/panel.html"),
            include_str!("web/mobile.html"),
            include_str!("web/login.html"),
            include_str!("web/spotify.html"),
            include_str!("web/pages.js"),
            include_str!("web/songs.js"),
            include_str!("web/games.js"),
            include_str!("web/scene.js"),
            include_str!("web/people.js"),
            include_str!("web/copies.js"),
        ];
        for (i, text) in pages.iter().flat_map(|p| p.match_indices("t(\"").map(move |(i, _)| (&p[..i], &p[i + 3..]))) {
            let is_t = !i.ends_with(|c: char| c.is_ascii_alphanumeric());
            let text = text.split('"').next().unwrap();
            assert!(!is_t || es.contains_key(text), "not translated: {text}");
        }
    }
}

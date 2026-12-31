//! The backup leaves without the addresses of the webhooks: whoever has one can use it, and a copy gets shared. When it is put
//! back on the same computer, the rules that are still there lend theirs.
//!
//! The one to share carries neither who the person is nor the points of their audience, and is put on top of the settings of
//! whoever receives it. The sounds and images do not go through here: the panel packs them, without the app holding them in memory.

use crate::config::{self, Config, Rule};
use crate::state::State;
use crate::{paths, profiles};
use serde_json::{Value, json};
use std::path::PathBuf;

/// Marks the rules that had one, to know that it is missing.
const REMOVED: &str = "webhook_removed";
/// Of the songs, what belongs to the account of each person.
const OF_SPOTIFY: [&str; 2] = ["spotify", "spotify_terms"];

/// `part`: some settings or a profile, which have their rules in the same place.
fn rules(part: &mut Value) -> impl Iterator<Item = &mut Value> {
    part.get_mut("rules").and_then(Value::as_array_mut).into_iter().flatten().filter(|r| r.is_object())
}

fn parts(copy: &mut Value) -> impl Iterator<Item = &mut Value> {
    copy.as_object_mut().into_iter().flatten().flat_map(|(name, v)| match (name.as_str(), v) {
        ("config" | "shared", v) => vec![v],
        ("profiles", Value::Object(all)) => all.values_mut().collect(),
        _ => vec![],
    })
}

fn remove_webhooks(copy: &mut Value) {
    for rule in parts(copy).flat_map(rules).filter(|r| r["webhook"].as_str().is_some_and(|w| !w.is_empty())) {
        rule["webhook"] = "".into();
        rule[REMOVED] = true.into();
    }
}

/// How many rules are left without theirs. `known`: those on this computer.
fn return_webhooks(copy: &mut Value, known: &[Rule]) -> usize {
    let mut missing = 0;
    for rule in parts(copy).flat_map(rules).filter(|r| r[REMOVED] == true) {
        let same = |k: &&Rule| serde_json::from_value::<Rule>(rule.clone()).is_ok_and(|r| Rule { webhook: String::new(), ..(*k).clone() } == r);
        match known.iter().find(same) {
            Some(k) => rule["webhook"] = k.webhook.as_str().into(),
            None => missing += 1,
        }
    }
    missing
}

fn known(config: &Config, profiles: &Value) -> Vec<Rule> {
    let of_profiles = profiles.as_object().into_iter().flatten().filter_map(|(_, p)| p["rules"].as_array()).flatten();
    let of_profiles = of_profiles.filter_map(|r| serde_json::from_value(r.clone()).ok());
    config.rules.iter().cloned().chain(of_profiles).filter(|r: &Rule| !r.webhook.is_empty()).collect()
}

/// What is not for anybody else, besides what is not in a profile either. The voices may not be on the other computer.
fn to_share(config: &Config) -> Value {
    let mut v = profiles::part(config);
    ["voice", "gift_voices"].iter().for_each(|k| _ = v.as_object_mut().map(|o| o.remove(*k)));
    OF_SPOTIFY.iter().for_each(|k| _ = v["songs"].as_object_mut().map(|o| o.remove(*k)));
    v
}

/// The settings of someone else on top of the ones here.
fn received(shared: &Value, current: &Config) -> Result<Config, String> {
    let mut shared = shared.clone();
    // Their addresses would get what happens in this live.
    rules(&mut shared).for_each(|r| r["webhook"] = "".into());
    let mine = serde_json::to_value(&current.songs).unwrap_or_default();
    if let Some(songs) = shared.get_mut("songs").and_then(Value::as_object_mut) {
        OF_SPOTIFY.iter().for_each(|k| _ = songs.insert((*k).into(), mine[*k].clone()));
    }
    profiles::mix(&shared, current)
}

pub fn make_to_share(state: &State) -> Value {
    let mut copy = json!({"program": env!("CARGO_PKG_NAME"), "version": env!("CARGO_PKG_VERSION"), "shared": to_share(&state.config())});
    remove_webhooks(&mut copy);
    copy
}

pub fn make(state: &State) -> Value {
    let mut copy = state.backup();
    copy["profiles"] = profiles::all();
    remove_webhooks(&mut copy);
    copy
}

/// What the last copy replaced, for “restore-undo”. On the disk, where it takes up no memory, until the app is opened again.
fn before_path() -> PathBuf {
    paths::config().join("before-import.json")
}

pub fn forget_before() {
    _ = std::fs::remove_file(before_path());
}

fn not_saved(e: impl std::fmt::Display) -> (u16, String) {
    (500, format!("Could not save: {e}"))
}

/// Only what `copy` is going to replace, and just as it is: this does not leave the computer.
fn keep_before(copy: &Value, state: &State) -> Result<(), (u16, String)> {
    let mut before = state.backup();
    let brings =
        |k: &str| copy["shared"].is_null() && (copy[k].as_array().is_some_and(|a| !a.is_empty()) || copy[k].as_object().is_some_and(|o| !o.is_empty()));
    if !brings("points") {
        before["points"] = Value::Null;
    }
    if brings("profiles") {
        before["profiles"] = json!([profiles::all()]);
    }
    config::write(&before_path(), &serde_json::to_vec(&before).map_err(not_saved)?).map_err(not_saved)
}

fn save_points(points: Option<Vec<u8>>) -> Result<(), (u16, String)> {
    points.map_or(Ok(()), |p| crate::points::save(&p)).map_err(not_saved)
}

/// The settings still have to be saved. Without a way back, nothing is replaced.
pub fn restore(mut copy: Value, state: &State) -> Result<(), (u16, String)> {
    let ours = copy["program"] == env!("CARGO_PKG_NAME");
    if ours {
        keep_before(&copy, state)?;
    }
    if ours && copy["shared"].is_object() {
        return state.change_config(|c| received(&copy["shared"], c)).map_err(|e| (400, e));
    }
    let missing = return_webhooks(&mut copy, &known(&state.config(), &profiles::all()));
    let points = state.restore(&copy).map_err(|e| (400, e))?;
    profiles::restore(&copy["profiles"]).map_err(|e| (500, e))?;
    save_points(points)?;
    if missing > 0 {
        state.notice("The copy does not carry the webhook addresses: type them again in your rules.");
    }
    Ok(())
}

/// Everything goes back to how it was before the last copy. The settings still have to be saved.
pub fn undo(state: &State) -> Result<(), (u16, String)> {
    let nothing = || (400, "There is nothing to undo.".to_string());
    let before = config::read(&before_path()).map_err(|e| (500, format!("Could not be read: {e}")))?.ok_or_else(nothing)?;
    let before: Value = serde_json::from_slice(&before).map_err(|_| nothing())?;
    state.change_config(|_| serde_json::from_value::<Config>(before["config"].clone())).map_err(|e| (400, format!("Invalid settings: {e}")))?;
    if let Some(people) = before["points"].as_array() {
        save_points(state.replace_points(people))?;
    }
    if let Some(all) = before["profiles"].get(0) {
        profiles::replace(all).map_err(|e| (500, e))?;
    }
    forget_before();
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_shared_copy_says_nothing_of_the_person_and_respects_who_receives_it() {
        let rule = |webhook: &str| Rule { when: "gift".into(), min: 10, webhook: webhook.into(), ..Default::default() };
        let mut mine =
            Config { username: "ana".into(), volume: 40, voice: "piper:es_MX-ald-medium".into(), rules: vec![rule("")], ..Config::for_language("es") };
        mine.songs.spotify = "ab".repeat(16);
        mine.songs.max = 7;
        mine.ignored_users = vec!["troll".into()];
        let shared = to_share(&mine);
        for (whose, secret) in [("username", "ana"), ("blocked", "troll"), ("voice", "piper:"), ("spotify", mine.songs.spotify.as_str())] {
            assert!(!shared.to_string().contains(&format!("\"{secret}")), "{whose}");
        }
        let mut theirs = Config { username: "beto".into(), ignored_users: vec!["other".into()], ..Config::for_language("es") };
        theirs.songs.spotify = "cd".repeat(16);
        let mut handmade = shared.clone();
        handmade["rules"][0]["webhook"] = "https://x/spy".into();
        let after = received(&handmade, &theirs).unwrap();
        assert_eq!((after.volume, after.songs.max, after.rules), (40, 7, vec![rule("")]));
        assert_eq!(
            (after.username, after.ignored_users, after.voice, after.songs.spotify),
            (theirs.username, theirs.ignored_users, theirs.voice, theirs.songs.spotify)
        );
    }

    #[test]
    fn webhooks_do_not_leave_and_come_back_to_their_rule() {
        let rule = |filter: &str, webhook: &str| Rule { when: "chat".into(), filter: filter.into(), webhook: webhook.into(), ..Default::default() };
        let mine = Config { rules: vec![rule("!a", "https://x/secret1"), rule("!b", ""), rule("!c", "https://x/secret2")], ..Default::default() };
        let profiles = json!({"Singing": {"rules": [rule("!d", "https://x/secret3")]}, "Empty": {}});
        let mut copy = json!({"config": mine, "profiles": profiles});
        remove_webhooks(&mut copy);
        assert!(!copy.to_string().contains("secret"));
        // On the same computer, everything as it was.
        let mut back = copy.clone();
        assert_eq!(return_webhooks(&mut back, &known(&mine, &profiles)), 0);
        assert_eq!(serde_json::from_value::<Config>(back["config"].clone()).unwrap().rules, mine.rules);
        assert_eq!(back["profiles"]["Singing"]["rules"][0]["webhook"], "https://x/secret3");
        // On another one, or if the rule is now something else, it is not guessed.
        let mut back = copy.clone();
        let changed = Config { rules: vec![rule("!a", "https://x/new"), Rule { cost: 5, ..rule("!c", "https://x/other") }], ..Default::default() };
        assert_eq!(return_webhooks(&mut back, &known(&changed, &Value::Null)), 2);
        assert_eq!((&back["config"]["rules"][0]["webhook"], &back["config"]["rules"][2]["webhook"]), (&json!("https://x/new"), &json!("")));
        // Copies made before, or without profiles.
        let mut old = json!({"config": mine, "profiles": null});
        assert_eq!((return_webhooks(&mut old, &[]), &old["config"]["rules"][0]["webhook"]), (0, &json!("https://x/secret1")));
        remove_webhooks(&mut json!(7));
    }
}

//! Several ways of having everything set up, such as “Singing” and “Gaming”, to change between them at once. They live in
//! their own file, which is only read when it is needed: not using them costs nothing.

use crate::config::{self, Config};
use crate::paths;
use serde_json::{Map, Value};
use std::io;
use std::path::PathBuf;
use std::sync::Mutex;

const MAX_PROFILES: usize = 20;
const MAX_NAME: usize = 40;

/// What belongs to the person or to the computer, and not to a kind of live. Above all who is blocked: going back to an
/// older profile must not let anyone back in.
const NOT_IN_A_PROFILE: [&str; 24] = [
    "username",
    "platforms",
    "audio_in_overlay",
    "pronunciation",
    "gifts",
    "ignored_users",
    "blocked_words",
    "moderation",
    "allowed_words",
    "mod_commands",
    "person_voices",
    "counters",
    "photos",
    "vts_address",
    "minecraft_address",
    "streamerbot_address",
    "obs",
    "obs_address",
    "hotkeys",
    "shortcuts",
    "panel_in_browser",
    "on_close",
    "check_updates",
    "trial_versions",
];

type Profiles = Map<String, Value>;

/// Two at once would lose one of them.
static TURN: Mutex<()> = Mutex::new(());

fn path() -> PathBuf {
    paths::config().join("profiles.json")
}

/// An error is not the same as having none: saving over a file that could not be read would erase the others.
fn read() -> io::Result<Profiles> {
    let Some(data) = config::read(&path())? else { return Ok(Map::new()) };
    serde_json::from_slice(&data).or_else(|_| {
        config::set_aside(&path());
        Ok(Map::new())
    })
}

fn write(all: &Profiles) -> io::Result<()> {
    config::write(&path(), &serde_json::to_vec(all)?)
}

fn not_saved(e: io::Error) -> String {
    format!("Could not save: {e}")
}

/// The part of the settings that goes in a profile.
pub fn part(c: &Config) -> Value {
    let mut v = serde_json::to_value(c).unwrap_or_default();
    if let Some(o) = v.as_object_mut() {
        NOT_IN_A_PROFILE.iter().for_each(|k| _ = o.remove(*k));
    }
    v
}

pub fn names() -> Vec<String> {
    read().unwrap_or_default().into_iter().map(|(name, _)| name).collect()
}

/// With the name of one there already is, it replaces it.
pub fn save(name: &str, c: &Config) -> Result<(), String> {
    let name: String = name.trim().chars().take(MAX_NAME).collect();
    if name.is_empty() {
        return Err("The profile needs a name.".into());
    }
    let _turn = TURN.lock();
    let mut all = read().map_err(not_saved)?;
    if all.len() >= MAX_PROFILES && !all.contains_key(&name) {
        return Err("There are too many profiles. Delete one first.".into());
    }
    all.insert(name, part(c));
    write(&all).map_err(not_saved)
}

pub fn delete(name: &str) -> Result<(), String> {
    let _turn = TURN.lock();
    let mut all = read().map_err(not_saved)?;
    all.remove(name);
    write(&all).map_err(not_saved)
}

/// To `mix` it with the settings: apart, because it reads the disk.
pub fn load(name: &str) -> Result<Value, String> {
    let mut all = read().map_err(|e| format!("Could not be read: {e}"))?;
    Ok(all.remove(name).ok_or("That profile no longer exists.")?)
}

/// The current settings with that profile on top.
pub fn mix(profile: &Value, current: &Config) -> Result<Config, String> {
    let mut everything = serde_json::to_value(current).unwrap_or_default();
    for (key, value) in profile.as_object().into_iter().flatten().filter(|(k, _)| !NOT_IN_A_PROFILE.contains(&k.as_str())) {
        everything[key] = value.clone();
    }
    // One saved up to 1.2.0, when the sounds followed the voice.
    if profile.get("volume").is_some() && profile.get("sounds_volume").is_none() {
        everything["sounds_volume"] = Value::Null;
    }
    serde_json::from_value(everything).map(Config::normalize).map_err(|e| format!("Invalid settings: {e}"))
}

/// For the backup. Null if there are none.
pub fn all() -> Value {
    read().ok().filter(|p| !p.is_empty()).map_or(Value::Null, Value::Object)
}

/// Puts back those of a backup, without touching the others there are now.
pub fn restore(copy: &Value) -> Result<(), String> {
    let Some(copy) = copy.as_object().filter(|c| !c.is_empty()) else { return Ok(()) };
    let _turn = TURN.lock();
    let mut all = read().map_err(not_saved)?;
    for (name, value) in copy.iter().filter(|(n, v)| v.is_object() && n.chars().count() <= MAX_NAME) {
        if all.len() < MAX_PROFILES || all.contains_key(name) {
            all.insert(name.clone(), value.clone());
        }
    }
    write(&all).map_err(not_saved)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_profile_never_lets_anyone_back_in() {
        let singing = Config { username: "old".into(), volume: 40, ..Config::for_language("es") };
        let saved = part(&singing);
        let now = Config {
            username: "ana".into(),
            volume: 90,
            ignored_users: vec!["@troll id:7".into()],
            blocked_words: vec!["mala".into()],
            ..Config::for_language("en")
        };
        let mixed = mix(&saved, &now).unwrap();
        assert_eq!((mixed.volume, mixed.language.as_str(), mixed.username.as_str()), (40, "es", "ana"));
        assert_eq!((mixed.ignored_users, mixed.blocked_words), (now.ignored_users.clone(), now.blocked_words.clone()));
        // One of up to 1.2.0 sounds as it did then.
        assert_eq!(mix(&serde_json::json!({"volume": 40}), &now).unwrap().sounds_volume, Some(40));
        // Not even one edited by hand, or made by another version.
        let mut tampered = saved.clone();
        tampered["ignored_users"] = serde_json::json!([]);
        assert_eq!(mix(&tampered, &now).unwrap().ignored_users, now.ignored_users);
        assert!(mix(&serde_json::json!({"volume": "loud"}), &now).is_err());
        // What the names say has to exist, or it would be saved without anyone noticing.
        let everything = serde_json::to_value(&now).unwrap();
        for key in NOT_IN_A_PROFILE {
            assert!(everything.get(key).is_some(), "{key}");
        }
    }
}

//! The settings: everything the panel can change, with its factory value and its limits, and how they are stored.

use crate::moderation::{self, Filter};
use crate::{languages, paths, voice};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::{fs, io};

/// More would not be readable.
const MAX_ON_WHEEL: usize = 24;

/// Everything is optional in the file: whatever is missing takes the default value.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
#[serde(default)]
pub struct Config {
    pub username: String,

    /// Two-letter code. Decides the automatic voice, the pronunciation and the gift names.
    pub language: String,
    /// "" = the best one available in that language. See `Voice::new`.
    pub voice: String,
    pub volume: u8,
    /// 1.0 = normal.
    pub speed: f64,
    /// The audio plays in the m=audio overlay and not on this computer.
    pub audio_in_overlay: bool,
    /// "word=how it sounds"
    pub pronunciation: Vec<String>,
    /// They go before the built-in table.
    pub gifts: Vec<GiftName>,

    pub read_chat: bool,
    pub read_gifts: bool,
    pub read_follows: bool,
    pub read_shares: bool,
    pub read_likes: bool,
    pub read_joins: bool,
    pub read_subscriptions: bool,
    /// Whose chat messages are read.
    pub audience: Audience,
    /// Announces a join only when that person does something after 15 s.
    pub joins_only_if_they_stay: bool,
    pub phrases: Phrases,

    /// If not empty, only chat that starts like this is read (e.g. "!tts").
    pub chat_prefix: String,
    /// 0 = no limit, in all three.
    pub max_length: usize,
    pub max_nick_length: usize,
    pub min_diamonds: i64,
    pub ignore_links: bool,
    /// See `people::matches`.
    pub ignored_users: Vec<String>,
    pub blocked_words: Vec<String>,
    /// Level of the ready-made word list of each language: "off", "light", "medium" or "strict".
    pub moderation: BTreeMap<String, String>,
    /// Words of those lists that this user does accept.
    pub allowed_words: Vec<String>,
    /// What the two above add up to.
    #[serde(skip)]
    pub filter: Filter,
    /// Moderators can type !saltar, !silenciar and !bloquear @username.
    pub mod_commands: bool,

    pub person_voices: Vec<OwnVoice>,
    pub gift_voices: Vec<OwnVoice>,

    /// 0 = no goal.
    pub diamond_goal: i64,
    pub like_goal: i64,
    pub follower_goal: i64,
    pub goal_message: String,
    /// What a nick made only of emojis is called. It comes from the language.
    #[serde(skip)]
    pub someone: String,

    /// Show a simple alert for every gift, follower or subscription without its own rule.
    pub basic_alerts: bool,
    pub rules: Vec<Rule>,
    pub timer: Timer,
    pub songs: crate::songs::Settings,
    pub points: crate::points::Settings,
    /// What the wheel can land on.
    pub wheel: Vec<String>,
    pub reminders: Vec<Reminder>,

    pub style: Style,
    /// Overlays load profile photos and gift drawings from TikTok.
    pub photos: bool,
    /// Avatar images with the mouth closed and open; empty = the built-in face.
    pub avatar_closed: String,
    pub avatar_open: String,
    /// Address of the VTube Studio API; it can be on another computer.
    pub vts_address: String,
    /// RCON of the Minecraft server. Its password is not here: see `game::connect`.
    pub minecraft_address: String,
    /// Control OBS. Its password is not here: see `obs::PASSWORD_FILE`.
    pub obs: bool,
    pub obs_address: String,
    /// Ctrl+Alt+P/S/C/M on Windows. Applied when the app opens.
    pub hotkeys: bool,
    /// On Windows, the panel opens in the user's browser instead of its own window.
    pub panel_in_browser: bool,
}

/// Whoever meets any of them is read. Without `everyone` or any other, nobody is.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
#[serde(default)]
pub struct Audience {
    pub everyone: bool,
    pub followers: bool,
    pub subscribers: bool,
    pub moderators: bool,
    /// Whoever already sent a gift in this live.
    pub gifters: bool,
    /// The fan club, from a certain level.
    pub club: bool,
    pub club_level: u8,
}

/// A person's voice, or the one for big gifts.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
#[serde(default)]
pub struct OwnVoice {
    /// See `people::matches`.
    pub who: String,
    /// Diamonds from which it is used.
    pub from: i64,
    /// "" = the same as everyone.
    pub voice: String,
    pub speed: f64,
    /// 1.0 = normal. Neural voices don't have it.
    pub pitch: f64,
}

/// {nick}, {message}, {gift}, {count}, {diamonds} and {months} can be used, in English or in the words of any
/// other language ({regalo}), and {count|like|likes} to choose between singular and plural.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
#[serde(default)]
pub struct Phrases {
    pub chat: String,
    pub gift: String,
    pub follow: String,
    pub share: String,
    pub likes: String,
    pub join: String,
    pub subscription: String,
}

/// How to say a gift: "Rose", "una Rosa", "Rosas".
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Default)]
#[serde(default)]
pub struct GiftName {
    pub original: String,
    /// With its article.
    pub one: String,
    /// Empty if it has no plural: it is said as "2 veces un Te Quiero".
    pub many: String,
}

/// What to do when something specific happens.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Default)]
#[serde(default)]
pub struct Rule {
    /// "gift", "follow", "share", "likes", "subscription", "join", "chat" or "goal".
    pub when: String,
    /// Part of the gift's name, or the command the chat message starts with.
    pub filter: String,
    /// Diamonds or likes from which it applies.
    pub min: i64,
    pub sound: String,
    pub image: String,
    /// Replaces the normal phrase, in the voice and in the alert.
    pub phrase: String,
    /// Seconds on screen; 0 = no alert.
    pub seconds: u32,
    /// VTube Studio hotkey, by name.
    pub vts: String,
    /// What to do in OBS: "scene", "show", "hide", "mute", "clip" or nothing.
    pub obs: String,
    /// The scene, source or audio.
    pub obs_target: String,
    /// After how many seconds it is undone; 0 = it stays that way.
    pub obs_seconds: u32,
    /// Address the event is sent to as JSON.
    pub webhook: String,
    /// Keys to press in the game: "space", "ctrl+f5".
    pub keys: String,
    /// How long they are held; 0 = a tap.
    pub keys_ms: u32,
    /// Command for the Minecraft server. It takes the variables of the phrases.
    pub minecraft: String,
    /// Spin the wheel.
    pub wheel: bool,
    /// Points it costs whoever types the command.
    pub cost: u32,
    /// Seconds that must pass before it repeats.
    pub wait: u32,
}

/// Something said every so often during the live.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
#[serde(default)]
pub struct Reminder {
    pub text: String,
    pub minutes: u32,
    pub read: bool,
    /// As an alert on screen.
    pub show: bool,
}

impl Default for Reminder {
    fn default() -> Self {
        Reminder { text: String::new(), minutes: 15, read: true, show: true }
    }
}

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
#[serde(default)]
pub struct Timer {
    pub minutes: u32,
    /// Seconds each thing adds.
    pub per_diamond: f64,
    pub per_follower: f64,
    pub per_share: f64,
    pub per_100_likes: f64,
    pub per_subscription: f64,
    pub end_message: String,
}

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
#[serde(default)]
pub struct Style {
    pub size: u32,
    /// What each overlay has of its own. The ones missing are as they come.
    pub overlays: BTreeMap<String, Overlay>,
    pub font: String,
    pub text_color: String,
    pub nick_color: String,
    pub accent_color: String,
    /// Opacity of each line's background, from 0 to 100.
    pub background: u8,
    pub lines: u32,
    /// Custom CSS, for those who want to change everything.
    pub css: String,
}

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
#[serde(default)]
pub struct Overlay {
    /// Percentage of the general letter size.
    pub size: u16,
    /// "left", "center" or "right", and "top", "middle" or "bottom". Empty: the usual one of that overlay.
    pub side: String,
    pub height: String,
    /// Without them, the general ones.
    pub own_colors: bool,
    pub text_color: String,
    pub nick_color: String,
    pub accent_color: String,
    pub background: u8,
    /// In the chat, how long each message lasts. 0: until others push it out.
    pub seconds: u32,
    pub newest_first: bool,
    /// Kinds of line, or of person in the latest ones, that are not shown.
    pub hide: Vec<String>,
    /// In the rankings.
    pub title: bool,
    pub rows: u8,
}

impl Default for Overlay {
    fn default() -> Self {
        Overlay {
            size: 100,
            side: String::new(),
            height: String::new(),
            own_colors: false,
            text_color: String::new(),
            nick_color: String::new(),
            accent_color: String::new(),
            background: 0,
            seconds: 0,
            newest_first: false,
            hide: Vec::new(),
            title: true,
            rows: 5,
        }
    }
}

impl Overlay {
    fn normalize(&mut self, name: &str) {
        self.size = self.size.clamp(25, 500);
        self.seconds = self.seconds.min(3600);
        self.rows = self.rows.clamp(1, 5);
        self.background = self.background.min(100);
        let (side, height) = usual_place(name);
        for (value, usual, valid) in [(&mut self.side, side, ["left", "center", "right"]), (&mut self.height, height, ["top", "middle", "bottom"])] {
            if value == usual || !valid.contains(&value.as_str()) {
                value.clear();
            }
        }
        self.hide.retain(|k| k.len() <= 20);
        self.hide.truncate(20);
        if !self.own_colors {
            // The general ones, copied: they would stop following them.
            (self.text_color, self.nick_color, self.accent_color, self.background) = Default::default();
        }
    }

    /// "notice" covers what the app says by itself.
    pub fn shows(&self, kind: &str) -> bool {
        let kind = if ["goal", "points", "reminder", "song"].contains(&kind) { "notice" } else { kind };
        !self.hide.iter().any(|h| h == kind)
    }
}

/// Where each overlay goes if nothing else is chosen. panel.html has the same list.
fn usual_place(name: &str) -> (&'static str, &'static str) {
    let centered = ["wheel", "duel", "auction", "alerts", "raffle", "timer", "viewers", "subtitles"].contains(&name);
    (if centered { "center" } else { "left" }, if name == "feed" { "bottom" } else { "top" })
}

impl Style {
    /// Only what the overlay `name` needs, with its own settings `o` already applied.
    pub fn of(&self, name: &str, o: &Overlay) -> Value {
        let (side, height) = usual_place(name);
        let or = |mine: &String, usual: &str| if mine.is_empty() { usual.to_string() } else { mine.clone() };
        let own = |mine: &String, general: &String| if o.own_colors && !mine.is_empty() { mine.clone() } else { general.clone() };
        json!({
            "size": f64::from(self.size) * f64::from(o.size) / 100.0,
            "font": self.font,
            "text_color": own(&o.text_color, &self.text_color),
            "nick_color": own(&o.nick_color, &self.nick_color),
            "accent_color": own(&o.accent_color, &self.accent_color),
            "background": if o.own_colors { o.background } else { self.background },
            "lines": self.lines,
            "css": self.css,
            "side": or(&o.side, side),
            "height": or(&o.height, height),
            "fades": o.seconds > 0,
            "newest_first": o.newest_first,
            "title": o.title,
            "rows": o.rows,
        })
    }
}

impl Default for Config {
    fn default() -> Self {
        Config {
            username: String::new(),
            language: "en".into(),
            voice: String::new(),
            volume: 100,
            speed: 1.0,
            audio_in_overlay: false,
            pronunciation: vec![],
            gifts: vec![],
            read_chat: true,
            read_gifts: true,
            read_follows: true,
            read_shares: true,
            read_likes: true,
            read_joins: false,
            read_subscriptions: true,
            audience: Audience::default(),
            joins_only_if_they_stay: true,
            phrases: Phrases::default(),
            chat_prefix: String::new(),
            max_length: 0,
            max_nick_length: 20,
            min_diamonds: 0,
            ignore_links: true,
            ignored_users: vec![],
            blocked_words: vec![],
            moderation: BTreeMap::new(),
            allowed_words: vec![],
            filter: Filter::default(),
            mod_commands: false,
            person_voices: vec![],
            gift_voices: vec![],
            diamond_goal: 0,
            like_goal: 0,
            follower_goal: 0,
            goal_message: "Goal reached! Thank you so much!".into(),
            someone: "Someone".into(),
            basic_alerts: true,
            rules: vec![],
            timer: Timer::default(),
            songs: Default::default(),
            points: Default::default(),
            wheel: vec![],
            reminders: vec![],
            style: Style::default(),
            photos: true,
            avatar_closed: String::new(),
            avatar_open: String::new(),
            vts_address: "localhost:8001".into(),
            minecraft_address: "localhost:25575".into(),
            obs: false,
            obs_address: "localhost:4455".into(),
            hotkeys: false,
            panel_in_browser: false,
        }
    }
}

impl Default for Audience {
    fn default() -> Self {
        Audience { everyone: true, followers: false, subscribers: false, moderators: false, gifters: false, club: false, club_level: 1 }
    }
}

impl Default for OwnVoice {
    fn default() -> Self {
        OwnVoice { who: String::new(), from: 0, voice: String::new(), speed: 1.0, pitch: 1.0 }
    }
}

impl Default for Phrases {
    fn default() -> Self {
        Phrases {
            chat: "{nick}: {message}".into(),
            gift: "{nick} sent {gift}!".into(),
            follow: "{nick} followed you!".into(),
            share: "{nick} shared the live".into(),
            likes: "{nick} sent {count} {count|like|likes}".into(),
            join: "{nick} joined".into(),
            subscription: "{nick} subscribed!".into(),
        }
    }
}

impl Default for Timer {
    fn default() -> Self {
        Timer {
            minutes: 60,
            per_diamond: 1.0,
            per_follower: 10.0,
            per_share: 0.0,
            per_100_likes: 0.0,
            per_subscription: 300.0,
            end_message: "Time's up!".into(),
        }
    }
}

impl Default for Style {
    fn default() -> Self {
        Style {
            size: 22,
            overlays: BTreeMap::new(),
            font: String::new(),
            text_color: "#ffffff".into(),
            nick_color: "#7fe9e4".into(),
            accent_color: "#ff4d79".into(),
            background: 0,
            lines: 8,
            css: String::new(),
        }
    }
}

/// Writes aside and renames: an interruption halfway does not leave the file incomplete.
pub fn write(path: &Path, data: &[u8]) -> io::Result<()> {
    fs::create_dir_all(path.parent().unwrap())?;
    let temporary = path.with_extension("tmp");
    let mut options = fs::OpenOptions::new();
    options.write(true).create(true).truncate(true);
    // For this user only: the secret and the webhook addresses are stored here.
    #[cfg(unix)]
    std::os::unix::fs::OpenOptionsExt::mode(&mut options, 0o600);
    io::Write::write_all(&mut options.open(&temporary)?, data)?;
    fs::rename(temporary, path)
}

fn between_half_and_double(n: f64) -> f64 {
    if n.is_finite() { n.clamp(0.5, 2.0) } else { 1.0 }
}

impl OwnVoice {
    pub fn normalize(mut self) -> Self {
        self.who = self.who.trim().to_lowercase();
        (self.speed, self.pitch) = (between_half_and_double(self.speed), between_half_and_double(self.pitch));
        self
    }
}

impl Config {
    /// With what `json` brings and the rest as it was, so two devices open at once do not wipe each other's
    /// settings.
    pub fn with_changes(&self, json: &[u8]) -> serde_json::Result<Self> {
        let mut everything = serde_json::to_value(self)?;
        for (key, value) in serde_json::from_slice::<serde_json::Map<String, serde_json::Value>>(json)? {
            everything[key] = value;
        }
        let mut new = serde_json::from_value::<Self>(everything)?.normalize();
        if new.language != self.language {
            new.switch_from(&self.language);
        }
        Ok(new)
    }

    /// When the language changes, so does everything nobody customised: phrases, chat commands and a voice that
    /// no longer fits.
    pub fn switch_from(&mut self, previous: &str) {
        let (before, now) = (languages::factory(previous), languages::factory(&self.language));
        let (f, b, n) = (&mut self.phrases, before.phrases, now.phrases);
        for (current, before, now) in [
            (&mut f.chat, b.chat, n.chat),
            (&mut f.gift, b.gift, n.gift),
            (&mut f.follow, b.follow, n.follow),
            (&mut f.share, b.share, n.share),
            (&mut f.likes, b.likes, n.likes),
            (&mut f.join, b.join, n.join),
            (&mut f.subscription, b.subscription, n.subscription),
            (&mut self.goal_message, before.goal, now.goal),
            (&mut self.timer.end_message, before.end, now.end),
            (&mut self.songs.command, before.song_command, now.song_command),
            (&mut self.songs.remove_command, before.remove_command, now.remove_command),
            (&mut self.points.name, before.points, now.points),
            (&mut self.points.command, before.points_command, now.points_command),
        ] {
            if *current == before {
                *current = now;
            }
        }
        self.someone = now.someone;
        if self.voice.strip_prefix(voice::NEURAL).is_some_and(|v| v.split('_').next() != Some(&self.language)) {
            self.voice.clear();
        }
    }

    pub fn normalize(mut self) -> Self {
        // Many people paste the whole link: https://www.tiktok.com/@ana/live?lang=es
        let username = self.username.rsplit('@').next().unwrap_or_default();
        self.username = username.split(['/', '?']).next().unwrap_or_default().trim().to_string();
        self.language = self.language.trim().to_lowercase();
        self.volume = self.volume.min(100);
        self.speed = between_half_and_double(self.speed);
        for voices in [&mut self.person_voices, &mut self.gift_voices] {
            *voices = std::mem::take(voices).into_iter().map(OwnVoice::normalize).collect();
        }
        self.person_voices.retain(|v| !v.who.is_empty());
        self.audience.club_level = self.audience.club_level.max(1);
        self.chat_prefix = self.chat_prefix.trim().to_lowercase();
        for list in [&mut self.ignored_users, &mut self.blocked_words, &mut self.allowed_words, &mut self.pronunciation] {
            // An empty entry would match every message.
            list.iter_mut().for_each(|s| *s = s.trim().to_lowercase());
            list.retain(|s| !s.is_empty());
        }
        self.moderation = moderation::levels(&self.moderation);
        self.filter = Filter::new(&self.moderation, &self.allowed_words);
        for r in &mut self.gifts {
            for field in [&mut r.original, &mut r.one, &mut r.many] {
                *field = field.trim().to_string();
            }
        }
        self.gifts.retain(|r| !r.original.is_empty() && !r.one.is_empty());
        for r in &mut self.rules {
            r.filter = r.filter.trim().to_lowercase();
            r.vts = r.vts.trim().to_string();
            r.webhook = r.webhook.trim().to_string();
            r.keys = r.keys.trim().to_lowercase();
            r.keys_ms = r.keys_ms.min(crate::game::MAX_HOLD_MS);
            r.minecraft = r.minecraft.trim().to_string();
            r.seconds = r.seconds.min(60);
            r.obs_seconds = r.obs_seconds.min(3600);
        }
        self.wheel.iter_mut().for_each(|o| *o = o.trim().to_string());
        self.wheel.retain(|o| !o.is_empty());
        self.wheel.truncate(MAX_ON_WHEEL);
        for r in &mut self.reminders {
            r.text = r.text.trim().to_string();
            r.minutes = r.minutes.clamp(1, 24 * 60);
        }
        self.reminders.retain(|r| !r.text.is_empty());
        for d in [&mut self.vts_address, &mut self.obs_address, &mut self.minecraft_address] {
            *d = d.trim().trim_start_matches("ws://").trim_end_matches('/').to_string();
        }
        if self.obs_address.is_empty() {
            self.obs_address = Self::default().obs_address;
        }
        let factory = languages::factory(&self.language);
        self.someone = factory.someone;
        self.songs = self.songs.normalize(&factory.song_command, &factory.remove_command);
        self.points = self.points.normalize(&factory.points, &factory.points_command);
        self.style.lines = self.style.lines.clamp(1, 30);
        self.style.overlays.iter_mut().for_each(|(name, o)| o.normalize(name));
        self.style.overlays.retain(|name, o| name.len() <= 20 && name.bytes().all(|b| b.is_ascii_lowercase()) && *o != Overlay::default());
        while self.style.overlays.len() > 40 {
            self.style.overlays.pop_last();
        }
        self.style.background = self.style.background.min(100);
        self
    }

    pub fn load() -> Self {
        let path = path();
        let Ok(data) = fs::read(&path) else { return Self::default().normalize() };
        serde_json::from_slice::<Config>(&data).map(Self::normalize).unwrap_or_else(|e| {
            // It is set aside instead of letting the next save erase it.
            _ = fs::rename(&path, path.with_extension("json.damaged"));
            crate::console(&format!("* The settings had an error ({e}); factory values are used."));
            Self::default()
        })
    }

    pub fn save(&self) -> io::Result<()> {
        if cfg!(test) {
            return Ok(()); // it would be the real settings of whoever runs the tests
        }
        write(&path(), &serde_json::to_vec_pretty(self)?)
    }
}

fn path() -> PathBuf {
    paths::config().join("config.json")
}

/// Something has been saved before.
pub fn exists() -> bool {
    path().exists()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn each_overlay_has_its_own_settings_within_limits() {
        let c: Config = serde_json::from_str(
            r##"{"style":{"overlays":{"likes":{"size":9000,"side":"up","rows":0},"timer":{"size":1,"text_color":"#000000"},"goals":{"side":"left","height":"top"},"<b>":{"size":150},
                "feed":{"own_colors":true,"text_color":"#000000","hide":["join","notice"]}}}}"##,
        )
        .unwrap();
        let c = c.normalize();
        let o = &c.style.overlays;
        assert_eq!(o.keys().collect::<Vec<_>>(), ["feed", "likes", "timer"]);
        assert_eq!((o["likes"].size, o["likes"].side.as_str(), o["likes"].rows, o["timer"].size), (500, "", 1, 25));
        assert!(o["feed"].shows("chat") && !o["feed"].shows("join") && !o["feed"].shows("song"));
        let (feed, timer) = (c.style.of("feed", &o["feed"]), c.style.of("timer", &o["timer"]));
        assert_eq!((&feed["text_color"], &feed["nick_color"]), (&json!("#000000"), &json!(c.style.nick_color)));
        assert_eq!((&feed["height"], &timer["side"]), (&json!("bottom"), &json!("center")));
        assert_eq!((&timer["text_color"], &timer["size"]), (&json!(c.style.text_color), &json!(5.5)));
    }

    #[test]
    fn accepts_files_from_previous_versions() {
        let c: Config =
            serde_json::from_str(r#"{"username":" @ana ","volume":200,"rules":[{"when":"gift","obs":"de otra versión"}],"desconocido":1}"#).unwrap();
        let c = c.normalize();
        assert_eq!((c.username.as_str(), c.volume, c.language.as_str(), c.rules.len()), ("ana", 100, "en", 1));
        assert_eq!((c.obs, c.obs_address.as_str()), (false, "localhost:4455"));
        // Before, who is read could not be chosen.
        assert!(c.audience.everyone && !c.mod_commands);
        let c: Config =
            serde_json::from_str(r#"{"audience":{"everyone":false,"club":true,"club_level":0},"person_voices":[{"who":" @Ana ","speed":9},{"voice":"x"}]}"#)
                .unwrap();
        let c = c.normalize();
        assert_eq!((c.audience.club_level, c.person_voices), (1, vec![OwnVoice { who: "@ana".into(), speed: 2.0, ..Default::default() }]));
    }

    #[test]
    fn only_what_arrives_changes() {
        let c = Config { volume: 30, ignored_users: vec!["pepe".into()], ..Config::default() };
        let c = c.with_changes(br#"{"read_likes":true,"username":"https://www.tiktok.com/@ana/live?lang=es"}"#).unwrap();
        assert_eq!((c.volume, c.read_likes, c.username.as_str(), c.ignored_users.len()), (30, true, "ana", 1));
        let c = Config { voice: "piper:es_ES-x".into(), ..c.with_changes(br#"{"language":"es"}"#).unwrap() };
        assert_eq!((c.phrases.join.as_str(), c.songs.command.as_str(), c.someone.as_str()), ("{nick} entró al directo", "!cancion", "Alguien"));
        let en = c.with_changes(br#"{"language":"en","goal_message":"Mi frase"}"#).unwrap();
        assert_eq!((en.phrases.join.as_str(), en.goal_message.as_str(), en.voice.as_str()), ("{nick} joined", "Mi frase", ""));
        let strict = c.with_changes(br#"{"moderation":{"es":"strict"},"allowed_words":["Mierda "]}"#).unwrap();
        assert_eq!((strict.moderation["es"].as_str(), strict.moderation["en"].as_str()), ("strict", "light"));
        assert!(strict.filter.blocks("joder") && !strict.filter.blocks("mierda") && !serde_json::to_string(&strict).unwrap().contains("filter"));
        assert!(c.with_changes(b"[]").is_err() && c.with_changes(br#"{"volume":"loud"}"#).is_err());
    }
}

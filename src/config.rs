//! The settings: everything the panel can change, with its factory value and its limits, and how they are stored.

use crate::counters::{self, Counter};
use crate::moderation::{self, Filter};
use crate::platforms::Platform;
use crate::sounds::Sounds;
use crate::{hotkeys, languages, paths, voice};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::collections::{BTreeMap, HashSet};
use std::path::{Path, PathBuf};
use std::{fs, io};

/// More would not be readable.
const MAX_ON_WHEEL: usize = 24;
/// They have to fit on screen together.
pub const MAX_GIFT_GOALS: usize = 6;
const MAX_LABEL: usize = 60;
/// Letters of the name of a button: it has to fit in it.
const MAX_BUTTON: usize = 40;
/// There are fewer overlays than this.
const MAX_IN_SCENE: usize = 30;

/// Everything is optional in the file: whatever is missing takes the default value.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
#[serde(default)]
pub struct Config {
    /// On TikTok. Those of the other platforms are in `platforms`.
    pub username: String,
    pub platforms: Platforms,
    /// The one that was used or saved last, of those in `profiles.rs`. It may have been deleted since.
    pub profile: String,

    /// Two-letter code. Decides the automatic voice, the pronunciation and the gift names.
    pub language: String,
    /// "" = the best one available in that language. See `Voice::new`.
    pub voice: String,
    pub volume: u8,
    /// That of every sound, apart from the voice. Up to 1.2.0 they followed `volume`: without it, they still do until it is touched.
    #[serde(default)]
    pub sounds_volume: Option<u8>,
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
    /// How many of certain gifts.
    pub gift_goals: Vec<GiftGoal>,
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
    pub quiz: crate::quiz::Settings,
    pub effects: crate::effects::Settings,
    pub credits: Goodbye,
    /// What sounds at each moment that has no rule with its own.
    pub sounds: BTreeMap<String, Sounds>,
    pub reminders: Vec<Reminder>,
    /// Changed one by one, with `State::count`: the panel does not send them along with the rest.
    pub counters: Vec<Counter>,

    pub style: Style,
    pub scene: Scene,
    /// Overlays load profile photos and gift drawings from TikTok.
    pub photos: bool,
    /// Avatar images with the mouth closed and open; empty = the built-in face.
    pub avatar_closed: String,
    pub avatar_open: String,
    /// Address of the VTube Studio API; it can be on another computer.
    pub vts_address: String,
    /// RCON of the Minecraft server. Its password is not here: see `game::connect`.
    pub minecraft_address: String,
    /// Streamer.bot's WebSocket server. Its password is not here: see `streamerbot::connect`.
    pub streamerbot_address: String,
    /// Control OBS. Its password is not here: see `obs::PASSWORD_FILE`.
    pub obs: bool,
    pub obs_address: String,
    /// The shortcuts of `shortcuts` work from any window, on Windows.
    pub hotkeys: bool,
    /// The keys of each command: "pause" -> "ctrl+alt+p". Without keys, it has no shortcut.
    pub shortcuts: BTreeMap<String, String>,
    /// On Windows, the panel opens in the user's browser instead of its own window.
    pub panel_in_browser: bool,
    /// What closing the window does, on Windows, or leaving the app with “Back” in the middle of a live, on Android:
    /// "ask", "background" (it keeps reading) or "quit".
    pub on_close: String,
    /// In Spanish and English, names and messages in Japanese, Chinese, Korean, Russian… are read by how they sound.
    pub read_other_alphabets: bool,
    /// Asks GitHub, when the app opens, whether there is a newer version. It only tells.
    pub check_updates: bool,
    /// Also those that come out to be tried, before each final one.
    pub trial_versions: bool,
}

/// What each platform has of its own.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
#[serde(default)]
pub struct Platforms {
    pub tiktok: OwnPlatform,
    pub twitch: OwnPlatform,
    pub youtube: OwnPlatform,
    pub kick: OwnPlatform,
}

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
#[serde(default)]
pub struct OwnPlatform {
    pub on: bool,
    /// Empty in TikTok's: it is `Config::username`.
    pub channel: String,
    /// Whose messages are read: "" (everyone), "subscribers", "moderators" or "nobody". On TikTok, `Config::audience` decides:
    /// there it is known who follows.
    pub read: String,
    /// "" = the same as everyone, and then the speed and the pitch too.
    pub voice: OwnVoice,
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

/// So many of a gift.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Default)]
#[serde(default)]
pub struct GiftGoal {
    /// Its name or part of it, in any language.
    pub gift: String,
    pub goal: i64,
}

/// What to do when something specific happens.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Default)]
#[serde(default)]
pub struct Rule {
    /// "gift", "follow", "share", "likes", "subscription", "join", "chat", "first" (the first message of each person in the
    /// live), "goal" or "button" (one that whoever streams has at hand: see `State::press`).
    pub when: String,
    /// Part of the gift's name, the command the chat message starts with, the name of the button or, when someone joins or writes
    /// for the first time, who. See `people::is`.
    pub filter: String,
    /// Diamonds or likes from which it applies.
    pub min: i64,
    /// Only for "followers", "subscribers", "club", "gifters" or "moderators"; empty = anyone.
    pub who: String,
    pub sounds: Sounds,
    /// Only one, as it was until 1.0.1. It becomes one of `sounds`.
    #[serde(skip_serializing)]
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
    /// Name of the Streamer.bot action to run.
    pub streamerbot: String,
    /// Spin the wheel.
    pub wheel: bool,
    /// Seconds it adds to the timer.
    pub timer: u32,
    /// "fireworks" or "hearts": what moves in that overlay.
    pub effect: String,
    /// Points it costs whoever types the command.
    pub cost: u32,
    /// Name of the counter it adds to.
    pub counter: String,
    /// Seconds that must pass before it repeats.
    pub wait: u32,
    /// The same, but only for whoever fired it.
    pub wait_each: u32,
    /// What the audience reads in the overlay of what each gift does. Without it, the app says it if it can.
    pub label: String,
    /// Kept for another day: as if it did not exist, except to try it.
    pub off: bool,
}

impl Rule {
    /// Whether anything would happen, besides knowing when.
    pub fn does_something(&self) -> bool {
        let sounds = if self.sounds.files.is_empty() { Sounds::default() } else { self.sounds.clone() };
        let when = Rule { when: String::new(), filter: String::new(), min: 0, who: String::new(), cost: 0, wait: 0, wait_each: 0, off: false, ..self.clone() };
        Rule { sounds, image: String::new(), label: String::new(), ..when } != Rule::default()
    }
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
    /// It waits until someone writes in the chat, so that it is not said over and over to nobody.
    pub if_chat: bool,
}

impl Default for Reminder {
    fn default() -> Self {
        Reminder { text: String::new(), minutes: 15, read: true, show: true, if_chat: false }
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
    /// From these hours on, what the audience does no longer adds time. 0 = no limit.
    pub most_hours: u32,
    pub end_message: String,
}

/// Letters of the goodbye: it has to fit in the middle of a phone.
const MAX_GOODBYE: usize = 200;

/// The credits at the end of the live.
#[derive(Default, Serialize, Deserialize, Clone, Debug, PartialEq)]
#[serde(default)]
pub struct Goodbye {
    /// Empty = the one of the language.
    pub message: String,
    /// They also start when the timer ends.
    pub after_timer: bool,
}

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
#[serde(default)]
pub struct Style {
    pub size: u32,
    /// The ready-made look, from LOOKS in common.js: the shape and the letters. Its colours are copied below, to be changed one by one.
    pub look: String,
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
    /// In the one of the songs, those that come next too.
    pub next: bool,
}

/// Several overlays in one link: a single page in the streaming program weighs less than one for each.
#[derive(Serialize, Deserialize, Clone, Debug, Default, PartialEq)]
#[serde(default)]
pub struct Scene {
    /// "tall" (1080 × 1920) or "wide" (1920 × 1080).
    pub shape: String,
    /// Where each overlay goes. The ones missing are not in it.
    pub places: BTreeMap<String, Place>,
    /// The names of `places`, from the one in front to the one at the back.
    pub order: Vec<String>,
}

/// A room of the scene, in percentages, and since 1.2.5 the exact `frame` too. With a frame the rest is only a copy of it, for the
/// versions that do not know it: that is why these are still whole numbers.
#[derive(Serialize, Deserialize, Clone, Debug, Default, PartialEq)]
#[serde(default)]
pub struct Place {
    pub x: u8,
    pub y: u8,
    pub wide: u8,
    pub tall: u8,
    /// Where what is seen goes inside of that room, from 0 (the left, the top) to 100. None: as its side and its height say.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub across: Option<u8>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub down: Option<u8>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub frame: Option<Frame>,
    /// Kept in its place, but not shown.
    pub hidden: bool,
    /// The panel neither moves it nor changes its size.
    pub locked: bool,
}

/// What is seen of an overlay, in pixels of the scene. The letters do not depend on it: they have their own size.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
#[serde(default)]
pub struct Frame {
    pub x: u16,
    pub y: u16,
    pub wide: u16,
    pub tall: u16,
    /// Percentage of the letter size of all the overlays.
    pub letters: f64,
    /// The width was chosen. If not, it is the one of what is shown.
    pub by_hand: bool,
}

/// Smaller, there would be nothing to grab it by.
const SMALLEST_FRAME: u16 = 20;

impl Default for Frame {
    fn default() -> Self {
        Frame { x: 0, y: 0, wide: 0, tall: 0, letters: 100.0, by_hand: false }
    }
}

impl Frame {
    fn normalize(&mut self, wide: u16, tall: u16) {
        (self.wide, self.tall) = (self.wide.clamp(SMALLEST_FRAME, wide), self.tall.clamp(SMALLEST_FRAME, tall));
        (self.x, self.y) = (self.x.min(wide - self.wide), self.y.min(tall - self.tall));
        self.letters = if self.letters.is_finite() { (self.letters.clamp(10.0, 1000.0) * 10.0).round() / 10.0 } else { 100.0 };
    }
}

impl Place {
    fn normalize(&mut self, wide: u16, tall: u16) {
        if let Some(f) = &mut self.frame {
            f.normalize(wide, tall);
            let part = |n: u16, all: u16| ((100 * u32::from(n) + u32::from(all) / 2) / u32::from(all)) as u8;
            (self.x, self.y, self.wide, self.tall) = (part(f.x, wide), part(f.y, tall), part(f.wide, wide), part(f.tall, tall));
            (self.across, self.down) = (None, None);
        }
        (self.wide, self.tall) = (self.wide.clamp(5, 100), self.tall.clamp(5, 100));
        (self.x, self.y) = (self.x.min(100 - self.wide), self.y.min(100 - self.tall));
        (self.across, self.down) = (self.across.map(|n| n.min(100)), self.down.map(|n| n.min(100)));
    }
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
            next: false,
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

impl Default for Platforms {
    fn default() -> Self {
        let off = OwnPlatform { on: false, channel: String::new(), read: String::new(), voice: OwnVoice::default() };
        Platforms { tiktok: OwnPlatform { on: true, ..off.clone() }, twitch: off.clone(), youtube: off.clone(), kick: off }
    }
}

impl Default for OwnPlatform {
    fn default() -> Self {
        Platforms::default().twitch
    }
}

impl Platforms {
    pub fn of(&self, platform: Platform) -> &OwnPlatform {
        match platform {
            Platform::TikTok => &self.tiktok,
            Platform::Twitch => &self.twitch,
            Platform::YouTube => &self.youtube,
            Platform::Kick => &self.kick,
        }
    }

    fn normalize(&mut self) {
        self.tiktok.channel.clear();
        self.tiktok.read.clear();
        for (platform, own) in [(Platform::Twitch, &mut self.twitch), (Platform::YouTube, &mut self.youtube), (Platform::Kick, &mut self.kick)] {
            own.channel = platform.channel(&own.channel).unwrap_or_default();
        }
        for own in [&mut self.tiktok, &mut self.twitch, &mut self.youtube, &mut self.kick] {
            if !["subscribers", "moderators", "nobody"].contains(&own.read.as_str()) {
                own.read.clear();
            }
            own.voice = std::mem::take(&mut own.voice).normalize();
            (own.voice.who, own.voice.from) = Default::default();
        }
    }
}

impl Scene {
    fn normalize(&mut self) {
        if self.shape != "wide" {
            self.shape = "tall".into();
        }
        // Not itself, without end, nor the one that is only heard: apart, its volume can be changed in the program.
        self.places.retain(|name, _| is_overlay_name(name) && !["scene", "audio"].contains(&name.as_str()));
        while self.places.len() > MAX_IN_SCENE {
            self.places.pop_last();
        }
        let (wide, tall) = if self.shape == "wide" { (1920, 1080) } else { (1080, 1920) };
        self.places.values_mut().for_each(|p| p.normalize(wide, tall));
        let mut seen = HashSet::new();
        self.order.retain(|name| self.places.contains_key(name) && seen.insert(name.clone()));
        // Those that have no turn yet go in front: first the alerts, and the small ones before the big ones, that would cover them.
        let mut new: Vec<_> = self.places.iter().filter(|(name, _)| !seen.contains(*name)).collect();
        new.sort_by_key(|(name, p)| (*name != "alerts", u16::from(p.wide) * u16::from(p.tall)));
        let new: Vec<_> = new.into_iter().map(|(name, _)| name.clone()).collect();
        self.order.splice(0..0, new);
    }

    /// What the overlay draws: what is hidden is not even asked for.
    pub fn shown(&self) -> Scene {
        let mut s = self.clone();
        s.places.retain(|_, p| !p.hidden);
        s.order.retain(|name| s.places.contains_key(name));
        s
    }
}

fn is_overlay_name(name: &str) -> bool {
    (1..=20).contains(&name.len()) && name.bytes().all(|b| b.is_ascii_lowercase())
}

/// Where each overlay goes if nothing else is chosen. panel.html has the same list.
fn usual_place(name: &str) -> (&'static str, &'static str) {
    let centered =
        ["wheel", "duel", "auction", "quiz", "throne", "race", "fireworks", "alerts", "raffle", "timer", "viewers", "subtitles", "credits", "battle"]
            .contains(&name);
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
            // In a scene each one has its own, from this one.
            "general": self.size,
            "look": self.look,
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
            "next": o.next,
        })
    }
}

impl Default for Config {
    fn default() -> Self {
        Config {
            username: String::new(),
            platforms: Platforms::default(),
            profile: String::new(),
            language: "en".into(),
            voice: String::new(),
            volume: 100,
            sounds_volume: Some(100),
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
            gift_goals: vec![],
            goal_message: "Goal reached! Thank you so much!".into(),
            someone: "Someone".into(),
            basic_alerts: true,
            rules: vec![],
            timer: Timer::default(),
            songs: Default::default(),
            points: Default::default(),
            wheel: vec![],
            quiz: Default::default(),
            effects: Default::default(),
            credits: Goodbye::default(),
            sounds: BTreeMap::new(),
            reminders: vec![],
            counters: vec![],
            style: Style::default(),
            scene: Scene::default(),
            photos: true,
            avatar_closed: String::new(),
            avatar_open: String::new(),
            vts_address: "localhost:8001".into(),
            minecraft_address: "localhost:25575".into(),
            streamerbot_address: "127.0.0.1:8080".into(),
            obs: false,
            obs_address: "localhost:4455".into(),
            hotkeys: false,
            shortcuts: hotkeys::usual(),
            panel_in_browser: false,
            on_close: "ask".into(),
            read_other_alphabets: true,
            check_updates: true,
            trial_versions: false,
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
            most_hours: 0,
            end_message: "Time's up!".into(),
        }
    }
}

impl Default for Style {
    fn default() -> Self {
        Style {
            size: 22,
            look: String::new(),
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

/// The address of another program as the app keeps it: "ws://127.0.0.1:8080/" is "127.0.0.1:8080".
pub fn plain_address(written: &str) -> String {
    written.trim().trim_start_matches("ws://").trim_end_matches('/').to_string()
}

/// Unlike `with_extension`, "a.png" and "a.wav" do not end up with the same one.
fn with_suffix(path: &Path, suffix: &str) -> PathBuf {
    let mut name = path.as_os_str().to_owned();
    name.push(suffix);
    name.into()
}

/// Writes aside and renames: neither an interruption halfway nor a full disk leave the file incomplete.
pub fn write(path: &Path, data: &[u8]) -> io::Result<()> {
    write_with(path, data, fs::File::sync_all)
}

/// Without waiting for the disk, for what is repeated every minute and can be lost.
pub fn write_soon(path: &Path, data: &[u8]) -> io::Result<()> {
    write_with(path, data, |_| Ok(()))
}

/// `settle`: without waiting for the data to reach the disk, a power cut can leave the new name with nothing in it.
fn write_with(path: &Path, data: &[u8], settle: impl FnOnce(&fs::File) -> io::Result<()>) -> io::Result<()> {
    fs::create_dir_all(path.parent().unwrap())?;
    let temporary = with_suffix(path, ".tmp");
    let mut options = fs::OpenOptions::new();
    options.write(true).create(true).truncate(true);
    // For this user only: the secret and the webhook addresses are stored here.
    #[cfg(unix)]
    std::os::unix::fs::OpenOptionsExt::mode(&mut options, 0o600);
    let mut file = options.open(&temporary)?;
    let written = io::Write::write_all(&mut file, data).and_then(|_| settle(&file));
    drop(file); // Windows does not rename an open file
    let r = written.and_then(|_| fs::rename(&temporary, path));
    if r.is_err() {
        // On a full disk, half a file only takes up the room that is missing.
        _ = fs::remove_file(temporary);
    }
    r
}

/// None if there is nothing saved. An antivirus or a copy in the cloud can hold a file for a moment: that is not the
/// same as not having it, and whoever took it for that would erase it with the next save.
pub fn read(path: &Path) -> io::Result<Option<Vec<u8>>> {
    let mut attempts = 5;
    loop {
        match fs::read(path) {
            Ok(data) => return Ok(Some(data)),
            Err(e) if e.kind() == io::ErrorKind::NotFound => return Ok(None),
            Err(e) => {
                attempts -= 1;
                if attempts == 0 {
                    return Err(e);
                }
            }
        }
        std::thread::sleep(std::time::Duration::from_millis(100));
    }
}

/// Keeps a copy of a damaged file, which the next save would erase, and says where. If it is not possible, it is still in its place.
pub fn set_aside(path: &Path) -> PathBuf {
    let copy = with_suffix(path, ".damaged");
    // Without room for a copy, the file itself.
    let kept = fs::copy(path, &copy).is_ok() || fs::rename(path, &copy).is_ok();
    if kept { copy } else { path.into() }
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
    /// The channels to follow, one for each platform that is on.
    pub fn channels(&self) -> Vec<(Platform, String)> {
        let channel = |p: Platform| if p == Platform::TikTok { &self.username } else { &self.platforms.of(p).channel };
        Platform::ALL.into_iter().filter(|p| self.platforms.of(*p).on && !channel(*p).is_empty()).map(|p| (p, channel(p).clone())).collect()
    }

    /// With another TikTok username, only this once.
    pub fn channels_with(&self, username: &str) -> Vec<(Platform, String)> {
        let others = self.channels().into_iter().filter(|(p, _)| *p != Platform::TikTok);
        Platform::TikTok.channel(username).map(|u| (Platform::TikTok, u)).into_iter().chain(others).collect()
    }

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

    /// As they come, except who you are, your language and who and what you block: nobody should come back by surprise.
    pub fn factory(&self) -> Self {
        let factory = Self::default();
        let previous = factory.language.clone();
        let mut new = Config {
            username: self.username.clone(),
            platforms: self.platforms.clone(),
            language: self.language.clone(),
            ignored_users: self.ignored_users.clone(),
            blocked_words: self.blocked_words.clone(),
            allowed_words: self.allowed_words.clone(),
            ..factory
        };
        new.switch_from(&previous);
        new.normalize()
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
            (&mut self.points.one, before.point, now.point),
            (&mut self.points.command, before.points_command, now.points_command),
            (&mut self.points.top_command, before.top_command, now.top_command),
            (&mut self.points.shop_command, before.shop_command, now.shop_command),
            (&mut self.points.give_command, before.give_command, now.give_command),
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
        self.username = Platform::TikTok.channel(&self.username).unwrap_or_default();
        self.platforms.normalize();
        self.language = self.language.trim().to_lowercase();
        self.volume = self.volume.min(100);
        self.sounds_volume = Some(self.sounds_volume.unwrap_or(self.volume).min(100));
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
        self.moderation = moderation::levels(&self.moderation, &self.language);
        self.filter = Filter::new(&self.moderation, &self.language, &self.allowed_words);
        for r in &mut self.gifts {
            for field in [&mut r.original, &mut r.one, &mut r.many] {
                *field = field.trim().to_string();
            }
        }
        self.timer.most_hours = self.timer.most_hours.min(99);
        self.gift_goals.iter_mut().for_each(|g| g.gift = g.gift.trim().to_string());
        self.gift_goals.retain(|g| g.goal > 0 && !g.gift.is_empty());
        self.gift_goals.truncate(MAX_GIFT_GOALS);
        counters::normalize(&mut self.counters);
        self.gifts.retain(|r| !r.original.is_empty() && !r.one.is_empty());
        self.sounds.values_mut().for_each(Sounds::normalize);
        self.sounds.retain(|moment, s| crate::sounds::MOMENTS.contains(&moment.as_str()) && !s.files.is_empty());
        for r in &mut self.rules {
            let old = std::mem::take(&mut r.sound);
            if r.sounds.files.is_empty() {
                r.sounds.files.push(old);
            }
            r.sounds.normalize();
            // The name of a button is seen as it was typed.
            r.filter = match r.when.as_str() {
                // It also goes between quotes, for a Stream Deck.
                "button" => r.filter.replace('"', "").split_whitespace().collect::<Vec<_>>().join(" ").chars().take(MAX_BUTTON).collect(),
                _ => r.filter.trim().to_lowercase(),
            };
            r.vts = r.vts.trim().to_string();
            r.webhook = r.webhook.trim().to_string();
            r.keys = r.keys.trim().to_lowercase();
            r.timer = r.timer.min(24 * 3600);
            if !["fireworks", "hearts"].contains(&r.effect.as_str()) {
                r.effect.clear();
            }
            r.keys_ms = r.keys_ms.min(crate::game::MAX_HOLD_MS);
            r.minecraft = r.minecraft.trim().to_string();
            r.streamerbot = r.streamerbot.trim().to_string();
            r.seconds = r.seconds.min(60);
            r.obs_seconds = r.obs_seconds.min(3600);
            r.label = r.label.trim().chars().take(MAX_LABEL).collect();
        }
        self.wheel.iter_mut().for_each(|o| *o = o.trim().to_string());
        self.wheel.retain(|o| !o.is_empty());
        self.wheel.truncate(MAX_ON_WHEEL);
        self.quiz = self.quiz.normalize();
        self.credits.message = self.credits.message.trim().chars().take(MAX_GOODBYE).collect();
        hotkeys::normalize(&mut self.shortcuts, |button| self.rules.iter().any(|r| r.when == "button" && r.filter == button));
        for r in &mut self.reminders {
            r.text = r.text.trim().to_string();
            r.minutes = r.minutes.clamp(1, 24 * 60);
        }
        self.reminders.retain(|r| !r.text.is_empty());
        for d in [&mut self.vts_address, &mut self.obs_address, &mut self.minecraft_address, &mut self.streamerbot_address] {
            *d = plain_address(d);
        }
        if !["ask", "background", "quit"].contains(&self.on_close.as_str()) {
            self.on_close = Self::default().on_close;
        }
        if self.obs_address.is_empty() {
            self.obs_address = Self::default().obs_address;
        }
        let factory = languages::factory(&self.language);
        self.songs = self.songs.normalize(&factory.song_command, &factory.remove_command);
        self.points = self.points.normalize(&factory);
        self.someone = factory.someone;
        self.style.lines = self.style.lines.clamp(1, 30);
        if self.style.look.len() > 20 || !self.style.look.bytes().all(|b| b.is_ascii_lowercase()) {
            self.style.look.clear();
        }
        self.style.overlays.iter_mut().for_each(|(name, o)| o.normalize(name));
        self.style.overlays.retain(|name, o| is_overlay_name(name) && *o != Overlay::default());
        while self.style.overlays.len() > 40 {
            self.style.overlays.pop_last();
        }
        self.style.background = self.style.background.min(100);
        self.scene.normalize();
        self
    }

    /// The saved ones, and what to tell the user if something in them was lost. Err: they are there but can't be read;
    /// opening with the factory ones would end up erasing them.
    pub fn load() -> io::Result<(Self, Option<String>)> {
        let path = path();
        let Some(data) = read(&path)? else { return Ok((Self::default().normalize(), None)) };
        let (config, error) = Self::understand(&data);
        let told = |e| {
            format!("Part of the settings could not be read and is back to its factory values ({e}). The previous file is in {}", set_aside(&path).display())
        };
        Ok((config, error.map(told)))
    }

    /// Whatever can be used. A value this version does not understand must not take all the others with it.
    fn understand(data: &[u8]) -> (Self, Option<serde_json::Error>) {
        let error = match serde_json::from_slice::<Self>(data) {
            Ok(mut c) => {
                // Up to 1.0.1 the entries had no filter, and that of a rule that used to be for a gift stayed there, unseen.
                if !data.windows(8).any(|w| w == b"\"scene\":") {
                    c.rules.iter_mut().filter(|r| r.when == "join").for_each(|r| r.filter.clear());
                }
                return (c.normalize(), None);
            }
            Err(e) => e,
        };
        let mut everything = serde_json::from_slice::<serde_json::Map<String, Value>>(data).unwrap_or_default();
        everything.retain(|key, value| serde_json::from_value::<Self>(json!({ key.as_str(): value })).is_ok());
        (serde_json::from_value::<Self>(everything.into()).unwrap_or_default().normalize(), Some(error))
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
    fn the_sounds_have_their_own_volume() {
        let both = |c: &Config| (c.volume, c.sounds_volume);
        let old = Config::understand(br#"{"volume":30}"#).0;
        assert_eq!(both(&old), (30, Some(30)), "after updating, everything is heard as before");
        assert_eq!(both(&old.with_changes(br#"{"volume":80}"#).unwrap()), (80, Some(30)));
        assert_eq!(both(&old.with_changes(br#"{"sounds_volume":250}"#).unwrap()), (30, Some(100)));
        assert_eq!(both(&Config::default().with_changes(br#"{"volume":10}"#).unwrap()), (10, Some(100)));
    }

    #[test]
    fn a_leftover_filter_of_1_0_does_not_silence_a_rule() {
        let filter = |extra: &str| {
            let (c, e) = Config::understand(format!(r#"{{"rules":[{{"when":"join","filter":"rosa"}},{{"when":"gift","filter":"rosa"}}]{extra}}}"#).as_bytes());
            assert!(e.is_none());
            c.rules.iter().map(|r| r.filter.clone()).collect::<Vec<_>>()
        };
        assert_eq!((filter(""), filter(r#","scene":{}"#)), (vec![String::new(), "rosa".into()], vec!["rosa".to_string(); 2]));
    }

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
    fn a_scene_stays_within_its_limits() {
        let c: Config = serde_json::from_str(
            r#"{"scene":{"shape":"round","places":{"feed":{"x":90,"y":10,"wide":70,"tall":0},"scene":{"wide":50},"audio":{"wide":50},"<b>":{"wide":50}}}}"#,
        )
        .unwrap();
        let c = c.normalize();
        assert_eq!((c.scene.shape.as_str(), c.scene.places.len()), ("tall", 1));
        assert_eq!(c.scene.places["feed"], Place { x: 30, y: 10, wide: 70, tall: 5, ..Default::default() });
        let moved = c.with_changes(br#"{"scene":{"places":{"timer":{"wide":50,"tall":10,"across":200,"down":7}}}}"#).unwrap().scene;
        assert_eq!((moved.places["timer"].across, moved.places["timer"].down), (Some(100), Some(7)));
        assert!(!serde_json::to_string(&c.scene).unwrap().contains("across"), "those placed before stay as they were");
        let c = c.with_changes(br#"{"scene":{"shape":"wide"}}"#).unwrap();
        assert_eq!((c.scene.shape.as_str(), c.scene.places.len()), ("wide", 0));
    }

    #[test]
    fn a_frame_stays_inside_of_the_scene_and_the_versions_before_it_understand_the_rest() {
        let scene = |json: &str| Config::default().with_changes(format!(r#"{{"scene":{json}}}"#).as_bytes()).unwrap().scene;
        let s = scene(
            r#"{"places":{"feed":{"frame":{"x":76,"y":756,"wide":756,"tall":580},"across":50,"down":3},
                          "timer":{"frame":{"x":5000,"y":60000,"wide":1,"tall":9,"letters":99999,"by_hand":true},"locked":true}}}"#,
        );
        let feed = &s.places["feed"];
        assert_eq!(feed.frame, Some(Frame { x: 76, y: 756, wide: 756, tall: 580, letters: 100.0, by_hand: false }));
        assert_eq!((feed.x, feed.y, feed.wide, feed.tall, feed.across, feed.down), (7, 39, 70, 30, None, None));
        let timer = &s.places["timer"];
        assert_eq!(timer.frame, Some(Frame { x: 1060, y: 1900, wide: 20, tall: 20, letters: 1000.0, by_hand: true }));
        assert_eq!((timer.x, timer.y, timer.wide, timer.tall, timer.locked), (95, 95, 5, 5, true));
        // As 1.2.4 reads it: with a decimal, or a number that is not from 0 to 255, the whole scene would be lost.
        for p in serde_json::to_value(&s).unwrap()["places"].as_object().unwrap().values() {
            assert!(["x", "y", "wide", "tall"].iter().all(|k| p[k].as_u64().is_some_and(|n| n <= 100)), "{p}");
        }
        // Lying down, there is more room across.
        let s = scene(r#"{"shape":"wide","places":{"feed":{"frame":{"x":1500,"y":900,"wide":300,"tall":400,"letters":87.26}}}}"#);
        assert_eq!(s.places["feed"].frame, Some(Frame { x: 1500, y: 680, wide: 300, tall: 400, letters: 87.3, by_hand: false }));
        let again: Scene = serde_json::from_str(&serde_json::to_string(&s).unwrap()).unwrap();
        assert_eq!(again, s, "the same after being kept");
    }

    #[test]
    fn the_layers_of_a_scene_are_kept_in_order() {
        let scene = |order: &str| -> Scene {
            let text = format!(
                r#"{{"places":{{"credits":{{"wide":100,"tall":100}},"feed":{{"wide":50,"tall":30}},"alerts":{{"wide":80,"tall":30}},"timer":{{"wide":20,"tall":10,"hidden":true}}}},"order":{order}}}"#
            );
            let mut s: Scene = serde_json::from_str(&text).unwrap();
            s.normalize();
            s
        };
        // From a version without layers: the big ones don't cover the rest.
        assert_eq!(scene("[]").order, ["alerts", "timer", "feed", "credits"]);
        // What was chosen stays; what is repeated or not there leaves, and what is missing goes in front.
        let s = scene(r#"["credits","feed","credits","gone","timer"]"#);
        assert_eq!(s.order, ["alerts", "credits", "feed", "timer"]);
        let shown = s.shown();
        assert_eq!((shown.order.join(","), shown.places.contains_key("timer")), ("alerts,credits,feed".into(), false));
        assert!(s.places["timer"].hidden, "it keeps its place");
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

    #[test]
    fn what_is_not_understood_does_not_take_the_rest_with_it() {
        let (c, error) = Config::understand(br#"{"username":"ana","volume":300,"blocked_words":["mala"],"rules":"of the future","style":{"lines":5}}"#);
        assert!(error.is_some());
        assert_eq!((c.username.as_str(), c.volume, c.blocked_words.len(), c.rules.len(), c.style.lines), ("ana", 100, 1, 0, 5));
        // Cut halfway there is nothing to use, but the factory filter has to work.
        for lost in [&br#"{"username":"an"#[..], b"", &[0; 40]] {
            let (c, error) = Config::understand(lost);
            assert!(error.is_some() && c == Config::default().normalize() && c.filter.blocks("mátate ya"));
        }
        assert!(Config::understand(b"{}").1.is_none());
    }

    #[test]
    fn a_file_that_can_not_be_read_is_not_an_absent_one() {
        let folder = std::env::temp_dir().join(format!("cenzontle-config-{}", std::process::id()));
        fs::create_dir_all(folder.join("held.json")).unwrap();
        // A folder can't be read as a file: the same error in every system, also for an administrator.
        assert!(read(&folder.join("held.json")).is_err() && read(&folder.join("absent.json")).unwrap().is_none());
        let file = folder.join("points.json");
        fs::write(&file, "[[7,").unwrap();
        assert_eq!(set_aside(&file), folder.join("points.json.damaged"));
        assert_eq!(fs::read(folder.join("points.json.damaged")).unwrap(), b"[[7,");
        fs::remove_dir_all(folder).unwrap();
    }

    #[test]
    fn a_failed_write_keeps_the_previous_file_and_leaves_nothing_behind() {
        let folder = std::env::temp_dir().join(format!("cenzontle-write-{}", std::process::id()));
        let file = folder.join("a-ding.wav");
        write(&file, b"good").unwrap();
        assert!(write_with(&file, b"bad", |_| Err(io::ErrorKind::StorageFull.into())).is_err());
        assert_eq!((fs::read(&file).unwrap(), fs::read_dir(&folder).unwrap().count()), (b"good".to_vec(), 1));
        fs::remove_dir_all(folder).unwrap();
    }

    #[test]
    fn the_factory_settings_keep_who_you_are_and_who_you_block() {
        let mine = Config::default().with_changes(
            r#"{"username":"ana","language":"es","volume":20,"voice":"piper:es_MX-ald-medium","ignored_users":["troll"],"blocked_words":["x"],
                "shortcuts":{"wheel":"f9"},"hotkeys":true,"wheel":["Sing"],"counters":[{"name":"Deaths","value":3}]}"#
                .as_bytes(),
        );
        let new = mine.unwrap().factory();
        assert_eq!((new.username.as_str(), new.language.as_str(), new.volume, new.hotkeys), ("ana", "es", 100, false));
        assert_eq!((new.ignored_users.len(), new.blocked_words.len(), new.wheel.len(), new.counters.len()), (1, 1, 0, 0));
        assert_eq!((new.shortcuts, new.voice), (hotkeys::usual(), String::new()));
        assert_eq!(new.phrases.follow, languages::factory("es").phrases.follow);
    }
}

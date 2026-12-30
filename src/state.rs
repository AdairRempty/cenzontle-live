//! What the connection, the voice and the web server share.

use crate::access::Access;
use crate::actions::{self, Action};
use crate::audio::Audio;
use crate::battle::{self, Battle};
use crate::config::{self, Config, GiftGoal, MAX_GIFT_GOALS, Overlay, Rule};
use crate::connection::{Listener, Phase};
use crate::counters::{self, Change};
use crate::credits::{Cast, Credits};
use crate::effects::{self, Effects};
use crate::games::{self, Auction, Duel, Poll, Raffle, Timer, Wheel};
use crate::notices::{self, Joins, Streaks};
use crate::people::{self, Command};
use crate::platforms::{self, Platform};
use crate::points::{self, Payment, Points};
use crate::queue::{Message, Queue};
use crate::quiz::{News, Quiz};
use crate::race::Race;
use crate::ranking::Ranking;
use crate::remote::Remote;
use crate::songs::{self, Note, Response, Songs};
use crate::sounds::Sounds;
use crate::text::clean;
use crate::tiktok::{Event, Kind, Person, Roles};
use crate::updates;
use crate::{console, downloads, game, gifts, languages, memory, obs, paths, streamerbot};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::collections::{HashMap, HashSet, VecDeque};
use std::hash::{DefaultHasher, Hash, Hasher};
use std::io::{self, Write};
use std::sync::mpsc::{Receiver, SyncSender, TrySendError, sync_channel};
use std::sync::{Arc, Condvar, Mutex, OnceLock};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

/// Only goes up if something stops working as API.md says.
const API_VERSION: u32 = 1;
const MAX_FEED: usize = 30;
/// People pass through a live all the time: without this, those joining would push the chat out of sight.
const MAX_JOINS_IN_FEED: usize = 3;
const MAX_ALERTS: usize = 10;
/// Latest followers remembered, so that whoever unfollows and follows again is not thanked twice.
const MAX_FOLLOWERS: usize = 500;
/// Untranslated gifts remembered so the user can name them.
const MAX_UNNAMED: usize = 20;
const MAX_BOSSES: usize = 100;
const REMINDER_SECONDS: u32 = 8;
const MAX_PENDING_EVENTS: usize = 200;
/// Events kept for whoever reconnects, and for how long if nobody is listening any more.
const MAX_RECENT: usize = 50;
const REMEMBER_MS: u64 = 60_000;
const BASIC_ALERT_SECONDS: u32 = 4;
const SECONDS_OF_A_LIST: u32 = 8;
/// What was asked for only shows if the alerts that are left take no longer than this.
const ALERTS_WAIT_MS: u64 = 4000;
const MAX_IN_SHOP: usize = 8;
/// In `Points::answers`, what is not for one person.
const EVERYONE: i64 = -1;
const REPEAT_NOTICE_MS: u64 = 60_000;
const MAX_NOTICES: usize = 10;
/// Who already wrote, for the rules about a first message: a table of 600 KB, and only if there is one.
const MAX_WHO_WROTE: usize = 57_344;
/// People waiting to fire a rule again.
const MAX_WAITING: usize = 10_000;
/// Rules shown to the audience: more would not be read.
const MAX_IN_MENU: usize = 12;
const SAVE_EVERY_MS: u64 = 60_000;
const CHECK_STREAKS_MS: u64 = 500;
/// Less than what an unanswered request can last in any browser or proxy.
const MAX_WAIT: Duration = Duration::from_secs(20);
/// The same as in overlay.html.
const SCENE_PACE: Duration = Duration::from_millis(700);
/// The most that are answered at once. There are fewer.
const MAX_OVERLAYS: usize = 30;

struct Line {
    n: u64,
    kind: &'static str,
    nick: String,
    text: String,
    /// When it arrived, in the app's clock.
    at: u64,
    from: Option<Arc<Event>>,
    /// It was blocked after it arrived.
    hidden: bool,
}

struct Alert {
    n: u64,
    nick: String,
    text: String,
    image: String,
    seconds: u32,
    from: Option<Arc<Event>>,
    hidden: bool,
    /// Someone asked for it with a command: it leaves as soon as another one comes.
    asked: bool,
    /// A list under the text, in three columns.
    rows: Vec<[String; 3]>,
}

/// What is playing right now, for the avatar and the audio overlay.
struct Speech {
    n: u64,
    text: String,
    from: u64,
    sound: Sound,
}

enum Sound {
    Audio(Arc<Audio>),
    /// Text just as it has to be pronounced, speed and pitch: the listening device reads it.
    Read(String, f64, f64),
}

/// Totals of the live.
#[derive(Default, Serialize, Deserialize)]
#[serde(default)]
struct Stats {
    /// Unix time of the first event.
    start: u64,
    top_gifters: Ranking,
    top_likes: Ranking,
    last_follower: Option<Arc<Event>>,
    last_gift: Option<Arc<Event>>,
    biggest_gift: Option<Arc<Event>>,
    diamonds: i64,
    likes: i64,
    messages: i64,
    followers: i64,
    shares: i64,
    subscriptions: i64,
    viewers: i64,
    max_viewers: i64,
    /// How many of each gift that has a goal.
    goal_gifts: [i64; MAX_GIFT_GOALS],
    /// Who sent each of those gifts, by its name in the settings.
    goal_givers: HashMap<String, Ranking>,
    /// Goals already celebrated: diamonds, likes, followers and the gifts.
    goals: [bool; 3 + MAX_GIFT_GOALS],
    /// Who already wrote. Only while a rule asks for it.
    wrote: HashSet<i64>,
    #[serde(skip)]
    effects: Effects,
    #[serde(skip)]
    joins: Joins,
    #[serde(skip)]
    streaks: Streaks,
    last_followers: VecDeque<i64>,
    /// For the credits at the end.
    cast: Cast,
}

/// What is followed on one platform.
#[derive(Default)]
struct Link {
    /// The channel we want to follow; None = disconnected.
    target: Option<String>,
    /// Changes with every connect or disconnect command, to cut the previous connection.
    command: u64,
    phase: Phase,
    /// It has a thread. TikTok's is there from the start.
    running: bool,
}

#[derive(Default)]
struct Inner {
    config: Config,
    /// When the lock was last taken, in the app's clock.
    now: u64,
    /// Goes up with every change: two open panels must not overwrite each other's settings.
    config_version: u64,
    /// The settings changed and are not on the disk yet.
    unsaved: bool,
    /// The disk was full, or an antivirus had the file. Apart, so that it is tried again every minute and not all the time.
    save_failed: bool,
    links: [Link; Platform::ALL.len()],
    /// Which live the stats belong to.
    stats_of: String,
    stats: Stats,
    room: u64,
    saved: u64,
    streaks_checked: u64,
    /// TikTok wants to check that a person is there.
    robot: bool,
    /// The version that came out after this one. See `updates`.
    new_version: Option<updates::Release>,
    updating: bool,
    /// Numbers lines, alerts and audios.
    counter: u64,
    /// When what is hidden from the chat last changed: whoever saw it before must go over it again.
    hidden_at: u64,
    feed: VecDeque<Line>,
    alerts: VecDeque<Alert>,
    /// Last time each rule fired.
    rules_used: HashMap<usize, u64>,
    /// The same for each person, for the rules that make them wait.
    rules_used_by: HashMap<(usize, i64), u64>,
    timer: Timer,
    raffle: Raffle,
    poll: Poll,
    wheel: Wheel,
    duel: Duel,
    auction: Auction,
    quiz: Quiz,
    race: Race,
    credits: Credits,
    battle: Battle,
    /// Which one of several came out the last time, for each rule or moment.
    last_sounds: HashMap<String, usize>,
    points: Points,
    /// When the alerts of the live end, and when what someone asked for does. One of the live takes the place of the second.
    screen_until: [u64; 2],
    /// The moderators who wrote: they can't be blocked from the chat.
    bosses: Vec<(Platform, String)>,
    /// When each reminder was last said.
    reminded: Vec<u64>,
    /// Something new has to be looked at on time: see `State::watch`.
    wake: bool,
    speech: Option<Speech>,
    /// Goes up when something the voice overlays see changes.
    version: u64,
    /// Goes up when something the panel sees changes.
    changes: u64,
    /// Who follows the events through the API. With a number so they can be forgotten.
    subscribers: Vec<(u64, SyncSender<Arc<str>>)>,
    /// The latest events sent, with their number.
    recent: VecDeque<(u64, Arc<str>)>,
    remember_until: u64,
    /// Numbers the API events.
    events: u64,
    /// Last time the audio overlay asked for something.
    listened: Option<u64>,
    voice_ram: Option<u64>,
    vts_hotkeys: Vec<String>,
    streamerbot_actions: Vec<String>,
    /// Which `obs` thread is current and what it reports. None if it is not enabled.
    obs: Option<(u64, Arc<obs::View>)>,
    unnamed_gifts: Vec<String>,
    /// What was said in the last minute: two failures taking turns also bury the chat.
    recent_notices: Vec<(String, u64)>,
}

pub struct State {
    inner: Mutex<Inner>,
    target_changed: Condvar,
    /// `changes` went up.
    change: Condvar,
    /// `version` went up: separate, so the chat does not wake the voice overlays.
    voice_changed: Condvar,
    /// The timer may have started.
    clock: Condvar,
    /// None = the panel only opens from this computer.
    pub access: Option<Access>,
    pub remote: Remote,
    /// The panel's.
    pub port: u16,
    /// The voice and the sounds always come out in the audio overlay.
    pub no_speakers: bool,
    pub queue: Queue,
    actions: Mutex<SyncSender<actions::Job>>,
    pub obs: obs::Link,
    pub songs: Songs,
    start: Instant,
    /// Opens the thread of a platform other than TikTok.
    pub start_reader: OnceLock<Box<dyn Fn(Platform) + Send + Sync>>,
}

/// The data almost every `Inner` method needs.
struct Context<'a> {
    queue: &'a Queue,
    actions: &'a Mutex<SyncSender<actions::Job>>,
    obs: &'a obs::Link,
    songs: &'a Songs,
    now: u64,
}

impl Context<'_> {
    /// false if it will not be done: if the other program cannot keep up, the excess is lost instead of piling up without limit.
    fn job(&self, a: Action, payment: Option<&Payment>) -> bool {
        self.actions.lock().unwrap().try_send((a, payment.cloned())).is_ok()
    }
}

impl Inner {
    fn next_id(&mut self) -> u64 {
        self.counter += 1;
        self.counter
    }

    fn log(&mut self, kind: &'static str, nick: &str, text: String) -> &mut Line {
        let n = self.next_id();
        let joins = |l: &Line| l.kind == "join";
        if kind == "join" && self.feed.iter().filter(|l| joins(l)).count() >= MAX_JOINS_IN_FEED {
            let oldest = self.feed.iter().position(joins);
            oldest.map(|i| self.feed.remove(i));
        } else if self.feed.len() == MAX_FEED {
            self.feed.pop_front();
        }
        self.feed.push_back(Line { n, kind, nick: nick.into(), text, at: self.now, from: None, hidden: false });
        self.feed.back_mut().unwrap()
    }

    fn alert(&mut self, nick: &str, text: String, image: &str, seconds: u32) -> &mut Alert {
        let n = self.next_id();
        if self.alerts.len() == MAX_ALERTS {
            self.alerts.pop_front();
        }
        self.alerts.push_back(Alert { n, nick: nick.into(), text, image: image.into(), seconds, from: None, hidden: false, asked: false, rows: vec![] });
        self.screen_until = [self.screen_until[0].max(self.now) + u64::from(seconds) * 1000, 0];
        self.alerts.back_mut().unwrap()
    }

    /// Voice, alert, sound and actions of an event that is not blocked.
    fn react(&mut self, e: &Arc<Event>, x: &Context) {
        // While on cooldown it behaves as if the rule did not exist: another one may take its place.
        let rule = self.rule_for(e, notices::class(&e.kind), x);
        let r = rule.as_ref().map(|(_, r)| r);
        // Tests, which come without a person number, are free.
        let charged = r.filter(|r| r.cost > 0 && r.when == "chat" && self.config.points.enabled && e.who.id != 0).map(|r| r.cost);
        if let Some(r) = r.filter(|r| r.cost > 0 && notices::has_message(&r.phrase))
            && matches!(&notices::without_command(e, r).kind, Kind::Chat(t) if t.is_empty())
        {
            return self.tell_usage(&e.who, &format!("{} …", r.filter), x);
        }
        if let Some(cost) = charged
            && let Err(missing) = self.points.pay(e.who.id, cost)
        {
            return self.tell_points("missing", &e.who, missing, x);
        }

        let reading = notices::reading(e, &self.config, r);
        let of_rule = rule.as_ref().filter(|(_, r)| !r.sounds.files.is_empty()).map(|(i, r)| (rule_key(*i), &r.sounds));
        let common = of_rule.is_none();
        let class = notices::class(&e.kind);
        let chosen = of_rule.or_else(|| self.config.sounds.get(class).map(|s| (class.into(), s)));
        let reading = reading.filter(|_| !chosen.as_ref().is_some_and(|(_, s)| s.only));
        let sound = chosen.and_then(|(who, s)| s.pick(&mut self.last_sounds, &who));
        let message = |text, sound| Message { text, sound, from: Some(e.clone()), voice: None };
        match reading {
            Some(l) => match l.key {
                Some(key) if common => x.queue.discardable(message(l.text, sound), &key),
                _ => x.queue.with_value(message(l.text, sound), reading_value(&e.kind)),
            },
            // In a big live these never stop, and nobody misses one.
            None if common && matches!(e.kind, Kind::Chat(_) | Kind::Likes(_) | Kind::Join) => x.queue.if_free(message(String::new(), sound)),
            None => x.queue.with_value(message(String::new(), sound), reading_value(&e.kind)),
        }

        if let Kind::Gift { image, count, diamonds, .. } = &e.kind {
            let photo = if self.config.photos { e.who.photo.as_str() } else { "" };
            self.stats.effects.gift(image, *count, *diamonds, (&e.who.nick, photo), &self.config.effects);
        }
        if let Some((i, r)) = &rule {
            self.fire(*i, r, e, charged, x);
        } else if self.config.basic_alerts && matches!(e.kind, Kind::Gift { .. } | Kind::Follow | Kind::Subscription(_)) {
            let text = notices::phrase(e, &self.config, None, false);
            self.alert(&e.who.nick, text, "", BASIC_ALERT_SECONDS).from = Some(e.clone());
        }
    }

    /// The one that applies now and is not waiting, neither for everyone nor for that person.
    fn rule_for(&self, e: &Event, class: &str, x: &Context) -> Option<(usize, Rule)> {
        let passed = |since: Option<&u64>, seconds: u32| since.is_none_or(|t| x.now - t >= u64::from(seconds) * 1000);
        let ready =
            |i: usize, r: &Rule| passed(self.rules_used.get(&i), r.wait) && (r.wait_each == 0 || passed(self.rules_used_by.get(&(i, e.who.id)), r.wait_each));
        notices::rule_for(e, class, &self.config, ready).map(|(i, r)| (i, r.clone()))
    }

    /// What a rule does besides sounding. `charged`: the points it cost.
    fn fire(&mut self, i: usize, r: &Rule, e: &Arc<Event>, charged: Option<u32>, x: &Context) {
        self.rules_used.insert(i, x.now);
        if r.wait_each > 0 && e.who.id != 0 {
            if self.rules_used_by.len() >= MAX_WAITING {
                let rules = &self.config.rules;
                self.rules_used_by.retain(|(i, _), t| rules.get(*i).is_some_and(|r| x.now - *t < u64::from(r.wait_each) * 1000));
            }
            // Full of people who are still waiting, the newest does not have to.
            if self.rules_used_by.len() < MAX_WAITING {
                self.rules_used_by.insert((i, e.who.id), x.now);
            }
        }
        let plain = notices::without_command(e, r);
        let own_phrase = Some(r.phrase.as_str()).filter(|f| !f.trim().is_empty());
        let text = notices::phrase(if own_phrase.is_some() { &plain } else { e }, &self.config, own_phrase, false);
        if r.seconds > 0 {
            self.alert(&e.who.nick, text.clone(), &r.image, r.seconds).from = Some(e.clone());
        }
        let payment = charged.map(|cost| Payment::new(&e.who, cost));
        let mut done = self.activate(r, notices::class(&e.kind), &text, value(&e.kind), || data_of(e, &self.config), payment.as_ref(), x);
        if !r.minecraft.is_empty() {
            done &= x.job(Action::Minecraft(game::command(&r.minecraft, &plain, &self.config)), payment.as_ref());
        }
        if !r.counter.is_empty() {
            // Five roses are five.
            self.count(&r.counter, Change::Add(if let Kind::Gift { count, .. } = &e.kind { *count } else { 1 }));
        }
        done &= !r.wheel || self.spin_wheel(&e.who.nick, x);
        if r.timer > 0 {
            self.timer.adjust(r.timer.into(), x.now);
        }
        if !r.effect.is_empty() {
            let photo = if self.config.photos { e.who.photo.as_str() } else { "" };
            done &= self.stats.effects.show(&r.effect, (&e.who.nick, photo), &self.config.effects);
        }
        // What other programs are doing now may still fail: then they give it back themselves.
        if !done {
            self.refund(payment.as_ref(), x);
        }
    }

    /// Nobody pays for what did not happen.
    fn refund(&mut self, payment: Option<&Payment>, x: &Context) {
        if let Some((who, cost)) = payment.and_then(|p| self.points.refund(p)) {
            self.tell_points("refund", who, cost.into(), x);
        }
    }

    /// The first time someone writes in this live, on top of what their message does.
    fn welcome(&mut self, e: &Event, x: &Context) {
        if !self.config.rules.iter().any(|r| r.when == "first") {
            self.stats.wrote = HashSet::new();
            return;
        }
        // Once full, nobody else is new: better than greeting the same people again.
        if e.who.id == 0 || self.stats.wrote.len() >= MAX_WHO_WROTE || !self.stats.wrote.insert(e.who.id) {
            return;
        }
        self.greet(&Arc::new(e.clone()), x);
    }

    fn greet(&mut self, e: &Arc<Event>, x: &Context) {
        if let Some((i, r)) = self.rule_for(e, "first", x) {
            let text = Some(&r.phrase).filter(|f| !r.sounds.only && !f.trim().is_empty()).map(|f| notices::phrase(e, &self.config, Some(f), true));
            let sound = r.sounds.pick(&mut self.last_sounds, &rule_key(i));
            x.queue.with_value(Message { text: text.unwrap_or_default(), sound, from: Some(e.clone()), voice: None }, 0);
            self.fire(i, &r, e, None, x);
        }
    }

    /// false if there is no counter with that name. It does not count as a change of the settings, which every open panel would
    /// load again.
    fn count(&mut self, name: &str, change: Change) -> bool {
        let Some(c) = counters::find(&mut self.config.counters, name) else { return false };
        c.apply(change);
        self.unsaved = true;
        true
    }

    /// false if some of it will not be done.
    #[allow(clippy::too_many_arguments)]
    fn activate(&self, r: &Rule, class: &str, text: &str, value: i64, data: impl FnOnce() -> Value, paid: Option<&Payment>, x: &Context) -> bool {
        let mut done = true;
        if !r.vts.is_empty() {
            done &= x.job(Action::Vts(r.vts.clone()), paid);
        }
        if !r.keys.is_empty() {
            done &= x.job(Action::Keys(r.keys.clone(), r.keys_ms), paid);
        }
        if let Some(o) = obs::Command::from(r) {
            done &= x.obs.send(o, paid.cloned());
        }
        if !r.webhook.is_empty() || !r.streamerbot.is_empty() {
            // The same as in /events, plus what was already sent before that existed.
            let mut v = self.complete(class, data());
            v["event"] = class.into();
            v["text"] = text.into();
            v["value"] = value.into();
            if !r.streamerbot.is_empty() {
                done &= x.job(Action::StreamerBot(r.streamerbot.clone(), streamerbot::arguments(&v)), paid);
            }
            if !r.webhook.is_empty() {
                done &= x.job(Action::Webhook(r.webhook.clone(), v), paid);
            }
        }
        done
    }

    fn complete(&self, kind: &str, mut data: Value) -> Value {
        data["kind"] = kind.into();
        data["host"] = self.stats_of.as_str().into();
        data
    }

    /// For the API. With nobody listening it costs nothing.
    fn publish(&mut self, kind: &str, data: impl FnOnce(&Config) -> Value, x: &Context) {
        if !self.subscribers.is_empty() {
            self.remember_until = x.now + REMEMBER_MS;
        } else if x.now >= self.remember_until {
            self.recent = VecDeque::new();
            return;
        }
        let v = self.complete(kind, data(&self.config));
        self.events += 1;
        let text: Arc<str> = format!("id: {}\ndata: {v}\n\n", self.events).into();
        if self.recent.len() == MAX_RECENT {
            self.recent.pop_front();
        }
        self.recent.push_back((self.events, text.clone()));
        // Whoever does not read in time loses events, instead of filling the memory.
        self.subscribers.retain(|(_, s)| !matches!(s.try_send(text.clone()), Err(TrySendError::Disconnected(_))));
    }

    /// On any platform.
    fn is_live(&self) -> bool {
        self.links.iter().any(|l| l.phase == Phase::Live)
    }

    /// The first one that is followed: TikTok's, if it is.
    fn host(&self) -> Option<&String> {
        self.links.iter().find_map(|l| l.target.as_ref())
    }

    /// Tells the API when it goes live or stops.
    fn set_phase(&mut self, platform: Platform, phase: Phase, x: &Context) {
        let before = self.is_live();
        self.links[platform as usize].phase = phase;
        if platform == Platform::TikTok {
            self.robot = false;
            if phase == Phase::Waiting {
                self.stats.viewers = 0; // nobody is watching a live that ended
            }
        }
        let live = self.is_live();
        if before != live {
            self.publish("connection", |_| json!({"live": live}), x);
        }
    }

    /// None disconnects that platform.
    fn follow(&mut self, platform: Platform, channel: Option<String>, x: &Context) {
        self.links[platform as usize].command += 1;
        self.set_phase(platform, Phase::Connecting, x);
        self.links[platform as usize].target = channel;
    }

    /// Each platform that is followed, with its channel and how it is going.
    fn followed(&self) -> Value {
        let phase = |l: &Link| match l.phase {
            Phase::Connecting => "connecting",
            Phase::Live => "live",
            Phase::Waiting => "waiting",
        };
        let one = |(p, l): (Platform, &Link)| Some((p.key(), json!({"channel": l.target.as_ref()?, "phase": phase(l)})));
        Platform::ALL.into_iter().zip(&self.links).filter_map(one).collect::<serde_json::Map<_, _>>().into()
    }

    /// The accounts changed in the middle of a live: what was turned on or off, or another channel. TikTok's username waits for
    /// the button, since another live starts with the stats at zero.
    fn follow_changes(&mut self, before: &Config, x: &Context) {
        if self.host().is_none() {
            return;
        }
        let (before, now) = (before.channels(), self.config.channels());
        for p in Platform::ALL {
            let channel = |of: &[(Platform, String)]| of.iter().find(|(platform, _)| *platform == p).map(|(_, c)| c.clone());
            let (old, new) = (channel(&before), channel(&now));
            let changed = if p == Platform::TikTok { old.is_some() != new.is_some() } else { old != new };
            // It may be followed already, without having been saved.
            if changed && self.links[p as usize].target != new {
                self.follow(p, new, x);
            }
        }
    }

    fn event(&mut self, mut e: Event, x: &Context) {
        if let Kind::Battle(r) = &e.kind {
            let news = self.battle.hear(r, x.now);
            return self.tell_battle(news, x);
        }
        if matches!(e.kind, Kind::Follow) && !self.stats.is_new_follower(e.who.id) {
            return;
        }
        if matches!(e.kind, Kind::GiftFor { .. }) {
            // Neither thanked nor counted: it was not for this live. Nor for the API, where every gift counts.
            if !notices::blocked(&e, &self.config) {
                let text = notices::phrase(&e, &self.config, None, false);
                let nick = e.who.nick.clone();
                self.log("gift", &nick, text).from = Some(Arc::new(e));
            }
            return;
        }
        e.who.roles.gifter = self.stats.top_gifters.has(e.who.id);
        self.publish(notices::class(&e.kind), |c| data_of(&e, c), x);
        let now = x.now;
        if self.stats.start == 0 {
            self.stats.start = unix_time();
        }
        if self.config.points.enabled {
            self.earn_points(&e, now);
        }
        let only_if_they_stay = self.config.joins_only_if_they_stay;
        match &e.kind {
            Kind::End | Kind::Battle(_) => return,
            Kind::Viewers(n) => {
                self.stats.viewers = *n;
                self.stats.max_viewers = self.stats.max_viewers.max(*n);
                return;
            }
            Kind::Join if only_if_they_stay => return self.stats.joins.register(e.who.id, now),
            Kind::Join => {}
            _ => {
                if self.stats.joins.confirm(e.who.id, now) && only_if_they_stay {
                    self.show_and_react(&Arc::new(Event { kind: Kind::Join, who: e.who.clone() }), x);
                }
            }
        }

        let ended = self.timer.next();
        self.timer.add_up(games::seconds_for(&e.kind, &self.config.timer), now);
        // Something may take time away. If it only adds, the clock wakes up when it would have ended and looks again.
        self.wake |= self.timer.next() < ended;
        match &e.kind {
            Kind::Gift { name, count, diamonds, .. } => {
                self.add_up(&e, *diamonds, 0);
                let c = &self.config;
                for (g, total) in c.gift_goals.iter().zip(&mut self.stats.goal_gifts) {
                    if gifts::matches(name, &g.gift, &c.language, &c.gifts) {
                        *total = total.saturating_add(*count);
                        self.stats.goal_givers.entry(g.gift.clone()).or_default().add_up(&e.who, *count);
                    }
                }
                self.duel.gift(e.who.id, *diamonds, |gift| gifts::matches(name, gift, &c.language, &c.gifts));
                self.auction.gift(&e.who, *diamonds, now);
                x.songs.gift(&e, &self.config);
                if self.unnamed_gifts.len() < MAX_UNNAMED
                    && !self.unnamed_gifts.contains(name)
                    && gifts::missing(name, &self.config.language, &self.config.gifts)
                {
                    self.unnamed_gifts.push(name.clone());
                }
            }
            Kind::Likes(n) => {
                // They are added up right away, but shown and read when the streak ends.
                self.add_up(&e, 0, *n);
                self.stats.streaks.add_up(&e.who, *n, now);
                self.stats.effects.likes(*n, &self.config.effects);
                return self.check_goals(x);
            }
            Kind::Follow => self.stats.followers += 1,
            Kind::Share => self.stats.shares += 1,
            Kind::Subscription(_) => self.stats.subscriptions += 1,
            Kind::Chat(t) => {
                self.stats.messages += 1;
                if notices::blocked(&e, &self.config) {
                    return; // they can't win a raffle and appear on screen either
                }
                let who = (e.who.platform, e.who.username.clone());
                if e.who.roles.is_boss() && self.bosses.len() < MAX_BOSSES && !self.bosses.contains(&who) {
                    self.bosses.push(who);
                }
                self.stats.cast.add(&e.who, &e.kind, 0);
                self.welcome(&e, x);
                if self.obeyed(&e, t, x) {
                    return;
                }
            }
            _ => {}
        }
        if !matches!(e.kind, Kind::Chat(_)) {
            self.stats.cast.add(&e.who, &e.kind, self.stats.top_gifters.of(e.who.id));
        }
        let e = Arc::new(e);
        match &e.kind {
            Kind::Follow => self.stats.last_follower = Some(e.clone()),
            Kind::Gift { diamonds, .. } => {
                self.stats.last_gift = Some(e.clone());
                if self.stats.biggest_gift.as_ref().is_none_or(|m| value(&m.kind) < *diamonds) {
                    self.stats.biggest_gift = Some(e.clone());
                }
            }
            _ => {}
        }
        self.show_and_react(&e, x);
        self.check_goals(x);
    }

    /// Commands, votes and entries. Those are not read, nor allowed to fill the chat.
    fn obeyed(&mut self, e: &Event, t: &str, x: &Context) -> bool {
        if self.config.mod_commands
            && e.who.roles.is_boss()
            && let Some(command) = people::command(t)
        {
            self.obey(command, &e.who, t, x);
            return true;
        }
        if self.config.mod_commands
            && e.who.roles.is_boss()
            && !self.config.counters.is_empty()
            && let Some((name, change)) = counters::command(t)
            && self.count(name, change)
        {
            self.log_command(&e.who, t, "");
            return true;
        }
        // During a live, a test, which comes without a person number, must not vote or win a giveaway.
        if !self.is_live() || e.who.id != 0 {
            let vote = self.poll.vote(&e.who, t);
            if self.raffle.join(&e.who, t) || vote || self.duel.join(e.who.id, t) || self.race.join(&e.who, t) {
                return true;
            }
            let (attempt, news) = self.quiz.answer(&e.who.nick, t, x.now);
            if news.is_some() && self.config.points.enabled {
                self.points.earn(&e.who, self.config.quiz.prize.into());
            }
            self.tell_quiz(news, &e.who.nick, x);
            if attempt {
                return true;
            }
        }
        if self.config.points.enabled && self.about_points(&e.who, t, x) {
            return true;
        }
        let (c, points, who) = (&self.config, &mut self.points, &e.who);
        let mut pay = |cost: u32| match cost {
            _ if cost == 0 || !c.points.enabled || who.id == 0 => Ok(None),
            _ => points.pay(who.id, cost).map(|()| Some(Payment::new(who, cost))),
        };
        match x.songs.chat(e, c, &mut pay) {
            Response::Missing(n) => self.tell_points("missing", &e.who, n, x),
            Response::NotForUs => return false,
            Response::Silent => {}
            Response::With(note) => self.song(note, x),
        }
        true
    }

    fn show_and_react(&mut self, e: &Arc<Event>, x: &Context) {
        // Blocked things are not shown on screen either: the whole audience sees it.
        if notices::blocked(e, &self.config) {
            return;
        }
        let text = if let Kind::Chat(t) = &e.kind { t.clone() } else { notices::phrase(e, &self.config, None, false) };
        self.log(notices::class(&e.kind), &e.who.nick, text).from = Some(e.clone());
        self.react(e, x);
    }

    fn add_up(&mut self, e: &Event, diamonds: i64, likes: i64) {
        let c = &mut self.stats;
        c.top_gifters.add_up(&e.who, diamonds);
        c.top_likes.add_up(&e.who, likes);
        c.diamonds = c.diamonds.saturating_add(diamonds);
        c.likes = c.likes.saturating_add(likes);
    }

    fn check_goals(&mut self, x: &Context) {
        let (c, t) = (&self.config, &self.stats);
        let reached = |goal: i64, total: i64| goal > 0 && total >= goal;
        let mut now = [false; 3 + MAX_GIFT_GOALS];
        now[..3].copy_from_slice(&[reached(c.diamond_goal, t.diamonds), reached(c.like_goal, t.likes), reached(c.follower_goal, t.followers)]);
        for ((g, total), now) in c.gift_goals.iter().zip(t.goal_gifts).zip(&mut now[3..]) {
            *now = reached(g.goal, total);
        }
        let new = now.iter().zip(t.goals).position(|(now, before)| *now && !before);
        // Raising the goal makes it possible to reach it again.
        self.stats.goals = now;
        if let Some(i) = new {
            self.celebrate_goal(["goal_diamonds", "goal_likes", "goal_followers"].get(i).unwrap_or(&"goal_gift"), &self.helpers(i), x);
        }
    }

    /// Who did the most for each goal, in the order of `goals`. A follower counts the same as any other: it is the last one.
    fn helpers(&self, goal: usize) -> Vec<String> {
        let (c, t) = (&self.config, &self.stats);
        match goal {
            0 => t.top_gifters.leaders(c),
            1 => t.top_likes.leaders(c),
            2 => t.last_follower.iter().filter(|e| !notices::person_blocked(&e.who, c)).map(|e| e.who.nick.clone()).collect(),
            n => c.gift_goals.get(n - 3).and_then(|g| t.goal_givers.get(&g.gift)).map_or(vec![], |r| r.leaders(c)),
        }
    }

    /// `moment`: which one it was, for its sound. `helpers`: what {nick} says in its message.
    fn celebrate_goal(&mut self, moment: &str, helpers: &[String], x: &Context) {
        let rule = self.config.rules.iter().find(|r| r.when == "goal").cloned();
        let own_one = rule.as_ref().map(|r| r.phrase.clone()).filter(|f| !f.trim().is_empty());
        let phrase = own_one.unwrap_or_else(|| self.config.goal_message.clone());
        let with_nicks = |nick: fn(&str, &Config) -> String| {
            let nicks: Vec<_> = helpers.iter().map(|n| nick(n, &self.config)).collect();
            let nicks = if nicks.is_empty() { self.config.someone.clone() } else { nicks.join(", ") };
            notices::fill_in(&phrase, &[("nick", nicks, 1)])
        };
        let (message, said) = (with_nicks(notices::short_nick), with_nicks(notices::said_nick));
        let r = rule.unwrap_or(Rule { seconds: BASIC_ALERT_SECONDS, ..Default::default() });
        let own_sound = Some(&r.sounds).filter(|s| !s.files.is_empty());
        let m = own_sound.map(|s| with_sound(&said, "goal", s, &mut self.last_sounds));
        x.queue.urgent(m.unwrap_or_else(|| self.with_its_sound(moment, &said)));
        self.log("goal", "", message.clone());
        self.publish("goal", |_| json!({"text": message}), x);
        if r.seconds > 0 {
            self.alert("", message.clone(), &r.image, r.seconds);
        }
        self.activate(&r, "goal", &message, 0, || json!({"nick": ""}), None, x);
        if !r.minecraft.is_empty() {
            let nobody = Event { who: Person::default(), kind: Kind::Follow };
            x.job(Action::Minecraft(game::command(&r.minecraft, &nobody, &self.config)), None);
        }
        if r.wheel {
            self.spin_wheel("", x);
        }
    }

    fn earn_points(&mut self, e: &Event, now: u64) {
        let (p, who) = (&self.config.points, &e.who);
        let earned = match &e.kind {
            Kind::Chat(_) => return self.points.wrote(who, p.per_message, now),
            Kind::Follow => return self.points.follow(who, p.per_follow),
            Kind::Gift { diamonds, .. } => *diamonds as f64 * p.per_diamond,
            Kind::Likes(n) => *n as f64 / 100.0 * p.per_100_likes,
            Kind::Share => p.per_share,
            Kind::Subscription(_) => p.per_subscription,
            _ => return,
        };
        self.points.earn(who, earned);
    }

    /// The commands about points. false if it is none of them.
    fn about_points(&mut self, who: &Person, t: &str, x: &Context) -> bool {
        let c = &self.config;
        let is = |command: &str| notices::without_prefix(t, command) == Some("");
        if is(&c.points.command) {
            let balance = self.points.of(who.id);
            self.tell_points("balance", who, balance, x);
            return true;
        }
        // Whoever already had a rule with that command keeps it.
        let free = |command: &str| !c.rules.iter().any(|r| r.when == "chat" && r.filter == command);
        if is(&c.points.top_command) && free(&c.points.top_command) {
            let best = self.points.on_screen(c);
            let row = |(i, p): (usize, &Value)| [format!("{}.", i + 1), p["nick"].as_str().unwrap_or_default().into(), p["value"].to_string()];
            let rows = best.as_array().into_iter().flatten().enumerate().map(row).collect();
            return self.tell_list("top", languages::text(&c.language, "overlay", "points"), rows, x);
        }
        if is(&c.points.shop_command) && free(&c.points.shop_command) {
            let title = languages::text(&c.language, "overlay", "shop").replace("{points}", &c.points.name);
            return self.tell_list("shop", title, self.shop(), x);
        }
        let Some(rest) = notices::without_prefix(t, &c.points.give_command).filter(|_| c.points.give && free(&c.points.give_command)) else { return false };
        let example = format!("{} {} 50", c.points.give_command, languages::text(&c.language, "overlay", "someone"));
        match points::who_and_how_many(rest) {
            Some((name, count)) if who.id != 0 => self.give(who, name, count, x),
            _ => self.tell_usage(who, &example, x),
        }
        true
    }

    fn give(&mut self, who: &Person, name: &str, count: u32, x: &Context) {
        let other = self.points.called(name).filter(|o| o.id != who.id && !notices::person_blocked(o, &self.config));
        let Some(other) = other else {
            let phrase = languages::text(&self.config.language, "phrases", "unknown");
            return self.answer("unknown", who, &phrase, x);
        };
        if let Err(missing) = self.points.pay(who.id, count) {
            return self.tell_points("missing", who, missing, x);
        }
        self.points.give(other.id, "", count.into());
        let phrase = languages::text(&self.config.language, "phrases", "given").replace("{other}", &other.nick);
        let phrase = self.with_points(&phrase, count.into());
        self.answer("given", who, &phrase, x);
    }

    /// What there is to buy: its command, what it does and its price.
    fn shop(&self) -> Vec<[String; 3]> {
        let bought = self.config.rules.iter().filter(|r| r.when == "chat" && r.cost > 0 && !r.filter.is_empty());
        let songs = Some(&self.config.songs).filter(|s| s.enabled && s.cost > 0);
        let song = songs.map(|s| [s.command.clone(), languages::text(&self.config.language, "overlay", "asks"), s.cost.to_string()]);
        let rows = bought.map(|r| [r.filter.clone(), self.what_it_does(r).unwrap_or_default(), r.cost.to_string()]);
        rows.chain(song).take(MAX_IN_SHOP).collect()
    }

    /// false if there is nothing to tell: then it is a message like any other.
    fn tell_list(&mut self, what: &'static str, title: String, rows: Vec<[String; 3]>, x: &Context) -> bool {
        if rows.is_empty() {
            return false;
        }
        // It is the same for everybody, so one at a time is enough.
        if self.points.answers(EVERYONE, what, x.now) {
            let told: Vec<_> = rows.iter().map(|r| r.iter().filter(|t| !t.is_empty()).cloned().collect::<Vec<_>>().join(" ")).collect();
            self.log("points", "", format!("{title}: {}", told.join(" · ")));
            if self.points_on_screen() {
                self.card("", title, rows, SECONDS_OF_A_LIST);
            } else {
                let said = clean(&format!("{title}: {}", told[..told.len().min(3)].join(", ")));
                x.queue.discardable(said.clone(), &said);
            }
        }
        true
    }

    /// A phone by itself has no overlays: there, everything is said.
    fn points_on_screen(&self) -> bool {
        self.config.points.on_screen && !cfg!(target_os = "android")
    }

    /// Something that was asked for, on the screen. With alerts waiting it is left out: those are of the live.
    fn card(&mut self, nick: &str, text: String, rows: Vec<[String; 3]>, seconds: u32) -> Option<&mut Alert> {
        let [live, asked] = self.screen_until;
        let until = live.max(asked).max(self.now);
        if until > self.now + ALERTS_WAIT_MS {
            return None;
        }
        self.alert(nick, text, "", seconds);
        self.screen_until = [live, until + u64::from(seconds) * 1000];
        let a = self.alerts.back_mut()?;
        a.rows = rows;
        a.asked = true;
        Some(a)
    }

    fn tell_usage(&mut self, who: &Person, command: &str, x: &Context) {
        let phrase = languages::text(&self.config.language, "phrases", "usage").replace("{command}", command);
        self.answer("usage", who, &phrase, x);
    }

    fn with_points(&self, phrase: &str, count: i64) -> String {
        let p = &self.config.points;
        notices::fill_in(phrase, &[("count", count.to_string(), count)]).replace("{points}", if count == 1 { &p.one } else { &p.name })
    }

    /// Answers someone about their points.
    fn tell_points(&mut self, what: &'static str, who: &Person, count: i64, x: &Context) {
        let phrase = self.with_points(&languages::text(&self.config.language, "phrases", what), count);
        self.answer(what, who, &phrase, x);
    }

    /// In the chat, out loud and on the screen. `phrase`: only {nick} is left to fill in.
    fn answer(&mut self, what: &'static str, who: &Person, phrase: &str, x: &Context) {
        if !self.points.answers(who.id, what, x.now) {
            return;
        }
        let nick = &who.nick;
        let said = clean(&phrase.replace("{nick}", &notices::said_nick(nick, &self.config)));
        let text = phrase.replace("{nick}", nick);
        if self.points_on_screen() {
            let place = if what == "balance" && self.points.of(who.id) > 0 { format!(" · #{}", self.points.place(who.id)) } else { String::new() };
            let from = Arc::new(Event { who: who.clone(), kind: Kind::Join });
            if let Some(a) = self.card(nick, format!("{text}{place}"), vec![], BASIC_ALERT_SECONDS) {
                a.from = Some(from);
            }
        }
        self.log("points", nick, text);
        x.queue.discardable(said.clone(), &said);
    }

    /// false if it will not spin.
    fn spin_wheel(&mut self, nick: &str, x: &Context) -> bool {
        self.wake = true;
        self.wheel.spin(nick, &self.config.wheel, x.now)
    }

    /// Something of a game that everyone has to find out about. `values`: what replaces each {name} of the phrase.
    /// What the app says at that moment, with the sound it has or instead of it.
    fn with_its_sound(&mut self, moment: &str, text: &str) -> Message {
        match self.config.sounds.get(moment) {
            Some(s) => with_sound(text, moment, s, &mut self.last_sounds),
            None => clean(text).into(),
        }
    }

    /// Only when it starts and when it ends: the points change all the time.
    fn tell_battle(&mut self, news: Option<battle::News>, x: &Context) {
        // Its end has to be looked at on time.
        self.wake = true;
        if let Some(news) = news {
            let sides = self.battle_json(x.now)["sides"].take();
            self.publish("battle", |_| json!({"ended": news == battle::News::Ended, "sides": sides}), x);
        }
    }

    /// Whoever is blocked is not named: a rival is on everybody's screen, but not in the overlay.
    fn battle_json(&self, now: u64) -> Value {
        let blocked = |nick: &str| notices::person_blocked(&Person { nick: nick.into(), ..Default::default() }, &self.config);
        let nick = |s: &battle::Side| {
            let known: Vec<_> = s.nicks.iter().filter(|n| !n.is_empty() && !blocked(n)).map(String::as_str).collect();
            if known.is_empty() && s.ours { self.host().cloned().unwrap_or_default() } else { known.join(" + ") }
        };
        self.battle.json(nick, |n| !blocked(n), now)
    }

    fn start_credits(&mut self, now: u64) {
        let live = self.is_live();
        self.credits.start(&self.stats.cast, &self.config, live, now);
    }

    fn announce(&mut self, phrase: &str, nick: &str, values: &[(&str, &str)], x: &Context) {
        let moment = match phrase {
            "tie" => "duel",
            "no_bids" => "auction",
            other => other,
        };
        let phrase = languages::text(&self.config.language, "phrases", phrase);
        let fill_in = |values: &[(&str, &str)]| values.iter().fold(phrase.clone(), |t, (name, value)| t.replace(&format!("{{{name}}}"), value));
        let text = fill_in(values);
        let nick_said = notices::said_nick(nick, &self.config);
        let said: Vec<_> = values.iter().map(|&(name, value)| (name, if name == "nick" { nick_said.as_str() } else { value })).collect();
        x.queue.urgent(self.with_its_sound(moment, &fill_in(&said)));
        self.log("goal", nick, text);
    }

    fn tell_quiz(&mut self, news: Option<News>, nick: &str, x: &Context) {
        let Some(news) = news else { return };
        self.wake = true;
        match news {
            News::Asked(question) => x.queue.urgent(clean(&question)),
            News::Won { answer } => {
                self.publish("quiz", |_| json!({"nick": nick, "answer": answer}), x);
                self.announce("quiz", nick, &[("answer", &answer), ("nick", nick)], x);
            }
            News::Nobody { answer } => self.announce("quiz_nobody", "", &[("answer", &answer)], x),
        }
    }

    /// What the games have due by now.
    fn step_games(&mut self, x: &Context) {
        // The wheel leaves without a word.
        self.changes += u64::from(self.next_step().is_some_and(|t| t <= x.now));
        self.credits.step(x.now);
        let news = self.battle.step(x.now);
        self.tell_battle(news, x);
        let news = self.quiz.step(&self.config.language, &self.config.quiz, x.now);
        self.tell_quiz(news, "", x);
        if let Some(winner) = self.race.step(x.now) {
            self.publish("race", |_| json!({"nick": winner.nick}), x);
            self.announce("race", &winner.nick, &[("nick", &winner.nick)], x);
        }
        if let Some((nick, result)) = self.wheel.step(&self.config.wheel, x.now) {
            self.publish("wheel", |_| json!({"nick": nick, "result": result}), x);
            self.announce("wheel", &nick, &[("nick", &nick), ("result", &result)], x);
        }
        if let Some(winner) = self.duel.step(x.now).map(|w| w.map(String::from)) {
            self.publish("duel", |_| json!({"winner": winner}), x);
            self.announce(if winner.is_some() { "duel" } else { "tie" }, "", &[("team", winner.as_deref().unwrap_or_default())], x);
        }
        if let Some((item, winner)) = self.auction.step(&self.config, x.now).map(|(item, w)| (item.to_string(), w.map(|(nick, n)| (nick.to_string(), n)))) {
            let (nick, diamonds) = winner.clone().unwrap_or_default();
            self.publish("auction", |_| json!({"item": item, "nick": nick, "diamonds": diamonds}), x);
            let phrase = if winner.is_some() { "auction" } else { "no_bids" };
            self.announce(phrase, &nick, &[("item", &item), ("diamonds", &diamonds.to_string()), ("nick", &nick)], x);
        }
    }

    /// Only during the live. They start counting when it does.
    fn remind(&mut self, x: &Context) {
        if !self.is_live() || self.reminded.len() != self.config.reminders.len() {
            self.reminded = vec![x.now; self.config.reminders.len()];
            return;
        }
        for i in 0..self.reminded.len() {
            let r = &self.config.reminders[i];
            // A few seconds of margin: this is looked at once a minute.
            if x.now + 5_000 - self.reminded[i] >= u64::from(r.minutes) * 60_000 {
                let r = r.clone();
                self.reminded[i] = x.now;
                if r.read {
                    x.queue.discardable(clean(&r.text), &r.text);
                }
                if r.show {
                    self.alert("", r.text.clone(), "", REMINDER_SECONDS);
                }
                self.log("reminder", "", r.text);
            }
        }
    }

    /// When there is something to look at again.
    fn next_step(&self) -> Option<u64> {
        [
            self.timer.next(),
            self.wheel.next(),
            self.duel.next(),
            self.auction.next(),
            self.quiz.next(),
            self.race.next(),
            self.credits.next(),
            self.battle.next(),
        ]
        .into_iter()
        .flatten()
        .min()
    }

    /// When the first line that the chat overlay showed at `then` disappears, if they last a set time. Nothing
    /// happens in that moment, so `changes` does not go up.
    fn next_to_expire(&self, then: u64) -> Option<u64> {
        let stay = u64::from(self.config.style.overlays.get("feed").map_or(0, |o| o.seconds)) * 1000;
        self.feed.iter().map(|l| l.at + stay).find(|t| stay > 0 && *t > then)
    }

    fn song(&mut self, note: Note, x: &Context) {
        if !note.text.is_empty() {
            self.log("song", &note.nick, note.text);
        }
        self.refund(note.refund.as_ref(), x);
        if let Some(said) = note.said {
            x.queue.discardable(said.clone(), &said);
        }
    }

    fn close_streaks(&mut self, x: &Context) {
        // Called with every message, and in a huge live there are thousands of open streaks.
        if x.now - self.streaks_checked < CHECK_STREAKS_MS {
            return;
        }
        self.streaks_checked = x.now;
        for e in self.stats.streaks.close(x.now) {
            self.show_and_react(&Arc::new(e), x);
        }
    }

    fn save_summary(&self) {
        if let Some(r) = self.summary() {
            _ = config::write_soon(&paths::config().join("session.json"), r.to_string().as_bytes());
        }
    }

    /// Everything that has to be there if the app is opened again in the middle of this live. None if nothing has happened.
    fn going(&self, now: u64) -> Option<Vec<u8>> {
        let all: Going<&Stats, &Timer, &Raffle, &Poll, &Duel, &Auction> =
            (self.room, now, &self.stats, &self.timer, &self.raffle, &self.poll, &self.duel, &self.auction);
        (self.room != 0 && self.stats.start > 0).then(|| serde_json::to_vec(&all).unwrap_or_default())
    }

    /// Puts back what `going` gave, if it is the same live. What was already started again is not touched.
    fn go_on(&mut self, saved: &[u8], now: u64) -> bool {
        let Ok((room, before, stats, mut timer, raffle, poll, mut duel, mut auction)) =
            serde_json::from_slice::<Going<Stats, Timer, Raffle, Poll, Duel, Auction>>(saved)
        else {
            return false;
        };
        if room != self.room || self.stats.start > 0 {
            return false;
        }
        timer.go_on(before, now);
        duel.go_on(before, now);
        auction.go_on(before, now);
        self.stats = stats;
        if self.timer.is_new() {
            self.timer = timer;
        }
        if self.raffle.is_new() {
            self.raffle = raffle;
        }
        if self.poll.is_new() {
            self.poll = poll;
        }
        if self.duel.is_new() {
            self.duel = duel;
        }
        if self.auction.is_new() {
            self.auction = auction;
        }
        self.wake = true;
        true
    }

    fn set_config(&mut self, new: Config, x: &Context) {
        if self.config.reminders != new.reminders {
            self.reminded.clear();
        }
        if self.config.rules != new.rules {
            self.rules_used.clear();
            self.rules_used_by = HashMap::new();
        }
        // Each one keeps what it had, even if another was removed before it.
        let total = |g: &GiftGoal| self.config.gift_goals.iter().position(|old| old.gift == g.gift).map_or(0, |i| self.stats.goal_gifts[i]);
        self.stats.goal_gifts = std::array::from_fn(|i| new.gift_goals.get(i).map_or(0, total));
        self.stats.goal_givers.retain(|gift, _| new.gift_goals.iter().any(|g| g.gift == *gift));
        let c = &self.config;
        let blocks_changed = c.ignored_users != new.ignored_users || c.blocked_words != new.blocked_words || c.filter != new.filter;
        self.stats.effects.forget(&new.effects);
        let before = std::mem::replace(&mut self.config, new);
        self.follow_changes(&before, x);
        self.config_version += 1;
        self.version += 1;
        self.unsaved = true;
        self.unnamed_gifts.retain(|n| gifts::missing(n, &self.config.language, &self.config.gifts));
        if blocks_changed {
            self.check_blocks(x);
        }
    }

    /// What was already on screen or waiting to be read goes away too, and comes back if it is undone.
    fn check_blocks(&mut self, x: &Context) {
        let c = &self.config;
        let hidden = |from: &Option<Arc<Event>>| from.as_ref().is_some_and(|e| notices::blocked(e, c));
        self.feed.iter_mut().for_each(|l| l.hidden = hidden(&l.from));
        self.alerts.iter_mut().for_each(|a| a.hidden = hidden(&a.from));
        x.queue.remove(|e| notices::blocked(e, c));
        self.hidden_at = self.next_id();
    }

    /// What a moderator typed in the chat. It is noted in the panel, not in the overlays.
    fn obey(&mut self, command: Command, who: &Person, text: &str, x: &Context) {
        match command {
            Command::Skip => x.queue.skip(),
            Command::Mute => x.queue.toggle_mute(),
            Command::Block(username) => {
                let known = self.feed.iter().rev().filter_map(|l| Some(&l.from.as_ref()?.who)).find(|q| q.username == username && q.platform == who.platform);
                // Whoever is live may not have written anything.
                if self.links[who.platform as usize].target.as_ref() == Some(&username) || self.bosses.contains(&(who.platform, username.clone())) {
                    return self.log_command(who, text, " ✗");
                }
                let entry = known.map_or(format!("@{username}"), people::entry);
                let mut c = self.config.clone();
                // Repeated, it would be there twice, and removing one would not be enough.
                let own_entry = format!("@{username}");
                if !c.ignored_users.iter().any(|e| e.split(' ').next() == Some(&own_entry)) {
                    c.ignored_users.push(entry);
                    self.set_config(c.normalize(), x);
                }
            }
        }
        self.log_command(who, text, "");
    }

    fn log_command(&mut self, who: &Person, text: &str, result: &str) {
        self.log("system", "", format!("{}: {}{result}", who.nick, text.trim()));
    }

    /// For the overlay of the latest: who followed, who sent a gift and the biggest gift.
    fn last_ones(&self, own: &Overlay) -> Value {
        let c = &self.stats;
        [("follow", &c.last_follower), ("gift", &c.last_gift), ("biggest", &c.biggest_gift)]
            .into_iter()
            .filter(|(what, _)| own.shows(what))
            .filter_map(|(what, e)| Some((what, e.as_ref().filter(|e| !notices::person_blocked(&e.who, &self.config))?)))
            .map(|(what, e)| {
                let mut v = json!({"what": what, "nick": e.who.nick});
                if let Kind::Gift { name, count, diamonds, .. } = &e.kind {
                    v["text"] = gifts::name_gift(name, *count, &self.config.language, &self.config.gifts, false).into();
                    v["diamonds"] = json!(diamonds);
                }
                self.with_photos(v, Some(e))
            })
            .collect()
    }

    /// The addresses of the photo and the gift drawing, if wanted.
    fn with_photos(&self, mut v: Value, from: Option<&Arc<Event>>) -> Value {
        if let Some(e) = from.filter(|_| self.config.photos) {
            v["photo"] = e.who.photo.as_str().into();
            if let Kind::Gift { image, .. } = &e.kind {
                v["drawing"] = image.as_str().into();
            }
        }
        v
    }

    fn goals(&self) -> Value {
        let (c, t) = (&self.config, &self.stats);
        let mut goals = json!([
            {"what": "diamonds", "current": t.diamonds, "goal": c.diamond_goal},
            {"what": "likes", "current": t.likes, "goal": c.like_goal},
            {"what": "followers", "current": t.followers, "goal": c.follower_goal},
        ]);
        for (g, total) in c.gift_goals.iter().zip(t.goal_gifts) {
            let name = gifts::title(&g.gift, &c.language, &c.gifts);
            goals.as_array_mut().unwrap().push(json!({"what": "gift", "name": name, "current": total, "goal": g.goal}));
        }
        // Once reached, who helped the most.
        for (n, goal) in goals.as_array_mut().unwrap().iter_mut().enumerate() {
            let reached = goal["goal"].as_i64() > Some(0) && goal["current"].as_i64() >= goal["goal"].as_i64();
            goal["helped"] = if reached { self.helpers(n).into() } else { json!([]) };
        }
        goals
    }

    /// For the audience, in a few words. None if it can't be told from the rule.
    fn what_it_does(&self, r: &Rule) -> Option<String> {
        let t = |which: &str| Some(languages::text(&self.config.language, "overlay", which));
        match r {
            _ if !r.label.is_empty() => Some(r.label.clone()),
            _ if r.wheel => t("spins"),
            _ if !r.counter.is_empty() => Some(format!("+1 {}", r.counter)),
            _ if r.timer > 0 => Some(t("minutes")?.replace("{n}", &format!("{}:{:02}", r.timer / 60, r.timer % 60))),
            _ if !r.effect.is_empty() => t(&r.effect),
            _ if r.cost > 0 && notices::has_message(&r.phrase) => t("says"),
            _ if r.cost > 0 && !r.sounds.files.is_empty() => t("plays"),
            _ => None,
        }
    }

    /// What each gift and command does, for the audience to know. What has no name of its own is said if it can be told from
    /// the rule; the rest is not shown.
    fn what_gifts_do(&self) -> Value {
        let c = &self.config;
        c.rules
            .iter()
            .filter(|r| r.when == "gift" && (!r.filter.is_empty() || r.min > 1) || r.when == "chat" && !r.filter.is_empty())
            .filter_map(|r| {
                let name = match r.when.as_str() {
                    "gift" if !r.filter.is_empty() => gifts::title(&r.filter, &c.language, &c.gifts),
                    _ => r.filter.clone(),
                };
                let min = if r.when == "gift" { r.min } else { 0 };
                let cost = if c.points.enabled && r.cost > 0 { format!("{} {}", r.cost, c.points.name) } else { String::new() };
                Some(json!({"name": name, "min": min, "cost": cost, "does": self.what_it_does(r)?}))
            })
            .take(MAX_IN_MENU)
            .collect()
    }

    /// Summary for the history. None if nothing happened.
    fn summary(&self) -> Option<Value> {
        let c = &self.stats;
        (c.start > 0).then(|| {
            json!({
                "username": self.stats_of, "start": c.start, "end": unix_time(),
                "diamonds": c.diamonds, "likes": c.likes, "messages": c.messages, "followers": c.followers,
                "shares": c.shares, "subscriptions": c.subscriptions, "max_viewers": c.max_viewers,
                "top_gifters": c.top_gifters.json(), "top_likes": c.top_likes.json(),
            })
        })
    }

    /// Moves the stats to the history and starts from zero.
    fn close_stats(&mut self) {
        if self.summary().is_none_or(|r| append_to_history(&r)) {
            _ = std::fs::remove_file(paths::config().join("session.json"));
        }
        // On opening the app, what was saved has not been read yet.
        if self.stats.start > 0 {
            _ = std::fs::remove_file(going_path());
        }
        self.stats = Stats::default();
        self.bosses.clear();
        memory::give_back();
    }
}

/// An event as described in API.md.
fn data_of(e: &Event, c: &Config) -> Value {
    let q = &e.who;
    let mut v = json!({
        // As text: it does not fit in JavaScript's numbers.
        "platform": q.platform, "id": q.id.to_string(), "nick": q.nick, "username": q.username, "photo": q.photo, "roles": q.roles,
        "text": notices::phrase(e, c, None, false), "blocked": notices::blocked(e, c),
    });
    match &e.kind {
        Kind::Chat(t) => v["message"] = t.as_str().into(),
        Kind::Gift { gift, name, count, diamonds, image } => {
            v["gift"] = name.as_str().into();
            v["gift_id"] = json!(gift);
            v["gift_image"] = image.as_str().into();
            v["gift_text"] = gifts::name_gift(name, *count, &c.language, &c.gifts, false).into();
            v["count"] = json!(count);
            v["diamonds"] = json!(diamonds);
        }
        Kind::Likes(n) => v["count"] = json!(n),
        Kind::Subscription(months) => v["months"] = json!(months),
        Kind::Viewers(n) => v = json!({"count": n}),
        _ => {}
    }
    v
}

fn value(t: &Kind) -> i64 {
    match t {
        Kind::Gift { diamonds, .. } => *diamonds,
        Kind::Likes(n) => *n,
        _ => 0,
    }
}

/// If there is no time to read everything, first what cost money.
fn reading_value(t: &Kind) -> i64 {
    match t {
        Kind::Gift { diamonds, .. } => *diamonds,
        Kind::Subscription(_) => 500,
        _ => 0,
    }
}

fn unix_time() -> u64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |d| d.as_secs())
}

/// false if it could not be written.
/// Of the live that is going on: its room, the app's clock, the stats and the games. As references to save them, and as they are
/// when they are read.
type Going<S, T, R, P, D, A> = (u64, u64, S, T, R, P, D, A);

fn going_path() -> std::path::PathBuf {
    paths::config().join("live.json")
}

fn append_to_history(summary: &Value) -> bool {
    let path = paths::config().join("history.jsonl");
    forget_first_part(&path, summary);
    let r = std::fs::create_dir_all(paths::config())
        .and_then(|_| std::fs::OpenOptions::new().create(true).append(true).open(path))
        .and_then(|mut f| f.write_all(format!("{summary}\n").as_bytes()));
    if let Err(e) = &r {
        console(&format!("* Could not save the history: {e}"));
    }
    r.is_ok()
}

/// If the app was opened again in the middle of a live, the part before is already in the history, and `summary` includes it.
fn forget_first_part(path: &std::path::Path, summary: &Value) {
    let text = std::fs::read_to_string(path).unwrap_or_default();
    let (before, last) = text.trim_end().rsplit_once('\n').unwrap_or(("", text.trim_end()));
    let same = |r: Value| r["start"] == summary["start"] && r["username"] == summary["username"];
    if serde_json::from_str(last).is_ok_and(same) {
        let before = if before.is_empty() { String::new() } else { format!("{before}\n") };
        _ = config::write(path, before.as_bytes());
    }
}

/// If the app closed in the middle of a live, its last summary stayed in session.json.
pub fn recover_session() {
    let path = paths::config().join("session.json");
    let summary = std::fs::read(&path).ok().and_then(|d| serde_json::from_slice::<Value>(&d).ok());
    // With the disk full it stays for the next time.
    if summary.is_none_or(|r| append_to_history(&r)) {
        _ = std::fs::remove_file(path);
    }
}

/// The latest lives, newest first.
pub fn history() -> Vec<Value> {
    let text = std::fs::read_to_string(paths::config().join("history.jsonl")).unwrap_or_default();
    text.lines().rev().take(100).filter_map(|l| serde_json::from_str(l).ok()).collect()
}

impl State {
    pub fn new(config: Config, actions: SyncSender<actions::Job>) -> Self {
        State {
            inner: Mutex::new(Inner { config, ..Default::default() }),
            target_changed: Condvar::new(),
            change: Condvar::new(),
            voice_changed: Condvar::new(),
            clock: Condvar::new(),
            access: None,
            remote: Default::default(),
            port: 0,
            no_speakers: false,
            queue: Queue::new(),
            actions: Mutex::new(actions),
            obs: Default::default(),
            songs: Default::default(),
            start: Instant::now(),
            start_reader: OnceLock::new(),
        }
    }

    fn now(&self) -> u64 {
        self.start.elapsed().as_millis() as u64
    }

    fn with<T>(&self, f: impl FnOnce(&mut Inner, &Context) -> T) -> T {
        let mut i = self.inner.lock().unwrap();
        // The time is read with the lock already held: before that, another thread could have noted a later
        // one.
        let x = Context { queue: &self.queue, actions: &self.actions, obs: &self.obs, songs: &self.songs, now: self.now() };
        i.now = x.now;
        let r = f(&mut i, &x);
        if std::mem::take(&mut i.wake) || self.songs.need_thread() {
            self.clock.notify_all();
        }
        r
    }

    /// Like `with`, and it notifies the open panels.
    fn change<T>(&self, f: impl FnOnce(&mut Inner, &Context) -> T) -> T {
        let r = self.with(|i, x| {
            i.changes += 1;
            f(i, x)
        });
        self.change.notify_all();
        r
    }

    /// For what is called all the time and almost never does anything: it only notifies if it did something.
    fn check<T>(&self, f: impl FnOnce(&mut Inner, &Context) -> T) -> T {
        let (r, there_were) = self.with(|i, x| {
            let before = (i.counter, i.changes);
            let r = f(i, x);
            let there_were = (i.counter, i.changes) != before;
            i.changes += u64::from(there_were);
            (r, there_were)
        });
        if there_were {
            self.change.notify_all();
        }
        r
    }

    pub fn config(&self) -> Config {
        self.with(|i, _| i.config.clone())
    }

    pub fn config_version(&self) -> u64 {
        self.with(|i, _| i.config_version)
    }

    /// `f` starts from the current settings: that way it does not overwrite what another device or a moderator
    /// changes at the same time. `save` is still needed.
    pub fn change_config<E>(&self, f: impl FnOnce(&Config) -> Result<Config, E>) -> Result<(), E> {
        let r = self.change(|i, x| f(&i.config).map(|new| i.set_config(new.normalize(), x)));
        self.voice_changed.notify_all();
        self.target_changed.notify_all();
        self.start_readers();
        r
    }

    /// Writes the settings if they changed. It waits its turn so that the last one stays and not another.
    pub fn save(&self) -> io::Result<()> {
        static TURN: Mutex<()> = Mutex::new(());
        let _slot = TURN.lock();
        self.save_with(Config::save)
    }

    fn save_with(&self, write: impl FnOnce(&Config) -> io::Result<()>) -> io::Result<()> {
        let pending = self.with(|i, _| (std::mem::take(&mut i.unsaved) | std::mem::take(&mut i.save_failed)).then(|| i.config.clone()));
        let r = pending.map_or(Ok(()), |c| write(&c));
        if r.is_err() {
            self.with(|i, _| i.save_failed = true);
        }
        r
    }

    /// Leaves everything on disk. The live in progress goes to the history the next time the app opens.
    pub fn save_everything(&self) {
        _ = self.save();
        self.with(|i, x| {
            if let Some(p) = i.points.pending(i.config.points.enabled, u64::MAX) {
                _ = points::save(&p);
            }
            if i.stats.start > 0 {
                i.saved = x.now;
                i.save_summary();
            }
            if let Some(going) = i.going(x.now) {
                _ = config::write_soon(&going_path(), &going);
            }
        });
    }

    #[cfg(not(target_os = "android"))]
    pub fn quit(&self) -> ! {
        self.save_everything();
        #[cfg(windows)]
        crate::window::close();
        crate::visit::close();
        std::process::exit(0)
    }

    /// That chat line is no longer read; if it is playing, it is cut. false if it is gone.
    pub fn skip_line(&self, n: u64) -> bool {
        self.change(|i, x| {
            let from = i.feed.iter().find(|l| l.n == n).and_then(|l| l.from.as_ref());
            from.inspect(|from| x.queue.remove(|e| Arc::ptr_eq(e, from))).is_some()
        })
    }

    pub fn notice(&self, text: &str) {
        self.notify("system", text);
    }

    /// Something went wrong and needs action: the pages show it separately, not only in the chat.
    /// What someone paid for did not happen: they get their points back.
    pub fn refund(&self, payment: Option<&Payment>) {
        if payment.is_some() {
            self.change(|i, x| i.refund(payment, x));
        }
    }

    pub fn failure(&self, text: &str) {
        self.notify("failure", text);
    }

    fn notify(&self, kind: &'static str, text: &str) {
        let new = self.check(|i, x| {
            // A failure repeated with every message would bury the whole chat.
            i.recent_notices.retain(|(_, when)| x.now - when < REPEAT_NOTICE_MS);
            let repeated = i.recent_notices.iter().any(|(t, _)| t == text);
            if !repeated {
                i.recent_notices.truncate(MAX_NOTICES - 1);
                i.recent_notices.insert(0, (text.into(), x.now));
                i.log(kind, "", text.into());
            }
            !repeated
        });
        // Without the lock: selecting text in the Windows console stops whoever writes to it.
        if new {
            console(&format!("* {text}"));
        }
    }

    /// The rest are disconnected. A different live starts with the stats at zero.
    pub fn connect(&self, channels: &[(Platform, String)]) {
        self.change(|i, x| {
            if let Some((_, first)) = channels.first()
                && *first != i.stats_of
            {
                i.close_stats();
                i.stats_of.clone_from(first);
            }
            for p in Platform::ALL {
                i.follow(p, channels.iter().find(|(platform, _)| *platform == p).map(|(_, c)| c.clone()), x);
            }
        });
        self.target_changed.notify_all();
        self.start_readers();
    }

    fn start_readers(&self) {
        let Some(start) = self.start_reader.get() else { return };
        for p in Platform::ALL {
            let missing = self.with(|i, _| {
                let link = &mut i.links[p as usize];
                let missing = p != Platform::TikTok && link.target.is_some() && !link.running;
                link.running |= missing;
                missing
            });
            if missing {
                start(p);
            }
        }
    }

    /// Commands without data: from the panel, the hotkeys or --command. false if it does not exist.
    pub fn command(&self, command: &str) -> bool {
        match command {
            "pause" => self.queue.toggle_pause(),
            "mute" => self.queue.toggle_mute(),
            "skip" => self.queue.skip(),
            "clear" => self.queue.clear_queue(),
            "disconnect" => self.connect(&[]),
            "reset" => self.with(|i, _| i.close_stats()),
            "timer" => self.with(|i, x| i.timer.toggle(x.now, u64::from(i.config.timer.minutes) * 60_000)),
            "timer-reset" => self.with(|i, _| i.timer.reset(u64::from(i.config.timer.minutes) * 60_000)),
            "timer-more" => self.with(|i, x| i.timer.adjust(300.0, x.now)),
            "timer-less" => self.with(|i, x| i.timer.adjust(-300.0, x.now)),
            "winner" => self.choose_winner(),
            "raffle-remove" => self.with(|i, _| i.raffle = Raffle::default()),
            "poll-close" => self.with(|i, _| i.poll.close()),
            "poll-remove" => self.with(|i, _| i.poll.remove()),
            "wheel" => {
                if self.with(|i, x| {
                    i.spin_wheel("", x);
                    i.wheel.next().is_none()
                }) {
                    self.failure("The wheel has no options yet.");
                }
            }
            "credits" => self.with(|i, x| if i.credits.running() { i.credits.stop() } else { i.start_credits(x.now) }),
            "duel-end" => self.with(|i, x| i.duel.finish_now(x.now)),
            "duel-remove" => self.with(|i, _| i.duel = Duel::default()),
            "auction-end" => self.with(|i, x| i.auction.finish_now(x.now)),
            "auction-remove" => self.with(|i, _| i.auction = Auction::default()),
            "race-remove" => self.with(|i, _| i.race = Race::default()),
            "quiz-end" => self.with(|i, x| i.quiz.end(x.now)),
            "quiz-remove" => self.with(|i, _| i.quiz.remove()),
            "points-reset" => self.with(|i, _| i.points.forget_everyone()),
            "test-goal" => self.with(|i, x| i.celebrate_goal("goal_diamonds", &i.helpers(0), x)),
            "vts" => self.with(|_, x| _ = x.job(Action::VtsConnect, None)),
            _ => return false,
        }
        self.change(|_, _| ());
        self.clock.notify_all();
        true
    }

    fn choose_winner(&self) {
        self.with(|i, x| {
            let Some(g) = i.raffle.choose(&i.config).map(String::from) else {
                i.log("system", "", "Nobody else is in the giveaway.".into());
                return;
            };
            i.publish("raffle", |_| json!({"nick": g}), x);
            let phrase = languages::text(&i.config.language, "phrases", "raffle");
            let (text, said) = (phrase.replace("{nick}", &g), phrase.replace("{nick}", &notices::said_nick(&g, &i.config)));
            x.queue.urgent(i.with_its_sound("raffle", &said));
            i.alert(&g, text.clone(), "", 6);
            i.log("goal", &g, text);
        });
    }

    pub fn open_raffle(&self, word: &str) -> Result<(), &'static str> {
        if word.trim().is_empty() {
            return Err("Type the word to enter.");
        }
        self.change(|i, _| i.raffle.open(word));
        Ok(())
    }

    pub fn open_poll(&self, question: &str, options: Vec<String>) -> Result<(), &'static str> {
        self.change(|i, _| i.poll.open(question, options))
    }

    /// Which option of the poll was right, and the points for each person who chose it, if they are on.
    pub fn answer_poll(&self, option: usize, prize: u32) -> Result<(), &'static str> {
        self.change(|i, x| {
            let (answer, winners) = i.poll.answer(option)?;
            let (answer, mut count) = (answer.to_string(), 0);
            for (id, nick) in winners {
                count += 1;
                if i.config.points.enabled {
                    i.points.give(id, nick, prize.into());
                }
            }
            i.publish("prediction", |_| json!({"answer": answer, "count": count}), x);
            i.announce("prediction", "", &[("answer", &answer), ("count", &count.to_string())], x);
            Ok(())
        })
    }

    pub fn open_duel(&self, teams: [(String, String); 2], minutes: f64) -> Result<(), &'static str> {
        self.change(|i, x| {
            i.wake = true;
            let c = &i.config;
            let teams = teams.map(|(name, gift)| (name, gifts::title(&gift, &c.language, &c.gifts)));
            i.duel.open(teams, minutes, x.now)
        })
    }

    pub fn open_auction(&self, item: &str, minutes: f64) -> Result<(), &'static str> {
        self.change(|i, x| {
            i.wake = true;
            i.auction.open(item, minutes, x.now)
        })
    }

    /// The time of the timer, by hand: the exact one or some more or less.
    pub fn set_timer(&self, seconds: f64, adding: bool) {
        self.change(|i, x| {
            i.wake = true;
            if adding { i.timer.adjust(seconds, x.now) } else { i.timer.set(seconds, x.now) }
        });
    }

    /// false if nobody has that identifier.
    pub fn give_points(&self, id: i64, points: f64) -> bool {
        self.change(|i, _| {
            let known = i.points.has(id);
            if known {
                i.points.give(id, "", points);
            }
            known
        })
    }

    /// To hear them from the panel. false if there are none.
    pub fn try_sound(&self, sounds: &Sounds) -> bool {
        self.with(|i, x| {
            let clip = sounds.pick(&mut i.last_sounds, "try");
            let any = clip.is_some();
            x.queue.important(Message { sound: clip, ..Default::default() });
            any
        })
    }

    pub fn open_race(&self, word: &str) -> Result<(), &'static str> {
        self.change(|i, _| i.race.open(word))
    }

    pub fn start_race(&self) -> Result<(), &'static str> {
        self.change(|i, x| {
            i.wake = true;
            i.race.start(&i.config, x.now)
        })
    }

    pub fn open_quiz(&self, game: &str) -> Result<(), &'static str> {
        self.change(|i, x| {
            let news = i.quiz.open(game, &i.config.language, &i.config.quiz, x.now)?;
            i.tell_quiz(news, "", x);
            i.wake = true;
            Ok(())
        })
    }

    /// Changes a counter by hand. false if there is none with that name.
    pub fn count(&self, name: &str, change: Change) -> bool {
        self.change(|i, _| i.count(name, change))
    }

    /// The `how_many` with the most points, or whoever `search` finds.
    pub fn points_list(&self, search: &str, how_many: usize) -> Value {
        self.with(|i, _| {
            let mut list = if i.config.points.enabled { i.points.list(search, how_many) } else { vec![] };
            for p in &mut list {
                p["blocked"] = points::blocked(p, &i.config).into();
            }
            list.into()
        })
    }

    /// Everything that would be a pity to lose, except passwords, sounds and images.
    pub fn backup(&self) -> Value {
        self.with(|i, _| {
            // Also if they are off: then they are read now, and forgotten at the next step of the clock.
            json!({"program": env!("CARGO_PKG_NAME"), "version": env!("CARGO_PKG_VERSION"), "config": i.config, "points": i.points.everyone()})
        })
    }

    /// Puts back what `backup` gave. Returns the points that have to be written, if it had any.
    pub fn restore(&self, copy: &Value) -> Result<Option<Vec<u8>>, String> {
        if copy["program"] != env!("CARGO_PKG_NAME") || !copy["config"].is_object() {
            return Err("That file is not a copy made by this app.".into());
        }
        self.change_config(|_| serde_json::from_value::<Config>(copy["config"].clone())).map_err(|e| format!("Invalid settings: {e}"))?;
        let people = copy["points"].as_array().filter(|p| !p.is_empty());
        Ok(people.and_then(|people| {
            self.with(|i, x| {
                i.points.replace(people);
                i.points.pending(true, x.now)
            })
        }))
    }

    pub fn new_version(&self, release: Option<updates::Release>) {
        self.change(|i, _| i.new_version = release);
    }

    #[cfg(any(windows, target_os = "linux"))]
    pub fn is_live(&self) -> bool {
        self.with(|i, _| i.is_live())
    }

    /// Puts the newer version in place and opens it. Never in the middle of a live.
    #[cfg(any(windows, target_os = "linux"))]
    pub fn update(&'static self) -> Result<(), &'static str> {
        let release = self.change(|i, _| {
            if i.is_live() {
                return Err("You are live: update when it ends.");
            }
            if i.updating {
                return Err("It is already updating.");
            }
            let release = i.new_version.clone().ok_or("There is no newer version.")?;
            i.updating = true;
            Ok(release)
        })?;
        std::thread::spawn(move || {
            let Err(reason) = updates::install(self, &release);
            self.change(|i, _| i.updating = false);
            self.failure(&reason);
        });
        Ok(())
    }

    /// Something to draw in one of the overlays that move just for show, to see how it looks. Nothing is read nor counted.
    pub fn try_effect(&self, which: &str) -> Result<(), &'static str> {
        self.change(|i, _| {
            if !i.stats.effects.show(which, ("Test", ""), &i.config.effects) {
                return Err("Turn it on first.");
            }
            Ok(())
        })
    }

    /// Fake event to test voice, alerts and rules. It does not count in rankings or goals.
    /// `who`: for the rules about one person. `first`: as their first message.
    pub fn simulate(&self, kind: Kind, who: &str, first: bool) {
        // With everything in favour: a test should not stay silent because of the filter of who is read.
        let command = if let Kind::Chat(t) = &kind { Some(t.clone()) } else { None };
        let moderator = command.as_ref().is_none_or(|t| t.starts_with('!'));
        let roles = Roles { follow: true, subscriber: true, gifter: true, club: u8::MAX, moderator, ..Default::default() };
        let nick = if who.is_empty() { "Test" } else { who };
        let e = Arc::new(Event { who: Person { nick: nick.into(), roles, ..Default::default() }, kind });
        self.queue.allow_repeats();
        self.change(|i, x| {
            if first {
                return i.greet(&e, x);
            }
            i.publish(notices::class(&e.kind), |c| data_of(&e, c), x);
            // During a live, only commands: the rest is to hear how it is read.
            if command.is_some_and(|t| (!i.is_live() || t.starts_with('!')) && i.obeyed(&e, &t, x)) {
                return;
            }
            if let Kind::Likes(n) = &e.kind {
                i.stats.effects.likes(*n, &i.config.effects);
            }
            i.show_and_react(&e, x);
        });
    }

    /// The first thing to send to a listener, and the channel with every event from now on, ready to be
    /// written. `seen`: the last one received before a disconnection. It stops receiving when the channel is
    /// dropped; the number is for `forget_subscriber`.
    pub fn subscribe(&self, seen: Option<u64>) -> (u64, String, Receiver<Arc<str>>) {
        let (sender, receiver) = sync_channel(MAX_PENDING_EVENTS);
        let (number, start) = self.with(|i, _| {
            let number = i.next_id();
            i.subscribers.push((number, sender));
            let missed = i.recent.iter().filter(|(n, _)| seen.is_some_and(|v| *n > v)).map(|(_, text)| &**text);
            // Nobody should have to guess whether there is a live right now.
            let connection = i.complete("connection", json!({"live": i.is_live()}));
            (number, missed.collect::<String>() + &format!("id: {}\ndata: {connection}\n\n", i.events))
        });
        (number, start, receiver)
    }

    pub fn forget_subscriber(&self, number: u64) {
        self.with(|i, x| {
            i.subscribers.retain(|(n, _)| *n != number);
            // Maybe only their connection dropped: if they come back soon, nothing will have been missed.
            i.remember_until = x.now + REMEMBER_MS;
        });
    }

    /// Ends every open `/events`. Whoever still has permission comes back by itself.
    pub fn drop_subscribers(&self) {
        self.with(|i, _| i.subscribers.clear());
    }

    /// Which program this is and how everything is going, for other programs.
    pub fn api_summary(&self) -> Value {
        let (paused, muted, pending) = self.queue.state();
        self.with(|i, _| {
            json!({
                "program": env!("CARGO_PKG_NAME"),
                "version": env!("CARGO_PKG_VERSION"),
                "api": API_VERSION,
                "host": i.host(),
                "live": i.is_live(),
                "platforms": i.followed(),
                "paused": paused,
                "muted": muted,
                "pending": pending,
                "stats": i.stats.json(),
            })
        })
    }

    /// How the voice was left after a command.
    pub fn result(&self) -> Value {
        let (paused, muted, pending) = self.queue.state();
        json!({"config": self.config_version(), "paused": paused, "muted": muted, "pending": pending})
    }

    /// Something about the songs changed; `note` is what is told in the chat, if needed.
    pub fn song(&self, note: Option<Note>) {
        self.change(|i, x| note.into_iter().for_each(|n| i.song(n, x)));
    }

    pub fn vts_ready(&self, hotkeys: Vec<String>) {
        self.notice(&format!("VTube Studio connected: {} hotkeys.", hotkeys.len()));
        self.change(|i, _| i.vts_hotkeys = hotkeys);
    }

    pub fn streamerbot_ready(&self, actions: Vec<String>) {
        self.notice(&format!("Streamer.bot connected: {} actions.", actions.len()));
        self.with(|i, _| i.streamerbot_actions = actions);
    }

    /// The names it had the last time it was asked.
    pub fn streamerbot_actions(&self) -> Vec<String> {
        self.with(|i, _| i.streamerbot_actions.clone())
    }

    /// A new OBS thread, or none. Whatever the previous one keeps reporting is ignored.
    pub fn obs_start(&self, enabled: bool) -> u64 {
        self.change(|i, _| {
            let id = i.next_id();
            i.obs = enabled.then(|| (id, Default::default()));
            id
        })
    }

    pub fn obs_seen(&self, id: u64, view: &obs::View) {
        if self.with(|i, _| i.obs.as_ref().is_some_and(|(current, v)| *current == id && **v != *view)) {
            self.change(|i, _| i.obs = Some((id, Arc::new(view.clone()))));
        }
    }

    pub fn obs_view(&self) -> Option<Arc<obs::View>> {
        self.with(|i, _| i.obs.as_ref().map(|o| o.1.clone()))
    }

    /// Fires the timer and what the games have due, opens the thread of the songs and saves the summary every minute.
    /// In between it sleeps: nobody needs it to count the seconds.
    pub fn watch(&'static self) -> ! {
        loop {
            if self.check_clock() {
                // Every minute, what was left loose after the busiest moment.
                memory::give_back();
            }
            songs::spawn_thread(self);
            let i = self.inner.lock().unwrap();
            let wait = if i.unsaved || self.songs.need_thread() {
                0
            } else {
                i.next_step().map_or(SAVE_EVERY_MS, |t| t.saturating_sub(self.now()).min(SAVE_EVERY_MS))
            };
            drop(self.clock.wait_timeout(i, Duration::from_millis(wait)));
        }
    }

    /// true if it saved the summary.
    fn check_clock(&self) -> bool {
        if let Err(e) = self.save() {
            self.failure(&format!("Could not save the settings: {e}"));
        }
        let points = self.with(|i, x| i.points.pending(i.config.points.enabled, x.now));
        if let Some(Err(e)) = points.map(|p| points::save(&p)) {
            self.failure(&format!("Could not save the points: {e}"));
        }
        let saved = self.check(|i, x| {
            i.step_games(x);
            i.remind(x);
            if i.timer.finished(x.now) {
                let m = i.config.timer.end_message.clone();
                x.queue.urgent(i.with_its_sound("end", &m));
                i.alert("", m.clone(), "", 6);
                i.log("goal", "", m);
                if i.config.credits.after_timer {
                    i.start_credits(x.now);
                }
            }
            let due = i.stats.start > 0 && x.now - i.saved >= SAVE_EVERY_MS;
            if due {
                i.saved = x.now;
                i.save_summary();
            }
            due
        });
        // Written without the lock: a slow disk must not stop the chat.
        if saved && let Some(going) = self.with(|i, x| i.going(x.now)) {
            _ = config::write_soon(&going_path(), &going);
        }
        saved
    }

    pub fn start_speaking(&self, text: &str, audio: Arc<Audio>) {
        self.speak(Some((text, Sound::Audio(audio))));
    }

    pub fn start_reading(&self, text: &str, spoken: String, speed: f64, pitch: f64) {
        self.speak(Some((text, Sound::Read(spoken, speed, pitch))));
    }

    pub fn stop_speaking(&self) {
        self.speak(None);
    }

    fn speak(&self, what: Option<(&str, Sound)>) {
        self.change(|i, x| {
            i.version += 1;
            i.speech = what.map(|(text, sound)| Speech { n: i.next_id(), text: text.into(), from: x.now, sound });
        });
        self.voice_changed.notify_all();
    }

    /// The device finished reading. One that answers late must not cut the next message.
    pub fn spoken(&self, n: u64) {
        // Only from who plays it. This arrives in a plain GET, without the header that stops other websites: with the
        // speakers of this computer, any page open in the browser could leave the live without voice.
        let theirs = |i: &Inner, h: &Speech| i.config.audio_in_overlay || self.no_speakers || matches!(h.sound, Sound::Read(..));
        if self.with(|i, _| i.speech.as_ref().is_some_and(|h| h.n == n && theirs(i, h))) {
            self.queue.skip();
        }
    }

    pub fn someone_is_listening(&self) -> bool {
        self.with(|i, x| i.listened.is_some_and(|t| x.now - t < MAX_WAIT.as_millis() as u64 + 5000))
    }

    /// Like `public`, but waits for something to change since `version`. That way the voice overlays find out
    /// instantly without asking several times per second.
    pub fn new_public(&self, module: &str, version: u64) -> Value {
        let listens = |i: &mut Inner| {
            if module == "audio" {
                i.listened = Some(self.now());
            }
        };
        let mut i = self.inner.lock().unwrap();
        listens(&mut i);
        i = self.voice_changed.wait_timeout_while(i, MAX_WAIT, |i| i.version == version).unwrap().0;
        listens(&mut i);
        drop(i);
        self.public(module)
    }

    /// Several overlays in one answer, separated by commas. With `since`, the `v` of a previous one, it waits until
    /// something may have changed in any of them.
    pub fn together(&self, modules: &str, since: &str) -> Value {
        if let Some((changes, then)) = since.split_once('-').and_then(|(c, t)| Some((c.parse::<u64>().ok()?, t.parse().ok()?))) {
            let i = self.inner.lock().unwrap();
            let wait = i.next_to_expire(then).map_or(MAX_WAIT, |t| Duration::from_millis(t.saturating_sub(self.now())).min(MAX_WAIT));
            drop(self.change.wait_timeout_while(i, wait, |i| i.changes == changes).unwrap());
        }
        // Read before the data: what arrives in between is asked for again, not lost.
        let v = self.with(|i, x| format!("{}-{}", i.changes, x.now));
        let one = |m: &str| {
            let mut one = self.public(m);
            // It goes up with every phrase read, and these overlays do not show the voice.
            one.as_object_mut().map(|o| o.remove("v"));
            (m.to_string(), one)
        };
        json!({"v": v, "all": modules.split(',').take(MAX_OVERLAYS).map(one).collect::<serde_json::Map<_, _>>()})
    }

    pub fn audio(&self, n: u64) -> Option<Arc<Audio>> {
        self.with(|i, _| match i.speech.as_ref() {
            Some(Speech { n: current, sound: Sound::Audio(a), .. }) if *current == n => Some(a.clone()),
            _ => None,
        })
    }

    pub fn voice_ram(&self, mb: Option<u64>) {
        if self.with(|i, _| i.voice_ram != mb) {
            self.change(|i, _| i.voice_ram = mb);
        }
    }

    /// Waits until there is a live to follow.
    pub fn wait_for_target(&self) -> (String, Session<'_>) {
        let mut i = self.inner.lock().unwrap();
        loop {
            let link = &i.links[Platform::TikTok as usize];
            if let Some(username) = link.target.clone() {
                return (username, Session { state: self, platform: Platform::TikTok, command: link.command });
            }
            i = self.target_changed.wait(i).unwrap();
        }
    }

    /// The same for any other platform, but without waiting: with None, its thread is no longer needed.
    pub fn next_target(&self, platform: Platform) -> Option<(String, Session<'_>)> {
        self.with(|i, _| {
            let link = &mut i.links[platform as usize];
            link.running = link.target.is_some();
            Some((link.target.clone()?, Session { state: self, platform, command: link.command }))
        })
    }

    /// What an overlay sees. Only what that module needs is computed.
    pub fn public(&self, module: &str) -> Value {
        self.with(|i, x| {
            let usual = Overlay::default();
            let own = i.config.style.overlays.get(module).unwrap_or(&usual);
            let data = match module {
                "feed" => {
                    let recent = |l: &&Line| own.seconds == 0 || x.now - l.at < u64::from(own.seconds) * 1000;
                    let visible = |l: &&Line| !["system", "failure"].contains(&l.kind) && !l.hidden && own.shows(l.kind);
                    let several = i.config.channels().len() > 1;
                    i.feed.iter().filter(visible).filter(recent).map(|l| i.with_photos(l.json(several), l.from.as_ref())).collect()
                }
                "alerts" => i
                    .alerts
                    .iter()
                    .map(|a| match a.hidden {
                        true => json!({"n": a.n, "hidden": true}),
                        false => i.with_photos(
                            json!({"n": a.n, "nick": a.nick, "text": a.text, "image": a.image, "seconds": a.seconds, "asked": a.asked, "rows": a.rows}),
                            a.from.as_ref(),
                        ),
                    })
                    .collect(),
                "gifters" => i.stats.top_gifters.on_screen(&i.config),
                "likes" => i.stats.top_likes.on_screen(&i.config),
                "last" => i.last_ones(own),
                "goals" => i.goals(),
                "counters" => counters::json(&i.config.counters),
                "gifts" => i.what_gifts_do(),
                "viewers" => json!(i.stats.viewers),
                "timer" => i.timer.json(x.now),
                "raffle" => i.raffle.json(),
                "poll" => i.poll.json(),
                "wheel" => i.wheel.json(x.now),
                "duel" => i.duel.json(x.now),
                "auction" => i.auction.json(&i.config, x.now),
                "quiz" => i.quiz.json(x.now),
                "race" => i.race.json(i.config.photos, x.now),
                "credits" => i.credits.json(x.now),
                "battle" => i.battle_json(x.now),
                "jar" | "fireworks" | "hearts" => i.stats.effects.json(module, &i.config.effects),
                "throne" => i.last_ones(&usual).as_array_mut().and_then(|l| l.pop()).filter(|l| l["what"] == "biggest").unwrap_or_default(),
                "points" if i.config.points.enabled => i.points.on_screen(&i.config),
                "song" => x.songs.overlay(&i.config),
                "scene" => json!(i.config.scene.shown()),
                "avatar" | "audio" | "subtitles" => json!({
                    "closed": i.config.avatar_closed,
                    "open": i.config.avatar_open,
                    "play": i.config.audio_in_overlay || self.no_speakers,
                    "volume": i.config.volume,
                    "speech": i.speech.as_ref().map(|h| h.json(x.now)),
                }),
                _ => Value::Null,
            };
            let mut style = i.config.style.of(module, own);
            style["animated"] = (i.config.effects.games == effects::Form::Animated && effects::GAMES.contains(&module)).into();
            json!({"data": data, "style": style, "language": i.config.language, "v": i.version})
        })
    }

    /// The scene and what each of its overlays sees: one page asks for all of them. A browser keeps at most six requests
    /// open to the same place, and most of what an overlay costs at rest is asking.
    pub fn scene(&self) -> Value {
        let mut all = self.public("scene");
        let mut hash = DefaultHasher::new();
        let overlays: serde_json::Map<_, _> =
            all["data"]["places"].as_object().into_iter().flatten().map(|(module, _)| (module.clone(), self.public(module))).collect();
        overlays.values().for_each(|o| note(o, &mut hash));
        self.with(|i, _| i.timer.next()).hash(&mut hash);
        all["overlays"] = overlays.into();
        all["v"] = format!("{}-{:x}", all["v"], hash.finish()).into();
        all
    }

    /// Like `scene`, but waits for something to be different from `seen`. What goes along with the voice is told at once;
    /// the rest, as often as an overlay on its own asks. Comparing is what notices the changes that only time brings.
    pub fn new_scene(&self, seen: &str) -> Value {
        let voice = seen.split('-').next().and_then(|v| v.parse().ok());
        let limit = Instant::now() + MAX_WAIT;
        loop {
            drop(self.voice_changed.wait_timeout_while(self.inner.lock().unwrap(), SCENE_PACE, |i| Some(i.version) == voice).unwrap());
            let now = self.scene();
            if now["v"] != seen || Instant::now() >= limit {
                return now;
            }
        }
    }

    /// Like `panel`, but waits for something to change since `version`.
    pub fn new_panel(&self, version: u64, from: u64) -> Value {
        // The progress of a download changes on its own.
        let wait = if downloads::progress().is_some() { Duration::from_millis(500) } else { MAX_WAIT };
        drop(self.change.wait_timeout_while(self.inner.lock().unwrap(), wait, |i| i.changes == version).unwrap());
        self.panel(from)
    }

    /// What the panel sees. Of the chat, only what came after line `since`.
    pub fn panel(&self, from: u64) -> Value {
        let (paused, muted, pending) = self.queue.state();
        #[cfg(windows)]
        let window_ram = crate::window::ram();
        #[cfg(not(windows))]
        let window_ram = None::<u64>;
        self.with(|i, x| {
            let several = i.config.channels().len() > 1;
            json!({
                "v": i.changes,
                "username": i.host(),
                "platforms": i.followed(),
                "connected": i.is_live(),
                "waiting": !i.is_live() && i.links.iter().any(|l| l.phase == Phase::Waiting),
                "robot": i.robot,
                "update": i.new_version.as_ref().filter(|_| i.config.check_updates).map(|r| json!({"version": r.version, "page": updates::page(&r.version), "store": updates::from_store(), "here": r.hash.is_some(), "updating": i.updating})),
                "app": env!("CARGO_PKG_VERSION"),
                "paused": paused,
                "muted": muted,
                "pending": pending,
                "ram": memory::measure().map(|m| m.1),
                "voice_ram": i.voice_ram,
                "window_ram": window_ram,
                // If the app restarted, the numbers start over.
                "feed": i.feed.iter().filter(|l| l.n > from || from > i.counter || from < i.hidden_at).map(|l| l.for_the_panel(several)).collect::<Vec<_>>(),
                // Brings all the lines again, because some were hidden or came back.
                "review": from < i.hidden_at,
                "counter": i.counter,
                "config": i.config_version,
                "stats": i.stats.json(),
                "timer": i.timer.json(x.now),
                "raffle": i.raffle.json(),
                "poll": i.poll.json(),
                "wheel": i.wheel.json(x.now),
                "duel": i.duel.json(x.now),
                "auction": i.auction.json(&i.config, x.now),
                "quiz": i.quiz.json(x.now),
                "race": i.race.json(false, x.now),
                "credits": i.credits.running(),
                "songs": x.songs.json(&i.config),
                "vts": i.vts_hotkeys,
                "obs": i.obs.as_ref().map(|o| o.1.json()),
                "counters": counters::json(&i.config.counters),
                "unnamed_gifts": i.unnamed_gifts,
                "download": downloads::progress(),
            })
        })
    }
}

/// Adds what can be seen of `v`. As in the pages, `t` advances by itself: it is not a change. Nor is what is left of a timer
/// that is running: see `scene`.
fn note(v: &Value, hash: &mut DefaultHasher) {
    match v {
        Value::Object(o) => o.iter().filter(|(k, _)| *k != "t" && !(*k == "remaining" && v["running"] == true)).for_each(|(k, v)| {
            k.hash(hash);
            note(v, hash);
        }),
        Value::Array(a) => {
            a.len().hash(hash);
            a.iter().for_each(|v| note(v, hash));
        }
        v => v.to_string().hash(hash),
    }
}

impl Stats {
    /// Tests arrive without a person number and always count as new.
    fn is_new_follower(&mut self, id: i64) -> bool {
        if id != 0 {
            if self.last_followers.contains(&id) {
                return false;
            }
            self.last_followers.truncate(MAX_FOLLOWERS - 1);
            self.last_followers.push_front(id);
        }
        true
    }

    fn json(&self) -> Value {
        json!({
            "viewers": self.viewers, "diamonds": self.diamonds, "likes": self.likes, "messages": self.messages,
            "followers": self.followers, "shares": self.shares, "subscriptions": self.subscriptions,
        })
    }
}

/// How a rule is told apart from the rest in `last_sounds`.
fn rule_key(i: usize) -> String {
    format!("rule {i}")
}

fn with_sound(text: &str, who: &str, s: &Sounds, last: &mut HashMap<String, usize>) -> Message {
    Message { text: if s.only { String::new() } else { clean(text) }, sound: s.pick(last, who), ..Default::default() }
}

impl Speech {
    fn json(&self, now: u64) -> Value {
        let mut v = json!({"n": self.n, "text": self.text, "t": now - self.from});
        match &self.sound {
            Sound::Audio(a) => v["level"] = json!(a.level),
            Sound::Read(text, speed, pitch) => v["read"] = json!({"text": text, "speed": speed, "pitch": pitch}),
        }
        v
    }
}

impl Line {
    /// `several`: there are messages from more than one platform, so each one says where it is from.
    fn json(&self, several: bool) -> Value {
        let mut v = json!({"n": self.n, "kind": self.kind, "nick": self.nick, "text": self.text});
        if let Some(e) = self.from.as_ref().filter(|e| several && e.who.id != 0) {
            v["platform"] = json!(e.who.platform);
        }
        v
    }

    /// Also who it is: the menu of each message needs it.
    fn for_the_panel(&self, several: bool) -> Value {
        let mut v = if self.hidden { json!({"n": self.n, "hidden": true}) } else { self.json(several) };
        if let Some(e) = &self.from {
            v["id"] = e.who.id.to_string().into();
            v["username"] = e.who.username.as_str().into();
            v["roles"] = json!(e.who.roles);
        }
        v
    }
}

/// One specific connection command; it stops being current when another arrives.
pub struct Session<'a> {
    state: &'a State,
    platform: Platform,
    command: u64,
}

impl Session<'_> {
    pub fn finish(self, reason: &str) {
        self.state.notice(reason);
        self.if_current(|i, x| {
            i.set_phase(self.platform, Phase::Connecting, x);
            i.links[self.platform as usize].target = None;
        });
    }

    /// What arrives late from the previous live must not count in the new one.
    fn if_current(&self, f: impl FnOnce(&mut Inner, &Context)) {
        self.state.change(|i, x| {
            if i.links[self.platform as usize].command == self.command {
                f(i, x);
            }
        });
    }
}

impl Listener for Session<'_> {
    fn event(&mut self, e: Event) {
        self.if_current(|i, x| i.event(e, x));
        // A moderator blocked someone: save it right away.
        if self.state.with(|i, _| i.unsaved) {
            self.state.clock.notify_all();
            self.state.voice_changed.notify_all();
        }
    }

    fn follow(&mut self) -> bool {
        self.state.check(|i, x| {
            i.close_streaks(x);
            i.links[self.platform as usize].command == self.command
        })
    }

    fn room(&mut self, id: u64) {
        // The first one since the app was opened may be the same as before.
        let saved = if self.state.with(|i, _| i.room == 0) { std::fs::read(going_path()).ok() } else { None };
        let mut goes_on = false;
        self.if_current(|i, x| {
            // Another live from the same user also starts from zero.
            if i.room != id && i.room != 0 {
                i.close_stats();
            }
            i.room = id;
            goes_on = saved.as_ref().is_some_and(|s| i.go_on(s, x.now));
        });
        if saved.is_some() && !goes_on {
            _ = std::fs::remove_file(going_path()); // of a live that is over
        }
        if goes_on {
            self.state.clock.notify_all();
            self.notice("The live goes on where it was: goals, timer and games.");
        }
    }

    fn phase(&mut self, phase: Phase) {
        self.if_current(|i, x| i.set_phase(self.platform, phase, x));
        if phase == Phase::Live {
            self.notice("Connected to the live.");
        }
    }

    fn robot(&mut self) {
        self.if_current(|i, _| i.robot = true);
    }

    fn notice(&mut self, text: &str) {
        self.state.notice(text);
    }
}

impl platforms::Listener for Session<'_> {
    fn event(&mut self, mut e: Event) {
        e.who.platform = self.platform;
        Listener::event(self, e);
    }

    fn follow(&mut self) -> bool {
        Listener::follow(self)
    }

    fn phase(&mut self, phase: Phase) {
        let mut new = false;
        self.if_current(|i, x| {
            new = i.links[self.platform as usize].phase != phase;
            i.set_phase(self.platform, phase, x);
        });
        if new && phase == Phase::Live {
            self.state.notice(&format!("Connected to {}.", self.platform.name()));
        }
    }

    fn notice(&mut self, text: &str) {
        self.state.notice(text);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::mpsc::{Receiver, sync_channel};
    use std::time::Duration;

    fn state(config: Config) -> (State, Receiver<actions::Job>) {
        let (tx, rx) = sync_channel(8);
        (State::new(config, tx), rx)
    }

    fn put(e: &State, c: Config) {
        e.change_config(|_| Ok::<_, ()>(c)).unwrap();
    }

    fn ev(id: i64, kind: Kind) -> Event {
        Event { who: Person { id, nick: format!("u{id}"), username: format!("user{id}"), photo: format!("https://x/{id}"), ..Default::default() }, kind }
    }

    fn gift(diamonds: i64) -> Kind {
        Kind::Gift { gift: 1, name: "Pegasus".into(), count: 1, diamonds, image: "https://x/pegaso".into() }
    }

    #[test]
    fn rankings_and_goals() {
        let (e, _rx) = state(Config { diamond_goal: 10, ..Config::for_language("es") });
        e.with(|i, x| {
            i.event(ev(1, gift(4)), x);
            i.event(ev(2, gift(5)), x);
            assert!(!i.stats.goals[0]);
            i.event(ev(1, gift(4)), x);
            i.event(ev(1, gift(1)), x);
            assert_eq!(i.feed.iter().filter(|l| l.kind == "goal").count(), 1);
            assert_eq!(i.stats.top_gifters.json(), json!([{"nick": "u1", "value": 9}, {"nick": "u2", "value": 5}]));
            assert_eq!(i.stats.top_likes.json(), json!([]));
            assert_eq!(i.summary().unwrap()["diamonds"], 14);
        });
        assert_eq!(e.queue.wait(Duration::ZERO).unwrap().0.text, "¡Meta alcanzada! ¡Muchas gracias!");
    }

    #[test]
    fn overlays_wait_together() {
        let (e, _rx) = state(Config::for_language("en"));
        let first = e.together("feed,timer", "");
        assert_eq!((&first["all"]["feed"]["data"], &first["all"]["timer"]["data"]["running"]), (&json!([]), &json!(false)));
        let version = first["v"].as_str().unwrap();
        // Any command wakes them, also those that say nothing in the chat.
        let start = std::time::Instant::now();
        std::thread::scope(|s| {
            s.spawn(|| e.together("feed", version));
            std::thread::sleep(Duration::from_millis(100));
            e.set_timer(5.0, true);
        });
        assert!((100..5000).contains(&start.elapsed().as_millis()));
        // A line that expires is not an event: it wakes them by itself.
        e.with(|i, _| {
            i.config.style.overlays.insert("feed".into(), Overlay { seconds: 1, ..Default::default() });
            i.log("chat", "Ana", "hello".into());
        });
        let with_line = e.together("feed", "");
        assert_eq!(with_line["all"]["feed"]["data"][0]["text"], "hello");
        // Even if it did between one question and the next.
        for pause in [0, 1100] {
            std::thread::sleep(Duration::from_millis(pause));
            assert_eq!(e.together("feed", with_line["v"].as_str().unwrap())["all"]["feed"]["data"], json!([]));
        }
    }

    #[test]
    fn a_goal_says_who_helped() {
        let c = Config {
            diamond_goal: 100,
            goal_message: "¡Gracias, {nick}!".into(),
            ignored_users: vec!["Troll".into()],
            gift_goals: vec![GiftGoal { gift: "rose".into(), goal: 3 }],
            ..Config::for_language("es")
        };
        let (e, _rx) = state(c);
        let gift = |nick: &str, name: &str, count, diamonds| {
            let who = Person { id: nick.len() as i64, nick: nick.into(), ..Default::default() };
            e.with(|i, x| i.event(Event { who, kind: Kind::Gift { gift: 1, name: name.into(), count, diamonds, image: String::new() } }, x));
        };
        let helped = |n: usize| e.public("goals")["data"][n]["helped"].clone();
        gift("Ana", "Rose", 2, 2);
        gift("Troll", "Lion", 1, 60);
        assert_eq!((helped(0), helped(3)), (json!([]), json!([])));
        gift("Beto", "Rose", 1, 50); // both goals at once: the first one is the one announced
        assert_eq!((helped(0), helped(3), helped(1)), (json!(["Beto", "Ana"]), json!(["Ana", "Beto"]), json!([])));
        assert!(
            e.with(|i, _| i.feed.iter().any(|l| l.text == "¡Gracias, Beto, Ana!")),
            "{:?}",
            e.with(|i, _| i.feed.iter().map(|l| l.text.clone()).collect::<Vec<_>>())
        );
        e.command("test-goal");
        let nobody = state(Config { goal_message: "¡Gracias, {nick}!".into(), ..Config::for_language("es") }).0;
        nobody.command("test-goal");
        assert!(nobody.with(|i, _| i.feed.iter().any(|l| l.text == format!("¡Gracias, {}!", i.config.someone))));
    }

    #[test]
    fn a_goal_of_one_gift() {
        let goal = |gift: &str, goal| GiftGoal { gift: gift.into(), goal };
        let c = Config { gift_goals: vec![goal("rosa", 5), goal("Galaxy", 30)], ..Config::for_language("es") };
        let (e, _rx) = state(c.clone());
        let gift = |name: &str, count| Kind::Gift { gift: 1, name: name.into(), count, diamonds: count, image: String::new() };
        e.with(|i, x| {
            i.event(ev(1, gift("Rose", 4)), x);
            i.event(ev(1, gift("Galaxy", 9)), x);
            assert_eq!(i.goals()[3], json!({"what": "gift", "name": "Rosa", "current": 4, "goal": 5, "helped": []}));
            assert_eq!((i.goals()[4]["current"].clone(), i.stats.goals), (json!(9), [false; 3 + MAX_GIFT_GOALS]));
            i.event(ev(2, gift("Rose", 1)), x);
            assert_eq!(i.stats.goals.iter().filter(|reached| **reached).count(), 1);
            // Without the first one, the second keeps its own.
            i.set_config(Config { gift_goals: vec![goal("Galaxy", 30), goal("Lion", 1)], ..c.clone() }, x);
            assert_eq!((i.goals()[3]["current"].clone(), i.goals()[4]["current"].clone()), (json!(9), json!(0)));
            i.set_config(Config { gift_goals: vec![], ..c }, x);
            assert_eq!(i.goals().as_array().unwrap().len(), 3);
        });
    }

    /// The queue is paused: what was said stays there.
    fn alerts_of(e: &State) -> Vec<String> {
        e.with(|i, _| i.alerts.iter().map(|a| a.text.clone()).collect())
    }

    #[test]
    fn a_first_message_is_greeted_once() {
        let rule = |filter: &str, phrase: &str| Rule { when: "first".into(), filter: filter.into(), phrase: phrase.into(), seconds: 5, ..Default::default() };
        let c = Config { rules: vec![rule("", "Welcome {nick}"), rule("@vip", "Here comes {nick}")], ..Config::for_language("en") };
        let (e, _rx) = state(c.clone());
        let say = |id: i64, username: &str| {
            let mut event = ev(id, Kind::Chat("hello".into()));
            event.who.username = username.into();
            e.with(|i, x| i.event(event, x));
        };
        [(1, "ana"), (1, "ana"), (2, "vip"), (2, "vip")].into_iter().for_each(|(id, name)| say(id, name));
        let nick = |id| ev(id, Kind::Follow).who.nick;
        assert_eq!(alerts_of(&e), [format!("Welcome {}", nick(1)), format!("Here comes {}", nick(2))]);
        // Without such a rule nothing is remembered.
        assert_eq!(e.with(|i, _| i.stats.wrote.len()), 2);
        put(&e, Config { rules: vec![], ..c });
        say(3, "caro");
        assert_eq!(e.with(|i, _| i.stats.wrote.capacity()), 0);
    }

    #[test]
    fn each_person_waits_their_turn() {
        let c = Config {
            rules: vec![Rule { when: "chat".into(), filter: "!hi".into(), phrase: "{nick}".into(), seconds: 5, wait_each: 60, ..Default::default() }],
            ..Default::default()
        };
        let (e, _rx) = state(c);
        let say = |id| send(&e, id, Kind::Chat("!hi".into()));
        [1, 1, 2, 2].into_iter().for_each(say);
        assert_eq!(alerts_of(&e).len(), 2);
        // No matter how many come, there is a limit.
        e.with(|i, x| (3..MAX_WAITING as i64 + 500).for_each(|id| i.react(&Arc::new(ev(id, Kind::Chat("!hi".into()))), x)));
        assert_eq!(e.with(|i, _| i.rules_used_by.len()), MAX_WAITING);
    }

    #[test]
    fn counters_count() {
        let rule = Rule { when: "gift".into(), filter: "rose".into(), counter: "Push-ups".into(), ..Default::default() };
        let counters = vec![counters::Counter { name: "Push-ups".into(), value: 2 }];
        let (e, _rx) = state(Config { rules: vec![rule], counters, mod_commands: true, ..Config::for_language("en") }.normalize());
        let version = e.config_version();
        let value = || e.public("counters")["data"][0]["value"].clone();
        send(&e, 1, Kind::Gift { gift: 1, name: "Rose".into(), count: 5, diamonds: 5, image: String::new() });
        assert_eq!(value(), 7);
        send(&e, 1, Kind::Chat("!pushups 100".into())); // not a moderator
        assert_eq!(value(), 7);
        let mut boss = ev(2, Kind::Chat("!pushups -".into()));
        boss.who.roles.moderator = true;
        e.with(|i, x| i.event(boss, x));
        assert_eq!(value(), 6);
        assert!(e.count("push-ups", Change::Set(0)) && !e.count("other", Change::Add(1)));
        assert_eq!((value(), e.config_version()), (json!(0), version));
        assert!(e.with(|i, _| i.unsaved));
    }

    #[test]
    fn the_audience_sees_what_each_gift_does() {
        let rule = |when: &str, filter: &str, min| Rule { when: when.into(), filter: filter.into(), min, ..Default::default() };
        let rules = vec![
            Rule { wheel: true, ..rule("gift", "rose", 0) },
            Rule { label: "Baila".into(), ..rule("gift", "", 1000) },
            Rule { counter: "Muertes".into(), ..rule("chat", "!muere", 0) },
            Rule { sounds: a_sound(), ..rule("gift", "lion", 0) }, // nobody would know what it does
            Rule { label: "Nada".into(), ..rule("follow", "", 0) },
        ];
        let (e, _rx) = state(Config { rules, ..Config::for_language("es") });
        assert_eq!(
            e.public("gifts")["data"],
            json!([
                {"name": "Rosa", "min": 0, "cost": "", "does": "Gira la ruleta"},
                {"name": "", "min": 1000, "cost": "", "does": "Baila"},
                {"name": "!muere", "min": 0, "cost": "", "does": "+1 Muertes"},
            ])
        );
    }

    /// The JSON of what an event listener receives, with its number.
    fn read_events(text: &str) -> Vec<(u64, Value)> {
        let one = |e: &str| {
            let (id, data) = e.strip_prefix("id: ")?.split_once("\ndata: ")?;
            Some((id.parse().ok()?, serde_json::from_str(data).ok()?))
        };
        text.split_terminator("\n\n").map(|e| one(e).unwrap()).collect()
    }

    #[test]
    fn api_events() {
        let (e, _rx) = state(Config { blocked_words: vec!["mala".into()], ..Config::for_language("es") });
        // With nobody listening, nothing is stored or numbered.
        e.with(|i, x| i.event(ev(1, gift(1)), x));
        assert_eq!(e.with(|i, _| (i.events, i.recent.len())), (0, 0));

        let (_, start, channel) = e.subscribe(None);
        assert_eq!(read_events(&start), [(0, json!({"kind": "connection", "live": false, "host": ""}))]);
        let who = Person { id: i64::MAX, nick: "Ana".into(), username: "ana_1".into(), photo: "https://x/1".into(), ..Default::default() };
        e.with(|i, x| {
            i.event(Event { who: who.clone(), kind: gift(5) }, x);
            i.event(Event { who, kind: Kind::Chat("palabra mala".into()) }, x);
            i.event(ev(0, Kind::Viewers(3)), x);
        });
        let received = read_events(&channel.try_iter().map(|t| t.to_string()).collect::<String>());
        let ana = json!({
            "platform": "tiktok", "id": i64::MAX.to_string(), "nick": "Ana", "username": "ana_1", "photo": "https://x/1", "kind": "gift", "host": "", "blocked": false,
            "gift": "Pegasus", "gift_id": 1, "gift_text": "un Pegaso", "count": 1, "diamonds": 5, "text": "¡Ana te envió un Pegaso!",
            "roles": Roles::default(), "gift_image": "https://x/pegaso",
        });
        assert_eq!(received[0], (1, ana));
        assert_eq!((&received[1].1["message"], &received[1].1["blocked"]), (&json!("palabra mala"), &json!(true)));
        assert_eq!(received[2], (3, json!({"kind": "viewers", "host": "", "count": 3})));
    }

    #[test]
    fn whoever_reconnects_gets_what_they_missed() {
        let (e, _rx) = state(Config::for_language("es"));
        let event = |now| e.with(|i, x| i.event(ev(1, Kind::Share), &Context { now, ..*x }));
        let numbers = |seen| read_events(&e.subscribe(seen).1).into_iter().map(|(n, _)| n).collect::<Vec<_>>();
        let channel = e.subscribe(None);
        event(0);
        drop(channel);
        // The first one finds out that nobody is there any more; the rest are kept for a while in case they
        // come back.
        event(1);
        event(2);
        // The connection state always goes last, with the number of the latest event.
        assert_eq!(numbers(Some(1)), [2, 3, 3]);
        assert_eq!(numbers(None), [3]);
        // A number from before the app restarted.
        assert_eq!(numbers(Some(900)), [3]);

        for n in 0..100 {
            event(n);
        }
        assert_eq!(e.with(|i, _| i.recent.len()), MAX_RECENT);
        // Nobody came back: everything is forgotten and stops costing.
        event(REMEMBER_MS * 3);
        event(REMEMBER_MS * 5);
        assert_eq!(e.with(|i, _| (i.recent.capacity(), i.subscribers.len())), (0, 0));
    }

    #[test]
    fn several_platforms_at_once() {
        let mut c = Config { username: "ana".into(), ..Config::for_language("en") };
        (c.platforms.twitch.on, c.platforms.twitch.channel) = (true, "ana_tv".into());
        let (e, _rx) = state(c.clone());
        let started = Arc::new(Mutex::new(Vec::new()));
        let seen = started.clone();
        _ = e.start_reader.set(Box::new(move |p| seen.lock().unwrap().push(p)));
        e.connect(&[(Platform::TikTok, "ana".into()), (Platform::Twitch, "ana_tv".into())]);
        assert_eq!(*started.lock().unwrap(), [Platform::Twitch]);
        let (channel, mut twitch) = e.next_target(Platform::Twitch).unwrap();
        assert_eq!(channel, "ana_tv");
        // Being live on one of them is being live.
        platforms::Listener::phase(&mut twitch, Phase::Live);
        assert!(e.is_live());
        assert_eq!(e.panel(0)["platforms"], json!({"tiktok": {"channel": "ana", "phase": "connecting"}, "twitch": {"channel": "ana_tv", "phase": "live"}}));
        // The same name on two platforms is two people.
        platforms::Listener::event(&mut twitch, ev(-7, Kind::Chat("hello".into())));
        e.with(|i, x| i.event(ev(7, Kind::Chat("hello there".into())), x));
        let lines = e.public("feed")["data"].clone();
        assert_eq!((&lines[0]["platform"], &lines[1]["platform"]), (&json!("twitch"), &json!("tiktok")));
        // Turning one off does not touch the other, nor what was counted.
        let mut off = c.clone();
        off.platforms.twitch.on = false;
        put(&e, off);
        assert!(!platforms::Listener::follow(&mut twitch) && !e.is_live() && e.next_target(Platform::Twitch).is_none());
        e.with(|i, _| assert_eq!((i.host().unwrap().as_str(), i.stats.messages), ("ana", 2)));
        // And with nothing connected, the settings connect nothing.
        e.connect(&[]);
        put(&e, c);
        assert!(e.panel(0)["username"].is_null() && started.lock().unwrap().len() == 1);
        // Saving for the first time the username that is already followed does not cut it.
        let (e, _rx) = state(Config::for_language("en"));
        e.connect(&[(Platform::TikTok, "ana".into())]);
        let mut session = e.wait_for_target().1;
        put(&e, Config { username: "ana".into(), ..Config::for_language("en") });
        assert!(session.follow());
    }

    #[test]
    fn each_platform_has_its_voice_and_who_is_read() {
        let mut c = Config::for_language("en");
        c.audience.everyone = false;
        c.platforms.kick.voice.voice = "piper:en_US-x".into();
        c.platforms.twitch.read = "subscribers".into();
        c.platforms.youtube.read = "anything".into();
        let c = c.normalize();
        let from =
            |platform, roles| Event { who: Person { id: -1, nick: "u".into(), platform, roles, ..Default::default() }, kind: Kind::Chat("hello".into()) };
        let read = |p, r| notices::reading(&from(p, r), &c, None).is_some();
        let (nobody, subscriber) = (Roles::default(), Roles { subscriber: true, ..Default::default() });
        assert!(!read(Platform::TikTok, nobody) && read(Platform::Kick, nobody) && read(Platform::YouTube, nobody));
        assert!(!read(Platform::Twitch, nobody) && read(Platform::Twitch, subscriber));
        assert_eq!(people::voice_for(&from(Platform::Kick, nobody), &c).unwrap().voice, "piper:en_US-x");
        assert!(people::voice_for(&from(Platform::Twitch, nobody), &c).is_none());
    }

    #[test]
    fn the_api_tells_when_it_starts_and_ends() {
        let (e, _rx) = state(Config::for_language("es"));
        e.with(|i, _| (i.stats_of, i.links[0].target) = ("ana".into(), Some("ana".into())));
        let (_, _, channel) = e.subscribe(None);
        let live = || channel.try_iter().flat_map(|t| read_events(&t)).map(|(_, v)| (v["live"] == true, v["host"].to_string())).collect::<Vec<_>>();
        let mut session = e.wait_for_target().1;
        session.phase(Phase::Waiting);
        session.phase(Phase::Live);
        session.phase(Phase::Live);
        assert_eq!(live(), [(true, "\"ana\"".into())]);
        assert_eq!((&e.api_summary()["host"], &e.api_summary()["live"]), (&json!("ana"), &json!(true)));

        // Whatever still arrives from the live we just left does not count.
        e.connect(&[]);
        session.event(ev(1, gift(5)));
        session.phase(Phase::Live);
        assert_eq!(live(), [(false, "\"ana\"".into())]);
        assert_eq!(e.api_summary()["stats"]["diamonds"], 0);
        assert_eq!(e.api_summary()["host"], Value::Null);
    }

    #[test]
    fn the_feed_does_not_grow_without_limit() {
        let (e, _rx) = state(Config::for_language("es"));
        e.with(|i, x| {
            (0..500).for_each(|n| i.event(ev(n, Kind::Chat(n.to_string())), x));
            assert_eq!((i.feed.len(), i.feed.back().unwrap().n), (MAX_FEED, 500));
        });
    }

    #[test]
    fn the_chat_overlay_shows_only_what_is_wanted() {
        let (e, _rx) = state(Config { joins_only_if_they_stay: false, ..Config::for_language("es") });
        let kinds = |own: Overlay| {
            e.with(|i, _| i.config.style.overlays.insert("feed".into(), own));
            e.public("feed")["data"].as_array().unwrap().iter().map(|l| l["kind"].as_str().unwrap().to_string()).collect::<Vec<_>>()
        };
        e.with(|i, x| {
            i.event(ev(1, Kind::Chat("hola".into())), x);
            i.event(ev(2, Kind::Join), x);
        });
        assert_eq!(kinds(Overlay::default()), ["chat", "join"]);
        assert_eq!(kinds(Overlay { hide: vec!["join".into()], ..Default::default() }), ["chat"]);
        assert_eq!(kinds(Overlay { seconds: 1, ..Default::default() }), ["chat", "join"]);
        std::thread::sleep(Duration::from_millis(1100));
        assert!(kinds(Overlay { seconds: 1, ..Default::default() }).is_empty());
    }

    #[test]
    fn a_scene_brings_all_its_overlays_and_waits_for_a_change() {
        let place = || crate::config::Place { wide: 50, tall: 20, ..Default::default() };
        let feed = Overlay { seconds: 1, ..Default::default() };
        let mut c = Config::for_language("es");
        c.scene.places = ["feed", "viewers", "wheel", "subtitles"].map(|m| (m.to_string(), place())).into();
        c.style.overlays.insert("feed".into(), feed);
        c.wheel = vec!["a".into(), "b".into()];
        let (e, _rx) = state(c);
        let v = |s: &Value| s["v"].as_str().unwrap().to_string();
        let first = e.scene();
        assert_eq!(first["overlays"].as_object().unwrap().len(), 4);
        assert_eq!((&first["overlays"]["viewers"], &first["data"]["places"]["feed"]["wide"]), (&e.public("viewers"), &json!(50)));
        assert_eq!(v(&first), v(&e.scene()));
        // What moves by itself is not a change.
        e.with(|i, x| i.spin_wheel("ana", x));
        let spinning = e.scene();
        std::thread::sleep(Duration::from_millis(20));
        assert!(v(&spinning) != v(&first) && v(&spinning) == v(&e.scene()));

        // Disappearing after a second, without anything else happening, is.
        e.with(|i, x| i.event(ev(1, Kind::Chat("hola".into())), x));
        let lines = |s: &Value| s["overlays"]["feed"]["data"].as_array().unwrap().len();
        let with_it = e.new_scene(&v(&spinning));
        assert_eq!((lines(&with_it), lines(&e.new_scene(&v(&with_it)))), (1, 0));

        // The voice does not wait for its turn.
        let still = v(&e.scene());
        let start = Instant::now();
        std::thread::scope(|s| {
            let answer = s.spawn(|| (e.new_scene(&still), start.elapsed()));
            std::thread::sleep(Duration::from_millis(100));
            e.speak(Some(("hola", Sound::Read("hola".into(), 1.0, 1.0))));
            let (answer, took) = answer.join().unwrap();
            assert_eq!(answer["overlays"]["subtitles"]["data"]["speech"]["text"], "hola");
            assert!(took < SCENE_PACE, "{took:?}");
        });
    }

    #[test]
    #[cfg(any(windows, target_os = "linux"))]
    fn never_updates_in_the_middle_of_a_live() {
        let (e, _rx) = state(Config::default());
        let e: &'static State = Box::leak(Box::new(e));
        assert_eq!(e.update(), Err("There is no newer version."));
        e.new_version(Some(updates::Release { version: "99.0.0".into(), hash: None }));
        e.with(|i, x| i.set_phase(Platform::TikTok, Phase::Live, x));
        assert!(e.is_live());
        assert_eq!(e.update(), Err("You are live: update when it ends."));
    }

    #[test]
    fn commands_can_be_tried_without_a_live() {
        let (e, _rx) = state(Config { mod_commands: true, ..Config::for_language("es") });
        let chat = |t: &str| e.simulate(Kind::Chat(t.into()), "", false);
        chat("!silenciar");
        assert!(e.queue.state().1);
        e.open_raffle("yo").unwrap();
        chat("yo");
        assert_eq!(e.with(|i, _| i.raffle.json()["participants"].clone()), 1);
        // With the live on, a test stays out of what is at stake.
        e.with(|i, x| i.set_phase(Platform::TikTok, Phase::Live, x));
        e.open_raffle("va").unwrap();
        chat("va");
        assert_eq!(e.with(|i, _| i.raffle.json()["participants"].clone()), 0);
        assert_eq!(e.with(|i, _| i.feed.back().unwrap().text.clone()), "va");
        e.open_raffle("!va").unwrap();
        chat("!va");
        assert_eq!(e.with(|i, _| i.raffle.json()["participants"].clone()), 0);
    }

    #[test]
    fn those_who_join_do_not_push_the_chat_out() {
        let (e, _rx) = state(Config { joins_only_if_they_stay: false, ..Config::for_language("es") });
        e.with(|i, x| {
            i.event(ev(1, Kind::Chat("hola".into())), x);
            (2..100).for_each(|n| i.event(ev(n, Kind::Join), x));
            let kinds: Vec<_> = i.feed.iter().map(|l| l.kind).collect();
            assert_eq!(kinds, ["chat", "join", "join", "join"]);
        });
    }

    fn a_sound() -> Sounds {
        Sounds { files: vec!["a.wav".into()], ..Default::default() }
    }

    #[test]
    fn a_prediction_gives_points_and_never_takes_them() {
        let points = crate::points::Settings { enabled: true, per_message: 0.0, ..Default::default() };
        let (e, _rx) = state(Config { points, ..Config::for_language("es") });
        e.open_poll("¿Gano?", vec!["Sí".into(), "No".into()]).unwrap();
        for (n, vote) in [(1, "si"), (2, "2"), (3, "1")] {
            e.with(|i, x| i.event(ev(n, Kind::Chat(vote.into())), x));
        }
        assert!(e.answer_poll(2, 50).is_err() && e.answer_poll(usize::MAX, 50).is_err());
        assert_eq!(e.answer_poll(0, 50), Ok(()));
        assert_eq!(e.queue.wait(Duration::ZERO).unwrap().0.text, "¡Era Sí! Aciertos: 2");
        let have = |id| e.with(|i, _| i.points.of(id));
        assert_eq!((have(1), have(2), have(3)), (50, 0, 50));
        assert!(e.answer_poll(0, 50).is_err(), "only once");
        assert_eq!(e.public("poll")["data"]["right"], 0);
    }

    #[test]
    fn each_moment_has_its_sound() {
        let sounds = |only| [("follow", a_sound()), ("chat", a_sound()), ("goal_followers", Sounds { only, ..a_sound() })].map(|(m, s)| (m.to_string(), s));
        for only in [false, true] {
            let c = Config { sounds: sounds(only).into(), follower_goal: 2, read_chat: false, basic_alerts: false, ..Config::for_language("es") };
            let (e, _rx) = state(c);
            e.with(|i, x| (1..=2).for_each(|n| i.event(ev(n, Kind::Follow), x)));
            let next = || e.queue.wait(Duration::ZERO).map(|(m, _)| (m.sound.map(|c| c.file).unwrap_or_default(), m.text));
            let goal = next().unwrap();
            assert_eq!((goal.0.as_str(), goal.1.is_empty()), ("a.wav", only), "the goal goes first");
            let follow = next().unwrap();
            assert!(follow.0 == "a.wav" && follow.1.contains("u1"), "{follow:?}");
            next();
            // Without reading the chat, its sound does not pile up.
            e.with(|i, x| (1..=9).for_each(|n| i.event(ev(n, Kind::Chat(format!("hola {n}"))), x)));
            assert_eq!((next(), next()), (Some(("a.wav".into(), String::new())), None));
        }
    }

    #[test]
    fn full_rule_with_cooldown() {
        let rule = Rule {
            when: "gift".into(),
            sounds: a_sound(),
            image: "b.gif".into(),
            seconds: 3,
            vts: "Feliz".into(),
            webhook: "http://x".into(),
            wait: 60,
            ..Rule::default()
        };
        let (e, rx) = state(Config { rules: vec![rule], basic_alerts: false, ..Config::for_language("es") });
        e.with(|i, x| {
            i.event(ev(1, gift(1)), x);
            i.event(ev(1, gift(1)), x); // waiting: only the normal voice
            assert_eq!(i.alerts.len(), 1);
            assert_eq!(i.alerts[0].text, "¡u1 te envió un Pegaso!");
        });
        let sounds: Vec<_> = (0..2).map(|_| e.queue.wait(Duration::ZERO).unwrap().0.sound.map(|c| c.file)).collect();
        assert_eq!(sounds, [Some("a.wav".to_string()), None]);
        assert!(matches!(rx.try_recv(), Ok((Action::Vts(a), _)) if a == "Feliz"));
        let Ok((Action::Webhook(_, d), _)) = rx.try_recv() else { panic!() };
        assert_eq!((&d["event"], &d["kind"], &d["nick"], &d["value"]), (&json!("gift"), &json!("gift"), &json!("u1"), &json!(1)));
        assert_eq!(d["text"], "¡u1 te envió un Pegaso!");
        assert!(rx.try_recv().is_err());
    }

    #[test]
    fn remembers_unnamed_gifts() {
        let (e, _rx) = state(Config::for_language("es"));
        let new = |n: &str| Kind::Gift { gift: 1, name: n.into(), count: 1, diamonds: 1, image: String::new() };
        e.with(|i, x| ["Raro", "Raro", "Pegasus", "Other"].iter().for_each(|n| i.event(ev(1, new(n)), x)));
        assert_eq!(e.panel(0)["unnamed_gifts"], json!(["Raro", "Other"]));
        put(
            &e,
            Config { gifts: vec![config::GiftName { original: "raro".into(), one: "un Raro".into(), many: "Raros".into() }], ..Config::for_language("es") },
        );
        assert_eq!(e.panel(0)["unnamed_gifts"], json!(["Other"]));
    }

    #[test]
    fn the_streak_shows_when_it_ends() {
        let (e, _rx) = state(Config::for_language("es"));
        let at = |now| Context { queue: &e.queue, actions: &e.actions, obs: &e.obs, songs: &e.songs, now };
        let mut i = e.inner.lock().unwrap();
        i.event(ev(1, Kind::Likes(5)), &at(1000));
        i.event(ev(1, Kind::Likes(5)), &at(2000));
        i.close_streaks(&at(6800));
        assert!(i.feed.is_empty());
        i.close_streaks(&at(7100)); // just checked
        assert!(i.feed.is_empty());
        i.close_streaks(&at(7300));
        assert_eq!(i.feed[0].text, "u1 dio 10 likes");
    }

    #[test]
    fn the_timer_wakes_the_clock() {
        let timer = config::Timer { minutes: 0, per_share: -3600.0, ..Default::default() };
        let (e, _rx) = state(Config { timer, read_shares: false, ..Config::for_language("es") });
        let e: &'static State = Box::leak(Box::new(e));
        std::thread::spawn(|| e.watch());
        // By then it sleeps, and without a timer it would do so for a whole minute.
        let asleep = || std::thread::sleep(Duration::from_millis(50));
        let finished = || assert_eq!(e.queue.wait(Duration::from_secs(10)).unwrap().0.text, "Time's up!");
        asleep();
        e.command("timer");
        finished();
        // Whatever shortens a long one also has to wake it.
        let shorten: [fn(&State); 2] = [|e| e.set_timer(0.0, false), |e| e.with(|i, x| i.event(ev(1, Kind::Share), x))];
        for shorten in shorten {
            e.set_timer(3600.0, false);
            e.command("timer");
            asleep();
            shorten(e);
            finished();
        }
    }

    #[test]
    fn the_credits_thank_everybody_but_the_blocked() {
        let timer = config::Timer { minutes: 0, ..Default::default() };
        let goodbye = config::Goodbye { message: "Bye!".into(), after_timer: true };
        let (e, _rx) = state(Config { timer, credits: goodbye, ..Config::for_language("es") });
        [(1, gift(5)), (2, gift(9)), (3, Kind::Follow), (4, Kind::Share)].into_iter().for_each(|(id, kind)| send(&e, id, kind));
        block(&e, &["u4"], &[]);
        assert!(e.public("credits")["data"].is_null());
        assert!(e.command("credits"));
        let rolling = e.public("credits")["data"].clone();
        assert_eq!(rolling["message"], "Bye!");
        assert_eq!(rolling["parts"], json!([{"what": "gifts", "names": ["u2", "u1"]}, {"what": "follows", "names": ["u3"]}]));
        // The clock wakes up to take them away, and the same command stops them.
        assert!(e.with(|i, _| i.next_step().is_some()));
        assert!(e.command("credits"));
        assert!(e.public("credits")["data"].is_null());
        // They also come out by themselves when the timer ends, if asked.
        e.command("timer");
        std::thread::sleep(Duration::from_millis(5));
        e.check_clock();
        assert_eq!(e.panel(0)["credits"], true);
        // Another live starts with nobody, and there only the goodbye is left.
        e.command("reset");
        assert!(e.with(|i, _| i.stats.cast.parts(&i.config).is_empty()));
    }

    #[test]
    fn a_battle_is_on_screen_until_it_ends() {
        use crate::protobuf::Writer;
        let e = || Writer::default();
        let (s, _rx) = state(Config { blocked_words: vec!["evil".into()], ..Config::for_language("en") });
        let person = |id, nick: &str| e().bytes(2, &e().bytes(1, &e().integer(1, id).bytes(2, nick.as_bytes()).0).0).0;
        let start = e().integer(2, 9).integer(4, 4).bytes(10, &person(1, "Me")).bytes(10, &person(2, "evil one"));
        send(&s, 0, Kind::Battle(battle::read_battle(&start.0, 1).unwrap().into()));
        let army = |id, n| e().integer(1, id).bytes(2, &e().integer(2, n).0).0;
        send(&s, 0, Kind::Battle(battle::read_points(&e().integer(2, 9).bytes(3, &army(1, 7)).bytes(3, &army(2, 5)).0, 1).unwrap().into()));
        let d = s.public("battle")["data"].clone();
        assert_eq!(d["sides"], json!([{"nick": "Me", "points": 7, "ours": true}, {"nick": "", "points": 5, "ours": false}]));
        // It is neither read, nor written in the chat, nor counted as the start of the live.
        assert!(s.queue.wait(Duration::ZERO).is_none() && s.with(|i, _| i.feed.is_empty() && i.stats.start == 0));
        send(&s, 0, Kind::Battle(battle::read_battle(&e().integer(2, 9).integer(4, 5).0, 1).unwrap().into()));
        assert_eq!((s.public("battle")["data"]["open"].as_bool(), s.with(|i, _| i.next_step().is_some())), (Some(false), true));
    }

    #[test]
    fn votes_and_entries_do_not_fill_the_chat() {
        let (e, _rx) = state(Config::for_language("es"));
        e.open_poll("¿?", vec!["a".into(), "b".into()]).unwrap();
        e.open_raffle("yo").unwrap();
        e.with(|i, x| {
            i.event(ev(1, Kind::Chat("1".into())), x);
            i.event(ev(1, Kind::Chat("yo".into())), x);
            assert!(i.feed.is_empty());
        });
        assert!(e.queue.wait(Duration::ZERO).is_none());
        assert!(e.command("winner"));
        assert_eq!(e.public("raffle")["data"]["winner"], "u1");
    }

    fn block(e: &State, people: &[&str], words: &[&str]) {
        let list = |l: &[&str]| l.iter().map(|s| s.to_string()).collect();
        put(e, Config { ignored_users: list(people), blocked_words: list(words), ..e.config() });
    }

    #[test]
    fn blocking_removes_what_was_already_there() {
        let (e, _rx) = state(Config::for_language("es"));
        let chat = |id, t: &str| ev(id, Kind::Chat(t.into()));
        e.with(|i, x| {
            [chat(1, "uno"), chat(2, "dos"), ev(1, gift(5)), chat(1, "three-columns"), ev(1, Kind::Follow)].into_iter().for_each(|ev| i.event(ev, x))
        });
        let en = |module: &str| e.public(module)["data"].as_array().unwrap().iter().filter(|l| l["hidden"] != true).count();
        assert_eq!((en("feed"), en("alerts"), en("gifters"), en("last")), (5, 2, 1, 3));
        let seen = e.panel(0)["counter"].as_u64().unwrap();
        assert_eq!((e.panel(seen)["review"].clone(), e.panel(seen)["feed"].clone()), (json!(false), json!([])));
        assert_eq!(e.queue.wait(Duration::ZERO).unwrap().0.text, "¡u1 te envió un Pegaso!");

        block(&e, &["@user1 id:1"], &[]);
        assert!(e.queue.playing(Duration::from_secs(60))); // what was being read from them is cut
        assert_eq!((en("feed"), en("alerts"), en("gifters"), en("last")), (1, 0, 0, 0));
        assert_eq!(e.public("alerts")["data"][0], json!({"n": 4, "hidden": true}));
        let p = e.panel(seen);
        assert_eq!(
            (p["review"].clone(), p["feed"].as_array().unwrap().len(), p["feed"][0].clone()),
            (json!(true), 5, json!({"n": 1, "hidden": true, "id": "1", "username": "user1", "roles": Roles::default()}))
        );
        assert_eq!(e.queue.wait(Duration::ZERO).unwrap().0.text, "u2: dos");
        assert!(e.queue.wait(Duration::ZERO).is_none());

        block(&e, &[], &["three-columns"]); // undoing, and blocking a word
        assert_eq!((en("feed"), en("alerts"), en("gifters"), en("last")), (4, 2, 1, 3));
        block(&e, &[], &[]);
        assert_eq!(en("feed"), 5);
        assert_eq!(e.panel(e.panel(0)["counter"].as_u64().unwrap())["review"], json!(false));
    }

    #[test]
    fn skipping_one_message() {
        let (e, _rx) = state(Config::for_language("es"));
        e.with(|i, x| (1..=3).for_each(|n| i.event(ev(n, Kind::Chat(format!("hola {n}"))), x)));
        assert!(e.skip_line(2) && !e.skip_line(99));
        let spoken: Vec<_> = std::iter::from_fn(|| e.queue.wait(Duration::ZERO)).map(|(m, _)| m.text).collect();
        assert_eq!(spoken, ["u1: hola 1", "u3: hola 3"]);
    }

    #[test]
    fn moderators_command_only_if_allowed() {
        let (e, _rx) = state(Config::for_language("es"));
        let says = |id, moderator, t: &str| {
            let mut e = ev(id, Kind::Chat(t.into()));
            e.who.roles.moderator = moderator;
            e
        };
        let say = |id, moderator, t: &str| e.with(|i, x| i.event(says(id, moderator, t), x));
        say(1, true, "!silenciar");
        assert!(!e.queue.state().1); // off by default
        let mut c = e.config();
        c.mod_commands = true;
        put(&e, c);
        say(2, false, "!silenciar");
        assert!(!e.queue.state().1);
        say(1, true, "!silenciar");
        assert!(e.queue.state().1);
        assert_eq!(e.public("feed")["data"].as_array().unwrap().len(), 2); // the command does not appear on screen
        say(1, true, "!silenciar");

        say(1, true, "!bloquear @user2");
        say(1, true, "!bloquear @nadie_1");
        e.with(|i, _| i.feed.clear());
        say(1, true, "!bloquear @user2"); // again, when it is no longer in sight
        say(3, true, "hola");
        say(1, true, "!bloquear @user3"); // moderators don't block each other
        e.with(|i, _| i.feed.clear()); // nor when what they wrote is no longer there
        say(1, true, "!bloquear @user3");
        assert_eq!(e.config().ignored_users, ["@user2 id:2", "@nadie_1"]);
        assert!(e.with(|i, _| i.unsaved));
        // A blocked moderator is no longer in charge.
        block(&e, &["id:1"], &[]);
        say(1, true, "!silenciar");
        assert!(!e.queue.state().1);
    }

    #[test]
    fn who_gifted_in_this_live() {
        let mut c = Config::for_language("es");
        (c.audience.everyone, c.audience.gifters) = (false, true);
        let (e, _rx) = state(c);
        let spoken = || e.queue.wait(Duration::ZERO).map(|(m, _)| m.text);
        e.with(|i, x| i.event(ev(1, Kind::Chat("hola".into())), x));
        assert_eq!(spoken(), None);
        e.with(|i, x| [ev(1, gift(1)), ev(1, Kind::Chat("ya regalé".into())), ev(2, Kind::Chat("yo no".into()))].into_iter().for_each(|e| i.event(e, x)));
        assert_eq!([(); 3].map(|_| spoken()), [Some("¡u1 te envió un Pegaso!".into()), Some("u1: ya regalé".into()), None]);
        // A test is heard with any filter.
        e.simulate(Kind::Chat("test".into()), "", false);
        assert_eq!(spoken(), Some("Test: test".into()));
    }

    #[test]
    fn photos_only_of_people_on_screen() {
        let (e, _rx) = state(Config::for_language("es"));
        e.with(|i, x| {
            (1..=1000).for_each(|n| i.event(ev(n, gift(n)), x));
        });
        let data = |m: &str| e.public(m)["data"].clone();
        assert_eq!(data("gifters")[4], json!({"nick": "u996", "value": 996, "photo": "https://x/996"}));
        assert_eq!((data("feed")[0]["photo"].clone(), data("feed")[0]["drawing"].clone()), (json!("https://x/971"), json!("https://x/pegaso")));
        assert_eq!(
            data("last")[1],
            json!({"what": "biggest", "nick": "u1000", "text": "un Pegaso", "diamonds": 1000, "photo": "https://x/1000", "drawing": "https://x/pegaso"})
        );
        let mut c = e.config();
        c.photos = false;
        put(&e, c);
        for m in ["gifters", "feed", "alerts", "last"] {
            assert!(!data(m).to_string().contains("https://x"), "{m}");
        }
    }

    #[test]
    fn blocked_things_are_not_shown() {
        let (e, _rx) = state(Config { blocked_words: vec!["mala".into()], ..Config::for_language("es") });
        e.with(|i, x| {
            i.event(ev(1, Kind::Chat("palabra mala".into())), x);
            let mut e = ev(2, gift(1));
            e.who.nick = "mala".into();
            i.event(e, x);
            assert!(i.feed.is_empty() && i.alerts.is_empty());
        });
    }

    /// The texts of the chat, the latest last.
    fn log_of(e: &State) -> Vec<String> {
        e.with(|i, _| i.feed.iter().map(|l| l.text.clone()).collect())
    }

    fn send(e: &State, id: i64, kind: Kind) {
        e.with(|i, x| i.event(ev(id, kind), x));
    }

    #[test]
    fn points_buy_rules() {
        let mut c = Config::for_language("en");
        c.points.enabled = true;
        c.rules = vec![Rule { when: "chat".into(), filter: "!dance".into(), cost: 30, vts: "Dance".into(), ..Default::default() }];
        let (e, rx) = state(c);
        e.with(|i, _| i.points.forget_everyone()); // without reading anyone's file
        let dance = || Kind::Chat("!dance".into());
        send(&e, 7, dance());
        assert!(rx.try_recv().is_err() && log_of(&e).last().unwrap() == "u7, you need 29 more points");
        send(&e, 7, gift(40)); // 1 of the message and 40 of the gift
        send(&e, 7, dance());
        assert!(matches!(rx.try_recv(), Ok((Action::Vts(a), _)) if a == "Dance"));
        send(&e, 7, Kind::Chat(" !POINTS".into()));
        assert_eq!(log_of(&e).last().unwrap(), "u7 has 11 points");
        assert_eq!(e.public("points")["data"], json!([{"id": "7", "nick": "u7", "value": 11}]));
        // A test costs nothing and gives nothing.
        e.simulate(dance(), "", false);
        assert!(rx.try_recv().is_ok() && e.points_list("", 20).as_array().unwrap().len() == 1);
    }

    #[test]
    fn points_are_shown_given_and_spent() {
        let chat = |t: &str| Kind::Chat(t.into());
        let mut c = Config::for_language("es");
        c.points = points::Settings { enabled: true, per_message: 0.0, ..c.points };
        c.effects.hearts = true;
        let rule = |filter: &str, cost| Rule { when: "chat".into(), filter: filter.into(), cost, ..Default::default() };
        c.rules = vec![
            Rule { phrase: "{nick}: {mensaje}".into(), seconds: 5, ..rule("!decir", 10) },
            Rule { timer: 60, ..rule("!tiempo", 20) },
            Rule { effect: "hearts".into(), ..rule("!corazones", 5) },
            Rule { effect: "fireworks".into(), ..rule("!fuegos", 5) },
            rule("!gratis", 0),
        ];
        let (e, _rx) = state(c.clone());
        e.with(|i, _| {
            i.points.forget_everyone();
            i.points.earn(&ev(1, Kind::Join).who, 100.0);
            i.points.earn(&ev(2, Kind::Join).who, 50.0);
        });
        let have = |id| e.with(|i, _| i.points.of(id));
        let last = || log_of(&e).pop().unwrap();
        // Each one as if the alert before had already gone.
        let alert = || {
            e.with(|i, _| {
                i.screen_until = [0; 2];
                i.alerts.pop_back().map(|a| (a.text, a.rows))
            })
        };
        send(&e, 2, chat("!puntos"));
        assert_eq!((last(), alert()), ("u2 tiene 50 puntos".into(), Some(("u2 tiene 50 puntos · #2".into(), vec![]))));
        send(&e, 2, chat("!TOP"));
        let row = |a: &str, b: &str, c: &str| [a, b, c].map(String::from);
        assert_eq!(alert(), Some(("Más puntos".into(), vec![row("1.", "u1", "100"), row("2.", "u2", "50")])));
        send(&e, 2, chat("!tienda"));
        let (title, rows) = alert().unwrap();
        assert_eq!(
            (title.as_str(), rows.len(), &rows[0], &rows[1]),
            ("Canjea tus puntos", 4, &row("!decir", "Tu mensaje en pantalla", "10"), &row("!tiempo", "Suma 1:00 al temporizador", "20"))
        );
        send(&e, 3, chat("!tienda"));
        assert_eq!(alert(), None, "it was told a moment ago");

        send(&e, 1, chat("!dar @u2 30"));
        assert_eq!((have(1), have(2), last(), alert().is_some()), (70, 80, "u1 le dio 30 puntos a u2".into(), true));
        for (text, answer) in
            [("!dar @nadie 5", "u1, no encuentro a esa persona"), ("!dar @u2", "u1, escribe !dar @persona 50"), ("!dar @u2 500", "u1, te faltan 430 puntos")]
        {
            send(&e, 1, chat(text));
            assert_eq!((last().as_str(), have(1), have(2)), (answer, 70, 80), "{text}");
        }
        while alert().is_some() {}

        // Without a message there is nothing to pay for.
        send(&e, 2, chat("!decir"));
        assert_eq!((have(2), last().as_str()), (80, "u2, escribe !decir …"));
        while alert().is_some() {}
        send(&e, 2, chat("!decir hola a todos"));
        assert_eq!((have(2), alert().unwrap().0.as_str()), (70, "u2: hola a todos"));
        let left = || e.with(|i, x| i.timer.remaining(x.now));
        let before = left();
        send(&e, 2, chat("!tiempo"));
        assert_eq!((have(2), left() - before), (50, 60_000));
        send(&e, 2, chat("!corazones"));
        assert_eq!((have(2), e.public("hearts")["data"].clone()), (45, json!({"likes": 15})));
        send(&e, 2, chat("!fuegos"));
        assert_eq!((have(2), last().as_str()), (45, "u2, se te devuelven 5 puntos"), "they are off");

        // What was asked for does not make the alerts of the live wait.
        e.with(|i, _| i.alerts.clear());
        send(&e, 1, chat("!decir una"));
        send(&e, 2, chat("!decir otra"));
        send(&e, 3, chat("!puntos"));
        assert_eq!((e.with(|i, _| i.alerts.len()), last().as_str()), (2, "u3 tiene 0 puntos"));
        // Turned off, and with a rule that already had that command, it is a message like any other.
        c.points.give = false;
        c.rules.push(rule("!top", 0));
        put(&e, c);
        send(&e, 4, chat("!top"));
        assert_eq!(last(), "!top");
        send(&e, 4, chat("!dar @u2 5"));
        assert_eq!(last(), "!dar @u2 5");
    }

    #[test]
    fn a_song_costs_points_and_gives_them_back() {
        let mut c = Config::for_language("es");
        c.points = points::Settings { enabled: true, per_message: 0.0, ..c.points };
        c.songs = songs::Settings { enabled: true, cost: 30, wait: 0, per_person: 0, ..c.songs };
        let (e, _rx) = state(c);
        e.with(|i, _| {
            i.points.forget_everyone();
            i.points.earn(&ev(1, Kind::Join).who, 70.0);
        });
        let have = || e.with(|i, _| i.points.of(1));
        let ask = |t: &str| send(&e, 1, Kind::Chat(t.into()));
        ask("!cancion");
        assert_eq!(have(), 70, "it says how it is asked for");
        ask("!cancion uno");
        assert_eq!(have(), 40);
        ask("!cancion uno");
        assert_eq!(have(), 40, "it was already there");
        ask("!cancion dos");
        assert_eq!(have(), 10);
        ask("!cancion tres");
        assert_eq!((have(), log_of(&e).pop().unwrap().as_str()), (10, "u1, te faltan 20 puntos"));
        ask("!quitar");
        assert_eq!(have(), 40, "removed by who asked for it");
        songs::run_command("/songs-clear", b"", &e).unwrap();
        assert_eq!(have(), 70, "or by the streamer");
    }

    #[test]
    fn trying_an_effect_only_moves_that_one() {
        let mut c = Config { read_gifts: true, basic_alerts: true, ..Config::for_language("en") };
        let (e, _rx) = state(c.clone());
        assert!(e.try_effect("jar").is_err(), "off");
        c.effects = effects::Settings { jar: true, fireworks: true, hearts: true, fireworks_from: 7_000, ..c.effects };
        put(&e, c);
        let drawn = |e: &State| ["jar", "fireworks", "hearts"].map(|m| e.public(m)["data"].clone());
        assert!(e.try_effect("wheel").is_err());
        e.try_effect("jar").unwrap();
        let [jar, fireworks, hearts] = drawn(&e);
        assert_eq!((jar.as_array().unwrap().len(), fireworks, hearts), (5, json!([]), json!({"likes": 0})));
        e.try_effect("fireworks").unwrap();
        e.try_effect("hearts").unwrap();
        let [jar, fireworks, hearts] = drawn(&e);
        assert_eq!((jar.as_array().unwrap().len(), fireworks.as_array().unwrap().len(), hearts), (5, 1, json!({"likes": 15})));
        assert!(e.with(|i, _| i.stats.start == 0 && i.stats.diamonds == 0 && i.alerts.is_empty()) && log_of(&e).is_empty());
    }

    #[test]
    fn a_gift_for_a_guest_is_shown_but_not_counted() {
        let mut c = Config { read_gifts: true, basic_alerts: true, ..Config::for_language("es") };
        c.points.enabled = true;
        let (e, _rx) = state(c);
        e.with(|i, _| i.points.forget_everyone());
        send(&e, 7, Kind::GiftFor { to: "Caro".into(), name: "Rose".into(), count: 5 });
        assert_eq!(log_of(&e), ["u7 → Caro: 5 Rosas"]);
        assert!(e.with(|i, _| i.stats.diamonds == 0 && i.stats.last_gift.is_none() && i.alerts.is_empty() && i.points.of(7) == 0));
    }

    #[test]
    fn what_did_not_happen_is_not_charged() {
        let rule = Rule { when: "chat".into(), filter: "!dance".into(), cost: 30, vts: "Dance".into(), minecraft: "say hi".into(), ..Default::default() };
        let mut c = Config { rules: vec![rule], ..Config::for_language("es") };
        c.points = points::Settings { enabled: true, per_message: 0.0, ..c.points };
        let (e, rx) = state(c.clone());
        e.with(|i, _| {
            i.points.forget_everyone();
            i.points.give(7, "u7", 100.0);
        });
        let balance = || e.with(|i, _| i.points.of(7));
        send(&e, 7, Kind::Chat("!dance".into()));
        assert_eq!(balance(), 70);
        // Both programs fail: it is given back only once, and they are told.
        let failed: Vec<_> = rx.try_iter().collect();
        assert_eq!(failed.len(), 2);
        failed.iter().for_each(|(_, payment)| e.refund(payment.as_ref()));
        assert_eq!((balance(), log_of(&e).last().unwrap().as_str()), (100, "u7, se te devuelven 30 puntos"));
        // With OBS off, or with too many orders waiting, right away.
        c.rules[0] = Rule { obs: "clip".into(), vts: String::new(), minecraft: String::new(), ..c.rules[0].clone() };
        put(&e, c.clone());
        send(&e, 7, Kind::Chat("!dance".into()));
        assert_eq!(balance(), 100);
        c.rules[0] = Rule { obs: String::new(), vts: "Dance".into(), ..c.rules[0].clone() };
        put(&e, c);
        (0..12).for_each(|_| send(&e, 7, Kind::Chat("!dance".into())));
        assert_eq!((balance(), rx.try_iter().count()), (10, 3));
    }

    #[test]
    fn streamerbot_gets_the_data_as_arguments() {
        let rule = |when: &str, filter: &str| Rule { when: when.into(), filter: filter.into(), streamerbot: "Rain".into(), ..Default::default() };
        let (e, rx) = state(Config { rules: vec![rule("chat", "!rain"), rule("goal", "")], ..Config::for_language("en") });
        send(&e, 1, Kind::Chat("!rain %nick%".into()));
        let Ok((Action::StreamerBot(name, args), _)) = rx.try_recv() else { panic!() };
        assert_eq!((name.as_str(), &args["nick"], &args["message"], &args["event"]), ("Rain", &json!("u1"), &json!("!rain %nick%"), &json!("chat")));
        assert_eq!((&args["roles_follow"], args.as_object().unwrap().values().any(Value::is_object)), (&json!(false), false));
        assert!(rx.try_recv().is_err(), "and no webhook");
        e.command("test-goal");
        assert!(matches!(rx.try_recv(), Ok((Action::StreamerBot(name, args), _)) if name == "Rain" && args["event"] == "goal"));
    }

    #[test]
    fn games_reach_the_end() {
        let mut c = Config::for_language("en");
        c.wheel = vec!["Sing".into()];
        c.rules = vec![Rule { when: "follow".into(), wheel: true, minecraft: "say {nick}".into(), keys: "w".into(), keys_ms: 500, ..Default::default() }];
        let (e, rx) = state(c);
        send(&e, 1, Kind::Follow);
        assert!(matches!(rx.try_recv(), Ok((Action::Keys(k, 500), _)) if k == "w") && matches!(rx.try_recv(), Ok((Action::Minecraft(m), _)) if m == "say u1"));
        assert_eq!((e.public("wheel")["data"]["nick"].as_str(), e.with(|i, _| i.next_step().is_some())), (Some("u1"), true));
        e.open_duel([("Red".into(), String::new()), ("Blue".into(), "pegasus".into())], 1.0).unwrap();
        e.open_auction("A drawing", 1.0).unwrap();
        send(&e, 3, Kind::Chat("red".into()));
        assert_ne!(log_of(&e).last().unwrap(), "red"); // joining does not fill the chat
        send(&e, 3, gift(5));
        assert_eq!((e.public("duel")["data"]["teams"][1]["total"].as_i64(), e.public("auction")["data"]["top"][0]["value"].as_i64()), (Some(5), Some(5)));
        let later = |ms| e.with(|i, x| i.step_games(&Context { now: x.now + ms, ..*x }));
        later(5_100);
        assert_eq!(log_of(&e).last().unwrap(), "The wheel landed on Sing!");
        later(61_000);
        let log = log_of(&e);
        assert_eq!(log[log.len() - 2..], ["Blue wins the duel!", "u3 takes A drawing with 5 diamonds!"]);
        later(80_000);
        assert_eq!(e.with(|i, _| i.next_step()), None);
    }

    #[test]
    fn reminders_only_during_the_live() {
        let mut c = Config::for_language("en");
        c.reminders = vec![config::Reminder { text: "Follow me!".into(), minutes: 2, ..Default::default() }];
        let (e, _rx) = state(c);
        let at = |ms| e.with(|i, x| i.remind(&Context { now: ms, ..*x }));
        let said = || log_of(&e).iter().filter(|t| *t == "Follow me!").count();
        at(0);
        at(500_000);
        assert_eq!(said(), 0);
        e.with(|i, x| i.set_phase(Platform::TikTok, Phase::Live, x));
        at(500_001);
        at(560_000);
        assert_eq!(said(), 0);
        at(620_000);
        at(680_000);
        at(740_000);
        assert_eq!(said(), 2);
        assert_eq!(e.public("alerts")["data"].as_array().unwrap().len(), 2);
    }

    #[test]
    fn only_who_plays_the_voice_says_that_it_ended() {
        let (e, _rx) = state(Config::default());
        let cut = |e: &State| {
            let audio = Audio::new(crate::audio::make_wav(&[1, 2], 8000), 100, 1.0).unwrap();
            e.start_speaking("hola", Arc::new(audio));
            e.spoken(e.with(|i, _| i.speech.as_ref().unwrap().n));
            e.queue.playing(Duration::ZERO)
        };
        assert!(!cut(&e), "in the speakers of this computer");
        put(&e, Config { audio_in_overlay: true, ..Config::default() });
        assert!(cut(&e), "in the overlay");
    }

    #[test]
    fn what_could_not_be_saved_is_tried_again() {
        let (e, _rx) = state(Config::default());
        put(&e, Config { volume: 7, ..Config::default() });
        assert!(e.save_with(|_| Err(io::ErrorKind::StorageFull.into())).is_err());
        // Without `unsaved`, whoever watches the clock does not try it all the time.
        assert!(!e.with(|i, _| i.unsaved));
        let mut saved = 0;
        e.save_with(|c| {
            saved = c.volume;
            Ok(())
        })
        .unwrap();
        assert_eq!(saved, 7);
        e.save_with(|_| panic!("there is nothing left to save")).unwrap();
    }

    #[test]
    fn the_app_opened_again_in_the_middle_of_a_live() {
        let goal = GiftGoal { gift: "Pegasus".into(), goal: 5 };
        let c = Config { like_goal: 10, gift_goals: vec![goal], ..Config::for_language("en") }.normalize();
        let (e, _rx) = state(c.clone());
        let games =
            |e: &State| e.with(|i, _| json!([i.timer.json(5_000), i.raffle.json(), i.poll.json(), i.duel.json(5_000), i.auction.json(&i.config, 5_000)]));
        e.with(|i, _| i.room = 77);
        assert!(e.with(|i, _| i.going(0)).is_none(), "nothing happened yet");
        e.open_duel([("Red".into(), "Rose".into()), ("Blue".into(), String::new())], 2.0).unwrap();
        e.open_auction("a drawing", 3.0).unwrap();
        e.open_poll("Pizza?", vec!["Yes".into(), "No".into()]).unwrap();
        e.open_raffle("me").unwrap();
        e.set_timer(90.0, false);
        e.command("timer");
        for (id, kind) in [
            (1, gift(30)),
            (2, Kind::Likes(12)),
            (3, Kind::Follow),
            (4, Kind::Chat("me".into())),
            (5, Kind::Chat("yes".into())),
            (6, Kind::Chat("blue".into())),
        ] {
            send(&e, id, kind);
        }
        // Saved at 5 s of one clock, and taken back at 1 s of another. The games do not advance in between.
        let saved = e.with(|i, _| i.going(5_000)).unwrap();
        let (other, _rx) = state(c.clone());
        let back = |room: u64| {
            other.with(|i, _| {
                i.room = room;
                i.go_on(&saved, 1_000)
            })
        };
        assert!(!back(78), "another live");
        assert!(other.with(|i, _| i.timer.is_new() && i.stats.start == 0));
        assert!(back(77));
        let at = |e: &State, now: u64| e.with(|i, _| (i.timer.remaining(now), i.duel.next().unwrap() - now, i.auction.next().unwrap() - now));
        assert_eq!(at(&other, 1_000), at(&e, 5_000));
        assert_eq!((games(&other)[1].clone(), games(&other)[2].clone()), (games(&e)[1].clone(), games(&e)[2].clone()));
        assert_eq!((games(&other)[1]["participants"].clone(), games(&other)[2]["options"][0]["votes"].clone()), (json!(1), json!(1)));
        assert_eq!(
            (other.public("goals")["data"].clone(), other.public("gifters")["data"].clone()),
            (e.public("goals")["data"].clone(), e.public("gifters")["data"].clone())
        );
        assert_eq!(other.with(|i, _| i.summary().unwrap()["start"].clone()), e.with(|i, _| i.summary().unwrap()["start"].clone()));
        // The goal was already celebrated, and who followed is not new.
        let lines = log_of(&other).len();
        send(&other, 3, Kind::Follow);
        assert_eq!(log_of(&other).len(), lines);
        assert!(!back(77), "only once");
        assert!(!state(c).0.with(|i, _| i.go_on(b"[1,2", 0)), "a damaged file");
    }

    #[test]
    fn a_live_is_only_once_in_the_history() {
        let path = std::env::temp_dir().join(format!("cenzontle-history-{}", std::process::id()));
        let line = |who: &str, start: u64, likes: u64| json!({"username": who, "start": start, "likes": likes});
        for (before, after) in [
            (vec![line("ana", 1, 5), line("ana", 9, 5)], vec![line("ana", 1, 5)]),
            (vec![line("ana", 9, 5)], vec![]),
            (vec![line("ana", 9, 5), line("ana", 1, 5)], vec![line("ana", 9, 5), line("ana", 1, 5)]),
            (vec![line("beto", 9, 5)], vec![line("beto", 9, 5)]),
        ] {
            let text = |lines: &[Value]| lines.iter().map(|l| format!("{l}\n")).collect::<String>();
            std::fs::write(&path, text(&before)).unwrap();
            forget_first_part(&path, &line("ana", 9, 8));
            assert_eq!(std::fs::read_to_string(&path).unwrap(), text(&after));
        }
        _ = std::fs::remove_file(path);
    }

    #[test]
    fn backup_and_restore() {
        let mut c = Config::for_language("es");
        c.points.enabled = true;
        c.username = "ana".into();
        let (e, _rx) = state(c.clone().normalize());
        e.with(|i, _| i.points.forget_everyone());
        assert!(!e.give_points(5, 12.0), "nobody has that identifier yet");
        e.with(|i, _| i.points.give(5, "", 2.0));
        assert!(e.give_points(5, 10.0));
        let copy = e.backup();
        let (other, _rx) = state(Config::default());
        assert!(other.restore(&json!({"config": {}})).is_err() && other.restore(&json!({"program": "cenzontle-live", "config": {"volume": "x"}})).is_err());
        assert_eq!(other.restore(&copy).unwrap().unwrap(), br#"[[5,"",1200,"",false]]"#);
        assert_eq!((other.config(), other.points_list("", 20)), (e.config(), e.points_list("", 20)));
    }

    /// Almost nobody types accents in a chat.
    #[test]
    fn games_and_commands_do_not_need_accents() {
        let rule = Rule { when: "chat".into(), filter: "!acción".into(), vts: "Action".into(), ..Default::default() };
        let (e, rx) = state(Config { rules: vec![rule], ..Config::for_language("es") });
        e.open_poll("¿Seguimos?", vec!["Sí".into(), "No".into()]).unwrap();
        e.open_raffle("Participación").unwrap();
        e.open_duel([("Dragón".into(), String::new()), ("Tigre".into(), String::new())], 1.0).unwrap();
        for (id, text) in [(1, "si"), (2, "SÍ"), (3, "no"), (1, "participacion"), (2, "dragon"), (3, "tigre"), (1, "!accion")] {
            send(&e, id, Kind::Chat(text.into()));
        }
        assert_eq!(e.public("poll")["data"]["options"], json!([{"text": "Sí", "votes": 2}, {"text": "No", "votes": 1}]));
        assert_eq!(e.public("raffle")["data"]["participants"], 1);
        assert_eq!(e.public("duel")["data"]["teams"][0]["members"], 1);
        assert!(matches!(rx.try_recv(), Ok((Action::Vts(a), _)) if a == "Action"));
        // The ñ is another letter, not an accent.
        e.open_poll("¿?", vec!["año".into(), "mes".into()]).unwrap();
        send(&e, 4, Kind::Chat("ano".into()));
        assert_eq!(e.public("poll")["data"]["options"][0]["votes"], 0);
    }

    #[test]
    fn a_rule_that_waits_leaves_its_place_to_the_next_one() {
        let rule = |filter: &str, vts: &str, wait| Rule { when: "gift".into(), filter: filter.into(), vts: vts.into(), wait, ..Default::default() };
        let (e, rx) = state(Config { rules: vec![rule("", "Any", 0), rule("pegasus", "Pegasus", 60)], ..Config::for_language("en") });
        (0..2).for_each(|_| send(&e, 1, gift(1)));
        let fired: Vec<_> = rx.try_iter().filter_map(|(a, _)| if let Action::Vts(v) = a { Some(v) } else { None }).collect();
        assert_eq!(fired, ["Pegasus", "Any"]);
    }

    #[test]
    fn a_wheel_that_does_not_spin_is_not_charged() {
        let mut c = Config::for_language("en");
        c.points.enabled = true;
        c.rules = vec![Rule { when: "chat".into(), filter: "!wheel".into(), cost: 10, wheel: true, ..Default::default() }];
        let (e, _rx) = state(c.clone());
        let balance = || e.with(|i, _| i.points.of(7));
        e.with(|i, _| {
            i.points.forget_everyone();
            i.points.give(7, "u7", 1000.0);
        });
        // The first message gives a point of its own.
        send(&e, 7, Kind::Chat("!wheel".into()));
        assert_eq!(balance(), 1001);
        // Once it has options, one spins and twenty wait. The rest would never get their turn.
        c.wheel = vec!["Sing".into()];
        put(&e, c);
        (0..30).for_each(|_| send(&e, 7, Kind::Chat("!wheel".into())));
        assert_eq!(balance(), 1001 - 21 * 10);
    }

    #[test]
    fn whatever_arrives_it_goes_on() {
        let mut c = Config { diamond_goal: 10, like_goal: 10, follower_goal: 10, wheel: vec!["Sing".into()], ..Config::for_language("es") };
        c.points.enabled = true;
        c.gift_goals = vec![GiftGoal { gift: "rose".into(), goal: 3 }];
        c.rules = vec![Rule { wheel: true, when: "gift".into(), filter: "rose".into(), ..Default::default() }];
        let (e, _rx) = state(c);
        e.set_timer(5.0, true);
        e.open_raffle("hello").unwrap();
        crate::tiktok::tests::damaged(|event| {
            e.with(|i, x| i.event(event, x));
            _ = e.queue.wait(Duration::ZERO);
        });
        assert!(e.together("feed,timer,battle,goals,points,effects,wheel,viewers", "")["all"].is_object());
    }
}

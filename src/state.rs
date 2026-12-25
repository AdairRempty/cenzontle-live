//! What the connection, the voice and the web server share.

use crate::access::Access;
use crate::actions::Action;
use crate::audio::Audio;
use crate::config::{self, Config, Overlay, Rule};
use crate::connection::{Listener, Phase};
use crate::games::{self, Auction, Duel, Poll, Raffle, Timer, Wheel};
use crate::notices::{self, Joins, Streaks};
use crate::people::{self, Command};
use crate::points::{self, Points};
use crate::queue::{Message, Queue};
use crate::ranking::Ranking;
use crate::songs::{self, Note, Response, Songs};
use crate::text::clean;
use crate::tiktok::{Event, Kind, Person, Roles};
use crate::{console, downloads, game, gifts, languages, memory, obs, paths};
use serde_json::{Value, json};
use std::collections::{HashMap, VecDeque};
use std::io::{self, Write};
use std::sync::mpsc::{Receiver, SyncSender, TrySendError, sync_channel};
use std::sync::{Arc, Condvar, Mutex};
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
const REMINDER_SECONDS: u32 = 8;
const MAX_PENDING_EVENTS: usize = 200;
/// Events kept for whoever reconnects, and for how long if nobody is listening any more.
const MAX_RECENT: usize = 50;
const REMEMBER_MS: u64 = 60_000;
const BASIC_ALERT_SECONDS: u32 = 4;
const REPEAT_NOTICE_MS: u64 = 60_000;
const MAX_NOTICES: usize = 10;
const SAVE_EVERY_MS: u64 = 60_000;
const CHECK_STREAKS_MS: u64 = 500;
/// Less than what an unanswered request can last in any browser or proxy.
const MAX_WAIT: Duration = Duration::from_secs(20);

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
#[derive(Default)]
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
    /// Goals already celebrated: diamonds, likes and followers.
    goals: [bool; 3],
    joins: Joins,
    streaks: Streaks,
    last_followers: VecDeque<i64>,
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
    /// Live we want to follow; None = disconnected.
    target: Option<String>,
    /// Changes with every connect or disconnect command, to cut the previous connection.
    command: u64,
    /// Which live the stats belong to.
    stats_of: String,
    stats: Stats,
    room: u64,
    saved: u64,
    streaks_checked: u64,
    phase: Phase,
    /// TikTok wants to check that a person is there.
    robot: bool,
    /// Numbers lines, alerts and audios.
    counter: u64,
    /// When what is hidden from the chat last changed: whoever saw it before must go over it again.
    hidden_at: u64,
    feed: VecDeque<Line>,
    alerts: VecDeque<Alert>,
    /// Last time each rule fired.
    rules_used: HashMap<usize, u64>,
    timer: Timer,
    raffle: Raffle,
    poll: Poll,
    wheel: Wheel,
    duel: Duel,
    auction: Auction,
    points: Points,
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
    /// The voice and the sounds always come out in the audio overlay.
    pub no_speakers: bool,
    pub queue: Queue,
    actions: Mutex<SyncSender<Action>>,
    pub obs: obs::Link,
    pub songs: Songs,
    start: Instant,
}

/// The data almost every `Inner` method needs.
struct Context<'a> {
    queue: &'a Queue,
    actions: &'a Mutex<SyncSender<Action>>,
    obs: &'a obs::Link,
    songs: &'a Songs,
    now: u64,
}

impl Context<'_> {
    fn job(&self, a: Action) {
        // If the other program cannot keep up, the excess is lost instead of piling up without limit.
        _ = self.actions.lock().unwrap().try_send(a);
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
        self.alerts.push_back(Alert { n, nick: nick.into(), text, image: image.into(), seconds, from: None, hidden: false });
        self.alerts.back_mut().unwrap()
    }

    /// Voice, alert, sound and actions of an event that is not blocked.
    fn react(&mut self, e: &Arc<Event>, x: &Context) {
        let rule = notices::rule_for(e, &self.config).map(|(i, r)| (i, r.clone())).filter(|(i, r)| {
            // While on cooldown it behaves as if the rule did not exist.
            self.rules_used.get(i).is_none_or(|t| x.now - t >= u64::from(r.wait) * 1000)
        });
        let r = rule.as_ref().map(|(_, r)| r);
        // Tests, which come without a person number, are free.
        if let Some(r) = r.filter(|r| r.cost > 0 && r.when == "chat" && self.config.points.enabled && e.who.id != 0)
            && let Err(missing) = self.points.pay(e.who.id, r.cost)
        {
            return self.tell_points("missing", &e.who.nick, missing, x);
        }

        let reading = notices::reading(e, &self.config, r);
        let sound = r.map(|r| r.sound.clone()).unwrap_or_default();
        let message = |text, sound| Message { text, sound, from: Some(e.clone()), voice: None };
        match reading {
            Some(l) => match l.key {
                Some(key) if sound.is_empty() => x.queue.discardable(message(l.text, sound), &key),
                _ => x.queue.with_value(message(l.text, sound), reading_value(&e.kind)),
            },
            None => x.queue.with_value(message(String::new(), sound), reading_value(&e.kind)),
        }

        if let Some((i, r)) = &rule {
            self.rules_used.insert(*i, x.now);
            let text = notices::phrase(e, &self.config, Some(r.phrase.as_str()).filter(|f| !f.trim().is_empty()), false);
            if r.seconds > 0 {
                self.alert(&e.who.nick, text.clone(), &r.image, r.seconds).from = Some(e.clone());
            }
            self.activate(r, notices::class(&e.kind), &text, value(&e.kind), || data_of(e, &self.config), x);
            if !r.minecraft.is_empty() {
                x.job(Action::Minecraft(game::command(&r.minecraft, e, &self.config)));
            }
            if r.wheel {
                self.spin_wheel(&e.who.nick, x);
            }
        } else if self.config.basic_alerts && matches!(e.kind, Kind::Gift { .. } | Kind::Follow | Kind::Subscription(_)) {
            let text = notices::phrase(e, &self.config, None, false);
            self.alert(&e.who.nick, text, "", BASIC_ALERT_SECONDS).from = Some(e.clone());
        }
    }

    fn activate(&self, r: &Rule, class: &str, text: &str, value: i64, data: impl FnOnce() -> Value, x: &Context) {
        if !r.vts.is_empty() {
            x.job(Action::Vts(r.vts.clone()));
        }
        if !r.keys.is_empty() {
            x.job(Action::Keys(r.keys.clone(), r.keys_ms));
        }
        if let Some(o) = obs::Command::from(r) {
            x.obs.send(o);
        }
        if !r.webhook.is_empty() {
            // The same as in /events, plus what was already sent before that existed.
            let mut v = self.complete(class, data());
            v["event"] = class.into();
            v["text"] = text.into();
            v["value"] = value.into();
            x.job(Action::Webhook(r.webhook.clone(), v));
        }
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

    /// Tells the API when it goes live or stops.
    fn set_phase(&mut self, phase: Phase, x: &Context) {
        let changes = (self.phase == Phase::Live) != (phase == Phase::Live);
        self.phase = phase;
        self.robot = false;
        if phase == Phase::Waiting {
            self.stats.viewers = 0; // nobody is watching a live that ended
        }
        if changes {
            self.publish("connection", |_| json!({"live": phase == Phase::Live}), x);
        }
    }

    fn event(&mut self, mut e: Event, x: &Context) {
        if matches!(e.kind, Kind::Follow) && !self.stats.is_new_follower(e.who.id) {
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
            Kind::End => return,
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

        self.timer.add_up(games::seconds_for(&e.kind, &self.config.timer), now);
        match &e.kind {
            Kind::Gift { name, diamonds, .. } => {
                self.add_up(&e, *diamonds, 0);
                let c = &self.config;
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
                if self.obeyed(&e, t, x) {
                    return;
                }
            }
            _ => {}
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
        let vote = self.poll.vote(e.who.id, t);
        if self.raffle.join(&e.who, t) || vote || self.duel.join(e.who.id, t) {
            return true;
        }
        if self.config.points.enabled && t.trim().to_lowercase() == self.config.points.command {
            let balance = self.points.of(e.who.id);
            self.tell_points("balance", &e.who.nick, balance, x);
            return true;
        }
        match x.songs.chat(e, &self.config) {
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
        let now = [reached(c.diamond_goal, t.diamonds), reached(c.like_goal, t.likes), reached(c.follower_goal, t.followers)];
        let new = now.iter().zip(t.goals).any(|(now, before)| *now && !before);
        // Raising the goal makes it possible to reach it again.
        self.stats.goals = now;
        if new {
            self.celebrate_goal(x);
        }
    }

    fn celebrate_goal(&mut self, x: &Context) {
        let rule = self.config.rules.iter().find(|r| r.when == "goal").cloned();
        let own_one = rule.as_ref().map(|r| r.phrase.clone()).filter(|f| !f.trim().is_empty());
        let message = own_one.unwrap_or_else(|| self.config.goal_message.clone());
        let r = rule.unwrap_or(Rule { seconds: BASIC_ALERT_SECONDS, ..Default::default() });
        x.queue.urgent(Message { text: clean(&message), sound: r.sound.clone(), ..Default::default() });
        self.log("goal", "", message.clone());
        self.publish("goal", |_| json!({"text": message}), x);
        if r.seconds > 0 {
            self.alert("", message.clone(), &r.image, r.seconds);
        }
        self.activate(&r, "goal", &message, 0, || json!({"nick": ""}), x);
        if !r.minecraft.is_empty() {
            let nobody = Event { who: Person::default(), kind: Kind::Follow };
            x.job(Action::Minecraft(game::command(&r.minecraft, &nobody, &self.config)));
        }
        if r.wheel {
            self.spin_wheel("", x);
        }
    }

    fn earn_points(&mut self, e: &Event, now: u64) {
        let (p, who) = (&self.config.points, &e.who);
        let earned = match &e.kind {
            Kind::Chat(_) => return self.points.wrote(who.id, &who.nick, p.per_message, now),
            Kind::Gift { diamonds, .. } => *diamonds as f64 * p.per_diamond,
            Kind::Likes(n) => *n as f64 / 100.0 * p.per_100_likes,
            Kind::Follow => p.per_follow,
            Kind::Share => p.per_share,
            Kind::Subscription(_) => p.per_subscription,
            _ => return,
        };
        self.points.give(who.id, &who.nick, earned);
    }

    /// Answers someone about their points, in the chat and out loud.
    fn tell_points(&mut self, what: &str, nick: &str, count: i64, x: &Context) {
        let phrase =
            languages::text(&self.config.language, "phrases", what).replace("{count}", &count.to_string()).replace("{points}", &self.config.points.name);
        let said = clean(&phrase.replace("{nick}", &notices::short_nick(nick, &self.config)));
        self.log("points", nick, phrase.replace("{nick}", nick));
        x.queue.discardable(said.clone(), &said);
    }

    fn spin_wheel(&mut self, nick: &str, x: &Context) {
        self.wheel.spin(nick, &self.config.wheel, x.now);
        self.wake = true;
    }

    /// Something of a game that everyone has to find out about. `values`: what replaces each {name} of the phrase.
    fn announce(&mut self, phrase: &str, nick: &str, values: &[(&str, &str)], x: &Context) {
        let phrase = languages::text(&self.config.language, "phrases", phrase);
        let text = values.iter().fold(phrase, |t, (name, value)| t.replace(&format!("{{{name}}}"), value));
        x.queue.urgent(clean(&text));
        self.log("goal", nick, text);
    }

    /// What the games have due by now.
    fn step_games(&mut self, x: &Context) {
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
        if self.phase != Phase::Live || self.reminded.len() != self.config.reminders.len() {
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
        [self.wheel.next(), self.duel.next(), self.auction.next()].into_iter().flatten().min()
    }

    fn song(&mut self, note: Note, x: &Context) {
        self.log("song", &note.nick, note.text);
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
            _ = config::write(&paths::config().join("session.json"), r.to_string().as_bytes());
        }
    }

    fn set_config(&mut self, new: Config, x: &Context) {
        if self.config.reminders != new.reminders {
            self.reminded.clear();
        }
        if self.config.rules != new.rules {
            self.rules_used.clear();
        }
        let c = &self.config;
        let blocks_changed = c.ignored_users != new.ignored_users || c.blocked_words != new.blocked_words || c.filter != new.filter;
        self.config = new;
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
                let known = self.feed.iter().rev().filter_map(|l| Some(&l.from.as_ref()?.who)).find(|q| q.username == username);
                if known.is_some_and(|q| q.roles.is_boss()) {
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
        json!([
            {"what": "diamonds", "current": t.diamonds, "goal": c.diamond_goal},
            {"what": "likes", "current": t.likes, "goal": c.like_goal},
            {"what": "followers", "current": t.followers, "goal": c.follower_goal},
        ])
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
        if let Some(r) = self.summary() {
            append_to_history(&r);
        }
        _ = std::fs::remove_file(paths::config().join("session.json"));
        self.stats = Stats::default();
        memory::give_back();
    }
}

/// An event as described in API.md.
fn data_of(e: &Event, c: &Config) -> Value {
    let q = &e.who;
    let mut v = json!({
        // As text: it does not fit in JavaScript's numbers.
        "id": q.id.to_string(), "nick": q.nick, "username": q.username, "photo": q.photo, "roles": q.roles,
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

fn append_to_history(summary: &Value) {
    let path = paths::config().join("history.jsonl");
    let r = std::fs::create_dir_all(paths::config())
        .and_then(|_| std::fs::OpenOptions::new().create(true).append(true).open(path))
        .and_then(|mut f| writeln!(f, "{summary}"));
    if let Err(e) = r {
        console(&format!("* Could not save the history: {e}"));
    }
}

/// If the app closed in the middle of a live, its last summary stayed in session.json.
pub fn recover_session() {
    let path = paths::config().join("session.json");
    if let Some(r) = std::fs::read(&path).ok().and_then(|d| serde_json::from_slice::<Value>(&d).ok()) {
        append_to_history(&r);
    }
    _ = std::fs::remove_file(path);
}

/// The latest lives, newest first.
pub fn history() -> Vec<Value> {
    let text = std::fs::read_to_string(paths::config().join("history.jsonl")).unwrap_or_default();
    text.lines().rev().take(100).filter_map(|l| serde_json::from_str(l).ok()).collect()
}

impl State {
    pub fn new(config: Config, actions: SyncSender<Action>) -> Self {
        State {
            inner: Mutex::new(Inner { config, ..Default::default() }),
            target_changed: Condvar::new(),
            change: Condvar::new(),
            voice_changed: Condvar::new(),
            clock: Condvar::new(),
            access: None,
            no_speakers: false,
            queue: Queue::new(),
            actions: Mutex::new(actions),
            obs: Default::default(),
            songs: Default::default(),
            start: Instant::now(),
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

    /// For what is called all the time and almost never does anything: it only notifies if it logged something.
    fn check<T>(&self, f: impl FnOnce(&mut Inner, &Context) -> T) -> T {
        let (r, there_were) = self.with(|i, x| {
            let before = i.counter;
            let r = f(i, x);
            let there_were = i.counter != before;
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
        r
    }

    /// Writes the settings if they changed. It waits its turn so that the last one stays and not another.
    pub fn save(&self) -> io::Result<()> {
        static TURN: Mutex<()> = Mutex::new(());
        let _slot = TURN.lock();
        self.with(|i, _| std::mem::take(&mut i.unsaved).then(|| i.config.clone())).map_or(Ok(()), |c| c.save())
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

    /// None disconnects. A different live starts with the stats at zero.
    pub fn connect(&self, username: Option<String>) {
        self.change(|i, x| {
            i.command += 1;
            i.set_phase(Phase::Connecting, x);
            if let Some(u) = &username
                && *u != i.stats_of
            {
                i.close_stats();
                i.stats_of.clone_from(u);
            }
            i.target = username;
        });
        self.target_changed.notify_all();
    }

    /// Commands without data: from the panel, the hotkeys or --command. false if it does not exist.
    pub fn command(&self, command: &str) -> bool {
        match command {
            "pause" => self.queue.toggle_pause(),
            "mute" => self.queue.toggle_mute(),
            "skip" => self.queue.skip(),
            "clear" => self.queue.clear_queue(),
            "disconnect" => self.connect(None),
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
            "duel-end" => self.with(|i, x| i.duel.finish_now(x.now)),
            "duel-remove" => self.with(|i, _| i.duel = Duel::default()),
            "auction-end" => self.with(|i, x| i.auction.finish_now(x.now)),
            "auction-remove" => self.with(|i, _| i.auction = Auction::default()),
            "points-reset" => self.with(|i, _| i.points.forget_everyone()),
            "test-goal" => self.with(|i, x| i.celebrate_goal(x)),
            "vts" => self.with(|_, x| x.job(Action::VtsConnect)),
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
            let text = languages::text(&i.config.language, "phrases", "raffle").replace("{nick}", &g);
            x.queue.urgent(clean(&text));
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
        self.with(|i, x| if adding { i.timer.adjust(seconds, x.now) } else { i.timer.set(seconds, x.now) });
    }

    /// false if nobody has that identifier.
    pub fn give_points(&self, id: i64, points: f64) -> bool {
        self.with(|i, _| {
            let known = i.points.has(id);
            if known {
                i.points.give(id, "", points);
            }
            known
        })
    }

    /// Those with the most points, or whoever `search` finds.
    pub fn points_list(&self, search: &str) -> Value {
        self.with(|i, _| if i.config.points.enabled { i.points.list(search, 20) } else { json!([]) })
    }

    /// Everything that would be a pity to lose, except passwords, sounds and images.
    pub fn backup(&self) -> Value {
        self.with(|i, _| {
            let points = if i.config.points.enabled { i.points.list("", usize::MAX) } else { json!([]) };
            json!({"program": env!("CARGO_PKG_NAME"), "version": env!("CARGO_PKG_VERSION"), "config": i.config, "points": points})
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
                i.points.forget_everyone();
                for p in people {
                    let id = p["id"].as_str().and_then(|id| id.parse().ok()).unwrap_or(0);
                    i.points.give(id, p["nick"].as_str().unwrap_or_default(), p["value"].as_f64().unwrap_or(0.0));
                }
                i.points.pending(true, x.now)
            })
        }))
    }

    /// Fake event to test voice, alerts and rules. It does not count in rankings or goals.
    pub fn simulate(&self, kind: Kind) {
        // With everything in favour: a test should not stay silent because of the filter of who is read.
        let command = if let Kind::Chat(t) = &kind { Some(t.clone()) } else { None };
        let moderator = command.as_ref().is_some_and(|t| t.starts_with('!'));
        let roles = Roles { follow: true, subscriber: true, gifter: true, club: u8::MAX, moderator, ..Default::default() };
        let e = Arc::new(Event { who: Person { nick: "Test".into(), roles, ..Default::default() }, kind });
        self.queue.allow_repeats();
        self.change(|i, x| {
            i.publish(notices::class(&e.kind), |c| data_of(&e, c), x);
            // During a live, a test must not vote or win a giveaway.
            if command.is_some_and(|t| (i.phase != Phase::Live || t.starts_with('!')) && i.obeyed(&e, &t, x)) {
                return;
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
            let connection = i.complete("connection", json!({"live": i.phase == Phase::Live}));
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

    /// Which program this is and how everything is going, for other programs.
    pub fn api_summary(&self) -> Value {
        let (paused, muted, pending) = self.queue.state();
        self.with(|i, _| {
            json!({
                "program": env!("CARGO_PKG_NAME"),
                "version": env!("CARGO_PKG_VERSION"),
                "api": API_VERSION,
                "host": i.target,
                "live": i.target.is_some() && i.phase == Phase::Live,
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

    /// Fires the timer, opens the thread of the songs and saves the summary every minute. With the timer
    /// stopped there is nothing to look at every second.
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
            } else if i.timer.running() {
                1000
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
        self.check(|i, x| {
            i.step_games(x);
            i.remind(x);
            if i.timer.finished(x.now) {
                let m = i.config.timer.end_message.clone();
                x.queue.urgent(clean(&m));
                i.alert("", m.clone(), "", 6);
                i.log("goal", "", m);
            }
            let due = i.stats.start > 0 && x.now - i.saved >= SAVE_EVERY_MS;
            if due {
                i.saved = x.now;
                i.save_summary();
            }
            due
        })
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
        if self.with(|i, _| i.speech.as_ref().is_some_and(|h| h.n == n)) {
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
            if let Some(username) = i.target.clone() {
                return (username, Session { state: self, command: i.command });
            }
            i = self.target_changed.wait(i).unwrap();
        }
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
                    i.feed.iter().filter(visible).filter(recent).map(|l| i.with_photos(l.json(), l.from.as_ref())).collect()
                }
                "alerts" => i
                    .alerts
                    .iter()
                    .map(|a| match a.hidden {
                        true => json!({"n": a.n, "hidden": true}),
                        false => i.with_photos(json!({"n": a.n, "nick": a.nick, "text": a.text, "image": a.image, "seconds": a.seconds}), a.from.as_ref()),
                    })
                    .collect(),
                "gifters" => i.stats.top_gifters.on_screen(&i.config),
                "likes" => i.stats.top_likes.on_screen(&i.config),
                "last" => i.last_ones(own),
                "goals" => i.goals(),
                "viewers" => json!(i.stats.viewers),
                "timer" => i.timer.json(x.now),
                "raffle" => i.raffle.json(),
                "poll" => i.poll.json(),
                "wheel" => i.wheel.json(x.now),
                "duel" => i.duel.json(x.now),
                "auction" => i.auction.json(&i.config, x.now),
                "points" if i.config.points.enabled => i.points.on_screen(&i.config),
                "song" => x.songs.overlay(&i.config),
                "avatar" | "audio" | "subtitles" => json!({
                    "closed": i.config.avatar_closed,
                    "open": i.config.avatar_open,
                    "play": i.config.audio_in_overlay || self.no_speakers,
                    "volume": i.config.volume,
                    "speech": i.speech.as_ref().map(|h| h.json(x.now)),
                }),
                _ => Value::Null,
            };
            json!({"data": data, "style": i.config.style.of(module, own), "language": i.config.language, "v": i.version})
        })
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
            json!({
                "v": i.changes,
                "username": i.target,
                "connected": i.phase == Phase::Live,
                "waiting": i.phase == Phase::Waiting,
                "robot": i.robot,
                "paused": paused,
                "muted": muted,
                "pending": pending,
                "ram": memory::measure().map(|m| m.1),
                "voice_ram": i.voice_ram,
                "window_ram": window_ram,
                // If the app restarted, the numbers start over.
                "feed": i.feed.iter().filter(|l| l.n > from || from > i.counter || from < i.hidden_at).map(Line::for_the_panel).collect::<Vec<_>>(),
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
                "songs": x.songs.json(&i.config),
                "vts": i.vts_hotkeys,
                "obs": i.obs.as_ref().map(|o| o.1.json()),
                "unnamed_gifts": i.unnamed_gifts,
                "download": downloads::progress(),
            })
        })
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
    fn json(&self) -> Value {
        json!({"n": self.n, "kind": self.kind, "nick": self.nick, "text": self.text})
    }

    /// Also who it is: the menu of each message needs it.
    fn for_the_panel(&self) -> Value {
        let mut v = if self.hidden { json!({"n": self.n, "hidden": true}) } else { self.json() };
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
    command: u64,
}

impl Session<'_> {
    pub fn finish(self, reason: &str) {
        self.state.notice(reason);
        self.if_current(|i, x| {
            i.set_phase(Phase::Connecting, x);
            i.target = None;
        });
    }

    /// What arrives late from the previous live must not count in the new one.
    fn if_current(&self, f: impl FnOnce(&mut Inner, &Context)) {
        self.state.change(|i, x| {
            if i.command == self.command {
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
            i.command == self.command
        })
    }

    fn room(&mut self, id: u64) {
        self.if_current(|i, _| {
            // Another live from the same user also starts from zero.
            if i.room != id && i.room != 0 {
                i.close_stats();
            }
            i.room = id;
        });
    }

    fn phase(&mut self, phase: Phase) {
        self.if_current(|i, x| i.set_phase(phase, x));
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

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::mpsc::{Receiver, sync_channel};
    use std::time::Duration;

    fn state(config: Config) -> (State, Receiver<Action>) {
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
            "id": i64::MAX.to_string(), "nick": "Ana", "username": "ana_1", "photo": "https://x/1", "kind": "gift", "host": "", "blocked": false,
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
    fn the_api_tells_when_it_starts_and_ends() {
        let (e, _rx) = state(Config::for_language("es"));
        e.with(|i, _| (i.stats_of, i.target) = ("ana".into(), Some("ana".into())));
        let (_, _, channel) = e.subscribe(None);
        let live = || channel.try_iter().flat_map(|t| read_events(&t)).map(|(_, v)| (v["live"] == true, v["host"].to_string())).collect::<Vec<_>>();
        let mut session = e.wait_for_target().1;
        session.phase(Phase::Waiting);
        session.phase(Phase::Live);
        session.phase(Phase::Live);
        assert_eq!(live(), [(true, "\"ana\"".into())]);
        assert_eq!((&e.api_summary()["host"], &e.api_summary()["live"]), (&json!("ana"), &json!(true)));

        // Whatever still arrives from the live we just left does not count.
        e.connect(None);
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
    fn commands_can_be_tried_without_a_live() {
        let (e, _rx) = state(Config { mod_commands: true, ..Config::for_language("es") });
        let chat = |t: &str| e.simulate(Kind::Chat(t.into()));
        chat("!silenciar");
        assert!(e.queue.state().1);
        e.open_raffle("yo").unwrap();
        chat("yo");
        assert_eq!(e.with(|i, _| i.raffle.json()["participants"].clone()), 1);
        // With the live on, a test stays out of what is at stake.
        e.with(|i, x| i.set_phase(Phase::Live, x));
        e.open_raffle("va").unwrap();
        chat("va");
        assert_eq!(e.with(|i, _| i.raffle.json()["participants"].clone()), 0);
        assert_eq!(e.with(|i, _| i.feed.back().unwrap().text.clone()), "va");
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

    #[test]
    fn full_rule_with_cooldown() {
        let rule = Rule {
            when: "gift".into(),
            sound: "a.wav".into(),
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
        let sounds: Vec<_> = (0..2).map(|_| e.queue.wait(Duration::ZERO).unwrap().0.sound).collect();
        assert_eq!(sounds, ["a.wav", ""]);
        assert!(matches!(rx.try_recv(), Ok(Action::Vts(a)) if a == "Feliz"));
        let Ok(Action::Webhook(_, d)) = rx.try_recv() else { panic!() };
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
        let (e, _rx) = state(Config { timer: config::Timer { minutes: 0, ..Default::default() }, ..Config::for_language("es") });
        let e: &'static State = Box::leak(Box::new(e));
        std::thread::spawn(|| e.watch());
        // By then it sleeps, and without a timer it would do so for a whole minute.
        std::thread::sleep(Duration::from_millis(50));
        e.command("timer");
        assert_eq!(e.queue.wait(Duration::from_secs(10)).unwrap().0.text, "Time's up!");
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
        e.simulate(Kind::Chat("test".into()));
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
        assert!(matches!(rx.try_recv(), Ok(Action::Vts(a)) if a == "Dance"));
        send(&e, 7, Kind::Chat(" !POINTS".into()));
        assert_eq!(log_of(&e).last().unwrap(), "u7 has 11 points");
        assert_eq!(e.public("points")["data"], json!([{"id": "7", "nick": "u7", "value": 11}]));
        // A test costs nothing and gives nothing.
        e.simulate(dance());
        assert!(rx.try_recv().is_ok() && e.points_list("").as_array().unwrap().len() == 1);
    }

    #[test]
    fn games_reach_the_end() {
        let mut c = Config::for_language("en");
        c.wheel = vec!["Sing".into()];
        c.rules = vec![Rule { when: "follow".into(), wheel: true, minecraft: "say {nick}".into(), keys: "w".into(), keys_ms: 500, ..Default::default() }];
        let (e, rx) = state(c);
        send(&e, 1, Kind::Follow);
        assert!(matches!(rx.try_recv(), Ok(Action::Keys(k, 500)) if k == "w") && matches!(rx.try_recv(), Ok(Action::Minecraft(m)) if m == "say u1"));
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
        e.with(|i, x| i.set_phase(Phase::Live, x));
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
        assert_eq!(other.restore(&copy).unwrap().unwrap(), br#"[[5,"",1200]]"#);
        assert_eq!((other.config(), other.points_list("")), (e.config(), e.points_list("")));
    }
}

//! Games with the audience: a timer that grows, a raffle, a chat poll, a wheel, a duel and an auction.

use crate::ranking::Ranking;
use crate::text::without_accents;
use crate::tiktok::Person;
use crate::{config, notices};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::collections::{HashMap, VecDeque};
use std::hash::{BuildHasher, Hasher, RandomState};

/// The app was opened again: what ends at `end`, in the clock it had then (`before`), has the same time left in the one it has
/// now. The time it was closed does not count: nobody could take part.
fn go_on(end: &mut Option<u64>, before: u64, now: u64) {
    *end = end.map(|e| now + e.saturating_sub(before));
}

/// Countdown. The `now` times are milliseconds since the app opened.
#[derive(Default, Serialize, Deserialize)]
pub struct Timer {
    /// While running, when it ends.
    end: Option<u64>,
    /// While paused, how much is left.
    remaining: u64,
}

impl Timer {
    /// The most it can ever show: 99 hours.
    const LIMIT_MS: u64 = 99 * 3_600_000;

    pub fn remaining(&self, now: u64) -> u64 {
        self.end.map_or(self.remaining, |f| f.saturating_sub(now))
    }

    pub fn next(&self) -> Option<u64> {
        self.end
    }

    /// Whether nobody has used it.
    pub fn is_new(&self) -> bool {
        self.end.is_none() && self.remaining == 0
    }

    pub fn go_on(&mut self, before: u64, now: u64) {
        go_on(&mut self.end, before, now);
    }

    pub fn toggle(&mut self, now: u64, initial_ms: u64) {
        match self.end.take() {
            Some(f) => self.remaining = f.saturating_sub(now),
            None => {
                let remaining = if self.remaining == 0 { initial_ms } else { self.remaining };
                self.end = Some(now + remaining.min(Self::LIMIT_MS));
            }
        }
    }

    pub fn reset(&mut self, initial_ms: u64) {
        *self = Timer { end: None, remaining: initial_ms.min(Self::LIMIT_MS) };
    }

    /// Adds (or subtracts) time. A timer that is not running does not grow with gifts.
    pub fn add_up(&mut self, seconds: f64, now: u64) {
        if let Some(f) = &mut self.end {
            let remaining = f.saturating_sub(now) as f64 + seconds * 1000.0;
            *f = now + (remaining.max(0.0) as u64).min(Self::LIMIT_MS);
        }
    }

    /// The same by hand, running or not.
    pub fn adjust(&mut self, seconds: f64, now: u64) {
        if self.end.is_none() {
            self.remaining = ((self.remaining as f64 + seconds * 1000.0).max(0.0) as u64).min(Self::LIMIT_MS);
        }
        self.add_up(seconds, now);
    }

    /// What the audience adds with `add`. From `hours` on it does not grow (0: no limit), and what was already above stays.
    /// false if it did not change.
    pub fn up_to(&mut self, hours: u32, now: u64, add: impl FnOnce(&mut Self)) -> bool {
        let before = self.remaining(now);
        add(self);
        let most = before.max(u64::from(hours) * 3_600_000);
        if hours > 0 && self.remaining(now) > most {
            self.set(most as f64 / 1000.0, now);
        }
        self.remaining(now) != before
    }

    /// The exact time that is left. It does not start or pause it.
    pub fn set(&mut self, seconds: f64, now: u64) {
        let ms = ((seconds * 1000.0).max(0.0) as u64).min(Self::LIMIT_MS);
        match &mut self.end {
            Some(end) => *end = now + ms,
            None => self.remaining = ms,
        }
    }

    /// true only once, on reaching zero.
    pub fn finished(&mut self, now: u64) -> bool {
        let expired = self.end.is_some_and(|f| f <= now);
        if expired {
            *self = Timer::default();
        }
        expired
    }

    pub fn json(&self, now: u64) -> Value {
        json!({"running": self.end.is_some(), "remaining": self.remaining(now)})
    }
}

pub fn seconds_for(t: &crate::tiktok::Kind, c: &config::Timer) -> f64 {
    use crate::tiktok::Kind::*;
    match t {
        Gift { diamonds, .. } => *diamonds as f64 * c.per_diamond,
        Likes(n) => *n as f64 / 100.0 * c.per_100_likes,
        Follow => c.per_follower,
        Share => c.per_share,
        Subscription(_) => c.per_subscription,
        _ => 0.0,
    }
}

/// Winners that are sent to the pages. Nobody gives so many prizes, and the first ones were already said.
const SHOWN_WINNERS: usize = 20;
/// How many people can be in a giveaway, a poll or a duel. They fit in a few MB; beyond that, nobody else gets in.
const MAX_PLAYERS: usize = 50_000;

/// Almost nobody types accents or capitals in a chat: "si" is a vote for "Sí".
pub fn same(message: &str, expected: &str) -> bool {
    without_accents(message.trim()) == without_accents(expected)
}

#[derive(Default, Serialize, Deserialize)]
pub struct Raffle {
    word: String,
    open: bool,
    /// The number, the nick and the handle.
    participants: HashMap<i64, (String, String)>,
    winner: String,
    /// All of them, in the order in which they came out: the number, the nick and how they are named.
    #[serde(default)]
    winners: Vec<(i64, String, String)>,
}

impl Raffle {
    pub fn is_new(&self) -> bool {
        self.word.is_empty()
    }

    pub fn open(&mut self, word: &str) {
        *self = Raffle { word: word.trim().to_lowercase(), open: true, ..Default::default() };
    }

    /// Nobody else gets in, and whoever did is still there.
    pub fn close(&mut self) {
        self.open = false;
    }

    /// For whoever did not make it in time. Closed again, nobody has come out yet this time.
    pub fn open_again(&mut self) {
        self.open = !self.is_new();
        self.winner.clear();
    }

    /// true if the message was an entry.
    pub fn join(&mut self, who: &Person, message: &str) -> bool {
        let entry = self.open && same(message, &self.word);
        // Opened again, whoever already won stays out.
        let won = || self.winners.iter().any(|(id, ..)| *id == who.id);
        if entry && (self.participants.len() < MAX_PLAYERS || self.participants.contains_key(&who.id)) && !won() {
            self.participants.insert(who.id, (who.nick.clone(), who.username.clone()));
        }
        entry
    }

    /// Closes the entries and picks someone, who cannot come out again. Whoever was blocked after entering, never.
    pub fn choose(&mut self, c: &config::Config) -> Option<&str> {
        self.participants.retain(|id, (nick, username)| {
            let who = Person { id: *id, nick: nick.clone(), username: username.clone(), ..Default::default() };
            !notices::person_blocked(&who, c)
        });
        let id = *self.participants.keys().nth(random(self.participants.len()))?;
        self.open = false;
        let (nick, username) = self.participants.remove(&id)?;
        // Two people can have the same nick, and only one of them won.
        let mut others = self.participants.values().map(|(n, _)| n).chain(self.winners.iter().map(|(_, n, _)| n));
        let repeated = !username.is_empty() && others.any(|n| *n == nick);
        self.winner = if repeated { format!("{nick} (@{username})") } else { nick.clone() };
        self.winners.push((id, nick, self.winner.clone()));
        Some(&self.winner)
    }

    pub fn json(&self) -> Value {
        let (left, won) = (self.participants.len(), self.winners.len());
        let last: Vec<_> = self.winners[won.saturating_sub(SHOWN_WINNERS)..].iter().map(|(.., name)| name).collect();
        json!({"word": self.word, "open": self.open, "participants": left + won, "left": left, "winner": self.winner, "winners": last})
    }
}

#[derive(Default, Serialize, Deserialize)]
pub struct Poll {
    question: String,
    options: Vec<String>,
    open: bool,
    /// One vote per person, with their nick; voting again changes it.
    votes: HashMap<i64, (u8, Box<str>)>,
    /// In a prediction, the one that turned out to be true.
    right: Option<usize>,
    /// When it closes by itself, if it was given a time.
    #[serde(default)]
    end: Option<u64>,
}

/// How a poll ended: the most voted, None if there was a tie, and its percentage.
pub type Voted = (Option<String>, u32);

impl Poll {
    pub fn is_new(&self) -> bool {
        self.options.is_empty()
    }

    pub fn go_on(&mut self, before: u64, now: u64) {
        go_on(&mut self.end, before, now);
    }

    /// `minutes`: None, until it is closed by hand.
    pub fn open(&mut self, question: &str, options: Vec<String>, minutes: Option<f64>, now: u64) -> Result<(), &'static str> {
        let options: Vec<_> = options.iter().map(|o| o.trim().to_string()).filter(|o| !o.is_empty()).take(9).collect();
        if options.len() < 2 {
            return Err("A poll needs at least two options.");
        }
        let end = minutes.map(duration).transpose()?.map(|ms| now + ms);
        *self = Poll { question: question.trim().into(), options, open: true, end, ..Default::default() };
        Ok(())
    }

    pub fn next(&self) -> Option<u64> {
        self.end
    }

    /// How it ended, only once, when its time is over.
    pub fn step(&mut self, now: u64) -> Option<Voted> {
        self.end.filter(|e| *e <= now).and_then(|_| self.close())
    }

    /// Nobody else can vote. None if it was already closed or nobody had voted.
    pub fn close(&mut self) -> Option<Voted> {
        self.end = None;
        if !std::mem::take(&mut self.open) || self.votes.is_empty() {
            return None;
        }
        let (count, total) = (self.count(), self.votes.len() as u32);
        let most = count.iter().copied().max()?;
        let mut ahead = count.iter().zip(&self.options).filter(|(n, _)| **n == most).map(|(_, o)| o.clone());
        let one = ahead.next();
        Some((one.filter(|_| ahead.next().is_none()), (200 * most + total) / (2 * total)))
    }

    /// The votes of each option.
    fn count(&self) -> Vec<u32> {
        let mut count = vec![0; self.options.len()];
        self.votes.values().for_each(|(i, _)| count[usize::from(*i)] += 1);
        count
    }

    pub fn remove(&mut self) {
        *self = Poll::default();
    }

    /// People vote with the number or the exact text. true if the message was a vote.
    pub fn vote(&mut self, who: &Person, message: &str) -> bool {
        if !self.open {
            return false;
        }
        let number = message.trim().parse::<usize>().ok().filter(|n| (1..=self.options.len()).contains(n)).map(|n| n - 1);
        let Some(i) = number.or_else(|| self.options.iter().position(|o| same(message, o))) else { return false };
        if self.votes.len() < MAX_PLAYERS || self.votes.contains_key(&who.id) {
            self.votes.insert(who.id, (i as u8, who.nick.as_str().into()));
        }
        true
    }

    /// Says which one was right, and nobody else can vote. Gives its text and who had chosen it. Taking part costs nothing: there
    /// is only something to win. Once said, it cannot be said again, or the prize would be given twice.
    pub fn answer(&mut self, option: usize) -> Result<(&str, impl Iterator<Item = (i64, &str)>), &'static str> {
        if option >= self.options.len() || self.right.is_some() {
            return Err("That answer can't be given.");
        }
        (self.open, self.right, self.end) = (false, Some(option), None);
        let winners = self.votes.iter().filter(move |(_, (i, _))| usize::from(*i) == option).map(|(id, (_, nick))| (*id, &**nick));
        Ok((&self.options[option], winners))
    }

    pub fn json(&self, now: u64) -> Value {
        let options: Vec<_> = self.options.iter().zip(self.count()).map(|(o, n)| json!({"text": o, "votes": n})).collect();
        json!({"question": self.question, "open": self.open, "options": options, "right": self.right, "t": self.end.map(|e| e.saturating_sub(now))})
    }
}

/// A random number below `n`. Every RandomState is born with random keys from the system.
pub fn random(n: usize) -> usize {
    (RandomState::new().build_hasher().finish() % n.max(1) as u64) as usize
}

/// A wheel with the options of the settings. What comes out is decided at the start; the overlay only shows it.
#[derive(Default)]
pub struct Wheel {
    spin: Option<Spin>,
    /// Who else is waiting for their turn.
    waiting: VecDeque<String>,
    spins: u64,
}

struct Spin {
    options: Vec<String>,
    result: usize,
    nick: String,
    from: u64,
    announced: bool,
}

impl Wheel {
    /// What it takes to stop. The overlay takes the same: see `wheel` in overlay.html.
    const SPIN_MS: u64 = 5_000;
    /// What the result stays on screen.
    const REST_MS: u64 = 6_000;
    const MAX_WAITING: usize = 20;

    /// false if there is nothing to land on or too many are waiting: that turn will never come.
    pub fn spin(&mut self, nick: &str, options: &[String], now: u64) -> bool {
        if self.spin.is_some() {
            let fits = self.waiting.len() < Self::MAX_WAITING;
            if fits {
                self.waiting.push_back(nick.into());
            }
            return fits;
        }
        if options.is_empty() {
            return false;
        }
        self.spins += 1;
        self.spin = Some(Spin { options: options.into(), result: random(options.len()), nick: nick.into(), from: now, announced: false });
        true
    }

    /// Who spun and what came out, only once, when it stops.
    pub fn step(&mut self, options: &[String], now: u64) -> Option<(String, String)> {
        let s = self.spin.as_mut()?;
        if now >= s.from + Self::SPIN_MS + Self::REST_MS {
            self.spin = None;
            if let Some(nick) = self.waiting.pop_front() {
                self.spin(&nick, options, now);
            }
            return None;
        }
        let stopped = !s.announced && now >= s.from + Self::SPIN_MS;
        s.announced |= stopped;
        stopped.then(|| (s.nick.clone(), s.options[s.result].clone()))
    }

    /// When `step` has something to do.
    pub fn next(&self) -> Option<u64> {
        self.spin.as_ref().map(|s| s.from + Self::SPIN_MS + if s.announced { Self::REST_MS } else { 0 })
    }

    pub fn json(&self, now: u64) -> Value {
        self.spin.as_ref().map_or(Value::Null, |s| json!({"n": self.spins, "options": s.options, "result": s.result, "nick": s.nick, "t": now - s.from}))
    }
}

#[derive(Default, Serialize, Deserialize)]
struct Team {
    name: String,
    /// Whoever sends this gift gives to this team, even without having joined it.
    gift: String,
    total: i64,
    members: usize,
}

/// Two teams: people join by typing the name of one, and what they send adds to it.
#[derive(Default, Serialize, Deserialize)]
pub struct Duel {
    teams: [Team; 2],
    members: HashMap<i64, usize>,
    /// While it lasts.
    end: Option<u64>,
    exists: bool,
}

/// The longest a poll, a duel or an auction can be.
const MAX_MINUTES: f64 = 24.0 * 60.0;

fn duration(minutes: f64) -> Result<u64, &'static str> {
    if minutes > 0.0 && minutes <= MAX_MINUTES { Ok((minutes * 60_000.0) as u64) } else { Err("Set how many minutes it lasts.") }
}

impl Duel {
    pub fn is_new(&self) -> bool {
        !self.exists
    }

    pub fn go_on(&mut self, before: u64, now: u64) {
        go_on(&mut self.end, before, now);
    }

    /// `teams`: the name and the gift of each.
    pub fn open(&mut self, teams: [(String, String); 2], minutes: f64, now: u64) -> Result<(), &'static str> {
        let teams = teams.map(|(name, gift)| Team { name: name.trim().into(), gift: gift.trim().into(), ..Default::default() });
        if teams.iter().any(|t| t.name.is_empty()) || same(&teams[0].name, &teams[1].name) {
            return Err("Each team needs a different name.");
        }
        *self = Duel { teams, members: HashMap::new(), end: Some(now + duration(minutes)?), exists: true };
        Ok(())
    }

    /// true if the message was to join. Whoever already has a team stays in it.
    pub fn join(&mut self, id: i64, message: &str) -> bool {
        if self.end.is_none() {
            return false;
        }
        let Some(i) = self.teams.iter().position(|t| same(message, &t.name)) else { return false };
        if self.members.len() < MAX_PLAYERS && !self.members.contains_key(&id) {
            self.members.insert(id, i);
            self.teams[i].members += 1;
        }
        true
    }

    /// `is`: whether what was sent is that gift.
    pub fn gift(&mut self, id: i64, diamonds: i64, is: impl Fn(&str) -> bool) {
        if self.end.is_some()
            && let Some(i) = self.teams.iter().position(|t| !t.gift.is_empty() && is(&t.gift)).or_else(|| self.members.get(&id).copied())
        {
            self.teams[i].total = self.teams[i].total.saturating_add(diamonds);
        }
    }

    pub fn next(&self) -> Option<u64> {
        self.end
    }

    /// Once, when it ends: the name of the winner, or None inside if it is a tie.
    pub fn step(&mut self, now: u64) -> Option<Option<&str>> {
        self.end.take_if(|e| *e <= now)?;
        self.members = HashMap::new();
        let [a, b] = &self.teams;
        Some(match a.total.cmp(&b.total) {
            std::cmp::Ordering::Greater => Some(&a.name),
            std::cmp::Ordering::Less => Some(&b.name),
            std::cmp::Ordering::Equal => None,
        })
    }

    pub fn finish_now(&mut self, now: u64) {
        self.end = self.end.map(|_| now);
    }

    pub fn json(&self, now: u64) -> Value {
        if !self.exists {
            return Value::Null;
        }
        let team = |t: &Team| json!({"name": t.name, "gift": t.gift, "total": t.total, "members": t.members});
        json!({"teams": self.teams.iter().map(team).collect::<Vec<_>>(), "open": self.end.is_some(), "t": self.end.map(|e| e.saturating_sub(now))})
    }
}

/// Whoever sends the most while it lasts takes it.
#[derive(Default, Serialize, Deserialize)]
pub struct Auction {
    item: String,
    given: Ranking,
    end: Option<u64>,
}

impl Auction {
    pub fn is_new(&self) -> bool {
        self.item.is_empty()
    }

    pub fn go_on(&mut self, before: u64, now: u64) {
        go_on(&mut self.end, before, now);
    }

    /// A gift at the last second leaves the others this long to answer.
    const LAST_CALL_MS: u64 = 10_000;

    pub fn open(&mut self, item: &str, minutes: f64, now: u64) -> Result<(), &'static str> {
        if item.trim().is_empty() {
            return Err("Type what is being auctioned.");
        }
        *self = Auction { item: item.trim().into(), given: Ranking::default(), end: Some(now + duration(minutes)?) };
        Ok(())
    }

    pub fn gift(&mut self, who: &Person, diamonds: i64, now: u64) {
        if let Some(end) = &mut self.end {
            self.given.add_up(who, diamonds);
            *end = (*end).max(now + Self::LAST_CALL_MS);
        }
    }

    pub fn next(&self) -> Option<u64> {
        self.end
    }

    /// Once, when it ends: what it was and who takes it, with how much.
    pub fn step(&mut self, c: &config::Config, now: u64) -> Option<(&str, Option<(&str, i64)>)> {
        self.end.take_if(|e| *e <= now)?;
        Some((&self.item, self.given.first(c)))
    }

    pub fn finish_now(&mut self, now: u64) {
        self.end = self.end.map(|_| now);
    }

    pub fn json(&self, c: &config::Config, now: u64) -> Value {
        if self.item.is_empty() {
            return Value::Null;
        }
        json!({"item": self.item, "open": self.end.is_some(), "t": self.end.map(|e| e.saturating_sub(now)), "top": self.given.on_screen(c)})
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn timer() {
        let mut t = Timer::default();
        t.add_up(100.0, 0);
        assert_eq!(t.remaining(0), 0); // stopped, it does not add up
        t.adjust(100.0, 0); // except by hand
        assert_eq!(t.remaining(0), 100_000);
        t.adjust(-300.0, 0);
        assert_eq!(t.remaining(0), 0);
        t.toggle(0, 60_000);
        t.add_up(30.0, 10_000);
        assert_eq!(t.remaining(10_000), 80_000);
        t.toggle(20_000, 60_000); // pause
        assert_eq!(t.remaining(500_000), 70_000);
        t.toggle(500_000, 60_000); // continues
        t.add_up(-65.0, 500_000);
        assert!(!t.finished(504_999));
        assert!(t.finished(505_000));
        assert!(!t.finished(505_001));
        t.toggle(0, 1000);
        t.add_up(f64::INFINITY, 0);
        assert_eq!(t.remaining(0), Timer::LIMIT_MS);
        t.set(5400.0, 1000); // by hand, while it runs
        assert_eq!((t.remaining(1000), t.next().is_some()), (5_400_000, true));
        t.toggle(1000, 0);
        t.set(90.0, 1000); // and paused
        assert_eq!((t.remaining(9000), t.next().is_some()), (90_000, false));
        t.set(f64::NAN, 0);
        assert_eq!(t.remaining(0), 0);
        // What the audience adds, with a limit of two hours.
        t.set(7_000.0, 0);
        assert!(t.up_to(2, 0, |t| t.adjust(500.0, 0)));
        assert_eq!(t.remaining(0), 7_200_000);
        assert!(!t.up_to(2, 0, |t| t.adjust(500.0, 0)), "nothing else fits");
        t.set(9_000.0, 0); // by hand it can go over it
        assert!(!t.up_to(2, 0, |t| t.adjust(500.0, 0)));
        assert_eq!(t.remaining(0), 9_000_000, "and nobody takes it down");
        assert!(t.up_to(0, 0, |t| t.adjust(500.0, 0)));
        assert_eq!(t.remaining(0), 9_500_000, "without a limit");
    }

    #[test]
    fn raffle() {
        let (mut s, mut c) = (Raffle::default(), config::Config::default());
        let person = |id, nick: &str| Person { id, nick: nick.into(), ..Default::default() };
        assert!(!s.join(&person(1, "Ana"), ""));
        s.open(" YO ");
        assert_eq!(s.choose(&c), None); // with nobody, it stays open
        assert!(s.join(&person(1, "Ana"), "yo "));
        assert!(s.join(&person(1, "Ana"), "Yo"));
        assert!(!s.join(&person(2, "Beto"), "yo también"));
        assert!(s.join(&person(3, "Caro"), "yo"));
        let first = s.choose(&c).unwrap().to_string();
        assert!(!s.join(&person(4, "Dani"), "yo")); // closed
        assert_ne!(s.choose(&c).unwrap(), first);
        assert_eq!(s.choose(&c), None);
        // Blocked after entering.
        s.open("yo");
        assert!(s.join(&person(1, "Ana"), "yo") && s.join(&person(2, "Beto"), "yo"));
        c.ignored_users = vec!["Ana id:1".into()];
        assert_eq!(s.choose(&c), Some("Beto"));
        assert_eq!((s.json()["participants"].clone(), s.json()["left"].clone()), (json!(1), json!(0)), "whoever won still took part");
        // Closed to explain the prize, and opened again for whoever was late.
        s.open("yo");
        assert!(s.join(&person(2, "Beto"), "yo"));
        s.close();
        assert!(!s.join(&person(3, "Caro"), "yo") && s.json()["participants"] == 1);
        assert_eq!(s.choose(&c), Some("Beto"));
        s.open_again();
        assert_eq!((s.json()["winner"].clone(), s.json()["winners"].clone()), (json!(""), json!(["Beto"])));
        assert!(s.join(&person(2, "Beto"), "yo") && s.join(&person(3, "Caro"), "yo"));
        assert_eq!((s.json()["participants"].clone(), s.choose(&c)), (json!(2), Some("Caro")), "nobody wins twice");
        assert_eq!((s.json()["winners"].clone(), s.choose(&c)), (json!(["Beto", "Caro"]), None));
        let mut none = Raffle::default();
        none.open_again();
        assert!(!none.join(&person(1, "Ana"), ""));
    }

    fn id(id: i64) -> Person {
        Person { id, ..Default::default() }
    }

    #[test]
    fn poll() {
        let mut e = Poll::default();
        assert!(!e.vote(&id(1), "1"));
        let options = || vec!["Sí".to_string(), "No".into(), "Quizá".into()];
        assert!(e.open("¿?", vec!["Sí".into(), " ".into()], None, 0).is_err() && e.open("¿?", options(), Some(0.0), 0).is_err());
        e.open("¿Seguimos?", options()[..2].into(), None, 0).unwrap();
        assert!(e.vote(&id(1), "1") && e.vote(&id(1), "NO") && e.vote(&id(2), "sí"));
        assert!(!e.vote(&id(3), "3") && !e.vote(&id(3), "0") && !e.vote(&id(3), "hola"));
        assert_eq!(e.json(0)["options"], json!([{"text": "Sí", "votes": 1}, {"text": "No", "votes": 1}]));
        assert_eq!((e.next(), e.step(u64::MAX)), (None, None), "until it is closed by hand");
        assert_eq!(e.close(), Some((None, 50)), "a tie");
        assert!(!e.vote(&id(4), "1"));
        assert_eq!(e.close(), None, "only once");
        // With a time.
        e.open("¿?", options(), Some(1.5), 10_000).unwrap();
        assert_eq!((e.next(), e.json(40_000)["t"].clone()), (Some(100_000), json!(60_000)));
        for (i, vote) in [(1, "1"), (2, "1"), (3, "2")] {
            assert!(e.vote(&id(i), vote));
        }
        assert_eq!((e.step(99_999), e.step(100_000), e.step(100_001)), (None, Some((Some("Sí".into()), 67)), None));
        assert!(e.json(100_000)["open"] == false && e.json(100_000)["t"].is_null() && e.next().is_none());
        // Without votes there is nothing to say, and an answer closes it too.
        e.open("¿?", options(), Some(1.0), 0).unwrap();
        assert_eq!(e.step(60_000), None);
        e.open("¿?", options(), Some(1.0), 0).unwrap();
        e.vote(&id(1), "2");
        assert!(e.answer(1).is_ok_and(|(answer, winners)| answer == "No" && winners.count() == 1));
        assert_eq!((e.next(), e.step(60_000), e.close()), (None, None, None), "it is not said twice");
    }

    #[test]
    fn a_live_that_an_older_version_saved() {
        let r: Raffle = serde_json::from_str(r#"{"word":"yo","open":false,"participants":{"2":["Beto","beto"]},"winner":"Ana","winner_nick":"Ana"}"#).unwrap();
        assert_eq!((r.json()["participants"].clone(), r.json()["winner"].clone()), (json!(1), json!("Ana")));
        let p: Poll = serde_json::from_str(r#"{"question":"¿?","options":["a","b"],"open":true,"votes":{"1":[0,"Ana"]},"right":null}"#).unwrap();
        assert!(p.next().is_none() && p.json(0)["options"][0]["votes"] == 1);
    }

    #[test]
    fn wheel() {
        let options = ["a", "b", "c"].map(String::from);
        let mut w = Wheel::default();
        w.spin("Ana", &[], 0);
        assert!(w.next().is_none() && w.json(0).is_null());
        w.spin("Ana", &options, 100);
        w.spin("Beto", &options, 200); // waits
        assert_eq!((w.next(), w.step(&options, 5_099)), (Some(5_100), None));
        let result = options[w.json(100)["result"].as_u64().unwrap() as usize].clone();
        assert_eq!((w.step(&options, 5_100), w.step(&options, 5_200), w.next()), (Some(("Ana".into(), result)), None, Some(11_100)));
        assert_eq!((w.step(&options, 11_100), w.json(11_100)["nick"].as_str()), (None, Some("Beto")));
        assert!(w.step(&options, 16_100).is_some_and(|(nick, _)| nick == "Beto"));
        w.step(&options, 30_000);
        assert!(w.next().is_none());
        // Every option can come out.
        let out: std::collections::HashSet<_> = (0..200).map(|_| random(3)).collect();
        assert_eq!(out.len(), 3);
    }

    #[test]
    fn duel() {
        let mut d = Duel::default();
        let pair = |a: &str, b: &str| [(a.to_string(), "Rose".to_string()), (b.to_string(), String::new())];
        assert!(d.open(pair("Rojo", "rojo "), 1.0, 0).is_err() && d.open(pair("Rojo", ""), 1.0, 0).is_err() && d.open(pair("Rojo", "Azul"), 0.0, 0).is_err());
        assert!(!d.join(1, "Rojo") && d.json(0).is_null());
        d.open(pair("Rojo", "Azul"), 1.0, 0).unwrap();
        assert!(d.join(1, " azul") && d.join(1, "rojo") && !d.join(2, "azul marino"));
        d.gift(1, 5, |g| g == "Rose"); // the gift decides over the team
        d.gift(1, 7, |_| false);
        d.gift(9, 100, |_| false); // no team
        let v = d.json(1_000);
        assert_eq!((&v["teams"][0]["total"], &v["teams"][1]["total"], &v["teams"][1]["members"], &v["t"]), (&json!(5), &json!(7), &json!(1), &json!(59_000)));
        assert_eq!(d.step(59_999), None);
        assert_eq!(d.step(60_000), Some(Some("Azul")));
        assert_eq!(d.step(60_001), None);
        d.gift(1, 100, |_| true);
        assert!(!d.join(1, "azul") && d.json(0)["teams"][1]["total"] == 7 && d.json(0)["t"].is_null());
        d.open(pair("Rojo", "Azul"), 1.0, 0).unwrap();
        d.finish_now(5);
        assert_eq!(d.step(5), Some(None));
    }

    #[test]
    fn auction() {
        let who = |id| Person { id, nick: format!("p{id}"), ..Default::default() };
        let mut a = Auction::default();
        let mut c = config::Config::default();
        a.gift(&who(1), 5, 0);
        assert!(a.open(" ", 1.0, 0).is_err() && a.open("x", f64::NAN, 0).is_err() && a.next().is_none());
        a.open("Un dibujo", 1.0, 0).unwrap();
        a.gift(&who(1), 10, 1_000);
        a.gift(&who(2), 9, 2_000);
        assert_eq!(a.next(), Some(60_000));
        a.gift(&who(2), 9, 59_000); // last second
        assert_eq!((a.next(), a.step(&c, 60_000)), (Some(69_000), None));
        assert_eq!(a.step(&c, 69_000), Some(("Un dibujo", Some(("p2", 18)))));
        assert_eq!(a.json(&config::Config::default(), 0)["top"][0]["nick"], "p2");
        // Whoever is blocked wins nothing.
        a.open("Otro", 1.0, 0).unwrap();
        a.gift(&who(1), 10, 0);
        a.gift(&who(2), 9, 0);
        c.ignored_users = vec!["p1".into()];
        assert_eq!(a.step(&c, 60_000), Some(("Otro", Some(("p2", 9)))));
        a.open("Nada", 1.0, 0).unwrap();
        assert_eq!(a.step(&c, 60_000), Some(("Nada", None)));
    }

    #[test]
    fn whoever_reaches_a_bid_first_keeps_it() {
        let who = |id, nick: &str| Person { id, nick: nick.into(), ..Default::default() };
        let (mut a, c) = (Auction::default(), config::Config::default());
        a.open("Un dibujo", 1.0, 0).unwrap();
        a.gift(&who(1, "Zoe"), 100, 0);
        a.gift(&who(2, "Ana"), 40, 1_000);
        a.gift(&who(2, "Ana"), 60, 2_000);
        assert_eq!(a.step(&c, 60_000), Some(("Un dibujo", Some(("Zoe", 100)))));
    }

    #[test]
    fn a_winner_whose_nick_is_repeated_can_be_told_apart() {
        let person = |id, username: &str| Person { id, nick: "Ana".into(), username: username.into(), ..Default::default() };
        let (mut s, c) = (Raffle::default(), config::Config::default());
        s.open("yo");
        assert!(s.join(&person(1, "ana_1"), "yo") && s.join(&person(2, "ana_2"), "yo"));
        let first = s.choose(&c).unwrap().to_string();
        assert!(["Ana (@ana_1)", "Ana (@ana_2)"].contains(&first.as_str()), "{first}");
        let second = s.choose(&c).unwrap().to_string();
        assert!(second.starts_with("Ana (@ana_") && second != first, "{second}");
    }

    #[test]
    fn there_is_room_for_many_but_not_for_everyone() {
        let mut r = Raffle::default();
        r.open("yo");
        let mut p = Poll::default();
        p.open("", vec!["a".into(), "b".into()], None, 0).unwrap();
        for id in 0..=MAX_PLAYERS as i64 {
            let who = Person { id, nick: "x".into(), ..Default::default() };
            assert!(r.join(&who, "yo") && p.vote(&who, "1"));
        }
        assert_eq!((r.participants.len(), p.votes.len()), (MAX_PLAYERS, MAX_PLAYERS));
        p.vote(&Person::default(), "2"); // whoever was already in can still change their mind
        assert_eq!(p.votes[&0].0, 1);
    }
}

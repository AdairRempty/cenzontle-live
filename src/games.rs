//! Games with the audience: a timer that grows, a raffle, a chat poll, a wheel, a duel and an auction.

use crate::ranking::Ranking;
use crate::tiktok::Person;
use crate::{config, notices};
use serde_json::{Value, json};
use std::collections::{HashMap, VecDeque};
use std::hash::{BuildHasher, Hasher, RandomState};

/// Countdown. The `now` times are milliseconds since the app opened.
#[derive(Default)]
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

    pub fn running(&self) -> bool {
        self.end.is_some()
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

#[derive(Default)]
pub struct Raffle {
    word: String,
    open: bool,
    /// The number, the nick and the handle.
    participants: HashMap<i64, (String, String)>,
    winner: String,
}

impl Raffle {
    pub fn open(&mut self, word: &str) {
        *self = Raffle { word: word.trim().to_lowercase(), open: true, ..Default::default() };
    }

    /// true if the message was an entry.
    pub fn join(&mut self, who: &Person, message: &str) -> bool {
        let expired = self.open && message.trim().to_lowercase() == self.word;
        if expired {
            self.participants.insert(who.id, (who.nick.clone(), who.username.clone()));
        }
        expired
    }

    /// Closes the entries and picks someone, who cannot come out again. Whoever was blocked after entering, never.
    pub fn choose(&mut self, c: &config::Config) -> Option<&str> {
        self.participants.retain(|id, (nick, username)| {
            let who = Person { id: *id, nick: nick.clone(), username: username.clone(), ..Default::default() };
            !notices::person_blocked(&who, c)
        });
        let id = *self.participants.keys().nth(random(self.participants.len()))?;
        self.open = false;
        self.winner = self.participants.remove(&id)?.0;
        Some(&self.winner)
    }

    pub fn json(&self) -> Value {
        json!({"word": self.word, "open": self.open, "participants": self.participants.len(), "winner": self.winner})
    }
}

#[derive(Default)]
pub struct Poll {
    question: String,
    options: Vec<String>,
    open: bool,
    /// One vote per person; voting again changes it.
    votes: HashMap<i64, usize>,
}

impl Poll {
    pub fn open(&mut self, question: &str, options: Vec<String>) -> Result<(), &'static str> {
        let options: Vec<_> = options.iter().map(|o| o.trim().to_string()).filter(|o| !o.is_empty()).take(9).collect();
        if options.len() < 2 {
            return Err("A poll needs at least two options.");
        }
        *self = Poll { question: question.trim().into(), options, open: true, votes: HashMap::new() };
        Ok(())
    }

    pub fn close(&mut self) {
        self.open = false;
    }

    pub fn remove(&mut self) {
        *self = Poll::default();
    }

    /// People vote with the number or the exact text. true if the message was a vote.
    pub fn vote(&mut self, id: i64, message: &str) -> bool {
        if !self.open {
            return false;
        }
        let m = message.trim().to_lowercase();
        let number = m.parse::<usize>().ok().filter(|n| (1..=self.options.len()).contains(n)).map(|n| n - 1);
        let Some(i) = number.or_else(|| self.options.iter().position(|o| o.to_lowercase() == m)) else { return false };
        self.votes.insert(id, i);
        true
    }

    pub fn json(&self) -> Value {
        let mut count = vec![0u32; self.options.len()];
        self.votes.values().for_each(|i| count[*i] += 1);
        let options: Vec<_> = self.options.iter().zip(count).map(|(o, n)| json!({"text": o, "votes": n})).collect();
        json!({"question": self.question, "open": self.open, "options": options})
    }
}

/// A random number below `n`. Every RandomState is born with random keys from the system.
fn random(n: usize) -> usize {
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

    pub fn spin(&mut self, nick: &str, options: &[String], now: u64) {
        if self.spin.is_some() {
            if self.waiting.len() < Self::MAX_WAITING {
                self.waiting.push_back(nick.into());
            }
        } else if !options.is_empty() {
            self.spins += 1;
            self.spin = Some(Spin { options: options.into(), result: random(options.len()), nick: nick.into(), from: now, announced: false });
        }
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

#[derive(Default)]
struct Team {
    name: String,
    /// Whoever sends this gift gives to this team, even without having joined it.
    gift: String,
    total: i64,
    members: usize,
}

/// Two teams: people join by typing the name of one, and what they send adds to it.
#[derive(Default)]
pub struct Duel {
    teams: [Team; 2],
    members: HashMap<i64, usize>,
    /// While it lasts.
    end: Option<u64>,
    exists: bool,
}

/// The longest a duel or an auction can be.
const MAX_MINUTES: f64 = 24.0 * 60.0;

fn duration(minutes: f64) -> Result<u64, &'static str> {
    if minutes > 0.0 && minutes <= MAX_MINUTES { Ok((minutes * 60_000.0) as u64) } else { Err("Set how many minutes it lasts.") }
}

impl Duel {
    const MAX_MEMBERS: usize = 50_000;

    /// `teams`: the name and the gift of each.
    pub fn open(&mut self, teams: [(String, String); 2], minutes: f64, now: u64) -> Result<(), &'static str> {
        let teams = teams.map(|(name, gift)| Team { name: name.trim().into(), gift: gift.trim().into(), ..Default::default() });
        if teams.iter().any(|t| t.name.is_empty()) || teams[0].name.to_lowercase() == teams[1].name.to_lowercase() {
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
        let m = message.trim().to_lowercase();
        let Some(i) = self.teams.iter().position(|t| t.name.to_lowercase() == m) else { return false };
        if self.members.len() < Self::MAX_MEMBERS && !self.members.contains_key(&id) {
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
#[derive(Default)]
pub struct Auction {
    item: String,
    given: Ranking,
    end: Option<u64>,
}

impl Auction {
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
        assert_eq!((t.remaining(1000), t.running()), (5_400_000, true));
        t.toggle(1000, 0);
        t.set(90.0, 1000); // and paused
        assert_eq!((t.remaining(9000), t.running()), (90_000, false));
        t.set(f64::NAN, 0);
        assert_eq!(t.remaining(0), 0);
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
    }

    #[test]
    fn poll() {
        let mut e = Poll::default();
        assert!(!e.vote(1, "1"));
        assert!(e.open("¿?", vec!["Sí".into(), " ".into()]).is_err());
        e.open("¿Seguimos?", vec!["Sí".into(), "No".into()]).unwrap();
        assert!(e.vote(1, "1") && e.vote(1, "NO") && e.vote(2, "sí"));
        assert!(!e.vote(3, "3") && !e.vote(3, "0") && !e.vote(3, "hola"));
        assert_eq!(e.json()["options"], json!([{"text": "Sí", "votes": 1}, {"text": "No", "votes": 1}]));
        e.close();
        assert!(!e.vote(4, "1"));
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
}

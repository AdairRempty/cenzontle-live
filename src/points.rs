//! Loyalty points: the audience earns them by taking part and spends them on the rules that cost points. They
//! are kept between lives in `points.json`, and only take memory while they are turned on.

use crate::config::Config;
use crate::tiktok::Person;
use crate::{config, notices, paths};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::cmp::Reverse;
use std::collections::HashMap;

/// When full, the half with the fewest is forgotten: in practice, those who passed by once.
const MAX_PEOPLE: usize = 10_000;
/// Chat gives points once in this time, so that flooding it is no use.
const BETWEEN_MESSAGES_MS: u64 = 60_000;
const SAVE_EVERY_MS: u64 = 60_000;

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
#[serde(default)]
pub struct Settings {
    pub enabled: bool,
    /// What they are called: "points", "coins"...
    pub name: String,
    /// What people type to know how many they have.
    pub command: String,
    /// Points each thing gives.
    pub per_message: f64,
    pub per_diamond: f64,
    pub per_follow: f64,
    pub per_share: f64,
    pub per_100_likes: f64,
    pub per_subscription: f64,
}

impl Default for Settings {
    fn default() -> Self {
        Settings {
            enabled: false,
            name: "points".into(),
            command: "!points".into(),
            per_message: 1.0,
            per_diamond: 1.0,
            per_follow: 10.0,
            per_share: 5.0,
            per_100_likes: 1.0,
            per_subscription: 100.0,
        }
    }
}

impl Settings {
    pub fn normalize(mut self, name: &str, command: &str) -> Self {
        self.name = self.name.trim().to_string();
        self.command = self.command.trim().to_lowercase();
        // Without them nobody could ask, or every message would be asking.
        for (field, factory) in [(&mut self.name, name), (&mut self.command, command)] {
            if field.is_empty() {
                *field = factory.into();
            }
        }
        for n in [&mut self.per_message, &mut self.per_diamond, &mut self.per_follow, &mut self.per_share, &mut self.per_100_likes, &mut self.per_subscription]
        {
            *n = if n.is_finite() { n.clamp(0.0, 1_000_000.0) } else { 0.0 };
        }
        self
    }
}

struct Account {
    nick: Box<str>,
    /// In hundredths: a single like is worth very little.
    total: i64,
    /// When a message last gave points.
    wrote: Option<u64>,
}

/// Empty until they are turned on.
#[derive(Default)]
pub struct Points {
    people: Option<HashMap<i64, Account>>,
    changed: bool,
    saved: u64,
}

fn path() -> std::path::PathBuf {
    paths::config().join("points.json")
}

impl Points {
    fn people(&mut self) -> &mut HashMap<i64, Account> {
        self.people.get_or_insert_with(|| {
            type Saved = Vec<(i64, Box<str>, i64)>;
            let saved = config::read(&path()).and_then(|d| Ok(d.map_or(Ok(vec![]), |d| serde_json::from_slice::<Saved>(&d))?));
            let saved = saved.unwrap_or_else(|e| {
                // The next save would erase everyone's.
                crate::console(&format!("* The points could not be read ({e}). {}", config::set_aside(&path())));
                vec![]
            });
            saved.into_iter().map(|(id, nick, total)| (id, Account { nick, total, wrote: None })).collect()
        })
    }

    /// `points` can be a fraction. Tests, which come without a person number, earn nothing.
    pub fn has(&mut self, id: i64) -> bool {
        self.people().contains_key(&id)
    }

    pub fn give(&mut self, id: i64, nick: &str, points: f64) {
        let hundredths = (points * 100.0).round() as i64;
        if id == 0 || hundredths == 0 {
            return;
        }
        let people = self.people();
        if people.len() >= MAX_PEOPLE && !people.contains_key(&id) {
            let mut totals: Vec<_> = people.values().map(|a| a.total).collect();
            let half = totals.len() / 2;
            let middle = *totals.select_nth_unstable(half).1;
            people.retain(|_, a| a.total > middle);
            people.shrink_to_fit();
        }
        let a = people.entry(id).or_insert_with(|| Account { nick: nick.into(), total: 0, wrote: None });
        a.total = a.total.saturating_add(hundredths).max(0);
        if *a.nick != *nick && !nick.is_empty() {
            a.nick = nick.into();
        }
        self.changed = true;
    }

    /// Those of a chat message, if enough time has passed since the last one that gave some.
    pub fn wrote(&mut self, id: i64, nick: &str, points: f64, now: u64) {
        if points > 0.0 && self.people().get(&id).and_then(|a| a.wrote).is_none_or(|t| now - t >= BETWEEN_MESSAGES_MS) {
            self.give(id, nick, points);
            if let Some(a) = self.people().get_mut(&id) {
                a.wrote = Some(now);
            }
        }
    }

    pub fn of(&mut self, id: i64) -> i64 {
        self.people().get(&id).map_or(0, |a| a.total / 100)
    }

    /// Err: how many are missing. Nothing is charged then.
    pub fn pay(&mut self, id: i64, cost: u32) -> Result<(), i64> {
        let cost = i64::from(cost) * 100;
        match self.people().get_mut(&id) {
            Some(a) if a.total >= cost => a.total -= cost,
            a => return Err((cost - a.map_or(0, |a| a.total) + 99) / 100),
        }
        self.changed = true;
        Ok(())
    }

    /// Whoever has the most first; `search`, part of the name.
    pub fn list(&mut self, search: &str, how_many: usize) -> Value {
        let search = search.trim().to_lowercase();
        let mut found: Vec<_> = self.people().iter().filter(|(_, a)| search.is_empty() || a.nick.to_lowercase().contains(&search)).collect();
        let order = |(id, a): &(&i64, &Account)| (Reverse(a.total), **id);
        // The overlay asks more than once per second: only those who are shown are worth sorting, not everyone.
        if how_many < found.len() {
            found.select_nth_unstable_by_key(how_many, order);
            found.truncate(how_many);
        }
        found.sort_unstable_by_key(order);
        // As text: the number does not fit in JavaScript's.
        found.iter().map(|(id, a)| json!({"id": id.to_string(), "nick": a.nick, "value": a.total / 100})).collect()
    }

    /// For the overlay: without the blocked ones.
    pub fn on_screen(&mut self, c: &Config) -> Value {
        let list = self.list("", 50);
        let visible = |p: &&Value| {
            let id = p["id"].as_str().and_then(|i| i.parse().ok()).unwrap_or_default();
            !notices::person_blocked(&Person { id, nick: p["nick"].as_str().unwrap_or_default().into(), ..Default::default() }, c)
        };
        list.as_array().into_iter().flatten().filter(visible).take(5).cloned().collect()
    }

    pub fn forget_everyone(&mut self) {
        self.people = Some(HashMap::new());
        self.changed = true;
        self.saved = 0;
    }

    /// What has to be written now. When turned off, also gives back the memory.
    pub fn pending(&mut self, enabled: bool, now: u64) -> Option<Vec<u8>> {
        let due = self.changed && (!enabled || self.saved == 0 || now - self.saved >= SAVE_EVERY_MS);
        let data = due.then(|| {
            (self.changed, self.saved) = (false, now.max(1));
            serde_json::to_vec(&self.people().iter().map(|(id, a)| (id, &a.nick, a.total)).collect::<Vec<_>>()).unwrap_or_default()
        });
        if !enabled {
            self.people = None;
        }
        data
    }
}

pub fn save(data: &[u8]) -> std::io::Result<()> {
    config::write(&path(), data)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn empty() -> Points {
        Points { people: Some(HashMap::new()), ..Default::default() }
    }

    #[test]
    fn earn_and_spend() {
        let mut p = empty();
        p.give(1, "Ana", 0.5);
        assert_eq!((p.of(1), p.pay(1, 1)), (0, Err(1)));
        p.give(1, "Ana B", 9.75);
        assert_eq!((p.of(1), p.pay(1, 11), p.pay(1, 10), p.of(1), p.pay(2, 5)), (10, Err(1), Ok(()), 0, Err(5)));
        p.give(1, "", -500.0); // it never goes below zero, and keeps the name
        p.give(0, "Test", 100.0);
        p.give(3, "Caro", 7.0);
        assert_eq!(p.list("", 9), json!([{"id": "3", "nick": "Caro", "value": 7}, {"id": "1", "nick": "Ana B", "value": 0}]));
        assert_eq!(p.list(" ANA", 9).as_array().unwrap().len(), 1);
    }

    #[test]
    fn a_short_list_is_the_start_of_the_whole_one() {
        let mut p = empty();
        // Many ties: then the number decides.
        (1..=500).for_each(|i| p.give(i, "x", (i * 37 % 60) as f64));
        let everyone = p.list("", usize::MAX);
        for n in [0, 1, 5, 499, 500, 501] {
            assert_eq!(p.list("", n).as_array().unwrap()[..], everyone.as_array().unwrap()[..n.min(p.people().len())], "{n}");
        }
    }

    #[test]
    fn flooding_the_chat_is_no_use() {
        let mut p = empty();
        for t in [0, 10, 59_999, 60_000, 60_001] {
            p.wrote(1, "Ana", 1.0, t);
        }
        assert_eq!(p.of(1), 2);
    }

    #[test]
    fn it_does_not_grow_without_limit() {
        let mut p = empty();
        for i in 1..=3 * MAX_PEOPLE as i64 {
            p.give(i, "x", if i <= 100 { 1e6 } else { (i % 50) as f64 + 1.0 });
        }
        assert!(p.people().len() <= MAX_PEOPLE && (1..=100).all(|i| p.people().contains_key(&i)));
        p.give(1, "x", f64::MAX);
        assert!(p.of(1) > 0);
    }

    #[test]
    fn saved_now_and_then() {
        let mut p = empty();
        assert!(p.pending(true, 5).is_none());
        p.give(7, "Ana", 3.0);
        assert_eq!(p.pending(true, 5).unwrap(), br#"[[7,"Ana",300]]"#);
        p.give(7, "Ana", 1.0);
        assert!(p.pending(true, 30_000).is_none() && p.pending(true, 60_005).is_some());
        p.give(7, "Ana", 1.0);
        assert!(p.pending(false, 60_006).is_some() && p.people.is_none());
    }
}

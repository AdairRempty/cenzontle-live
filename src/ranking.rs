//! Who has given the most diamonds or likes. Hundreds of thousands of people go through a huge live: only the
//! total of each one is kept, and who they are only for those in the lead.

use crate::config::Config;
use crate::notices;
use crate::tiktok::Person;
use serde::{Deserialize, Serialize, Serializer};
use serde_json::{Value, json};
use std::collections::HashMap;

const MAX_TOP: usize = 5;
/// What fits in a 2 MB table without it having to grow.
const MAX_PEOPLE: usize = 114_688;

#[derive(Serialize, Deserialize)]
struct Rank {
    who: Person,
    total: i64,
}

/// How many are kept in case the app is opened again in the middle of the live.
const MAX_SAVED: usize = 2_000;

/// Only those who gave the most: in a huge live, all of them would be several MB every minute.
fn the_most<S: Serializer>(totals: &HashMap<i64, i64>, s: S) -> Result<S::Ok, S::Error> {
    let mut all: Vec<_> = totals.iter().collect();
    if all.len() > MAX_SAVED {
        all.select_nth_unstable_by_key(MAX_SAVED, |(_, total)| std::cmp::Reverse(**total));
        all.truncate(MAX_SAVED);
    }
    s.collect_map(all)
}

#[derive(Default, Serialize, Deserialize)]
pub struct Ranking {
    #[serde(serialize_with = "the_most")]
    totals: HashMap<i64, i64>,
    /// From most to least. Totals only go up, so checking when adding is enough.
    top: Vec<Rank>,
}

impl Ranking {
    pub fn add_up(&mut self, who: &Person, count: i64) {
        if count <= 0 {
            return;
        }
        let id = who.id;
        if self.totals.len() == MAX_PEOPLE && !self.totals.contains_key(&id) {
            self.forget();
        }
        let total = self.totals.entry(id).or_default();
        *total = total.saturating_add(count);
        let total = *total;

        if let Some(p) = self.top.iter_mut().find(|p| p.who.id == id) {
            p.total = total;
            // The nick changes, and the photo's address expires.
            if p.who != *who {
                p.who.clone_from(who);
            }
        } else if self.top.len() < MAX_TOP || self.top.last().is_some_and(|u| u.total < total) {
            self.top.push(Rank { who: who.clone(), total });
        } else {
            return;
        }
        // On a tie, whoever got there first stays ahead: an auction is decided by it.
        self.top.sort_by_key(|p| std::cmp::Reverse(p.total));
        self.top.truncate(MAX_TOP);
    }

    /// Makes room by forgetting the half that gave the least: in practice, those who left a few likes and went
    /// away. Whoever comes back starts from zero, so a total is never too high, and too low only by those few.
    /// The leaders are never forgotten.
    fn forget(&mut self) {
        let mut totals: Vec<_> = self.totals.values().copied().collect();
        let half = totals.len() / 2;
        let min = *totals.select_nth_unstable(half).1;
        self.totals.retain(|id, total| *total > min || self.top.iter().any(|p| p.who.id == *id));
        // Rebuilds the table: the holes left by `retain` would make it grow to double.
        self.totals.shrink_to_fit();
    }

    pub fn of(&self, id: i64) -> i64 {
        self.totals.get(&id).copied().unwrap_or_default()
    }

    pub fn has(&self, id: i64) -> bool {
        self.totals.contains_key(&id)
    }

    /// Who is in the lead and with how much, leaving out the blocked ones.
    pub fn first(&self, c: &Config) -> Option<(&str, i64)> {
        self.top.iter().find(|p| !notices::person_blocked(&p.who, c)).map(|p| (p.who.nick.as_str(), p.total))
    }

    /// The nicks of the three that gave the most, without the blocked ones.
    pub fn leaders(&self, c: &Config) -> Vec<String> {
        self.top.iter().filter(|p| !notices::person_blocked(&p.who, c)).take(3).map(|p| p.who.nick.clone()).collect()
    }

    pub fn json(&self) -> Value {
        self.top.iter().map(|p| json!({"nick": p.who.nick, "value": p.total})).collect()
    }

    /// For the overlays: without the blocked ones and, if wanted, with a photo.
    pub fn on_screen(&self, c: &Config) -> Value {
        let visible = self.top.iter().filter(|p| !notices::person_blocked(&p.who, c));
        let photo = |p: &Rank| if c.photos { p.who.photo.clone() } else { String::new() };
        visible.map(|p| json!({"nick": p.who.nick, "value": p.total, "photo": photo(p)})).collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn q(id: i64, nick: String) -> Person {
        Person { id, nick, ..Default::default() }
    }

    #[test]
    fn same_as_sorting_everyone() {
        let mut r = Ranking::default();
        // The total of each one and when they reached it.
        let mut everyone = HashMap::<i64, (i64, usize)>::new();
        // Shuffled numbers, but always the same ones.
        let mut n = 1u64;
        for turn in 0..5000 {
            n = n.wrapping_mul(6_364_136_223_846_793_005).wrapping_add(1_442_695_040_888_963_407);
            let (id, count) = ((n >> 40) as i64 % 60, (n >> 50) as i64 % 9);
            r.add_up(&q(id, format!("u{id}")), count);
            if count > 0 {
                let e = everyone.entry(id).or_default();
                *e = (e.0 + count, turn);
            }
            let mut sorted: Vec<_> = everyone.iter().map(|(id, (t, turn))| (-t, *turn, *id)).collect();
            sorted.sort_unstable();
            let expected: Vec<_> = sorted.iter().take(MAX_TOP).map(|(t, _, id)| json!({"nick": format!("u{id}"), "value": -t})).collect();
            assert_eq!(r.json(), json!(expected));
        }
    }

    #[test]
    fn a_million_people_do_not_fill_the_memory() {
        let mut r = Ranking::default();
        for i in 0..1_000_000 {
            r.add_up(&q(i, "de paso".into()), 1 + i % 15);
            // Seven regulars among the crowd: the top five must come out exact.
            if i % 100 == 0 {
                let faithful = i / 100 % 7;
                r.add_up(&q(-1 - faithful, format!("fiel {faithful}")), 20 + faithful);
            }
        }
        assert!(r.totals.capacity() <= MAX_PEOPLE);
        let times = |faithful: i64| (10_000 - faithful + 6) / 7;
        let expected: Vec<_> = (2..7).rev().map(|f| json!({"nick": format!("fiel {f}"), "value": times(f) * (20 + f)})).collect();
        assert_eq!(r.json(), json!(expected));
    }

    #[test]
    fn never_forgets_the_leaders_even_if_all_tie() {
        let mut r = Ranking::default();
        (0..MAX_PEOPLE as i64 + 1).for_each(|i| r.add_up(&q(i, format!("{i:09}")), 1));
        assert!(r.totals.len() < 10);
        r.add_up(&q(0, "000000000".into()), 1);
        assert_eq!(r.json()[0], json!({"nick": "000000000", "value": 2}));
    }
}

//! A marble race: whoever types the word gets one. The result is drawn when it starts, and the overlay only shows it.

use crate::config::Config;
use crate::games::{random, same};
use crate::notices;
use crate::tiktok::Person;
use serde_json::{Value, json};

/// More would not be told apart on a phone.
const MAX_RUNNERS: usize = 30;
/// What the race lasts. The overlay takes the same: see `race` in effects.js.
const RACE_MS: u64 = 15_000;

#[derive(Default)]
pub struct Race {
    word: String,
    runners: Vec<Person>,
    /// Since when they are running, and in what order they arrive.
    start: Option<(u64, Vec<usize>)>,
    announced: bool,
}

impl Race {
    pub fn open(&mut self, word: &str) -> Result<(), &'static str> {
        let word = word.trim();
        if word.is_empty() {
            return Err("Type the word to enter.");
        }
        *self = Race { word: word.into(), ..Default::default() };
        Ok(())
    }

    /// true if the message was to enter. Those of the tests have no number, only a nick. The first ones do; the others will have to wait for the next one.
    pub fn join(&mut self, who: &Person, message: &str) -> bool {
        if self.word.is_empty() || self.start.is_some() || !same(message, &self.word) {
            return false;
        }
        if self.runners.len() < MAX_RUNNERS && !self.runners.iter().any(|r| r.id == who.id && (who.id != 0 || r.nick == who.nick)) {
            self.runners.push(who.clone());
        }
        true
    }

    /// Whoever was blocked after entering does not run.
    pub fn start(&mut self, c: &Config, now: u64) -> Result<(), &'static str> {
        if self.start.is_some() {
            return Ok(());
        }
        self.runners.retain(|r| !notices::person_blocked(r, c));
        if self.runners.len() < 2 {
            return Err("At least two people have to be in the race.");
        }
        let mut order: Vec<usize> = (0..self.runners.len()).collect();
        (1..order.len()).rev().for_each(|i| order.swap(i, random(i + 1)));
        self.start = Some((now, order));
        Ok(())
    }

    /// The winner, only once, when they arrive.
    pub fn step(&mut self, now: u64) -> Option<Person> {
        let (start, order) = self.start.as_ref()?;
        if self.announced || now < start + RACE_MS {
            return None;
        }
        self.announced = true;
        self.runners.get(order[0]).cloned()
    }

    pub fn next(&self) -> Option<u64> {
        self.start.as_ref().filter(|_| !self.announced).map(|(start, _)| start + RACE_MS)
    }

    /// null if there is none.
    pub fn json(&self, photos: bool, now: u64) -> Value {
        if self.word.is_empty() {
            return Value::Null;
        }
        let runners: Vec<_> = self.runners.iter().map(|r| json!({"nick": r.nick, "photo": if photos { r.photo.as_str() } else { "" }})).collect();
        let (order, t) = self.start.as_ref().map_or((None, 0), |(start, order)| (Some(order), now - start));
        json!({"word": self.word, "open": self.start.is_none(), "runners": runners, "order": order, "t": t, "finished": self.announced})
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn person(id: i64) -> Person {
        Person { id, nick: format!("u{id}"), ..Default::default() }
    }

    #[test]
    fn a_whole_race() {
        let (mut r, c) = (Race::default(), Config::default());
        assert!(!r.join(&person(1), "go") && r.json(true, 0).is_null() && r.open(" ").is_err());
        r.open("¡Voy!").unwrap();
        assert!(r.join(&person(1), "¡voy!") && r.join(&person(1), "¡voy!") && !r.join(&person(2), "hola"));
        assert_eq!(r.start(&c, 0), Err("At least two people have to be in the race."));
        (2..=99).for_each(|id| assert!(r.join(&person(id), "¡VOY!")));
        assert_eq!(r.runners.len(), MAX_RUNNERS);
        r.start(&c, 100).unwrap();
        r.start(&c, 5_000).unwrap(); // pressed twice: it does not start over
        assert!(!r.join(&person(100), "¡voy!"), "already running");
        let shown = r.json(false, 1_100);
        let mut order: Vec<_> = shown["order"].as_array().unwrap().iter().map(|n| n.as_u64().unwrap()).collect();
        let first = order[0] as usize;
        order.sort_unstable();
        assert_eq!((&shown["t"], order), (&json!(1_000), (0..MAX_RUNNERS as u64).collect()));
        assert_eq!((r.next(), r.step(100 + RACE_MS - 1)), (Some(100 + RACE_MS), None));
        assert_eq!(r.step(100 + RACE_MS).unwrap().nick, r.runners[first].nick);
        assert_eq!((r.step(100 + RACE_MS + 1), r.next(), r.json(false, 99_999)["finished"].clone()), (None, None, json!(true)));
    }

    #[test]
    fn anyone_can_win() {
        let (c, mut won) = (Config::default(), [0; 3]);
        for _ in 0..300 {
            let mut r = Race::default();
            r.open("a").unwrap();
            (1..=3).for_each(|id| _ = r.join(&person(id), "a"));
            r.start(&c, 0).unwrap();
            won[r.step(RACE_MS).unwrap().id as usize - 1] += 1;
        }
        assert!(won.iter().all(|n| (50..=150).contains(n)), "{won:?}");
    }
}

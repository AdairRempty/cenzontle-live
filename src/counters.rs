//! Things counted by hand or by a rule: deaths, wins, push-ups. They stay between lives, with the settings.

use crate::text::without_accents;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

/// More would not fit in the overlay.
pub const MAX_COUNTERS: usize = 10;
const MAX_NAME: usize = 40;
/// It has to fit on screen.
const MAX_VALUE: i64 = 9_999_999;

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Default)]
#[serde(default)]
pub struct Counter {
    pub name: String,
    pub value: i64,
}

/// What to do with one.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Change {
    Add(i64),
    Set(i64),
}

impl Counter {
    pub fn apply(&mut self, change: Change) {
        self.value = match change {
            Change::Add(n) => self.value.saturating_add(n),
            Change::Set(n) => n,
        }
        .clamp(-MAX_VALUE, MAX_VALUE);
    }
}

/// How it is typed in the chat: "Muertes del día" is "muertesdeldia".
fn typed(name: &str) -> String {
    without_accents(name).chars().filter(|c| c.is_alphanumeric()).collect()
}

/// Two that are typed the same would be mixed up.
pub fn normalize(list: &mut Vec<Counter>) {
    for c in list.iter_mut() {
        c.name = c.name.trim().chars().take(MAX_NAME).collect();
        c.apply(Change::Add(0));
    }
    let mut seen = Vec::new();
    list.retain(|c| {
        let name = typed(&c.name);
        !name.is_empty() && !seen.contains(&name) && {
            seen.push(name);
            true
        }
    });
    list.truncate(MAX_COUNTERS);
}

/// Adds one, at the end or where it was. false if there is already one that is typed the same, or too many.
pub fn add(list: &mut Vec<Counter>, new: Counter, at: Option<usize>) -> bool {
    let before = list.len();
    if before >= MAX_COUNTERS || find(list, &new.name).is_some() {
        return false;
    }
    list.insert(at.unwrap_or(before).min(before), new);
    normalize(list);
    list.len() > before
}

pub fn find<'a>(list: &'a mut [Counter], name: &str) -> Option<&'a mut Counter> {
    let name = typed(name);
    list.iter_mut().find(|c| typed(&c.name) == name)
}

/// What a moderator types: "!deaths" adds one, "!deaths -" takes one away and "!deaths 5" leaves it at 5.
/// Returns the counter it is about, as typed.
pub fn command(message: &str) -> Option<(&str, Change)> {
    let mut words = message.split_whitespace();
    let name = words.next()?.strip_prefix('!')?;
    let change = match words.next() {
        None | Some("+") => Change::Add(1),
        Some("-") => Change::Add(-1),
        Some(n) if n.starts_with(['+', '-']) => Change::Add(n.parse().ok()?),
        Some(n) => Change::Set(n.parse().ok()?),
    };
    words.next().is_none().then_some((name, change))
}

pub fn json(list: &[Counter]) -> Value {
    list.iter().map(|c| json!({"name": c.name, "value": c.value})).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn typed_in_the_chat() {
        for (message, expected) in [
            ("!muertes", Some(("muertes", Change::Add(1)))),
            (" !Muertes  - ", Some(("Muertes", Change::Add(-1)))),
            ("!muertes +3", Some(("muertes", Change::Add(3)))),
            ("!muertes -3", Some(("muertes", Change::Add(-3)))),
            ("!muertes 12", Some(("muertes", Change::Set(12)))),
            ("!muertes por favor", None),
            ("!muertes 1 2", None),
            ("muertes", None),
        ] {
            assert_eq!(command(message), expected, "{message}");
        }
    }

    #[test]
    fn names_and_limits() {
        let one = |name: &str, value| Counter { name: name.into(), value };
        let mut list = vec![one(" Muertes del Día ", i64::MAX), one("muertes DEL dia", 1), one("💀", 1), one("", 1)];
        list.extend((0..20).map(|i| one(&format!("c{i}"), i)));
        normalize(&mut list);
        assert_eq!((list.len(), list[0].name.as_str(), list[0].value), (MAX_COUNTERS, "Muertes del Día", MAX_VALUE));
        assert!(!add(&mut list, one("Otro", 0), None), "it is full");
        // One that was deleted goes back where it was, with what it had.
        let third = list.remove(2);
        assert!(!add(&mut list, one("muertesdeldia", 0), Some(0)) && !add(&mut list, one("💀", 0), None));
        assert!(add(&mut list, third, Some(2)));
        assert_eq!((list[2].name.as_str(), list[2].value, list.len()), ("c1", 1, MAX_COUNTERS));
        list.truncate(1);
        assert!(add(&mut list, one("Al final", 3), Some(99)) && list[1].value == 3);
        list.truncate(1);
        find(&mut list, "MuertesDelDia").unwrap().apply(Change::Add(i64::MAX));
        assert_eq!(list[0].value, MAX_VALUE);
        assert!(find(&mut list, "").is_none() && find(&mut list, "vidas").is_none());
    }
}

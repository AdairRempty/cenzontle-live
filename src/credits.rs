//! The credits at the end of the live: who gave, followed, shared, subscribed and moderated, going up like those of a film.
//! Only names are kept, and no more than fit in a goodbye.

use crate::config::Config;
use crate::notices;
use crate::tiktok::{Kind, Person};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

/// Of each part. With more, nobody could read them.
const MAX_PEOPLE: usize = 100;
/// Until the first name is seen, and what the goodbye stays.
const AROUND_MS: u64 = 9_000;
const PER_PART_MS: u64 = 1_500;
const PER_NAME_MS: u64 = 450;
const MAX_MS: u64 = 120_000;

/// The parts, in the order they come out. Their titles are in the languages, with "credits_" in front.
const PARTS: [&str; 5] = ["gifts", "subscriptions", "follows", "shares", "moderators"];

/// Who did something in the live. It is kept with its stats.
#[derive(Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Cast([Vec<Name>; PARTS.len()]);

#[derive(Serialize, Deserialize)]
struct Name {
    who: Person,
    /// Diamonds. Nothing in the other parts.
    given: i64,
}

impl Cast {
    /// `given`: the diamonds that person has given in the whole live.
    pub fn add(&mut self, who: &Person, kind: &Kind, given: i64) {
        let part = match kind {
            Kind::Gift { .. } => 0,
            Kind::Subscription(_) => 1,
            Kind::Follow => 2,
            Kind::Share => 3,
            Kind::Chat(_) if who.roles.moderator && !who.roles.host => 4,
            _ => return,
        };
        let names = &mut self.0[part];
        // Without a number, only the name tells them apart.
        let same = |n: &Name| if who.id == 0 { n.who.id == 0 && n.who.nick == who.nick } else { n.who.id == who.id };
        if let Some(n) = names.iter_mut().find(|n| same(n)) {
            n.given = given;
            return;
        }
        if names.len() == MAX_PEOPLE {
            // Whoever gave the least leaves their place. In the other parts, the first ones stay.
            let Some(least) = (0..names.len()).min_by_key(|i| names[*i].given).filter(|i| names[*i].given < given) else { return };
            names.swap_remove(least);
        }
        // The photo is not shown, and it is most of what a person takes.
        names.push(Name { who: Person { photo: String::new(), ..who.clone() }, given });
    }

    pub fn parts(&self, c: &Config) -> Vec<(&'static str, Vec<String>)> {
        let names = |all: &Vec<Name>| {
            let mut seen: Vec<_> = all.iter().filter(|n| !notices::person_blocked(&n.who, c)).collect();
            seen.sort_by_key(|n| std::cmp::Reverse(n.given));
            seen.into_iter().map(|n| n.who.nick.clone()).collect::<Vec<_>>()
        };
        PARTS.into_iter().zip(self.0.iter().map(names)).filter(|(_, n)| !n.is_empty()).collect()
    }
}

/// What is going up now.
#[derive(Default)]
pub struct Credits(Option<Roll>);

struct Roll {
    from: u64,
    lasts: u64,
    message: String,
    parts: Vec<(&'static str, Vec<String>)>,
}

impl Credits {
    /// With what there is at this moment: a name that arrived halfway would push the others. `live`: without one, and with nobody
    /// yet, it is somebody seeing how they look.
    pub fn start(&mut self, cast: &Cast, c: &Config, live: bool, now: u64) {
        let mut parts = cast.parts(c);
        if parts.is_empty() && !live {
            parts = PARTS.map(|p| (p, (1..=3).map(|n| format!("Test {n}")).collect())).into();
        }
        let names: usize = parts.iter().map(|(_, n)| n.len()).sum();
        let lasts = (AROUND_MS + parts.len() as u64 * PER_PART_MS + names as u64 * PER_NAME_MS).min(MAX_MS);
        self.0 = Some(Roll { from: now, lasts, message: c.credits.message.clone(), parts });
    }

    pub fn stop(&mut self) {
        self.0 = None;
    }

    pub fn running(&self) -> bool {
        self.0.is_some()
    }

    /// They leave by themselves when they end.
    pub fn step(&mut self, now: u64) {
        if self.next().is_some_and(|end| end <= now) {
            self.stop();
        }
    }

    pub fn next(&self) -> Option<u64> {
        self.0.as_ref().map(|r| r.from + r.lasts)
    }

    pub fn json(&self, now: u64) -> Value {
        let Some(r) = &self.0 else { return Value::Null };
        let parts: Vec<_> = r.parts.iter().map(|(what, names)| json!({"what": what, "names": names})).collect();
        json!({"n": r.from, "t": now - r.from, "lasts": r.lasts, "message": r.message, "parts": parts})
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::tiktok::Roles;

    fn who(id: i64) -> Person {
        Person { id, nick: format!("u{id}"), username: format!("user{id}"), photo: "https://x".into(), ..Default::default() }
    }

    fn gift() -> Kind {
        Kind::Gift { gift: 1, name: "Rose".into(), count: 1, diamonds: 1, image: String::new() }
    }

    #[test]
    fn each_one_in_their_part_and_once() {
        let (mut cast, c) = (Cast::default(), Config::default());
        for (id, kind, given) in [(1, gift(), 1), (2, gift(), 50), (1, gift(), 2), (3, Kind::Follow, 0), (3, Kind::Share, 0), (3, Kind::Share, 0)] {
            cast.add(&who(id), &kind, given);
        }
        cast.add(&who(4), &Kind::Chat("hi".into()), 0);
        cast.add(&Person { roles: Roles { moderator: true, ..Default::default() }, ..who(5) }, &Kind::Chat("hi".into()), 0);
        let mine = Roles { moderator: true, host: true, ..Default::default() };
        cast.add(&Person { roles: mine, ..who(6) }, &Kind::Chat("hi".into()), 0);
        let names = |l: &[&str]| l.iter().map(|n| n.to_string()).collect::<Vec<_>>();
        let expected = vec![("gifts", names(&["u2", "u1"])), ("follows", names(&["u3"])), ("shares", names(&["u3"])), ("moderators", names(&["u5"]))];
        assert_eq!(cast.parts(&c), expected);
        // The blocked ones are never thanked, whenever they were blocked.
        let c = Config { ignored_users: vec!["@user2".into(), "user3".into()], ..c };
        assert_eq!(cast.parts(&c), vec![("gifts", names(&["u1"])), ("moderators", names(&["u5"]))]);
        // They are still there after opening the app again.
        let copy: Cast = serde_json::from_str(&serde_json::to_string(&cast).unwrap()).unwrap();
        assert_eq!(copy.parts(&c), cast.parts(&c));
        assert!(cast.0.iter().flatten().all(|n| n.who.photo.is_empty()));
    }

    #[test]
    fn in_a_huge_live_those_who_gave_the_most_stay() {
        let mut cast = Cast::default();
        for id in 1..=1000 {
            cast.add(&who(id), &gift(), id);
            cast.add(&who(id), &Kind::Follow, 0);
        }
        let parts = cast.parts(&Config::default());
        assert_eq!((parts[0].1.len(), parts[0].1[0].as_str(), parts[0].1[99].as_str()), (100, "u1000", "u901"));
        assert_eq!((parts[1].1.len(), parts[1].1[0].as_str()), (100, "u1"));
    }

    #[test]
    fn they_leave_when_they_end() {
        let (mut credits, c) = (Credits::default(), Config::default());
        let mut cast = Cast::default();
        assert_eq!((credits.next(), credits.json(0)), (None, Value::Null));
        credits.start(&cast, &c, true, 1_000);
        assert_eq!((credits.next(), credits.json(3_000)["t"].as_u64()), (Some(1_000 + AROUND_MS), Some(2_000)));
        credits.step(5_000);
        assert!(credits.running());
        credits.step(1_000 + AROUND_MS);
        assert!(!credits.running());
        // To see how they look before a live.
        credits.start(&cast, &c, false, 0);
        assert_eq!(credits.json(0)["parts"].as_array().map(Vec::len), Some(PARTS.len()));
        (1..=1000).for_each(|id| cast.add(&who(id), &gift(), id));
        (1..=1000).for_each(|id| cast.add(&who(id), &Kind::Follow, 0));
        (1..=1000).for_each(|id| cast.add(&who(id), &Kind::Share, 0));
        credits.start(&cast, &c, true, 0);
        assert_eq!(credits.next(), Some(MAX_MS));
    }
}

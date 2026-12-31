//! Loyalty points: the audience earns them by taking part and spends them on the rules that cost points. They
//! are kept between lives in `points.json`, and only take memory while they are turned on.

use crate::config::Config;
use crate::languages::Factory;
use crate::tiktok::Person;
use crate::{config, notices, paths, text};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::cmp::Reverse;
use std::collections::{HashMap, HashSet};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};

/// When full, the half with the fewest is forgotten: in practice, those who passed by once. With the same points, those who
/// have not written since the app was opened.
const MAX_PEOPLE: usize = 10_000;
/// Chat gives points once in this time, so that flooding it is no use.
const BETWEEN_MESSAGES_MS: u64 = 60_000;
const SAVE_EVERY_MS: u64 = 60_000;
/// Asking for the same thing over and over is answered once in this time, or it would fill the chat.
const BETWEEN_ANSWERS_MS: u64 = 10_000;

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
#[serde(default)]
pub struct Settings {
    pub enabled: bool,
    /// What they are called: "points", "coins"...
    pub name: String,
    /// The same for a single one. Without it, whoever had their settings from before would get the English one.
    #[serde(default)]
    pub one: String,
    /// What people type to know how many they have.
    pub command: String,
    /// The commands that came in 1.2.4: empty in older settings, they take the ones of the language.
    #[serde(default)]
    pub top_command: String,
    #[serde(default)]
    pub shop_command: String,
    #[serde(default)]
    pub give_command: String,
    /// People can give theirs to each other.
    pub give: bool,
    /// The answers also show in the overlay of the alerts.
    pub on_screen: bool,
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
            one: "point".into(),
            command: "!points".into(),
            top_command: "!top".into(),
            shop_command: "!shop".into(),
            give_command: "!give".into(),
            give: true,
            on_screen: true,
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
    /// `factory`: that of the language.
    pub fn normalize(mut self, factory: &Factory) -> Self {
        let (name, one) = (&factory.points, &factory.point);
        self.name = self.name.trim().to_string();
        self.one = self.one.trim().to_string();
        if self.name.is_empty() {
            self.name = name.clone();
        }
        // Without them nobody could ask, or every message would be asking.
        for (command, factory) in [
            (&mut self.command, &factory.points_command),
            (&mut self.top_command, &factory.top_command),
            (&mut self.shop_command, &factory.shop_command),
            (&mut self.give_command, &factory.give_command),
        ] {
            *command = command.trim().to_lowercase();
            if command.is_empty() {
                *command = factory.clone();
            }
        }
        // To give, there is always something after it: it can be the same as another.
        notices::set_apart(&mut [
            (&mut self.command, &factory.points_command),
            (&mut self.top_command, &factory.top_command),
            (&mut self.shop_command, &factory.shop_command),
        ]);
        // Whoever only changed the name to "coins" does not want "1 point".
        if self.name == *name && self.one.is_empty() {
            self.one = one.clone();
        } else if self.name != *name && (self.one.is_empty() || self.one == *one) {
            self.one = without_s(&self.name).into();
        }
        for n in [&mut self.per_message, &mut self.per_diamond, &mut self.per_follow, &mut self.per_share, &mut self.per_100_likes, &mut self.per_subscription]
        {
            *n = if n.is_finite() { n.clamp(0.0, 1_000_000.0) } else { 0.0 };
        }
        self
    }
}

/// "coins" -> "coin", "monedas" -> "moneda". What is not clear stays the same: it can be written by hand.
fn without_s(name: &str) -> &str {
    name.strip_suffix('s').filter(|n| !n.is_empty() && !n.ends_with(['e', 's'])).unwrap_or(name)
}

struct Account {
    nick: Box<str>,
    /// The handle, to tell apart two people with the same nick. Empty if it is not known yet.
    username: Box<str>,
    /// In hundredths: a single like is worth very little.
    total: i64,
    /// When a message last gave points.
    wrote: Option<u64>,
    /// Following gives points only once, not every time they leave and come back.
    followed: bool,
}

/// What someone paid for something that another program has to do. It goes with every order, and the first one that fails gives
/// it back, once.
#[derive(Clone)]
pub struct Payment(Arc<(Person, u32, AtomicBool)>);

impl Payment {
    pub fn new(who: &Person, cost: u32) -> Self {
        Payment(Arc::new((who.clone(), cost, AtomicBool::new(false))))
    }

    fn take(&self) -> Option<(&Person, u32)> {
        let (who, cost, returned) = &*self.0;
        (!returned.swap(true, Ordering::Relaxed)).then_some((who, *cost))
    }
}

/// Empty until they are turned on.
#[derive(Default)]
pub struct Points {
    people: Option<HashMap<i64, Account>>,
    changed: bool,
    saved: u64,
    /// Who was answered what, and when.
    answered: Vec<(i64, &'static str, u64)>,
}

/// What `points.json` keeps of each one. The last two are missing in the files of 1.0.
#[derive(Deserialize)]
#[serde(untagged)]
enum Saved {
    Now(i64, Box<str>, i64, Box<str>, bool),
    Before(i64, Box<str>, i64),
}

fn path() -> std::path::PathBuf {
    paths::config().join("points.json")
}

/// Everyone's, just before deleting them, for whoever regrets it.
fn before_path() -> std::path::PathBuf {
    paths::config().join("points-before.json")
}

impl Points {
    fn people(&mut self) -> &mut HashMap<i64, Account> {
        self.people.get_or_insert_with(|| {
            let saved = config::read(&path()).and_then(|d| Ok(d.map_or(Ok(vec![]), |d| read(&d))?));
            let saved = saved.unwrap_or_else(|e| {
                // The next save would erase everyone's.
                let aside = config::set_aside(&path());
                crate::tell(format!("The points could not be read ({e}) and start from zero. The previous file is in {}", aside.display()));
                vec![]
            });
            saved.into_iter().collect()
        })
    }

    pub fn has(&mut self, id: i64) -> bool {
        self.people().contains_key(&id)
    }

    /// `points` can be a fraction. Tests, which come without a person number, earn nothing.
    pub fn give(&mut self, id: i64, nick: &str, points: f64) {
        let hundredths = (points * 100.0).round() as i64;
        if id == 0 || hundredths == 0 {
            return;
        }
        let people = self.people();
        if people.len() >= MAX_PEOPLE && !people.contains_key(&id) {
            let mut order: Vec<_> = people.iter().map(|(id, a)| (Reverse(a.total), Reverse(a.wrote), *id)).collect();
            order.select_nth_unstable(MAX_PEOPLE / 2);
            order.truncate(MAX_PEOPLE / 2);
            let stay: HashSet<_> = order.into_iter().map(|o| o.2).collect();
            people.retain(|id, _| stay.contains(id));
            people.shrink_to_fit();
        }
        let a = people.entry(id).or_insert_with(|| Account { nick: nick.into(), username: "".into(), total: 0, wrote: None, followed: false });
        a.total = a.total.saturating_add(hundredths).max(0);
        if *a.nick != *nick && !nick.is_empty() {
            a.nick = nick.into();
        }
        self.changed = true;
    }

    /// Like `give`, to who is there: their handle is known.
    pub fn earn(&mut self, who: &Person, points: f64) {
        self.give(who.id, &who.nick, points);
        if !who.username.is_empty()
            && let Some(a) = self.people().get_mut(&who.id)
            && *a.username != *who.username
        {
            a.username = who.username.as_str().into();
            self.changed = true;
        }
    }

    /// Those for following, only the first time.
    pub fn follow(&mut self, who: &Person, points: f64) {
        if self.people().get(&who.id).is_some_and(|a| a.followed) {
            return;
        }
        self.earn(who, points);
        if points > 0.0
            && let Some(a) = self.people().get_mut(&who.id)
        {
            a.followed = true;
        }
    }

    /// Whether to answer that person now. Tests, always.
    pub fn answers(&mut self, id: i64, what: &'static str, now: u64) -> bool {
        self.answered.retain(|(_, _, when)| now.saturating_sub(*when) < BETWEEN_ANSWERS_MS);
        let already = id != 0 && self.answered.iter().any(|(i, w, _)| (*i, *w) == (id, what));
        if !already && id != 0 {
            self.answered.push((id, what, now));
        }
        !already
    }

    /// Those of a chat message, if enough time has passed since the last one that gave some.
    pub fn wrote(&mut self, who: &Person, points: f64, now: u64) {
        if points > 0.0 && self.people().get(&who.id).and_then(|a| a.wrote).is_none_or(|t| now - t >= BETWEEN_MESSAGES_MS) {
            self.earn(who, points);
            if let Some(a) = self.people().get_mut(&who.id) {
                a.wrote = Some(now);
            }
        }
    }

    /// Who gets it back and how much. None if they already did.
    pub fn refund<'a>(&mut self, payment: &'a Payment) -> Option<(&'a Person, u32)> {
        let (who, cost) = payment.take()?;
        self.give(who.id, "", cost.into());
        Some((who, cost))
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

    /// Whoever has the most first; `search`, part of the name or of the handle, without minding accents or fancy letters.
    pub fn list(&mut self, search: &str, how_many: usize) -> Vec<Value> {
        let search = text::to_search(search.trim().trim_start_matches('@'));
        let matches = |a: &Account| search.is_empty() || a.username.contains(&search) || text::to_search(&a.nick).contains(&search);
        let mut found: Vec<_> = self.people().iter().filter(|(_, a)| matches(a)).collect();
        let order = |(id, a): &(&i64, &Account)| (Reverse(a.total), **id);
        // The overlay asks more than once per second: only those who are shown are worth sorting, not everyone.
        if how_many < found.len() {
            found.select_nth_unstable_by_key(how_many, order);
            found.truncate(how_many);
        }
        found.sort_unstable_by_key(order);
        // As text: the number does not fit in JavaScript's.
        found.iter().map(|(id, a)| json!({"id": id.to_string(), "nick": a.nick, "username": a.username, "value": a.total / 100})).collect()
    }

    /// How many have more, plus one.
    pub fn place(&mut self, id: i64) -> usize {
        let own = self.people().get(&id).map_or(0, |a| a.total);
        1 + self.people().values().filter(|a| a.total > own).count()
    }

    /// Who is called like that: by their username or, if it can only be one person, by their nick, which is what TikTok writes
    /// when mentioning someone.
    pub fn called(&mut self, name: &str) -> Option<Person> {
        let name = name.trim().trim_start_matches('@');
        let username = name.to_lowercase();
        let person = |(id, a): (&i64, &Account)| Person { id: *id, nick: a.nick.to_string(), username: a.username.to_string(), ..Default::default() };
        if username.is_empty() {
            return None;
        }
        if let Some(found) = self.people().iter().find(|(_, a)| *a.username == *username) {
            return Some(person(found));
        }
        let name = text::to_search(name);
        let mut same = self.people().iter().filter(|(_, a)| text::to_search(&a.nick) == name);
        same.next().filter(|_| same.next().is_none() && !name.is_empty()).map(person)
    }

    /// For the overlay: without the blocked ones, nor those who have none.
    pub fn on_screen(&mut self, c: &Config) -> Value {
        let list = self.list("", 50).into_iter();
        let visible = list.filter(|p| p["value"] != 0 && !blocked(p, c)).take(5);
        visible.map(|p| json!({"id": p["id"], "nick": p["nick"], "value": p["value"]})).collect()
    }

    /// Everyone, with the fractions, for the backup.
    pub fn everyone(&mut self) -> Value {
        let one = |(id, a): (&i64, &Account)| json!({"id": id.to_string(), "nick": a.nick, "username": a.username, "value": a.total as f64 / 100.0, "followed": a.followed});
        self.people().iter().map(one).collect()
    }

    /// Those that `everyone` gave, instead of the ones there are.
    pub fn replace(&mut self, people: &[Value]) {
        self.forget_everyone();
        for p in people {
            let word = |k: &str| p[k].as_str().unwrap_or_default();
            let id = word("id").parse().unwrap_or(0);
            self.earn(&Person { id, nick: word("nick").into(), username: word("username").into(), ..Default::default() }, p["value"].as_f64().unwrap_or(0.0));
            if let Some(a) = self.people().get_mut(&id) {
                a.followed = p["followed"] == true;
            }
        }
    }

    /// Deletes everyone's, and gives what has to be kept for whoever regrets it.
    pub fn start_over(&mut self) -> Vec<u8> {
        let all = self.data();
        self.forget_everyone();
        all
    }

    /// Puts back what `start_over` gave, plus what each one has earned since then.
    pub fn take_back(&mut self, before: &[u8]) -> serde_json::Result<()> {
        for (id, mut account) in read(before)? {
            if let Some(now) = self.people().remove(&id) {
                account = Account { total: account.total.saturating_add(now.total), followed: account.followed || now.followed, ..now };
            }
            self.people().insert(id, account);
        }
        self.changed = true;
        Ok(())
    }

    pub fn forget_everyone(&mut self) {
        self.people = Some(HashMap::new());
        self.changed = true;
        self.saved = 0;
    }

    /// As `points.json` keeps them.
    fn data(&mut self) -> Vec<u8> {
        let all: Vec<_> = self.people().iter().map(|(id, a)| (id, &a.nick, a.total, &a.username, a.followed)).collect();
        serde_json::to_vec(&all).unwrap_or_default()
    }

    /// What has to be written now. When turned off, also gives back the memory.
    pub fn pending(&mut self, enabled: bool, now: u64) -> Option<Vec<u8>> {
        let due = self.changed && (!enabled || self.saved == 0 || now - self.saved >= SAVE_EVERY_MS);
        let data = due.then(|| {
            (self.changed, self.saved) = (false, now.max(1));
            self.data()
        });
        if !enabled {
            self.people = None;
            self.answered = vec![];
        }
        data
    }
}

/// "@ana 50" or "50 @ana": who and how many.
pub fn who_and_how_many(text: &str) -> Option<(&str, u32)> {
    let text = text.trim();
    let amount = |t: &str| t.parse().ok().filter(|n| *n > 0);
    let last = text.rsplit_once(char::is_whitespace).and_then(|(who, n)| Some((who.trim(), amount(n)?)));
    last.or_else(|| text.split_once(char::is_whitespace).and_then(|(n, who)| Some((who.trim(), amount(n)?))))
}

/// Whether someone of `list` is blocked.
pub fn blocked(p: &Value, c: &Config) -> bool {
    let word = |k: &str| p[k].as_str().unwrap_or_default();
    let id = word("id").parse().unwrap_or(0);
    notices::person_blocked(&Person { id, nick: word("nick").into(), username: word("username").into(), ..Default::default() }, c)
}

fn read(data: &[u8]) -> serde_json::Result<Vec<(i64, Account)>> {
    let all: Vec<Saved> = serde_json::from_slice(data)?;
    let account = |s| match s {
        Saved::Now(id, nick, total, username, followed) => (id, Account { nick, username, total, wrote: None, followed }),
        Saved::Before(id, nick, total) => (id, Account { nick, username: "".into(), total, wrote: None, followed: false }),
    };
    Ok(all.into_iter().map(account).collect())
}

pub fn save(data: &[u8]) -> std::io::Result<()> {
    config::write(&path(), data)
}

/// What `start_over` gave, for as long as the app is open.
pub fn keep_before(data: &[u8]) -> std::io::Result<()> {
    config::write(&before_path(), data)
}

/// None if nobody deleted them since the app was opened, or they are already back.
pub fn before() -> Option<Vec<u8>> {
    std::fs::read(before_path()).ok()
}

pub fn forget_before() {
    _ = std::fs::remove_file(before_path());
}

#[cfg(test)]
mod tests {
    use super::*;

    fn empty() -> Points {
        Points { people: Some(HashMap::new()), ..Default::default() }
    }

    fn who(id: i64, nick: &str, username: &str) -> Person {
        Person { id, nick: nick.into(), username: username.into(), ..Default::default() }
    }

    #[test]
    fn what_a_single_one_is_called() {
        let one = |name: &str, one: &str| Settings { name: name.into(), one: one.into(), ..Default::default() }.normalize(&crate::languages::factory("es")).one;
        for (name, now, expected) in [
            ("puntos", "", "punto"),
            ("puntos", "puntito", "puntito"),
            ("monedas", "", "moneda"),
            ("monedas", "punto", "moneda"),
            ("corazones", "", "corazones"),
            ("corazones", "corazón", "corazón"),
            ("XP", "", "XP"),
            ("s", "", "s"),
        ] {
            assert_eq!(one(name, now), expected, "{name}");
        }
    }

    #[test]
    fn giving_to_someone() {
        for (text, expected) in [("@ana 50", Some(("@ana", 50))), (" 50  @ana ", Some(("@ana", 50))), ("Ana María 7", Some(("Ana María", 7)))] {
            assert_eq!(who_and_how_many(text), expected, "{text}");
        }
        assert!(["", "@ana", "50", "@ana 0", "@ana -5", "@ana 1.5", "@ana 99999999999"].iter().all(|t| who_and_how_many(t).is_none()));
        let mut p = empty();
        for (id, nick, username, points) in [(1, "Ana 🌸", "ana.1", 5.0), (2, "Beto", "beto", 9.0), (3, "BETO", "otro", 9.0)] {
            p.earn(&who(id, nick, username), points);
        }
        let mut id = |name: &str| p.called(name).map(|q| q.id);
        assert_eq!((id("@ANA.1"), id("@Ana 🌸"), id("@beto"), id("@otro")), (Some(1), Some(1), Some(2), Some(3)));
        assert_eq!((id("@nadie"), id("@"), id("")), (None, None, None));
        p.earn(&who(4, "beto", "x"), 1.0);
        assert_eq!((p.place(1), p.place(2), p.place(3), p.place(99)), (3, 1, 1, 5));
    }

    #[test]
    fn found_however_they_write_their_name() {
        let mut p = empty();
        for (id, nick, username) in [(1, "Jesúsemi3", "jesus.3"), (2, "🪩𝐞𝐥 𝐜𝐡𝐞𝐫𝐫𝐲 🍒", "elch"), (3, "Ñoño", "pepe_9")] {
            p.earn(&who(id, nick, username), 5.0);
        }
        for (search, id) in [("jesusemi", "1"), ("JESÚS", "1"), ("cherry", "2"), ("🍒", "2"), ("nono", "3"), ("@pepe_9", "3"), ("PEPE", "3")] {
            let found = p.list(search, 9);
            assert_eq!(found.iter().map(|f| f["id"].as_str().unwrap()).collect::<Vec<_>>(), [id], "{search}");
        }
        assert!(p.list("nobody", 9).is_empty() && p.list("@", 9).len() == 3);
    }

    #[test]
    fn following_again_gives_nothing() {
        let mut p = empty();
        (0..3).for_each(|_| p.follow(&who(1, "Ana", ""), 10.0));
        assert_eq!(p.of(1), 10);
        // Nor after opening the app again.
        let mut again = Points { people: Some(read(&p.pending(true, 5).unwrap()).unwrap().into_iter().collect()), ..Default::default() };
        again.follow(&who(1, "Ana", ""), 10.0);
        assert_eq!(again.of(1), 10);
    }

    #[test]
    fn the_same_question_is_answered_once_in_a_while() {
        let mut p = empty();
        assert!(p.answers(1, "balance", 0) && !p.answers(1, "balance", 9_999) && p.answers(1, "missing", 9_999) && p.answers(2, "balance", 9_999));
        assert!(p.answers(1, "balance", 10_000) && p.answers(0, "balance", 0) && p.answers(0, "balance", 0));
    }

    #[test]
    fn deleted_and_taken_back() {
        let mut p = empty();
        p.follow(&who(1, "Ana", "ana"), 10.0);
        p.earn(&who(2, "Beto", "beto"), 7.5);
        let before = p.start_over();
        assert_eq!((p.of(1), p.list("", 9).len()), (0, 0));
        // What is earned in the meantime is not lost, and following does not count twice.
        p.earn(&who(2, "Beto 🎮", "beto"), 0.5);
        p.earn(&who(3, "Caro", "caro"), 4.0);
        p.take_back(&before).unwrap();
        p.follow(&who(1, "Ana", "ana"), 10.0);
        assert_eq!((p.of(1), p.of(2), p.of(3), p.list("beto", 9)[0]["nick"].as_str().unwrap().to_string()), (10, 8, 4, "Beto 🎮".into()));
        assert!(p.take_back(b"[[7,").is_err() && p.of(2) == 8, "a damaged one changes nothing");
    }

    #[test]
    fn a_copy_has_everything() {
        let mut p = empty();
        p.follow(&who(i64::MAX, "Ana", "ana_1"), 0.15);
        let mut other = empty();
        other.give(9, "Gone", 5.0);
        other.replace(p.everyone().as_array().unwrap());
        assert_eq!(other.everyone(), p.everyone());
        assert_eq!(p.everyone(), json!([{"id": i64::MAX.to_string(), "nick": "Ana", "username": "ana_1", "value": 0.15, "followed": true}]));
        // Those of 1.0 had neither the handle nor who had followed.
        other.replace(&[json!({"id": "7", "nick": "Beto", "value": 3})]);
        assert_eq!((other.of(7), read(br#"[[7,"Beto",300]]"#).unwrap()[0].1.total), (3, 300));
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
        let list =
            |p: &mut Points, search: &str| p.list(search, 9).iter().map(|v| format!("{} {}", v["nick"].as_str().unwrap(), v["value"])).collect::<Vec<_>>();
        assert_eq!(list(&mut p, ""), ["Caro 7", "Ana B 0"]);
        assert_eq!(list(&mut p, " ANA"), ["Ana B 0"]);
        assert_eq!(p.on_screen(&Config::default()), json!([{"id": "3", "nick": "Caro", "value": 7}]), "nobody with none");
    }

    #[test]
    fn a_short_list_is_the_start_of_the_whole_one() {
        let mut p = empty();
        // Many ties: then the number decides.
        (1..=500).for_each(|i| p.give(i, "x", (i * 37 % 60) as f64));
        let everyone = p.list("", usize::MAX);
        for n in [0, 1, 5, 499, 500, 501] {
            assert_eq!(p.list("", n)[..], everyone[..n.min(p.people().len())], "{n}");
        }
    }

    #[test]
    fn flooding_the_chat_is_no_use() {
        let mut p = empty();
        for t in [0, 10, 59_999, 60_000, 60_001] {
            p.wrote(&who(1, "Ana", ""), 1.0, t);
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
        // Even if almost everyone has the same, only half goes: first, those who are not here now.
        let mut tied = empty();
        (1..=MAX_PEOPLE as i64).for_each(|i| tied.give(i, "x", 1.0));
        tied.wrote(&who(7, "x", ""), 0.01, 5);
        tied.give(-1, "new", 1.0);
        assert_eq!((tied.people().len(), tied.of(7)), (MAX_PEOPLE / 2 + 1, 1));
        p.give(1, "x", f64::MAX);
        assert!(p.of(1) > 0);
    }

    #[test]
    fn saved_now_and_then() {
        let mut p = empty();
        assert!(p.pending(true, 5).is_none());
        p.give(7, "Ana", 3.0);
        assert_eq!(p.pending(true, 5).unwrap(), br#"[[7,"Ana",300,"",false]]"#);
        p.give(7, "Ana", 1.0);
        assert!(p.pending(true, 30_000).is_none() && p.pending(true, 60_005).is_some());
        p.give(7, "Ana", 1.0);
        assert!(p.pending(false, 60_006).is_some() && p.people.is_none());
    }
}

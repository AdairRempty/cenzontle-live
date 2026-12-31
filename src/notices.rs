//! Decides what is read or shown for each event, and in which words.

use crate::config::{Config, Rule};
use crate::text::{clean, readable, undecorated, without_accents};
use crate::tiktok::{Event, Kind, Person, Roles};
use crate::{gifts, languages, moderation, people, phonetics, voice};
use std::borrow::Cow;
use std::collections::HashMap;

/// What to read for an event. `key`: what is compared to avoid reading repeats; None if it is important and
/// never dropped.
#[derive(Debug, PartialEq)]
pub struct Reading {
    pub text: String,
    pub key: Option<String>,
}

/// Name used by the rules and the overlays.
pub fn class(t: &Kind) -> &'static str {
    match t {
        Kind::Chat(_) => "chat",
        Kind::Gift { .. } | Kind::GiftFor { .. } => "gift",
        Kind::Likes(_) => "likes",
        Kind::Follow => "follow",
        Kind::Share => "share",
        Kind::Join => "join",
        Kind::Subscription(_) => "subscription",
        Kind::Viewers(_) => "viewers",
        Kind::Battle(_) => "battle",
        Kind::End => "end",
    }
}

/// An event's phrase with its data filled in. `template`: a rule's, or the normal one. `voice`: prepares nick
/// and message for reading; otherwise they go as they are, for showing.
pub fn phrase(e: &Event, c: &Config, template: Option<&str>, voice: bool) -> String {
    let f = &c.phrases;
    // Decided here so that every phrase, the user's included, says "1 like" and "2 likes" properly.
    let number = |n: i64| if voice { gifts::spoken_count(n, false, &c.language) } else { n.to_string() };
    let (normal, message, gift, count, diamonds, months) = match &e.kind {
        Kind::Chat(t) => (&f.chat, without_prefix(t, &c.chat_prefix).unwrap_or(t), String::new(), 1, 0, 0),
        Kind::Gift { name, count, diamonds, .. } => (&f.gift, "", gifts::name_gift(name, *count, &c.language, &c.gifts, voice), *count, *diamonds, 0),
        Kind::Likes(n) => (&f.likes, "", String::new(), *n, 0, 0),
        Kind::Follow => (&f.follow, "", String::new(), 1, 0, 0),
        Kind::Share => (&f.share, "", String::new(), 1, 0, 0),
        Kind::Join => (&f.join, "", String::new(), 1, 0, 0),
        Kind::Subscription(m) => (&f.subscription, "", String::new(), 1, 0, *m),
        Kind::GiftFor { to, name, count } => return format!("{} → {to}: {}", e.who.nick, gifts::name_gift(name, *count, &c.language, &c.gifts, voice)),
        Kind::Viewers(_) | Kind::Battle(_) | Kind::End => return String::new(),
    };
    let nick = if voice { spoken_nick(&e.who.nick, spoken_language(e, c), c) } else { e.who.nick.clone() };
    let template = template.unwrap_or(normal);
    // "te envió a Rosie", but "gracias por Rosie".
    let gift = match gift.split_once(' ') {
        Some((a @ ("a" | "al"), name)) if c.language == "es" && comes_after(template, "gift", &["por", "de", "con"]) => {
            if a == "al" {
                format!("el {name}")
            } else {
                name.to_string()
            }
        }
        _ => gift,
    };
    let prepare = |t: &str| if voice { readable(&clean(t), spoken_language(e, c), &c.pronunciation, c.read_other_alphabets) } else { t.to_string() };
    fill_in(
        template,
        &[
            ("nick", nick, 0),
            ("message", prepare(message), 0),
            ("gift", prepare(&gift), 0),
            ("count", number(count), count),
            ("diamonds", number(diamonds), diamonds),
            ("months", number(months), months),
        ],
    )
}

/// Whether the variable comes right after one of those words.
fn comes_after(template: &str, name: &str, words: &[&str]) -> bool {
    template.match_indices('{').any(|(i, _)| {
        let variable = template[i + 1..].split('}').next().and_then(languages::variable);
        variable == Some(name) && template[..i].strip_suffix(' ').is_some_and(|t| words.contains(&t.rsplit(' ').next().unwrap_or(t)))
    })
}

/// Fills in the data (name, text, value). {count|like|likes} picks the word from the value. The names can be in
/// any language. In a single pass: a nick like "{message}" is not replaced again.
pub fn fill_in(template: &str, data: &[(&str, String, i64)]) -> String {
    let mut output = String::new();
    let mut rest = template;
    while let Some(i) = rest.find('{') {
        output.push_str(&rest[..i]);
        rest = &rest[i..];
        let datum = || {
            let (inside, continues) = rest[1..].split_once('}')?;
            let (word, forms) = inside.split_once('|').map_or((inside, None), |(w, f)| (w, Some(f)));
            let name = languages::variable(word)?;
            let (_, text, value) = data.iter().find(|(n, ..)| *n == name)?;
            let Some(forms) = forms else { return Some((text.as_str(), continues)) };
            let (one, many) = forms.split_once('|')?;
            Some((if *value == 1 { one } else { many }, continues))
        };
        if let Some((value, continues)) = datum() {
            output.push_str(value);
            rest = continues;
        } else {
            output.push('{');
            rest = &rest[1..];
        }
    }
    output + rest
}

/// The event without the command of the rule: in "!say hello", the message is "hello".
pub fn without_command<'a>(e: &'a Event, r: &Rule) -> Cow<'a, Event> {
    match &e.kind {
        Kind::Chat(t) if r.when == "chat" && !r.filter.is_empty() => {
            let rest = without_prefix(t, &r.filter).unwrap_or(t).to_string();
            Cow::Owned(Event { who: e.who.clone(), kind: Kind::Chat(rest) })
        }
        _ => Cow::Borrowed(e),
    }
}

/// Whether a phrase says what the person wrote.
pub fn has_message(phrase: &str) -> bool {
    phrase.split('{').skip(1).any(|p| p.split('}').next().and_then(languages::variable) == Some("message"))
}

/// The message without the command it starts with. None if it does not start like that.
pub fn without_prefix<'a>(text: &'a str, prefix: &str) -> Option<&'a str> {
    let text = text.trim_start();
    if prefix.is_empty() {
        return Some(text);
    }
    let n = prefix.chars().count();
    let end = text.char_indices().nth(n).map_or(text.len(), |(i, _)| i);
    let (start, rest) = text.split_at(end);
    let complete = rest.is_empty() || rest.starts_with(char::is_whitespace);
    (complete && without_accents(start) == without_accents(prefix)).then(|| rest.trim_start())
}

/// Of two equal commands, only one would ever be obeyed. The later one goes back to that of the language, which comes next to it
/// here, and if that is still the same, so does the other one.
pub fn set_apart(commands: &mut [(&mut String, &str)]) {
    let same = |a: &str, b: &str| without_accents(a) == without_accents(b);
    // Going back can make it the same as another one: each time, one more is as it comes.
    for _ in 0..commands.len() {
        for (i, j) in (1..commands.len()).flat_map(|i| (0..i).map(move |j| (i, j))) {
            for k in [i, j] {
                if same(commands[i].0, commands[j].0) {
                    *commands[k].0 = commands[k].1.into();
                }
            }
        }
    }
}

/// The person or what they wrote is blocked: it is neither read nor triggers rules.
pub fn blocked(e: &Event, c: &Config) -> bool {
    person_blocked(&e.who, c) || matches!(&e.kind, Kind::Chat(t) if has_blocked(t, c))
}

pub fn person_blocked(q: &Person, c: &Config) -> bool {
    c.ignored_users.iter().any(|u| people::is(q, u)) || has_blocked(&q.nick, c)
}

fn has_blocked(text: &str, c: &Config) -> bool {
    if says_blocked(text, c) {
        return true;
    }
    // Letters of another alphabet are skipped when reading, so they can't be used to split a word ("maさla") nor to join two.
    let foreign = |c: &char| c.is_alphabetic() && *c > '\u{24F}';
    text.contains(|c| foreign(&c)) && {
        let text = clean(text);
        let without: String = text.chars().map(|c| undecorated(c).unwrap_or(c)).filter(|c| !foreign(c)).collect();
        says_blocked(&without, c) || {
            let read = readable(&text, &c.language, &[], c.read_other_alphabets);
            says_blocked(&read, c) || blocked_by_sound(&read, c)
        }
    }
}

/// Also how it will be read: "пута" is "puta".
pub fn blocked_by_sound(read: &str, c: &Config) -> bool {
    // Without the hyphens of English: "johng-gook" is a name, and not its second half.
    !read.is_ascii() && ["es", "en"].iter().any(|l| says_blocked(&phonetics::spell(read, l).replace('-', ""), c))
}

fn says_blocked(text: &str, c: &Config) -> bool {
    let has = |t: &str| {
        let t = without_accents(t);
        c.blocked_words.iter().any(|p| if p.is_ascii() { t.contains(p.as_str()) } else { t.contains(&without_accents(p)) })
    };
    // Also as whole words without disguises, like the ready-made lists: "m4la", "m a l a".
    let disguised = |t: &str| {
        let t = moderation::normalize(t);
        c.blocked_words.iter().any(|p| moderation::contains(&t, &moderation::normalize(p)))
    };
    // Also on the cleaned text: otherwise "𝓶𝓪𝓵𝓪" dodges the block on "mala".
    let own = || has(text) || has(&clean(text)) || disguised(text) || moderation::rejoined(text).is_some_and(|t| has(&t));
    c.filter.blocks(text) || !c.blocked_words.is_empty() && own()
}

/// What to read for an event that is not blocked. A rule's phrase is always read; the normal one, only if that
/// kind of notice is on.
pub fn reading(e: &Event, c: &Config, rule: Option<&Rule>) -> Option<Reading> {
    if let Some(r) = rule.filter(|r| !r.phrase.trim().is_empty()) {
        return Some(Reading { text: phrase(&without_command(e, r), c, Some(&r.phrase), true), key: None });
    }
    let read = match &e.kind {
        Kind::Chat(_) => c.read_chat && people::is_heard(&e.who, c),
        Kind::Gift { diamonds, .. } => c.read_gifts && *diamonds >= c.min_diamonds,
        Kind::Likes(_) => c.read_likes,
        Kind::Follow => c.read_follows,
        Kind::Share => c.read_shares,
        Kind::Join => c.read_joins,
        Kind::Subscription(_) => c.read_subscriptions,
        Kind::GiftFor { .. } | Kind::Viewers(_) | Kind::Battle(_) | Kind::End => false,
    };
    if !read {
        return None;
    }
    let text = phrase(e, c, None, true);
    let key = match &e.kind {
        Kind::Chat(original) => {
            let message = without_prefix(original, &c.chat_prefix)?;
            let clean = readable(&clean(message), spoken_language(e, c), &c.pronunciation, c.read_other_alphabets);
            let skip_it = clean.is_empty() || (c.max_length > 0 && clean.chars().count() > c.max_length) || (c.ignore_links && has_link(message));
            if skip_it {
                return None;
            }
            Some(clean)
        }
        Kind::Gift { .. } | Kind::Follow | Kind::Subscription(_) => None,
        _ => Some(text.clone()),
    };
    Some(Reading { text, key })
}

/// The most specific rule that applies: first those asking for something concrete (a gift or a command), better with
/// its whole name than with a part, then those for a group of people and, among equals, the one with the highest
/// minimum. Of two that ask for the same, the last one.
/// `class`: that of the event or, for its first message in the live, "first". `ready`: whether that one can fire now.
pub fn rule_for<'a>(e: &Event, class: &str, c: &'a Config, ready: impl Fn(usize, &Rule) -> bool) -> Option<(usize, &'a Rule)> {
    let value = match &e.kind {
        Kind::Gift { diamonds, .. } => *diamonds,
        Kind::Likes(n) => *n,
        _ => i64::MAX,
    };
    let matches = |r: &Rule| match &e.kind {
        _ if class == "first" => r.filter.is_empty() || people::is(&e.who, &r.filter),
        Kind::Join => r.filter.is_empty() || people::is(&e.who, &r.filter),
        // Without a command it would fire on every message.
        Kind::Chat(t) => !r.filter.is_empty() && without_prefix(t, &r.filter).is_some(),
        Kind::Gift { name, .. } => r.filter.is_empty() || gifts::matches(name, &r.filter, &c.language, &c.gifts),
        _ => true,
    };
    // “!dance salsa” asks for more than “!dance”, which it also starts with.
    let exact = |r: &Rule| match &e.kind {
        Kind::Gift { name, .. } => usize::from(gifts::is_whole_name(name, &r.filter, &c.language, &c.gifts)),
        Kind::Chat(_) if class == "chat" => r.filter.chars().count(),
        _ => 0,
    };
    c.rules
        .iter()
        .enumerate()
        .filter(|(i, r)| r.when == class && !r.off && value >= r.min && people::is_in(e.who.roles, &r.who) && matches(r) && ready(*i, r))
        .max_by_key(|(_, r)| (!r.filter.is_empty(), exact(r), !r.who.is_empty(), r.min))
}

/// The least that fires a rule: someone who is only what it asks for, with the smallest gift it takes. Those of goals and
/// buttons have none.
pub fn least_for(r: &Rule) -> Event {
    let (what, least) = (r.filter.clone(), r.min.max(1));
    let kind = match r.when.as_str() {
        "gift" => Kind::Gift { gift: 0, name: what, count: 1, diamonds: least, image: String::new() },
        "likes" => Kind::Likes(least),
        "chat" => Kind::Chat(what),
        "first" => Kind::Chat(String::new()),
        "share" => Kind::Share,
        "join" => Kind::Join,
        "subscription" => Kind::Subscription(1),
        _ => Kind::Follow,
    };
    let nick = if ["join", "first"].contains(&r.when.as_str()) { r.filter.trim_start_matches('@').to_string() } else { String::new() };
    let is = |group: &str| r.who == group;
    let roles = Roles {
        follow: is("followers"),
        subscriber: is("subscribers"),
        club: is("club").into(),
        gifter: is("gifters"),
        moderator: is("moderators"),
        host: false,
    };
    Event { who: Person { username: nick.clone(), nick, roles, ..Default::default() }, kind }
}

/// The button with that name. Of several, the last one, as with the rest of the rules.
pub fn button(name: &str, c: &Config) -> Option<usize> {
    let name = without_accents(name.trim());
    c.rules.iter().rposition(|r| r.when == "button" && !r.off && !name.is_empty() && without_accents(&r.filter) == name)
}

/// The rule that a live would use instead of that one, while it is not waiting. None if it is itself, or if it is off.
pub fn goes_first(i: usize, c: &Config) -> Option<usize> {
    let r = c.rules.get(i).filter(|r| !r.off)?;
    let chosen = match r.when.as_str() {
        "goal" => c.rules.iter().position(|r| r.when == "goal" && !r.off),
        "button" => button(&r.filter, c),
        class => rule_for(&least_for(r), class, c, |_, _| true).map(|(i, _)| i),
    };
    chosen.filter(|chosen| *chosen != i)
}

/// The language of the voice that will read it.
fn spoken_language<'a>(e: &Event, c: &'a Config) -> &'a str {
    let own = people::voice_for(e, c).map(|v| v.voice.as_str()).filter(|v| !v.is_empty());
    voice::language_of(own.unwrap_or(&c.voice), &c.language)
}

/// `short_nick` for the voice of everyone.
pub fn said_nick(nick: &str, c: &Config) -> String {
    spoken_nick(nick, voice::language_of(&c.voice, &c.language), c)
}

/// Whoever has no letter that the voice knows is "someone", also if a number is left: "さくら22".
fn spoken_nick(nick: &str, language: &str, c: &Config) -> String {
    let clean = clean(nick);
    let said = readable(&clean, language, &c.pronunciation, c.read_other_alphabets);
    let letters = |t: &str| t.contains(char::is_alphabetic);
    if letters(&clean) && !letters(&said) { c.someone.clone() } else { short_nick(&said, c) }
}

/// For showing it somewhere that can't take emojis.
pub fn short_nick(nick: &str, c: &Config) -> String {
    let clean = clean(nick);
    match c.max_nick_length {
        // Nick made only of emojis.
        _ if clean.is_empty() => c.someone.clone(),
        0 => clean,
        n => clean.chars().take(n).collect::<String>().trim_end().into(),
    }
}

fn has_link(text: &str) -> bool {
    let t = text.to_lowercase();
    ["http://", "https://", "www."].iter().any(|p| t.contains(p))
}

/// A table does not give back by itself what it took at the busiest moment.
fn shrink<T>(table: &mut HashMap<i64, T>) {
    table.shrink_to(table.len() * 2);
}

/// Joins not announced yet. TikTok does not say when someone leaves, so the only proof that they stayed is that
/// they do something after a while.
#[derive(Default)]
pub struct Joins {
    pending: HashMap<i64, u64>,
    last_purge: u64,
}

impl Joins {
    const STAY_MS: u64 = 15_000;
    const EXPIRES_MS: u64 = 5 * 60_000;

    pub fn register(&mut self, id: i64, now: u64) {
        self.pending.entry(id).or_insert(now);
        if now - self.last_purge > 30_000 {
            self.last_purge = now;
            self.pending.retain(|_, entered| now - *entered < Self::EXPIRES_MS);
            shrink(&mut self.pending);
        }
    }

    /// true only once per join.
    pub fn confirm(&mut self, id: i64, now: u64) -> bool {
        let stayed = self.pending.get(&id).is_some_and(|entered| now - entered >= Self::STAY_MS);
        if stayed {
            self.pending.remove(&id);
        }
        stayed
    }
}

/// Groups each person's consecutive likes to read a single phrase when the streak ends.
#[derive(Default)]
pub struct Streaks(HashMap<i64, Streak>);

struct Streak {
    who: Person,
    total: i64,
    spoken: i64,
    last: u64,
    last_reading: u64,
}

impl Streaks {
    const END_PAUSE_MS: u64 = 5_000;
    /// A streak that never stops is read every so often.
    const READING_EVERY_MS: u64 = 30_000;

    pub fn add_up(&mut self, who: &Person, count: i64, now: u64) {
        let r = self.0.entry(who.id).or_insert_with(|| Streak { who: who.clone(), total: 0, spoken: 0, last: 0, last_reading: now });
        r.total = r.total.saturating_add(count);
        r.last = now;
    }

    /// Streaks due to be read now, as events with the running total.
    pub fn close(&mut self, now: u64) -> Vec<Event> {
        let mut read = vec![];
        self.0.retain(|_, r| {
            let finished = now - r.last >= Self::END_PAUSE_MS;
            if (finished || now - r.last_reading >= Self::READING_EVERY_MS) && r.total > r.spoken {
                r.spoken = r.total;
                r.last_reading = now;
                read.push(Event { who: r.who.clone(), kind: Kind::Likes(r.total) });
            }
            !finished
        });
        shrink(&mut self.0);
        read
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::config::OwnVoice;

    fn who(id: i64, nick: &str) -> Person {
        Person { id, nick: nick.into(), ..Default::default() }
    }

    fn ev(nick: &str, kind: Kind) -> Event {
        Event { who: who(1, nick), kind }
    }

    fn gift(name: &str, count: i64, diamonds: i64) -> Kind {
        Kind::Gift { gift: 0, name: name.into(), count, diamonds, image: String::new() }
    }

    fn read(e: &Event, c: &Config) -> Option<Reading> {
        if blocked(e, c) { None } else { reading(e, c, rule_for(e, class(&e.kind), c, |_, _| true).map(|(_, r)| r)) }
    }

    #[test]
    fn chat_rules() {
        let c = Config {
            blocked_words: vec!["mala".into()],
            ignored_users: vec!["troll".into()],
            max_length: 30,
            max_nick_length: 5,
            ..Config::for_language("es")
        }
        .normalize();
        let chat = |nick: &str, t: &str| read(&ev(nick, Kind::Chat(t.into())), &c);
        let reading = |t: &str| Some(Reading { text: t.into(), key: Some("hola".into()) });
        assert_eq!(chat("Anabelen", "hola 😀"), reading("Anabe: hola"));
        assert_eq!(chat("🔥🔥", "hola"), reading("Alguien: hola"));
        assert_eq!(chat("{message}", "hola"), reading("messa: hola"));
        for (nick, t) in [
            ("Ana", "palabra MALA"),
            ("Ana", "𝓶𝓪𝓵𝓪"),
            ("mala123", "hola"),
            ("Ana", "ᴍᴀʟᴀ"),
            ("Ana", "maさla"),
            ("Ana", "ya愛matate"),
            ("Ana", "ya ᴍᴀᴛᴀᴛᴇ"),
            ("Ana", "ya maさtate"),
            ("Ana", "ーーーー ㅠㅠ"),
            ("Ana", "ya матате"),
            ("TROLL", "hola"),
            ("Ana", "😀😀"),
            ("Ana", "mira https://x.com"),
            ("Ana", "un mensaje demasiado largo para leerlo"),
        ] {
            assert_eq!(chat(nick, t), None, "{nick}: {t}");
        }
    }

    #[test]
    fn letters_the_voice_does_not_know() {
        let own = OwnVoice { who: "Анна".into(), voice: "piper:ru_RU-x".into(), ..Default::default() };
        let mut c = Config { person_voices: vec![own], ..Config::for_language("es") };
        let say = |nick: &str, t: &str, c: &Config| read(&ev(nick, Kind::Chat(t.into())), c).map(|r| r.text);
        // They stay as they are, and the voice says how they sound.
        assert_eq!(say("さくら", "hola ありがとう", &c), Some("さくら: hola ありがとう".into()));
        assert_eq!(say("Ana ツ", "hola", &c), Some("Ana: hola".into()));
        assert_eq!(say("สวัสดี", "hola", &c), Some("Alguien: hola".into()));
        assert_eq!(say("สวัสดี22", "hola สวัสดี amigos", &c), Some("Alguien: hola amigos".into()));
        assert_eq!(say("777", "hola", &c), Some("777: hola".into()));
        assert_eq!(say("Анна", "привет", &c), Some("Анна: привет".into()));
        c.read_other_alphabets = false;
        assert_eq!(say("さくら", "ありがとう", &c), None);
        assert_eq!(say("さくら", "hola", &c), Some("Alguien: hola".into()));
        // Their own voice does know them.
        assert_eq!(say("Анна", "привет", &c), Some("Анна: привет".into()));
        assert_eq!(phrase(&ev("さくら", Kind::Follow), &c, None, false), "¡さくら te empezó a seguir!");
        c.pronunciation = vec!["さくら=sákura".into()];
        assert_eq!(say("さくら", "hola", &c), Some("さくら: hola".into()));
    }

    #[test]
    fn the_people_filter_is_only_for_the_chat() {
        let rule = Rule { when: "chat".into(), filter: "!hola".into(), phrase: "Hola, {nick}".into(), ..Rule::default() };
        let mut c = Config { rules: vec![rule], ..Config::for_language("es") };
        (c.audience.everyone, c.audience.followers) = (false, true);
        let say_it = |t| read(&ev("Ana", t), &c).map(|l| l.text);
        assert_eq!(say_it(Kind::Chat("buenas".into())), None);
        assert_eq!(say_it(Kind::Chat("!hola".into())), Some("Hola, Ana".into()));
        assert_eq!(say_it(Kind::Follow), Some("¡Ana te empezó a seguir!".into()));
        let mut e = ev("Ana", Kind::Chat("buenas".into()));
        e.who.roles.follow = true;
        assert_eq!(read(&e, &c).map(|l| l.text), Some("Ana: buenas".into()));
    }

    #[test]
    fn ignored_by_nick_or_username() {
        let c = Config { ignored_users: vec!["@ana_1".into(), "@".into()], ..Config::for_language("es") };
        let e = |username: &str| Event { who: Person { username: username.into(), ..who(1, "Ana") }, kind: Kind::Follow };
        assert!(blocked(&e("Ana_1"), &c));
        assert!(!blocked(&e("ana_2"), &c) && !blocked(&e(""), &c));
    }

    #[test]
    fn only_with_command() {
        let c = Config { chat_prefix: "!voz".into(), ..Config::for_language("es") };
        let chat = |t: &str| read(&ev("Ana", Kind::Chat(t.into())), &c).map(|l| l.text);
        assert_eq!(chat("!VOZ buenas"), Some("Ana: buenas".into()));
        assert_eq!(chat("buenas"), None);
        assert_eq!(chat("!vozarrón"), None);
        assert_eq!(chat("!voz"), None);
    }

    #[test]
    fn the_most_specific_rule_wins() {
        let rule = |filter: &str, min| Rule { when: "gift".into(), filter: filter.into(), min, ..Rule::default() };
        let c = Config { rules: vec![rule("", 0), rule("", 100), rule("pegaso", 0), rule("", 1000)], ..Config::for_language("es") };
        let which = |t: Kind| {
            let class = class(&t);
            rule_for(&ev("Ana", t), class, &c, |_, _| true).map(|(i, _)| i)
        };
        assert_eq!(which(gift("Rose", 1, 1)), Some(0));
        assert_eq!(which(gift("Rose", 1, 500)), Some(1));
        assert_eq!(which(gift("Pegasus", 1, 5000)), Some(2));
        assert_eq!(which(Kind::Follow), None);
    }

    #[test]
    fn a_longer_command_asks_for_more_and_what_is_off_for_nothing() {
        let rule = |filter: &str, off| Rule { when: "chat".into(), filter: filter.into(), off, ..Rule::default() };
        let mut c = Config { rules: vec![rule("!dance salsa", false), rule("!dance", false)], ..Config::for_language("en") };
        let which = |c: &Config, t: &str| rule_for(&ev("Ana", Kind::Chat(t.into())), "chat", c, |_, _| true).map(|(i, _)| i);
        assert_eq!([which(&c, "!dance salsa now"), which(&c, "!dance tango"), which(&c, "!dances")], [Some(0), Some(1), None]);
        c.rules[0].off = true;
        assert_eq!(which(&c, "!dance salsa now"), Some(1));
    }

    #[test]
    fn which_rule_a_live_would_use_instead() {
        let rule = |when: &str, filter: &str, min, who: &str| Rule { when: when.into(), filter: filter.into(), min, who: who.into(), ..Rule::default() };
        let instead = |rules: Vec<Rule>| {
            let c = Config { rules, ..Config::for_language("es") };
            (0..c.rules.len()).map(|i| goes_first(i, &c)).collect::<Vec<_>>()
        };
        // Others that are more particular do not take its place: it is still used for the rest.
        assert_eq!(instead(vec![rule("gift", "", 0, ""), rule("gift", "rose", 0, ""), rule("gift", "", 100, ""), rule("gift", "", 0, "followers")]), [None; 4]);
        assert_eq!(instead(vec![rule("gift", "coraz", 0, ""), rule("gift", "corazón coreano", 0, "")]), [None; 2]);
        // The same: the last one. Also with its name in the other language, or if the smallest gift is already worth 1.
        assert_eq!(instead(vec![rule("gift", "rose", 5, ""), rule("gift", "rose", 5, "")]), [Some(1), None]);
        assert_eq!(instead(vec![rule("gift", "rosa", 5, ""), rule("gift", "rose", 5, "")]), [Some(1), None]);
        assert_eq!(instead(vec![rule("gift", "", 1, ""), rule("gift", "", 0, "")]), [None, Some(0)]);
        for (when, filter, who) in
            [("follow", "", "club"), ("join", "@ana", ""), ("first", "@ana", ""), ("first", "", "moderators"), ("chat", "!a", "gifters"), ("likes", "", "")]
        {
            let one = rule(when, filter, 0, who);
            assert_eq!(instead(vec![one.clone(), one.clone(), rule(when, filter, 0, "subscribers")]), [Some(1), None, None], "{when}");
            assert_eq!(instead(vec![one.clone(), Rule { off: true, ..one }]), [None, None], "{when}");
        }
        assert_eq!(instead(vec![rule("goal", "", 0, ""), rule("goal", "", 0, "")]), [None, Some(0)]);
        assert_eq!(goes_first(9, &Config::default()), None);
    }

    #[test]
    fn a_rule_for_a_group_of_people() {
        let rule = |who: &str| Rule { when: "follow".into(), who: who.into(), ..Rule::default() };
        let c = Config { rules: vec![rule("moderators"), rule(""), rule("subscribers"), rule("others")], ..Config::for_language("es") };
        let which = |roles| rule_for(&Event { who: Person { roles, ..who(1, "Ana") }, kind: Kind::Follow }, "follow", &c, |_, _| true).map(|(i, _)| i);
        let nobody = Roles::default();
        assert_eq!(which(nobody), Some(1));
        assert_eq!(which(Roles { subscriber: true, ..nobody }), Some(2));
        assert_eq!(which(Roles { host: true, ..nobody }), Some(0));
    }

    #[test]
    fn a_rule_phrase_is_read_even_if_that_notice_is_off() {
        let rule = Rule { when: "chat".into(), filter: "!hola".into(), phrase: "Bienvenido, {nick}. {otra}".into(), ..Rule::default() };
        let c = Config { read_chat: false, rules: vec![rule], ..Config::for_language("es") };
        let chat = |t: &str| read(&ev("Ana", Kind::Chat(t.into())), &c).map(|l| l.text);
        assert_eq!(chat("!hola a todos"), Some("Bienvenido, Ana. {otra}".into()));
        assert_eq!(chat("hola"), None);
    }

    #[test]
    fn singular_and_plural_in_phrases() {
        let c = Config::for_language("es");
        let say_it = |t, voice| phrase(&ev("Ana", t), &c, None, voice);
        assert_eq!(say_it(Kind::Likes(1), true), "Ana dio un like");
        assert_eq!(say_it(Kind::Likes(21), true), "Ana dio veintiún likes");
        assert_eq!(say_it(Kind::Likes(21), false), "Ana dio 21 likes");
        assert_eq!(say_it(Kind::Likes(50), true), "Ana dio 50 likes");
        assert_eq!(say_it(gift("Rose", 200, 200), true), "¡Ana te envió doscientas Rosas!");
        let own_one = |t, p| phrase(&ev("Ana", t), &c, Some(p), true);
        assert_eq!(own_one(Kind::Subscription(1), "{months} {meses|mes|meses}"), "un mes");
        assert_eq!(own_one(Kind::Subscription(3), "{meses} {meses|mes|meses} {meses|mal} {nick"), "3 meses {meses|mal} {nick");
        assert_eq!(own_one(gift("Henry", 1, 1), "Gracias por {regalo}"), "Gracias por Henry");
        assert_eq!(own_one(gift("King Leonardo", 1, 1), "Gracias por {regalo}"), "Gracias por el Rey Leonardo");
        assert_eq!(own_one(gift("Henry", 1, 1), "Ana envió {regalo}"), "Ana envió a Henry");
    }

    /// The live's language decides the phrases; the variables work in any language.
    #[test]
    fn phrases_in_each_language() {
        let e = ev("Ana", gift("Rose", 2, 2));
        for (language, expected) in [("en", "Ana sent 2 Roses!"), ("es", "¡Ana te envió 2 Rosas!"), ("pt", "Ana enviou 2 Rose!")] {
            let c = Config::for_language(language);
            assert_eq!(phrase(&e, &c, None, false), expected);
            for own_one in ["{gift} {count|x|y} {message}", "{regalo} {cantidad|x|y} {mensaje}", "{presente} {quantidade|x|y} {mensagem}"] {
                assert_eq!(phrase(&e, &c, Some(own_one), false), format!("{} y ", gifts::name_gift("Rose", 2, language, &[], false)));
            }
        }
    }

    #[test]
    fn min_diamonds() {
        let c = Config { min_diamonds: 10, ..Config::for_language("es") };
        assert_eq!(read(&ev("Ana", gift("Pegasus", 1, 9)), &c), None);
        assert_eq!(read(&ev("Ana", gift("Pegasus", 1, 10)), &c), Some(Reading { text: "¡Ana te envió un Pegaso!".into(), key: None }));
    }

    #[test]
    fn joins_confirmed_once() {
        let mut e = Joins::default();
        e.register(1, 0);
        assert!(!e.confirm(1, 14_999));
        assert!(e.confirm(1, 15_000));
        assert!(!e.confirm(1, 20_000));
    }

    #[test]
    fn like_streaks() {
        let mut r = Streaks::default();
        r.add_up(&who(1, "Ana"), 5, 0);
        r.add_up(&who(1, "Ana"), 5, 3_000);
        assert!(r.close(4_000).is_empty());
        assert_eq!(r.close(8_000)[0].kind, Kind::Likes(10));
        assert!(r.close(9_000).is_empty());
        for t in 0..=30 {
            r.add_up(&who(2, "Beto"), 1, 10_000 + t * 1000);
        }
        assert_eq!(r.close(40_000)[0].kind, Kind::Likes(31)); // partial
        assert!(r.close(50_000).is_empty()); // without new likes it is not repeated
        assert!(r.0.is_empty());
    }

    /// Without a table of names, "Rose" is also part of "Rose Hand".
    #[test]
    fn the_rule_with_the_whole_name_of_the_gift_wins() {
        let rule = |filter: &str| Rule { when: "gift".into(), filter: filter.into(), ..Rule::default() };
        for (filters, expected) in [(["rose hand", "rose"], 0), (["rose", "rose hand"], 1)] {
            let c = Config { rules: filters.map(rule).to_vec(), ..Config::for_language("en") };
            assert_eq!(rule_for(&ev("Ana", gift("Rose Hand", 1, 1)), "gift", &c, |_, _| true).map(|(i, _)| i), Some(expected));
        }
    }

    #[test]
    fn the_users_words_see_through_disguises_too() {
        let c = Config { blocked_words: vec!["ricardo".into(), "calle luna".into(), "🍑".into()], ..Config::for_language("es") };
        for t in ["Ricardo", "r1cardo", "r i c a r d o", "ricaaaardo", "ric.ardo", "calle.luna", "🍑"] {
            assert!(blocked(&ev("Ana", Kind::Chat(t.into())), &c), "{t}");
        }
        assert!(!blocked(&ev("Ana", Kind::Chat("vive en la calle de la luna llena 🍎".into())), &c));
    }
}

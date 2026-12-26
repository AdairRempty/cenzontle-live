//! Recognises each person in the chat: who is read, with which voice, who is ignored and what a moderator can
//! command.

use crate::config::{Audience, Config, OwnVoice};
use crate::platforms::Platform;
use crate::tiktok::{Event, Kind, Person, Roles};
use crate::{languages, text};

/// How someone is saved in the settings: "@ana_1 id:7123". The @ and the nick can be changed; the number can't.
/// Without a number (a test, or TikTok did not send it) whatever there is stays.
pub fn entry(q: &Person) -> String {
    let name = if q.username.is_empty() { q.nick.trim().to_lowercase() } else { format!("@{}", q.username) };
    if q.id == 0 { name } else { format!("{name} id:{}", q.id).trim_start().into() }
}

/// `entry`: the one the app saves, or what someone typed by hand, a @username or a nick.
pub fn is(q: &Person, entry: &str) -> bool {
    if let Some((_, id)) = entry.rsplit_once("id:")
        && let Ok(id) = id.parse::<i64>()
    {
        return id == q.id && id != 0;
    }
    let name = entry.trim().trim_start_matches('@');
    !name.is_empty() && (name.eq_ignore_ascii_case(&q.username) || text::same_name(name, &q.nick))
}

/// Meeting one of the chosen conditions is enough.
pub fn is_read(r: Roles, a: &Audience) -> bool {
    a.everyone
        || a.followers && r.follow
        || a.subscribers && r.subscriber
        || a.moderators && r.is_boss()
        || a.gifters && r.gifter
        || a.club && r.club >= a.club_level.max(1)
}

/// Whether their messages are read. Outside TikTok nothing says who follows, so each platform has its own choice.
pub fn is_heard(q: &Person, c: &Config) -> bool {
    if q.platform == Platform::TikTok {
        return is_read(q.roles, &c.audience);
    }
    match c.platforms.of(q.platform).read.as_str() {
        "subscribers" => q.roles.subscriber || q.roles.is_boss(),
        "moderators" => q.roles.is_boss(),
        "nobody" => false,
        _ => true,
    }
}

/// Whether a rule for that group applies. What is not known does not fire for everyone.
pub fn is_in(r: Roles, group: &str) -> bool {
    match group {
        "" => true,
        "followers" => r.follow,
        "subscribers" => r.subscriber,
        "club" => r.club > 0,
        "gifters" => r.gifter,
        "moderators" => r.is_boss(),
        _ => false,
    }
}

/// The voice chosen for that person or, if they have none, for a gift of that size or for their platform.
pub fn voice_for<'a>(e: &Event, c: &'a Config) -> Option<&'a OwnVoice> {
    c.person_voices
        .iter()
        .find(|v| is(&e.who, &v.who))
        .or_else(|| {
            let Kind::Gift { diamonds, .. } = &e.kind else { return None };
            c.gift_voices.iter().filter(|v| *diamonds >= v.from).max_by_key(|v| v.from)
        })
        .or_else(|| Some(&c.platforms.of(e.who.platform).voice).filter(|v| **v != OwnVoice::default()))
}

/// What a moderator can ask for from the chat.
#[derive(Debug, PartialEq)]
pub enum Command {
    Skip,
    Mute,
    /// Their username, without the @ sign.
    Block(String),
}

pub fn command(message: &str) -> Option<Command> {
    let mut words = message.split_whitespace();
    let (which, who) = (words.next().filter(|w| w.starts_with('!'))?.to_lowercase(), words.next());
    match (languages::command(&which)?, who) {
        _ if words.next().is_some() => None,
        ("skip", None) => Some(Command::Skip),
        ("mute", None) => Some(Command::Mute),
        ("block", Some(who)) => {
            let username = who.trim_start_matches('@').to_lowercase();
            let valid = (1..=40).contains(&username.len()) && username.bytes().all(|b| b.is_ascii_alphanumeric() || b"_.".contains(&b));
            valid.then_some(Command::Block(username))
        }
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn who(id: i64, username: &str, nick: &str) -> Person {
        Person { id, username: username.into(), nick: nick.into(), ..Default::default() }
    }

    #[test]
    fn everyone_is_recognized() {
        let caro = who(7, "caro.x", "𝓒𝓪𝓻𝓸 🔥");
        assert_eq!(entry(&caro), "@caro.x id:7");
        assert_eq!(entry(&who(0, "", " Test ")), "test");
        assert_eq!(entry(&who(7, "", "Ana B")), "ana b id:7");
        for ok in ["@caro.x id:7", "@otro id:7", "id:7", "@caro.x", "caro.x", "@CARO.X", "caro", "Caro", "@caro", "Cáro", "𝓒𝓪𝓻𝓸 🔥"] {
            assert!(is(&caro, ok), "{ok}");
        }
        for bad in ["@caro.x id:8", "caro id:0", "car", "carol", "caro.y", "@", "", "caro 💜"] {
            assert!(!is(&caro, bad), "{bad}");
        }
        // What TikTok did not send can't match anything.
        assert!(!is(&who(0, "", ""), "id:0") && !is(&who(0, "", "🔥"), "@") && !is(&who(0, "", "🔥"), "💜"));
        assert!(is(&who(0, "", "🔥"), "🔥"));
    }

    #[test]
    fn who_is_read() {
        let nobody = Audience { everyone: false, ..Default::default() };
        let r = Roles::default();
        assert!(is_read(r, &Audience::default()) && !is_read(Roles { follow: true, club: 9, ..r }, &nobody));
        let a = Audience { followers: true, club: true, club_level: 5, ..nobody.clone() };
        assert!(is_read(Roles { follow: true, ..r }, &a) && is_read(Roles { club: 5, ..r }, &a));
        assert!(!is_read(Roles { club: 4, subscriber: true, moderator: true, gifter: true, ..r }, &a));
        let a = Audience { club: true, club_level: 0, ..nobody.clone() };
        assert!(!is_read(r, &a)); // without a club it is not "level 0 or higher"
        assert!(is_read(Roles { host: true, ..r }, &Audience { moderators: true, ..nobody.clone() }));
        assert!(is_read(Roles { gifter: true, ..r }, &Audience { gifters: true, ..nobody }));
    }

    #[test]
    fn a_person_voice_beats_a_gift_voice() {
        let voice = |who: &str, from, voice: &str| OwnVoice { who: who.into(), from, voice: voice.into(), ..Default::default() };
        let c = Config {
            person_voices: vec![voice("@ana id:1", 0, "de ana")],
            gift_voices: vec![voice("", 100, "cien"), voice("", 1000, "mil"), voice("", 10, "diez")],
            ..Default::default()
        };
        let gift = |id, diamonds| Event { who: who(id, "", ""), kind: Kind::Gift { gift: 1, name: "Rose".into(), count: 1, diamonds, image: String::new() } };
        let which = |e: Event| voice_for(&e, &c).map(|v| v.voice.as_str());
        assert_eq!(
            [(1, 5000), (2, 5000), (2, 999), (2, 10), (2, 9)].map(|(id, d)| which(gift(id, d))),
            [Some("de ana"), Some("mil"), Some("cien"), Some("diez"), None]
        );
        assert_eq!(which(Event { who: who(2, "", ""), kind: Kind::Chat("5000".into()) }), None);
    }

    #[test]
    fn moderator_commands() {
        assert_eq!(command(" !SALTAR "), Some(Command::Skip));
        assert_eq!(command("!mute"), Some(Command::Mute));
        assert_eq!(command("!bloquear @Ana_1.x"), Some(Command::Block("ana_1.x".into())));
        for nothing in ["", "skip", "!saltar ya", "!bloquear", "!bloquear @", "!bloquear @a b", "!bloquear <b>", "!otra"] {
            assert_eq!(command(nothing), None, "{nothing}");
        }
    }
}

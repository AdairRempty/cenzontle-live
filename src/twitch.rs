//! Twitch's chat, read as its own page does for a visitor without an account: IRC inside a WebSocket. Nothing is ever written in it.
//!
//! Twitch documents the messages, their tags, the `emotes` positions, PING, RECONNECT, `msg_channel_suspended`, and that joining a
//! channel that does not exist gets no answer at all. The libraries twitch-irc and tmi (Rust), tmi.js, dank-twitch-irc and twurple
//! (JavaScript) and twitchAPI (Python) agree with it. What they had to find out by themselves:
//! - The anonymous name, `justinfan` and a number, which needs no password. All of them that offer it agree, and Twitch does not
//!   document it: it could stop working one day.
//! - `emotes` counts characters (code points), without what surrounds a `/me`, and sometimes it points outside the message.
//! - `founder` instead of `subscriber`, for the first ones who subscribed. Twitch announced `lead_moderator` in its forum.

use crate::connection::Phase;
use crate::network::{Server, Socket};
use crate::platforms::{End, Listener, Platform, USER_AGENT};
use crate::tiktok::{Event, Kind, Person, Roles};
use std::time::{Duration, Instant};

/// Twitch answers in under a second when the channel exists, and never if it doesn't.
const JOIN_PATIENCE: Duration = Duration::from_secs(15);
/// In a quiet chat Twitch says nothing for minutes. After this long, it is asked whether it is still there.
const SILENCE: Duration = Duration::from_secs(60);
const ANSWER_PATIENCE: Duration = Duration::from_secs(15);
/// The standard allows 8 KB of tags, and a message has up to 500 characters.
const MAX_LINE: usize = 16 * 1024;
/// What some programs add so that Twitch accepts the same message twice. It can't be seen or said.
const FILLING: [char; 2] = ['\u{E0000}', '\u{34F}'];
/// Pages of Twitch that look like the address of a channel.
const NOT_CHANNELS: [&str; 11] = ["directory", "videos", "settings", "downloads", "search", "jobs", "turbo", "subscriptions", "wallet", "inventory", "drops"];

pub fn channel(typed: &str) -> Option<String> {
    let typed = typed.trim().to_ascii_lowercase();
    let address = typed.strip_prefix("https://").or(typed.strip_prefix("http://"));
    let name = match address.unwrap_or(&typed).split_once('/') {
        None if address.is_some() => return None,
        None => typed.strip_prefix('@').unwrap_or(&typed),
        Some(("" | "twitch.tv" | "www.twitch.tv" | "m.twitch.tv" | "dashboard.twitch.tv", path)) => {
            let mut parts = path.split(['?', '#']).next()?.split('/').filter(|p| !p.is_empty());
            match parts.next()? {
                "popout" | "embed" | "moderator" | "u" => parts.next()?,
                page if NOT_CHANNELS.contains(&page) => return None,
                name => name,
            }
        }
        Some(_) => return None,
    };
    let valid = (3..=25).contains(&name.len()) && name.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'_');
    valid.then(|| name.into())
}

/// `@tags :nick!user@host COMMAND target :text`. Only the command is always there.
#[derive(Default)]
struct Line<'a> {
    tags: &'a str,
    nick: &'a str,
    command: &'a str,
    /// What goes between the command and the text.
    middle: &'a str,
    text: &'a str,
}

impl<'a> Line<'a> {
    fn read(line: &'a str) -> Self {
        let mut l = Line::default();
        let mut rest = line.trim_end_matches('\r');
        if let Some(r) = rest.strip_prefix('@') {
            (l.tags, rest) = r.split_once(' ').unwrap_or_default();
        }
        if let Some(r) = rest.trim_start().strip_prefix(':') {
            let (from, r) = r.split_once(' ').unwrap_or_default();
            (l.nick, rest) = (from.split_once('!').unwrap_or_default().0, r);
        }
        let (start, text) = rest.split_once(" :").unwrap_or((rest, ""));
        let (command, middle) = start.trim().split_once(' ').unwrap_or((start.trim(), ""));
        Line { command, middle, text, ..l }
    }

    /// As it came. Empty if it is not there, which is what Twitch also does with what it does not know.
    fn tag(&self, name: &str) -> &'a str {
        self.tags.split(';').filter_map(|t| t.split_once('=')).find(|t| t.0 == name).unwrap_or_default().1
    }

    fn is_about(&self, channel: &str) -> bool {
        self.middle.split(' ').next_back().and_then(|c| c.strip_prefix('#')) == Some(channel)
    }
}

fn unescape(value: &str) -> String {
    let mut chars = value.chars();
    let mut plain = String::with_capacity(value.len());
    while let Some(c) = chars.next() {
        plain.extend(if c != '\\' {
            Some(c)
        } else {
            chars.next().map(|c| match c {
                ':' => ';',
                's' => ' ',
                'n' => '\n',
                'r' => '\r',
                c => c,
            })
        });
    }
    plain
}

/// The message without its emotes, whose names mean nothing aloud. `emotes` is `id:first-last,first-last/id:first-last`.
fn without_emotes(text: &str, emotes: &str) -> String {
    let mut ranges: Vec<(usize, usize)> = emotes
        .split('/')
        .filter_map(|e| e.split_once(':'))
        .flat_map(|e| e.1.split(','))
        .filter_map(|r| r.split_once('-'))
        .filter_map(|(first, last)| Some((first.parse().ok()?, last.parse().ok()?)))
        .collect();
    ranges.sort_unstable();
    let mut ranges = ranges.into_iter().peekable();
    let mut place = 0;
    let mut words = Vec::new();
    for word in text.split(' ') {
        let (first, last) = (place, place + word.chars().count().max(1) - 1);
        place += word.chars().count() + 1;
        while ranges.next_if(|r| r.0 < first).is_some() {}
        // An emote is always a whole word: if the positions came wrong, better to read one too many than to cut what they said.
        if ranges.peek() != Some(&(first, last)) {
            words.push(word);
        }
    }
    let visible: String = words.join(" ").chars().map(|c| if c.is_control() { ' ' } else { c }).filter(|c| !FILLING.contains(c)).collect();
    visible.split_whitespace().collect::<Vec<_>>().join(" ")
}

fn message(l: &Line) -> Option<Event> {
    // In a shared chat, what was said in the channels of others also arrives. Their moderators are others too.
    let from = l.tag("source-room-id");
    if !from.is_empty() && from != l.tag("room-id") {
        return None;
    }
    let text = l.text.strip_prefix("\u{1}ACTION ").map_or(l.text, |t| t.trim_end_matches('\u{1}'));
    let text = without_emotes(text, l.tag("emotes"));
    if text.is_empty() || l.nick.is_empty() {
        return None;
    }
    let badge = |names: &[&str]| l.tag("badges").split(',').any(|b| names.contains(&b.split('/').next().unwrap_or_default()));
    let roles = Roles {
        host: badge(&["broadcaster"]),
        moderator: l.tag("mod") == "1" || badge(&["moderator", "lead_moderator"]),
        subscriber: l.tag("subscriber") == "1" || badge(&["subscriber", "founder"]),
        ..Roles::default()
    };
    let (id, nick) = (l.tag("user-id"), unescape(l.tag("display-name")));
    let who = Person {
        id: if id.is_empty() { 0 } else { Platform::Twitch.id(id) },
        nick: if nick.trim().is_empty() { l.nick.into() } else { nick.trim().into() },
        username: l.nick.into(),
        roles,
        ..Default::default()
    };
    Some(Event { who, kind: Kind::Chat(text) })
}

#[derive(Debug, PartialEq)]
enum Heard {
    Nothing,
    /// To be answered with the same.
    Ping(String),
    /// Twitch let us in, but not yet in the channel.
    Welcome,
    Joined,
    Said(Event),
    Over(End),
}

fn hear(line: &str, channel: &str) -> Heard {
    if line.len() > MAX_LINE {
        return Heard::Nothing;
    }
    let l = Line::read(line);
    match l.command {
        "PING" => Heard::Ping(l.text.into()),
        "001" => Heard::Welcome,
        "ROOMSTATE" | "366" if l.is_about(channel) => Heard::Joined,
        "PRIVMSG" if l.is_about(channel) => message(&l).map_or(Heard::Nothing, Heard::Said),
        "RECONNECT" => Heard::Over(End::Temporary("it asked to connect again.".into())),
        "NOTICE" => match l.tag("msg-id") {
            "msg_channel_suspended" | "tos_ban" | "msg_room_not_found" if l.is_about(channel) => {
                Heard::Over(End::Permanent(format!("the channel “{channel}” is closed, by Twitch or by its owner.")))
            }
            // The only ones without a channel or a number are about the sign-in.
            "" if l.middle == "*" => {
                crate::console(&format!("Twitch: {}", l.text));
                Heard::Over(End::Refused("it is not letting anyone read its chat without an account right now.".into(), None))
            }
            _ => Heard::Nothing,
        },
        _ => Heard::Nothing,
    }
}

pub fn read(channel: &str, o: &mut dyn Listener) -> End {
    read_from(&Platform::Twitch.server("irc-ws.chat.twitch.tv"), channel, o, SILENCE, ANSWER_PATIENCE)
}

fn read_from(server: &Server, channel: &str, o: &mut dyn Listener, silence: Duration, answer_patience: Duration) -> End {
    let failed = |what: &str, e: String| {
        crate::console(&format!("Twitch: {e}"));
        // It did answer, to say no.
        if e.starts_with("connection refused: HTTP 4") {
            End::Refused("it is not letting the app in right now.".into(), None)
        } else {
            End::Temporary(what.into())
        }
    };
    let mut socket = match Socket::open(server, "/", &[("User-Agent", USER_AGENT)]) {
        Ok(s) => s,
        Err(e) => return failed("its chat could not be reached.", e),
    };
    let lost = |e| failed("the connection was lost.", e);
    let mut random = [0; 4];
    _ = getrandom::fill(&mut random); // any number will do
    let nick = format!("NICK justinfan{}", 10_000 + u32::from_le_bytes(random) % 90_000);
    for line in ["CAP REQ :twitch.tv/tags twitch.tv/commands", &nick, &format!("JOIN #{channel}")] {
        if let Err(e) = socket.send_text(line) {
            return lost(e);
        }
    }
    let start = Instant::now();
    let (mut welcome, mut joined) = (false, false);
    let mut last_data = Instant::now();
    let mut asked: Option<Instant> = None;
    loop {
        let data = match socket.receive() {
            Ok(d) => d,
            Err(e) => return lost(e),
        };
        if let Some(data) = data {
            (last_data, asked) = (Instant::now(), None);
            for line in String::from_utf8_lossy(&data).split('\n') {
                match hear(line, channel) {
                    Heard::Nothing => {}
                    Heard::Ping(text) => {
                        if let Err(e) = socket.send_text(&format!("PONG :{text}")) {
                            return lost(e);
                        }
                    }
                    Heard::Welcome => welcome = true,
                    Heard::Joined => {
                        if !joined {
                            o.phase(Phase::Live);
                        }
                        joined = true;
                    }
                    Heard::Said(event) => o.event(event),
                    Heard::Over(end) => return end,
                }
            }
        }
        if !o.follow() {
            return End::Cancelled;
        }
        if !joined && start.elapsed() > JOIN_PATIENCE {
            // Now and then it also stays silent about one that does exist, so it is not given up for good.
            return if welcome {
                End::Refused(format!("it can't find the channel “{channel}”. Check that it is written the same as in its address."), None)
            } else {
                End::Temporary("its chat does not answer.".into())
            };
        }
        match asked {
            Some(when) if when.elapsed() > answer_patience => return End::Temporary("its chat stopped answering.".into()),
            None if last_data.elapsed() > silence => {
                if let Err(e) = socket.send_text("PING :cenzontle") {
                    return lost(e);
                }
                asked = Some(Instant::now());
            }
            _ => {}
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::net::TcpListener;
    use tungstenite::Message;

    const ANA: &str = "@badge-info=subscriber/22;badges=moderator/1,subscriber/12;display-name=Ana;emotes=;mod=1;room-id=1;subscriber=1;user-id=77";

    fn said(tags: &str, text: &str) -> Option<Event> {
        match hear(&format!("@{tags} :ana!ana@ana.tmi.twitch.tv PRIVMSG #rose :{text}\r"), "rose") {
            Heard::Said(e) => Some(e),
            Heard::Nothing => None,
            other => panic!("{other:?}"),
        }
    }

    fn text(tags: &str, text: &str) -> Option<String> {
        said(tags, text).map(|e| match e.kind {
            Kind::Chat(t) => t,
            other => panic!("{other:?}"),
        })
    }

    #[test]
    fn a_channel_can_be_typed_or_pasted() {
        for typed in [
            "rose_12",
            " @Rose_12 ",
            "twitch.tv/rose_12",
            "https://www.twitch.tv/Rose_12?x=y",
            "HTTP://M.TWITCH.TV/rose_12/",
            "https://www.twitch.tv/rose_12/videos#top",
            "https://www.twitch.tv/popout/rose_12/chat?popout=",
            "/popout/rose_12/chat",
            "https://dashboard.twitch.tv/u/rose_12/stream-manager",
        ] {
            assert_eq!(channel(typed).as_deref(), Some("rose_12"), "{typed}");
        }
    }

    #[test]
    fn what_is_not_a_channel_is_not_accepted() {
        let long = "a".repeat(26);
        for typed in [
            "",
            "@",
            "ab",
            &long,
            "ro se",
            "rosé",
            "rose\r\nJOIN #other",
            "#rose",
            "kick.com/rose",
            "https://www.youtube.com/@rose",
            "https://twitch.tv.example.com/rose",
            "https://rose",
            "twitch.tv",
            "https://www.twitch.tv/",
            "https://www.twitch.tv/directory/all",
            "https://www.twitch.tv/videos/123456",
            "twitch.tv/popout",
        ] {
            assert_eq!(channel(typed), None, "{typed}");
        }
    }

    #[test]
    fn a_message_says_who_and_what() {
        let e = said(&ANA[1..], "hello: how are you? :)").unwrap();
        assert_eq!(e.kind, Kind::Chat("hello: how are you? :)".into()));
        assert_eq!((e.who.nick.as_str(), e.who.username.as_str(), e.who.photo.as_str()), ("Ana", "ana", ""));
        assert_eq!(e.who.id, Platform::Twitch.id("77"));
        assert_eq!(e.who.roles, Roles { moderator: true, subscriber: true, ..Roles::default() });
    }

    #[test]
    fn badges_say_what_they_are() {
        let roles = |tags| said(tags, "hi").unwrap().who.roles;
        assert_eq!(roles("badges=broadcaster/1,founder/0;mod=0;subscriber=0"), Roles { host: true, subscriber: true, ..Roles::default() });
        assert_eq!(roles("badges=lead_moderator/1;mod=0"), Roles { moderator: true, ..Roles::default() });
        assert_eq!(roles("badges=vip/1,sub-gifter/5,moderator-fan/1;mod=0"), Roles::default());
        assert_eq!(roles("badges=;mod=1"), Roles { moderator: true, ..Roles::default() });
    }

    #[test]
    fn a_name_can_have_odd_characters() {
        let nick = |tags| said(tags, "hi").unwrap().who.nick;
        assert_eq!(nick("display-name=花子"), "花子");
        assert_eq!(nick(r"display-name=\sA\sB\:C\\D\n\"), "A B;C\\D");
        assert_eq!(nick(r"display-name=\s"), "ana", "without a name, the one of their address");
        assert_eq!(nick("x=1"), "ana");
    }

    #[test]
    fn emotes_are_not_read() {
        assert_eq!(text("emotes=25:0-4,12-16/1902:6-10", "Kappa Keepo Kappa hello").as_deref(), Some("hello"));
    }

    #[test]
    fn emotes_count_characters_and_not_bytes() {
        assert_eq!(text("emotes=25:8-12", "😀 ñandú Kappa 👨‍👩‍👧").as_deref(), Some("😀 ñandú 👨‍👩‍👧"));
        assert_eq!(text("emotes=1:0-1/2:3-7,14-18", ":) Kappa hola Kappa").as_deref(), Some("hola"));
    }

    #[test]
    fn a_message_with_only_emotes_is_not_said() {
        assert_eq!(text("emotes=25:0-4,6-10", "Kappa Kappa"), None);
        assert_eq!(text("emotes=25:0-4", "Kappa \u{E0000}"), None);
        assert_eq!(text("emotes=", " \u{34F} "), None);
        assert_eq!(text("emotes=", ""), None);
    }

    #[test]
    fn wrong_positions_do_not_cut_what_was_said() {
        for emotes in ["25:1-5", "25:0-400", "25:4-0", "25:99-103", "25:18446744073709551615-18446744073709551616", "25:-", "25", ":,/,:-", "25:0-4294967296"] {
            assert_eq!(text(&format!("emotes={emotes}"), "hello there").as_deref(), Some("hello there"), "{emotes}");
        }
    }

    #[test]
    fn what_someone_does_is_read_without_its_marks() {
        assert_eq!(text("emotes=25:7-11", "\u{1}ACTION dances Kappa\u{1}").as_deref(), Some("dances"));
        assert_eq!(text("emotes=", "\u{1}ACTION \u{1}"), None);
        assert_eq!(text("emotes=", "a\u{1}b\u{7}").as_deref(), Some("a b"));
    }

    #[test]
    fn a_shared_chat_only_reads_its_own_people() {
        assert_eq!(text("room-id=1;source-room-id=2", "hi"), None);
        assert_eq!(text("room-id=1;source-room-id=1", "hi").as_deref(), Some("hi"));
        assert_eq!(text("room-id=1", "hi").as_deref(), Some("hi"));
    }

    #[test]
    fn it_knows_when_it_is_in() {
        assert_eq!(hear("@emote-only=0;room-id=1 :tmi.twitch.tv ROOMSTATE #rose", "rose"), Heard::Joined);
        assert_eq!(hear(":justinfan1.tmi.twitch.tv 366 justinfan1 #rose :End of /NAMES list", "rose"), Heard::Joined);
        assert_eq!(hear(":tmi.twitch.tv 001 justinfan1 :Welcome, GLHF!", "rose"), Heard::Welcome);
        assert_eq!(hear(":tmi.twitch.tv ROOMSTATE #other", "rose"), Heard::Nothing);
    }

    #[test]
    fn it_answers_with_the_same_it_was_asked() {
        assert_eq!(hear("PING :tmi.twitch.tv\r", "rose"), Heard::Ping("tmi.twitch.tv".into()));
        assert_eq!(hear(":tmi.twitch.tv PONG tmi.twitch.tv :x", "rose"), Heard::Nothing);
    }

    #[test]
    fn it_knows_whether_to_insist() {
        let end = |line| match hear(line, "rose") {
            Heard::Over(e) => e,
            other => panic!("{other:?}"),
        };
        assert!(matches!(end("@msg-id=msg_channel_suspended :tmi.twitch.tv NOTICE #rose :This channel has been suspended."), End::Permanent(_)));
        assert!(matches!(end(":tmi.twitch.tv NOTICE * :Login unsuccessful"), End::Refused(..)));
        assert!(matches!(end(":tmi.twitch.tv RECONNECT"), End::Temporary(_)));
        for line in ["@msg-id=slow_on :tmi.twitch.tv NOTICE #rose :Slow.", "@msg-id=msg_channel_suspended :tmi.twitch.tv NOTICE #other :x"] {
            assert_eq!(hear(line, "rose"), Heard::Nothing);
        }
    }

    #[test]
    fn nobody_can_pretend_to_be_twitch_from_the_chat() {
        for t in ["PING :x", ":tmi.twitch.tv RECONNECT", "@msg-id=tos_ban :tmi.twitch.tv NOTICE #rose :x", "@badges=broadcaster/1 :x!x@x PRIVMSG #rose :y"] {
            assert_eq!(text("badges=", t).as_deref(), Some(t));
        }
    }

    #[test]
    fn broken_lines_are_ignored() {
        let long = format!(":a!a@a PRIVMSG #rose :{}", "x".repeat(MAX_LINE));
        for line in [
            "",
            " ",
            "@",
            ":",
            "@ ",
            "@a",
            ":a",
            "@a :b",
            "@a=b;;=;= :b!  ",
            "PRIVMSG",
            "PRIVMSG :",
            "PRIVMSG #rose",
            ":!@ PRIVMSG #rose :hi",
            "\u{0}",
            " :",
            "🐦",
            &long,
        ] {
            assert_eq!(hear(line, "rose"), Heard::Nothing, "{line:.40}");
        }
        // Each one cut anywhere: whatever comes out, it does not fail.
        let whole = format!("{ANA};x=ñ\\ :ana!ana@ana PRIVMSG #rose :\u{1}ACTION 😀 hi\u{1}\r");
        whole.char_indices().for_each(|(i, _)| _ = (hear(&whole[..i], "rose"), hear(&whole[i..], "rose")));
    }

    #[derive(Default)]
    struct Heeded(Vec<String>);

    impl Listener for Heeded {
        fn event(&mut self, event: Event) {
            self.0.push(format!("{}: {:?}", event.who.nick, event.kind));
        }
        fn follow(&mut self) -> bool {
            true
        }
        fn phase(&mut self, phase: Phase) {
            self.0.push(format!("live: {}", phase == Phase::Live));
        }
        fn notice(&mut self, _: &str) {}
    }

    #[test]
    fn it_only_enters_answers_and_listens() {
        let door = TcpListener::bind("127.0.0.1:0").unwrap();
        let server = Server { host: "127.0.0.1".into(), port: door.local_addr().unwrap().port(), safe: false };
        let twitch = std::thread::spawn(move || {
            let mut ws = tungstenite::accept(door.accept().unwrap().0).unwrap();
            let hear = |ws: &mut tungstenite::WebSocket<_>| ws.read().unwrap().to_string();
            let mut heard: Vec<_> = (0..3).map(|_| hear(&mut ws)).collect();
            ws.send(Message::text(format!(":t ROOMSTATE #rose\r\n:t 366 x #rose :End\r\n{ANA} :ana!a@a PRIVMSG #rose :hello\r\nPING :1 2\r\n"))).unwrap();
            heard.extend((0..2).map(|_| hear(&mut ws)));
            // It stays connected without answering.
            _ = ws.read();
            heard
        });
        let mut o = Heeded::default();
        let end = read_from(&server, "rose", &mut o, Duration::from_millis(100), Duration::from_millis(100));
        assert_eq!(end, End::Temporary("its chat stopped answering.".into()));
        assert_eq!(o.0, ["live: true", "Ana: Chat(\"hello\")"]);
        let heard = twitch.join().unwrap();
        let number = heard[1].strip_prefix("NICK justinfan").unwrap();
        assert!(number.len() == 5 && number.bytes().all(|b| b.is_ascii_digit()));
        assert_eq!([&heard[0], &heard[2], &heard[3], &heard[4]], ["CAP REQ :twitch.tv/tags twitch.tv/commands", "JOIN #rose", "PONG :1 2", "PING :cenzontle"]);
    }

    #[test]
    fn whatever_arrives_it_goes_on() {
        let tags = ANA.replace("emotes=", "emotes=25:0-4,6-10/1902:12-14");
        let whole = format!("{tags};reply-parent-msg-id=1 :ana!ana@ana.tmi.twitch.tv PRIVMSG #rose :Kappa Kappa ñu \u{1}ACTION x\u{1}\r");
        crate::damage::damage(whole.as_bytes(), |data| drop(hear(&String::from_utf8_lossy(data), "rose")));
    }
}

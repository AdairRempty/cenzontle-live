//! Kick's chat, as whoever opens the page without signing in receives it. See `platforms`.
//!
//! None of it is documented by Kick. It was learnt from what others published, without copying their code: kick-live-chat 0.2.1,
//! kickpython 1.1.0, kick-api 0.1.9 (Rust), @retconned/kick-js 0.8.0, kichat.js 1.0.4 and kick-chat 1.0.1.
//! - All agree: the number of the chat comes with the public data of the channel (`chatroom.id`; four of them ask at the same address as
//!   here), and the chat goes through Pusher, whose protocol is public, in the channel `chatrooms.<number>.v2`, with JSON inside a string.
//! - Kick changed its Pusher key in October 2026, and the previous one ends in error 4001. Only the two published after that have the
//!   new one, and both ask Kick for the current one every time. Here it is asked for only if the known one no longer works.
//! - Some addresses carry `-` where the name carries `_`, and others keep it: both are tried.
//! - Kick turns away many programs that are not a browser, and most of these pass for one. Not here: if Kick says no, it is no.

use crate::connection::Phase;
use crate::network::{Api, Socket};
use crate::platforms::{End, Listener, Platform, USER_AGENT};
use crate::tiktok::{Event, Kind, Person, Roles};
use serde_json::{Value, json};
use std::convert::Infallible;
use std::sync::Mutex;
use std::time::{Duration, Instant};

/// More than Kick allows.
const MAX_NAME: usize = 50;
/// Pages of Kick that are not a channel.
const NOT_CHANNELS: [&str; 10] = ["api", "browse", "categories", "category", "clips", "dashboard", "following", "popout", "search", "video"];
/// How long the chat has to let the app in.
const MAX_ENTRY: Duration = Duration::from_secs(15);
/// How long it can be quiet before asking whether it is still there, unless it says less.
const MAX_SILENCE_S: u64 = 120;
const MAX_ANSWER: Duration = Duration::from_secs(30);
/// Whoever is told to come back at once, but had barely come in, waits like everybody else.
const BRIEF: Duration = Duration::from_secs(5);
const REFUSED: &str = "it did not let the app in. It does that with what is not a browser.";
const CHANGED: &str = "it changed how its chat works. There may be a newer version of the app that can read it.";

/// Which of Pusher's customers Kick is. Its page shows it to everybody: it opens nothing private.
#[derive(Clone, Debug, PartialEq)]
struct Key {
    app: String,
    cluster: String,
}

/// What lasts from one connection to the next. Asking Kick again after every cut would only give it a reason to say no.
struct Known {
    /// Whose chat, and its number.
    room: Option<(String, u64)>,
    key: Option<Key>,
}

static KNOWN: Mutex<Known> = Mutex::new(Known { room: None, key: None });

/// Why the chat was cut, when there is something better to do than waiting.
#[derive(Debug, PartialEq)]
enum Cut {
    OldKey,
    /// Its server asks to come back at once.
    Again,
}

/// What Pusher says.
#[derive(Debug, PartialEq)]
enum Said {
    /// With how long it can be quiet, in seconds.
    Hello(u64),
    Inside,
    Denied,
    Ping,
    Closed(u16),
    Chat(Event),
    Other,
}

pub fn channel(typed: &str) -> Option<String> {
    let typed = typed.trim().to_ascii_lowercase();
    let address = typed.strip_prefix("https://").or_else(|| typed.strip_prefix("http://")).unwrap_or(&typed);
    let name = match address.split_once('/') {
        Some(("kick.com" | "www.kick.com" | "player.kick.com", path)) => {
            let first = path.strip_prefix("popout/").unwrap_or(path).split(['/', '?', '#']).next()?;
            Some(first).filter(|n| !NOT_CHANNELS.contains(n))?
        }
        Some(_) => return None,
        None => address,
    };
    let name = name.strip_prefix('@').unwrap_or(name);
    let good = (1..=MAX_NAME).contains(&name.len()) && name.bytes().all(|b| b.is_ascii_alphanumeric() || matches!(b, b'-' | b'_'));
    good.then(|| name.into())
}

pub fn read(channel: &str, o: &mut dyn Listener) -> End {
    let Err(end) = attempt(channel, o);
    end
}

fn attempt(channel: &str, o: &mut dyn Listener) -> Result<Infallible, End> {
    let known = KNOWN.lock().unwrap().room.clone().filter(|(whose, _)| whose == channel);
    let room = match known {
        Some((_, room)) => room,
        None => {
            let (room, live) = match find(channel) {
                Err(End::Permanent(_)) if channel.contains('_') => find(&channel.replace('_', "-")),
                found => found,
            }?;
            KNOWN.lock().unwrap().room = Some((channel.into(), room));
            if !live {
                o.notice(&format!("Kick: {channel} is not live yet, but its chat is read anyway."));
            }
            room
        }
    };
    let key = KNOWN.lock().unwrap().key.clone();
    let mut key = key.unwrap_or_else(|| Key { app: "34bf7a0ff419a2a775b9".into(), cluster: "us2".into() });
    let mut asked = false;
    loop {
        let start = Instant::now();
        match listen(&key, room, o)? {
            Cut::OldKey if !asked => {
                asked = true;
                key = current_key()?;
                KNOWN.lock().unwrap().key = Some(key.clone());
            }
            Cut::OldKey => {
                KNOWN.lock().unwrap().key = None;
                return Err(End::Refused(CHANGED.into(), None));
            }
            Cut::Again if start.elapsed() > BRIEF => {}
            Cut::Again => return Err(lost("asked to come back too soon")),
        }
        if !o.follow() {
            return Err(End::Cancelled);
        }
        o.phase(Phase::Connecting);
    }
}

/// The technical detail goes to the console only.
fn temporary(what: &str) -> impl Fn(String) -> End {
    move |e| {
        crate::console(&format!("Kick: {what} {e}"));
        End::Temporary(what.into())
    }
}

fn lost(detail: &str) -> End {
    temporary("the connection to its chat was lost.")(detail.into())
}

/// The number of its chat, and whether it is live.
fn find(channel: &str) -> Result<(u64, bool), End> {
    let server = Platform::Kick.server("kick.com");
    let url = server.url("http", &format!("/api/v2/channels/{channel}"));
    let (r, _) = Api::new().visit(&url, USER_AGENT, None).map_err(temporary("there is no connection to it."))?;
    look(r.state, r.wait, &r.body)
}

fn look(state: u16, wait: Option<u64>, body: &[u8]) -> Result<(u64, bool), End> {
    let refused = |reason: &str| {
        crate::console(&format!("Kick: refused with {state}, wait {wait:?}"));
        End::Refused(reason.into(), wait.map(|s| s.try_into().unwrap_or(u32::MAX)))
    };
    // The check for robots is a page, whatever number it comes with.
    let page = body.trim_ascii_start().starts_with(b"<");
    match state {
        404 => Err(End::Permanent("that channel does not exist. Check how its name is written.".into())),
        429 => Err(refused("it asks to wait, because it was asked too many times.")),
        401 | 403 => Err(refused(REFUSED)),
        200 | 503 if page => Err(refused(REFUSED)),
        200 => {
            let v: Value = serde_json::from_slice(body).unwrap_or_default();
            let room = v["chatroom"]["id"].as_u64().filter(|&n| n > 0);
            room.map(|n| (n, v["livestream"]["is_live"] == true)).ok_or_else(|| temporary("it answered something unexpected.")("no chatroom".into()))
        }
        _ => Err(temporary("it has a problem right now.")(format!("state {state}"))),
    }
}

/// Asks for the key as its page does every time it is opened.
fn current_key() -> Result<Key, End> {
    let mut id = [0; 16];
    _ = getrandom::fill(&mut id);
    let id = format!("{:032x}", (u128::from_le_bytes(id) & !(0xf << 76) & !(0x3 << 62)) | 0x4 << 76 | 0x2 << 62);
    let id = [&id[..8], &id[8..12], &id[12..16], &id[16..20], &id[20..]].join("-");
    // "web" is the kind of chat it asks for, the only one the references know. Who asks is in the USER_AGENT.
    let body = json!({"client": {"id": id, "type": "web"}, "capabilities": {"accepted_providers": [{"provider": "pusher"}]}});
    let url = Platform::Kick.server("web.kick.com").url("http", "/api/v1/realtime/connection");
    let (r, _) = Api::new().visit(&url, USER_AGENT, Some(&body)).map_err(temporary("there is no connection to it."))?;
    read_key(&r.body).ok_or_else(|| {
        crate::console(&format!("Kick: no key, state {}", r.state));
        End::Refused(CHANGED.into(), r.wait.and_then(|s| s.try_into().ok()))
    })
}

fn read_key(body: &[u8]) -> Option<Key> {
    let v: Value = serde_json::from_slice(body).ok()?;
    let one = v["data"]["connections"].as_array()?.iter().find(|c| c["provider"] == "pusher")?;
    // They end up in the address of a server: nothing strange may get in.
    let good = |name: &str| one["credentials"][name].as_str().filter(|t| (1..=40).contains(&t.len()) && t.bytes().all(|b| b.is_ascii_alphanumeric()));
    Some(Key { app: good("app_key")?.into(), cluster: good("cluster")?.into() })
}

/// Stays in the chat until it is cut.
fn listen(key: &Key, room: u64, o: &mut dyn Listener) -> Result<Cut, End> {
    let server = Platform::Kick.server(&format!("ws-{}.pusher.com", key.cluster));
    let path = format!("/app/{}?protocol=7&client=cenzontle-live&version={}", key.app, env!("CARGO_PKG_VERSION"));
    let mut socket = Socket::open(&server, &path, &[("User-Agent", USER_AGENT)]).map_err(temporary("could not open its chat."))?;
    let (start, mut entered) = (Instant::now(), false);
    // Since something last arrived, and whether it was asked if it is still there.
    let (mut heard, mut asked) = (Instant::now(), false);
    let mut silence = Duration::from_secs(MAX_SILENCE_S);
    let failed = |e: String| lost(&e);
    loop {
        if !o.follow() {
            return Err(End::Cancelled);
        }
        let data = match socket.receive() {
            Ok(data) => data,
            Err(e) => {
                crate::console(&format!("Kick: {e}"));
                return closed(code(&e));
            }
        };
        if let Some(data) = data {
            (heard, asked) = (Instant::now(), false);
            match said(&data) {
                Said::Hello(seconds) => {
                    silence = Duration::from_secs(seconds);
                    let enter = json!({"event": "pusher:subscribe", "data": {"auth": "", "channel": format!("chatrooms.{room}.v2")}});
                    socket.send_text(&enter.to_string()).map_err(failed)?;
                }
                Said::Inside if !entered => {
                    entered = true;
                    o.phase(Phase::Live);
                }
                Said::Denied => {
                    KNOWN.lock().unwrap().room = None;
                    return Err(End::Refused("it did not let the app into this chat.".into(), None));
                }
                Said::Ping => socket.send_text(r#"{"event":"pusher:pong","data":{}}"#).map_err(failed)?,
                Said::Closed(code) => return closed(code),
                Said::Chat(event) => o.event(event),
                Said::Inside | Said::Other => {}
            }
        }
        if !entered && start.elapsed() > MAX_ENTRY {
            return Err(temporary("its chat did not answer.")(String::new()));
        }
        if asked && heard.elapsed() > silence + MAX_ANSWER {
            return Err(lost("it went silent"));
        }
        if !asked && heard.elapsed() > silence {
            asked = true;
            socket.send_text(r#"{"event":"pusher:ping","data":{}}"#).map_err(failed)?;
        }
    }
}

/// The number that `Socket` leaves at the end of the reason, or 0.
fn code(reason: &str) -> u16 {
    reason.rsplit_once('(').and_then(|(_, n)| n.trim_end_matches(')').parse().ok()).unwrap_or(0)
}

/// What each group of Pusher's numbers asks for. <https://pusher.com/docs/channels/library_auth_reference/pusher-websockets-protocol>
fn closed(code: u16) -> Result<Cut, End> {
    match code {
        4001 => Ok(Cut::OldKey),
        // Its group says not to insist, but this one is having too many people at once.
        4004 => Err(End::Refused("too many people are reading chats right now.".into(), None)),
        4000..=4099 => Err(End::Permanent(CHANGED.into())),
        4200..=4299 => Ok(Cut::Again),
        _ => Err(lost(&format!("closed with {code}"))),
    }
}

fn said(data: &[u8]) -> Said {
    let v: Value = serde_json::from_slice(data).unwrap_or_default();
    // The data is almost always more JSON inside a string.
    let inside = || v["data"].as_str().map_or_else(|| v["data"].clone(), |t| serde_json::from_str(t).unwrap_or_default());
    match v["event"].as_str().unwrap_or_default() {
        "pusher:connection_established" => Said::Hello(inside()["activity_timeout"].as_u64().unwrap_or(MAX_SILENCE_S).clamp(10, MAX_SILENCE_S)),
        "pusher_internal:subscription_succeeded" => Said::Inside,
        "pusher:subscription_error" => Said::Denied,
        "pusher:ping" => Said::Ping,
        "pusher:error" => {
            let error = inside();
            crate::console(&format!("Kick: {error}"));
            // The rest are about something that was sent, and the connection goes on.
            error["code"].as_u64().and_then(|c| c.try_into().ok()).filter(|c| (4000..4300).contains(c)).map_or(Said::Other, Said::Closed)
        }
        r"App\Events\ChatMessageEvent" => message(&inside()).map_or(Said::Other, Said::Chat),
        _ => Said::Other,
    }
}

fn message(m: &Value) -> Option<Event> {
    let text = without_emotes(m["content"].as_str()?);
    let sender = &m["sender"];
    let nick = sender["username"].as_str().map(str::trim).filter(|n| !n.is_empty())?;
    if text.is_empty() {
        return None;
    }
    let mut roles = Roles::default();
    for badge in sender["identity"]["badges"].as_array().into_iter().flatten() {
        match badge["type"].as_str() {
            Some("broadcaster") => roles.host = true,
            Some("moderator") => roles.moderator = true,
            Some("subscriber" | "founder") => roles.subscriber = true,
            _ => {}
        }
    }
    let id = match &sender["id"] {
        Value::Number(n) => Platform::Kick.id(&n.to_string()),
        Value::String(t) if !t.is_empty() => Platform::Kick.id(t),
        _ => 0,
    };
    let username = sender["slug"].as_str().filter(|s| !s.is_empty()).map_or_else(|| nick.to_lowercase().replace('_', "-"), String::from);
    Some(Event { who: Person { id, nick: nick.into(), username, roles, ..Default::default() }, kind: Kind::Chat(text) })
}

/// Kick writes its drawings as `[emote:37226:KEKW]`.
fn without_emotes(text: &str) -> String {
    let mut pieces = text.split("[emote:");
    let mut clean = String::from(pieces.next().unwrap_or_default());
    for piece in pieces {
        let end = piece.split_once(']').filter(|(emote, _)| {
            let (number, name) = emote.split_once(':').unwrap_or_default();
            !number.is_empty() && number.bytes().all(|b| b.is_ascii_digit()) && !name.contains('[')
        });
        clean.push_str(if end.is_some() { " " } else { "[emote:" });
        clean.push_str(end.map_or(piece, |(_, rest)| rest));
    }
    clean.split_whitespace().collect::<Vec<_>>().join(" ")
}

#[cfg(test)]
mod tests {
    use super::*;

    fn frame(event: &str, data: Value) -> Vec<u8> {
        json!({"event": event, "channel": "chatrooms.7.v2", "data": data.to_string()}).to_string().into_bytes()
    }

    fn chat(message: Value) -> Said {
        said(&frame(r"App\Events\ChatMessageEvent", message))
    }

    fn sent(text: &str, badges: &[&str]) -> Said {
        let badges: Vec<_> = badges.iter().map(|b| json!({"type": b, "text": "x", "count": 3})).collect();
        let sender = json!({"id": 99, "username": "Ana_Luz", "slug": "ana-luz", "identity": {"color": "#FF0000", "badges": badges}});
        chat(json!({"id": "a-1", "chatroom_id": 7, "content": text, "type": "message", "created_at": "2026-01-01T00:00:00Z", "sender": sender}))
    }

    fn heard(said: Said) -> Event {
        let Said::Chat(event) = said else { panic!("{said:?}") };
        event
    }

    #[test]
    fn a_channel_is_a_name_or_its_address() {
        let same = [
            "Ana_Luz",
            " @ana_luz ",
            "kick.com/ana_luz",
            "kick.com/@ana_luz",
            "HTTPS://Kick.com/Ana_Luz?x=y",
            "http://www.kick.com/ana_luz/",
            "https://kick.com/popout/ana_luz/chat",
            "https://kick.com/ana_luz/videos#a",
            "https://player.kick.com/ana_luz",
        ];
        for typed in same {
            assert_eq!(channel(typed).as_deref(), Some("ana_luz"), "{typed}");
        }
        assert_eq!(channel("ana-luz").as_deref(), Some("ana-luz"));
    }

    #[test]
    fn what_can_not_be_a_channel_is_not_accepted() {
        let long = "a".repeat(MAX_NAME + 1);
        let bad = [
            "",
            "@",
            "ana luz",
            "ánа",
            "kick.com",
            "kick.com/",
            "https://kick.com/?a=b",
            "https://kick.com/popout",
            "https://kick.com/popout/",
            "https://kick.com/category/slots",
            "https://twitch.tv/ana",
            "https://kick.com.evil.com/ana",
            "https://evil.com/kick.com/ana",
            "https://ana@kick.com/ana",
            "ana/../../x",
            "kick.com/../x",
            "ana%2f",
            "ana\r\nHost: x",
            &long,
        ];
        for typed in bad {
            assert_eq!(channel(typed), None, "{typed}");
        }
    }

    #[test]
    fn the_number_of_the_chat_comes_with_the_channel() {
        let page = |v: Value| look(200, None, v.to_string().as_bytes());
        assert_eq!(page(json!({"id": 5, "chatroom": {"id": 7}, "livestream": {"is_live": true}})), Ok((7, true)));
        assert_eq!(page(json!({"id": 5, "chatroom": {"id": 7}, "livestream": null})), Ok((7, false)));
        for strange in [json!({"chatroom": {"id": -7}}), json!({"chatroom": {"id": "7/../8"}}), json!({"chatroom": null}), json!([1]), json!(null)] {
            assert!(matches!(page(strange), Err(End::Temporary(_))));
        }
        assert!(matches!(look(200, None, b"{\"chatroom\":"), Err(End::Temporary(_))));
        assert!(matches!(look(500, None, b"<html>"), Err(End::Temporary(_))));
        assert!(matches!(look(404, None, b""), Err(End::Permanent(_))));
    }

    #[test]
    fn when_kick_says_no_it_is_no() {
        assert_eq!(look(403, None, b"{}"), Err(End::Refused(REFUSED.into(), None)));
        assert_eq!(look(200, None, b"\n <!DOCTYPE html><title>Just a moment...</title>"), Err(End::Refused(REFUSED.into(), None)));
        assert_eq!(look(503, Some(9), b"<html>"), Err(End::Refused(REFUSED.into(), Some(9))));
        assert!(matches!(look(429, Some(120), b""), Err(End::Refused(_, Some(120)))));
        assert!(matches!(look(429, Some(u64::MAX), b""), Err(End::Refused(_, Some(u32::MAX)))));
    }

    #[test]
    fn a_new_key_can_not_lead_elsewhere() {
        let answer = |key: &str, cluster: &str| {
            let other = json!({"provider": "centrifugo", "credentials": {"url": "wss://x"}});
            let pusher = json!({"provider": "pusher", "credentials": {"app_key": key, "cluster": cluster}});
            read_key(json!({"data": {"connections": [other, pusher]}}).to_string().as_bytes())
        };
        assert_eq!(answer("abc123", "eu"), Some(Key { app: "abc123".into(), cluster: "eu".into() }));
        for (key, cluster) in [("", "eu"), ("abc", ""), ("abc", "evil.com/"), ("a/b", "eu"), ("a b", "eu"), (&"a".repeat(41), "eu")] {
            assert_eq!(answer(key, cluster), None);
        }
        for nothing in ["", "<html>", "{}", r#"{"data":{"connections":[]}}"#, r#"{"data":{"connections":[null,7]}}"#] {
            assert_eq!(read_key(nothing.as_bytes()), None);
        }
    }

    #[test]
    fn a_message_says_who_and_what() {
        let event = heard(sent("  hola   a todos ", &[]));
        assert_eq!(event.kind, Kind::Chat("hola a todos".into()));
        assert_eq!((event.who.nick.as_str(), event.who.username.as_str(), event.who.photo.as_str()), ("Ana_Luz", "ana-luz", ""));
        assert_eq!((event.who.id, event.who.roles), (Platform::Kick.id("99"), Roles::default()));
    }

    #[test]
    fn badges_say_what_they_are() {
        let roles = |badges: &[&str]| heard(sent("a", badges)).who.roles;
        assert_eq!(roles(&["broadcaster"]), Roles { host: true, ..Default::default() });
        assert_eq!(roles(&["moderator", "vip"]), Roles { moderator: true, ..Default::default() });
        assert_eq!(roles(&["subscriber"]), Roles { subscriber: true, ..Default::default() });
        assert_eq!(roles(&["founder", "sub_gifter", "verified"]), Roles { subscriber: true, ..Default::default() });
    }

    #[test]
    fn emotes_are_not_read_aloud() {
        for (text, clean) in [
            ("hola [emote:37226:KEKW] a todos", "hola a todos"),
            ("a[emote:1:x][emote:2:y]b", "a b"),
            ("[emote:1:]", ""),
            ("[emote:x:y] [emote:1] [emote::a] [emote:", "[emote:x:y] [emote:1] [emote::a] [emote:"),
            ("[emote:1:[emote:2:y]", "[emote:1:"),
            ("[emote:1:año 😀] ñ", "ñ"),
        ] {
            assert_eq!(without_emotes(text), clean, "{text}");
        }
        assert_eq!(sent("[emote:37226:KEKW] [emote:37226:KEKW]", &[]), Said::Other);
        assert_eq!(sent("   ", &[]), Said::Other);
        // Neither does it take forever.
        assert_eq!(without_emotes(&"[emote:1:".repeat(100_000)).len(), 900_000);
    }

    #[test]
    fn strange_messages_are_left_out_without_falling() {
        for strange in [
            json!(null),
            json!([]),
            json!("a"),
            json!({"content": 7, "sender": {"username": "a"}}),
            json!({"content": "a"}),
            json!({"content": "a", "sender": "x"}),
            json!({"content": "a", "sender": {"id": 1, "username": " "}}),
        ] {
            assert_eq!(chat(strange), Said::Other);
        }
        for raw in [&b""[..], b"{", b"[]", b"7", b"\xff\xfe", b"{\"event\":7}", br#"{"event":"App\\Events\\ChatMessageEvent","data":"{"}"#] {
            assert_eq!(said(raw), Said::Other);
        }
        assert_eq!(said(&vec![b'['; 100_000]), Said::Other);
        let bare = heard(chat(json!({"content": "a", "sender": {"username": "Ana_Luz", "identity": {"badges": [null, 7, {"type": 7}]}}})));
        assert_eq!((bare.who.id, bare.who.username.as_str(), bare.who.roles), (0, "ana-luz", Roles::default()));
    }

    #[test]
    fn everything_else_in_the_chat_is_ignored() {
        for event in ["UserBannedEvent", "MessageDeletedEvent", "PinnedMessageCreatedEvent"] {
            let data = json!({"content": "a", "message": {"content": "a"}, "sender": {"username": "x"}, "user": {"username": "x"}});
            assert_eq!(said(&frame(&format!(r"App\Events\{event}"), data)), Said::Other);
        }
    }

    #[test]
    fn it_understands_pusher() {
        assert_eq!(said(&frame("pusher:connection_established", json!({"socket_id": "1.2", "activity_timeout": 30}))), Said::Hello(30));
        for (says, seconds) in [(json!(0), 10), (json!(99999), 120), (json!("x"), 120), (json!(-1), 120), (json!(null), 120)] {
            assert_eq!(said(&frame("pusher:connection_established", json!({"activity_timeout": says}))), Said::Hello(seconds));
        }
        assert_eq!(said(&frame("pusher_internal:subscription_succeeded", json!({}))), Said::Inside);
        assert_eq!(said(br#"{"event":"pusher:ping","data":{}}"#), Said::Ping);
        assert_eq!(said(br#"{"event":"pusher:error","data":{"code":4001,"message":"x"}}"#), Said::Closed(4001));
        assert_eq!(said(&frame("pusher:error", json!({"code": 4201}))), Said::Closed(4201));
        for harmless in [json!({"code": null}), json!({"code": 4301}), json!({"code": 70000}), json!(null)] {
            assert_eq!(said(&frame("pusher:error", harmless)), Said::Other);
        }
    }

    #[test]
    fn each_goodbye_asks_for_something_else() {
        assert_eq!(code("the server closed the connection (4001)"), 4001);
        assert_eq!([code("Connection reset by peer (os error 104)"), code("the server closed the connection"), code("(99999)")], [0; 3]);
        assert_eq!(closed(4001), Ok(Cut::OldKey));
        assert_eq!(closed(4200), Ok(Cut::Again));
        assert!(matches!(closed(4004), Err(End::Refused(..))));
        assert!(matches!(closed(4009), Err(End::Permanent(_))));
        assert!(matches!((closed(4100), closed(0)), (Err(End::Temporary(_)), Err(End::Temporary(_)))));
    }

    #[test]
    fn whatever_arrives_it_goes_on() {
        let sender = json!({"id": 99, "username": "Ana_Luz", "identity": {"badges": [{"type": "subscriber", "count": 3}]}});
        let whole = frame(r"App\Events\ChatMessageEvent", json!({"id": "a-1", "content": "hi [emote:37:EZ] ñ", "sender": sender}));
        crate::damage::damage(&whole, |data| drop(said(data)));
        let inside = json!({"content": "hi [emote:37:EZ] ñ", "sender": sender}).to_string();
        crate::damage::damage(inside.as_bytes(), |data| drop(message(&serde_json::from_slice(data).unwrap_or_default())));
        for whole in [frame("pusher:error", json!({"code": 4200})), frame("pusher:connection_established", json!({"activity_timeout": 120}))] {
            crate::damage::damage(&whole, |data| drop(said(data)));
        }
    }
}

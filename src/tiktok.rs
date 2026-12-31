//! TikTok LIVE chat protocol, without any network: what is requested, what is sent and how what arrives is
//! parsed. It needs no signing server: the anonymous `ttwid` cookie is enough. Field numbers and parameters
//! taken from piratetok-live-rs (0BSD).
//!
//! The person's data was also compared with TikTokLiveProto (v2 and v3), TikTokLiveJava and gotiktoklive, and
//! with what arrived in three real lives (5192 people):
//! - Seen in lives: id 1, nick 3, photo 9, follow status 22, username 38 and badges 64; in the chat, what they
//!   are to the host 18, and in gifts, 32; gift image 15.1 and 15.21.
//! - Only in the references, which agree: moderator and subscriber.
//! - Only in the references, which agree: questions, super fans (the name of the banner's text) and the number
//!   of a gift streak.
//! - Discarded: 1029 and 1090, which no live brought, and the position in the gifter ranking, which comes
//!   without a number. In gifts the follow status (22) fails: 32 rules there.

use crate::platforms::Platform;
use crate::protobuf::{Fields, Writer};
use flate2::bufread::GzDecoder;
use serde::{Deserialize, Serialize};
use std::io::Read;
use std::time::{Duration, Instant};

pub const USER_AGENT: &str = "Mozilla/5.0 (Windows NT 10.0; Win64; x64; rv:138.0) Gecko/20100101 Firefox/138.0";
pub const HEARTBEAT_MS: u64 = 10_000;
/// Cap when decompressing, in case a corrupt or malicious message arrives.
const MAX_DECOMPRESSED: u64 = 8 * 1024 * 1024;
/// A gift streak closes a few seconds after the last gift. Without news for this long, its end is not coming.
const STREAK_SILENCE: Duration = Duration::from_secs(30);
/// How long a streak already counted is remembered, in case its end arrives late.
const STREAK_MEMORY: Duration = Duration::from_secs(5 * 60);
/// The two notices of the same subscription come almost together.
const SAME_SUBSCRIPTION: Duration = Duration::from_secs(60);
/// More than enough for everyone sending gifts at once; a cap in case strange data arrives.
const MAX_REMEMBERED: usize = 1000;

#[derive(Debug, PartialEq, Clone, Serialize, Deserialize)]
pub struct Event {
    pub who: Person,
    pub kind: Kind,
}

impl Event {
    /// For what happens without anybody from the live doing it.
    pub fn of_nobody() -> Event {
        Event { who: Person::default(), kind: Kind::Follow }
    }
}

#[derive(Debug, Default, PartialEq, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct Person {
    /// 0 = unknown.
    pub id: i64,
    pub nick: String,
    /// The handle, without the @.
    pub username: String,
    /// Address of their photo, or empty. See `image`.
    pub photo: String,
    pub roles: Roles,
    pub platform: Platform,
}

/// What this person is to whoever is live. What TikTok does not say stays false: it is never assumed.
#[derive(Debug, Default, PartialEq, Clone, Copy, Serialize, Deserialize)]
#[serde(default)]
pub struct Roles {
    pub follow: bool,
    pub subscriber: bool,
    pub moderator: bool,
    /// They are the one who is live.
    pub host: bool,
    /// Already sent a gift in this live. `state` sets it, not TikTok.
    pub gifter: bool,
    /// Level in the fan club; 0 = not a member.
    pub club: u8,
}

impl Roles {
    pub fn is_boss(self) -> bool {
        self.moderator || self.host
    }
}

#[derive(Debug, PartialEq, Clone, Serialize, Deserialize)]
pub enum Kind {
    Chat(String),
    /// `gift`: its number in TikTok. `image`: address of its drawing, or empty.
    Gift {
        gift: i64,
        name: String,
        count: i64,
        diamonds: i64,
        image: String,
    },
    /// For a guest or a rival, whose nick is `to`: it is shown, but it is not for whoever is live.
    GiftFor {
        to: String,
        name: String,
        count: i64,
    },
    Likes(i64),
    Follow,
    Share,
    Join,
    /// Months subscribed.
    Subscription(i64),
    /// How many people are watching the live.
    Viewers(i64),
    /// How a battle against other lives is going.
    Battle(Box<crate::battle::Report>),
    End,
}

#[derive(Debug, PartialEq)]
pub enum Failure {
    /// There is no point in retrying.
    Permanent(String),
    /// Not live, but it can start at any moment.
    NotLive,
    /// TikTok gives no cookie until it checks that a person is there.
    Robot,
    Temporary(String),
}

/// Many people paste the whole link: `https://www.tiktok.com/@ana/live?lang=es`
pub fn username(typed: &str) -> Option<String> {
    let name = typed.rsplit('@').next()?.split(['/', '?']).next()?.trim();
    (!name.is_empty()).then(|| name.to_string())
}

pub fn room_path(username: &str) -> String {
    format!(
        "/api-live/user/room?aid=1988&app_name=tiktok_web&device_platform=web_pc&app_language=es\
         &browser_language=es-MX&region=MX&user_is_login=false&uniqueId={}&sourceType=54&staleTime=600000",
        encode(username)
    )
}

/// The room and the number of whoever is live, or 0 if it does not come.
pub fn read_room(state: u16, body: &[u8]) -> Result<(u64, i64), Failure> {
    let Ok(json) = serde_json::from_slice::<serde_json::Value>(body) else {
        return Err(Failure::Temporary(format!("TikTok did not give the live's data (HTTP {state}); it may be limiting this connection")));
    };
    if json["statusCode"] == 19881007 || json["message"] == "user_not_found" {
        return Err(Failure::Permanent("That user does not exist on TikTok.".into()));
    }
    let data = &json["data"];
    let live = data["liveRoom"]["status"].as_i64().or(data["user"]["status"].as_i64());
    let room = data["user"]["roomId"].as_str().and_then(|s| s.parse().ok()).filter(|&s| s != 0);
    match (live, room) {
        (Some(2), Some(room)) => Ok((room, data["user"]["id"].as_str().and_then(|s| s.parse().ok()).unwrap_or(0))),
        (None, _) => Err(Failure::Temporary(format!("unexpected response from TikTok (HTTP {state})"))),
        _ => Err(Failure::NotLive),
    }
}

/// Value of `ttwid` inside a Set-Cookie header.
pub fn read_ttwid(cookie: &str) -> Option<&str> {
    let value = cookie.trim_start().strip_prefix("ttwid=")?.split(';').next()?;
    (!value.is_empty()).then_some(value)
}

pub fn socket_path(room: u64, zone: &str) -> String {
    format!(
        "/webcast/im/ws_proxy/ws_reuse_supplement/?version_code=180800&device_platform=web&cookie_enabled=true\
         &screen_width=1920&screen_height=1080&browser_language=es-MX&browser_platform=Win32&browser_name=Mozilla\
         &browser_version=5.0%20%28Windows%29&browser_online=true&tz_name={}&app_name=tiktok_web&sup_ws_ds_opt=1\
         &update_version_code=2.0.0&compress=gzip&webcast_language=es&ws_direct=1&aid=1988&live_id=12\
         &app_language=es&client_enter=1&room_id={room}&identity=audience&history_comment_count=6\
         &last_rtt=150.000&heartbeat_duration={HEARTBEAT_MS}&resp_content_type=protobuf&did_rule=3",
        encode(zone)
    )
}

fn encode(text: &str) -> String {
    let mut s = String::new();
    for b in text.bytes() {
        if b.is_ascii_alphanumeric() || b"-_.~".contains(&b) {
            s.push(b as char);
        } else {
            s.push_str(&format!("%{b:02X}"));
        }
    }
    s
}

fn frame(kind: &str, id: u64, content: &[u8]) -> Vec<u8> {
    let mut e = Writer::default();
    if id != 0 {
        e = e.integer(2, id);
    }
    e.bytes(6, b"pb").bytes(7, kind.as_bytes()).bytes(8, content).0
}

pub fn heartbeat(room: u64) -> Vec<u8> {
    frame("hb", 0, &Writer::default().integer(1, room).0)
}

pub fn login(room: u64) -> Vec<u8> {
    frame("im_enter_room", 0, &Writer::default().integer(1, room).integer(4, 12).bytes(5, b"audience").bytes(9, b"0").0)
}

/// What has to be remembered from one message to the next, also when the connection drops in between.
#[derive(Default)]
pub struct Memory {
    /// Who is live. 0 if it is not known: then every gift is theirs.
    pub host: i64,
    /// A gift already came with the host as the one it is for.
    says_for_whom: bool,
    streaks: Vec<Streak>,
    /// Who subscribed, whether a super fan notice said it, and when.
    subscriptions: Vec<(i64, bool, Instant)>,
}

/// A gift sent many times in a row. Each notice carries the running total and only the last one says it is the
/// end, so nothing is counted until then.
struct Streak {
    /// Person, gift and number TikTok gives to the streak.
    key: (i64, i64, i64),
    latest: Event,
    /// How many were counted without waiting for the end.
    counted: i64,
    seen: Instant,
}

impl Streak {
    /// What was not counted yet.
    fn rest(&mut self) -> Option<Event> {
        let mut e = self.latest.clone();
        let Kind::Gift { count, diamonds, .. } = &mut e.kind else { return None };
        let (total, before) = (*count, self.counted);
        self.counted = total.max(before);
        if total <= before {
            return None;
        }
        *diamonds = *diamonds / total * (total - before);
        *count = total - before;
        Some(e)
    }
}

impl Memory {
    fn streak(&mut self, e: Event, number: i64, end: bool, now: Instant) -> Option<Event> {
        let Kind::Gift { gift, .. } = e.kind else { return None };
        let key = (e.who.id, gift, number);
        let i = self.streaks.iter().position(|s| s.key == key);
        if end {
            let Some(i) = i else { return Some(e) };
            let mut s = self.streaks.swap_remove(i);
            s.latest = e;
            return s.rest();
        }
        match i {
            Some(i) => (self.streaks[i].latest, self.streaks[i].seen) = (e, now),
            None if self.streaks.len() < MAX_REMEMBERED => self.streaks.push(Streak { key, latest: e, counted: 0, seen: now }),
            None => {}
        }
        None
    }

    /// The gifts whose end is not coming, because it is taking too long or, with `all`, because the connection
    /// dropped. They were paid for: they can't be lost.
    pub fn unfinished(&mut self, all: bool, now: Instant) -> Vec<Event> {
        let silence = |s: &Streak| now.saturating_duration_since(s.seen);
        let gifts = self.streaks.iter_mut().filter(|s| all || silence(s) > STREAK_SILENCE).filter_map(Streak::rest).collect();
        // Without its number, a later streak could be taken for this one.
        self.streaks.retain(|s| s.counted == 0 || s.key.2 != 0 && silence(s) < STREAK_MEMORY);
        gifts
    }

    /// A super fan may be announced in two ways. Several notices of the same kind are different subscriptions.
    fn is_new_subscription(&mut self, id: i64, super_fan: bool, now: Instant) -> bool {
        self.subscriptions.retain(|(_, _, when)| now.saturating_duration_since(*when) < SAME_SUBSCRIPTION);
        let known = id != 0 && self.subscriptions.iter().any(|(i, s, _)| *i == id && (super_fan || *s));
        if !known && self.subscriptions.len() < MAX_REMEMBERED {
            self.subscriptions.push((id, super_fan, now));
        }
        !known
    }
}

/// Parses a socket message: calls `emit` for each event and returns the acknowledgement to send, if TikTok asks
/// for one.
pub fn process(data: &[u8], memory: &mut Memory, mut emit: impl FnMut(Event)) -> Option<Vec<u8>> {
    let (mut id, mut kind, mut content) = (0, &b""[..], &b""[..]);
    for (n, v) in Fields(data) {
        match n {
            2 => id = v.integer() as u64,
            7 => kind = v.bytes(),
            8 => content = v.bytes(),
            _ => {}
        }
    }
    if kind != b"msg" {
        return None;
    }

    let mut decompressed = Vec::new();
    if content.starts_with(&[0x1f, 0x8b]) {
        GzDecoder::new(content).take(MAX_DECOMPRESSED).read_to_end(&mut decompressed).ok()?;
        content = &decompressed;
    }

    let (mut ext, mut wants_ack) = (&b""[..], false);
    for (n, v) in Fields(content) {
        match n {
            1 => {
                if let Some(e) = message(v.bytes(), memory) {
                    emit(e);
                }
            }
            5 => ext = v.bytes(),
            9 => wants_ack = v.integer() != 0,
            _ => {}
        }
    }
    (wants_ack && !ext.is_empty()).then(|| frame("ack", id, ext))
}

fn message(data: &[u8], memory: &mut Memory) -> Option<Event> {
    let (mut kind, mut body) = (&b""[..], &b""[..]);
    for (n, v) in Fields(data) {
        match n {
            1 => kind = v.bytes(),
            2 => body = v.bytes(),
            6 if v.integer() != 0 => return None, // history: it was already written before connecting
            _ => {}
        }
    }
    let c = |username, number| username_and_number(body, username, number);
    let (who, kind) = match kind {
        b"WebcastChatMessage" => {
            let text = Fields(body).find(|(n, _)| *n == 3)?.1.text();
            (with_identity(c(2, 0).0, body, 18), Kind::Chat(text))
        }
        b"WebcastGiftMessage" => {
            let (gift, progress) = read_gift(body);
            let who = with_identity(c(7, 0).0, body, 32);
            let to = find(body, 8).map(read_user).filter(|to| memory.host != 0 && to.id != 0);
            memory.says_for_whom |= to.as_ref().is_some_and(|to| to.id == memory.host);
            // Until one says it is for the host, it is not known whether TikTok fills this in properly: better one too many than
            // losing one that was for them.
            if let Some(to) = to.filter(|to| memory.says_for_whom && to.id != memory.host) {
                let Kind::Gift { name, count, .. } = gift else { return None };
                // Of a streak, only its end.
                return progress.is_none_or(|(_, end)| end).then_some(Event { who, kind: Kind::GiftFor { to: to.nick, name, count } });
            }
            if let Some((number, end)) = progress {
                return memory.streak(Event { who, kind: gift }, number, end, Instant::now());
            }
            (who, gift)
        }
        // What someone asks in the question box is one more message for the voice.
        b"WebcastQuestionNewMessage" => {
            let question = Fields(body).find(|(n, _)| *n == 2)?.1.bytes();
            let text = Fields(question).find(|(n, _)| *n == 2)?.1.text();
            (username_and_number(question, 5, 0).0, Kind::Chat(text))
        }
        b"WebcastLikeMessage" => {
            let (username, count) = c(5, 2);
            // A streak keeps each person for a while, and there are lots of them: no photo.
            (Person { photo: String::new(), ..username }, Kind::Likes(count.max(1)))
        }
        b"WebcastMemberMessage" => match c(2, 10) {
            (username, 1) => (username, Kind::Join),
            _ => return None,
        },
        b"WebcastSocialMessage" => match c(2, 4) {
            (username, 1) => (username, Kind::Follow),
            (username, 2..=5) => (username, Kind::Share),
            _ => return None,
        },
        b"WebcastSubNotifyMessage" => {
            let (mut username, months) = c(2, 4);
            username.roles.subscriber = true;
            if !memory.is_new_subscription(username.id, false, Instant::now()) {
                return None;
            }
            (username, Kind::Subscription(months.max(1)))
        }
        // The subscription of a live is now called Super Fan, and is announced with a banner.
        b"WebcastBarrageMessage" => {
            let mut who = new_super_fan(body)?;
            who.roles.subscriber = true;
            if !memory.is_new_subscription(who.id, true, Instant::now()) {
                return None;
            }
            (who, Kind::Subscription(1))
        }
        b"WebcastRoomUserSeqMessage" => (Person::default(), Kind::Viewers(c(0, 3).1)),
        b"WebcastLinkMicBattle" => (Person::default(), Kind::Battle(crate::battle::read_battle(body, memory.host)?.into())),
        b"WebcastLinkMicArmies" => (Person::default(), Kind::Battle(crate::battle::read_points(body, memory.host)?.into())),
        b"WebcastControlMessage" => match c(0, 2) {
            (username, 3 | 4) => (username, Kind::End), // 4: TikTok suspended it
            _ => return None,
        },
        _ => return None,
    };
    Some(Event { who, kind })
}

/// Banners announce all kinds of things; the name of their text tells which. Super fans who just come in are not
/// new.
fn new_super_fan(body: &[u8]) -> Option<Person> {
    let (mut who, mut inside, mut new) = (None, None, false);
    for (n, v) in Fields(body) {
        match n {
            5 | 24 => {
                for (n, v) in Fields(v.bytes()) {
                    match n {
                        1 => {
                            let name = v.text().to_lowercase();
                            if name.contains("superfanjoined") {
                                return None;
                            }
                            new |= name.contains("ttlive_superfan") && !name.contains("superfanbox");
                        }
                        // The person may only come as a piece of the text.
                        4 => inside = inside.or_else(|| find(v.bytes(), 21).and_then(|u| find(u, 1)).map(read_user)),
                        _ => {}
                    }
                }
            }
            50 => who = Some(read_user(v.bytes())),
            _ => {}
        }
    }
    who.or(inside).filter(|_| new)
}

fn find(data: &[u8], field: u32) -> Option<&[u8]> {
    Fields(data).find(|(n, _)| *n == field).map(|(_, v)| v.bytes())
}

/// (person, number) from the given fields.
fn username_and_number(body: &[u8], user_field: u32, number_field: u32) -> (Person, i64) {
    let (mut username, mut number) = Default::default();
    for (n, v) in Fields(body) {
        if n == user_field {
            username = read_user(v.bytes());
        } else if n == number_field {
            number = v.integer();
        }
    }
    (username, number)
}

/// TikTok does not always send the fields in the same order: all of them have to be gone through. Skipping one
/// that is not needed copies nothing.
fn read_user(data: &[u8]) -> Person {
    let mut q = Person::default();
    for (n, v) in Fields(data) {
        match n {
            1 => q.id = v.integer(),
            3 => q.nick = v.text(),
            9 => q.photo = image(v.bytes()),
            22 => q.roles.follow = matches!(number(v.bytes(), 3), 1 | 2), // 2: they follow each other
            32 => q.roles.moderator |= number(v.bytes(), 2) != 0,
            38 => q.username = v.text(),
            64 => badge(v.bytes(), &mut q.roles),
            _ => {}
        }
    }
    q
}

fn number(data: &[u8], field: u32) -> i64 {
    Fields(data).find(|(n, _)| *n == field).map_or(0, |(_, v)| v.integer())
}

fn badge(data: &[u8], r: &mut Roles) {
    let (mut class, mut level) = (0, 0);
    for (n, v) in Fields(data) {
        match n {
            3 => class = v.integer(),
            // The level comes written as text.
            12 => level = Fields(v.bytes()).find(|(n, _)| *n == 5).and_then(|(_, v)| std::str::from_utf8(v.bytes()).ok()?.parse().ok()).unwrap_or(0),
            _ => {}
        }
    }
    match class {
        1 => r.moderator = true,
        4 | 7 => r.subscriber = true,
        10 => r.club = level,
        _ => {}
    }
}

/// What that person is to whoever is live, if the message brings it. It is the most reliable source there is.
fn with_identity(mut q: Person, body: &[u8], field: u32) -> Person {
    let Some((_, identity)) = Fields(body).find(|(n, _)| *n == field) else { return q };
    q.roles.follow = false;
    for (n, _) in Fields(identity.bytes()).filter(|(_, v)| v.integer() != 0) {
        match n {
            2 => q.roles.subscriber = true,
            3 | 4 => q.roles.follow = true, // 3: they follow each other
            5 => q.roles.moderator = true,
            6 => q.roles.host = true,
            _ => {}
        }
    }
    q
}

/// The same image comes at several addresses, the lightest first. Each overlay loads it straight from TikTok;
/// it does not go through this app.
fn image(data: &[u8]) -> String {
    Fields(data)
        .filter(|(n, _)| *n == 1)
        .map(|(_, v)| v.bytes())
        .find(|d| is_from_tiktok(d))
        .map(|d| String::from_utf8_lossy(d).into_owned())
        .unwrap_or_default()
}

/// Nothing that arrives can make an overlay request something from another site.
fn is_from_tiktok(address: &[u8]) -> bool {
    const SITES: [&[u8]; 3] = [b".tiktokcdn.com", b".tiktokcdn-us.com", b".tiktokcdn-eu.com"];
    let Some(rest) = address.strip_prefix(b"https://") else { return false };
    let site = rest.split(|b| *b == b'/').next().unwrap_or_default();
    address.len() <= 1000
        && SITES.iter().any(|s| site.len() > s.len() && site.ends_with(s))
        && site.iter().all(|b| b.is_ascii_alphanumeric() || b"-.".contains(b))
        && address.iter().all(|b| b.is_ascii_graphic() && !b"\"'<>\\`".contains(b))
}

/// The gift and, if it can be sent in a streak, the number of that streak and whether it ended.
fn read_gift(body: &[u8]) -> (Kind, Option<(i64, bool)>) {
    let (mut name, mut count, mut streak_end, mut kind, mut price) = (String::new(), 1, false, 0, 0i64);
    let (mut gift, mut streak, mut drawing, mut icon) = (0, 0, &b""[..], &b""[..]);
    for (n, v) in Fields(body) {
        match n {
            2 => gift = v.integer(),
            5 => count = v.integer().max(1),
            9 => streak_end = v.integer() != 0,
            11 => streak = v.integer(),
            15 => {
                for (n, v) in Fields(v.bytes()) {
                    match n {
                        1 => drawing = v.bytes(),
                        11 => kind = v.integer(),
                        12 => price = v.integer(),
                        16 => name = v.text(),
                        21 => icon = v.bytes(),
                        _ => {}
                    }
                }
            }
            _ => {}
        }
    }
    let image = [drawing, icon].map(image).into_iter().find(|i| !i.is_empty()).unwrap_or_default();
    (Kind::Gift { gift, name, count, diamonds: price.saturating_mul(count), image }, (kind == 1).then_some((streak, streak_end)))
}

#[cfg(test)]
pub mod tests {
    use super::*;
    use std::io::Write;

    const PHOTO: &str = "https://p16-sign.tiktokcdn.com/a~100x100.webp?x-expires=1&x-signature=a%2Fb";

    fn e() -> Writer {
        Writer::default()
    }

    fn ev(nick: &str, kind: Kind) -> Event {
        Event { who: Person { id: 7, nick: nick.into(), username: "a.na_1".into(), photo: PHOTO.into(), ..Default::default() }, kind }
    }

    fn username(nick: &str) -> Vec<u8> {
        let photo = e().bytes(1, b"http://p16-sign.tiktokcdn.com/a.webp").bytes(1, PHOTO.as_bytes()).bytes(1, b"https://p19-sign.tiktokcdn.com/a.jpeg").0;
        e().integer(1, 7).bytes(3, nick.as_bytes()).bytes(9, &photo).bytes(38, b"a.na_1").0
    }

    fn receive(kind: &str, body: Writer) -> Vec<Event> {
        receive_with(&mut Memory::default(), kind, body)
    }

    fn receive_with(memory: &mut Memory, kind: &str, body: Writer) -> Vec<Event> {
        let msg = e().bytes(1, kind.as_bytes()).bytes(2, &body.0).0;
        let mut events = vec![];
        process(&frame("msg", 1, &e().bytes(1, &msg).0), memory, |e| events.push(e));
        events
    }

    #[test]
    fn compressed_chat_with_ack() {
        let chat = e().bytes(2, &username("Ana")).bytes(3, "¡hola!".as_bytes()).0;
        let new = e().bytes(1, b"WebcastChatMessage").bytes(2, &chat);
        let old = e().bytes(1, b"WebcastChatMessage").bytes(2, &chat).integer(6, 1);
        let resp = e().bytes(1, &old.0).bytes(1, &new.0).bytes(5, b"ext").integer(9, 1).0;
        let mut gz = flate2::write::GzEncoder::new(vec![], Default::default());
        gz.write_all(&resp).unwrap();

        let mut events = vec![];
        let ack = process(&frame("msg", 99, &gz.finish().unwrap()), &mut Memory::default(), |e| events.push(e));
        assert_eq!(events, [ev("Ana", Kind::Chat("¡hola!".into()))]);
        assert_eq!(ack, Some(frame("ack", 99, b"ext")));
    }

    #[test]
    fn gift_streaks_only_when_they_end() {
        let gift = |kind, end| {
            let drawing = e().bytes(1, b"https://p16-webcast.tiktokcdn.com/rosa.png").0;
            let detail = e().bytes(1, b"roto").integer(11, kind).integer(12, 5).bytes(16, b"Rose").bytes(21, &drawing).0;
            receive("WebcastGiftMessage", e().integer(2, 5655).integer(5, 3).bytes(7, &username("Beto")).integer(9, end).bytes(15, &detail))
        };
        let expected =
            ev("Beto", Kind::Gift { gift: 5655, name: "Rose".into(), count: 3, diamonds: 15, image: "https://p16-webcast.tiktokcdn.com/rosa.png".into() });
        assert_eq!(gift(1, 0), []);
        assert_eq!(gift(1, 1), [expected]);
        assert_eq!(gift(2, 0).len(), 1);
    }

    #[test]
    fn gifts_for_someone_else() {
        // `to`: the number of whoever it is for, or 0 if it does not say.
        let gift = |host, says_for_whom, to: u64, end| {
            let detail = e().integer(11, 1).integer(12, 5).bytes(16, b"Rose").0;
            let body = e().integer(2, 5655).integer(5, 3).bytes(7, &username("Beto")).integer(9, end).bytes(15, &detail);
            let body = if to == 0 { body } else { body.bytes(8, &e().integer(1, to).bytes(3, b"Caro").0) };
            receive_with(&mut Memory { host, says_for_whom, ..Default::default() }, "WebcastGiftMessage", body)
        };
        let mine = |events: Vec<Event>| matches!(&events[..], [Event { kind: Kind::Gift { .. }, .. }]);
        assert!(mine(gift(50, true, 50, 1)) && mine(gift(50, true, 0, 1)) && mine(gift(0, true, 60, 1)), "for the host, or it is not known");
        assert!(mine(gift(50, false, 60, 1)), "nothing says yet that this can be trusted");
        assert_eq!(gift(50, true, 60, 1), [ev("Beto", Kind::GiftFor { to: "Caro".into(), name: "Rose".into(), count: 3 })]);
        assert_eq!(gift(50, true, 60, 0), []);
    }

    #[test]
    fn a_streak_without_end_is_not_lost() {
        let gift = |m: &mut Memory, count, end, number| {
            let detail = e().integer(11, 1).integer(12, 5).bytes(16, b"Rose").0;
            let body = e().integer(2, 5655).integer(5, count).bytes(7, &username("Beto")).integer(9, end).integer(11, number).bytes(15, &detail);
            counts(receive_with(m, "WebcastGiftMessage", body))
        };
        fn counts(events: Vec<Event>) -> Vec<(i64, i64)> {
            let of = |e: Event| if let Kind::Gift { count, diamonds, .. } = e.kind { (count, diamonds) } else { (0, 0) };
            events.into_iter().map(of).collect()
        }
        let (now, m) = (Instant::now(), &mut Memory::default());
        let later = |s| now + Duration::from_secs(s);
        // The connection drops in the middle, and the streak goes on after coming back.
        assert_eq!([gift(m, 1, 0, 9), gift(m, 4, 0, 9)], [[], []]);
        assert_eq!(counts(m.unfinished(false, now)), []);
        assert_eq!(counts(m.unfinished(true, now)), [(4, 20)]);
        assert_eq!(counts(m.unfinished(true, now)), [], "only once");
        assert_eq!([gift(m, 6, 0, 9), gift(m, 7, 1, 9)], [vec![], vec![(3, 15)]]);
        assert_eq!(gift(m, 2, 1, 10), [(2, 10)], "another streak");
        // The end never comes, or comes late and with nothing new.
        gift(m, 3, 0, 11);
        assert_eq!(counts(m.unfinished(false, later(40))), [(3, 15)]);
        assert_eq!(gift(m, 3, 1, 11), []);
        assert!(m.streaks.is_empty());
        // Without a number it can't be told from the next one: better not to subtract.
        gift(m, 3, 0, 0);
        assert_eq!(counts(m.unfinished(true, now)), [(3, 15)]);
        assert_eq!(gift(m, 3, 1, 0), [(3, 15)]);
        gift(m, 3, 0, 12);
        m.unfinished(false, later(40));
        m.unfinished(false, later(400));
        assert!(m.streaks.is_empty(), "nothing is kept forever");
    }

    #[test]
    fn super_fans() {
        let text = |name: &str| e().bytes(1, name.as_bytes());
        let banner = |field, name: &str| e().bytes(field, &text(name).0).bytes(50, &username("Caro"));
        let new = "pm_mt_TTLive_SuperFan_commentNotif_becameSuperFan";
        for field in [5, 24] {
            let fan = receive("WebcastBarrageMessage", banner(field, new)).remove(0);
            assert_eq!((fan.who.nick.as_str(), fan.who.roles.subscriber, fan.kind), ("Caro", true, Kind::Subscription(1)));
        }
        let piece = e().bytes(21, &e().bytes(1, &username("Beto")).0).0;
        assert_eq!(receive("WebcastBarrageMessage", e().bytes(5, &text(new).bytes(4, &piece).0))[0].who.nick, "Beto");
        for other in ["ttlive_superFan_commentNotif_superFanJoined", "ttlive_superfanbox", "pm_mt_userlevel", ""] {
            assert_eq!(receive("WebcastBarrageMessage", banner(5, other)), [], "{other}");
        }
        // The two notices of the same one count once, in any order; two gifted subscriptions, twice.
        let sub = || e().bytes(2, &username("Caro"));
        let m = &mut Memory::default();
        assert_eq!(receive_with(m, "WebcastBarrageMessage", banner(5, new)).len(), 1);
        assert_eq!(receive_with(m, "WebcastSubNotifyMessage", sub()).len(), 0);
        let m = &mut Memory::default();
        assert_eq!([1, 2].map(|_| receive_with(m, "WebcastSubNotifyMessage", sub()).len()), [1, 1]);
        assert_eq!(receive_with(m, "WebcastBarrageMessage", banner(5, new)).len(), 0);
    }

    #[test]
    fn other_events() {
        let u = || e().bytes(2, &username("Caro"));
        assert_eq!(receive("WebcastMemberMessage", u().integer(10, 1)), [ev("Caro", Kind::Join)]);
        assert_eq!(receive("WebcastSocialMessage", u().integer(4, 1)), [ev("Caro", Kind::Follow)]);
        assert_eq!(receive("WebcastSocialMessage", u().integer(4, 3)), [ev("Caro", Kind::Share)]);
        let like = receive("WebcastLikeMessage", e().integer(2, 15).bytes(5, &username("Caro"))).remove(0);
        assert_eq!((like.who.username.as_str(), like.who.photo.as_str(), like.kind), ("a.na_1", "", Kind::Likes(15)));
        let sub = receive("WebcastSubNotifyMessage", u().integer(4, 3)).remove(0);
        assert_eq!((sub.who.roles.subscriber, sub.kind), (true, Kind::Subscription(3)));
        assert_eq!(receive("WebcastRoomUserSeqMessage", e().integer(3, 250))[0].kind, Kind::Viewers(250));
        assert_eq!(receive("WebcastControlMessage", e().integer(2, 3))[0].kind, Kind::End);
        assert_eq!(receive("WebcastControlMessage", e().integer(2, 4))[0].kind, Kind::End);
        assert_eq!(receive("WebcastControlMessage", e().integer(2, 1)), []);
        let question = e().integer(1, 5).bytes(2, "¿De dónde eres?".as_bytes()).bytes(5, &username("Caro"));
        assert_eq!(receive("WebcastQuestionNewMessage", e().bytes(2, &question.0)), [ev("Caro", Kind::Chat("¿De dónde eres?".into()))]);
        assert_eq!(receive("WebcastQuestionNewMessage", e()), []);
        assert_eq!(receive("WebcastOtraCosa", e()), []);
    }

    #[test]
    fn what_each_person_is() {
        let roles = |username: Writer, identity: Option<Writer>| {
            let chat = e().bytes(2, &username.0).bytes(3, b"hola");
            let chat = if let Some(i) = identity { chat.bytes(18, &i.0) } else { chat };
            receive("WebcastChatMessage", chat).remove(0).who.roles
        };
        let continues = |n| e().bytes(22, &e().integer(3, n).0);
        let badge = |class, level: &[u8]| e().bytes(64, &e().integer(3, class).bytes(12, &e().bytes(5, level).0).0);
        let nothing = Roles::default();
        assert_eq!(roles(e(), None), nothing);
        assert_eq!([0, 1, 2, 3].map(|n| roles(continues(n), None).follow), [false, true, true, false]);
        // What the message says beats what the profile says.
        assert_eq!(roles(continues(1), Some(e().integer(4, 0))), nothing);
        assert_eq!(roles(continues(0), Some(e().integer(3, 1).integer(2, 1))), Roles { follow: true, subscriber: true, ..nothing });
        assert_eq!(roles(e(), Some(e().integer(5, 1))), Roles { moderator: true, ..nothing });
        assert_eq!(roles(e(), Some(e().integer(6, 1))), Roles { host: true, ..nothing });
        assert_eq!(roles(e().bytes(32, &e().integer(2, 1).0), None), Roles { moderator: true, ..nothing });
        assert_eq!(roles(badge(1, b""), None), Roles { moderator: true, ..nothing });
        assert_eq!(roles(badge(4, b""), None), Roles { subscriber: true, ..nothing });
        assert_eq!(roles(badge(10, b"13"), None).club, 13);
        // What is not understood is not made up.
        for rare in [badge(10, b"999"), badge(10, b"\xff"), badge(99, b"5"), e().integer(64, 1).integer(22, 1).integer(9, 1).bytes(32, b"\xff\xff")] {
            assert_eq!(roles(rare, Some(e().bytes(4, b"x"))), nothing);
        }
    }

    #[test]
    fn fields_arrive_in_any_order() {
        let u = e().bytes(38, b"beto").bytes(9, &e().bytes(1, PHOTO.as_bytes()).0).bytes(3, b"Beto").integer(1, 9).0;
        let q = receive("WebcastChatMessage", e().bytes(18, &e().integer(4, 1).0).bytes(3, b"hola").bytes(2, &u)).remove(0).who;
        assert_eq!((q.id, q.nick.as_str(), q.username.as_str(), q.photo.as_str(), q.roles.follow), (9, "Beto", "beto", PHOTO, true));
    }

    #[test]
    fn only_images_from_tiktok() {
        for ok in [PHOTO, "https://p16-webcast.tiktokcdn-us.com/x~tplv-obj.png", "https://a.b.tiktokcdn-eu.com/x"] {
            assert!(is_from_tiktok(ok.as_bytes()), "{ok}");
        }
        for bad in [
            "http://p16.tiktokcdn.com/x",
            "https://tiktokcdn.com.bad.com/x",
            "https://malotiktokcdn.com/x",
            "https://.tiktokcdn.com/x",
            "https://bad.com/.tiktokcdn.com",
            "https://bad.com?.tiktokcdn.com",
            "https://bad.com#.tiktokcdn.com",
            "https://bad.com\\.tiktokcdn.com",
            "https://yo@p16.tiktokcdn.com/x",
            "https://p16.tiktokcdn.com:8080/x",
            "https://p16.tiktokcdn.com/x\"onload=1",
            "https://p16.tiktokcdn.com/x y",
            "https://p16.tiktokcdn.com/ñ",
            "javascript:alert(1)//.tiktokcdn.com",
            "",
        ] {
            assert!(!is_from_tiktok(bad.as_bytes()), "{bad}");
        }
        assert!(!is_from_tiktok(format!("https://p16.tiktokcdn.com/{}", "a".repeat(2000)).as_bytes()));
    }

    #[test]
    fn room() {
        let ok = br#"{"statusCode":0,"data":{"user":{"roomId":"7300000000000000001","status":2}}}"#;
        assert_eq!(read_room(200, ok), Ok((7300000000000000001, 0)));
        let ok = br#"{"statusCode":0,"data":{"user":{"id":"6800000000000000001","roomId":"73","status":2}}}"#;
        assert_eq!(read_room(200, ok), Ok((73, 6800000000000000001)));
        let end = br#"{"statusCode":0,"data":{"user":{"roomId":"73","status":4}}}"#;
        assert!(matches!(read_room(200, end), Err(Failure::NotLive)));
        assert!(matches!(read_room(200, br#"{"statusCode":19881007}"#), Err(Failure::Permanent(_))));
        // Blocks and odd answers are retried.
        for rare in [&b""[..], b"<html>", b"{}"] {
            assert!(matches!(read_room(403, rare), Err(Failure::Temporary(_))));
        }
    }

    #[test]
    fn cookie_and_paths() {
        assert_eq!(read_ttwid("ttwid=1%7Cabc; Path=/; Secure"), Some("1%7Cabc"));
        assert_eq!(read_ttwid("ttwid=; Path=/"), None);
        assert_eq!(read_ttwid("other=1"), None);
        assert!(room_path("a b&c").contains("uniqueId=a%20b%26c&"));
        assert!(!socket_path(1, "America/Mexico_City").contains(' '));
    }

    /// What is understood of many damaged messages, for whoever has to deal with it.
    pub fn damaged(mut emit: impl FnMut(Event)) {
        let detail = e().integer(11, 1).integer(12, 5).bytes(16, b"Rose").0;
        let gift =
            e().integer(2, 5655).integer(5, 3).bytes(7, &username("Beto")).bytes(8, &e().integer(1, 60).bytes(3, b"Caro").0).integer(9, 1).bytes(15, &detail).0;
        let one = |n, w: Writer| w.integer(n, 3).bytes(7, &username("Ana")).bytes(2, &username("Ana")).0;
        let bodies = [
            ("WebcastChatMessage", e().bytes(2, &username("Ana")).bytes(3, b"hello").0),
            ("WebcastGiftMessage", gift),
            ("WebcastLikeMessage", one(3, e())),
            ("WebcastSocialMessage", one(4, e())),
            ("WebcastMemberMessage", one(3, e())),
            ("WebcastRoomUserSeqMessage", one(3, e())),
            ("WebcastLinkMicBattle", e().integer(2, 9).integer(4, 4).0),
        ];
        for (kind, body) in bodies {
            let msg = e().bytes(1, kind.as_bytes()).bytes(2, &body).0;
            let mut memory = Memory { host: 50, ..Default::default() };
            crate::damage::damage(&frame("msg", 1, &e().bytes(1, &msg).0), |data| {
                process(data, &mut memory, &mut emit);
            });
            // Closer: only the inside is damaged, so more of it gets to be understood.
            crate::damage::damage(&body, |data| {
                let msg = e().bytes(1, kind.as_bytes()).bytes(2, data).0;
                process(&frame("msg", 1, &e().bytes(1, &msg).0), &mut memory, &mut emit);
            });
        }
    }

    #[test]
    fn whatever_arrives_it_goes_on() {
        crate::damage::damage(b"{\"data\":{\"user\":{\"id\":\"5\",\"roomId\":\"77\"},\"liveRoom\":{\"status\":2}}}", |data| drop(read_room(200, data)));
    }
}

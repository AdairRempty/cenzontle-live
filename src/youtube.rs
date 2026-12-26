//! YouTube's chat, as whoever opens the live's public page without an account sees it. See `platforms`.
//!
//! None of this is documented by YouTube. The channel's `/live` page says which video is live and carries, as `/live_chat` does,
//! its data as JSON inside the page. From there on, the chat page asks `get_live_chat` again and again: each answer brings the new
//! messages, the token to ask for the next ones and how long to wait. Learned from brainrot (Rust), youtube-chat (JavaScript),
//! pytchat, chat-downloader and yt-dlp (Python):
//! - They all agree: the address and what is sent to it, where the token is, what a message and its badges look like.
//! - The first two send nothing that identifies the visitor. The page also gives a `visitorData`, a cookie without being one,
//!   and it is not sent either.
//! - Only in chat-downloader and yt-dlp: the page's menu to choose between the top messages and all of them.
//! - Only from what others tell, not from any of them: how YouTube words each reason in English, which is why pages are asked for
//!   in that language. If a wording changes, the reason shown is a more general one.

use crate::connection::Phase;
use crate::network::{Api, Reply, Server};
use crate::platforms::{End, Listener, Platform, USER_AGENT, wait};
use crate::tiktok::{Event, Kind, Person, Roles};
use serde::Deserialize;
use serde::de::{DeserializeSeed, Error, IgnoredAny, MapAccess, Visitor};
use serde_json::{Value, json};
use std::collections::VecDeque;
use std::convert::Infallible;
use std::hash::{DefaultHasher, Hash, Hasher};
use std::time::Duration;

const HOST: &str = "www.youtube.com";
/// Google's page to check that a person is there.
const CAPTCHA: &str = "id=\"captcha-form\"";
const AGE: &str = "this live has an age limit, and its chat can only be seen with an account.";
const MAX_NAME: usize = 100;
const MAX_REDIRECTS: usize = 3;
/// Between one question and the next, whatever YouTube says.
const MIN_PAUSE_MS: u64 = 1000;
const MAX_PAUSE_MS: u64 = 60_000;
/// If it does not say.
const USUAL_PAUSE_MS: u64 = 5000;
/// Failures in a row before leaving the chat. Asking again with the same token loses no messages; opening the chat again does.
const MAX_FAILURES: u32 = 3;
const FAILURE_PAUSE: Duration = Duration::from_secs(3);
/// More than what comes in several answers of a huge chat.
const MAX_REMEMBERED: usize = 1000;

fn video_address(id: &str) -> Option<String> {
    let good = id.len() == 11 && id.bytes().all(|b| b.is_ascii_alphanumeric() || b"-_".contains(&b));
    good.then(|| format!("youtube.com/watch?v={id}"))
}

fn channel_address(id: &str) -> Option<String> {
    let good = id.len() == 24 && id.starts_with("UC") && id.bytes().all(|b| b.is_ascii_alphanumeric() || b"-_".contains(&b));
    good.then(|| format!("youtube.com/channel/{id}"))
}

/// Of a channel, in any alphabet.
fn is_name(name: &str) -> bool {
    let fits = |c: char| if c.is_ascii() { c.is_ascii_alphanumeric() || "_-.".contains(c) } else { !c.is_whitespace() && !c.is_control() };
    name.chars().count() <= MAX_NAME && name.chars().all(fits) && name.contains(char::is_alphanumeric)
}

/// "@name", or the address if it can't be written that way.
pub fn channel(typed: &str) -> Option<String> {
    let typed = typed.trim_matches(|c: char| c.is_whitespace() || crate::text::is_invisible(c));
    let handle = |t: &str| Some(t.strip_prefix('@').unwrap_or(t)).filter(|n| is_name(n)).map(|n| format!("@{n}"));
    let ours = |host: &str| ["youtube.com", "www.youtube.com", "m.youtube.com", "studio.youtube.com"].contains(&host);
    let scheme = ["https://", "http://"].iter().find(|s| typed.get(..s.len()).is_some_and(|t| t.eq_ignore_ascii_case(s)));
    let address = &typed[scheme.map_or(0, |s| s.len())..];
    let Some((host, path)) = address.split_once('/') else {
        let is_address = scheme.is_some() || ours(&address.to_lowercase());
        return if is_address { None } else { channel_address(address).or_else(|| handle(address)) };
    };
    let host = host.to_lowercase();
    let (path, query) = path.split_once(['?', '#']).unwrap_or((path, ""));
    let mut parts = path.split('/').filter(|p| !p.is_empty()).map(crate::spotify::decode);
    let (first, second) = (parts.next()?, parts.next().unwrap_or_default());
    if host == "youtu.be" {
        return video_address(&first);
    }
    if !ours(&host) {
        return None;
    }
    match first.as_str() {
        "watch" | "live_chat" => video_address(query.split(['&', '#']).find_map(|p| p.strip_prefix("v="))?),
        "live" | "video" => video_address(&second),
        "channel" => channel_address(&second),
        "c" | "user" => is_name(&second).then(|| format!("youtube.com/{first}/{second}")),
        _ if first.starts_with('@') => handle(&first),
        _ => None,
    }
}

/// Where to look for its live, from what `channel` returns.
fn path(channel: &str) -> String {
    let path = channel.strip_prefix("youtube.com/").unwrap_or(channel);
    let ascii: String = path.bytes().map(|b| if b.is_ascii() { char::from(b).to_string() } else { format!("%{b:02X}") }).collect();
    if ascii.starts_with("watch?") { format!("/{ascii}&hl=en") } else { format!("/{ascii}/live?hl=en") }
}

/// What is at `path` in the JSON `json` starts with, whatever comes after it. The rest is neither kept nor needs to make sense, so a
/// page of 1 MB costs only what is taken from it.
fn pick(json: &str, path: &str) -> Option<Value> {
    struct Down<'a>(&'a [&'a str], &'a mut Option<Value>);
    impl<'de> DeserializeSeed<'de> for Down<'_> {
        type Value = ();
        fn deserialize<D: serde::Deserializer<'de>>(self, d: D) -> Result<(), D::Error> {
            if !self.0.is_empty() {
                return d.deserialize_map(self);
            }
            *self.1 = Some(Value::deserialize(d)?);
            Err(D::Error::custom("found: there is no need to go on"))
        }
    }
    impl<'de> Visitor<'de> for Down<'_> {
        type Value = ();
        fn expecting(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result {
            f.write_str("an object")
        }
        fn visit_map<A: MapAccess<'de>>(self, mut map: A) -> Result<(), A::Error> {
            while let Some(key) = map.next_key::<String>()? {
                if key == self.0[0] {
                    map.next_value_seed(Down(&self.0[1..], self.1))?;
                } else {
                    map.next_value::<IgnoredAny>()?;
                }
            }
            Ok(())
        }
    }
    let mut found = None;
    _ = Down(&path.split('/').collect::<Vec<_>>(), &mut found).deserialize(&mut serde_json::Deserializer::from_str(json));
    found
}

/// The same in a page, which carries its data in scripts, as `name = {…}`, `window["name"] = {…}` or `name({…})`.
fn embedded(page: &str, name: &str, path: &str) -> Option<Value> {
    page.match_indices(name).find_map(|(at, _)| {
        let json = page[at + name.len()..].trim_start_matches(['"', '\'', ']', ' ', '=', '(']);
        if json.starts_with('{') { pick(json, path) } else { None }
    })
}

/// What a person reads in a text, which comes whole or in pieces. The channel's own emojis are only a picture.
fn words(text: &Value) -> String {
    let whole = text["simpleText"].as_str().unwrap_or_default();
    let mut all = whole.to_string();
    for piece in text["runs"].as_array().into_iter().flatten() {
        let emoji = piece["emoji"]["emojiId"].as_str().filter(|id| !id.is_ascii() && piece["emoji"]["isCustomEmoji"] != true);
        all.push_str(piece["text"].as_str().or(emoji).unwrap_or(" "));
    }
    all.trim().into()
}

fn temporary(reason: &str) -> End {
    End::Temporary(reason.into())
}

fn robot(asked: Option<u32>) -> End {
    End::Refused("it wants to check that a person is there, and this program does not pretend to be one.".into(), asked)
}

fn consent() -> End {
    End::Refused("in your country it shows nothing until you accept its cookies, and this program does not accept them for you.".into(), None)
}

/// A page that does not bring what it always brings.
fn not_understood(page: &str, what: &str) -> End {
    if page.contains(CAPTCHA) {
        return robot(None);
    }
    if page.contains("https://consent.youtube.com/save") {
        return consent();
    }
    crate::console(&format!("YouTube: {what} is missing in a page of {} bytes", page.len()));
    temporary("its page has changed and this version does not understand it. See if there is a new version.")
}

/// Why it does not let someone without an account see the live, in its own words. None if they are unknown.
fn closed(status: &str, reason: &str) -> Option<End> {
    let reason = reason.to_lowercase();
    let says = |what: &[&str]| what.iter().any(|w| reason.contains(w));
    Some(match status {
        "LOGIN_REQUIRED" if says(&["bot"]) => robot(None),
        _ if says(&["members", "join this channel"]) => temporary("this live is only for members of the channel."),
        _ if says(&["private"]) => temporary("this live is private. It has to be public or unlisted."),
        _ if says(&["country", "region"]) => temporary("this live can't be seen in your country."),
        "AGE_VERIFICATION_REQUIRED" | "AGE_CHECK_REQUIRED" => temporary(AGE),
        "LOGIN_REQUIRED" if says(&["age"]) => temporary(AGE),
        "LOGIN_REQUIRED" => temporary("this live can only be seen with an account."),
        _ => return None,
    })
}

/// The video that is live, from the channel's `/live` page or, if `is_video`, from its own.
fn find_live(page: &str, is_video: bool) -> Result<String, End> {
    let player = |path: &str| embedded(page, "ytInitialPlayerResponse", path);
    let details = player("videoDetails").unwrap_or_default();
    let dates = player("microformat/playerMicroformatRenderer/liveBroadcastDetails").unwrap_or_default();
    let live = details["isLive"] == true || dates["isLiveNow"] == true;
    // When there is no live, `/live` shows the channel.
    if details["isUpcoming"] == true || !live && !is_video && page.contains("\"channelMetadataRenderer\":") {
        return Err(End::NotLive);
    }
    let Some(playable) = player("playabilityStatus") else {
        let alerts = embedded(page, "ytInitialData", "alerts").unwrap_or_default();
        let alert = words(&alerts[0]["alertRenderer"]["text"]);
        if alert.is_empty() {
            return Err(not_understood(page, "playabilityStatus"));
        }
        crate::console(&format!("YouTube: {alert}"));
        let gone = alert.contains("not exist") || alert.contains("terminated");
        return Err(if gone { no_channel() } else { temporary("it does not show that channel.") });
    };
    let (status, reason) = (playable["status"].as_str().unwrap_or_default(), playable["reason"].as_str().unwrap_or_default());
    if !["OK", ""].contains(&status) {
        crate::console(&format!("YouTube: {status}: {reason}"));
    }
    if let Some(end) = closed(status, reason) {
        return Err(end);
    }
    // Sometimes the video does not play and its chat goes on.
    if live {
        let id = details["videoId"].as_str().filter(|id| video_address(id).is_some());
        return id.map(String::from).ok_or_else(|| not_understood(page, "videoId"));
    }
    Err(match status {
        "ERROR" if is_video => End::Permanent("that video does not exist. Check its address.".into()),
        "OK" | "LIVE_STREAM_OFFLINE" if details.is_null() => not_understood(page, "videoDetails"),
        "OK" | "LIVE_STREAM_OFFLINE" if is_video && dates["endTimestamp"].is_string() => {
            End::Permanent("that live is over. Write the name of the channel instead, and it will find the next one by itself.".into())
        }
        "OK" if is_video && details["isLiveContent"] != true => End::Permanent("that video is not a live.".into()),
        "OK" | "LIVE_STREAM_OFFLINE" => End::NotLive,
        _ => temporary("it does not show this live to people without an account."),
    })
}

fn no_channel() -> End {
    End::Permanent("that channel does not exist. Check how its name is written.".into())
}

/// What the chat page gives in order to ask for its messages.
#[derive(Debug, PartialEq)]
struct Chat {
    path: String,
    version: String,
    next: String,
}

fn open(page: &str) -> Result<Chat, End> {
    let chat = |path: &str| embedded(page, "ytInitialData", &format!("contents/{path}"));
    let settings = |path: &str| embedded(page, "ytcfg.set", path).and_then(|v| v.as_str().map(String::from));
    if chat("liveChatRenderer/isReplay") == Some(Value::Bool(true)) {
        return Err(End::NotLive);
    }
    let views = chat("liveChatRenderer/header/liveChatHeaderRenderer/viewSelector/sortFilterSubMenuRenderer/subMenuItems");
    let views = views.as_ref().and_then(Value::as_array).map_or(&[][..], |v| v);
    // The page opens with “Top chat”, which leaves messages out. The other one has always been the second.
    let all = views.iter().find(|v| v["title"] == "Live chat").or(views.get(1).filter(|_| views.len() == 2));
    let next = all.and_then(|v| v["continuation"]["reloadContinuationData"]["continuation"].as_str().map(String::from));
    let Some(next) = next.or_else(|| Some(turn(&chat("liveChatRenderer/continuations")?)?.0)) else {
        let said = words(&chat("messageRenderer/text").unwrap_or_default());
        if said.is_empty() {
            return Err(not_understood(page, "liveChatRenderer"));
        }
        crate::console(&format!("YouTube: {said}"));
        let said = said.to_lowercase();
        return Err(if said.contains("replay") {
            End::NotLive
        } else if said.contains("members") {
            temporary("the chat of this live is only for members of the channel.")
        } else {
            temporary("the chat of this live is turned off.")
        });
    };
    let version = settings("INNERTUBE_CLIENT_VERSION").or_else(|| settings("INNERTUBE_CONTEXT/client/clientVersion"));
    let version = version.ok_or_else(|| not_understood(page, "INNERTUBE_CLIENT_VERSION"))?;
    let key = settings("INNERTUBE_API_KEY").filter(|k| k.bytes().all(|b| b.is_ascii_alphanumeric() || b"-_".contains(&b)));
    let key = key.map_or(String::new(), |k| format!("&key={k}"));
    Ok(Chat { path: format!("/youtubei/v1/live_chat/get_live_chat?prettyPrint=false{key}"), version, next })
}

/// With what to ask for the next messages, and in how long. None if there are no more: what is left is seeing it again.
fn turn(continuations: &Value) -> Option<(String, Duration)> {
    let kinds = ["invalidationContinuationData", "timedContinuationData", "reloadContinuationData"];
    let next = continuations.as_array()?.iter().flat_map(|c| kinds.iter().filter_map(|k| c.get(k))).find(|c| c["continuation"].is_string())?;
    let pause = next["timeoutMs"].as_u64().unwrap_or(USUAL_PAUSE_MS).clamp(MIN_PAUSE_MS, MAX_PAUSE_MS);
    Some((next["continuation"].as_str()?.into(), Duration::from_millis(pause)))
}

/// Its id and what was said. A paid message counts as a normal one: what was paid is not read yet.
fn message(action: &Value) -> Option<(&str, Event)> {
    let item = &action["addChatItemAction"]["item"];
    let m = item.get("liveChatTextMessageRenderer").or_else(|| item.get("liveChatPaidMessageRenderer"))?;
    let text = Some(words(&m["message"])).filter(|t| !t.is_empty())?;
    let nick = words(&m["authorName"]);
    let mut roles = Roles::default();
    for badge in m["authorBadges"].as_array().into_iter().flatten().map(|b| &b["liveChatAuthorBadgeRenderer"]) {
        match badge["icon"]["iconType"].as_str() {
            Some("OWNER") => roles.host = true,
            Some("MODERATOR") => roles.moderator = true,
            // Each channel draws that of its members.
            _ => roles.subscriber |= badge["customThumbnail"].is_object(),
        }
    }
    let id = m["authorExternalChannelId"].as_str().filter(|id| !id.is_empty()).map_or(0, |id| Platform::YouTube.id(id));
    let who = Person { id, username: nick.trim_start_matches('@').into(), nick, roles, ..Default::default() };
    Some((m["id"].as_str().unwrap_or_default(), Event { who, kind: Kind::Chat(text) }))
}

/// The last messages, so that none is read twice.
#[derive(Default)]
struct Seen(VecDeque<u64>);

impl Seen {
    fn is_new(&mut self, id: &str) -> bool {
        let mut hash = DefaultHasher::new();
        id.hash(&mut hash);
        let hash = hash.finish();
        if self.0.contains(&hash) && !id.is_empty() {
            return false;
        }
        if self.0.len() == MAX_REMEMBERED {
            self.0.pop_front();
        }
        self.0.push_back(hash);
        true
    }
}

struct Web {
    api: Api,
    server: Server,
}

impl Web {
    fn ask(&self, path: &str, json: Option<&Value>) -> Result<(Reply, Option<String>), End> {
        let (reply, to) = self.api.visit(&self.server.url("http", path), USER_AGENT, json).map_err(|e| {
            crate::console(&format!("YouTube: {e}"));
            temporary("there is no connection.")
        })?;
        let asked = reply.wait.map(|s| s.try_into().unwrap_or(u32::MAX));
        if ![200, 301, 302, 303, 307, 308].contains(&reply.state) {
            crate::console(&format!("YouTube: HTTP {} in {}", reply.state, path.split('?').next().unwrap_or_default()));
        }
        match reply.state {
            403 | 429 => {
                let person = text(reply.body).contains(CAPTCHA);
                Err(if person { robot(asked) } else { End::Refused("it does not let this program in for now.".into(), asked) })
            }
            500.. => Err(temporary("it is having problems.")),
            _ => Ok((reply, to)),
        }
    }

    /// None if it does not exist.
    fn page(&self, path: &str) -> Result<Option<String>, End> {
        let mut path = path.to_string();
        for _ in 0..=MAX_REDIRECTS {
            let (reply, to) = self.ask(&path, None)?;
            match (reply.state, to) {
                (200, _) => return Ok(Some(text(reply.body))),
                (404 | 410, _) => return Ok(None),
                (301..=308, Some(to)) => path = same_site(&to)?,
                (state, _) => {
                    crate::console(&format!("YouTube: HTTP {state} without a page"));
                    break;
                }
            }
        }
        Err(temporary("its page does not open."))
    }

    fn answer(&self, path: &str, question: &Value) -> Result<String, End> {
        match self.ask(path, Some(question))? {
            (Reply { state: 200, body, .. }, _) => Ok(text(body)),
            (Reply { state: 301..=308, .. }, Some(to)) => same_site(&to).and(Err(temporary("the chat has moved."))),
            _ => Err(temporary("the chat stopped answering.")),
        }
    }
}

/// Without a copy, unless something in it is broken.
fn text(body: Vec<u8>) -> String {
    String::from_utf8(body).unwrap_or_else(|e| String::from_utf8_lossy(e.as_bytes()).into())
}

/// The path of an address it sends to, if it is still YouTube.
fn same_site(to: &str) -> Result<String, End> {
    if to.starts_with('/') && !to.starts_with("//") {
        return Ok(to.into());
    }
    let address = to.split_once("//").map_or(to, |(_, a)| a);
    let (host, path) = address.split_once('/').unwrap_or((address, ""));
    if host == HOST {
        return Ok(format!("/{path}"));
    }
    crate::console(&format!("YouTube: sent to {host}"));
    match host {
        _ if host.starts_with("consent.") => Err(consent()),
        _ if path.starts_with("sorry/") => Err(robot(None)),
        "accounts.google.com" => Err(temporary("this live can only be seen with an account.")),
        _ => Err(temporary("its page does not open.")),
    }
}

pub fn read(channel: &str, o: &mut dyn Listener) -> End {
    let Err(end) = attempt(channel, o);
    end
}

/// Tells what an answer brings, unless it is the first one (not `joined` yet), and returns how to go on.
fn hear(answer: &str, seen: &mut Seen, joined: bool, o: &mut dyn Listener) -> Result<(String, Duration), End> {
    let chat = |what: &str| pick(answer, &format!("continuationContents/liveChatContinuation/{what}"));
    for (id, event) in chat("actions").as_ref().and_then(Value::as_array).into_iter().flatten().filter_map(message) {
        // The first answer brings what was said before arriving: read all at once, it would never end.
        if seen.is_new(id) && joined {
            o.event(event);
        }
    }
    chat("continuations").as_ref().and_then(turn).ok_or_else(|| {
        // When the live ends, it answers without a chat.
        let ended = joined && pick(answer, "responseContext").is_some();
        if ended { End::NotLive } else { not_understood(answer, "continuations") }
    })
}

fn attempt(channel: &str, o: &mut dyn Listener) -> Result<Infallible, End> {
    let web = Web { api: Api::new(), server: Platform::YouTube.server(HOST) };
    let path = path(channel);
    let video = find_live(&web.page(&path)?.ok_or_else(no_channel)?, path.starts_with("/watch?"))?;
    if !o.follow() {
        return Err(End::Cancelled);
    }
    let page = web.page(&format!("/live_chat?is_popout=1&v={video}&hl=en"))?;
    let Chat { path, version, mut next } = open(&page.ok_or_else(|| temporary("the chat of this live does not open."))?)?;
    let (mut seen, mut joined, mut failures) = (Seen::default(), false, 0);
    loop {
        if !o.follow() {
            return Err(End::Cancelled);
        }
        let question = json!({"context": {"client": {"clientName": "WEB", "clientVersion": version}}, "continuation": next});
        let pause;
        (next, pause) = match web.answer(&path, &question) {
            Ok(answer) => {
                failures = 0;
                hear(&answer, &mut seen, joined, o)?
            }
            Err(End::Temporary(_)) if joined && failures < MAX_FAILURES => {
                failures += 1;
                (next, FAILURE_PAUSE)
            }
            Err(end) => return Err(end),
        };
        if !joined {
            joined = true;
            o.phase(Phase::Live);
        }
        if !wait(pause, o) {
            return Err(End::Cancelled);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const VIDEO: &str = "dQw4w9WgXcQ";
    const ANA: &str = "UCabcdefghijklmnopqrstuv";

    #[derive(Default)]
    struct Heard(Vec<Event>);

    impl Listener for Heard {
        fn event(&mut self, event: Event) {
            self.0.push(event);
        }
        fn follow(&mut self) -> bool {
            true
        }
        fn phase(&mut self, _: Phase) {}
        fn notice(&mut self, _: &str) {}
    }

    fn said(m: Value) -> Value {
        json!({"addChatItemAction": {"item": {"liveChatTextMessageRenderer": m}}})
    }

    fn answer(actions: Value) -> String {
        json!({"responseContext": {}, "continuationContents": {"liveChatContinuation": {
            "actions": actions, "continuations": [{"timedContinuationData": {"timeoutMs": 1500, "continuation": "more"}}],
        }}})
        .to_string()
    }

    fn watch(player: Value) -> String {
        format!("<title>x</title><script>var ytInitialPlayerResponse = {player};var meta = 1;</script><script>var ytInitialData = {{}};</script>")
    }

    fn chat_page(contents: Value) -> String {
        let data = json!({ "contents": contents });
        format!(
            r#"<script>ytcfg={{set:function(a){{}}}};window.ytcfg.set('X', '1');
            ytcfg.set({{"A":{{"b":"}}"}},"INNERTUBE_API_KEY":"AIza-_9","INNERTUBE_CLIENT_VERSION":"2.20261201.01.00"}});</script>
            <script>window["ytInitialData"] = {data};</script>"#
        )
    }

    fn reason(end: End) -> String {
        match end {
            End::Temporary(r) | End::Permanent(r) | End::Refused(r, _) => r,
            end => panic!("{end:?}"),
        }
    }

    #[test]
    fn understands_what_anyone_types() {
        let (video, ana) = (format!("youtube.com/watch?v={VIDEO}"), format!("youtube.com/channel/{ANA}"));
        for (typed, expected) in [
            ("@Ana", "@Ana"),
            (" ana.maria-1_ \u{200e}", "@ana.maria-1_"),
            ("@あゆみ", "@あゆみ"),
            ("https://www.youtube.com/@%E3%81%82%E3%82%86%E3%81%BF/live", "@あゆみ"),
            ("youtube.com/@Ana?si=x", "@Ana"),
            ("HTTPS://YouTube.com/@Ana/", "@Ana"),
            (ANA, &ana),
            (&format!("https://studio.youtube.com/channel/{ANA}/livestreaming"), &ana),
            ("m.youtube.com/c/Años", "youtube.com/c/Años"),
            ("https://www.youtube.com/user/ana/videos", "youtube.com/user/ana"),
            (&format!("https://www.youtube.com/watch?app=desktop&v={VIDEO}&t=1#x"), &video),
            (&format!("https://youtu.be/{VIDEO}?si=x"), &video),
            (&format!("youtube.com/live/{VIDEO}?feature=share"), &video),
            (&format!("https://studio.youtube.com/video/{VIDEO}/livestreaming"), &video),
            (&format!("https://studio.youtube.com/live_chat?is_popout=1&v={VIDEO}"), &video),
        ] {
            assert_eq!(channel(typed).as_deref(), Some(expected), "{typed}");
            assert_eq!(channel(expected).as_deref(), Some(expected), "what it returns is understood too");
        }
    }

    #[test]
    fn rejects_what_can_not_be_a_channel() {
        let long = "a".repeat(MAX_NAME + 1);
        for typed in [
            "",
            "@",
            "@..",
            "two words",
            "a\r\nHost: b",
            "a?b=c",
            "%",
            "youtube.com",
            "https://ana",
            "https://twitch.tv/ana",
            "tiktok.com/@ana",
            "youtube.com.evil.com/@ana",
            "https://evil.com/https://youtube.com/@ana",
            "youtube.com/feed/you",
            "youtube.com/@",
            "youtube.com/@a%2Fb",
            "youtube.com/@a%0d%0ab",
            "youtube.com/channel/UCshort",
            "youtube.com/watch?v=short",
            "youtube.com/watch?v=1234567/901",
            "youtube.com/watch",
            "youtu.be/",
            "/",
            &long,
        ] {
            assert_eq!(channel(typed), None, "{typed}");
        }
    }

    #[test]
    fn asks_for_the_right_page() {
        assert_eq!(path("@Ana"), "/@Ana/live?hl=en");
        assert_eq!(path("@ñ"), "/@%C3%B1/live?hl=en");
        assert_eq!(path("youtube.com/c/Ana"), "/c/Ana/live?hl=en");
        assert_eq!(path(&format!("youtube.com/watch?v={VIDEO}")), format!("/watch?v={VIDEO}&hl=en"));
    }

    #[test]
    fn picks_from_the_middle_of_anything() {
        let json = r#"{"a": "}\"b\":{", "b": [1, {"c": 2}], "c": {"d": {"e": "\u00f1}"}, "x": tru</script> <p>"#;
        assert_eq!(pick(json, "c/d/e"), Some("ñ}".into()));
        assert_eq!(pick(json, "b"), Some(json!([1, {"c": 2}])));
        for path in ["c", "c/x", "b/c", "a/d", "z"] {
            assert_eq!(pick(json, path), None, "{path}");
        }
        assert_eq!(pick(&"{\"a\":".repeat(100_000), "a/a"), None, "too deep");
        let page = r#"name = {} name = {"a":1} var name = {"b":{"c":2}};"#;
        assert_eq!(embedded(page, "name", "b/c"), Some(2.into()));
        assert_eq!(embedded("name", "name", "b"), None);
    }

    #[test]
    fn finds_the_live_of_a_channel() {
        let details = json!({"videoId": VIDEO, "title": "var ytInitialPlayerResponse = {};</b>\"", "isLive": true});
        let live = json!({"playabilityStatus": {"status": "OK"}, "videoDetails": details});
        assert_eq!(find_live(&watch(live), false).unwrap(), VIDEO);
        let dates = json!({"playerMicroformatRenderer": {"liveBroadcastDetails": {"isLiveNow": true}}});
        let other = json!({"playabilityStatus": {"status": "UNPLAYABLE", "reason": "Who knows"}, "videoDetails": {"videoId": VIDEO}, "microformat": dates});
        assert_eq!(find_live(&watch(other), false).unwrap(), VIDEO, "the video does not play, but its chat may");
    }

    #[test]
    fn waits_for_what_has_not_started() {
        let page = r#"<script>var ytInitialPlayerResponse = null;</script><script>var ytInitialData = {"metadata":{"channelMetadataRenderer":{}}};</script>"#;
        assert_eq!(find_live(page, false), Err(End::NotLive));
        let details = json!({"videoId": VIDEO, "isUpcoming": true, "isLiveContent": true});
        let scheduled = watch(json!({"playabilityStatus": {"status": "LIVE_STREAM_OFFLINE", "reason": "Live in 2 hours"}, "videoDetails": details}));
        assert_eq!(find_live(&scheduled, false), Err(End::NotLive));
        assert_eq!(find_live(&scheduled, true), Err(End::NotLive));
    }

    #[test]
    fn a_video_that_is_over_is_not_waited_for() {
        let dates = json!({"playerMicroformatRenderer": {"liveBroadcastDetails": {"isLiveNow": false, "endTimestamp": "2026-01-01T00:00:00Z"}}});
        let over = json!({"playabilityStatus": {"status": "OK"}, "videoDetails": {"videoId": VIDEO, "isLiveContent": true}, "microformat": dates});
        assert!(matches!(find_live(&watch(over.clone()), true), Err(End::Permanent(r)) if r.contains("over")));
        assert_eq!(find_live(&watch(over), false), Err(End::NotLive));
        let song = json!({"playabilityStatus": {"status": "OK"}, "videoDetails": {"videoId": VIDEO, "isLiveContent": false}});
        assert!(matches!(find_live(&watch(song), true), Err(End::Permanent(r)) if r.contains("not a live")));
        let none = json!({"playabilityStatus": {"status": "ERROR", "reason": "Video unavailable"}});
        assert!(matches!(find_live(&watch(none), true), Err(End::Permanent(_))));
    }

    #[test]
    fn says_why_a_live_is_closed() {
        let ask = |status: &str, reason: &str| {
            let details = json!({"videoId": VIDEO, "isLive": true});
            find_live(&watch(json!({"playabilityStatus": {"status": status, "reason": reason}, "videoDetails": details})), false).unwrap_err()
        };
        assert!(matches!(ask("LOGIN_REQUIRED", "Sign in to confirm you\u{2019}re not a bot"), End::Refused(..)));
        for (status, why, expected) in [
            ("LOGIN_REQUIRED", "Sign in to confirm your age", "age limit"),
            ("LOGIN_REQUIRED", "This is a private video", "private"),
            ("LOGIN_REQUIRED", "", "account"),
            ("UNPLAYABLE", "Join this channel to get access to members-only content like this video", "members"),
            ("UNPLAYABLE", "The uploader has not made this video available in your country", "country"),
        ] {
            let end = ask(status, why);
            assert!(matches!(&end, End::Temporary(r) if r.contains(expected)), "{why}: {end:?}");
        }
    }

    #[test]
    fn says_when_a_page_is_not_what_it_was() {
        for page in ["", "<html>", "var ytInitialPlayerResponse = {", "ytInitialPlayerResponse = {\"playabilityStatus\": "] {
            assert!(reason(find_live(page, false).unwrap_err()).contains("changed"), "{page}");
            assert!(reason(open(page).unwrap_err()).contains("changed"), "{page}");
        }
        assert!(reason(find_live(&watch(json!({"playabilityStatus": {"status": "OK"}})), false).unwrap_err()).contains("changed"));
        assert!(matches!(find_live("<form id=\"captcha-form\">", false), Err(End::Refused(..))));
        assert!(matches!(find_live("<form action=\"https://consent.youtube.com/save\">", false), Err(End::Refused(..))));
        let gone = r#"var ytInitialData = {"alerts":[{"alertRenderer":{"type":"ERROR","text":{"simpleText":"This channel does not exist."}}}]};"#;
        assert_eq!(find_live(gone, false), Err(no_channel()));
    }

    #[test]
    fn prefers_all_the_messages() {
        let view = |title: &str, token: &str| json!({"title": title, "continuation": {"reloadContinuationData": {"continuation": token}}});
        let page = |views: Value| {
            chat_page(json!({"liveChatRenderer": {
                "continuations": [{"invalidationContinuationData": {"continuation": "own", "timeoutMs": 10000}}],
                "actions": [said(json!({"message": {"runs": [{"text": "window[\"ytInitialData\"] = {\"contents\":{}};"}]}}))],
                "header": {"liveChatHeaderRenderer": {"viewSelector": {"sortFilterSubMenuRenderer": {"subMenuItems": views}}}},
            }}))
        };
        let chat = open(&page(json!([view("Live chat", "all"), view("Top chat", "top")]))).unwrap();
        let path = "/youtubei/v1/live_chat/get_live_chat?prettyPrint=false&key=AIza-_9";
        assert_eq!(chat, Chat { path: path.into(), version: "2.20261201.01.00".into(), next: "all".into() });
        assert_eq!(open(&page(json!([view("Destacado", "top"), view("Todo", "all")]))).unwrap().next, "all", "in another language");
        assert_eq!(open(&page(json!(null))).unwrap().next, "own", "without a menu");
    }

    #[test]
    fn says_why_there_is_no_chat() {
        let page = |text: &str| open(&chat_page(json!({"messageRenderer": {"text": {"runs": [{"text": text}]}}}))).unwrap_err();
        assert!(reason(page("Chat is disabled for this live stream.")).contains("turned off"));
        assert!(reason(page("Members-only")).contains("members"));
        assert_eq!(page("Live chat replay is not available"), End::NotLive);
        assert_eq!(open(&chat_page(json!({"liveChatRenderer": {"isReplay": true}}))), Err(End::NotLive));
    }

    #[test]
    fn reads_who_said_what() {
        let action = said(json!({
            "id": "1", "authorName": {"simpleText": "@ana"}, "authorExternalChannelId": ANA,
            "message": {"runs": [
                {"text": "hola "}, {"emoji": {"emojiId": "👋🏽"}}, {"emoji": {"emojiId": "UC1/x", "isCustomEmoji": true}}, {"text": "مرحبا"},
            ]},
            "authorBadges": [
                {"liveChatAuthorBadgeRenderer": {"icon": {"iconType": "MODERATOR"}}},
                {"liveChatAuthorBadgeRenderer": {"icon": {"iconType": "VERIFIED"}}},
                {"liveChatAuthorBadgeRenderer": {"customThumbnail": {"thumbnails": []}, "tooltip": "Member (1 month)"}},
            ],
        }));
        let roles = Roles { moderator: true, subscriber: true, ..Default::default() };
        let who = Person { id: Platform::YouTube.id(ANA), nick: "@ana".into(), username: "ana".into(), roles, ..Default::default() };
        assert_eq!(message(&action), Some(("1", Event { who, kind: Kind::Chat("hola 👋🏽 مرحبا".into()) })));
    }

    #[test]
    fn a_paid_message_is_read_and_a_sticker_is_not() {
        let what = json!({"id": "1", "message": {"simpleText": "go!"}, "purchaseAmountText": {"simpleText": "$5"}});
        let paid = |kind: &str| json!({"addChatItemAction": {"item": {kind: what}}});
        assert_eq!(message(&paid("liveChatPaidMessageRenderer")).unwrap().1.kind, Kind::Chat("go!".into()));
        assert_eq!(message(&paid("liveChatPaidStickerRenderer")), None);
    }

    #[test]
    fn nasty_messages_do_no_harm() {
        let only_picture = json!({"message": {"runs": [{"emoji": {"emojiId": "UC1/x", "isCustomEmoji": true}}]}});
        for m in [json!(null), json!([]), json!({}), json!({"message": 1}), json!({"message": {"runs": {"text": "x"}}}), only_picture] {
            assert_eq!(message(&said(m)), None);
        }
        for action in [json!(null), json!(1), json!([]), json!({"addChatItemAction": "x"}), json!({"removeChatItemAction": {"targetItemId": "1"}})] {
            assert_eq!(message(&action), None);
        }
        let odd = said(json!({"id": 7, "authorName": [], "authorExternalChannelId": "", "authorBadges": {"x": 1}, "message": {"runs": [1, {"text": "hi"}]}}));
        let (id, event) = message(&odd).unwrap();
        assert_eq!((id, event.who), ("", Person::default()), "nobody shares a number with a stranger");
    }

    #[test]
    fn tells_only_what_is_new() {
        let (mut seen, mut o) = (Seen::default(), Heard::default());
        let m = |id: &str| said(json!({"id": id, "message": {"simpleText": id}}));
        let next = hear(&answer(json!([m("a"), m("b")])), &mut seen, false, &mut o).unwrap();
        assert_eq!(next, ("more".into(), Duration::from_millis(1500)));
        assert!(o.0.is_empty(), "what was said before arriving");
        hear(&answer(json!([m("b"), m("c"), m("c"), m(""), m("")])), &mut seen, true, &mut o).unwrap();
        assert_eq!(o.0.into_iter().map(|e| e.kind).collect::<Vec<_>>(), [Kind::Chat("c".into())], "nothing twice, and nothing without a text");
        (0..5000).for_each(|i| assert!(seen.is_new(&i.to_string())));
        assert_eq!(seen.0.len(), MAX_REMEMBERED);
    }

    #[test]
    fn knows_when_the_live_ends() {
        let heard = |answer: &str, joined| hear(answer, &mut Seen::default(), joined, &mut Heard::default());
        let ended = r#"{"responseContext":{}}"#;
        assert_eq!(heard(ended, true), Err(End::NotLive));
        assert!(matches!(heard(ended, false), Err(End::Temporary(_))));
        let seek =
            r#"{"responseContext":{},"continuationContents":{"liveChatContinuation":{"continuations":[{"playerSeekContinuationData":{"continuation":"x"}}]}}}"#;
        assert_eq!(heard(seek, true), Err(End::NotLive));
        for odd in ["", "[]", "<html>", "{\"error\":{}}"] {
            assert!(matches!(heard(odd, true), Err(End::Temporary(_))), "{odd}");
        }
    }

    #[test]
    fn waits_what_it_is_told_within_reason() {
        let pause = |ms: Value| turn(&json!([{}, {"timedContinuationData": {"continuation": "x", "timeoutMs": ms}}])).unwrap().1.as_millis();
        assert_eq!([json!(0), json!(8500), json!(u64::MAX), json!(-1), json!("x")].map(pause), [1000, 8500, 60_000, 5000, 5000]);
        assert_eq!(turn(&json!([{"timedContinuationData": {"timeoutMs": 1}}])), None);
    }

    #[test]
    fn goes_nowhere_else() {
        assert_eq!(same_site("/channel/x?a=b").unwrap(), "/channel/x?a=b");
        assert_eq!(same_site("https://www.youtube.com/watch?v=1").unwrap(), "/watch?v=1");
        assert!(matches!(same_site("https://consent.youtube.com/m?continue=x"), Err(End::Refused(r, _)) if r.contains("cookies")));
        assert!(matches!(same_site("https://www.google.com/sorry/index?continue=x"), Err(End::Refused(r, _)) if r.contains("person")));
        for to in ["//evil.com/x", "https://evil.com", "https://www.youtube.com@evil.com/", "", "https://accounts.google.com/x"] {
            assert!(matches!(same_site(to), Err(End::Temporary(_))), "{to}");
        }
    }

    #[test]
    fn whatever_arrives_it_goes_on() {
        let one = said(
            json!({"id": "a", "message": {"runs": [{"text": "hi ñ"}, {"emoji": {"emojiId": "😀", "shortcuts": [":x:"]}}]}, "authorName": {"simpleText": "@Ana"},
            "authorExternalChannelId": ANA, "authorPhoto": {"thumbnails": [{"url": "https://yt4.ggpht.com/x"}]}, "timestampUsec": "1790000000000000"}),
        );
        let mut seen = Seen::default();
        crate::damage::damage(answer(json!([one])).as_bytes(), |data| drop(hear(&String::from_utf8_lossy(data), &mut seen, true, &mut Heard::default())));
        let page = watch(json!({"videoDetails": {"videoId": VIDEO, "isLive": true}, "playabilityStatus": {"status": "OK"}}));
        crate::damage::damage(page.as_bytes(), |data| {
            let page = String::from_utf8_lossy(data);
            _ = (find_live(&page, true), find_live(&page, false));
        });
        let page = chat_page(json!({"liveChatRenderer": {"continuations": [{"timedContinuationData": {"timeoutMs": 1, "continuation": "x"}}]}}));
        crate::damage::damage(page.as_bytes(), |data| drop(open(&String::from_utf8_lossy(data))));
    }
}

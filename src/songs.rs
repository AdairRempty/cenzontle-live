//! Songs requested by the audience. Without Spotify it is a list the streamer ticks off. With it, each request
//! is searched for and sent as the next one when the previous one starts: its API can't remove anything from
//! the queue, so the rest waits here, where that is still possible.
//!
//! A thread talks to Spotify, and it only exists while it has something to do. Anyone can request: everything
//! they type is cleaned, limited and treated as text.

use crate::config::{Audience, Config};
use crate::notices;
use crate::points::Payment;
use crate::spotify::{self, Client, Failure, LoginAttempt, Playback, Session, Song};
use crate::state::State;
use crate::text::clean;
use crate::tiktok::{Event, Kind};
use crate::{gifts, languages, people};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::collections::HashMap;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Condvar, Mutex};
use std::time::{Duration, Instant};
use unicode_normalization::{UnicodeNormalization, char::is_combining_mark};

const MAX_TEXT: usize = 100;
const MAX_TITLE: usize = 200;
/// Searches waiting. Any more are rejected: nobody should be able to use up the Spotify quota.
const MAX_SEARCHING: usize = 5;
const MAX_CREDITS: u32 = 10;
/// Of those that come next, how many the overlay can show.
const SHOWN_NEXT: usize = 3;
/// People whose last request is remembered. Past this, whoever can already request again is forgotten.
const MAX_PEOPLE: usize = 1000;
/// At most this many rejections are announced: one every so often, so nobody floods the chat with them.
const BETWEEN_REJECTIONS_MS: u64 = 3000;
/// After searching for something that does not exist, it can be corrected soon.
const WAIT_TO_CORRECT_MS: u64 = 10_000;

/// How often Spotify is asked what is playing: with someone looking, and without.
const LOOK_MS: u64 = 10_000;
const LOOK_LESS_MS: u64 = 30_000;
const LOOK_MIN_MS: u64 = 3000;
/// An overlay or panel that has not asked in this time was closed.
const ATTENTIVE_MS: u64 = 25_000;
/// With a longer wait than this, whoever requested should know.
const LONG_WAIT_MS: u64 = 30_000;
const RETRY_MS: u64 = 5000;
const MAX_RETRY_MS: u64 = 600_000;
const MAX_ATTEMPTS: u32 = 3;
const STACK: usize = 256 * 1024;

/// What the streamer should know or fix.
const DEVICE: &str = "Open Spotify and play something.";
const PREMIUM: &str = "Spotify requires a Premium account.";
const NOT_REGISTERED: &str = "Add your account under “User Management” in your Spotify app.";
const RATE_LIMITED: &str = "Spotify asks to wait a while.";
const UNREACHABLE: &str = "Spotify isn't responding. Still trying.";
const RECONNECT: &str = "Connect Spotify again.";
const DENIED: &str = "You didn't grant permission on Spotify.";
const NO_ID: &str = "Paste your Spotify app's Client ID first.";
const TERMS: &str = "Accept the terms of use first.";
const NO_HTTPS: &str = "Spotify requires HTTPS: open the panel through your domain or on the app's computer.";
const NO_RANDOM: &str = "Could not prepare the connection.";

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
#[serde(default)]
pub struct Settings {
    pub enabled: bool,
    pub command: String,
    /// The one each person uses to remove the last song they requested.
    pub remove_command: String,
    /// Off, only the streamer removes songs.
    pub remove: bool,
    /// Who may request, besides sending the gift if there is one.
    pub who: Audience,
    /// Only whoever sends this gift can request, one song each. "" = anyone.
    pub gift: String,
    /// The streamer accepts each one.
    pub approve: bool,
    /// Points each one costs, if they are on.
    pub cost: u32,
    pub max: usize,
    /// 0 = no limit, in all three.
    pub per_person: usize,
    pub wait: u32,
    pub minutes: u32,
    pub no_explicit: bool,
    /// Artists or words, on top of the usual blocked words.
    pub blocked: Vec<String>,
    /// Say out loud what is accepted or rejected.
    pub announce: bool,
    /// Identifier of the streamer's Spotify app. It is not a secret.
    pub spotify: String,
    /// The streamer accepted the terms of use: their live will not broadcast Spotify's music.
    pub spotify_terms: bool,
}

impl Default for Settings {
    fn default() -> Self {
        Settings {
            enabled: false,
            command: "!song".into(),
            remove_command: "!remove".into(),
            remove: true,
            who: Audience::default(),
            gift: String::new(),
            approve: false,
            cost: 0,
            max: 20,
            per_person: 2,
            wait: 60,
            minutes: 8,
            no_explicit: false,
            blocked: vec![],
            announce: false,
            spotify: String::new(),
            spotify_terms: false,
        }
    }
}

impl Settings {
    /// `song`, `remove`: the commands of the live's language.
    pub fn normalize(mut self, song: &str, remove: &str) -> Self {
        for (command, factory) in [(&mut self.command, song), (&mut self.remove_command, remove)] {
            // If empty, every chat message would be a request.
            *command = command.split_whitespace().next().unwrap_or(factory).to_lowercase();
        }
        notices::set_apart(&mut [(&mut self.command, song), (&mut self.remove_command, remove)]);
        self.gift = self.gift.trim().to_lowercase();
        self.max = self.max.clamp(1, 100);
        self.who.club_level = self.who.club_level.max(1);
        self.blocked.iter_mut().for_each(|b| *b = b.trim().to_lowercase());
        self.blocked.retain(|b| !key(b).is_empty());
        self.spotify = self.spotify.trim().chars().filter(char::is_ascii_alphanumeric).take(64).collect();
        self
    }
}

/// What is told in the chat, and out loud if wanted.
pub struct Note {
    pub nick: String,
    pub text: String,
    pub said: Option<String>,
    /// The points it had cost, if it will not play.
    pub refund: Option<Payment>,
}

#[derive(Clone, PartialEq, Debug)]
enum Phase {
    /// Spotify still has to be asked which one it is: the text to search for.
    Searching(String),
    ToApprove,
    Queued,
    /// Already in the Spotify queue. true = the streamer removed it: it will be skipped when it starts.
    Sent(bool),
}

#[derive(Clone)]
struct Entry {
    n: u64,
    /// The person's; 0 = the streamer.
    id: i64,
    nick: String,
    song: Song,
    phase: Phase,
    attempts: u32,
    /// The points it cost.
    paid: Option<Payment>,
}

#[derive(Default)]
struct Requester {
    /// Requests earned with gifts.
    credits: u32,
    /// Until when they can't request another one.
    wait: u64,
    /// The same after removing their own, gift or not: otherwise requesting and removing in a loop
    /// would spend the streamer's Spotify quota.
    pause: u64,
}

struct NowPlaying {
    playback: Playback,
    nick: String,
    /// When Spotify was asked.
    spoken: u64,
    /// When it started, had there been no pauses. It only changes if someone moves it: that is how the overlay
    /// knows when to move the bar.
    start: i64,
}

impl NowPlaying {
    fn progress(&self, now: u64) -> u64 {
        let elapsed = if self.playback.playing { now - self.spoken } else { 0 };
        (self.playback.position_ms + elapsed).min(self.playback.song.length_ms)
    }
}

#[derive(Debug, PartialEq)]
enum Reason {
    NotAllowed,
    Empty,
    Link,
    Full,
    NeedsGift,
    TooMany,
    Wait(u64),
    NowPlaying,
    NotFound,
    Repeated,
    TooLong,
    Explicit,
    Blocked,
    Declined,
    /// Removed by whoever requested it. Nothing is said.
    Withdrawn,
    /// How many points they need. The app says it as with anything else that costs them.
    Points(i64),
}

impl Reason {
    /// Its name in `languages/*.json`, and the detail it carries in the middle.
    fn key(&self, a: &Settings) -> (&'static str, String) {
        let name = match self {
            // These two are never told from here.
            Reason::Points(_) | Reason::NotAllowed => "not_allowed",
            Reason::Empty => return ("empty", a.command.clone()),
            Reason::NeedsGift => return ("needs_gift", a.gift.clone()),
            Reason::Wait(seconds) => return ("wait", seconds.to_string()),
            Reason::Link => "link",
            Reason::Full => "full",
            Reason::TooMany => "too_many",
            Reason::NowPlaying => "now",
            Reason::NotFound => "not_found",
            Reason::Repeated => "repeated",
            Reason::TooLong => "too_long",
            Reason::Explicit => "explicit",
            Reason::Blocked => "blocked",
            Reason::Declined | Reason::Withdrawn => "refused",
        };
        (name, String::new())
    }

    fn text(&self, language: &str, a: &Settings) -> String {
        let (name, mut datum) = self.key(a);
        if *self == Reason::NotAllowed {
            let q = &a.who;
            let groups =
                [(q.followers, "followers"), (q.subscribers, "subscribers"), (q.gifters, "gifters"), (q.club, "fan_club"), (q.moderators, "moderators")];
            let chosen = groups.iter().filter(|(on, _)| *on).map(|(_, g)| languages::text(language, "songs", g));
            datum = chosen.collect::<Vec<_>>().join(", ");
            if datum.is_empty() {
                return Reason::NowPlaying.text(language, a);
            }
        }
        languages::text(language, "songs", name).replace("{}", &datum)
    }

    fn note(&self, nick: &str, c: &Config) -> Note {
        let reason = self.text(&c.language, &c.songs);
        Note::new(nick, c, |nick| if nick.is_empty() { reason.clone() } else { format!("{nick}: {reason}") })
    }
}

impl Note {
    fn new(nick: &str, c: &Config, phrase: impl Fn(&str) -> String) -> Self {
        let said = c.songs.announce.then(|| clean(&phrase(&if nick.is_empty() { String::new() } else { notices::said_nick(nick, c) })));
        Note { nick: nick.into(), text: phrase(nick), said, refund: None }
    }

    fn accepted(p: &Entry, c: &Config) -> Self {
        let which = p.song.name();
        Note::new(&p.nick, c, |nick| match nick {
            "" => format!("🎵 {which}"),
            _ => format!("🎵 {}", languages::text(&c.language, "songs", "requested").replacen("{nick}", nick, 1).replacen("{song}", &which, 1)),
        })
    }
}

impl Song {
    /// "Title (Artist)"
    fn name(&self) -> String {
        if self.artist.is_empty() { self.title.clone() } else { format!("{} ({})", self.title, self.artist) }
    }

    fn json(&self) -> Value {
        // The link is built here with the identifier already checked.
        let url = if self.id.is_empty() { String::new() } else { format!("https://open.spotify.com/track/{}", self.id) };
        json!({"title": self.title, "artist": self.artist, "cover": self.cover, "url": url})
    }
}

/// Without control characters, invisible letters, marks that change the direction of the text or piles of
/// accents.
fn sanitize(text: &str, max: usize) -> String {
    let invisible = |c: char| matches!(c, '\u{ad}' | '\u{61c}' | '\u{180e}' | '\u{200b}'..='\u{200f}' | '\u{202a}'..='\u{202e}' | '\u{2060}'..='\u{206f}' | '\u{feff}' | '\u{e0000}'..='\u{e007f}');
    let mut marks = 0;
    let clean = text.nfkc().filter(|c| !invisible(*c)).map(|c| if c.is_control() { ' ' } else { c }).filter(|c| {
        marks = if is_combining_mark(*c) { marks + 1 } else { 0 };
        marks <= 2
    });
    let clean: String = clean.take(max * 4).collect();
    let clean: Vec<_> = clean.split_whitespace().collect();
    clean.join(" ").chars().take(max).collect::<String>().trim_end().into()
}

/// For comparing: without capitals, accents or symbols.
fn key(text: &str) -> String {
    let letters: String =
        text.nfkd().filter(|c| !is_combining_mark(*c)).flat_map(char::to_lowercase).map(|c| if c.is_alphanumeric() { c } else { ' ' }).collect();
    letters.split_whitespace().collect::<Vec<_>>().join(" ")
}

/// Spotify always finds something, even for letters typed at random. Counts how many pairs of letters of what was asked
/// for are in the title or the artist, which forgives typos.
fn resembles(asked: &str, song: &Song) -> bool {
    if find_link(asked).is_some() {
        return true;
    }
    let (asked, found) = (key(asked), key(&format!("{} {}", song.title, song.artist)));
    // With another alphabet on one side ("senbonzakura", 千本桜) there is nothing to compare.
    if !asked.is_ascii() || !found.is_ascii() {
        return true;
    }
    let pairs = |t: &str| t.split(' ').flat_map(|w| w.as_bytes().windows(2).map(|p| [p[0], p[1]]).collect::<Vec<_>>()).collect::<Vec<_>>();
    let (asked, found) = (pairs(&asked), pairs(&found));
    let there = asked.iter().filter(|p| found.contains(p)).count();
    there * 4 >= asked.len()
}

/// What follows the command. None if the message does not start with it. "!canción" works too.
fn after_command<'a>(message: &'a str, command: &str) -> Option<&'a str> {
    let without_accents = |t: &str| t.nfkd().filter(|c| !is_combining_mark(*c)).flat_map(char::to_lowercase).collect::<String>();
    let message = message.trim();
    let (word, rest) = message.split_once(char::is_whitespace).unwrap_or((message, ""));
    (without_accents(word) == without_accents(command)).then_some(rest)
}

/// What the Spotify app shares sometimes brings text besides the link.
fn find_link(text: &str) -> Option<String> {
    text.split_whitespace().find_map(spotify::from_link)
}

fn blocked(text: &str, c: &Config) -> bool {
    if c.filter.blocks(text) {
        return true;
    }
    let text = key(text);
    c.blocked_words.iter().chain(&c.songs.blocked).map(|p| key(p)).any(|p| !p.is_empty() && text.contains(&p))
}

#[derive(Debug, PartialEq)]
enum Step {
    Login(String),
    Search(u64, String),
    Enqueue(u64),
    Skip,
    /// Is the one that was sent still in their queue?
    Verify(u64),
    Look,
    /// Until then there is nothing to do; MAX = until something happens.
    Wait(u64),
}

#[derive(Default)]
struct Inner {
    requested: Vec<Entry>,
    counter: u64,
    people: HashMap<i64, Requester>,
    last_rejection: Option<u64>,

    // ---- Spotify ----
    /// Which app a saved session was looked up with: the file is only read once.
    parsed: Option<String>,
    session: Option<Session>,
    /// Changes on connecting or disconnecting: whatever the thread brings from the previous one is no longer
    /// valid.
    slot: u64,
    login: Option<LoginAttempt>,
    /// What the browser brought, not redeemed yet.
    code: Option<String>,
    working: bool,
    sleeps_until: u64,
    now: Option<NowPlaying>,
    /// When it was last asked what is playing.
    looked: Option<u64>,
    /// Until when someone is watching the overlay or the panel.
    attentive: u64,
    skip: bool,
    verify: bool,
    /// Nothing is asked before this: Spotify asked for it, or it is not responding.
    not_before: u64,
    /// No other one is sent before this: there is nowhere to play it.
    enqueue_from: u64,
    failures: u32,
    without_device: u32,
    problem: &'static str,
}

impl Inner {
    fn search(&self, n: u64) -> Option<usize> {
        self.requested.iter().position(|p| p.n == n)
    }

    /// Reads the saved session the first time it is needed.
    fn prepare(&mut self, id: &str) {
        if self.parsed.as_deref() != Some(id) {
            self.parsed = Some(id.into());
            self.set_session(if id.is_empty() { None } else { Session::read(id) });
        }
    }

    /// Can this person request? The streamer (0) always can.
    fn admits(&self, id: i64, c: &Config, now: u64) -> Result<(), Reason> {
        let a = &c.songs;
        let tally = |f: &dyn Fn(&Entry) -> bool| self.requested.iter().filter(|p| f(p)).count();
        if tally(&|p| p.phase != Phase::Sent(true)) >= a.max {
            return Err(Reason::Full);
        }
        let person = self.people.get(&id);
        let pause = person.map_or(0, |p| p.pause.saturating_sub(now));
        if id == 0 {
        } else if pause > 0 {
            return Err(Reason::Wait(pause.div_ceil(1000)));
        } else if !a.gift.is_empty() {
            if person.is_none_or(|p| p.credits == 0) {
                return Err(Reason::NeedsGift);
            }
        } else if a.per_person > 0 && tally(&|p| p.id == id && p.phase != Phase::Sent(true)) >= a.per_person {
            return Err(Reason::TooMany);
        } else {
            // If the streamer shortens the wait, it applies right away.
            let remaining = person.map_or(0, |p| p.wait.saturating_sub(now)).min(u64::from(a.wait) * 1000);
            if remaining > 0 {
                return Err(Reason::Wait(remaining.div_ceil(1000)));
            }
        }
        let busy = tally(&|p| matches!(p.phase, Phase::Searching(_))) >= MAX_SEARCHING || self.not_before > now + LONG_WAIT_MS;
        if self.session.is_some() && busy { Err(Reason::NowPlaying) } else { Ok(()) }
    }

    fn person(&mut self, id: i64, now: u64) -> &mut Requester {
        if self.people.len() >= MAX_PEOPLE && !self.people.contains_key(&id) {
            self.people.retain(|_, p| p.credits > 0 || p.wait.max(p.pause) > now);
            // Better that one loses what they had than everyone.
            if self.people.len() >= MAX_PEOPLE
                && let Some(any) = self.people.keys().next().copied()
            {
                self.people.remove(&any);
            }
        }
        self.people.entry(id).or_default()
    }

    fn request(&mut self, (id, nick): (i64, &str), text: &str, c: &Config, now: u64, pay: Pay) -> Result<Option<Note>, Reason> {
        let text = sanitize(text, MAX_TEXT);
        if key(&text).is_empty() {
            return Err(Reason::Empty);
        }
        let with_spotify = self.session.is_some();
        let is_link = ["://", "www.", "spotify.", "spotify:"].iter().any(|e| text.contains(e));
        if is_link && !(with_spotify && find_link(&text).is_some()) {
            return Err(Reason::Link);
        }
        self.admits(id, c, now)?;
        let song = Song { title: text.clone(), ..Default::default() };
        if !with_spotify {
            self.check(&song, 0, c)?;
        }
        // The last thing: whatever else prevents it, nobody pays for it.
        let paid = pay(c.songs.cost).map_err(Reason::Points)?;
        if id != 0 {
            let p = self.person(id, now);
            p.wait = now + u64::from(c.songs.wait) * 1000;
            p.credits = p.credits.saturating_sub(1);
        }
        self.counter += 1;
        let phase = if with_spotify { Phase::Searching(text) } else { Self::after_choosing(id, c) };
        self.requested.push(Entry { n: self.counter, id, nick: sanitize(nick, MAX_TEXT), song, phase, attempts: 0, paid });
        let p = &self.requested[self.requested.len() - 1];
        Ok((p.phase == Phase::Queued).then(|| Note::accepted(p, c)))
    }

    /// What the streamer requests does not wait for their own approval.
    fn after_choosing(id: i64, c: &Config) -> Phase {
        if c.songs.approve && id != 0 { Phase::ToApprove } else { Phase::Queued }
    }

    /// Why this song can't go in. `own`: its own request, which does not count as repeated.
    fn check(&self, x: &Song, own: u64, c: &Config) -> Result<(), Reason> {
        let a = &c.songs;
        if blocked(&x.title, c) || blocked(&x.artist, c) {
            return Err(Reason::Blocked);
        }
        let same = |o: &Song| o.is(x) || key(&o.title) == key(&x.title) && key(&o.artist) == key(&x.artist);
        let others = self.requested.iter().filter(|p| p.n != own && !matches!(p.phase, Phase::Searching(_)));
        if others.map(|p| &p.song).chain(self.now.iter().map(|a| &a.playback.song)).any(same) {
            return Err(Reason::Repeated);
        }
        if a.minutes > 0 && x.length_ms > u64::from(a.minutes) * 60_000 {
            return Err(Reason::TooLong);
        }
        if a.no_explicit && x.explicit { Err(Reason::Explicit) } else { Ok(()) }
    }

    /// The first one or, if it is too long or explicit, another version by the same artist that is allowed.
    fn choose(&self, found: &[Song], own: u64, c: &Config) -> Result<Song, Reason> {
        let first = found.first().ok_or(Reason::NotFound)?;
        match self.check(first, own, c) {
            Ok(()) => Ok(first.clone()),
            Err(m @ (Reason::TooLong | Reason::Explicit)) => {
                let title = key(&first.title);
                let similar = |x: &&Song| x.artist == first.artist && key(&x.title).starts_with(&title) && self.check(x, own, c).is_ok();
                found[1..].iter().find(similar).cloned().ok_or(m)
            }
            Err(m) => Err(m),
        }
    }

    /// Removes a request and, if it cost a gift, gives it back so they can request another one.
    fn reject(&mut self, i: usize, reason: Reason, c: &Config, now: u64) -> Note {
        let p = self.requested.remove(i);
        if p.id != 0 {
            let with_gift = !c.songs.gift.is_empty();
            let person = self.person(p.id, now);
            person.credits = (person.credits + u32::from(with_gift)).min(MAX_CREDITS);
            if reason == Reason::Withdrawn {
                person.pause = now + WAIT_TO_CORRECT_MS;
            } else {
                person.wait = person.wait.min(now + WAIT_TO_CORRECT_MS);
            }
        }
        Note { refund: p.paid, ..reason.note(&p.nick, c) }
    }

    /// What Spotify found for a request. None if it is gone.
    fn found_songs(&mut self, n: u64, found: Vec<Song>, c: &Config, now: u64) -> Option<Note> {
        let i = self.search(n)?;
        let asked = if let Phase::Searching(t) = &self.requested[i].phase { t.clone() } else { String::new() };
        let found: Vec<_> = found
            .into_iter()
            .filter(|x| resembles(&asked, x))
            .map(|x| Song { title: sanitize(&x.title, MAX_TITLE), artist: sanitize(&x.artist, MAX_TITLE), ..x })
            .collect();
        match self.choose(&found, n, c) {
            Ok(x) => {
                let p = &mut self.requested[i];
                p.song = x;
                p.phase = Self::after_choosing(p.id, c);
                (p.phase == Phase::Queued).then(|| Note::accepted(p, c))
            }
            Err(m) => Some(self.reject(i, m, c, now)),
        }
    }

    // ---- Spotify ----

    fn sent(&self) -> Option<&Entry> {
        self.requested.iter().find(|p| matches!(p.phase, Phase::Sent(_)))
    }

    /// When it is time to ask what is playing. MAX if nobody cares.
    fn when_to_look(&self, now: u64) -> u64 {
        let attentive = self.attentive > now;
        if !attentive && self.sent().is_none() {
            return u64::MAX;
        }
        let Some(looked) = self.looked else { return 0 };
        match self.now.as_ref().filter(|a| a.playback.playing) {
            Some(a) => {
                let end = a.spoken + a.playback.song.length_ms.saturating_sub(a.playback.position_ms) + 1000;
                (looked + if attentive { LOOK_MS } else { LOOK_LESS_MS }).min(end).max(looked + LOOK_MIN_MS)
            }
            None => looked + LOOK_LESS_MS,
        }
    }

    fn step(&mut self, now: u64) -> Step {
        if let Some(code) = self.code.take() {
            return Step::Login(code);
        }
        if self.session.is_none() {
            return Step::Wait(u64::MAX);
        }
        let searching = self.requested.iter().find_map(|p| if let Phase::Searching(t) = &p.phase { Some((p.n, t)) } else { None });
        let next_id = self.requested.iter().find(|p| p.phase == Phase::Queued && !p.song.id.is_empty() && self.sent().is_none());
        let look = self.when_to_look(now);
        let upcoming = if searching.is_some() || self.skip { 0 } else { look.min(next_id.map_or(u64::MAX, |_| self.enqueue_from)) };
        if upcoming == u64::MAX {
            return Step::Wait(u64::MAX);
        }
        if now < upcoming.max(self.not_before) {
            return Step::Wait(upcoming.max(self.not_before));
        }
        if std::mem::take(&mut self.skip) {
            return Step::Skip;
        }
        if let Some((n, text)) = searching {
            return Step::Search(n, text.clone());
        }
        if let Some(p) = next_id.filter(|_| now >= self.enqueue_from) {
            return Step::Enqueue(p.n);
        }
        if std::mem::take(&mut self.verify)
            && let Some(p) = self.sent()
        {
            return Step::Verify(p.n);
        }
        Step::Look
    }

    /// Notes what is playing. true if it is not the same as before.
    fn heard(&mut self, playback: Option<Playback>, now: u64) -> bool {
        self.looked = Some(now);
        let before = self.now.take();
        let Some(playback) = playback else { return before.is_some() };
        if playback.playing {
            self.enqueue_from = 0;
            self.without_device = 0;
            if self.problem == DEVICE {
                self.problem = "";
            }
        }
        let mut start = now as i64 - playback.position_ms as i64;
        let same = before.filter(|a| a.playback.song.is(&playback.song));
        if let Some(a) = same {
            let went_on = (a.start - start).abs() < 2000 && a.playback.playing;
            if went_on {
                start = a.start;
            }
            let change = !went_on || !playback.playing;
            self.now = Some(NowPlaying { playback, nick: a.nick, spoken: now, start });
            return change;
        }
        let mut nick = String::new();
        if let Some(i) = self.requested.iter().position(|p| matches!(p.phase, Phase::Sent(_)) && p.song.is(&playback.song)) {
            let p = self.requested.remove(i);
            self.skip |= p.phase == Phase::Sent(true);
            nick = p.nick;
        } else {
            // Another one started: they may have skipped or emptied the queue from Spotify itself.
            self.verify = self.sent().is_some();
        }
        self.now = Some(NowPlaying { playback, nick, spoken: now, start });
        true
    }

    /// When it can be tried again.
    fn failure(&mut self, f: &Failure, now: u64) {
        let retry = |times: u32| (RETRY_MS << times.min(10)).min(MAX_RETRY_MS);
        let (problem, wait) = match f {
            Failure::Session => {
                self.drop_session();
                (RECONNECT, 0)
            }
            Failure::NoDevice => {
                self.enqueue_from = now + retry(self.without_device + 1);
                self.without_device += 1;
                (DEVICE, 0)
            }
            Failure::Premium => (PREMIUM, MAX_RETRY_MS),
            Failure::NoPermission => (NOT_REGISTERED, MAX_RETRY_MS),
            Failure::RateLimit(s) => (RATE_LIMITED, s.saturating_mul(1000)),
            Failure::Network => {
                self.failures += 1;
                (UNREACHABLE, retry(self.failures - 1))
            }
        };
        self.problem = problem;
        self.not_before = now.saturating_add(wait);
    }

    fn set_session(&mut self, session: Option<Session>) {
        self.slot += 1;
        self.problem = "";
        self.not_before = 0;
        self.looked = None;
        // It is not known yet which song each entry of the manual list is.
        for p in self.requested.iter_mut().filter(|p| session.is_some() && p.song.id.is_empty()) {
            p.phase = Phase::Searching(p.song.title.clone());
        }
        self.session = session;
    }

    /// Forgets the account. Whatever was pending goes to the manual list.
    fn drop_session(&mut self) {
        self.session = None;
        self.now = None;
        self.slot += 1;
        Session::delete();
        self.requested.retain(|p| !matches!(p.phase, Phase::Sent(_)));
        for p in &mut self.requested {
            if matches!(p.phase, Phase::Searching(_)) {
                p.phase = Phase::ToApprove;
            }
        }
    }

    /// The one-hour permission changes by itself, and sometimes the permanent one does too.
    fn update_session(&mut self, new: &Session) {
        if let Some(s) = &mut self.session {
            if !s.same_permission(new) {
                _ = new.save();
            }
            *s = new.clone();
        }
    }

    /// There is something new to do: don't wait for one of our own retries to expire, only for what Spotify
    /// asks.
    fn insist(&mut self) {
        self.enqueue_from = 0;
        if self.problem != RATE_LIMITED {
            self.not_before = 0;
        }
    }

    fn list_mode(&self) -> bool {
        self.session.is_none()
    }
}

/// What to do with a chat message.
pub enum Response {
    NotForUs,
    Silent,
    With(Note),
    /// They need that many points more.
    Missing(i64),
}

/// Charges someone what it costs. Err: how many points they need. Nothing to give back if it was free.
pub type Pay<'a> = &'a mut dyn FnMut(u32) -> Result<Option<Payment>, i64>;

pub struct Songs {
    inner: Mutex<Inner>,
    /// Wakes the thread that talks to Spotify.
    notice: Condvar,
    /// There is work and that thread is not open. `State::watch` opens it.
    no_thread: AtomicBool,
    start: Instant,
}

impl Default for Songs {
    fn default() -> Self {
        Songs { inner: Default::default(), notice: Condvar::new(), no_thread: AtomicBool::new(false), start: Instant::now() }
    }
}

impl Songs {
    fn now(&self) -> u64 {
        self.start.elapsed().as_millis() as u64
    }

    pub fn need_thread(&self) -> bool {
        self.no_thread.load(Ordering::Relaxed)
    }

    fn wake(&self, i: &Inner) {
        if i.working {
            self.notice.notify_one();
        } else {
            self.no_thread.store(true, Ordering::Relaxed);
        }
    }

    fn with<T>(&self, c: &Config, f: impl FnOnce(&mut Inner, u64) -> T) -> T {
        let mut i = self.inner.lock().unwrap();
        i.prepare(&c.songs.spotify);
        f(&mut i, self.now())
    }

    /// Like `with`, and puts the thread to work if there is a Spotify session.
    fn change<T>(&self, c: &Config, f: impl FnOnce(&mut Inner, u64) -> T) -> T {
        self.with(c, |i, now| {
            let r = f(i, now);
            if i.session.is_some() || i.code.is_some() {
                self.wake(i);
            }
            r
        })
    }

    pub fn chat(&self, e: &Event, c: &Config, pay: Pay) -> Response {
        let a = &c.songs;
        let Kind::Chat(text) = &e.kind else { return Response::NotForUs };
        // Blocked messages go their own way: neither read nor shown.
        if !a.enabled || notices::blocked(e, c) {
            return Response::NotForUs;
        }
        if after_command(text, &a.remove_command).is_some() {
            if !a.remove {
                return Response::Silent;
            }
            let removed = self.change(c, |i, now| {
                let own_entry = i.requested.iter().rposition(|p| p.id == e.who.id && !matches!(p.phase, Phase::Sent(_)));
                own_entry.map(|n| i.reject(n, Reason::Withdrawn, c, now))
            });
            // Only their points are talked about.
            let paid = removed.filter(|n| n.refund.is_some());
            return paid.map_or(Response::Silent, |n| Response::With(Note { text: String::new(), said: None, ..n }));
        }
        let Some(text) = after_command(text, &a.command) else { return Response::NotForUs };
        let allowed = people::is_read(e.who.roles, &a.who);
        self.change(c, |i, now| match if allowed { i.request((e.who.id, &e.who.nick), text, c, now, pay) } else { Err(Reason::NotAllowed) } {
            Ok(note) => note.map_or(Response::Silent, Response::With),
            Err(Reason::Points(missing)) => Response::Missing(missing),
            Err(_) if i.last_rejection.is_some_and(|t| now - t < BETWEEN_REJECTIONS_MS) => Response::Silent,
            Err(m) => {
                i.last_rejection = Some(now);
                Response::With(m.note(&e.who.nick, c))
            }
        })
    }

    pub fn gift(&self, e: &Event, c: &Config) {
        let a = &c.songs;
        if let Kind::Gift { name, count, .. } = &e.kind
            && a.enabled
            && !a.gift.is_empty()
            && gifts::matches(name, &a.gift, &c.language, &c.gifts)
        {
            self.with(c, |i, now| {
                let p = i.person(e.who.id, now);
                p.credits = p.credits.saturating_add(u32::try_from(*count).unwrap_or(1)).min(MAX_CREDITS);
            });
        }
    }

    /// Someone is watching what is playing.
    fn look(&self, i: &mut Inner, now: u64) {
        if i.session.is_some() {
            i.attentive = now + ATTENTIVE_MS;
            let due = i.when_to_look(now).max(i.not_before);
            if !i.working || due < i.sleeps_until {
                self.wake(i);
            }
        }
    }

    /// What the panel sees. null if it is not used.
    pub fn json(&self, c: &Config) -> Value {
        let a = &c.songs;
        self.with(c, |i, now| {
            if a.enabled {
                self.look(i, now);
            }
            let spotify = if i.session.is_some() {
                "yes"
            } else if i.code.is_some() {
                "signing_in"
            } else {
                "no"
            };
            if !a.enabled && i.requested.is_empty() && spotify == "no" && i.problem.is_empty() {
                return Value::Null;
            }
            let with_nick = |x: &Song, nick: &str| {
                let mut v = x.json();
                v["nick"] = nick.into();
                v
            };
            // In the manual list, the current one is the first.
            let first = if i.list_mode() { i.requested.iter().position(|p| p.phase == Phase::Queued) } else { None };
            let current = match (&i.now, first) {
                (Some(a), _) => {
                    let mut v = with_nick(&a.playback.song, &a.nick);
                    v["playing"] = a.playback.playing.into();
                    Some(v)
                }
                (_, Some(n)) => Some(with_nick(&i.requested[n].song, &i.requested[n].nick)),
                _ => None,
            };
            let requested = i.requested.iter().enumerate().filter(|(n, p)| Some(*n) != first && p.phase != Phase::Sent(true)).map(|(_, p)| {
                let mut v = with_nick(&p.song, &p.nick);
                v["n"] = p.n.into();
                v["phase"] = match p.phase {
                    Phase::Searching(_) => "searching",
                    Phase::ToApprove => "approve",
                    Phase::Queued => "queue",
                    Phase::Sent(_) => "sent",
                }
                .into();
                v
            });
            json!({"enabled": a.enabled, "spotify": spotify, "problem": i.problem, "current": current, "requested": requested.collect::<Vec<_>>()})
        })
    }

    /// What the overlay sees: what is playing or, in the manual list, the current one. And what comes next, if it shows it.
    pub fn overlay(&self, c: &Config) -> Value {
        self.with(c, |i, now| {
            self.look(i, now);
            let mut v = if i.list_mode() {
                let Some(p) = i.requested.iter().find(|p| p.phase == Phase::Queued) else { return Value::Null };
                json!({"title": p.song.title, "artist": p.song.artist, "nick": p.nick})
            } else {
                let Some(a) = i.now.as_ref().filter(|a| a.playback.playing) else { return Value::Null };
                let mut v = a.playback.song.json();
                v["nick"] = a.nick.as_str().into();
                v["duration"] = a.playback.song.length_ms.into();
                v["start"] = a.start.into();
                v["t"] = a.progress(now).into();
                v
            };
            if c.style.overlays.get("song").is_some_and(|o| o.next) {
                // Not those still to be approved: nobody has looked at what they say.
                let accepted = i.requested.iter().filter(|p| matches!(p.phase, Phase::Sent(false) | Phase::Queued));
                let coming = accepted.skip(usize::from(i.list_mode())).take(SHOWN_NEXT);
                v["next"] = coming.map(|p| json!({"title": p.song.title, "nick": p.nick})).collect();
            }
            v
        })
    }

    /// false if that response is not the expected one.
    fn come_back(&self, c: &Config, state: &str, code: &str) -> bool {
        self.change(c, |i, now| {
            let expected_one = i.login.as_ref().is_some_and(|e| e.matches_state(state, now));
            if expected_one && code.is_empty() {
                i.login = None;
                i.problem = DENIED;
            } else if expected_one {
                i.code = Some(code.into());
            }
            expected_one
        })
    }
}

/// The browser came back from Spotify. The thread redeems whatever it brings: the network can't be waited for
/// here.
pub fn come_back(state: &State, test: &str, code: &str) {
    if state.songs.come_back(&state.config(), test, code) {
        state.song(None);
    }
}

/// Address of the Spotify page that grants permission. `callback`: the one `spotify::callback` works out.
pub fn login(state: &State, callback: Option<String>) -> Result<String, &'static str> {
    let c = state.config();
    if c.songs.spotify.is_empty() {
        return Err(NO_ID);
    }
    if !c.songs.spotify_terms {
        return Err(TERMS);
    }
    let callback = callback.ok_or(NO_HTTPS)?;
    state.songs.with(&c, |i, now| {
        let e = LoginAttempt::new(&c.songs.spotify, callback, now).map_err(|_| NO_RANDOM)?;
        let url = e.address();
        i.login = Some(e);
        Ok(url)
    })
}

/// Commands from the panel.
pub fn run_command(path: &str, body: &[u8], state: &State) -> Result<(), (u16, String)> {
    let c = state.config();
    let data: Value = serde_json::from_slice(body).unwrap_or_default();
    let n = data["n"].as_u64().unwrap_or(0);
    let mut refunds = vec![];
    let note = state.songs.change(&c, |i, now| {
        i.insist();
        match path {
            "/song-request" => {
                return i
                    .request((0, ""), data["text"].as_str().unwrap_or_default(), &c, now, &mut |_| Ok(None))
                    .map_err(|m| (400, capitalized(&m.text("en", &c.songs))));
            }
            "/song-approve" => {
                if let Some(p) = i.requested.iter_mut().find(|p| p.n == n && p.phase == Phase::ToApprove) {
                    p.phase = Phase::Queued;
                    return Ok(Some(Note::accepted(p, &c)));
                }
            }
            "/song-remove" => {
                if let Some(k) = i.search(n) {
                    match i.requested[k].phase {
                        Phase::Sent(_) => i.requested[k].phase = Phase::Sent(true),
                        Phase::ToApprove => return Ok(Some(i.reject(k, Reason::Declined, &c, now))),
                        _ if i.requested[k].paid.is_some() => return Ok(Some(i.reject(k, Reason::Declined, &c, now))),
                        _ => _ = i.requested.remove(k),
                    }
                }
            }
            "/song-next" if i.list_mode() => {
                if let Some(k) = i.requested.iter().position(|p| p.phase == Phase::Queued) {
                    i.requested.remove(k);
                }
            }
            "/song-next" => i.skip = true,
            "/song-first" => {
                // What is playing, or was already sent to Spotify, does not wait any more.
                let waiting = |p: &Entry| p.phase == Phase::Queued;
                let from = i.search(n).filter(|k| waiting(&i.requested[*k]));
                let to = i.requested.iter().position(waiting).map(|first| first + usize::from(i.list_mode()));
                if let (Some(from), Some(to)) = (from, to)
                    && from > to
                {
                    i.requested[to..=from].rotate_right(1);
                }
            }
            "/songs-clear" => {
                refunds.extend(i.requested.iter().filter(|p| !matches!(p.phase, Phase::Sent(_))).filter_map(|p| p.paid.clone()));
                i.requested.retain(|p| matches!(p.phase, Phase::Sent(_)));
                i.requested.iter_mut().for_each(|p| p.phase = Phase::Sent(true));
            }
            "/spotify-logout" => {
                i.drop_session();
                i.problem = "";
            }
            _ => return Err((404, "Not found.".into())),
        }
        Ok(None)
    })?;
    refunds.iter().for_each(|p| state.refund(Some(p)));
    state.song(note);
    Ok(())
}

fn capitalized(t: &str) -> String {
    let mut c = t.chars();
    c.next().map_or(String::new(), |p| p.to_uppercase().collect::<String>() + c.as_str()) + "."
}

/// Opens the thread that talks to Spotify, if needed.
pub fn spawn_thread(state: &'static State) {
    let c = &state.songs;
    if c.no_thread.swap(false, Ordering::Relaxed) {
        let mut i = c.inner.lock().unwrap();
        i.working = i.working || std::thread::Builder::new().stack_size(STACK).spawn(move || work(state)).is_ok();
    }
}

fn work(state: &State) {
    let c = &state.songs;
    // Kept for as long as the thread lives: that way the TLS handshake is not repeated on each request.
    let mut client: Option<(u64, Client)> = None;
    loop {
        let mut i = c.inner.lock().unwrap();
        let (step, now) = loop {
            let now = c.now();
            match i.step(now) {
                Step::Wait(until) => {
                    if until == u64::MAX {
                        i.working = false;
                        return;
                    }
                    i.sleeps_until = until;
                    i = c.notice.wait_timeout(i, Duration::from_millis(until - now)).unwrap().0;
                }
                step => break (step, now),
            }
        };
        if let Step::Login(code) = step {
            let Some(e) = i.login.take() else { continue };
            // While it is being asked, the panel keeps saying that it is connecting.
            i.code = Some(String::new());
            drop(i);
            let r = Client::login(&e, &code);
            if let Ok(Err(e)) = r.as_ref().map(|new| new.session.save()) {
                crate::tell(format!("Could not save the connection with Spotify: {e}"));
            }
            let mut i = c.inner.lock().unwrap();
            i.code = None;
            match r {
                Ok(new) => {
                    i.parsed = Some(new.session.id.clone());
                    i.set_session(Some(new.session.clone()));
                    client = Some((i.slot, new));
                }
                Err(Failure::Network | Failure::RateLimit(_)) => i.problem = UNREACHABLE,
                Err(_) => i.problem = RECONNECT,
            }
            drop(i);
            state.song(None);
            continue;
        }

        let slot = i.slot;
        if client.as_ref().is_none_or(|(t, _)| *t != slot) {
            client = i.session.clone().map(|s| (slot, Client::new(s)));
        }
        let requested = |n| i.search(n).map(|k| i.requested[k].song.clone());
        let which = if let Step::Enqueue(n) | Step::Verify(n) = step { requested(n).unwrap_or_default() } else { Song::default() };
        drop(i);
        let Some((_, spotify)) = &mut client else { continue };

        // The network is waited for here, without blocking anyone.
        let mut note = None;
        let mut change = true;
        let config = state.config();
        let adjust = |i: &mut Inner, r: Result<(), Failure>, session: &Session| -> Option<Failure> {
            i.update_session(session);
            let before = i.problem;
            match r {
                Ok(()) => {
                    i.failures = 0;
                    if before != DEVICE {
                        i.problem = "";
                    }
                    None
                }
                Err(f) => {
                    i.failure(&f, c.now());
                    Some(f)
                }
            }
        };
        let before = c.inner.lock().unwrap().problem;
        match step {
            Step::Search(n, text) => {
                let r = if let Some(id) = find_link(&text) { spotify.song(&id) } else { spotify.search(&text) };
                let mut i = c.inner.lock().unwrap();
                if i.slot != slot {
                    continue;
                }
                let (found, r) = r.map_or_else(|f| (vec![], Err(f)), |h| (h, Ok(())));
                note = match adjust(&mut i, r, &spotify.session) {
                    None => i.found_songs(n, found, &config, now),
                    // A short outage is retried; with a long one, whoever requested should know.
                    Some(_) => i.search(n).and_then(|k| {
                        i.requested[k].attempts += 1;
                        let give_up = i.requested[k].attempts >= MAX_ATTEMPTS || i.not_before > now + LONG_WAIT_MS || i.session.is_none();
                        give_up.then(|| i.reject(k, Reason::NowPlaying, &config, now))
                    }),
                };
            }
            Step::Enqueue(n) => {
                let r = spotify.enqueue(&which.id);
                let mut i = c.inner.lock().unwrap();
                if i.slot != slot {
                    continue;
                }
                let f = adjust(&mut i, r, &spotify.session);
                if let Some(k) = i.search(n) {
                    match f {
                        None => {
                            i.requested[k].phase = Phase::Sent(false);
                            i.problem = "";
                        }
                        Some(Failure::Network) => {
                            i.requested[k].attempts += 1;
                            if i.requested[k].attempts >= MAX_ATTEMPTS * 2 {
                                note = Some(i.reject(k, Reason::NowPlaying, &config, now));
                            }
                        }
                        _ => {}
                    }
                }
            }
            Step::Verify(n) => {
                let r = spotify.in_queue(&which);
                let mut i = c.inner.lock().unwrap();
                if i.slot != slot {
                    continue;
                }
                let continues = *r.as_ref().unwrap_or(&true);
                adjust(&mut i, r.map(|_| ()), &spotify.session);
                if let Some(k) = i.search(n).filter(|_| !continues) {
                    i.requested.remove(k);
                }
            }
            Step::Skip => {
                let r = spotify.skip();
                // What follows takes a moment to start.
                std::thread::sleep(Duration::from_millis(700));
                let mut i = c.inner.lock().unwrap();
                if i.slot != slot {
                    continue;
                }
                adjust(&mut i, r, &spotify.session);
                i.looked = None;
            }
            Step::Look => {
                let r = spotify.playback();
                let mut i = c.inner.lock().unwrap();
                if i.slot != slot {
                    continue;
                }
                let (playback, r) = r.map_or_else(|f| (None, Err(f)), |s| (s, Ok(())));
                change = match adjust(&mut i, r, &spotify.session) {
                    None => i.heard(playback, c.now()),
                    Some(_) => false,
                } || i.problem != before;
            }
            Step::Login(_) | Step::Wait(_) => {}
        }
        if change || note.is_some() {
            state.song(note);
        }
        // Only what has to be fixed; a limit or an outage goes away by itself.
        let problem = c.inner.lock().unwrap().problem;
        if problem != before && [DEVICE, PREMIUM, NOT_REGISTERED, RECONNECT].contains(&problem) {
            state.failure(problem);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::tiktok::Person;

    fn config(f: impl FnOnce(&mut Settings)) -> Config {
        let mut c = Config::for_language("es");
        c.songs.enabled = true;
        f(&mut c.songs);
        c
    }

    fn ev(id: i64, kind: Kind) -> Event {
        Event { who: Person { id, nick: format!("u{id}"), ..Default::default() }, kind }
    }

    /// What is replied in the chat; "" if nothing, "-" if it was not for this.
    fn say(x: &Songs, id: i64, text: &str, c: &Config) -> String {
        x.inner.lock().unwrap().last_rejection = None;
        match x.chat(&ev(id, Kind::Chat(text.into())), c, &mut |_| Ok(None)) {
            Response::NotForUs => "-".into(),
            Response::Missing(n) => n.to_string(),
            Response::Silent => String::new(),
            Response::With(n) => n.text,
        }
    }

    fn with_spotify(c: &mut Config) -> Songs {
        c.songs.spotify = "app".into();
        let x = Songs::default();
        {
            let mut i = x.inner.lock().unwrap();
            i.parsed = Some("app".into());
            i.session = Some(spotify::test_session("app"));
        }
        x
    }

    fn song(id: &str, minutes: u64) -> Song {
        Song { id: id.into(), title: format!("Tema {id}"), artist: "Artista".into(), length_ms: minutes * 60_000, ..Default::default() }
    }

    fn playing(c: Song, position_ms: u64) -> Option<Playback> {
        Some(Playback { song: c, position_ms, playing: true })
    }

    #[test]
    fn list_by_hand() {
        let (x, c) = (Songs::default(), config(|a| a.wait = 0));
        assert_eq!(say(&x, 1, "hola", &c), "-");
        assert_eq!(say(&x, 1, "!canciones de rock", &c), "-");
        assert_eq!(say(&x, 1, "!CANCIÓN  Hey   Jude ", &c), "🎵 u1 pidió Hey Jude");
        assert_eq!(say(&x, 2, "!cancion héy jude!!", &c), "u2: esa canción ya está en la lista");
        assert_eq!(say(&x, 2, "!cancion", &c), "u2: escribe !cancion y el nombre de la canción");
        assert_eq!(say(&x, 2, "!cancion https://malo.com", &c), "u2: escribe el nombre de la canción");
        assert_eq!(say(&x, 1, "!cancion otra", &c), "🎵 u1 pidió otra");
        assert_eq!(say(&x, 1, "!cancion tercera", &c), "u1: ya tienes canciones en la lista");
        assert_eq!(x.json(&c)["current"]["title"], "Hey Jude");
        assert_eq!(x.overlay(&c)["nick"], "u1");
        assert_eq!(x.json(&c)["requested"][0]["title"], "otra");
        assert_eq!(say(&x, 1, "!quitar", &c), "");
        assert_eq!(x.json(&c)["requested"], json!([]));
        // Without Spotify the thread is never needed.
        assert!(!x.need_thread());
    }

    #[test]
    fn does_nothing_when_off() {
        let (x, c) = (Songs::default(), Config::for_language("es"));
        assert_eq!(say(&x, 1, "!cancion x", &c), "-");
        assert_eq!((x.json(&c), x.overlay(&c)), (Value::Null, Value::Null));
    }

    #[test]
    fn limits() {
        let (x, c) = (Songs::default(), config(|a| (a.max, a.per_person, a.wait) = (3, 0, 30)));
        assert!(say(&x, 1, "!cancion a", &c).starts_with("🎵"));
        assert_eq!(say(&x, 1, "!cancion b", &c), "u1: podrás pedir otra en 30 s");
        say(&x, 2, "!cancion b", &c);
        say(&x, 3, "!cancion c", &c);
        assert_eq!(say(&x, 4, "!cancion d", &c), "u4: la lista está llena");
        // Rejections in a row do not flood the chat.
        x.inner.lock().unwrap().last_rejection = Some(x.now());
        assert!(matches!(x.chat(&ev(5, Kind::Chat("!cancion e".into())), &c, &mut |_| Ok(None)), Response::Silent));
    }

    #[test]
    fn requesting_and_removing_in_a_loop() {
        let x = Songs::default();
        for (gift, wait) in [("", 0), ("", 60), ("rose", 60)] {
            let c = config(|a| (a.gift, a.wait) = (gift.into(), wait));
            let id = 1 + i64::from(wait) + gift.len() as i64;
            x.gift(&ev(id, Kind::Gift { gift: 0, name: "Rose".into(), count: 1, diamonds: 1, image: String::new() }), &c);
            assert!(say(&x, id, &format!("!cancion a{id}"), &c).starts_with("🎵"));
            assert_eq!(say(&x, id, "!quitar", &c), "");
            assert_eq!(say(&x, id, "!cancion b", &c), format!("u{id}: podrás pedir otra en 10 s"));
            let mut i = x.inner.lock().unwrap();
            let p = i.people.get_mut(&id).unwrap();
            // Afterwards the usual wait still counts, and a gift is not lost.
            assert_eq!((p.wait > 50_000, p.credits), (wait > 0, u32::from(!gift.is_empty())));
        }
        // Nobody removes someone else's, and the streamer can turn the command off.
        let mut c = config(|a| a.wait = 0);
        assert!(say(&x, 90, "!cancion mía", &c).starts_with("🎵"));
        say(&x, 91, "!quitar", &c);
        c.songs.remove = false;
        assert_eq!(say(&x, 90, "!quitar", &c), "");
        assert_eq!(x.inner.lock().unwrap().requested.len(), 1);
    }

    #[test]
    fn only_who_the_streamer_chose() {
        let (x, mut c) = (Songs::default(), config(|a| a.wait = 0));
        c.songs.who = Audience { everyone: false, followers: true, gifters: true, ..Audience::default() };
        let mut e = ev(1, Kind::Chat("!cancion a".into()));
        assert_eq!(say(&x, 1, "!cancion a", &c), "u1: solo pueden pedir canciones: seguidores, quienes ya regalaron");
        e.who.roles.gifter = true;
        assert!(matches!(x.chat(&e, &c, &mut |_| Ok(None)), Response::With(n) if n.text.starts_with("🎵")));
        c.songs.who = Audience { everyone: false, ..Audience::default() };
        assert_eq!(say(&x, 2, "!cancion b", &c), "u2: ahora no se pueden pedir canciones");
    }

    #[test]
    fn with_gift() {
        let (x, c) = (Songs::default(), config(|a| a.gift = "rose".into()));
        let gift = |n: &str, count| Kind::Gift { gift: 0, name: n.into(), count, diamonds: 1, image: String::new() };
        assert_eq!(say(&x, 1, "!cancion a", &c), "u1: para pedir una canción envía rose");
        x.gift(&ev(1, gift("Pegasus", 1)), &c);
        assert!(say(&x, 1, "!cancion a", &c).starts_with("u1: para"));
        x.gift(&ev(1, gift("Rose", 2)), &c);
        assert!(say(&x, 1, "!cancion a", &c).starts_with("🎵"));
        assert!(say(&x, 1, "!cancion b", &c).starts_with("🎵"));
        assert!(say(&x, 1, "!cancion c", &c).starts_with("u1: para"));
        x.gift(&ev(2, gift("Rose", i64::MAX)), &c);
        assert_eq!(x.inner.lock().unwrap().people[&2].credits, 1);
    }

    #[test]
    fn blocks() {
        let mut c = config(|a| {
            a.wait = 0;
            a.blocked = vec!["beyonce".into(), "!!".into()];
        });
        c.blocked_words = vec!["mala".into()];
        c.songs = c.songs.normalize("!cancion", "!quitar");
        assert_eq!(c.songs.blocked, ["beyonce"]);
        let x = Songs::default();
        for t in ["!cancion Halo de Beyoncé", "!cancion BEYON\u{200b}CE", "!cancion 𝓑𝓮𝔂𝓸𝓷𝓬𝓮"] {
            assert_eq!(say(&x, 1, t, &c), "u1: esa canción no se puede pedir", "{t}");
        }
        assert_eq!(say(&x, 1, "!cancion mala", &c), "-"); // like any blocked message
        let own_entry = Song { artist: "Beyoncé".into(), ..song("a", 1) };
        assert_eq!(x.inner.lock().unwrap().check(&own_entry, 0, &c), Err(Reason::Blocked));
    }

    #[test]
    fn cleans_what_anyone_types() {
        assert_eq!(sanitize("  a\n\tb\u{202e}c\u{200b}\0 ", 100), "a bc");
        assert_eq!(sanitize(&"x".repeat(5000), MAX_TEXT).len(), MAX_TEXT);
        assert!(sanitize(&format!("a{}", "\u{0335}".repeat(500)), MAX_TEXT).chars().count() <= 3);
        assert_eq!(key("¡Canción, Ñandú! (2009)"), "cancion nandu 2009");
        assert_eq!(
            (after_command("!Cancion", "!cancion"), after_command("x !cancion y", "!cancion"), after_command("!canción\u{a0}y", "!cancion")),
            (Some(""), None, Some("y"))
        );
        let a = Settings { command: "  ".into(), max: 0, spotify: " ab-c/1 ".into(), ..Default::default() }.normalize("!cancion", "!quitar");
        assert_eq!((a.command.as_str(), a.max, a.spotify.as_str()), ("!cancion", 1, "abc1"));
        // The same for both: nobody could ask for anything.
        for (both, left) in [("!Música", ("!música", "!quitar")), ("!quitar", ("!cancion", "!quitar"))] {
            let a = Settings { command: both.into(), remove_command: both.replace('ú', "u"), ..Default::default() }.normalize("!cancion", "!quitar");
            assert_eq!((a.command.as_str(), a.remove_command.as_str()), left);
        }
    }

    #[test]
    fn what_comes_next_can_be_seen_and_put_forward() {
        let state = State::new(config(|a| (a.wait, a.per_person) = (0, 0)), std::sync::mpsc::sync_channel(1).0);
        let c = state.config();
        for t in ["a", "b", "c", "d", "e", "f"] {
            assert!(say(&state.songs, 1, &format!("!cancion {t}"), &c).starts_with("🎵"));
        }
        let titles = |i: &Inner| i.requested.iter().map(|p| p.song.title.clone()).collect::<String>();
        let first = |n: u64| {
            run_command("/song-first", json!({"n": n}).to_string().as_bytes(), &state).unwrap();
            titles(&state.songs.inner.lock().unwrap())
        };
        // “a” is the one being sung now, and nobody takes its place.
        assert_eq!((first(5), first(5), first(1), first(99)), ("aebcdf".into(), "aebcdf".into(), "aebcdf".into(), "aebcdf".into()));
        state.songs.inner.lock().unwrap().requested[2].phase = Phase::ToApprove;
        assert_eq!(first(2), "aebcdf", "it has to be approved before");
        assert_eq!(state.songs.overlay(&c), json!({"title": "a", "artist": "", "nick": "u1"}));
        let mut c = c;
        c.style.overlays.insert("song".into(), crate::config::Overlay { next: true, ..Default::default() });
        let next = |v: Value| v["next"].as_array().unwrap().iter().map(|s| s["title"].as_str().unwrap().to_string()).collect::<String>();
        assert_eq!(next(state.songs.overlay(&c)), "ecd");
    }

    #[test]
    fn with_spotify_the_one_already_sent_goes_first() {
        let mut c = config(|a| (a.wait, a.per_person) = (0, 0));
        c.style.overlays.insert("song".into(), crate::config::Overlay { next: true, ..Default::default() });
        let connected = with_spotify(&mut c);
        let state = State::new(c.clone(), std::sync::mpsc::sync_channel(1).0);
        std::mem::swap(&mut *state.songs.inner.lock().unwrap(), &mut *connected.inner.lock().unwrap());
        for t in ["a", "b", "c", "d"] {
            say(&state.songs, 1, &format!("!cancion {t}"), &c);
        }
        {
            let mut i = state.songs.inner.lock().unwrap();
            i.found_songs(1, vec![song("a", 3)], &c, 0);
            i.found_songs(2, vec![song("b", 3)], &c, 0);
            i.found_songs(3, vec![song("c", 3)], &c, 0);
            i.requested[0].phase = Phase::Sent(false);
        }
        run_command("/song-first", br#"{"n": 3}"#, &state).unwrap();
        run_command("/song-first", br#"{"n": 4}"#, &state).unwrap();
        let mut i = state.songs.inner.lock().unwrap();
        assert_eq!(i.requested.iter().map(|p| p.n).collect::<Vec<_>>(), [1, 3, 2, 4], "the last one is still being searched for");
        i.now = playing(song("z", 3), 0).map(|playback| NowPlaying { playback, nick: String::new(), spoken: 0, start: 0 });
        drop(i);
        assert_eq!(
            state.songs.overlay(&c)["next"],
            json!([{"title": "Tema a", "nick": "u1"}, {"title": "Tema c", "nick": "u1"}, {"title": "Tema b", "nick": "u1"}])
        );
    }

    #[test]
    fn remembered_people_do_not_grow_without_limit() {
        let mut i = Inner::default();
        (0..5000).for_each(|n| i.person(n, 0).wait = 10);
        assert!(i.people.len() <= MAX_PEOPLE);
    }

    #[test]
    fn chooses_among_what_spotify_finds() {
        let mut c = config(|a| (a.minutes, a.no_explicit) = (5, true));
        let x = with_spotify(&mut c);
        assert_eq!(say(&x, 1, "!cancion tema", &c), "");
        assert_eq!(x.json(&c)["requested"][0]["phase"], "searching");
        let mut i = x.inner.lock().unwrap();
        let explicit = Song { explicit: true, ..song("a", 3) };
        let cleans = Song { title: "Tema a (Clean)".into(), ..song("b", 3) };
        assert_eq!(i.choose(&[], 1, &c), Err(Reason::NotFound));
        assert_eq!(i.choose(&[song("a", 9), song("z", 3)], 1, &c), Err(Reason::TooLong));
        assert_eq!(i.choose(&[explicit.clone(), cleans.clone()], 1, &c), Ok(cleans));
        assert_eq!(i.found_songs(1, vec![explicit], &c, 0).unwrap().text, "u1: esa canción tiene letra explícita");
        assert!(i.requested.is_empty());
    }

    #[test]
    fn finds_only_what_resembles_the_request() {
        let is = |asked: &str, title: &str, artist: &str| resembles(asked, &Song { title: title.into(), artist: artist.into(), ..Default::default() });
        for (asked, title, artist) in [
            ("despasito", "Despacito", "Luis Fonsi"),
            ("bad bunny titi me pregunto", "Tití Me Preguntó", "Bad Bunny"),
            ("senbonzakura", "千本桜", "黒うさP"),
            ("初音ミク", "World is Mine", "Hatsune Miku"),
            ("bury the light", "Bury the Light - Game Edit", "Casey Edwards"),
            ("x", "Y", "Z"),
            ("https://open.spotify.com/track/5luCaDrc2ttzEjNp4ivaW0", "Devil Trigger", "Casey Edwards"),
        ] {
            assert!(is(asked, title, artist), "{asked}");
        }
        assert!(!is("asdkjhqwe zzxxqq 9182", "ALFA", "Fede Vigevani, Club Misterio"));
    }

    #[test]
    fn sends_one_and_waits_for_it_to_start() {
        let mut c = config(|a| (a.wait, a.per_person) = (0, 0));
        let x = with_spotify(&mut c);
        for t in ["a", "b"] {
            say(&x, 1, &format!("!cancion {t}"), &c);
        }
        assert!(x.need_thread());
        let mut i = x.inner.lock().unwrap();
        assert_eq!(i.step(1000), Step::Search(1, "a".into()));
        assert_eq!(i.found_songs(1, vec![song("a", 3)], &c, 0).unwrap().text, "🎵 u1 pidió Tema a (Artista)");
        i.found_songs(2, vec![song("b", 3)], &c, 0);
        assert_eq!(i.step(1000), Step::Enqueue(1));
        i.requested[0].phase = Phase::Sent(false);
        // Even with nobody looking it has to know when it starts, to send the next one.
        assert_eq!(i.step(1000), Step::Look);
        assert!(i.heard(playing(song("other", 3), 0), 1000));
        assert_eq!(i.step(4000), Step::Wait(1000 + LOOK_LESS_MS));
        assert_eq!(i.step(31_000), Step::Verify(1));
        assert_eq!(i.step(31_000), Step::Look);
        assert!(i.heard(playing(song("a", 3), 1000), 32_000));
        assert_eq!(i.now.as_ref().unwrap().nick, "u1");
        assert_eq!(i.step(32_000), Step::Enqueue(2));
        // One the streamer removes after it was sent is skipped when it starts.
        i.requested[0].phase = Phase::Sent(true);
        i.heard(playing(song("b", 3), 0), 60_000);
        assert_eq!(i.step(60_000), Step::Skip);
        assert_eq!(i.step(60_000), Step::Wait(u64::MAX));
    }

    #[test]
    fn only_asks_if_someone_is_looking() {
        let mut c = config(|_| ());
        let x = with_spotify(&mut c);
        x.inner.lock().unwrap().looked = Some(0);
        assert_eq!(x.inner.lock().unwrap().step(100_000), Step::Wait(u64::MAX));
        x.overlay(&c);
        let mut i = x.inner.lock().unwrap();
        assert!(i.attentive > 0 && i.attentive <= x.now() + ATTENTIVE_MS);
        i.attentive = 1_000_000;
        assert_eq!(i.step(100_000), Step::Look);
        i.heard(playing(song("a", 1), 55_000), 100_000);
        assert_eq!(i.step(100_000), Step::Wait(106_000)); // right after finishing
        i.heard(playing(song("a", 9), 0), 200_000);
        assert_eq!(i.step(200_000), Step::Wait(200_000 + LOOK_MS));
        i.heard(None, 300_000);
        assert_eq!(i.step(300_000), Step::Wait(300_000 + LOOK_LESS_MS));
    }

    #[test]
    fn waits_when_something_fails() {
        let mut c = config(|_| ());
        let x = with_spotify(&mut c);
        say(&x, 1, "!cancion a", &c);
        let mut i = x.inner.lock().unwrap();
        i.failure(&Failure::RateLimit(120), 1000);
        assert_eq!(i.step(1000), Step::Wait(121_000));
        i.insist();
        assert_eq!(i.step(1000), Step::Wait(121_000)); // not even the streamer skips what Spotify asks for
        assert_eq!(i.admits(2, &c, 1000), Err(Reason::NowPlaying));
        i.problem = "";
        i.not_before = 0;
        for wait in [5000, 10_000, 20_000] {
            i.failure(&Failure::Network, 0);
            assert_eq!(i.not_before, wait);
        }
        (0..50).for_each(|_| i.failure(&Failure::Network, 0));
        assert_eq!(i.not_before, MAX_RETRY_MS);
        i.insist();
        i.found_songs(1, vec![song("a", 3)], &c, 0);
        i.failure(&Failure::NoDevice, 0);
        assert_eq!((i.problem, i.step(0)), (DEVICE, Step::Wait(10_000)));
        i.heard(playing(song("z", 3), 0), 500);
        assert_eq!((i.problem, i.step(500)), ("", Step::Enqueue(1)));
    }

    #[test]
    fn the_bar_only_moves_if_someone_moves_it() {
        let mut i = Inner { attentive: u64::MAX, ..Default::default() };
        assert!(i.heard(playing(song("a", 3), 1000), 10_000));
        assert!(!i.heard(playing(song("a", 3), 11_300), 20_000));
        assert_eq!(i.now.as_ref().unwrap().start, 9000);
        assert_eq!(i.now.as_ref().unwrap().progress(25_000), 16_300);
        assert!(i.heard(playing(song("a", 3), 90_000), 30_000));
        assert_eq!(i.now.as_ref().unwrap().progress(9_000_000), 180_000);
    }

    #[test]
    fn only_whoever_asked_can_grant_permission() {
        let mut c = config(|_| ());
        c.songs.spotify = "app".into();
        let x = Songs::default();
        x.inner.lock().unwrap().parsed = Some("app".into());
        x.come_back(&c, "", "code");
        assert!(x.inner.lock().unwrap().code.is_none());
        x.inner.lock().unwrap().login = Some(LoginAttempt::new("app", "http://127.0.0.1:1/spotify".into(), 0).unwrap());
        x.come_back(&c, "inventado", "code");
        assert!(x.inner.lock().unwrap().code.is_none() && x.inner.lock().unwrap().login.is_some());
        assert!(!x.need_thread());
    }

    /// What the streamer sees is in the dictionary of the pages.
    #[test]
    fn what_the_streamer_reads_is_translated() {
        let es = languages::script("es");
        let a = Settings::default();
        let errors = [Reason::Link, Reason::Full, Reason::NowPlaying, Reason::Repeated, Reason::Blocked].map(|m| capitalized(&m.text("en", &a)));
        let problems = [DEVICE, PREMIUM, NOT_REGISTERED, RATE_LIMITED, UNREACHABLE, RECONNECT, DENIED, NO_ID, TERMS, NO_HTTPS, NO_RANDOM];
        for text in errors.iter().map(String::as_str).chain(problems) {
            assert!(es.contains(&format!("{}:", json!(text))), "not translated: {text}");
        }
    }

    #[test]
    fn replies_in_the_language_of_the_live() {
        let a = Settings::default();
        assert_eq!(Reason::Empty.text("en", &a), "type !song and the song's name");
        assert_eq!(Reason::Wait(5).text("pt", &a), "você poderá pedir outra em 5 s");
    }

    #[test]
    fn a_gift_already_sent_is_not_forgotten_when_many_people_send_it() {
        let (x, c) = (Songs::default(), config(|a| a.gift = "rose".into()));
        let rose = || Kind::Gift { gift: 1, name: "Rose".into(), count: 1, diamonds: 1, image: String::new() };
        let people = MAX_PEOPLE as i64 + 1;
        (1..=people).for_each(|id| x.gift(&ev(id, rose()), &c));
        let forgotten = (1..=people).filter(|id| x.inner.lock().unwrap().admits(*id, &c, 0).is_err()).count();
        assert!(forgotten <= 1, "{forgotten} people lost the song they had paid for");
    }
}

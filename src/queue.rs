//! What is read and in which order. Same rules as the .NET version.

use crate::config::OwnVoice;
use crate::sounds::Clip;
use crate::tiktok::Event;
use std::collections::VecDeque;
use std::sync::{Arc, Condvar, Mutex};
use std::time::{Duration, Instant};

/// Not even gifts wait without limit: in a huge live they would be read hours late.
const MAX_IMPORTANT: usize = 100;
/// What goes before everything else.
const URGENT: i64 = i64::MAX;
/// A chat message that waited longer than this is no longer worth reading.
const EXPIRY_MS: u64 = 60_000;
/// While paused or with a very fast chat, the oldest ones are forgotten.
const MAX_DISCARDABLE: usize = 200;

/// Something that plays: first the sound, then the spoken text.
#[derive(Debug, Default, PartialEq, Clone)]
pub struct Message {
    pub text: String,
    pub sound: Option<Clip>,
    /// Which event it came from, if any.
    pub from: Option<Arc<Event>>,
    /// Its line of the chat; 0 without one.
    pub line: u64,
    /// With this voice, not the one it would normally get.
    pub voice: Option<OwnVoice>,
}

impl Message {
    fn is_blank(&self) -> bool {
        self.text.is_empty() && self.sound.is_none()
    }
}

impl From<String> for Message {
    fn from(text: String) -> Self {
        Message { text, ..Default::default() }
    }
}

#[cfg(test)]
impl From<&str> for Message {
    fn from(text: &str) -> Self {
        text.to_string().into()
    }
}

#[derive(Default)]
struct Inner {
    /// Gifts and followers: they do not expire. With their value, in case they do not all fit.
    important: VecDeque<(Message, i64)>,
    /// Chat and notices: they expire and are not repeated. (message, key to compare, arrival)
    discardable: VecDeque<(Message, String, u64)>,
    /// What was read in the last minute, and when.
    read: Vec<(String, u64)>,
    paused: bool,
    muted: bool,
    skip: bool,
    woken: bool,
    /// Which event what is playing now belongs to, and its line of the chat.
    playing: Option<Arc<Event>>,
    playing_line: u64,
}

impl Inner {
    fn enqueue(&mut self, text: Message, key: &str, now: u64) -> bool {
        let key = key.trim().to_lowercase();
        self.read.retain(|(_, t)| now.saturating_sub(*t) < EXPIRY_MS);
        let just_read = self.read.iter().any(|(c, _)| *c == key);
        if just_read || self.discardable.iter().any(|d| d.1 == key) {
            return false;
        }
        if self.discardable.len() == MAX_DISCARDABLE {
            self.discardable.pop_front();
        }
        self.discardable.push_back((text, key, now));
        true
    }

    /// false if it is full of more valuable things. Among the least valuable, the oldest is forgotten: in a
    /// huge live, a hundred followers must not bury an expensive gift.
    fn make_room(&mut self, value: i64) -> bool {
        if self.important.len() < MAX_IMPORTANT {
            return true;
        }
        let worst = self.important.iter().enumerate().min_by_key(|(_, m)| m.1).filter(|(_, m)| m.1 <= value).map(|(i, _)| i);
        worst.and_then(|i| self.important.remove(i)).is_some()
    }

    fn pending(&self) -> usize {
        self.important.len() + self.discardable.len()
    }

    fn clear_queue(&mut self) {
        self.important.clear();
        self.discardable.clear();
        self.skip = true;
    }

    fn pop(&mut self, now: u64) -> Option<Message> {
        if let Some((text, _)) = self.important.pop_front() {
            return Some(text);
        }
        while let Some((text, key, arrived)) = self.discardable.pop_front() {
            if now - arrived <= EXPIRY_MS {
                self.read.push((key, now));
                return Some(text);
            }
        }
        None
    }
}

pub struct Queue {
    inner: Mutex<Inner>,
    /// There is something to read.
    notice: Condvar,
    /// What is playing may have to be cut.
    cut: Condvar,
    start: Instant,
}

impl Queue {
    pub fn new() -> Self {
        Queue { inner: Default::default(), notice: Condvar::new(), cut: Condvar::new(), start: Instant::now() }
    }

    fn now(&self) -> u64 {
        self.start.elapsed().as_millis() as u64
    }

    pub fn important(&self, m: impl Into<Message>) {
        self.with_value(m, URGENT - 1);
    }

    /// `value`: what to keep if one day not everything fits.
    pub fn with_value(&self, m: impl Into<Message>, value: i64) {
        let m = m.into();
        self.add(|i| {
            let fits = !m.is_blank() && !i.muted && i.make_room(value);
            if fits {
                i.important.push_back((m, value));
            }
            fits
        });
    }

    /// Only if nothing else is waiting: for the sounds of what never stops coming.
    pub fn if_free(&self, m: impl Into<Message>) {
        let m = m.into();
        self.add(|i| {
            let fits = !m.is_blank() && !i.muted && i.pending() == 0;
            if fits {
                i.important.push_back((m, 0));
            }
            fits
        });
    }

    /// Goals reached, buttons just pressed: they go before everything else, and among them in the order in which they came.
    pub fn urgent(&self, m: impl Into<Message>) {
        let m = m.into();
        self.add(|i| {
            let fits = !m.is_blank() && !i.muted && i.make_room(URGENT);
            if fits {
                let place = i.important.iter().take_while(|(_, value)| *value == URGENT).count();
                i.important.insert(place, (m, URGENT));
            }
            fits
        });
    }

    /// `key`: what is compared to avoid reading repeats (the message without the nick).
    pub fn discardable(&self, m: impl Into<Message>, key: &str) {
        let (m, now) = (m.into(), self.now());
        self.add(|i| !m.is_blank() && !key.is_empty() && !i.muted && i.enqueue(m, key, now));
    }

    /// What was just read, or is about to be, may be read again. For tests: pressing the button twice sounds twice.
    pub fn allow_repeats(&self) {
        let mut i = self.inner.lock().unwrap();
        i.read.clear();
        i.discardable.iter_mut().for_each(|d| d.1.clear());
    }

    /// Makes `wait` return even with nothing to read.
    pub fn wake(&self) {
        self.change(|i| i.woken = true);
    }

    /// Only wakes the voice if it is waiting for something to read: while it speaks, the chat does not bother
    /// it.
    fn add(&self, f: impl FnOnce(&mut Inner) -> bool) {
        let mut i = self.inner.lock().unwrap();
        if f(&mut i) && !i.paused {
            self.notice.notify_one();
        }
    }

    fn change<T>(&self, f: impl FnOnce(&mut Inner) -> T) -> T {
        let r = f(&mut self.inner.lock().unwrap());
        self.notice.notify_one();
        self.cut.notify_one();
        r
    }

    /// Pausing lets the current message finish and waits before the next one.
    pub fn toggle_pause(&self) {
        self.change(|i| i.paused = !i.paused);
    }

    /// While muted nothing piles up: when it comes back only new things are read.
    #[cfg(windows)]
    pub fn muted(&self) -> bool {
        self.inner.lock().unwrap().muted
    }

    pub fn toggle_mute(&self) {
        self.change(|i| {
            i.muted = !i.muted;
            if i.muted {
                i.clear_queue();
            }
        });
    }

    /// Cuts what is playing. Returns its line of the chat, or 0.
    pub fn skip(&self) -> u64 {
        self.change(|i| {
            i.skip = true;
            i.playing_line
        })
    }

    /// Forgets what is read of that line of the chat, and cuts it if it is already playing. false if nothing was left of it.
    pub fn skip_line(&self, line: u64) -> bool {
        self.change(|i| {
            let (waiting, now) = (i.pending(), i.playing_line == line);
            i.important.retain(|(m, _)| m.line != line);
            i.discardable.retain(|(m, ..)| m.line != line);
            i.skip |= now;
            now || i.pending() < waiting
        })
    }

    pub fn clear_queue(&self) {
        self.change(Inner::clear_queue);
    }

    /// Forgets what came from certain events, and cuts it if it is already playing.
    pub fn remove(&self, extra: impl Fn(&Arc<Event>) -> bool) {
        self.change(|i| {
            let extra = |from: &Option<Arc<Event>>| from.as_ref().is_some_and(&extra);
            i.important.retain(|(m, _)| !extra(&m.from));
            i.discardable.retain(|(m, ..)| !extra(&m.from));
            i.skip |= extra(&i.playing);
        });
    }

    /// (paused, muted, messages waiting)
    pub fn state(&self) -> (bool, bool, usize) {
        let i = self.inner.lock().unwrap();
        (i.paused, i.muted, i.pending())
    }

    /// Waits for the next message, `time` at most. Also returns how fast to read it.
    pub fn wait(&self, time: Duration) -> Option<(Message, f64)> {
        let limit = Instant::now() + time;
        let mut i = self.inner.lock().unwrap();
        (i.playing, i.playing_line) = (None, 0);
        loop {
            if !i.paused
                && let Some(m) = i.pop(self.now())
            {
                i.skip = false;
                i.playing.clone_from(&m.from);
                i.playing_line = m.line;
                return Some((m, speed(i.pending())));
            }
            let remaining = limit.saturating_duration_since(Instant::now());
            if std::mem::take(&mut i.woken) || remaining.is_zero() {
                return None;
            }
            i = self.notice.wait_timeout(i, remaining).unwrap().0;
        }
    }

    /// Waits while a message plays. Returns true if it must be cut.
    pub fn playing(&self, time: Duration) -> bool {
        let i = self.inner.lock().unwrap();
        self.cut.wait_timeout_while(i, time, |i| !i.skip).unwrap().0.skip
    }
}

/// Normal with up to 5 waiting; +5 % for each one more, up to 1.5x.
fn speed(pending: usize) -> f64 {
    (1.0 + pending.saturating_sub(5) as f64 * 0.05).min(1.5)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_test_sounds_every_time_and_wake_interrupts_the_wait() {
        let (c, now) = (Queue::new(), Duration::ZERO);
        c.discardable("ana shared", "ana shared");
        assert!(c.wait(now).is_some());
        c.discardable("ana shared", "ana shared");
        assert!(c.wait(now).is_none());
        c.allow_repeats();
        c.discardable("ana shared", "ana shared");
        assert!(c.wait(now).is_some());
        c.wake();
        let start = Instant::now();
        assert!(c.wait(Duration::from_secs(20)).is_none() && start.elapsed() < Duration::from_secs(5));
    }

    #[test]
    fn order_duplicates_and_expiry() {
        let mut c = Inner::default();
        assert!(c.enqueue("ana: hola".into(), "hola", 0));
        assert!(!c.enqueue("beto: HOLA ".into(), "HOLA ", 1));
        c.important.push_back(("gift".into(), 1));
        assert_eq!(c.pop(2), Some("gift".into()));
        assert_eq!(c.pop(2), Some("ana: hola".into()));
        assert!(!c.enqueue("caro: hola".into(), "hola", 3)); // just read
        assert!(c.enqueue("caro: hola".into(), "hola", 70_000));
        assert_eq!(c.pop(140_000), None); // expired
    }

    fn next_id(c: &Queue) -> Option<Message> {
        c.wait(Duration::ZERO).map(|(m, _)| m)
    }

    #[test]
    fn important_ones_do_not_grow_without_limit_either() {
        let c = Queue::new();
        (0..1000).for_each(|n| c.important(n.to_string()));
        assert_eq!((c.state().2, next_id(&c)), (MAX_IMPORTANT, Some("900".into())));
    }

    #[test]
    fn if_they_do_not_fit_the_most_valuable_stay() {
        let c = Queue::new();
        c.with_value("regalo caro", 5000);
        c.with_value("regalo barato", 1);
        (0..500).for_each(|n| c.with_value(format!("seguidor {n}"), 0));
        c.urgent("goal");
        assert_eq!(c.state().2, MAX_IMPORTANT);
        let come_out: Vec<_> = (0..4).map(|_| next_id(&c).unwrap().text).collect();
        assert_eq!(come_out, ["goal", "regalo caro", "regalo barato", "seguidor 403"]);
        // Full of better things, the new one does not get in.
        (0..200).for_each(|_| c.with_value("gift", 10));
        c.with_value("follow", 0);
        assert_eq!((0..MAX_IMPORTANT).filter(|_| next_id(&c) == Some("gift".into())).count(), MAX_IMPORTANT);
    }

    #[test]
    fn controls() {
        let c = Queue::new();
        c.important("uno");
        ["goal", "another"].iter().for_each(|t| c.urgent(*t));
        assert_eq!(next_id(&c), Some("goal".into()));
        assert_eq!(next_id(&c), Some("another".into()));
        assert!(!c.playing(Duration::ZERO));
        assert_eq!(c.skip(), 0);
        assert!(c.playing(Duration::from_secs(60)));
        assert_eq!(next_id(&c), Some("uno".into()));
        assert!(!c.playing(Duration::ZERO)); // skipping only affects the message that was playing
        c.important("dos");
        c.toggle_mute();
        c.important("three-columns");
        assert_eq!(c.state(), (false, true, 0));
    }

    #[test]
    fn removing_someone_halfway() {
        let from = |id| Arc::new(Event { who: crate::tiktok::Person { id, ..Default::default() }, kind: crate::tiktok::Kind::Follow });
        let m = |id, text: &str| Message { from: Some(from(id)), ..text.into() };
        let c = Queue::new();
        ["uno", "dos"].iter().for_each(|t| c.important(m(1, t)));
        c.discardable(m(1, "three-columns"), "three-columns");
        c.important(m(2, "cuatro"));
        c.important("cinco");
        assert_eq!(next_id(&c).unwrap().text, "uno");
        c.remove(|e| e.who.id == 9);
        assert!(!c.playing(Duration::ZERO));
        c.remove(|e| e.who.id == 1);
        assert!(c.playing(Duration::from_secs(60))); // what was playing is cut
        assert_eq!([(); 3].map(|_| next_id(&c).map(|m| m.text)), [Some("cuatro".into()), Some("cinco".into()), None]);
        c.remove(|_| true); // nothing is playing: the next one should not pay for it
        c.important("seis");
        assert!(next_id(&c).is_some() && !c.playing(Duration::ZERO));
    }

    #[test]
    fn skipping_one_line() {
        let m = |line, text: &str| Message { line, ..text.into() };
        let c = Queue::new();
        [m(1, "uno"), m(2, "dos"), m(3, "tres"), "sin línea".into()].into_iter().for_each(|m| c.important(m));
        c.discardable(m(3, "otra vez tres"), "tres");
        assert!(c.skip_line(3) && !c.skip_line(3) && !c.playing(Duration::ZERO));
        assert_eq!(next_id(&c).unwrap().text, "uno");
        assert!(c.skip_line(1) && c.playing(Duration::from_secs(60)));
        assert_eq!((next_id(&c).unwrap().text, c.skip()), ("dos".into(), 2));
        assert_eq!((next_id(&c).unwrap().text, c.skip()), ("sin línea".into(), 0));
        assert_eq!((next_id(&c), c.skip()), (None, 0));
    }

    #[test]
    fn speeds_up_when_behind() {
        assert_eq!(speed(5), 1.0);
        assert!((speed(7) - 1.1).abs() < 1e-9);
        assert_eq!(speed(500), 1.5);
    }

    #[test]
    fn two_repeated_messages_taking_turns_are_read_once() {
        let mut c = Inner::default();
        for (t, key) in [(0, "a"), (1, "b")] {
            assert!(c.enqueue(key.into(), key, t) && c.pop(t).is_some());
        }
        assert!(!c.enqueue("a".into(), "a", 2) && !c.enqueue("b".into(), "b", 3));
        assert!(c.enqueue("a".into(), "a", EXPIRY_MS));
    }
}

//! The chat of other platforms, read as a viewer without an account: no sign-in, no keys, no cookies. Each one has its own
//! reader (`twitch`, `youtube`, `kick`), and this is what they share. What is off opens no connection and has no thread.
//!
//! None of the three ways is official: each reader asks for the same as the platform's own public page, says who it is, waits as
//! long as it is told and, if it is turned away, says so instead of getting around it.

use crate::connection::Phase;
use crate::network::Server;
use crate::tiktok::Event;
use crate::{kick, tiktok, twitch, youtube};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::time::Duration;

/// Who is asking, without pretending to be a browser.
pub const USER_AGENT: &str = concat!("CenzontleLive/", env!("CARGO_PKG_VERSION"));
const WAIT_FOR_LIVE_S: u32 = 60;
const FIRST_WAIT_S: u32 = 5;
const MAX_WAIT_S: u32 = 5 * 60;

#[derive(Clone, Copy, PartialEq, Eq, Debug, Default, Hash, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Platform {
    /// It has its own reader, with everything that happens in the live: see `connection`.
    #[default]
    TikTok,
    Twitch,
    YouTube,
    Kick,
}

pub trait Listener {
    /// Only what is said in the chat, for now. The person's `id` comes from `id`, and their photo stays empty.
    fn event(&mut self, event: Event);
    /// Called at least once per second. Returning false disconnects.
    fn follow(&mut self) -> bool;
    fn phase(&mut self, phase: Phase);
    fn notice(&mut self, text: &str);
}

/// Why a reader stopped.
#[derive(Debug, PartialEq)]
pub enum End {
    Cancelled,
    /// There is no point in retrying, such as a channel that does not exist.
    Permanent(String),
    /// Not live, but it can start at any moment.
    NotLive,
    /// Turned away for now; with the seconds it asked to wait, if it said.
    Refused(String, Option<u32>),
    Temporary(String),
}

impl Platform {
    pub const ALL: [Platform; 4] = [Platform::TikTok, Platform::Twitch, Platform::YouTube, Platform::Kick];

    pub fn name(self) -> &'static str {
        match self {
            Platform::TikTok => "TikTok",
            Platform::Twitch => "Twitch",
            Platform::YouTube => "YouTube",
            Platform::Kick => "Kick",
        }
    }

    /// How it is called in the settings and in the API.
    pub fn key(self) -> String {
        self.name().to_lowercase()
    }

    /// The channel, from what somebody typed or pasted: its name, with or without the @, or its address. None if it can't be one.
    pub fn channel(self, typed: &str) -> Option<String> {
        match self {
            Platform::TikTok => tiktok::username(typed),
            Platform::Twitch => twitch::channel(typed),
            Platform::YouTube => youtube::channel(typed),
            Platform::Kick => kick::channel(typed),
        }
    }

    /// Same person, same number, and never that of anyone on TikTok, whose numbers are positive.
    pub fn id(self, theirs: &str) -> i64 {
        let hash = Sha256::digest(format!("{}:{theirs}", self.name()));
        i64::from_le_bytes(hash[..8].try_into().expect("8 bytes")) | i64::MIN
    }

    /// The real one, or a simulated server if TTS_TEST_TWITCH, TTS_TEST_YOUTUBE or TTS_TEST_KICK=host:port is set.
    pub fn server(self, host: &str) -> Server {
        let test = std::env::var(format!("TTS_TEST_{}", self.key().to_uppercase())).ok();
        test.and_then(|t| Server::from(&t, 80).ok()).unwrap_or(Server { host: host.into(), port: 443, safe: true })
    }

    fn read(self, channel: &str, o: &mut dyn Listener) -> End {
        match self {
            Platform::TikTok => unreachable!("`connection` follows TikTok"),
            Platform::Twitch => twitch::read(channel, o),
            Platform::YouTube => youtube::read(channel, o),
            Platform::Kick => kick::read(channel, o),
        }
    }
}

/// Waits without leaving the listener unattended. False if it was cancelled.
pub fn wait(how_long: Duration, o: &mut dyn Listener) -> bool {
    let until = std::time::Instant::now() + how_long;
    loop {
        if !o.follow() {
            return false;
        }
        let left = until.saturating_duration_since(std::time::Instant::now());
        if left.is_zero() {
            return true;
        }
        std::thread::sleep(left.min(Duration::from_millis(500)));
    }
}

/// How long to wait after so many failures in a row: more and more.
fn patience(failures: u32) -> u32 {
    (FIRST_WAIT_S << (failures.max(1) - 1).min(10)).min(MAX_WAIT_S)
}

/// Stays here until it is cancelled or there is no point in going on. Returns the reason.
pub fn follow(platform: Platform, channel: &str, o: &mut dyn Listener) -> String {
    struct Watched<'a>(&'a mut dyn Listener, bool);
    impl Listener for Watched<'_> {
        fn event(&mut self, event: Event) {
            self.0.event(event);
        }
        fn follow(&mut self) -> bool {
            self.0.follow()
        }
        fn phase(&mut self, phase: Phase) {
            self.1 |= phase == Phase::Live;
            self.0.phase(phase);
        }
        fn notice(&mut self, text: &str) {
            self.0.notice(text);
        }
    }
    let name = platform.name();
    let (mut failures, mut notified) = (0, false);
    loop {
        o.phase(Phase::Connecting);
        let mut watched = Watched(o, false);
        let end = platform.read(channel, &mut watched);
        if watched.1 {
            (failures, notified) = (0, false);
        }
        // Not live while it waits to try again.
        if matches!(end, End::Refused(..) | End::Temporary(_)) {
            o.phase(Phase::Connecting);
        }
        let seconds = match end {
            End::Cancelled => return format!("{name}: disconnected."),
            End::Permanent(reason) => return format!("{name}: {reason}"),
            End::NotLive => {
                if !notified {
                    o.notice(&format!("{name}: {channel} is not live. It connects by itself when the live starts."));
                }
                notified = true;
                failures = 0;
                o.phase(Phase::Waiting);
                WAIT_FOR_LIVE_S
            }
            End::Refused(reason, asked) => {
                failures += 1;
                let seconds = patience(failures).max(asked.unwrap_or(0)).max(60);
                o.notice(&format!("{name}: {reason} Trying again in {seconds} s…"));
                seconds
            }
            End::Temporary(reason) => {
                failures += 1;
                let seconds = patience(failures);
                o.notice(&format!("{name}: {reason} Trying again in {seconds} s…"));
                seconds
            }
        };
        if !wait(Duration::from_secs(seconds.into()), o) {
            return format!("{name}: disconnected.");
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn each_person_has_their_number() {
        let ana = Platform::Twitch.id("123");
        assert_eq!(ana, Platform::Twitch.id("123"));
        assert!(ana < 0 && Platform::Kick.id("123") < 0);
        assert_ne!(ana, Platform::Kick.id("123"));
    }

    /// TRY=twitch:channel cargo test --lib try_a_real_one -- --ignored --nocapture
    #[test]
    #[ignore = "it needs the network and somebody live"]
    fn try_a_real_one() {
        struct Shown(std::time::Instant);
        impl Listener for Shown {
            fn event(&mut self, event: Event) {
                println!("{event:?}");
            }
            fn follow(&mut self) -> bool {
                self.0.elapsed() < Duration::from_secs(40)
            }
            fn phase(&mut self, phase: Phase) {
                println!("phase {}", phase as u8);
            }
            fn notice(&mut self, text: &str) {
                println!("{text}");
            }
        }
        let which = std::env::var("TRY").expect("TRY=platform:channel");
        let (name, channel) = which.split_once(':').expect("TRY=platform:channel");
        let platform = [Platform::Twitch, Platform::YouTube, Platform::Kick].into_iter().find(|p| p.name().eq_ignore_ascii_case(name)).unwrap();
        println!("{}", follow(platform, &platform.channel(channel).unwrap(), &mut Shown(std::time::Instant::now())));
    }

    #[test]
    fn insists_less_and_less() {
        assert_eq!([1, 2, 3, 4, 7, 100].map(patience), [5, 10, 20, 40, 300, 300]);
    }
}

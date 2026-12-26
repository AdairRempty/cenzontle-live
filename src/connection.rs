//! Keeps the connection to a live: finds the room, opens the socket, sends heartbeats and reconnects.

use crate::network::{self, Server, Socket};
use crate::paths;
use crate::tiktok::{self, Event, Failure, Kind, Memory};
use std::path::PathBuf;
use std::time::{Duration, Instant};

/// Retries are spaced out 5 more seconds each time, up to this. It never gives up: an internet outage must not
/// leave the rest of the live without a voice.
const MAX_WAIT_S: u32 = 60;
/// How often to check whether the live has started.
const WAIT_FOR_LIVE_S: u32 = 45;
/// Without any message in this time, the connection is considered dead.
const MAX_SILENCE: Duration = Duration::from_secs(90);
const TTWID_ATTEMPTS: u32 = 4;
const TTWID_PAUSE: Duration = Duration::from_millis(1500);
/// After these connections in a row that bring nothing, the saved cookie is no longer trusted.
const MAX_REJECTIONS: u32 = 2;

/// The anonymous cookie TikTok gives to anyone who visits it. It lasts for months, so it is kept, as a browser does:
/// asking for it on every connection makes TikTok suspect a robot, and then it gives none.
struct Ttwid {
    file: PathBuf,
    value: Option<String>,
    rejections: u32,
}

impl Ttwid {
    fn load(file: PathBuf) -> Self {
        let value = std::fs::read_to_string(&file).ok().map(|t| t.trim().to_string()).filter(|t| Self::good(t));
        Ttwid { file, value, rejections: 0 }
    }

    /// It goes in a header: nothing strange may get in.
    fn good(t: &str) -> bool {
        !t.is_empty() && t.len() < 1000 && t.bytes().all(|b| b.is_ascii_graphic() && b != b';')
    }

    /// Whether one has arrived from TikTok's own page while waiting.
    fn arrived(&mut self) -> bool {
        if self.value.is_some() {
            return false;
        }
        *self = Self::load(std::mem::take(&mut self.file));
        self.value.is_some()
    }

    fn keep(&mut self, value: &str) {
        (self.value, self.rejections) = (Some(value.into()), 0);
        // If it can't be saved, it is asked for again the next time the app opens.
        _ = crate::config::write(&self.file, value.as_bytes());
    }

    fn rejected(&mut self) {
        self.rejections += 1;
        if self.rejections >= MAX_REJECTIONS {
            self.value = None;
            _ = std::fs::remove_file(&self.file);
        }
    }
}

fn cookie_file() -> PathBuf {
    paths::config().join("ttwid")
}

/// Keeps the cookie TikTok gave on its own page. Whoever is waiting for it to connect takes it from there.
pub fn accept_cookie(value: &str) -> bool {
    Ttwid::good(value) && {
        Ttwid::load(cookie_file()).keep(value);
        true
    }
}

/// Where TikTok gives its cookie to whoever visits it.
#[cfg(not(target_os = "android"))]
pub fn home_page() -> String {
    servers().0.url("http", "/")
}

#[cfg(not(any(windows, target_os = "android")))]
pub fn home_host() -> String {
    servers().0.host
}

#[derive(Default, PartialEq, Clone, Copy)]
pub enum Phase {
    #[default]
    Connecting,
    Live,
    /// The user is not live yet.
    Waiting,
}

pub trait Listener {
    /// Changes with every live, even from the same user.
    fn room(&mut self, id: u64);
    fn event(&mut self, event: Event);
    /// Called at least once per second. Returning false disconnects.
    fn follow(&mut self) -> bool;
    fn phase(&mut self, phase: Phase);
    /// TikTok wants to check that a person is there.
    fn robot(&mut self);
    fn notice(&mut self, text: &str);
}

enum Outcome {
    Cancelled,
    Failure(Failure),
}

impl From<Failure> for Outcome {
    fn from(f: Failure) -> Self {
        Outcome::Failure(f)
    }
}

fn temporary(what: &str) -> impl Fn(String) -> Failure {
    move |e| {
        // The technical detail goes to the console only.
        crate::console(&format!("{what}: {e}"));
        Failure::Temporary(format!("{what}."))
    }
}

/// Stays here until it is cancelled or there is no point in going on. If there is no live, it waits for one.
/// Returns the reason.
pub fn follow(username: &str, o: &mut impl Listener) -> String {
    let mut failures = 0;
    let mut notified = false;
    let mut ttwid = Ttwid::load(cookie_file());
    let mut memory = Memory::default();
    loop {
        let mut connected = false;
        // Insisting only makes the robot check last longer.
        let visits = if failures == 0 { TTWID_ATTEMPTS } else { 1 };
        let Err(end) = attempt(username, o, &mut ttwid, &mut memory, visits, &mut connected);
        // Whoever disconnected may already be in another live.
        if !matches!(end, Outcome::Cancelled) {
            memory.unfinished(true, Instant::now()).into_iter().for_each(|e| o.event(e));
        }
        if connected {
            failures = 0;
        }
        let wait = match end {
            Outcome::Cancelled => return "Disconnected.".into(),
            Outcome::Failure(Failure::Permanent(reason)) => return reason,
            Outcome::Failure(Failure::NotLive) => {
                if !notified {
                    o.notice(&format!("@{username} is not live. You can leave the app open: it connects by itself when the live starts."));
                }
                notified = true;
                failures = 0;
                o.phase(Phase::Waiting);
                WAIT_FOR_LIVE_S
            }
            Outcome::Failure(Failure::Robot) => {
                failures += 1;
                o.phase(Phase::Connecting);
                o.robot();
                if failures == 1 {
                    o.notice("TikTok wants to check that a person is there. The app keeps trying by itself.");
                }
                (failures * 5).min(MAX_WAIT_S)
            }
            Outcome::Failure(Failure::Temporary(reason)) => {
                failures += 1;
                let wait = (failures * 5).min(MAX_WAIT_S);
                o.phase(Phase::Connecting);
                o.notice(&reason);
                o.notice(&format!("Trying again in {wait} s…"));
                wait
            }
        };
        if connected {
            notified = false;
        }
        for _ in 0..wait {
            if !o.follow() {
                return "Disconnected.".into();
            }
            if ttwid.arrived() {
                failures = 0;
                o.phase(Phase::Connecting);
                break;
            }
            std::thread::sleep(Duration::from_secs(1));
        }
    }
}

/// The real one, or a simulated server if TTS_TEST_SERVER=host:port is set.
fn server(host: &str) -> Server {
    let test = std::env::var("TTS_TEST_SERVER").ok();
    test.and_then(|t| Some(Server { host: t.split_once(':')?.0.into(), port: t.split_once(':')?.1.parse().ok()?, safe: false })).unwrap_or(Server {
        host: host.into(),
        port: 443,
        safe: true,
    })
}

/// TikTok's page and its chat.
fn servers() -> (Server, Server) {
    (server("www.tiktok.com"), server("webcast-ws.tiktok.com"))
}

pub fn github() -> Server {
    server("github.com")
}

fn attempt(
    username: &str,
    o: &mut impl Listener,
    ttwid: &mut Ttwid,
    memory: &mut Memory,
    visits: u32,
    connected: &mut bool,
) -> Result<std::convert::Infallible, Outcome> {
    let (web, ws) = servers();
    let r = network::get(&web, &tiktok::room_path(username), tiktok::USER_AGENT).map_err(temporary("No connection to TikTok"))?;
    let room = tiktok::read_room(r.state, &r.body);
    if ttwid.value.is_none() {
        // Also while waiting for the live: that way it is ready when it starts.
        match request_ttwid(&web, o, if room.is_ok() { visits } else { 1 }) {
            Ok(value) => ttwid.keep(&value),
            Err(e) if room.is_ok() => return Err(e),
            Err(_) => {}
        }
    }
    let (room, host) = room?;
    memory.host = host;
    let cookie = format!("ttwid={}", ttwid.value.as_deref().unwrap_or_default());
    let headers = [
        ("User-Agent", tiktok::USER_AGENT),
        ("Referer", "https://www.tiktok.com/"),
        ("Origin", "https://www.tiktok.com"),
        ("Accept-Language", "es-MX,es;q=0.9"),
        ("Cache-Control", "no-cache"),
        ("Cookie", &cookie),
    ];
    let mut socket = Socket::open(&ws, &tiktok::socket_path(room, &time_zone()), &headers).map_err(|e| {
        ttwid.rejected();
        temporary("Could not open the live's chat")(e)
    })?;
    let lost = temporary("The connection to TikTok was lost");
    socket.send(tiktok::heartbeat(room)).map_err(&lost)?;
    socket.send(tiktok::login(room)).map_err(&lost)?;
    *connected = true;
    o.room(room);
    o.phase(Phase::Live);

    let mut last_data = Instant::now();
    let mut last_heartbeat = Instant::now();
    loop {
        if let Some(data) = socket.receive().map_err(&lost)? {
            last_data = Instant::now();
            ttwid.rejections = 0;
            let mut end = false;
            let ack = tiktok::process(&data, memory, |e| if e.kind == Kind::End { end = true } else { o.event(e) });
            if end {
                o.notice("The live ended.");
                return Err(Failure::NotLive.into());
            }
            if let Some(ack) = ack {
                socket.send(ack).map_err(&lost)?;
            }
        }
        if !o.follow() {
            return Err(Outcome::Cancelled);
        }
        memory.unfinished(false, Instant::now()).into_iter().for_each(|e| o.event(e));
        if last_data.elapsed() > MAX_SILENCE {
            ttwid.rejected();
            return Err(Failure::Temporary("No data from the live, reconnecting.".into()).into());
        }
        if last_heartbeat.elapsed().as_millis() as u64 >= tiktok::HEARTBEAT_MS {
            socket.send(tiktok::heartbeat(room)).map_err(&lost)?;
            last_heartbeat = Instant::now();
        }
    }
}

fn request_ttwid(web: &Server, o: &mut impl Listener, attempts: u32) -> Result<String, Outcome> {
    for i in 0..attempts {
        if i > 0 {
            std::thread::sleep(TTWID_PAUSE);
        }
        if !o.follow() {
            return Err(Outcome::Cancelled);
        }
        let r = network::get(web, "/", tiktok::USER_AGENT).map_err(temporary("No connection to TikTok"))?;
        if let Some(t) = r.cookies.iter().find_map(|c| tiktok::read_ttwid(c)) {
            return Ok(t.to_string());
        }
        // Once is normal. Twice, it hardly ever gives it: better to offer the way out while it keeps trying.
        if i == 1 {
            o.robot();
        }
    }
    Err(Failure::Robot.into())
}

/// IANA name, e.g. "America/Mexico_City".
fn time_zone() -> String {
    #[cfg(windows)]
    let zone = windows::Globalization::Calendar::new().and_then(|c| c.GetTimeZone()).ok().map(|z| z.to_string_lossy());
    #[cfg(not(windows))]
    let zone = std::fs::read_link("/etc/localtime").ok().and_then(|r| Some(r.to_str()?.split_once("/zoneinfo/")?.1.to_string()));
    zone.filter(|z| !z.is_empty()).unwrap_or_else(|| "UTC".into())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_cookie_is_kept_until_it_stops_working() {
        let file = std::env::temp_dir().join(format!("cenzontle-ttwid-{}", std::process::id()));
        let mut t = Ttwid::load(file.clone());
        assert_eq!(t.value, None);
        t.keep("1%7Cabc");
        assert_eq!(Ttwid::load(file.clone()).value.as_deref(), Some("1%7Cabc"));
        // One failure may be the network's.
        t.rejected();
        assert!(t.value.is_some() && file.exists());
        t.rejected();
        assert!(t.value.is_none() && !file.exists());
        std::fs::write(&file, "a\r\nX-Other: 1").unwrap();
        assert_eq!(Ttwid::load(file.clone()).value, None);
        _ = std::fs::remove_file(file);
    }
}

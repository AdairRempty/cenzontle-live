//! Minimal web server for the panel, the overlays and the API (see API.md). It handles one request at a time,
//! in a single thread: they are few and small. Only those that take long (waiting for something new, receiving
//! or sending a file, someone with a bad connection) use their own, and nobody can take them all.
//!
//! Who can do what:
//! - Without a password, the panel only answers this same computer. With --lan, the overlays (read only) can
//!   also be opened from another one.
//! - With a password, the panel asks for a session and the overlays for their key, wherever they come from:
//!   behind a proxy everything looks local.

use crate::access::Access;
use crate::config::{self, Config, OwnVoice};
use crate::counters::{self, Change, Counter};
use crate::queue::Message;
use crate::remote::{self, Door};
use crate::sounds::Sounds;
use crate::state::{self, State};
use crate::text::clean;
use crate::tiktok::{Kind, Person};
#[cfg(not(target_os = "android"))]
use crate::visit;
use crate::{backup, downloads, game, gifts, languages, obs, paths, people, profiles, songs, spotify, streamerbot, updates, voice};
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use std::fs;
use std::hash::{DefaultHasher, Hash, Hasher};
use std::io::{ErrorKind, Write};
use std::net::{IpAddr, Ipv4Addr, TcpListener, TcpStream};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::mpsc::{Receiver, RecvTimeoutError};
use std::sync::{Arc, LazyLock};
use std::time::{Duration, Instant};

const MAX_HEADER: usize = 8 * 1024;
/// Only the panel sends a body; the largest are the sounds and images it uploads.
const MAX_BODY: usize = 20 * 1024 * 1024;
/// Across all uploaded files.
const MAX_FILES_TOTAL: u64 = 1024 * 1024 * 1024;
/// Total time to receive a request: a slow connection must not block the others.
const DEADLINE: Duration = Duration::from_secs(1);
/// For the body, when the sender has permission.
const BODY_DEADLINE: Duration = Duration::from_secs(60);
/// For each chunk of a sound or image.
const FILE_DEADLINE: Duration = Duration::from_secs(10);
/// The most someone without permission yet can send.
const MAX_LOGIN_BODY: usize = 1024;
/// Threads for requests that take long. Beyond this, we answer without waiting.
const MAX_OFFLOADED: usize = 32;
/// Of those, the ones that whoever only has the overlay key cannot take.
const RESERVED: usize = 8;
/// How long we wait for a request without leaving the main thread, and how many late ones are awaited apart. Who sends them is
/// not known yet: it may be the owner, so they do not share the threads of whoever has no permission.
const QUICK: Duration = Duration::from_millis(2);
const MAX_LATE: usize = 64;
/// Threads for whoever has no permission.
const MAX_SLOW: usize = 16;
/// Only the part of the stack that is needed gets used: this is a cap, not a cost.
const STACK: usize = 256 * 1024;
/// How often we check that the event listener is still there.
const HEARTBEAT: Duration = Duration::from_secs(20);
/// In a huge live, events this close to the previous one go out in one piece: waking up for each is what costs most.
const TOGETHER: Duration = Duration::from_millis(10);
const MAX_TOGETHER: usize = 200;

/// The pages load no code from, and send no data to, any other site. Photos do come from TikTok.
const CSP: &str = "Content-Security-Policy: default-src 'self'; script-src 'self' 'unsafe-inline'; style-src 'self' 'unsafe-inline'; \
                        img-src 'self' data: https:; object-src 'none'; base-uri 'none'; form-action 'self'\r\n";

/// What can be uploaded. No SVG: it can carry code inside.
const FILE_TYPES: [(&str, &str); 8] = [
    ("mp4", "video/mp4"),
    ("webm", "video/webm"),
    ("wav", "audio/wav"),
    ("png", "image/png"),
    ("jpg", "image/jpeg"),
    ("jpeg", "image/jpeg"),
    ("gif", "image/gif"),
    ("webp", "image/webp"),
];

#[derive(Default)]
struct Request {
    method: String,
    path: String,
    /// What comes after "?", undecoded.
    query: String,
    host: String,
    /// Comes from this same computer.
    local: bool,
    /// A proxy brought it, and on whose behalf it says it comes.
    via_proxy: bool,
    from: Option<IpAddr>,
    permission: Permission,
    /// Page from another site making the request, if any.
    origin: String,
    /// Value of the session cookie.
    session: String,
    /// The language chosen in the interface, and those the browser prefers.
    ui_language: String,
    ui_languages: String,
    key: String,
    /// The browser reached a proxy over HTTPS.
    https: bool,
    /// Last event received before a disconnection.
    seen: Option<u64>,
    /// Our own header, which a foreign page cannot send without the browser's permission.
    from_panel: bool,
    /// The body comes in pieces, without saying how long it is.
    in_pieces: bool,
    body: Vec<u8>,
    /// It came in through the remote control's door.
    door: Option<Arc<Door>>,
}

impl Request {
    fn param(&self, name: &str) -> &str {
        self.query.split('&').filter_map(|p| p.split_once('=')).find(|(n, _)| *n == name).map_or("", |(_, v)| v)
    }

    /// The password as it was typed, or the code of the remote control, which can be written in several ways.
    fn typed(&self, key: &str) -> String {
        if self.door.is_some() { remote::tidy(key) } else { key.into() }
    }

    /// Who decides if whoever asks may come in. None if the panel only opens from this computer.
    fn access<'a>(&'a self, state: &'a State) -> Option<&'a Access> {
        self.door.as_ref().map(|d| &d.access).or(state.access.as_ref())
    }
}

type Response = (u16, &'static str, Vec<u8>);

/// What whoever is asking can do.
#[derive(Clone, Copy, PartialEq, PartialOrd, Debug, Default)]
enum Permission {
    #[default]
    Nothing,
    /// Overlays and events: read only.
    View,
    All,
}

/// "localhost:8765" is this computer; "localhost.evil.com" is not.
fn is_local(host: &str) -> bool {
    let name = host.rsplit_once(':').map_or(host, |(n, _)| n);
    ["127.0.0.1", "localhost"].contains(&name)
}

/// "127.0.0.1.nip.io" leads to 127.0.0.1. TikTok LIVE Studio rejects links with an IP, but not with this.
fn is_spelled_ip(name: &str) -> bool {
    name.strip_suffix(".nip.io").and_then(|n| n.parse::<Ipv4Addr>().ok()).is_some_and(|ip| ip.is_loopback() || ip.is_private())
}

/// Whether TikTok's own page can be shown, for when it wants to check that a person is there.
fn can_visit(state: &State) -> bool {
    #[cfg(target_os = "android")]
    return state.no_speakers;
    #[cfg(not(target_os = "android"))]
    return !state.no_speakers && visit::possible();
}

fn permission(p: &Request, state: &State) -> Permission {
    if let Some(a) = p.access(state) {
        // A password in the header comes from a program; `login` slows down whoever tries many.
        return if a.is_session(&p.session) || !p.key.is_empty() && a.login(&p.typed(&p.key), p.from).is_ok() {
            Permission::All
        } else if p.door.is_none() && a.is_overlay_key(p.param("k")) {
            Permission::View
        } else {
            Permission::Nothing
        };
    }
    // Checking Host keeps a foreign site from getting in by pointing its domain at 127.0.0.1.
    let name = p.host.rsplit_once(':').map_or(p.host.as_str(), |(n, _)| n);
    if p.local && is_local(&p.host) {
        Permission::All
    } else if name.parse::<Ipv4Addr>().is_ok() || !name.contains('.') || name.ends_with(".local") || is_spelled_ip(name) {
        Permission::View
    } else {
        Permission::Nothing
    }
}

/// Who is asking. Any device on the network could make up who it speaks for, to try passwords without limit: only a
/// proxy on this machine is believed, or any if whoever set up the server says that nobody else can reach the app.
fn on_behalf_of(ip: IpAddr, claimed: Option<IpAddr>, behind_proxy: bool) -> IpAddr {
    claimed.filter(|_| ip.is_loopback() || behind_proxy).unwrap_or(ip)
}

/// TTS_BEHIND_PROXY=1: only a proxy can reach the app, as in compose.yml.
static BEHIND_PROXY: LazyLock<bool> = LazyLock::new(|| std::env::var("TTS_BEHIND_PROXY").is_ok_and(|v| v == "1"));
static OFFLOADED: AtomicUsize = AtomicUsize::new(0);
static LATE: AtomicUsize = AtomicUsize::new(0);
static LATE_AT_THE_DOOR: AtomicUsize = AtomicUsize::new(0);
static SLOW: AtomicUsize = AtomicUsize::new(0);

/// Does it in another thread, or returns false if there are already too many.
fn offload(count: &'static AtomicUsize, max: usize, job: impl FnOnce() + Send + 'static) -> bool {
    struct Slot(&'static AtomicUsize);
    impl Drop for Slot {
        fn drop(&mut self) {
            self.0.fetch_sub(1, Ordering::Relaxed);
        }
    }
    let before = count.fetch_add(1, Ordering::Relaxed);
    let slot = Slot(count);
    let thread = std::thread::Builder::new().stack_size(STACK);
    before < max
        && thread
            .spawn(move || {
                let _slot = slot;
                job();
            })
            .is_ok()
}

pub fn serve(listener: TcpListener, state: &'static State) {
    for connection in listener.incoming() {
        attend(connection, state, None);
    }
}

pub fn attend(connection: std::io::Result<TcpStream>, state: &'static State, door: Option<Arc<Door>>) {
    match connection {
        Ok(c) => _ = handle(c, state, door),
        // e.g. no free descriptors: do not spin.
        Err(_) => std::thread::sleep(Duration::from_millis(100)),
    }
}

/// Almost always the whole request has already arrived. Slow ones are awaited in another thread, so nobody else
/// has to wait for them.
fn handle(mut c: TcpStream, state: &'static State, door: Option<Arc<Door>>) -> std::io::Result<()> {
    c.set_write_timeout(Some(DEADLINE))?;
    let mut data = Vec::new();
    if let Some((mut p, length)) = read_header(&mut c, &mut data, QUICK)? {
        p.door = door;
        return process(c, p, length, data, state);
    }
    // Whoever is at the computer does not share them with the rest of the house.
    offload(if door.is_some() { &LATE_AT_THE_DOOR } else { &LATE }, MAX_LATE, move || {
        if let Ok(Some((mut p, length))) = read_header(&mut c, &mut data, DEADLINE) {
            p.door = door;
            _ = process(c, p, length, data, state);
        }
    });
    Ok(())
}

/// `extra`: what already arrived of the body.
fn process(mut c: TcpStream, mut p: Request, length: usize, extra: Vec<u8>, state: &'static State) -> std::io::Result<()> {
    let ip = c.peer_addr()?.ip().to_canonical();
    // What a proxy brings is not from this computer, even if it looks like it.
    p.local = ip.is_loopback() && !p.via_proxy && p.door.is_none();
    p.from = Some(on_behalf_of(ip, p.from, *BEHIND_PROXY));
    let permission = permission(&p, state);
    p.permission = permission;
    if p.in_pieces {
        // Taken for an empty body, /skip and /connect would do something else than what was asked.
        return reply(&mut c, &p, error(411, "Send the body with Content-Length: in pieces (chunked) it is not understood."), state);
    }
    // Nobody without permission can make the app reserve memory.
    let (cap, deadline) = if permission == Permission::All && p.from_panel { (MAX_BODY, BODY_DEADLINE) } else { (MAX_LOGIN_BODY, DEADLINE) };
    if length > cap {
        return reply(&mut c, &p, error(413, "Too large, or the password or the X-Panel: 1 header is missing."), state);
    }
    let wait = p.method == "GET"
        && match p.path.as_str() {
            "/events" => permission >= Permission::View,
            "/state" => permission >= Permission::View && !p.param("v").is_empty(),
            "/panel" => permission == Permission::All && !p.param("v").is_empty(),
            _ => false,
        };
    // A file can take long to reach someone with a bad connection.
    let file = p.method == "GET" && permission >= Permission::View && (p.path.starts_with("/files/") || p.path.starts_with("/audio/"));
    // If the body has not fully arrived, nobody else should wait for it.
    let incomplete = extra.len() < length;
    let slow = ["/voice-delete", "/computers"].contains(&p.path.as_str());
    let job = move || {
        let complete = read_body(&mut c, extra, length, deadline).unwrap_or(None);
        let Some(body) = complete else { return Ok(()) };
        p.body = body;
        if file {
            return send_file(&mut c, &p, state);
        }
        if wait && p.path == "/events" {
            return stream(&mut c, &p, state);
        }
        let response = respond(&p, permission, wait, state);
        // The door may have closed while it waited.
        if wait && p.door.as_ref().is_some_and(|d| !state.remote.is_open(d)) {
            return Ok(());
        }
        reply(&mut c, &p, response, state)
    };
    // Deleting a voice waits for its engine to close, and looking for computers, for those that do not answer.
    if !(wait || file || incomplete || slow) {
        return job();
    }
    let (count, max) = places(permission);
    // If there are no free threads the connection closes, and both the pages and the API retry.
    offload(count, max, move || _ = job());
    Ok(())
}

/// Where whoever asks may use a thread, and how many there are.
fn places(permission: Permission) -> (&'static AtomicUsize, usize) {
    match permission {
        Permission::All => (&OFFLOADED, MAX_OFFLOADED),
        Permission::View => (&OFFLOADED, MAX_OFFLOADED - RESERVED),
        Permission::Nothing => (&SLOW, MAX_SLOW),
    }
}

/// A sound or image, without loading it whole into memory.
fn send_file(c: &mut TcpStream, p: &Request, state: &State) -> std::io::Result<()> {
    c.set_write_timeout(Some(FILE_DEADLINE))?;
    if let Some(n) = p.path.strip_prefix("/audio/") {
        let Some(audio) = n.strip_suffix(".wav").and_then(|n| state.audio(n.parse().ok()?)) else {
            return reply(c, p, error(404, "It already ended."), state);
        };
        c.write_all(header(p, 200, "audio/wav", audio.wav.len() as u64, state).as_bytes())?;
        return c.write_all(&audio.wav);
    }
    let open = |name| {
        let file = fs::File::open(paths::files().join(name)).ok()?;
        Some((type_of(name)?, file.metadata().ok()?.len(), file))
    };
    // The type is checked before opening: that is what prevents leaving the folder.
    let name = p.path.trim_start_matches("/files/");
    let Some((kind, length, mut file)) = type_of(name).and_then(|_| open(name)) else {
        return reply(c, p, error(404, "Not found."), state);
    };
    c.write_all(header(p, 200, kind, length, state).as_bytes())?;
    std::io::copy(&mut file, c).map(|_| ())
}

fn reply(c: &mut TcpStream, p: &Request, (code, kind, body): Response, state: &State) -> std::io::Result<()> {
    // All at once: writing to the connection in parts is one system call for each.
    let mut everything = header(p, code, kind, body.len() as u64, state).into_bytes();
    everything.extend(body);
    // Almost always the system takes it whole. Whoever reads slowly must not keep the others waiting.
    c.set_nonblocking(true)?;
    let mut sent = 0;
    while sent < everything.len() {
        match c.write(&everything[sent..]) {
            Ok(0) => return Err(ErrorKind::WriteZero.into()),
            Ok(n) => sent += n,
            Err(e) if e.kind() == ErrorKind::Interrupted => {}
            Err(e) if e.kind() == ErrorKind::WouldBlock => break,
            Err(e) => return Err(e),
        }
    }
    c.set_nonblocking(false)?;
    if sent == everything.len() {
        return Ok(());
    }
    let mut c = c.try_clone()?;
    let (count, max) = places(p.permission);
    offload(count, max, move || {
        let limit = Instant::now() + FILE_DEADLINE;
        while sent < everything.len() && Instant::now() < limit {
            match c.write(&everything[sent..]) {
                Ok(n) if n > 0 => sent += n,
                Err(e) if matches!(e.kind(), ErrorKind::WouldBlock | ErrorKind::TimedOut | ErrorKind::Interrupted) => {}
                _ => return,
            }
        }
    });
    Ok(())
}

fn header(p: &Request, code: u16, kind: &str, length: u64, state: &State) -> String {
    // LIVE Studio or OBS can embed the overlays; the panel, only the phone view.
    let frame = if p.path == "/overlay" { "" } else { "X-Frame-Options: SAMEORIGIN\r\n" };
    let csp = if kind.starts_with("text/html") { CSP } else { "" };
    let session = match p.access(state) {
        Some(a) if p.path == "/login" && code == 200 => {
            let secure = if p.https { "; Secure" } else { "" };
            // Lax and not Strict, so opening the panel from a link does not ask for the password again: the
            // X-Panel header already stops commands from other pages.
            format!("Set-Cookie: session={}; Path=/; Max-Age=7776000; HttpOnly; SameSite=Lax{secure}\r\n", a.session())
        }
        _ => String::new(),
    };
    let keep = if code == 200 && can_be_kept(p) { "max-age=31536000" } else { "no-store" };
    format!(
        "HTTP/1.1 {code} \r\nContent-Type: {kind}\r\nContent-Length: {length}\r\nCache-Control: {keep}\r\n\
         X-Content-Type-Options: nosniff\r\nReferrer-Policy: same-origin\r\n{csp}{frame}{session}{}Connection: close\r\n\r\n",
        allow_origin(p, state),
    )
}

/// A page from another site can read the overlays and events only if it brings the key: otherwise any site the
/// user visits would know what happens in their live. Without a password there is no key, and only pages served
/// from this same computer can.
fn allow_origin(p: &Request, state: &State) -> &'static str {
    let can = match p.access(state) {
        // Whoever comes in by remote control brings a session, and no other site has it.
        Some(_) if p.door.is_some() => false,
        Some(a) => a.is_overlay_key(p.param("k")),
        None => {
            let from_here = p.origin.split_once("://").is_some_and(|(_, host)| is_local(host));
            p.local && from_here && ["/events", "/state", "/api"].contains(&p.path.as_str())
        }
    };
    if !p.origin.is_empty() && can { "Access-Control-Allow-Origin: *\r\n" } else { "" }
}

/// Live events as they happen (server-sent events). Ends when the listener leaves.
fn stream(c: &mut TcpStream, p: &Request, state: &State) -> std::io::Result<()> {
    let (number, start, events) = state.subscribe(p.seen);
    let r = stream_all(c, p, &start, &events, state);
    // Without a live there would be no event to discover that they already left.
    state.forget_subscriber(number);
    r
}

fn stream_all(c: &mut TcpStream, p: &Request, start: &str, events: &Receiver<Arc<str>>, state: &State) -> std::io::Result<()> {
    write!(
        c,
        "HTTP/1.1 200 \r\nContent-Type: text/event-stream; charset=utf-8\r\nCache-Control: no-store\r\n\
         X-Accel-Buffering: no\r\n{}Connection: close\r\n\r\nretry: 2000\n\n{start}",
        allow_origin(p, state)
    )?;
    let mut written: Option<Instant> = None;
    loop {
        match events.recv_timeout(HEARTBEAT) {
            Ok(e) if written.is_none_or(|w| w.elapsed() > TOGETHER) => {
                c.write_all(e.as_bytes())?;
                written = Some(Instant::now());
            }
            Ok(e) => {
                std::thread::sleep(TOGETHER);
                let together: Vec<_> = std::iter::once(e).chain(events.try_iter().take(MAX_TOGETHER)).collect();
                c.write_all(together.concat().as_bytes())?;
                written = Some(Instant::now());
            }
            Err(RecvTimeoutError::Timeout) => c.write_all(b": still here\n\n")?,
            Err(RecvTimeoutError::Disconnected) => return Ok(()),
        }
    }
}

/// The request and the length of its body; what already arrived of it stays in `data`. None if it has not fully
/// arrived yet: it can be resumed later with the same `data`.
fn read_header(c: &mut TcpStream, data: &mut Vec<u8>, deadline: Duration) -> std::io::Result<Option<(Request, usize)>> {
    let limit = Instant::now() + deadline;
    loop {
        if let Some(end) = data.windows(4).position(|v| v == b"\r\n\r\n") {
            let parsed = parse(&to_text(&data[..end])).ok_or(ErrorKind::InvalidData)?;
            data.drain(..end + 4);
            return Ok(Some(parsed));
        }
        if data.len() > MAX_HEADER {
            return Err(ErrorKind::InvalidData.into());
        }
        if !receive(c, data, limit)? {
            return Ok(None);
        }
    }
}

/// PowerShell and other programs send accents in latin-1.
fn to_text(data: &[u8]) -> String {
    String::from_utf8(data.to_vec()).unwrap_or_else(|_| data.iter().map(|b| char::from(*b)).collect())
}

fn read_body(c: &mut TcpStream, mut data: Vec<u8>, length: usize, deadline: Duration) -> std::io::Result<Option<Vec<u8>>> {
    let limit = Instant::now() + deadline;
    while data.len() < length {
        if !receive(c, &mut data, limit)? {
            return Ok(None);
        }
    }
    data.truncate(length);
    Ok(Some(data))
}

/// false if time ran out. The other side closing is an error.
fn receive(c: &mut TcpStream, data: &mut Vec<u8>, limit: Instant) -> std::io::Result<bool> {
    let remaining = limit.saturating_duration_since(Instant::now());
    if remaining.is_zero() {
        return Ok(false);
    }
    let mut buf = [0u8; 16 * 1024];
    match crate::network::read(c, &mut buf, remaining) {
        Ok(0) => Err(ErrorKind::UnexpectedEof.into()),
        Ok(n) => {
            data.extend_from_slice(&buf[..n]);
            Ok(true)
        }
        Err(e) if matches!(e.kind(), ErrorKind::WouldBlock | ErrorKind::TimedOut | ErrorKind::Interrupted) => Ok(e.kind() == ErrorKind::Interrupted),
        Err(e) => Err(e),
    }
}

fn parse(header: &str) -> Option<(Request, usize)> {
    let mut lines = header.split("\r\n");
    let mut start = lines.next()?.split(' ');
    let (method, destination) = (start.next()?.to_string(), start.next()?);
    let (path, query) = destination.split_once('?').unwrap_or((destination, ""));
    let mut p = Request { method, path: path.into(), query: query.into(), ..Default::default() };
    let mut length = 0;
    for (name, value) in lines.filter_map(|l| l.split_once(':')) {
        match name.to_ascii_lowercase().as_str() {
            "content-length" => length = value.trim().parse().ok()?,
            "transfer-encoding" => p.in_pieces = true,
            "host" => p.host = value.trim().into(),
            "x-panel" => p.from_panel = true,
            "x-password" => p.key = value.trim().into(),
            "last-event-id" => p.seen = value.trim().parse().ok(),
            "origin" => p.origin = value.trim().into(),
            "x-forwarded-proto" => (p.via_proxy, p.https) = (true, value.trim() == "https"),
            // The last one was added by the proxy; whoever asks could have invented the earlier ones.
            "x-forwarded-for" => (p.via_proxy, p.from) = (true, value.rsplit(',').next().and_then(|v| v.trim().parse().ok())),
            "forwarded" | "x-real-ip" | "x-forwarded-host" | "via" => p.via_proxy = true,
            "accept-language" => p.ui_languages = value.trim().into(),
            "cookie" => {
                let from = |name: &str| value.split(';').find_map(|c| c.trim().strip_prefix(name)).unwrap_or_default().to_string();
                (p.session, p.ui_language) = (from("session="), from("ui_language="));
            }
            _ => {}
        }
    }
    Some((p, length))
}

/// What tells one edition of the overlays from another. The streaming programs keep them for when they open before
/// the app, and that is how a page kept from an older one finds out that it has to be asked for again.
pub static EDITION: LazyLock<String> = LazyLock::new(|| {
    let mut hash = DefaultHasher::new();
    env!("CARGO_PKG_VERSION").hash(&mut hash);
    [OVERLAY.as_bytes(), COMMON, EFFECTS, ANIMATED, WORKER].hash(&mut hash);
    format!("{:x}", hash.finish())
});
const OVERLAY: &str = include_str!("web/overlay.html");
const COMMON: &[u8] = include_bytes!("web/common.js");
const EFFECTS: &[u8] = include_bytes!("web/effects.js");
const ANIMATED: &[u8] = include_bytes!("web/animated.js");
const WORKER: &[u8] = include_bytes!("web/together.js");

/// Can the browser keep it and open it again without asking? Only an overlay on its own, as the streaming programs
/// open it, and what it is made of. It holds nothing private: the data is asked for later, every time.
fn can_be_kept(p: &Request) -> bool {
    let only_seen = |o: &str| p.query.split('&').any(|q| q.split('=').next() == Some(o));
    match p.path.as_str() {
        "/overlay" => !["view", "inside", "listen"].into_iter().any(only_seen),
        "/common.js" | "/effects.js" | "/animated.js" | "/together.js" | "/language.json" => p.param("e") == *EDITION,
        _ => false,
    }
}

/// `wait`: it may take long to answer, because it has its own thread.
/// The pictures of the help, which `tests/help-pictures.js` makes. The browser only asks for those of the topic that is open.
fn help_picture(path: &str) -> Option<&'static [u8]> {
    macro_rules! pictures {
        ($($name:literal)*; $($both:literal)*) => {
            match path.strip_prefix("/help/")?.strip_suffix(".webp")? {
                $($name => Some(include_bytes!(concat!("web/help/", $name, ".webp"))),)*
                $($both => Some(include_bytes!(concat!("web/help/", $both, ".webp"))),
                concat!("es/", $both) => Some(include_bytes!(concat!("web/help/es/", $both, ".webp"))),)*
                _ => None,
            }
        };
    }
    pictures!("spotify-create" "spotify-dashboard" "spotify-id" "studio-add" "studio-address" "studio-link"; "accounts" "avatar" "backup" "block" "buttons" "giveaway" "minecraft" "moderation" "moments" "obs" "one-link" "overlay-look" "phrases" "points" "poll" "profiles" "pronunciation" "remote" "requests" "rule" "shortcuts" "spotify" "streamerbot" "timer" "try" "updates" "voice-download" "vtube-studio" "wheel")
}

fn respond(p: &Request, permission: Permission, wait: bool, state: &'static State) -> Response {
    const HTML: &str = "text/html; charset=utf-8";
    const JS: &str = "text/javascript; charset=utf-8";
    if p.method == "GET" {
        // A page kept from another edition, with a part that was not kept: they may not understand each other.
        if p.path.ends_with(".js") && !["", EDITION.as_str()].contains(&p.param("e")) {
            return (200, JS, "location.reload()".into());
        }
        match p.path.as_str() {
            // They hold nothing private: they request the data later.
            "/overlay" => return (200, HTML, OVERLAY.replace("{edition}", &EDITION).into()),
            "/manifest.json" => return (200, "application/manifest+json", include_bytes!("web/manifest.json").to_vec()),
            "/pages.js" => return (200, JS, include_bytes!("web/pages.js").to_vec()),
            "/people.js" => return (200, JS, include_bytes!("web/people.js").to_vec()),
            "/language.js" => return (200, JS, languages::script(&format!("{},{}", p.ui_language, p.ui_languages)).into()),
            "/language.json" => return as_json(languages::overlay(p.param("l"))),
            "/common.js" => return (200, JS, COMMON.to_vec()),
            "/effects.js" => return (200, JS, EFFECTS.to_vec()),
            "/animated.js" => return (200, JS, ANIMATED.to_vec()),
            "/samples.js" => return (200, JS, include_bytes!("web/samples.js").to_vec()),
            "/together.js" => return (200, JS, WORKER.to_vec()),
            "/copies.js" => return (200, JS, include_bytes!("web/copies.js").to_vec()),
            "/games.js" => return (200, JS, include_bytes!("web/games.js").to_vec()),
            "/scene.js" => return (200, JS, include_bytes!("web/scene.js").to_vec()),
            "/songs.js" => return (200, JS, include_bytes!("web/songs.js").to_vec()),
            // It can come back in another browser, without the session: what authorises it is `state`.
            "/spotify" => {
                let datum = |n| spotify::decode(p.param(n));
                songs::come_back(state, &datum("state"), &datum("code"));
                return (200, HTML, include_bytes!("web/spotify.html").to_vec());
            }
            "/terms" => return (200, HTML, include_bytes!("web/terms.html").to_vec()),
            "/terms.txt" => {
                let terms = if p.param("l") == "es" { include_str!("../docs/es/CONDICIONES.md") } else { include_str!("../TERMS.md") };
                return (200, "text/plain; charset=utf-8", terms.into());
            }
            "/licenses" => return (200, "text/plain; charset=utf-8", crate::LICENSES.as_bytes().to_vec()),
            path if let Some(picture) = help_picture(path) => return (200, "image/webp", picture.to_vec()),
            "/icon.svg" => return (200, "image/svg+xml", include_bytes!("web/icon.svg").to_vec()),
            "/remote.json" if p.door.is_some() => return as_json(remote::who()),
            // The link of the drawing brings the code after "#", which only the page sees: with a new one, it comes in again.
            "/" | "/mobile" | "/help" | "/remote" if p.access(state).is_some() && (permission < Permission::All || p.path == "/remote") => {
                let page = include_str!("web/login.html");
                return (200, HTML, if p.door.is_some() { page.replacen("<html", "<html data-remote", 1) } else { page.into() }.into());
            }
            _ => {}
        }
    }
    if p.method == "POST" && p.path == "/login" && p.from_panel {
        let key = serde_json::from_slice::<Value>(&p.body).unwrap_or_default();
        let key = key["password"].as_str().unwrap_or_default();
        return match p.access(state) {
            Some(a) => a.login(&p.typed(key), p.from).map_or_else(|e| error(401, e), |_| as_json(json!({}))),
            None => error(404, "Not found."),
        };
    }
    if permission == Permission::Nothing {
        let missing = match p.access(state) {
            Some(_) if p.door.is_some() => "The code is needed.",
            Some(_) => "The password is needed.",
            None => "You can't get in from this address. Use the computer's IP, or start the app with --password.",
        };
        return error(401, missing);
    }
    if p.method == "GET" {
        if p.path == "/state" {
            if let Ok(n) = p.param("said").parse() {
                state.spoken(n);
            }
            return as_json(match (p.param("all"), p.param("m"), p.param("v").parse()) {
                ("", "scene", _) => {
                    if wait {
                        state.new_scene(p.param("v"))
                    } else {
                        state.scene()
                    }
                }
                ("", module, Ok(version)) if wait => state.new_public(module, version),
                ("", module, _) => state.public(module),
                (all, ..) => state.together(all, if wait { p.param("v") } else { "" }),
            });
        }
        if p.path == "/api" {
            return as_json(state.api_summary());
        }
    }

    // From here on, only the panel.
    if permission < Permission::All {
        return error(403, "The panel can only be opened from the computer the app runs on. To open it from another one, start the app with --password.");
    }
    let from = p.param("from").parse().unwrap_or(0);
    match p.method.as_str() {
        "GET" => match p.path.as_str() {
            "/" => (200, HTML, include_bytes!("web/panel.html").to_vec()),
            "/help" => (200, HTML, include_bytes!("web/help.html").to_vec()),
            "/mobile" => (200, HTML, include_bytes!("web/mobile.html").to_vec()),
            "/panel" => as_json(match p.param("v").parse() {
                Ok(version) if wait => state.new_panel(version, from),
                _ => state.panel(from),
            }),
            "/config" => {
                let voices = voice::available();
                let automatic = voice::automatic(&state.config().language);
                as_json(json!({
                    "config": state.config(),
                    "version": state.config_version(),
                    "first_run": !config::exists(),
                    "voices": voices.iter().map(|(name, _)| name).collect::<Vec<_>>(),
                    "voice_languages": voices.iter().cloned().collect::<std::collections::HashMap<_, _>>(),
                    "automatic_voice": automatic.as_ref().map(|a| &a.0),
                    "automatic_fits": automatic.as_ref().is_none_or(|a| a.1),
                    "catalog": downloads::catalog().zip(downloads::sizes()).map(|(v, mb)| (v, downloads::license(v), mb)).collect::<Vec<_>>(),
                    "word_lists": languages::moderated(),
                    "files": list_files(),
                    "downloadable": downloads::available(),
                    "windows": cfg!(windows),
                    "android": cfg!(target_os = "android"),
                    "from_store": updates::from_store(),
                    "can_visit": can_visit(state),
                    "can_quit": p.local && !state.no_speakers && !cfg!(target_os = "android"),
                    "no_speakers": state.no_speakers,
                    "obs_password": obs::has_password(),
                    "minecraft_password": game::has_password(),
                    "streamerbot_password": streamerbot::has_password(),
                    "streamerbot_actions": state.streamerbot_actions(),
                    "spotify_callback": spotify::callback(&p.host, p.https),
                    "overlay_key": state.access.as_ref().map(|a| a.for_overlays()),
                    "port": state.port,
                    // From the phone, and whether from here it can be turned on or off.
                    "remote": p.door.is_some(),
                    "can_remote": p.local && !state.no_speakers,
                }))
            }
            "/remote-control" if p.local => as_json(remote::view(state)),
            #[cfg(target_os = "android")]
            "/computers" => as_json(remote::computers().into_iter().map(|(name, address)| json!({"name": name, "address": address})).collect()),
            "/gifts" => as_json(gifts::table(&state.config().language).into()),
            "/obs" => as_json(state.obs_view().map(|v| v.lists()).into()),
            "/history" => as_json(state::history().into()),
            "/points" => as_json(state.points_list(&spotify::decode(p.param("q")), p.param("n").parse().map_or(20, |n: usize| n.clamp(1, 1000)))),
            "/backup" => as_json(if p.param("share").is_empty() { backup::make(state) } else { backup::make_to_share(state) }),
            "/profiles" => match &*spotify::decode(p.param("name")) {
                "" => as_json(profiles::list(&state.config())),
                name => profiles::load(name).map_or_else(|e| error(404, &e), as_json),
            },
            "/moderation" => as_json(languages::moderation(p.param("l"))),
            "/phrases" => as_json(languages::default_phrases(p.param("l"))),
            _ => error(404, "Not found."),
        },
        "POST" if p.from_panel && p.path == "/spotify-login" => {
            songs::login(state, spotify::callback(&p.host, p.https)).map_or_else(|e| error(400, e), |url| as_json(json!({"url": url})))
        }
        "POST" if p.from_panel => {
            // Some have something of their own to say.
            let answer = match p.path.as_str() {
                "/skip" if !p.body.is_empty() => skip_line(p, state),
                "/again" => show_again(p, state),
                "/test-rule" => test_rule(p, state),
                "/button" => press_button(p, state),
                _ => run_command(p, state).map(|()| state.result()),
            };
            answer.map_or_else(|(code, text)| error(code, &text), as_json)
        }
        "POST" => error(403, "The X-Panel: 1 header is missing."),
        _ => error(405, "Only GET and POST."),
    }
}

/// What came with a command.
fn data_in(p: &Request) -> Result<Value, (u16, String)> {
    serde_json::from_str(&to_text(&p.body)).map_err(|e| (400, format!("Invalid data: {e}")))
}

/// How the voice was left, and `more`.
fn result_with<const N: usize>(state: &State, more: [(&str, Value); N]) -> Value {
    let mut v = state.result();
    more.into_iter().for_each(|(k, m)| v[k] = m);
    v
}

/// Without saying which line, it is whatever is playing: see `State::command`.
fn skip_line(p: &Request, state: &State) -> Result<Value, (u16, String)> {
    let n = data_in(p)?["n"].as_u64().ok_or((400, "Missing which one.".into()))?;
    let skipped = state.skip_line(n);
    Ok(result_with(state, [("skipped", skipped.into())]))
}

fn show_again(p: &Request, state: &State) -> Result<Value, (u16, String)> {
    let n = data_in(p)?["n"].as_u64().ok_or((400, "Missing which one.".into()))?;
    let heard = state.show_again(n).map_err(|e| (400, e.into()))?;
    Ok(result_with(state, [("heard", heard.into())]))
}

fn test_rule(p: &Request, state: &State) -> Result<Value, (u16, String)> {
    let d = data_in(p)?;
    let n = d["rule"].as_u64().ok_or((400, "Missing which one.".into()))?;
    let (heard, instead) = state.test_rule(n as usize, d["message"].as_str().unwrap_or_default()).map_err(|e| (400, e.into()))?;
    Ok(result_with(state, [("heard", heard.into()), ("instead", instead.into())]))
}

/// One of the streamer's own, by its name. From --command it arrives as its value.
fn press_button(p: &Request, state: &State) -> Result<Value, (u16, String)> {
    let d = data_in(p)?;
    let name = d["name"].as_str().or(d["value"].as_str()).ok_or((400, "Missing which one.".into()))?;
    let heard = state.press(name).map_err(|e| (400, e.into()))?;
    Ok(result_with(state, [("heard", heard.into())]))
}

fn run_command(p: &Request, state: &'static State) -> Result<(), (u16, String)> {
    let bad = |t: &str| (400, t.to_string());
    let data = || data_in(p);
    let text = |v: &Value, k: &str| v[k].as_str().unwrap_or_default().to_string();
    match p.path.as_str() {
        "/config" => replace_config(state, |c| c.with_changes(&p.body).map_err(|e| (400, format!("Invalid settings: {e}")))),
        "/factory-settings" => replace_config(state, |c| Ok(c.factory())),
        #[cfg(not(target_os = "android"))]
        "/quit" => {
            // Only whoever sits at the computer: from outside nobody could open it again.
            if state.no_speakers || !p.local {
                return Err((403, "The app can only be closed from its own computer.".into()));
            }
            // First the answer leaves.
            std::thread::spawn(|| {
                std::thread::sleep(Duration::from_millis(300));
                state.quit()
            });
            Ok(())
        }
        // Only from the computer: whoever has the code must not be able to give themselves another one.
        path if path.starts_with("/remote-") => {
            if !p.local {
                return Err((403, "The remote control is turned on and off from its own computer.".into()));
            }
            remote::run_command(&path["/remote-".len()..], state).map_err(|e| (400, e))
        }
        // The program changes for another: it takes the same as closing it.
        #[cfg(any(windows, target_os = "linux"))]
        "/update" => {
            if state.no_speakers || !p.local {
                return Err((403, "The app can only be updated from its own computer.".into()));
            }
            state.update().map_err(bad)
        }
        // The Android app shows TikTok's page itself, and brings what it got.
        #[cfg(target_os = "android")]
        "/visit-tiktok" if !p.body.is_empty() => {
            if crate::connection::accept_cookie(&text(&data()?, "ttwid")) {
                Ok(())
            } else {
                Err(bad("That is not TikTok's visitor cookie."))
            }
        }
        #[cfg(not(target_os = "android"))]
        "/visit-tiktok" if can_visit(state) => {
            visit::open(state);
            Ok(())
        }
        "/visit-tiktok" => Err(bad("There is no screen here to show it on.")),
        "/connect" => {
            // With another user, only this once: it does not change the saved one.
            let requested = if p.body.is_empty() { String::new() } else { text(&data()?, "username") };
            let c = state.config();
            let channels = if requested.trim().is_empty() { c.channels() } else { c.channels_with(&requested) };
            if channels.is_empty() {
                return Err(bad("Type your username first, in Settings › My accounts."));
            }
            state.connect(&channels);
            Ok(())
        }
        "/say" => {
            // Other programs put nicks full of emojis here.
            let said = clean(&text(&data()?, "text"));
            if said.is_empty() {
                return Err(bad("The text is missing."));
            }
            // A wink: those voices have an owner and cannot be included.
            let wink = said.eq_ignore_ascii_case("loquendo");
            let text = if wink { "Hola, amigos de YouTube. No soy Loquendo, pero hago lo que puedo.".into() } else { said };
            // To hear a voice before giving it to someone.
            let voice = data()?.get("voice").is_some().then(|| own_voice(&p.body)).transpose()?;
            state.say(Message { text, voice, ..Default::default() });
            Ok(())
        }
        "/try-sound" => {
            let mut sounds: Sounds = serde_json::from_slice(&p.body).map_err(|_| bad("That sound does not exist."))?;
            sounds.normalize();
            if state.try_sound(&sounds) { Ok(()) } else { Err(bad("That sound does not exist.")) }
        }
        "/block" => {
            let d = data()?;
            let word = text(&d, "word").trim().to_lowercase();
            let entry = if word.is_empty() { people::entry(&who(&d)) } else { word.clone() };
            if entry.is_empty() {
                return Err(bad("Missing who or which word."));
            }
            edit(state, |c| {
                let list = if word.is_empty() { &mut c.ignored_users } else { &mut c.blocked_words };
                list.retain(|e| *e != entry);
                if d["remove"] != true {
                    list.push(entry);
                }
            })
        }
        "/person-voice" => {
            let (d, mut voice) = (data()?, own_voice(&p.body)?);
            let q = who(&d);
            voice.who = people::entry(&q);
            if voice.who.is_empty() {
                return Err(bad("Missing whose."));
            }
            edit(state, |c| {
                c.person_voices.retain(|v| !people::is(&q, &v.who));
                if d["remove"] != true {
                    c.person_voices.push(voice);
                }
            })
        }
        "/simulate" => {
            let d = data()?;
            let n = |k: &str| d[k].as_i64().unwrap_or(1).max(1);
            let kind = match d["kind"].as_str().unwrap_or_default() {
                "chat" | "first" => Kind::Chat(text(&d, "message")),
                "gift" => Kind::Gift { gift: 0, name: text(&d, "gift"), count: n("count"), diamonds: n("diamonds"), image: String::new() },
                "likes" => Kind::Likes(n("count")),
                "follow" => Kind::Follow,
                "share" => Kind::Share,
                "join" => Kind::Join,
                "subscription" => Kind::Subscription(n("count")),
                _ => return Err(bad("That event does not exist.")),
            };
            state.simulate(kind, text(&d, "who").trim_start_matches('@'), d["kind"] == "first");
            Ok(())
        }
        "/try-effect" => state.try_effect(&text(&data()?, "overlay")).map_err(bad),
        "/timer-set" => {
            let d = data()?;
            let adding = !d["add"].is_null();
            let seconds = d[if adding { "add" } else { "seconds" }].as_f64().ok_or_else(|| bad("Missing how much time."))?;
            state.set_timer(seconds, adding);
            Ok(())
        }
        "/raffle" => state.open_raffle(&text(&data()?, "word")).map_err(bad),
        "/poll" => {
            let d = data()?;
            let options = d["options"].as_array().into_iter().flatten().filter_map(|o| o.as_str()).map(String::from).collect();
            // Empty or 0, until it is closed by hand.
            let minutes = d["minutes"].as_f64().filter(|m| *m != 0.0);
            state.open_poll(&text(&d, "question"), options, minutes).map_err(bad)
        }
        "/poll-answer" => {
            let d = data()?;
            // As people see them: from 1.
            let option = d["option"].as_u64().and_then(|n| (n as usize).checked_sub(1)).unwrap_or(usize::MAX);
            state.answer_poll(option, d["points"].as_u64().unwrap_or(0).min(1_000_000) as u32).map_err(bad)
        }
        "/duel" => {
            let d = data()?;
            let team = |i: usize| (text(&d["teams"][i], "name"), text(&d["teams"][i], "gift"));
            state.open_duel([team(0), team(1)], d["minutes"].as_f64().unwrap_or(0.0)).map_err(bad)
        }
        "/auction" => {
            let d = data()?;
            state.open_auction(&text(&d, "item"), d["minutes"].as_f64().unwrap_or(0.0)).map_err(bad)
        }
        "/race" => state.open_race(&text(&data()?, "word")).map_err(bad),
        "/race-start" => state.start_race().map_err(bad),
        "/quiz" => state.open_quiz(&text(&data()?, "game")).map_err(bad),
        "/points" => {
            let d = data()?;
            let id = text(&d, "id").parse().map_err(|_| bad("Missing whose."))?;
            if state.give_points(id, d["give"].as_f64().unwrap_or(0.0)) { Ok(()) } else { Err(bad("Missing whose.")) }
        }
        // With `add`, that many more; with `value`, that many.
        "/counter" => {
            let d = data()?;
            let change = match (d["add"].as_i64(), d["value"].as_i64()) {
                (Some(n), _) => Change::Add(n),
                (_, Some(n)) => Change::Set(n),
                _ => return Err(bad("Missing how many.")),
            };
            if state.count(&text(&d, "name"), change) { Ok(()) } else { Err(bad("There is no counter with that name.")) }
        }
        "/counter-new" => {
            // One that comes back after being deleted brings what it had and where it was.
            let d = data()?;
            let (new, at) = (Counter { name: text(&d, "name"), value: d["value"].as_i64().unwrap_or(0) }, d["at"].as_u64().map(|n| n as usize));
            let mut fits = false;
            edit(state, |c| fits = counters::add(&mut c.counters, new, at))?;
            if fits { Ok(()) } else { Err(bad("That counter already exists, or there are too many.")) }
        }
        "/counter-delete" => {
            let name = text(&data()?, "name");
            edit(state, |c| c.counters.retain(|counter| counter.name != name))
        }
        "/profile-save" => {
            let mut d = data()?;
            // With what it had, it is one that comes back: the settings of now are not those.
            let (back, saved) = match d["profile"].take() {
                saved @ Value::Object(_) => (true, saved),
                _ => (false, profiles::part(&state.config())),
            };
            let name = profiles::save(&text(&d, "name"), saved).map_err(|e| (400, e))?;
            if back { Ok(()) } else { edit(state, |c| c.profile = name) }
        }
        "/profile-delete" => profiles::delete(&text(&data()?, "name")).map_err(|e| (500, e)),
        "/profile-use" => {
            let d = data()?;
            // From --command it arrives as its value.
            let name = [text(&d, "name"), text(&d, "value")].concat();
            let profile = profiles::load(&name).map_err(|e| (400, e))?;
            state.change_config(|c| profiles::mix(&profile, c).map(|new| Config { profile: name, ..new })).map_err(|e| (400, e))?;
            save(state)
        }
        "/restore" => {
            let before = state.config();
            backup::restore(data()?, state)?;
            settled(state, &before)
        }
        "/restore-undo" => {
            let before = state.config();
            backup::undo(state)?;
            settled(state, &before)
        }
        "/minecraft-connect" => game::connect(&data()?, state),
        "/streamerbot-connect" => streamerbot::connect(&data()?, state),
        "/voice-download" => {
            let voice = text(&data()?, "voice");
            std::thread::spawn(move || match downloads::download(&voice) {
                Ok(true) => state.notice(&format!("Voice {} is ready.", voice.split('-').nth(1).unwrap_or(&voice))),
                Ok(false) => {}
                Err(e) => state.failure(&e),
            });
            Ok(())
        }
        "/voice-download-cancel" => {
            downloads::cancel();
            Ok(())
        }
        "/renew-links" => match &state.access {
            Some(a) => {
                a.renew().map_err(|e| (500, e))?;
                // Whoever came in with the previous key was still listening.
                state.drop_subscribers();
                Ok(())
            }
            None => Err(bad("Without a password there are no links to change.")),
        },
        "/voice-delete" => {
            let voice = text(&data()?, "voice");
            let name = format!("{}{voice}", voice::NEURAL);
            let released = edit(state, |c| {
                let own_ones = c.person_voices.iter_mut().chain(&mut c.gift_voices).map(|p| &mut p.voice);
                own_ones.chain([&mut c.voice]).filter(|v| **v == name).for_each(String::clear);
            });
            // If it is speaking, it goes quiet; and its engine closes right away.
            state.queue.skip();
            state.queue.wake();
            downloads::delete(&voice).map_err(|e| (500, e)).and(released)
        }
        "/file" => {
            let name = file_name(p.param("name"), &p.body).ok_or(bad("Only sounds, PNG, JPG, GIF or WebP images and MP4 or WebM videos can be uploaded."))?;
            let used: u64 = fs::read_dir(paths::files()).into_iter().flatten().flatten().filter_map(|a| Some(a.metadata().ok()?.len())).sum();
            if used + p.body.len() as u64 > MAX_FILES_TOTAL {
                return Err((507, "No more files fit. Delete one you don't use.".into()));
            }
            config::write(&paths::files().join(name), &p.body).map_err(|e| (500, format!("Could not save: {e}")))
        }
        "/file-delete" => {
            let name = text(&data()?, "name");
            type_of(&name).ok_or(bad("Not found."))?;
            match fs::remove_file(paths::files().join(name)) {
                Err(e) if e.kind() == ErrorKind::NotFound => Err((404, "Not found.".into())),
                r => r.map_err(|e| (500, format!("Could not delete: {e}"))),
            }
        }
        path if path.starts_with("/obs-") => obs::run_command(path, &p.body, state),
        path if path.starts_with("/song") || path.starts_with("/spotify-") => songs::run_command(path, &p.body, state),
        path => state.command(path.trim_start_matches('/')).then_some(()).ok_or((404, "Not found.".into())),
    }
}

/// The person of a message, as the panel sends it.
fn who(d: &Value) -> Person {
    let text = |k: &str| d[k].as_str().unwrap_or_default().trim().to_string();
    Person { id: text("id").parse().unwrap_or(0), username: text("username").trim_start_matches('@').to_lowercase(), nick: text("nick"), ..Default::default() }
}

fn replace_config(state: &'static State, f: impl FnOnce(&Config) -> Result<Config, (u16, String)>) -> Result<(), (u16, String)> {
    let before = state.config();
    state.change_config(f)?;
    settled(state, &before)
}

/// Saves the settings, and what does not look at them all the time finds out.
fn settled(state: &'static State, before: &Config) -> Result<(), (u16, String)> {
    let (saved, now) = (save(state), state.config());
    if (before.check_updates, before.trial_versions) != (now.check_updates, now.trial_versions) {
        updates::check(state);
    }
    obs::adjust(state, false);
    #[cfg(windows)]
    crate::window::adjust();
    saved
}

fn save(state: &State) -> Result<(), (u16, String)> {
    state.save().map_err(|e| (500, format!("Applied, but it could not be saved: {e}")))
}

pub fn edit(state: &State, f: impl FnOnce(&mut Config)) -> Result<(), (u16, String)> {
    state.change_config(|c| {
        let mut c = c.clone();
        f(&mut c);
        Ok(c)
    })?;
    save(state)
}

fn own_voice(body: &[u8]) -> Result<OwnVoice, (u16, String)> {
    serde_json::from_slice(body).map(OwnVoice::normalize).map_err(|e| (400, format!("Invalid data: {e}")))
}

/// Type of an uploaded file. None if the name is not one of those `safe_name` makes, so no path can leave the
/// folder.
fn type_of(name: &str) -> Option<&'static str> {
    let (base, extension) = name.rsplit_once('.')?;
    let clean = !base.is_empty() && base.len() <= 60 && base.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'-');
    FILE_TYPES.iter().find(|(e, _)| clean && *e == extension).map(|(_, t)| *t)
}

/// "my%20Sound (1).WAV" -> "a-my-20sound-1.wav". The prefix avoids Windows reserved names.
fn safe_name(name: &str) -> Option<String> {
    let name = name.to_ascii_lowercase();
    let (base, extension) = name.rsplit_once('.')?;
    let words: Vec<_> = base.split(|c: char| !c.is_ascii_alphanumeric()).filter(|p| !p.is_empty()).collect();
    let mut safe = format!("a-{}", words.join("-"));
    safe.truncate(60);
    let safe = format!("{safe}.{extension}");
    type_of(&safe).map(|_| safe)
}

/// Of "鼓.wav" and "笑.wav" nothing is left, and the second one would replace the first: what they have inside names them.
fn file_name(name: &str, data: &[u8]) -> Option<String> {
    let safe = safe_name(name)?;
    Some(match safe.strip_prefix("a-.") {
        Some(extension) => format!("a-{:08x}.{extension}", u32::from_be_bytes(*Sha256::digest(data).first_chunk().unwrap())),
        None => safe,
    })
}

fn list_files() -> Vec<String> {
    let names = fs::read_dir(paths::files()).into_iter().flatten().flatten().filter_map(|e| e.file_name().into_string().ok());
    let mut names: Vec<_> = names.filter(|n| type_of(n).is_some()).collect();
    names.sort();
    names
}

fn as_json(v: Value) -> Response {
    (200, "application/json", v.to_string().into_bytes())
}

fn error(code: u16, text: &str) -> Response {
    (code, "text/plain; charset=utf-8", text.as_bytes().to_vec())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::config::Config;
    use std::io::Read;

    fn test_state() -> State {
        State::new(Config::default(), std::sync::mpsc::sync_channel(1).0)
    }

    fn request(method: &str, path: &str, host: &str, from_panel: bool, local: bool) -> u16 {
        let p = Request { method: method.into(), path: path.into(), host: host.into(), from_panel, local, ..Default::default() };
        let state = Box::leak(Box::new(test_state()));
        respond(&p, permission(&p, state), false, state).0
    }

    #[test]
    fn the_help_has_its_pictures() {
        let page = include_str!("web/help.html");
        let asked: std::collections::BTreeSet<_> = page.split("<img src=\"").skip(1).map(|x| x.split('"').next().unwrap()).collect();
        assert!(asked.len() > 50);
        for path in &asked {
            assert!(help_picture(path).is_some_and(|x| x.starts_with(b"RIFF")), "{path}: run tests/help-pictures.js and add it to help_picture");
        }
        // Nor does the program carry one that nobody sees.
        let kept =
            ["src/web/help", "src/web/help/es"].iter().flat_map(|d| std::fs::read_dir(d).unwrap()).filter(|x| x.as_ref().unwrap().path().is_file()).count();
        assert_eq!(kept, asked.len());
        assert!(help_picture("/help/../panel.webp").is_none());
    }

    #[test]
    fn nobody_behind_a_proxy_is_local() {
        let state: &'static State = Box::leak(Box::new(test_state()));
        let request = |extra: &str| over_network(state, format!("GET /config HTTP/1.1\r\nHost: 127.0.0.1:8765\r\n{extra}\r\n").as_bytes(), "\r\n\r\n");
        assert!(request("").starts_with("HTTP/1.1 200"));
        for extra in ["X-Forwarded-For: 203.0.113.9\r\n", "Forwarded: for=203.0.113.9\r\n", "X-Real-IP: 203.0.113.9\r\n"] {
            assert!(request(extra).starts_with("HTTP/1.1 403"), "{extra}");
        }
    }

    #[test]
    fn nobody_on_the_network_makes_up_who_they_are() {
        let [here, near, claimed] = ["127.0.0.1", "192.168.1.9", "203.0.113.9"].map(|i| i.parse::<IpAddr>().unwrap());
        assert_eq!(on_behalf_of(here, Some(claimed), false), claimed);
        assert_eq!(on_behalf_of(near, Some(claimed), false), near);
        assert_eq!(on_behalf_of(near, Some(claimed), true), claimed);
        assert_eq!(on_behalf_of(near, None, true), near);
    }

    #[test]
    fn with_a_password_nothing_is_trusted() {
        let mut state = test_state();
        state.access = Some(crate::access::for_tests());
        state.no_speakers = true;
        let state: &'static State = Box::leak(Box::new(state));
        let a = state.access.as_ref().unwrap();
        let request = |header: String| {
            let (mut p, _) = parse(&format!("{header}\r\nHost: 127.0.0.1:8765\r\nX-Panel: 1")).unwrap();
            // This is how the app sees someone coming through a proxy on the same computer.
            p.local = true;
            respond(&p, permission(&p, state), false, state)
        };
        let get = |path: &str| format!("GET {path} HTTP/1.1");
        assert!(String::from_utf8(request(get("/")).2).unwrap().contains("Password"));
        for path in ["/panel", "/config", "/obs", "/history", "/state?m=feed", "/state?m=feed&k=bad", "/files/a-x.png"] {
            assert_eq!(request(get(path)).0, 401, "{path}");
        }
        assert_eq!(request("POST /skip HTTP/1.1".into()).0, 401);

        let with_k = |path: &str| get(&format!("{path}?m=feed&k={}", a.for_overlays()));
        assert_eq!((request(with_k("/state")).0, request(with_k("/config")).0), (200, 403));
        assert_eq!((request(with_k("/obs")).0, request(with_k("/obs-stream").replace("GET", "POST")).0), (403, 403));

        let session = a.login("contraseña", None).unwrap();
        assert_eq!(request(format!("{}\r\nCookie: otra=1; session={session}", get("/config"))).0, 200);
        assert_eq!(request(format!("{}\r\nCookie: session=mala", get("/config"))).0, 401);
        assert_eq!(request("POST /skip HTTP/1.1\r\nX-Password: contraseña".into()).0, 200);
        // From a server its internal network can't be reached, not even with the password.
        assert_eq!(request("POST /obs-connect HTTP/1.1\r\nX-Password: contraseña".into()).0, 403);
    }

    #[test]
    fn the_remote_control_needs_its_code() {
        let state: &'static State = Box::leak(Box::new(test_state()));
        let door = remote::door_for_tests(state);
        let request = |header: &str, body: &str| {
            let (mut p, _) = parse(&format!("{header}\r\nHost: 192.168.1.5:8766\r\nX-Panel: 1")).unwrap();
            (p.door, p.body) = (Some(door.clone()), body.into());
            let r = respond(&p, permission(&p, state), false, state);
            (r.0, String::from_utf8_lossy(&r.2).into_owned())
        };
        let get = |path: &str| request(&format!("GET {path} HTTP/1.1"), "");
        for path in ["/", "/mobile", "/remote"] {
            assert!(get(path).1.contains("data-remote"), "{path}");
        }
        // Not even with the key of the overlays, which end up in other programs.
        let k = door.access.for_overlays();
        for path in ["/panel", "/config", "/state?m=feed", &format!("/state?m=feed&k={k}"), "/remote-control"] {
            assert_eq!(get(path).0, 401, "{path}");
        }
        assert!(get("/remote.json").1.contains("cenzontle-live"));
        assert_eq!(request("POST /login HTTP/1.1", r#"{"password":"bad"}"#).0, 401);
        let with = |line: &str, body: &str| request(&format!("{line} HTTP/1.1\r\nCookie: session={}", door.access.session()), body);
        let config: Value = serde_json::from_str(&with("GET /config", "").1).unwrap();
        assert_eq!(
            (&config["remote"], &config["can_remote"], &config["can_quit"], &config["overlay_key"]),
            (&json!(true), &json!(false), &json!(false), &Value::Null)
        );
        assert_eq!(with("POST /skip", "").0, 200);
        // It uses the app, but does not decide who comes in, nor closes it.
        for path in ["/remote-on", "/remote-off", "/remote-code", "/quit"] {
            assert_eq!(with(&format!("POST {path}"), "").0, 403, "{path}");
        }
        assert_eq!(with("GET /remote-control", "").0, 404);
        // With another code there is another door, and this one no longer counts.
        assert!(state.remote.is_open(&door));
        remote::door_for_tests(state);
        assert!(!state.remote.is_open(&door));
    }

    #[test]
    fn other_sites_read_only_with_the_key() {
        let mut state = test_state();
        let request = |k: &str| parse(&format!("GET /events?k={k} HTTP/1.1\r\nOrigin: https://otra.com")).unwrap().0;
        assert_eq!(allow_origin(&request(""), &state), "");
        let a = crate::access::for_tests();
        let k = a.for_overlays();
        state.access = Some(a);
        assert_eq!(allow_origin(&request("bad"), &state), "");
        assert!(!allow_origin(&request(&k), &state).is_empty());
    }

    #[test]
    fn without_a_password_only_local_pages_read() {
        let state = test_state();
        let can = |path: &str, origin: &str, local| {
            let mut p = parse(&format!("GET {path} HTTP/1.1\r\nOrigin: {origin}")).unwrap().0;
            p.local = local;
            !allow_origin(&p, &state).is_empty()
        };
        assert!(can("/events", "http://localhost:8000", true) && can("/api", "http://127.0.0.1", true));
        // A file opened without a server looks the same as a frame from any site.
        for foreign in ["https://other.com", "http://localhost.other.com", "http://localhost.other.com:80", "null", ""] {
            assert!(!can("/events", foreign, true), "{foreign}");
        }
        assert!(!can("/config", "http://localhost:8000", true) && !can("/events", "http://localhost:8000", false));
    }

    /// As a program would do it: over the network, from start to end.
    fn over_network(state: &'static State, request: &[u8], until: &str) -> String {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let mut c = TcpStream::connect(listener.local_addr().unwrap()).unwrap();
        c.set_read_timeout(Some(Duration::from_secs(5))).unwrap();
        c.write_all(request).unwrap();
        handle(listener.accept().unwrap().0, state, None).unwrap();
        let (mut received, mut buf) = (String::new(), [0; 1024]);
        while !received.contains(until) {
            let n = c.read(&mut buf).unwrap();
            assert!(n > 0, "it closed without reaching {until}: {received}");
            received += &String::from_utf8_lossy(&buf[..n]); // the body can be a sound
        }
        received
    }

    #[test]
    fn events_over_the_network() {
        let state: &'static State = Box::leak(Box::new(test_state()));
        let r = over_network(state, b"GET /events HTTP/1.1\r\nHost: localhost\r\n\r\n", "}\n\n");
        assert!(r.starts_with("HTTP/1.1 200") && r.contains("\r\n\r\nretry: 2000\n\nid: 0\ndata: {"), "{r}");
        // The first one already left, but what happened since then was kept.
        state.simulate(Kind::Follow, "", false);
        let r = over_network(state, b"GET /events HTTP/1.1\r\nHost: localhost\r\nLast-Event-ID: 0\r\n\r\n", "connection");
        assert!(r.contains("id: 1\ndata: ") && r.contains("follow"), "{r}");
    }

    #[test]
    fn changing_the_links_ends_the_open_ones() {
        let mut state = test_state();
        state.access = Some(crate::access::for_tests());
        let state: &'static State = Box::leak(Box::new(state));
        let (_, _, events) = state.subscribe(None);
        state.drop_subscribers();
        state.simulate(Kind::Follow, "", false);
        assert_eq!(events.recv_timeout(Duration::ZERO), Err(RecvTimeoutError::Disconnected));
    }

    #[test]
    fn errors_people_understand() {
        let state: &'static State = Box::leak(Box::new(test_state()));
        let post = |path: &str, header: &str, body: &str, until: &str| {
            over_network(state, format!("POST {path} HTTP/1.1\r\nHost: localhost\r\n{header}Content-Length: {}\r\n\r\n{body}", body.len()).as_bytes(), until)
        };
        assert!(post("/say", "", r#"{"text":"hola"}"#, "is missing.").starts_with("HTTP/1.1 403"));
        assert!(post("/say", "", &"a".repeat(MAX_LOGIN_BODY + 1), "is missing.").starts_with("HTTP/1.1 413"));
        assert!(post("/say", "X-Panel: 1\r\n", r#"{"text":" "}"#, "The text is missing.").starts_with("HTTP/1.1 400"));
        let r = post("/say", "X-Panel: 1\r\n", r#"{"text":"hola"}"#, "}");
        assert!(r.starts_with("HTTP/1.1 200") && r.contains(r#""pending":1"#) && r.contains(r#""muted":false"#), "{r}");
        let pieces = b"POST /skip HTTP/1.1\r\nHost: localhost\r\nX-Panel: 1\r\nTransfer-Encoding: chunked\r\n\r\n8\r\n{\"n\":99}\r\n0\r\n\r\n";
        assert!(over_network(state, pieces, "not understood.").starts_with("HTTP/1.1 411"));
        assert!(over_network(state, b"DELETE /say HTTP/1.1\r\nHost: localhost\r\n\r\n", "POST.").starts_with("HTTP/1.1 405"));
        assert!(over_network(state, b"GET /api HTTP/1.1\r\nHost: localhost\r\n\r\n", "}").contains(r#""api":1"#));
    }

    #[test]
    fn accents_in_any_encoding() {
        for key in ["contraseña".as_bytes(), b"contrase\xf1a"] {
            let header = [b"GET / HTTP/1.1\r\nX-Password: ", key].concat();
            assert_eq!(parse(&to_text(&header)).unwrap().0.key, "contraseña");
        }
        let state: &'static State = Box::leak(Box::new(test_state()));
        let say = b"POST /say HTTP/1.1\r\nHost: localhost\r\nX-Panel: 1\r\nContent-Length: 16\r\n\r\n{\"text\":\"se\xf1or\"}";
        assert!(over_network(state, say, "}").starts_with("HTTP/1.1 200"));
        assert_eq!(state.queue.wait(Duration::ZERO).unwrap().0.text, "señor");
    }

    #[test]
    fn the_panel_is_local_only() {
        let l = "127.0.0.1:8765";
        assert_eq!(request("GET", "/", l, false, true), 200);
        assert_eq!(request("POST", "/skip", l, true, true), 200);
        assert_eq!(request("POST", "/skip", l, false, true), 403); // form from another website
        assert_eq!(request("GET", "/panel", "bad.com:8765", false, true), 401);
        assert_eq!(request("GET", "/state", "bad.com:8765", false, true), 401);
        assert_eq!(request("GET", "/state", "mi-pc.local:8765", false, false), 200);
        assert_eq!(request("GET", "/panel", l, false, false), 403);
        assert_eq!((request("POST", "/obs-stream", l, true, true), request("POST", "/obs-stream", l, false, true)), (409, 403));
        assert_eq!((request("GET", "/obs", l, false, false), request("POST", "/obs-connect", l, true, false)), (403, 403));
        // Putting another program in place, only whoever sits at the computer. 400: there is none newer.
        #[cfg(any(windows, target_os = "linux"))]
        assert_eq!(
            [(l, true, true), (l, false, true), (l, true, false), ("192.168.1.5:8765", true, false), ("bad.com", true, true)]
                .map(|(host, panel, local)| request("POST", "/update", host, panel, local)),
            [400, 403, 403, 403, 401]
        );
        // Overlays can be opened from another computer.
        assert_eq!(request("GET", "/overlay", "192.168.1.5:8765", false, false), 200);
        assert_eq!(request("GET", "/state", "192.168.1.5:8765", false, false), 200);
    }

    #[test]
    fn links_for_live_studio_only_let_overlays_in() {
        let state = test_state();
        let with = |host: &str| permission(&Request { host: host.into(), local: true, ..Default::default() }, &state);
        assert_eq!((with("127.0.0.1.nip.io:8765"), with("192.168.1.5.nip.io")), (Permission::View, Permission::View));
        for foreign in ["nip.io", "8.8.8.8.nip.io", "other.nip.io", "127.0.0.1.nip.io.other.com", "127.0.0.1.other.com"] {
            assert_eq!(with(foreign), Permission::Nothing, "{foreign}");
        }
    }

    #[test]
    fn block_and_undo() {
        let state: &'static State = Box::leak(Box::new(test_state()));
        let send = |path: &str, body: Value| {
            let p = Request { method: "POST".into(), path: path.into(), from_panel: true, body: body.to_string().into_bytes(), ..Default::default() };
            respond(&p, Permission::All, false, state).0
        };
        edit(state, |c| c.ignored_users = vec!["pepe".into(), "ana 🔥".into()]).unwrap();
        let ana = json!({"id": "7", "username": "ana.x", "nick": "Ana"});
        let with = |extra: Value| {
            let mut v = ana.clone();
            v.as_object_mut().unwrap().extend(extra.as_object().unwrap().clone());
            v
        };
        assert_eq!(send("/block", ana.clone()), 200);
        assert_eq!(state.config().ignored_users, ["pepe", "ana 🔥", "@ana.x id:7"]);
        assert_eq!(send("/block", with(json!({"remove": true}))), 200);
        assert_eq!(state.config().ignored_users, ["pepe", "ana 🔥"]);
        assert_eq!((send("/block", json!({"word": " Spam "})), send("/block", json!({}))), (200, 400));
        assert_eq!(state.config().blocked_words, ["spam"]);

        assert_eq!(send("/person-voice", with(json!({"voice": "robot", "speed": 99}))), 200);
        assert_eq!(send("/person-voice", with(json!({"speed": 1.5}))), 200);
        assert_eq!(state.config().person_voices, [OwnVoice { who: "@ana.x id:7".into(), speed: 1.5, ..Default::default() }]);
        assert_eq!(send("/person-voice", with(json!({"remove": true}))), 200);
        assert!(state.config().person_voices.is_empty());

        assert_eq!((send("/say", json!({"text": "hola", "voice": "robot"})), send("/say", json!({"text": "hola"}))), (200, 200));
        let voice = || state.queue.wait(Duration::ZERO).unwrap().0.voice.map(|v| v.voice);
        assert_eq!((voice(), voice()), (Some("robot".into()), None));
        assert_eq!((send("/skip", json!({"n": 1})), send("/skip", json!({}))), (200, 400));
    }

    #[test]
    fn parses_headers() {
        let (p, length) = parse("POST /config?x=1 HTTP/1.1\r\nHOST: localhost:1\r\nContent-Length: 5\r\nX-Panel: 1").unwrap();
        assert_eq!((p.path.as_str(), p.host.as_str(), p.from_panel, length), ("/config", "localhost:1", true, 5));
        assert_eq!((p.param("x"), p.param("y")), ("1", ""));
        assert!(parse("").is_none());
        assert!(parse("GET / HTTP/1.1\r\nContent-Length: -1").is_none());
    }

    #[test]
    fn overlay_audio_only_while_playing() {
        let state: &'static State = Box::leak(Box::new(test_state()));
        let request = |n: u64| over_network(state, format!("GET /audio/{n}.wav HTTP/1.1\r\nHost: localhost\r\n\r\n").as_bytes(), "\r\n\r\n");
        let wav = crate::audio::make_wav(&[1, 2], 8000);
        state.start_speaking("hola", std::sync::Arc::new(crate::audio::Audio::new(wav, 100, 1.0).unwrap()));
        let n = state.public("audio")["data"]["speech"]["n"].as_u64().unwrap();
        assert!(request(n).starts_with("HTTP/1.1 200") && request(n + 1).starts_with("HTTP/1.1 404"));
        state.stop_speaking();
        assert!(request(n).starts_with("HTTP/1.1 404"));
    }

    #[test]
    fn file_names() {
        assert_eq!(safe_name("mi%20Sonido (1).WAV").unwrap(), "a-mi-20sonido-1.wav");
        assert_eq!(safe_name("con.png").unwrap(), "a-con.png");
        // This is how the panel sends a name without Latin letters.
        let [drum, laugh] = [b"drum", b"haha"].map(|data| file_name("-.wav", data).unwrap());
        assert!(drum != laugh && type_of(&drum).is_some() && file_name("-.wav", b"drum").unwrap() == drum);
        assert_eq!((file_name("ding.wav", b"x").unwrap().as_str(), file_name("-.exe", b"x")), ("a-ding.wav", None));
        for bad in ["virus.exe", "drawing.svg", "sin-extension", "a.html"] {
            assert_eq!(safe_name(bad), None);
        }
        for bad in ["../config.json", "..%2fx.png", "a/b.png", "a\\b.png", ".png", "C:x.png"] {
            assert_eq!(type_of(bad), None);
        }
        let state: &'static State = Box::leak(Box::new(test_state()));
        assert!(over_network(state, b"GET /files/../config.json HTTP/1.1\r\nHost: localhost\r\n\r\n", "Not found.").starts_with("HTTP/1.1 404"));
    }
}

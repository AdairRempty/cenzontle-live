//! Spotify: signing in with the streamer's account (OAuth with PKCE, no secret) and only what is needed from
//! its API. Each streamer enters the identifier of their own Spotify app: the project brings no key.

use crate::network::Api;
use crate::{config, paths};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use sha2::{Digest, Sha256};

const SCOPES: &str = "user-read-currently-playing user-read-playback-state user-modify-playback-state";
/// How long the streamer is given to grant permission on Spotify's page.
const LOGIN_DEADLINE_MS: u64 = 10 * 60_000;
/// Without `Retry-After`: the usual wait, and the one for when the app's quota ran out.
const WAIT_S: u64 = 30;
const QUOTA_WAIT_S: u64 = 3600;

/// The two addresses of Spotify, or a simulated server if TTS_TEST_SPOTIFY=host:port is set.
fn base(real: &str) -> String {
    std::env::var("TTS_TEST_SPOTIFY").map_or_else(|_| format!("https://{real}"), |test| format!("http://{test}"))
}

/// Why it could not be done. What the streamer sees is in songs.js.
#[derive(Debug, PartialEq)]
pub enum Failure {
    /// The permission expired or was withdrawn: it has to connect again.
    Session,
    /// Spotify is not open anywhere.
    NoDevice,
    Premium,
    /// The account is not among those allowed in their Spotify app.
    NoPermission,
    /// Too many requests: do not ask again for this many seconds.
    RateLimit(u64),
    Network,
}

/// Permanent permission. It is the only thing saved to disk, and only this user can read it.
#[derive(Serialize, Deserialize, Clone)]
pub struct Session {
    /// The Spotify app that asked for it: it does not work with another one.
    pub id: String,
    renew: String,
    /// One-hour permission.
    #[serde(skip)]
    access: String,
}

impl Session {
    fn path() -> std::path::PathBuf {
        paths::config().join("spotify.json")
    }

    pub fn read(id: &str) -> Option<Self> {
        let s: Session = serde_json::from_slice(&std::fs::read(Self::path()).ok()?).ok()?;
        (s.id == id).then_some(s)
    }

    pub fn save(&self) -> std::io::Result<()> {
        config::write(&Self::path(), &serde_json::to_vec(self)?)
    }

    pub fn same_permission(&self, other: &Session) -> bool {
        self.renew == other.renew
    }

    pub fn delete() {
        _ = std::fs::remove_file(Self::path());
    }
}

/// A permission that was asked for and the browser has not answered yet.
pub struct LoginAttempt {
    id: String,
    /// It comes back as is in the response: without it, any website could connect another account.
    state: String,
    verifier: String,
    callback: String,
    expires: u64,
}

impl LoginAttempt {
    pub fn new(id: &str, callback: String, now: u64) -> Result<Self, String> {
        Ok(LoginAttempt { id: id.into(), state: random()?, verifier: random()?, callback, expires: now + LOGIN_DEADLINE_MS })
    }

    /// The Spotify page where the streamer grants permission.
    pub fn address(&self) -> String {
        let data = [
            ("response_type", "code"),
            ("client_id", &self.id),
            ("scope", SCOPES),
            ("code_challenge_method", "S256"),
            ("code_challenge", &challenge(&self.verifier)),
            ("state", &self.state),
            ("redirect_uri", &self.callback),
        ];
        let data: Vec<_> = data.iter().map(|(k, v)| format!("{k}={}", encode(v))).collect();
        format!("{}/authorize?{}", base("accounts.spotify.com"), data.join("&"))
    }

    pub fn matches_state(&self, state: &str, now: u64) -> bool {
        // Comparing digests keeps the timing from revealing how much was right.
        now < self.expires && Sha256::digest(state) == Sha256::digest(&self.state)
    }
}

/// Where the browser comes back to, exactly as it has to be registered in Spotify: `http://127.0.0.1` on the
/// same computer (`localhost` is not accepted) and HTTPS everywhere else. None if it is not possible.
pub fn callback(host: &str, https: bool) -> Option<String> {
    let (name, port) = host.split_once(':').unwrap_or((host, if https { "443" } else { "80" }));
    if port.parse::<u16>().is_err() || name.is_empty() || !name.bytes().all(|b| b.is_ascii_alphanumeric() || b".-".contains(&b)) {
        return None;
    }
    if https { Some(format!("https://{host}/spotify")) } else { ["127.0.0.1", "localhost"].contains(&name).then(|| format!("http://127.0.0.1:{port}/spotify")) }
}

/// 32 random bytes: 43 letters, the minimum PKCE allows.
fn random() -> Result<String, String> {
    let mut b = [0u8; 32];
    getrandom::fill(&mut b).map_err(|e| e.to_string())?;
    Ok(base64_url(&b))
}

fn challenge(verifier: &str) -> String {
    base64_url(&Sha256::digest(verifier))
}

fn base64_url(data: &[u8]) -> String {
    const ALPHABET: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789-_";
    let chunk = |t: &[u8]| {
        let n = t.iter().fold(0u32, |n, b| n << 8 | u32::from(*b)) << (8 * (3 - t.len()));
        (0..=t.len()).map(move |i| ALPHABET[(n >> (18 - 6 * i) & 63) as usize] as char).collect::<String>()
    };
    data.chunks(3).map(chunk).collect()
}

fn encode(text: &str) -> String {
    text.bytes().map(|b| if b.is_ascii_alphanumeric() || b"-_.~".contains(&b) { char::from(b).to_string() } else { format!("%{b:02X}") }).collect()
}

/// The opposite, for what arrives in the address.
pub fn decode(text: &str) -> String {
    let b = text.as_bytes();
    let (mut output, mut i) = (vec![], 0);
    while i < b.len() {
        let hex_byte = b.get(i + 1..i + 3).and_then(|h| u8::from_str_radix(std::str::from_utf8(h).ok()?, 16).ok());
        match (b[i], hex_byte) {
            (b'%', Some(n)) => {
                output.push(n);
                i += 2;
            }
            (b'+', _) => output.push(b' '),
            (c, _) => output.push(c),
        }
        i += 1;
    }
    String::from_utf8_lossy(&output).into()
}

/// A song's identifier if the text is a Spotify link to it.
pub fn from_link(text: &str) -> Option<String> {
    let rest = if let Some(r) = text.strip_prefix("spotify:track:") {
        r
    } else {
        let without_scheme = text.strip_prefix("https://").or_else(|| text.strip_prefix("http://")).unwrap_or(text);
        let path = without_scheme.strip_prefix("open.spotify.com/")?;
        // Depending on the country, "intl-es/" goes first.
        let path = if path.starts_with("intl-") { path.split_once('/')?.1 } else { path };
        path.strip_prefix("track/")?
    };
    let id = rest.split(['?', '/', '#']).next()?;
    (id.len() == 22 && id.bytes().all(|b| b.is_ascii_alphanumeric())).then(|| id.into())
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Song {
    pub id: String,
    /// The same one with another country's identifier: Spotify swaps them when playing.
    pub other_id: String,
    pub title: String,
    pub artist: String,
    pub cover: String,
    pub length_ms: u64,
    pub explicit: bool,
}

pub struct Playback {
    pub song: Song,
    pub position_ms: u64,
    /// false = paused.
    pub playing: bool,
}

#[derive(Deserialize, Default)]
#[serde(default)]
struct Track {
    id: Option<String>,
    name: String,
    duration_ms: u64,
    explicit: bool,
    artists: Vec<Artist>,
    album: Album,
    linked_from: Option<Linked>,
}

#[derive(Deserialize)]
struct Artist {
    name: String,
}

#[derive(Deserialize, Default)]
#[serde(default)]
struct Album {
    images: Vec<Image>,
}

#[derive(Deserialize)]
struct Image {
    url: String,
    width: Option<u32>,
}

#[derive(Deserialize)]
struct Linked {
    id: String,
}

impl From<Track> for Song {
    fn from(p: Track) -> Self {
        // They come from largest to smallest: the smallest one that looks good.
        let cover = p.album.images.iter().rfind(|i| i.width.is_none_or(|w| w >= 200)).map(|i| i.url.clone());
        Song {
            id: p.id.unwrap_or_default(),
            other_id: p.linked_from.map(|l| l.id).unwrap_or_default(),
            title: p.name,
            artist: p.artists.into_iter().map(|a| a.name).collect::<Vec<_>>().join(", "),
            cover: cover.filter(|u| u.starts_with("https://")).unwrap_or_default(),
            length_ms: p.duration_ms,
            explicit: p.explicit,
        }
    }
}

/// Talks to Spotify on behalf of the streamer. `session` changes by itself: it has to be saved again.
pub struct Client {
    network: Api,
    pub session: Session,
}

impl Client {
    pub fn new(session: Session) -> Self {
        Client { network: Api::new(), session }
    }

    /// Exchanges the code the browser brought for the permanent permission.
    pub fn login(e: &LoginAttempt, code: &str) -> Result<Self, Failure> {
        let mut c = Client::new(Session { id: e.id.clone(), renew: String::new(), access: String::new() });
        c.request_token(&[
            ("grant_type", "authorization_code"),
            ("code", code),
            ("redirect_uri", &e.callback),
            ("client_id", &e.id),
            ("code_verifier", &e.verifier),
        ])?;
        Ok(c)
    }

    fn renew(&mut self) -> Result<(), Failure> {
        let s = self.session.clone();
        self.request_token(&[("grant_type", "refresh_token"), ("refresh_token", &s.renew), ("client_id", &s.id)])
    }

    fn request_token(&mut self, data: &[(&str, &str)]) -> Result<(), Failure> {
        #[derive(Deserialize)]
        struct Permission {
            access_token: String,
            /// If it comes, the previous one stops working.
            refresh_token: Option<String>,
        }
        let r = self.network.request(&format!("{}/api/token", base("accounts.spotify.com")), "", Some(data)).map_err(|_| Failure::Network)?;
        match r.state {
            200 => {
                let p: Permission = serde_json::from_slice(&r.body).map_err(|_| Failure::Network)?;
                self.session.access = p.access_token;
                if let Some(new) = p.refresh_token {
                    self.session.renew = new;
                }
                Ok(())
            }
            400 | 401 => Err(Failure::Session),
            _ => Err(failure(r.state, r.wait, &r.body)),
        }
    }

    /// None: does not exist (404).
    fn request(&mut self, path: &str, send: bool) -> Result<Option<Vec<u8>>, Failure> {
        let url = format!("{}/v1{path}", base("api.spotify.com"));
        let mut renewed = false;
        loop {
            if self.session.access.is_empty() {
                self.renew()?;
                renewed = true;
            }
            let r = self.network.request(&url, &self.session.access, send.then_some(&[])).map_err(|_| Failure::Network)?;
            match r.state {
                200..=299 => return Ok(Some(r.body)),
                // Each permission lasts one hour.
                401 if !renewed => self.session.access.clear(),
                400 | 404 if !path.starts_with("/me/") => return Ok(None),
                _ => return Err(failure(r.state, r.wait, &r.body)),
            }
        }
    }

    pub fn search(&mut self, text: &str) -> Result<Vec<Song>, Failure> {
        #[derive(Deserialize)]
        struct Found {
            tracks: Page,
        }
        #[derive(Deserialize)]
        struct Page {
            items: Vec<Track>,
        }
        let r = self.request(&format!("/search?type=track&limit=5&q={}", encode(text)), false)?.unwrap_or_default();
        let r = serde_json::from_slice::<Found>(&r).map_or(vec![], |h| h.tracks.items);
        Ok(r.into_iter().map(Song::from).filter(|c| !c.id.is_empty()).collect())
    }

    pub fn song(&mut self, id: &str) -> Result<Vec<Song>, Failure> {
        let r = self.request(&format!("/tracks/{id}"), false)?;
        let track = r.and_then(|r| serde_json::from_slice::<Track>(&r).ok()).map(Song::from);
        Ok(track.into_iter().filter(|c| !c.id.is_empty()).collect())
    }

    pub fn enqueue(&mut self, id: &str) -> Result<(), Failure> {
        self.request(&format!("/me/player/queue?uri=spotify%3Atrack%3A{id}"), true).map(|_| ())
    }

    pub fn skip(&mut self) -> Result<(), Failure> {
        self.request("/me/player/next", true).map(|_| ())
    }

    /// None if nothing is playing, or if it is a podcast or an ad.
    pub fn playback(&mut self) -> Result<Option<Playback>, Failure> {
        #[derive(Deserialize)]
        struct NowPlaying {
            is_playing: bool,
            progress_ms: Option<u64>,
            item: Option<Track>,
        }
        // With nothing playing it answers 204, without a body.
        let r = self.request("/me/player/currently-playing", false)?.unwrap_or_default();
        let Ok(a) = serde_json::from_slice::<NowPlaying>(&r) else { return Ok(None) };
        let song = a.item.map(Song::from).filter(|c| !c.title.is_empty());
        Ok(song.map(|song| Playback { song, position_ms: a.progress_ms.unwrap_or(0), playing: a.is_playing }))
    }

    /// Is it still pending in their queue, or has it just started?
    pub fn in_queue(&mut self, song: &Song) -> Result<bool, Failure> {
        #[derive(Deserialize)]
        struct Queue {
            currently_playing: Option<Track>,
            queue: Vec<Track>,
        }
        let r = self.request("/me/player/queue", false)?.unwrap_or_default();
        let queue = serde_json::from_slice::<Queue>(&r).map_or(vec![], |c| c.currently_playing.into_iter().chain(c.queue).collect());
        Ok(queue.into_iter().map(Song::from).any(|c| c.is(song)))
    }
}

impl Song {
    pub fn is(&self, other: &Song) -> bool {
        let same_id = |a: &str, b: &str| !a.is_empty() && a == b;
        same_id(&self.id, &other.id)
            || same_id(&self.other_id, &other.id)
            || same_id(&self.id, &other.other_id)
            || self.title == other.title && self.artist == other.artist
    }
}

fn failure(state: u16, wait: Option<u64>, body: &[u8]) -> Failure {
    let v: Value = serde_json::from_slice(body).unwrap_or_default();
    let from = |field: &str| v["error"][field].as_str().unwrap_or_default().to_string();
    let (reason, message) = (from("reason"), from("message").to_lowercase());
    match state {
        401 => Failure::Session,
        403 if reason == "PREMIUM_REQUIRED" || message.contains("premium") => Failure::Premium,
        // A command that is not possible now: for example, skipping during an ad.
        403 if message.contains("restriction") => Failure::Network,
        403 => Failure::NoPermission,
        404 => Failure::NoDevice,
        // The reason only comes when the quota ran out: it is not fixed in a few seconds.
        429 => Failure::RateLimit(wait.unwrap_or(if reason.is_empty() { WAIT_S } else { QUOTA_WAIT_S }).max(1)),
        _ => Failure::Network,
    }
}

#[cfg(test)]
pub fn test_session(id: &str) -> Session {
    Session { id: id.into(), renew: "r".into(), access: "a".into() }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The examples in appendix B of RFC 7636.
    #[test]
    fn pkce() {
        let bytes =
            [116, 24, 223, 180, 151, 153, 224, 37, 79, 250, 96, 125, 216, 173, 187, 186, 22, 212, 37, 77, 105, 214, 191, 240, 91, 88, 5, 88, 83, 132, 141, 121];
        let verifier = base64_url(&bytes);
        assert_eq!(verifier, "dBjftJeZ4CVP-mB92K27uhbUJU1p1r_wW1gFWFOEjXk");
        assert_eq!(challenge(&verifier), "E9Melhoa2OwvFrEMTJguCHaoeK1t8URWbuGJSstw-cM");
        assert_eq!((base64_url(b"a"), base64_url(b"ab"), base64_url(b"")), ("YQ".into(), "YWI".into(), String::new()));
        let (a, b) = (random().unwrap(), random().unwrap());
        assert!(a.len() == 43 && a != b);
    }

    #[test]
    fn only_whoever_brings_the_state_gets_in() {
        let e = LoginAttempt::new("app", "http://127.0.0.1:8765/spotify".into(), 1000).unwrap();
        assert!(e.matches_state(&e.state, 2000));
        assert!(!e.matches_state("", 2000) && !e.matches_state("other", 2000));
        assert!(!e.matches_state(&e.state, 1000 + LOGIN_DEADLINE_MS));
        let d = e.address();
        assert!(d.starts_with("https://accounts.spotify.com/authorize?response_type=code&client_id=app&"));
        assert!(d.contains("&redirect_uri=http%3A%2F%2F127.0.0.1%3A8765%2Fspotify"));
        assert!(!d.contains(&e.verifier), "the verifier does not leave the app");
    }

    #[test]
    fn callback_address() {
        let v = |host, https| callback(host, https).unwrap_or_default();
        assert_eq!(v("127.0.0.1:8765", false), "http://127.0.0.1:8765/spotify");
        assert_eq!(v("localhost:8765", false), "http://127.0.0.1:8765/spotify");
        assert_eq!(v("tts.example.com", true), "https://tts.example.com/spotify");
        assert_eq!(v("tts.example.com:8443", true), "https://tts.example.com:8443/spotify");
        for (host, https) in
            [("tts.example.com", false), ("192.168.1.5:8765", false), ("", true), ("a b", true), ("x/y", true), ("x:y", true), ("[::1]:80", false)]
        {
            assert_eq!(callback(host, https), None, "{host}");
        }
    }

    #[test]
    fn links() {
        let id = "4uLU6hMCjMI75M1A2tKUQC";
        for good in [
            format!("https://open.spotify.com/track/{id}"),
            format!("https://open.spotify.com/track/{id}?si=abc123"),
            format!("https://open.spotify.com/intl-es/track/{id}?si=1&x=2"),
            format!("open.spotify.com/track/{id}/"),
            format!("spotify:track:{id}"),
        ] {
            assert_eq!(from_link(&good).as_deref(), Some(id), "{good}");
        }
        for bad in [
            "hola".into(),
            format!("https://open.spotify.com/album/{id}"),
            format!("https://bad.com/track/{id}"),
            format!("https://malo.com/https://open.spotify.com/track/{id}"),
            format!("https://open.spotify.com.malo.com/track/{id}"),
            "spotify:track:../../me/player/next".into(),
            format!("spotify:track:{id}x"),
            "https://open.spotify.com/track/4uLU6hMCjMI75M1A2tKUQ%".into(),
        ] {
            assert_eq!(from_link(&bad), None, "{bad}");
        }
    }

    #[test]
    fn encodes_what_anyone_types() {
        assert_eq!(encode("a&b=c ñ/?#"), "a%26b%3Dc%20%C3%B1%2F%3F%23");
        for t in ["a&b=c ñ/?#%", "100%", ""] {
            assert_eq!(decode(&encode(t)), t);
        }
        assert_eq!(decode("a+b%2Bc%zz%2"), "a b+c%zz%2");
    }

    #[test]
    fn understands_failures() {
        let f = |state, wait, reason: &str| failure(state, wait, format!(r#"{{"error":{{"status":{state},"message":"","reason":"{reason}"}}}}"#).as_bytes());
        assert_eq!(f(404, None, "NO_ACTIVE_DEVICE"), Failure::NoDevice);
        assert_eq!(f(403, None, "PREMIUM_REQUIRED"), Failure::Premium);
        assert_eq!(f(403, None, ""), Failure::NoPermission);
        assert_eq!(
            (f(429, Some(7), ""), f(429, None, ""), f(429, None, "QUOTA_EXCEEDED")),
            (Failure::RateLimit(7), Failure::RateLimit(WAIT_S), Failure::RateLimit(QUOTA_WAIT_S))
        );
        assert_eq!(failure(502, None, b"<html>"), Failure::Network);
    }

    #[test]
    fn reads_a_song() {
        let json = r#"{"id":"x","name":"Tema","duration_ms":1000,"explicit":true,"artists":[{"name":"A"},{"name":"B"}],"linked_from":{"id":"y"},
            "album":{"images":[{"url":"https://i/640","width":640},{"url":"https://i/300","width":300},{"url":"https://i/64","width":64}]},"available_markets":["MX"]}"#;
        let c = Song::from(serde_json::from_str::<Track>(json).unwrap());
        assert_eq!((c.title.as_str(), c.artist.as_str(), c.cover.as_str(), c.explicit), ("Tema", "A, B", "https://i/300", true));
        assert!(c.is(&Song { id: "y".into(), ..Default::default() }) && !c.is(&Song::default()));
    }
}

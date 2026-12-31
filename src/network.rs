//! HTTP and WebSocket with the TLS the system already ships (Schannel on Windows, OpenSSL on Linux). Everything
//! blocks on purpose: with a single connection an async runtime only adds RAM.

use native_tls::{TlsConnector, TlsStream};
use std::cell::Cell;
use std::io::{self, ErrorKind, Read, Write};
use std::net::{SocketAddr, TcpStream, ToSocketAddrs};
use std::time::Duration;
use tungstenite::protocol::WebSocketConfig;
use tungstenite::{Error, HandshakeError, Message, WebSocket, client::IntoClientRequest};
use ureq::config::Config;
use ureq::http::Uri;
use ureq::tls::{RootCerts, TlsConfig, TlsProvider};
use ureq::unversioned::resolver::{DefaultResolver, ResolvedSocketAddrs, Resolver};
use ureq::unversioned::transport::{DefaultConnector, NextTimeout};

const NETWORK_TIMEOUT: Duration = Duration::from_secs(10);
/// How often `Socket::receive` stops waiting for data so something else can be done.
const READ_WAIT: Duration = Duration::from_secs(1);
/// Cap of a page, once decompressed. YouTube's take 1 or 2 MB.
const MAX_PAGE: u64 = 8 * 1024 * 1024;

#[derive(Clone)]
pub struct Server {
    pub host: String,
    pub port: u16,
    pub safe: bool,
}

impl Server {
    /// From "host:port", unencrypted: a program on this computer or on the home network.
    pub fn from(address: &str, port: u16) -> Result<Self, String> {
        let (host, port) = address.rsplit_once(':').map_or((address, Ok(port)), |(h, p)| (h, p.parse()));
        let port = port.map_err(|_| format!("the address “{address}” is not valid"))?;
        Ok(Server { host: host.into(), port, safe: false })
    }

    pub fn url(&self, scheme: &str, path: &str) -> String {
        let s = if self.safe { "s" } else { "" };
        let port = if self.safe && self.port == 443 { String::new() } else { format!(":{}", self.port) };
        format!("{scheme}{s}://{}{port}{path}", self.host)
    }
}

/// Reads what arrives before `how_long`; if nothing does, `WouldBlock` or `TimedOut`.
///
/// On Windows it first asks whether there is something to read. A read with a deadline can lose there what arrives just as
/// it ends: the system answers "still in progress" (997), and those bytes never come.
pub fn read(mut c: &TcpStream, buf: &mut [u8], how_long: Duration) -> io::Result<usize> {
    #[cfg(windows)]
    {
        use std::os::windows::io::AsRawSocket;
        use windows::Win32::Networking::WinSock::{POLLRDNORM, SOCKET, WSAPOLLFD, WSAPoll};
        let mut asked = WSAPOLLFD { fd: SOCKET(c.as_raw_socket() as _), events: POLLRDNORM, revents: Default::default() };
        let milliseconds = i32::try_from(how_long.as_micros().div_ceil(1000)).unwrap_or(i32::MAX);
        // SAFETY: a single one, which lives until it returns, of a connection that is still open.
        match unsafe { WSAPoll(&mut asked, 1, milliseconds) } {
            0 => return Err(ErrorKind::TimedOut.into()),
            // Closed or broken also counts as something to read, and reading tells which.
            n if n > 0 => {}
            _ => return Err(io::Error::last_os_error()),
        }
    }
    #[cfg(not(windows))]
    c.set_read_timeout(Some(how_long))?;
    c.read(buf)
}

/// A file that exists and holds no certificate.
pub const NO_CERTIFICATES: &str = "/dev/null";

/// OpenSSL loads the system's hundred-plus authorities on every connection (1 MB and 30 ms) and keeps them
/// while it lasts. Almost every Linux also has them in an indexed folder, from which it takes just the one it
/// needs if it cannot find the file with all of them. Must be called before spawning any thread.
pub fn load_only_the_needed_certificate() {
    // This is how each one is named in the index: "5ed36f99.0".
    let from_index = |n: &[u8]| n.len() == 10 && n.ends_with(b".0") && n[..8].iter().all(u8::is_ascii_hexdigit);
    let folder = std::fs::read_dir("/etc/ssl/certs").into_iter().flatten().flatten();
    let chosen = ["SSL_CERT_FILE", "SSL_CERT_DIR"].iter().any(|v| std::env::var_os(v).is_some());
    if !chosen && folder.filter(|e| from_index(e.file_name().as_encoded_bytes())).count() > 50 {
        // SAFETY: there are no other threads yet.
        unsafe { std::env::set_var("SSL_CERT_FILE", NO_CERTIFICATES) };
    }
}

/// Many home networks announce IPv6 and then lose everything that goes through it. Browsers try both at once; here,
/// IPv4 goes first.
fn ipv4_first(addresses: &mut [SocketAddr]) {
    addresses.sort_by_key(|a| a.is_ipv6());
}

#[derive(Debug)]
struct Ipv4First(DefaultResolver);

impl Resolver for Ipv4First {
    fn resolve(&self, uri: &Uri, config: &Config, timeout: NextTimeout) -> Result<ResolvedSocketAddrs, ureq::Error> {
        let mut addresses = self.0.resolve(uri, config, timeout)?;
        ipv4_first(&mut addresses);
        Ok(addresses)
    }
}

fn agent(config: Config) -> ureq::Agent {
    ureq::Agent::with_parts(config, DefaultConnector::default(), Ipv4First(DefaultResolver::default()))
}

fn tls() -> TlsConfig {
    TlsConfig::builder().provider(TlsProvider::NativeTls).root_certs(RootCerts::PlatformVerifier).build()
}

pub fn post_json(url: &str, json: &serde_json::Value) -> Result<(), String> {
    let agent = agent(ureq::Agent::config_builder().tls_config(tls()).timeout_global(Some(NETWORK_TIMEOUT)).max_redirects(0).build());
    let r = agent.post(url).header("Content-Type", "application/json").send(json.to_string().as_bytes());
    r.map(|_| ()).map_err(|e| e.to_string())
}

/// `goes_on(received)` is called with each chunk: if it says no, it ends there, with an error.
pub fn download(url: &str, destination: &mut impl Write, mut goes_on: impl FnMut(u64) -> bool) -> Result<(), String> {
    // A slow connection can take minutes, but one that went silent can't block forever.
    let agent = agent(
        ureq::Agent::config_builder()
            .tls_config(tls())
            .timeout_connect(Some(NETWORK_TIMEOUT))
            .timeout_recv_response(Some(Duration::from_secs(30)))
            .timeout_recv_body(Some(Duration::from_secs(60 * 60)))
            .build(),
    );
    // A bad moment of the network should not make anyone start again by hand.
    let mut attempt = agent.get(url).call();
    for wait in [1, 3] {
        if !matches!(attempt, Err(ureq::Error::Timeout(_) | ureq::Error::Io(_) | ureq::Error::ConnectionFailed | ureq::Error::HostNotFound)) {
            break;
        }
        std::thread::sleep(Duration::from_secs(wait));
        attempt = agent.get(url).call();
    }
    let r = attempt.map_err(|e| match e {
        ureq::Error::Timeout(_) | ureq::Error::Io(_) | ureq::Error::ConnectionFailed | ureq::Error::HostNotFound => {
            let host = url.split('/').nth(2).unwrap_or_default();
            format!("Could not reach {host}. Check your connection, or whether an antivirus or your network blocks it.")
        }
        ureq::Error::StatusCode(429) => "too many downloads at once from your network. Try again in a few minutes.".into(),
        e => e.to_string(),
    })?;
    let mut body = r.into_body().into_reader();
    let mut buf = vec![0u8; 64 * 1024];
    let mut received = 0;
    loop {
        match body.read(&mut buf).map_err(|e| e.to_string())? {
            0 => return Ok(()),
            n => {
                destination.write_all(&buf[..n]).map_err(|e| e.to_string())?;
                received += n as u64;
                if !goes_on(received) {
                    return Err("cancelled".into());
                }
            }
        }
    }
}

/// A web API: it keeps the connection, so asking often does not repeat the TLS handshake.
pub struct Api(ureq::Agent);

pub struct Reply {
    pub state: u16,
    /// Seconds it asks to wait before asking again.
    pub wait: Option<u64>,
    pub body: Vec<u8>,
}

impl Reply {
    fn read(mut r: ureq::http::Response<ureq::Body>) -> Result<Self, String> {
        let wait = r.headers().get("retry-after").and_then(|v| v.to_str().ok()).and_then(|v| v.trim().parse().ok());
        let body = r.body_mut().with_config().limit(1024 * 1024).read_to_vec().map_err(|e| e.to_string())?;
        Ok(Reply { state: r.status().as_u16(), wait, body })
    }
}

impl Api {
    pub fn new() -> Self {
        let config = ureq::Agent::config_builder()
            .tls_config(tls())
            .timeout_global(Some(NETWORK_TIMEOUT))
            .http_status_as_error(false)
            .max_redirects(0) // the authorisation must not end up on another site
            .max_redirects_will_error(false);
        Api(agent(config.build()))
    }

    /// With `form`, even if it is empty, it is a POST. `access`: "" = no authorisation.
    pub fn request(&self, url: &str, access: &str, form: Option<&[(&str, &str)]>) -> Result<Reply, String> {
        let bearer = (!access.is_empty()).then(|| format!("Bearer {access}"));
        let r = if let Some(f) = form {
            let p = self.0.post(url);
            let p = if let Some(b) = bearer { p.header("Authorization", b) } else { p };
            if f.is_empty() { p.send_empty() } else { p.send_form(f.iter().copied()) }
        } else {
            let p = self.0.get(url);
            if let Some(b) = bearer { p.header("Authorization", b) } else { p }.call()
        };
        Reply::read(r.map_err(|e| e.to_string())?)
    }

    /// A public page or, with `json`, what that page asks for. Also returns where it sends to, without going there.
    pub fn visit(&self, url: &str, user_agent: &str, json: Option<&serde_json::Value>) -> Result<(Reply, Option<String>), String> {
        let r = if let Some(json) = json {
            let p = self.0.post(url).header("User-Agent", user_agent).header("Accept-Encoding", "gzip");
            p.header("Content-Type", "application/json").send(json.to_string().as_bytes())
        } else {
            self.0.get(url).header("User-Agent", user_agent).header("Accept-Encoding", "gzip").call()
        };
        let mut r = r.map_err(|e| e.to_string())?;
        let header = |name| r.headers().get(name).and_then(|v| v.to_str().ok()).map(|v| v.trim().to_string());
        let (wait, to, compressed) =
            (header("retry-after").and_then(|v| v.parse().ok()), header("location"), header("content-encoding").is_some_and(|e| e == "gzip"));
        let mut body = vec![];
        let reader = r.body_mut().with_config().limit(MAX_PAGE).reader();
        let read =
            if compressed { flate2::read::GzDecoder::new(reader).take(MAX_PAGE).read_to_end(&mut body) } else { reader.take(MAX_PAGE).read_to_end(&mut body) };
        read.map_err(|e| e.to_string())?;
        Ok((Reply { state: r.status().as_u16(), wait, body }, to))
    }
}

pub struct Response {
    pub state: u16,
    pub cookies: Vec<String>,
    pub body: Vec<u8>,
}

pub fn get(server: &Server, path: &str, user_agent: &str) -> Result<Response, String> {
    let agent = agent(
        ureq::Agent::config_builder()
            .tls_config(tls())
            .user_agent(user_agent)
            .timeout_global(Some(NETWORK_TIMEOUT))
            .http_status_as_error(false)
            .max_redirects(0) // the cookie comes in the first response
            .max_redirects_will_error(false)
            .build(),
    );
    let mut r = agent.get(server.url("http", path)).header("Referer", "https://www.tiktok.com/").call().map_err(|e| e.to_string())?;
    let cookies = r.headers().get_all("set-cookie").iter().filter_map(|v| v.to_str().ok()).map(String::from).collect();
    let body = r.body_mut().with_config().limit(4 * 1024 * 1024).read_to_vec().map_err(|e| e.to_string())?;
    Ok(Response { state: r.status().as_u16(), cookies, body })
}

/// Where a page sends to, without going there.
pub fn redirect(server: &Server, path: &str) -> Option<String> {
    let config = ureq::Agent::config_builder().tls_config(tls()).timeout_global(Some(NETWORK_TIMEOUT)).max_redirects(0).max_redirects_will_error(false);
    let r = agent(config.build()).get(server.url("http", path)).call().ok()?;
    Some(r.headers().get("location")?.to_str().ok()?.to_string())
}

/// A connection whose reads only wait for a while.
#[derive(Debug)]
struct Patient {
    tcp: TcpStream,
    wait: Cell<Duration>,
}

impl Read for Patient {
    fn read(&mut self, buf: &mut [u8]) -> io::Result<usize> {
        read(&self.tcp, buf, self.wait.get())
    }
}

impl Write for Patient {
    fn write(&mut self, buf: &[u8]) -> io::Result<usize> {
        self.tcp.write(buf)
    }

    fn flush(&mut self) -> io::Result<()> {
        self.tcp.flush()
    }
}

enum Channel {
    Plain(Patient),
    Tls(Box<TlsStream<Patient>>),
}

impl Channel {
    fn inner(&self) -> &Patient {
        match self {
            Channel::Plain(s) => s,
            Channel::Tls(s) => s.get_ref(),
        }
    }
}

impl Read for Channel {
    fn read(&mut self, buf: &mut [u8]) -> io::Result<usize> {
        match self {
            Channel::Plain(s) => s.read(buf),
            Channel::Tls(s) => s.read(buf),
        }
    }
}

impl Write for Channel {
    fn write(&mut self, buf: &[u8]) -> io::Result<usize> {
        match self {
            Channel::Plain(s) => s.write(buf),
            Channel::Tls(s) => s.write(buf),
        }
    }

    fn flush(&mut self) -> io::Result<()> {
        match self {
            Channel::Plain(s) => s.flush(),
            Channel::Tls(s) => s.flush(),
        }
    }
}

pub struct Socket(WebSocket<Channel>);

fn connect(server: &Server) -> Result<TcpStream, String> {
    let mut failure = "the server was not found".to_string();
    let mut addresses: Vec<_> = (server.host.as_str(), server.port).to_socket_addrs().map_err(|e| e.to_string())?.collect();
    ipv4_first(&mut addresses);
    for address in addresses {
        match TcpStream::connect_timeout(&address, NETWORK_TIMEOUT) {
            Ok(s) => return Ok(s),
            Err(e) => failure = e.to_string(),
        }
    }
    Err(failure)
}

impl Socket {
    pub fn open(server: &Server, path: &str, headers: &[(&'static str, &str)]) -> Result<Self, String> {
        let tcp = connect(server)?;
        tcp.set_write_timeout(Some(NETWORK_TIMEOUT)).map_err(|e| e.to_string())?;
        let tcp = Patient { tcp, wait: Cell::new(NETWORK_TIMEOUT) };
        let channel = if server.safe {
            let tls = TlsConnector::new().map_err(|e| e.to_string())?;
            Channel::Tls(Box::new(tls.connect(&server.host, tcp).map_err(|e| e.to_string())?))
        } else {
            Channel::Plain(tcp)
        };

        let mut request = server.url("ws", path).into_client_request().map_err(|e| e.to_string())?;
        for (name, value) in headers {
            request.headers_mut().insert(*name, value.parse().map_err(|_| format!("invalid header {name}"))?);
        }
        // By default it reserves 128 KB to read and as much to write.
        let config = WebSocketConfig::default().read_buffer_size(16 * 1024).write_buffer_size(0).max_message_size(Some(8 * 1024 * 1024));
        match tungstenite::client::client_with_config(request, channel, Some(config)) {
            Ok((ws, _)) => {
                ws.get_ref().inner().wait.set(READ_WAIT);
                Ok(Socket(ws))
            }
            Err(HandshakeError::Failure(Error::Http(r))) => {
                let reason = r.headers().get("Handshake-Msg").and_then(|v| v.to_str().ok()).unwrap_or_default();
                Err(format!("connection refused: HTTP {} {reason}", r.status().as_u16()))
            }
            Err(HandshakeError::Failure(e)) => Err(e.to_string()),
            Err(HandshakeError::Interrupted(_)) => Err("the server did not answer in time".into()),
        }
    }

    /// How long `receive` waits at most. If it is not called, one second.
    pub fn wait(&self, how_long: Duration) {
        self.0.get_ref().inner().wait.set(how_long.max(Duration::from_millis(1)));
    }

    /// Another door to the same connection, to write from another thread.
    pub fn copy(&self) -> Option<TcpStream> {
        self.0.get_ref().inner().tcp.try_clone().ok()
    }

    pub fn send(&mut self, data: Vec<u8>) -> Result<(), String> {
        self.0.send(Message::Binary(data.into())).map_err(|e| e.to_string())
    }

    pub fn send_text(&mut self, text: &str) -> Result<(), String> {
        self.0.send(Message::text(text)).map_err(|e| e.to_string())
    }

    /// None if nothing arrived for a while.
    pub fn receive(&mut self) -> Result<Option<Vec<u8>>, String> {
        match self.0.read() {
            Ok(Message::Binary(data)) => Ok(Some(data.into())),
            Ok(Message::Text(text)) => Ok(Some(text.as_bytes().to_vec())),
            // From 4000 on they are reasons specific to each server.
            Ok(Message::Close(Some(c))) if u16::from(c.code) >= 4000 => Err(format!("the server closed the connection ({})", c.code)),
            Ok(Message::Close(_)) => Err("the server closed the connection".into()),
            Ok(_) => Ok(None),
            // Interrupted: the system got a signal in the middle of the wait. It is not a disconnection.
            Err(Error::Io(e)) if matches!(e.kind(), ErrorKind::WouldBlock | ErrorKind::TimedOut | ErrorKind::Interrupted) => Ok(None),
            Err(e) => Err(e.to_string()),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// What arrives just as a wait ends must not be lost.
    #[test]
    fn short_waits_lose_nothing() {
        const BYTES: usize = 3000;
        let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let address = listener.local_addr().unwrap();
        let sender = std::thread::spawn(move || {
            let mut c = TcpStream::connect(address).unwrap();
            c.set_nodelay(true).unwrap();
            for i in 0..BYTES {
                c.write_all(&[i as u8]).unwrap();
                std::thread::sleep(Duration::from_micros((i as u64 * 37) % 1100));
            }
        });
        let c = listener.accept().unwrap().0;
        let (mut all, mut buf) = (vec![], [0; 64]);
        loop {
            match read(&c, &mut buf, Duration::from_millis(1)) {
                Ok(0) => break,
                Ok(n) => all.extend_from_slice(&buf[..n]),
                Err(e) => assert!(matches!(e.kind(), ErrorKind::WouldBlock | ErrorKind::TimedOut | ErrorKind::Interrupted), "{e:?}"),
            }
        }
        sender.join().unwrap();
        assert!(all.len() == BYTES && all.iter().enumerate().all(|(i, b)| *b == i as u8), "{} of {BYTES}", all.len());
    }

    #[test]
    fn ipv4_goes_first() {
        let mut a: Vec<SocketAddr> = ["[::1]:1", "1.1.1.1:1", "[::2]:1", "2.2.2.2:1"].map(|a| a.parse().unwrap()).into();
        ipv4_first(&mut a);
        assert_eq!(a.iter().map(|a| a.is_ipv4()).collect::<Vec<_>>(), [true, true, false, false]);
        assert_eq!(a[0].to_string(), "1.1.1.1:1", "the order of the system is kept");
    }
}

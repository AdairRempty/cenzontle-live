//! Remote control: a second door, for the home network, through which the phone uses the panel of this computer. It is closed
//! until its owner opens it in Settings, and only from the computer itself. Whoever comes in needs its code, which travels in
//! the link of the drawing that the phone's camera reads.
//!
//! On Android it is the other way round: here the phone looks for the computers with the door open.

use crate::access::Access;
use crate::state::State;
use crate::{config, paths, qr, server};
use serde_json::{Value, json};
use std::net::{IpAddr, Ipv4Addr, TcpListener, TcpStream, UdpSocket};
use std::path::PathBuf;
use std::sync::{Arc, Mutex};
use std::thread::JoinHandle;
use std::time::Duration;

/// Without letters that look like others. 31 are left: with eight, guessing at ten attempts a minute takes forever.
const ALPHABET: &[u8; 31] = b"ABCDEFGHJKMNPQRSTUVWXYZ23456789";
const LENGTH: usize = 8;
/// How many ports are tried, from the one after the panel's.
const PORTS: u16 = 10;
#[cfg(target_os = "android")]
const USUAL_PORT: u16 = 8766;

/// Closed = None.
#[derive(Default)]
pub struct Remote(Mutex<Option<Open>>);

struct Open {
    door: Arc<Door>,
    port: u16,
    listening: JoinHandle<()>,
}

/// Changing the code is changing the door: those who came in through the previous one are left outside.
pub struct Door {
    pub access: Access,
    code: String,
}

impl Door {
    fn new(code: String) -> Result<Arc<Self>, String> {
        Ok(Arc::new(Door { access: Access::new(code.clone())?, code }))
    }
}

/// As the person typed it: "abcd-efgh " is ABCDEFGH.
pub fn tidy(code: &str) -> String {
    code.chars().filter(char::is_ascii_alphanumeric).map(|c| c.to_ascii_uppercase()).collect()
}

fn new_code() -> Result<String, String> {
    let mut code = String::new();
    while code.len() < LENGTH {
        let mut b = [0u8; 16];
        getrandom::fill(&mut b).map_err(|e| e.to_string())?;
        // Those left over would make the first letters come out more often.
        let even = b.iter().filter(|b| **b < 248).map(|b| ALPHABET[usize::from(*b) % ALPHABET.len()] as char);
        code.extend(even.take(LENGTH - code.len()));
    }
    Ok(code)
}

/// Its code. While the file exists, the door opens with the app.
fn file() -> PathBuf {
    paths::config().join("remote-code")
}

fn save(code: &str) -> Result<(), String> {
    config::write(&file(), code.as_bytes()).map_err(|e| format!("Could not save: {e}"))
}

impl Remote {
    /// The door people come in through now.
    fn door(&self) -> Option<Arc<Door>> {
        self.0.lock().unwrap().as_ref().map(|o| o.door.clone())
    }

    /// Whether it is still the one people come in through.
    pub fn is_open(&self, door: &Arc<Door>) -> bool {
        self.door().is_some_and(|now| Arc::ptr_eq(&now, door))
    }

    fn open(&self, state: &'static State, code: String) -> Result<(), String> {
        let mut now = self.0.lock().unwrap();
        if now.is_some() {
            return Ok(());
        }
        let door = Door::new(code)?;
        let ports = (1..=PORTS).filter_map(|n| state.port.checked_add(n));
        let listener = ports.map(|p| TcpListener::bind((Ipv4Addr::UNSPECIFIED, p))).reduce(Result::or).ok_or("There is no free port.")?;
        let listener = listener.map_err(|e| format!("Could not open the remote control: {e}"))?;
        let port = listener.local_addr().map_err(|e| e.to_string())?.port();
        let listening = std::thread::spawn(move || {
            for connection in listener.incoming() {
                let Some(door) = state.remote.door() else { return };
                server::attend(connection, state, Some(door));
            }
        });
        *now = Some(Open { door, port, listening });
        Ok(())
    }

    fn close(&self, state: &State) {
        let Some(open) = self.0.lock().unwrap().take() else { return };
        // It is waiting for someone to come: someone comes, and it sees that it is closed.
        if TcpStream::connect_timeout(&(Ipv4Addr::LOCALHOST, open.port).into(), Duration::from_secs(1)).is_ok() {
            _ = open.listening.join();
        }
        state.drop_subscribers();
    }
}

/// On opening the app: as it was left.
pub fn recover(state: &'static State) {
    if !possible(state) {
        return;
    }
    let Some(code) = std::fs::read_to_string(file()).ok().filter(|c| c.len() == LENGTH && tidy(c) == *c) else { return };
    if let Err(e) = state.remote.open(state, code) {
        state.failure(&e);
    }
}

/// With a password the panel already answers the whole network, and a server or a phone is not controlled this way.
pub fn possible(state: &State) -> bool {
    state.access.is_none() && !state.no_speakers
}

/// What the panel asks for: "on", "off" or "code" for another one.
pub fn run_command(command: &str, state: &'static State) -> Result<(), String> {
    if !possible(state) {
        return Err("Here it can't be turned on.".into());
    }
    match command {
        "on" => {
            let code = new_code()?;
            state.remote.open(state, code.clone())?;
            // If it was already open, its code is the good one.
            save(&state.remote.door().map_or(code, |d| d.code.clone()))
        }
        "off" => {
            state.remote.close(state);
            match std::fs::remove_file(file()) {
                Err(e) if e.kind() != std::io::ErrorKind::NotFound => Err(format!("Could not save: {e}")),
                _ => Ok(()),
            }
        }
        "code" => {
            let code = new_code()?;
            let door = Door::new(code.clone())?;
            {
                let mut now = state.remote.0.lock().unwrap();
                now.as_mut().ok_or("The remote control is off.")?.door = door;
            }
            state.drop_subscribers();
            save(&code)
        }
        _ => Err("Not found.".into()),
    }
}

/// How to come in, for the panel. Without `link`, this computer is on no network.
pub fn view(state: &State) -> Value {
    let open = state.remote.0.lock().unwrap().as_ref().map(|o| (o.port, o.door.code.clone()));
    let Some((port, code)) = open.or_else(|| state.access.is_some().then(|| (state.port, String::new()))) else {
        return json!({"on": false, "address": null, "code": null, "drawing": null});
    };
    let address = address().map(|ip| format!("http://{ip}:{port}"));
    let link = address.as_ref().map(|a| if code.is_empty() { a.clone() } else { format!("{a}/remote#{code}") });
    json!({
        "on": true,
        "address": address,
        // In two halves, it is easier to copy by hand.
        "code": code.split_at_checked(LENGTH / 2).map(|(a, b)| format!("{a}-{b}")),
        "drawing": link.as_deref().and_then(qr::path),
    })
}

/// This device's address on the home network. Asking the system which one it would use to go somewhere sends nothing.
fn address() -> Option<Ipv4Addr> {
    let from = |destination: [u8; 4]| {
        let socket = UdpSocket::bind((Ipv4Addr::UNSPECIFIED, 0)).ok()?;
        socket.connect((Ipv4Addr::from(destination), 9)).ok()?;
        match socket.local_addr().ok()?.ip() {
            IpAddr::V4(ip) if ip.is_private() => Some(ip),
            _ => None,
        }
    };
    // First the way out to the internet, and then the usual routers: with a VPN on, the first one is the VPN's.
    let all: Vec<_> = [[192, 0, 2, 1], [192, 168, 0, 1], [192, 168, 1, 1], [192, 168, 100, 1], [10, 0, 0, 1]].into_iter().filter_map(from).collect();
    all.iter().find(|ip| ip.octets()[0] == 192).or(all.first()).copied()
}

/// How the phone recognises this computer among everything on the network.
pub fn who() -> Value {
    let name = std::env::var("COMPUTERNAME").ok().or_else(|| std::fs::read_to_string("/etc/hostname").ok()).unwrap_or_default();
    json!({"program": env!("CARGO_PKG_NAME"), "name": name.trim()})
}

/// The computers on the same network with the door open: name and address. It takes a couple of seconds.
#[cfg(target_os = "android")]
pub fn computers() -> Vec<(String, String)> {
    let Some(here) = address() else { return vec![] };
    let [a, b, c, own] = here.octets();
    look_in((1..255).filter(|d| *d != own).map(|d| (Ipv4Addr::new(a, b, c, d), USUAL_PORT).into()).collect())
}

#[cfg(any(target_os = "android", test))]
fn look_in(addresses: Vec<std::net::SocketAddr>) -> Vec<(String, String)> {
    const AT_ONCE: usize = 64;
    let (next, found) = (Mutex::new(addresses.into_iter()), Mutex::new(vec![]));
    let look = || {
        loop {
            let Some(address) = next.lock().unwrap().next() else { return };
            if let Some(name) = ask(address) {
                found.lock().unwrap().push((name, address.to_string()));
            }
        }
    };
    std::thread::scope(|s| {
        for _ in 0..AT_ONCE {
            // With fewer, it takes longer.
            _ = std::thread::Builder::new().stack_size(128 * 1024).spawn_scoped(s, look);
        }
    });
    let mut found = found.into_inner().unwrap();
    found.sort();
    found
}

/// The name of the computer that answers there, if it is one of ours.
#[cfg(any(target_os = "android", test))]
fn ask(address: std::net::SocketAddr) -> Option<String> {
    use std::io::{Read, Write};
    let mut c = TcpStream::connect_timeout(&address, Duration::from_millis(500)).ok()?;
    c.set_read_timeout(Some(Duration::from_secs(1))).ok()?;
    c.write_all(format!("GET /remote.json HTTP/1.1\r\nHost: {address}\r\n\r\n").as_bytes()).ok()?;
    let mut answer = vec![];
    c.take(2048).read_to_end(&mut answer).ok()?;
    let answer = String::from_utf8(answer).ok()?;
    let d: Value = serde_json::from_str(answer.split_once("\r\n\r\n")?.1).ok()?;
    let name = || d["name"].as_str().filter(|n| !n.is_empty()).map_or(address.ip().to_string(), |n| n.chars().take(40).collect());
    (d["program"] == env!("CARGO_PKG_NAME")).then(name)
}

#[cfg(test)]
pub fn door_for_tests(state: &'static State) -> Arc<Door> {
    let door = Arc::new(Door { access: crate::access::for_tests(), code: String::new() });
    let port = TcpListener::bind("127.0.0.1:0").unwrap().local_addr().unwrap().port();
    *state.remote.0.lock().unwrap() = Some(Open { door: door.clone(), port, listening: std::thread::spawn(|| {}) });
    door
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn codes_are_typed_as_they_come() {
        let code = new_code().unwrap();
        assert!(code.len() == LENGTH && code.bytes().all(|b| ALPHABET.contains(&b)));
        assert_ne!(code, new_code().unwrap());
        assert_eq!(tidy(" abcd-ef gh\n"), "ABCDEFGH");
    }

    #[test]
    fn finds_only_our_computers() {
        let answering = |text: &'static str| {
            let l = TcpListener::bind("127.0.0.1:0").unwrap();
            let address = l.local_addr().unwrap();
            std::thread::spawn(move || {
                use std::io::{Read, Write};
                let mut c = l.accept().unwrap().0;
                _ = c.read(&mut [0; 1024]);
                _ = c.write_all(format!("HTTP/1.1 200 \r\n\r\n{text}").as_bytes());
            });
            address
        };
        let ours = answering(r#"{"program":"cenzontle-live","name":"SALA"}"#);
        let nameless = answering(r#"{"program":"cenzontle-live","name":""}"#);
        let others = [answering("<html>a printer</html>"), answering(r#"{"program":"other","name":"x"}"#), ([127, 0, 0, 1], 9).into()];
        let found = look_in([ours, nameless].into_iter().chain(others).collect());
        assert_eq!(found, [("127.0.0.1".into(), nameless.to_string()), ("SALA".into(), ours.to_string())]);
    }
}

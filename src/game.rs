//! What rules do inside the game: pressing keys on Windows and running commands on a Minecraft server.

use crate::config::{self, Config};
use crate::network::Server;
use crate::state::State;
use crate::tiktok::{Event, Kind};
use crate::{notices, paths, server};
use serde_json::Value;
use std::io::{Read, Write};
use std::net::{TcpStream, ToSocketAddrs};
use std::time::Duration;

/// Longest a key is held.
pub const MAX_HOLD_MS: u32 = 10_000;
/// How long it is held if nothing is said: games look at the keyboard once per frame.
const HOLD_MS: u32 = 60;
const DEADLINE: Duration = Duration::from_secs(4);
const PASSWORD_FILE: &str = "minecraft.password";
const PORT: u16 = 25575;

/// Windows codes of the keys with a name; letters and digits are their own code, and F1 to F24 go in a row.
const KEYS: [(&str, u16); 26] = [
    ("space", 0x20),
    ("enter", 0x0D),
    ("esc", 0x1B),
    ("tab", 0x09),
    ("backspace", 0x08),
    ("delete", 0x2E),
    ("insert", 0x2D),
    ("home", 0x24),
    ("end", 0x23),
    ("pageup", 0x21),
    ("pagedown", 0x22),
    ("left", 0x25),
    ("up", 0x26),
    ("right", 0x27),
    ("down", 0x28),
    ("shift", 0xA0),
    ("ctrl", 0xA2),
    ("alt", 0xA4),
    ("-", 0xBD),
    ("=", 0xBB),
    (",", 0xBC),
    (".", 0xBE),
    ("/", 0xBF),
    (";", 0xBA),
    ("[", 0xDB),
    ("]", 0xDD),
];

/// The one of a key, by its name in lower case.
pub fn code(key: &str) -> Option<u16> {
    match key.as_bytes() {
        [c] if c.is_ascii_alphanumeric() => Some(u16::from(c.to_ascii_uppercase())),
        [b'f', b'1'..=b'9', ..] => key[1..].parse().ok().filter(|n| *n <= 24).map(|n: u16| 0x6F + n),
        _ => KEYS.iter().find(|(name, _)| *name == key).map(|(_, c)| *c),
    }
}

/// "ctrl+f5" -> their codes, in order.
fn codes(keys: &str) -> Result<Vec<u16>, String> {
    keys.to_lowercase().split('+').map(str::trim).map(|k| code(k).ok_or(format!("The key “{k}” does not exist."))).collect()
}

pub fn press(keys: &str, hold_ms: u32) -> Result<(), String> {
    let codes = codes(keys)?;
    let hold = Duration::from_millis(if hold_ms == 0 { HOLD_MS } else { hold_ms.min(MAX_HOLD_MS) }.into());
    send(&codes, hold)
}

#[cfg(windows)]
fn send(codes: &[u16], hold: Duration) -> Result<(), String> {
    use windows::Win32::UI::Input::KeyboardAndMouse::*;
    // By position on the keyboard and not by letter: it is what games read.
    let input = |code: u16, up: bool| {
        let scan = unsafe { MapVirtualKeyW(code.into(), MAPVK_VK_TO_VSC_EX) };
        let mut flags = KEYEVENTF_SCANCODE;
        if scan > 0xFF {
            flags |= KEYEVENTF_EXTENDEDKEY;
        }
        if up {
            flags |= KEYEVENTF_KEYUP;
        }
        let ki = KEYBDINPUT { wScan: scan as u16 & 0xFF, dwFlags: flags, ..Default::default() };
        INPUT { r#type: INPUT_KEYBOARD, Anonymous: INPUT_0 { ki } }
    };
    let send = |inputs: Vec<INPUT>| unsafe { SendInput(&inputs, size_of::<INPUT>() as i32) } as usize == inputs.len();
    let pressed = send(codes.iter().map(|c| input(*c, false)).collect());
    if pressed {
        std::thread::sleep(hold);
    }
    // Always, so that none is left stuck.
    let released = send(codes.iter().rev().map(|c| input(*c, true)).collect());
    if pressed && released { Ok(()) } else { Err("Windows did not let the keys be pressed. If the game runs as administrator, the app has to as well.".into()) }
}

#[cfg(not(windows))]
fn send(_: &[u16], _: Duration) -> Result<(), String> {
    Err("Pressing keys only works on Windows.".into())
}

/// The command with the data of the event. Whatever people wrote loses everything that means something to
/// Minecraft: a nick like "@e" would be everybody.
pub fn command(template: &str, e: &Event, c: &Config) -> String {
    let safe = |t: &str| t.chars().filter(|c| c.is_alphanumeric() || " _-.!?".contains(*c)).collect::<String>().trim().to_string();
    let mut e = e.clone();
    e.who.nick = safe(&notices::short_nick(&e.who.nick, c));
    match &mut e.kind {
        Kind::Chat(t) | Kind::Gift { name: t, .. } => *t = safe(t),
        _ => {}
    }
    let template = template.trim().trim_start_matches('/');
    notices::phrase(&e, c, Some(template), false).replace(['\n', '\r', '\0'], " ")
}

/// A Minecraft server with "enable-rcon=true". The connection stays open while it works.
pub struct Minecraft(TcpStream);

impl Minecraft {
    const LOGIN: i32 = 3;
    const COMMAND: i32 = 2;
    const MAX_ANSWER: usize = 8 * 1024;

    pub fn connect(address: &str) -> Result<Self, String> {
        let password = std::fs::read_to_string(paths::config().join(PASSWORD_FILE)).unwrap_or_default();
        Self::login(address, &password)
    }

    fn login(address: &str, password: &str) -> Result<Self, String> {
        let s = Server::from(address, PORT)?;
        let failed = |e: std::io::Error| {
            crate::console(&format!("Minecraft: {e}"));
            "could not connect. Is the server open and with RCON enabled?".to_string()
        };
        let ip = (s.host.as_str(), s.port).to_socket_addrs().map_err(failed)?.next().ok_or("the address was not found")?;
        let c = TcpStream::connect_timeout(&ip, DEADLINE).map_err(failed)?;
        c.set_read_timeout(Some(DEADLINE)).and(c.set_write_timeout(Some(DEADLINE))).map_err(failed)?;
        let mut m = Minecraft(c);
        match m.exchange(Self::LOGIN, password).map_err(failed)? {
            (-1, _) => Err("wrong password".into()),
            _ => Ok(m),
        }
    }

    pub fn run(&mut self, command: &str) -> Result<String, String> {
        self.exchange(Self::COMMAND, command).map(|(_, answer)| answer).map_err(|e| e.to_string())
    }

    /// Length, number, type, text and two zeros, both ways.
    fn exchange(&mut self, kind: i32, text: &str) -> std::io::Result<(i32, String)> {
        let mut packet = Vec::with_capacity(text.len() + 14);
        for n in [text.len() as i32 + 10, 1, kind] {
            packet.extend(n.to_le_bytes());
        }
        packet.extend(text.as_bytes());
        packet.extend([0, 0]);
        self.0.write_all(&packet)?;
        let mut header = [0; 12];
        self.0.read_exact(&mut header)?;
        let number = |i: usize| i32::from_le_bytes([header[i], header[i + 1], header[i + 2], header[i + 3]]);
        let length = usize::try_from(number(0)).ok().and_then(|n| n.checked_sub(8)).filter(|n| *n <= Self::MAX_ANSWER);
        let mut body = vec![0; length.ok_or(std::io::ErrorKind::InvalidData)?];
        self.0.read_exact(&mut body)?;
        Ok((number(4), String::from_utf8_lossy(&body).trim_end_matches('\0').into()))
    }
}

pub fn has_password() -> bool {
    std::fs::metadata(paths::config().join(PASSWORD_FILE)).is_ok_and(|m| m.len() > 0)
}

/// Saves the address and the password only if the server answers.
pub fn connect(d: &Value, state: &'static State) -> Result<(), (u16, String)> {
    // Whoever uses a server's panel has no business reaching its internal network.
    if state.no_speakers {
        return Err((403, "Minecraft only works with the app on your computer.".into()));
    }
    let address = d["address"].as_str().unwrap_or_default().trim().to_string();
    let saved = paths::config().join(PASSWORD_FILE);
    let password = match d["password"].as_str().unwrap_or_default() {
        "" => std::fs::read_to_string(&saved).unwrap_or_default(),
        new => new.into(),
    };
    Minecraft::login(&address, &password).map_err(|e| (502, format!("Minecraft: {e}")))?;
    config::write(&saved, password.as_bytes()).map_err(|e| (500, format!("Could not save: {e}")))?;
    server::edit(state, |c| c.minecraft_address = address)?;
    state.notice("Minecraft connected.");
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::tiktok::Person;
    use std::net::TcpListener;

    #[test]
    fn keys() {
        assert_eq!(codes("Ctrl + F5"), Ok(vec![0xA2, 0x74]));
        assert_eq!(codes("w"), Ok(vec![0x57]));
        assert_eq!(codes("f1+f12+f24"), Ok(vec![0x70, 0x7B, 0x87]));
        assert!(codes("").is_err() && codes("win+r").is_err() && codes("ñ").is_err() && codes("a+").is_err() && codes("f25").is_err() && codes("fé").is_err());
    }

    #[test]
    fn people_cannot_write_commands() {
        let c = Config::default();
        let e = |nick: &str, kind| Event { who: Person { nick: nick.into(), ..Default::default() }, kind };
        let run = |t: &str, e: &Event| command(t, e, &c);
        assert_eq!(run("/kill {nick}", &e("@e[type=player]", Kind::Follow)), "kill e type player");
        assert_eq!(run("say {nick}: {message}", &e("Ana", Kind::Chat("hi\n/op Beto \"§4{}".into()))), "say Ana: hiop Beto 4");
        assert_eq!(
            run("give @a diamond {count}", &e("Ana", Kind::Gift { gift: 1, name: "Rose".into(), count: 3, diamonds: 3, image: String::new() })),
            "give @a diamond 3"
        );
        assert_eq!(run("say {nick}", &e("@", Kind::Follow)), "say Someone");
    }

    /// A server that accepts the password "good" and answers each command with it backwards.
    #[test]
    fn minecraft() {
        let l = TcpListener::bind("127.0.0.1:0").unwrap();
        let address = l.local_addr().unwrap().to_string();
        std::thread::spawn(move || {
            for c in l.incoming() {
                let mut c = c.unwrap();
                let mut length = [0; 4];
                while c.read_exact(&mut length).is_ok() {
                    let mut p = vec![0; i32::from_le_bytes(length) as usize];
                    c.read_exact(&mut p).unwrap();
                    let (login, text) = (p[4] == 3, String::from_utf8(p[8..p.len() - 2].to_vec()).unwrap());
                    let id: i32 = if login && text != "good" { -1 } else { 1 };
                    let answer: String = if login { String::new() } else { text.chars().rev().collect() };
                    let mut r = (answer.len() as i32 + 10).to_le_bytes().to_vec();
                    r.extend(id.to_le_bytes());
                    r.extend(if login { 2i32 } else { 0 }.to_le_bytes());
                    r.extend(answer.as_bytes());
                    r.extend([0, 0]);
                    c.write_all(&r).unwrap();
                }
            }
        });
        assert_eq!(Minecraft::login(&address, "bad").err().as_deref(), Some("wrong password"));
        let mut m = Minecraft::login(&address, "good").unwrap();
        assert_eq!((m.run("say hi").as_deref(), m.run("ñ").as_deref()), (Ok("ih yas"), Ok("ñ")));
        assert!(Minecraft::login("127.0.0.1:1", "good").is_err());
        // Also with the connection already open: a command with a typo must be told every time.
        let c = Config { minecraft_address: address.clone(), ..Config::default() };
        let (state, mut open) = (State::new(c, std::sync::mpsc::sync_channel(1).0), Some((address, m)));
        assert_eq!(crate::actions::in_minecraft(&mut open, "nwonknU", &state).err().as_deref(), Some("Unknown"));
        assert!(open.is_some());
        // Of another server, the open connection is no use.
        open.as_mut().unwrap().0 = "127.0.0.1:1".into();
        assert!(crate::actions::in_minecraft(&mut open, "say hi", &state).is_err() && open.is_none());
    }
}

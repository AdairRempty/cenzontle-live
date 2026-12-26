//! Runs Streamer.bot actions through its WebSocket server, with the data of what happened as arguments. From there
//! they reach whatever Streamer.bot controls. Nothing is opened until a rule asks for it.
//! <https://docs.streamer.bot/api/websocket/requests>

use crate::network::{Server, Socket};
use crate::state::State;
use crate::{config, obs, paths, server};
use serde_json::{Map, Value, json};
use std::path::PathBuf;
use std::time::{Duration, Instant};

const PORT: u16 = 8080;
/// File with the password. It is apart from the settings so that it never leaves with them.
const PASSWORD_FILE: &str = "streamerbot.password";
const DEADLINE: Duration = Duration::from_secs(5);

fn password_file() -> PathBuf {
    paths::config().join(PASSWORD_FILE)
}

/// The panel only knows whether there is a password, not which one.
pub fn has_password() -> bool {
    std::fs::metadata(password_file()).is_ok_and(|m| m.len() > 0)
}

#[derive(Debug, PartialEq)]
enum Failure {
    /// Streamer.bot may have been closed and reopened: it is worth connecting again.
    Closed(String),
    /// It may still do it: asking again could repeat the action.
    Late,
    /// It said no.
    Rejected(String),
}

impl Failure {
    fn text(self) -> String {
        match self {
            Failure::Closed(t) | Failure::Rejected(t) => t,
            Failure::Late => "it did not answer in time".into(),
        }
    }
}

/// The open connection. It stays open while it works.
pub struct Link {
    address: String,
    socket: Socket,
    last_id: u64,
}

impl Link {
    fn open(address: &str, password: &str) -> Result<Self, String> {
        let socket = Socket::open(&Server::from(address, PORT)?, "/", &[]).map_err(|e| {
            crate::console(&format!("Streamer.bot: {e}"));
            "could not connect. Is it open and with its WebSocket server started?"
        })?;
        let mut link = Link { address: address.into(), socket, last_id: 0 };
        // It greets first, and says there whether it wants a password.
        let hello = link.wait_for(|r| r["info"].is_object()).map_err(Failure::text)?;
        let (salt, challenge) = (&hello["authentication"]["salt"], &hello["authentication"]["challenge"]);
        if let (Some(salt), Some(challenge)) = (salt.as_str(), challenge.as_str()) {
            if password.is_empty() {
                return Err("the password is missing".into());
            }
            let proof = obs::authentication(password, salt, challenge);
            link.request(json!({"request": "Authenticate", "authentication": proof})).map_err(|e| match e {
                Failure::Rejected(_) => "wrong password".into(),
                e => e.text(),
            })?;
        }
        Ok(link)
    }

    fn wait_for(&mut self, wanted: impl Fn(&Value) -> bool) -> Result<Value, Failure> {
        let limit = Instant::now() + DEADLINE;
        while Instant::now() < limit {
            let Some(data) = self.socket.receive().map_err(Failure::Closed)? else { continue };
            if let Ok(r) = serde_json::from_slice(&data)
                && wanted(&r)
            {
                return Ok(r);
            }
        }
        Err(Failure::Late)
    }

    fn request(&mut self, mut what: Value) -> Result<Value, Failure> {
        self.last_id += 1;
        let id = self.last_id.to_string();
        what["id"] = id.as_str().into();
        self.socket.send_text(&what.to_string()).map_err(Failure::Closed)?;
        let r = self.wait_for(|r| r["id"] == id.as_str())?;
        if r["status"] == "ok" { Ok(r) } else { Err(Failure::Rejected(r["error"].as_str().unwrap_or("unknown error").into())) }
    }

    /// The names of its actions, in alphabetical order.
    fn actions(&mut self) -> Result<Vec<String>, Failure> {
        let r = self.request(json!({"request": "GetActions"}))?;
        let names = r["actions"].as_array().into_iter().flatten().filter_map(|a| a["name"].as_str());
        let mut names: Vec<String> = names.filter(|n| !n.trim().is_empty()).map(String::from).collect();
        names.sort_unstable_by_key(|n| n.to_lowercase());
        names.dedup();
        Ok(names)
    }

    fn run(&mut self, action: &str, arguments: &Value) -> Result<(), Failure> {
        self.request(json!({"request": "DoAction", "action": {"name": action}, "args": arguments})).map(|_| ())
    }
}

/// The data of an event with everything at the first level, which is how an action reads it: `roles.follow` is
/// `%roles_follow%` there.
pub fn arguments(data: &Value) -> Value {
    let mut flat = Map::new();
    for (key, value) in data.as_object().into_iter().flatten() {
        match value {
            Value::Object(inside) => flat.extend(inside.iter().map(|(k, v)| (format!("{key}_{k}"), v.clone()))),
            _ => _ = flat.insert(key.clone(), value.clone()),
        }
    }
    flat.into()
}

pub fn run(open: &mut Option<Link>, action: &str, arguments: &Value, state: &State) -> Result<(), String> {
    let password = || std::fs::read_to_string(password_file()).unwrap_or_default();
    run_at(open, &state.config().streamerbot_address, password, action, arguments)
}

fn run_at(open: &mut Option<Link>, address: &str, password: impl Fn() -> String, action: &str, arguments: &Value) -> Result<(), String> {
    // It leaves its place empty: it only comes back if it still works.
    if let Some(mut link) = open.take().filter(|l| l.address == address) {
        match link.run(action, arguments) {
            Err(Failure::Closed(_)) => {}
            Err(Failure::Late) => return Err(Failure::Late.text()),
            r => {
                *open = Some(link);
                return r.map_err(Failure::text);
            }
        }
    }
    let mut link = Link::open(address, &password())?;
    let r = link.run(action, arguments);
    if matches!(r, Ok(()) | Err(Failure::Rejected(_))) {
        *open = Some(link);
    }
    r.map_err(Failure::text)
}

/// Asks for the list of actions, and saves the address and the password only if Streamer.bot accepts them.
pub fn connect(d: &Value, state: &'static State) -> Result<(), (u16, String)> {
    // Whoever uses a server's panel has no business reaching its internal network.
    if state.no_speakers {
        return Err((403, "Streamer.bot only works with the app on your computer.".into()));
    }
    let address = config::plain_address(d["address"].as_str().unwrap_or_default());
    let password = match d["password"].as_str().unwrap_or_default() {
        "" => std::fs::read_to_string(password_file()).unwrap_or_default(),
        new => new.into(),
    };
    let actions = Link::open(&address, &password).and_then(|mut l| l.actions().map_err(Failure::text));
    let actions = actions.map_err(|e| (502, format!("Streamer.bot: {e}")))?;
    config::write(&password_file(), password.as_bytes()).map_err(|e| (500, format!("Could not save: {e}")))?;
    server::edit(state, |c| c.streamerbot_address = address)?;
    state.streamerbot_ready(actions);
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::net::{TcpListener, TcpStream};
    use std::sync::{Arc, Mutex};
    use tungstenite::{Message, WebSocket};

    const PASSWORD: &str = "supersecretpassword";

    /// A pretend Streamer.bot: it serves one connection after another, closing each one after that many requests. It
    /// writes down what it was asked.
    fn fake(password: bool, requests: &'static [usize]) -> (String, Arc<Mutex<Vec<Value>>>) {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let address = listener.local_addr().unwrap().to_string();
        let asked = Arc::new(Mutex::new(vec![]));
        let notes = asked.clone();
        std::thread::spawn(move || {
            for n in requests {
                let mut ws = tungstenite::accept(listener.accept().unwrap().0).unwrap();
                let (salt, challenge) = ("lM1GncleQOaCu9lT1yeUZhFYnqhsLLP1G5lAGo3ixaI=", "+IxH4CnCiqpX1rM9scsNynZzbOe4KhDeYcTNS3PDaeY=");
                let mut hello = json!({"timestamp": "x", "session": "y", "request": "Hello", "info": {"name": "Streamer.bot", "version": "1.0.0"}});
                if password {
                    hello["authentication"] = json!({"salt": salt, "challenge": challenge});
                }
                ws.send(Message::text(hello.to_string())).unwrap();
                (0..*n).take_while(|_| answer(&mut ws, &notes)).for_each(drop);
            }
        });
        (address, asked)
    }

    fn answer(ws: &mut WebSocket<TcpStream>, notes: &Mutex<Vec<Value>>) -> bool {
        let Ok(Message::Text(text)) = ws.read() else { return false };
        let q: Value = serde_json::from_str(&text).unwrap();
        let mut r = match q["request"].as_str().unwrap() {
            "Authenticate" if q["authentication"] == "1Ct943GAT+6YQUUX47Ia/ncufilbe6+oD6lY+5kaCu4=" => json!({"status": "ok"}),
            "Authenticate" => json!({"status": "error", "error": "Invalid authentication"}),
            "GetActions" => json!({"status": "ok", "count": 3, "actions": [
                {"id": "1", "name": "Rain", "group": "", "enabled": true}, {"id": "2", "name": "confetti"}, {"id": "3", "name": ""}]}),
            "DoAction" if q["action"]["name"] == "Rain" => json!({"status": "ok"}),
            _ => json!({"status": "error", "error": "Action not found"}),
        };
        r["id"] = q["id"].clone();
        notes.lock().unwrap().push(q);
        // Something else may arrive in between: it is not the answer.
        ws.send(Message::text(r#"{"event":{"source":"General"},"id":"other"}"#)).and_then(|_| ws.send(Message::text(r.to_string()))).is_ok()
    }

    fn names(asked: &Mutex<Vec<Value>>) -> Vec<String> {
        asked.lock().unwrap().iter().map(|q| q["request"].as_str().unwrap().into()).collect()
    }

    #[test]
    fn runs_actions_and_lists_them() {
        let (address, asked) = fake(false, &[9]);
        let mut open = None;
        let args = json!({"nick": "Ana", "message": "\"}, {\"name\": \"Other"});
        assert_eq!(run_at(&mut open, &address, String::new, "Rain", &args), Ok(()));
        assert_eq!(run_at(&mut open, &address, String::new, "Nothing", &args), Err("Action not found".into()));
        // The answer of no did not spoil the connection.
        assert_eq!(open.as_mut().unwrap().actions(), Ok(vec!["confetti".into(), "Rain".into()]));
        let first = &asked.lock().unwrap()[0];
        assert_eq!((&first["action"], &first["args"]), (&json!({"name": "Rain"}), &args));
    }

    #[test]
    fn the_password() {
        let (address, asked) = fake(true, &[2, 1, 1]);
        assert_eq!(run_at(&mut None, &address, || PASSWORD.into(), "Rain", &json!({})), Ok(()));
        assert_eq!(names(&asked), ["Authenticate", "DoAction"]);
        assert!(!asked.lock().unwrap().iter().any(|q| q.to_string().contains(PASSWORD)), "it never travels");
        assert_eq!(run_at(&mut None, &address, || "wrong".into(), "Rain", &json!({})), Err("wrong password".into()));
        assert_eq!(run_at(&mut None, &address, String::new, "Rain", &json!({})), Err("the password is missing".into()));
        // One that nobody asks for does no harm.
        let (address, asked) = fake(false, &[1]);
        assert_eq!(run_at(&mut None, &address, || PASSWORD.into(), "Rain", &json!({})), Ok(()));
        assert_eq!(names(&asked), ["DoAction"]);
    }

    #[test]
    fn it_was_restarted_in_the_middle() {
        let (address, asked) = fake(true, &[2, 9]);
        let mut open = None;
        for _ in 0..3 {
            assert_eq!(run_at(&mut open, &address, || PASSWORD.into(), "Rain", &json!({})), Ok(()));
        }
        assert_eq!(names(&asked), ["Authenticate", "DoAction", "Authenticate", "DoAction", "DoAction"]);
        // With another address, the old connection is not used.
        let (other, asked) = fake(false, &[1]);
        assert_eq!(run_at(&mut open, &other, String::new, "Rain", &json!({})), Ok(()));
        assert_eq!(names(&asked), ["DoAction"]);
        // Closed for good.
        assert!(run_at(&mut None, "127.0.0.1:1", String::new, "Rain", &json!({})).unwrap_err().starts_with("could not connect"));
    }

    #[test]
    fn arguments_have_one_level() {
        let data = json!({"nick": "Ana", "count": 2, "roles": {"follow": true, "club": 0}});
        assert_eq!(arguments(&data), json!({"nick": "Ana", "count": 2, "roles_follow": true, "roles_club": 0}));
    }
}

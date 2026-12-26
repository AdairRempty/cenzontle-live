//! What rules trigger in other programs: VTube Studio hotkeys, webhooks, keys, Minecraft commands and Streamer.bot actions.
//! It runs in its own thread so that a program that does not answer cannot delay the chat or the voice.

use crate::game::{self, Minecraft};
use crate::network::{self, Server, Socket};
use crate::points::Payment;
use crate::state::State;
use crate::{config, paths, streamerbot};
use serde_json::{Value, json};
use std::sync::mpsc::Receiver;
use std::time::{Duration, Instant};

pub enum Action {
    /// Trigger a VTube Studio hotkey by name.
    Vts(String),
    /// Connect to VTube Studio and ask for its hotkey list.
    VtsConnect,
    Webhook(String, Value),
    /// Press these keys for so many milliseconds.
    Keys(String, u32),
    Minecraft(String),
    /// Run this Streamer.bot action with these arguments.
    StreamerBot(String, Value),
}

/// What to do and, if someone paid for it with points, their payment.
pub type Job = (Action, Option<Payment>);

pub fn run(actions: Receiver<Job>, state: &State) {
    let mut vts: Option<Vts> = None;
    let mut minecraft = None;
    let mut streamerbot: Option<streamerbot::Link> = None;
    for (action, payment) in actions {
        let r = match action {
            // On a server, whoever uses the panel has no business reaching its internal network. With https the
            // certificate prevents it even if the domain points inside.
            Action::Webhook(url, _) if state.no_speakers && !url.starts_with("https://") => {
                Err("On a server, the webhook address must start with https://.".into())
            }
            Action::Keys(..) | Action::Minecraft(_) if state.no_speakers => Err("The game can only be controlled with the app on your computer.".into()),
            Action::Keys(keys, hold) => game::press(&keys, hold),
            Action::Minecraft(command) => in_minecraft(&mut minecraft, &command, state).map_err(|e| format!("Minecraft: {e}")),
            Action::StreamerBot(..) if state.no_speakers => Err("Streamer.bot only works with the app on your computer.".into()),
            Action::StreamerBot(name, args) => streamerbot::run(&mut streamerbot, &name, &args, state).map_err(|e| format!("Streamer.bot: {e}")),
            Action::Vts(_) | Action::VtsConnect if state.no_speakers => Err("VTube Studio only works with the app on your computer.".into()),
            Action::Webhook(url, data) => network::post_json(&url, &data).map_err(|e| match e {
                // The details would reveal what is on the server's network.
                _ if state.no_speakers && !cfg!(target_os = "android") => format!("The webhook {} failed.", without_secrets(&url)),
                e => format!("The webhook {} failed: {}", without_secrets(&url), e.replace(&url, "")),
            }),
            Action::Vts(hotkey) => activate(&mut vts, &hotkey, state).map_err(|e| format!("VTube Studio: {e}")),
            Action::VtsConnect => {
                vts = None;
                connect(&mut vts, state).and_then(|v| v.hotkeys()).map(|a| state.vts_ready(a)).map_err(|e| format!("VTube Studio: {e}"))
            }
        };
        if let Err(e) = r {
            state.failure(&e);
            state.refund(payment.as_ref());
        }
    }
}

/// In many services (Discord, IFTTT) whoever knows the whole address can use it, and this ends up on the screen, which may
/// be live, and in the server's log.
fn without_secrets(url: &str) -> String {
    let host = url.find("://").map_or(0, |i| i + 3);
    let end = url[host..].find(['/', '?', '#']).map_or(url.len(), |i| host + i);
    let name = url[host..end].rsplit('@').next().unwrap_or_default();
    format!("{}{name}{}", &url[..host], if end < url.len() { "/…" } else { "" })
}

/// The server may have been restarted since the last command, or be another one: then it connects again, once.
/// `open` also says which address it is.
pub fn in_minecraft(open: &mut Option<(String, Minecraft)>, command: &str, state: &State) -> Result<(), String> {
    let address = &state.config().minecraft_address;
    let before = open.take().filter(|(a, _)| a == address).and_then(|(_, mut m)| m.run(command).ok().map(|answer| (m, answer)));
    let (server, answer) = match before {
        Some(done) => done,
        None => {
            let mut new = Minecraft::connect(address)?;
            let answer = new.run(command)?;
            (new, answer)
        }
    };
    *open = Some((address.clone(), server));
    // Minecraft does not say whether it went well except in words.
    if answer.starts_with("Unknown") || answer.starts_with("Incorrect") { Err(answer) } else { Ok(()) }
}

fn connect<'a>(vts: &'a mut Option<Vts>, state: &State) -> Result<&'a mut Vts, String> {
    if vts.is_none() {
        *vts = Some(Vts::connect(state)?);
    }
    Ok(vts.as_mut().unwrap())
}

fn activate(vts: &mut Option<Vts>, hotkey: &str, state: &State) -> Result<(), String> {
    let had = vts.is_some();
    let r = connect(vts, state)?.activate(hotkey);
    match r {
        Err(Failure::Connection(e)) => {
            // VTube Studio may have been closed and reopened since the last time.
            *vts = None;
            if !had {
                return Err(e);
            }
            connect(vts, state)?.activate(hotkey).map_err(Failure::text)
        }
        other => other.map_err(Failure::text),
    }
}

enum Failure {
    Connection(String),
    /// VTube Studio said no.
    Rejected(String),
}

impl Failure {
    fn text(self) -> String {
        match self {
            Failure::Connection(t) | Failure::Rejected(t) => t,
        }
    }
}

struct Vts(Socket);

impl Vts {
    fn connect(state: &State) -> Result<Self, String> {
        let server = Server::from(&state.config().vts_address, 8001)?;
        let socket = Socket::open(&server, "/", &[]).map_err(|e| {
            crate::console(&format!("VTube Studio: {e}"));
            "could not connect. Is it open and with the API enabled?"
        })?;
        let mut v = Vts(socket);
        let who = json!({"pluginName": "Cenzontle Live", "pluginDeveloper": "cenzontle-live"});
        let path = paths::config().join("vtube-studio.token");

        if let Ok(token) = std::fs::read_to_string(&path)
            && v.login(&who, &token)?
        {
            return Ok(v);
        }
        state.notice("VTube Studio: accept the permission shown in its window.");
        let r = v.request("AuthenticationTokenRequest", who.clone(), Duration::from_secs(60)).map_err(Failure::text)?;
        let token = r["authenticationToken"].as_str().ok_or("did not give permission")?;
        if !v.login(&who, token)? {
            return Err("did not accept the permission".into());
        }
        _ = config::write(&path, token.as_bytes());
        Ok(v)
    }

    fn login(&mut self, who: &Value, token: &str) -> Result<bool, String> {
        let mut data = who.clone();
        data["authenticationToken"] = token.into();
        match self.request("AuthenticationRequest", data, Duration::from_secs(5)) {
            Ok(r) => Ok(r["authenticated"] == true),
            Err(Failure::Rejected(_)) => Ok(false),
            Err(Failure::Connection(e)) => Err(e),
        }
    }

    fn activate(&mut self, hotkey: &str) -> Result<(), Failure> {
        self.request("HotkeyTriggerRequest", json!({"hotkeyID": hotkey}), Duration::from_secs(5)).map(|_| ())
    }

    fn hotkeys(&mut self) -> Result<Vec<String>, String> {
        let r = self.request("HotkeysInCurrentModelRequest", json!({}), Duration::from_secs(5)).map_err(Failure::text)?;
        let names = r["availableHotkeys"].as_array().into_iter().flatten().filter_map(|h| h["name"].as_str());
        Ok(names.filter(|n| !n.is_empty()).map(String::from).collect())
    }

    fn request(&mut self, kind: &str, data: Value, deadline: Duration) -> Result<Value, Failure> {
        let message = json!({"apiName": "VTubeStudioPublicAPI", "apiVersion": "1.0", "requestID": kind, "messageType": kind, "data": data});
        self.0.send_text(&message.to_string()).map_err(Failure::Connection)?;
        let limit = Instant::now() + deadline;
        while Instant::now() < limit {
            let Some(data) = self.0.receive().map_err(Failure::Connection)? else { continue };
            let mut r: Value = serde_json::from_slice(&data).map_err(|e| Failure::Connection(e.to_string()))?;
            if r["requestID"] != kind {
                continue;
            }
            if r["messageType"] == "APIError" {
                return Err(Failure::Rejected(r["data"]["message"].as_str().unwrap_or("unknown error").into()));
            }
            return Ok(r["data"].take());
        }
        Err(Failure::Connection("it did not answer in time".into()))
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn webhook_failures_do_not_give_the_key_away() {
        for (url, shown) in [
            ("https://discord.com/api/webhooks/1/secret", "https://discord.com/…"),
            ("https://ana:secret@example.com", "https://example.com"),
            ("http://192.168.1.5:8080?key=secret", "http://192.168.1.5:8080/…"),
            ("example.com/secret", "example.com/…"),
            ("", ""),
        ] {
            assert_eq!(super::without_secrets(url), shown);
        }
    }
}

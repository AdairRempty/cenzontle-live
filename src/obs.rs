//! Controls OBS Studio with obs-websocket 5, built into OBS since version 28.
//! <https://github.com/obsproject/obs-websocket/blob/master/docs/generated/protocol.md>
//!
//! A single thread, and only while the user has it enabled. It sleeps until OBS reports something, a command
//! arrives or a change has to be undone; with OBS closed, it tries every few seconds. The stream key lives in
//! OBS: this app neither asks for it nor reads it.

use crate::config::{self, Rule};
use crate::network::{Server, Socket};
use crate::points::Payment;
use crate::state::State;
use crate::{paths, server};
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use std::collections::VecDeque;
use std::io::Write;
use std::net::TcpStream;
use std::sync::mpsc::{Receiver, RecvTimeoutError, SyncSender, TryRecvError, sync_channel};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

const PORT: u16 = 4455;
/// File with the password. It is apart from the settings so that it never leaves with them.
const PASSWORD_FILE: &str = "obs.password";
/// OBS events that are needed: collections (1 << 1), scenes (1 << 2) and outputs (1 << 6).
const SUBSCRIPTIONS: u32 = 1 << 1 | 1 << 2 | 1 << 6;
const DEADLINE: Duration = Duration::from_secs(10);
/// Changing the scene collection can take a while: OBS loads each camera and file.
const COLLECTION_DEADLINE: Duration = Duration::from_secs(60);
/// How often lost frames are checked while streaming.
const POLLING: Duration = Duration::from_secs(5);
/// And when not streaming, whether OBS is still there: turning off the other computer tells nobody.
const HEARTBEAT: Duration = Duration::from_secs(30);
/// Without a stream key set, OBS opens a window and reports nothing else.
const START_DEADLINE: Duration = Duration::from_secs(12);
const MAX_WAIT_S: u64 = 15;
const MAX_COMMANDS: usize = 50;
/// Scenes inside scenes and groups in which a source is searched for.
const DEPTH: u8 = 3;
const STACK: usize = 256 * 1024;

/// Close codes specific to obs-websocket.
const WRONG_PASSWORD: &str = "(4009)";
const KICKED: &str = "(4011)";
/// Responses to a request.
const NOT_READY: i64 = 207;
const ALREADY_RUNNING: i64 = 500;
const STOPPED: i64 = 501;
const NOT_FOUND: i64 = 600;

#[derive(Debug, PartialEq)]
pub enum Command {
    /// With 0 seconds it stays on.
    Scene(String, u32),
    Source(String, bool, u32),
    /// Without seconds, it toggles.
    Mute(String, Option<u32>),
    Clip,
    /// Start or stop streaming or recording, with the name OBS gives it.
    Output(&'static str),
    Lists,
}

impl Command {
    /// What a rule asks for. Streaming and recording are not here: the audience triggers the rules.
    pub fn from(r: &Rule) -> Option<Self> {
        let (what, s) = (r.obs_target.clone(), r.obs_seconds);
        match r.obs.as_str() {
            "clip" => Some(Command::Clip),
            _ if what.is_empty() => None,
            "scene" => Some(Command::Scene(what, s)),
            "show" => Some(Command::Source(what, true, s)),
            "hide" => Some(Command::Source(what, false, s)),
            "mute" => Some(Command::Mute(what, Some(s))),
            _ => None,
        }
    }
}

/// What to do and, if someone paid for it with points, their payment.
type Job = (Command, Option<Payment>);

/// Open connection to write to in order to wake the thread, which sleeps reading it.
type Bell = Arc<Mutex<Option<TcpStream>>>;

/// Where the rest of the app talks to the thread. Empty if it is not enabled.
#[derive(Default)]
pub struct Link(Mutex<Option<Running>>);

struct Running {
    address: String,
    commands: SyncSender<Job>,
    bell: Bell,
}

impl Link {
    /// Never waits: it can be called with the state locked. false if nobody will do it.
    pub fn send(&self, o: Command, payment: Option<Payment>) -> bool {
        let running = self.0.lock().unwrap();
        let sent = running.as_ref().filter(|a| a.commands.try_send((o, payment)).is_ok());
        if let Some(a) = sent {
            ring(&a.bell);
        }
        sent.is_some()
    }
}

/// An empty WebSocket ping: OBS replies and the thread, which was waiting for something from it, wakes up. So
/// there is no need for another thread or for checking several times a second whether there are commands.
fn ring(bell: &Bell) {
    if let Some(s) = &mut *bell.lock().unwrap() {
        _ = s.write_all(&[0x89, 0x80, 0, 0, 0, 0]);
    }
}

/// Starts, stops or restarts the thread as the settings say.
pub fn adjust(state: &'static State, reset: bool) {
    let c = state.config();
    // On a server there is no OBS to control.
    let enabled = c.obs && !state.no_speakers;
    let previous = {
        let mut e = state.obs.0.lock().unwrap();
        let same = e.as_ref().map_or(!enabled, |a| enabled && a.address == c.obs_address);
        if same && !reset {
            return;
        }
        e.take()
    };
    if let Some(Running { commands, bell, .. }) = previous {
        // With nobody in charge, the thread leaves OBS as it was and ends.
        drop(commands);
        ring(&bell);
    }
    let id = state.obs_start(enabled);
    if !enabled {
        return;
    }
    let (commands, pending) = sync_channel(MAX_COMMANDS);
    let bell = Bell::default();
    *state.obs.0.lock().unwrap() = Some(Running { address: c.obs_address.clone(), commands, bell: bell.clone() });
    let thread = Worker { state, id, commands: pending, bell, view: View::default(), reverts: Reverts::default() };
    _ = std::thread::Builder::new().stack_size(STACK).spawn(move || thread.run_loop(&c.obs_address));
}

fn read_password() -> String {
    std::fs::read_to_string(paths::config().join(PASSWORD_FILE)).unwrap_or_default()
}

/// The panel only knows whether there is a password, not which one.
pub fn has_password() -> bool {
    !read_password().is_empty()
}

/// What is asked from the panel or with --command: "/obs-scene" and the rest.
pub fn run_command(path: &str, body: &[u8], state: &'static State) -> Result<(), (u16, String)> {
    // Whoever uses a server's panel has no business reaching its internal network.
    if state.no_speakers {
        return Err((403, "OBS only works with the app on your computer.".into()));
    }
    let d: Value = serde_json::from_slice(body).unwrap_or_default();
    let value = d["value"].as_str().unwrap_or_default().trim().to_string();
    let command = match path {
        "/obs-connect" | "/obs-disconnect" => return activate(path == "/obs-connect", &d, state),
        "/obs-scene" => Command::Scene(value, 0),
        "/obs-show" => Command::Source(value, true, 0),
        "/obs-hide" => Command::Source(value, false, 0),
        "/obs-mute" => Command::Mute(value, None),
        "/obs-clip" => Command::Clip,
        "/obs-stream" => Command::Output("StartStream"),
        "/obs-stream-stop" => Command::Output("StopStream"),
        "/obs-record" => Command::Output("StartRecord"),
        "/obs-record-stop" => Command::Output("StopRecord"),
        "/obs-refresh" => Command::Lists,
        _ => return Err((404, "Not found.".into())),
    };
    if let Command::Scene(v, _) | Command::Source(v, ..) | Command::Mute(v, _) = &command
        && v.is_empty()
    {
        return Err((400, "The scene or source name is missing.".into()));
    }
    if state.obs_view().is_none_or(|v| v.phase != Phase::Connected) {
        return Err((409, "OBS is not connected.".into()));
    }
    state.obs.send(command, None);
    Ok(())
}

fn activate(expired: bool, d: &Value, state: &'static State) -> Result<(), (u16, String)> {
    if let Some(key) = d["password"].as_str().filter(|c| !c.is_empty()) {
        config::write(&paths::config().join(PASSWORD_FILE), key.as_bytes()).map_err(|e| (500, format!("Could not save: {e}")))?;
    }
    let saved = server::edit(state, |c| {
        c.obs = expired;
        if let Some(address) = d["address"].as_str() {
            c.obs_address = address.into();
        }
    });
    adjust(state, expired);
    saved
}

#[derive(Default, Clone, Copy, PartialEq)]
enum Phase {
    #[default]
    Waiting,
    Connected,
    /// The password is missing or wrong. It is not tried again until someone changes it.
    Key,
    /// This connection was closed from OBS on purpose: don't insist.
    Kicked,
}

/// What the panel shows about OBS.
#[derive(Default, Clone, PartialEq)]
pub struct View {
    phase: Phase,
    /// Why it does not connect, in the system's words.
    reason: String,
    scenes: Vec<String>,
    scene: String,
    sources: Vec<String>,
    audios: Vec<String>,
    /// Changes when those two change.
    lists: u32,
    live: Output,
    recording: Output,
    reconnecting: bool,
    /// Since when it has been trying to start streaming.
    starting: Option<Instant>,
    /// Percentage of frames that did not reach TikTok in the last few seconds.
    missed: u64,
    /// The replay buffer: None if it is not enabled in the OBS settings.
    replay: Option<bool>,
}

/// The stream or the recording. Between one report and the next, the clock runs here.
#[derive(Default, Clone, Copy, PartialEq)]
struct Output {
    active: bool,
    ms: u64,
    /// Since when it is added to `ms`. None: stopped or paused.
    running: Option<Instant>,
}

impl Output {
    fn new(active: bool, paused: bool, ms: u64) -> Self {
        Output { active, ms, running: (active && !paused).then(Instant::now) }
    }

    fn read(r: &Value) -> Self {
        Self::new(r["outputActive"] == true, r["outputPaused"] == true, r["outputDuration"].as_u64().unwrap_or(0))
    }

    fn ms(&self) -> u64 {
        self.ms + self.running.map_or(0, |t| t.elapsed().as_millis() as u64)
    }

    fn json(&self) -> Value {
        json!({"active": self.active, "running": self.running.is_some(), "ms": self.ms()})
    }
}

impl View {
    pub fn json(&self) -> Value {
        let phase = match self.phase {
            Phase::Waiting => "waiting",
            Phase::Connected => "connected",
            Phase::Key => "password",
            Phase::Kicked => "kicked",
        };
        json!({
            "phase": phase, "reason": self.reason, "scenes": self.scenes, "scene": self.scene, "lists": self.lists,
            "live": self.live.json(), "recording": self.recording.json(),
            "starting": self.starting.is_some(), "reconnecting": self.reconnecting, "missed": self.missed, "clip": self.replay,
        })
    }

    /// Apart: there can be hundreds and only the rule editor uses them.
    pub fn lists(&self) -> Value {
        json!({"sources": self.sources, "audios": self.audios})
    }
}

/// Something that can be turned on and off for a while.
#[derive(Clone, Debug, PartialEq)]
enum Thing {
    /// Scene or group it is in, and its number there.
    Source(String, i64),
    /// On = muted.
    Mute(String),
}

/// What has to be undone when the time is up. No network or clock of its own, so that it can be tested.
#[derive(Default)]
struct Reverts {
    /// The scene that was there before the first one set for a while.
    original: String,
    /// Those set for a while. The last one is seen; when it expires, the previous one that still has time left.
    scenes: Vec<(String, Instant)>,
    /// What is turned on or off for a while: how it was and until when.
    things: Vec<(Thing, bool, Instant)>,
}

impl Reverts {
    /// The scene `new` is asked for and now it is on `current`. false if it does not have to be changed.
    fn scene(&mut self, current: &str, new: &str, seconds: u32, now: Instant) -> bool {
        // If the one that was set is not there, a person changed it: what was pending is no longer valid.
        if seconds == 0 || self.scenes.last().is_some_and(|(e, _)| e != current) {
            self.scenes.clear();
        }
        if self.scenes.is_empty() {
            self.original = current.into();
        }
        if seconds > 0 && !(self.scenes.is_empty() && current == new) {
            let until = now + Duration::from_secs(seconds.into());
            let before = self.scenes.iter().position(|(e, _)| e == new).map(|i| self.scenes.remove(i).1);
            self.scenes.push((new.into(), before.map_or(until, |a| a.max(until))));
        }
        current != new
    }

    /// Removes the expired ones. Returns the scene to go back to.
    fn expire_scenes(&mut self, current: &str, now: Instant) -> Option<String> {
        let was_set = self.scenes.last()?.0.clone();
        if was_set != current {
            self.scenes.clear();
            return None;
        }
        self.scenes.retain(|(_, until)| *until > now);
        let due = self.scenes.last().map_or(&self.original, |(e, _)| e);
        (due != current).then(|| due.clone())
    }

    /// `thing` is asked to be `new` and now it is `current`. false if it does not have to be changed.
    fn thing(&mut self, thing: &Thing, current: bool, new: bool, seconds: u32, now: Instant) -> bool {
        let pending = self.things.iter().position(|(c, ..)| c == thing).map(|i| self.things.swap_remove(i));
        let (was, until) = pending.map_or((current, now), |(_, was, until)| (was, until));
        if seconds > 0 && new != was {
            self.things.push((thing.clone(), was, until.max(now + Duration::from_secs(seconds.into()))));
        }
        current != new
    }

    fn upcoming(&self) -> Option<Instant> {
        self.scenes.iter().map(|(_, h)| *h).chain(self.things.iter().map(|(.., h)| *h)).min()
    }
}

enum Failure {
    /// It has to connect again.
    Dropped(String),
    /// OBS said no to a request.
    Rejected(String),
}

struct Worker {
    state: &'static State,
    id: u64,
    commands: Receiver<Job>,
    bell: Bell,
    view: View,
    reverts: Reverts,
}

impl Worker {
    fn run_loop(mut self, address: &str) {
        let mut failures = 0;
        // With OBS closed, a rule that asks for it is reported only once.
        let mut notified = false;
        loop {
            let r = Obs::open(address, &read_password()).and_then(|mut o| {
                // What was asked with OBS closed no longer matters.
                while let Ok((_, payment)) = self.commands.try_recv() {
                    self.state.refund(payment.as_ref());
                }
                *self.bell.lock().unwrap() = o.socket.copy();
                (failures, notified) = (0, false);
                let r = self.handle(&mut o);
                *self.bell.lock().unwrap() = None;
                r
            });
            let reason = match r {
                Ok(()) => return,
                Err(Failure::Dropped(m) | Failure::Rejected(m)) => m,
            };
            let phase = match reason {
                _ if reason.ends_with(WRONG_PASSWORD) => Phase::Key,
                _ if reason.ends_with(KICKED) => Phase::Kicked,
                _ => Phase::Waiting,
            };
            if self.view.phase == Phase::Connected {
                self.state.notice("OBS was closed or the connection was lost.");
            }
            self.view = View { phase, reason, lists: self.view.lists, ..Default::default() };
            self.publish();
            failures += 1;
            let limit = (phase == Phase::Waiting).then(|| Instant::now() + Duration::from_secs((failures * 5).min(MAX_WAIT_S)));
            loop {
                let r = match limit {
                    Some(l) => self.commands.recv_timeout(l.saturating_duration_since(Instant::now())),
                    None => self.commands.recv().map_err(|_| RecvTimeoutError::Disconnected),
                };
                match r {
                    Ok((_, payment)) => {
                        if !std::mem::replace(&mut notified, true) {
                            self.state.failure("OBS is not connected: the rule could not use it.");
                        }
                        self.state.refund(payment.as_ref());
                    }
                    Err(RecvTimeoutError::Timeout) => break,
                    Err(RecvTimeoutError::Disconnected) => return,
                }
            }
        }
    }

    fn publish(&self) {
        self.state.obs_seen(self.id, &self.view);
    }

    /// Ok if it has to end.
    fn handle(&mut self, o: &mut Obs) -> Result<(), Failure> {
        self.sync(o)?;
        self.state.notice("OBS connected.");
        let mut polled = Instant::now();
        loop {
            while let Some(e) = o.events.pop_front() {
                self.event(o, &e)?;
            }
            match self.commands.try_recv() {
                Ok((command, payment)) => {
                    let done = self.job(o, command);
                    if done.is_err() {
                        self.state.refund(payment.as_ref());
                    }
                    match done {
                        Err(Failure::Rejected(m)) => self.state.failure(&format!("OBS: {m}")),
                        r => r?,
                    }
                    continue;
                }
                Err(TryRecvError::Disconnected) => {
                    _ = self.come_back(o, Instant::now() + Duration::from_secs(1 << 20));
                    return Ok(());
                }
                Err(TryRecvError::Empty) => {}
            }
            let now = Instant::now();
            self.come_back(o, now)?;
            let every = if self.view.live.active || self.view.starting.is_some() { POLLING } else { HEARTBEAT };
            if now >= polled + every {
                self.poll_status(o)?;
                polled = now;
            }
            self.publish();
            // While something was being asked, something else may have arrived.
            if o.events.is_empty() {
                let next_poll = polled + every;
                let until = self.reverts.upcoming().map_or(next_poll, |p| p.min(next_poll));
                if let Some(m) = o.receive(until)? {
                    o.save(m);
                }
            }
        }
    }

    /// Everything that is shown, on connecting or on changing the scene collection.
    fn sync(&mut self, o: &mut Obs) -> Result<(), Failure> {
        self.view = View { phase: Phase::Connected, lists: self.view.lists, ..Default::default() };
        self.scenes(o)?;
        self.lists(o)?;
        let r = o.datum("GetStreamStatus")?;
        self.view.live = Output::read(&r);
        self.view.reconnecting = r["outputReconnecting"] == true;
        o.frames = frames(&r);
        self.view.recording = Output::read(&o.datum("GetRecordStatus")?);
        self.view.replay = o.datum("GetReplayBufferStatus")?["outputActive"].as_bool();
        Ok(())
    }

    fn scenes(&mut self, o: &mut Obs) -> Result<(), Failure> {
        let r = o.datum("GetSceneList")?;
        // OBS counts them from bottom to top; this way they are in the order seen there.
        self.view.scenes = names(&r["scenes"], "sceneName").rev().collect();
        self.view.scene = r["currentProgramSceneName"].as_str().unwrap_or_default().into();
        Ok(())
    }

    fn lists(&mut self, o: &mut Obs) -> Result<(), Failure> {
        let r = o.datum("GetInputList")?;
        let with = |what: u64| {
            // Old versions don't say whether a source has image (1) or sound (2).
            let joins = r["inputs"].as_array().into_iter().flatten();
            let useful = joins.filter(move |e| e["inputKindCaps"].as_u64().is_none_or(|c| c & what != 0));
            useful.filter_map(|e| e["inputName"].as_str()).map(String::from)
        };
        let groups = o.datum("GetGroupList")?;
        let groups = groups["groups"].as_array().into_iter().flatten().filter_map(|g| g.as_str()).map(String::from);
        let (mut sources, mut audios): (Vec<_>, Vec<_>) = (with(1).chain(groups).collect(), with(2).collect());
        sources.sort_unstable();
        audios.sort_unstable();
        if (&sources, &audios) != (&self.view.sources, &self.view.audios) {
            self.view.lists += 1;
        }
        (self.view.sources, self.view.audios) = (sources, audios);
        Ok(())
    }

    fn event(&mut self, o: &mut Obs, e: &Value) -> Result<(), Failure> {
        let d = &e["eventData"];
        // "OBS_WEBSOCKET_OUTPUT_STARTED"
        let step = d["outputState"].as_str().and_then(|s| s.rsplit('_').next()).unwrap_or_default();
        match e["eventType"].as_str().unwrap_or_default() {
            "CurrentProgramSceneChanged" => self.view.scene = d["sceneName"].as_str().unwrap_or_default().into(),
            "SceneListChanged" | "SceneNameChanged" => self.scenes(o)?,
            // Asking it for something while it changes the collection can make OBS crash.
            "CurrentSceneCollectionChanging" => {
                self.reverts = Reverts::default();
                o.wait_for_event("CurrentSceneCollectionChanged", COLLECTION_DEADLINE)?;
                self.sync(o)?;
            }
            "StreamStateChanged" => match step {
                "STARTING" => self.view.starting = Some(Instant::now()),
                "STARTED" => {
                    self.view.live = Output::new(true, false, 0);
                    self.view.starting = None;
                    o.frames = (0, 0);
                }
                "STOPPING" => self.view.live = Output::new(true, true, self.view.live.ms()),
                "RECONNECTING" => self.view.reconnecting = true,
                "RECONNECTED" => self.view.reconnecting = false,
                "STOPPED" => {
                    self.did_not_start();
                    (self.view.live, self.view.reconnecting, self.view.missed) = (Output::default(), false, 0);
                }
                _ => {}
            },
            "RecordStateChanged" => {
                let ms = self.view.recording.ms();
                match step {
                    "STARTED" => self.view.recording = Output::new(true, false, 0),
                    // Closing the file takes it a couple of seconds.
                    "PAUSED" | "STOPPING" => self.view.recording = Output::new(true, true, ms),
                    "RESUMED" => self.view.recording = Output::new(true, false, ms),
                    "STOPPED" => self.view.recording = Output::default(),
                    _ => {}
                }
            }
            "ReplayBufferStateChanged" => match step {
                "STARTED" => self.view.replay = Some(true),
                "STOPPED" => self.view.replay = Some(false),
                _ => {}
            },
            "ReplayBufferSaved" => {
                let file = d["savedReplayPath"].as_str().and_then(|r| r.rsplit(['/', '\\']).next()).unwrap_or_default();
                self.state.notice(&format!("Clip saved: {file}"));
            }
            _ => {}
        }
        Ok(())
    }

    fn poll_status(&mut self, o: &mut Obs) -> Result<(), Failure> {
        let r = o.datum("GetStreamStatus")?;
        let (missed, total) = frames(&r);
        let (lost_before, before) = std::mem::replace(&mut o.frames, (missed, total));
        let new_ones = total.saturating_sub(before);
        self.view.missed = if self.view.live.active && new_ones > 0 { 100 * missed.saturating_sub(lost_before) / new_ones } else { 0 };
        self.view.reconnecting = r["outputReconnecting"] == true;
        if self.view.starting.is_some_and(|t| t.elapsed() > START_DEADLINE) {
            self.did_not_start();
        }
        Ok(())
    }

    fn did_not_start(&mut self) {
        if self.view.starting.take().is_some() {
            self.state.failure("OBS could not start streaming. The reason is in its window.");
        }
    }

    fn job(&mut self, o: &mut Obs, command: Command) -> Result<(), Failure> {
        let now = Instant::now();
        match command {
            Command::Scene(which, seconds) => {
                let current = o.current_scene()?;
                if self.reverts.scene(&current, &which, seconds, now) {
                    self.set_scene(o, &which).inspect_err(|_| self.reverts.scenes.retain(|(e, _)| *e != which))?;
                }
            }
            Command::Source(which, show, seconds) => {
                let current = o.current_scene()?;
                let Some((thing, visible)) = o.search(&current, false, &which, DEPTH)? else {
                    return Err(Failure::Rejected(format!("scene “{current}” has no “{which}”.")));
                };
                if self.reverts.thing(&thing, visible, show, seconds, now) {
                    o.put(&thing, show)?;
                }
            }
            Command::Mute(which, seconds) => {
                let is_muted = o.request("GetInputMute", json!({"inputName": which}), &which)?["inputMuted"] == true;
                let thing = Thing::Mute(which);
                if self.reverts.thing(&thing, is_muted, seconds.is_some() || !is_muted, seconds.unwrap_or(0), now) {
                    o.put(&thing, !is_muted)?;
                }
            }
            Command::Clip => match self.view.replay {
                Some(true) => _ = o.request("SaveReplayBuffer", Value::Null, "")?,
                Some(false) => {
                    o.request("StartReplayBuffer", Value::Null, "")?;
                    self.state.notice("OBS started the replay buffer: the next clip will be saved.");
                }
                None => return Err(Failure::Rejected("to save clips, enable the replay buffer in Settings › Output.".into())),
            },
            Command::Output(what) => _ = o.request(what, Value::Null, "")?,
            Command::Lists => {
                self.lists(o)?;
                // Enabling the buffer in the OBS settings does not notify.
                self.view.replay = o.datum("GetReplayBufferStatus")?["outputActive"].as_bool();
            }
        }
        Ok(())
    }

    fn set_scene(&mut self, o: &mut Obs, which: &str) -> Result<(), Failure> {
        o.request("SetCurrentProgramScene", json!({"sceneName": which}), which)?;
        // OBS reports when the transition ends; the button is marked right away.
        self.view.scene = which.into();
        Ok(())
    }

    /// Undoes what expired. If it is cut halfway, it is finished on connecting again.
    fn come_back(&mut self, o: &mut Obs, now: Instant) -> Result<(), Failure> {
        if self.reverts.scenes.iter().any(|(_, until)| *until <= now) {
            let before = self.reverts.scenes.clone();
            let current = o.current_scene()?;
            if let Some(e) = self.reverts.expire_scenes(&current, now)
                && let Err(Failure::Dropped(m)) = self.set_scene(o, &e)
            {
                self.reverts.scenes = before;
                return Err(Failure::Dropped(m));
            }
        }
        while let Some(i) = self.reverts.things.iter().position(|(.., until)| *until <= now) {
            let (thing, was, _) = &self.reverts.things[i];
            // If someone deleted it, there is nothing to undo.
            if let Err(Failure::Dropped(m)) = o.put(thing, *was) {
                return Err(Failure::Dropped(m));
            }
            self.reverts.things.swap_remove(i);
        }
        Ok(())
    }
}

fn names<'a>(list: &'a Value, field: &'a str) -> impl DoubleEndedIterator<Item = String> + 'a {
    list.as_array().map_or(&[][..], |l| l).iter().filter_map(move |e| e[field].as_str()).map(String::from)
}

/// (lost, total)
fn frames(r: &Value) -> (u64, u64) {
    let n = |field: &str| r[field].as_u64().unwrap_or(0);
    (n("outputSkippedFrames"), n("outputTotalFrames"))
}

struct Obs {
    socket: Socket,
    /// Numbers the requests.
    n: u64,
    /// What OBS reported while something else was being waited for.
    events: VecDeque<Value>,
    /// Lost and total in the last check.
    frames: (u64, u64),
}

impl Obs {
    fn open(address: &str, key: &str) -> Result<Self, Failure> {
        let server = Server::from(address, PORT).map_err(Failure::Dropped)?;
        let socket = Socket::open(&server, "/", &[]).map_err(Failure::Dropped)?;
        let mut o = Obs { socket, n: 0, events: VecDeque::new(), frames: (0, 0) };
        let hello = o.handshake(0)?;
        let mut d = json!({"rpcVersion": 1, "eventSubscriptions": SUBSCRIPTIONS});
        if let (Some(challenge), Some(salt)) = (hello["authentication"]["challenge"].as_str(), hello["authentication"]["salt"].as_str()) {
            d["authentication"] = authentication(key, salt, challenge).into();
        }
        o.send(1, d)?;
        o.handshake(2)?;
        Ok(o)
    }

    /// The message that is due on connecting.
    fn handshake(&mut self, op: u64) -> Result<Value, Failure> {
        let limit = Instant::now() + DEADLINE;
        while Instant::now() < limit {
            if let Some(mut m) = self.receive(limit)?
                && m["op"] == op
            {
                return Ok(m["d"].take());
            }
        }
        Err(Failure::Dropped("it does not answer like OBS 28 or later".into()))
    }

    fn send(&mut self, op: u64, d: Value) -> Result<(), Failure> {
        self.socket.send_text(&json!({"op": op, "d": d}).to_string()).map_err(Failure::Dropped)
    }

    /// None if nothing arrived before the limit, or if only the bell rang.
    fn receive(&mut self, limit: Instant) -> Result<Option<Value>, Failure> {
        self.socket.wait(limit.saturating_duration_since(Instant::now()));
        let data = self.socket.receive().map_err(Failure::Dropped)?;
        data.map(|d| serde_json::from_slice(&d).map_err(|e| Failure::Dropped(e.to_string()))).transpose()
    }

    fn save(&mut self, mut message: Value) {
        if message["op"] == 5 {
            self.events.push_back(message["d"].take());
        }
    }

    fn wait_for_event(&mut self, event: &str, deadline: Duration) -> Result<(), Failure> {
        let limit = Instant::now() + deadline;
        loop {
            while let Some(e) = self.events.pop_front() {
                if e["eventType"] == event {
                    return Ok(());
                }
            }
            if Instant::now() >= limit {
                return Err(Failure::Dropped("it did not answer in time".into()));
            }
            if let Some(m) = self.receive(limit)? {
                self.save(m);
            }
        }
    }

    /// `what`: which scene or source it is about, for the notice if it does not exist.
    fn request(&mut self, kind: &str, data: Value, what: &str) -> Result<Value, Failure> {
        self.n += 1;
        let id = self.n.to_string();
        let mut d = json!({"requestType": kind, "requestId": id});
        if !data.is_null() {
            d["requestData"] = data;
        }
        self.send(6, d)?;
        let limit = Instant::now() + DEADLINE;
        while Instant::now() < limit {
            let Some(mut m) = self.receive(limit)? else { continue };
            if m["op"] != 7 || m["d"]["requestId"] != id.as_str() {
                self.save(m);
                continue;
            }
            let s = &m["d"]["requestStatus"];
            if s["result"] == true {
                return Ok(m["d"]["responseData"].take());
            }
            return Err(match s["code"].as_i64().unwrap_or(0) {
                NOT_READY => Failure::Dropped("OBS is still loading".into()),
                ALREADY_RUNNING => Failure::Rejected("it was already running.".into()),
                STOPPED => Failure::Rejected("it was not running.".into()),
                NOT_FOUND => Failure::Rejected(format!("“{what}” does not exist.")),
                n => Failure::Rejected(s["comment"].as_str().map_or(format!("error {n}"), String::from)),
            });
        }
        Err(Failure::Dropped("it did not answer in time".into()))
    }

    /// Null if OBS says no: the feature is not there or is not enabled.
    fn datum(&mut self, kind: &str) -> Result<Value, Failure> {
        match self.request(kind, Value::Null, "") {
            Err(Failure::Rejected(_)) => Ok(Value::Null),
            r => r,
        }
    }

    /// It is asked every time: in the middle of a transition, OBS has not reported the change yet.
    fn current_scene(&mut self) -> Result<String, Failure> {
        let r = self.datum("GetCurrentProgramScene")?;
        // The second name is the one in old versions.
        Ok(r["sceneName"].as_str().or(r["currentProgramSceneName"].as_str()).unwrap_or_default().into())
    }

    /// Where a source is and whether it is visible, searching also in the groups and scenes inside.
    fn search(&mut self, scene: &str, group: bool, font: &str, depth: u8) -> Result<Option<(Thing, bool)>, Failure> {
        let kind = if group { "GetGroupSceneItemList" } else { "GetSceneItemList" };
        let r = self.request(kind, json!({"sceneName": scene}), scene)?;
        let parts = r["sceneItems"].as_array().map_or(&[][..], |l| l);
        if let Some(p) = parts.iter().find(|p| p["sourceName"] == font) {
            let thing = Thing::Source(scene.into(), p["sceneItemId"].as_i64().unwrap_or(0));
            return Ok(Some((thing, p["sceneItemEnabled"] == true)));
        }
        if depth > 1 {
            for p in parts {
                // null in whatever contains nothing.
                if let (Some(group), Some(name)) = (p["isGroup"].as_bool(), p["sourceName"].as_str())
                    && let Some(found_songs) = self.search(name, group, font, depth - 1)?
                {
                    return Ok(Some(found_songs));
                }
            }
        }
        Ok(None)
    }

    fn put(&mut self, thing: &Thing, expired: bool) -> Result<(), Failure> {
        match thing {
            Thing::Source(scene, id) => self.request("SetSceneItemEnabled", json!({"sceneName": scene, "sceneItemId": id, "sceneItemEnabled": expired}), scene),
            Thing::Mute(audio) => self.request("SetInputMute", json!({"inputName": audio, "inputMuted": expired}), audio),
        }
        .map(|_| ())
    }
}

/// Proves that it has the password without sending it. Streamer.bot copied it from OBS.
pub fn authentication(password: &str, salt: &str, challenge: &str) -> String {
    let summary = |s: String| base64(&Sha256::digest(s));
    summary(summary(format!("{password}{salt}")) + challenge)
}

fn base64(data: &[u8]) -> String {
    const ALPHABET: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut s = String::new();
    for t in data.chunks(3) {
        let n = t.iter().fold(0, |n, b| n << 8 | u32::from(*b)) << (8 * (3 - t.len()));
        for i in 0..4 {
            s.push(if i <= t.len() { ALPHABET[(n >> (18 - 6 * i) & 63) as usize] as char } else { '=' });
        }
    }
    s
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn authentication_from_the_protocol_example() {
        let (salt, challenge) = ("lM1GncleQOaCu9lT1yeUZhFYnqhsLLP1G5lAGo3ixaI=", "+IxH4CnCiqpX1rM9scsNynZzbOe4KhDeYcTNS3PDaeY=");
        assert_eq!(authentication("supersecretpassword", salt, challenge), "1Ct943GAT+6YQUUX47Ia/ncufilbe6+oD6lY+5kaCu4=");
        assert_eq!(["", "f", "fo", "foo", "foob"].map(|s| base64(s.as_bytes())), ["", "Zg==", "Zm8=", "Zm9v", "Zm9vYg=="]);
    }

    /// A fake OBS: the current scene and the second we are at.
    struct Harness(Reverts, String, Instant, u64);

    impl Harness {
        fn new() -> Self {
            Harness(Reverts::default(), "Charla".into(), Instant::now(), 0)
        }

        fn request(&mut self, scene: &str, seconds: u32) {
            let now = self.2 + Duration::from_secs(self.3);
            if self.0.scene(&self.1, scene, seconds, now) {
                self.1 = scene.into();
            }
        }

        fn en(&mut self, second: u64) -> String {
            while self.3 < second {
                self.3 += 1;
                if let Some(e) = self.0.expire_scenes(&self.1, self.2 + Duration::from_secs(self.3)) {
                    self.1 = e;
                }
            }
            self.1.clone()
        }
    }

    #[test]
    fn returns_to_the_original_scene() {
        let mut p = Harness::new();
        p.request("Juego", 10);
        assert_eq!([p.en(9), p.en(10)], ["Juego", "Charla"]);
        assert!(p.0.upcoming().is_none());
    }

    #[test]
    fn overlapping_scenes() {
        // The same gift twice: it is extended.
        let mut p = Harness::new();
        p.request("Juego", 10);
        p.en(5);
        p.request("Juego", 10);
        assert_eq!([p.en(14), p.en(15)], ["Juego", "Charla"]);

        // A long one and a short one on top: it goes back to the long one and then to the original.
        let mut p = Harness::new();
        p.request("Juego", 30);
        p.en(5);
        p.request("Pausa", 5);
        assert_eq!([p.en(9), p.en(10), p.en(29), p.en(30)], ["Pausa", "Juego", "Juego", "Charla"]);

        // A short one and a long one on top.
        let mut p = Harness::new();
        p.request("Juego", 5);
        p.request("Pausa", 20);
        assert_eq!([p.en(5), p.en(19), p.en(20)], ["Pausa", "Pausa", "Charla"]);

        // Asking for a while for the one that is already there leaves nothing pending.
        let mut p = Harness::new();
        p.request("Charla", 5);
        assert!(p.0.upcoming().is_none());
    }

    #[test]
    fn the_person_is_in_charge() {
        // The streamer changes it by hand halfway: it stays where they put it.
        let mut p = Harness::new();
        p.request("Juego", 10);
        p.en(3);
        p.1 = "Pausa".into();
        assert_eq!(p.en(20), "Pausa");
        // And the next one goes back there, not to the one before.
        p.request("Juego", 5);
        assert_eq!([p.en(24), p.en(25)], ["Juego", "Pausa"]);
        // Without a time, it stays.
        p.request("Juego", 5);
        p.request("Charla", 0);
        assert_eq!(p.en(60), "Charla");
    }

    #[test]
    fn sources_and_audio_for_a_while() {
        let (mut v, t, s) = (Reverts::default(), Instant::now(), Duration::from_secs);
        let (a, b) = (Thing::Source("Juego".into(), 1), Thing::Mute("Mic".into()));
        assert!(v.thing(&a, false, true, 10, t));
        // Repeating it extends it, and does not take what is there now for what was there at the start.
        assert!(!v.thing(&a, true, true, 10, t + s(5)));
        assert_eq!(v.things, [(a.clone(), false, t + s(15))]);
        // A shorter one does not cut the previous one.
        assert!(!v.thing(&a, true, true, 1, t + s(6)));
        assert_eq!(v.upcoming(), Some(t + s(15)));
        assert!(v.thing(&b, false, true, 3, t) && v.upcoming() == Some(t + s(3)));
        // Leaving it as it was again removes what was pending.
        assert!(v.thing(&b, true, false, 0, t) && v.thing(&a, true, false, 5, t));
        assert!(v.things.is_empty());
        // It was already like that: nothing to do or undo.
        assert!(!v.thing(&a, true, true, 5, t) && v.things.is_empty());
    }

    #[test]
    fn the_audience_cannot_cut_the_stream() {
        let r = |obs: &str, what: &str| Command::from(&Rule { obs: obs.into(), obs_target: what.into(), obs_seconds: 7, ..Default::default() });
        assert_eq!(r("scene", "Juego"), Some(Command::Scene("Juego".into(), 7)));
        assert_eq!(r("mute", "Mic"), Some(Command::Mute("Mic".into(), Some(7))));
        assert_eq!(r("clip", ""), Some(Command::Clip));
        for (obs, what) in [("", ""), ("scene", ""), ("StopStream", "x"), ("obs-stream-stop", "x"), ("from another version", "x")] {
            assert_eq!(r(obs, what), None);
        }
    }
}

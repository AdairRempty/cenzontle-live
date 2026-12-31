//! The whole app. `main_app` is the desktop and server program; `android` is what the phone opens.

mod access;
mod actions;
#[cfg(target_os = "android")]
mod android;
mod audio;
mod backup;
mod battle;
mod config;
mod connection;
mod counters;
mod credits;
#[cfg(test)]
mod damage;
mod downloads;
mod effects;
mod game;
mod games;
mod gifts;
mod hotkeys;
mod kick;
mod languages;
mod memory;
mod moderation;
mod network;
mod neural;
mod notices;
mod obs;
mod paths;
mod people;
mod phonetics;
mod platforms;
mod points;
mod profiles;
mod protobuf;
mod qr;
mod queue;
mod quiz;
mod race;
mod ranking;
mod remote;
mod server;
#[cfg(target_os = "linux")]
mod shutdown;
mod songs;
mod sounds;
mod spotify;
mod state;
mod streamerbot;
mod text;
mod tiktok;
mod twitch;
mod updates;
#[cfg(not(target_os = "android"))]
mod visit;
mod voice;
#[cfg(windows)]
mod window;
mod youtube;

use access::Access;
use audio::Audio;
use config::Config;
use platforms::Platform;
use state::State;
use std::io::{ErrorKind, Read, Write};
use std::net::{TcpListener, TcpStream};
use std::process::ExitCode;
use std::sync::{Arc, OnceLock};
use std::time::{Duration, Instant};
use voice::{Voice, Voices};

const HELP: &str = "\
Voice, alerts and overlays for TikTok lives, in TikTok LIVE Studio, OBS or wherever you stream.

  cenzontle-live [username] [--port <n>] [--lan] [--password <password>] [--no-voice]
  cenzontle-live --server [--bind <ip>], with the password in the TTS_PASSWORD variable
  cenzontle-live --command <command> [--port <n>]
  cenzontle-live --test <text> [--voice <name>] [--language <code>] [--save <file.wav>]
  cenzontle-live --voices | --catalog | --download <voice>

  username           connects to that live, without opening the panel
  --port <n>         port of the panel and the overlays (8765)
  --lan              lets the overlays be opened from another computer on your network
  --password <text>  also lets the panel be opened from another device, with that password;
                     better in the TTS_PASSWORD variable: other users of the computer can't see it there
  --bind <ip>        where to listen; with 127.0.0.1, only through a proxy on this same computer
  --server           for a computer without speakers: the voice plays on your phone or browser
  --no-voice         only overlays and alerts
  --command <name>   controls the app that is already open: pause, mute, skip, clear, disconnect,
                     timer, timer-more, timer-less, winner, poll-close,
                     quit, obs-clip, 'obs-scene <name>', 'obs-mute <audio>', 'button <name>'...
  --test <text>      reads that text and shows the memory used
  --save <wav>       with --test, saves the audio instead of playing it
  --voices           lists the voices ready to use
  --catalog          lists the voices that can be downloaded
  --download <voice> downloads a voice from the catalog
  --version          shows which version this is
  --licenses         shows the licence of the app and those of the libraries it has inside";

/// Goes inside the program so that every copy carries it, even if someone passes on just the executable.
const LICENSES: &str = concat!(include_str!("../LICENSE"), "\n\n", include_str!("../THIRD-PARTY-LICENSES.txt"));

struct Options {
    username: Option<String>,
    command: Option<String>,
    test: Option<String>,
    save: Option<String>,
    download: Option<String>,
    voice_child: Option<String>,
    #[cfg(windows)]
    visit_child: bool,
    voice: String,
    language: String,
    port: u16,
    network: bool,
    address: Option<String>,
    key: Option<String>,
    server: bool,
    no_voice: bool,
    voices: bool,
    catalog: bool,
    /// It has just taken the place of an older version, which opened it.
    updated: bool,
    /// Only a text about the app: nothing gets started.
    show: Option<String>,
}

impl Default for Options {
    fn default() -> Self {
        let variable = |name| std::env::var(name).ok().filter(|v| !v.is_empty());
        Options {
            username: None,
            command: None,
            test: None,
            save: None,
            download: None,
            voice_child: None,
            #[cfg(windows)]
            visit_child: false,
            voice: String::new(),
            language: languages::BASE.into(),
            // PORT is how almost every hosting service sets it.
            port: variable("PORT").and_then(|p| p.parse().ok()).unwrap_or(8765),
            network: false,
            address: None,
            key: variable("TTS_PASSWORD"),
            server: false,
            no_voice: false,
            voices: false,
            catalog: false,
            updated: false,
            show: None,
        }
    }
}

fn read_options(mut args: impl Iterator<Item = String>) -> Result<Options, String> {
    let mut o = Options::default();
    while let Some(a) = args.next() {
        let mut value = || args.next().ok_or(format!("The value of {a} is missing.\n\n{HELP}"));
        match a.as_str() {
            "--command" => o.command = Some(value()?),
            "--test" => o.test = Some(value()?),
            "--save" => o.save = Some(value()?),
            "--download" => o.download = Some(value()?),
            #[cfg(windows)]
            "--voices-child" => {
                voice::list_for_parent();
                std::process::exit(0);
            }
            "--voice-child" => o.voice_child = Some(value()?),
            #[cfg(windows)]
            "--visit-child" => o.visit_child = true,
            "--voice" => o.voice = value()?,
            "--language" => o.language = value()?,
            "--port" => o.port = value()?.parse().map_err(|_| "The port must be a number between 1 and 65535.")?,
            "--lan" => o.network = true,
            "--bind" => o.address = Some(value()?),
            "--password" => o.key = Some(value()?),
            "--server" => o.server = true,
            "--no-voice" => o.no_voice = true,
            "--voices" => o.voices = true,
            "--catalog" => o.catalog = true,
            "--updated" => o.updated = true,
            "--version" => o.show = Some(version()),
            "--licenses" => o.show = Some(LICENSES.into()),
            "--help" | "-h" => o.show = Some(HELP.into()),
            _ if a.starts_with('-') || o.username.is_some() => return Err(format!("I don't understand “{a}”.\n\n{HELP}")),
            _ => o.username = Some(a.trim_start_matches('@').into()),
        }
    }
    Ok(o)
}

fn version() -> String {
    // So that the test of the updates can have a newer one.
    #[cfg(debug_assertions)]
    if let Ok(version) = std::env::var("TTS_TEST_VERSION") {
        return version;
    }
    env!("CARGO_PKG_VERSION").into()
}

pub fn main_app() -> ExitCode {
    // The voice engines talk to the app through their output: they do not need one.
    #[cfg(windows)]
    let readable = std::env::args().nth(1).is_some_and(|a| a.ends_with("-child")) || use_the_terminal();
    match run() {
        Ok(()) => ExitCode::SUCCESS,
        Err(reason) => {
            _ = writeln!(std::io::stderr(), "{reason}");
            #[cfg(windows)]
            if !readable {
                window::message(&reason);
            }
            ExitCode::FAILURE
        }
    }
}

/// On Windows it is born without a console: when opened from one, it writes in that one. false if there is nowhere
/// to write.
#[cfg(windows)]
fn use_the_terminal() -> bool {
    use windows::Win32::System::Console::{ATTACH_PARENT_PROCESS, AttachConsole, GetStdHandle, STD_ERROR_HANDLE};
    // SAFETY: it only asks for the console of whoever opened the app; output already redirected stays so.
    unsafe { AttachConsole(ATTACH_PARENT_PROCESS).is_ok() || GetStdHandle(STD_ERROR_HANDLE).is_ok_and(|h| !h.is_invalid()) }
}

/// Like `println!`, which would close the app if the console is gone.
fn console(text: &str) {
    if cfg!(test) {
        println!("{text}"); // it is only seen if the test fails
    } else {
        _ = writeln!(std::io::stdout(), "{text}");
    }
}

/// The one of the app that is open.
static STATE: OnceLock<&State> = OnceLock::new();

/// Something the user has to know, from where the state is not at hand, is busy or does not exist yet: the panel says it.
fn tell(text: String) {
    std::thread::spawn(move || STATE.wait().failure(&text));
}

fn ram() -> String {
    memory::measure().map_or("not available".into(), |(private, resident)| format!("{private} MB private, {resident} MB resident"))
}

fn run() -> Result<(), String> {
    let o = read_options(std::env::args().skip(1))?;
    if let Some(text) = o.show {
        println!("{text}");
        return Ok(());
    }
    // SAFETY: there is still a single thread. The programs the app opens do not need the password.
    unsafe { std::env::remove_var("TTS_PASSWORD") };
    #[cfg(windows)]
    if o.visit_child {
        return visit::be_child();
    }
    if let Some(v) = o.voice_child {
        return voice::be_child(&v).map_err(|e| e.to_string());
    }
    memory::adjust();
    network::load_only_the_needed_certificate();
    if o.voices {
        voice::available().iter().for_each(|(v, _)| println!("{v}"));
        return Ok(());
    }
    if o.catalog {
        for (v, mb) in downloads::catalog().zip(downloads::sizes()) {
            let (usage, license) = downloads::license(v);
            let money = match usage {
                "yes" => "allows earning money",
                "credit" => "allows earning money giving credit",
                "credit_base" => "its licence allows earning money giving credit; built from a non-commercial voice",
                "yes_doubt" => "its licence allows earning money; the recordings' origin is unconfirmed",
                "no" => "does NOT allow earning money",
                _ => "doubtful origin: avoid it if you earn money",
            };
            println!("{v}\t{mb} MB\t{money}\t{license}");
        }
        return Ok(());
    }
    if let Some(v) = o.download {
        println!("Downloading…");
        downloads::download(&v)?;
        println!("Ready. Use it with: --voice {}{v}", voice::NEURAL);
        return Ok(());
    }
    if let Some(command) = o.command {
        return send_command(&command, o.port, o.key.as_deref());
    }
    if let Some(t) = o.test {
        let language = voice::language_of(&o.voice, &o.language);
        let spoken = text::readable(&text::pronounce(&text::clean(&t), &o.language, &[]), language, &[], true);
        let spoken = phonetics::spell(&spoken, language);
        if spoken.is_empty() {
            return Err("That text has no letters that the voice can read.".into());
        }
        let mut voice = Voice::new(&o.voice, &o.language)?;
        let wav = voice.synthesize(&spoken, 1.0, 1.0)?;
        let audio = Audio::new(wav, 100, 1.0).ok_or("The voice returned audio that can't be read.")?;
        println!("Audio: {:.1} s", audio.duration.as_secs_f64());
        println!("App RAM: {}", ram());
        if let Voice::VoiceChild(h) = &voice {
            println!("Voice engine RAM: {} MB (released after {} s without use)", h.ram().unwrap_or(0), Voices::<Voice>::IDLE.as_secs());
        }
        return match o.save {
            Some(file) => std::fs::write(&file, &audio.wav).map_err(|e| format!("Could not save {file}: {e}")),
            None => audio::play(&audio, &queue::Queue::new()),
        };
    }

    if o.server && o.key.is_none() {
        return Err("With --server a password is needed: --password <password> or the TTS_PASSWORD variable.".into());
    }
    let on_lan = o.network || o.key.is_some();
    let panel = format!("http://127.0.0.1:{}", o.port);
    // Whoever writes the username is a shortcut or a script: they do not need the panel in front.
    let by_hand = o.username.is_none() && !o.server;
    #[cfg(windows)]
    let first_time = !config::exists();
    paths::protect_config();
    #[cfg(any(windows, target_os = "linux"))]
    if o.updated {
        updates::wait_for_the_previous(o.port);
    }
    let _only_one = match only_copy(o.port) {
        Ok(lock) => lock,
        Err(port) if by_hand => {
            show_the_other(port);
            return Ok(());
        }
        Err(port) => {
            return Err(told("It is already open: {address}. To open another one, give it its own settings folder.")
                .replace("{address}", &format!("http://127.0.0.1:{port}")));
        }
    };
    #[cfg(not(target_os = "android"))]
    visit::forget();
    let state = match start(&o, on_lan) {
        Ok((state, _)) => state,
        Err(_) if by_hand && already_open(o.port) => {
            show_the_other(o.port);
            return Ok(());
        }
        Err(e) => return Err(e),
    };
    #[cfg(any(windows, target_os = "linux"))]
    if o.updated {
        updates::forget_the_previous();
    }
    console(&format!("Panel: {panel}   (Ctrl+C to quit)\nRAM: {}", ram()));
    #[cfg(windows)]
    if !o.server {
        std::thread::spawn(move || window::run(state, panel, by_hand, first_time));
        // Closing the terminal it was opened from must not close the app.
        // SAFETY: it only lets go of the console.
        _ = unsafe { windows::Win32::System::Console::FreeConsole() };
    }
    #[cfg(not(windows))]
    // Just updated, the panel is already open.
    if by_hand && !o.updated {
        open_browser(&panel);
    }
    follow_lives(state)
}

const PORT_TAKEN: &str =
    "The app can't open: another program is using port {port}. Close it, or open the app with --port 8770 and copy your overlay links again.";

const SETTINGS_TAKEN: &str = "Could not read the settings: {reason}. Nothing was changed: close whatever is using them and open the app again.";

/// On Windows this can end up in a window, for someone who has never seen a console: in their language.
fn told(text: &str) -> String {
    #[cfg(windows)]
    return window::text(text);
    #[cfg(not(windows))]
    text.into()
}

/// Leaves everything running in its own threads except the connection: see `follow_lives`. It also returns the
/// port, in case any port was asked for with 0.
fn start(o: &Options, on_lan: bool) -> Result<(&'static State, u16), String> {
    paths::protect_config();
    let access = o.key.clone().map(Access::new).transpose()?;
    let ip = o.address.as_deref().unwrap_or(if on_lan { "0.0.0.0" } else { "127.0.0.1" });
    let listener = TcpListener::bind((ip, o.port)).map_err(|e| match e.kind() {
        // Windows also keeps some for itself.
        ErrorKind::AddrInUse | ErrorKind::PermissionDenied => told(PORT_TAKEN).replace("{port}", &o.port.to_string()),
        _ => told("Could not open {ip}, port {port}: {reason}").replace("{ip}", ip).replace("{port}", &o.port.to_string()).replace("{reason}", &e.to_string()),
    })?;
    state::recover_session();
    points::forget_before();
    backup::forget_before();
    let port = listener.local_addr().map_err(|e| e.to_string())?.port();
    let (config, lost) = Config::load().map_err(|e| told(SETTINGS_TAKEN).replace("{reason}", &e.to_string()))?;
    let (actions, pending) = std::sync::mpsc::sync_channel(50);
    let mut state = State::new(config, actions);
    state.access = access;
    state.port = port;
    state.no_speakers = o.server;
    let state: &'static State = Box::leak(Box::new(state));
    _ = STATE.set(state);
    if let Some(lost) = lost {
        state.failure(&lost);
    }

    _ = state.start_reader.set(Box::new(move |platform| _ = std::thread::spawn(move || read_platform(platform, state))));
    std::thread::spawn(move || server::serve(listener, state));
    remote::recover(state);
    std::thread::spawn(move || actions::run(pending, state));
    obs::adjust(state, false);
    updates::check(state);
    std::thread::spawn(|| state.watch());
    #[cfg(target_os = "linux")]
    shutdown::save_on_signal(state);
    if o.no_voice {
        state.queue.toggle_mute();
    } else {
        std::thread::spawn(|| speak(state));
    }
    if let Some(username) = &o.username {
        state.connect(&state.config().channels_with(username));
    }
    Ok((state, port))
}

/// The thread of a platform that is not TikTok. It ends when it is turned off.
fn read_platform(platform: Platform, state: &'static State) {
    while let Some((channel, mut session)) = state.next_target(platform) {
        state.notice(&format!("Connecting to {}: {channel}…", platform.name()));
        let reason = platforms::follow(platform, &channel, &mut session);
        session.finish(&reason);
    }
}

fn follow_lives(state: &'static State) -> ! {
    loop {
        let (username, mut session) = state.wait_for_target();
        state.notice(&format!("Connecting to @{username}…"));
        let reason = connection::follow(&username, &mut session);
        session.finish(&reason);
    }
}

/// Two copies with the same settings would overwrite each other's, and read every message twice. The file stays locked
/// while the app is open, however it ends. Err: the port of the one that was already open.
fn only_copy(port: u16) -> Result<Option<std::fs::File>, u16> {
    let folder = paths::config();
    // Apart: on Windows nobody can read a locked file.
    let note = folder.join("open-port");
    let Ok(file) = std::fs::File::create(folder.join("open")) else { return Ok(None) };
    for _ in 0..10 {
        match file.try_lock() {
            Ok(()) => {
                _ = std::fs::write(&note, port.to_string());
                return Ok(Some(file));
            }
            Err(std::fs::TryLockError::WouldBlock) => {}
            // Some network drives have no locks: better without this than without the app.
            Err(_) => return Ok(None),
        }
        // It may be closing, or still opening.
        let other = std::fs::read_to_string(&note).ok().and_then(|t| t.trim().parse().ok()).unwrap_or(port);
        if already_open(other) {
            return Err(other);
        }
        std::thread::sleep(Duration::from_millis(300));
    }
    Err(port)
}

/// Opening it twice is how people look for the panel they closed.
fn show_the_other(port: u16) {
    let panel = format!("http://127.0.0.1:{port}");
    console(&format!("It was already open. Panel: {panel}"));
    #[cfg(windows)]
    if window::show_the_other(port) {
        return;
    }
    #[cfg(windows)]
    console("Its window does not answer: it opens in the browser.");
    open_browser(&panel);
}

/// Whether what uses that port is this app, even if it has a password.
fn already_open(port: u16) -> bool {
    let attempt = || -> std::io::Result<Vec<u8>> {
        let mut c = TcpStream::connect(("127.0.0.1", port))?;
        c.set_read_timeout(Some(Duration::from_secs(2)))?;
        c.write_all(b"GET /manifest.json HTTP/1.1\r\nHost: 127.0.0.1\r\n\r\n")?;
        let mut r = Vec::new();
        c.take(4096).read_to_end(&mut r)?;
        Ok(r)
    };
    attempt().is_ok_and(|r| String::from_utf8_lossy(&r).contains("Cenzontle Live"))
}

fn open_browser(url: &str) {
    #[cfg(windows)]
    let mut command = {
        // With the full path: by name alone, Windows would first use a "rundll32.exe" sitting next to the app.
        let windows = std::env::var("SystemRoot").unwrap_or(r"C:\Windows".into());
        let mut c = std::process::Command::new(format!(r"{windows}\System32\rundll32.exe"));
        c.arg("url.dll,FileProtocolHandler");
        c
    };
    #[cfg(not(windows))]
    let mut command = std::process::Command::new("xdg-open");
    if std::env::var_os("SSL_CERT_FILE").is_some_and(|v| v == network::NO_CERTIFICATES) {
        // It was a setting for this app only.
        command.env_remove("SSL_CERT_FILE");
    }
    // If it cannot be opened, the address is already in the console.
    _ = command.arg(url).stdin(std::process::Stdio::null()).stdout(std::process::Stdio::null()).stderr(std::process::Stdio::null()).spawn();
}

/// For Stream Deck buttons, desktop shortcuts and scripts.
fn send_command(command: &str, port: u16, key: Option<&str>) -> Result<(), String> {
    // "obs-scene My game": what follows the command is its value.
    let (command, value) = command.split_once(' ').unwrap_or((command, ""));
    if !command.bytes().all(|b| b.is_ascii_lowercase() || b == b'-') {
        return Err(format!("The command “{command}” does not exist."));
    }
    let body = if value.is_empty() { String::new() } else { serde_json::json!({"value": value}).to_string() };
    let key = key.map(|c| format!("X-Password: {c}\r\n")).unwrap_or_default();
    let attempt = || -> std::io::Result<String> {
        let mut c = TcpStream::connect(("127.0.0.1", port))?;
        c.set_read_timeout(Some(Duration::from_secs(5)))?;
        write!(c, "POST /{command} HTTP/1.1\r\nHost: 127.0.0.1\r\nX-Panel: 1\r\nContent-Length: {}\r\n{key}\r\n{body}", body.len())?;
        let mut r = String::new();
        c.read_to_string(&mut r)?;
        Ok(r)
    };
    let r = attempt().map_err(|e| format!("The app does not answer on port {port} ({e}). Is it open?"))?;
    if r.starts_with("HTTP/1.1 200") { Ok(()) } else { Err(r.rsplit("\r\n").next().unwrap_or_default().into()) }
}

fn speak(state: &State) {
    let mut voices = Voices::empty();
    let mut wait = Voices::<Voice>::IDLE;
    loop {
        let message = state.queue.wait(wait);
        let c = state.config();
        // The automatic one also speaks when the voice is that of a device and nobody is listening.
        let automatic = |v: &str| v.is_empty() && c.voice == voice::DEVICE;
        let own = |v: &str| c.person_voices.iter().chain(&c.gift_voices).chain(Platform::ALL.map(|p| &c.platforms.of(p).voice)).any(|p| p.voice == v);
        wait = voices.close(Instant::now(), |v| v == c.voice || automatic(v) || own(v));
        let Some((message, hurry)) = message else {
            state.voice_ram(voices.ram());
            continue;
        };
        let in_overlay = plays_in_overlay(state, &c);
        if let Some(sound) = &message.sound {
            let volume = u16::from(c.sounds_volume.unwrap_or(c.volume)) * u16::from(sound.volume) / 100;
            match sound.read().and_then(|w| Audio::new(w, volume as u8, sound.pitch)) {
                Some(a) => play_out(state, "", a, in_overlay),
                None => state.failure(&format!("Could not open the sound {}.", sound.file)),
            }
        }
        if message.text.is_empty() {
            continue;
        }
        let spoken = text::pronounce(&message.text, &c.language, &c.pronunciation);
        let own_one = message.voice.as_ref().or_else(|| people::voice_for(message.from.as_ref()?, &c));
        let (speed, pitch) = own_one.map_or((c.speed, 1.0), |v| (v.speed, v.pitch));
        let speed = hurry * speed;
        // Without speakers, "automatic" is the voice of whoever listens: it costs nothing here.
        let is_device_voice = |v: &str| v == voice::DEVICE || v.is_empty() && state.no_speakers;
        // If the voice chosen for someone can't be used now, they are read with everyone's.
        let own_entry = own_one.map(|v| v.voice.as_str()).filter(|v| !v.is_empty() && *v != c.voice && (!is_device_voice(v) || state.someone_is_listening()));
        for which in own_entry.into_iter().chain([c.voice.as_str()]) {
            // On a computer with speakers, better its own voice than none.
            let nobody = is_device_voice(which) && !state.no_speakers && !cfg!(target_os = "android") && !state.someone_is_listening();
            if nobody {
                state.failure("The voice is playing on this computer because no other device is listening.");
            }
            let which = if nobody { "" } else { which };
            let language = voice::language_of(which, &c.language);
            let spoken = phonetics::spell(&text::readable(&spoken, language, &[], c.read_other_alphabets), language);
            if spoken.is_empty() {
                break;
            }
            if is_device_voice(which) {
                read_on_device(state, &message.text, spoken, speed, pitch);
                break;
            }
            let audio = voices.synthesize(which, &c.language, &spoken, speed, pitch);
            let audio = audio.and_then(|wav| Audio::new(wav, c.volume, 1.0).ok_or("The voice returned audio that can't be read.".into()));
            state.voice_ram(voices.ram());
            match audio {
                Ok(a) => {
                    play_out(state, &message.text, a, in_overlay);
                    break;
                }
                Err(e) => state.failure(&e),
            }
        }
    }
}

/// With the overlay closed, better out of the speakers than lost.
fn plays_in_overlay(state: &State, c: &Config) -> bool {
    if c.audio_in_overlay && !state.no_speakers && !state.someone_is_listening() {
        state.failure("The voice is playing on this computer because the “Audio” overlay is not open. Add its link in LIVE Studio or OBS, or untick that option in Voice.");
        return false;
    }
    c.audio_in_overlay || state.no_speakers
}

const NOBODY_LISTENING: &str = "Nobody is listening. On the phone or browser that will speak, tap “Play the voice here”.";

/// The "Audio" page or the Android app reads it with its system's voice, and tells us when it is done.
fn read_on_device(state: &State, text: &str, spoken: String, speed: f64, pitch: f64) {
    if !state.someone_is_listening() {
        return state.failure(NOBODY_LISTENING);
    }
    // Generous: it is only in case the device goes off in the middle of a message.
    let limit = Duration::from_secs(5) + Duration::from_millis((spoken.chars().count() as f64 * 150.0 / speed) as u64);
    state.start_reading(text, spoken, speed, pitch);
    state.queue.playing(limit);
    state.stop_speaking();
}

fn play_out(state: &State, text: &str, audio: Audio, in_overlay: bool) {
    if in_overlay && !state.someone_is_listening() {
        state.failure(NOBODY_LISTENING);
    }
    let audio = Arc::new(audio);
    state.start_speaking(text, audio.clone());
    if in_overlay {
        // Whoever plays it says when it ended. The margin is for finding out and downloading it, and in case it never
        // says so.
        let margin = if state.someone_is_listening() { 3000 } else { 500 };
        state.queue.playing(audio.duration + Duration::from_millis(margin));
    } else if let Err(e) = audio::play(&audio, &state.queue) {
        state.failure(&format!("Could not play the audio: {e}"));
    }
    state.stop_speaking();
}

#[cfg(test)]
mod tests {
    use super::*;

    /// While there is a pre-release, both are offered side by side; once it is out, only the release.
    #[test]
    fn the_readmes_offer_this_pre_release() {
        let version = env!("CARGO_PKG_VERSION");
        for readme in [include_str!("../README.md"), include_str!("../docs/es/README.md")] {
            let offered: Vec<_> = readme.split("/releases/download/v").skip(1).filter_map(|l| l.split('/').next()).collect();
            let expected = if version.contains('-') { vec![version; 4] } else { vec![] };
            assert_eq!(offered, expected, "the download table is not that of {version}");
            assert_eq!(readme.matches("/releases/latest/download/").count(), 4);
        }
    }

    #[test]
    fn help_matches_the_options() {
        let flags = HELP.split(|c: char| !c.is_ascii_lowercase() && c != '-').filter(|p| p.starts_with("--") && p.len() > 2);
        assert!(flags.clone().count() > 14);
        // This one prints and leaves.
        for flag in flags {
            assert!(read_options([flag, "80"].map(String::from).into_iter()).is_ok(), "{flag}");
        }
    }
}

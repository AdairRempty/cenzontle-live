//! Voice engines. None lives inside the app: each one is a separate process that closes after a while unused,
//! so all its RAM goes back to the system.
//!
//! - espeak-ng: robotic, one process per message.
//! - Windows voices and neural voices: this same app opened with --voice-child.

use crate::{downloads, neural::Neural};
use serde_json::{Value, json};
use std::io::{BufRead, Read, Write};
use std::process::{Child, ChildStdin, ChildStdout, Command, Stdio};
use std::time::{Duration, Instant};

pub const ROBOT: &str = "robot";
/// The one of the phone or browser that listens: this app does not synthesize it.
pub const DEVICE: &str = "device";
/// Prefix of the downloaded neural voices.
pub const NEURAL: &str = "piper:";

pub enum Voice {
    Espeak(String),
    VoiceChild(VoiceChild),
}

/// The language that voice speaks: a downloaded one says so in its name; the rest are of the live's.
pub fn language_of<'a>(name: &'a str, live: &'a str) -> &'a str {
    name.strip_prefix(NEURAL).and_then(|v| v.split('_').next()).unwrap_or(live)
}

impl Voice {
    /// `name`: "" picks the best there is for `language` ("es", "en"...); "robot" is espeak-ng; "piper:..." a
    /// downloaded one, and anything else, the name of a system voice.
    pub fn new(name: &str, language: &str) -> Result<Self, String> {
        if let Some(voice) = name.strip_prefix(NEURAL) {
            downloads::folder_of(voice)?;
            return VoiceChild::open(name).map(Voice::VoiceChild);
        }
        if name.is_empty()
            && let Some((chosen, _)) = automatic(language)
        {
            return Self::new(&chosen, language);
        }
        #[cfg(windows)]
        if name != ROBOT && !name.is_empty() {
            // The parent chooses it so it can report problems; the child only opens it.
            return match choose_from_windows(name, language) {
                Some(n) => VoiceChild::open(&n).map(Voice::VoiceChild),
                None => Err(format!("Windows has no voice called “{name}”.")),
            };
        }
        if has_espeak() {
            return Ok(Voice::Espeak(if name == ROBOT { espeak_code(language).into() } else { name.into() }));
        }
        Err(NO_VOICE.into())
    }

    /// Returns a WAV.
    pub fn synthesize(&mut self, text: &str, speed: f64, pitch: f64) -> Result<Vec<u8>, String> {
        match self {
            Voice::Espeak(voice) => synthesize_espeak(voice, text, speed, pitch),
            Voice::VoiceChild(h) => h.synthesize(text, speed, pitch),
        }
    }
}

/// The open voices. A neural one takes 70 to 120 MB and almost 2 s of CPU to open: with two at a time, the
/// usual one and a person's alternate without opening one for each message. A third takes the place of the
/// least recently used, and each one closes on its own.
pub struct Voices<V = Voice>(Vec<Opened<V>>);

struct Opened<V> {
    /// As it was asked for, and in which language.
    name: (String, String),
    /// If it could not be opened, why: that way it is not tried with every message.
    voice: Result<V, String>,
    used: Instant,
}

impl<V> Voices<V> {
    const MAX: usize = 2;
    /// Unused for this long, a voice closes and gives back its RAM.
    pub const IDLE: Duration = Duration::from_secs(45);

    pub fn empty() -> Self {
        Voices(vec![])
    }

    fn set(&mut self, name: &str, language: &str, now: Instant, open: impl FnOnce() -> Result<V, String>) -> Result<&mut V, String> {
        // The one just used goes last.
        let open = match self.0.iter().position(|a| a.name.0 == name && a.name.1 == language) {
            Some(i) => self.0.remove(i),
            None => {
                // Close before opening: that way there are never three in RAM.
                self.0.drain(..self.0.len().saturating_sub(Self::MAX - 1));
                Opened { name: (name.into(), language.into()), voice: open(), used: now }
            }
        };
        let used = if open.voice.is_ok() { now } else { open.used };
        self.0.push(Opened { used, ..open });
        self.0.last_mut().unwrap().voice.as_mut().map_err(|e| e.clone())
    }

    /// Closes those unused for a long time and those that no longer `work`. Returns how long until it has to
    /// look again.
    pub fn close(&mut self, now: Instant, works: impl Fn(&str) -> bool) -> Duration {
        self.0.retain(|a| now - a.used < Self::IDLE && works(&a.name.0));
        self.0.iter().map(|a| Self::IDLE - (now - a.used)).min().unwrap_or(Self::IDLE)
    }
}

impl Voices {
    pub fn synthesize(&mut self, name: &str, language: &str, text: &str, speed: f64, pitch: f64) -> Result<Vec<u8>, String> {
        let voice = self.set(name, language, Instant::now(), || Voice::new(name, language))?;
        let r = voice.synthesize(text, speed, pitch);
        if r.is_err() {
            self.0.pop(); // with the next message it is opened again
        }
        r.map_err(|e| format!("Could not read a message: {e}"))
    }

    /// MB of RAM they take right now. None if there are none.
    pub fn ram(&self) -> Option<u64> {
        self.0.iter().filter_map(|a| if let Ok(Voice::VoiceChild(h)) = &a.voice { h.ram() } else { None }).reduce(|a, b| a + b)
    }
}

/// (name, language) of each Windows voice. We ask a process that closes right away: querying them from the app
/// would leave the Windows speech system loaded forever.
#[cfg(windows)]
fn windows_voices() -> Vec<(String, String)> {
    let output = std::env::current_exe()
        .and_then(|exe| without_window(&mut Command::new(exe)).arg("--voices-child").stdin(Stdio::null()).stderr(Stdio::null()).output());
    let text = output.map(|s| String::from_utf8_lossy(&s.stdout).into_owned()).unwrap_or_default();
    text.lines().filter_map(|l| l.split_once('\t')).map(|(n, i)| (n.into(), i.into())).collect()
}

/// What the `windows_voices` process answers.
#[cfg(windows)]
pub fn list_for_parent() {
    windows_voice::list().unwrap_or_default().iter().for_each(|(name, language)| println!("{name}\t{language}"));
}

/// Full name of the first voice that matches; with an empty `name`, the first one of the language.
#[cfg(windows)]
fn choose_from_windows(name: &str, language: &str) -> Option<String> {
    let works = |(n, i): &(String, String)| {
        if name.is_empty() { i.to_lowercase().split('-').next() == Some(language) } else { n.to_lowercase().contains(&name.to_lowercase()) }
    };
    windows_voices().into_iter().find(works).map(|(n, _)| n)
}

/// The one used if the user chose none, and whether it speaks `language`.
pub fn automatic(language: &str) -> Option<(String, bool)> {
    if let Some(fits) = automatic_for(language) {
        return Some((fits, true));
    }
    // An odd accent is better than silence: the panel says so and offers a voice of the language.
    #[cfg(windows)]
    if let Some((name, _)) = windows_voices().into_iter().next() {
        return Some((name, false));
    }
    None
}

fn automatic_for(language: &str) -> Option<String> {
    #[cfg(windows)]
    if let Some(n) = choose_from_windows("", language) {
        return Some(n);
    }
    if has_espeak() {
        return Some(ROBOT.into());
    }
    // Last option before giving up: any downloaded voice in that language.
    downloads::installed().iter().find(|v| v.split('_').next() == Some(language)).map(|v| format!("{NEURAL}{v}"))
}

/// Names accepted by `Voice::new`, each with its language: "es-MX". The robotic one speaks them all: "".
pub fn available() -> Vec<(String, String)> {
    let language = |v: &str| v.split('-').next().unwrap_or_default().replace('_', "-");
    let mut voices: Vec<_> = downloads::installed().iter().map(|v| (format!("{NEURAL}{v}"), language(v))).collect();
    #[cfg(windows)]
    voices.extend(windows_voices());
    if has_espeak() {
        voices.push((ROBOT.into(), String::new()));
    }
    voices
}

#[cfg(windows)]
const NO_VOICE: &str = "There is no voice in your language. Download one from the panel or add it in Settings > Time & language > Speech > Add voices.";
#[cfg(not(windows))]
const NO_VOICE: &str = "There is no voice in your language. Download one from the panel or install espeak-ng, e.g. “sudo apt install espeak-ng”.";

/// For "robot", the Latin American, US and Brazilian accents are preferred.
fn espeak_code(language: &str) -> &str {
    match language {
        "es" => "es-419",
        "en" => "en-us",
        "pt" => "pt-br",
        "zh" => "cmn",
        "no" => "nb",
        other => other,
    }
}

/// On Windows, a console program opened by the app would flash a black window with every message.
fn without_window(c: &mut Command) -> &mut Command {
    #[cfg(windows)]
    std::os::windows::process::CommandExt::creation_flags(c, 0x0800_0000); // CREATE_NO_WINDOW
    c
}

fn espeak() -> Command {
    // The Windows installer does not add it to the PATH.
    #[cfg(windows)]
    if let Some(path) = std::env::var_os("ProgramFiles").map(|p| std::path::Path::new(&p).join("eSpeak NG").join("espeak-ng.exe"))
        && path.exists()
    {
        return Command::new(path);
    }
    Command::new("espeak-ng")
}

fn has_espeak() -> bool {
    !cfg!(target_os = "android")
        && without_window(&mut espeak()).arg("--version").stdout(Stdio::null()).stderr(Stdio::null()).status().is_ok_and(|s| s.success())
}

fn synthesize_espeak(voice: &str, text: &str, speed: f64, pitch: f64) -> Result<Vec<u8>, String> {
    let words_per_minute = ((165.0 * speed) as u32).clamp(80, 450).to_string();
    let pitch = ((50.0 * pitch) as u32).min(99).to_string();
    let mut process = without_window(&mut espeak())
        .args(["-b", "1", "--stdin", "--stdout", "-v", voice, "-s", &words_per_minute, "-p", &pitch])
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()
        .map_err(|e| format!("espeak-ng: {e}"))?;
    // The text goes through standard input, so it can never be taken for an option. espeak-ng reads it whole
    // before writing anything, so this does not block.
    let written = process.stdin.take().unwrap().write_all(text.as_bytes());
    let output = process.wait_with_output().map_err(|e| e.to_string())?;
    if !output.status.success() || output.stdout.is_empty() {
        return Err(format!("espeak-ng could not read with the voice “{voice}”"));
    }
    written.map(|_| output.stdout).map_err(|e| e.to_string())
}

/// This same app acting as the engine. It receives lines {"text", "speed", "pitch"} and answers each one with a
/// byte (1 = ok), the length in 4 bytes and the WAV or the error message.
pub struct VoiceChild {
    process: Child,
    input: ChildStdin,
    output: ChildStdout,
}

const MAX_RESPONSE: u32 = 256 * 1024 * 1024;

impl VoiceChild {
    fn open(voice: &str) -> Result<Self, String> {
        let program = std::env::current_exe().map_err(|e| e.to_string())?;
        let mut process = Command::new(program)
            .args(["--voice-child", voice])
            // On Linux, make it give the system back the large memory it frees instead of keeping it.
            .env("MALLOC_MMAP_THRESHOLD_", "131072")
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::null())
            .spawn()
            .map_err(|e| format!("Could not open the voice engine: {e}"))?;
        let (input, output) = (process.stdin.take().unwrap(), process.stdout.take().unwrap());
        Ok(VoiceChild { process, input, output })
    }

    fn synthesize(&mut self, text: &str, speed: f64, pitch: f64) -> Result<Vec<u8>, String> {
        let mut exchange = || -> std::io::Result<(bool, Vec<u8>)> {
            writeln!(self.input, "{}", json!({"text": text, "speed": speed, "pitch": pitch}))?;
            let mut header = [0u8; 5];
            self.output.read_exact(&mut header)?;
            let length = u32::from_le_bytes([header[1], header[2], header[3], header[4]]);
            if length > MAX_RESPONSE {
                return Err(std::io::ErrorKind::InvalidData.into());
            }
            let mut data = vec![0; length as usize];
            self.output.read_exact(&mut data)?;
            Ok((header[0] == 1, data))
        };
        match exchange() {
            Ok((true, wav)) => Ok(wav),
            Ok((false, error)) => Err(String::from_utf8_lossy(&error).into_owned()),
            Err(_) => Err("the voice engine closed unexpectedly".into()),
        }
    }

    /// MB of RAM it takes right now.
    pub fn ram(&self) -> Option<u64> {
        crate::memory::measure_process(self.process.id())
    }
}

impl Drop for VoiceChild {
    fn drop(&mut self) {
        _ = self.process.kill();
        _ = self.process.wait();
    }
}

/// (text, speed, pitch) -> WAV
type Engine = Box<dyn Fn(&str, f64, f64) -> Result<Vec<u8>, String>>;

/// Child side. Ends when the app closes the input, even if it crashed.
pub fn be_child(voice: &str) -> std::io::Result<()> {
    let engine: Result<Engine, String> = if let Some(v) = voice.strip_prefix(NEURAL) {
        Neural::new(v).map(|n| Box::new(move |t: &str, v: f64, _| n.synthesize(t, v as f32)) as Engine)
    } else {
        open_from_system(voice)
    };
    let mut output = std::io::stdout().lock();
    for line in std::io::stdin().lock().lines() {
        let v: Value = serde_json::from_str(&line?)?;
        let number = |k: &str| v[k].as_f64().unwrap_or(1.0);
        let r = engine.as_ref().map_err(String::clone).and_then(|m| m(v["text"].as_str().unwrap_or_default(), number("speed"), number("pitch")));
        let (ok, data) = match r {
            Ok(wav) => (1u8, wav),
            Err(e) => (0, e.into_bytes()),
        };
        output.write_all(&[ok])?;
        output.write_all(&(data.len() as u32).to_le_bytes())?;
        output.write_all(&data)?;
        output.flush()?;
    }
    Ok(())
}

#[cfg(windows)]
fn open_from_system(voice: &str) -> Result<Engine, String> {
    let s = windows_voice::Synthesizer::new(voice).map_err(|e| e.to_string())?;
    Ok(Box::new(move |t, v, pitch| s.synthesize(t, v, pitch).map_err(|e| e.to_string())))
}

#[cfg(not(windows))]
fn open_from_system(voice: &str) -> Result<Engine, String> {
    Err(format!("The voice “{voice}” does not exist."))
}

/// The voices Windows already ships (the accessibility ones).
#[cfg(windows)]
mod windows_voice {
    use windows::Media::SpeechSynthesis::SpeechSynthesizer;
    use windows::Storage::Streams::DataReader;
    use windows::Win32::Foundation::E_INVALIDARG;
    use windows::core::Result;

    pub struct Synthesizer(SpeechSynthesizer);

    /// (name, language)
    pub fn list() -> Result<Vec<(String, String)>> {
        SpeechSynthesizer::AllVoices()?.into_iter().map(|v| Ok((v.DisplayName()?.to_string_lossy(), v.Language()?.to_string_lossy()))).collect()
    }

    impl Synthesizer {
        pub fn new(name: &str) -> Result<Self> {
            for v in SpeechSynthesizer::AllVoices()? {
                if v.DisplayName()?.to_string_lossy() == name {
                    let s = SpeechSynthesizer::new()?;
                    s.SetVoice(&v)?;
                    return Ok(Synthesizer(s));
                }
            }
            Err(E_INVALIDARG.into())
        }

        pub fn synthesize(&self, text: &str, speed: f64, pitch: f64) -> Result<Vec<u8>> {
            let options = self.0.Options()?;
            options.SetSpeakingRate(speed.clamp(0.5, 6.0))?;
            options.SetAudioPitch(pitch.clamp(0.0, 2.0))?;
            let stream = self.0.SynthesizeTextToStreamAsync(&text.into())?.join()?;
            let n = stream.Size()? as u32;
            let reader = DataReader::CreateDataReader(&stream.GetInputStreamAt(0)?)?;
            reader.LoadAsync(n)?.join()?;
            let mut wav = vec![0u8; n as usize];
            reader.ReadBytes(&mut wav)?;
            Ok(wav)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn two_voices_alternate_without_reopening() {
        let (mut voices, start) = (Voices::<usize>::empty(), Instant::now());
        let sec = |s| start + Duration::from_secs(s);
        let mut times = 0;
        let mut set = |voices: &mut Voices<usize>, name: &str, s| {
            let open = || {
                times += 1;
                Ok(times)
            };
            *voices.set(name, "es", sec(s), open).unwrap()
        };
        for s in 0..10 {
            assert_eq!((set(&mut voices, "normal", s), set(&mut voices, "ana", s)), (1, 2));
        }
        // A third one closes the least recently used, not the usual one.
        set(&mut voices, "normal", 10);
        assert_eq!((set(&mut voices, "beto", 10), voices.0.len()), (3, 2));
        assert_eq!((set(&mut voices, "normal", 30), set(&mut voices, "ana", 31)), (1, 4));

        assert_eq!(voices.close(sec(35), |_| true), Duration::from_secs(40));
        assert_eq!(voices.close(sec(75), |_| true), Duration::from_secs(1)); // only "ana" is left
        assert_eq!(voices.0.len(), 1);
        assert_eq!(voices.close(sec(75), |v| v == "other"), Voices::<usize>::IDLE);

        // One that can't be opened is tried again, but not with every message.
        assert!(voices.set("x", "es", sec(100), || Err("none".into())).is_err());
        assert!(voices.set("x", "es", sec(144), || Ok(9)).is_err());
        voices.close(sec(145), |_| true);
        assert_eq!(voices.set("x", "es", sec(145), || Ok(9)), Ok(&mut 9));
    }
}

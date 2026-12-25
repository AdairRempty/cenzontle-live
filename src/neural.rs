//! Reads text with a Piper voice using sherpa-onnx, loaded at run time: whoever does not use these voices pays
//! neither disk nor RAM for them. Only used inside the child process.

use crate::{audio, downloads, paths};
use libloading::{Library, Symbol};
use std::ffi::{CString, c_char, c_void};
use std::path::Path;

/// The engine needs more RAM the longer the chunk is. Measured with es_MX-claude-high: 190 MB with chunks of 80
/// characters and 420 MB with phrases of 240.
const MAX_CHUNK: usize = 80;

/// Make it give back the RAM after each chunk instead of keeping it for the next one. Measured with
/// es_ES-davefx_v2-medium: 107 MB between messages instead of 221, and 180 instead of 223 while speaking.
const SETTINGS: &str = "EnableCpuMemArena=0\n";

// Exact copy of sherpa-onnx 1.13.8's c-api.h. What is not used is set to zero.
#[repr(C)]
struct Vits {
    model: *const c_char,
    lexicon: *const c_char,
    tokens: *const c_char,
    data_dir: *const c_char,
    noise_scale: f32,
    noise_scale_w: f32,
    length_scale: f32,
    dict_dir: *const c_char,
}

#[repr(C)]
struct Matcha([*const c_char; 5], [f32; 2], *const c_char);
#[repr(C)]
struct Kokoro([*const c_char; 4], f32, [*const c_char; 3]);
#[repr(C)]
struct Kitten([*const c_char; 4], f32);
#[repr(C)]
struct Zipvoice([*const c_char; 6], [f32; 4]);
#[repr(C)]
struct Pocket([*const c_char; 7], i32);

#[repr(C)]
struct Config {
    vits: Vits,
    num_threads: i32,
    debug: i32,
    provider: *const c_char,
    matcha: Matcha,
    kokoro: Kokoro,
    kitten: Kitten,
    zipvoice: Zipvoice,
    pocket: Pocket,
    supertonic: [*const c_char; 7],
    rule_fsts: *const c_char,
    max_num_sentences: i32,
    rule_fars: *const c_char,
    silence_scale: f32,
}

#[repr(C)]
struct Audio {
    samples: *const f32,
    n: i32,
    sample_rate: i32,
}

type Create = unsafe extern "C" fn(*const Config) -> *const c_void;
type Generate = unsafe extern "C" fn(*const c_void, *const c_char, i32, f32) -> *const Audio;
type Free = unsafe extern "C" fn(*const Audio);

pub struct Neural {
    engine: *const c_void,
    generate: Generate,
    release: Free,
    speaker: i32,
    // They are never unloaded: the whole process ends when the voice is no longer used.
    _libraries: [Library; 2],
}

fn open(path: &Path) -> Result<Library, String> {
    unsafe {
        // RTLD_GLOBAL: the second library looks for the first one among those already loaded.
        #[cfg(unix)]
        let l = {
            use libloading::os::unix::{Library, RTLD_GLOBAL, RTLD_NOW};
            Library::open(Some(path), RTLD_NOW | RTLD_GLOBAL).map(Into::into)
        };
        #[cfg(not(unix))]
        let l = Library::new(path);
        l.map_err(|e| format!("Could not load the voice engine: {e}"))
    }
}

impl Neural {
    pub fn new(voice: &str) -> Result<Self, String> {
        let folder = downloads::folder_of(voice)?;
        let is_onnx = |r: &std::path::PathBuf| r.extension().is_some_and(|e| e == "onnx");
        let model = std::fs::read_dir(&folder).ok().and_then(|d| d.flatten().map(|e| e.path()).find(is_onnx));
        let own_one = folder.join("espeak-ng-data");
        let (tokens, data) = (folder.join("tokens.txt"), if own_one.is_dir() { own_one } else { downloads::pronunciation() });
        // With a missing file the engine gives no warning: the process crashes.
        let (Some(model), true, true) = (model, tokens.is_file(), data.is_dir()) else {
            return Err(format!("The voice “{voice}” is damaged: delete it and download it again."));
        };

        let lib = downloads::engine_folder().join("lib");
        let (onnx, api) = if cfg!(windows) { ("onnxruntime.dll", "sherpa-onnx-c-api.dll") } else { ("libonnxruntime.so", "libsherpa-onnx-c-api.so") };
        let libraries = [open(&lib.join(onnx))?, open(&lib.join(api))?];

        // The settings can only be given in a file, and if the engine can't read it, it crashes.
        let settings = paths::voices().join("engine-settings.txt");
        let ready = std::fs::read(&settings).is_ok_and(|t| t == SETTINGS.as_bytes()) || std::fs::write(&settings, SETTINGS).is_ok();
        let provider = if ready { format!("cpu:{}", settings.display()) } else { "cpu".into() };
        let provider = CString::new(provider).map_err(|e| e.to_string())?;
        // How much pitch and rhythm vary: each voice brings what whoever trained it recommends.
        let json: serde_json::Value = std::fs::read(format!("{}.json", model.display())).ok().and_then(|t| serde_json::from_slice(&t).ok()).unwrap_or_default();
        let variation = |key: &str, fallback: f32| json["inference"][key].as_f64().map_or(fallback, |v| v as f32);

        let c = |r: &Path| CString::new(r.to_string_lossy().as_bytes()).map_err(|e| e.to_string());
        let (model, tokens, data) = (c(&model)?, c(&tokens)?, c(&data)?);
        unsafe {
            let symbol = |n: &'static str| move |e: libloading::Error| format!("The voice engine is missing {n}: {e}");
            let create: Symbol<Create> = libraries[1].get(b"SherpaOnnxCreateOfflineTts\0").map_err(symbol("create"))?;
            let generate: Generate = *libraries[1].get(b"SherpaOnnxOfflineTtsGenerate\0").map_err(symbol("generate"))?;
            let release: Free = *libraries[1].get(b"SherpaOnnxDestroyOfflineTtsGeneratedAudio\0").map_err(symbol("release"))?;

            // All pointers and numbers: zero is a valid value for what is not used.
            let mut config: Config = std::mem::zeroed();
            config.vits.model = model.as_ptr();
            config.vits.tokens = tokens.as_ptr();
            config.vits.data_dir = data.as_ptr();
            config.vits.noise_scale = variation("noise_scale", 0.667);
            config.vits.noise_scale_w = variation("noise_w", 0.8);
            config.vits.length_scale = 1.0;
            // One thread: two answer barely sooner and use more CPU, which the game needs.
            config.num_threads = 1;
            config.provider = provider.as_ptr();
            config.max_num_sentences = 1;
            config.silence_scale = 0.2;
            let engine = create(&config);
            if engine.is_null() {
                return Err(format!("The engine could not open the voice “{voice}”."));
            }
            Ok(Neural { engine, generate, release, speaker: downloads::speaker(voice), _libraries: libraries })
        }
    }

    pub fn synthesize(&self, text: &str, speed: f32) -> Result<Vec<u8>, String> {
        let mut samples: Vec<i16> = vec![];
        let mut sample_rate = 0;
        for chunk in chunk(text) {
            let Ok(chunk) = CString::new(chunk) else { continue };
            unsafe {
                let audio = (self.generate)(self.engine, chunk.as_ptr(), self.speaker, speed);
                if audio.is_null() {
                    continue;
                }
                let a = &*audio;
                if !a.samples.is_null() && a.n > 0 {
                    sample_rate = a.sample_rate as u32;
                    let s = std::slice::from_raw_parts(a.samples, a.n as usize);
                    samples.extend(s.iter().map(|m| (m.clamp(-1.0, 1.0) * 32767.0) as i16));
                }
                (self.release)(audio);
            }
        }
        if samples.is_empty() { Err("the voice generated no audio".into()) } else { Ok(audio::make_wav(&samples, sample_rate)) }
    }
}

/// Cuts at the last punctuation mark that fits; if there is none, at the last space; otherwise, right there.
fn chunk(text: &str) -> Vec<String> {
    let mut chunks = vec![];
    let mut rest: Vec<char> = text.chars().collect();
    while rest.len() > MAX_CHUNK {
        let window = &rest[..MAX_CHUNK];
        let cut = window
            .iter()
            .rposition(|c| ".,;:!?".contains(*c))
            .filter(|i| *i >= MAX_CHUNK / 3)
            .or_else(|| window.iter().rposition(|c| *c == ' '))
            .map_or(MAX_CHUNK, |i| i + 1);
        let continues = rest.split_off(cut);
        chunks.push(rest.iter().collect::<String>().trim().to_string());
        rest = continues;
    }
    chunks.push(rest.iter().collect::<String>().trim().to_string());
    chunks.retain(|t| !t.is_empty());
    chunks
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn chunks_within_the_limit_and_nothing_lost() {
        for text in ["ñ".repeat(200), "a short phrase".into(), "palabras, muchas palabras ".repeat(12), String::new()] {
            let chunks = chunk(&text);
            assert!(chunks.iter().all(|t| !t.is_empty() && t.chars().count() <= MAX_CHUNK));
            let letters = |s: &str| s.chars().filter(|c| *c != ' ').collect::<String>();
            assert_eq!(letters(&chunks.concat()), letters(&text));
        }
    }

    #[test]
    #[cfg(target_pointer_width = "64")]
    fn layout_as_in_c() {
        assert_eq!((size_of::<Vits>(), size_of::<Matcha>(), size_of::<Kokoro>(), size_of::<Kitten>()), (56, 56, 64, 40));
        assert_eq!((size_of::<Zipvoice>(), size_of::<Pocket>(), std::mem::offset_of!(Config, rule_fsts)), (64, 64, 416));
    }
}

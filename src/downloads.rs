//! Neural voices (Piper) downloaded on demand, and the engine that reads them (sherpa-onnx). Everything is
//! checked against the SHA-256 built into the app before it is used.

use crate::protobuf::Writer;
use crate::{network, paths};
use bzip2::read::BzDecoder;
use serde_json::Value;
use sha2::{Digest, Sha256};
use std::fs::{self, File};
use std::io::{self, BufReader, Write};
use std::path::{Path, PathBuf};
use std::sync::Mutex;
use std::time::{Duration, Instant};

/// One voice per line, with its data separated by tabs. There are two kinds:
/// - sherpa-onnx package: "language_REGION-name-quality[-int8]", MB to download and sha256.
/// - Standalone, as Piper publishes it: name, MB to download, sha256 of the .onnx, sha256 of the .onnx.json, address
///   without extension (with a fixed revision), espeak-ng voice that pronounces it and speaker number.
///
/// Piper retrained some voices without the restricted recordings and kept the same name. Here the new ones have
/// a different name ("_v2") so that nobody confuses the licence of one with the other's.
const CATALOG: &str = include_str!("voices.tsv");
/// Lines "voice without -int8 (tab) use (tab) licence". `use` says whether you can earn money with it, looking
/// also at the voices it was made from, which is what their cards don't tell:
/// - "yes", "credit": the whole chain allows it; in the second case, giving credit.
/// - "base": its licence allows it, but it was fine-tuned from lessac or ryan, which don't.
/// - "doubt": it is not known which voice it was made from or who owns the recordings.
/// - "no": its licence forbids it.
/// - "credit_base", "yes_doubt": like "base" and "doubt", but its own licence allows it and the project accepts
///   that: they are offered together with their note.
///
/// With "credit", `licence` is what has to be copied: work, author, address and licence, also those of the base
/// voice.
///
/// Sources: the MODEL_CARD of each voice and docs/COMMERCIAL_USE.md in OHF-Voice/piper1-gpl.
const LICENSES: &str = include_str!("licenses.tsv");
const SOURCE: &str = "https://github.com/k2-fsa/sherpa-onnx/releases/download";
/// Pronunciation rules of espeak-ng. Every package brings this same copy; standalone voices share it.
const PRONUNCIATION_HASH: &str = "4135ccf82e1f40613491c0874d4945ae9e9c7840933d8e25a6f9e003d9ebf533";
const PRONUNCIATION_MB: u32 = 7;

/// The layout of the structs in `neural.rs` is that of this exact version. Do not move to 2.x: it removed
/// espeak-ng, which these voices need.
const ENGINE_VERSION: &str = "1.13.8";
/// Its package, its sha256 and its MB.
#[cfg(all(windows, target_arch = "x86_64"))]
const ENGINE: Option<(&str, &str, u32)> = Some(("win-x64-shared-MT-Release-lib", "b8eedf41bd6d3779218887b48367bb7a3ece5aaa7667f01f69ee823a12b0a9e7", 8));
#[cfg(all(target_os = "linux", target_env = "gnu", target_arch = "x86_64"))]
const ENGINE: Option<(&str, &str, u32)> = Some(("linux-x64-shared-lib", "3892d184be41027e18165e67f549cd4e4cdd8dcd73ac5579e97afd55e14e30b6", 10));
#[cfg(all(target_os = "linux", target_env = "gnu", target_arch = "aarch64"))]
const ENGINE: Option<(&str, &str, u32)> = Some(("linux-aarch64-shared-cpu-lib", "fb98b80628a383909bf83626daca2e0d0ffc93bf1f7d222eaaa4282b388f072f", 13));
#[cfg(not(any(all(windows, target_arch = "x86_64"), all(target_os = "linux", target_env = "gnu", any(target_arch = "x86_64", target_arch = "aarch64")))))]
const ENGINE: Option<(&str, &str, u32)> = None;

#[derive(Clone, serde::Serialize)]
pub struct Progress {
    pub voice: String,
    /// Bytes of everything it needs. The total is what the catalog says, so it may end a little before or after.
    pub received: u64,
    pub total: u64,
    /// It has arrived and is being unpacked, which takes a few seconds.
    pub preparing: bool,
}

/// The number of the last download and how it goes, if it has not ended. Whichever has another number was cancelled.
static CURRENT: Mutex<(u64, Option<Progress>)> = Mutex::new((0, None));

pub fn progress() -> Option<Progress> {
    CURRENT.lock().unwrap().1.clone()
}

/// The one in progress stops as soon as something else arrives. If the network left it waiting, that may take long: meanwhile, another
/// one can already start.
pub fn cancel() {
    let mut current = CURRENT.lock().unwrap();
    *current = (current.0 + 1, None);
}

/// Notes the bytes that one has, or that there is nothing left to arrive. False if it was cancelled.
fn advance(job: u64, received: Option<u64>) -> bool {
    let (last, progress) = &mut *CURRENT.lock().unwrap();
    if let Some(p) = progress.as_mut().filter(|_| *last == job) {
        (p.received, p.preparing) = (received.unwrap_or(p.received), received.is_none());
    }
    *last == job
}

/// Whether there is an engine for this system. Android does not need it: it already ships good offline voices.
pub fn available() -> bool {
    ENGINE.is_some()
}

pub fn catalog() -> impl Iterator<Item = &'static str> {
    CATALOG.lines().filter_map(|l| Some(l.split_once('\t')?.0))
}

/// The MB that each voice of the catalog would download now: the first one also brings the engine.
pub fn sizes() -> impl Iterator<Item = u32> {
    let engine = ENGINE.filter(|_| !engine_is_complete(&engine_folder())).map_or(0, |(.., mb)| mb);
    let rules = if pronunciation().is_dir() { 0 } else { PRONUNCIATION_MB };
    CATALOG.lines().map(move |l| {
        let mut data = l.split('\t').skip(1);
        let own: u32 = data.next().and_then(|mb| mb.parse().ok()).unwrap_or(0);
        own + engine + if data.count() > 1 { rules } else { 0 }
    })
}

/// (usage, license). See `LICENSES`.
pub fn license(voice: &str) -> (&'static str, &'static str) {
    let base = voice.strip_suffix("-int8").unwrap_or(voice);
    let mut rows = LICENSES.lines().filter_map(|l| l.split_once('\t'));
    rows.find(|(v, _)| *v == base).and_then(|(_, rest)| rest.split_once('\t')).unwrap_or(("doubt", ""))
}

fn record(voice: &str) -> Option<Vec<&'static str>> {
    CATALOG.lines().map(|l| l.split('\t').collect::<Vec<_>>()).find(|f| f[0] == voice)
}

/// Which speaker to use in voices that bring several.
pub fn speaker(voice: &str) -> i32 {
    record(voice).and_then(|f| f.get(6)?.parse().ok()).unwrap_or(0)
}

pub fn installed() -> Vec<String> {
    let folder = paths::voices();
    catalog().filter(|v| is_complete(&folder.join(v))).map(String::from).collect()
}

/// Whether nothing is missing: a voice deleted halfway keeps its folder.
fn is_complete(voice: &Path) -> bool {
    voice.join("tokens.txt").is_file() && fs::read_dir(voice).is_ok_and(|mut d| d.any(|f| f.is_ok_and(|f| f.path().extension().is_some_and(|e| e == "onnx"))))
}

/// Folder of an installed voice.
pub fn folder_of(voice: &str) -> Result<PathBuf, String> {
    let folder = paths::voices().join(voice);
    // Checking the catalog also prevents escaping the folder with "../".
    if record(voice).is_some() && folder.is_dir() { Ok(folder) } else { Err(format!("The voice “{voice}” is not downloaded.")) }
}

pub fn engine_folder() -> PathBuf {
    paths::engine().join(ENGINE_VERSION)
}

/// Its two libraries, in the order in which they have to be opened.
pub fn engine_files(folder: &Path) -> [PathBuf; 2] {
    let names = if cfg!(windows) { ["onnxruntime.dll", "sherpa-onnx-c-api.dll"] } else { ["libonnxruntime.so", "libsherpa-onnx-c-api.so"] };
    names.map(|name| folder.join("lib").join(name))
}

fn engine_is_complete(folder: &Path) -> bool {
    engine_files(folder).iter().all(|file| file.is_file())
}

/// The copy that standalone voices share.
pub fn pronunciation() -> PathBuf {
    paths::voices().join("espeak-ng-data")
}

/// Windows does not let go of the files while the engine has them open: it may wait for it to close.
pub fn delete(voice: &str) -> Result<(), String> {
    let folder = folder_of(voice)?;
    // All or nothing: renamed first, it is never left half deleted and still in the list.
    let discarded = folder.with_extension("deleted");
    _ = fs::remove_dir_all(&discarded);
    let limit = Instant::now() + Duration::from_secs(5);
    while let Err(e) = fs::rename(&folder, &discarded) {
        if Instant::now() > limit {
            return Err(format!("Could not delete the voice: {e}"));
        }
        std::thread::sleep(Duration::from_millis(100));
    }
    _ = fs::remove_dir_all(&discarded);
    Ok(())
}

/// Downloads a voice and, the first time, the engine. It takes a while: call it in its own thread. False if it was cancelled.
pub fn download(voice: &str) -> Result<bool, String> {
    let record = record(voice).ok_or("That voice does not exist.")?;
    let engine = ENGINE.ok_or("Downloadable voices are not available for this processor.")?;
    let megabytes = catalog().zip(sizes()).find(|(v, _)| *v == voice).map_or(0, |(_, mb)| mb);
    one_at_a_time(voice, u64::from(megabytes) * 1_000_000, |job| {
        [paths::voices(), paths::engine()].iter().for_each(|folder| clean(folder));
        // What an antivirus takes away does not come back by itself.
        if engine_folder().is_dir() && !engine_is_complete(&engine_folder()) {
            fs::remove_dir_all(engine_folder()).map_err(|e| format!("Could not download voice engine: {e}"))?;
        }
        install("voice engine", &engine_folder(), job, |c| {
            let url = format!("{SOURCE}/v{ENGINE_VERSION}/sherpa-onnx-v{ENGINE_VERSION}-{}.tar.bz2", engine.0);
            fetch_package(job, &url, engine.1, c)
        })?;
        let destination = paths::voices().join(voice);
        let &[_, _, hash, json_hash, url, espeak, _] = &record[..] else {
            discard_if_damaged(&destination)?;
            return install(voice, &destination, job, |c| fetch_package(job, &format!("{SOURCE}/tts-models/vits-piper-{voice}.tar.bz2"), record[2], c));
        };
        install("pronunciation rules", &pronunciation(), job, |c| {
            fetch_package(job, &format!("{SOURCE}/tts-models/espeak-ng-data.tar.bz2"), PRONUNCIATION_HASH, c)
        })?;
        discard_if_damaged(&destination)?;
        install(voice, &destination, job, |c| {
            fetch(job, &format!("{url}.onnx.json"), json_hash, &c.join("voice.onnx.json"))?;
            fetch(job, &format!("{url}.onnx"), hash, &c.join("voice.onnx"))?;
            adapt(c, espeak)
        })
    })
}

/// Does it if there is no other one in progress, giving it its number. False if it was cancelled meanwhile.
fn one_at_a_time(voice: &str, total: u64, download: impl FnOnce(u64) -> Result<(), String>) -> Result<bool, String> {
    let job = {
        let mut current = CURRENT.lock().unwrap();
        if current.1.is_some() {
            return Err("A download is already running.".into());
        }
        *current = (current.0 + 1, Some(Progress { voice: voice.into(), received: 0, total, preparing: false }));
        current.0
    };
    let r = download(job);
    let mut current = CURRENT.lock().unwrap();
    // What is in progress now, if anything, is another one. And how the cancelled one ended no longer matters to anyone.
    if current.0 != job {
        return Ok(false);
    }
    current.1 = None;
    r.map(|()| true)
}

/// What was left halfway if the app was closed. What a cancelled one still has open is deleted by itself when it ends.
fn clean(folder: &Path) {
    let halfway = |f: &fs::DirEntry| f.path().extension().is_some_and(|e| e == "download" || e == "deleted");
    fs::read_dir(folder).into_iter().flatten().flatten().filter(halfway).for_each(|f| _ = fs::remove_dir_all(f.path()));
}

/// Otherwise it would count as downloaded.
fn discard_if_damaged(voice: &Path) -> Result<(), String> {
    if voice.is_dir() && !is_complete(voice) { fs::remove_dir_all(voice).map_err(|e| format!("Could not delete the voice: {e}")) } else { Ok(()) }
}

fn install(what: &str, destination: &Path, job: u64, prepare: impl FnOnce(&Path) -> Result<(), String>) -> Result<(), String> {
    if destination.is_dir() {
        return Ok(());
    }
    // Prepared aside and renamed at the end: an interruption halfway leaves nothing half done. With its number, a cancelled one that has not
    // ended yet does not touch what belongs to the next one.
    let temporary = destination.with_extension(format!("{job}.download"));
    let r = fs::create_dir_all(&temporary)
        .map_err(|e| e.to_string())
        .and_then(|_| prepare(&temporary))
        .and_then(|_| if CURRENT.lock().unwrap().0 == job { Ok(()) } else { Err("cancelled".into()) })
        .and_then(|_| fs::rename(&temporary, destination).map_err(|e| e.to_string()));
    if r.is_err() {
        _ = fs::remove_dir_all(&temporary);
    }
    r.map_err(|e| format!("Could not download {what}: {e}"))
}

struct Hashing(File, Sha256);

impl Write for Hashing {
    fn write(&mut self, buf: &[u8]) -> io::Result<usize> {
        let n = self.0.write(buf)?;
        self.1.update(&buf[..n]);
        Ok(n)
    }

    fn flush(&mut self) -> io::Result<()> {
        self.0.flush()
    }
}

fn fetch(job: u64, url: &str, hash: &str, destination: &Path) -> Result<(), String> {
    let mut file = Hashing(File::create(destination).map_err(|e| e.to_string())?, Sha256::new());
    let before = progress().map_or(0, |p| p.received);
    network::download(url, &mut file, |received| advance(job, Some(before + received)))?;
    let actual: String = file.1.finalize().iter().map(|b| format!("{b:02x}")).collect();
    if actual == hash { Ok(()) } else { Err("the file arrived damaged or was modified".into()) }
}

fn fetch_package(job: u64, url: &str, hash: &str, folder: &Path) -> Result<(), String> {
    let package = folder.join("package");
    fetch(job, url, hash, &package)?;
    advance(job, None);
    extract(&package, folder).and_then(|_| fs::remove_file(package)).map_err(|e| e.to_string())
}

/// Leaves a standalone Piper voice the way sherpa-onnx expects it. It is what its
/// scripts/piper/add_meta_data.py does, but without opening the model.
fn adapt(folder: &Path, espeak: &str) -> Result<(), String> {
    let text = |e: io::Error| e.to_string();
    let json: Value = serde_json::from_slice(&fs::read(folder.join("voice.onnx.json")).map_err(text)?).map_err(|e| e.to_string())?;
    fs::write(folder.join("tokens.txt"), tokens(&json, espeak)).map_err(text)?;
    let mut model = File::options().append(true).open(folder.join("voice.onnx")).map_err(text)?;
    model.write_all(&metadata(&json, espeak)).map_err(text)
}

/// "symbol number" per line. Those with several letters (the diphthongs "aɪ", "eɪ", "aʊ"...) are left out:
/// sherpa-onnx crashes when it reads them and sends their letters separately. In Spanish that "ɪ" and that "ʊ"
/// hardly ever appear outside a diphthong and the voice does not know them: they sound better as the "j" in
/// «bien» and the "w" in «bueno». In phrases full of diphthongs, a speech recogniser gets half as many letters
/// wrong as without the change.
fn tokens(json: &Value, espeak: &str) -> String {
    let map = &json["phoneme_id_map"];
    let number = |s: &str| match s {
        "ɪ" if espeak.starts_with("es") => map["j"][0].clone(),
        "ʊ" if espeak.starts_with("es") => map["w"][0].clone(),
        _ => map[s][0].clone(),
    };
    let symbols = map.as_object().into_iter().flatten().map(|(s, _)| s);
    symbols.filter(|s| s.chars().count() == 1 && *s != "\n").map(|s| format!("{s} {}\n", number(s))).collect()
}

/// The data sherpa-onnx looks for inside the model. An .onnx is a protobuf message, where a repeated field can
/// be anywhere: appending them to the end of the file is enough.
fn metadata(json: &Value, espeak: &str) -> Vec<u8> {
    let (sample_rate, speakers) = (json["audio"]["sample_rate"].to_string(), json["num_speakers"].to_string());
    let data = [("comment", "piper"), ("language", espeak), ("voice", espeak), ("sample_rate", &sample_rate), ("n_speakers", &speakers)];
    // ModelProto.metadata_props = 14; StringStringEntryProto: key = 1, value = 2.
    let item = |(k, v): (&str, &str)| Writer::default().bytes(1, k.as_bytes()).bytes(2, v.as_bytes()).0;
    data.into_iter().fold(Writer::default(), |e, d| e.bytes(14, &item(d))).0
}

/// Extracts it, dropping the folder that wraps the whole package.
fn extract(package: &Path, folder: &Path) -> io::Result<()> {
    let mut tar = tar::Archive::new(BzDecoder::new(BufReader::new(File::open(package)?)));
    for item in tar.entries()? {
        let mut item = item?;
        let path: PathBuf = item.path()?.components().skip(1).collect();
        // Only regular files, with paths that do not leave the folder.
        let secure = path.components().all(|c| matches!(c, std::path::Component::Normal(_)));
        if !item.header().entry_type().is_file() || !secure || path.as_os_str().is_empty() {
            continue;
        }
        let destination = folder.join(path);
        fs::create_dir_all(destination.parent().unwrap())?;
        io::copy(&mut item, &mut File::create(destination)?)?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_half_deleted_voice_does_not_count() {
        let folder = std::env::temp_dir().join(format!("cenzontle-voice-{}", std::process::id()));
        fs::create_dir_all(&folder).unwrap();
        fs::write(folder.join("tokens.txt"), "").unwrap();
        assert!(!is_complete(&folder));
        fs::write(folder.join("voice.onnx"), "").unwrap();
        assert!(is_complete(&folder) && discard_if_damaged(&folder).is_ok() && folder.is_dir());
        fs::remove_file(folder.join("tokens.txt")).unwrap();
        assert!(!is_complete(&folder) && discard_if_damaged(&folder).is_ok() && !folder.exists());
    }

    #[test]
    fn an_engine_without_one_of_its_files_does_not_count() {
        let folder = std::env::temp_dir().join(format!("cenzontle-engine-{}", std::process::id()));
        fs::create_dir_all(folder.join("lib")).unwrap();
        let files = engine_files(&folder);
        files.iter().for_each(|file| fs::write(file, "").unwrap());
        assert!(engine_is_complete(&folder));
        fs::remove_file(&files[0]).unwrap();
        assert!(!engine_is_complete(&folder));
        fs::remove_dir_all(folder).unwrap();
    }

    #[test]
    fn valid_catalog() {
        assert!(catalog().count() > 300);
        for f in CATALOG.lines().map(|l| l.split('\t').collect::<Vec<_>>()) {
            assert!(f[0].contains('-') && f[1].parse().is_ok_and(|mb: u32| (5..=200).contains(&mb)) && f[2].len() == 64, "{f:?}");
            assert!(f.len() == 3 || f.len() == 7 && f[3].len() == 64 && f[4].starts_with("https://") && f[6].parse::<i32>().is_ok(), "{f:?}");
            assert_eq!(catalog().filter(|v| *v == f[0]).count(), 1, "repeated: {f:?}");
        }
        for voice in catalog() {
            let base = voice.strip_suffix("-int8").unwrap_or(voice);
            assert_eq!(LICENSES.lines().filter(|l| l.split('\t').next() == Some(base)).count(), 1, "{voice}");
            assert!(["yes", "credit", "credit_base", "yes_doubt", "base", "doubt", "no"].contains(&license(voice).0), "{voice}");
        }
        assert_eq!(license("es_ES-carlfm-x_low-int8"), ("yes", "Public domain"));
        assert_eq!(license("no-exists").0, "doubt");
        assert!(folder_of("../../etc").is_err());
        assert!(download("no-exists").is_err());
        assert!(sizes().count() == catalog().count() && sizes().all(|mb| mb >= 5));
        assert_eq!((speaker("es_ES-sharvard-medium"), speaker("no-exists")), (0, 0));
    }

    /// A download that the network leaves halfway: it says how far it is, only one goes at a time, and cancelling it frees the place at once.
    #[test]
    fn a_stuck_download_can_be_cancelled() {
        let folder = std::env::temp_dir().join(format!("cenzontle-download-{}", std::process::id()));
        _ = fs::remove_dir_all(&folder);
        let (listener, voice) = (std::net::TcpListener::bind("127.0.0.1:0").unwrap(), folder.join("ab_CD-voice-low"));
        let url = format!("http://{}/voice", listener.local_addr().unwrap());
        let file = |job, c: &Path| fetch(job, &url, "", &c.join("voice.onnx"));
        let start = || one_at_a_time("ab_CD-voice-low", 5_000_000, |job| install("voice", &voice, job, |c| file(job, c)));
        let until = |ready: &dyn Fn() -> bool| {
            (0..500).any(|_| {
                std::thread::sleep(Duration::from_millis(10));
                ready()
            })
        };
        std::thread::scope(|s| {
            let first = s.spawn(start);
            let mut c = listener.accept().unwrap().0;
            c.write_all(b"HTTP/1.1 200 OK\r\nContent-Length: 9\r\n\r\nhalf").unwrap();
            assert!(until(&|| progress().is_some_and(|p| p.received == 4)), "{:?}", progress().map(|p| p.received));
            let p = progress().unwrap();
            assert_eq!((p.voice.as_str(), p.total), ("ab_CD-voice-low", 5_000_000));
            assert_eq!(start().unwrap_err(), "A download is already running.");
            cancel();
            assert!(progress().is_none());

            // Another one, while the first is still waiting.
            let second = s.spawn(start);
            let mut other = listener.accept().unwrap().0;
            assert!(until(&|| fs::read_dir(&folder).unwrap().count() == 2));
            c.write_all(b" more").unwrap();
            assert_eq!(first.join().unwrap(), Ok(false), "it is not an error");
            assert_eq!(fs::read_dir(&folder).unwrap().count(), 1, "it takes away only what is its own");
            assert!(progress().is_some(), "the second one goes on");
            other.write_all(b"HTTP/1.1 200 OK\r\nContent-Length: 4\r\n\r\nbad!").unwrap();
            assert!(second.join().unwrap().unwrap_err().contains("damaged"));
        });
        assert!(progress().is_none() && fs::read_dir(&folder).unwrap().count() == 0);

        // What was left by an app that was closed halfway.
        for name in ["ab_CD-voice-low.7.download", "ab_CD-other-low.deleted", "ab_CD-other-low"] {
            fs::create_dir_all(folder.join(name)).unwrap();
        }
        clean(&folder);
        assert_eq!(fs::read_dir(&folder).unwrap().map(|f| f.unwrap().file_name()).collect::<Vec<_>>(), ["ab_CD-other-low"]);
        fs::remove_dir_all(folder).unwrap();
    }

    #[test]
    fn adapt_piper_voice() {
        let json = serde_json::json!({
            "audio": {"sample_rate": 22050}, "num_speakers": 2,
            "phoneme_id_map": {"_": [0], " ": [3], "a": [14], "j": [22], "ɪ": [74], "aɪ": [161], "\n": [9]},
        });
        assert_eq!(tokens(&json, "pt-br"), "  3\n_ 0\na 14\nj 22\nɪ 74\n");
        assert_eq!(tokens(&json, "es-419"), "  3\n_ 0\na 14\nj 22\nɪ 22\n");
        // The model is still a valid protobuf and the data reads as if onnx had written it.
        let mut model = Writer::default().integer(1, 8).bytes(7, b"grafo").0;
        model.extend(metadata(&json, "es-419"));
        let fields: Vec<_> = crate::protobuf::Fields(&model).collect();
        assert_eq!(fields.iter().map(|c| c.0).collect::<Vec<_>>(), [1, 7, 14, 14, 14, 14, 14]);
        let spoken: Vec<String> = fields[2..].iter().flat_map(|c| crate::protobuf::Fields(c.1.bytes()).map(|(_, v)| v.text())).collect();
        assert_eq!(spoken, ["comment", "piper", "language", "es-419", "voice", "es-419", "sample_rate", "22050", "n_speakers", "2"]);
    }

    #[test]
    fn extracting_never_leaves_the_folder() {
        let dir = std::env::temp_dir().join(format!("tts-extract-{}", std::process::id()));
        fs::create_dir_all(dir.join("d")).unwrap();
        let mut tar = tar::Builder::new(bzip2::write::BzEncoder::new(vec![], Default::default()));
        for name in ["voice/a/b.txt", "voice/../../bad.txt"] {
            let mut h = tar::Header::new_gnu();
            // set_path rejects "..", so it is written by hand, as a malicious package would.
            h.as_old_mut().name[..name.len()].copy_from_slice(name.as_bytes());
            h.set_size(4);
            h.set_entry_type(tar::EntryType::Regular);
            h.set_cksum();
            tar.append(&h, &b"hola"[..]).unwrap();
        }
        fs::write(dir.join("p"), tar.into_inner().unwrap().finish().unwrap()).unwrap();
        extract(&dir.join("p"), &dir.join("d")).unwrap();
        assert_eq!(fs::read(dir.join("d/a/b.txt")).unwrap(), b"hola");
        assert!(!dir.join("bad.txt").exists() && !dir.join("d/bad.txt").exists());
        fs::remove_dir_all(dir).unwrap();
    }
}

//! Tells whether there is a newer version, and puts it in place if whoever uses the app presses the button. It only asks, once, when
//! the app opens. GitHub answers with the address of the latest release; pre-releases do not count there.
//!
//! What gets installed is code, so having come from GitHub is not enough: the list with the hash of each file has to carry the
//! signature of the author, whose key is not on GitHub. Without it there is only a link to download by hand.

use crate::{connection, memory, network, state::State};
#[cfg(any(windows, target_os = "linux"))]
pub use install::{forget_the_previous, install, wait_for_the_previous};
use std::io::Cursor;

const LATEST: &str = "/AdairRempty/cenzontle-live/releases/latest";

/// A version newer than this one.
#[derive(Clone)]
pub struct Release {
    pub version: String,
    /// Hash of the file for this computer, already checked. Without it, it can only be downloaded by hand.
    pub hash: Option<String>,
}

/// What puts in order a version: its numbers, and which trial of them it is. The final one goes after all its trials.
type Order = ([u32; 3], u32);

fn order(version: &str) -> Option<Order> {
    let (numbers, trial) = version.split_once("-rc.").map_or((version, Some(u32::MAX)), |(n, t)| (n, t.parse().ok()));
    let mut n = numbers.split('.').map(|p| p.parse().ok());
    let all = [n.next()??, n.next()??, n.next()??];
    n.next().is_none().then_some((all, trial?))
}

/// The newest version `text` has an address of, if it is newer than `mine`.
fn newer(text: &str, mine: &str, trials: bool) -> Option<String> {
    let versions = text.split("/releases/tag/v").skip(1).filter_map(|t| order(t.split(['"', '<', '&', '?']).next()?));
    let (numbers, trial) = versions.filter(|v| trials || v.1 == u32::MAX).max()?;
    // Written again from its numbers: nothing else from outside reaches the panel.
    let version = numbers.map(|n| n.to_string()).join(".");
    ((numbers, trial) > order(mine)?).then(|| if trial == u32::MAX { version } else { format!("{version}-rc.{trial}") })
}

fn fetch(path: &str, limit: usize) -> Result<Vec<u8>, String> {
    let mut data = Cursor::new(vec![0; limit].into_boxed_slice());
    network::download(&connection::github().url("http", &format!("/AdairRempty/cenzontle-live/releases{path}")), &mut data, |_, _| {})?;
    let length = data.position() as usize;
    let mut data = data.into_inner().into_vec();
    data.truncate(length);
    Ok(data)
}

/// In the background, and silent if it fails: nobody asked for it.
pub fn check(state: &'static State) {
    let config = state.config();
    // The Store only has the final ones.
    let trials = config.trial_versions && !from_store();
    if !config.check_updates {
        return;
    }
    std::thread::spawn(move || {
        let found = if trials {
            fetch(".atom", 1024 * 1024).ok().map(|d| String::from_utf8_lossy(&d).into_owned())
        } else {
            network::redirect(&connection::github(), LATEST)
        };
        let version = found.and_then(|text| newer(&text, env!("CARGO_PKG_VERSION"), trials));
        // That list also has the tags whose release is not out yet: there would be nothing to download.
        let version = version.filter(|v| !trials || fetch(&format!("/download/v{v}/SHA256SUMS.txt"), 4096).is_ok());
        // If the setting changed meanwhile, another one is already asking.
        let tell = |hash| {
            if state.config().trial_versions == config.trial_versions {
                state.new_version(version.clone().map(|version| Release { version, hash }));
            }
        };
        // First the notice: the files that let it be installed from here may take longer, or not be there.
        tell(None);
        #[cfg(any(windows, target_os = "linux"))]
        if let Some(hash) = version.as_deref().filter(|_| !state.no_speakers).and_then(install::signed_hash) {
            tell(Some(hash));
        }
        memory::give_back();
    });
}

/// Where to get it. The Microsoft Store updates its own by itself; there, it can be hurried.
pub fn page(version: &str) -> String {
    if from_store() {
        "ms-windows-store://downloadsandupdates".into()
    } else {
        format!("https://github.com/AdairRempty/cenzontle-live/releases/tag/v{version}")
    }
}

/// Whether this is the version of the Microsoft Store.
pub fn from_store() -> bool {
    #[cfg(windows)]
    {
        use windows::Win32::{Foundation::APPMODEL_ERROR_NO_PACKAGE, Storage::Packaging::Appx::GetCurrentPackageFullName};
        let mut length = 0;
        // SAFETY: without a buffer it only gives the length.
        unsafe { GetCurrentPackageFullName(&mut length, None) != APPMODEL_ERROR_NO_PACKAGE }
    }
    #[cfg(not(windows))]
    false
}

#[cfg(any(windows, target_os = "linux"))]
mod install {
    use super::*;
    use ed25519_compact::{PublicKey, Signature};
    use sha2::{Digest, Sha256};
    use std::fs::{self, File};
    #[cfg(not(windows))]
    use std::io::Read;
    use std::io::Write;
    use std::net::TcpListener;
    use std::path::{Path, PathBuf};
    use std::process::{Command, Stdio};
    use std::sync::Mutex;
    use std::time::Duration;

    /// Public half of the key each release is signed with: see `tools/sign.py`.
    const KEY: &str = "75c708500aaa0f84a19e9c346be78be139ec3207d81182d29f6f2b7350093c15";
    /// The file for this computer in each release.
    const FILE: Option<&str> = if cfg!(all(windows, target_arch = "x86_64")) {
        Some("cenzontle-live-windows-x64.exe")
    } else if cfg!(all(target_os = "linux", target_arch = "x86_64")) {
        Some("cenzontle-live-linux-x64.tar.gz")
    } else if cfg!(all(target_os = "linux", target_arch = "aarch64")) {
        Some("cenzontle-live-linux-arm64.tar.gz")
    } else {
        None
    };
    /// Added to the name of the program that was replaced.
    const PREVIOUS: &str = "-previous";
    const MAX_SIZE: usize = 64 * 1024 * 1024;

    pub fn key() -> Option<PublicKey> {
        // Only in the program made for testing: nothing around the published one can change whom it trusts.
        #[cfg(debug_assertions)]
        if let Ok(key) = std::env::var("TTS_TEST_KEY") {
            return PublicKey::from_slice(&hex(&key)?).ok();
        }
        PublicKey::from_slice(&hex(KEY)?).ok()
    }

    fn hex(text: &str) -> Option<Vec<u8>> {
        (0..text.len()).step_by(2).map(|i| u8::from_str_radix(text.get(i..i + 2)?, 16).ok()).collect()
    }

    fn file_of(version: &str, file: &str, limit: usize) -> Result<Vec<u8>, String> {
        fetch(&format!("/download/v{version}/{file}"), limit)
    }

    /// Hash of the file for this computer. None if it can't be installed from here, or if its author has not signed it.
    pub fn signed_hash(version: &str) -> Option<String> {
        let (key, file) = (key()?, FILE?);
        // Whoever went back to the previous version is not taken forward again by mistake.
        if from_store() || std::env::current_exe().ok()?.file_stem()?.to_str()?.ends_with(PREVIOUS) {
            return None;
        }
        let sums = file_of(version, "SHA256SUMS.txt", 8 * 1024).ok()?;
        let signature = file_of(version, "SHA256SUMS.sig", Signature::BYTES).ok()?;
        find(&sums, &signature, &key, version, file)
    }

    /// The first line says which version it is: otherwise an old list, also signed, could pass for a new one.
    pub fn find(sums: &[u8], signature: &[u8], key: &PublicKey, version: &str, file: &str) -> Option<String> {
        key.verify(sums, &Signature::from_slice(signature).ok()?).ok()?;
        let mut lines = str::from_utf8(sums).ok()?.lines();
        if lines.next()? != format!("# cenzontle-live {version}") {
            return None;
        }
        lines.filter_map(|l| l.split_once("  ")).find(|(_, name)| *name == file).map(|(hash, _)| hash.to_string())
    }

    /// Downloads it, checks it, leaves it in place of this program and opens it. It only returns if something went wrong, and then
    /// everything stays as it was.
    pub fn install(state: &State, release: &Release) -> Result<std::convert::Infallible, String> {
        static BUSY: Mutex<()> = Mutex::new(());
        let _slot = BUSY.try_lock().map_err(|_| "It is already updating.")?;
        let by_hand = |e: String| format!("Could not update: {e} You can download it by hand.");
        let (Some(hash), Some(file)) = (&release.hash, FILE) else { return Err(by_hand("this version can't be installed from here.".into())) };
        let program = std::env::current_exe().map_err(|e| by_hand(format!("{e}.")))?;
        let new = beside(&program, "-new");
        let ready = file_of(&release.version, file, MAX_SIZE).map_err(|e| format!("{e}.")).and_then(|package| {
            let actual: String = Sha256::digest(&package).iter().map(|b| format!("{b:02x}")).collect();
            if actual != *hash {
                return Err("the file arrived damaged or was modified.".into());
            }
            // Nothing is opened nor unpacked before this point.
            let content = unpack(package).map_err(|e| format!("{e}."))?;
            write(&content, &new).map_err(|e| format!("the app can't write in its folder ({e})."))?;
            opens(&new, &release.version)?;
            Ok(content)
        });
        memory::give_back();
        // The live may have started in the meantime.
        let ready = ready.and_then(|content| if state.is_live() { Err("your live started.".into()) } else { replace(&program, &new, &content) });
        if let Err(e) = ready {
            _ = fs::remove_file(&new);
            return Err(by_hand(e));
        }
        state.save_everything();
        Err(by_hand(format!("{}.", reopen(state, &program))))
    }

    /// Another file in the same folder: "app.exe" → "app-new.exe".
    pub fn beside(program: &Path, suffix: &str) -> PathBuf {
        let mut name = program.file_stem().unwrap_or_default().to_os_string();
        name.push(suffix);
        if let Some(extension) = program.extension() {
            name.push(".");
            name.push(extension);
        }
        program.with_file_name(name)
    }

    /// The program inside the file that was downloaded.
    #[cfg(windows)]
    fn unpack(package: Vec<u8>) -> Result<Vec<u8>, String> {
        Ok(package)
    }

    /// Only the program is taken from the package, whatever else it brings and wherever it says it goes.
    #[cfg(not(windows))]
    fn unpack(package: Vec<u8>) -> Result<Vec<u8>, String> {
        let mut package = tar::Archive::new(flate2::read::GzDecoder::new(&package[..]));
        for entry in package.entries().map_err(|e| e.to_string())? {
            let mut entry = entry.map_err(|e| e.to_string())?;
            if entry.path().is_ok_and(|p| p == Path::new("cenzontle-live/cenzontle-live")) {
                let mut content = Vec::new();
                entry.read_to_end(&mut content).map_err(|e| e.to_string())?;
                return Ok(content);
            }
        }
        Err("the program is not in the package".into())
    }

    fn write(content: &[u8], new: &Path) -> std::io::Result<()> {
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            // Anyone else on this computer could change the program between checking it and opening it.
            let mode = fs::metadata(new.parent().unwrap_or(new))?.permissions().mode();
            if mode & 0o022 != 0 {
                return Err(std::io::Error::other("other users can write in it too"));
            }
        }
        // What was left there by an attempt that did not finish. If it is a link, this removes the link.
        _ = fs::remove_file(new);
        let mut file = File::options().write(true).create_new(true).open(new)?;
        #[cfg(unix)]
        file.set_permissions(std::os::unix::fs::PermissionsExt::from_mode(0o755))?;
        file.write_all(content)?;
        file.sync_all()
    }

    /// An antivirus may have taken it away, or this computer may lack something it needs: better to know before replacing anything.
    fn opens(new: &Path, version: &str) -> Result<(), String> {
        let r = Command::new(new).arg("--version").stdin(Stdio::null()).stderr(Stdio::null()).output();
        match r {
            Ok(r) if String::from_utf8_lossy(&r.stdout).trim() == version => Ok(()),
            _ => Err("the new version does not open on this computer.".into()),
        }
    }

    /// Windows does not let an open program be overwritten, but it does let it be renamed. `content`: what has to end up in place.
    pub fn replace(program: &Path, new: &Path, content: &[u8]) -> Result<(), String> {
        let failed = |e: std::io::Error| format!("the app can't write in its folder ({e}).");
        fs::rename(program, beside(program, PREVIOUS)).map_err(failed)?;
        let moved = fs::rename(new, program).map_err(failed);
        // Read again from the disk: what was checked is what is going to be opened.
        let same = moved.and_then(|()| if fs::read(program).is_ok_and(|c| c == content) { Ok(()) } else { Err("another program changed the file.".into()) });
        same.inspect_err(|_| put_back(program))
    }

    /// The same program with the same options. It only returns if it could not, and why.
    fn reopen(state: &State, program: &Path) -> std::io::Error {
        let mut command = Command::new(program);
        command.args(std::env::args_os().skip(1).filter(|a| a != "--updated")).arg("--updated");
        if let Some(password) = state.access.as_ref().map(|a| a.password()) {
            command.env("TTS_PASSWORD", password);
        }
        #[cfg(windows)]
        match command.spawn() {
            Ok(_) => state.quit(),
            Err(e) => {
                put_back(program);
                e
            }
        }
        // The same process goes on with the new program: whoever opened it, such as a terminal, notices nothing.
        #[cfg(not(windows))]
        {
            use std::os::unix::process::CommandExt;
            crate::visit::close();
            let e = command.exec();
            put_back(program);
            e
        }
    }

    fn put_back(program: &Path) {
        _ = fs::rename(beside(program, PREVIOUS), program);
    }

    /// Just updated, the previous one may still be closing.
    pub fn wait_for_the_previous(port: u16) {
        for _ in 0..100 {
            if TcpListener::bind(("127.0.0.1", port)).is_ok() {
                return;
            }
            std::thread::sleep(Duration::from_millis(100));
        }
    }

    /// Once the new version works, the one it replaced is only a second program to open by mistake.
    pub fn forget_the_previous() {
        let Ok(program) = std::env::current_exe() else { return };
        std::thread::spawn(move || {
            let previous = beside(&program, PREVIOUS);
            // Windows does not delete a program until it has closed, or while the antivirus looks at it.
            for _ in 0..60 {
                if fs::remove_file(&previous).is_ok() || !previous.exists() {
                    return;
                }
                std::thread::sleep(Duration::from_millis(500));
            }
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_newer_versions() {
        let from = |tag: &str, mine: &str| newer(&format!("https://github.com/AdairRempty/cenzontle-live/releases/tag/{tag}"), mine, false);
        for (tag, mine) in [("v1.1.0", "1.0.1"), ("v1.1.0", "1.1.0-rc.2"), ("v1.10.0", "1.9.9"), ("v2.0.0", "1.99.99")] {
            assert_eq!(from(tag, mine).as_deref(), Some(&tag[1..]), "{tag} against {mine}");
        }
        for (tag, mine) in [
            ("v1.1.0", "1.1.0"),
            ("v1.0.1", "1.1.0-rc.2"),
            ("v1.2.0-rc.1", "1.1.0"),
            ("v1.2", "1.1.0"),
            ("v1.2.0.1", "1.1.0"),
            ("v9.<b>.0", "1.1.0"),
            ("9.0.0", "1.1.0"),
        ] {
            assert_eq!(from(tag, mine), None, "{tag} against {mine}");
        }
        assert_eq!(newer("https://github.com/AdairRempty/cenzontle-live/releases", "1.0.0", true), None, "nothing published");
        assert!(order(env!("CARGO_PKG_VERSION")).is_some());
    }

    #[test]
    fn trial_versions_for_whoever_wants_them() {
        let feed =
            |tags: &[&str]| tags.iter().map(|t| format!("<link href=\"https://github.com/a/b/releases/tag/{t}\"/>\n<title>{t}</title>")).collect::<String>();
        let newest = |tags: &[&str], mine: &str, trials: bool| newer(&feed(tags), mine, trials);
        let all = ["v1.2.0-rc.2", "v1.2.0-rc.10", "v1.2.0-rc.9", "v1.1.0", "v1.3.0-beta", "v1.3.0-rc.<b>", "v1.3.0-rc"];
        assert_eq!(newest(&all, "1.1.0", true).as_deref(), Some("1.2.0-rc.10"), "in order, and nothing that is not a version");
        assert_eq!(newest(&all, "1.2.0-rc.10", true), None);
        assert_eq!(newest(&all, "1.0.0", false).as_deref(), Some("1.1.0"));
        assert_eq!(newest(&["v1.2.0", "v1.2.0-rc.3"], "1.2.0-rc.3", true).as_deref(), Some("1.2.0"), "the final one goes after its trials");
    }

    #[cfg(any(windows, target_os = "linux"))]
    mod installing {
        use super::super::install::{beside, find, key, replace};
        use ed25519_compact::{KeyPair, Seed};
        use std::{fs, path::Path};

        #[test]
        fn the_key_of_the_releases_is_a_key() {
            let key = key().expect("a public key");
            // Nothing signed by anybody else is good for it.
            let other = KeyPair::from_seed(Seed::new([3; 32]));
            let sums = b"# cenzontle-live 9.0.0\nabc  file";
            assert_eq!(find(sums, other.sk.sign(sums, None).as_ref(), &key, "9.0.0", "file"), None);
        }

        #[test]
        fn only_what_the_author_signed_for_that_version() {
            let author = KeyPair::from_seed(Seed::new([1; 32]));
            let someone = KeyPair::from_seed(Seed::new([2; 32]));
            let list = "# cenzontle-live 1.2.0\naaaa  other.apk\nbbbb  app.exe\n";
            let good = author.sk.sign(list, None);
            let hash = |list: &str, signature: &[u8], version: &str, file: &str| find(list.as_bytes(), signature, &author.pk, version, file);
            assert_eq!(hash(list, &good[..], "1.2.0", "app.exe").as_deref(), Some("bbbb"));

            assert_eq!(hash(list, &someone.sk.sign(list, None)[..], "1.2.0", "app.exe"), None, "someone else's signature");
            assert_eq!(hash(&list.replace("bbbb", "cccc"), &good[..], "1.2.0", "app.exe"), None, "another file");
            assert_eq!(hash(&format!("{list}cccc  app.exe\n"), &good[..], "1.2.0", "app.exe"), None, "something added");
            assert_eq!(hash(list, &good[..], "1.3.0", "app.exe"), None, "an old version passing for a new one");
            assert_eq!(hash(list, &good[..], "1.2.0", "app"), None, "a file that is not in the list");
            for broken in [&[][..], &[0; 64], &good[..63], &[&good[..], b"x"].concat()] {
                assert_eq!(hash(list, broken, "1.2.0", "app.exe"), None, "a signature that is not one");
            }
            let unnamed = "bbbb  app.exe\n";
            assert_eq!(hash(unnamed, &author.sk.sign(unnamed, None)[..], "1.2.0", "app.exe"), None, "a list that does not say of which version");
        }

        #[test]
        fn if_the_file_changes_everything_goes_back() {
            let folder = std::env::temp_dir().join(format!("cenzontle-update-{}", std::process::id()));
            fs::create_dir_all(&folder).unwrap();
            let program = folder.join("app.exe");
            let (new, previous) = (beside(&program, "-new"), beside(&program, "-previous"));
            assert_eq!((new.file_name().unwrap(), beside(Path::new("app"), "-new").as_path()), ("app-new.exe".as_ref(), Path::new("app-new")));

            fs::write(&program, "old").unwrap();
            fs::write(&new, "changed by another").unwrap();
            assert!(replace(&program, &new, b"new").is_err());
            assert_eq!(fs::read(&program).unwrap(), b"old");
            assert!(replace(&program, &folder.join("missing"), b"new").is_err());
            assert_eq!(fs::read(&program).unwrap(), b"old");

            fs::write(&new, "new").unwrap();
            replace(&program, &new, b"new").unwrap();
            assert_eq!((fs::read(&program).unwrap(), fs::read(&previous).unwrap()), (b"new".to_vec(), b"old".to_vec()));
            fs::remove_dir_all(folder).unwrap();
        }
    }
}

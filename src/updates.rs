//! Tells whether there is a newer version. It only asks, once, when the app opens, and never downloads nor replaces anything: whoever
//! uses the app decides. GitHub answers with the address of the latest release, which is all there is to read; pre-releases do not
//! count there.

use crate::{connection, memory, network, state::State};

const LATEST: &str = "/AdairRempty/cenzontle-live/releases/latest";

/// Numbers of a version, and whether it is final: "1.1.0-rc.2" goes before "1.1.0".
fn parts(version: &str) -> Option<([u32; 3], bool)> {
    let (numbers, rest) = version.split_once('-').map_or((version, None), |(n, r)| (n, Some(r)));
    let mut n = numbers.split('.').map(|p| p.parse().ok());
    let all = [n.next()??, n.next()??, n.next()??];
    n.next().is_none().then_some((all, rest.is_none()))
}

/// The version `address` leads to, if it is newer than `mine`.
fn newer(address: &str, mine: &str) -> Option<String> {
    let latest = address.rsplit_once("/releases/tag/v")?.1;
    let (numbers, last) = parts(latest)?;
    // Written again from its numbers: nothing else from outside reaches the panel.
    (last && (numbers, last) > parts(mine)?).then(|| numbers.map(|n| n.to_string()).join("."))
}

/// In the background, and silent if it fails: nobody asked for it.
pub fn check(state: &'static State) {
    if !state.config().check_updates {
        return;
    }
    std::thread::spawn(move || {
        let latest = network::redirect(&connection::github(), LATEST);
        if let Some(version) = latest.and_then(|a| newer(&a, env!("CARGO_PKG_VERSION"))) {
            state.new_version(version);
        }
        memory::give_back();
    });
}

/// Where to get it. The Microsoft Store updates its own by itself; there, it can be hurried.
pub fn page() -> &'static str {
    if from_store() { "ms-windows-store://downloadsandupdates" } else { "https://github.com/AdairRempty/cenzontle-live/releases/latest" }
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_newer_versions() {
        let from = |tag: &str, mine: &str| newer(&format!("https://github.com/AdairRempty/cenzontle-live/releases/tag/{tag}"), mine);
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
        assert_eq!(newer("https://github.com/AdairRempty/cenzontle-live/releases", "1.0.0"), None, "nothing published");
        assert!(parts(env!("CARGO_PKG_VERSION")).is_some());
    }
}

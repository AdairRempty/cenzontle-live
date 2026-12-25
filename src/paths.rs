//! Where the app keeps each thing.

use std::env;
use std::path::PathBuf;

const APP: &str = "cenzontle-live";

fn variable(name: &str) -> Option<PathBuf> {
    env::var_os(name).filter(|v| !v.is_empty()).map(PathBuf::from)
}

fn base(windows: &str, xdg: &str, in_home: &str) -> PathBuf {
    let base = if cfg!(windows) { variable(windows) } else { variable(xdg).or_else(|| Some(variable("HOME")?.join(in_home))) };
    base.unwrap_or_default().join(APP)
}

/// Settings, history and user files.
pub fn config() -> PathBuf {
    base("APPDATA", "XDG_CONFIG_HOME", ".config")
}

/// Creates the settings folder, which only this user can open: it holds passwords and private links. On Windows
/// it is already like that.
pub fn protect_config() {
    _ = std::fs::create_dir_all(config());
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        _ = std::fs::set_permissions(config(), std::fs::Permissions::from_mode(0o700));
    }
}

/// Sounds and images uploaded by the user.
pub fn files() -> PathBuf {
    config().join("files")
}

/// Downloaded voice engine. In a private user folder because it contains code.
pub fn engine() -> PathBuf {
    base("LOCALAPPDATA", "XDG_DATA_HOME", ".local/share").join("engine")
}

/// Downloaded voices. On Windows the engine does not open paths with accents or ñ, and the user name may have them. Only
/// then do they go in the folder every account of the computer shares.
pub fn voices() -> PathBuf {
    let private = base("LOCALAPPDATA", "XDG_DATA_HOME", ".local/share");
    let folder = if cfg!(windows) && !private.to_string_lossy().is_ascii() { base("ProgramData", "", "") } else { private };
    folder.join("voices")
}

/// Profile of the window with TikTok's page. It is deleted when it closes.
#[cfg(not(target_os = "android"))]
pub fn visit() -> PathBuf {
    base("LOCALAPPDATA", "XDG_DATA_HOME", ".local/share").join("visit")
}

/// Profile of the panel's window: nothing of the user's browser is in it.
#[cfg(windows)]
pub fn window() -> PathBuf {
    base("LOCALAPPDATA", "", "").join("window")
}

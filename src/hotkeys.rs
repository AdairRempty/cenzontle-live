//! Global keyboard shortcuts: on Windows they work with the game or LIVE Studio in front. On Linux each desktop has its
//! own: use `cenzontle-live --command skip` there.

use crate::game;
use std::collections::BTreeMap;

/// What a shortcut can do. The first four have one from the start.
pub const COMMANDS: [&str; 8] = ["pause", "skip", "clear", "mute", "timer", "winner", "wheel", "credits"];
/// And one of the buttons of whoever streams, with its name after this.
pub const BUTTON: &str = "button ";
const MODIFIERS: [&str; 3] = ["ctrl", "alt", "shift"];

pub fn usual() -> BTreeMap<String, String> {
    [("pause", "p"), ("skip", "s"), ("clear", "c"), ("mute", "m")].map(|(command, key)| (command.into(), format!("ctrl+alt+{key}"))).into()
}

/// Its modifiers, in the order of `MODIFIERS`, and its key. None if it would get in the way: while the app is open nobody
/// else receives those keys, so "ctrl+c" would leave the computer without copying, and "alt+f4" without closing.
fn parts(keys: &str) -> Option<([bool; 3], &str, u16)> {
    let (mut held, mut key) = ([false; 3], None);
    for k in keys.split('+').map(str::trim) {
        match MODIFIERS.iter().position(|m| *m == k) {
            Some(m) => held[m] = true,
            None if key.is_none() => key = Some((k, game::code(k)?)),
            None => return None,
        }
    }
    let (key, code) = key?;
    let function = (0x70..=0x87).contains(&code);
    let fits = if function { code != 0x73 || held != [false, true, false] } else { held.iter().filter(|h| **h).count() >= 2 };
    fits.then_some((held, key, code))
}

/// Leaves out what can't be a shortcut and the second one with the same keys. `button`: whether there is one with that name.
pub fn normalize(shortcuts: &mut BTreeMap<String, String>, button: impl Fn(&str) -> bool) {
    let mut taken = vec![];
    shortcuts.retain(|command, keys| {
        let written = keys.to_lowercase();
        let exists = COMMANDS.contains(&command.as_str()) || command.strip_prefix(BUTTON).is_some_and(&button);
        let Some((held, key, _)) = parts(&written).filter(|_| exists) else { return false };
        *keys = MODIFIERS.iter().zip(held).filter(|(_, h)| *h).map(|(m, _)| *m).chain([key]).collect::<Vec<_>>().join("+");
        let free = !taken.contains(keys);
        taken.push(keys.clone());
        free
    });
}

#[cfg(windows)]
pub use windows_keys::*;

#[cfg(windows)]
mod windows_keys {
    use super::*;
    use crate::state::State;
    use std::sync::Mutex;
    use windows::Win32::UI::Input::KeyboardAndMouse::{HOT_KEY_MODIFIERS, MOD_ALT, MOD_CONTROL, MOD_NOREPEAT, MOD_SHIFT, RegisterHotKey, UnregisterHotKey};

    /// Those Windows has now: the command and its keys. The place in the list is the number Windows knows them by.
    static NOW: Mutex<Vec<(String, String)>> = Mutex::new(vec![]);

    /// Leaves in Windows those of the settings. It tells them to the thread that calls this, always the same one.
    pub fn register(state: &State) {
        let c = state.config();
        let wanted: Vec<_> = if c.hotkeys { c.shortcuts.into_iter().collect() } else { vec![] };
        let mut now = NOW.lock().unwrap();
        if *now == wanted {
            return;
        }
        for i in 0..now.len() {
            // SAFETY: without a window, it only touches this thread's messages. One that another program had is not there.
            _ = unsafe { UnregisterHotKey(None, i as i32) };
        }
        for (i, (_, keys)) in wanted.iter().enumerate() {
            let Some((held, _, code)) = parts(keys) else { continue };
            let held = held.iter().zip([MOD_CONTROL, MOD_ALT, MOD_SHIFT]).filter(|(h, _)| **h);
            let modifiers = held.fold(MOD_NOREPEAT, |all: HOT_KEY_MODIFIERS, (_, m)| all | m);
            // SAFETY: the same.
            if unsafe { RegisterHotKey(None, i as i32, modifiers, code.into()) }.is_err() {
                state.failure(&format!("The shortcut {keys} is already used by another program."));
            }
        }
        *now = wanted;
    }

    pub fn pressed(which: usize, state: &State) {
        let command = NOW.lock().unwrap().get(which).map(|(command, _)| command.clone());
        if let Some(command) = command {
            state.command(&command);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_shortcuts_that_leave_the_keyboard_alone() {
        let fits = |k: &str| parts(k).is_some();
        assert!(["ctrl+alt+p", "ctrl+shift+1", "alt+shift+space", "f8", "ctrl+f4", "shift+f13", "f24"].iter().all(|k| fits(k)));
        assert!(!["", "p", "ctrl+c", "shift+a", "alt+f4", "ctrl+alt", "ctrl+alt+a+b", "f25", "win+shift+a", "ctrl+alt+ñ"].iter().any(|k| fits(k)));
    }

    #[test]
    fn they_are_kept_in_order_and_without_repeating() {
        let mut usual = usual();
        let before = usual.clone();
        normalize(&mut usual, |_| false);
        assert_eq!(usual, before);
        let mut mine = BTreeMap::from([
            ("clear".to_string(), "Shift + Ctrl + K".to_string()),
            ("mute".into(), "ctrl+shift+k".into()),
            ("skip".into(), String::new()),
            ("wheel".into(), "f9".into()),
            ("quit".into(), "f10".into()),
            ("button Applause".into(), "F11".into()),
            ("button Gone".into(), "f12".into()),
        ]);
        normalize(&mut mine, |name| name == "Applause");
        assert_eq!(mine, BTreeMap::from([("button Applause", "f11"), ("clear", "ctrl+shift+k"), ("wheel", "f9")].map(|(c, k)| (c.into(), k.into()))));
    }

    #[test]
    fn every_one_exists_as_a_command() {
        let state = include_str!("state.rs");
        assert!(COMMANDS.iter().all(|c| state.contains(&format!("            \"{c}\" => "))));
    }
}

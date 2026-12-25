//! Global keyboard shortcuts on Windows: they work with the game or LIVE Studio in front. On Linux each desktop
//! has its own: use `cenzontle-live --command skip` there.

use crate::state::State;
use windows::Win32::UI::Input::KeyboardAndMouse::{MOD_ALT, MOD_CONTROL, MOD_NOREPEAT, RegisterHotKey};

const KEYS: [(char, &str); 4] = [('P', "pause"), ('S', "skip"), ('C', "clear"), ('M', "mute")];

/// Windows tells them to the thread that calls this.
pub fn register(state: &State) {
    for (i, (key, command)) in KEYS.iter().enumerate() {
        // SAFETY: without a window, it only touches this thread's messages.
        if unsafe { RegisterHotKey(None, i as i32, MOD_CONTROL | MOD_ALT | MOD_NOREPEAT, *key as u32) }.is_err() {
            state.failure(&format!("Ctrl+Alt+{key} ({command}) is already used by another program."));
        }
    }
}

pub fn pressed(which: usize, state: &State) {
    if let Some((_, command)) = KEYS.get(which) {
        state.command(command);
    }
}

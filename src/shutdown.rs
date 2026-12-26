//! Being told to end on Linux: when turning the computer off, with Ctrl+C or when a container is stopped.

use crate::state::State;
use std::ffi::c_void;
use std::io::Read;
use std::os::fd::IntoRawFd;
use std::sync::atomic::{AtomicI32, Ordering};

/// Where the signal is noted. A handler can do almost nothing by itself, not even save.
static NOTE: AtomicI32 = AtomicI32::new(-1);

unsafe extern "C" {
    fn signal(which: i32, handler: usize) -> usize;
    fn write(file: i32, data: *const c_void, length: usize) -> isize;
}

extern "C" fn noted(_: i32) {
    // SAFETY: `write` is one of the few functions a handler may call, and the file is never closed.
    unsafe { write(NOTE.load(Ordering::Relaxed), [0u8].as_ptr().cast(), 1) };
}

/// Saves before closing: without this, up to a minute of points and of the live would be lost. It costs a sleeping thread.
pub fn save_on_signal(state: &'static State) {
    const INTERRUPT: i32 = 2;
    const TERMINATE: i32 = 15;
    const IGNORED: usize = 1;
    let Ok((mut wait, note)) = std::io::pipe() else { return };
    NOTE.store(note.into_raw_fd(), Ordering::Relaxed);
    for which in [INTERRUPT, TERMINATE] {
        // SAFETY: `noted` has the signature the system expects.
        unsafe {
            // Whoever opened it may have asked for it to be ignored, as `nohup` does.
            if signal(which, noted as *const () as usize) == IGNORED {
                signal(which, IGNORED);
            }
        }
    }
    std::thread::spawn(move || {
        if wait.read_exact(&mut [0]).is_ok() {
            state.quit();
        }
    });
}

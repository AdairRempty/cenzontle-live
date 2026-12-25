//! What the phone opens: Java (`Core.java`) loads this library and calls `start`.
//!
//! Before loading it, Java sets environment variables with where to store things (XDG_CONFIG_HOME and
//! XDG_DATA_HOME) and the password (TTS_PASSWORD).

use crate::state::State;
use crate::{Options, follow_lives, start};
use std::ffi::{CString, c_char, c_int, c_void};
use std::sync::{Mutex, OnceLock};

/// `JNIEnv`: points to the virtual machine's function table.
type Jni = *const *const *const c_void;

// Position of each function in that table, fixed by the JNI specification.
const FIND_CLASS: usize = 6;
const THROW_NEW: usize = 14;

static PORT: Mutex<Option<u16>> = Mutex::new(None);
static STATE: OnceLock<&'static State> = OnceLock::new();

/// `static native int start()`: returns the port, or throws an exception with the reason.
#[unsafe(export_name = "Java_app_cenzontlelive_Core_start")]
extern "system" fn java_start(jni: Jni, _class: *const c_void) -> c_int {
    match open() {
        Ok(port) => port.into(),
        Err(reason) => {
            throw(jni, &reason);
            0
        }
    }
}

/// Before giving back all the RAM, nothing may be left unwritten.
#[unsafe(export_name = "Java_app_cenzontlelive_Core_save")]
extern "system" fn java_save(_jni: Jni, _class: *const c_void) {
    if let Some(state) = STATE.get() {
        state.save_everything();
    }
}

/// Starts once per process. If it failed it can be repeated: `start` fails before spawning threads.
fn open() -> Result<u16, String> {
    let mut open = PORT.lock().unwrap();
    if let Some(port) = *open {
        return Ok(port);
    }
    let mut o = Options { server: true, ..Default::default() };
    // Every app on the phone shares 127.0.0.1.
    if o.key.is_none() {
        return Err("TTS_PASSWORD is missing.".into());
    }
    // What the page remembers (the language) is tied to the port, so we try to always use the same one.
    let (state, port) = start(&o, false).or_else(|_| {
        o.port = 0;
        start(&o, false)
    })?;
    _ = STATE.set(state);
    std::thread::spawn(move || follow_lives(state));
    *open = Some(port);
    Ok(port)
}

fn throw(jni: Jni, reason: &str) {
    type FindClass = unsafe extern "system" fn(Jni, *const c_char) -> *mut c_void;
    type ThrowNew = unsafe extern "system" fn(Jni, *mut c_void, *const c_char) -> c_int;
    // JNI text does not allow the null character nor those that take 4 bytes in UTF-8.
    let reason: String = reason.chars().filter(|c| *c != '\0' && c.len_utf8() < 4).collect();
    let reason = CString::new(reason).unwrap_or_default();
    // SAFETY: the virtual machine hands us `jni` for this call, and those positions of its table hold functions
    // with those types.
    unsafe {
        let table = *jni;
        let search = std::mem::transmute::<*const c_void, FindClass>(*table.add(FIND_CLASS));
        let throw = std::mem::transmute::<*const c_void, ThrowNew>(*table.add(THROW_NEW));
        let class = search(jni, c"java/lang/IllegalStateException".as_ptr());
        if !class.is_null() {
            throw(jni, class, reason.as_ptr());
        }
    }
}

//! What makes it an app on Windows: the icon by the clock, its menu and the panel in a window of its own.
//!
//! That window is Edge (or Chrome) without tabs, with a profile apart from the user's: none of their extensions,
//! accounts or open tabs load. Closing it gives all its RAM back, and the app goes on reading or quits: whatever the
//! user answered.

use crate::state::State;
use crate::{hotkeys, languages, open_browser, paths};
use std::path::PathBuf;
use std::process::{Child, Command, Stdio};
use std::sync::atomic::{AtomicBool, AtomicIsize, Ordering};
use std::sync::{Mutex, OnceLock};
use std::time::{Duration, Instant};
use windows::Win32::Foundation::{CloseHandle, HINSTANCE, HWND, LPARAM, LRESULT, POINT, WPARAM};
use windows::Win32::Globalization::GetUserDefaultLocaleName;
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::System::Registry::{HKEY_CURRENT_USER, HKEY_LOCAL_MACHINE, RRF_RT_REG_SZ, RegGetValueW};
use windows::Win32::System::Threading::{
    GetExitCodeProcess, INFINITE, OpenProcess, PROCESS_QUERY_LIMITED_INFORMATION, PROCESS_SYNCHRONIZE, WaitForSingleObject,
};
use windows::Win32::UI::Controls::{
    TASKDIALOG_BUTTON, TASKDIALOGCONFIG, TASKDIALOGCONFIG_0, TDF_ALLOW_DIALOG_CANCELLATION, TDF_USE_COMMAND_LINKS, TDN_CREATED,
};
use windows::Win32::UI::HiDpi::{DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2, SetThreadDpiAwarenessContext};
use windows::Win32::UI::Shell::{NIF_ICON, NIF_INFO, NIF_MESSAGE, NIF_TIP, NIM_ADD, NIM_DELETE, NIM_MODIFY, NOTIFYICONDATAW, Shell_NotifyIconW};
use windows::Win32::UI::WindowsAndMessaging::*;
use windows::core::{BOOL, HRESULT, HSTRING, PCWSTR, w};

struct App {
    state: &'static State,
    url: String,
    panel: Mutex<Option<Panel>>,
    /// Explorer sends it when it restarts: the icons have to be added again.
    taskbar_created: u32,
}

struct Panel {
    child: Child,
    /// The process with the window: another one if Edge was already open with this profile, which happens when the app
    /// was closed by force.
    owner: u32,
    /// Until its window shows. Edge can take seconds, and nobody waits that long without clicking again.
    starting: bool,
}

static APP: OnceLock<App> = OnceLock::new();
/// The hidden one that receives the messages. Another copy may have one just the same.
static WINDOW: AtomicIsize = AtomicIsize::new(0);
const CLASS: PCWSTR = w!("CenzontleLive");
const TRAY: u32 = WM_APP;
/// Another copy was opened: `wParam` is the port it wanted.
const SHOW: u32 = WM_APP + 1;
/// The shortcuts may be others: Windows only takes them from the thread that hears them.
const SHORTCUTS: u32 = WM_APP + 2;
const OPEN: usize = 1;
const IN_BROWSER: usize = 2;
const ALWAYS_BROWSER: usize = 3;
const MUTE: usize = 4;
const QUIT: usize = 5;

/// The icon, the menu and the keys. Keeps listening: call it in its own thread.
pub fn run(state: &'static State, url: String, show: bool, first_time: bool) {
    // SAFETY: plain calls to Windows; the texts outlive each one, and the window belongs to this thread.
    unsafe {
        hotkeys::register(state);
        let taskbar_created = RegisterWindowMessageW(w!("TaskbarCreated"));
        _ = APP.set(App { state, url, panel: Mutex::new(None), taskbar_created });
        let module = GetModuleHandleW(None).unwrap_or_default();
        RegisterClassW(&WNDCLASSW { lpfnWndProc: Some(procedure), hInstance: module.into(), lpszClassName: CLASS, ..Default::default() });
        let window = CreateWindowExW(WINDOW_EX_STYLE(0), CLASS, w!("Cenzontle Live"), WINDOW_STYLE(0), 0, 0, 0, 0, None, None, Some(module.into()), None);
        if let Ok(window) = window {
            WINDOW.store(window.0 as isize, Ordering::Relaxed);
            add_icon(window);
            if first_time {
                greet(window);
            }
        }
        if show {
            open_panel();
        }
        let mut m = MSG::default();
        while GetMessageW(&mut m, None, 0, 0).0 > 0 {
            if m.message == WM_HOTKEY {
                hotkeys::pressed(m.wParam.0, state);
            }
            DispatchMessageW(&m);
        }
    }
}

/// Asks the copy that is already open to show its panel. false if it has no window.
pub fn show_the_other(port: u16) -> bool {
    // SAFETY: only looks for a window and leaves it a message.
    unsafe {
        let mut last = None;
        // Each copy has its own, and only the one with that port answers.
        while let Ok(window) = FindWindowExW(None, last, CLASS, None) {
            let mut process = 0;
            GetWindowThreadProcessId(window, Some(&mut process));
            // Whoever was just opened may come to the front; without this, the other one may not.
            _ = AllowSetForegroundWindow(process);
            let mut answer = 0;
            SendMessageTimeoutW(window, SHOW, WPARAM(port as usize), LPARAM(0), SMTO_ABORTIFHUNG, 5000, Some(&mut answer));
            if answer != 0 {
                return true;
            }
            last = Some(window);
        }
        false
    }
}

/// For errors nobody would see: there is no console.
pub fn message(text: &str) {
    // SAFETY: the texts outlive the call.
    unsafe { MessageBoxW(None, &HSTRING::from(text), w!("Cenzontle Live"), MB_ICONERROR) };
}

/// After changing the settings: the shortcuts are those of now, and in browser mode its own window goes away and gives its
/// memory back. The panel moves to the browser.
pub fn adjust() {
    let Some(app) = APP.get() else { return };
    let window = HWND(WINDOW.load(Ordering::Relaxed) as _);
    if !window.is_invalid() {
        // SAFETY: leaves a message for its own window.
        _ = unsafe { PostMessageW(Some(window), SHORTCUTS, WPARAM(0), LPARAM(0)) };
    }
    if app.state.config().panel_in_browser && close_panel(app) {
        open_browser(&app.url);
    }
}

/// Whether it was open.
fn close_panel(app: &App) -> bool {
    let Some(mut panel) = app.panel.lock().unwrap().take() else { return false };
    let windows = windows_of(panel.owner);
    if windows.is_empty() && panel.starting {
        return panel.child.kill().is_ok();
    }
    for &window in &windows {
        // SAFETY: leaves a message for the window; if it is gone, it does nothing.
        _ = unsafe { PostMessageW(Some(window), WM_CLOSE, WPARAM(0), LPARAM(0)) };
    }
    !windows.is_empty()
}

/// Closes the window of the panel and takes the icon away.
pub fn close() {
    let Some(app) = APP.get() else { return };
    close_panel(app);
    // SAFETY: only takes away the icon of its own window.
    let window = HWND(WINDOW.load(Ordering::Relaxed) as _);
    if !window.is_invalid() {
        _ = unsafe { Shell_NotifyIconW(NIM_DELETE, &icon_data(window)) };
    }
}

unsafe extern "system" fn procedure(window: HWND, m: u32, w: WPARAM, l: LPARAM) -> LRESULT {
    let Some(app) = APP.get() else { return unsafe { DefWindowProcW(window, m, w, l) } };
    match m {
        TRAY => match l.0 as u32 {
            WM_LBUTTONUP | NIN_BALLOONUSERCLICK => open_panel(),
            WM_RBUTTONUP | WM_CONTEXTMENU => menu(app, window),
            _ => {}
        },
        SHOW => {
            // A copy with another port is another app.
            if !app.url.ends_with(&format!(":{}", w.0)) {
                return LRESULT(0);
            }
            // Opening Edge can take seconds, and whoever asks is waiting: it is answered first.
            // SAFETY: leaves a message for this same window.
            _ = unsafe { PostMessageW(Some(window), TRAY, WPARAM(0), LPARAM(WM_LBUTTONUP as isize)) };
            return LRESULT(1);
        }
        SHORTCUTS => hotkeys::register(app.state),
        WM_ENDSESSION if w.0 != 0 => app.state.save_everything(),
        _ if m == app.taskbar_created => add_icon(window),
        _ => return unsafe { DefWindowProcW(window, m, w, l) },
    }
    LRESULT(0)
}

const NIN_BALLOONUSERCLICK: u32 = WM_USER + 5;

pub fn text(name: &str) -> String {
    static LANGUAGE: OnceLock<String> = OnceLock::new();
    let language = LANGUAGE.get_or_init(|| {
        let mut name = [0u16; 85];
        // SAFETY: Windows knows how long the array is.
        let length = unsafe { GetUserDefaultLocaleName(&mut name) };
        String::from_utf16_lossy(&name[..(length - 1).max(0) as usize])
    });
    languages::interface(language, name)
}

fn icon_data(window: HWND) -> NOTIFYICONDATAW {
    NOTIFYICONDATAW { cbSize: size_of::<NOTIFYICONDATAW>() as u32, hWnd: window, uID: 1, ..Default::default() }
}

fn copy(text: &str, to: &mut [u16]) {
    let last = to.len() - 1; // the final zero stays
    to[..last].iter_mut().zip(text.encode_utf16()).for_each(|(a, b)| *a = b);
}

fn add_icon(window: HWND) {
    let mut d = icon_data(window);
    d.uFlags = NIF_ICON | NIF_MESSAGE | NIF_TIP;
    d.uCallbackMessage = TRAY;
    copy("Cenzontle Live", &mut d.szTip);
    // SAFETY: 1 is the icon build.rs puts inside; without it, Windows' own.
    unsafe {
        let module = GetModuleHandleW(None).unwrap_or_default();
        d.hIcon = LoadIconW(Some(module.into()), PCWSTR(1 as _)).or_else(|_| LoadIconW(None, IDI_APPLICATION)).unwrap_or_default();
        _ = Shell_NotifyIconW(NIM_ADD, &d);
    }
}

fn greet(window: HWND) {
    let mut d = icon_data(window);
    d.uFlags = NIF_INFO;
    copy("Cenzontle Live", &mut d.szInfoTitle);
    copy(&text("Its icon is here, by the clock. With it you open the panel or quit."), &mut d.szInfo);
    // SAFETY: `d` is complete and outlives the call.
    _ = unsafe { Shell_NotifyIconW(NIM_MODIFY, &d) };
}

fn menu(app: &App, window: HWND) {
    let c = app.state.config();
    // SAFETY: the menu is created, shown and destroyed here, in the window's thread.
    let chosen = unsafe {
        let Ok(menu) = CreatePopupMenu() else { return };
        let checked = |yes| if yes { MF_CHECKED } else { MF_STRING };
        for (id, flags, name) in [
            (OPEN, MF_STRING, "Open the panel"),
            (IN_BROWSER, MF_STRING, "Open it in my browser"),
            (ALWAYS_BROWSER, checked(c.panel_in_browser), "Always in my browser"),
            (MUTE, checked(app.state.queue.muted()), "Mute"),
            (QUIT, MF_STRING, "Quit"),
        ] {
            _ = AppendMenuW(menu, flags, id, &HSTRING::from(text(name)));
        }
        _ = SetMenuDefaultItem(menu, OPEN as u32, 0);
        let mut at = POINT::default();
        _ = GetCursorPos(&mut at);
        // Otherwise the menu would stay open when clicking elsewhere.
        _ = SetForegroundWindow(window);
        let chosen = TrackPopupMenu(menu, TPM_RETURNCMD | TPM_RIGHTBUTTON, at.x, at.y, None, window, None);
        _ = DestroyMenu(menu);
        chosen.0 as usize
    };
    match chosen {
        OPEN => open_panel(),
        IN_BROWSER => open_browser(&app.url),
        ALWAYS_BROWSER => {
            _ = app.state.change_config::<()>(|c| Ok(crate::Config { panel_in_browser: !c.panel_in_browser, ..c.clone() }));
            adjust();
        }
        MUTE => _ = app.state.command("mute"),
        QUIT => app.state.quit(),
        _ => {}
    }
}

fn open_panel() {
    let Some(app) = APP.get() else { return };
    if app.state.config().panel_in_browser {
        return open_browser(&app.url);
    }
    let mut panel = app.panel.lock().unwrap();
    if panel.as_ref().is_some_and(|p| p.starting) {
        return;
    }
    if let Some(p) = &*panel
        && let Some(&window) = windows_of(p.owner).first()
    {
        // SAFETY: if the window has just closed, these do nothing.
        unsafe {
            if IsIconic(window).as_bool() {
                _ = ShowWindow(window, SW_RESTORE);
            }
            _ = SetForegroundWindow(window);
        }
        return;
    }
    let opened = browser().ok_or("Edge or Chrome not found".to_string()).and_then(|b| {
        Command::new(b)
            .arg(format!("--app={}", app.url))
            .arg(format!("--user-data-dir={}", paths::window().display()))
            .args(["--window-size=1180,820", "--no-first-run", "--no-default-browser-check", "--disable-extensions", "--disable-sync"])
            .args(["--disable-background-networking", "--disable-component-update", "--disable-background-mode", "--disk-cache-size=1048576"])
            // Edge gets ready for browsing: spare pages, its sidebar, the graphics card. A panel needs none of it, and
            // without them it goes from 459 MB to 136 (measured on Windows 11).
            .args(["--disable-gpu", "--renderer-process-limit=1", "--disable-component-extensions-with-background-pages", "--disable-default-apps"])
            .arg("--disable-features=SpareRendererForSitePerProcess,msEdgeSidebarV2,msHubApps,msEdgeCopilot,msWebAssist,msEdgeShoppingUI,Translate")
            // It is the app's own page: the voice may play without a click first.
            .arg("--autoplay-policy=no-user-gesture-required")
            // Windows may refuse to hand down the ones of the console the app was opened from.
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .spawn()
            .map_err(|e| e.to_string())
    });
    match opened {
        Ok(child) => {
            *panel = Some(Panel { owner: child.id(), child, starting: true });
            std::thread::spawn(|| watch(app));
        }
        Err(reason) => {
            *panel = None;
            drop(panel);
            could_not_open(app, &reason);
        }
    }
}

/// Follows the panel's window from when it is asked for until it closes.
fn watch(app: &App) {
    if let Some(owner) = watch_start(app)
        && wait_until_closed(app, owner)
    {
        window_closed(app);
    }
}

/// Whether the user closed it. Without using the processor meanwhile.
fn wait_until_closed(app: &App, owner: u32) -> bool {
    let mut code = 1;
    // SAFETY: the process is open until the end of the block.
    unsafe {
        let Ok(process) = OpenProcess(PROCESS_SYNCHRONIZE | PROCESS_QUERY_LIMITED_INFORMATION, false, owner) else { return false };
        WaitForSingleObject(process, INFINITE);
        _ = GetExitCodeProcess(process, &mut code);
        _ = CloseHandle(process);
    }
    // The app forgets the window before closing it.
    let by_the_app = app.panel.lock().unwrap().take_if(|p| p.owner == owner).is_none();
    // An Edge that crashed is not somebody closing it, and neither is Windows shutting down.
    // SAFETY: only asks for a number.
    !by_the_app && code == 0 && unsafe { GetSystemMetrics(SM_SHUTTINGDOWN) } == 0
}

fn window_closed(app: &App) {
    /// It may be opened and closed again with the question still there.
    static ASKING: AtomicBool = AtomicBool::new(false);
    let quit = match app.state.config().on_close.as_str() {
        "quit" => true,
        "background" => false,
        _ if ASKING.swap(true, Ordering::Relaxed) => return,
        _ => {
            let (quit, always) = ask();
            if always {
                let on_close = if quit { "quit" } else { "background" };
                _ = app.state.change_config::<()>(|c| Ok(crate::Config { on_close: on_close.into(), ..c.clone() }));
                _ = app.state.save();
            }
            ASKING.store(false, Ordering::Relaxed);
            quit
        }
    };
    if quit {
        app.state.quit();
    }
}

/// Whether to quit, and whether to do the same from now on. Leaving without an answer changes nothing: it keeps reading.
fn ask() -> (bool, bool) {
    type TaskDialog = unsafe extern "system" fn(*const TASKDIALOGCONFIG, *mut i32, *mut i32, *mut BOOL) -> HRESULT;
    const KEEP: i32 = 100;
    const LEAVE: i32 = 101;
    /// Nobody is looking at this app anymore, and Windows would leave the question behind the other windows.
    unsafe extern "system" fn on_top(window: HWND, what: u32, _: WPARAM, _: LPARAM, _: isize) -> HRESULT {
        if what == TDN_CREATED.0 as u32 {
            // SAFETY: the window has just been created.
            unsafe {
                _ = SetWindowPos(window, Some(HWND_TOPMOST), 0, 0, 0, 0, SWP_NOMOVE | SWP_NOSIZE);
                _ = SetForegroundWindow(window);
            }
        }
        HRESULT(0)
    }
    let title = HSTRING::from(text("What should the app do now?"));
    let keep = HSTRING::from(format!("{}\n{}", text("Keep reading in the background"), text("Its icon stays by the clock.")));
    let leave = HSTRING::from(text("Quit the app"));
    let always = HSTRING::from(text("Always do this. It can be changed in Settings."));
    let buttons = [(KEEP, &keep), (LEAVE, &leave)].map(|(id, name)| TASKDIALOG_BUTTON { nButtonID: id, pszButtonText: PCWSTR(name.as_ptr()) });
    let (mut chosen, mut checked) = (0, BOOL(0));
    // SAFETY: the texts and the buttons outlive the question. The function is looked for by its name because only the
    // version of the library asked for in the manifest has it, and a program without one would not even start.
    let answered = unsafe {
        SetThreadDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2);
        let question = TASKDIALOGCONFIG {
            cbSize: size_of::<TASKDIALOGCONFIG>() as u32,
            hInstance: HINSTANCE::from(GetModuleHandleW(None).unwrap_or_default()),
            dwFlags: TDF_ALLOW_DIALOG_CANCELLATION | TDF_USE_COMMAND_LINKS,
            pszWindowTitle: w!("Cenzontle Live"),
            Anonymous1: TASKDIALOGCONFIG_0 { pszMainIcon: PCWSTR(1 as _) },
            pszMainInstruction: PCWSTR(title.as_ptr()),
            cButtons: buttons.len() as u32,
            pButtons: buttons.as_ptr(),
            nDefaultButton: KEEP,
            pszVerificationText: PCWSTR(always.as_ptr()),
            pfCallback: Some(on_top),
            ..Default::default()
        };
        libloading::Library::new("comctl32.dll").is_ok_and(|library| {
            library.get::<TaskDialog>(b"TaskDialogIndirect").is_ok_and(|show| show(&question, &mut chosen, std::ptr::null_mut(), &mut checked).is_ok())
        })
    };
    if answered {
        return (chosen == LEAVE, checked.as_bool() && [KEEP, LEAVE].contains(&chosen));
    }
    // SAFETY: the texts outlive the call.
    let r =
        unsafe { MessageBoxW(None, &HSTRING::from(text("Keep reading in the background?")), w!("Cenzontle Live"), MB_YESNO | MB_ICONQUESTION | MB_TOPMOST) };
    (r == IDNO, false)
}

/// The process with the window, once it shows. If it ends without having shown it (a broken Edge, an antivirus), nobody
/// should be left without a panel.
fn watch_start(app: &App) -> Option<u32> {
    for _ in 0..60 {
        std::thread::sleep(Duration::from_millis(250));
        let mut panel = app.panel.lock().unwrap();
        let p = panel.as_mut()?;
        if !windows_of(p.owner).is_empty() {
            p.starting = false;
            return Some(p.owner);
        }
        match p.child.try_wait() {
            // It left the window to the Edge that was already open.
            Ok(Some(code)) if code.success() => p.owner = owner_of_the_window().unwrap_or(p.owner),
            Ok(Some(code)) => {
                *panel = None;
                drop(panel);
                could_not_open(app, &code.to_string());
                return None;
            }
            _ => {}
        }
    }
    let mut panel = app.panel.lock().unwrap();
    let p = panel.as_mut()?;
    p.starting = false;
    let owner = p.owner;
    if let Ok(Some(code)) = p.child.try_wait() {
        *panel = None;
        drop(panel);
        could_not_open(app, &code.to_string());
        return None;
    }
    Some(owner)
}

/// What the panel's own window takes, in MB, if it is open. The panel asks many times a second: it is measured now and then.
pub fn ram() -> Option<u64> {
    static LAST: Mutex<Option<(Instant, Option<u64>)>> = Mutex::new(None);
    let mut last = LAST.lock().unwrap();
    if let Some((when, mb)) = *last
        && when.elapsed() < Duration::from_secs(5)
    {
        return mb;
    }
    let owner = APP.get().and_then(|app| app.panel.lock().unwrap().as_ref().map(|p| p.owner));
    let mb = owner.filter(|&o| !windows_of(o).is_empty()).map(crate::memory::measure_opened_by);
    *last = Some((Instant::now(), mb));
    mb
}

fn owner_of_the_window() -> Option<u32> {
    let mut process = 0;
    // SAFETY: only looks for a window, by the title of the panel's page.
    unsafe {
        let window = FindWindowW(w!("Chrome_WidgetWin_1"), w!("Cenzontle Live")).ok()?;
        GetWindowThreadProcessId(window, Some(&mut process));
    }
    Some(process)
}

fn could_not_open(app: &App, reason: &str) {
    app.state.failure(&format!("The panel's own window could not open ({reason}). It opens in your browser."));
    open_browser(&app.url);
}

/// Full path of Edge, which Windows brings, or of Chrome.
fn browser() -> Option<PathBuf> {
    ["msedge.exe", "chrome.exe"].iter().find_map(|name| {
        let key = HSTRING::from(format!(r"SOFTWARE\Microsoft\Windows\CurrentVersion\App Paths\{name}"));
        [HKEY_LOCAL_MACHINE, HKEY_CURRENT_USER].iter().find_map(|root| {
            let mut path = [0u16; 512];
            let mut size = size_of_val(&path) as u32;
            // SAFETY: Windows writes at most `size` bytes.
            let r = unsafe { RegGetValueW(*root, &key, None, RRF_RT_REG_SZ, None, Some(path.as_mut_ptr().cast()), Some(&mut size)) };
            let length = path.iter().position(|c| *c == 0)?;
            let path = PathBuf::from(String::from_utf16_lossy(&path[..length]).trim_matches('"'));
            (r.is_ok() && path.is_file()).then_some(path)
        })
    })
}

/// The visible windows of a process.
fn windows_of(process: u32) -> Vec<HWND> {
    unsafe extern "system" fn look(window: HWND, data: LPARAM) -> BOOL {
        // SAFETY: `data` is the pair below, which lives until EnumWindows ends.
        unsafe {
            let (process, found) = &mut *(data.0 as *mut (u32, Vec<HWND>));
            let mut owner = 0;
            GetWindowThreadProcessId(window, Some(&mut owner));
            if owner == *process && IsWindowVisible(window).as_bool() {
                found.push(window);
            }
        }
        true.into()
    }
    let mut data = (process, Vec::new());
    // SAFETY: see `look`.
    _ = unsafe { EnumWindows(Some(look), LPARAM(&raw mut data as isize)) };
    data.1
}

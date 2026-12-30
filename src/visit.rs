//! When TikTok wants to check that a person is there, it shows them its real page, in a small window. If TikTok asks
//! for something, the person does it. As soon as TikTok gives its visitor cookie, the window closes by itself.
//!
//! It is not a session: nobody has to sign in, only that cookie is read, and the profile is deleted afterwards. On
//! Windows it is WebView2, in a process of its own that gives all its RAM back. On Linux, the installed browser. The
//! Android app does the same in `Panel.java`. A server has no screen to show it on.

use crate::state::State;
use crate::{connection, paths};
use std::path::Path;
use std::process::{Child, ChildStderr, ChildStdin, ChildStdout, Command, Stdio};
use std::sync::Mutex;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Duration;

static OPEN: AtomicBool = AtomicBool::new(false);
/// The browser, or this same program showing the page.
static CHILD: Mutex<Option<Child>> = Mutex::new(None);
static CLOSING: AtomicBool = AtomicBool::new(false);
/// How often to check whether the cookie has arrived.
const PAUSE_MS: u32 = 500;

pub fn possible() -> bool {
    cfg!(windows) || browser().is_some()
}

/// Opens the window, only one at a time. The connection notices by itself that there is a cookie.
pub fn open(state: &'static State) {
    if OPEN.swap(true, Ordering::Relaxed) {
        return;
    }
    std::thread::spawn(move || {
        let folder = paths::visit();
        _ = std::fs::remove_dir_all(&folder);
        match look(&folder) {
            Ok(None) => {} // whoever opened it closed it
            Ok(Some(value)) if connection::accept_cookie(&value) => {}
            Ok(Some(_)) => state.failure("TikTok answered something unexpected. Try again."),
            Err(e) => state.failure(&format!("Could not open TikTok here: {e}")),
        }
        remove(&folder, 20);
        OPEN.store(false, Ordering::Relaxed);
    });
}

/// The browser takes a moment to let go of its files.
fn remove(folder: &Path, tenths: u32) {
    for _ in 0..tenths {
        if std::fs::remove_dir_all(folder).is_ok() || !folder.exists() {
            break;
        }
        std::thread::sleep(Duration::from_millis(100));
    }
}

/// When the app opens: there is only something if it was closed abruptly with TikTok's page open.
pub fn forget() {
    _ = std::fs::remove_dir_all(paths::visit());
}

/// When the app closes: neither the window nor what it kept stays behind.
pub fn close() {
    CLOSING.store(true, Ordering::Relaxed);
    if OPEN.load(Ordering::Relaxed) {
        if let Some(mut child) = CHILD.lock().unwrap().take() {
            _ = child.kill();
            _ = child.wait();
        }
        // On Windows, the processes of WebView2 notice a bit later that theirs is gone.
        remove(&paths::visit(), 60);
    }
}

/// Opens the browser and keeps it at hand, both at once: if the app closed in between, its window would stay behind.
fn launch(command: &mut Command) -> Result<Pipes, String> {
    let mut place = CHILD.lock().unwrap();
    if CLOSING.load(Ordering::Relaxed) {
        return Err("the app is closing.".into());
    }
    let child = place.insert(command.spawn().map_err(|e| e.to_string())?);
    Ok((child.stdin.take(), child.stdout.take(), child.stderr.take()))
}
type Pipes = (Option<ChildStdin>, Option<ChildStdout>, Option<ChildStderr>);

/// Closes the window, if it is still open. false if it ended badly by itself.
fn end() -> bool {
    let Some(mut child) = CHILD.lock().unwrap().take() else { return true };
    for _ in 0..20 {
        match child.try_wait() {
            Ok(None) => std::thread::sleep(Duration::from_millis(50)),
            Ok(Some(end)) => return end.success(),
            Err(_) => return false,
        }
    }
    _ = child.kill();
    _ = child.wait();
    true
}

#[cfg(windows)]
fn browser() -> Option<std::path::PathBuf> {
    None
}

/// The first one installed that can be asked for its cookies.
#[cfg(not(windows))]
fn browser() -> Option<std::path::PathBuf> {
    let folders: Vec<_> = std::env::split_paths(&std::env::var_os("PATH")?).collect();
    ["google-chrome", "google-chrome-stable", "chromium", "chromium-browser", "microsoft-edge", "microsoft-edge-stable", "brave-browser"]
        .iter()
        .find_map(|name| folders.iter().map(|f| f.join(name)).find(|p| p.is_file()))
}

/// Shows the page until there is a cookie. None if the window was closed before.
///
/// The browser answers through a pipe that only this program has, and not through a port, which anyone on this computer
/// could use. If the app disappears, the pipe breaks and the browser closes.
#[cfg(not(windows))]
fn look(folder: &Path) -> Result<Option<String>, String> {
    use std::io::{BufRead, BufReader, Write};
    let browser = browser().ok_or("Chrome, Chromium or Edge is needed.")?;
    let page = connection::home_page();
    // It reads the orders from 3 and answers in 4.
    let (input, output, _) = launch(
        Command::new("/bin/sh")
            .args(["-c", r#"exec "$@" 3<&0 4>&1 </dev/null >/dev/null"#, "sh"])
            .arg(browser)
            .arg(format!("--app={page}"))
            .arg(format!("--user-data-dir={}", folder.display()))
            .args(["--remote-debugging-pipe", "--window-size=480,760", "--no-first-run", "--no-default-browser-check"])
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::null()),
    )?;
    let (mut orders, answers) = input.zip(output).ok_or("no pipes")?;
    let mut answers = BufReader::new(answers);
    let host = connection::home_host();
    let mut ask = |order: &str| {
        let mut answer = Vec::new();
        orders.write_all(order.as_bytes()).and_then(|_| orders.write_all(b"\0")).and_then(|_| answers.read_until(0, &mut answer)).ok()?;
        answer.pop()?;
        serde_json::from_slice::<serde_json::Value>(&answer).ok()
    };
    // Without an answer, the browser is closed or closing.
    while let Some(answer) = ask(r#"{"id":1,"method":"Storage.getCookies"}"#) {
        let cookies = answer["result"]["cookies"].as_array().into_iter().flatten();
        let theirs = |c: &&serde_json::Value| c["name"] == "ttwid" && c["domain"].as_str().is_some_and(|d| belongs(&host, d));
        if let Some(value) = cookies.filter(theirs).find_map(|c| c["value"].as_str()) {
            ask(r#"{"id":2,"method":"Browser.close"}"#);
            end();
            return Ok(Some(value.into()));
        }
        std::thread::sleep(Duration::from_millis(PAUSE_MS.into()));
    }
    if end() { Ok(None) } else { Err("the browser closed by itself.".into()) }
}

/// Whether a cookie of that domain is for this host.
#[cfg(not(windows))]
fn belongs(host: &str, domain: &str) -> bool {
    let domain = domain.trim_start_matches('.');
    !domain.is_empty() && host.strip_suffix(domain).is_some_and(|before| before.is_empty() || before.ends_with('.'))
}

/// This same program, opened with --visit-child, which writes the cookie.
#[cfg(windows)]
fn look(_: &Path) -> Result<Option<String>, String> {
    use std::io::Read;
    let program = std::env::current_exe().map_err(|e| e.to_string())?;
    let (_alive, output, errors) = launch(
        Command::new(program)
            .arg("--visit-child")
            .stdin(Stdio::piped()) // while it is open, the app is alive
            .stdout(Stdio::piped())
            .stderr(Stdio::piped()),
    )?;
    let (mut value, mut reason) = (String::new(), String::new());
    _ = output.map(|mut o| o.read_to_string(&mut value));
    _ = errors.map(|mut o| o.read_to_string(&mut reason));
    if end() { Ok(Some(value).filter(|v| !v.is_empty())) } else { Err(reason.trim().into()) }
}

#[cfg(windows)]
pub use webview::be_child;

#[cfg(windows)]
mod webview {
    use super::PAUSE_MS;
    use crate::{connection, paths, window};
    use std::cell::RefCell;
    use std::io::{Read, Write};
    use std::sync::mpsc::channel;
    use webview2_com::Microsoft::Web::WebView2::Win32::*;
    use webview2_com::{CreateCoreWebView2ControllerCompletedHandler, CreateCoreWebView2EnvironmentCompletedHandler, GetCookiesCompletedHandler, take_pwstr};
    use windows::Win32::Foundation::{HWND, LPARAM, LRESULT, RECT, WPARAM};
    use windows::Win32::Graphics::Gdi::{COLOR_WINDOW, HBRUSH, UpdateWindow};
    use windows::Win32::System::LibraryLoader::GetModuleHandleW;
    use windows::Win32::UI::HiDpi::{DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2, GetDpiForSystem, SetProcessDpiAwarenessContext};
    use windows::Win32::UI::WindowsAndMessaging::*;
    use windows::core::{HSTRING, PCWSTR, w};
    use windows_of_webview2::Win32::Foundation as theirs;
    use windows_of_webview2::Win32::System::Com::{COINIT_APARTMENTTHREADED, CoInitializeEx};
    use windows_of_webview2::core::{HSTRING as TheirText, Interface, PCWSTR as TheirPointer, PWSTR};

    thread_local! {
        static PAGE: RefCell<Option<ICoreWebView2Controller>> = const { RefCell::new(None) };
    }

    /// Shows the window until there is a cookie, which it writes, or until someone closes it.
    pub fn be_child() -> Result<(), String> {
        // If the app closes, its window goes too.
        std::thread::spawn(|| {
            _ = std::io::stdin().read_to_end(&mut Vec::new());
            std::process::exit(0);
        });
        run().map_err(|e| e.to_string())
    }

    fn run() -> Result<(), Box<dyn std::error::Error>> {
        // SAFETY: plain calls to Windows and WebView2, all from this thread. The texts outlive each call.
        unsafe {
            _ = SetProcessDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2);
            CoInitializeEx(None, COINIT_APARTMENTTHREADED).ok()?;
            let module = GetModuleHandleW(None)?;
            let class = w!("CenzontleLiveVisit");
            let icon = LoadIconW(Some(module.into()), PCWSTR(1 as _)).unwrap_or_default();
            let cursor = LoadCursorW(None, IDC_ARROW).unwrap_or_default();
            let background = HBRUSH((COLOR_WINDOW.0 + 1) as _);
            RegisterClassW(&WNDCLASSW {
                lpfnWndProc: Some(procedure),
                hInstance: module.into(),
                lpszClassName: class,
                hIcon: icon,
                hCursor: cursor,
                hbrBackground: background,
                ..Default::default()
            });
            let title = HSTRING::from(format!("TikTok · {}", window::text("This window closes by itself")));
            let pixels = |n: i32| n * GetDpiForSystem() as i32 / 96;
            let (x, y) = (CW_USEDEFAULT, CW_USEDEFAULT);
            let window =
                CreateWindowExW(WINDOW_EX_STYLE(0), class, &title, WS_OVERLAPPEDWINDOW, x, y, pixels(480), pixels(760), None, None, Some(module.into()), None)?;
            _ = ShowWindow(window, SW_SHOWNORMAL);
            _ = UpdateWindow(window);
            _ = SetForegroundWindow(window);

            let folder = TheirText::from(paths::visit().as_os_str());
            let (send, environment) = channel();
            CreateCoreWebView2EnvironmentCompletedHandler::wait_for_async_operation(
                Box::new(move |ready| Ok(CreateCoreWebView2EnvironmentWithOptions(TheirPointer::null(), &folder, None, &ready)?)),
                Box::new(move |code, environment| {
                    code?;
                    _ = send.send(environment);
                    Ok(())
                }),
            )?;
            let environment = environment.try_recv()?.ok_or("WebView2 did not start")?;
            let (send, controller) = channel();
            CreateCoreWebView2ControllerCompletedHandler::wait_for_async_operation(
                Box::new(move |ready| Ok(environment.CreateCoreWebView2Controller(theirs::HWND(window.0), &ready)?)),
                Box::new(move |code, controller| {
                    code?;
                    _ = send.send(controller);
                    Ok(())
                }),
            )?;
            let controller = controller.try_recv()?.ok_or("WebView2 did not start")?;
            let page = controller.CoreWebView2()?;
            PAGE.set(Some(controller));
            fit(window);
            page.Navigate(&TheirText::from(connection::home_page()))?;
            SetTimer(Some(window), 1, PAUSE_MS, None);
            let mut m = MSG::default();
            while GetMessageW(&mut m, None, 0, 0).0 > 0 {
                _ = TranslateMessage(&m);
                DispatchMessageW(&m);
            }
        }
        Ok(())
    }

    /// The page takes up the whole window.
    fn fit(window: HWND) {
        let mut r = RECT::default();
        // SAFETY: `r` outlives the call, and the controller belongs to this thread.
        unsafe {
            _ = GetClientRect(window, &mut r);
            PAGE.with_borrow(|p| _ = p.as_ref().map(|p| p.SetBounds(theirs::RECT { left: 0, top: 0, right: r.right, bottom: r.bottom })));
        }
    }

    /// Asks for the cookies of the page. The answer arrives later, in this same thread.
    fn ask(window: HWND) -> windows_of_webview2::core::Result<()> {
        let Some(controller) = PAGE.with_borrow(Clone::clone) else { return Ok(()) };
        let window = window.0 as isize;
        let answer = GetCookiesCompletedHandler::create(Box::new(move |code, list| {
            code?;
            if let Some(value) = list.and_then(|l| ttwid(&l).ok().flatten()) {
                _ = write!(std::io::stdout(), "{value}").and_then(|_| std::io::stdout().flush());
                // SAFETY: the window belongs to this thread.
                _ = unsafe { DestroyWindow(HWND(window as _)) };
            }
            Ok(())
        }));
        // SAFETY: plain calls to WebView2 from its own thread.
        unsafe {
            let manager = controller.CoreWebView2()?.cast::<ICoreWebView2_2>()?.CookieManager()?;
            manager.GetCookies(&TheirText::from(connection::home_page()), &answer)
        }
    }

    fn ttwid(list: &ICoreWebView2CookieList) -> windows_of_webview2::core::Result<Option<String>> {
        // SAFETY: WebView2 writes in variables that live here, and `take_pwstr` frees its texts.
        unsafe {
            let mut count = 0;
            list.Count(&mut count)?;
            for i in 0..count {
                let cookie = list.GetValueAtIndex(i)?;
                let (mut name, mut value) = (PWSTR::null(), PWSTR::null());
                cookie.Name(&mut name)?;
                cookie.Value(&mut value)?;
                let (name, value) = (take_pwstr(name), take_pwstr(value));
                if name == "ttwid" && !value.is_empty() {
                    return Ok(Some(value));
                }
            }
        }
        Ok(None)
    }

    unsafe extern "system" fn procedure(window: HWND, m: u32, w: WPARAM, l: LPARAM) -> LRESULT {
        match m {
            WM_SIZE => fit(window),
            WM_TIMER => _ = ask(window),
            WM_DESTROY => {
                // SAFETY: this ends the loop in `run`, in this thread.
                unsafe {
                    if let Some(page) = PAGE.take() {
                        _ = page.Close();
                    }
                    PostQuitMessage(0);
                }
            }
            // SAFETY: the same arguments Windows gave.
            _ => return unsafe { DefWindowProcW(window, m, w, l) },
        }
        LRESULT(0)
    }
}

#[cfg(all(test, not(windows)))]
mod tests {
    #[test]
    fn only_cookies_of_tiktok() {
        for good in [".tiktok.com", "www.tiktok.com", "tiktok.com"] {
            assert!(super::belongs("www.tiktok.com", good), "{good}");
        }
        for bad in ["", ".", "nottiktok.com", "ok.com", "www.tiktok.com.bad.com", "m.tiktok.com"] {
            assert!(!super::belongs("www.tiktok.com", bad), "{bad}");
        }
    }
}

#!/usr/bin/env python3
"""TikTok wants to check that a person is there: its page opens in a real window, gives the cookie and closes by itself.

  cargo build --release && python3 tests/visit.py [path of the executable]

On Linux it needs a Chromium: the installed one, or the one in CHROME.
"""
import json, os, pathlib, subprocess, sys, tempfile, time, urllib.request

ROOT = pathlib.Path(__file__).resolve().parent.parent
EXE = pathlib.Path(sys.argv[1] if len(sys.argv) > 1 else ROOT / "target/release/cenzontle-live").resolve()
PORT, SIMULATED = 8817, 9217
WINDOWS = os.name == "nt"


def ask(path, body=None):
    r = urllib.request.Request(f"http://127.0.0.1:{PORT}{path}", None if body is None else body.encode(), {"X-Panel": "1"})
    with urllib.request.urlopen(r, timeout=30) as a:
        text = a.read()
    return json.loads(text) if text[:1] in b"{[" and text else text


def wait(what, condition, seconds):
    start, last = time.time(), None
    while time.time() - start < seconds:
        try:
            if condition():
                return print(f"ok: {what} ({time.time() - start:.1f} s)", flush=True)
        except OSError as e:
            last = e
        time.sleep(0.2)
    raise AssertionError(f"{what}: {last or [l['text'] for l in ask('/panel')['feed']]}")


with tempfile.TemporaryDirectory(ignore_cleanup_errors=True) as folder:
    here = pathlib.Path(folder)
    env = {**os.environ, "TTS_TEST_SERVER": f"127.0.0.1:{SIMULATED}"}
    env |= dict.fromkeys(["APPDATA", "LOCALAPPDATA"] if WINDOWS else ["XDG_CONFIG_HOME", "XDG_DATA_HOME"], folder)
    if not WINDOWS:
        # Tests run without a screen, and in containers without Chrome's sandbox.
        chrome = os.environ.get("CHROME") or "google-chrome"
        fake = here / "bin/google-chrome"
        fake.parent.mkdir()
        fake.write_text(f'#!/bin/sh\nPATH="{os.environ["PATH"]}" exec "{chrome}" --headless=new --no-sandbox "$@"\n')
        fake.chmod(0o755)
        env["PATH"] = f"{fake.parent}:{env['PATH']}"
    simulator = subprocess.Popen([sys.executable, str(ROOT / "tests/fake_tiktok.py"), str(SIMULATED), "2", "demo", "robot"], stdout=subprocess.DEVNULL)
    app = subprocess.Popen([str(EXE), "--port", str(PORT), "--no-voice"], env=env, stdout=subprocess.DEVNULL)
    try:
        wait("opens", lambda: ask("/config")["can_visit"], 20)
        ask("/config", json.dumps({"username": "test"}))
        ask("/connect", "")
        wait("says that TikTok wants to check", lambda: ask("/panel")["robot"], 20)
        ask("/visit-tiktok", "")
        ask("/visit-tiktok", "")  # twice: only one window
        wait("connects with what TikTok gave", lambda: ask("/panel")["connected"], 60)
        assert not ask("/panel")["robot"]
        left = [p for p in here.rglob("visit") if p.is_dir()]
        wait("nothing of the visit is left", lambda: not any(p.exists() for p in left), 10)
        ask("/visit-tiktok", "")
        wait("opens again", lambda: any(p.is_dir() for p in here.rglob("visit")), 20)
        ask("/quit", "")
        app.wait(20)
        assert not any(p.exists() for p in here.rglob("visit")), "the profile was left behind"
        if not WINDOWS:
            wait("the browser closes with the app", lambda: subprocess.run(["pgrep", "-f", f"user-data-dir={folder}"], stdout=subprocess.DEVNULL).returncode, 10)
        print("ok: closing the app leaves nothing behind")
    finally:
        app.kill()
        simulator.kill()
print("All good.")

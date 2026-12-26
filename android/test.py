#!/usr/bin/env python3
"""Tests the app on an emulator (or on a phone with USB debugging) without a real live.

  TEST=1 ABIS=x86_64 android/build.sh
  python3 android/test.py [apk]

It checks that it connects, that it reads aloud, that skipping cuts the voice, that it keeps reading without the screen and that it goes away at the end. It leaves screenshots next to the APK and shows the RAM.
"""
import http.server, io, itertools, json, os, re, subprocess, sys, threading, time, urllib.request, wave
from pathlib import Path

root = Path(__file__).resolve().parent.parent
apk = Path(sys.argv[1]) if len(sys.argv) > 1 else root / "target/android/cenzontle-live.apk"
APP = "app.cenzontlelive"
PASSWORD = "password-from-test"
# On an emulator without acceleration everything takes far longer.
PATIENCE = float(os.environ.get("PATIENCE", 1))
sdk = os.environ.get("ANDROID_HOME")
ADB = [str(Path(sdk) / "platform-tools/adb") if sdk else "adb"]


def adb(*args, text=True, must_work=True):
    r = subprocess.run(ADB + list(args), capture_output=True, timeout=300 * PATIENCE)
    if must_work and r.returncode:
        raise SystemExit(f"adb {' '.join(args)}: {(r.stdout + r.stderr).decode(errors='replace')}")
    return r.stdout.decode(errors="replace") if text else r.stdout


def log():
    return adb("logcat", "-d", "-v", "raw", "-s", "tts:D")


def spoken():
    return len(re.findall(r"^read", log(), re.M))


def request(path, data=None):
    r = urllib.request.Request(f"http://127.0.0.1:{port}{path}", data=data, headers={"X-Panel": "1", "X-Password": PASSWORD})
    with urllib.request.urlopen(r, timeout=20 * PATIENCE) as answer:
        return json.load(answer)


def wait(what, condition, seconds):
    limit = time.time() + seconds * PATIENCE
    while time.time() < limit:
        try:
            if condition():
                return print("ok:", what, flush=True)
        except OSError:
            pass  # the app does not answer yet
        time.sleep(1)
    print(adb("logcat", "-d", "-t", "60", must_work=False))
    try:
        print("In the panel:", *(l["text"] for l in request("/panel")["feed"][-20:]), sep="\n  ")
    except OSError as e:
        print("The app does not answer:", e)
    logged = adb("logcat", "-d", "-v", "time", "-s", "tts:D")[-4000:]
    if pid := process():
        # What each thread was doing. Only emulators let it be read.
        adb("root", must_work=False)
        adb("wait-for-device", must_work=False)
        print(adb("shell", f"kill -3 {pid}; sleep 3; cat $(ls -t /data/anr/* | head -1) | grep -A 12 -E '^\"(voice|listen|look|main)\"'", must_work=False))
    else:
        print("The app is gone. Android says why:")
        print(adb("shell", "dumpsys", "activity", "exit-info", APP, must_work=False)[:3000])
        print(adb("logcat", "-b", "crash", "-d", must_work=False)[-4000:])
        print("\n".join(l for l in adb("logcat", "-b", "events", "-d", must_work=False).splitlines() if APP in l)[-4000:])
    raise SystemExit(f"FAILED: {what} ({time.strftime('%H:%M:%S', time.gmtime())} UTC)\n--- what the app logged\n{logged}")


def process():
    return adb("shell", "pidof", APP, must_work=False).strip()


def tap(text):
    """Taps what says `text`. false if it is not on the screen."""
    said = adb("shell", "uiautomator", "dump", "/sdcard/screen.xml", "2>&1", must_work=False)
    screen = adb("shell", "cat", "/sdcard/screen.xml", must_work=False)
    adb("shell", "rm", "-f", "/sdcard/screen.xml")
    found = re.search(rf'text="{re.escape(text)}"[^>]*bounds="\[(\d+),(\d+)\]\[(\d+),(\d+)\]"', screen, re.I)  # it shows buttons in capitals
    if not found:
        texts = re.findall('text="([^"]+)"', screen)[:20]
        print(f"  “{text}” is not on the screen: {said.strip()} {texts}", flush=True)
        return False
    left, top, right, bottom = map(int, found.groups())
    adb("shell", "input", "tap", str((left + right) // 2), str((top + bottom) // 2))
    return True


def in_front():
    return any("Resumed" in l and APP in l for l in adb("shell", "dumpsys", "activity", "activities").splitlines())


def ram(when):
    data = adb("shell", "dumpsys", "meminfo", APP)
    total = re.search(r"TOTAL(?: PSS)?:?\s+(\d+)", data[data.find("App Summary"):])
    print(f"RAM {when}: {int(total[1]) // 1024} MB", flush=True)
    print(data[data.find("App Summary"):data.find("Objects")].rstrip(), flush=True)


def pitch():
    """Half a second of square wave."""
    f = io.BytesIO()
    with wave.open(f, "wb") as w:
        w.setnchannels(1)
        w.setsampwidth(2)
        w.setframerate(16000)
        w.writeframes((b"\x00\x20" * 20 + b"\x00\xe0" * 20) * 200)
    return f.getvalue()


def capture(name):
    (apk.parent / f"capture-{name}.png").write_bytes(adb("exec-out", "screencap", "-p", text=False))


class Computer(http.server.BaseHTTPRequestHandler):
    """The app of a computer with the remote control on. Its page goes back to the phone when it is told to."""

    asked, leave = [], False

    def do_GET(self):
        Computer.asked.append((self.path, self.headers["User-Agent"]))
        body = b"<h1>The computer</h1><script>setInterval(() => fetch('/leave').then(r => r.ok && (location.href = '/control-stop')), 1000)</script>"
        self.send_response(404 if self.path == "/leave" and not Computer.leave else 200)
        self.send_header("Content-Type", "text/html")
        self.send_header("Content-Length", str(len(body)))
        self.end_headers()
        self.wfile.write(body)

    def log_message(self, *_):
        pass


print("Voice engines:", adb("shell", "cmd", "package", "query-services", "--brief", "-a", "android.intent.action.TTS_SERVICE", must_work=False).split(), flush=True)
adb("uninstall", APP, must_work=False)
adb("install", "-g", str(apk))
adb("shell", "setprop", "log.tag.tts", "DEBUG")
# A new emulator spends its first minutes updating Google services, and takes the memory and the network from what
# is being tested. The voice does not need them.
adb("shell", "pm", "disable-user", "--user", "0", "com.google.android.gms", must_work=False)
adb("logcat", "-c")
adb("logcat", "-b", "crash", "-c", must_work=False)
checking = None


def simulate():
    return subprocess.Popen([sys.executable, str(root / "tests/fake_tiktok.py"), "9000", "2"], stdout=subprocess.DEVNULL)


simulator = simulate()
try:
    adb("reverse", "tcp:9000", "tcp:9000")
    port = int(adb("forward", "tcp:0", "tcp:8765"))
    adb("shell", "am", "start", "-W", "-n", f"{APP}/.Panel", "--es", "server", "127.0.0.1:9000", "--es", "password", PASSWORD)
    wait("opens", lambda: request("/config")["android"], 60)
    pid = process()
    config = request("/config")["config"]
    # The English voice is the only one emulators bring without internet. The rule tests the sounds and, with an
    # address that always answers a 4xx error, that Android lets the certificates be checked. There are several because
    # the emulator can't always reach each of them.
    addresses = itertools.cycle(f"https://{host}/no-exists" for host in ["api.github.com", "huggingface.co", "pypi.org"])
    rule = {"when": "follow", "sound": "a-pitch.wav", "webhook": next(addresses)}
    config.update(username="test", language="en", rules=[rule])
    request("/file?name=pitch.wav", pitch())
    request("/config", json.dumps(config).encode())
    request("/simulate", b'{"kind": "follow"}')
    wait("plays a sound", lambda: re.search("^playing", log(), re.M), 30)

    def https():
        if any("failed: http status: 4" in l["text"] for l in request("/panel")["feed"]):
            return True
        time.sleep(4)  # the emulator's network takes a while to be ready: it insists
        rule["webhook"] = next(addresses)
        request("/config", json.dumps(config).encode())
        request("/simulate", b'{"kind": "follow"}')
        return False

    wait("talks to an HTTPS server", https, 120)
    request("/connect", b"")
    wait("connects", lambda: request("/panel")["connected"], 30)
    wait("reads aloud", lambda: spoken() >= 3, 90)
    capture("live")
    ram("with the page open")

    # Without a live it only says what it is asked to, so it is clear what gets cut.
    request("/disconnect", b"")
    request("/clear", b"")
    before = log()
    request("/say", json.dumps({"text": "This is a very long message. " * 20}).encode())
    wait("starts a long message", lambda: "starts" in log()[len(before):], 30)
    request("/skip", b"")
    wait("skipping cuts the voice", lambda: "cut" in log()[len(before):], 5)

    request("/connect", b"")
    wait("connects again", lambda: request("/panel")["connected"], 30)
    wait("does not let the phone sleep", lambda: "tts:live" in adb("shell", "dumpsys", "power"), 30)
    # Android only describes a screen that stays still, and with a chat it never does: TikTok goes away for a moment.
    simulator.kill()
    wait("notices the outage", lambda: not request("/panel")["connected"], 30)
    assert in_front(), "the app is not in front"
    adb("shell", "input", "keyevent", "KEYCODE_BACK")
    wait("in the middle of a live, leaving asks what to do", lambda: tap("Always do this. It can be changed in Settings."), 60)
    assert in_front(), "it left without waiting for the answer"
    capture("question")
    # A slow emulator can lose a tap: whoever sees the question still there taps again.
    wait("the answer takes it to the background", lambda: not in_front() or tap("Keep reading") and not in_front(), 60)
    assert request("/config")["config"]["on_close"] == "background", "the answer was not saved"
    simulator = simulate()
    wait("connects by itself after the outage", lambda: request("/panel")["connected"], 90)
    adb("shell", "input", "keyevent", "KEYCODE_HOME")
    adb("shell", "cmd", "statusbar", "expand-notifications", must_work=False)
    time.sleep(3 * PATIENCE)
    capture("notification")
    adb("shell", "cmd", "statusbar", "collapse", must_work=False)
    # 30 s after leaving, the page is closed and only the voice stays.
    time.sleep(35)
    before = spoken()
    wait("keeps reading without the screen", lambda: spoken() >= before + 3, 60)
    ram("without the page")
    request("/disconnect", b"")
    wait("without a live or the screen, the service goes away", lambda: "Service" not in adb("shell", "dumpsys", "activity", "services", APP), 60)
    assert pid and process() == pid, "the app closed"

    # TikTok wants to check that a person is there: its page opens on top, gives the cookie and goes away by itself.
    adb("shell", "pm", "clear", APP)
    adb("shell", "pm", "grant", APP, "android.permission.POST_NOTIFICATIONS", must_work=False)
    adb("reverse", "tcp:9001", "tcp:9001")
    checking = subprocess.Popen([sys.executable, str(root / "tests/fake_tiktok.py"), "9001", "2", "demo", "robot"], stdout=subprocess.DEVNULL)
    adb("shell", "am", "start", "-W", "-n", f"{APP}/.Panel", "--es", "server", "127.0.0.1:9001", "--es", "password", PASSWORD, "--ei", "visit", str(int(20 * PATIENCE)))
    wait("opens again", lambda: request("/config")["can_visit"], 60)
    request("/config", b'{"username": "test"}')
    request("/connect", b"")
    wait("says that TikTok wants to check", lambda: request("/panel")["robot"], 60)
    capture("check")
    wait("connects with what TikTok gave", lambda: request("/panel")["connected"], 120)
    time.sleep(3 * PATIENCE)
    capture("after-the-check")

    # Quitting, the same as “Close” in the notification: nothing stays open, and what is written once a minute is
    # written before leaving.
    request("/config", b'{"on_close": "quit"}')
    adb("shell", "input", "keyevent", "KEYCODE_BACK")
    wait("with “Quit” chosen, leaving closes it", lambda: not process(), 30)
    adb("root", must_work=False)
    adb("wait-for-device")
    port = int(adb("forward", "tcp:0", "tcp:8765"))  # `root` starts the connection again, and forgets the one there was
    if adb("shell", "id", "-u").strip() == "0":
        assert "session.json" in adb("shell", "ls", "-R", f"/data/data/{APP}"), "the live was not saved when closing"
        print("ok: saves the live when closing", flush=True)

    # As a remote control: the page of the computer, which the emulator sees at 10.0.2.2, and nothing of the app on the phone.
    computer = http.server.ThreadingHTTPServer(("127.0.0.1", 8766), Computer)
    threading.Thread(target=computer.serve_forever, daemon=True).start()
    services = lambda: adb("shell", "dumpsys", "activity", "services", APP)
    adb("shell", "am", "start", "-W", "-n", f"{APP}/.Panel", "--es", "password", PASSWORD, "--es", "control", "10.0.2.2:8766#ABCD-EFGH")
    wait("opens the page of the computer", lambda: any(path == "/remote" and "CenzontleLive" in agent for path, agent in Computer.asked), 90)
    wait("meanwhile, the phone reads nothing", lambda: "LiveService" not in services(), 30)
    capture("computer")
    adb("shell", "am", "force-stop", APP)
    Computer.asked.clear()
    adb("shell", "am", "start", "-W", "-n", f"{APP}/.Panel", "--es", "password", PASSWORD)
    wait("remembers the computer", lambda: any(path == "/mobile" for path, _ in Computer.asked), 60)
    assert "LiveService" not in services(), "it also started on the phone"
    Computer.leave = True
    wait("goes back to being the app of the phone", lambda: request("/config")["android"] and "LiveService" in services(), 60)
    adb("shell", "am", "force-stop", APP)
    computer.shutdown()
    computer.server_close()
    adb("shell", "am", "start", "-W", "-n", f"{APP}/.Panel", "--es", "password", PASSWORD, "--es", "control", "10.0.2.2:8766#ABCD-EFGH")
    wait("says that the computer does not answer, and how to go on without it", lambda: tap("Use only this phone"), 90)
    wait("and goes on without it", lambda: "LiveService" in services(), 60)
    assert APP not in adb("logcat", "-b", "crash", "-d", must_work=False), adb("logcat", "-b", "crash", "-d")
finally:
    simulator.kill()
    if checking:
        checking.kill()
print("All good.")

#!/usr/bin/env python3
"""Checks the compiled program from start to finish, without a real live.

  python3 tests/smoke.py <path of the executable>

It downloads a voice (20 MB), synthesises, connects to the simulated TikTok and checks that the voice engine gives back its RAM when idle. While it waits for that, it checks the web service.
"""
import atexit, json, os, re, subprocess, sys, tempfile, time, urllib.request, wave
from pathlib import Path

from server import verify

exe = str(Path(sys.argv[1]).resolve())
here = Path(__file__).parent
# Folder with accents and spaces, like many people's username.
house = Path(tempfile.mkdtemp()) / "José Núñez"
house.mkdir()
environment = dict(os.environ, XDG_CONFIG_HOME=str(house), XDG_DATA_HOME=str(house / "d"), APPDATA=str(house), LOCALAPPDATA=str(house / "d"))
PORT, SERVICE_PORT, TIKTOK_PORT = "8810", "8811", "8812"
environment["TTS_TEST_SERVER"] = "127.0.0.1:" + TIKTOK_PORT
VOICE = "es_ES-carlfm-x_low-int8"
# The usual is 7 MB on Linux and 13 on Windows, where the system's libraries count too.
MAX_RAM = 18 if os.name == "nt" else 10


def launch(*command, **options):
    """Leaves it open until this test ends, well or badly."""
    atexit.register(subprocess.Popen(command, **options).kill)


def run_loop(*args, code=0, **variables):
    r = subprocess.run([exe, *args], env={**environment, **variables}, capture_output=True, timeout=120)
    output = (r.stdout + r.stderr).decode("utf-8", "replace").strip()
    print(f"$ {' '.join(args)}\n{output}\n", flush=True)
    assert r.returncode == code, f"ended with {r.returncode}"
    return output


def synthesize(*args):
    file = house / "test.wav"
    file.unlink(missing_ok=True)
    run_loop("--test", "Hola a todos, hello everyone", "--save", str(file), *args)
    with wave.open(str(file)) as w:
        samples = w.readframes(w.getnframes())
        assert w.getnframes() / w.getframerate() > 0.8, "audio too short"
    assert max(samples) > 0, "silent audio"


def request(path, data=None):
    request = urllib.request.Request(f"http://127.0.0.1:{PORT}{path}", headers={"X-Panel": "1"}, data=data)
    with urllib.request.urlopen(request, timeout=10) as r:
        return json.load(r)


def wait(what, condition, seconds):
    limit = time.time() + seconds
    while time.time() < limit:
        if condition(request("/panel")):
            return print("ok:", what, flush=True)
        time.sleep(0.5)
    raise SystemExit(f"FAILED: {what}\n{json.dumps(request('/panel'), ensure_ascii=False, indent=1)}")


# Whom the updates trust can only be changed in the program made for testing them: see tests/update.py.
assert not [w for w in (b"TTS_TEST_KEY", b"TTS_TEST_VERSION") if w in Path(exe).read_bytes()], "the test key would work in the published program"

# First of all, so that it already answers when the app connects.
launch(sys.executable, str(here / "fake_tiktok.py"), TIKTOK_PORT, "5", stdout=subprocess.DEVNULL)
voices = run_loop("--voices").splitlines()
if voices:
    synthesize("--voice", voices[0], "--language", "en")
if os.name == "nt":
    assert any("Microsoft" in v for v in voices), "the Windows voices were not found"
    icon = (here.parent / "src/icon.ico").read_bytes()
    assert icon[-2000:] in Path(exe).read_bytes(), "the program has no icon"
    assert b"vcruntime" not in Path(exe).read_bytes().lower(), "it needs a DLL that a freshly installed Windows may not have"
run_loop("--download", VOICE)
synthesize("--voice", "piper:" + VOICE)

# A web service must not be able to open without a password.
for bad in ["", "short"]:
    assert "password" in run_loop("--server", code=1, PORT=SERVICE_PORT, TTS_PASSWORD=bad)

key = "contraseña de prueba"
offload = str(house / "service")
launch(exe, "test", "--port", PORT, env=environment)
launch(exe, "--server", env=dict(environment, PORT=SERVICE_PORT, TTS_PASSWORD=key, XDG_CONFIG_HOME=offload, APPDATA=offload))
time.sleep(2)
config = request("/config")["config"]
# Without a sound card, the audio overlay lets the voice be tested all the same.
config.update(voice="piper:" + VOICE, audio_in_overlay=True, hotkeys=True, username="test")
request("/config", json.dumps(config).encode())
wait("connected and with messages", lambda p: p["connected"] and p["stats"]["diamonds"] > 0, 20)
sample = subprocess.Popen([sys.executable, str(here.parent / "examples/python/events.py"), f"http://127.0.0.1:{PORT}"], stdout=subprocess.PIPE)
line = sample.stdout.readline().decode("utf-8", "replace")
sample.kill()
assert "@test" in line or "Waiting" in line, line
print("ok: the Python example receives events", flush=True)
assert request("/panel")["update"]["version"] == "99.0.0", "it does not tell that there is a newer version"
request("/config", json.dumps({"check_updates": False}).encode())
assert request("/panel")["update"] is None, "it goes on telling after unticking it"
print("ok: it tells when there is a newer version, unless told not to", flush=True)
wait("the voice speaks", lambda p: p["voice_ram"], 30)
wait("reconnects after an outage", lambda p: p["connected"] and any("Trying again" in l["text"] for l in p["feed"]), 20)
last = [(l["kind"], l["text"]) for l in request("/panel")["feed"] if l["nick"] == "Fer"]
assert [k for k, _ in last] == ["chat", "subscription", "gift"] and "6" in last[2][1], f"before the outage: {last}"
print("ok: the question, the super fan and the streak cut by the outage are not lost", flush=True)
p = request("/panel")
print(f"RAM: app {p['ram']} MB, voice {p['voice_ram']} MB", flush=True)
assert p["ram"] <= MAX_RAM, "the app uses too much RAM"
assert "already open" in run_loop("--port", PORT)
assert f"127.0.0.1:{PORT}" in run_loop("--port", "8815"), "a second copy used the same settings"
print("ok: opening it twice leads to the open one, also with another port", flush=True)


def window_processes(what="[math]::Round($_.PrivatePageCount / 1MB)"):
    """MB of each process of the panel's window, which has a profile of its own."""
    query = r"Get-CimInstance Win32_Process | Where-Object { $_.CommandLine -like '*cenzontle-live\window*' -and $_.Name -in 'msedge.exe','chrome.exe' } | ForEach-Object { " + what + " }"
    r = subprocess.run(["powershell", "-NoProfile", "-Command", query], capture_output=True, text=True, errors="replace")
    if r.stderr.strip():
        print("window_processes:", r.stderr[:600], flush=True)
    return [int(n) for n in r.stdout.split()]


WM_CLOSE, CLICK_BUTTON, TICK = 0x10, 0x400 + 102, 0x400 + 113
KEEP, LEAVE = 100, 101


def find_windows(kind):
    """The visible ones called “Cenzontle Live” of that class."""
    import ctypes

    user, found, last = ctypes.WinDLL("user32"), [], None
    user.FindWindowExW.restype = ctypes.c_void_p
    user.FindWindowExW.argtypes = [ctypes.c_void_p, ctypes.c_void_p, ctypes.c_wchar_p, ctypes.c_wchar_p]
    while last := user.FindWindowExW(None, last, kind, None):
        title = ctypes.create_unicode_buffer(99)
        user.GetWindowTextW(ctypes.c_void_p(last), title, 99)
        if title.value.startswith("Cenzontle Live") and user.IsWindowVisible(ctypes.c_void_p(last)):
            found.append(last)
    return found


def find_panel():
    """The user's browser may have the panel in a tab, with the same name."""
    import ctypes

    windows, theirs = find_windows("Chrome_WidgetWin_1"), window_processes("$_.ProcessId")

    def owner(window):
        process = ctypes.c_ulong()
        ctypes.WinDLL("user32").GetWindowThreadProcessId(ctypes.c_void_p(window), ctypes.byref(process))
        return process.value

    return [w for w in windows if owner(w) in theirs]


def tell(window, what, w=0, l=0):
    import ctypes

    ctypes.WinDLL("user32").PostMessageW(ctypes.c_void_p(window), what, ctypes.c_void_p(w), ctypes.c_void_p(l))


def until(what, condition, seconds=40):
    limit = time.time() + seconds
    while time.time() < limit:
        if r := condition():
            print("ok:", what, flush=True)
            return r
        time.sleep(0.5)
    raise SystemExit(f"FAILED: {what}")


def open_and_close(*args):
    """As a person: opens the app, waits for its window and closes it."""
    launch(exe, *args, "--port", PORT, env=environment)
    window = until("the panel opens", find_panel)[0]
    time.sleep(3)
    tell(window, WM_CLOSE)
    until("its window goes away", lambda: not window_processes())


if os.name == "nt":
    query = f"$v = (Get-Item '{exe}').VersionInfo; \"$($v.FileDescription)|$($v.CompanyName)|$($v.ProductVersion)\""
    version = next(l for l in (here.parent / "Cargo.toml").read_text().splitlines() if l.startswith("version")).split('"')[1]
    details = subprocess.run(["powershell", "-NoProfile", "-Command", query], capture_output=True, text=True).stdout.strip()
    print("details of the file:", details, flush=True)
    assert details == f"Cenzontle Live|AdairRempty|{version}", "the program does not say what it is"
    said = []
    limit = time.time() + 40
    while not (mb := window_processes()) and time.time() < limit:
        said += [l["text"] for l in request("/panel")["feed"] if l["kind"] == "failure" and l["text"] not in said]
        time.sleep(1)
    time.sleep(5)  # until it finishes loading
    mb = window_processes()
    print(f"RAM: the panel's window, {sum(mb)} MB in {len(mb)} processes", flush=True)
    assert mb, f"the panel did not open in its own window: {said}"

    def agree():
        # Edge opens helpers that last seconds, and the app does not measure at the same moment as this test.
        mb, told = sum(window_processes()), request("/panel")["window_ram"]
        print(f"RAM: the window takes {mb} MB and the app says {told}", flush=True)
        return told and abs(told - mb) <= max(25, mb // 4)

    until("the app tells what its window takes", agree)
    request("/config", json.dumps({"panel_in_browser": True}).encode())
    limit = time.time() + 30
    while window_processes() and time.time() < limit:
        time.sleep(1)
    assert not window_processes(), "in browser mode its own window is still open"
    print(f"RAM: in browser mode, only the app: {request('/panel')['ram']} MB", flush=True)

    # The keyboard shortcuts change without opening the app again.
    import ctypes

    user, CONTROL_SHIFT, F9 = ctypes.WinDLL("user32"), 2 | 4, 0x78

    def taken():
        free = user.RegisterHotKey(None, 1, CONTROL_SHIFT, F9)
        if free:
            user.UnregisterHotKey(None, 1)
        return not free

    assert not taken(), "another program has Ctrl+Shift+F9"
    request("/config", json.dumps({"shortcuts": {"pause": "ctrl+shift+f9"}}).encode())
    until("the new shortcut works right away", taken)
    user.FindWindowW.restype = ctypes.c_void_p
    thread = user.GetWindowThreadProcessId(ctypes.c_void_p(user.FindWindowW("CenzontleLive", None)), None)
    for paused in (True, False):
        user.PostThreadMessageW(thread, 0x312, 0, 0)  # what Windows sends when it is pressed
        until("and it does its command", lambda: request("/panel")["paused"] == paused)
    request("/config", json.dumps({"hotkeys": False}).encode())
    until("and turned off, it gives the keys back", lambda: not taken())

    # Closing the window: the app asks, does it, and remembers it if told to.
    request("/config", json.dumps({"panel_in_browser": False}).encode())
    assert not find_windows("#32770"), "it asked although the app itself closed the window"
    open_and_close()
    question = until("closing the window asks what to do", lambda: find_windows("#32770"))[0]
    tell(question, CLICK_BUTTON, KEEP)
    until("and it is answered", lambda: not find_windows("#32770"))
    assert request("/config")["config"]["on_close"] == "ask", "it remembered an answer without being told to"
    open_and_close()
    question = until("the next time it asks again", lambda: find_windows("#32770"))[0]
    tell(question, TICK, 1)
    tell(question, CLICK_BUTTON, KEEP)
    until("“Always do this” is remembered", lambda: request("/config")["config"]["on_close"] == "background")
    open_and_close()
    time.sleep(3)
    assert not find_windows("#32770") and request("/panel"), "it asked again, or it closed"
    print("ok: and it goes on in the background without asking", flush=True)
for command in ["disconnect", "clear", "skip"]:
    run_loop("--command", command, "--port", PORT)
# The 45 s the voice takes to close leave time to check the web service.
ram = verify("http://127.0.0.1:" + SERVICE_PORT, key)
print(f"RAM: web service {ram} MB", flush=True)
assert ram <= MAX_RAM, "the web service uses too much RAM"
wait("the voice gives back its RAM when idle", lambda p: p["voice_ram"] is None, 70)

# Deleting the voice in use, with its files open.
request("/say", json.dumps({"text": "one, two, three, four, five, six"}).encode())
wait("the voice to be deleted is open", lambda p: p["voice_ram"], 30)
request("/voice-delete", json.dumps({"voice": VOICE}).encode())
c = request("/config")
assert "piper:" + VOICE not in c["voices"] and c["config"]["voice"] == "", "the deleted voice is still in the list"
print("ok: a voice in use can be deleted")

# What docs/openapi.yaml promises has to exist.
missing = []
for path, methods in re.findall(r"^  (/[\w-]+):\n((?:    .*\n)+)", (here.parent / "docs/openapi.yaml").read_text("utf-8"), re.M):
    if path == "/quit":
        continue  # the last one, below
    for method in re.findall(r"^    (get|post):", methods, re.M):
        address = f"http://127.0.0.1:{PORT}{path}" + ("?m=goals" if path == "/state" else "")
        r = urllib.request.Request(address, data=b"{}" if method == "post" else None, headers={"X-Panel": "1"})
        try:
            urllib.request.urlopen(r, timeout=10).close()
        except urllib.error.HTTPError as e:
            missing += [f"{method} {path}"] if e.code in (404, 405) else []
assert not missing, f"documented but not there: {missing}"
print("ok: every documented path exists")

run_loop("--command", "quit", "--port", PORT)
time.sleep(3)
try:
    request("/panel")
except OSError:
    print("ok: it closes when asked")
else:
    raise SystemExit("FAILED: it is still open")


def open_in_a_live():
    launch(exe, "test", "--port", PORT, env=environment)
    until("it opens", answers)
    wait("connected again", lambda p: p["connected"], 20)


def answers():
    try:
        return request("/panel")
    except OSError:
        return None


def close():
    run_loop("--command", "quit", "--port", PORT)
    until("it closes", lambda: not answers())


# Closed in the middle of a live and opened again: nothing starts from zero.
open_in_a_live()
wait("something happens in the live", lambda p: p["stats"]["diamonds"] > 0 and p["stats"]["messages"] > 0, 20)
request("/raffle", json.dumps({"word": "count me in"}).encode())
request("/timer-set", json.dumps({"seconds": 3000}).encode())
request("/poll", json.dumps({"question": "Pizza?", "options": ["Yes", "No"]}).encode())
before = request("/panel")
close()
size = next(house.rglob("live.json")).stat().st_size
open_in_a_live()
now = request("/panel")
assert all(now["stats"][k] >= before["stats"][k] for k in ["diamonds", "likes", "messages", "followers"]), (before["stats"], now["stats"])
assert now["raffle"]["word"] == "count me in" and now["raffle"]["open"] and now["poll"]["question"] == "Pizza?", now
assert now["timer"]["remaining"] == 3_000_000, now["timer"]
close()
open_in_a_live()  # the time before is what makes it write the history
history = request("/history")
assert len([h for h in history if h["start"] == history[0]["start"]]) == 1, history
print(f"ok: after closing and opening it, the live goes on where it was ({size} bytes)", flush=True)
close()
if os.name == "nt":
    assert not window_processes(), "the panel's window was left open"
    print("ok: and its window gives back all its RAM")
    settings = next(f for f in house.rglob("config.json") if "service" not in f.parts)
    settings.write_text(json.dumps({**json.loads(settings.read_text("utf-8")), "on_close": "quit"}), "utf-8")
    open_and_close()

    def closed():
        try:
            return not request("/panel")
        except OSError:
            return True

    until("with “Quit the app” chosen, closing the window quits", closed)
print("All good.")

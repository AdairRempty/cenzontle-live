#!/usr/bin/env python3
"""Checks the control of OBS from start to finish, against tests/fake_obs.py.

  python3 tests/obs.py <path of the executable> [panel port] [OBS port]
"""
import json, os, subprocess, sys, tempfile, time, urllib.error, urllib.request
from pathlib import Path

sys.dont_write_bytecode = True
from fake_obs import Obs

exe = str(Path(sys.argv[1]).resolve())
PANEL = int(sys.argv[2]) if len(sys.argv) > 2 else 8792
PORT = int(sys.argv[3]) if len(sys.argv) > 3 else 4456
PASSWORD = "contraseña de OBS"
house = tempfile.mkdtemp()
environment = dict(os.environ, XDG_CONFIG_HOME=house, XDG_DATA_HOME=house, APPDATA=house, LOCALAPPDATA=house)


def request(path, data=None):
    r = urllib.request.Request(f"http://127.0.0.1:{PANEL}{path}", headers={"X-Panel": "1"}, data=None if data is None else json.dumps(data).encode())
    with urllib.request.urlopen(r, timeout=30) as r:
        return json.load(r)


def wait(what, condition, seconds=5):
    start = time.time()
    while time.time() < start + seconds:
        if condition():
            return print(f"ok: {what} ({time.time() - start:.1f} s)", flush=True)
        time.sleep(0.02)
    raise SystemExit(f"FAILED: {what}\n{json.dumps(request('/panel')['obs'], ensure_ascii=False, indent=1)}\n{obs.current} {obs.requests[-10:]}")


def ok(what, condition):
    assert condition, what
    print("ok:", what, flush=True)


def rule(when, match="", **obs):
    base = {"when": when, "filter": match, "min": 0, "sound": "", "image": "", "phrase": "", "seconds": 0, "vts": "", "webhook": "", "wait": 0}
    return base | {"obs_" + k if k != "obs" else k: v for k, v in obs.items()}


send_gift = lambda name: request("/simulate", {"kind": "gift", "gift": name, "diamonds": 1, "count": 1})
view = lambda: request("/panel")["obs"]
notices = lambda: [l["text"] for l in request("/panel")["feed"]]

obs = Obs(PORT, PASSWORD)
app = subprocess.Popen([exe, "--port", str(PANEL), "--no-voice"], env=environment, stdout=subprocess.DEVNULL)
try:
    time.sleep(1)
    threads = lambda: len(os.listdir(f"/proc/{app.pid}/task")) if os.path.isdir("/proc/self") else 0
    before = threads()
    ok("not configured, there is nothing from OBS", view() is None)
    c = request("/config")["config"]
    c["rules"] = [
        rule("gift", "rose", obs="scene", target="Juego", seconds=2),
        rule("gift", "galaxy", obs="scene", target="Pausa", seconds=1),
        rule("gift", "boo", obs="show", target="Susto", seconds=2),
        rule("gift", "shh", obs="mute", target="Micrófono", seconds=1),
        rule("chat", "!clip", obs="clip"),
        rule("gift", "nothing", obs="scene", target="No existe", seconds=1),
        rule("gift", "rare", obs="from another version", target="x"),
    ]
    request("/config", c)

    # ---- Closed, wrong password, right password ----
    request("/obs-connect", {"address": f"127.0.0.1:{PORT}", "password": "bad"})
    wait("with OBS closed, it waits", lambda: view()["phase"] == "waiting" and view()["reason"])
    send_gift("Rose"), send_gift("Rose")
    wait("a rule with OBS closed is reported", lambda: any("is not connected" in t for t in notices()))
    ok("and only once", sum("is not connected" in t for t in notices()) == 1)
    obs.open()
    wait("wrong password", lambda: view()["phase"] == "password", 12)
    r = request("/config")
    ok("the password is not in the settings", r["obs_password"] is True and "bad" not in json.dumps(r))
    request("/obs-connect", {"password": PASSWORD})
    wait("connected", lambda: view()["phase"] == "connected")
    v = view()
    ok("scenes in OBS order, and the current one", (v["scenes"], v["scene"]) == (["Juego", "Charla", "Pausa"], "Charla"))
    l = request("/obs")
    ok("lists for the editor", "Marcos" in l["sources"] and "Micrófono" not in l["sources"] and l["audios"] == sorted(["Micrófono", "Audio del juego", "Cámara", "Confeti"]))
    saved = (Path(house) / "cenzontle-live" / "config.json")
    ok("the password is not in config.json", PASSWORD not in saved.read_text("utf-8"))

    # ---- Rules ----
    send_gift("Rose")
    wait("gift → scene", lambda: obs.current == "Juego", 1)
    wait("and back", lambda: obs.current == "Charla", 3)
    send_gift("Rose"), time.sleep(1), send_gift("Rose")
    end = time.time() + 1.7
    while time.time() < end:
        assert obs.current == "Juego", "the second gift should have extended the first"
        time.sleep(0.05)
    wait("two equal gifts in a row go back to the original", lambda: obs.current == "Charla", 1)
    send_gift("Rose"), send_gift("Galaxy")
    wait("two different gifts: the last one wins", lambda: obs.current == "Pausa", 1)
    wait("when it expires, the one that still has time", lambda: obs.current == "Juego", 1.5)
    wait("and in the end the original", lambda: obs.current == "Charla", 1.5)
    send_gift("Rose"), time.sleep(0.5)
    obs.change("Pausa")
    time.sleep(2.5)
    ok("if the person changes the scene, it is respected", obs.current == "Pausa")
    wait("the panel shows the scene they set", lambda: view()["scene"] == "Pausa")

    obs.change("Juego"), time.sleep(0.5)
    send_gift("Boo"), send_gift("Boo")
    wait("shows a source inside a group", lambda: obs.is_seen("Marcos", "Susto"), 1)
    wait("and hides it again", lambda: not obs.is_seen("Marcos", "Susto"), 3)
    send_gift("shh")
    wait("mutes the microphone", lambda: obs.silent["Micrófono"], 1)
    wait("and turns it back on", lambda: not obs.silent["Micrófono"], 2)
    request("/simulate", {"kind": "chat", "message": "!clip"})
    wait("the first clip starts the replay buffer", lambda: view()["clip"], 1)
    request("/simulate", {"kind": "chat", "message": "!clip"})
    wait("and the second one is saved", lambda: "Clip saved: Replay 2026-01-01.mkv" in notices(), 2)
    send_gift("nothing"), send_gift("rare")
    wait("a deleted scene is reported", lambda: "OBS: “No existe” does not exist." in notices(), 2)
    ok("and nothing changes", obs.current == "Juego" and view()["phase"] == "connected")

    # ---- Controls and --command ----
    v = request("/panel")["v"]
    start = time.time()
    subprocess.run([exe, "--command", "obs-scene Charla", "--port", str(PANEL)], check=True)
    while view()["scene"] != "Charla":
        assert time.time() < start + 1, "the scene did not reach the panel"
    print(f"ok: --command changes the scene and the panel shows it ({(time.time() - start) * 1000:.0f} ms including opening the program)")
    subprocess.run([exe, "--command", "obs-mute Micrófono", "--port", str(PANEL)], check=True)
    wait("--command mutes", lambda: obs.silent["Micrófono"], 1)
    r = subprocess.run([exe, "--command", "obs-scene", "--port", str(PANEL)], capture_output=True, encoding="utf-8")
    ok("without a name, it says so", r.returncode == 1 and "name is missing" in r.stderr)
    request("/obs-stream", {}), request("/obs-record", {})
    wait("streams and records", lambda: view()["live"]["active"] and view()["recording"]["running"], 1)
    wait("reports the lost frames", lambda: view()["missed"] > 5, 16)
    ok("the clock runs", view()["live"]["ms"] > 5000)
    request("/obs-stream-stop", {}), request("/obs-record-stop", {})
    wait("and stops", lambda: not view()["live"]["active"] and not view()["recording"]["active"], 1)

    # ---- Closing and opening OBS halfway through a revert ----
    send_gift("Rose"), time.sleep(0.3)
    ok("on the gift's scene", obs.current == "Juego")
    obs.close()
    wait("finds out that OBS was closed", lambda: view()["phase"] == "waiting", 2)
    try:
        request("/obs-scene", {"value": "Pausa"})
        raise SystemExit("FAILED: it accepted a command without OBS")
    except urllib.error.HTTPError as e:
        ok("a command without OBS is rejected", e.code == 409)
    time.sleep(3)
    obs.open()
    wait("it reconnects by itself", lambda: view()["phase"] == "connected", 16)
    wait("and finishes going back to the original", lambda: obs.current == "Charla", 2)

    # ---- Disabling it halfway through a revert ----
    send_gift("Rose")
    wait("on the gift's one again", lambda: obs.current == "Juego", 1)
    request("/obs-disconnect", {})
    wait("disabling it leaves OBS as it was", lambda: obs.current == "Charla", 1)
    wait("and neither a connection nor a thread is left", lambda: view() is None and not obs.clients and threads() == before, 2)
    obs.requests.clear()
    send_gift("Rose"), time.sleep(0.5)
    ok("the rules no longer touch it", not obs.requests)
finally:
    app.kill()
print("All good.")

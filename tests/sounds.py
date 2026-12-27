#!/usr/bin/env python3
"""Listens to what the app sends to the “Audio” overlay, to check how loud each thing is.

  cargo build --release && python3 tests/sounds.py [path of the executable]

The voice and the sounds have a volume each: up to 1.2.0, turning the voice down also turned the alerts down.
"""
import array, atexit, io, json, os, subprocess, sys, tempfile, time, urllib.request, wave
from pathlib import Path

PORT = 8797
house = tempfile.TemporaryDirectory(prefix="sounds-", ignore_cleanup_errors=True)
exe = sys.argv[1] if len(sys.argv) > 1 else str(Path(__file__).parent.parent / "target/release/cenzontle-live")
settings = Path(house.name) / "cenzontle-live"
settings.mkdir()
# As 1.2.0 left them: without the volume of the sounds.
(settings / "config.json").write_text(json.dumps({"volume": 30, "audio_in_overlay": True, "check_updates": False, "on_close": "quit"}))
app = subprocess.Popen([exe, "--port", str(PORT)], stdout=subprocess.DEVNULL, env=dict(
    os.environ, XDG_CONFIG_HOME=house.name, XDG_DATA_HOME=house.name, APPDATA=house.name, LOCALAPPDATA=house.name, BROWSER="true"))
atexit.register(lambda: (app.kill(), app.wait()))


def request(path, data=None):
    body = None if data is None else json.dumps(data).encode()
    with urllib.request.urlopen(urllib.request.Request(f"http://127.0.0.1:{PORT}{path}", body, {"X-Panel": "1"}), timeout=5) as r:
        return r.read()


def speech():
    """What is sounding now. The app takes whoever asks with the version they have for an open “Audio” overlay."""
    return json.loads(request("/state?m=audio&v=999999999"))["data"]["speech"]


def loudest():
    """Of the sound of an alert, from 0 to 100, against the sound as it is."""
    for _ in range(100):
        if not speech():
            break
        time.sleep(0.05)
    request("/try-sound", {"files": [":bell"], "volume": 100})
    for _ in range(100):
        if now := speech():
            with wave.open(io.BytesIO(request(f"/audio/{now['n']}.wav"))) as w:
                return max(map(abs, array.array("h", w.readframes(w.getnframes()))))
        time.sleep(0.05)
    raise SystemExit("FAILED: the sound did not play")


def check(what, condition):
    if not condition:
        raise SystemExit(f"FAILED: {what}")
    print("ok:", what, flush=True)


for _ in range(100):
    try:
        speech()
        break
    except OSError:
        time.sleep(0.1)
updated = loudest()
request("/config", {"volume": 100})
check("turning up the voice does not change the sounds", loudest() == updated)
request("/config", {"sounds_volume": 100})
full = loudest()
check(f"after updating from 1.2.0 they are as loud as they were: {updated} of {full}", abs(updated / full - 0.3) < 0.01)
request("/config", {"volume": 0})
check("with the voice at zero, the sounds are heard in full", loudest() == full)
request("/config", {"volume": 100, "sounds_volume": 0})
check("and the sounds can be turned off apart", loudest() == 0)
print("All good.")

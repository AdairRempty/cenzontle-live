#!/usr/bin/env python3
"""The chats of Twitch, YouTube and Kick at the same time as a live on TikTok, all of them simulated.

  python3 tests/platforms.py <path of the executable>
"""
import json, os, re, subprocess, sys, tempfile, threading, time, urllib.request
from pathlib import Path

exe = str(Path(sys.argv[1]).resolve())
del sys.argv[1:]  # the simulated ones read their own
import fake_tiktok as tiktok
from fake_kick import Kick
from fake_twitch import Twitch
from fake_youtube import YouTube

PORT, TIKTOK = 8905, 9205
APP = f"http://127.0.0.1:{PORT}"
house = Path(tempfile.mkdtemp())
twitch, youtube, kick = Twitch(), YouTube(), Kick()
environment = dict(os.environ, XDG_CONFIG_HOME=str(house), XDG_DATA_HOME=str(house / "d"), APPDATA=str(house), LOCALAPPDATA=str(house / "d"))
environment.update(TTS_TEST_SERVER=f"127.0.0.1:{TIKTOK}", TTS_TEST_TWITCH=f"127.0.0.1:{twitch.start()}")
environment.update(TTS_TEST_YOUTUBE=f"127.0.0.1:{youtube.start()}", TTS_TEST_KICK=f"127.0.0.1:{kick.start()}")
threading.Thread(target=tiktok.serve, args=(TIKTOK,), daemon=True).start()


def request(path, data=None):
    p = urllib.request.Request(APP + path, headers={"X-Panel": "1"}, data=None if data is None else json.dumps(data).encode())
    with urllib.request.urlopen(p, timeout=10) as r:
        return json.loads(r.read() or b"null")


def wait(what, condition, seconds=20):
    end = time.time() + seconds
    while time.time() < end:
        try:
            if condition():
                return print("ok:", what)
        except OSError:
            pass
        time.sleep(0.1)
    sys.exit(f"FAILED: {what}\n{json.dumps(request('/panel'), ensure_ascii=False)[-3000:]}")


def phases():
    return {name: p["phase"] for name, p in request("/panel")["platforms"].items()}


def lines(platform):
    return [f"{x['nick']}: {x['text']}" for x in request("/panel")["feed"] if x["kind"] == "chat" and x.get("platform") == platform]


def turn(**on):
    """Turns platforms on or off: the ones that are not named stay as they are."""
    own = request("/config")["config"]["platforms"]
    for name, changes in on.items():
        own[name].update(changes)
    request("/config", {"platforms": own})


app = subprocess.Popen([exe, "--port", str(PORT), "--no-voice"], env=environment)


def threads():
    """How many it has: what is off must not have any."""
    return len(os.listdir(f"/proc/{app.pid}/task")) if sys.platform == "linux" else 0


try:
    wait("it opens", lambda: request("/panel"))
    request("/config", {"username": "test", "language": "en", "read_joins": False})
    request("/connect", {})
    wait("only TikTok, as always", lambda: phases() == {"tiktok": "live"})
    wait("with one account, its messages don't say where they are from", lambda: lines(None))
    alone = threads()
    asked = len(twitch.received) + len(youtube.requests) + len(kick.asked)
    assert asked == 0, "nobody asks anything to what is off"

    turn(twitch={"on": True, "channel": "https://www.twitch.tv/Rosa"}, kick={"on": True, "channel": "demo"}, youtube={"on": True, "channel": "@ana"})
    wait("turning them on in the middle of a live connects them, and TikTok goes on", lambda: phases() == dict.fromkeys(["tiktok", "twitch", "youtube", "kick"], "live"), 30)
    twitch.say("hello from twitch", "Ana")
    kick.say("hello from kick", "Beto")
    youtube.say("hello from youtube", "@carla")
    wait("the message of each one says where it is from", lambda: lines("twitch")[-1:] == ["Ana: hello from twitch"] and lines("kick")[-1:] == ["Beto: hello from kick"]
         and "@carla: hello from youtube" in lines("youtube") and lines("tiktok"))
    feed = request("/state?m=feed")["data"]
    assert {x.get("platform") for x in feed} <= {"tiktok", "twitch", "youtube", "kick"} and any(x.get("platform") != "tiktok" for x in feed), feed
    print("ok: and in the overlay")

    turn(twitch={"read": "nobody"})
    pending = request("/panel")["pending"]
    twitch.say("said again", "Ana")
    wait("what is not read aloud is still seen", lambda: lines("twitch")[-1:] == ["Ana: said again"])

    twitch.drop()
    wait("a cut in one is noticed", lambda: phases()["twitch"] == "connecting")
    wait("and it comes back by itself", lambda: phases()["twitch"] == "live", 30)

    turn(twitch={"on": False}, kick={"on": False}, youtube={"on": False})
    wait("turned off, only TikTok is left", lambda: phases() == {"tiktok": "live"})
    wait("and they leave nothing running", lambda: threads() <= alone, 15)
    before = len(youtube.requests)
    time.sleep(3)
    assert len(youtube.requests) == before, "YouTube is still being asked"
    print("ok: nor asking")

    turn(tiktok={"on": False}, kick={"on": True})
    request("/disconnect", {})
    wait("disconnected from everything", lambda: request("/panel")["username"] is None)
    request("/connect", {})
    wait("without TikTok it also works", lambda: phases() == {"kick": "live"} and request("/panel")["connected"])
    kick.say("only here", "Beto")
    wait("and its messages arrive", lambda: any(x["text"] == "only here" for x in request("/panel")["feed"]))
    turn(kick={"channel": "nobody-has-it"})
    wait("a channel that does not exist is explained", lambda: any("Kick: that channel does not exist" in x["text"] for x in request("/panel")["feed"]))
    wait("and it is given up", lambda: "kick" not in phases())
finally:
    app.terminate()
    app.wait(10)
print("All good.")

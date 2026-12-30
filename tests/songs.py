#!/usr/bin/env python3
"""Requests songs from start to finish against a simulated TikTok and Spotify.

  python3 tests/songs.py <path of the executable>
"""
import json, os, stat, subprocess, sys, tempfile, threading, time, urllib.error, urllib.parse, urllib.request
from pathlib import Path

exe = str(Path(sys.argv[1]).resolve())
del sys.argv[1:]  # fake_tiktok reads its own
import fake_tiktok as tiktok

PORT, TIKTOK, SPOTIFY = 8900, 9200, 9201
APP, TEST = f"http://127.0.0.1:{PORT}", f"http://127.0.0.1:{SPOTIFY}"
house = Path(tempfile.mkdtemp())
environment = dict(os.environ, XDG_CONFIG_HOME=str(house), XDG_DATA_HOME=str(house / "d"), APPDATA=str(house), LOCALAPPDATA=str(house / "d"))
environment.update(TTS_TEST_SERVER=f"127.0.0.1:{TIKTOK}", TTS_TEST_SPOTIFY=f"127.0.0.1:{SPOTIFY}")
chat_socket = []
tiktok.stream = lambda c: (chat_socket.append(c), time.sleep(3600))
threading.Thread(target=tiktok.serve, args=(TIKTOK,), daemon=True).start()


def send(kind, *fields):
    pb = tiktok.pb
    tiktok.send(chat_socket[-1], pb((2, time.time_ns() // 1000), (7, "msg"), (8, tiktok.gzip.compress(pb((1, pb((1, kind), (2, pb(*fields)))))))))


def person(n):
    return tiktok.pb((1, 500 + n), (3, f"Persona {n}"))


def chat(n, text):
    send("WebcastChatMessage", (2, person(n)), (3, text))
    time.sleep(0.05)


def request(path, data=None, base=APP):
    p = urllib.request.Request(base + path, headers={"X-Panel": "1"}, data=None if data is None else json.dumps(data).encode())
    try:
        with urllib.request.urlopen(p, timeout=10) as r:
            return json.loads(r.read() or b"null")
    except urllib.error.HTTPError as e:
        return {"error": e.code, "text": e.read().decode()}


def spotify(**data):
    return request("/test", data, TEST)


def songs():
    return request("/panel")["songs"]


def said():
    return [f["text"] for f in request("/panel")["feed"] if f["kind"] == "song"]


def items():
    return [(p["title"], p["phase"]) for p in songs()["requested"]]


def wait(what, condition, seconds=8):
    limit = time.time() + seconds
    while time.time() < limit:
        if condition():
            return print("ok:", what, flush=True)
        time.sleep(0.1)
    raise SystemExit(f"FAILED: {what}\n{json.dumps(songs(), ensure_ascii=False, indent=1)}\n{said()}\n{spotify()}")


def adjust(**changes):
    request("/config", {"songs": {**request("/config")["config"]["songs"], **changes}})


def n_of(title):
    return next(p["n"] for p in songs()["requested"] if p["title"] == title)


def login():
    url = request("/spotify-login", {})["url"]
    with urllib.request.urlopen(url, timeout=10) as r:
        assert r.url.startswith(APP + "/spotify?"), r.url
        assert "Set-Cookie" not in r.headers
    return url


def threads():
    return len(os.listdir(f"/proc/{app.pid}/task")) if sys.platform == "linux" else 0


simulated = subprocess.Popen([sys.executable, str(Path(__file__).parent / "fake_spotify.py"), str(SPOTIFY)], stdout=subprocess.DEVNULL)
log = open(house / "app.log", "w+")
app = subprocess.Popen([exe, "test", "--port", str(PORT)], env=environment, stdout=log, stderr=log)
try:
    time.sleep(1.5)
    wait("connected", lambda: request("/panel")["connected"] and chat_socket)
    chat(1, "!cancion Hey Jude")
    time.sleep(0.3)
    assert songs() is None and not said(), "when off it must do nothing"
    quiet = threads()

    # ---- Manual list. Commands and replies follow the language of the live ----
    adjust(enabled=True, wait=0)
    chat(1, "!cancion Hey Jude")
    chat(1, "!song Yesterday")
    wait("in English it answers to !song", lambda: said() == ["🎵 Persona 1 requested Yesterday"])
    request("/song-next", {})
    request("/config", {"language": "es"})
    chat(1, "!canción Hey Jude")
    chat(2, "!cancion <img src=x onerror=alert(1)>")
    chat(2, "!cancion http://malo.com/x")
    wait("the manual list receives requests", lambda: songs()["current"]["title"] == "Hey Jude" and items() == [("<img src=x onerror=alert(1)>", "queue")])
    wait("an arbitrary link is rejected", lambda: any("escribe el nombre" in d for d in said()))
    assert request("/state?m=song")["data"]["title"] == "Hey Jude"
    request("/song-next", {})
    request("/song-next", {})
    assert songs()["current"] is None
    # The one that answered the last request may still be ending.
    wait("without Spotify there are no threads", lambda: threads() <= quiet)
    assert not spotify()["calls"], "without Spotify there is no network"

    # ---- Connect ----
    assert request("/spotify-login", {})["error"] == 400
    adjust(spotify="testapp")
    assert request("/spotify-login", {})["error"] == 400, "it does not connect without accepting the terms"
    adjust(spotify_terms=True)
    urllib.request.urlopen(APP + "/spotify?code=robado&state=inventado").read()
    time.sleep(1.5)
    assert songs()["spotify"] == "no", "it does not connect without the right state"
    callback = urllib.parse.parse_qs(urllib.parse.urlsplit(login()).query)["redirect_uri"][0]
    assert callback == request("/config")["spotify_callback"] == APP + "/spotify"
    wait("signs in with PKCE", lambda: songs()["spotify"] == "yes")
    secret = next(house.rglob("spotify.json"))
    renew = json.loads(secret.read_text())["renew"]
    assert os.name == "nt" or stat.S_IMODE(secret.stat().st_mode) == 0o600, oct(secret.stat().st_mode)
    assert renew not in json.dumps([request("/config"), request("/panel"), request("/state?m=song")])
    wait("knows what is playing", lambda: (songs()["current"] or {}).get("title") == "Lo que ya sonaba")

    # ---- Request, search and send one by one ----
    adjust(per_person=0)
    chat(1, "!cancion uno")
    chat(2, "!cancion dos")
    chat(3, "!cancion three-columns")
    wait("only sends the first one", lambda: items() == [("uno", "sent"), ("dos", "queue"), ("three-columns", "queue")] and spotify()["queue"] == ["uno"])
    wait("tells it in the chat", lambda: "🎵 Persona 1 pidió uno (Los Simulados)" in said())
    chat(1, "!cancion UNO")
    wait("does not accept repeated ones", lambda: any("ya está en la lista" in d for d in said()))
    chat(3, "!quitar")
    wait("each person removes their own", lambda: len(items()) == 2)
    spotify(advance=195)
    wait("when one starts it sends the next one", lambda: songs()["current"]["title"] == "uno" and spotify()["queue"] == ["dos"], 40)
    o = request("/state?m=song")["data"]
    assert o["nick"] == "Persona 1" and o["duration"] == 200_000 and o["cover"].endswith("-300") and o["url"].startswith("https://open.spotify.com/track/"), o

    # ---- The one-hour permission expires, and the permanent one rotates ----
    spotify(expires=True)
    request("/song-next", {})
    wait("renews the permission and skips", lambda: songs()["current"]["title"] == "dos")
    fresh = json.loads(secret.read_text())["renew"]
    assert fresh != renew and (os.name == "nt" or stat.S_IMODE(secret.stat().st_mode) == 0o600)

    # ---- Limits with Spotify's data, links and approval ----
    adjust(minutes=8, no_explicit=True, approve=True, blocked=["prohibida"])
    time.sleep(3)
    chat(1, "!cancion una larga")
    wait("rejects long ones", lambda: any("demasiado larga" in d for d in said()))
    chat(1, "!cancion explicita")
    wait("looks for the clean version and waits for approval", lambda: items() == [("explicita (Clean)", "approve")])
    chat(2, "!cancion prohibida")
    chat(3, "!cancion https://open.spotify.com/intl-es/track/" + "A" * 22)
    wait("rejects the blocked one and the link that does not exist", lambda: len(items()) == 1)
    link = o["url"]
    chat(3, f"!cancion {link}?yes=abc")
    wait("understands its links", lambda: ("uno", "approve") in items())
    request("/song-remove", {"n": n_of("uno")})
    request("/song-approve", {"n": n_of("explicita (Clean)")})
    wait("approve and reject", lambda: items() == [("explicita (Clean)", "sent")])
    request("/song-remove", {"n": n_of("explicita (Clean)")})
    assert items() == []
    spotify(advance=195)
    wait("one removed after it was sent is skipped", lambda: any("/next" in l[2] for l in spotify()["calls"][-4:]) and spotify()["current"] == "Relleno", 40)

    # ---- When Spotify can't ----
    adjust(approve=False, blocked=[])
    spotify(device=False)
    request("/song-request", {"text": "from the streamer"})
    wait("warns if there is nowhere to play it", lambda: songs()["problem"] == "Open Spotify and play something." and items() == [("from the streamer", "queue")])
    spotify(device=True)
    wait("and carries on by itself when there is", lambda: songs()["problem"] == "" and items() == [("from the streamer", "sent")], 45)
    spotify(fails="limit")
    before = len(spotify()["calls"])
    chat(1, "!cancion con limite")
    wait("warns about the limit", lambda: songs()["problem"] == "Spotify asks to wait a while.")
    time.sleep(2)
    assert len(spotify()["calls"]) - before <= 2, "respects Retry-After"
    spotify(fails=None)
    wait("and then finds it", lambda: ("con limite", "queue") in items())
    spotify(fails="quota")
    chat(1, "!cancion sin quota")
    wait("without quota it rejects instead of insisting", lambda: any("ahora no se pueden" in d for d in said()))
    before = len(spotify()["calls"])
    chat(2, "!cancion sin quota 2")
    time.sleep(3)
    assert len(spotify()["calls"]) == before, spotify()["calls"][before:]

    # ---- The saved permission works when opened again ----
    app.kill()
    app.wait()
    chat_socket.clear()
    spotify(fails=None)
    app = subprocess.Popen([exe, "test", "--port", str(PORT)], env=environment, stdout=log, stderr=log)
    time.sleep(1.5)
    wait("remembers the account", lambda: songs()["spotify"] == "yes" and songs()["current"])
    spotify(fails="premium")
    request("/song-request", {"text": "without premium"})
    wait("warns if it is not Premium", lambda: songs()["problem"] == "Spotify requires a Premium account.")
    spotify(fails=None, revoke=True)
    request("/song-request", {"text": "revocada"})
    wait("if the permission is withdrawn it asks to connect again", lambda: songs()["problem"] == "Connect Spotify again." and songs()["spotify"] == "no")
    assert not secret.exists()
    wait("and what was requested stays in the manual list", lambda: songs()["current"]["title"] == "without premium")
    login()
    wait("it connects again", lambda: songs()["spotify"] == "yes")
    assert request("/spotify-logout", {}) != {"error": 404} and songs()["spotify"] == "no" and not secret.exists()

    # ---- Nobody is looking: total silence ----
    request("/songs-clear", {})
    login()
    wait("connected again", lambda: songs()["spotify"] == "yes")
    time.sleep(40)
    before = len(spotify()["calls"])
    time.sleep(35)
    assert len(spotify()["calls"]) == before, "with nobody looking nothing is asked"
    assert threads() <= quiet, "and the thread closes"
    log.seek(0)
    text = log.read()
    for secret in [renew, fresh, "code="]:
        assert secret not in text
    print("ok: with nobody looking it does not ask, and the permissions are not in the log")
finally:
    app.kill()
    simulated.kill()
print("All good.")

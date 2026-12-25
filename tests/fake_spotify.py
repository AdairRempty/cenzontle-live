#!/usr/bin/env python3
"""Imitates just enough of Spotify to test the songs without a real account.

  python3 tests/fake_spotify.py [port]
  TTS_TEST_SPOTIFY=127.0.0.1:9001 cenzontle-live

It is written from its documentation, not copied from real responses. It grants permission without asking and "finds" anything: the text searched for decides what the song is like ("larga", "explicita", "nada"). POST /test changes how it behaves: {"fails": "limit" | "quota" | "premium" | "permission" | "down" | null, "device": bool, "advance": seconds, "playing": bool, "expires": true, "revoke": true, "playback": title, "empty": true}.
"""
import base64, hashlib, json, re, secrets, sys, threading, time
from http.server import BaseHTTPRequestHandler, ThreadingHTTPServer
from urllib.parse import parse_qs, urlencode, urlsplit

ROUNDS = [r"http://127\.0\.0\.1(:\d+)?/spotify", r"https://[a-z0-9.-]+(:\d+)?/spotify"]
SCOPES = {"user-read-currently-playing", "user-read-playback-state", "user-modify-playback-state"}


class Account:
    def __init__(self):
        self.codes, self.logins, self.renew = {}, set(), None
        self.fails, self.device, self.playing = None, True, True
        self.queue, self.current, self.progress, self.since = [], None, 0, time.time()
        self.calls = []
        self.put(track("Lo que ya sonaba"))

    def put(self, p):
        self.current, self.progress, self.since = p, 0, time.time()

    def elapsed(self):
        return self.progress + (time.time() - self.since if self.playing else 0)

    def catch_up(self):
        """Moves on to the next one when the current one ends."""
        while self.current and self.elapsed() * 1000 >= self.current["duration_ms"]:
            self.put(self.queue.pop(0) if self.queue else track("Relleno"))

    def permission(self):
        access, self.renew = secrets.token_urlsafe(20), secrets.token_urlsafe(20)
        self.logins = {access}
        return {"access_token": access, "token_type": "Bearer", "expires_in": 3600, "scope": " ".join(SCOPES), "refresh_token": self.renew}


tracks = {}


def track(title, explicit=False, artist="Los Simulados"):
    id = base64.b32encode(hashlib.sha256(f"{title}{explicit}".encode()).digest()).decode()[:22]
    tracks[id] = {
        "id": id, "uri": f"spotify:track:{id}", "type": "track", "name": title, "explicit": explicit,
        "duration_ms": 1_200_000 if "larga" in title.lower() else 200_000, "artists": [{"name": artist}],
        "album": {"name": "Pruebas", "images": [{"url": f"https://i.scdn.co/image/{id}-{n}", "width": n, "height": n} for n in (640, 300, 64)]},
    }
    return tracks[id]


count, lock = Account(), threading.RLock()


class Request(BaseHTTPRequestHandler):
    protocol_version = "HTTP/1.1"

    def log_message(self, *_):
        pass

    def respond(self, state, data=None, **headers):
        body = b"" if data is None else json.dumps(data).encode()
        self.send_response(state)
        for k, v in headers.items():
            self.send_header(k.replace("_", "-"), str(v))
        self.send_header("Content-Length", str(len(body)))
        self.end_headers()
        self.wfile.write(body)

    def error(self, state, message, reason=None, **headers):
        self.respond(state, {"error": {"status": state, "message": message, **({"reason": reason} if reason else {})}}, **headers)

    def do_GET(self):
        with lock:
            self.dispatch("GET", {})

    def do_POST(self):
        # Without Content-Length, the real one answers 411.
        if "Content-Length" not in self.headers:
            self.close_connection = True
            return self.respond(411)
        body = self.rfile.read(int(self.headers["Content-Length"])).decode()
        with lock:
            self.dispatch("POST", body)

    def dispatch(self, method, body):
        url = urlsplit(self.path)
        q = {k: v[0] for k, v in parse_qs(url.query).items()}
        count.catch_up()
        if url.path == "/test":
            return self.send(json.loads(body) if body else {})
        count.calls.append([round(time.time(), 2), method, self.path])
        if url.path == "/authorize":
            return self.authorize(q)
        if url.path == "/api/token":
            return self.grant({k: v[0] for k, v in parse_qs(body).items()})
        self.api(method, url.path.removeprefix("/v1"), q)

    def send(self, d):
        for k in ("fails", "device", "playing"):
            if k in d:
                count.progress, count.since = count.elapsed(), time.time()
                setattr(count, k, d[k])
        count.progress += d.get("advance", 0)
        if d.get("expires"):
            count.logins = set()
        if d.get("revoke"):
            count.logins, count.renew = set(), None
        if "playback" in d:
            count.put(track(d["playback"]))
        if d.get("empty"):
            count.queue = []
        count.catch_up()
        self.respond(200, {"current": count.current["name"], "queue": [p["name"] for p in count.queue], "calls": count.calls})

    def authorize(self, q):
        ok = q.get("response_type") == "code" and q.get("client_id") and q.get("code_challenge_method") == "S256" and len(q.get("code_challenge", "")) == 43
        if not ok or set(q["scope"].split()) - SCOPES or not any(re.fullmatch(v, q.get("redirect_uri", "")) for v in ROUNDS):
            return self.error(400, "INVALID_CLIENT: Invalid redirect URI")
        if count.fails == "denied":
            data = {"error": "access_denied", "state": q["state"]}
        else:
            code = secrets.token_urlsafe(90)
            count.codes[code] = q
            data = {"code": code, "state": q["state"]}
        self.respond(302, Location=q["redirect_uri"] + "?" + urlencode(data))

    def grant(self, d):
        if not self.headers["Content-Type"].startswith("application/x-www-form-urlencoded"):
            return self.respond(415)
        if count.fails == "down":
            return self.respond(503)
        if d.get("grant_type") == "authorization_code":
            q = count.codes.pop(d.get("code"), None)
            challenge = base64.urlsafe_b64encode(hashlib.sha256(d.get("code_verifier", "").encode()).digest()).rstrip(b"=").decode()
            if q and q["code_challenge"] == challenge and q["redirect_uri"] == d["redirect_uri"] and q["client_id"] == d["client_id"]:
                return self.respond(200, count.permission())
        # Each renewal changes the permanent permission, and the previous one stops working.
        elif d.get("grant_type") == "refresh_token" and count.renew and d.get("refresh_token") == count.renew:
            return self.respond(200, count.permission())
        self.respond(400, {"error": "invalid_grant", "error_description": "Refresh token revoked"})

    def api(self, method, path, q):
        if self.headers.get("Authorization", "").removeprefix("Bearer ") not in count.logins:
            return self.error(401, "The access token expired")
        if count.fails == "down":
            return self.respond(503)
        if count.fails == "limit":
            return self.error(429, "API rate limit exceeded", Retry_After=4)
        if count.fails == "quota":
            return self.error(429, "Quota exceeded", "QUOTA_EXCEEDED", Retry_After=7200)
        if count.fails == "permission":
            return self.error(403, "User not registered in the Developer Dashboard")
        if count.fails == "premium" and path.startswith("/me/player") and method == "POST":
            return self.error(403, "Player command failed: Premium required", "PREMIUM_REQUIRED")
        if path == "/search":
            assert q["type"] == "track" and 1 <= int(q["limit"]) <= 10, q
            text = q["q"]
            if "nada" in text:
                found = []
            elif "explicita" in text:
                found = [track(text, True), track(text + " (Clean)")]
            else:
                found = [track(text), track(text + " (En vivo)")]
            return self.respond(200, {"tracks": {"items": found}})
        if path.startswith("/tracks/"):
            p = tracks.get(path.split("/")[2])
            return self.respond(200, p) if p else self.error(404, "Resource not found")
        if method == "POST" and not count.device:
            return self.error(404, "Player command failed: No active device found", "NO_ACTIVE_DEVICE")
        if path == "/me/player/currently-playing":
            if not count.device:
                return self.respond(204)
            return self.respond(200, {"is_playing": count.playing, "progress_ms": int(count.elapsed() * 1000), "currently_playing_type": "track", "item": count.current})
        if path == "/me/player/queue" and method == "GET":
            return self.respond(200, {"currently_playing": count.current, "queue": count.queue + [track("Relleno")]})
        if path == "/me/player/queue":
            count.queue.append(tracks[q["uri"].removeprefix("spotify:track:")])
            return self.respond(204)
        if path == "/me/player/next" and method == "POST":
            count.put(count.queue.pop(0) if count.queue else track("Relleno"))
            return self.respond(204)
        self.error(404, "Service not found")


if __name__ == "__main__":
    port = int(sys.argv[1]) if len(sys.argv) > 1 else 9001
    print(f"Fake Spotify on 127.0.0.1:{port}", flush=True)
    ThreadingHTTPServer(("127.0.0.1", port), Request).serve_forever()

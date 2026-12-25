#!/usr/bin/env python3
"""Checks the web service (--server) already open and connected to the simulated TikTok.

  python3 tests/server.py <address> <password>

It works the same for the program on its own, inside a container or behind an HTTPS proxy. If the certificate is not from a known authority, its path goes in the SSL_CERT_FILE variable.
"""
import json, sys, threading, time, urllib.error, urllib.request

# Seconds the app takes to answer if there is nothing new.
MAX_WAIT = 20


def verify(base, key):
    """Returns the MB of RAM the app uses with the live running."""

    def request(path, data=None, **headers):
        """(code, body, headers). With `data`, a POST like the panel's."""
        if data is not None:
            data = json.dumps(data).encode()
            headers["X-Panel"] = "1"
        request = urllib.request.Request(base + path, data, {k.replace("_", "-"): v for k, v in headers.items()})
        try:
            with urllib.request.urlopen(request, timeout=MAX_WAIT + 10) as r:
                return r.status, r.read().decode(), r.headers
        except urllib.error.HTTPError as e:
            return e.code, e.read().decode(), e.headers

    def ok(what, condition, detail=""):
        if not condition:
            raise SystemExit(f"FAILED in the web service: {what}\n{detail}")
        print("ok, web service:", what, flush=True)

    def wait(what, condition, seconds, detail=lambda: ""):
        limit = time.time() + seconds
        while not condition() and time.time() < limit:
            time.sleep(0.1)
        ok(what, condition(), detail())

    # Password and session.
    private = ["/panel", "/config", "/history", "/events", "/state?m=feed", "/state?m=feed&k=bad"]
    ok("without a session nothing can be seen", [request(r)[0] for r in private] == [401] * len(private) and request("/skip", {})[0] == 401)
    ok("the front page asks for the password", 'type="password"' in request("/")[1])
    ok("rejects a wrong password", request("/login", {"password": "bad"})[0] == 401)
    code, _, headers = request("/login", {"password": key})
    cookie = headers["Set-Cookie"] or ""
    ok("the password opens a session", code == 200 and "HttpOnly" in cookie and "SameSite=Lax" in cookie, cookie)
    ok("the cookie only travels encrypted if there is HTTPS", ("; Secure" in cookie) == base.startswith("https:"), cookie)
    session = {"Cookie": cookie.split(";")[0]}
    config = json.loads(request("/config", **session)[1])
    k = "k=" + config["overlay_key"]
    config = config["config"]

    # The overlay key allows looking and nothing else.
    ok("the overlays open with their key", request("/state?m=feed&" + k)[0] == 200)
    forbidden = [request("/config?" + k)[0], request("/config?" + k, {"username": "other"})[0], request("/skip?" + k, {})[0]]
    ok("that key does not allow seeing or changing the settings", forbidden == [403] * 3, forbidden)

    # Device voice and events, both with the overlay key.
    spoken, waits, events, heartbeats = [], [], [], []

    def read_aloud():
        """Acts as a phone: it "reads" each text instantly and reports that it finished."""
        v = said = ""
        while True:
            start = time.time()
            d = json.loads(request(f"/state?m=audio&v={v}&said={said}&{k}")[1])
            speech, said = d["data"]["speech"], ""
            if d["v"] == v:
                waits.append(time.time() - start)
            elif speech:
                spoken.append(speech["read"]["text"])
                said = speech["n"]
            v = d["v"]

    def listen_events():
        with urllib.request.urlopen(f"{base}/events?{k}", timeout=MAX_WAIT + 10) as r:
            for line in r:
                if line.startswith(b"data: "):
                    events.append(json.loads(line[6:]))
                elif line.startswith(b": still"):
                    heartbeats.append(time.time())

    def until_it_closes(job):
        try:
            job()
        except Exception:
            pass  # the service was closed, perhaps halfway through an answer. What matters is checked below

    for job in [read_aloud, listen_events]:
        threading.Thread(target=until_it_closes, args=[job], daemon=True).start()
    time.sleep(1)
    available = lambda kind, field: any(e["kind"] == kind and e.get(field) for e in events)
    request("/simulate", {"kind": "chat", "message": "probando"}, **session)
    wait("an event arrives instantly", lambda: available("chat", "message"), 2)
    for text in ["first phrase", "second phrase"]:
        request("/say", {"text": text}, **session)
    # Without the notice that it finished, the app waits more than 5 s for the first one.
    wait("the device reads and reports when it finishes", lambda: spoken[-1:] == ["second phrase"], 4, lambda: spoken)

    # With a live.
    events.clear()
    spoken.clear()
    config["username"] = "test"
    request("/config", config, **session)
    request("/connect", {}, **session)
    wait("messages and gifts arrive", lambda: available("chat", "message") and available("gift", "diamonds"), 20, lambda: events[-5:])
    wait("the device reads the live", lambda: len(spoken) > 2, 20, lambda: spoken)
    ram = json.loads(request("/panel", **session)[1])["ram"]
    for command in ["/disconnect", "/clear"]:
        request(command, {}, **session)
    waits.clear()
    heartbeats.clear()
    wait("a request holds 20 s without news", lambda: waits and heartbeats, MAX_WAIT + 5, lambda: (waits, heartbeats))
    ok("and does not answer before", waits[0] > MAX_WAIT - 1, waits)
    return ram


if __name__ == "__main__":
    print(f"RAM: {verify(sys.argv[1].rstrip('/'), sys.argv[2])} MB")

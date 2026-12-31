#!/usr/bin/env python3
"""Attacks the compiled program as a stranger would, and checks that it holds.

  python3 tests/security.py <path of the executable> [part of the name of a test]

It only uses its own copy, on 127.0.0.1 and with a temporary folder. It takes less than 30 seconds. It ends with an error if any test fails.
"""
import base64, gzip, hashlib, http.server, json, os, random, re, shutil, signal, socket, struct, subprocess, sys, tempfile, threading, time
from pathlib import Path
from fake_streamerbot import StreamerBot

exe = str(Path(sys.argv[1]).resolve())
ONLY = sys.argv[2] if len(sys.argv) > 2 else ""
LOCAL, SERVER, INTERNAL, TIKTOK, STREAMERBOT = 8858, 8859, 9158, 9159, 9160
PASSWORD = "una clave larga"
WINDOWS = os.name == "nt"
house = Path(tempfile.mkdtemp())
failures = []
processes = []


# ---- A fake live where every nick, message and gift is hostile ----
def varint(n):
    s = b""
    while n >= 0x80:
        s += bytes([n & 0x7F | 0x80])
        n >>= 7
    return s + bytes([n])


def pb(*fields):
    s = b""
    for n, v in fields:
        v = v.encode() if isinstance(v, str) else v
        s += varint(n << 3) + varint(v) if isinstance(v, int) else varint(n << 3 | 2) + varint(len(v)) + v
    return s


HOSTILE = [
    "<img src=x onerror=alert(1)>", '"><svg/onload=alert(1)>', "</script><script>alert(1)</script>", "--version", "=cmd|' /C calc'!A0",
    'a\n\ndata: {"kind":"fake"}\n\n', 'b\r\n\r\ndata: {"kind":"fake"}\r\n\r\n', "c\u2028d\u2029e", "\x1b]0;title\x07\x1b[2J", "nulo\0end", "$(id)`id`;id|id", "[[h@'loU]]<break time='60s'/>",
]
# They look or sound the same as "mala", which is blocked.
DISGUISED = ["mala", "𝓶𝓪𝓵𝓪", "ma\u200bla", "ma\u00adla", "ma\u2060la", "ma\u034fla", "ma\ufe0fla"]
LONG = "\ufdfa" * 90  # each letter becomes 18


def events():
    for i, x in enumerate(HOSTILE):
        u = pb((1, 100 + i), (3, x))
        yield "WebcastChatMessage", pb((2, u), (3, x + str(i)))
        yield "WebcastGiftMessage", pb((5, 2), (7, u), (9, 1), (15, pb((11, 1), (12, 5), (16, x))))
        yield "WebcastSocialMessage", pb((2, u), (4, 1))
    for i, x in enumerate(DISGUISED):
        yield "WebcastChatMessage", pb((2, pb((1, 500 + i), (3, "disfraz"))), (3, x))


def serve_tiktok(c):
    with c:
        d = b""
        while b"\r\n\r\n" not in d:
            t = c.recv(4096)
            if not t:
                return
            d += t
        text = d.decode("latin1")
        path = text.split()[1]
        if not path.startswith("/webcast/"):
            body = json.dumps({"statusCode": 0, "data": {"user": {"roomId": "73", "status": 2}}}).encode() if path.startswith("/api-live") else b""
            return c.sendall(f"HTTP/1.1 200 OK\r\nSet-Cookie: ttwid=a\r\nContent-Length: {len(body)}\r\nConnection: close\r\n\r\n".encode() + body)
        key = re.search(r"(?i)sec-websocket-key: *(\S+)", text)[1]
        acepta = base64.b64encode(hashlib.sha1((key + "258EAFA5-E914-47DA-95CA-C5AB0DC85B11").encode()).digest()).decode()
        c.sendall(f"HTTP/1.1 101 X\r\nUpgrade: websocket\r\nConnection: Upgrade\r\nSec-WebSocket-Accept: {acepta}\r\n\r\n".encode())

        def send(d):
            c.sendall(b"\x82" + (bytes([len(d)]) if len(d) < 126 else b"\x7e" + struct.pack(">H", len(d)) if len(d) < 65536 else b"\x7f" + struct.pack(">Q", len(d))) + d)

        frame = lambda body: pb((2, 1), (7, "msg"), (8, body))
        rng = random.Random(1)
        send(frame(gzip.compress(bytes(50_000_000))))  # decompression bomb
        for _ in range(300):
            send(bytes(rng.randrange(256) for _ in range(rng.randrange(200))))
        for kind, body in events():
            send(frame(gzip.compress(pb((1, pb((1, kind), (2, body)))))))
            time.sleep(0.02)
        time.sleep(60)


def in_thread(f, *args):
    def calm():
        try:
            f(*args)
        except Exception:
            pass  # at the end, the app closes with these halfway

    threading.Thread(target=calm, daemon=True).start()


def tiktok():
    s = socket.create_server(("127.0.0.1", TIKTOK))
    while True:
        in_thread(serve_tiktok, s.accept()[0])


# ---- Something only reachable from inside the server, like a cloud's metadata ----
received = []


class Internal(http.server.BaseHTTPRequestHandler):
    def do_POST(self):
        received.append(self.path)
        self.send_response(200)
        self.end_headers()

    do_GET = do_POST

    def log_message(self, *a):
        pass


# ---- Requests ----
def raw(port, data, wait=5.0, late=0.0):
    """What the app answers, or b"" if it closes or does not answer in time."""
    r = b""
    try:
        with socket.create_connection(("127.0.0.1", port), timeout=wait) as c:
            time.sleep(late)
            c.sendall(data)
            while t := c.recv(65536):
                r += t
    except OSError:
        pass
    return r


def request(port, method, path, body=None, wait=5.0, late=0.0, **headers):
    """(code, headers, body). Code 0 if it did not answer."""
    body = body if isinstance(body, bytes) else b"" if body is None else json.dumps(body).encode()
    head = {"Host": f"127.0.0.1:{port}", **({"Content-Length": len(body)} if body else {}), **{k.replace("_", "-"): v for k, v in headers.items()}}
    r = raw(port, f"{method} {path} HTTP/1.1\r\n{''.join(f'{k}: {v}{chr(13)}{chr(10)}' for k, v in head.items())}\r\n".encode() + body, wait, late)
    start, _, rest = r.partition(b"\r\n\r\n")
    code = re.match(rb"HTTP/1.1 (\d+)", start)
    return int(code[1]) if code else 0, start.decode("latin1"), rest


OWNER = {"X_Panel": "1", "X_Password": PASSWORD}
owner = lambda method, path, body=None, port=SERVER, **c: request(port, method, path, body, **OWNER, **c)
read = lambda path, port=SERVER: json.loads(owner("GET", path, port=port)[2])


def configure(port=SERVER, **changes):
    r = owner("POST", "/config", {**read("/config", port)["config"], **changes}, port)
    assert r[0] == 200, r


def slow(port=SERVER):
    """Seconds the app takes to answer someone else."""
    t = time.time()
    return time.time() - t if request(port, "GET", "/icon.svg", wait=4)[0] == 200 else 99


def until(condition, seconds):
    limit = time.time() + seconds
    while time.time() < limit:
        if condition():
            return True
        time.sleep(0.1)
    return False


def launch(port, *args, **variables):
    folder = house / str(port)
    folder.mkdir(exist_ok=True)
    environment = {**os.environ, "XDG_CONFIG_HOME": str(folder), "XDG_DATA_HOME": str(folder), "APPDATA": str(folder), "LOCALAPPDATA": str(folder), "PROGRAMDATA": str(folder)}
    environment |= {"TTS_TEST_SERVER": f"127.0.0.1:{TIKTOK}", **variables}
    with open(folder / "output.txt", "wb") as output:
        p = subprocess.Popen([exe, "--port", str(port), *args], env=environment, stdout=output, stderr=output)
    processes.append(p)
    assert until(lambda: slow(port) < 99, 8), f"the app did not open:\n{(folder / 'output.txt').read_text('utf-8', 'replace')}"
    return p


def test(name):
    def run_loop(f):
        if ONLY not in name:
            return
        try:
            reason = f()
        except Exception as e:
            reason = f"{type(e).__name__}: {e}"
        print(f"FAILED: {name}: {reason}" if reason else f"ok: {name}", flush=True)
        if reason:
            failures.append(name)

    return run_loop


# ---- Set up ----
in_thread(tiktok)
threading.Thread(target=http.server.ThreadingHTTPServer(("127.0.0.1", INTERNAL), Internal).serve_forever, daemon=True).start()
# A fake espeak-ng that notes which arguments and variables it is called with.
fake = house / "bin"
fake.mkdir()
if not WINDOWS:
    wav = b"RIFF\x2c\0\0\0WAVEfmt \x10\0\0\0\x01\0\x01\0\x40\x1f\0\0\x80\x3e\0\0\x02\0\x10\0data\x08\0\0\0" + bytes(8)
    (fake / "a.wav").write_bytes(wav)
    (fake / "espeak-ng").write_text(f'#!/bin/sh\n[ "$1" = --version ] && exit 0\nenv >> "{fake}/env"\nprintf "%s\\n" "$@" >> "{fake}/args"\ncat > /dev/null\ncat "{fake}/a.wav"\n')
    (fake / "espeak-ng").chmod(0o755)
server = launch(SERVER, "--server", TTS_PASSWORD=PASSWORD, PATH=f"{fake}{os.pathsep}{os.environ['PATH']}")
local = launch(LOCAL)
K = read("/config")["overlay_key"]
SESSION = re.search(r"Set-Cookie: (session=[^;]+)", request(SERVER, "POST", "/login", {"password": PASSWORD}, X_Panel="1")[1])[1]
configure(username="test", blocked_words=["mala"], voice="robot", max_length=100)
heard = []


def hear():
    """Like a program that uses /events: each "data:" line has to be a real event."""
    with socket.create_connection(("127.0.0.1", SERVER)) as c:
        c.sendall(f"GET /events?k={K} HTTP/1.1\r\nHost: x\r\n\r\n".encode())
        for line in c.makefile("r", encoding="utf-8", newline=""):
            heard.extend(l for l in re.split(r"\r\n|\r|\n", line) if l.startswith("data:"))


in_thread(hear)
time.sleep(0.3)
owner("POST", "/connect")
seen_ones = {}
listeners = []


def look():
    while True:
        for l in read("/state?m=feed")["data"]:
            seen_ones[l["n"]] = l
        time.sleep(0.15)


in_thread(look)
until(lambda: sum(l["nick"] == "disfraz" for l in seen_ones.values()) or len(seen_ones) > 3 * len(HOSTILE) - 1, 12)
time.sleep(1.5)

OWNER_ONLY = ["/panel", "/config", "/history", "/gifts"]
SHOW = ["/state?m=feed", "/state?m=feed&v=0", "/events", "/files/a-x.png", "/audio/1.wav"]
# Every order of the app, from its source: a new one is looked at without anyone having to remember it.
def orders_in(name, pattern):
    path = os.path.join(os.path.dirname(os.path.abspath(__file__)), "../src", name)
    return re.findall(pattern, open(path, encoding="utf-8").read().split("mod tests")[0], re.M)


COMMANDS = {n for name in ("server.rs", "obs.rs", "songs.rs") for n in orders_in(name, r'^ +"/([a-z-]+)"[^\n]*=>')}
COMMANDS |= set(orders_in("state.rs", r'^ {12}"([a-z-]+)" => (?:self|\{)')) | {"file?name=a.png", "remote-on", "remote-off", "remote-code"}
# Anybody can see these pages, and "quit" would end the test.
COMMANDS = sorted(COMMANDS - {"overlay", "spotify", "terms", "licenses", "quit"})
assert len(COMMANDS) > 90 and {"pause", "points-undo", "obs-scene", "song-remove", "restore"} <= set(COMMANDS), COMMANDS


# ---- Permissions ----
@test("without a password nothing can be read or changed")
def _():
    bad = [{}, {"Cookie": "session="}, {"Cookie": SESSION[:-1]}, {"Cookie": f"session={K}"}]
    for extra in bad:
        for path in OWNER_ONLY + SHOW:
            if (r := request(SERVER, "GET", path, **extra)[0]) != 401:
                return f"GET {path} with {extra} answered {r}"
        for command in COMMANDS:
            if (r := request(SERVER, "POST", "/" + command, {}, X_Panel="1", **extra)[0]) != 401:
                return f"POST /{command} with {extra} answered {r}"


@test("the overlay key only allows looking")
def _():
    for path in OWNER_ONLY:
        if (r := request(SERVER, "GET", f"{path}?k={K}", X_Password="")[0]) != 403:
            return f"GET {path} answered {r}"
    for command in COMMANDS:
        if (r := request(SERVER, "POST", f"/{command}{'&' if '?' in command else '?'}k={K}", {}, X_Panel="1")[0]) != 403:
            return f"POST /{command} answered {r}"


@test("another website can't give orders even with a session (CSRF)")
def _():
    for port, extra in [(SERVER, {"Cookie": SESSION}), (LOCAL, {})]:
        if (r := request(port, "POST", "/pause", {}, Origin="https://bad.com", **extra)[0]) == 200:
            return f"POST without X-Panel answered {r}"
        r = request(port, "OPTIONS", "/pause", Origin="https://bad.com", Access_Control_Request_Headers="x-panel", **extra)
        if r[0] in range(200, 300) or "allow-origin" in r[1].lower():
            return f"OPTIONS authorises it: {r[1]}"


@test("a foreign domain pointing to 127.0.0.1 can't get in (DNS rebinding)")
def _():
    for host in ["bad.com", f"bad.com:{LOCAL}", "127.0.0.1.bad.com", "localhost.bad.com"]:
        r = raw(LOCAL, f"GET /panel HTTP/1.1\r\nHost: {host}\r\nX-Panel: 1\r\n\r\n".encode())
        if b" 401 " not in r[:20]:
            return f"Host {host} answered {r[:20]}"


@test("a foreign page can only read with the key (CORS)")
def _():
    for extra in ["", "&k=bad"]:
        if "allow-origin" in request(SERVER, "GET", "/state?m=feed" + extra, Origin="https://bad.com", Cookie=SESSION)[1].lower():
            return "Access-Control-Allow-Origin without the key"
    if "allow-origin" in request(LOCAL, "GET", "/state?m=feed", Origin="https://bad.com")[1].lower():
        return "Access-Control-Allow-Origin in the local app"


@test("security headers and cookie")
def _():
    cookie = request(SERVER, "POST", "/login", {"password": PASSWORD}, X_Panel="1", X_Forwarded_Proto="https")[1]
    lacking = [x for x in ["HttpOnly", "SameSite=", "Secure"] if x not in cookie]
    for path in ["/", "/mobile", "/config"]:
        c = request(SERVER, "GET", path, Cookie=SESSION)[1].lower()
        lacking += [f"{x} in {path}" for x in ["x-content-type-options: nosniff", "x-frame-options: ", "cache-control: no-store", "referrer-policy:"] if x not in c]
    return lacking and f"missing {lacking}"


@test("slows down whoever tries passwords")
def _():
    attempt = lambda c: request(SERVER, "POST", "/login", {"password": c}, X_Panel="1", X_Forwarded_For="203.0.113.9")[0]
    for i in range(12):
        attempt(f"wrong {i}")
    if attempt(PASSWORD) == 200:
        return "after 12 failures the password is still accepted: it can be guessed by trying"


@test("whoever tries passwords does not lock the owner out")
def _():
    # The previous test used up the attempts of 203.0.113.9; the owner arrives from another address.
    if request(SERVER, "POST", "/login", {"password": PASSWORD}, X_Panel="1", X_Forwarded_For="198.51.100.7")[0] != 200:
        return "nobody can get in while someone tries 10 passwords per minute"


# What follows uses the session: with the failure above, X-Password stops working for a minute.
OWNER = {"X_Panel": "1", "Cookie": SESSION}


# ---- Injections ----
@test("the chat arrived and nothing crashed")
def _():
    if server.poll() is not None:
        return "the app closed"
    if len(seen_ones) < 2 * len(HOSTILE):
        return f"only {len(seen_ones)} lines arrived: the injection tests are not valid"


@test("a nick can't make up API events (SSE)")
def _():
    data = [json.loads(l[5:]) for l in heard]
    if len(data) < 2 * len(HOSTILE):
        return f"only heard {len(data)} events"
    return any(d.get("kind") == "fake" for d in data) and "a fake event got through"


@test("the chat does not reach the console with control sequences")
def _():
    bad = [b for b in (house / str(SERVER) / "output.txt").read_bytes() if b < 32 and b not in b"\r\n\t"]
    return bad and f"there are control bytes: {bad[:5]}"


@test("the pages only insert text, never HTML")
def _():
    for path in ["/", "/mobile", "/help", "/overlay", "/common.js", "/together.js", "/pages.js", "/language.js"]:
        code = request(SERVER, "GET", path, Cookie=SESSION)[2].decode()
        if m := re.search(r"innerHTML|outerHTML|insertAdjacentHTML|document\.write|createContextualFragment|srcdoc|\beval\(|new Function", code):
            return f"{path} uses {m[0]}"


@test("blocked words can't be dodged with invisible letters")
def _():
    passed = sorted({ascii(l["text"]) for l in seen_ones.values() if l["nick"] == "disfraz"})
    return passed and f"shown: {passed}"


@test("the text does not slip in as an option of the voice engine")
def _():
    if WINDOWS:
        return
    owner("POST", "/clear")
    # It only sounds if someone is listening; with the "robot" voice it is always synthesised.
    owner("POST", "/say", {"text": "--path=/tmp -f /etc/passwd"})
    if not until(lambda: (fake / "args").exists(), 6):
        return "the voice engine was never used"
    args = (fake / "args").read_text().split("\n")
    return any("path" in a or "passwd" in a or "alert" in a for a in args) and f"arguments: {args[:12]}"


@test("the password is not passed to the programs the app opens")
def _():
    if not WINDOWS and (fake / "env").exists() and PASSWORD in (fake / "env").read_text():
        return "TTS_PASSWORD is in the variables of the voice engine"


@test("a short message does not become minutes of voice")
def _():
    configure(voice="device", read_gifts=False)
    owner("POST", "/clear")
    listen = lambda: read("/state?m=audio&v=0")["data"]["speech"]
    listen()
    owner("POST", "/simulate", {"kind": "chat", "message": LONG})
    length = []
    until(lambda: length.append(len(h["read"]["text"])) if (h := listen()) and "read" in h else length, 3)
    return length and length[0] > 300 and f"90 letters with a limit of 100 are read as {length[0]}"


# ---- Files and paths ----
@test("no path escapes the files folder")
def _():
    secret = (house / str(SERVER) / "cenzontle-live" / "secret").read_bytes()
    for r in ["../secret", "..%2fsecreto", "%2e%2e/secret", "..\\secret", "a-x.png/../../secret", "/etc/passwd", "a-x.png:hidden", "con.png", "a-x.png%00", "a-x.png."]:
        for base in ["/files/", "/audio/"]:
            code, _, body = request(SERVER, "GET", base + r, Cookie=SESSION)
            if code == 200 or secret in body:
                return f"{base}{r} answered {code}"
        if request(SERVER, "POST", "/file-delete", {"name": r}, **OWNER)[0] == 200:
            return f"could delete {r}"
    if not (house / str(SERVER) / "cenzontle-live" / "secret").exists():
        return "the secret was deleted"
    # On some Windows, opening "con.png" is opening the keyboard: it waits forever.
    for r in ["con.png", "aux.wav", "com1.gif"]:
        request(SERVER, "GET", f"/files/{r}?k={K}", wait=1)
        if slow() > 2:
            return f"requesting {r} stops it"


@test("only images and sounds are uploaded, and they are never served as a page")
def _():
    for bad in ["x.svg", "x.html", "x.js", "x.exe", "x.png.html", "x", ".png/../a.html", "x.PHP"]:
        if owner("POST", f"/file?name={bad}", b"<script>")[0] == 200:
            return f"accepted {bad}"
    if owner("POST", "/file?name=fake.png", b"<script>alert(1)</script>")[0] != 200:
        return "did not accept fake.png"
    c = request(SERVER, "GET", "/files/a-fake.png", Cookie=SESSION)[1].lower()
    return not ("content-type: image/png" in c and "nosniff" in c) and c


@test("other users of the computer can't read the secret or the webhooks")
def _():
    if WINDOWS:
        return
    folder = house / str(SERVER) / "cenzontle-live"
    if folder.stat().st_mode & 0o077 == 0:
        return
    opened = [f.name for f in folder.iterdir() if f.is_file() and f.stat().st_mode & 0o077]
    return opened and f"anyone can read {opened}"


# ---- From the panel to the server's network ----
@test("on a server, the panel can't reach the internal network (SSRF)")
def _():
    configure(rules=[{"when": "follow", "webhook": f"http://127.0.0.1:{INTERNAL}/webhook", "streamerbot": "x"}], vts_address=f"127.0.0.1:{INTERNAL}", streamerbot_address=f"127.0.0.1:{INTERNAL}")
    owner("POST", "/simulate", {"kind": "follow"})
    owner("POST", "/vts")
    if (r := owner("POST", "/streamerbot-connect", {"address": f"127.0.0.1:{INTERNAL}"})[0]) != 403:
        return f"/streamerbot-connect answered {r}"
    until(lambda: len(received) > 1, 2)
    configure(rules=[])
    return received and f"requests arrived at {sorted(set(received))}"


@test("at home, a webhook does reach this computer")
def _():
    request(LOCAL, "POST", "/config", {**json.loads(request(LOCAL, "GET", "/config")[2])["config"], "rules": [{"when": "follow", "webhook": f"http://127.0.0.1:{INTERNAL}/house"}]}, X_Panel="1")
    request(LOCAL, "POST", "/simulate", {"kind": "follow"}, X_Panel="1")
    return not until(lambda: "/house" in received, 3) and "it did not arrive"


@test("the Streamer.bot password is only kept if it works, and nobody can read it")
def _():
    bot = StreamerBot(STREAMERBOT, "clave del bot")
    bot.open()
    ask = lambda method, path, body=None: request(LOCAL, method, path, body, X_Panel="1")
    connect = lambda password: ask("POST", "/streamerbot-connect", {"address": f"ws://127.0.0.1:{STREAMERBOT}/", "password": password})
    file = house / str(LOCAL) / "cenzontle-live" / "streamerbot.password"
    if (r := connect("other")[0]) == 200 or file.exists():
        return f"it answered {r} to a wrong password"
    if (r := connect("clave del bot"))[0] != 200 or file.read_text() != "clave del bot":
        return f"it did not accept the right one: {r}"
    if not WINDOWS and file.stat().st_mode & 0o077:
        return "other users can read it"
    seen = b"".join(ask("GET", path)[2] for path in ["/config", "/panel", "/backup", "/api", "/history"]).decode()
    if "clave del bot" in seen or f'"127.0.0.1:{STREAMERBOT}"' not in seen or bot.ACTIONS[0] not in seen:
        return "the password can be read, or the address or the actions were not kept"
    # Whatever people write is an argument, never the action.
    text = '!llueve "}, "action": {"name": "Alarm"'
    c = json.loads(ask("GET", "/config")[2])["config"]
    ask("POST", "/config", {**c, "rules": [{"when": "chat", "filter": "!llueve", "streamerbot": bot.ACTIONS[0]}]})
    ask("POST", "/simulate", {"kind": "chat", "message": text})
    until(lambda: bot.done, 3)
    return [(a, d["message"], d["nick"]) for a, d in bot.done] != [(bot.ACTIONS[0], text, "Test")] and f"it was asked for {bot.done}"


@test("without a password, what arrives through a proxy is not from this computer")
def _():
    for header in ["X_Forwarded_For", "Forwarded", "X_Real_IP"]:
        if request(LOCAL, "GET", "/panel", **{header: "for=203.0.113.9" if header == "Forwarded" else "203.0.113.9"})[0] == 200:
            return f"with {header} anyone on the internet opens the panel"


@test("saving one setting does not delete the others")
def _():
    configure(blocked_words=["mala"])
    if owner("POST", "/config", {"volume": 50})[0] == 200 and read("/config")["config"]["blocked_words"] != ["mala"]:
        return "sending only the volume reset everything else to factory values"


# ---- Nobody can stop it ----
@test("absurd requests do not close it")
def _():
    rng = random.Random(2)
    for i in range(400):
        junk = bytes(rng.randrange(256) for _ in range(rng.randrange(120)))
        raw(LOCAL, rng.choice([b"", b"GET /state?v=", b"POST /config HTTP/1.1\r\nX-Panel: 1\r\nContent-Length: "]) + junk + b"\r\n\r\n", 2)
    for n in ["-1", "99999999999999999999999", "20000001", "0x10", "5, 5"]:
        raw(LOCAL, f"POST /config HTTP/1.1\r\nHost: localhost\r\nX-Panel: 1\r\nContent-Length: {n}\r\n\r\n".encode(), 0.3)
    request(LOCAL, "POST", "/config", b"[" * 50000, X_Panel="1")
    request(LOCAL, "GET", "/" + "a" * 100000)
    return local.poll() is not None and f"ended with {local.returncode}" or slow(LOCAL) > 2 and "it stopped answering"


@test("connections that send nothing do not stop it")
def _():
    silent = [socket.create_connection(("127.0.0.1", SERVER)) for _ in range(25)]
    t = slow()
    late = owner("GET", "/panel", late=0.05)[0]
    [c.close() for c in silent]
    return (t > 1.5 or late != 200) and "nobody else can get in meanwhile"


@test("a body that never finishes arriving does not stop it")
def _():
    with socket.create_connection(("127.0.0.1", SERVER)) as c:
        c.sendall(b"POST /login HTTP/1.1\r\nHost: x\r\nX-Panel: 1\r\nContent-Length: 1000\r\n\r\n")
        time.sleep(0.2)
        t = slow()
    return t > 2 and "a single request without a password stops it for up to 60 s"


@test("many half-sent bodies do not leave the owner without a panel")
def _():
    version = json.loads(owner("GET", "/panel")[2])["v"]
    connections = [socket.create_connection(("127.0.0.1", SERVER)) for _ in range(40)]
    try:
        for c in connections:
            c.sendall(b"POST /login HTTP/1.1\r\nHost: x\r\nX-Panel: 1\r\nContent-Length: 1000\r\n\r\n")
        time.sleep(0.3)
        # With a version that already passed, the panel answers at once even if the request is one of those that
        # wait.
        # On a busy computer the owner's request takes a moment to arrive: it can't find the door taken.
        codes = [owner("GET", f"/panel?v={version - 1}", late=late)[0] for late in (0, 0.05)]
    finally:
        for c in connections:
            c.close()
    time.sleep(0.3)
    return codes != [200, 200] and "40 connections without a password take all the threads"


@test("whoever downloads a file slowly does not stop the others")
def _():
    owner("POST", "/file?name=grande.gif", bytes(12_000_000))
    with socket.socket() as c:
        c.setsockopt(socket.SOL_SOCKET, socket.SO_RCVBUF, 4096)
        c.connect(("127.0.0.1", SERVER))
        c.sendall(f"GET /files/a-grande.gif?k={K} HTTP/1.1\r\nHost: x\r\n\r\n".encode())
        end = time.time() + 3
        in_thread(lambda: [(c.recv(50_000), time.sleep(0.2)) for _ in range(30) if time.time() < end])
        time.sleep(0.3)
        t = slow()
    return t > 1.5 and "an overlay key can stop the whole app"


@test("whoever reads an answer slowly does not stop the others")
def _():
    # Public and large: it needs no password.
    readers = []
    for _ in range(8):
        c = socket.socket()
        c.setsockopt(socket.SOL_SOCKET, socket.SO_RCVBUF, 2048)
        c.connect(("127.0.0.1", SERVER))
        c.sendall(b"GET /licenses HTTP/1.1\r\nHost: x\r\n\r\n")
        readers.append(c)
    time.sleep(0.1)
    t = max(slow() for _ in range(3))
    whole = b""
    while part := readers[0].recv(50_000):
        whole += part
    [c.close() for c in readers]
    header, _, body = whole.partition(b"\r\n\r\n")
    if f"content-length: {len(body)}\r\n".encode() not in header.lower() + b"\r\n":
        return "the answer did not arrive whole"
    return t > 0.5 and f"the others wait {t:.1f} s"


@test("an overlay key can't leave the owner without a panel")
def _():
    all_of_them = [socket.create_connection(("127.0.0.1", SERVER)) for _ in range(40)]
    [c.sendall(f"GET /events?k={K} HTTP/1.1\r\nHost: x\r\n\r\n".encode()) for c in all_of_them]
    time.sleep(0.5)
    in_thread(lambda: (time.sleep(0.5), owner("POST", "/simulate", {"kind": "follow"})))
    code = owner("GET", f"/panel?v={read('/panel')['v']}")[0]
    [c.close() for c in all_of_them]
    return code != 200 and "40 connections with an overlay key take all the threads"


@test("changing the links throws out whoever was already listening")
def _():
    def listen():
        c = socket.create_connection(("127.0.0.1", SERVER), timeout=5)
        c.sendall(f"GET /events?k={K} HTTP/1.1\r\nHost: x\r\n\r\n".encode())
        try:
            return c if b"retry" in c.recv(65536) else None
        except OSError:
            return None

    owner("POST", "/disconnect")
    # Those of the previous test take the threads until the app notices that they left, which is when it writes to them.
    def another():
        owner("POST", "/simulate", {"kind": "follow"})
        listeners.append(listen())
        return listeners[-1]

    if not until(another, 25):
        return "nobody could listen"
    if owner("POST", "/renew-links")[0] != 200:
        return "the links could not be changed"
    try:
        while listeners[-1].recv(65536):
            pass
    except TimeoutError:
        return "the old link keeps receiving the live"


# Its own copy: it closes and opens the app.
REMOTE = 8861


@test("the remote control is a separate door, and only its code opens it")
def _():
    here = lambda method, path, body=None: request(REMOTE, method, path, body, X_Panel="1")
    way = lambda: json.loads(here("GET", "/remote-control")[2])
    names = lambda: [p for p in range(REMOTE + 1, REMOTE + 11) if b"cenzontle-live" in request(p, "GET", "/remote.json", wait=1)[2]]
    app = launch(REMOTE)
    if names() or way()["on"]:
        return "it is open without being asked for"
    here("POST", "/remote-on")
    code, doors = way()["code"].replace("-", ""), names()
    if len(doors) != 1:
        return f"it is open at {doors}"
    door = doors[0]
    enter = lambda code: request(door, "POST", "/login", {"password": code}, X_Panel="1")
    session = lambda: {"Cookie": re.search(r"Set-Cookie: (session=[^;]+)", enter(code)[1])[1]}
    for path in ["/config", "/panel", "/state?m=feed", "/events", "/remote-control", "/backup", "/files/a-x.png"]:
        if (r := request(door, "GET", path)[0]) != 401:
            return f"{path} answered {r} without the code"
    # Whoever is inside uses the app, but does not decide who comes in, nor closes it, not even saying that they are this computer.
    inside = {**session(), "X_Panel": "1"}
    if request(door, "GET", "/config", **inside)[0] != 200:
        return "the code does not open it"
    for path in ["/remote-on", "/remote-off", "/remote-code", "/quit", "/update"]:
        if (r := request(door, "POST", path, **inside, Host="127.0.0.1")[0]) != 403:
            return f"{path} answered {r}"
    if request(REMOTE, "GET", "/config", **session())[0] != 200 or request(door, "POST", "/skip", Cookie=inside["Cookie"])[0] != 403:
        return "another site could give it orders"
    # Many people hanging at the door do not slow down whoever is at the computer.
    hanging = [socket.create_connection(("127.0.0.1", door)) for _ in range(150)]
    if (late := slow(REMOTE)) > 0.5:
        return f"the panel took {late:.1f} s"
    [c.close() for c in hanging]
    # A long wait does not outlive the code it came in with.
    version = json.loads(request(door, "GET", "/panel", **inside)[2])["v"]
    answers = []
    wait = threading.Thread(target=lambda: answers.append(request(door, "GET", f"/panel?v={version}", wait=25, **inside)[0]))
    wait.start()
    time.sleep(0.5)
    here("POST", "/remote-code")
    here("POST", "/simulate", {"kind": "follow"})
    wait.join()
    if answers != [0] or request(door, "GET", "/config", **inside)[0] != 401 or enter(code)[0] != 401:
        return f"the previous code still works: {answers}"
    code = way()["code"].replace("-", "")
    app.kill()
    app.wait()
    launch(REMOTE)
    if names() != [door] or enter(code)[0] != 200:
        return "it was not as it was left"
    for _ in range(12):
        enter("AAAAAAAA")
    if b"Too many" not in enter(code)[2]:
        return "it lets anyone try codes without end"
    here("POST", "/remote-off")
    return names() and "it is still open"


@test("it stays alive even if the console closes")
def _():
    if WINDOWS:
        return
    local.send_signal(signal.SIGKILL)
    local.wait()
    read_output, write = os.pipe()
    p = subprocess.Popen([exe, "--port", str(LOCAL), "--no-voice", "test"], stdout=write, stderr=subprocess.DEVNULL,
                         env={**os.environ, "XDG_CONFIG_HOME": str(house / str(LOCAL)), "TTS_TEST_SERVER": "127.0.0.1:1"})
    processes.append(p)
    os.close(write)
    until(lambda: slow(LOCAL) < 99, 5)
    os.close(read_output)
    request(LOCAL, "POST", "/voice-download", {"voice": "no-exists"}, X_Panel="1")  # causes a notice
    time.sleep(0.7)
    if p.poll() is not None:
        return f"ended with {p.returncode}"
    p.kill()
    p.wait()


@test("told to end, it saves the live first")
def _():
    if WINDOWS:
        return
    p = launch(LOCAL, "--no-voice", "test")
    get = lambda: json.loads(request(LOCAL, "GET", "/api")[2])
    if not until(lambda: get()["live"] and get()["stats"]["messages"], 15):
        return "the live did not start"
    session = lambda: list((house / str(LOCAL)).rglob("session.json"))
    [saved.unlink() for saved in session()]
    p.send_signal(signal.SIGTERM)
    if p.wait(10) != 0:
        return f"ended with {p.returncode}"
    return not session() and "the live was not saved"


for p in processes:
    p.kill()
    p.wait()
shutil.rmtree(house, ignore_errors=True)
print(f"\n{len(failures)} tests failed." if failures else "\nAll good.")
sys.exit(bool(failures))

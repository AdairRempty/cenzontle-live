#!/usr/bin/env python3
"""The app updates itself: from a simulated GitHub, with a key made just for this.

  python3 tests/update.py <program made with `cargo build`, without --release>

The published program does not accept any key other than its author's, so this needs the one made for testing.
"""
import hashlib, http.server, io, json, os, platform, shutil, subprocess, sys, tarfile, tempfile, threading, time, urllib.error, urllib.request
from pathlib import Path

here = Path(__file__).resolve().parent
sys.path.insert(0, str(here.parent / "tools"))
import sign

built = Path(sys.argv[1]).resolve()
WINDOWS = os.name == "nt"
PORT, GITHUB = "8851", 8852
NEW = "99.0.0"
FILE = "cenzontle-live-windows-x64.exe" if WINDOWS else f"cenzontle-live-linux-{'arm64' if platform.machine() in ('aarch64', 'arm64') else 'x64'}.tar.gz"
PASSWORD = "a password for the test"

house = Path(tempfile.mkdtemp())
suffix = ".exe" if WINDOWS else ""
# With spaces and accents, like many people's folders.
folder = house / "Mis cosas ñ"
program, previous, half_done = (folder / f"cenzontle{x}{suffix}" for x in ("", "-previous", "-new"))
published = {}
TRIAL, trial_is_out = "99.1.0-rc.2", False
key = house / "key.pem"
public = sign.new_key(key, PASSWORD)


class GitHub(http.server.BaseHTTPRequestHandler):
    def do_GET(self):
        path = self.path.removeprefix("/AdairRempty/cenzontle-live/releases/")
        moved = {"latest": f"https://github.com/AdairRempty/cenzontle-live/releases/tag/v{NEW}"}
        # As the real one does, the files are somewhere else.
        moved.update({f"download/v{NEW}/{name}": f"/files/{name}" for name in published})
        data = published.get(self.path.removeprefix("/files/"))
        if self.path.endswith("/releases.atom"):
            data = "".join(f'<link href="https://github.com/AdairRempty/cenzontle-live/releases/tag/v{v}"/>' for v in [NEW, TRIAL, "1.0.0"]).encode()
        if path == f"download/v{TRIAL}/SHA256SUMS.txt" and trial_is_out:
            data = b"# its files"
        self.send_response(302 if path in moved else 200 if data is not None else 404)
        if path in moved:
            self.send_header("Location", moved[path])
        self.send_header("Content-Length", str(len(data or b"")))
        self.end_headers()
        self.wfile.write(data or b"")

    def log_message(self, *_):
        pass


def publish(content, *, version=NEW, signed=True, changed=False):
    """A release whose program is `content`."""
    package = content
    if not WINDOWS:
        packed = io.BytesIO()
        with tarfile.open(fileobj=packed, mode="w:gz", compresslevel=1) as tar:
            for name, data in [("cenzontle-live/LICENSE", b"text"), ("cenzontle-live/cenzontle-live", content)]:
                entry = tarfile.TarInfo(name)
                entry.size, entry.mode = len(data), 0o755
                tar.addfile(entry, io.BytesIO(data))
        package = packed.getvalue()
    sums = house / "SHA256SUMS.txt"
    sums.write_bytes(f"# cenzontle-live {version}\n{hashlib.sha256(b'another').hexdigest()}  other.apk\n{hashlib.sha256(package).hexdigest()}  {FILE}\n".encode())
    (house / "SHA256SUMS (1).txt").write_bytes(b"# cenzontle-live 0.0.1\n")
    assert sign.find_sums(version, house) == sums, "it would sign the list of another version"
    sign.sign(sums, key, PASSWORD, house / "SHA256SUMS.sig")
    published.clear()
    published.update({FILE: package + b"!" * changed, "SHA256SUMS.txt": sums.read_bytes()})
    if signed:
        published["SHA256SUMS.sig"] = (house / "SHA256SUMS.sig").read_bytes()


def request(path, data=None, **headers):
    headers = {k.replace("_", "-"): v for k, v in {"X_Panel": "1", "X_Password": PASSWORD, **headers}.items() if v}
    r = urllib.request.Request(f"http://127.0.0.1:{PORT}{path}", None if data is None else data.encode(), headers)
    with urllib.request.urlopen(r, timeout=25) as r:
        return json.loads(r.read() or b"null")


def ok(what, condition, detail=""):
    if not condition:
        raise SystemExit(f"FAILED: {what}\n{detail}")
    print("ok:", what, flush=True)


def until(what, condition, seconds=30):
    limit, last = time.time() + seconds, None
    while time.time() < limit:
        try:
            last = condition()
            if last:
                break
        except (OSError, ValueError) as e:
            last = e
        time.sleep(0.1)
    ok(what, last and not isinstance(last, Exception), last)


def open_app(**more):
    """Without a username it would open the panel in front of whoever runs this."""
    global app
    ok("nothing is left of another test", closed())
    environment = dict(os.environ, XDG_CONFIG_HOME=str(house / "c"), APPDATA=str(house / "c"), XDG_DATA_HOME=str(house / "d"), LOCALAPPDATA=str(house / "d"))
    environment.update(TTS_TEST_SERVER=f"127.0.0.1:{GITHUB}", TTS_TEST_KEY=public, TTS_TEST_VERSION=NEW, **more)
    app = subprocess.Popen([str(program), "nobody", "--port", PORT, "--no-voice"], env=environment, stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL)
    until("the app opens", lambda: request("/panel"))
    until("it knows there is a newer version", lambda: request("/panel")["update"])


def close():
    try:
        request("/quit", "")
    except OSError:
        pass
    app.wait(20)
    until("it closed", closed)


def closed():
    try:
        request("/panel")
        return False
    except OSError:
        return True


def problem():
    """What the panel says after trying to update."""
    lines = [l["text"] for l in request("/panel")["feed"] if l["kind"] == "failure"]
    return lines[-1] if lines and not request("/panel")["update"]["updating"] else None


server = http.server.ThreadingHTTPServer(("127.0.0.1", GITHUB), GitHub)
threading.Thread(target=server.serve_forever, daemon=True).start()
folder.mkdir()
shutil.copy2(built, program)
old = program.read_bytes()
# The same program, and still another one: what goes after its end does nothing.
new = old + b"\0newer"
app = None
try:
    # What must not be installed is not even offered.
    for what, how in [("without a signature", {"signed": False}), ("with the signed list of another version", {"version": "98.0.0"})]:
        publish(new, **how)
        open_app()
        if what == "without a signature":
            request("/config", json.dumps({"trial_versions": True}))
            until("a trial version that is not out yet is not announced", lambda: request("/panel")["update"] is None)
            request("/config", json.dumps({"trial_versions": False}))
            trial_is_out = True
            request("/config", json.dumps({"trial_versions": True}))
            until("whoever wants to try versions is told about them", lambda: (request("/panel")["update"] or {}).get("version") == TRIAL)
            ok("with their page", request("/panel")["update"]["page"].endswith(f"/tag/v{TRIAL}"))
            request("/config", json.dumps({"trial_versions": False}))
            until("and whoever does not, only about the final ones", lambda: (request("/panel")["update"] or {}).get("version") == NEW)
        ok(f"{what} it only offers to download it by hand", request("/panel")["update"]["here"] is False, request("/panel")["update"])
        close()

    # Signed, but what arrives is something else, or does not work here.
    for what, content, how, reason in [
        ("a file changed on the way", new, {"changed": True}, "modified"),
        ("a program that does not open here", b"this is not a program", {}, "does not open"),
    ]:
        publish(content, **how)
        open_app()
        ok("signed, it offers to install it", request("/panel")["update"]["here"] is True)
        request("/update", "")
        until(f"{what} is refused", problem)
        ok("and it says why, and how to do it by hand", reason in problem() and "by hand" in problem(), problem())
        ok("nothing changed, and nothing is left over", program.read_bytes() == old and sorted(folder.iterdir()) == [program], list(folder.iterdir()))
        close()

    if not WINDOWS:
        # In a folder where others can write, the program could be changed after checking it.
        publish(new)
        folder.chmod(0o777)
        open_app()
        request("/update", "")
        until("a folder other users can write in is refused", problem)
        ok("and nothing changes there", program.read_bytes() == old and sorted(folder.iterdir()) == [program], problem())
        close()
        folder.chmod(0o755)

    # And the good one.
    publish(new)
    open_app(TTS_PASSWORD=PASSWORD)
    for what, headers in [("another website", {"X_Panel": ""}), ("someone without the password", {"X_Password": "bad"})]:
        try:
            request("/update", "", **headers)
            refused = False
        except urllib.error.HTTPError as e:
            refused = e.code in (401, 403)
        ok(f"{what} can't start it", refused and not request("/panel")["update"]["updating"])
    request("/config", json.dumps({"username": "ana"}))
    request("/update", "")
    until("the new version is in place", lambda: program.read_bytes() == new)
    if WINDOWS:
        app.wait(30)
    until("it opens by itself, without anyone's help", lambda: request("/panel")["counter"] is not None)
    if not WINDOWS:
        # The previous one may still have answered, just before giving way.
        until("in the same process", lambda: app.poll() is None and os.readlink(f"/proc/{app.pid}/exe") == str(program))
    until("and only the new one is left, so nobody opens the other by mistake", lambda: sorted(folder.iterdir()) == [program])
    ok("the settings are still there", request("/config")["config"]["username"] == "ana")
    ok("with the same password", request("/config")["overlay_key"])
    ok("and the same options", request("/panel")["username"] == "nobody")
    close()

    # If the new one had not opened, the previous one would still be there: it is not taken forward again.
    shutil.copy2(built, previous)
    program = previous
    open_app()
    ok("the previous version does not offer to replace itself", request("/panel")["update"]["here"] is False, request("/panel")["update"])
    close()
finally:
    if app and app.poll() is None:
        app.kill()
        app.wait()
    server.shutdown()
    shutil.rmtree(house, ignore_errors=True)
print("ALL GOOD", flush=True)

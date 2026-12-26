#!/usr/bin/env python3
"""Measures how much the app uses in a huge live, and how much at rest. Linux only.

  python3 tests/load.py <path of the executable>            300,000 events in 30 s, with everything open
  python3 tests/load.py <path of the executable> --resting   what it uses with hardly anything happening

The first one squeezes about 8 hours of a big live into half a minute: 200,000 people, long nicks, emojis, repeated messages, gift streaks, raffle and poll open. It fails if the app exceeds the limits, counts wrong or loses an expensive gift while reading minor things.
"""
import argparse, gzip, json, multiprocessing, os, random, signal, socket, subprocess, sys, tempfile, threading, time
from collections import Counter, deque
from pathlib import Path

# When imported, the simulator reads its own arguments.
ARGUMENTS, sys.argv[1:] = sys.argv[1:], []
import fake_tiktok as tiktok
from fake_tiktok import pb

# Loose: they should only trip if something really gets worse, not because the machine is busy.
MAX_PRIVATE_MB = 20
MAX_CALM_MB = 9
MAX_AFTER_RESET_MB = 4
MAX_CPU_10K = 0.5
MAX_PANEL_P95_MS = 250
MAX_THREADS = 40
MAX_PENDING = 300

PEOPLE = 200_000
PER_FRAME = 20
# MAX_FOLLOWERS in src/state.rs.
FOLLOWERS_REMEMBERED = 500
CARO = 5_000
PHOTO = "https://p16-sign-va.tiktokcdn.com/tos-maliva-avt-0068/0123456789abcdef~tplv-tiktokx-cropcenter:100:100.webp?dr=1&x-expires=1700000000&x-signature=0123456789abcdef&n="
REGULARS = ["jajajaja", "hola", "❤️❤️❤️", "saludos desde México 🇲🇽", "GG", "𝓽𝓮 𝓪𝓶𝓸", "😂😂😂😂😂", "holaaaaaaaaaa"]
MODULES = ["feed", "alerts", "gifters", "likes", "goals", "raffle", "poll"]


# ---- The live ----
def generate(howMany):
    """All the frames ready to send, and the figures the app should get."""
    rng = random.Random(7)
    nick = lambda i: f"{['Ana María', '𝓑𝓮𝓽𝓸', 'Señor Gato 🐱', 'xX_dark_Xx', '🔥🔥 El Jefe 🔥🔥'][i % 5]} {i}"
    username = lambda i: pb((1, 7_000_000_000_000_000_000 + i), (3, nick(i)), (9, pb((1, PHOTO + str(i)), (1, "x" * 300))), (38, f"persona_{i}"))
    diamonds, likes, ok, expensive = Counter(), Counter(), Counter(), 0
    frames, frame, fresh, followers = [], [], 0, deque(maxlen=FOLLOWERS_REMEMBERED)
    for k in range(howMany):
        # Almost everyone passes by once; a few stay the whole live.
        if rng.random() < 0.72:
            fresh += 1
            i = 5000 + fresh % (PEOPLE - 5000)
        else:
            i = int(5000 * rng.random() ** 3)
        u, what = username(i), rng.random()
        if what < 0.45:
            n = rng.randint(1, 15)
            likes[i] += n
            m = ("WebcastLikeMessage", pb((2, n), (5, u)))
        elif what < 0.65:
            m = ("WebcastMemberMessage", pb((2, u), (10, 1)))
        elif what < 0.93:
            ok["messages"] += 1
            text = rng.choice(["yo", "1", "2"]) if rng.random() < 0.2 else rng.choice(REGULARS) if rng.random() < 0.4 else f"mensaje largo número {k} con ñ y emojis 🎉🎉"
            m = ("WebcastChatMessage", pb((2, u), (3, text)))
        elif what < 0.96:
            if i not in followers:  # whoever unfollows and soon comes back counts once
                ok["followers"] += 1
                followers.append(i)
            m = ("WebcastSocialMessage", pb((2, u), (4, 1)))
        elif what < 0.97:
            m = ("WebcastSocialMessage", pb((2, u), (4, 3)))
        else:
            # Streaks: several notices with the running total and a final one, which is the one that counts.
            caro = rng.random() < 0.01
            n = 1 if caro else rng.randint(1, 50)
            price = CARO if caro else rng.choice([1, 1, 1, 5, 10, 99])
            diamonds[i] += n * price
            expensive += caro
            gift = pb((11, 2 if caro else 1), (12, price), (16, "Leon and Lion" if caro else rng.choice(["Rose", "Finger Heart", "Regalo Raro"])))
            if not caro:
                frame += [(1, pb((1, "WebcastGiftMessage"), (2, pb((5, so_far), (7, u), (9, 0), (11, k), (15, gift))))) for so_far in range(1, n, 9)]
            m = ("WebcastGiftMessage", pb((5, n), (7, u), (9, 1), (11, k), (15, gift)))
        frame.append((1, pb((1, m[0]), (2, m[1]))))
        if len(frame) >= PER_FRAME or k == howMany - 1:
            frame.append((1, pb((1, "WebcastRoomUserSeqMessage"), (2, pb((3, 1000 + k))))))
            resp = pb(*frame, (5, "ext"), (9, 1))
            frames.append(pb((2, k), (7, "msg"), (8, gzip.compress(resp, 1))))
            frame = []
    top = lambda c: sorted(([nick(i), n] for i, n in c.items()), key=lambda p: (-p[1], p[0]))[:5]
    return frames, dict(ok, diamonds=diamonds.total(), likes=likes.total(), gifters=top(diamonds), top_likes=top(likes), expensive=expensive, people=len(likes.keys() | diamonds.keys()))


def simulate(port, howMany, seconds, notices):
    signal.signal(signal.SIGINT, signal.SIG_IGN)
    frames, expected = generate(howMany)
    notices.send(expected)

    def stream(c):
        notices.recv()
        start = time.time()
        for n, t in enumerate(frames):
            tiktok.send(c, t)
            time.sleep(max(0, start + seconds * n / len(frames) - time.time()))
        notices.send(time.time() - start)
        quiet = pb((2, 1), (7, "msg"), (8, pb((1, pb((1, "WebcastRoomUserSeqMessage"), (2, pb((3, 5))))))))
        while True:
            time.sleep(5)
            tiktok.send(c, quiet)

    sys.stdout = open(os.devnull, "w")
    tiktok.stream = stream
    tiktok.serve(port)


# ---- Those who have the app open ----
def request(port, path, data=None):
    with socket.create_connection(("127.0.0.1", port), timeout=30) as c:
        method, body = ("GET", b"") if data is None else ("POST", data)
        c.sendall(f"{method} {path} HTTP/1.1\r\nHost: 127.0.0.1\r\nX-Panel: 1\r\nContent-Length: {len(body)}\r\n\r\n".encode() + body)
        r = b""
        while t := c.recv(65536):
            r += t
    header, _, body = r.partition(b"\r\n\r\n")
    if not header.startswith(b"HTTP/1.1 200"):
        raise SystemExit(f"FAILED: {path}: {r.decode()}")
    return json.loads(body)


def look(port, what, output):
    """A separate process: that way the time Python takes is not counted as if the app took it."""
    signal.signal(signal.SIGINT, signal.SIG_IGN)
    stats = Counter()

    def repeat(path, pause):
        v = ""
        while True:
            v = request(port, path.format(v=v))["v"]
            stats["requests"] += 1
            time.sleep(pause)

    def listen():
        """The "Audio" page: reads each message in 30 ms and reports it."""
        v, said = "", ""
        while True:
            d = request(port, f"/state?m=audio&v={v}&said={said}")
            v, said, speech = d["v"], "", d["data"]["speech"]
            if speech and "read" in speech:
                stats["spoken"] += 1
                stats["expensive"] += "León" in speech["text"]
                time.sleep(0.03)
                said = speech["n"]

    def events():
        with socket.create_connection(("127.0.0.1", port)) as c:
            c.sendall(b"GET /events HTTP/1.1\r\nHost: 127.0.0.1\r\n\r\n")
            while t := c.recv(1 << 18):
                stats["events"] += t.count(b"data: ")

    everyone = {
        "panel": [(repeat, "/panel?v={v}&from=0", 0.15)],
        "overlays": [(repeat, f"/state?m={m}&v=&said=", 0.7) for m in MODULES] + [(repeat, f"/state?m={m}&v={{v}}&said=", 0) for m in ["avatar", "subtitles"]],
        "voice": [(listen,)],
        "events": [(events,)] * 2,
    }
    for q in what:
        for f, *args in everyone[q]:
            threading.Thread(target=f, args=args, daemon=True).start()
    output.recv()
    output.send(dict(stats))


# ---- The app ----
class App:
    def __init__(self, exe, port, simulator):
        self.house = tempfile.TemporaryDirectory()
        environment = dict(os.environ, XDG_CONFIG_HOME=self.house.name, XDG_DATA_HOME=self.house.name, TTS_TEST_SERVER=f"127.0.0.1:{simulator}")
        self.port = port
        folder = Path(self.house.name) / "cenzontle-live"
        folder.mkdir()
        # Whoever listens provides the voice: here the app is measured, not a voice engine.
        (folder / "config.json").write_text(json.dumps({"username": "test", "language": "es", "voice": "device", "like_goal": 1000, "read_joins": True}))
        self.process = subprocess.Popen([exe, "--port", str(port)], env=environment, stdout=subprocess.DEVNULL)
        for _ in range(100):
            time.sleep(0.05)
            try:
                return request(port, "/panel") and None
            except OSError:
                pass
        raise SystemExit("FAILED: the app did not open")

    def request(self, path, data=None):
        return request(self.port, path, None if data is None else json.dumps(data).encode())

    def cpu(self):
        """Processor seconds, counting the threads that already ended."""
        return time.clock_gettime(~self.process.pid << 3 | 2)

    def memory(self):
        """(private, resident) in MB."""
        lines = dict(l.split(":", 1) for l in Path(f"/proc/{self.process.pid}/status").read_text().splitlines())
        return tuple(int(lines[c].split()[0]) / 1024 for c in ("RssAnon", "VmRSS"))

    def threads(self):
        return len(os.listdir(f"/proc/{self.process.pid}/task"))

    def changes(self):
        """Times the system woke the app."""
        total = 0
        for state in Path(f"/proc/{self.process.pid}/task").glob("*/status"):
            try:
                total += sum(int(l.split()[1]) for l in state.read_text().splitlines() if "voluntary_ctxt" in l)
            except OSError:
                pass  # the thread has just ended
        return total

    def close(self):
        self.process.kill()
        self.process.wait()


def offload(f, *args):
    mine, own_entry = multiprocessing.Pipe()
    p = multiprocessing.Process(target=f, args=(*args, own_entry), daemon=True)
    p.start()
    return mine, p


def load(o):
    simulator, _ = offload(simulate, o.simulator, o.events, o.seconds)
    expected = simulator.recv()
    app = App(o.exe, o.port, o.simulator)
    failures = []

    def require(ok, what):
        print(("ok:  " if ok else "FAILED: ") + what, flush=True)
        if not ok:
            failures.append(what)

    try:
        print(f"just opened: {app.memory()[0]:.1f} MB private, {app.memory()[1]:.1f} MB resident, {app.threads()} threads")
        app.request("/raffle", {"word": "yo"})
        app.request("/poll", {"question": "¿?", "options": ["sí", "no"]})
        app.request("/connect", {})
        limit = time.time() + 10
        while not app.request("/panel")["connected"]:
            if time.time() > limit:
                raise SystemExit("FAILED: it did not connect")
            time.sleep(0.1)
        clients, _ = offload(look, o.port, ["panel", "overlays", "voice", "events"])
        time.sleep(1)
        simulator.send("ya")
        cpu, start, timings, pending, peak, threads, next_id = app.cpu(), time.time(), [], 0, 0, 0, 0
        while not simulator.poll():
            before = time.perf_counter()
            p = app.request("/panel?from=0")
            timings.append((time.perf_counter() - before) * 1000)
            private, resident = app.memory()
            pending, peak, threads = max(pending, p["pending"]), max(peak, private), max(threads, app.threads())
            if time.time() - start >= next_id:
                print(f"{next_id:4} s  {private:5.1f} MB private  {resident:5.1f} resident  {app.cpu() - cpu:5.2f} s of CPU  {p['pending']:3} queued  {p['stats']['messages']:6} messages", flush=True)
                next_id += 5
            time.sleep(0.1)
        took = simulator.recv()
        limit = time.time() + 20
        while time.time() < limit and app.request("/panel")["stats"]["likes"] < expected["likes"]:
            time.sleep(0.1)
        end, cpu = time.time(), (app.cpu() - cpu) * 10_000 / o.events
        timings.sort()
        p95 = timings[len(timings) * 95 // 100]
        print(f"{o.events} events in {took:.0f} s ({o.events / took:.0f} per second) from {expected['people']} people with likes or gifts")

        require(peak <= MAX_PRIVATE_MB, f"maximum private memory: {peak:.1f} MB (limit {MAX_PRIVATE_MB})")
        require(cpu <= MAX_CPU_10K, f"CPU per 10,000 events: {cpu:.3f} s (limit {MAX_CPU_10K})")
        require(p95 <= MAX_PANEL_P95_MS, f"the panel answers in {timings[len(timings) // 2]:.1f} ms; 95% in under {p95:.1f} ms (limit {MAX_PANEL_P95_MS}); the worst, {timings[-1]:.0f} ms")
        require(threads <= MAX_THREADS, f"threads: {threads} (limit {MAX_THREADS})")
        require(pending <= MAX_PENDING, f"messages waiting to be read, at most: {pending} (limit {MAX_PENDING})")
        p = app.request("/panel")
        for what in ["messages", "followers", "diamonds", "likes"]:
            require(p["stats"][what] == expected[what], f"{what}: {p['stats'][what]} of {expected[what]}")
        for module, top in [("gifters", expected["gifters"]), ("likes", expected["top_likes"])]:
            mine = [[f["nick"], f["value"]] for f in app.request(f"/state?m={module}")["data"]]
            require(mine == top, f"the top 5 in {module}" + ("" if mine == top else f": {mine} instead of {top}"))
        print(f"       raffle: {p['raffle']['participants']} entrants; poll: {[x['votes'] for x in p['poll']['options']]}")

        # Gifts go before the chat: reading a hundred is enough for all of them to have come out.
        limit = time.time() + 20
        while time.time() < limit and app.request("/panel")["pending"] > p["pending"] - 100:
            time.sleep(0.2)
        clients.send("ya")
        c = clients.recv()
        require(c["expensive"] == expected["expensive"], f"expensive gifts read: {c['expensive']} of {expected['expensive']} (of {c['spoken']} messages read)")
        print(f"       pages: {c['requests']} requests; /events: {c['events'] / 2 / o.events:.0%} of the events to each connected program")
        # Like streaks take 5 s to close, and here there are thousands at a time.
        time.sleep(max(0, end + 7 - time.time()))
        private, resident = app.memory()
        require(private <= MAX_CALM_MB, f"after the peak there are {private:.1f} MB private, {resident:.1f} MB resident (limit {MAX_CALM_MB})")
        for command in ["raffle-remove", "poll-remove", "reset"]:
            app.request("/" + command, {})
        time.sleep(2)
        private, resident = app.memory()
        require(private <= MAX_AFTER_RESET_MB, f"when another live starts there are {private:.1f} MB private, {resident:.1f} MB resident (limit {MAX_AFTER_RESET_MB})")
    finally:
        app.close()
    return failures


def rest(o):
    """From least to most: nothing, a quiet live (an event every 2 s), the panel and nine overlays."""
    simulator = multiprocessing.Process(target=calm, args=(o.simulator,), daemon=True)
    simulator.start()
    app = App(o.exe, o.port, o.simulator)
    try:
        def measure(what):
            time.sleep(4)
            cpu, changes, start = app.cpu(), app.changes(), time.time()
            time.sleep(o.seconds)
            passed = time.time() - start
            private, resident = app.memory()
            print(f"{what:28} {(app.changes() - changes) / passed:6.1f} wake-ups/s  {(app.cpu() - cpu) / passed * 100:6.3f} % CPU  {private:4.1f} MB private  {resident:4.1f} resident  {app.threads():2} threads", flush=True)

        measure("not connected")
        app.request("/connect", {})
        measure("quiet live")
        panel = offload(look, o.port, ["panel"])
        measure("+ panel open")
        overlays = offload(look, o.port, ["overlays"])
        measure("+ nine overlays")
        del panel, overlays  # they should still be open up to here
    finally:
        app.close()
    return []


def calm(port):
    sys.stdout = open(os.devnull, "w")
    tiktok.PACE = 0.5
    next(tiktok.connections)  # without the test outage
    tiktok.serve(port)


if __name__ == "__main__":
    a = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    a.add_argument("exe")
    a.add_argument("--resting", action="store_true")
    a.add_argument("--events", type=int, default=300_000)
    a.add_argument("--seconds", type=float, help="how long it lasts (30), or each measurement of --resting (15)")
    a.add_argument("--port", type=int, default=8860)
    a.add_argument("--simulator", type=int, default=9160)
    o = a.parse_args(ARGUMENTS)
    o.exe = str(Path(o.exe).resolve())
    o.seconds = o.seconds or (15 if o.resting else 30)
    failures = (rest if o.resting else load)(o)
    if failures:
        raise SystemExit(f"{len(failures)} failures.")
    print("All good.")

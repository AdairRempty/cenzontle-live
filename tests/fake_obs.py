#!/usr/bin/env python3
"""Imitates just enough of OBS (obs-websocket 5) to test the app without opening OBS.

  python3 tests/fake_obs.py [port] [password]

It behaves like the real OBS 30 in what matters: it reports the scene change when the transition ends, and if it is changed again mid-transition it only reports the last one; scenes go from bottom to top. Streams lose frames from 6 s on.
"""
import base64, hashlib, json, os, socket, struct, sys, threading, time

TRANSITION = 0.3
INTENT = {"Scene": 4, "Current": 4, "Stream": 64, "Record": 64, "Replay": 64, "Input": 8}


def summary(text):
    return base64.b64encode(hashlib.sha256(text.encode()).digest()).decode()


class Closed(Exception):
    pass


class Output:
    """The stream, the recording or the replay buffer."""

    def __init__(self, name):
        self.name, self.active, self.start = name, False, 0

    def ms(self):
        return int((time.time() - self.start) * 1000) if self.active else 0


class Obs:
    def __init__(self, port=4455, key=""):
        self.port, self.key, self.tally = port, key, False
        self.scenes = {  # scene or group: [source, number, visible, is a group (None: neither group nor scene)]
            "Juego": [["Captura", 1, True, None], ["Marcos", 2, True, True]],
            "Charla": [["Cámara", 1, True, None], ["Confeti", 2, False, None], ["Marcos", 3, True, True]],
            "Pausa": [["Vuelvo pronto", 1, True, None], ["Charla", 2, False, False]],
        }
        self.groups = {"Marcos": [["Susto", 1, False, None]]}
        self.current, self.warned = "Charla", "Charla"
        self.silent = {"Micrófono": False, "Audio del juego": False}
        self.outputs = {n: Output(n) for n in ("Stream", "Record", "ReplayBuffer")}
        self.requests, self.clients, self.slot = [], [], 0
        self.lock, self.server = threading.RLock(), None

    # ---- What a person in front of OBS would do ----
    def open(self):
        self.server = socket.create_server(("127.0.0.1", self.port))
        threading.Thread(target=self.accept, args=(self.server,), daemon=True).start()

    def close(self):
        s, self.server = self.server, None
        s.shutdown(socket.SHUT_RDWR)  # without this, the port stays taken by the waiting thread
        s.close()
        for c in list(self.clients):
            c[0].shutdown(socket.SHUT_RDWR)

    def change(self, scene):
        with self.lock:
            self.current, self.slot = scene, self.slot + 1
            threading.Timer(TRANSITION, self.transition_end, (self.slot,)).start()

    def transition_end(self, slot):
        with self.lock:
            if slot == self.slot and self.warned != self.current:
                self.warned = self.current
                self.notify("CurrentProgramSceneChanged", sceneName=self.current)

    def part(self, container, number):
        return next(p for p in (self.scenes | self.groups)[container] if p[1] == number)

    def is_seen(self, container, font):
        return next(p for p in (self.scenes | self.groups)[container] if p[0] == font)[2]

    # ---- Protocol ----
    def notify(self, kind, **data):
        intent = next(v for k, v in INTENT.items() if kind.startswith(k))
        for c, write, wants in list(self.clients):
            if wants & intent:
                self.send(c, write, {"op": 5, "d": {"eventType": kind, "eventIntent": intent, "eventData": data}})

    def output_status(self, s, step):
        name = {"Stream": "StreamStateChanged", "Record": "RecordStateChanged"}.get(s.name, "ReplayBufferStateChanged")
        self.notify(name, outputActive=step == "STARTED", outputState="OBS_WEBSOCKET_OUTPUT_" + step)

    def request(self, kind, d):
        """(code, response)"""
        items = lambda parts: [
            {"sourceName": p[0], "sceneItemId": p[1], "sceneItemEnabled": p[2], "isGroup": p[3], "inputKind": None if p[3] is not None else "x"} for p in parts
        ]
        if kind == "GetSceneList":
            return 100, {"currentProgramSceneName": self.current, "scenes": [{"sceneIndex": i, "sceneName": n} for i, n in enumerate(reversed(self.scenes))]}
        if kind == "GetCurrentProgramScene":
            return 100, {"currentProgramSceneName": self.current}
        if kind == "SetCurrentProgramScene":
            if d["sceneName"] not in self.scenes:
                return 600, None
            self.change(d["sceneName"])
            return 100, None
        if kind in ("GetSceneItemList", "GetGroupSceneItemList"):
            place = self.scenes if kind == "GetSceneItemList" else self.groups
            return (100, {"sceneItems": items(place[d["sceneName"]])}) if d["sceneName"] in place else (600, None)
        if kind == "SetSceneItemEnabled":
            self.part(d["sceneName"], d["sceneItemId"])[2] = d["sceneItemEnabled"]
            return 100, None
        if kind == "GetInputList":
            with_ = {"Cámara": 3, "Captura": 1, "Confeti": 3, "Susto": 1, "Vuelvo pronto": 1, "Micrófono": 2, "Audio del juego": 2}
            return 100, {"inputs": [{"inputName": n, "inputKind": "x", "inputKindCaps": c} for n, c in with_.items()]}
        if kind == "GetGroupList":
            return 100, {"groups": list(self.groups)}
        if kind in ("GetInputMute", "SetInputMute"):
            if d["inputName"] not in self.silent:
                return 600, None
            if kind == "SetInputMute":
                self.silent[d["inputName"]] = d["inputMuted"]
            return 100, {"inputMuted": self.silent[d["inputName"]]}
        if kind == "SaveReplayBuffer":
            if not self.outputs["ReplayBuffer"].active:
                return 501, None
            threading.Timer(0.2, self.notify, ("ReplayBufferSaved",), {"savedReplayPath": "C:\\Videos\\Replay 2026-01-01.mkv"}).start()
            return 100, None
        for name, s in self.outputs.items():
            if kind == f"Get{name}Status":
                total = s.ms() * 60 // 1000
                return 100, {"outputActive": s.active, "outputPaused": False, "outputReconnecting": False, "outputDuration": s.ms(), "outputTotalFrames": total, "outputSkippedFrames": max(0, total - 360) // 5}
            if kind in ("Start" + name, "Stop" + name):
                start = kind.startswith("Start")
                if s.active == start:
                    return (500 if start else 501), None
                s.active, s.start = start, time.time()
                for step in ("STARTING", "STARTED") if start else ("STOPPING", "STOPPED"):
                    self.output_status(s, step)
                return 100, None
        return 204, None

    def accept(self, server):
        while True:
            try:
                c, _ = server.accept()
            except OSError:
                return
            threading.Thread(target=self.thread, args=(c,), daemon=True).start()

    def thread(self, c):
        try:
            with c:
                self.handle(c)
        except (OSError, Closed, ValueError):
            pass
        self.clients[:] = [x for x in self.clients if x[0] is not c]

    def greet(self, c):
        """Turns the connection into a WebSocket."""
        d = b""
        while b"\r\n\r\n" not in d:
            t = c.recv(4096)
            if not t:
                return False
            d += t
        key = next(l.split(": ", 1)[1] for l in d.decode().split("\r\n") if l.lower().startswith("sec-websocket-key:"))
        acepta = base64.b64encode(hashlib.sha1((key + "258EAFA5-E914-47DA-95CA-C5AB0DC85B11").encode()).digest()).decode()
        c.sendall(f"HTTP/1.1 101 X\r\nUpgrade: websocket\r\nConnection: Upgrade\r\nSec-WebSocket-Accept: {acepta}\r\n\r\n".encode())
        return True

    def handle(self, c):
        if not self.greet(c):
            return
        write = threading.Lock()
        challenge, salt = (base64.b64encode(os.urandom(32)).decode() for _ in range(2))
        hello = {"obsWebSocketVersion": "5.5.2", "rpcVersion": 1}
        if self.key:
            hello["authentication"] = {"challenge": challenge, "salt": salt}
        self.send(c, write, {"op": 0, "d": hello})
        m = self.read(c, write)
        if m["op"] != 1:
            return self.dismiss(c, write, 4007)
        if self.key and m["d"].get("authentication") != summary(summary(self.key + salt) + challenge):
            return self.dismiss(c, write, 4009)
        self.send(c, write, {"op": 2, "d": {"negotiatedRpcVersion": 1}})
        self.clients.append((c, write, m["d"].get("eventSubscriptions", 2047)))
        while True:
            m = self.read(c, write)
            p = m["d"]
            with self.lock:
                self.requests.append(p["requestType"])
                code, r = self.request(p["requestType"], p.get("requestData", {}))
            if self.tally:
                print(p["requestType"], json.dumps(p.get("requestData", {}), ensure_ascii=False), code, flush=True)
            d = {"requestType": p["requestType"], "requestId": p["requestId"], "requestStatus": {"result": code == 100, "code": code}}
            self.send(c, write, {"op": 7, "d": d | ({"responseData": r} if r is not None else {})})

    def dismiss(self, c, write, code):
        with write:
            c.sendall(b"\x88\x02" + struct.pack(">H", code))
        time.sleep(0.2)

    def send(self, c, write, message, kind=0x81):
        d = message if isinstance(message, bytes) else json.dumps(message).encode()
        n = len(d)
        length = bytes([n]) if n < 126 else b"\x7e" + struct.pack(">H", n) if n < 65536 else b"\x7f" + struct.pack(">Q", n)
        try:
            with write:
                c.sendall(bytes([kind]) + length + d)
        except OSError:
            pass

    def read(self, c, write):
        def exact(n):
            d = b""
            while len(d) < n:
                t = c.recv(n - len(d))
                if not t:
                    raise Closed
                d += t
            return d

        while True:
            b = exact(2)
            n = b[1] & 0x7F
            if n > 125:
                n = struct.unpack(">H" if n == 126 else ">Q", exact(2 if n == 126 else 8))[0]
            m, d = exact(4), exact(n)
            d = bytes(x ^ m[i % 4] for i, x in enumerate(d))
            if b[0] & 15 == 8:
                raise Closed
            if b[0] & 15 == 9:
                self.send(c, write, d, 0x8A)
            elif b[0] & 15 == 1:
                return json.loads(d)


if __name__ == "__main__":
    o = Obs(int(sys.argv[1]) if len(sys.argv) > 1 else 4455, sys.argv[2] if len(sys.argv) > 2 else "")
    o.tally = True
    o.open()
    print(f"Fake OBS on 127.0.0.1:{o.port}", flush=True)
    threading.Event().wait()

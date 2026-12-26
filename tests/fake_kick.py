#!/usr/bin/env python3
"""Imitates just enough of Kick to test the app without Kick: the address of a channel and its chat, which goes through Pusher, on the
same port.

  python3 tests/fake_kick.py [port]
  TTS_TEST_KICK=127.0.0.1:9002 cenzontle-live

The channel `demo` is live, `apagado` is not (its chat works all the same) and any other does not exist. Its answers were taken from
the libraries named in `src/kick.rs`, not from Kick.
"""
import json, socket, struct, sys, threading, time
from fake_obs import Obs

KEY = "34bf7a0ff419a2a775b9"


class Kick(Obs):
    """It opens and speaks WebSocket like the pretend OBS; before that, it answers like a page."""

    def __init__(self, port=0, silence=120):
        super().__init__(port)
        self.rooms = {"demo": (7, True), "apagado": (8, False)}
        self.app, self.silence = KEY, silence  # change `app` to retire the key the app knows
        self.answers_pings = True
        self.refusal = None
        self.asked, self.heard = [], []  # what the client sent: (method, path, headers, body), and what it said in the chat
        self.count = 0

    # ---- What happens in Kick ----
    def start(self):
        self.open()
        self.port = self.server.getsockname()[1]
        return self.port

    def refuse(self, state=403, wait=None, body=b"<!DOCTYPE html><title>Just a moment...</title>"):
        """From now on, the address of the channel answers this. With 0, it works again."""
        self.refusal = (state, wait, body) if state else None

    def say(self, text, who="Ana_Luz", number=99, badges=(), room=7):
        self.count += 1
        sender = {"id": number, "username": who, "slug": who.lower().replace("_", "-")}
        sender["identity"] = {"color": "#FF0000", "badges": [{"type": b, "text": b.capitalize()} for b in badges]}
        message = {"id": f"m-{self.count}", "chatroom_id": room, "content": text, "type": "message", "created_at": "2026-01-01T00:00:00+00:00"}
        self.tell("App\\Events\\ChatMessageEvent", message | {"sender": sender}, room)

    def tell(self, event, data, room=7):
        for c, write, where in list(self.clients):
            if where == room:
                self.send(c, write, {"event": event, "channel": f"chatrooms.{room}.v2", "data": json.dumps(data)})

    def raw(self, data):
        for c, write, _ in list(self.clients):
            self.send(c, write, data)

    def drop(self, code=None):
        """Cuts every chat, saying goodbye with a number or without saying anything."""
        for c, write, _ in list(self.clients):
            if code:
                with write:
                    c.sendall(b"\x88\x02" + struct.pack(">H", code))
            c.shutdown(socket.SHUT_RDWR)

    # ---- Protocol ----
    def handle(self, c):
        head = b""
        while b"\r\n\r\n" not in head:
            t = c.recv(4096)
            if not t:
                return
            head += t
        first, *rest = head.split(b"\r\n\r\n", 1)[0].decode().split("\r\n")
        body = head.split(b"\r\n\r\n", 1)[1]
        headers = {k.lower(): v for k, v in (l.split(": ", 1) for l in rest)}
        while len(body) < int(headers.get("content-length", 0)):
            body += c.recv(4096)
        method, path, _ = first.split(" ")
        self.asked.append((method, path, headers, body.decode()))
        if self.tally:
            print(method, path, headers.get("user-agent"), body.decode(), flush=True)
        if headers.get("upgrade", "").lower() == "websocket":
            return self.chat(c, path, headers)
        state, wait, answer = self.page(method, path)
        extra = f"Retry-After: {wait}\r\n" if wait else ""
        c.sendall(f"HTTP/1.1 {state} X\r\nContent-Length: {len(answer)}\r\n{extra}Connection: close\r\n\r\n".encode() + answer)

    def page(self, method, path):
        if (method, path) == ("POST", "/api/v1/realtime/connection"):
            pusher = {"provider": "pusher", "credentials": {"app_key": self.app, "cluster": "us2"}}
            return 200, None, json.dumps({"data": {"connections": [pusher]}}).encode()
        if self.refusal:
            return self.refusal
        room = self.rooms.get(path.removeprefix("/api/v2/channels/"))
        if not room:
            return 404, None, b""
        number, live = room
        return 200, None, json.dumps({"id": 5, "user_id": 6, "chatroom": {"id": number}, "livestream": {"is_live": True} if live else None}).encode()

    def chat(self, c, path, headers):
        # `greet` reads the request by itself, so it is given back to it.
        super().greet(Again(c, f"X\r\nSec-WebSocket-Key: {headers['sec-websocket-key']}\r\n\r\n".encode()))
        write = threading.Lock()
        if path.split("?")[0] != f"/app/{self.app}":
            self.send(c, write, {"event": "pusher:error", "data": {"code": 4001, "message": "App key not in this cluster"}})
            return self.dismiss(c, write, 4001)
        self.send(c, write, {"event": "pusher:connection_established", "data": json.dumps({"socket_id": "1.2", "activity_timeout": self.silence})})
        while True:
            m = self.read(c, write)
            self.heard.append(m)
            if self.tally:
                print(json.dumps(m), flush=True)
            if m["event"] == "pusher:subscribe":
                name = m["data"]["channel"]
                self.clients.append((c, write, int(name.split(".")[1])))
                self.send(c, write, {"event": "pusher_internal:subscription_succeeded", "channel": name, "data": "{}"})
            elif m["event"] == "pusher:ping" and self.answers_pings:
                self.send(c, write, {"event": "pusher:pong", "data": "{}"})


class Again:
    """A connection whose first reading is already known."""

    def __init__(self, c, first):
        self.first, self.sendall = first, c.sendall

    def recv(self, _):
        return self.first


if __name__ == "__main__":
    k = Kick(int(sys.argv[1]) if len(sys.argv) > 1 else 9002)
    k.tally = True
    print(f"Pretend Kick on 127.0.0.1:{k.start()}", flush=True)
    while True:
        time.sleep(3)
        k.say("hola [emote:37226:KEKW] a todos", badges=["subscriber"])
        k.say("¡qué buen directo!", "Moderadora", 100, ["moderator"], room=8)

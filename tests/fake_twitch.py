#!/usr/bin/env python3
"""Imitates just enough of Twitch's chat (IRC inside a WebSocket) to test the app without Twitch.

  python3 tests/fake_twitch.py [port] [messages per second]
  TRY=twitch:rosa TTS_TEST_TWITCH=127.0.0.1:9002 cargo test --lib try_a_real_one -- --ignored --nocapture

Every channel exists except "nobody", which gets no answer, as in Twitch, and "closed", which is suspended.
"""
import base64, hashlib, itertools, socket, struct, sys, threading, time


class Twitch:
    def __init__(self, port=0):
        self.port = port
        self.received = []  # every line the client sent, in order
        self.agents = []  # the User-Agent of each visit
        self.refuse = 0  # with an HTTP code, nobody gets in
        self.deaf = False  # stays connected but no longer answers
        self.clients = {}  # connection: its channel
        self.lock, self.numbers = threading.Lock(), itertools.count(1)

    def start(self):
        self.server = socket.create_server(("127.0.0.1", self.port))
        self.port = self.server.getsockname()[1]
        threading.Thread(target=self.accept, daemon=True).start()
        return self.port

    # ---- What happens in the chat ----
    def say(self, text, nick="Ana", number=77, badges="", emotes="", **tags):
        """With `room="…"`, `source_room_id="…"` and the like, any other tag."""
        login = "".join(c for c in nick.lower() if c.isascii() and c.isalnum()) or f"user{number}"
        tags = {"badges": badges, "display-name": nick.replace(" ", "\\s"), "emotes": emotes, "id": next(self.numbers), "room-id": 1, "user-id": number} | {
            k.replace("_", "-"): v for k, v in tags.items()
        }
        self.each("@" + ";".join(f"{k}={v}" for k, v in tags.items()) + f" :{login}!{login}@{login}.tmi.twitch.tv PRIVMSG #{{channel}} :", text)

    def each(self, line, text=""):
        """A line for everybody, as it is: `{channel}` is where each one is."""
        for c, channel in list(self.clients.items()):
            self.send(c, line.replace("{channel}", channel) + text)

    def ping(self):
        self.each("PING :tmi.twitch.tv")

    def reconnect(self):
        self.each(":tmi.twitch.tv RECONNECT")

    def drop(self):
        for c in list(self.clients):
            c.shutdown(socket.SHUT_RDWR)

    # ---- Protocol ----
    def accept(self):
        while True:
            c, _ = self.server.accept()
            threading.Thread(target=self.thread, args=(c,), daemon=True).start()

    def thread(self, c):
        try:
            with c:
                if self.greet(c):
                    self.listen(c)
        except OSError:
            pass
        self.clients.pop(c, None)

    def greet(self, c):
        """Turns the connection into a WebSocket."""
        d = b""
        while b"\r\n\r\n" not in d:
            t = c.recv(4096)
            if not t:
                return False
            d += t
        headers = {k.lower(): v for k, v in (l.split(": ", 1) for l in d.decode().split("\r\n")[1:] if ": " in l)}
        self.agents.append(headers.get("user-agent"))
        if self.refuse:
            c.sendall(f"HTTP/1.1 {self.refuse} No\r\nContent-Length: 0\r\n\r\n".encode())
            return False
        key = base64.b64encode(hashlib.sha1((headers["sec-websocket-key"] + "258EAFA5-E914-47DA-95CA-C5AB0DC85B11").encode()).digest()).decode()
        c.sendall(f"HTTP/1.1 101 X\r\nUpgrade: websocket\r\nConnection: Upgrade\r\nSec-WebSocket-Accept: {key}\r\n\r\n".encode())
        return True

    def listen(self, c):
        nick = "*"
        while True:
            for line in self.read(c).splitlines():
                self.received.append(line)
                command, _, rest = line.partition(" ")
                if self.deaf:
                    continue
                if command == "CAP":
                    self.send(c, ":tmi.twitch.tv CAP * ACK " + rest.partition(" ")[2])
                elif command == "NICK":
                    nick = rest
                    ok = nick.startswith("justinfan") and nick[9:].isdigit()
                    welcome = f":tmi.twitch.tv 001 {nick} :Welcome, GLHF!\r\n:tmi.twitch.tv 376 {nick} :>"
                    self.send(c, welcome if ok else ":tmi.twitch.tv NOTICE * :Login unsuccessful")
                elif command == "PING":
                    self.send(c, f":tmi.twitch.tv PONG tmi.twitch.tv {rest}")
                elif command == "JOIN" and rest == "#closed":
                    self.send(c, "@msg-id=msg_channel_suspended :tmi.twitch.tv NOTICE #closed :This channel does not exist or has been suspended.")
                elif command == "JOIN" and rest != "#nobody":
                    me = f"{nick}.tmi.twitch.tv"
                    names = f":{me} 353 {nick} = {rest} :{nick}\r\n:{me} 366 {nick} {rest} :End of /NAMES list"
                    self.send(c, f":{nick}!{nick}@{me} JOIN {rest}\r\n{names}")
                    self.send(c, f"@emote-only=0;followers-only=-1;r9k=0;room-id=1;slow=0;subs-only=0 :tmi.twitch.tv ROOMSTATE {rest}")
                    self.clients[c] = rest[1:]

    def send(self, c, lines):
        d = lines.encode() + b"\r\n"
        n = len(d)
        length = bytes([n]) if n < 126 else b"\x7e" + struct.pack(">H", n) if n < 65536 else b"\x7f" + struct.pack(">Q", n)
        try:
            with self.lock:
                c.sendall(b"\x81" + length + d)
        except OSError:
            pass

    def read(self, c):
        def exact(n):
            d = b""
            while len(d) < n:
                t = c.recv(n - len(d))
                if not t:
                    raise OSError("closed")
                d += t
            return d

        while True:
            kind, n = exact(2)
            n &= 0x7F
            if n > 125:
                n = struct.unpack(">H" if n == 126 else ">Q", exact(2 if n == 126 else 8))[0]
            mask, d = exact(4), exact(n)
            if kind & 15 == 8:
                raise OSError("closed")
            if kind & 15 == 1:
                return bytes(x ^ mask[i % 4] for i, x in enumerate(d)).decode()


if __name__ == "__main__":
    t = Twitch(int(sys.argv[1]) if len(sys.argv) > 1 else 9002)
    print(f"Fake Twitch on 127.0.0.1:{t.start()}", flush=True)
    pace = float(sys.argv[2]) if len(sys.argv) > 2 else 1
    for i in itertools.count():
        t.say(f"message {i} Kappa", emotes=f"25:{len(f'message {i} ')}-{len(f'message {i} ') + 4}", badges="subscriber/3")
        time.sleep(1 / pace)

#!/usr/bin/env python3
"""Imitates just enough of TikTok LIVE to test the app without a real live.

  python3 tests/fake_tiktok.py [port] [messages per second] [demo] [robot]
  TTS_TEST_SERVER=127.0.0.1:9000 cenzontle-live prueba

The first socket is cut after 5 s to test reconnecting, in the middle of a gift streak and after a question and a new super fan. The user "apagado" is not live. The live of the user "short" ends after 5 s and then another one starts. With "demo" it is a quiet live, without cuts or odd texts: the one in the README screenshots. With "robot" it gives no cookie until someone opens its page in a browser.
"""
import base64, gzip, hashlib, itertools, json, socket, struct, sys, threading, time

PORT = int(sys.argv[1]) if len(sys.argv) > 1 else 9000
PACE = float(sys.argv[2]) if len(sys.argv) > 2 else 2
DEMO = "demo" in sys.argv[3:]
ROBOT = "robot" in sys.argv[3:]
ROOM = 7300000000000000001
connections = itertools.count(1)
short_ones = itertools.count()
visits = itertools.count()
stream = None  # tests/load.py sends its own


def varint(n):
    s = b""
    while n >= 0x80:
        s += bytes([n & 0x7F | 0x80])
        n >>= 7
    return s + bytes([n])


def pb(*fields):
    s = b""
    for n, v in fields:
        if isinstance(v, int):
            s += varint(n << 3) + varint(v)
        else:
            v = v.encode() if isinstance(v, str) else v
            s += varint(n << 3 | 2) + varint(len(v)) + v
    return s


def read_pb(d):
    i, fields = 0, {}

    def integer():
        nonlocal i
        n = k = 0
        while True:
            b = d[i]
            i += 1
            n |= (b & 0x7F) << k
            k += 7
            if b < 0x80:
                return n

    while i < len(d):
        key = integer()
        if key & 7 == 0:
            fields[key >> 3] = integer()
        else:
            n = integer()
            fields[key >> 3] = d[i : i + n]
            i += n
    return fields


def image(name):
    # Like TikTok: the same one at several addresses, and here the first does not work.
    signature = "x-expires=1&x-signature=" + "a%2Fb" * 20
    return pb(*[(1, f"{site}/{name}?{signature}") for site in ["http://p16-sign.tiktokcdn.com", "https://p16-sign.tiktokcdn.com", "https://p19-sign.tiktokcdn-us.com"]])


def badge(kind, level=""):
    return 64, pb((3, kind), (12, pb((5, level))))


def person(number, nick, *more, photo=None):
    return pb((22, pb((3, 1))), (1, number), (3, nick), (9, photo or image(f"{number}.webp")), (38, f"persona_{number}"), *more)


# Ana moderates, Beto is subscribed and Caro is in the fan club. Dani brings a photo from another site and Eli,
# a broken one.
def username(i):
    return [
        person(100, "Ana", (32, pb((2, 1))), badge(1)),
        person(101, "Beto 🔥", badge(4)),
        person(102, "𝓒𝓪𝓻𝓸", badge(10, "12"), badge(8, "3")),
        person(103, "<b>Dani</b>", photo=pb((1, "https://bad.example/x.webp"), (1, 'https://malo.example/"><img src=x>.tiktokcdn.com'))),
        pb((38, "persona_104"), (9, b"x" * 200), (64, b"\xff" * 30), (3, "Eli"), (1, 104)),
    ][i % 5]


def ratio(i):
    """What each person is to whoever is live; it comes in the chat and in gifts."""
    return [pb((4, 1), (5, 1)), pb((2, 1), (4, 1)), pb((3, 1)), pb((1, 1)), b"\xff\xff"][i % 5]


def message(i):
    # In turns, so that everyone talks and sends gifts.
    n = i // 10 if i % 10 in (0, 3) else i
    u, r = username(n), ratio(n)
    # A moderator's commands; if they are not enabled, they are just another message.
    command = {50: "!saltar", 150: "!bloquear @persona_104"}.get(i % 200)
    if command:
        return "WebcastChatMessage", pb((2, u), (3, command), (18, r))
    gift = pb((1, image("gift.png")), (11, 1), (12, [5, 5000, 99][i // 10 % 3]), (16, ["Rose", "Pegaso", "Regalo Nuevo"][i // 10 % 3]))
    number = [5655, 9427, 1][i // 10 % 3]
    count = [1, 21, 3][i // 10 % 3]
    return [
        ("WebcastChatMessage", pb((2, u), (3, f"hola número {i} jajajajaja!!!! 😂"), (18, r))),
        ("WebcastLikeMessage", pb((2, 15), (5, u))),
        ("WebcastGiftMessage", pb((2, number), (5, 2), (7, u), (9, 0), (15, gift), (32, r))),
        ("WebcastGiftMessage", pb((2, number), (5, count), (7, u), (9, 1), (15, gift), (32, r))),
        ("WebcastSocialMessage", pb((2, u), (4, 1))),
        ("WebcastMemberMessage", pb((2, u), (10, 1))),
        ("WebcastChatMessage", pb((2, u), (3, f"<img src=x onerror=alert(1)> {i}"), (18, r))),
        ("WebcastRoomUserSeqMessage", pb((3, 100 + i), (7, 1000 + i))),
        ("WebcastSubNotifyMessage", pb((2, u), (4, 2))),
        ("WebcastChatMessage", pb((2, u), (3, str(1 + i // 10 % 2)))),
    ][i % 10]


def demo_message(i):
    people = ["Valentina", "Mateo", "Sofi ✨", "Diego", "Camila", "Luis G."]
    said = ["¡hola a todos! 👋", "saludos desde Monterrey", "1", "qué buena música", "2", "¿qué juego toca hoy?", "1", "ya extrañaba los directos 💜", "yo", "1"]
    if "en" in sys.argv:
        said = ["hi everyone! 👋", "greetings from Austin", "1", "great music", "2", "what are we playing today?", "1", "I missed your lives 💜", "me", "1"]
    gifts = [("Rose", 1, 5), ("Finger Heart", 5, 3), ("Doughnut", 30, 2), ("Hand Hearts", 100, 1), ("Galaxy", 1000, 1)]
    who = i * 7 // 3 % len(people)
    u = person(200 + who, people[who], *[badge(10, str(3 + who))] * (who % 2))
    name, diamonds, count = gifts[i // 8 % len(gifts)]
    chat = ("WebcastChatMessage", pb((2, u), (3, said[i // 2 % len(said)])))
    return [
        ("WebcastRoomUserSeqMessage", pb((3, 1240 + i), (7, 5000))),
        chat,
        ("WebcastLikeMessage", pb((2, 40 + i % 60), (5, u))),
        ("WebcastGiftMessage", pb((5, count), (7, u), (9, 1), (15, pb((1, image(name + ".png")), (11, 1), (12, diamonds), (16, name))))),
        chat,
        ("WebcastSocialMessage", pb((2, u), (4, 1))),
        chat,
        chat,
    ][i % 8]


def before_the_cut():
    u = person(300, "Fer")
    streak = lambda count: pb((2, 5487), (5, count), (7, u), (9, 0), (11, 77), (15, pb((11, 1), (12, 7), (16, "Finger Heart"))))
    return [
        ("WebcastQuestionNewMessage", pb((2, pb((1, 1), (2, "una pregunta de la caja"), (5, u))))),
        ("WebcastBarrageMessage", pb((5, pb((1, "ttlive_superFan_commentNotif_becameSuperFan"))), (50, u))),
        ("WebcastGiftMessage", streak(2)),
        ("WebcastGiftMessage", streak(6)),
    ]


def send(c, data):
    n = len(data)
    c.sendall(b"\x82" + (bytes([n]) if n < 126 else b"\x7e" + struct.pack(">H", n)) + data)


def read_exact(c, n):
    d = b""
    while len(d) < n:
        t = c.recv(n - len(d))
        if not t:
            raise ConnectionError
        d += t
    return d


def listen(c):
    """Shows what the app sends: joining the room, heartbeats and acks."""
    try:
        while True:
            b = read_exact(c, 2)
            n = b[1] & 0x7F
            if n == 126:
                n = struct.unpack(">H", read_exact(c, 2))[0]
            m, d = read_exact(c, 4), read_exact(c, n)
            d = bytes(x ^ m[i % 4] for i, x in enumerate(d))
            if b[0] & 15 == 2:
                f = read_pb(d)
                room = read_pb(f[8]).get(1) if f[7] != b"ack" else f[8]
                room = min(room, ROOM) if isinstance(room, int) else room
                print("app:", f[7].decode(), f.get(2, ""), "ok" if room in (ROOM, b"ext") else f"MAL {room}", flush=True)
    except (OSError, ConnectionError):
        pass


def handle(c):
    d = b""
    while b"\r\n\r\n" not in d:
        t = c.recv(4096)
        if not t:
            return
        d += t
    lines = d.decode().split("\r\n")
    path = lines[0].split()[1]
    head = {k.lower(): v for k, v in (l.split(": ", 1) for l in lines[1:] if ": " in l)}

    def respond(body, extra=""):
        c.sendall(f"HTTP/1.1 200 OK\r\n{extra}Content-Length: {len(body)}\r\nConnection: close\r\n\r\n".encode() + body)

    if path.startswith("/api-live"):
        state = 4 if "uniqueId=apagado&" in path else 2
        room = ROOM + 1 + next(short_ones) if "uniqueId=short&" in path else ROOM
        respond(json.dumps({"statusCode": 0, "data": {"user": {"roomId": str(room), "status": state}}}).encode())
    elif path.endswith("/releases/latest"):  # GitHub, asked whether there is a newer version
        c.sendall(b"HTTP/1.1 302 X\r\nLocation: https://github.com" + path.replace("latest", "tag/v99.0.0").encode() + b"\r\nContent-Length: 0\r\n\r\n")
    elif path == "/" and ROBOT:
        respond(b"<title>Check</title><p>One moment...</p><script>setTimeout(() => document.cookie = 'ttwid=abc%7C1; path=/', 2000)</script>", "Content-Type: text/html\r\n")
    elif path == "/" and next(visits) == 0:
        respond(b"<script>robot?</script>")  # as TikTok does now and then: without the cookie
    elif path == "/":
        respond(b"", "Set-Cookie: otra=1\r\nSet-Cookie: ttwid=abc%7C1; Path=/\r\n")
    elif path.startswith("/webcast/im/"):
        assert head["cookie"] == "ttwid=abc%7C1" and f"room_id={ROOM // 10}" in path, (head, path)
        key = base64.b64encode(hashlib.sha1((head["sec-websocket-key"] + "258EAFA5-E914-47DA-95CA-C5AB0DC85B11").encode()).digest()).decode()
        c.sendall(f"HTTP/1.1 101 X\r\nUpgrade: websocket\r\nConnection: Upgrade\r\nSec-WebSocket-Accept: {key}\r\n\r\n".encode())
        threading.Thread(target=listen, args=(c,), daemon=True).start()
        if stream:
            return stream(c)
        short = f"room_id={ROOM + 1}&" in path
        first, start = not short and not DEMO and next(connections) == 1, time.time()
        for i in itertools.count():
            if first and time.time() - start > 5:
                for kind, body in before_the_cut():
                    send(c, pb((2, i + 1), (7, "msg"), (8, gzip.compress(pb((1, pb((1, kind), (2, body))))))))
                # Closing at once makes Windows throw away what the app has not read yet, and it could never tell.
                c.shutdown(socket.SHUT_WR)
                time.sleep(1)
                return
            kind, body = (demo_message if DEMO else message)(i)
            if short and time.time() - start > 5:
                kind, body = "WebcastControlMessage", pb((2, 3))
            ack = i % 10 == 0
            resp = pb((1, pb((1, kind), (2, body))), (5, "ext"), (9, int(ack)))
            send(c, pb((2, i + 1), (7, "msg"), (8, gzip.compress(resp))))
            time.sleep(1 / PACE)


def thread(c):
    try:
        with c:
            handle(c)
    except OSError:
        pass


def serve(port):
    s = socket.create_server(("127.0.0.1", port))
    print(f"Fake TikTok on 127.0.0.1:{port}", flush=True)
    while True:
        threading.Thread(target=thread, args=(s.accept()[0],), daemon=True).start()


if __name__ == "__main__":
    serve(PORT)

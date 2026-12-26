#!/usr/bin/env python3
"""Imitates just enough of YouTube's public pages and of its chat to test the reader without a real live.

  python3 tests/fake_youtube.py [port]
  TTS_TEST_YOUTUBE=127.0.0.1:9002 cenzontle-live

It is written from what other readers say of YouTube, not copied from real answers. Any channel is live and somebody says something
every few seconds, except the channels in NAMES, which are what their name says. From another test:

  youtube = YouTube(); port = youtube.start(); youtube.say("hello"); youtube.end(); youtube.refuse(429, 60)
"""
import gzip, itertools, json, sys, threading, time
from http.server import BaseHTTPRequestHandler, ThreadingHTTPServer
from urllib.parse import parse_qs, quote, unquote, urlsplit

VIDEO, KEY, VERSION = "liveLIVE-_1", "AIza-simulated_key", "2.20261201.01.00"
CHAT = "/youtubei/v1/live_chat/get_live_chat"
NAMES = ["offline", "scheduled", "nobody", "chatoff", "members", "robot", "consent", "sorry", "changed"]
CLOSED = {
    "robot": ("LOGIN_REQUIRED", "Sign in to confirm you’re not a bot"),
    "members": ("UNPLAYABLE", "Join this channel to get access to members-only content like this video, and other exclusive perks."),
}


def script(name, data):
    # As the real one, "<" never goes loose inside a script.
    return f"<script>{name} = {json.dumps(data, ensure_ascii=False).replace('<', chr(92) + 'u003c')};</script>"


class YouTube:
    """`timeout`: milliseconds it asks to wait. `menu`: whether the chat page offers to see all the messages. `requests`: what it was asked for."""

    def __init__(self, timeout=1000, menu=True, padding=1_000_000):
        self.timeout, self.menu, self.padding = timeout, menu, padding
        self.live, self.refused, self.broken, self.server = True, None, 0, None
        self.messages, self.requests, self.count = [], [], itertools.count(1)
        self.lock = threading.RLock()

    def start(self, port=0):
        self.server = ThreadingHTTPServer(("127.0.0.1", port), type("Request", (Request,), {"youtube": self}))
        self.server.daemon_threads = True
        threading.Thread(target=self.server.serve_forever, daemon=True).start()
        return self.server.server_port

    def stop(self):
        self.server.shutdown()
        self.server.server_close()

    def say(self, text, name="@ana", badges=(), paid=None, id=None, top=True):
        """`text`: with ":word:" for an emoji of the channel. `badges`: "OWNER", "MODERATOR", "VERIFIED" or "MEMBER". `top`: whether "Top chat" shows it."""
        runs = [
            {"emoji": {"emojiId": f"UCsimulated/{piece}", "shortcuts": [f":{piece}:"], "isCustomEmoji": True}} if i % 2 else {"text": piece}
            for i, piece in enumerate(text.split(":")) if piece
        ]
        member = {"customThumbnail": {"thumbnails": []}, "tooltip": "Member (2 months)"}
        badge = lambda b: member if b == "MEMBER" else {"icon": {"iconType": b}, "tooltip": b.title()}
        message = {
            "id": id or f"message-{next(self.count)}", "timestampUsec": str(time.time_ns() // 1000), "authorName": {"simpleText": name},
            "authorExternalChannelId": "UC" + name.encode().hex()[:22].ljust(22, "0"), "message": {"runs": runs},
            "authorBadges": [{"liveChatAuthorBadgeRenderer": badge(b)} for b in badges],
        }
        kind = "liveChatPaidMessageRenderer" if paid else "liveChatTextMessageRenderer"
        self.add({"addChatItemAction": {"item": {kind: message | ({"purchaseAmountText": {"simpleText": paid}} if paid else {})}}}, top)

    def add(self, action, top=True):
        """Any other thing that happens in the chat."""
        with self.lock:
            self.messages.append((top, action))

    def end(self):
        self.live = False

    def begin(self):
        self.live = True

    def refuse(self, state=429, seconds=None, body=""):
        """Turns everyone away from now on. With None, it stops."""
        self.refused = state and (state, seconds, body)

    def fail(self, times):
        """The next answers of the chat are a failure of the server."""
        self.broken = times

    def questions(self):
        return [r for r in self.requests if r["path"] == CHAT]

    # ---- What it shows ----

    def page(self, *scripts):
        # The real ones are huge, and full of things that look like what is looked for.
        noise = json.dumps({"isLive": False, "x": 'ytInitialData = {"contents":{}}', "padding": "x" * self.padding})
        settings = {"CLIENT_CANARY_STATE": "none", "EXPERIMENT_FLAGS": {"a": "}{"}, "INNERTUBE_API_KEY": KEY, "INNERTUBE_CLIENT_VERSION": VERSION}
        settings["INNERTUBE_CONTEXT"] = {"client": {"clientName": "WEB", "clientVersion": VERSION, "visitorData": "simulated"}}
        start = f"<script>var ytcfg={{set:function(){{}}}};ytcfg.set({json.dumps(settings)});window.ytcfg.set('A', 1);var noise = {noise};</script>"
        return f"<!DOCTYPE html><html><head><title>YouTube</title>{start}</head><body>{''.join(scripts)}</body></html>"

    def channel(self):
        data = {"metadata": {"channelMetadataRenderer": {"title": "x"}}}
        return self.page("<script>var ytInitialPlayerResponse = null;</script>", script("var ytInitialData", data))

    def watch(self, name=""):
        status, reason = CLOSED.get(name, ("OK", None))
        details = {"videoId": VIDEO, "title": 'var ytInitialPlayerResponse = {"playabilityStatus":{}};</script>', "isLiveContent": True}
        dates = {"isLiveNow": self.live and name != "scheduled", "startTimestamp": "2026-01-01T00:00:00+00:00"}
        if name == "scheduled":
            status, reason, details["isUpcoming"] = "LIVE_STREAM_OFFLINE", "This live event will begin in 2 hours.", True
        elif self.live:
            details["isLive"] = True
        else:
            dates["endTimestamp"] = "2026-01-01T01:00:00+00:00"
        player = {"playabilityStatus": {"status": status, "reason": reason}, "videoDetails": details}
        player["microformat"] = {"playerMicroformatRenderer": {"liveBroadcastDetails": dates}}
        return self.page(script("var ytInitialPlayerResponse", player), script("var ytInitialData", {"contents": {"twoColumnWatchNextResults": {}}}))

    def chat(self, off):
        if off or not self.live:
            text = "Chat is disabled for this live stream." if off else "Live chat replay is not available for this video."
            return self.page(script('window["ytInitialData"]', {"contents": {"messageRenderer": {"text": {"runs": [{"text": text}]}}}}))
        view = lambda title, token: {"title": title, "selected": title == "Top chat", "continuation": {"reloadContinuationData": {"continuation": token}}}
        views = [view("Top chat", "top:0"), view("Live chat", "all:0")]
        menu = {"liveChatHeaderRenderer": {"viewSelector": {"sortFilterSubMenuRenderer": {"subMenuItems": views}}}}
        now = len(self.messages)
        chat = {"continuations": [self.turn(f"top:{now}")], "actions": [a for top, a in self.messages if top]} | ({"header": menu} if self.menu else {})
        return self.page(script('window["ytInitialData"]', {"contents": {"liveChatRenderer": chat}}))

    def turn(self, token):
        return {"invalidationContinuationData": {"invalidationId": {"topic": "chat"}, "timeoutMs": self.timeout, "continuation": token}}

    def answer(self, question):
        """None if it is not asked properly."""
        client = question.get("context", {}).get("client", {})
        view, _, since = question.get("continuation", "").partition(":")
        if client.get("clientName") != "WEB" or client.get("clientVersion") != VERSION or view not in ("top", "all") or not since.isdigit():
            return None
        answer = {"responseContext": {"visitorData": "simulated"}}
        if self.live:
            with self.lock:
                actions = [a for top, a in self.messages[int(since) :] if top or view == "all"]
                chat = {"continuations": [self.turn(f"{view}:{len(self.messages)}")]} | ({"actions": actions} if actions else {})
            answer["continuationContents"] = {"liveChatContinuation": chat}
        return answer


class Request(BaseHTTPRequestHandler):
    protocol_version = "HTTP/1.1"
    youtube = None

    def log_message(self, *_):
        pass

    def respond(self, state, body="", **headers):
        body = body.encode()
        if body and "gzip" in self.headers.get("Accept-Encoding", ""):
            body, headers["Content-Encoding"] = gzip.compress(body, 1), "gzip"
        self.send_response(state)
        for k, v in headers.items():
            self.send_header(k.replace("_", "-"), str(v))
        # The real one gives cookies to everybody. Whoever brings them back is not anonymous.
        self.send_header("Set-Cookie", "VISITOR_INFO1_LIVE=simulated; Path=/")
        self.send_header("Content-Length", str(len(body)))
        self.end_headers()
        self.wfile.write(body)

    def turned_away(self, body=None):
        """Notes what is asked for, and answers if nobody is welcome."""
        url = urlsplit(self.path)
        noted = {"time": time.time(), "method": self.command, "path": unquote(url.path), "query": url.query, "headers": dict(self.headers), "body": body}
        self.youtube.requests.append(noted)
        if self.youtube.refused:
            state, seconds, page = self.youtube.refused
            self.respond(state, page, **({"Retry_After": seconds} if seconds is not None else {}))
        return bool(self.youtube.refused)

    def do_GET(self):
        if self.turned_away():
            return
        url, y = urlsplit(self.path), self.youtube
        asked = parse_qs(url.query).get("v", [""])[0]
        path = unquote(url.path)
        name = path.removesuffix("/live").rpartition("/")[2].lstrip("@").lower()
        if path == "/live_chat":
            # The video of "chatoff" ends in "off".
            return self.respond(200, y.chat(asked.endswith("off"))) if asked.startswith(VIDEO[:8]) else self.respond(200, "<html>")
        if path == "/watch":
            return self.respond(200, y.watch())
        if not path.endswith("/live") or name == "nobody":
            return self.respond(404, "<html>404 Not Found</html>")
        if name == "consent":
            return self.respond(302, Location="https://consent.youtube.com/m?continue=" + quote("https://www.youtube.com" + path))
        if name == "sorry":
            return self.respond(302, Location="https://www.google.com/sorry/index?continue=x")
        if name == "changed":
            return self.respond(200, "<!DOCTYPE html><html>Something new</html>")
        if path.startswith("/user/"):
            return self.respond(301, Location=f"https://www.youtube.com/@{quote(name)}/live?hl=en")
        if name == "offline" or not y.live:
            return self.respond(200, y.channel())
        page = y.watch(name)
        self.respond(200, page.replace(VIDEO, VIDEO[:8] + "off") if name == "chatoff" else page)

    def do_POST(self):
        body = self.rfile.read(int(self.headers.get("Content-Length", 0))).decode()
        if self.turned_away(body):
            return
        if urlsplit(self.path).path != CHAT:
            return self.respond(404)
        if self.youtube.broken:
            self.youtube.broken -= 1
            return self.respond(503)
        try:
            answer = self.youtube.answer(json.loads(body))
        except ValueError:
            answer = None
        self.respond(200, json.dumps(answer)) if answer else self.respond(400, json.dumps({"error": {"code": 400, "status": "INVALID_ARGUMENT"}}))


if __name__ == "__main__":
    port = int(sys.argv[1]) if len(sys.argv) > 1 else 9002
    youtube = YouTube(timeout=2000)
    youtube.say("this was said before you arrived")
    youtube.start(port)
    print(f"YouTube simulated in 127.0.0.1:{port}. Any channel is live, except {', '.join(NAMES)}.", flush=True)
    says = [("Hola a todos", "@ana", ()), ("Welcome! 👋", "@the_host", ["OWNER"])]
    says += [("No spam, please", "@mod", ["MODERATOR"]), (":heart: great live", "@fan", ["MEMBER"])]
    for text, name, badges in itertools.cycle(says):
        time.sleep(3)
        youtube.say(text, name, badges)

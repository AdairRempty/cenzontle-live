#!/usr/bin/env python3
"""Imitates just enough of Streamer.bot (its WebSocket server) to test the app without opening it.

  python3 tests/fake_streamerbot.py [port] [password]

It prints each action it is asked to run, with its arguments. Its answers were taken from the official client,
@streamerbot/client, not from a real Streamer.bot.
"""
import base64, json, os, sys, threading, time
from fake_obs import Obs, summary


class StreamerBot(Obs):
    """It opens, closes and speaks WebSocket like the pretend OBS; what is said is different."""

    ACTIONS = ["Rain of hearts", "Alarm", "Thank you"]

    def __init__(self, port=8080, key=""):
        super().__init__(port, key)
        self.done = []  # (action, arguments)

    def handle(self, c):
        if not self.greet(c):
            return
        write = threading.Lock()
        challenge, salt = (base64.b64encode(os.urandom(32)).decode() for _ in range(2))
        hello = {"timestamp": "2026-01-01T00:00:00", "session": "x", "request": "Hello", "info": {"name": "Streamer.bot", "version": "1.0.0"}}
        if self.key:
            hello["authentication"] = {"challenge": challenge, "salt": salt}
        self.send(c, write, hello)
        self.clients.append((c, write, 0))
        allowed = not self.key
        while True:
            q = self.read(c, write)
            if q["request"] == "Authenticate":
                allowed = q["authentication"] == summary(summary(self.key + salt) + challenge)
                r = {} if allowed else "Invalid authentication"
            elif not allowed:
                r = "Authentication required"
            else:
                r = self.answer(q)
            self.send(c, write, {"id": q["id"], **({"status": "error", "error": r} if isinstance(r, str) else {"status": "ok", **r})})

    def answer(self, q):
        if q["request"] == "GetActions":
            return {"count": len(self.ACTIONS), "actions": [{"id": str(i), "name": n, "group": "", "enabled": True} for i, n in enumerate(self.ACTIONS)]}
        if q["request"] != "DoAction":
            return "Unknown request"
        if q["action"]["name"] not in self.ACTIONS:
            return "Action not found"
        self.done.append((q["action"]["name"], q["args"]))
        if self.tally:
            print(q["action"]["name"], json.dumps(q["args"], ensure_ascii=False), flush=True)
        return {}


if __name__ == "__main__":
    s = StreamerBot(int(sys.argv[1]) if len(sys.argv) > 1 else 8080, sys.argv[2] if len(sys.argv) > 2 else "")
    s.tally = True
    s.open()
    print(f"Pretend Streamer.bot on port {s.port}", flush=True)
    while True:
        time.sleep(3600)

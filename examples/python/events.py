#!/usr/bin/env python3
"""Shows what happens in the live and, if someone types !dice, says out loud what they rolled.

  python3 events.py [address]        without an address: http://127.0.0.1:8765

If the app has a password, put it in the TTS_PASSWORD variable. There is nothing to install.
"""
import json, os, random, sys, time
from urllib.error import HTTPError
from urllib.request import Request, urlopen

APP = sys.argv[1].rstrip("/") if len(sys.argv) > 1 else "http://127.0.0.1:8765"
HEADERS = {"X-Panel": "1"}
if os.environ.get("TTS_PASSWORD"):
    HEADERS["X-Password"] = os.environ["TTS_PASSWORD"].encode()  # otherwise, letters that don't fit in latin-1 fail


def events():
    """Each event as it arrives. If it is cut, it reconnects and also receives what was missed."""
    seen = {}
    while True:
        try:
            # The app writes something every 20 s at most: 60 s of silence means it was cut.
            with urlopen(Request(APP + "/events", headers=HEADERS | seen), timeout=60) as r:
                for line in r:
                    field, _, value = line.decode().strip().partition(": ")
                    if field == "id":
                        seen = {"Last-Event-ID": value}
                    elif field == "data":
                        yield json.loads(value)
        except HTTPError as e:
            sys.exit(f"The app answered {e.code}: {e.read().decode()}")
        except OSError:
            pass
        print("Not connected to the app. Trying again…", file=sys.stderr)
        time.sleep(2)


def run_command(path, **data):
    with urlopen(Request(APP + path, json.dumps(data).encode(), HEADERS), timeout=10) as r:
        return json.load(r)


sys.stdout.reconfigure(errors="replace")  # some Windows consoles can't write emojis
try:
    for e in events():
        if e["kind"] == "connection":
            print(f"@{e['host']} is live" if e["live"] else "Waiting for the live…", flush=True)
        elif e["kind"] == "viewers":
            print(e["count"], "people watching", flush=True)
        elif "text" in e and not e.get("blocked"):
            print(e["text"], flush=True)
        if e["kind"] == "chat" and e["message"].strip().lower() == "!dice" and not e["blocked"]:
            run_command("/say", text=f"{e['nick']} rolled a {random.randint(1, 6)}")
except KeyboardInterrupt:
    pass

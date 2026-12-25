// Adds up each person's diamonds and shows the top 3 with every gift.
//
//   node events.mjs [address]        without an address: http://127.0.0.1:8765
//
// If the app has a password, put it in the TTS_PASSWORD variable. Node 18 or newer, nothing to install.
import { setTimeout as sleep } from "node:timers/promises";

const APP = (process.argv[2] ?? "http://127.0.0.1:8765").replace(/\/$/, "");
const headers = {};
// fetch only accepts latin-1: this way a password with any letter arrives whole.
if (process.env.TTS_PASSWORD) headers["X-Password"] = Buffer.from(process.env.TTS_PASSWORD).toString("latin1");

/** Every event as it arrives. If it is cut, it reconnects and also gets what it missed. */
async function* events() {
  for (;;) {
    const cut = new AbortController();
    let watchdog;
    // The app writes something every 20 s at most: 60 s of silence means it was cut.
    const alive = () => { clearTimeout(watchdog); watchdog = setTimeout(() => cut.abort(), 60_000); };
    try {
      alive();
      const r = await fetch(APP + "/events", { headers, signal: cut.signal });
      if (!r.ok) {
        console.error(`The app answered ${r.status}: ${await r.text()}`);
        process.exit(1);
      }
      let rest = "";
      for await (const chunk of r.body.pipeThrough(new TextDecoderStream())) {
        alive();
        const lines = (rest + chunk).split("\n");
        rest = lines.pop();
        for (const l of lines) {
          if (l.startsWith("id: ")) headers["Last-Event-ID"] = l.slice(4);
          if (l.startsWith("data: ")) yield JSON.parse(l.slice(6));
        }
      }
    } catch {
      // The app was closed or there is no network.
    } finally {
      clearTimeout(watchdog);
    }
    console.error("No connection to the app. Trying again…");
    await sleep(2000);
  }
}

const people = new Map();
for await (const e of events()) {
  if (e.kind === "connection") console.log(e.live ? `@${e.host} is live` : "Waiting for the live…");
  if (e.kind !== "gift" || e.blocked) continue;
  // The nick can change; the id can't.
  const p = people.get(e.id) ?? { total: 0 };
  people.set(e.id, { nick: e.nick, total: p.total + e.diamonds });
  const top = [...people.values()].sort((a, b) => b.total - a.total).slice(0, 3);
  console.log(`${e.nick}: ${e.gift_text} (${e.diamonds} 💎)   Top: ${top.map(x => `${x.nick} ${x.total}`).join(", ")}`);
}

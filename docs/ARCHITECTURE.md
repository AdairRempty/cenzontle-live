# Architecture

[Español](es/ARQUITECTURA.md)

It follows the [arc42](https://arc42.org) sections that add something here, with [C4](https://c4model.com)
diagrams.

## 1. Goals and requirements

### What it has to do

| Requirement | Where it is met | What checks it |
|---|---|---|
| Follow a live knowing only the username, wait for it to start and come back after a cut | `connection.rs`, `tiktok.rs` | `cargo test`, `smoke.py` |
| Read aloud what the streamer chooses, to whom and with which voice | `people.rs`, `queue.rs`, `voice.rs` | `cargo test`, `smoke.py` |
| Hide and skip what is not wanted, on screen too | `moderation.rs`, `people.rs` | `cargo test` |
| Twenty-eight overlays that any program accepts by link | `web/overlay.html`, `State::public` | `pages.js` |
| Rules: something happens, something is done | `state.rs`, `actions.rs`, `game.rs`, `obs.rs` | `cargo test`, `obs.py` |
| Games and points | `games.rs`, `quiz.rs`, `ranking.rs`, `points.rs` | `cargo test`, `pages.js` |
| Song requests, as a list or with Spotify | `songs.rs`, `spotify.rs` | `songs.py` |
| An API for other programs | `server.rs`, `openapi.yaml` | `smoke.py`: every path in the file has to exist |
| Try everything without a live | `State::simulate` | `cargo test` |
| Every menu, help page and message in English and Spanish | `languages.rs`, `web/languages/` | `cargo test`, `pages.js` |

### How well, in order

| Priority | Quality | What it means here |
|---|---|---|
| 1 | Efficiency | Under 10 MB of RAM with a busy live and practically no CPU when nothing happens |
| 2 | Independence | One file. No account, no server of ours, no signing service |
| 3 | Ease of use | Type a username and press a button. Accessible with the keyboard and a screen reader |
| 4 | Portability | Windows, Linux (x64 and ARM), Android and a container, from the same code |
| 5 | Security | The chat is written by strangers, and the panel may be on the internet |

## 2. Constraints

- TikTok offers no official way to read a live. The protocol is the one its web page uses, and it may change.
- Nor do Twitch, YouTube or Kick offer a documented way to read a chat without an account. Each one is read as its page does for a visitor.
- TikTok LIVE Studio only accepts overlays by link: that is why they are web pages.
- The voices keep their own licences: they are downloaded, not included.

## 3. Context

```mermaid
flowchart LR
  streamer([Streamer]) -->|panel in the browser or phone| app[Cenzontle Live]
  viewers([Viewers]) -->|chat and gifts| tiktok[TikTok LIVE]
  tiktok -->|WebSocket| app
  viewers -->|chat| others[Twitch / YouTube / Kick]
  others -->|WebSocket, HTTP| app
  app -->|overlays by link| studio[LIVE Studio / OBS]
  app -->|scenes, clips| obs[OBS WebSocket]
  app -->|hotkeys| vts[VTube Studio]
  app -->|commands| mc[Minecraft RCON]
  app -->|actions| bot[Streamer.bot]
  app -->|queue, now playing| spotify[Spotify Web API]
  app -->|voices, when asked; newer version, at start| hub[GitHub / Hugging Face]
  app <-->|events, commands, webhooks| other[Other programs]
```

Only where you go live is needed. The rest is contacted only if the streamer sets it up, except GitHub, once at the start, for the newer version.

## 4. Strategy

One process with threads and blocking I/O. A thread that waits costs a few KB and no CPU, and there are few: an
asynchronous engine would weigh more than it saves. The app draws nothing: the panel is a page it serves
itself, so a browser does the drawing, and overlays, phone view and panel share the code.

Windows is where most people are, and there it does have an icon by the clock. Its panel opens as a window of the Edge or
Chrome that is already installed, with a profile of its own. Closing it ends those processes and gives their memory back.

## 5. Building blocks

```mermaid
flowchart TB
  subgraph process [cenzontle-live process]
    conn[connection, network, tiktok, protobuf<br>follow the live] --> state[state<br>everything that is live]
    state --> queue[queue<br>what to read and when]
    queue --> voice[voice, neural, audio]
    state --> actions[actions, game, obs<br>other programs]
    songs[songs, spotify] <--> state
    server[server, access, web/<br>panel, overlays, API] <--> state
    server --> visit[visit<br>TikTok's own page]
    visit -->|ttwid cookie| conn
  end
  voice --> engine[[voice engine<br>separate process]]
  visit --> page[[WebView2 or browser<br>separate process]]
```

| Files | Task |
|---|---|
| `tiktok.rs`, `protobuf.rs` | Protocol of the live. No signing server: only the anonymous `ttwid` cookie |
| `network.rs`, `connection.rs` | Blocking HTTP and WebSocket, heartbeats and reconnection |
| `platforms.rs`, `twitch.rs`, `youtube.rs`, `kick.rs` | The chats of the others, each in its file and in its own thread, which only exists while its account is on. They all give the same events as TikTok, with where they are from |
| `visit.rs` | Shows TikTok's own page when it wants to check that a person is there. On Android, `Panel.java` |
| `people.rs`, `moderation.rs` | Who is read, who is blocked, blocked words, moderators' commands |
| `notices.rs`, `gifts.rs`, `text.rs`, `phonetics.rs`, `languages.rs` | What is said, and how, in each language |
| `queue.rs`, `voice.rs`, `neural.rs`, `audio.rs`, `downloads.rs` | In which order, with which voice, and its files |
| `state.rs`, `ranking.rs`, `games.rs`, `quiz.rs`, `race.rs`, `credits.rs`, `battle.rs`, `effects.rs`, `points.rs`, `counters.rs` | Rankings, goals, rules, timer, giveaway, poll, wheel, duel, auction, chat games, marble race, credits, battles, effects, points and counters |
| `actions.rs`, `game.rs`, `obs.rs`, `streamerbot.rs` | VTube Studio, webhooks, keys, Minecraft, OBS and Streamer.bot |
| `songs.rs`, `spotify.rs` | Songs the audience requests |
| `backup.rs`, `updates.rs` | The copy of the settings, without webhook addresses, also to share (its sounds and images are packed by the panel, in `web/copies.js`), and the newer versions: the notice, and putting one in place if its signature is good |
| `shutdown.rs` | Linux: saves when told to end (`SIGTERM`, `SIGINT`) |
| `server.rs`, `access.rs`, `web/` | Panel, phone view, overlays, API and password |
| `remote.rs`, `qr.rs` | The remote control: a second port for the home network, only while it is on, with its code and its drawing. On Android, looking for the computer |
| `window.rs`, `hotkeys.rs` | Windows only: the icon by the clock, the panel's window and the keyboard shortcuts |
| `config.rs`, `profiles.rs`, `lib.rs`, `main.rs`, `android.rs`, `paths.rs`, `memory.rs` | Settings, start-up, a single copy at a time and what differs in each system |
| `gifts_es.tsv`, `voices.tsv`, `licenses.tsv` | Data: names of gifts in Spanish, the voices that can be downloaded and what each one allows |
| `android/` | The app's screen, the service that keeps it alive and the phone's voice, in Java, without Gradle |
| `windows/` | The package for the Microsoft Store |

## 6. At run time

**A gift arrives.**

```mermaid
sequenceDiagram
  participant T as TikTok
  participant C as connection
  participant S as state
  participant Q as queue
  participant P as pages
  T->>C: gift, one of a streak
  C->>S: event
  S->>S: waits for the streak to end
  S->>S: blocked? points, rankings, goals, games
  S->>S: the most specific rule that matches
  S->>Q: phrase and sound
  S-->>P: wakes whoever was waiting
  Q->>Q: opens the voice engine if it was closed
```

**TikTok wants to see a person.** To enter a live, TikTok asks for `ttwid`, the cookie it gives to every anonymous visitor.
It is kept in the settings folder and used every time, because asking for a new one on each connection makes TikTok
suspect. If two connections in a row bring nothing, it is thrown away.

```mermaid
sequenceDiagram
  participant P as panel
  participant C as connection
  participant V as visit
  participant T as TikTok
  C->>T: asks for its page
  T-->>C: a check, without the cookie
  C-->>P: robot: true. It keeps trying, at most a minute apart
  P->>V: POST /visit-tiktok
  V->>T: real page, in a window with a temporary profile
  Note over V,T: if TikTok asks for something, the person does it
  T-->>V: ttwid
  V->>V: closes and deletes the profile
  V->>C: ttwid
  C->>T: connects
```

On Windows the window is WebView2, in a child process (`--visit-child`): when it ends, its memory comes back, and if the app
ends, it ends too. On Linux it is an installed Chrome, Chromium, Edge or Brave, asked for its cookies through a
pipe that only the app has (`--remote-debugging-pipe`). On Android it is a WebView on top of the panel. Nobody
signs in, and only that cookie is read. A server has no screen, so it only keeps trying.

**The pages** do not ask every second. They ask “anything after version N?” and the answer waits until there is
(long polling). `/events` keeps the connection open, and groups what happens within 10 ms.
The overlays open in the same program share a worker (`web/together.js`) that asks once for all of them and wakes each one
only when what it shows has changed. Without that worker, or if it ends, each one asks on its own. Those that go with the
voice always do: they cannot wait for the rest.

**The overlay waits for the app.** Streaming programs often open before the app, and ask for the link only once. So the page of an overlay
and its scripts are the only thing the app lets them keep (`Cache-Control: max-age`): from their own copy, the page opens without the app and
asks until it answers. Each answer brings `edition`, a hash of those files. If it is not the one of the page, it loads itself again, so an
update never leaves an old one behind. The panel, the settings and everything else go with `no-store`.

**The scene** is several overlays in one page, `/overlay?m=scene`, each in a frame of its own. Only that page asks, for all
of them at once: a browser keeps at most six requests open to the same place, counting all its pages, and a seventh would
wait. The app compares what they would see every 700 ms and answers when something is different.

**Sleep.** In the scene, an overlay with nothing to show has no frame: a giveaway that is not open, or the alerts when there
are none. After a minute like that its frame is removed, with all its memory. It wakes up when its data changes, and starts from
the last thing it saw, so nothing is lost or repeated. Emptying a canvas or loading the page again was tried too: the browser
kept the memory.

**The voice engine** is another process, closed after 45 seconds of silence: it is the only sure way for its RAM to go
back to the system. At most two are open, so that two voices taking turns do not start one with every message.

**A single copy.** Two copies with the same settings would overwrite each other's and read everything twice. The file
`open` stays locked while the app runs, and `open-port` says where. Opening it again shows the panel of the first one.

**Threads.** One for the live, one for the voice, one that serves pages and spreads events, one for things due at a
given time and one for actions in other programs. OBS and Spotify have theirs only while they are used. Short-lived
threads take the requests that may be slow.

**Locks.** `State.inner`, then `Songs.inner`, always in that order. Nothing that waits for the network or the disk is
done while holding them.

## 7. Deployment

| Where | How | Differences |
|---|---|---|
| Windows, Linux | One program | Sounds by itself |
| Microsoft Store | The same Windows program in an MSIX package, which the Store signs | `cenzontle-live` works from any console |
| Android | APK: a WebView over the same Rust code as a library | The phone's voice; a service keeps it alive with the screen off |
| Server | `--server`, or the container behind Caddy | Password required. The voice plays on the phone or browser. No programs of the computer |

| Folder | Windows | Linux |
|---|---|---|
| Settings | `%APPDATA%\cenzontle-live` | `$XDG_CONFIG_HOME` or `~/.config`, `/cenzontle-live` |
| Voices | `%LOCALAPPDATA%\cenzontle-live`. If the user's name has accents, `%ProgramData%\cenzontle-live`: the engine does not open those paths | `$XDG_DATA_HOME` or `~/.local/share`, `/cenzontle-live` |
| Programs and windows | `%LOCALAPPDATA%\cenzontle-live` | The same as the voices |

On Android everything is in the app's private folder, and in the container, in `/data`.

| In the settings folder | |
|---|---|
| `config.json` | Everything chosen in the panel. If part of it is not understood, that part takes its factory values, a copy stays in `config.json.damaged` and the panel says so |
| `history.jsonl`, `session.json` | Past lives, and the current one in case it is cut short |
| `live.json` | Figures and games of the current live, to go on if the app is opened again. Written once a minute and on closing |
| `points.json` | Points: number, nick, total and @username of each person, and whether following already gave them theirs |
| `files/`, `languages/` | Uploaded sounds and images, and languages added by hand |
| `secret` | With a password or the remote control: from it come the overlays' key and the sessions |
| `remote-code` | The code of the remote control. While it exists, the app opens with it on |
| `ttwid` | TikTok's visitor cookie |
| `obs.password`, `minecraft.password`, `streamerbot.password`, `spotify.json`, `vtube-studio.token` | Permissions of other programs, each apart, out of the backup |
| `open`, `open-port` | The copy that is open |

| In the other two | |
|---|---|
| `voices/` | One folder for each voice, and the pronunciation rules |
| `engine/` | The voice engine, by version |
| `window/` (Windows) | Profile of the panel's window |
| `visit/` | Profile of TikTok's window. It exists only while it is open |

## 8. Ideas that cross everything

- **Limits.** Whatever the audience can make grow has a maximum. When reading everything is impossible, what cost
  money goes first.
- **Text from people** is never HTML, never a path and never a command.
- **Languages.** English is the base and the key of each text. A language is one JSON file. The language of the menus
  and that of the live are separate.
- **Settings** are one JSON file in which everything is optional: what is missing or not understood takes its factory
  value, so older files keep working.

## 9. Quality, measured

| What | Limit in the tests | Measured on Linux x64 |
|---|---|---|
| Private RAM at the peak of 10,000 events per second | 20 MB | 16.5 MB |
| Private RAM after it: 300,000 events from 200,000 people | 9 MB | 8.5 MB |
| When another live starts | 4 MB | 3.8 MB |
| CPU for every 10,000 events | 0.5 s | 0.47 s |
| At rest, without a live | | 1 MB private, 8 resident, 0 wake-ups per second |
| Size of the program | | 5.3 MB, 1.3 of them the pictures of the help |

A natural voice adds 100 to 190 MB in its own process, only while it speaks.

## 10. Risks and debts

| Risk | What is done |
|---|---|
| TikTok changes its protocol | It is all in two files, with tests on real bytes. The app says so and keeps trying |
| TikTok asks for a check that a person has to do | Its own page is shown to the person. It does not always work, and TikTok's rules might not allow it. On a server there is no screen |
| Twitch, YouTube or Kick change their pages, or do not allow reading them this way | One file each, apart from the rest. The app says who it is, sends no cookies and does not get around their checks: if they say no, it tells the person and waits |
| TikTok limits servers in data centres | Not checked with each provider: do a test live first |
| Windows warns about an unknown publisher | It is not signed. Explained in the manual and in the notes of each version. The package for the Microsoft Store is signed by the Store |
| Automatic tests only use imitations | TikTok, Twitch, YouTube, Kick, OBS, Streamer.bot and Spotify are imitated in `tests/`. The chats were also compared with real ones, but LIVE Studio, VTube Studio, Minecraft, Streamer.bot and a physical phone can only be checked by hand |

# API

[Español](es/API.md) · [OpenAPI](openapi.yaml)

To make a game, a bot or a button out of what happens in your live. With the app open:

```
curl -N http://127.0.0.1:8765/events
```

Each thing that happens arrives at once, on one line:

```
data: {"count":1,"diamonds":5,"gift":"Rose","host":"test","id":"100","kind":"gift","nick":"Ana", …}
```

And to make the app do something (on Windows, [with PowerShell](#commands)):

```
curl -X POST -H "X-Panel: 1" -d '{"text":"Hello everyone"}' http://127.0.0.1:8765/say
```

There are examples that work as they are in [`examples/`](../examples): [Python](../examples/python/events.py),
[Node](../examples/node/events.mjs) and [a game in a web page](../examples/web/game.html).

## Who can come in

| How you opened the app | From the same computer | From another one |
|---|---|---|
| As usual | Everything, no password | Nothing |
| With `--lan` | Everything, no password | Only reading, using the IP |
| With **Settings** › **Remote control** | Everything, no password | On its own port (8766), everything with its code instead of the password. It has no reading key |
| With `--password` or `--server` | With the password or the reading key | With the password or the reading key |

- **Password:** in the `X-Password` header. Allows everything.
- **Reading key:** at the end of the address, `/events?k=…`. Only allows reading. It is what comes after `k=` in
  the overlay links the panel gives. It does not change even if you change the password.

Every `POST` also carries the header `X-Panel: 1`: it stops someone else's web page from sending commands.

## Events

`GET /events` never ends: it is
[server-sent events](https://developer.mozilla.org/docs/Web/API/Server-sent_events), and in a browser
`new EventSource(…)` is enough. A piece of it:

```
retry: 2000

id: 1
data: {"host":"test","kind":"connection","live":true}

id: 2
data: {"blocked":false,"host":"test","id":"100","kind":"chat","message":"hi!","nick":"Ana","photo":"https://…","roles":{"club":0,"follow":true,"gifter":false,"host":false,"moderator":true,"subscriber":false},"text":"Ana: hi!","username":"ana_1"}

id: 4
data: {"blocked":false,"count":3,"diamonds":15,"gift":"Rose","gift_id":5655,"gift_image":"https://…","gift_text":"3 Roses","host":"test","id":"100","kind":"gift","nick":"Ana","photo":"https://…","roles":{…},"text":"Ana sent 3 Roses!","username":"ana_1"}
```

| `kind` | What happened | Fields of its own |
|---|---|---|
| `connection` | Comes when you connect, and when the live starts or is cut | `live` |
| `chat` | A message | `message` |
| `gift` | A gift. A streak comes only once, when it ends | `gift`: the name TikTok sends; `gift_id`; `gift_text`: “3 Roses”; `count`; `diamonds`: the total; `gift_image`: its picture, may be empty |
| `likes` | Likes in a row from one person | `count` |
| `subscription` | | `months` |
| `follow`, `share`, `join` | | |
| `viewers` | How many people are watching | `count` |
| `goal` | A goal of the panel was reached | `text` |
| `wheel` | The wheel stopped | `nick`: who spun it, may be empty; `result` |
| `duel` | A duel ended | `winner`: the name of the team, `null` if they tied |
| `raffle` | A giveaway chose someone | `nick` |
| `auction` | An auction ended | `item`; `nick` and `diamonds` of whoever won, empty and 0 if nobody sent anything |
| `quiz` | Someone won a round of a chat game | `nick`, `answer` |
| `poll` | A poll closed | `option`: the most voted, `null` if there was a tie; `percent`. Without votes it does not come |
| `button` | One of the panel's own buttons was pressed | `name` |
| `prediction` | The right answer of a poll was given | `answer`, `count` |
| `race` | Someone won the marble race | `nick` |
| `battle` | A TikTok battle started or ended | `ended`; `sides`: each with `nick`, `points` and `ours` |

They all bring `host`, the username of the live; with several accounts, that of the first one. Those made by a person also bring:

| Field | |
|---|---|
| `id` | Always the same for each person. It is text because it does not fit in a JavaScript number. `"0"` in the panel's tests |
| `nick` | The name that is seen. They can change it whenever they want |
| `username` | Their @, without the at sign |
| `platform` | `tiktok`, `twitch`, `youtube` or `kick`. Only TikTok sends anything but `chat` |
| `photo` | Address of their picture. It expires: do not store it. It may be empty |
| `roles` | `follow`, `subscriber`, `moderator`, `host`, `gifter` (already sent a gift in this live) and `club`: their level in the fan club, 0 if they are not in it |
| `text` | A phrase ready to show, with the panel's phrases and gift names |
| `blocked` | The person or the message is blocked in the panel: do not show it on screen |

Anyone can write anything in the nick and the message: in a page, put them with `textContent`, never with
`innerHTML`.

### If the connection is cut

Connect again and send, in the `Last-Event-ID` header, the last event number (the `id:` line) you received: if
you come back within a minute, you get what you missed, up to 50 events. `EventSource` does it by itself, except
when the app answers with an error.

If nothing happens, every 20 seconds a line starting with `:` arrives, to be ignored. A minute of silence means
the connection was cut.

## Commands

`POST`, with the data as JSON. They answer how the voice is now:

```json
{"config":0,"muted":false,"paused":false,"pending":1}
```

| Path | Data | What it does |
|---|---|---|
| `/say` | `{"text":"Hello"}` | Reads it aloud, without emojis or symbols. Takes `voice`, `speed` and `pitch` just for this time |
| `/try-sound` | `{"files":[":bell","a-mine.wav"],"vary":1}` | Plays one of them. The included ones are `:bell`, `:coin`, `:chime`, `:fanfare`, `:pop`, `:drums`, `:sad` and `:applause`; the others, uploaded files. Takes `in_order`, `vary` (0 to 2) and `volume`, the same as `sounds` in the settings |
| `/pause` | | Pauses the voice or resumes it |
| `/mute` | | Mutes the voice or unmutes it. While muted nothing piles up, `/say` included |
| `/skip`, `/clear` | | Skips the message being read, or all of them |
| `/block` | `{"id":"100","username":"ana_1","nick":"Ana"}` or `{"word":"spam"}` | Blocks someone or a word. With `"remove":true`, undoes it |
| `/person-voice` | `{"id":"100","username":"ana_1","nick":"Ana","voice":"robot","speed":1.2,"pitch":1}` | Gives them their own voice. With `"remove":true`, takes it away |
| `/connect` | `{"username":"ana"}` | Follows the accounts that are on in the panel. With data, that live on TikTok instead of the saved one, without changing it |
| `/disconnect` | | |
| `/quit` | | Closes the app. Only from its own computer |
| `/reset` | | Saves the live's figures in the history and starts from zero |
| `/timer` | | Starts or pauses it. `/timer-set` with `{"seconds": 5400}` puts the exact time, and with `{"add": -60}` it changes it. Also `/timer-more` and `/timer-less` (5 minutes) and `/timer-reset` |
| `/raffle` | `{"word":"me"}` | Opens a giveaway. `/winner` picks someone, never the same person twice, and `/raffle-remove` removes it. `/raffle-close` stops new people and `/raffle-reopen` lets them in again |
| `/poll` | `{"question":"What do we play?","options":["Chess","Checkers"],"minutes":2}` | From 2 to 9 options. People vote in the chat with the number or the exact text. With `minutes` it closes by itself. Then, `/poll-close` and `/poll-remove` |
| `/poll-answer` | `{"option":1,"points":50}` | For predictions: says which option was right, closes the voting and gives those points to whoever chose it, if they are on. Taking part costs nothing |
| `/wheel` | | Spins the panel's wheel. If it is already spinning, it queues up |
| `/duel` | `{"teams":[{"name":"Red"},{"name":"Blue","gift":"Rose"}],"minutes":3}` | Two teams compete with gifts, for up to 24 hours. Then, `/duel-end` and `/duel-remove` |
| `/auction` | `{"item":"A drawing","minutes":2}` | Whoever sends the most wins. A gift in the last 10 seconds extends it. Then, `/auction-end` and `/auction-remove` |
| `/quiz` | `{"game":"word"}` | A chat game: `word`, `letters`, `number`, `sum` or `questions`. The first one to answer wins, and another round follows. Then, `/quiz-end` and `/quiz-remove` |
| `/credits` | | Starts the credits at the end, or stops them |
| `/race` | `{"word":"go"}` | A marble race: the first 30 people to type the word are in. Then, `/race-start` and `/race-remove` |
| `/points` | `{"id":"100","give":50}` | Gives points to that person; with a negative number, takes them away. `/points-reset` deletes everyone's, and `/points-undo` brings them back |
| `/counter` | `{"name":"Deaths","add":1}` | Adds to that counter; with a negative number, takes away; and with `{"value":0}` leaves it there. `/counter-new`, which also takes its `value` and its place in the list, `at`, and `/counter-delete`, with `name` |
| `/button` | `{"name":"Applause"}` | Presses that button of the panel. `heard` says whether something will sound |
| `/test-rule` | `{"rule":0}` | Tries that rule, by its place in the settings, without counting anything. Takes `message`. `instead` is the one that would go first in a live, or `null` |
| `/again` | `{"n":12}` | Reads that line of the panel's chat and shows its alert again |
| `/song-first` | `{"n":3}` | Puts that requested song before the others |
| `/profile-use` | `{"name":"Singing"}` | Changes to that profile. `/profile-save` keeps the current settings with that name, or what `profile` brings, and `/profile-delete` erases it |
| `/restore-undo` | | Brings back what the last imported copy replaced |
| `/factory-settings` | | Puts the settings back to how they came, except the username, the language and who and what is blocked |
| `/obs-scene`, `/obs-show`, `/obs-hide`, `/obs-mute` | `{"value":"Game"}` | With OBS connected: goes to that scene, shows or hides that source, or mutes that audio and unmutes it |
| `/obs-clip`, `/obs-stream`, `/obs-record` | | Saves a clip, starts streaming or starts recording. `/obs-stream-stop` and `/obs-record-stop` stop |
| `/visit-tiktok` | | Opens TikTok's page on the app's computer. See [below](#when-tiktok-wants-to-check-that-a-person-is-there) |
| `/try-effect` | `{"overlay":"jar"}` | Moves the `jar`, the `fireworks` or the `hearts` once, to see it. It has to be turned on |
| `/simulate` | `{"kind":"gift","gift":"Rose","count":3,"diamonds":3}` | A pretend event, to test. It does not count in the figures |

`/simulate` takes `chat` (with `message`), `first` (someone's first message), `gift`, `likes`, `follow`, `share`, `join` and `subscription`. A `chat` that
starts with `!` also runs the command, such as `!song` or `!points`, so that you can try them without a live. The person is
called “Test”, or what `who` says, and has every role.

Commands without data can also be given with the program itself, for example from a Stream Deck button:
`cenzontle-live --command skip`. Those of OBS, `button` and `profile-use` take a name: `--command "button Applause"`. If the app has a password, add `--password` or put it in the `TTS_PASSWORD`
variable. In AutoHotkey 2:

```
F8::Run("cenzontle-live.exe --command skip",, "Hide")
```

In PowerShell:

```powershell
Invoke-RestMethod -Method Post http://127.0.0.1:8765/say -Headers @{'X-Panel'='1'} -Body '{"text":"Nice!"}'
```

### When TikTok wants to check that a person is there

Sometimes TikTok gives its anonymous visitor cookie, `ttwid`, only after seeing a person. Then `robot` is `true` in
`GET /panel`, and the app keeps trying by itself. With permission for everything, `POST /visit-tiktok` opens TikTok's real page in a small window, on the computer that runs the app. It
closes by itself as soon as there is a cookie. It answers at once, without waiting for it. Only one opens at a time.

It answers 400 if there is no screen to show the page on: a server, or a Linux without
Chrome, Chromium, Edge or Brave. `can_visit`, in `GET /config`, says it beforehand.

## Queries

`GET /api`: the version and how everything is going. `host` is `null` if it follows no live.

```json
{"api":1,"host":"test","live":true,"muted":false,"paused":false,"pending":0,"program":"cenzontle-live","stats":{"diamonds":110,"followers":2,"likes":30,"messages":6,"shares":0,"subscriptions":2,"viewers":117},"version":"1.0.0"}
```

`GET /state?m=…`: the data of an overlay, in `data`. To find out at once use `/events`; this is for asking now
and then. It also brings `language`, that of the live. The values of `m` that are not in this list belong to the overlays.

| `m` | `data` |
|---|---|
| `gifters`, `likes` | The top 5: `[{"nick":"Beto 🔥","photo":"https://…","value":30}]` |
| `points` | The top 5, or `null` if points are off: `[{"id":"101","nick":"Beto 🔥","value":298}]` |
| `goals` | `[{"current":110,"goal":0,"helped":[],"what":"diamonds"},{"current":30,"goal":0,"helped":[],"what":"likes"},{"current":2,"goal":0,"helped":[],"what":"followers"}]`, and for each gift with a goal, `{"current":4,"goal":50,"helped":[],"name":"Rose","what":"gift"}`. `helped`: once reached, the three that helped the most. |
| `viewers` | `117` |
| `timer` | `{"remaining":3596802,"running":true}`, in milliseconds |
| `raffle` | `{"open":true,"participants":3,"left":2,"winner":"Ana","winners":["Ana"],"word":"me"}`. `left`: those who can still win. `winners`: the latest ones |
| `poll` | `{"open":true,"options":[{"text":"Chess","votes":0},{"text":"Checkers","votes":1}],"question":"What do we play?","right":null,"t":55000}`. `right` is the position of the right answer, from 0. `t`: milliseconds left, or `null` if it does not close by itself |
| `wheel` | `{"n":1,"nick":"Ana","options":["Sing","Dance"],"result":1,"t":5576}`. `result` is the position in `options`, and `t` the milliseconds since it started: it stops at 5000. `null` if it is still |
| `duel` | `{"open":true,"t":174396,"teams":[{"gift":"","members":4,"name":"Red","total":0},{"gift":"Rose","members":2,"name":"Blue","total":5}]}`. `t`: milliseconds left. `null` if there is none |
| `auction` | `{"item":"A drawing","open":true,"t":114395,"top":[{"nick":"Ana","photo":"","value":5}]}`. `null` if there is none |
| `quiz` | `{"game":"number","open":true,"t":52000,"text":"","between":[21,69]}`. When the round is over it brings `answer` and `winner`, empty if nobody got it. `null` if there is none |
| `throne` | Whoever sent the biggest gift: `{"diamonds":1000,"nick":"Ana","photo":"","text":"Galaxy","what":"biggest"}`, or `null` |
| `battle` | `{"open":true,"t":125000,"sides":[{"nick":"Me","points":12500,"ours":true},{"nick":"Rival","points":9800,"ours":false}],"helpers":["Ana","Beto"]}`. `t` is `null` if TikTok does not say how long is left, and `nick` is empty if it is not known. `null` if there is none |
| `credits` | `{"n":81250,"t":3000,"lasts":15300,"message":"","parts":[{"what":"gifts","names":["Ana","Beto"]}]}`. `t` and `lasts` in milliseconds. `message` is empty if nobody wrote one. `what`: `gifts`, `subscriptions`, `follows`, `shares` or `moderators`. `null` if they are not on |
| `race` | `{"word":"go","open":false,"runners":[{"nick":"Ana","photo":""},{"nick":"Beto","photo":""}],"order":[1,0],"t":3000,"finished":false}`. `order` is `null` until it starts. `null` if there is none |
| `jar` | The latest gifts, up to 120: `[{"n":7,"image":"https://…","diamonds":1}]`, or `null` if it is off, like the next two |
| `fireworks` | `[{"n":8,"nick":"Ana","photo":"","image":"https://…","diamonds":1000}]` |
| `hearts` | `{"likes":120}` |
| `counters` | `[{"name":"Deaths","value":12}]` |
| `gifts` | What each gift and command does, from the rules: `[{"cost":"","does":"Spins the wheel","min":0,"name":"Rose"}]`. `min`: diamonds from which it applies; `cost`: its price in points |

`GET /history`, only with permission for everything: the last 100 lives, the newest first. `start` and `end` are
Unix time.

```json
[{"diamonds":110,"end":1798112741,"followers":2,"likes":30,"max_viewers":117,"messages":6,"shares":0,"start":1798112727,"subscriptions":2,"top_gifters":[{"nick":"Dani","value":110}],"top_likes":[{"nick":"Beto 🔥","value":30}],"username":"test"}]
```

`GET /config` and `GET /panel`, only with permission for everything, are the panel's. Only two of their fields are meant
for others: `can_visit` and `robot`, [explained above](#when-tiktok-wants-to-check-that-a-person-is-there).

`GET /profiles`, only with permission for everything: `{"names":["Singing"],"used":"Singing","changed":false}`. With `?name=Singing`, what that one
keeps.

`GET /points?q=ana&n=20`, only with permission for everything: the people with points whose nick or @username contains that
text, or those with the most if it is empty. `n` is how many, up to 1000. `blocked` says whether that person is blocked.

## Webhooks

The other way round: the app tells your program. In the panel, Alerts › Add action › Webhook, put an address in a
rule. It receives a `POST` with the same as the event, plus `event` (the same as `kind`) and `value` (diamonds or
likes). `text` is the rule's phrase, and likes come added up when the streak ends. A goal arrives with an empty
`nick` and `value` 0.

```json
{"blocked":false,"count":1,"diamonds":5,"event":"gift","gift":"Rose","gift_id":5655,"gift_text":"Rose","host":"test","id":"103","kind":"gift","nick":"Dani","photo":"","text":"Dani sent Rose!","username":"dani_3","value":5}
```

## Streamer.bot

A rule can run one of its actions. The action receives as arguments the same a webhook does, with everything at the first
level: `nick` is read there as `%nick%`, and `roles.moderator` as `%roles_moderator%`. `user` and the others that
Streamer.bot fills in for other services are not sent.

## From a web page

The browser only allows reading `/events`, `/state` and `/api`, never sending commands, and only if:

- the app has no password and the page is opened from `http://localhost` on the same computer
  (`python3 -m http.server` will do; double-clicking the file will not), or
- the app has a password and the address carries `k`. Then the page can be anywhere.

## Errors

The code says what happened and the body is a phrase to show, in plain text.

| Code | |
|---|---|
| 400 | Some data is missing or not understood |
| 401 | The password is missing or wrong. After 10 failures you have to wait a minute |
| 403 | The reading key does not allow that, or `X-Panel: 1` is missing |
| 404, 405 | It does not exist, or it is neither `GET` nor `POST` |
| 409 | OBS is not connected |
| 411 | The body came in pieces (`Transfer-Encoding: chunked`): send it with `Content-Length` |
| 413 | More than 20 MB, or more than 1 KB without a password or without `X-Panel: 1` |
| 500 | It could not be saved on the disk |

## Limits

- 32 open connections at a time, counting the voice overlays, the panel and `/events`. Beyond that they are closed
  without an answer: try again.
- Whoever does not read in time loses events once 200 are waiting. If a number is missing in `id:`, that is why.
- A webhook that does not answer delays the next ones; with 50 waiting, the rest are lost.

## What will not change

While `api` is 1, what this page says keeps working. New fields and kinds of event may appear: ignore the ones you
do not know. Paths that are not here belong to the panel and change without notice.

## Security

- Whoever has the `k` can read your chat. Do not show it on screen or publish it in a page.
- Do not open the port to the internet without a password, and put HTTPS in front (Caddy, nginx or Cloudflare):
  without it, the password travels unencrypted.
- With `--lan`, anyone on your network can read the events.

<p align="center"><img src="src/web/icon.svg" width="96" alt=""></p>

# Cenzontle Live

[Español](docs/es/README.md)

Reads your live's chat aloud, on TikTok, Twitch, YouTube and Kick, and TikTok's gifts too, and gives you overlays, alerts and games for your viewers.
Made for modest laptops: **a single file of about 5 MB. While it reads, it uses around 8 MB of RAM on Linux and 17 to
22 on Windows**. On Windows its window adds about 130 MB, only while you have it open.

Free and open source, with no account and no ads. All it asks for is your username. For Windows, Linux, Android
and your own server.

![The panel on a computer and the phone view](docs/cover.webp)

> Not a TikTok app, nor related to TikTok, TikTok LIVE, Twitch, YouTube, Kick or Spotify.

## Made with AI

**This is a recreation made by Claude, Anthropic's AI, of a personal and private .NET app** that read the chat with
Windows' accessibility voices. Claude wrote it again from scratch in Rust, at the request and under the supervision of
that app's author, to use the least resources possible.

**The art is made with AI too:** the mockingbird of the logo, the icons, the drawings and animations of the overlays and the
built-in sounds. The gift pictures are TikTok's, and the voices belong to [their authors](#voices).

It is published as a tool for creative freedom, not as a product. That is why it depends on as little as possible:
everything runs on your own device, it collects no data, and it only connects to where you go live, to the download of the voices
you choose, to the programs you set up and, once when it opens, to GitHub to know whether there is a newer version. You can
turn that off.

## Try it

| System | Download |
|---|---|
| Windows 10 and 11 | [cenzontle-live.exe](https://github.com/AdairRempty/cenzontle-live/releases/latest/download/cenzontle-live-windows-x64.exe) |
| Android 6 or later | [cenzontle-live.apk](https://github.com/AdairRempty/cenzontle-live/releases/latest/download/cenzontle-live-android.apk) |
| Linux | [x64](https://github.com/AdairRempty/cenzontle-live/releases/latest/download/cenzontle-live-linux-x64.tar.gz) · [ARM64](https://github.com/AdairRempty/cenzontle-live/releases/latest/download/cenzontle-live-linux-arm64.tar.gz) |
| Your server | [Web service](docs/HOSTING.md) |

Open it: a guide asks for your username and helps you choose the voice, what is read and what your live shows. You can skip any step. There is
nothing to install. If Windows warns about an unknown publisher: “More info” and “Run anyway”. [Why it warns, and how to check your file](docs/MANUAL.md#warnings-when-installing-it).

On Windows the panel has its own window, which takes about 130 MB while open. Close it and that memory comes back: the app
asks whether to keep reading from its icon by the clock or quit. On Linux the panel opens in your browser.

The rest, step by step, is in the [manual](docs/MANUAL.md). **Something does not work?**
[Look for what you see here](docs/MANUAL.md#something-does-not-work).

**It is new, and testers are wanted.** If something fails or could be better in your live,
[tell us](https://github.com/AdairRempty/cenzontle-live/issues/new/choose), in English or Spanish.

**Questions, or want to meet others who stream with it?** Join the [Discord](https://discord.gg/PAfVr9MV6a).

## Overlays

![Chat, goals, an alert and top gifters on a live](docs/stream.webp)

![Goals, alerts, chat, top gifters, poll, timer and avatar over a live](docs/overlays.webp)

**One link shows them all.** In **Overlays** › **Main overlay**, choose what to show, copy the link and paste it only once in your program: a
“Link” source in **TikTok LIVE Studio**, or a “Browser” source in **OBS**. In every live it comes back by itself. [With pictures, step by step](docs/MANUAL.md#put-overlays-in-your-live).

<img src="docs/one-link.webp" width="460" alt="The main overlay: the preview with what TikTok covers shaded, the layers and the settings of the chosen one">

Drag each one to its place. By a corner everything grows, letters too; by a side, only its width. The layers say which one goes in front, and
the shading shows what TikTok covers or phones cut off. What you change is seen in your live at once, without pasting the link again. Each
overlay also has a link of its own, in case you need it apart, and “Audio” only has that one.

There are twenty-eight: chat, alerts, audio, subtitles, avatar, top gifters, top likes, latest and biggest gift, goals,
viewers, timer, giveaway, poll, song, wheel, duel, auction, points, chat games, throne, counters, what each gift
does, marble race, credits, battle scoreboard, gift jar, fireworks and hearts.
Eight ready-made looks change them all with one click. You can also choose the colours, the font and the
size, or change everything with your own CSS.

## Play with your viewers

![The wheel, a poll and a duel on a live](docs/play.webp)

![Wheel, duel between two teams, auction and points](docs/games.webp)

![Marble race, gift jar, fireworks and hearts](docs/effects.webp)

They come simple, to use the least memory. If your computer can take it, turn on the animated ones:

![The same games, animated: birds that pull a rope or race for votes, a wheel with lights and a gavel](docs/animated.webp)

A gift can spin the wheel, give to a team, bid, add minutes to the timer, change the scene in OBS, press a key in your
game or call a monster in Minecraft.

## From your phone

![Live, voice, games and settings on the phone](docs/phone.webp)

The same app has a view made for the thumb. The voice can play on the phone, and from there you pause, skip messages or
open a giveaway. To [connect it](docs/MANUAL.md#use-the-phone-as-a-remote-control), turn on **Settings** › **Remote control** and point the camera at the drawing: there is
nothing to install. On Android it also works on its own, without a computer.

## Everything it does

| | |
|---|---|
| **Read** | Chat, gifts, followers, subscriptions, likes, shares and joins, with phrases you can edit |
| **Gifts, said properly** | “3 Roses”, and more than a thousand in Spanish with their plural and gender: «una Rosa», «veintiuna Rosas» |
| **Try it without a live** | Pretend gifts, messages and commands from the panel, to see how everything sounds and looks |
| **Moderate** | Word lists ready to use, by levels in each language, and yours. It sees through 𝓯𝓪𝓷𝓬𝔂 letters and disguises. One click blocks someone |
| **Choose who is read** | Everyone, followers, subscribers, moderators, gifters or your fan club. Each person can have their own voice |
| **Songs** | Viewers request them with `!song`, with limits or your approval. As a list or with your own Spotify |
| **OBS** | Switch scenes, stream, record and save clips from the panel or the phone |
| **Alerts** | By gift, diamonds, likes, follower, subscription, command or goal, with sound, image and phrase |
| **Your own buttons** | A sound, an alert or a change of scene with one tap: under the chat, on the phone, with a key or from a Stream Deck |
| **Games** | Timer, goals, giveaway, poll, wheel, duel, auction, chat games, marble race, counters, loyalty points and reminders |
| **VTubers** | An avatar that moves its mouth with the voice, and VTube Studio hotkeys |
| **Other programs** | [API](docs/API.md), webhooks, Streamer.bot, Minecraft, keys, Stream Deck and keyboard shortcuts |
| **When it ends** | Credits with the names of who took part, like in a film, and a summary of each live |
| **Languages** | Menus in English or Spanish; lives in English, Spanish or Portuguese. Each chosen separately |

![Finding a gift and changing how it is said](docs/gifts.webp)

## How much it uses

| Situation | RAM | CPU |
|---|---|---|
| Open, without a live | 8 MB | None |
| Quiet live, with the panel and nine overlays | 8 MB | 0.2 % of one core |
| Huge live: 10,000 events per second from 200,000 people | 23 MB at most | 40 % of one core |

| What is added | RAM | When |
|---|---|---|
| Windows: its icon by the clock and the system's libraries | About 10 MB | Always |
| Windows: the panel's own window | 120 to 140 MB | Only while it is open |
| Robotic voice | Almost none | While it speaks |
| Natural voice | 100 to 190 MB | While it speaks, and up to 45 s later |
| Animated games | Up to 15 MB each, in OBS | Only if you turn them on |

What you do not use is not loaded: OBS, songs, points or the games cost nothing while they are off. **To use the least:**
close the panel once everything is ready, or tick “Open this panel in my browser” if you always have one open.

These are approximate figures. The first table is from Linux x64 and comes out of `tests/load.py`; the second, from
Windows 11 and from the tests on GitHub. The overlays also take what your streaming
program needs to show them and, on Linux, the panel takes what your browser does.

## Voices

| Voice | RAM while speaking |
|---|---|
| Robotic ([espeak-ng](https://github.com/espeak-ng/espeak-ng)) | Almost none |
| Windows' or your phone's | Whatever your system uses |
| Natural, to download from the panel: more than 300 in dozens of languages | 100 to 190 MB |

They work offline. The voice engine closes by itself when nobody writes, and gives its RAM back.

**Can you earn money with them?** It depends on the voice, and the panel says so next to each one. At first it only shows
the ones that allow it.

![Voices to download, each with what its licence allows](docs/voices.webp)

| Label | It means |
|---|---|
| ✔ You can make money | Public domain, or a licence without conditions |
| ✔ If you give credit | Put the text of “Copy credit” in your profile or description |
| ✔ With a note | Its licence allows it, but the note warns about something in its origin |
| ⚠ Avoid it | It was built from a non-commercial voice, or nobody knows where it came from |
| ✖ Doesn't allow it | Its licence forbids it |

The labels come from each voice's card and from
[Piper's list](https://github.com/OHF-Voice/piper1-gpl/blob/main/docs/COMMERCIAL_USE.md), and are in `src/licenses.tsv`.
Windows' licence does not mention commercial use of its voices. This is a guide, not legal advice.

## Spotify

Viewers can add songs to your own queue. Spotify asks each person to create a free app of their own, once and with
Premium: **[how to create it, step by step](docs/SPOTIFY.md)**.

## Documentation

| For | |
|---|---|
| Using it | [Manual](docs/MANUAL.md) |
| Fixing something | [Something does not work](docs/MANUAL.md#something-does-not-work) |
| Requesting songs with your Spotify | [Create your Spotify app](docs/SPOTIFY.md) |
| Connecting your own programs | [API](docs/API.md), [OpenAPI](docs/openapi.yaml) and [examples](examples) |
| Changing it | [Contributing](CONTRIBUTING.md) and [architecture](docs/ARCHITECTURE.md) |
| Hosting it | [Web service](docs/HOSTING.md) |
| Talking with the community | [Discord](https://discord.gg/PAfVr9MV6a) |
| Following the project | [Changes](CHANGELOG.md), [security](SECURITY.md), [accessibility](ACCESSIBILITY.md) and [code of conduct](CODE_OF_CONDUCT.md) |

## Why “Cenzontle”?

The *cenzontle*, or mockingbird, is one of Mexico's great voices. Its name comes from Nahuatl and carries
*centzontli* inside: “four hundred”, which was also the way to say “countless”. It is the bird of four hundred
voices: it imitates everything it hears and hardly ever repeats itself.

An app that gives a voice to your whole chat could not be called anything else. This one, though, sings light.

## Terms and licence

- [Terms of use](TERMS.md). You answer for what you stream. Songs are **only a remote control**: the app neither
  plays nor streams music, and connecting Spotify gives you no permission to stream theirs.
- [GNU GPL, version 3 or later](LICENSE), since 1.2.0. You can use it, change it and share it, also if you earn money with your
  lives. If you give it to someone else, changed or not, give them the code too, under the same licence. Up to 1.1.1 it was Apache 2.0
  with Commons Clause.
- The name “Cenzontle Live” and its mockingbird are not part of the licence: if you publish your own version, give it another name
  and another logo.

Copyright © 2026 AdairRempty and whoever has contributed.

It uses [piratetok-live-rs](https://github.com/PirateTok/live-rs) (0BSD) as a reference for the protocol,
[sherpa-onnx](https://github.com/k2-fsa/sherpa-onnx) (Apache-2.0, includes espeak-ng, GPL-3.0) as the engine of
the natural voices, and the voices of [Piper](https://github.com/OHF-Voice/piper1-gpl). The engine and the voices
do not come with the app: they are downloaded from their site when you ask for them.

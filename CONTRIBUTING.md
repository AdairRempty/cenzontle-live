# Contributing

[Español](docs/es/desarrollo.md)

Ideas, bug reports and changes are welcome. One rule comes before the rest: **the app has to stay tiny**. A
feature gets in if it does not raise the RAM or the CPU of someone who does not use it.

## Ways to help

Most of them need neither programming nor installing anything. To change a file, open it on GitHub and press the pencil: it makes your
copy and the proposal by itself.

| You want to | How |
|---|---|
| Ask, or help others | Join the [Discord](https://discord.gg/PAfVr9MV6a) |
| Report something that fails | [Fill in the form](https://github.com/AdairRempty/cenzontle-live/issues/new?template=bug.yml): what you did, what happened and on which system |
| Propose a feature | [Tell us the idea](https://github.com/AdairRempty/cenzontle-live/issues/new?template=idea.yml) and what you would use it for. You don't have to build it |
| Fix a translation or a typo | The app's texts are in [`src/web/languages`](src/web/languages), and the guides, in [`docs`](docs) |
| Translate the app into your language | Copy [`pt.json`](src/web/languages/pt.json) and translate what is on the right of each line: see [Adding things](#adding-things) |
| Correct the name of a gift | [`src/gifts_es.tsv`](src/gifts_es.tsv), in Spanish |
| Correct how a name in another alphabet sounds | [Tell us](https://github.com/AdairRempty/cenzontle-live/issues/new?template=bug.yml) how it is written and how it is said |
| Try the trial versions | Download the pre-release in the [README](README.md) and tell us how it went in a real live |
| Fix a bug or build a feature | Read on |

Your name stays in the project's history with your change, which comes out under the project's licence, the
[GNU GPL, version 3 or later](LICENSE).

## How a change gets in

Anyone can propose a change. **Nothing gets in until the project's owner, [@AdairRempty](https://github.com/AdairRempty), has
reviewed it**, however small it is.

1. If it is big or changes how something works, [open an issue](https://github.com/AdairRempty/cenzontle-live/issues) first,
   so nobody works in vain. To fix something small, go straight to the next step.
2. Make your own copy with **Fork**, and in it a branch with a single change.
3. Try it as explained [below](#tests) and open a **pull request**. The form asks what is needed.
4. GitHub tests it on Windows, Linux and Android. The first time you contribute, the owner has to allow it to start.
5. The owner reviews it. They may ask for changes, or say no if it does not fit: that is not about you.
6. Once it is approved and the tests pass, the owner merges it, as a single commit with your name. It comes out in the next
   version.

You can write in English or Spanish. You may use an AI, but you answer for what you send: understand it and try it. Be kind: there is a
[code of conduct](CODE_OF_CONDUCT.md).

**A security problem** is not told in public: see [SECURITY.md](SECURITY.md).

## Build

With [Rust](https://rustup.rs): `cargo build --release`. On Linux you also need `libssl-dev` and `pkg-config`. The
Android app is built with `android/build.sh`, which says what it is missing.

## Try it without a live

```
python3 tests/fake_tiktok.py
TTS_TEST_SERVER=127.0.0.1:9000 cenzontle-live test
```

The first line stays open: use another terminal for the second. The live of `apagado` never starts, and that of `short` ends
after a few seconds. With `python3 tests/fake_tiktok.py 9000 2 demo robot`, TikTok asks for its check first. For Spotify,
`python3 tests/fake_spotify.py` and `TTS_TEST_SPOTIFY=127.0.0.1:9001`. `fake_twitch.py`, `fake_youtube.py` and `fake_kick.py` go with
`TTS_TEST_TWITCH`, `TTS_TEST_YOUTUBE` and `TTS_TEST_KICK`. To try a real chat for 40 seconds:
`TRY=twitch:channel cargo test --lib try_a_real_one -- --ignored --nocapture`.

In PowerShell: `$env:TTS_TEST_SERVER="127.0.0.1:9000"` before opening the app.

## Tests

| Test | What it checks |
|---|---|
| `cargo test` | The logic: gifts, phrases, queues, protocol, rules, games, languages |
| `python3 tests/smoke.py <program>` | The whole app against the pretend live, its RAM, and that the documented API exists |
| `python3 tests/security.py <program>` | Passwords, injections, foreign pages, internal addresses, and Streamer.bot against `fake_streamerbot.py` |
| `python3 tests/songs.py <program>` | Songs, against a pretend TikTok and Spotify |
| `python3 tests/sounds.py <program>` | How loud the alerts are, apart from the voice |
| `python3 tests/platforms.py <program>` | The chats of Twitch, YouTube and Kick together with a live on TikTok, all pretend, and that what is off leaves nothing running |
| `python3 tests/obs.py <program>` | Control of OBS, against `fake_obs.py` |
| `python3 tests/visit.py [program]` | TikTok wants to check that a person is there: its window opens, gives the cookie and leaves nothing. On Linux it needs Chrome |
| `python3 tests/load.py <program>` | A huge live: 300,000 events in 30 seconds from 200,000 people, with limits for RAM and CPU. Only on Linux |
| `node tests/pages.js [program]` | Every page in a browser, in both languages. Needs Playwright |
| `node tests/controls.js [program]` | Every control of the panel, and every overlay in the main one with boxes of several sizes, looking for errors. Needs Playwright |
| `node tests/accessibility.js [program]` | What gets in the way of people with disabilities, on every page. Needs Playwright and axe-core |
| `bash tests/container.sh` | The container image, on its own and with HTTPS |
| `python3 android/test.py [apk]` | The Android app in an emulator |
| `node tests/screenshots.js` | Makes the pictures of the README and the guides again |
| `node tests/help-pictures.js` | After that one: leaves small copies of them in the help of the app |

`python3 tools/icon.py` draws the icon again for every system.

All of them except the load one and the pictures run by themselves on GitHub with every proposal and every change to `main` or to the branch of the next version, on Windows, Linux x64 and
Linux ARM, along with the format, `clippy`, the code's documentation and the list of licences. OBS, the pages and the
container are tried only on Linux.

Before sending a change:

```
cargo fmt && cargo clippy --all-targets -- -D warnings && cargo test
```

If dependencies change, `python3 tools/licenses.py` makes `THIRD-PARTY-LICENSES.txt` again.

## Style

- Code, comments and commits in English. Comments say **why**, or what cannot be seen in the code.
- Every module opens with a `//!` saying what it is for; what is public and not obvious carries a `///`.
  `cargo doc --document-private-items --open` shows it all together.
- No asynchronous engine, no framework in the pages, no dependency for what fits in a few lines.
- Everything that grows with the audience has a limit with a name (`MAX_…`).
- What people write in the chat is hostile until proven otherwise: in the pages it goes in with `textContent`.
- Little text on screen. Explanations go in the help, in every language.

## Adding things

- **A word to moderation, or another language:** `src/web/languages/`. English and Spanish are in their own file and the rest in
  `word-lists.json`; after changing that one, `python3 tools/word_lists.py` prepares it and says which everyday words it would block.
- **A language without building anything:** put its JSON file, such as `fr.json`, in the `languages` folder inside the
  [settings folder](docs/ARCHITECTURE.md#7-deployment). It wins over the one inside the app. It is the easiest way to try it.
- **A language:** copy `src/web/languages/pt.json` with its code as the name, translate it and add it to `BUILT_IN`
  in `src/languages.rs`. The tests say what is missing. Without the `texts` group, only the live speaks it and the
  menus stay in English.
- **Names of gifts:** `src/gifts_es.tsv` in Spanish: original name, one with its article, and many. For another
  language, add its table in `table`, in `src/gifts.rs`.
- **How Chinese and Japanese characters sound:** `tools/characters.py` makes `src/pinyin.txt` and `src/kanji.txt`; the rest of the
  alphabets are in `src/phonetics.rs`.
- **A light version of a voice:** `tools/quantize.py` makes it and writes the line for `src/voices.tsv`.
- **What a voice's licence allows:** `src/licenses.tsv`, with the source.
- **An overlay:** its data in `State::public`, its drawing in `paint`, in `src/web/overlay.html`, and its name in
  `OVERLAYS`, in `src/web/panel.html`.

## Releasing

For whoever maintains the project:

The next version is made in a branch with its number, such as `1.2.0`, documents included. Its trial versions come out of there, so
`main` always explains the version that everybody downloads. When a trial is good enough to be the final one, the whole branch goes
into `main` at once.

1. Write what changed in `CHANGELOG.md` and `docs/es/CAMBIOS.md`, change `version` in `Cargo.toml` and run
   `cargo check`, which updates `Cargo.lock`. For a trial version, put it next to the release in the download table of both
   READMEs; take that column away in the final one. A test checks it.
2. Rehearse: Actions > Release > Run workflow. It builds and tests everything the same, without publishing.
3. Push the change and a tag with the same version and a `v` in front, such as `v0.3.0`. When it ends, it leaves a
   draft in Releases, which only you can see, with the programs, the Android app, the container image and `SHA256SUMS.txt`. What is published is exactly what was
   tested. A version `0.3.0-rc.1` is marked as a trial and does not replace the latest one. Trials always end in `-rc.` and a
   number: it is the only kind the app looks for.
4. Download `SHA256SUMS.txt` from the draft. On your computer, `python tools/sign.py 0.3.0` signs it and leaves `SHA256SUMS.sig`.
5. Edit the draft, add `SHA256SUMS.sig` to its files and press **Publish release**. It has to be in that order: a published release
   can't be changed. Without the signature, the app only offers to download that version by hand.

The key to sign is made once, with `python tools/sign.py --new-key`, and never leaves your computer: neither the repository nor
GitHub has it, so whoever gets into them can't update anybody. Its public half goes in `KEY`, in `src/updates.rs`. Keep a copy
of the file and its password apart: if they are lost, everybody has to download the next version by hand.

For the Microsoft Store, every run on GitHub leaves an unsigned `microsoft-store` package, made by
`windows/package.ps1` and already tried there: upload it in Partner Center and the Store signs it. It accepts versions from
1.0 on. Who publishes it goes in the repository variables `STORE_NAME`, `STORE_PUBLISHER` and `STORE_PUBLISHER_NAME`, as
Partner Center gives them; without them, the package is only for trying.

The Android app is signed with a key kept in two repository secrets, `ANDROID_KEY_BASE64` (a PKCS12 file whose key is
called `app`) and `ANDROID_KEY_PASSWORD`. If it is lost, nobody who has the app will be able to update it. Forks need one
of their own.

How it works inside is in [ARCHITECTURE.md](docs/ARCHITECTURE.md).

By sending a change you accept that it is published under the project's [licence](LICENSE).

# Security

[Español](docs/es/SEGURIDAD.md)

## Reporting a problem

Please do not open a public issue. Use **Security › Report a vulnerability** in this repository. Say which version
you use, how to reproduce it and what can be achieved with it. Only the latest version gets fixes.

## What the app protects

| Risk | What it does |
|---|---|
| Chat writes HTML or scripts | Everything goes into the pages as text, never as HTML |
| Another web page sends commands to the app | Commands need the `X-Panel` header, which browsers do not let other sites send, and the address asked for is checked |
| Someone on the network opens the panel | By default it only listens on the same computer. With `--lan`, the others can only read |
| Someone guesses the password | At least 8 characters, and a minute of waiting after 10 failures from the same network. Who a proxy says it speaks for is believed only on the same computer, or with `TTS_BEHIND_PROXY=1` |
| Someone on the wifi uses the remote control | It is off until you turn it on, on another port that only answers with its random code: 8 letters and digits, with the same limit of attempts. Only the computer itself can turn it on, off or change the code, which throws everybody out |
| An overlay link is seen on stream | Its key only allows reading, and “Change links” makes it useless |
| Rules reach inside a server's network | With `--server`, webhooks have to be HTTPS, with a valid certificate, and there are no keys, Minecraft, Streamer.bot or VTube Studio |
| Chat sends commands to Minecraft | Whatever people write loses all the symbols that mean something to the game |
| Chat chooses what Streamer.bot does | The action is always the one written in the rule. What people write arrives as an argument, as they wrote it: be careful with actions that run programs or open addresses with it |
| A gift with a huge number, or a flood of messages | Every list, queue and size has a limit |
| Someone reads very slowly to block the app | Whoever does not take the answer at once waits apart from the others |
| Someone reaches the browser through TikTok's window | That window has a temporary profile, empty and deleted afterwards. See below |
| A voice or its engine is changed on the way | They are downloaded over HTTPS and checked against the SHA-256 written in the app |

`tests/security.py` attacks the finished program on every push, and `cargo test` checks the rest, also with thousands of broken
messages from each platform. The libraries it uses are compared every time with the public list of known vulnerabilities.

## TikTok's window

Sometimes TikTok wants to check that a person is there. The app then offers to open TikTok's real page in a small window:

- It opens only if the person asks for it, never by itself.
- **Nobody has to sign in.** The app reads only `ttwid`, the cookie TikTok gives to every anonymous visitor. It is not a
  session and gives no access to any account.
- It uses a profile of its own, apart from the user's browser. It is deleted when the window closes.
- On Linux the app talks to that browser through a pipe that no other program can reach, and keeps only a cookie of
  `tiktok.com`.
- If the app closes, the window closes with it.
- The value is checked before keeping it: it goes in a header, and nothing strange may get in.

It is TikTok who decides whether to give the cookie, and its rules might not allow using it to read a live from a program.

## New versions

When it opens, the app asks GitHub once for the address of the latest release. It sends nothing about you or your live; like any
web page, GitHub sees your IP address. It can be turned off in **Settings** › **Updates**.

It only changes itself if you press **Update**, on Windows and Linux. An updater is a door into every computer that has the app,
so this one trusts nothing that comes from the internet, GitHub included:

- Each release has a list with the hash of every file, signed (Ed25519) with a key that is not on GitHub: it is on the author's
  computer, behind a password. The app carries the public half. Without a valid signature, the button is not even offered.
- The signed list says which version it is for, so an old one can't pass for a new one, and the app never goes back.
- The file is compared with the list in memory, before unpacking or running it, and again once in place.
- It has to open and say that it is that version. If anything fails, the one you had stays or comes back.
- It is not done during a live, from another device, in a folder that other users can write in, or on a server.

If that key were stolen, a false version could pass for a good one. If you notice something strange, report it as above.

## What it does not protect

- Programs that already run on your computer with your user can use the app: they can also read your files.
- Without HTTPS in front, the password and the code of the remote control travel unencrypted. On the internet, always use a proxy, and
  the remote control only on a wifi you trust.
- Custom CSS and rules are trusted: import only backups of your own.
- “Press keys” types in whatever window is in front.

## What it stores

On your device only: settings, history, points (number, @username, nick and total) and the files you upload. The passwords of
OBS, Minecraft and Streamer.bot and the permissions of Spotify and VTube Studio are in separate files, which only your user can read on
Linux and which never go into the backup. Neither do the addresses of your webhooks,
TikTok's visitor cookie and the secret from which the overlay links
come. Where each file is: [ARCHITECTURE.md](docs/ARCHITECTURE.md#7-deployment). The app never asks for your TikTok password or stream key.

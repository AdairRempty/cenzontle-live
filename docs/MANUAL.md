# User manual

[Español](es/MANUAL.md)

How to get things done, step by step. What each option means is in the app's own **Help**, at the bottom of the menu.

- [Your first live](#your-first-live)
- [How to…](#how-to)
- [Something does not work](#something-does-not-work)
- [For those who like commands](#for-those-who-like-commands)

## What you need

- Windows 10 or 11, 64-bit Linux (Ubuntu 22.04, Debian 12 or later), or Android 6 or later.
- A TikTok account that can go live. No password and no stream key.
- To show overlays: TikTok LIVE Studio, OBS or any program that accepts links.

## Your first live

The numbers in the picture are those of the steps.

![The panel, with the username, the test of the voice, the overlays and the pretend gift marked](first-live.webp)

1. Open the program. The panel opens. If Windows shows a warning, [read this first](#windows-says-it-protected-your-pc).
2. Type your username and press **Connect**. You can do it before going live: it waits for you.
3. In **Voice**, press **Test voice**. If you want a more natural one, download it right there.
4. In **Overlays**, copy the link of the one you want and add it to your program:
   - TikTok LIVE Studio: a “Link” source. It does not accept links with an IP; the panel copies them ready for it.
   - OBS: a “Browser” source.
5. Open **Test without going live** and send yourself a gift: you should hear it and see it.

If you lose the panel, open the program again and it takes you to it.

On Windows the panel has a window of its own, apart from your browser. When you close it, the app asks whether to
[keep reading in the background or quit](#choose-what-closing-the-window-does). In the background it takes far less, and
its icon stays by the clock: its menu opens the panel, moves it to your browser, mutes or quits. On Linux the panel is a tab
of your browser, and closing it does not stop the app. **Quit the app**, in the panel, does it on any computer.

## How to…

### Use it from your phone

![Live, voice, games and settings on the phone](phone.webp)

- **Only Android, without a computer:** install the APK.
- **As a remote control:** open the app on the computer with `cenzontle-live --password "at least 8 characters"`. On
  the phone, on the same network, open the computer's IP and the port, for example `http://192.168.1.20:8765`, and
  type the password. Only on a network you trust: the password is not encrypted.
- **From anywhere:** put it on a server, as explained in [this guide](HOSTING.md).

### Read less when there are too many people

In **What is read aloud**, choose who is read, turn off joins and likes, and limit the length of messages.

![What is read aloud, for followers and whoever has gifted](read.webp)

Joins are announced only when that person does something, such as writing or liking. To hear every one, turn off **Only if
they interact**, under **Joins**.

When it cannot keep up, the app helps by itself: it speaks a little faster, gifts go first, and chat that has waited more
than a minute is skipped. The same message sent again within a minute is read only once.

### Keep the chat clean

Choose a moderation level in **What is read aloud**. Click a message to block that person or a word. You can also let
your moderators use `!skip`, `!mute` and `!block`.

<img src="block.webp" width="400" alt="What shows on clicking a message: block, skip, block a word and the voice of that person">

### Make a gift do something

**Alerts** › new rule › choose the gift › **Add action**: a sound, an image, a phrase, a scene in OBS, a VTube Studio
hotkey, keys in your game, a Minecraft command, a Streamer.bot action, a counter or the wheel. With **Only for** in that
same list, the rule applies only to your followers, subscribers, fan club, gifters or moderators.

To greet people, choose **First message** or **Join**. With someone's username, it is only for that person. **Wait before
repeating** can be for everyone or for each person, so that nobody repeats a command all the time.

The overlay **What each gift does** shows your rules to the audience. It fills itself in with those of the wheel and the
counters; for the others, write it in **What the audience reads**.

![A rule for the Galaxy gift, with an alert, a phrase and a Minecraft command](rule.webp)

**Sound of each moment**, in the same section, is for everything else: goals, new followers, the giveaway, the wheel and more.
It can sound along with the voice or instead of it, with **Without the voice**. If you choose several, they take turns, at
random or in order, and the tone can vary a little so that the same one does not get tiring. The app brings eight sounds of
its own, which you can use in your live without crediting anyone.

Your sounds and images are uploaded in the same section: sounds, such as MP3 or WAV, and PNG, JPG, GIF or WebP images, up to 20 MB each. An alert can also show an MP4 or WebM video.

To press keys (Windows only), write their names joined with `+`, such as `w`, `space` or `ctrl+f5`. The ones with a name
are `space`, `enter`, `esc`, `tab`, `backspace`, `delete`, `insert`, `home`, `end`, `pageup`, `pagedown`, `left`, `up`,
`right`, `down`, `shift`, `ctrl`, `alt` and `f1` to `f12`. They can be held down for up to 10 seconds.

### Use Streamer.bot

With it, a gift can do anything [Streamer.bot](https://streamer.bot) knows how to do.

1. In Streamer.bot: **Servers/Clients** › **WebSocket Server** › **Start Server**. Tick **Auto Start** so that it is always on.
2. In **Alerts** › **Streamer.bot**, press **Connect and read actions**. The password is only needed if you turned on its
   authentication.
3. In a rule: **Add action** › **Streamer.bot**, and choose one of your actions.

The action receives what happened as arguments, such as `%nick%`, `%message%`, `%gift%`, `%count%` and `%diamonds%`.
[All of them](API.md#streamerbot).

### Play with your viewers

In **Games**: timer, goals, giveaway, poll, chat games, counters, wheel, duel, auction and points. Add the overlay of the one you use so that
they can see it.

![Wheel, duel between two teams, auction and points](games.webp)

A goal can be of diamonds, likes, new followers or up to six gifts, such as 50 roses and 3 galaxies.

**Chat games** are a hidden word, jumbled letters, a number from 1 to 100, quick sums or questions of your own. Whoever types
the answer first wins, and earns points if they are on. Another round starts by itself, and it stops after five that nobody
answers. With your own words, only yours come out.

In the **marble race**, whoever types the word gets a marble, up to 30. Press **Start the race** when you like.

For a **prediction** (“Will I beat this boss?”), open a poll. When you know the result, open **Was it a prediction?** and choose
the right answer: whoever chose it earns points. Taking part is always free, so nobody can lose any.

In **Points** you see everyone, find someone by nick or @username, and give or take away with a click. If an action paid with
points cannot be done, such as an OBS scene with OBS closed, they are given back.

If the app closes in the middle of a live, open it again: figures, goals, timer, giveaway, poll, duel and auction go on
where they were. The timer does not run while the app is closed.

A counter can be for deaths, wins or push-ups. It is changed in the panel, on the phone or by a rule. If you allow
moderators' commands, they type `!deaths` to add one, `!deaths -` to take one away and `!deaths 5` to leave it at 5.

The timer grows with gifts, likes and followers. You can also add or take away minutes, or type the exact time that is left.

### Let them request songs

**Songs** works as a list from the start. To send them to your Spotify you need Premium and to follow
[these steps](SPOTIFY.md), once. Keep its sound out of your live: neither Spotify nor TikTok allow streaming it.

![The song that plays, the list and how to request](songs.webp)

### Have everything ready for each kind of live

In **Settings** › **Profiles**, save what you have now with a name, such as “Singing”. Later you go back to it with **Use**.
Who and what you block, your connections with other programs and your counters are the same in all of them.

### Try everything without being live

Open **Test without going live**. The buttons send a pretend gift, follower or message, and nothing counts for rankings
or goals. To try a command, such as `!song Hey Jude` or `!points`, type it in **Voice**, in the box next to **Test
voice**, and press **Chat**: the app answers as it would in a live. The gift jar, the fireworks and the hearts have their own
**Try** in **Overlays**.

### Change how an overlay looks

In **Overlays**, the settings next to each one change its size, its place and its colors. In the chat you also choose
what shows, how many lines, and whether messages disappear after some seconds. It changes at once: there is no need to
paste the link again. **Look** changes all of them together.

If the box you give it in your streaming program is small, the letters shrink until everything fits. The chat keeps its size and
shows fewer lines.

![The settings of the chat overlay: size, place, lines and what it shows](overlay-look.webp)

### Put several overlays in one link

Every link you add is one more page open in your streaming program. With **Several in one link**, the first one in
**Overlays**, there is a single page for all of them, and it takes less memory. The other links keep working the same. Those with nothing to
show are not even loaded until they have something.

1. Open its settings and tick the overlays you want. Each one gets a free place, away from the shaded parts
   if it fits: those are more or less what TikTok covers on a phone.
2. Drag them to move them, or by their corner to change their size. Pressing one shows its settings, with sliders that do the
   same as dragging.
3. Copy the link and add it once. In OBS, give the source the **Width and height** chosen there, such as 1080 × 1920.

![Choosing the overlays and dragging them into place](one-link.webp)

What you change later shows at once, without pasting the link again. Changing **Width and height** places them all again. The
“Audio” overlay goes apart, with its own link.

### Choose what closing the window does

The app asks each time: **Keep reading in the background** or **Quit the app**. Tick **Always do this** so that it does not
ask again. It can be changed in **Settings** › **When I close the window**.

![Settings: languages, window, keyboard shortcuts and backup](settings.webp)

On Android it asks when you leave with “Back” during a live. The home button and turning the screen off never close it.

### Use keyboard shortcuts

On Windows, tick **Settings** › **Keyboard shortcuts** and open the app again. They work from any window: Ctrl+Alt+P pauses,
S skips, C clears and M mutes. For a Stream Deck, use [commands](#for-those-who-like-commands).

### Move to another computer

**Settings** › **Save a copy**. On the other computer, **Restore a copy** in the same place. It takes your settings and
everyone's points. It does not take passwords, Spotify's permission, sounds, images, voices or the history.
Nor the addresses of your webhooks, because whoever has one can use it: on another computer, type them again in your rules.

### Update or remove it

When there is a newer version, the panel says so when the app opens, with a button to its page. It never installs anything by
itself. If you do not want it to look, untick it in **Settings** › **Updates**. The one from the Microsoft Store is updated by
the Store.

To update the others, close it and replace the file with the new one: your settings stay. To remove it, close it and delete the
program and these folders:

| | Windows | Linux |
|---|---|---|
| Settings, points, history and your files | `%APPDATA%\cenzontle-live` | `~/.config/cenzontle-live` |
| Downloaded voices | `%LOCALAPPDATA%\cenzontle-live`, or `%ProgramData%\cenzontle-live` if your user name has accents | `~/.local/share/cenzontle-live` |
| Voice engine and the panel's window | `%LOCALAPPDATA%\cenzontle-live` | In the one above |

To open one on Windows, paste its name in the address bar of any folder. On Android, uninstall the app.

## Something does not work

Find what you see. The words between quotes are the ones the app shows, in the panel's chat or in a notice.

| About | |
|---|---|
| [Connecting to your live](#connecting-to-your-live) | It does not connect, TikTok wants to check something |
| [Warnings when installing it](#warnings-when-installing-it) | Windows, antivirus and Android |
| [The voice](#the-voice) | It is not heard, or it has the wrong accent |
| [Overlays](#overlays) | The link is not accepted, or nothing shows |
| [Songs and Spotify](#songs-and-spotify) | |
| [Opening and closing the app](#opening-and-closing-the-app) | Opening it twice, the port |
| [On the phone](#on-the-phone) | Password, the voice stops |
| [Settings and other programs](#settings-and-other-programs) | Something looks as if it was not saved, OBS |

### Connecting to your live

#### What each state means

| You see | It means | What to do |
|---|---|---|
| “Live now” | It is connected and reading your live | Nothing |
| “Not live” | The username is right, but that account is not live yet | Nothing. It looks every 45 seconds and connects by itself |
| “Connecting…” | It is calling TikTok, or trying again after a cut | Wait. It tries again by itself, at most a minute apart |
| “Disconnected” | It follows no live | Press **Connect** |

#### “That user does not exist on TikTok.”

**Why:** TikTok found nobody with that username.

**What to do:** type the one that comes after the @ in your TikTok profile. It is not the name in large letters: that one
can have spaces and emojis. Then press **Connect** again.

#### It says “Not live”, but you are live

**Why:** TikTok takes a moment to announce a live, and the app looks every 45 seconds.

**What to do:** wait a minute. If nothing changes, check that the username is that of the account that is live now.

#### “TikTok wants to check that a person is there.”

**Why:** TikTok gives every visitor a small note, called a *cookie*, to recognise them the next time. The app needs one to
be let in, like any browser. Now and then TikTok wants to see a person before giving it. It is nothing about your account,
and you did nothing wrong.

**What to do:**

![The notice, with the Open TikTok button](person.webp)

1. Press **Open TikTok**. TikTok's real page opens in a small window.
2. If TikTok asks for something, such as moving a piece of a puzzle, do it.
3. The window closes by itself and the app connects.

**You do not need to sign in.** That note does not say who you are and gives no access to your account. It is the only
thing the app takes from that window, and the rest is deleted when it closes. The app keeps the note for the next times,
so you should not see this every day.

**If it keeps appearing:** leave the app open, because it keeps trying by itself. Try again later, or from another network,
such as your phone's data. TikTok decides: this does not always work, and TikTok's rules might not allow reading a live
this way.

**If there is no button:**

- On Linux you need Chrome, Chromium, Edge or Brave installed. Install one and reload the panel.
- On a server there is no screen to show the page on. The app only keeps trying. If it does not get through, open the app
  on your own computer or phone, or try another provider.

**If you use the phone as a remote control,** the window opens on the computer.

#### “Lost the connection to TikTok.” or “No connection to TikTok.”

**Why:** your internet failed for a moment, or TikTok closed the connection.

**What to do:** nothing, it comes back by itself. If it happens a lot, check your connection.

#### “…it may be limiting this connection”

**Why:** TikTok received too many requests from your network, or does not trust it.

**What to do:** close other programs that read your live and wait a few minutes. If you use a VPN, try without it.

### Warnings when installing it

These warnings are normal with a program that is new and not signed. Signing means paying a company to vouch for who makes
it. **Never turn your protection off for this app.** Check that your file is the official one and allow only that file.

#### Is my file the official one?

1. Download it only from [the project's Releases page](https://github.com/AdairRempty/cenzontle-live/releases) on GitHub.
2. To be surer, compare its fingerprint, a long number that changes if anyone touches the file. Next to the downloads is
   `SHA256SUMS.txt`, with the right one for each file.
   - Windows: open PowerShell and type `Get-FileHash "$HOME\Downloads\cenzontle-live-windows-x64.exe"`
   - Linux: in the folder with both files, `sha256sum -c --ignore-missing SHA256SUMS.txt`

If it is the same, the file is the official one. Capital letters don't matter. If it is different, delete it and download
it again.

#### Windows says it protected your PC

**Why:** Windows does not know who made the program and few people have used it yet.

**What to do:** press **More info** and then **Run anyway**. If that button is not there, that computer has a stricter rule,
such as Smart App Control or one from a school or a company, which takes no exceptions. Use the app on another device.

#### The antivirus blocks or deletes it

**Why:** some antivirus programs are wary of whatever is new, and of programs that can press keys, as this one does if you
ask for it in a rule.

**What to do:** [check the file](#is-my-file-the-official-one). If it is the official one, allow only that file in your
antivirus and, if it lets you, report the mistake. If it is not the same, delete it.

#### Android or Google Play Protect warns

**Why:** the app does not come from the Play Store, so Google does not know it.

**What to do:** Android first asks permission to install apps from your browser: allow it for this once. If Play Protect
warns, open the details and choose to install anyway. You can take the browser's permission away afterwards. Leave Play
Protect on.

### The voice

#### It connects, but nothing is heard

Look at this, in order:

1. Are **Pause** or **Mute** on, at the top of the panel?
2. Press **Voice** › **Test voice**. If it sounds, the voice is fine: check who is read in **What is read aloud**.
3. If it does not sound, check the volume in **Voice**, and the volume and output of your computer.

If you see **“Could not play the audio…”**, the computer has nothing to play it on: connect speakers or headphones. On
Linux one of these packages is needed: `pipewire`, `pulseaudio-utils` or `alsa-utils`.

#### You hear it, but your viewers do not

**Why:** your streaming program is not capturing the sound of the computer.

**What to do:** capture it in that program, or add the “Audio” overlay and tick **Voice** › **Voice plays through the
“Audio” overlay**.

#### “The voice is playing on this computer because the “Audio” overlay is not open.”

**Why:** you asked for the voice to go through that overlay, but no program has it open. So that nothing is lost, it plays
here.

**What to do:** add the link of the “Audio” overlay in LIVE Studio or OBS, or untick that option in **Voice**.

#### It reads with another accent or in another language

**Why:** the computer has no voice in the language of your live, so it uses the closest one it has.

**What to do:** first check **Settings** › **Stream language**. Then, in **Voice**, download one of your language. They are
free and work offline. On Windows you can also press **Add free Windows voices**.

#### “There is no voice in your language.”

**What to do:** the same: download one in **Voice**. On Linux, `sudo apt install espeak-ng` adds a robotic one.

#### “Could not download…”

| What comes after | What to do |
|---|---|
| “Could not reach…” | Check your internet. An antivirus, or the network of a school or a job, may block GitHub or Hugging Face, where the voices are |
| “too many downloads at once from your network…” | Wait a few minutes and press download again |
| “the file arrived damaged or was modified” | It was thrown away to protect you. Download it again |

**“Downloadable voices are not available for this processor.”** They work on 64-bit Windows and Linux with an Intel or AMD
processor, and on 64-bit ARM Linux. Use one of your system's.

#### “The voice “…” is damaged: delete it and download it again.”

**What to do:** exactly that, in **Voice** › **Download more voices**.

#### It says a foreign name in an odd way, or “Someone”

**Why:** in Spanish and English, the voice reads Japanese, Chinese, Korean, Cyrillic, Greek, Arabic and Hindi letters by how they
sound. It is an approximation: tones are lost, Arabic does not write its vowels, and many Japanese names can be read in several ways.
With other alphabets, such as Thai, it says “Someone” and skips that part of the message. On screen everything still shows as it is.

**What to do:** for someone who comes often, add their name in **Phrases** › **Pronunciation** with how it sounds, or give them a
voice of their language by clicking one of their messages. To skip all of them, untick **Settings** › **Languages** › **Read names
and messages in other alphabets**.

### Overlays

#### LIVE Studio says “Enter a valid URL”

**Why:** LIVE Studio does not accept links with numbers, such as `127.0.0.1`.

**What to do:** in **Overlays**, choose **The links are for: TikTok LIVE Studio** and copy the link again. It goes through
nip.io, a public name that leads back to your own computer. What you stream does not pass through it.

#### LIVE Studio accepts the link but shows nothing

1. Is the app open? Overlays come from it.
2. Some overlays are empty until something happens. Send yourself a gift in **Test without going live**.
3. Your router may block names that lead to your own computer. Change its DNS, or your computer's, to 1.1.1.1 or 8.8.8.8.

#### An overlay is frozen, or stopped working

**Why:** the streaming program kept an old page, or the link changed: that happens if you press **Change links** or open the
app on another port.

**What to do:** copy its link again and replace the old one.

#### An overlay does not show on another computer

**Why:** by default the app only answers to its own computer.

**What to do:** open it with `--lan` and, in the link, change `127.0.0.1` to the IP of the computer with the app.

### Songs and Spotify

#### “redirect_uri: Not matching configuration”

**Why:** Spotify only goes back to addresses written in your Spotify app, and this one is missing or is not identical.

**What to do:** in **Songs**, press the copy button next to the address. Paste it in your Spotify app › Settings › Redirect
URIs, press **Add** and then **Save**.

#### Other messages

| You see | What to do |
|---|---|
| “Open Spotify and play something.” | Spotify only takes songs while something plays on one of your devices |
| “Spotify requires a Premium account.” | It is Spotify's rule. Without Premium, use Songs as a list |
| “Add your account under “User Management” in your Spotify app.” | The account that plays is not the one that created the app: add it there |
| “Spotify asks to wait a while.” | Too many requests in a row. It continues by itself |
| “Spotify requires HTTPS…” | You opened the panel by IP. Open it on the app's computer or through your domain |
| It stopped working after months | The permission lasts 6 months: press **Connect Spotify** again |

The whole guide, with every step: [Connecting your Spotify](SPOTIFY.md).

### Opening and closing the app

#### You open it again and no second one appears

**Why:** there is only one at a time, so that messages are not read twice. Opening it again shows you the one that was open.

**What to do:** nothing. That is the way to find the panel if you closed it.

#### You closed the window and it keeps reading

**Why:** you chose to keep it in the background. That way the window does not use memory while you stream.

**What to do:** to close everything, use **Quit the app**, at the end of the panel's menu, or **Quit** in the menu of the
icon by the clock. On Android, **Close** in its notification. To quit always with the window, change **Settings** › **When I
close the window**.

#### “Another program is using port 8765”

**Why:** the panel and the overlays use a kind of numbered door of your computer, and another program has it.

**What to do:** close that program, or give the app another number: `cenzontle-live --port 8770`. On Windows, make a shortcut
to the program, open its **Properties** and add ` --port 8770` at the end of **Target**. Then copy your overlay links again,
because the number is part of them. With Spotify, also [add the new address](SPOTIFY.md#if-something-fails).

#### “The app is not responding. Was it closed?”

**Why:** the panel is only a page. The app that answers it was closed, or that device lost the network.

**What to do:** open the app. The page comes back by itself.

### On the phone

#### It asks for a password

**Why:** the app was opened with one, so that nobody else on your network can control your live.

**What to do:** type the one you put after `--password`. It is not TikTok's. After 10 mistakes you see **“Too many attempts.
Wait a minute.”**: wait and try again. If you forgot it, close the app and open it with a new one.

#### “The panel can only be opened from the computer the app runs on.”

**Why:** the app was opened without a password. For your safety, then only its own computer can control it.

**What to do:** close it and [open it with a password](#use-it-from-your-phone).

#### The page does not open at all

Check that the phone and the computer are on the same Wi-Fi, that the app is open, and that you typed the computer's IP with
`:8765` at the end. If Windows asked whether to allow it on the network, the answer has to be yes, for private networks.

#### The voice does not play on the phone

1. Turn on **Voice** › **Voice on this phone**. Phones ask for a tap before a page can make noise.
2. Check the phone's media volume.
3. If you see **“Nobody is listening…”**, no device has it on yet.

#### The voice stops

**Why:** the browser goes to sleep with the screen off or when you change app.

**What to do:** keep the page in sight, or use the Android app, which keeps reading with the screen off. If Android closes
it, allow it to use the battery without restrictions, in the phone's settings for the app.

### Settings and other programs

#### A setting looks as if it was not saved

**Why:** at that moment the page could not reach the app, because of the network or because it was closed. If you see **“The
app is not responding. Was it closed?”**, that change is not saved yet.

**What to do:** wait until it connects again. The panel of the computer then saves the change by itself, if you left it
open. The phone page goes back to what is really saved: make the change again there. There is no save button: each change
is saved when you make it.

#### “Check the highlighted fields.”

**What to do:** the panel takes you to a box with a number that is missing or not valid. Fix it and everything is saved.

#### OBS does not connect

**What to do:** you need OBS 28 or later. In OBS: Tools › WebSocket Server Settings › Enable. Copy the password from “Show
Connect Info” and paste it in **Overlays** › **OBS**.

#### Streamer.bot does not connect

**What to do:** in Streamer.bot, check that **Servers/Clients** › **WebSocket Server** is started, and that its address and
port are those in **Alerts** › **Streamer.bot**. If it says the password is missing, copy the one written there.

#### A gift is said in another language

**What to do:** give it a name in **Gifts**.

![Finding a gift and changing how it is said](gifts.webp)

### It is not here

[Tell us](https://github.com/AdairRempty/cenzontle-live/issues) what you did and what the app said. Never post passwords,
keys or links from the panel.

## For those who like commands

None of this is needed for normal use. On Windows, put the name of your file instead of `cenzontle-live`.

| When opening it | |
|---|---|
| `cenzontle-live username` | Connects to that live, without opening the panel |
| `--port 8770` | Another port. The usual is 8765 |
| `--lan` | Other computers on your network can open the overlays, but not the panel |
| `--password "…"` | Also the panel, with that password of at least 8 characters |
| `--no-voice` | Nothing is read: only overlays and alerts |
| `--server` | For a computer without speakers. It needs a password: see [the guide](HOSTING.md) |
| `--bind 127.0.0.1` | On which address of the computer it answers |

| While it is open | |
|---|---|
| `--command skip` | Sends an order to the app: from a Stream Deck, a shortcut or a script. With a password, add `--password` |

The orders are `pause`, `mute`, `skip`, `clear`, `connect`, `disconnect`, `reset`, `quit`, `timer`, `timer-more`, `timer-less`,
`timer-reset`, `winner`, `raffle-remove`, `poll-close`, `poll-remove`, `wheel`, `duel-end`, `duel-remove`, `auction-end` and
`auction-remove`. With OBS connected, also `obs-clip`, `obs-stream`, `obs-stream-stop`, `obs-record`, `obs-record-stop` and,
with a name, `"obs-scene Game"`, `"obs-show Camera"`, `"obs-hide Camera"` and `"obs-mute Mic"`. What each one does is in the
[API](API.md#commands).

| Without opening it | |
|---|---|
| `--test "Hello"` | Says it and shows the memory used. Also with `--voice`, `--language en` and `--save hello.wav` |
| `--voices`, `--catalog` | The voices you have, and the ones you can download |
| `--download en_US-…` | Downloads one of them |
| `--licenses`, `--help` | |

| Environment variable | |
|---|---|
| `TTS_PASSWORD` | The same as `--password`, without leaving it in sight of other users of the computer |
| `TTS_BEHIND_PROXY` | `1` if only a proxy on another machine or container can reach the app: it is believed about who asks |
| `PORT` | The same as `--port` |
| `APPDATA`, `LOCALAPPDATA`, `ProgramData` (Windows); `XDG_CONFIG_HOME`, `XDG_DATA_HOME` (Linux) | Where the folders of the app go. With others, a second copy can be open, with its own settings and another port |

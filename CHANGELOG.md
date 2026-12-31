# Changelog

[Español](docs/es/CAMBIOS.md)

The format follows [Keep a Changelog](https://keepachangelog.com/en/1.1.0/) and the versions
[Semantic Versioning](https://semver.org).

## [1.2.5] - 2026-12-31

### Added

- **The overlay link is pasted only once.** If LIVE Studio or OBS open before the app, the overlay waits and appears by itself. Paste it one
  last time with this version open.
- **Your own buttons**, in **Alerts**: a sound, an alert or anything a rule does, with one tap. They are under the chat, on the phone, in the
  keyboard shortcuts and in `--command "button <name>"`. With many, they have a search.
- Rules can be turned off, duplicated and tried one by one. A message can be read again, and an alert shown again.
- Giveaways can close their entries, open them again and list who won. Polls can close by themselves and say what was voted the most. The
  timer can have a limit.
- **Undo** for what is removed or replaced: rules, reminders, counters, points, profiles and an imported copy.
- Profiles say which one is in use and whether it has changes. They are on the phone too.
- A song can be put next, and its overlay can show the next three. A reminder can wait until someone writes.
- A voice download says how much it weighs, shows a bar and can be cancelled.
- The help has pictures of the steps, such as those of LIVE Studio and Spotify, and a search. The program weighs about 1.3 MB more for them, and
  uses no memory until you open a topic.

### Changed

- **The editor of the main overlay is new.** By a corner everything grows, letters too; by a side, only the width. Letters, place and width
  can also be typed. It can be undone, aligned, fixed in its place, and it sticks to the edges and to the others. What you had placed looks
  the same until you move it.
- The app says what was silent before: when the voice is muted or paused, what is not read and why, a rule that would never be used, colors
  that are hard to see, and files that could not be read or saved.
- What is running shows in the menu, and Minecraft is now in **Alerts**.

### Fixed

- In the editor, the highlight of a piece went over the top bar when scrolling.
- Rules for a goal ignored the effects, the timer and the counters.
- Two urgent messages in a row were heard in the wrong order.
- Several notices only came out in English.

If you go back to 1.2.4, your buttons do not work there, the rules you turned off turn on again, and the pieces lose their exact letters.

## [1.2.4] - 2026-12-30

### Added

- The wheel, duels, auctions, polls, giveaways, chat games, the marble race and the battle scoreboard can be **animated**: birds that pull a
  rope or race for votes, a wheel with lights, a gavel, a podium. They come simple, which uses the least memory, and it is changed in
  **Games**. Each one takes up to 15 MB more in OBS.
- **Points can be spent on more things**, ready with one click: a message on screen, the wheel, a sound, a minute more on the timer, fireworks
  or hearts. Songs can have a price too, given back if they will not play.
- Commands for the chat, with the answer on the screen: `!top`, `!shop`, `!give @ana 50`, and `!points` with their place.
- Two new actions for any rule: add time to the timer, and fireworks or hearts.

### Changed

- In a rule for a command, `{message}` no longer includes the command: with `!say hello`, it is “hello”.
- In the main overlay, the frame is around what is seen, and not around the empty space next to it: it can be dragged to any edge, and by a
  corner it grows as a whole. What was already placed stays where it was until it is moved.
- The backup says **Export** and **Import**, and asks whether to include your personal information, instead of who it is for.

### Fixed

- Closing the app just as TikTok's window opened could leave that window, or its data, behind.
- Opening a section just as the panel loaded could leave it half filled.
- On Windows, very rarely, something that arrived at the wrong instant was lost, and that connection of the app was cut.

## [1.2.3] - 2026-12-28

### Added

- With eight rules or more, they are kept in sections, the cheapest first, and can be searched. Closed, each one says what it does.
- **My files** can be searched too, and comes little by little. Pressing **Listen** again stops the sound.
- The backup can also take your sounds, images and videos. It asks if you want everything or only the settings, when saving it and when
  restoring it.
- A copy **for someone else**, without your username, your accounts, who you block, your profiles or the points. Whoever restores it keeps
  their own.
- The Discord of the community, in **Help**.

### Changed

- The panel no longer stutters with many rules and sounds. With 100 rules and 300 sounds, each change takes 5 ms instead of 212.

## [1.2.2] - 2026-12-27

### Added

- **Layers** in the main overlay: a list where the first one is in front of the rest. Drag them, or use the arrows, to choose which one
  goes over which. Each one can also be hidden without losing its place.

### Changed

- **Several in one link** is now the **Main overlay**: it comes first in **Overlays**, open and with its link in sight. The ones apart are
  below, folded away in **One link for each overlay**. The links you already use keep working.
- The main overlay is easier to arrange: overlays are added from one list, removing one can be undone, and the preview shows a faded
  example of those with nothing to show yet. The arrow keys move the chosen one, and with Shift, further.
- Overlays are stretched by any corner or side, and their letters grow and shrink with them, also in the chat. **Letter size** changes them
  apart. If you already used **Several in one link**, look at it once: some letters may have changed size.
- In the preview, the shading was measured again on real lives: the chat of TikTok starts lower, and phones cut off the sides, where nothing
  is placed anymore. Each part says what it is, and the shading can be turned off.
- The welcome guide puts the chat, the alerts and the goal in the main overlay, with a single link to paste.
- In the gift jar, the more a gift is worth, the more room it takes. The most expensive ones fill more than half of its width, and push the
  small ones aside.

### Fixed

- In **Several in one link** at 1920 × 1080, the credits and the fireworks were ticked but did not show up, nor were they saved.
- In **Several in one link**, an overlay under others, such as the credits, could not be moved. Now you choose it in **Layers**.
- **Try**, pressed right after turning on an effect, said that it was off. While it is off, it can no longer be pressed.
- In **Several in one link**, the credits and the marble race did not change size with their box, and part of them was cut.
- In **Several in one link**, the song, the wheel and the credits kept taking memory in your program after they had finished.
- In the word filter, going back to **Choose** in **+ Language** gave an error.
- The gifts that arrived while the jar was behind another window stayed in the air, without falling.

## [1.2.1] - 2026-12-26

### Changed

- **Your own sounds and images** are uploaded right where you choose them, with **Upload mine**, and are chosen by themselves. **My files**
  keeps them apart, with a small picture of each and which ones are in use. Files can also be dragged there.
- The welcome guide can be opened again from **Settings**.

### Fixed

- The volume of the voice also turned the alerts down. Now the sounds have their own, in **Alerts** and on the phone. After updating,
  everything is as loud as it was until you move it.

## [1.2.0] - 2026-12-26

The same as its trial version, explained below. The main things since 1.1.1: the chats of Twitch, YouTube and Kick, control from any phone,
ready-made looks, a guide for the first time, credits at the end, a battle scoreboard, how to take care of your account, and a new
licence: the GNU GPL.

## [1.2.0-rc.1] - 2026-12-26

### Added

- **Twitch, YouTube and Kick**: their chats are read too, alone or together with TikTok's. All it takes is your username in the new
  **Settings** › **My accounts**. Each platform can have its own voice and who is read, and with several each message carries the
  drawing of its own, in the panel and in the overlay. They are not official ways of reading: they may stop until the app is updated.
- **Settings** › **Remote control**: control the app of your computer from any phone on the same wifi. Point the camera at the
  drawing, or let the Android app find the computer. It is off until you turn it on.
- **Ready-made looks** in **Overlays** › **Look**: Classic, Night, Sea, Neon, Retro, Pastel, Paper and Comic. One click and every
  overlay matches, and another one goes back to how it was.
- **A guide for the first time**: your username, the voice, what it reads and what it never does, the look, the chat on your live, an
  alert for gifts and a goal. Each step can be skipped, or all of them, and it opens again from **Help**.
- **Credits at the end**, a new overlay: the names of who gave, subscribed, followed, shared and moderated go up like in a film, with your
  goodbye. They start with a button in **Games**, a keyboard shortcut, or by themselves when the timer ends. Whoever you block never shows.
- **Battle scoreboard**, a new overlay for TikTok battles: the points of each side, the time left and who is helping you the most. It appears
  and leaves by itself. It still has to be seen in a real battle: if something does not match, please open an issue.
- **Take care of your account**, in the help and the manual: what lowers the risk of a penalty, and how the app reads your live.
- An [accessibility statement](ACCESSIBILITY.md), with every page checked on each change, and a [code of conduct](CODE_OF_CONDUCT.md).

### Changed

- **New licence: the GNU GPL, version 3 or later.** The app is now open source. Whoever gives it to someone else, changed or not, has to
  give them the code too, under the same licence. Versions up to 1.1.1 keep the one they came out with.
- The terms, the help and the wheel now say it: the games are for fun, not for gambling.
- The username is now in **Settings** › **My accounts**. At the top you see which accounts are on and how each one is going.
- API: events made by a person bring `platform`, and `/panel` brings `platforms`.
- The Android app on its own no longer shows what needs an overlay: timer, poll, marble race, counters, wheel, duel, auction and the
  chat games that are not said aloud.

### Fixed

- On Android, the button to open TikTok also works from the settings.

## [1.1.1] - 2026-12-26

### Changed

- **Settings** › **Updates** says which version you have. Before, only the end of the help did.
- After updating, the previous version is deleted once the new one has opened, so there are not two programs to choose from.

## [1.1.0] - 2026-12-26

Everything in its three trial versions, explained below. The main things since 1.0.1: profiles, chat games, predictions, counters, a
throne, a marble race, several overlays in one link, Streamer.bot, moderation in 20 more languages, names in other alphabets read
by how they sound, and an app that updates itself with one click.

### Fixed

- A trial version is only announced when it can already be downloaded.

## [1.1.0-rc.3] - 2026-12-26

### Added

- On Windows and Linux, the notice of a newer version updates the app with one click: it downloads it, checks that it was signed
  by its author, puts it in place and opens again as it was. Never during a live, and the previous version stays next to it. The
  Microsoft Store and Android keep updating their own.
- **Settings** › **Updates** can also tell you about trial versions. It is off until you turn it on.
- Moderation in 20 more languages, each with its own level: German, Arabic, Chinese, Korean, Czech, Danish, Finnish, French,
  Hindi, Hungarian, Italian, Japanese, Dutch, Norwegian, Persian, Polish, Portuguese, Russian, Swedish and Turkish. They are added in
  **What is read aloud** and do nothing until then. They do not block everyday words of the language of your live.
- On Windows, you choose the keys of each shortcut in **Settings** › **Keyboard shortcuts**. There are three new ones: the timer, picking
  a winner and spinning the wheel. They work right away, without opening the app again.
- **Restore the default settings**, in **Settings** › **Profiles**. It asks first, it can be undone, and who and what you block stays.
- The [manual](docs/MANUAL.md) explains how to set up every part with numbered pictures, for whoever has never used a program like this.

### Security

- On a server, many connections without a password could keep the owner out of the panel for a moment if their request arrived a little
  late. Now they do not share a place.

## [1.1.0-rc.2] - 2026-12-26

### Added

- When it opens, the app looks once on GitHub for a newer version and tells you, with a button to its page. In the
  Microsoft Store version, the button opens the Store. It never installs anything by itself, and it can be turned off in
  **Settings** › **Updates**.
- Close the app in the middle of a live, and on opening it everything goes on where it was: figures, goals, timer, giveaway,
  poll, duel and auction. If the power goes out, at most the last minute is lost.
- In Spanish and English, the voice reads names and messages in Japanese, Chinese, Korean, Russian and other Cyrillic languages, Greek,
  Arabic and Hindi by how they sound: “さくら” is “sakura”. It uses no more RAM, and can be turned
  off in **Settings** › **Languages**.
- **Try**, next to the gift jar, the fireworks and the hearts, to see them without waiting for a gift.
- Points: search by @username too, see everyone and not just 20, undo, −10 and +10 for each person, and the name of a single
  point (“1 coin”).

### Changed

- If TikTok wants to check that a person is there, the button to open its page shows after two tries instead of four.
- The backup leaves without the addresses of your webhooks, because whoever has one can use it. On the same computer they
  come back by themselves; on another, type them again.

### Fixed

- The voice got stuck on nicks and messages in another alphabet, such as Japanese, saying “Japanese letter” once for each one. Now it
  says how they sound, or calls whoever writes in an alphabet it can't read “Someone”. It also reads decorated nicks such as “ᴀɴᴀ”.
- Overlays in a small box were cut, above all songs and duels. Now the letters shrink until everything fits, and in **Several in
  one link** they also grow with their box.
- Points are given back if what they paid for could not be done, such as a scene with OBS closed.
- With many people, the points of some who had just taken part could be lost. Following again and again no longer gives points
  each time.
- A backup made with points turned off left them out.
- The word filter blocked harmless words such as “shiitake” or “Mitsubishi Pajero”, and let through “pu ta” or a word with letters of another
  alphabet that look the same.
- Gifts for a guest or a rival are shown with who they are for, and no longer count as yours. It starts after the first gift
  for you in that live, which is when the app can tell them apart.

## [1.1.0-rc.1] - 2026-12-26

### Added

- **Streamer.bot**: a rule can run one of its actions, with who did it and what as arguments. It is connected in
  **Alerts**, and its actions are suggested by name.
- When closing the window on Windows, or leaving with “Back” during a live on Android, the app asks whether to keep reading
  in the background or quit, and it can remember it.
- A **Settings** section in the panel and on the phone: languages, window, keyboard shortcuts and backup, which were spread
  over others.
- **Profiles**: everything set up for each kind of live, to change between them with one click.
- **Counters** of deaths, wins or anything else, by hand, from the chat or with a rule, and their overlay.
- **Chat games**: hidden word, jumbled letters, guess the number, quick sums and your own questions.
- **Predictions**: say which option of a poll was right, and whoever chose it earns points. Taking part is free.
- A **throne** for whoever sent the biggest gift, until someone beats it.
- **Several overlays in one link**, placed by dragging or with sliders, with the parts that TikTok covers shaded. With twelve of them, those with nothing to show are not
  even loaded: at rest they add 6 MB to the browser instead of 25.
- **Marble race** for up to 30 people from the chat.
- **Gift jar**, **fireworks** with the name for big gifts and **hearts** with the likes. They are off until you turn them on, and
  next to each one it says how much memory it needs.
- **Video** in alerts, MP4 or WebM.
- An overlay with **what each gift does**, which fills itself in from the rules.
- **A sound for each moment**, such as goals, followers or the giveaway, with the voice or instead of it. Several take turns,
  the tone can vary, and there are eight sounds included.
- Goals for up to six gifts, such as 50 roses and 3 galaxies. A goal that is reached shows who helped the most, and with
  `{nick}` its message names them.
- Rules only for followers, subscribers, the fan club, gifters or moderators; for someone's first message in the live; for
  one person; and with a wait for each person.

### Changed

- Lighter in the streaming program: the overlays open in it ask the app together. Nine of them at rest went from 5.6 % of a
  processor core to 0.1 %, and after 9 minutes, from 194 MB, still rising, to a steady 80 MB.
- Lighter in big lives: 20 % less CPU with a very fast chat, and the timer no longer wakes the computer every second.
- Up to 50,000 people in a giveaway or a poll, as in duels.

### Fixed

- “OBS or another program”, in Overlays, always showed in English.
- New Super Fans, which is what TikTok now calls the subscribers of a live, were ignored. They count as subscriptions.
- A gift streak was lost if the connection dropped before it ended.
- Questions from TikTok's question box were not read.
- After changing the address of the Minecraft server, commands still went to the previous one, and only the first wrong
  command was reported.
- In polls, giveaways, duels and commands, “si” did not count as “sí”. Accents no longer matter.
- When two people tied in an auction, the first in alphabetical order won instead of whoever got there first.
- If two people with the same nickname were in a giveaway, there was no way to know who had won.
- Testing a command during a live could put “Test” into the giveaway.
- A rule waiting to repeat also silenced the general one; and a rule for “Rose” could take the place of the one for “Rose
  Hand”.
- Points were charged for a wheel that was not going to spin.
- The word filter blocked “Kike” and numbers such as 455, and let through “pu.ta” or your own words written “m4la”. If the
  settings file was damaged, it was off until something was changed.
- Two repeated messages taking turns were read again and again.
- “no no no nos vemos” was read as “nononos vemos”.
- A moderator could block another one, or the streamer.
- With the panel open on two devices, one could undo what was changed on the other.
- What was just added in the panel could vanish if a change arrived from elsewhere at that moment.
- When not everything fit, the chat overlay hid the newest messages instead of the oldest.
- After typing another username during a live, the app kept following the previous one.
- Long names, large figures and long lists of songs pushed other things out of place, above all on phones; and names written
  from right to left turned the rest of the line around.
- Settings that could not be read when opening, or with a single value that was not understood, were replaced by the factory
  ones. Now everything valid is kept, with a copy of the previous file, and the panel says so. The same for points.
- With the disk full, uploading a sound destroyed the previous one with the same name, and settings and the summary of a
  live could be lost.
- On Linux and in the container, up to a minute of points and of the live was lost when closing.
- Sounds whose names have no Latin letters replaced each other.
- If an antivirus removed part of the voice engine, downloading a voice again did not repair it.
- The API took a body sent in pieces (chunked) for an empty one. It now answers 411.
- When TikTok suspended a live, the app kept trying as if the connection had failed.

### Security

- When a webhook failed, its full address, which may contain a key, was shown in the panel and the log. Now only the site is.
- “Change links” also ends the overlays and programs that were already connected with the previous ones.
- Another website open in the browser could cut the voice playing on the computer's speakers.

## [1.0.1] - 2026-12-25

### Fixed

- The button to quit and the memory in use were cut off at the bottom of the panel during a live.
- On Windows, the panel also says how much memory its own window takes.
- The pictures in the README showed error messages.

## [1.0.0] - 2026-12-25

The first public version. Compared with the .NET project it comes from, it is written from scratch in Rust.

### Added

- Reads chat, gifts, followers, subscriptions, likes, shares and joins aloud, with phrases that can be edited.
- System, robotic and more than 300 natural voices to download, labelled by what their licence allows.
- Menus in English and Spanish, and lives in English, Spanish or Portuguese, chosen separately.
- More than a thousand gifts with their name in Spanish, with plural and gender, and plurals in English.
- Eighteen overlays for TikTok LIVE Studio, OBS or any program that accepts links.
- Rules that join what happens with sounds, images, phrases, OBS, VTube Studio, keys (Windows), Minecraft, webhooks
  and the wheel.
- Timer, goals, giveaway, poll, wheel, duel between teams, auction, loyalty points and reminders.
- Song requests, as a list or with your own Spotify.
- Moderation by levels in each language, who is read, and commands for moderators.
- Control of OBS from the panel and the phone.
- Windows, Linux, Android and a web service in a container.
- Backup of settings and points.
- API with live events, commands and webhooks.
- When TikTok wants to check that a person is there, a button shows its real page in a small window, which closes by
  itself (Windows, Linux with a Chromium browser, and Android).
- The time of the timer can be set by hand, or changed by 1, 5 or 10 minutes.
- Only one copy open at a time: opening it again shows the one that was already open.
- Commands can be tried from the panel without a live, and songs that look nothing like the request are not added.
- Overlay links that TikTok LIVE Studio accepts, and settings for each overlay: size, place, colors, what shows and whether messages disappear.
- A guide to connect Spotify, and answers for when something does not work, in the manual and in the help.
- A package of the Windows program for the Microsoft Store.
- On Windows, a window of its own for the panel, apart from the user's browser, and an icon by the clock.

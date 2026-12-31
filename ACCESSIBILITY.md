# Accessibility

[Español](docs/es/ACCESIBILIDAD.md)

Cenzontle Live began by reading a chat with Windows' accessibility voices. We want anyone to be able to prepare and run their live with
it, also with a screen reader, only with the keyboard or with low vision. The goal is
[WCAG 2.2](https://www.w3.org/TR/WCAG22/), level AA.

## What there is

- **Keyboard:** everything in the panel can be used with it, and where you are is always marked. What is moved by dragging
  can also be moved with the arrow keys, buttons or by typing its place.
- **Screen readers:** buttons, fields and drawings have a name, and important notices are announced. New chat messages are not, because the
  app already reads them aloud.
- **Seeing:** letters have enough contrast, the pages can be enlarged with the browser's zoom, and nothing is told only by its color.
- **Hearing:** the **Subtitles** overlay writes what the voice says.
- **Movement:** the phone view removes its animations if your system asks for less movement.
- **Understanding:** short sentences, in English and Spanish, with a [step by step manual](docs/MANUAL.md) that describes its pictures.

## Where it is checked

| | |
|---|---|
| On every change | Every page of the panel, the phone view and the help, in both languages, with [axe](https://github.com/dequelabs/axe-core) in Chromium: `tests/accessibility.js` |
| Made for | The window of the app on Windows, Android 6 or later, and an up-to-date Chrome, Edge or Firefox |

An automatic check finds only part of the problems.

## What we know is missing

- It has not been tested thoroughly with NVDA, Narrator, TalkBack or other screen readers. **If you use one, your opinion is worth a lot.**
- The overlays move, and do not follow the system's request for less movement: they are drawn by the streaming program. The fireworks can
  bother people sensitive to flashes. They are off until you add them.
- The colors you choose for your overlays are yours: the app warns if they are hard to see, but does not stop you.
- TikTok's own page, when it wants to check that a person is there, does not depend on us.

## If something gets in your way

[Tell us](https://github.com/AdairRempty/cenzontle-live/issues/new?template=bug.yml), in English or Spanish: what you wanted to do, what
happened, and what you use, such as your screen reader or your browser. You don't need to know the cause. What keeps someone from using the
app is fixed before new features.

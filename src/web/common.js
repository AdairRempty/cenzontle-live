// What the panel, the phone view and the overlays share.
const options = new URLSearchParams(location.search);
/** The overlay links carry the key in `k`, and use it to request everything else. */
const withKey = url => options.has("k") ? url + (url.includes("?") ? "&" : "?") + "k=" + encodeURIComponent(options.get("k")) : url;

/** To write numbers as where the person lives: 1,234 in Mexico is 1.234 in Spain. */
const countryOf = language => navigator.language.startsWith(language + "-") ? navigator.language : language === "es" ? "es-MX" : language;

/**
 *  * Requests `path(version)` again and again and passes each response to `onArrive`. The app answers when
 *  there is something new, or after 20 s: that way news arrives instantly without asking in vain. `min`: ms
 *  between responses, so as not to paint hundreds of times per second.
 */
function follow(path, onArrive, { min = 0, onFail, pauseHidden } = {}) {
  let version = "", cut, interrupted = false, finishedOne = false;
  async function callback() {
    cut = new AbortController();
    interrupted = false;
    // Without a time limit, a single hung request would freeze the page forever.
    const deadline = setTimeout(() => cut.abort(), 30000);
    const start = performance.now();
    let wait = Math.max(min, 150);
    try {
      const r = await fetch(path(version), { signal: cut.signal });
      if (r.status === 401 && location.pathname !== "/overlay") location.reload(); // the session was closed: ask for the password
      if (!r.ok) throw new Error(await r.text());
      const d = await r.json();
      // Browsers slow down the timers of a tab in the background: after a long answer there is no need for one.
      if (d.v !== version || performance.now() - start > 1000) wait = min;
      version = d.v;
      await onArrive(d);
    } catch (e) {
      if (interrupted) wait = 0;
      else {
        version = ""; // the app is closed or there is no network: it keeps trying
        wait = 1000;
        onFail?.(e);
      }
    }
    clearTimeout(deadline);
    if (finishedOne) return;
    if (pauseHidden && document.hidden) await new Promise(r => document.addEventListener("visibilitychange", r, { once: true }));
    if (wait) setTimeout(callback, wait);
    else callback();
  }
  callback();
  return {
    /** Ask again now, without waiting for the app to answer. */
    hurry() { interrupted = true; cut.abort(); },
    stop() { finishedOne = interrupted = true; cut.abort(); },
  };
}

// ---- Voice ----
let playing = null, readingNow = 0, playedOne;
/** What the app sends in the "audio" module: a sound already made, or a text to read here. */
function play(d, language, { onEnd, onBlock } = {}) {
  // The volume or something else changed halfway through a message: it does not start again.
  if (d.speech && d.speech.n === playedOne) return;
  playedOne = d.speech?.n;
  // With two devices listening, the first one to end must not cut the last word of the other.
  if (d.speech || !(playing?.duration - playing?.currentTime < 1)) playing?.pause();
  playing = null;
  if (readingNow && readingNow !== d.speech?.n) speechSynthesis.cancel();
  readingNow = 0;
  if (!d.speech) return;
  const { n, read } = d.speech;
  if (!read) {
    if (!d.play) return;
    playing = new Audio(withKey("/audio/" + n + ".wav"));
    playing.onended = playing.onerror = () => onEnd(n);
    playing.play().catch(e => e.name === "NotAllowedError" && onBlock());
    return;
  }
  readingNow = n;
  const end = () => {
    if (readingNow !== n) return;
    readingNow = 0;
    onEnd(n);
  };
  readHere(read.text, language, { rate: read.speed, pitch: read.pitch, volume: d.volume / 100, onend: end, onerror(e) { if (e.error === "not-allowed") onBlock(); end(); } });
}
/** With this device's voice: the phone's accessibility one or the browser's. */
function readHere(text, language, extra = {}) {
  if (!window.speechSynthesis) return extra.onend?.();
  const u = new SpeechSynthesisUtterance(text), voices = usefulVoices(language), voice = voices.find(v => v.voiceURI === localStorage.voice) ?? voices[0];
  if (voice) u.voice = voice;
  speechSynthesis.speak(Object.assign(u, { lang: voice?.lang ?? language }, extra));
}
/** First the ones that don't need internet. */
const usefulVoices = language => !window.speechSynthesis ? []
  : speechSynthesis.getVoices().filter(v => v.lang.toLowerCase().startsWith(language)).sort((a, b) => b.localService - a.localService);

// ---- The avatar of whoever has no pictures of their own ----
const FACE = `<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 200 190" width="400">
  <path d="M30 60 40 12l40 24M170 60 160 12l-40 24" fill="#ff8fb0" stroke="#2b2030" stroke-width="6" stroke-linejoin="round"/>
  <ellipse cx="100" cy="105" rx="82" ry="74" fill="#ffb3c9" stroke="#2b2030" stroke-width="6"/>
  <g fill="#2b2030"><ellipse cx="68" cy="95" rx="9" ry="13"/><ellipse cx="132" cy="95" rx="9" ry="13"/></g>
  <g fill="#fff"><circle cx="71" cy="90" r="3.5"/><circle cx="135" cy="90" r="3.5"/></g>
  <g fill="#ff6f98" opacity=".6"><ellipse cx="46" cy="122" rx="12" ry="7"/><ellipse cx="154" cy="122" rx="12" ry="7"/></g>
  MOUTH</svg>`;
const MOUTHS = [`<path d="M86 124q7 9 14 0q7 9 14 0" fill="none" stroke="#2b2030" stroke-width="5" stroke-linecap="round"/>`,
  `<ellipse cx="100" cy="133" rx="16" ry="15" fill="#8c2440" stroke="#2b2030" stroke-width="5"/>`];
/** 0: with its mouth closed; 1: open. */
const mascot = open => "data:image/svg+xml," + encodeURIComponent(FACE.replace("MOUTH", MOUTHS[open]));

// ---- Icons: 24×24 strokes that take the colour of the text. ----
const ICONS = {
  drag: "M9 5v.5M15 5v.5M9 12v.5M15 12v.5M9 19v.5M15 19v.5", forward: "M12 19V6M6 11l6-6 6 6", backward: "M12 5v13M6 13l6 6 6-6",
  hidden: "M2 12s4-7 10-7 10 7 10 7-4 7-10 7S2 12 2 12zM4 20L20 4",
  pause: "M8 5v14M16 5v14", "try-it": "M7 4l13 8-13 8z", skip: "M5 4l10 8-10 8zM19 5v14", silence: "M11 5L6 9H3v6h3l5 4zM16 9l6 6M22 9l-6 6",
  listen: "M11 5L6 9H3v6h3l5 4zM15.5 8.5a5 5 0 0 1 0 7M18.5 5.5a9 9 0 0 1 0 13", clear: "M4 6h16M4 12h8M4 18h6M15 14l6 6M21 14l-6 6",
  erase: "M4 7h16M9 7V4h6v3M6 7l1 13h10l1-13M10 11v5M14 11v5", restore: "M4 4v6h6M4.6 10a8 8 0 1 1-.4 5", copyText: "M9 9h11v11H9zM5 15H4V4h11v1", view: "M2 12s4-7 10-7 10 7 10 7-4 7-10 7S2 12 2 12zM12 9a3 3 0 1 0 0 6 3 3 0 0 0 0-6z",
  block: "M5.6 5.6l12.8 12.8M12 3a9 9 0 1 0 0 18 9 9 0 0 0 0-18", upload: "M12 16V4M7 9l5-5 5 5M5 20h14", ready: "M5 12.5l4.5 4.5L19 7", winner: "M8 4h8v6a4 4 0 0 1-8 0zM8 6H4v1a4 4 0 0 0 4 4M16 6h4v1a4 4 0 0 1-4 4M12 14v5M8 20h8", connect: "M9 3v5M15 3v5M6 8h12v3a6 6 0 0 1-12 0zM12 17v4", download: "M12 4v11M7 11l5 5 5-5M5 20h14", add: "M12 5v14M5 12h14", more: "M5 12h.01M12 12h.01M19 12h.01", remove: "M6 6l12 12M18 6L6 18",
  adjust: "M4 7h9M17 7h3M4 17h3M11 17h9M15 5v4M9 15v4",
  help: "M12 3a9 9 0 1 0 0 18 9 9 0 0 0 0-18zM9.5 9.5a2.5 2.5 0 1 1 3.6 2.3c-.8.4-1.1.9-1.1 1.7M12 16.5v.2",
  now: "M12 10a2 2 0 1 0 0 4 2 2 0 0 0 0-4zM7.8 7.8a6 6 0 0 0 0 8.4M16.2 7.8a6 6 0 0 1 0 8.4M5 5a10 10 0 0 0 0 14M19 5a10 10 0 0 1 0 14", read: "M4 5h16v11H9l-5 4z", voice: "M12 3a3 3 0 0 0-3 3v5a3 3 0 0 0 6 0V6a3 3 0 0 0-3-3zM6 11a6 6 0 0 0 12 0M12 17v4",
  phrases: "M4 20l1-4L16 5l3 3L8 19zM14 7l3 3", gifts: "M4 11h16v9H4zM3 7h18v4H3zM12 7v13M12 7S10 3 8 3.5 7 7 12 7zM12 7s2-4 4-3.5S17 7 12 7z", alerts: "M6 16v-6a6 6 0 0 1 12 0v6l2 2H4zM10 21h4", activities: "M12 7a7 7 0 1 0 0 14 7 7 0 0 0 0-14zM12 10v4l2 2M10 3h4M12 3v3",
  obs: "M3 6h13v12H3zM16 10l5-3v10l-5-3", clip: "M5 4v16M19 4v16M5 8h14M5 16h14M9 8v8M15 8v8", record: "M12 4a8 8 0 1 0 0 16 8 8 0 0 0 0-16zM12 9a3 3 0 1 0 0 6 3 3 0 0 0 0-6z", stop: "M6 6h12v12H6z",
  settings: "M10.3 3h3.4l.5 2.6 1.9 1.1 2.5-.9 1.7 3-2 1.7v2.2l2 1.7-1.7 3-2.5-.9-1.9 1.1-.5 2.6h-3.4l-.5-2.6-1.9-1.1-2.5.9-1.7-3 2-1.7v-2.2l-2-1.7 1.7-3 2.5.9 1.9-1.1zM12 9a3 3 0 1 0 0 6 3 3 0 0 0 0-6z",
  less: "M5 12h14", phone: "M7 2h10v20H7zM11 18.5h2", search: "M10.5 3a7.5 7.5 0 1 0 0 15 7.5 7.5 0 0 0 0-15zM16 16l5 5", quit: "M12 3v9M6.6 6.6a7.6 7.6 0 1 0 10.8 0", wheel: "M12 3a9 9 0 1 0 0 18 9 9 0 0 0 0-18zM12 3v18M3 12h18M5.6 5.6l12.8 12.8M18.4 5.6L5.6 18.4",
  credits: "M6 3h12v18H6zM9.5 8h5M9.5 12h5M9.5 16h3",
  songs: "M9 18V6l11-2v12M9 18a2.5 2.5 0 1 1-5 0 2.5 2.5 0 0 1 5 0zM20 16a2.5 2.5 0 1 1-5 0 2.5 2.5 0 0 1 5 0z",
  // Its logo, which its rules require next to all of its data. Registered trademark of Spotify AB. It is
  // filled, not stroked.
  spotify: "M12 0C5.4 0 0 5.4 0 12s5.4 12 12 12 12-5.4 12-12S18.66 0 12 0zm5.521 17.34c-.24.359-.66.48-1.021.24-2.82-1.74-6.36-2.101-10.561-1.141-.418.122-.779-.179-.899-.539-.12-.421.18-.78.54-.9 4.56-1.021 8.52-.6 11.64 1.32.42.18.479.659.301 1.02zm1.44-3.3c-.301.42-.841.6-1.262.3-3.239-1.98-8.159-2.58-11.939-1.38-.479.12-1.02-.12-1.14-.6-.12-.48.12-1.021.6-1.141C9.6 9.9 15 10.561 18.72 12.84c.361.181.54.78.241 1.2zm.12-3.36C15.24 8.4 8.82 8.16 5.16 9.301c-.6.179-1.2-.181-1.38-.721-.18-.601.18-1.2.72-1.381 4.26-1.26 11.28-1.02 15.721 1.621.539.3.719 1.02.419 1.56-.299.421-1.02.599-1.559.3z",
  overlays: "M12 3l9 5-9 5-9-5zM3 13l9 5 9-5", vtuber: "M12 3a9 9 0 1 0 0 18 9 9 0 0 0 0-18zM8.5 14a4 4 0 0 0 7 0M9 9.5v.5M15 9.5v.5", "history-page": "M12 3a9 9 0 1 0 0 18 9 9 0 0 0 0-18zM12 7v5l3 2",
};
/** Where people can be watching. Its drawing is our own: a sign to tell them apart, not their logo. */
const PLATFORMS = {
  tiktok: { name: "TikTok", colour: "#ff5c7f", drawing: "M10 17.5a3 3 0 1 1-3-3M10 17.5V3.5c1 3 3.5 5 7 5.5" },
  twitch: { name: "Twitch", colour: "#b48cff", drawing: "M4 4h16v10l-5 5h-3l-3 3v-3H4zM10 8.5v4M15 8.5v4" },
  youtube: { name: "YouTube", colour: "#ff6b6b", drawing: "M5 5.5h14a3 3 0 0 1 3 3v7a3 3 0 0 1-3 3H5a3 3 0 0 1-3-3v-7a3 3 0 0 1 3-3zM10 9l5 3-5 3z" },
  kick: { name: "Kick", colour: "#6ee75a", drawing: "M6 4v16M18 4l-9 8 9 8" },
};
for (const [key, p] of Object.entries(PLATFORMS)) ICONS[key] = p.drawing;
/** Its colour helps, but its shape is enough. */
function platformIcon(key) {
  const svg = icon(key);
  svg.classList.add("platform");
  svg.style.stroke = PLATFORMS[key].colour;
  svg.removeAttribute("aria-hidden");
  svg.setAttribute("role", "img");
  svg.setAttribute("aria-label", PLATFORMS[key].name);
  return svg;
}
function icon(name) {
  const NS = "http://www.w3.org/2000/svg", svg = document.createElementNS(NS, "svg"), stroke = document.createElementNS(NS, "path");
  svg.setAttribute("viewBox", "0 0 24 24");
  svg.setAttribute("aria-hidden", "true");
  stroke.setAttribute("d", ICONS[name]);
  svg.append(stroke);
  return svg;
}

/** TikTok's own page, when it wants to check that a person is there. The Android app catches that address and shows it itself. */
async function visitTikTok() {
  if (environment.android) return void (top.location.href = "/visit-tiktok"); // from a frame, the app would not find out
  await send("/visit-tiktok");
  if (!["127.0.0.1", "localhost"].includes(location.hostname)) notify(t("It opened on the computer that runs the app."));
}

/** The ready-made looks of the overlays. `paper` is the colour behind the letters; `gift` and `event`, those of gifts and new followers.
    Each one has to be read well on its paper: tests/pages.js measures it. */
const LOOKS = {
  "": { name: "Classic", text: "#ffffff", nick: "#7fe9e4", accent: "#ff4d79", background: 0, paper: "0 0 0", gift: "#cbb5ff", event: "#ff9db8" },
  night: { name: "Night", text: "#ffffff", nick: "#ffd166", accent: "#ff6b93", background: 82, paper: "26 20 44", gift: "#cbb5ff", event: "#ff9db8", corner: 12 },
  sea: { name: "Sea", text: "#eafcff", nick: "#7fe9e4", accent: "#ffb454", background: 82, paper: "8 44 66", gift: "#ffd9a0", event: "#ffc2cf", corner: 16, font: '"Trebuchet MS", Ubuntu' },
  neon: { name: "Neon", text: "#ffffff", nick: "#ff8df2", accent: "#21e6ff", background: 80, paper: "10 6 24", gift: "#9dfcff", event: "#ffe56b", corner: 10, edge: 2, font: 'Bahnschrift, "Trebuchet MS"' },
  retro: { name: "Retro", text: "#c9ffd2", nick: "#ffe14d", accent: "#3bff6f", background: 88, paper: "5 18 10", gift: "#8df0ff", event: "#ffb3c7", corner: 0, edge: 2, font: 'Consolas, "DejaVu Sans Mono", monospace' },
  pastel: { name: "Pastel", text: "#35264d", nick: "#8f2873", accent: "#8d5be0", background: 94, paper: "243 234 255", gift: "#5b2fa8", event: "#96264f", corner: 18, font: '"Trebuchet MS", Ubuntu' },
  paper: { name: "Paper", text: "#1f2330", nick: "#1a56ad", accent: "#17857f", background: 94, paper: "255 255 255", gift: "#6a3bb5", event: "#a5264f", corner: 6 },
  comic: { name: "Comic", text: "#17130a", nick: "#8f1239", accent: "#d4204a", background: 96, paper: "255 225 77", gift: "#4b1fa0", event: "#7d1034", corner: 4, edge: 3, line: "#17130a", font: '"Comic Sans MS", "Comic Neue", "Chalkboard SE"' },
};
/** What the pages need of a look, with the colours the person may have changed. */
function dress(e, { look = "", text_color, nick_color, accent_color, background }) {
  const own = LOOKS[look] ?? LOOKS[""];
  const all = { text: text_color, nick: nick_color, accent: accent_color, background, paper: own.paper, gift: own.gift, event: own.event, corner: (own.corner ?? 8) + "px", edge: background && own.edge ? `${own.edge}px solid ${own.line ?? accent_color}` : "0" };
  for (const k in all) e.style.setProperty("--" + k, all[k]);
  if (look) e.style.setProperty("--track", `rgb(${own.paper})`);
  else e.style.removeProperty("--track");
  return own;
}

/** How much of the scene each one takes when it is added, in the 540 × 960 its letters are thought for. */
const ROOM = { feed: [378, 290], alerts: [540, 220], subtitles: [540, 110], avatar: [220, 220], goals: [270, 210], poll: [270, 210], last: [270, 230], song: [378, 120],
  credits: [540, 700], wheel: [270, 300], duel: [540, 160], battle: [540, 190], auction: [378, 260], gifters: [270, 230], likes: [270, 230], points: [270, 230],
  quiz: [378, 200], race: [400, 420], throne: [270, 200], gifts: [270, 230], jar: [300, 380], fireworks: [540, 600], hearts: [160, 500],
  counters: [270, 90], viewers: [270, 90], timer: [270, 90], raffle: [270, 90] };
/** The same for the games drawn by animated.js, which are those that have two forms. */
const DRAWN_ROOM = { poll: [270, 280], wheel: [270, 320], duel: [500, 260], battle: [500, 290], auction: [378, 330], quiz: [378, 280], race: [400, 420], raffle: [270, 260] };
/** In a scene, these have a box of their own, with its width and its height. The rest are as large as what they show. */
const BOXES = ["feed", "jar", "fireworks", "hearts", "credits", "race"];
/** What a phone shows of a tall live, 1080 × 1920, that TikTok does not cover: from the left to the right, and from the top to the bottom. */
const CLEAR = { x: [76, 1004], y: [173, 1344] };
/** The point of an overlay placed in a scene that does not move when its content changes, from 0 (its left, its top) to 1: the edge that it
    touches, its middle if it is centred, and if not, the side of its text. The avatar stands on its feet. */
function heldAt(m, frame, [wide, tall], { side, height }) {
  if (m === "avatar") return [.5, 1];
  const clear = tall > wide ? CLEAR : { x: [0, wide], y: [0, tall] }, sides = [{ center: .5, right: 1 }[side] ?? 0, { middle: .5, bottom: 1 }[height] ?? 0];
  return [["x", "wide", wide], ["y", "tall", tall]].map(([from, long, all], i) =>
    [.5, 1, 0].find(part => [[0, all], clear[from]].some(([least, most]) => Math.abs(least + (most - least) * part - frame[from] - frame[long] * part) < 3)) ?? sides[i]);
}

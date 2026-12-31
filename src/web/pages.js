// What the panel and the phone view share. /language.js goes before, with `uiLanguage`, `LANGUAGES` and
// `TEXTS`: what is written in English, in the language of whoever is looking.
const $ = s => document.querySelector(s);
const t = text => TEXTS[text] || text;
/** What the app writes has data in the middle: "Connecting to @ana…" is looked up as "Connecting to @{}…". */
const TEMPLATES = Object.entries(TEXTS).filter(([es]) => es.includes("{}"))
  .map(([es, other]) => [new RegExp("^" + es.split("{}").map(p => p.replace(/[.*+?^$()|[\]\\]/g, "\\$&")).join("(.*)") + "$", "s"), other]);
function fromApp(text) {
  for (const [pattern, other] of TEXTS[text] ? [] : TEMPLATES) {
    const data = pattern.exec(text);
    // After a colon comes the reason, which is also the app's.
    if (data && pattern.source.endsWith(": (.*)$")) data.push(fromApp(data.pop()));
    // A whole sentence inside another one is the app's too; anything else is somebody's name or a number.
    if (data) return other.replaceAll("{}", () => { data.shift(); return /^[a-z].* .*\.$/s.test(data[0]) ? fromApp(data[0]) : data[0]; });
  }
  return t(text);
}
function translate() {
  document.documentElement.lang = uiLanguage;
  $("#ui_language").replaceChildren(...LANGUAGES.map(l => {
    const name = new Intl.DisplayNames([l], { type: "language" }).of(l);
    return new Option(name[0].toLocaleUpperCase(l) + name.slice(1), l, false, l === uiLanguage);
  }));
  $("#ui_language").onchange = e => { document.cookie = `ui_language=${e.target.value}; path=/; max-age=31536000; samesite=lax`; location.reload(); };
  const nodes = document.createTreeWalker(document.body, NodeFilter.SHOW_TEXT, n => n.parentNode.tagName === "SCRIPT" ? NodeFilter.FILTER_REJECT : NodeFilter.FILTER_ACCEPT);
  while (nodes.nextNode()) {
    const n = nodes.currentNode, clean = n.data.trim();
    if (TEXTS[clean]) n.data = n.data.replace(clean, () => TEXTS[clean]);
  }
  for (const a of ["placeholder", "aria-label", "aria-description", "data-confirm", "data-empty", "title"])
    for (const e of document.querySelectorAll(`[${a}]`)) e.setAttribute(a, t(e.getAttribute(a)));
}
/** Whoever goes from field to field hears which box each one is in: there are several called “Followers” or “Remove”. */
function nameBoxes() {
  for (const title of document.querySelectorAll(".box :is(h2, h3), h2:has(+ .list-inner)")) {
    const box = title.closest(".box"), e = box?.querySelector("h2, h3") === title ? box : title.nextElementSibling;
    if (!e?.matches(".box, .fields") || e.hasAttribute("role") || e.matches("details, form")) continue;
    e.setAttribute("role", "group");
    e.setAttribute("aria-label", title.textContent.trim());
  }
}
/** How each connection is: a shape for each state, so that nobody has to tell its colours apart. */
document.head.append(el("style", { textContent: `
  .phase::before { content: ""; display: inline-block; box-sizing: border-box; width: 10px; height: 10px; margin-right: 6px; border: 2px solid var(--soft); border-radius: 50%; }
  .phase[data-phase=live]::before { border-width: 5px; border-color: var(--ok); }
  .phase[data-phase=connecting]::before { border-left-width: 5px; border-color: var(--highlight); }
  .phase:not([data-phase]), .phase[data-phase=""], .phase[data-phase=down] { &::before { height: 3px; border-width: 1.5px; border-radius: 2px; vertical-align: 3px; } }
  .phase[data-phase=down]::before { border-color: var(--bad); }
  .only-heard { position: absolute; width: 1px; height: 1px; overflow: hidden; clip-path: inset(50%); white-space: nowrap; }` }));
/** To compare names and commands as the app does. */
const simple = s => s.normalize("NFD").replace(/\p{M}/gu, "").replaceAll("’", "'").toLowerCase().trim();
const usernameOf = key => key === "tiktok" ? "username" : `platforms.${key}.channel`;
const channelOf = key => key === "tiktok" ? config.username : config.platforms[key].channel;
/** The platforms that are on and have their name. */
const myAccounts = () => !config?.platforms ? [] : Object.keys(PLATFORMS).filter(key => config.platforms[key].on && channelOf(key));
/** The figures of the live. They are drawn once: afterwards, only what changes is touched. */
const COUNTERS = { viewers: "Watching", diamonds: "Diamonds", likes: "Likes", followers: "Followers", messages: "Messages" };
let figures;
function showFigures({ stats, platforms }) {
  if (!figures) {
    figures = Object.fromEntries(Object.keys(COUNTERS).map(k => [k, el("dd")]));
    $("#stats").append(...Object.entries(COUNTERS).map(([k, name]) => el("div", {}, el("dt", { textContent: t(name) }), figures[k])));
  }
  // Only the chat arrives from the others: a row of zeros would look like a failure.
  const followed = Object.keys(platforms), used = followed.length ? followed : myAccounts(), onlyChat = used.length > 0 && !used.includes("tiktok");
  for (const [k, e] of Object.entries(figures)) {
    e.parentElement.hidden = onlyChat && k !== "messages";
    const [brief, whole] = [short(stats[k]), number(stats[k])];
    if (e.textContent !== brief) e.textContent = brief;
    if (e.title !== whole) e.title = whole;
  }
}
async function request(path, options) {
  let r;
  // The browser may pick a connection that the app has just closed. What can be repeated without harm is asked again.
  for (let again = !options || path === "/config"; !r; again = false) {
    try { r = await fetch(path, options); }
    catch {
      if (!again) throw new Error(t("The app is not responding. Was it closed?"));
      await new Promise(done => setTimeout(done, 300));
    }
  }
  if (r.status === 401) location.reload(); // the session was closed: ask for the password
  if (!r.ok) throw Object.assign(new Error(fromApp(await r.text())), { answered: true });
  return r.json();
}
/** What is being saved, if anything. */
let lastSave = Promise.resolve();
/** An order waits for what was changed just before it: “Try”, right after turning something on, would find it off. */
const send = async (path, data) => {
  if (path !== "/config") await lastSave;
  return request(path, { method: "POST", headers: { "X-Panel": "1" }, body: data && (data instanceof Blob ? data : JSON.stringify(data)) });
};

/** For what may be asked again before the answer arrives: only that of the last time counts, whatever order they come in. */
function newest(ask) {
  let asked = 0;
  return async (...about) => {
    const mine = ++asked, answer = await ask(...about);
    if (mine === asked) return answer;
  };
}
const savedProfiles = newest(() => request("/profiles"));
/** Does something that can be gone back on, and says so. `show`: how the page shows what there is now. */
async function withUndo(text, back, show) {
  await show();
  notify(text, { button: t("Undo"), action: () => attempt(async () => {
    await back();
    notify("");
    await show(true);
  }) });
  $("#notice-button").focus(); // what had the focus may no longer exist
}
/** Changes everything to how that profile keeps it. */
async function useProfile(name, show) {
  // What the app has, and not this page: a moderator may have just blocked someone.
  const settings = async () => (await request("/config")).config, before = await settings();
  await send("/profile-use", { name });
  const now = await settings(), changed = Object.keys(before).filter(k => k !== "counters" && JSON.stringify(before[k]) !== JSON.stringify(now[k]));
  await withUndo(`${t("Profile")}: ${name}`, () => send("/config", Object.fromEntries(changed.map(k => [k, before[k]]))), show);
}

/** The settings. The first time, the live starts in the language of whoever opens the app. */
async function fetchConfig() {
  const d = await request("/config"), theirs = navigator.language.split("-")[0];
  if (!d.first_run || d.config.language === theirs) return d;
  await send("/config", { language: theirs });
  return request("/config");
}
/** Many people paste the whole link: https://www.tiktok.com/@ana/live */
const onlyUsername = text => text.replace(/^.*@/s, "").split(/[/?]/)[0].trim();

// Everything goes in as text: anyone can write the nicks and messages.
function el(tag, props = {}, ...children) {
  const e = document.createElement(tag);
  for (const [k, v] of Object.entries(props)) k.includes("-") || k === "scope" ? e.setAttribute(k, v) : e[k] = v;
  e.append(...children);
  return e;
}
const button = (text, action, extra = {}) => el("button", { type: "button", textContent: text, onclick: action, ...extra });
/** Button with an icon and text. */
const buttonWith = (drawing, text, action, extra) => { const b = button(t(text), action, extra); b.prepend(icon(drawing)); return b; };
const languageName = code => {
  try { return new Intl.DisplayNames([uiLanguage], { type: "language" }).of(code.replace("_", "-")); } catch { return code; }
};
const number = n => n.toLocaleString(countryOf(uiLanguage));
const compact = new Intl.NumberFormat(countryOf(uiLanguage), { notation: "compact", maximumSignificantDigits: 3 });
/** For narrow places: 220 k. */
const short = n => n < 10000 ? number(n) : compact.format(n);
const two = n => String(n).padStart(2, "0");
const clock = ms => { const s = Math.ceil(ms / 1000); return `${two(Math.floor(s / 3600))}:${two(Math.floor(s / 60) % 60)}:${two(s % 60)}`; };

// ---- OBS controls: the same in the panel and on the phone. ----
/**
 * Puts the controls in `box` and returns how to bring them up to date. It only touches what changed: whoever
 * uses the keyboard does not lose the focus.
 */
function obsControl(box, send) {
  const runCommand = (command, value, safe) => () => { if (!safe || confirm(t(safe))) send("/obs-" + command, value && { value }); };
  const scenes = el("div", { className: "scenes", role: "group", "aria-label": t("Scenes") });
  const state = el("span", { className: "grows", role: "status" }), clocks = el("span", { className: "clocks" }), buttonsBar = el("div", { className: "row" });
  box.append(scenes, el("div", { className: "row obs-status" }, state, clocks), buttonsBar);
  let d = null, arrived = 0, drawn = "", names = "";
  const running = s => clock(s.ms + (s.running ? performance.now() - arrived : 0));
  const tick = () => {
    const text = d ? [d.live.active && running(d.live), d.recording.active && `${t("Rec")} ${running(d.recording)}`].filter(Boolean).join(" · ") : "";
    if (clocks.textContent !== text) clocks.textContent = text;
  };
  setInterval(tick, 500);
  return added => {
    d = added;
    arrived = performance.now();
    if (names !== d.scenes.join("\n")) {
      names = d.scenes.join("\n");
      scenes.replaceChildren(...d.scenes.map(e => button(e, runCommand("scene", e))));
    }
    for (const b of scenes.children) b.setAttribute("aria-pressed", b.textContent === d.scene);
    // Losing a few frames is not noticeable.
    const [className, text] = d.reconnecting ? ["bad", t("Connection lost. Reconnecting…")] : d.missed > 2 ? ["highlight", `${t("Slow internet")}: −${d.missed} %`]
      : d.live.active ? ["ok", t("Streaming")] : ["note", t("OBS connected")];
    if (state.textContent !== text) state.textContent = text;
    state.className = "grows " + className;
    const situation = [d.live.active, d.starting, d.recording.active, d.clip === null].join();
    if (situation !== drawn) {
      drawn = situation;
      const stream = d.live.active ? buttonWith("stop", "End", runCommand("stream-stop", "", "Stop streaming?"), { "aria-label": t("Stop streaming") })
        : buttonWith("now", d.starting ? "Connecting…" : "Start streaming", runCommand("stream", "", "Start streaming?"), { disabled: d.starting });
      const smallest = (drawing, text, name, action, className = "") => { const b = buttonWith(drawing, "", action, { title: t(name), "aria-label": t(name), className: "smaller " + className }); b.append(el("span", { textContent: t(text) })); return b; };
      const record = d.recording.active ? smallest("record", "Stop", "Stop recording", runCommand("record-stop", "", "Stop recording?"), "bad") : smallest("record", "Record", "Record", runCommand("record", "", "Start recording?"));
      const clip = d.clip === null ? [] : [smallest("clip", "Clip", "Save clip", runCommand("clip"))];
      stream.classList.add("grows");
      buttonsBar.replaceChildren(stream, record, ...clip);
    }
    tick();
  };
}

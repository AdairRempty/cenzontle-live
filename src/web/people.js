// What can be done with each person in the chat, the same in the panel and in the phone view: the menu of each
// message, their own voice and who is suggested when typing. It uses `config`, `environment`, `notify`,
// `attempt` and `save`, which each page defines.
document.head.append(el("style", { textContent: `
  .from-someone { cursor: pointer; border-radius: 6px; }
  .from-someone:hover { background: #ffffff14; }
  .from-someone:focus-visible { outline-offset: -2px; }
  #person { width: min(94vw, 400px); max-height: 80vh; margin: auto; padding: 14px 16px 16px; overflow-y: auto; color: inherit; background: #26282f; border: 1px solid var(--border); border-radius: 12px; box-shadow: 0 10px 40px #000c; }
  #person::backdrop { background: #0006; }
  #person > * + * { margin-top: 12px; }
  #person h2 { font-size: 17px; overflow-wrap: anywhere; }
  #person h3 { margin: 0 0 6px; font-size: 13.5px; font-weight: 600; color: var(--soft); }
  #person header { all: unset; display: flex; gap: 8px; align-items: start; }
  #person header > div { flex: 1; min-width: 0; }
  #person button { white-space: normal; overflow-wrap: anywhere; }
  .options { display: flex; flex-wrap: wrap; gap: 8px; }
  .options.two-equal > * { flex: 1 1 9em; }
  .voice-controls { display: grid; gap: 8px; }
  .voice-controls .sliders { display: grid; grid-template-columns: repeat(auto-fit, minmax(130px, 1fr)); gap: 4px 16px; }
  .voice-controls input[type=range] { display: block; }
  @media (max-width: 720px) {
    #person { width: 100%; max-width: 100%; max-height: 85vh; margin: auto 0 0; padding-bottom: calc(18px + env(safe-area-inset-bottom)); border-radius: 16px 16px 0 0; border-width: 1px 0 0; }
    #person button { min-height: 48px; }
  }` }));

// ---- Who has been in the chat ----
const recent = new Map();
const atSign = p => p.username ? "@" + p.username : p.nick;
/** Offers the latest people in the chat in a field where a person is typed. */
function suggestPeople(field) {
  field.setAttribute("list", "people");
  field.addEventListener("focus", () => {
    const list = $("#people") ?? el("datalist", { id: "people" });
    list.replaceChildren(...[...recent.values()].reverse().map(p => new Option(p.nick, atSign(p))));
    document.body.append(list);
  });
}
/** What someone typed, with that person's number if it is known: the @ can be changed. */
const withNumber = written => {
  const p = [...recent.values()].find(p => atSign(p).toLowerCase() === written.trim().toLowerCase());
  return p && p.id !== "0" ? `${atSign(p).toLowerCase()} id:${p.id}` : written;
};
const withoutNumber = entry => entry.replace(/ ?id:\d+$/, "") || entry;

// ---- The chat: each message from someone opens its menu with a tap, a click or Enter. ----
/**
 *  * The lines to add to `feed`. If something was blocked or undone, it first leaves it as the server says;
 *  what it no longer remembers goes away too, because it could be part of what was blocked.
 */
function sync(feed, d) {
  const visible = d.feed.filter(l => !l.hidden);
  if (!d.review) return visible;
  const ahead = new Set(visible.map(l => String(l.n))), withFocus = feed.contains(document.activeElement);
  for (const e of [...feed.children]) if (!ahead.delete(e.dataset.n)) e.remove();
  const last = Number(feed.lastElementChild?.dataset.n ?? 0), lacking = visible.filter(l => ahead.has(String(l.n)));
  const returning = lacking.some(l => l.n < last);
  if (returning) feed.replaceChildren();
  if (withFocus && !feed.contains(document.activeElement)) feed.focus();
  return returning ? visible : lacking;
}
let toNotify = "";
/** Shows the last thing that failed. It does not cover an "Undo": it waits for it to close. */
function reportErrors(d) {
  const added = last && d.feed.findLast(l => l.kind === "failure" && (l.n > last || last > d.counter));
  if (added) toNotify = fromApp(added.text);
  if (!toNotify || !$("#notice").hidden && !$("#notice-button").hidden) return;
  notify(toNotify, { error: true });
  toNotify = "";
}
/** Prepares the element of a line. Returns the same one. */
function fromSomeone(e, l) {
  e.dataset.n = l.n;
  if (!l.id) return e;
  e.dataset.id = l.id;
  e.classList.add("from-someone");
  e.setAttribute("role", "button");
  e.setAttribute("aria-haspopup", "dialog");
  e.tabIndex = -1;
  e.line = l;
  recent.delete(l.id + l.nick);
  recent.set(l.id + l.nick, { id: l.id, username: l.username, nick: l.nick });
  if (recent.size > 50) recent.delete(recent.keys().next().value);
  return e;
}
function withMenu(feed) {
  let touched = null;
  const which = e => e.target.closest(".from-someone");
  // The chat moves while it is being tapped: what counts is the message under the finger when it went down.
  feed.addEventListener("pointerdown", e => touched = which(e));
  feed.addEventListener("click", e => { const l = touched ?? which(e); touched = null; if (l && !String(getSelection())) openMenu(l.line, l); });
  feed.addEventListener("keydown", e => {
    const current = which(e), steps = { ArrowUp: "previousElementSibling", ArrowDown: "nextElementSibling" }[e.key];
    if (["Enter", " "].includes(e.key) && current) { e.preventDefault(); return openMenu(current.line, current); }
    if (!steps) return;
    // From the chat, the first arrow goes to the latest that arrived.
    let other = current ? current[steps] : feed.lastElementChild;
    while (other && !other.line) other = current ? other[steps] : other.previousElementSibling;
    if (other) { e.preventDefault(); other.focus(); }
  });
}

/** Asks for something to be heard, and returns the answer. With the voice muted or paused the silence would look like a failure: it says so,
    and ends it if asked to. */
async function hear(path, what) {
  const answer = await send(path, what), { muted, paused, heard } = answer, state = muted ? "muted" : "paused";
  if (!muted && !paused || heard === false) return answer;
  notify(muted ? t("The voice is muted.") : t("The voice is paused."), { button: muted ? t("Unmute") : t("Resume"), action: () => attempt(async () => {
    notify("");
    // The command turns it around, and somebody else may have done it already.
    if (panel?.[state]) await send(muted ? "/mute" : "/pause");
    // What was asked while it was muted is lost. While it is paused, it waits.
    if (muted) await hear(path, what);
  }) });
  return answer;
}

/** Words worth blocking: very short ones are inside almost any other. */
const wordsOf = text => [...new Set(text.normalize("NFKC").toLowerCase().match(/[\p{L}\p{N}]{3,}/gu))].slice(0, 12);
const WHAT_IT_IS = { host: "Host", moderator: "Moderator", subscriber: "Subscriber", follow: "Follower", gifter: "Gifter" };
function openMenu(l, element) {
  const person = { id: l.id, username: l.username, nick: l.nick };
  const menu = $("#person") ?? el("dialog", { id: "person", "aria-labelledby": "person-nick" });
  document.body.append(menu);
  menu.onclick = e => e.target === menu && menu.close(); // tapping outside
  /** Something that closes the menu and can be undone. */
  const job = (path, data, said) => {
    menu.close();
    attempt(async () => {
      await send(path, data);
      if (said) notify(said, { button: t("Undo"), action: () => attempt(async () => { await send(path, { ...data, remove: true }); notify(""); }) });
    });
  };
  const r = l.roles, es = l.id === "0" ? [] : [...Object.keys(WHAT_IT_IS).filter(k => r[k]).map(k => t(WHAT_IT_IS[k])), ...r.club ? [`${t("Fan club")} ${r.club}`] : []];
  const closeIt = button("", () => menu.close(), { "aria-label": t("Close"), className: "icon" });
  closeIt.append(icon("remove"));
  const words = l.kind === "chat" ? wordsOf(l.text) : [];
  menu.replaceChildren(
    el("header", {}, el("div", {}, el("h2", { id: "person-nick", textContent: l.nick }), el("div", { className: "note", textContent: [l.username && "@" + l.username, ...es].filter(Boolean).join(" · ") })), closeIt),
    el("div", { className: "options two-equal" },
      buttonWith("block", "Block", () => job("/block", person, `${t("Blocked")}: ${atSign(person)}`), { autofocus: true }),
      buttonWith("skip", "Skip message", () => { menu.close(); attempt(async () => { if (!(await send("/skip", { n: l.n })).skipped) notify(t("It was already read.")); }); }),
      buttonWith("listen", "Read again", () => { menu.close(); testVoice(ownVoice(person), l.kind === "chat" ? `${l.nick}: ${l.text}` : l.text); }),
      // Whoever sent a gift while something else was on the screen does not lose their moment.
      ...l.again ? [buttonWith("restore", "Show again", () => { menu.close(); attempt(() => hear("/again", { n: l.n })); })] : []),
    ...words.length ? [el("div", {}, el("h3", { textContent: t("Block a word") }),
      el("div", { className: "options" }, ...words.map(p => button(p, () => job("/block", { word: p }, `${t("Blocked")}: «${p}»`)))))] : [],
    voiceOf(person, l));
  menu.showModal();
  if (innerWidth <= 720) return;
  const spot = element.getBoundingClientRect(), { offsetWidth: wide, offsetHeight: alto } = menu;
  Object.assign(menu.style, { margin: 0, left: Math.max(12, Math.min(spot.left, innerWidth - wide - 12)) + "px", top: Math.max(12, Math.min(spot.bottom + 4, innerHeight - alto - 12)) + "px" });
}

// ---- Own voices ----
const NORMAL = { voice: "", speed: 1, pitch: 1 };
/** "piper:es_MX-claude-high-int8" -> "claude (es_MX)" */
function shortVoice(v) {
  const [, region, name] = /^piper:([a-z]+_[A-Z]+)-(.+?)(?:-(?:x_low|low|medium|high))?(?:-int8)?$/.exec(v) ?? [];
  return v === "robot" ? t("Robotic") : v === "device" ? t("The phone's") : name ? `${name.replaceAll("_", " ")} (${region})` : v.replace(/^Microsoft /, "");
}
/** With which voice, at what speed and in what pitch. `chips`: all in view, to choose with a tap. */
function voiceControls(v, onChange, chips) {
  const voices = [...new Set([...environment.voices ?? [], "device", ...v.voice ? [v.voice] : []])].filter(x => x !== config.voice);
  const options = [["", t("Same as everyone")], ...voices.map(x => [x, shortVoice(x)])];
  const put = (key, value) => { v[key] = value; show(); onChange(v); };
  const choose = chips ? el("div", { className: "options", role: "group", "aria-label": t("Voice") }, ...options.map(([x, name]) => button(name, () => put("voice", x))))
    : el("select", { "aria-label": t("Voice"), onchange: e => put("voice", e.target.value) }, ...options.map(([x, name]) => new Option(name, x)));
  choose.hidden = options.length < 2;
  const slider = (key, name) => {
    const said = el("output"), bar = el("input", { type: "range", min: 0.5, max: 2, step: 0.05, "aria-label": t(name).replace(/:$/, ""), oninput: () => said.textContent = number(Number(bar.value)) + "×", onchange: () => put(key, Number(bar.value)) });
    bar.value = v[key];
    bar.oninput();
    return el("label", {}, el("span", {}, t(name) + " ", said), bar);
  };
  const pitch = slider("pitch", "Pitch:");
  const show = () => {
    if (chips) options.forEach(([x], i) => choose.children[i].setAttribute("aria-pressed", x === v.voice));
    else choose.value = v.voice;
    pitch.hidden = (v.voice || config.voice).startsWith("piper:"); // neural ones don't have it
  };
  show();
  return el("div", { className: "voice-controls" }, choose, el("div", { className: "sliders" }, slider("speed", "Speed:"), pitch));
}
const testVoice = (v, text) => attempt(() => hear("/say", { text: text || t("Hello, this is how the voice you picked sounds."), voice: v.voice, speed: v.speed, pitch: v.pitch }));
function ownVoice(person) {
  const entry = withNumber(atSign(person)).toLowerCase();
  return { ...NORMAL, ...config.person_voices.find(x => [entry, withoutNumber(entry)].includes(x.who)) };
}
/** The voice part in a person's menu. */
function voiceOf(person, l) {
  const v = ownVoice(person);
  const remove = buttonWith("erase", "Remove", () => {
    remove.hidden = true;
    controls.replaceWith(controls = fresh(Object.assign(v, NORMAL)));
    attempt(() => send("/person-voice", { ...person, remove: true }));
  }, { hidden: !v.who });
  const fresh = v => voiceControls(v, () => {
    remove.hidden = false;
    attempt(() => send("/person-voice", { ...person, voice: v.voice, speed: v.speed, pitch: v.pitch }));
  }, true);
  let controls = fresh(v);
  return el("div", {}, el("h3", { textContent: t("Personal voice") }), controls,
    el("div", { className: "options", style: "margin-top: 8px" }, buttonWith("listen", "Test", () => testVoice(v, l.kind === "chat" ? l.text : "")), remove));
}

/** The panel's lists: by person and by size of the gift. */
function setVoices() {
  const saveAll = () => attempt(save);
  const row = (list, v, title, name) => el("li", {}, title, el("div", { style: "flex: 2 1 260px" }, voiceControls(v, saveAll)),
    buttonFor("Listen", name, () => testVoice(v)),
    buttonFor("Remove", name, () => remove(name, () => config[list] = config[list].filter(x => x !== v))));
  $("#person-voices").replaceChildren(...config.person_voices.map(v => row("person_voices", v, el("b", { textContent: withoutNumber(v.who) }), withoutNumber(v.who))));
  $("#gift-voices").replaceChildren(...config.gift_voices.map(v => {
    const from = el("input", { type: "number", min: 1, value: v.from, style: "width: 7em", onchange: () => { v.from = Math.max(1, Math.round(Number(from.value) || 1)); from.value = v.from; saveAll(); } });
    return row("gift_voices", v, el("label", { className: "row" }, t("From"), from, t("diamonds")), `${t("From")} ${v.from}`);
  }));
}
function prepareVoices() {
  const who = $("#voice-who"), add = $("#voice-add");
  suggestPeople(who);
  onEnter(who, add);
  add.onclick = () => {
    const entry = withNumber(who.value).trim().toLowerCase();
    who.focus();
    if (!entry || config.person_voices.some(v => v.who === entry)) return;
    who.value = "";
    config.person_voices.push({ who: entry, from: 0, ...NORMAL });
    setVoices();
    attempt(save);
  };
  $("#gift-voice-add").onclick = () => {
    config.gift_voices.push({ who: "", from: 100, ...NORMAL });
    setVoices();
    $("#gift-voices > :last-child input").focus();
    attempt(save);
  };
}

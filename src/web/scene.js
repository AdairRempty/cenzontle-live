// The editor of the main overlay, which is several overlays in one link: a picture of the live, as the streaming program draws it, with a
// piece over each one. By a corner everything grows, letters included. By a side only its width does, and what is written takes other
// lines. All that is done by dragging, the buttons and the numbers of the chosen piece do too. The measures are in pixels of the live.

Object.assign(ICONS, {
  undo: "M8 5L4 9l4 4M4 9h10.5a5.5 5.5 0 0 1 0 11H11", redo: "M16 5l4 4-4 4M20 9H9.5a5.5 5.5 0 0 0 0 11H13", magnet: "M5 4v8a7 7 0 0 0 14 0V4h-4v8a3 3 0 0 1-6 0V4zM5 8.5h4M15 8.5h4",
  "align-left": "M4 3v18M8.5 8H20M8.5 16H15", "align-center": "M12 3v18M5 8h14M8 16h8", "align-right": "M20 3v18M4 8h11.5M9 16h6.5",
  "align-top": "M3 4h18M8 8.5V20M16 8.5V15", "align-middle": "M3 12h18M8 5v14M16 8v8", "align-bottom": "M3 20h18M8 4v11.5M16 9v6.5",
  hug: "M3 5v14M21 5v14M6 12h4.5M8 9.5l2.5 2.5L8 14.5M18 12h-4.5M16 9.5L13.5 12l2.5 2.5", locked: "M6 11h12v9H6zM8.5 11V8a3.5 3.5 0 0 1 7 0v3", unlocked: "M6 11h12v9H6zM8.5 11V7a3.5 3.5 0 0 1 6.8-1.2",
});
/** The picture. Only while its section is on screen: it is one more page at work. */
let stage = null;
/** The overlay that is chosen in it. */
let picked = null;
const SHAPES = { tall: "1080 × 1920", wide: "1920 × 1080" };
const measures = () => config.scene.shape === "wide" ? [1920, 1080] : [1080, 1920];
/** The page of the picture, which is the one that the streaming program opens. */
const drawing = () => stage.querySelector("iframe").contentWindow;
/** These have no width to choose, nor anything written: they are only larger or smaller. */
const DRAWINGS = ["wheel", "avatar"];
/** With less there would be nothing to grab. The same as in config.rs. */
const SMALLEST = 20;
const within = (n, least, most) => Math.min(most, Math.max(least, n));
/** What the audience does not see of a tall live, in %: under what TikTok puts over it, and the sides. A phone is narrower than the live,
    which fills it from top to bottom. Measured in three lives on a phone of 1080 × 2340. The chat goes over the left, but the hearts
    and the button to join are on the right. What is left is CLEAR, in common.js. */
const COVERED = [[0, 0, 100, 9, "Profile"], [0, 9, 7, 61, "Cut off"], [93, 9, 7, 61, "Cut off"], [0, 70, 100, 24, "TikTok chat"], [0, 94, 100, 6, "Buttons"]].map(([x, y, wide, tall, what]) => ({ x, y, wide, tall, what }));
const shaded = () => config.scene.shape !== "wide" && !localStorage.unshaded;

/** A button with only an icon, whose name shows when the pointer goes over it. */
function iconButton(name, drawn, action, more) {
  const b = button("", action, { className: "icon", title: name, "aria-label": name, ...more });
  b.append(icon(drawn));
  return b;
}

// ---- Where each one is ----
/** The letters of one as they are seen, in the same measure as the size for all of them. */
function seenLetters(m) {
  const size = parseFloat(drawing().frameOf?.(m)?.contentDocument?.documentElement?.style.getPropertyValue("--size"));
  return size > 0 ? size / drawing().zoom() : null;
}
/** What is seen of one, or nothing while it is empty. Those with a box of their own are framed by it. */
function shownAt(m) {
  if (!stage || BOXES.includes(m)) return null;
  const frame = drawing().frameOf?.(m), inside = frame?.contentDocument?.getElementById(m);
  // Before 1.2.5 the avatar took all of its room, and its picture was at the bottom.
  const thing = m === "avatar" && !config.scene.places[m]?.frame ? inside?.querySelector(".body:not([hidden])") : inside;
  if (!inside?.childNodes.length || !thing?.offsetWidth || !thing.offsetHeight) return null;
  const room = frame.getBoundingClientRect(), r = thing.getBoundingClientRect();
  return { x: room.x + r.x, y: room.y + r.y, wide: r.width, tall: r.height };
}
function whereIs(m) {
  const p = config.scene.places[m], [wide, tall] = measures();
  const at = shownAt(m) ?? p.frame ?? { x: p.x * wide / 100, y: p.y * tall / 100, wide: p.wide * wide / 100, tall: p.tall * tall / 100 };
  // Upwards: with half a pixel less, the last word would go to the next line.
  return { x: Math.round(at.x), y: Math.round(at.y), wide: Math.ceil(at.wide - .01), tall: Math.ceil(at.tall - .01) };
}
/** Whole pixels, inside of the live, and the percentages that the versions before 1.2.5 understand: as config.rs does it. */
function fitPlace(p) {
  const f = p.frame, [wide, tall] = measures(), part = (n, all) => Math.floor((100 * n + all / 2) / all);
  f.wide = within(Math.round(f.wide), SMALLEST, wide);
  f.tall = within(Math.round(f.tall), SMALLEST, tall);
  f.x = within(Math.round(f.x), 0, wide - f.wide);
  f.y = within(Math.round(f.y), 0, tall - f.tall);
  f.letters = Math.round(10 * within(f.letters, 10, 1000)) / 10;
  p.wide = within(part(f.wide, wide), 5, 100);
  p.tall = within(part(f.tall, tall), 5, 100);
  p.x = Math.min(part(f.x, wide), 100 - p.wide);
  p.y = Math.min(part(f.y, tall), 100 - p.tall);
  delete p.across;
  delete p.down;
  return p;
}
/** Shows one as it is here, without waiting for it to be saved. */
const drawPiece = m => drawing().movePiece?.(m, structuredClone(fitPlace(config.scene.places[m])));
/** And all of them. */
function showScene() {
  const { shape, places, order } = config.scene, visible = order.filter(m => !places[m].hidden);
  drawing().scene?.(structuredClone({ shape, places: Object.fromEntries(visible.map(m => [m, places[m]])), order: visible }));
}
/** The frame of one, as it is seen right now, to change it. What was placed before 1.2.5 gets its own here, and does not look different. */
function frameOn(m) {
  const p = config.scene.places[m], now = whereIs(m);
  if (!p.frame) {
    p.frame = { ...now, letters: 100 * (seenLetters(m) ?? config.style.size) / config.style.size, by_hand: false };
    drawPiece(m);
    const alone = shownAt(m);
    if (alone && Math.abs(alone.wide - now.wide) > 4) {
      if (DRAWINGS.includes(m)) p.frame.letters *= now.wide / alone.wide; else p.frame.by_hand = true;
      Object.assign(p.frame, now);
      drawPiece(m);
    }
  }
  return Object.assign(p.frame, whereIs(m));
}
/** Changes the frame that was `start`, and leaves in its place the point of it that has to stay, from 0 (the left, the top) to 1: the size of
    what is written is not known until it is drawn. */
function change(m, start, values, [across, down]) {
  const f = Object.assign(config.scene.places[m].frame, values), x = start.x + start.wide * across, y = start.y + start.tall * down;
  const put = () => { f.x = x - f.wide * across; f.y = y - f.tall * down; drawPiece(m); };
  put();
  if (BOXES.includes(m) || !shownAt(m)) return;
  const { wide, tall } = whereIs(m);
  Object.assign(f, { wide, tall });
  put();
}
/** What stays where it is when its content changes. */
const heldBy = m => BOXES.includes(m) ? [0, 0] : heldAt(m, config.scene.places[m].frame, measures(), filled(m));

/** While something is moved, and until it is saved: what the app says meanwhile would take it back to where it was. */
let moving = false, turn = 0;
function hold() {
  moving = true;
  drawing().hold?.(true);
  return ++turn;
}
/** If nothing else has been moved since. The page has not listened meanwhile: it is told how everything is. */
function release(mine) {
  if (mine !== turn || !stage) return;
  moving = false;
  drawing().hold?.(false);
  showScene();
}

// ---- Undo: what is placed, and how it looks ----
const STEPS = 50;
let past = [], future = [], present = null, doing = "", last_done = "", done_at = 0;
/** What the panel fills in to have something to show is not a change. */
function snapshot() {
  const bare = (m, o) => { const all = filled(m, o); return all.own_colors ? all : { ...all, text_color: "", nick_color: "", accent_color: "", background: 0 }; };
  const overlays = Object.fromEntries(Object.entries(config.style.overlays).map(([m, o]) => [m, bare(m, o)]).filter(([m, o]) => essence(o) !== essence(bare(m, {}))));
  return structuredClone({ scene: config.scene, style: { ...config.style, overlays }, effects: config.effects });
}
/** Every time something is saved. The same thing again within a second, like an arrow after another, is the same step. */
function noted() {
  if (!stage) return;
  const now = snapshot(), same = doing && doing === last_done && (performance.now() - done_at < 1000 || doing.startsWith("add "));
  if (essence(now) !== essence(present)) {
    if (!same) past.push(present);
    past.splice(0, past.length - STEPS);
    [future, present, last_done, done_at] = [[], now, doing, performance.now()];
  }
  doing = "";
  showSteps();
}
/** What was changed from another device can't be undone from here. */
function forget() {
  [past, future, present] = [[], [], snapshot()];
  showSteps();
  showScene();
}
/** Saves what was just done, and says how it ended. `kind`: see `noted`. */
async function commit(kind = "", said = "") {
  const mine = hold();
  doing = kind;
  await attempt(save);
  release(mine);
  if (stage && mine === turn) tellPlace(said);
}
function travel(from, to, said) {
  if (!from.length) return;
  to.push(present);
  present = from.pop();
  last_done = "";
  Object.assign(config, structuredClone(present));
  paint();
  showScene();
  // What had the keyboard may no longer exist.
  if (document.activeElement === document.body) (stage.querySelector(`.piece[data-m=${picked}]`) ?? $("#add-layer")).focus({ preventScroll: true });
  commit("", said);
}
const undo = () => travel(past, future, t("Undone"));
const redo = () => travel(future, past, t("Done again"));
function showSteps() {
  const back = $("#undo"), forth = $("#redo");
  const focused = [back, forth].find(b => b === document.activeElement);
  back.disabled = !past.length;
  forth.disabled = !future.length;
  // Turned off, it would let go of the keyboard.
  if (focused?.disabled) (focused === back ? forth : back).focus();
}

// ---- The section ----
function openScene(open) {
  if (open === !!stage) return;
  stage = null;
  moving = false;
  turn++;
  $("#scene").replaceChildren(...open ? sceneEditor() : []);
  [past, future, present] = [[], [], open && config.scene ? snapshot() : null];
  if (config.scene) paint();
}
function sceneEditor() {
  const live = el("iframe", { src: "/overlay?m=scene&view", tabIndex: -1, title: t("View") });
  const covered = COVERED.map(p => {
    const shade = el("div", { className: "covered" }, el("span", { textContent: t(p.what) }));
    shade.toggleAttribute("data-side", p.tall > p.wide);
    Object.assign(shade.style, { left: p.x + "%", top: p.y + "%", width: p.wide + "%", height: p.tall + "%" });
    return shade;
  });
  const screen = el("div", { className: "screen" }, live, ...covered), tight = measures => measures.replaceAll(" ", "");
  stage = el("div", { className: "stage" }, screen, ...["x", "y"].map(axis => el("div", { className: "guide", hidden: true, "data-axis": axis })));
  let waiting = 0;
  live.onload = () => live.contentWindow.addEventListener("drawn", () => waiting ||= requestAnimationFrame(() => {
    waiting = 0;
    if (!stage) return;
    if (added) settle();
    putPieces();
  }));
  new ResizeObserver(([{ target }]) => live.style.transform = `scale(${target.clientWidth / live.clientWidth})`).observe(screen);
  const shades = () => stage.classList.toggle("unshaded", Boolean(localStorage.unshaded));
  shades();
  const shade = el("input", { type: "checkbox", id: "shaded", checked: !localStorage.unshaded, onchange: e => { localStorage.unshaded = e.target.checked ? "" : 1; shades(); showNote(); } });
  // What fits in one shape is cut in the other. Undoing it, everything goes back to its place.
  const reshape = e => {
    const { places, order } = config.scene;
    config.scene = { shape: e.target.value, places: {}, order };
    for (const m of [...order].reverse()) {
      const { hidden, locked, frame } = places[m];
      config.scene.places[m] = Object.assign(freePlace(m, frame?.letters, o => config.scene.places[o].frame), { hidden, locked });
    }
    paint();
    showScene();
    putPieces();
  };
  const sticky = iconButton(t("Stick to the edges, the middle and the others (hold Ctrl to move it freely)"), "magnet", () => { localStorage.unstuck = localStorage.unstuck ? "" : 1; sticks(); });
  const sticks = () => sticky.setAttribute("aria-pressed", !localStorage.unstuck);
  sticks();
  const note = el("p", { className: "note" }, el("span", { className: "shaded", textContent: t("More or less: it changes with each phone and with how busy the chat is.") + " " }),
    t("Faded: an example, until there is something to show."));
  return [el("div", { className: "scene" },
    el("div", { className: "picture" },
      el("div", { className: "tools" }, el("select", { name: "scene.shape", "aria-label": t("Width and height"), onchange: reshape }, new Option(`${t("Vertical")} · ${tight(SHAPES.tall)}`, "tall"), new Option(`${t("Horizontal")} · ${tight(SHAPES.wide)}`, "wide")),
        iconButton(t("Undo"), "undo", undo, { id: "undo" }), iconButton(t("Redo"), "redo", redo, { id: "redo" }), sticky),
      stage, el("label", { className: "shaded" }, shade, " " + t("Shade what TikTok covers or cuts off")), note,
      el("div", { id: "scene-says", className: "only-heard", role: "status" }), el("div", { id: "with-arrows", hidden: true, textContent: t("The arrows move it, and with Shift ten times as far.") })),
    el("div", { className: "editor" }, el("h4", { textContent: t("Layers") }), el("label", {}, t("Add an overlay") + " ", el("select", { id: "add-layer", onchange: e => addLayer(e.target.value) })),
      el("p", { className: "note", id: "layers-note" }), el("ul", { id: "layers" }), el("div", { id: "chosen", className: "editor" })))];
}
document.addEventListener("keydown", e => {
  if (!stage || e.defaultPrevented) return;
  // Where something is written, the browser undoes what was typed.
  if (!(e.ctrlKey || e.metaKey) || e.altKey || e.target.closest("textarea, input:not([type=checkbox], [type=range], [type=color])")) return;
  const key = e.key.toLowerCase(), act = key === "y" || key === "z" && e.shiftKey ? redo : key === "z" ? undo : null;
  if (!act) return;
  e.preventDefault();
  act();
});
/** For those who do not see the picture: how it ended, and not every step. */
function tellPlace(said = "") {
  const at = picked && config.scene.places[picked] ? whereIs(picked) : null, name = at && t(OVERLAYS[picked] ?? picked);
  write("#scene-says", [said, at && `${name}: ${t("Left")} ${at.x}, ${t("Top")} ${at.y}, ${t("Wide")} ${at.wide}, ${t("Tall")} ${at.tall}`].filter(Boolean).join(". "));
}

// ---- Layers ----
/** Where it covers the least, from the top down, and at each height first against the left and against the right. Over what TikTok covers,
    only when nothing else is free. `at`: where the others are. `own`: its size, if it is known. */
function freePlace(m, letters = 100, at = whereIs, own = ROOM[m].map(n => 2 * n)) {
  const { shape, places } = config.scene, sizes = measures(), edges = shape === "wide" ? [[40, 1880], [40, 1040]] : [CLEAR.x, CLEAR.y], gap = 20;
  const size = own.map((n, i) => Math.min(edges[i][1] - edges[i][0], n)), [wide, tall] = size;
  const shared = (a, long, b, other) => Math.max(0, Math.min(a + long, b + other) - Math.max(a, b));
  const others = Object.keys(places).filter(o => o !== m && !places[o].hidden).map(at).map(r => ({ x: r.x - gap, y: r.y - gap, wide: r.wide + 2 * gap, tall: r.tall + 2 * gap }));
  const covered = shape === "wide" ? [] : COVERED.map(p => ({ x: p.x * sizes[0] / 100, y: p.y * sizes[1] / 100, wide: p.wide * sizes[0] / 100, tall: p.tall * sizes[1] / 100 }));
  // From the edge of what is seen, and what is before it at the end.
  const from = i => {
    const [least, most] = edges[i], room = sizes[i] - size[i], all = i ? [] : [least, most - size[i]];
    for (let n = 0; n <= room; n += 10) all.push((least + n) % (room + 1));
    return all;
  };
  const columns = from(0);
  let best, least = Infinity;
  for (const y of from(1)) for (const x of columns) {
    const over = (sum, p) => sum + shared(x, wide, p.x, p.wide) * shared(y, tall, p.y, p.tall), covers = 10 * others.reduce(over, 0) + covered.reduce(over, 0);
    if (covers < least) [least, best] = [covers, { x, y, wide, tall, letters, by_hand: false }];
    if (!least) return fitPlace({ frame: best, hidden: false, locked: false });
  }
  return fitPlace({ frame: best, hidden: false, locked: false });
}
/** Puts it in the scene. Returns whether it was missing. */
function showInScene(m) {
  const { places, order } = config.scene;
  if (places[m] && !places[m].hidden) return false;
  if (places[m]) places[m].hidden = false;
  else {
    places[m] = freePlace(m);
    order.unshift(m); // in front, where it is seen
  }
  if (EFFECTS[m]) config.effects[m] = true; // off, there would be nothing to see
  return true;
}
/** The one that was just added, until it is drawn. */
let added = null;
function addLayer(m) {
  if (!m) return;
  showInScene(m);
  // Those with a box have nothing to be measured, and with a picture an alert is much larger than the example.
  if (!BOXES.includes(m) && m !== "alerts") added = m;
  chooseLayer(m);
  commit("add " + m);
}
/** Now that its size is known, it may fit where the usual one did not. */
function settle() {
  const m = added;
  if (!config.scene.places[m] || !shownAt(m)) return;
  added = null;
  const { wide, tall } = whereIs(m);
  config.scene.places[m] = freePlace(m, 100, whereIs, [wide, tall]);
  drawPiece(m);
  commit("add " + m);
}
function removeLayer(m) {
  remove(t(OVERLAYS[m] ?? m), () => {
    delete config.scene.places[m];
    config.scene.order = config.scene.order.filter(o => o !== m);
    picked = null;
  });
}
function chooseLayer(m) {
  picked = m;
  if (openRow) editOverlay(openRow); // closes it
  paint();
}
/** `to`: its new place in the list, where 0 is the one in front. */
function moveLayer(m, to) {
  const { order } = config.scene;
  order.splice(order.indexOf(m), 1);
  order.splice(to, 0, m);
}
/** One row per overlay, like the layers of a drawing program: the first one covers the others. */
function drawLayers() {
  const { places, order } = config.scene, list = $("#layers"), now = JSON.stringify([order, picked, order.map(m => [places[m].hidden, places[m].locked])]);
  if (list.dataset.now === now) return;
  list.dataset.now = now;
  write("#layers-note", t(order.length ? "The first one is in front of the others." : "It is empty: add what you want to see in your live."));
  const focused = list.contains(document.activeElement) && document.activeElement.dataset;
  list.replaceChildren(...order.map((m, i) => {
    const name = t(OVERLAYS[m] ?? m), { hidden, locked } = places[m], action = (what, act, change, off = false) => {
      const b = buttonFor(what, name, () => { change(); paint(); attempt(save); });
      b.dataset.layer = m; b.dataset.act = act; b.disabled = off;
      return b;
    };
    const choose = button(name, () => chooseLayer(m), { className: "name" });
    choose.dataset.layer = m; choose.dataset.act = "choose";
    choose.setAttribute("aria-pressed", m === picked);
    const handle = el("span", { className: "handle", title: t("Drag to change the order"), onpointerdown: e => dragLayer(e, m) }, icon("drag"));
    const li = el("li", { className: (m === picked ? "chosen" : "") + (hidden ? " hidden-layer" : "") }, handle, choose, el("span", { className: "actions" },
      ...m === picked ? [
        action("Bring forward", "forward", () => moveLayer(m, i - 1), i === 0),
        action("Send backward", "backward", () => moveLayer(m, i + 1), i === order.length - 1)] : [],
      ...m === picked || locked ? [action(locked ? "Release" : "Fix in its place", "lock", () => config.scene.places[m].locked = !locked)] : [],
      action(hidden ? "Show" : "Hide", "hide", () => config.scene.places[m].hidden = !hidden),
      ...m === picked ? [buttonFor("Remove", name, () => removeLayer(m))] : []));
    li.dataset.layer = m;
    li.onpointerenter = () => stage.querySelector(`.piece[data-m=${m}]`)?.classList.add("pointed");
    li.onpointerleave = () => stage.querySelector(`.piece[data-m=${m}]`)?.classList.remove("pointed");
    return li;
  }));
  if (focused?.layer) (list.querySelector(`[data-layer=${focused.layer}][data-act=${focused.act}]:enabled`) ?? list.querySelector(`[data-layer=${focused.layer}][data-act=choose]`))?.focus();
  $("#add-layer").replaceChildren(new Option(t("Choose"), ""), ...Object.entries(OVERLAYS).filter(([m]) => m !== "audio" && !(m in places))
    .map(([m, text]) => new Option(t(text) + (EFFECTS[m] ? ` (${upTo(m)})` : ""), m)));
}
function dragLayer(e, m) {
  e.preventDefault();
  const row = e.currentTarget.closest("li"), list = $("#layers");
  // The list and not the handle: moving a row in the page would let go of it.
  list.setPointerCapture(e.pointerId);
  row.classList.add("dragged");
  list.onpointermove = now => {
    const over = [...list.children].find(l => { const r = l.getBoundingClientRect(); return now.clientY >= r.top && now.clientY < r.bottom; });
    if (!over || over === row) return;
    const down = row.compareDocumentPosition(over) & Node.DOCUMENT_POSITION_FOLLOWING, half = over.getBoundingClientRect();
    // Only past its middle: with rows of different height, they would jump back and forth.
    if (down ? now.clientY > half.top + half.height / 2 : now.clientY < half.top + half.height / 2) over[down ? "after" : "before"](row);
  };
  list.onpointerup = list.onpointercancel = () => {
    list.onpointermove = list.onpointerup = list.onpointercancel = null;
    row.classList.remove("dragged");
    const order = [...list.children].map(l => l.dataset.layer);
    if (equal(order, config.scene.order)) return;
    config.scene.order = order;
    chooseLayer(m);
    attempt(save);
  };
}

// ---- Pieces ----
/** Each overlay is a button over the picture: it is chosen by pressing it, and moved by dragging it or with the arrows. */
function drawScene() {
  const { shape, places, order } = config.scene;
  stage.classList.toggle("wide", shape === "wide");
  if (!(picked in places)) picked = order[0] ?? null;
  for (const b of stage.querySelectorAll(".piece")) if (!(b.dataset.m in places) || places[b.dataset.m].hidden) b.remove();
  for (const m of order) {
    if (places[m].hidden) continue;
    let b = stage.querySelector(`.piece[data-m=${m}]`);
    if (!b) {
      const name = t(OVERLAYS[m] ?? m), arrows = () => { if (nudged) commit("arrows " + m); nudged = false; };
      // With the mouse, `drag` says which one.
      b = button("", e => { if (!e.detail) chooseLayer(m); }, { className: "piece", "aria-label": name, "aria-describedby": "with-arrows", onpointerdown: e => drag(e, m), onkeydown: e => pressed(e, m), onkeyup: arrows, onblur: arrows });
      b.dataset.m = m;
      const sides = BOXES.includes(m) ? ["n", "s", "w", "e"] : DRAWINGS.includes(m) ? [] : ["w", "e"];
      const does = side => side.length > 1 ? t("Everything grows, letters too") : "we".includes(side) ? t("Only its width") : t("Only its height");
      b.append(el("span", { textContent: name }), ...[...sides, "nw", "ne", "sw", "se"].map(side => el("i", { "data-side": side, title: does(side) })));
      stage.append(b);
    }
    b.setAttribute("aria-pressed", picked === m);
    b.tabIndex = picked === m ? 0 : -1; // the rest are in the list
    b.classList.toggle("fixed", places[m].locked);
  }
  drawLayers();
  drawChosen();
  putPieces();
  showSteps();
}
function putPieces() {
  const { places, order } = config.scene, [wide, tall] = measures();
  for (const b of stage.querySelectorAll(".piece")) {
    const { m } = b.dataset;
    if (!places[m]) continue;
    const at = whereIs(m);
    b.classList.toggle("high", at.y < .06 * tall);
    b.classList.toggle("low", at.y + at.tall > .94 * tall);
    b.classList.toggle("right", at.x + at.wide / 2 > wide / 2);
    // The chosen one, above all: even under others it can be dragged.
    Object.assign(b.style, { left: 100 * at.x / wide + "%", top: 100 * at.y / tall + "%", width: 100 * at.wide / wide + "%", height: 100 * at.tall / tall + "%", zIndex: picked === m ? order.length + 1 : order.length - order.indexOf(m) });
  }
  showNumbers();
}
/** Its size, its place and its look. */
function drawChosen() {
  const chosen = $("#chosen"), m = picked, off = EFFECTS[m] && !config.effects[m], key = `${m} ${openRow} ${off}`;
  if (chosen.dataset.key === key) return;
  chosen.dataset.key = key;
  if (!m) return chosen.replaceChildren();
  const field = (k, action, more) => {
    const c = el("input", { type: "number", inputMode: "numeric", step: 1, ...more });
    c.dataset.number = k;
    c.oninput = () => { c.dataset.typing = 1; };
    c.onchange = () => {
      delete c.dataset.typing;
      if (c.value) { action(c.valueAsNumber); commit(`${k} ${m}`); }
      putPieces();
    };
    return c;
  };
  const measure = (text, k) => el("label", {}, text + " ", field(k, n => setNumber(m, k, n), { min: 0 }));
  const by = n => () => { setLetters(m, lettersOf(m) + n); putPieces(); commit("letters " + m); };
  const letters = [el("div", { className: "stepper" }, el("label", { htmlFor: "letters", textContent: t("Letter size") }), iconButton(t("Smaller letters"), "less", by(-1)),
    field("letters", n => setLetters(m, n), { id: "letters", min: 1, max: 400 }), iconButton(t("Larger letters"), "add", by(1)))];
  const align = (text, drawn, axis, part) => iconButton(text, "align-" + drawn, () => { alignTo(m, axis, part); putPieces(); commit(); });
  const hug = iconButton(t("Fit to its content"), "hug", () => { hugContent(m); putPieces(); commit(); $("#chosen [data-number=wide]").focus(); }, { id: "hug" });
  const boxed = BOXES.includes(m);
  chosen.replaceChildren(el("h4", { textContent: t(OVERLAYS[m] ?? m) }),
    ...off ? [button(`${t("Turn on")} · ${upTo(m)}`, () => { config.effects[m] = true; paint(); attempt(save); })]
      : EFFECTS[m] ? [button(t("Try"), () => attempt(() => send("/try-effect", { overlay: m })))] : [],
    el("fieldset", { className: "placing", "aria-label": t("Size and place") }, ...DRAWINGS.includes(m) || m === "jar" ? [] : letters,
      el("div", { className: "row align", role: "group", "aria-label": t("Align") }, align(t("To the left"), "left", "x", 0), align(t("To the center"), "center", "x", .5), align(t("To the right"), "right", "x", 1),
        align(t("To the top"), "top", "y", 0), align(t("To the middle"), "middle", "y", .5), align(t("To the bottom"), "bottom", "y", 1), ...boxed || DRAWINGS.includes(m) ? [] : [hug]),
      el("div", { className: "numbers" }, measure(t("Left"), "x"), measure(t("Top"), "y"), measure(t("Wide"), "wide"), ...boxed ? [measure(t("Tall"), "tall")] : [])),
    el("p", { className: "note", id: "chosen-note" }), ...openRow || WITHOUT_LOOK.includes(m) ? [] : lookOf(m, true));
}
function showNumbers() {
  const group = $("#chosen fieldset"), p = config.scene.places[picked];
  if (!group || !p) return;
  const at = { ...whereIs(picked), letters: lettersOf(picked) };
  group.disabled = p.locked || p.hidden;
  for (const c of group.querySelectorAll("[data-number]")) if (!c.dataset.typing && c.value !== String(at[c.dataset.number])) c.value = at[c.dataset.number];
  if ($("#hug")) $("#hug").disabled = !p.frame?.by_hand;
  showNote();
}
/** What can't be told from the picture. */
function showNote() {
  const p = config.scene.places[picked];
  if (!p || !$("#chosen-note")) return;
  const { x, y, wide, tall } = whereIs(picked), notes = [];
  if (p.hidden) notes.push(t("It is hidden: show it in the list to change its size or its place."));
  else if (p.locked) notes.push(t("It is fixed: release it in the list to change its size or its place."));
  else {
    if (shaded() && (x < CLEAR.x[0] || x + wide > CLEAR.x[1] || y < CLEAR.y[0] || y + tall > CLEAR.y[1])) notes.push(t("TikTok covers a part of it."));
    const seen = seenLetters(picked);
    if (seen && p.frame && picked !== "jar" && seen < .97 * config.style.size * p.frame.letters / 100) notes.push(t("Its letters do not fit: they are seen smaller."));
  }
  write("#chosen-note", notes.join(" "));
}

// ---- What the buttons and the numbers do ----
/** In the same measure as the size for all of them. */
function lettersOf(m) {
  const { frame } = config.scene.places[m];
  return Math.round(frame ? config.style.size * frame.letters / 100 : seenLetters(m) ?? config.style.size);
}
function setLetters(m, n) {
  const start = { ...frameOn(m) };
  change(m, start, { letters: 100 * within(n, 1, 400) / config.style.size }, heldBy(m));
}
function setNumber(m, k, n) {
  const start = { ...frameOn(m) }, { frame } = config.scene.places[m], i = ["wide", "tall"].indexOf(k), long = within(n, SMALLEST, measures()[i]);
  if (i < 0) { frame[k] = n; return drawPiece(m); }
  if (DRAWINGS.includes(m)) return grow(m, start, long / start[k], [0, 0]);
  change(m, start, { [k]: long, ...BOXES.includes(m) ? {} : { by_hand: true } }, [0, 0]);
}
function alignTo(m, axis, part) {
  const f = frameOn(m), i = axis === "x" ? 0 : 1, long = [f.wide, f.tall][i];
  let [least, most] = shaded() ? CLEAR[axis] : [0, measures()[i]];
  if (long > most - least) [least, most] = [0, measures()[i]];
  f[axis] = least + (most - least - long) * part;
  drawPiece(m);
}
function hugContent(m) {
  const start = { ...frameOn(m) };
  change(m, start, { by_hand: false }, heldBy(m));
}
/** Everything at once, letters too. */
function grow(m, start, times, still) {
  const values = { letters: start.letters * times, wide: start.wide * times, tall: start.tall * times, by_hand: start.by_hand };
  change(m, start, values, still);
  // What is written in several lines keeps them.
  const { frame } = config.scene.places[m];
  if (!values.by_hand && Math.abs(frame.wide - values.wide) > 4 + .03 * values.wide && !DRAWINGS.includes(m)) change(m, start, { ...values, by_hand: true }, still);
}

// ---- With the mouse, the finger and the arrows ----
/** An arrow has moved it, and it is not saved yet. */
let nudged = false;
function pressed(e, m) {
  const step = { ArrowLeft: [-1, 0], ArrowRight: [1, 0], ArrowUp: [0, -1], ArrowDown: [0, 1] }[e.key], erase = ["Delete", "Backspace"].includes(e.key);
  if (!step && !erase || e.ctrlKey || e.metaKey || e.altKey) return;
  e.preventDefault(); // the page does not move
  if (picked !== m) chooseLayer(m);
  if (config.scene.places[m].locked) return tellPlace(t("It is fixed: release it in the list to change its size or its place."));
  if (erase) return removeLayer(m);
  if (!nudged) hold();
  nudged = true;
  const f = frameOn(m), far = e.shiftKey ? 10 : 1;
  f.x += far * step[0];
  f.y += far * step[1];
  drawPiece(m);
  putPieces();
}
/** What something sticks to: the edges and the middle of the live, those of what TikTok leaves uncovered, and the ones of the others. */
function linesFor(m) {
  const { order, places } = config.scene, lines = [[], []], add = (i, from, long) => lines[i].push({ at: from }, { at: from + long / 2, middle: true }, { at: from + long });
  measures().forEach((n, i) => add(i, 0, n));
  if (shaded()) [CLEAR.x, CLEAR.y].forEach(([from, to], i) => add(i, from, to - from));
  for (const o of order) if (o !== m && !places[o].hidden) {
    const r = whereIs(o);
    add(0, r.x, r.wide);
    add(1, r.y, r.tall);
  }
  return lines;
}
/** The closest line to one of these points, if there is one within reach. An edge goes with an edge, and a middle with a middle. */
function lineNear(lines, points, reach) {
  let best = null;
  for (const p of points) for (const l of lines) {
    const far = l.at - p.at;
    if ("middle" in p && p.middle !== !!l.middle || Math.abs(far) > reach || best && Math.abs(best.far) <= Math.abs(far)) continue;
    best = { far, at: l.at };
  }
  return best;
}
function showGuides(found = []) {
  stage.querySelectorAll(".guide").forEach((g, i) => {
    g.hidden = !found[i];
    if (found[i]) g.style[i ? "top" : "left"] = 100 * found[i].at / measures()[i] + "%";
  });
}
/** Where it was pressed the last time, to know if it is there again. */
let pressedBefore = { x: 0, y: 0, at: 0, side: "" };
function drag(e, m) {
  if (e.button) return;
  const piece = e.currentTarget, side = e.target.dataset.side ?? "", area = stage.getBoundingClientRect(), unit = measures()[0] / area.width, was = structuredClone(config.scene.places[m]);
  let start = null, lines, mine, now = e;
  piece.setPointerCapture(e.pointerId);
  const move = () => {
    if (!start) {
      // A finger is never completely still.
      if (Math.hypot(now.clientX - e.clientX, now.clientY - e.clientY) < 4) return;
      if (picked !== m) chooseLayer(m);
      added = null;
      mine = hold();
      [start, lines] = [{ ...frameOn(m) }, linesFor(m)];
    }
    const by = [(now.clientX - e.clientX) * unit, (now.clientY - e.clientY) * unit], reach = now.ctrlKey || now.metaKey || localStorage.unstuck ? -1 : 5 * unit;
    showGuides(side ? stretch(m, start, side, by, lines, reach, now.shiftKey) : slide(m, start, by, lines, reach));
    putPieces();
  };
  const end = keep => {
    piece.onpointermove = piece.onpointerup = piece.onpointercancel = piece.onlostpointercapture = null;
    removeEventListener("keydown", keys, true);
    removeEventListener("keyup", keys, true);
    if (piece.hasPointerCapture(e.pointerId)) piece.releasePointerCapture(e.pointerId);
    if (!stage) return;
    showGuides();
    if (!start) return keep && choose();
    if (keep) return commit();
    if (config.scene.places[m]) config.scene.places[m] = was;
    release(mine);
    paint();
    tellPlace(t("It goes back to its place"));
  };
  /** Pressed without moving it: the one that is seen there, or, on pressing again, the next one under it. */
  const choose = () => {
    const { x, y, at } = pressedBefore, since = e.timeStamp - at, again = Math.hypot(e.clientX - x, e.clientY - y) < 5, twice = again && since < 400 && side === pressedBefore.side;
    pressedBefore = { x: e.clientX, y: e.clientY, at: e.timeStamp, side };
    if (side) {
      if (twice && side.length === 1 && !BOXES.includes(m)) { hugContent(m); putPieces(); commit(); }
      return;
    }
    const { places, order } = config.scene, spot = [(e.clientX - area.left) * unit, (e.clientY - area.top) * unit];
    const here = order.filter(o => { const p = whereIs(o); return !places[o].hidden && !places[o].locked && spot[0] >= p.x && spot[0] <= p.x + p.wide && spot[1] >= p.y && spot[1] <= p.y + p.tall; });
    chooseLayer(here[again && !twice ? (here.indexOf(picked) + 1) % here.length : 0] ?? m);
    stage.querySelector(`.piece[data-m=${picked}]`)?.focus({ preventScroll: true }); // for the arrows
  };
  const keys = k => {
    if (k.type === "keydown" && k.key === "Escape") { k.preventDefault(); k.stopPropagation(); end(false); }
    // Pressing or letting go of these is noticed at once, without waiting for the mouse to move.
    else if (start && ["Control", "Meta", "Shift"].includes(k.key)) { now = { clientX: now.clientX, clientY: now.clientY, ctrlKey: k.ctrlKey, metaKey: k.metaKey, shiftKey: k.shiftKey }; move(); }
  };
  addEventListener("keydown", keys, true);
  addEventListener("keyup", keys, true);
  piece.onpointermove = n => { now = n; move(); };
  piece.onpointerup = () => end(true);
  piece.onpointercancel = piece.onlostpointercapture = () => end(false);
}
/** Takes it to another place. Returns what it stuck to. */
function slide(m, start, by, lines, reach) {
  const f = config.scene.places[m].frame, found = [];
  [["x", "wide"], ["y", "tall"]].forEach(([from, long], i) => {
    const at = within(start[from] + by[i], 0, measures()[i] - start[long]), line = lineNear(lines[i], [{ at, middle: false }, { at: at + start[long] / 2, middle: true }, { at: at + start[long], middle: false }], reach);
    f[from] = at + (line?.far ?? 0);
    found[i] = line;
  });
  drawPiece(m);
  return found;
}
/** By a corner everything grows, and the opposite one stays where it is. By a side, only its width, or its height if it has a box of its own.
    `free`: a box, by a corner, in any proportion and without changing its letters. */
function stretch(m, start, side, by, lines, reach, free) {
  const boxed = BOXES.includes(m), towards = [side.includes("w") ? -1 : side.includes("e") ? 1 : 0, side.includes("n") ? -1 : side.includes("s") ? 1 : 0], keys = ["wide", "tall"];
  const still = towards.map(n => n < 0 ? 1 : 0), fixed = [start.x + start.wide * still[0], start.y + start.tall * still[1]];
  const least = boxed || side.length > 1 ? SMALLEST : Math.max(SMALLEST, 3 * 2 * config.style.size * start.letters / 100);
  /** How long each side is asked to be, up to the edge of the live, and the line it sticks to. */
  const asked = i => {
    const most = towards[i] > 0 ? measures()[i] - fixed[i] : fixed[i], long = within(start[keys[i]] + towards[i] * by[i], Math.min(least, most), most);
    const line = lineNear(lines[i], [{ at: fixed[i] + towards[i] * long }], reach);
    return { long: line && Math.abs(line.at - fixed[i]) >= least ? Math.abs(line.at - fixed[i]) : long, most, line };
  };
  const found = [];
  if (side.length === 1 || boxed && free) {
    const values = side.length === 1 && !boxed ? { by_hand: true } : {};
    towards.forEach((n, i) => { if (n) { const { long, line } = asked(i); values[keys[i]] = long; found[i] = line; } });
    change(m, start, values, still);
    return found;
  }
  // The pointer over the diagonal: with only one of the two sides, going along the other would do nothing.
  const wanted = (start.wide * (start.wide + towards[0] * by[0]) + start.tall * (start.tall + towards[1] * by[1])) / (start.wide ** 2 + start.tall ** 2);
  const most = Math.min(...keys.map((k, i) => (towards[i] > 0 ? measures()[i] - fixed[i] : fixed[i]) / start[k]), 1000 / start.letters);
  let times = within(wanted, Math.min(1, Math.max(10 / start.letters, SMALLEST / start.wide, SMALLEST / start.tall)), most), line, axis;
  keys.forEach((k, i) => {
    const near = lineNear(lines[i], [{ at: fixed[i] + towards[i] * start[k] * times }], reach);
    if (near && (!line || Math.abs(near.far) < Math.abs(line.far))) [line, axis] = [near, i];
  });
  if (line) times = Math.min(most, Math.abs(line.at - fixed[axis]) / start[keys[axis]]);
  grow(m, start, times, still);
  if (line) found[axis] = line;
  return found;
}

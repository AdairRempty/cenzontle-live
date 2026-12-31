// The games drawn as a small 2D scene, for whoever turns it on: a tug of war, a drum of balls, a gavel… overlay.html only downloads
// this file then, and the light ones stay as they are. Everything is made of elements that only move and turn, which the browser
// does without drawing them again, and what repeats goes in few steps, as in a cut-out film: it costs a fraction of moving smoothly.
// With the game over, nothing moves. In a block, so that its names do not get in the way of the others.

{
const simple = matchMedia("(prefers-reduced-motion: reduce)").matches;
/** The scene there is, to change it instead of starting over with each vote. */
let kind = "", parts = null;
/** The game that was going on, to celebrate its end and not one that was already over on opening the page. */
let wasOpen = "";
function made(name, build) {
  if (name !== kind || !box.firstChild) {
    kind = name;
    parts = build();
    box.replaceChildren(...parts.all);
    parts.isNew = true;
  } else parts.isNew = false;
  return parts;
}
function clear() {
  kind = "";
  clearTimeout(advancing);
  box.replaceChildren();
}
/** Whether it was another one. */
function write(e, text) {
  if (e.textContent === text) return false;
  e.textContent = text;
  return true;
}
const move = (e, steps, duration, more = {}) => simple ? undefined : e.animate(steps, { duration, easing: "ease-out", ...more });
const pop = (e, delay = 0) => move(e, [{ transform: "scale(0)" }, { transform: "scale(1.25)", offset: .6 }, { transform: "scale(1)" }], 450, { delay, fill: "backwards" });
const bump = e => move(e, [{ transform: "scale(1)" }, { transform: "scale(1.3)" }, { transform: "scale(1)" }], 300);
const hop = (e, times = 1) => move(e, [{ transform: "none" }, { transform: "translateY(-32%)" }, { transform: "none" }], 420, { iterations: times, easing: "ease-in-out" });
/** If what changed is a number, it is also noticed. */
const count = (e, n) => write(e, number(n)) && !parts.isNew && bump(e);

/** Paper, over the whole source, or in a scene around what is seen. Only when something ends while it is being watched. */
function party() {
  if (simple) return;
  const paper = el("paper", "");
  (document.body.classList.contains("placed") ? box : document.body).append(paper);
  const { offsetWidth: wide, offsetHeight: tall } = paper;
  for (let i = 0; i < 44; i++) {
    const p = el("", ""), x = Math.random() * 100;
    p.style.left = x + "%";
    p.style.background = COLOURS[i % COLOURS.length];
    paper.append(p);
    p.animate([{ transform: `translateY(${-.05 * tall}px)` }, { transform: `translate(${(Math.random() - .5) * .3 * wide}px, ${1.08 * tall}px) rotate(${(Math.random() - .5) * 6}turn)` }],
      { duration: 1700 + Math.random() * 1500, delay: Math.random() * 500, easing: "cubic-bezier(.3, .5, .7, 1)", fill: "both" });
  }
  setTimeout(() => paper.remove(), 3800);
}

const INK = "#2b2030", line = { stroke: INK, "stroke-width": 4, "stroke-linejoin": "round", "stroke-linecap": "round" };
/** The bird of the app, looking to the right. `mood`: a class that moves it. */
function bird(mood = "", colour = "var(--accent)") {
  const e = el("bird " + mood, "", svg("svg", { viewBox: "-2 -2 126 104" },
    svg("path", { d: "M52 78V97M66 78V97", ...line, stroke: "#ffb02e", "stroke-width": 5 }),
    svg("path", { d: "M32 46L2 32L10 62L34 64Z", fill: "currentColor", ...line }), svg("path", { d: "M32 46L2 32L10 62L34 64Z", fill: "#0003" }),
    svg("path", { d: "M76 17Q70 3 58 5Q66 11 68 22Z", fill: "currentColor", ...line }),
    svg("path", { d: "M84 14C98 14 106 24 104 38C102 62 88 84 60 84C38 84 24 70 26 56C28 44 42 42 54 38C66 34 64 14 84 14Z", fill: "currentColor", ...line }),
    svg("path", { d: "M96 52C92 70 78 81 60 81C50 81 42 78 36 72C60 74 82 66 96 52Z", fill: "#fff8" }),
    svg("path", { d: "M103 29L121 36L102 43Z", fill: "#ffc24d", ...line }),
    svg("path", { d: "M36 52Q56 42 72 54Q58 74 40 66Z", fill: "#0003", ...line }),
    svg("circle", { cx: 88, cy: 32, r: 7, fill: "#fff" }), svg("circle", { cx: 90, cy: 32, r: 4, fill: INK })));
  e.style.color = colour;
  return e;
}
const mood = (e, m) => { e.className = "bird " + m; };

// ---- Duel and battle: whoever has more pulls the rope to their side. ----
const SIDES = ["var(--accent)", "var(--nick)", "#ffc24d", "#6ee7a0"];
/** `sides`: name, value and what is said below. `left`: the time, if it is known. */
function contest(name, sides, open, left, below) {
  const two = sides.length === 2, most = Math.max(...sides.map(s => s.value)), won = sides.filter(s => s.value === most).length === 1 ? sides.findIndex(s => s.value === most) : -1;
  const p = made(name + sides.length, () => {
    const teams = sides.map(() => ({ name: el("nick", ""), value: el("big", ""), what: el("what", "") })), birds = sides.map((_, i) => bird("", SIDES[i % SIDES.length]));
    const middle = el("", ""), note = el("what", ""), columns = teams.map(e => el("team", "", e.name, e.value, e.what));
    if (!two) {
      const blocks = sides.map(() => el("block", ""));
      return { teams, birds, middle, note, columns, blocks, all: [el("podium", "", ...birds.map((b, i) => el("place", "", b, blocks[i]))), el("versus several", "", ...columns), middle, note] };
    }
    const pull = el("pull", "", birds[0], el("rope", "", el("knot", "")), birds[1]);
    birds[1].style.scale = "-1 1";
    return { teams, birds, middle, note, columns, pull, all: [el("versus", "", columns[0], middle, columns[1]), el("tug", "", el("mark", ""), pull), note] };
  });
  clearTimeout(advancing);
  sides.forEach((s, i) => {
    write(p.teams[i].name, s.name);
    count(p.teams[i].value, s.value);
    write(p.teams[i].what, open ? s.what ?? "" : "");
    p.columns[i].classList.toggle("won", !open && i === won);
  });
  p.middle.replaceChildren(open && left !== null ? countdown(left, "box") : el("", open || two ? t("versus") : ""));
  write(p.note, below);
  const total = sides.reduce((n, s) => n + s.value, 0);
  if (two) p.pull.style.transform = `translateX(${total ? (.5 - sides[0].value / total) * 28 : 0}%)`;
  else p.blocks.forEach((b, i) => b.style.height = .4 + 2.6 * (most ? sides[i].value / most : 0) + "em");
  if (p.open === open) return;
  p.birds.forEach((b, i) => mood(b, open ? two ? "pulls" : "waits" : won < 0 ? "" : i === won ? "wins" : "loses"));
  if (!open && p.open && won >= 0) party();
  p.open = open;
}

// ---- Letters, each one on a card ----
/** Turns over those that changed. */
function cards(row, text, className = "") {
  const letters = [...text], before = [...row.children];
  row.style.fontSize = Math.max(.85, Math.min(1.5, 11.5 / letters.length)) + "em"; // up to thirteen, in one line
  if (before.length !== letters.length) { row.replaceChildren(...letters.map(() => el("card", ""))); before.length = 0; }
  [...row.children].forEach((c, i) => {
    const blank = letters[i] === " ", hidden = letters[i] === "_";
    if (!write(c, hidden ? "" : letters[i]) && before.length && c.className.includes(className)) return;
    c.className = `card ${className}${blank ? " blank" : hidden ? " hidden" : ""}`;
    move(c, [{ transform: "rotateX(90deg)" }, { transform: "none" }], 260, { delay: before.length ? 0 : i * 45, fill: "backwards" });
  });
}

const LIGHT_RACE = paint.race, BALLS = 30, QUIZ_MS = 60000; // as in quiz.rs
Object.assign(paint, {
  duel: d => d ? contest("duel", d.teams.map(e => ({ name: e.name, value: e.total, what: e.gift })), d.open, d.t, d.open ? t("type_team") : "") : clear(),
  battle: d => d ? contest("battle", d.sides.map(s => ({ name: s.nick || t("battle_rival"), value: s.points })), d.open, d.t, d.helpers.length ? t("battle_helpers") + " " + d.helpers.join(", ") : "") : clear(),

  /** A drum with a ball for each one. The one that comes out has the name of whoever won. */
  raffle(d) {
    if (!d.word) return clear();
    const out = !d.open && d.winner, p = made(out ? "raffled" : "raffle", () => {
      const title = el("", ""), big = el("big nick", ""), cage = el("cage", ""), much = el("", ""), b = bird(out ? "wins" : "waits");
      return { title, big, cage, much, all: [title, big, el("drawn", "", b, el("drum", "", cage)), ...out ? [] : [much]] };
    });
    write(p.title, t(out ? "winner" : d.open ? "raffle" : "raffle_closed"));
    write(p.big, out ? d.winner : d.word);
    if (out) {
      if (!p.isNew) return;
      p.cage.parentNode.classList.add("out");
      p.cage.append(el("ball", "★"));
      pop(p.big, 250);
      pop(p.cage.firstChild);
      if (wasOpen === "raffle") party();
      return void (wasOpen = "");
    }
    wasOpen = "raffle";
    write(p.much, `${number(d.participants)} ${t("joined")}`);
    for (let i = p.cage.children.length; i < Math.min(BALLS, d.participants); i++) {
      const ball = el("ball", ""), far = 38 * Math.sqrt((i + .5) / BALLS), at = i * 2.4;
      ball.style.background = COLOURS[i % COLOURS.length];
      ball.style.left = 50 + far * Math.cos(at) + "%";
      ball.style.top = 50 + far * Math.sin(at) + "%";
      p.cage.append(ball);
      pop(ball);
    }
    while (p.cage.children.length > d.participants) p.cage.lastChild.remove();
  },

  /** Each option is a lane, and the bird of the one with more votes goes ahead. */
  poll(d) {
    if (!d.options.length) return clear();
    const total = d.options.reduce((s, o) => s + o.votes, 0) || 1, most = Math.max(1, ...d.options.map(o => o.votes));
    const p = made("poll" + d.options.length, () => {
      const title = document.createElement("h2");
      const lanes = d.options.map((_, i) => ({ text: el("", ""), bird: bird("", COLOURS[i % COLOURS.length]), run: el("run", ""), crown: el("crown", "👑") }));
      lanes.forEach(l => l.run.append(l.bird, l.crown));
      const under = el("", "");
      return { title, lanes, under, all: [title, ...lanes.flatMap(l => [l.text, el("lane", "", l.run)]), under] };
    });
    clearTimeout(advancing);
    write(p.title, d.question);
    p.under.replaceChildren(...underPoll(d));
    d.options.forEach((o, i) => {
      const l = p.lanes[i], more = l.votes !== undefined && o.votes > l.votes;
      write(l.text, `${i === d.right ? "✅ " : ""}${i + 1}. ${o.text}: ${Math.round(100 * o.votes / total)}\u00a0% (${number(o.votes)})`);
      l.votes = o.votes;
      l.run.style.transform = `translateX(${100 * o.votes / total * .86}%)`;
      l.crown.hidden = o.votes !== most;
      if (more) hop(l.bird, 2);
    });
    if (d.right !== null && p.right === null) { hop(p.lanes[d.right].bird, 5); party(); }
    p.right = d.right;
  },

  /** The bird asks, and the answer is turned over letter by letter. */
  quiz(d) {
    if (!d) return clear();
    const over = d.answer !== null, asked = d.game === "number" ? t("quiz_between").replace("{a}", d.between[0]).replace("{b}", d.between[1]) : d.text;
    const inCards = ["word", "letters", "sum"].includes(d.game) && asked.length <= 24;
    const p = made("quiz" + d.game, () => {
      const title = el("what", ""), question = el("asked", ""), row = el("cards", ""), b = bird(), time = el("", ""), fill = el("", ""), winner = el("asked nick", "");
      return { title, question, row, bird: b, time, fill, winner, all: [title, el("host", "", b, question), row, time, el("bar", "", fill), winner] };
    });
    clearTimeout(advancing);
    write(p.title, t("quiz_" + d.game));
    // With an answer, the question still matters if it says what it is about.
    write(p.question, inCards || over && d.game !== "questions" && d.game !== "sum" ? "" : asked);
    p.question.hidden = !p.question.textContent;
    if (over) cards(p.row, String(d.answer), "right");
    else if (inCards) cards(p.row, asked);
    else p.row.replaceChildren();
    p.time.replaceChildren(...over ? [] : [countdown(d.t, "box")]);
    p.fill.parentNode.hidden = over;
    p.fill.getAnimations().forEach(a => a.cancel());
    // In as many steps as seconds: the clock next to it does not move more often either.
    if (!over) p.fill.animate([{ transform: "scaleX(1)" }, { transform: "scaleX(0)" }], { duration: QUIZ_MS, easing: "steps(60)", fill: "both" }).currentTime = QUIZ_MS - d.t;
    write(p.winner, over && d.winner ? "🏆 " + d.winner : "");
    if (p.over === over) return;
    mood(p.bird, !over ? "thinks" : d.winner ? "wins" : "loses");
    if (over && p.over === false && d.winner) { pop(p.winner, 300); party(); }
    p.over = over;
  },

  /** The bird has the gavel, and each new offer brings coins. */
  auction(d) {
    if (!d) return clear();
    const p = made("auction", () => {
      const item = el("big", ""), time = el("", ""), top = el("offers", ""), note = el("what", ""), gavel = el("gavel", "", svg("svg", { viewBox: "0 0 60 60" },
        svg("path", { d: "M30 30L54 54", ...line, "stroke-width": 11 }), svg("path", { d: "M30 30L54 54", ...line, stroke: "#c98a4b", "stroke-width": 5 }),
        svg("rect", { x: 6, y: 14, width: 36, height: 20, rx: 4, transform: "rotate(-45 24 24)", fill: "#a9683a", ...line })));
      const b = bird("waits"), coins = el("coins", "");
      return { item, time, top, note, gavel, bird: b, coins, all: [item, el("host", "", b, el("desk", "", gavel, coins, el("block", ""))), time, top, note] };
    });
    clearTimeout(advancing);
    write(p.item, d.item);
    p.time.replaceChildren(d.open ? countdown(d.t, "box") : el("box", t("ends")));
    write(p.note, d.open ? t("bid") : "");
    const best = d.top[0]?.value ?? 0;
    p.top.replaceChildren(...d.top.length ? d.top.slice(0, 3).map((o, i) => el("row", "", el("", i + 1 + "."), ...fromTikTok("photo", o.photo), el("nick", o.nick), el("", number(o.value)))) : [el("", t("nobody"))]);
    if (!p.isNew && best > p.best) {
      hop(p.top.firstChild);
      for (let i = 0; i < 6; i++) {
        const coin = el("coin", "");
        coin.style.left = 15 + 14 * i + "%";
        p.coins.append(coin);
        const falls = move(coin, [{ transform: "translateY(-4em)", opacity: 1 }, { transform: "none", opacity: 1, offset: .8 }, { transform: "none", opacity: 0 }], 900, { delay: i * 70, fill: "both", easing: "ease-in" });
        if (falls) falls.onfinish = () => coin.remove(); else coin.remove();
      }
    }
    p.best = best;
    if (p.open === d.open) return;
    if (!d.open && p.open) {
      move(p.gavel, [{ transform: "rotate(0)" }, { transform: "rotate(50deg)" }, { transform: "rotate(-55deg)", offset: .8 }, { transform: "rotate(0)" }], 420, { iterations: 3 });
      if (d.top.length) setTimeout(party, 1000);
    }
    mood(p.bird, d.open ? "waits" : d.top.length ? "wins" : "loses");
    p.open = d.open;
  },

  /** With its bulbs, and a pointer that hits every pin. */
  wheel(d) {
    if (!d) return clear();
    clearTimeout(advancing);
    kind = "wheel";
    const n = d.options.length, part = 360 / n, end = 5 * 360 + 360 - (d.result + .5) * part, at = (a, r) => `${(r * Math.sin(a * Math.PI / 180)).toFixed(2)} ${(-r * Math.cos(a * Math.PI / 180)).toFixed(2)}`;
    const slices = d.options.map((text, i) => {
      const fill = COLOURS[i === n - 1 && i % COLOURS.length === 0 && n > 1 ? 1 : i % COLOURS.length], short = text.length > 16 ? text.slice(0, 15) + "…" : text;
      const shape = n === 1 ? svg("circle", { r: 100, fill }) : svg("path", { d: `M0 0L${at(i * part, 100)}A100 100 0 ${part > 180 ? 1 : 0} 1 ${at((i + 1) * part, 100)}Z`, fill, stroke: "#fff", "stroke-width": 1.5 });
      return svg("g", {}, shape, svg("text", { transform: `rotate(${(i + .5) * part - 90}) translate(76 0)`, "text-anchor": "end", "dominant-baseline": "central", "font-size": Math.min(16, 460 / 3 / n + 3, 112 / short.length), ...EDGED }, short));
    });
    // A pin where each slice begins. With very many they would be a ring.
    const pins = n <= 24 ? slices.map((_, i) => svg("circle", { r: 2.6, fill: "#fff", transform: `translate(${at(i * part, 97)})` })) : [];
    const disc = svg("svg", { viewBox: "-120 -120 240 240", class: "disc" }, ...slices, ...pins);
    const bulbs = odd => svg("svg", { viewBox: "-120 -120 240 240", class: "bulbs" + (odd ? " odd" : "") }, ...Array.from({ length: 12 }, (_, i) => svg("circle", { r: 4, fill: "#ffe9a8", transform: `translate(${at((2 * i + odd) * 15, 110)})` })));
    const rim = svg("svg", { viewBox: "-120 -120 240 240" }, svg("circle", { r: 110, fill: "none", ...line, "stroke-width": 20 }), svg("circle", { r: 110, fill: "none", stroke: "#a8324f", "stroke-width": 14 }));
    const hub = svg("svg", { viewBox: "-120 -120 240 240" }, svg("circle", { r: 13, fill: "#ffc24d", ...line }));
    const pointer = el("pointer", "", svg("svg", { viewBox: "-14 0 28 40" }, svg("path", { d: "M-11 3H11L0 36Z", fill: "#fff", ...line })));
    const result = el("box", "", ...d.nick ? [el("nick", d.nick)] : [], el("big", d.options[d.result])), wheel = el("fair", "", rim, disc, bulbs(0), bulbs(1), hub, pointer);
    result.style.visibility = "hidden";
    box.replaceChildren(wheel, result);
    const passed = Math.min(d.t, SPIN_MS), turns = [], ticks = [];
    // The way it slows down is written here, and not as an `easing`, to know when each pin goes by.
    for (let i = 0; i <= 80; i++) {
      const angle = end * (1 - (1 - i / 80) ** 3), near = (angle % part) / part, fast = i < 45;
      turns.push({ transform: `rotate(${angle}deg)` });
      ticks.push({ transform: `rotate(${fast ? i % 2 ? -20 : -12 : i === 80 ? 0 : -26 * near ** 2}deg)` });
    }
    disc.animate(turns, { duration: SPIN_MS, fill: "both" }).currentTime = passed;
    pointer.animate(ticks, { duration: SPIN_MS, fill: "both" }).currentTime = passed;
    wheel.classList.add("lit");
    const seen = d.t < SPIN_MS;
    advancing = setTimeout(() => {
      result.style.visibility = "";
      slices.forEach((s, i) => i !== d.result && s.firstChild.setAttribute("opacity", .45));
      setTimeout(() => wheel.classList.remove("lit"), 2500);
      if (seen) { pop(result); party(); }
    }, SPIN_MS - d.t);
  },

  /** The same race, on a field, with marbles that roll and three steps for those who arrive first. */
  race(d) {
    if (!d) { kind = ""; return LIGHT_RACE(d); }
    if (d.finished) {
      const three = d.order.slice(0, 3), order = [1, 0, 2].filter(i => i < three.length);
      const p = made("raced", () => {
        const places = order.map(i => {
          const r = d.runners[three[i]], m = el("marble", r.photo ? "" : [...r.nick][0]?.toUpperCase() ?? "", ...fromTikTok("face", r.photo)), block = el("block", i + 1);
          m.style.background = `hsl(${three[i] * 137} 75% 45%)`;
          block.style.height = 3.4 - i + "em";
          return el("place", "", el("nick", r.nick), m, block);
        });
        return { places, all: [el("", t("winner")), el("big nick", d.runners[three[0]].nick), el("podium", "", ...places)] };
      });
      if (p.isNew) {
        again = null;
        p.places.forEach((e, i) => hop(e.children[1], order[i] ? 2 : 6));
        if (wasOpen === "race") party();
        wasOpen = "";
      }
      return;
    }
    wasOpen = "race";
    const before = box.querySelectorAll(".grid .marble").length, was = box.firstChild;
    LIGHT_RACE(d);
    if (box.firstChild === was) return;
    kind = "race";
    if (d.open) return [...box.querySelectorAll(".grid .marble")].slice(before).forEach(m => pop(m));
    const track = box.querySelector(".track"), tree = (x, y, s) => svg("g", { transform: `translate(${x} ${y}) scale(${s})` }, svg("path", { d: "M0 0V-16", ...line, "stroke-width": 7 }), svg("circle", { cy: -28, r: 17, fill: "#3fae6a", ...line }));
    const field = svg("svg", { viewBox: "0 0 420 440" }, svg("rect", { x: 3, y: 3, width: 414, height: 434, rx: 26, fill: "#7ccf7f", ...line, class: "field" }),
      ...[[70, 85], [250, 88], [150, 178], [350, 172], [70, 268], [260, 268], [160, 358], [330, 358]].map(([x, y], i) => svg("ellipse", { cx: x, cy: y, rx: 26, ry: 5, fill: i % 2 ? "#69bd70" : "#94dd90" })),
      tree(28, 128, .8), tree(208, 94, .7), tree(300, 184, .7), tree(205, 274, .7), tree(110, 364, .7));
    track.prepend(field);
    const goal = track.querySelector(".goal");
    goal.replaceWith(svg("g", {}, ...Array.from({ length: 16 }, (_, i) => svg("rect", { x: 372 + 6 * (i % 2), y: 377 + 5.8 * (i >> 1), width: 6, height: 5.8, fill: (i + (i >> 1)) % 2 ? "#fff" : INK }))));
    for (const m of track.querySelectorAll(".marble")) {
      const inside = el("", "", ...m.childNodes);
      m.append(inside);
      if (d.t < RACE_MS) move(inside, [{ transform: "rotate(0)" }, { transform: `rotate(${11 + Math.random() * 4}turn)` }], RACE_MS - d.t, { easing: "steps(150)" });
    }
  },
});

document.head.append(Object.assign(document.createElement("style"), { textContent: `
  [hidden] { display: none !important; }
  .bird { width: 4em; flex: none; transform-origin: 50% 95%; }
  .bird svg, .fair svg, .gavel svg, .pointer svg { display: block; width: 100%; overflow: visible; }
  .bird.waits { animation: waits .9s steps(5) infinite alternate; }
  .bird.thinks { animation: thinks 1.6s steps(6) infinite alternate; }
  .bird.pulls { animation: pulls .45s steps(4) infinite alternate; }
  .bird.wins { animation: wins .42s ease-in-out 12 alternate; }
  .bird.loses { transform-origin: 50% 50%; transform: translateY(9%) rotate(172deg); filter: grayscale(.8); transition: transform .5s ease-in; }
  @keyframes waits { to { transform: translateY(-5%) rotate(-3deg); } }
  @keyframes thinks { from { transform: rotate(-7deg); } to { transform: rotate(6deg); } }
  @keyframes pulls { from { transform: rotate(-12deg); } to { transform: rotate(-20deg); } }
  @keyframes wins { to { transform: translateY(-30%); } }
  .paper { position: fixed; inset: 0; overflow: hidden; pointer-events: none; z-index: 2; }
  .paper div { position: absolute; top: 0; width: 1.8vmin; height: 2.8vmin; }
  .tug { position: relative; height: 5.4em; overflow: hidden; margin-top: .3em; }
  .tug::after { content: ""; position: absolute; inset: auto 0 0; height: .5em; border-radius: .25em; background: #7ccf7f; border: 2px solid ${INK}; box-sizing: border-box; }
  .tug .mark { position: absolute; left: calc(50% - 2px); bottom: .4em; height: 3em; border-left: 4px dashed var(--text); opacity: .7; }
  .pull { position: absolute; inset: 0 0 .3em; display: flex; align-items: end; justify-content: center; transition: transform .8s cubic-bezier(.3, 1.3, .6, 1); }
  .rope { position: relative; flex: 0 1 6em; height: .42em; margin: 0 -.9em 1.25em; background: repeating-linear-gradient(115deg, #d9a866 0 .3em, #b5803f .3em .6em); border: 2px solid ${INK}; border-radius: .3em; }
  .knot { position: absolute; left: calc(50% - .45em); top: -.35em; width: .9em; height: 1.4em; background: #ffc24d; border: 2px solid ${INK}; border-radius: .2em; box-sizing: border-box; }
  .podium { display: flex; justify-content: center; align-items: end; gap: .3em; padding-top: 1.2em; }
  .place { display: flex; flex-direction: column; align-items: center; flex: 0 1 5em; min-width: 0; }
  #battle .podium { gap: 1em; }
  #battle .place { flex: 1; }
  .place .nick { max-width: 100%; overflow: hidden; text-overflow: ellipsis; white-space: nowrap; font-size: .8em; }
  .podium .block { width: 100%; box-sizing: border-box; background: #ffc24d; border: 2px solid ${INK}; border-radius: .3em .3em 0 0; color: ${INK}; text-shadow: none; font-weight: 800; transition: height .8s; }
  .podium .marble { width: 2.2em; height: 2.2em; font-size: 1em; }
  .drawn { display: flex; justify-content: center; align-items: end; gap: .2em; margin: .3em 0; }
  .drum { width: 6.4em; height: 6.4em; border-radius: 50%; border: .3em solid #ffc24d; outline: 2px solid ${INK}; background: #fff3; overflow: hidden; }
  .cage { position: relative; width: 100%; height: 100%; animation: turns 5s steps(60) infinite; }
  @keyframes turns { to { transform: rotate(1turn); } }
  .ball { position: absolute; width: .95em; height: .95em; margin: -.47em; border-radius: 50%; border: 2px solid ${INK}; box-sizing: border-box; }
  .drum.out { width: 3.2em; height: 3.2em; border: 0; outline: 0; background: none; overflow: visible; }
  .drum.out .cage { animation: none; }
  .drum.out .ball { position: static; margin: 0; width: 100%; height: 100%; background: #ffc24d; color: ${INK}; text-shadow: none; font-size: 1em; line-height: 3em; }
  .drum.out .ball { box-shadow: inset -.3em -.4em 0 #0002; }
  .lane { height: 2.8em; margin: .1em 0 .5em; overflow: hidden; border-bottom: .3em dotted var(--text); }
  .run { position: relative; height: 100%; transition: transform .6s ease-out; }
  .run .bird { position: absolute; left: 0; bottom: -.05em; width: 2.5em; }
  .run .crown { position: absolute; left: 1.55em; top: -.3em; font-size: .8em; rotate: 12deg; }
  .host { display: flex; justify-content: center; align-items: end; gap: .5em; margin: .2em 0; }
  .host .asked { overflow-wrap: anywhere; background: #fff; color: ${INK}; text-shadow: none; border: 2px solid ${INK}; border-radius: .6em; padding: .2em .6em; margin-bottom: .6em; }
  .cards { display: flex; flex-wrap: wrap; justify-content: center; gap: .18em; perspective: 12em; }
  .card { min-width: 1.35em; padding: 0 .12em; box-sizing: border-box; line-height: 1.5; text-align: center; border-radius: .2em; background: #fff; color: ${INK}; border: 2px solid ${INK}; text-shadow: none; font-weight: 800; min-height: 1.6em; }
  .card.hidden { background: #7a5cff; }
  .card.right { background: #6ee7a0; }
  .card.blank { background: none; border-color: transparent; min-width: .5em; }
  #quiz .bar { max-width: 14em; margin-inline: auto; margin-top: .4em; }
  #quiz .bar div { transform-origin: left; transition: none; }
  .desk { position: relative; width: 5em; }
  .desk .block { height: 1.1em; background: #a9683a; border: 2px solid ${INK}; border-radius: .25em; }
  .gavel { width: 2.8em; margin: 0 auto -.1em; transform-origin: 90% 90%; }
  .coins { position: absolute; inset: auto 0 1em; height: .9em; }
  .coin { position: absolute; bottom: 0; width: .85em; height: .85em; border-radius: 50%; background: #ffc24d; border: 2px solid ${INK}; box-sizing: border-box; }
  .fair { position: relative; margin: auto; width: min(100vw - 24px, max(45vh, 100vh - 24px - 4.6em)); aspect-ratio: 1; overflow: hidden; }
  .fair svg { position: absolute; inset: 0; }
  .fair text { font-weight: 700; text-shadow: none; }
  .fair .pointer { position: absolute; left: 44%; top: 0; width: 12%; transform-origin: 50% 12%; }
  .fair .pointer svg { position: static; }
  .fair.lit .bulbs { animation: blinks .7s steps(1) infinite; }
  .fair.lit .bulbs.odd { animation-delay: -.35s; }
  @keyframes blinks { 50% { opacity: .15; } }
  .track .marble > div { display: grid; place-items: center; width: 100%; height: 100%; }
  .track .field { stroke-width: 6; }
  ${simple ? ".bird, .cage, .bulbs { animation: none !important; }" : ""}` }));
}

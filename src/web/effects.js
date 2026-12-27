// What moves just for show: the gift jar, the fireworks, the hearts and the marble race. overlay.html only loads this file for
// them. Everything has a limit, and nothing is drawn while nothing moves: with the stream quiet, they use no CPU.

/** Calls `frame` about 30 times per second until it returns false. More would double the cost and nobody would tell. */
function animate(frame) {
  let running = false, before = 0;
  const step = now => {
    if (now - before < 30) return void requestAnimationFrame(step);
    before = now;
    if (frame(now) === false) running = false;
    else requestAnimationFrame(step);
  };
  return () => { if (!running) { running = true; requestAnimationFrame(step); } };
}
/** A canvas as big as the source, always. `again`: it is erased when its size changes. */
function fullCanvas(again) {
  const canvas = document.createElement("canvas");
  canvas.className = "full";
  const fit = () => { canvas.width = innerWidth; canvas.height = innerHeight; again(); };
  addEventListener("resize", fit);
  setTimeout(fit);
  return [canvas, canvas.getContext("2d")];
}

/** Nothing of it is moving any more, nor waiting to. */
function finished() {
  return module === "hearts" ? !rising : module === "fireworks" && !thanks && !shows.length && !rockets.length && !sparks.length;
}

// ---- Gift jar: circles that push each other apart. ----
/** Each gift already drawn at its size: drawing the original one hundred times costs much more. The big ones, that are few, would
    look blurred with the picture of the others. */
const pictures = new Map();
function picture(address, radius) {
  const PICTURE = radius > 48 ? 216 : 72, key = PICTURE + address;
  let small = pictures.get(key);
  if (small) return small;
  if (pictures.size >= 40) pictures.delete(pictures.keys().next().value);
  small = document.createElement("canvas");
  small.width = small.height = PICTURE;
  pictures.set(key, small);
  const c = small.getContext("2d"), without = () => {
    c.font = PICTURE * .8 + "px sans-serif"; c.textAlign = "center"; c.textBaseline = "middle"; c.fillText("🎁", PICTURE / 2, PICTURE * .54);
    jarMoves();
  };
  if (!address) without();
  else {
    const img = new Image();
    img.referrerPolicy = "no-referrer";
    img.onload = () => { c.drawImage(img, 0, 0, PICTURE, PICTURE); jarMoves(); };
    img.onerror = without; // they expire
    img.src = address;
  }
  return small;
}
/** The drawings they take to settle, at most: about five seconds. Pushing each other they would never be completely still. They are
    counted, and not the time, because behind another window nothing is drawn: those that came meanwhile would stay in the air. */
const SETTLE = 150;
let jarCanvas = null, brush = null, items = [], still = 0, drawings = 0;
/** Where the glass is: left, right and bottom. */
const glass = () => { const wide = Math.min(jarCanvas.width * .92, jarCanvas.height * .8); return { left: (jarCanvas.width - wide) / 2, right: (jarCanvas.width + wide) / 2, bottom: jarCanvas.height - 8, top: jarCanvas.height * .22, wide }; };
/** The more it is worth, the more it fills: one of 100 diamonds is two and a half times as wide as one of 1, and the most expensive
    ones take more than half of the glass. In proportion to the price, next to a lion a rose would not be seen. */
const sizeOf = (i, wide) => wide / 17 * Math.min(5, .8 * Math.max(1, i.diamonds) ** .2);
function moveJar() {
  const g = glass(), size = i => sizeOf(i, g.wide);
  // When they no longer fit, all of them shrink.
  const full = items.reduce((sum, i) => sum + 4 * size(i) ** 2, 0) / (g.wide * (g.bottom - g.top) * .75), shrink = full > 1 ? 1 / Math.sqrt(full) : 1;
  let fastest = 0, biggest = 0;
  for (const i of items) {
    i.r = size(i) * shrink;
    biggest = Math.max(biggest, i.r);
    const [x, y] = [i.x, i.y];
    i.x += (i.x - i.px) * .97;
    i.y += (i.y - i.py) * .97 + jarCanvas.height * .0022;
    [i.px, i.py] = [x, y];
  }
  // From top to bottom, each one only has to look at those just below.
  items.sort((a, b) => a.y - b.y);
  for (let round = 0; round < 5; round++) {
    for (let a = 0; a < items.length; a++) {
      const p = items[a];
      for (let b = a + 1; b < items.length; b++) {
        const q = items[b], dy = q.y - p.y, room = p.r + q.r;
        let dx = q.x - p.x;
        if (dy > 2.5 * biggest) break;
        // Two of the same size against the glass would stay one right on top of the other: the one above goes to the middle.
        if (dx < room * .1 && dx > -room * .1) dx = room * (p.x < jarCanvas.width / 2 ? -.1 : .1);
        if (dx > room || dx < -room || dy > room || dy < -room) continue;
        const far = Math.hypot(dx, dy) || .01;
        if (far >= room) continue;
        // The big ones weigh more: they push the small ones aside.
        const push = (room - far) / far, mine = push * q.r ** 2 / (p.r ** 2 + q.r ** 2), theirs = push - mine;
        p.x -= dx * mine; p.y -= dy * mine; q.x += dx * theirs; q.y += dy * theirs;
      }
      p.x = Math.max(g.left + p.r, Math.min(g.right - p.r, p.x));
      p.y = Math.min(g.bottom - p.r, p.y);
    }
  }
  for (const i of items) {
    // What pushes them apart must not throw them.
    const speed = Math.hypot(i.x - i.px, i.y - i.py), most = i.r * .8;
    if (speed > most) { i.px = i.x - (i.x - i.px) * most / speed; i.py = i.y - (i.y - i.py) * most / speed; }
    // Less than what they fall in one step: a big one alone in the air would never start.
    if (speed < Math.min(i.r * .02, jarCanvas.height * .001)) { i.px = i.x; i.py = i.y; }
    i.turn += (i.x - i.px) / i.r;
    fastest = Math.max(fastest, speed / i.r);
  }
  return fastest;
}
function drawJar() {
  const g = glass(), c = brush, curve = g.wide * .12;
  c.clearRect(0, 0, jarCanvas.width, jarCanvas.height);
  for (const i of items) {
    c.save();
    c.translate(i.x, i.y);
    c.rotate(i.turn);
    c.drawImage(picture(i.image, i.r), -i.r, -i.r, 2 * i.r, 2 * i.r);
    c.restore();
  }
  c.beginPath();
  c.moveTo(g.left - curve * .3, g.top);
  c.lineTo(g.left - 3, g.top + curve * .6);
  c.lineTo(g.left - 3, g.bottom - curve);
  c.quadraticCurveTo(g.left - 3, g.bottom + 4, g.left + curve, g.bottom + 4);
  c.lineTo(g.right - curve, g.bottom + 4);
  c.quadraticCurveTo(g.right + 3, g.bottom + 4, g.right + 3, g.bottom - curve);
  c.lineTo(g.right + 3, g.top + curve * .6);
  c.lineTo(g.right + curve * .3, g.top);
  c.fillStyle = "#ffffff14";
  c.fill();
  c.lineWidth = 5; c.strokeStyle = "#ffffffc0"; c.stroke();
}
const jarMoves = animate(() => {
  if (!jarCanvas) return false;
  // Two steps per drawing: with only one, the fast ones would go through the others.
  const fastest = Math.max(moveJar(), moveJar());
  still = fastest < .03 ? still + 1 : 0;
  drawJar();
  return still < 15 && ++drawings < SETTLE;
});
paint.jar = d => {
  if (!d) { jarCanvas = null; items = []; pictures.clear(); return box.replaceChildren(); }
  if (!jarCanvas) {
    [jarCanvas, brush] = fullCanvas(() => { still = drawings = 0; jarMoves(); });
    [jarCanvas.width, jarCanvas.height] = [innerWidth, innerHeight];
    box.replaceChildren(jarCanvas);
  }
  const known = new Set(items.map(i => i.n)), wanted = new Set(d.map(i => i.n)), g = glass();
  items = items.filter(i => wanted.has(i.n));
  // Each one above those before it, with the room it needs. When they are very many, as on opening the page, closer together: the last
  // one must also have time to fall.
  const news = d.filter(i => !known.has(i.n)), room = i => 10 * sizeOf(i, g.wide) ** 2 / g.wide;
  const closer = Math.min(1, 3 * g.wide / news.reduce((sum, i) => sum + room(i), 0));
  let above = 0;
  for (const i of news) {
    const x = g.left + g.wide * (.3 + .4 * Math.random()), y = -sizeOf(i, g.wide) - above;
    above += room(i) * closer;
    items.push({ ...i, x, y, px: x, py: y, turn: Math.random() * 6, r: 1 });
  }
  still = drawings = 0;
  jarMoves();
};

// ---- Fireworks ----
const MAX_SPARKS = 260, SHOW_MS = 6000;
let sky = null, night = null, sparks = [], rockets = [], shows = [], thanks = null;
const nextShow = () => {
  const f = shows.shift();
  thanks?.remove();
  thanks = null;
  if (!f) return;
  thanks = el("box thanks", "", ...fromTikTok("drawing", f.image), el("big nick", f.nick), el("", `${number(f.diamonds)} 💎`));
  box.append(thanks);
  thanks.animate([{ opacity: 0, transform: "scale(.5)" }, { opacity: 1, transform: "none" }], { duration: 400, easing: "cubic-bezier(.2, 1.6, .5, 1)" });
  const many = Math.min(9, 3 + Math.floor(Math.log10(Math.max(10, f.diamonds)) * 1.5));
  for (let i = 0; i < many; i++) rockets.push({ at: performance.now() + i * (SHOW_MS - 2500) / many, x: sky.width * (.15 + .7 * Math.random()), y: sky.height * (.12 + .35 * Math.random()), hue: Math.random() * 360 });
  skyMoves();
  setTimeout(nextShow, SHOW_MS);
};
const skyMoves = animate(now => {
  if (!sky) return false;
  night.clearRect(0, 0, sky.width, sky.height);
  const unit = Math.min(sky.width, sky.height) / 100;
  rockets = rockets.filter(r => {
    const left = r.at + 700 - now;
    if (left > 700) return true;
    if (left > 0) {
      const y = r.y + (sky.height - r.y) * (left / 700) ** 2;
      night.fillStyle = "#fff";
      night.fillRect(r.x - unit / 3, y, unit / 1.5, unit * 3);
      return true;
    }
    for (let i = 0; i < 60 && sparks.length < MAX_SPARKS; i++) {
      const a = Math.random() * 7, speed = unit * (.4 + Math.random() * 1.3);
      sparks.push({ x: r.x, y: r.y, vx: Math.cos(a) * speed, vy: Math.sin(a) * speed, life: 1, hue: r.hue + Math.random() * 50 });
    }
    return false;
  });
  sparks = sparks.filter(s => (s.life -= .022) > 0);
  for (const s of sparks) {
    s.x += s.vx; s.y += s.vy; s.vx *= .97; s.vy = s.vy * .97 + unit * .02;
    night.fillStyle = `hsl(${s.hue} 100% 65% / ${s.life})`;
    night.fillRect(s.x, s.y, unit * 1.2, unit * 1.2);
  }
  return rockets.length > 0 || sparks.length > 0;
});
paint.fireworks = d => {
  if (!d) { sky = null; shows = []; return box.replaceChildren(); }
  if (!sky) {
    [sky, night] = fullCanvas(() => {});
    box.replaceChildren(sky);
  }
  const news = fresh(d, false);
  const idle = !thanks && !shows.length;
  shows.push(...news);
  shows.splice(0, shows.length - 10);
  if (idle && shows.length) nextShow();
};

// ---- Hearts: with every like, but never more than these at once. ----
const MAX_HEARTS = 30, HEARTS = ["❤️", "🧡", "💛", "💚", "💙", "💜", "🩷"];
let liked = null, rising = 0;
paint.hearts = d => {
  if (!d) { liked = null; return box.replaceChildren(); }
  const more = liked === null || d.likes < liked ? 0 : d.likes - liked;
  liked = d.likes;
  if (!box.firstChild) box.append(el("full hearts", ""));
  // A burst of 500 likes looks the same as one of 50.
  for (let i = 0, n = Math.min(12, Math.ceil(Math.sqrt(more) * 1.5)); i < n && rising < MAX_HEARTS; i++) {
    const heart = el("heart", HEARTS[Math.floor(Math.random() * HEARTS.length)]), sway = (Math.random() - .5) * 60;
    heart.style.left = 10 + 75 * Math.random() + "%";
    heart.style.fontSize = 1.4 + Math.random() * 1.8 + "em";
    box.firstChild.append(heart);
    rising++;
    heart.animate([{ transform: "translate(0, 0) scale(.4)", opacity: 0 }, { transform: `translate(${sway}px, -30vh)`, opacity: 1, offset: .3 }, { transform: `translate(${-sway}px, -95vh) scale(1.2)`, opacity: 0 }],
      { duration: 2600 + Math.random() * 1600, delay: Math.random() * 600, easing: "ease-out", fill: "both" }).onfinish = () => { heart.remove(); rising--; };
  }
};

// ---- Marble race: the app says in what order they arrive, and here they get there. ----
const RACE_MS = 15000; // the same as in race.rs
const TRACK = "M40 40H330Q380 40 380 85T330 130H90Q40 130 40 175T90 220H330Q380 220 380 265T330 310H90Q40 310 40 355T90 400H380";
let raceState = "";
paint.race = d => {
  const state = JSON.stringify(d && [d.word, d.runners.length, d.open, d.finished]);
  if (state === raceState && box.firstChild) return;
  raceState = state;
  again = null;
  if (!d) return box.replaceChildren();
  const faces = d.runners.map((r, i) => {
    const m = el("marble", r.photo ? "" : [...r.nick][0]?.toUpperCase() ?? "", ...fromTikTok("face", r.photo));
    m.style.background = `hsl(${i * 137} 75% 45%)`;
    return m;
  });
  if (d.open) return box.replaceChildren(el("", t("race")), el("big nick", d.word), el("", number(d.runners.length) + " " + t("joined")), el("grid", "", ...faces));
  const names = d.order.slice(0, 3).map((i, place) => el("row", "", el("", "🥇🥈🥉".match(/./gu)[place]), el("nick", d.runners[i].nick)));
  if (d.finished) return box.replaceChildren(el("", t("winner")), el("big nick", d.runners[d.order[0]].nick), ...names);
  const track = el("track", "", svg("svg", { viewBox: "0 0 420 440" }, svg("path", { d: TRACK, class: "wall" }), svg("path", { d: TRACK, class: "floor" }), svg("path", { d: "M380 385V415", class: "goal" })));
  box.replaceChildren(track);
  d.order.forEach((i, place) => {
    const m = faces[i], end = .8 + .2 * (place + 1) / d.order.length;
    // Each one hurries and slows down in its own way, but arrives when it has to.
    const marks = [0, .2, .4, .6, .8].map(at => ({ offset: at * end, offsetDistance: `${at ? 100 * (at + (Math.random() - .5) * .16) : 0}%`, easing: "ease-in-out" }));
    m.style.offsetPath = `path("${TRACK}")`;
    m.style.translate = `0 ${(i % 5 - 2) * 3.5}px`;
    track.append(m);
    m.animate([...marks, { offset: end, offsetDistance: "100%" }, { offset: 1, offsetDistance: "100%" }], { duration: RACE_MS, fill: "both" }).currentTime = Math.min(d.t, RACE_MS);
  });
  // The track has its own measures: it is made as big as it fits, in the middle.
  again = () => {
    const scale = Math.min(innerWidth / 420, innerHeight / 440);
    track.style.scale = scale;
    track.style.left = (innerWidth - 420 * scale) / 2 + "px";
  };
  again();
};

document.head.append(Object.assign(document.createElement("style"), { textContent: `
  .full { position: fixed; inset: 0; width: 100vw; height: 100vh; }
  .hearts { overflow: hidden; pointer-events: none; }
  .heart { position: absolute; bottom: -1.5em; will-change: transform, opacity; }
  .thanks { position: relative; margin-top: 34vh; }
  .thanks .drawing { width: auto; height: 4em; margin: 0; }
  #fireworks, #race { width: 100%; text-align: center; }
  .marble { width: 26px; height: 26px; border-radius: 50%; display: grid; place-items: center; overflow: hidden; color: #fff; font-size: 15px; line-height: 1; box-shadow: inset -3px -4px 6px #0008, 0 0 0 2px #fff; text-shadow: none; }
  .marble .face { width: 100%; height: 100%; margin: 0; border-radius: 50%; object-fit: cover; }
  #race .grid { display: flex; flex-wrap: wrap; gap: 8px; justify-content: center; margin-top: .6em; }
  #race .grid .marble { width: 1.7em; height: 1.7em; font-size: .7em; }
  #race .row { max-width: 14em; margin-inline: auto; text-align: left; }
  .track { position: fixed; left: 0; top: 0; width: 420px; height: 440px; transform-origin: 0 0; }
  .track svg { position: absolute; inset: 0; }
  .track path { fill: none; }
  .track .wall { stroke: #fff; stroke-width: 50; }
  .track .floor { stroke: #2b2030; stroke-width: 44; }
  .track .goal { stroke: #ff6b93; stroke-width: 8; stroke-dasharray: 5 5; }
  .track .marble { position: absolute; left: 0; top: 0; offset-rotate: 0deg; }` }));

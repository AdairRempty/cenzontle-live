#!/usr/bin/env node
/* Uses every control of the panel, one after another, and places every overlay in the main overlay, in both shapes:

     node tests/controls.js [program]        needs Playwright

   It does not know what each thing should do, tests/pages.js does. It looks for what must never happen: an error in the page, a
   notice of error, a request refused, or an overlay that is added and does not show up. */
const { chromium } = require('playwright'), { spawn } = require('child_process'), fs = require('fs'), os = require('os'), path = require('path');
const EXE = process.argv[2] ?? path.join(__dirname, '../target/release/cenzontle-live'), FIRST = 8930, bad = new Set(), apps = [];
const pause = ms => new Promise(r => setTimeout(r, ms));
/** Those that leave the page, open another one, need something that is not here, or would undo what the rest is trying. */
const NOT = /quit|\bclose\b|link|\bcopy\b|restore|update|delete all|download|upload|\blisten|connect|tiktok|\bopen\b|\bview\b|spotify|vtube|twitch|kick|youtube|address|password|username|stop|language\|/i;

/** What it asks for when something is missing is not an error. */
const ASKS = /^Type the gift's name/;

/** An app of its own for each part: they would change each other's settings. */
async function start(n) {
  const folder = fs.mkdtempSync(path.join(os.tmpdir(), 'controls-')), U = 'http://127.0.0.1:' + (FIRST + n);
  apps.push(spawn(EXE, ['--port', String(FIRST + n), '--no-voice'], { stdio: 'ignore', env: { ...process.env, XDG_CONFIG_HOME: folder, APPDATA: folder } }));
  for (let i = 0; !await fetch(U + '/config').then(r => r.ok, () => false); i++) {
    if (i > 60) throw new Error('the app does not answer');
    await pause(250);
  }
  return U;
}
async function open(b, U) {
  const p = await b.newPage({ locale: 'en-US', viewport: { width: 1300, height: 1000 } });
  p.doing = '';
  const fails = what => bad.add(`${what}   <- ${p.doing}`);
  p.on('pageerror', e => fails(e.message));
  p.on('dialog', d => d.dismiss());
  p.on('response', r => r.status() >= 400 && fails(`${r.status()} ${new URL(r.url()).pathname}`));
  p.notice = async () => {
    const text = await p.evaluate(() => { const n = document.querySelector('#notice'), wrong = !n.hidden && n.className === 'error' ? n.innerText : ''; if (wrong) notify(''); return wrong; });
    if (text && !ASKS.test(text)) fails(`it says “${text}”`);
  };
  await p.goto(U + '/');
  await p.waitForFunction(() => savedOne.language);
  await p.evaluate(() => document.querySelector('#first-steps:not([hidden]) #start-close')?.click());
  return p;
}

/** `where`: a section, or an overlay with its settings open. */
async function useAll(p, where) {
  const [page, overlay] = where.split('/');
  await p.evaluate(h => { location.hash = h; }, page);
  await p.locator(`[data-page="${page}"]:not([hidden])`).first().waitFor();
  if (overlay && !await p.isVisible('#urls')) await p.click('#one-by-one summary');
  if (overlay) await p.click(`#overlay-${overlay} [aria-expanded=false]`);
  let used = 0;
  // Again while something new appears: what the buttons add has controls too.
  for (let round = 0; round < 25; round++) {
    const list = await p.evaluate(([page, overlay]) => {
      window.seen ??= new Set();
      const root = overlay ? `#overlay-${overlay} .editor` : `[data-page="${page}"]`, out = [];
      for (const d of document.querySelectorAll(root + ' details')) d.open = true;
      for (const e of document.querySelectorAll(root + ' :is(select, input, textarea, button)')) {
        if (!e.checkVisibility() || e.disabled) continue;
        const name = e.getAttribute('aria-label') ?? (e.closest('label') ?? e).textContent.trim().slice(0, 40), key = [e.tagName, e.type, e.name || e.id, name].join('|');
        if (seen.has(key)) continue;
        seen.add(key);
        e.dataset.test = window.count = (window.count ?? 0) + 1;
        out.push({ at: e.dataset.test, key, tag: e.tagName, type: e.type });
      }
      return out;
    }, [page, overlay]);
    if (!list.length) break;
    for (const { at, key, tag, type } of list) {
      const c = p.locator(`[data-test="${at}"]`), quick = { timeout: 1000 };
      if (NOT.test(key)) continue;
      // What was used before it has drawn it again: in the next round.
      if (!await c.count()) { await p.evaluate(k => seen.delete(k), key); continue; }
      p.doing = `${where}: ${key}`;
      used++;
      if (process.env.VERBOSE) console.log('  ' + p.doing);
      try {
        if (tag === 'SELECT') {
          const was = await c.inputValue();
          for (const value of await c.evaluate(e => [...e.options].slice(0, 40).map(o => o.value))) if (await c.count()) await c.selectOption(value, quick);
          if (await c.count()) await c.selectOption(was, quick);
        } else if (type === 'checkbox') for (let i = 0; i < 3 && await c.count(); i++) await c.click(quick);
        else if (type === 'range') for (const k of ['Home', 'End', 'ArrowLeft']) await c.press(k, quick);
        else if (type === 'number') {
          for (const value of await c.evaluate(e => [e.min || '1', e.max || '9', e.value || e.min || '1'])) { await c.fill(value, quick); await c.blur(quick); }
        } else if (type === 'text' || tag === 'TEXTAREA') {
          const was = await c.inputValue();
          for (const value of ['try "ñ" <b>', was]) if (await c.count()) { await c.fill(value, quick); await c.blur(quick); }
        } else if (tag === 'BUTTON') await c.click(quick);
      } catch (e) { if (!/Timeout|detached|not found|did not find/.test(e.message)) throw e; } // it went away with what it did
      await p.notice();
    }
  }
  await pause(300);
  await p.notice();
  if (overlay) await p.click(`#overlay-${overlay} [aria-expanded=true]`);
  return used;
}

/** Every overlay, one over another: all of them have to be there, and be chosen, seen and removed. */
async function layers(p, shape, b, U) {
  const wrong = what => bad.add(`${shape}: ${what}`);
  p.doing = shape;
  await p.evaluate(() => { location.hash = 'overlays'; });
  await p.selectOption('[name="scene.shape"]', shape);
  const all = (await p.locator('#add-layer option').evaluateAll(l => l.map(o => o.value))).filter(Boolean);
  if (all.length < 25) wrong(`only ${all.length} overlays`);
  for (const m of all) await p.selectOption('#add-layer', m);
  await pause(2500);
  const picture = p.frames().find(f => f.url().includes('m=scene'));
  for (const m of all) {
    await p.click(`#layers [data-layer=${m}][data-act=choose]`);
    const { front, numbers, box } = await p.evaluate(m => {
      const e = document.querySelector(`.piece[data-m=${m}]`);
      if (!e) return { box: 'none' };
      e.scrollIntoView({ block: 'center' });
      const r = e.getBoundingClientRect();
      return { box: r.width > 10 && r.height > 8 ? '' : `${r.width}x${r.height}`, numbers: document.querySelectorAll('#chosen [data-number]').length, front: document.elementFromPoint(r.x + r.width / 2, r.y + r.height / 2)?.closest('.piece') === e };
    }, m);
    if (box) wrong(`the box of ${m}: ${box}`);
    if (!front) wrong(`${m} can't be reached with the mouse`);
    if (!(numbers >= 3)) wrong(`${m} has no numbers for its size and its place`);
    if (!await picture.evaluate(m => document.querySelector(`iframe[name=${m}]`)?.contentDocument.getElementById(m)?.childNodes.length, m) && !['fireworks'].includes(m)) wrong(`nothing of ${m} is seen in the picture`);
  }
  const order = await p.evaluate(() => config.scene.order.join());
  await p.waitForFunction(() => essence(config.scene) === essence(savedOne.scene));
  if (await p.evaluate(() => fetchConfig().then(d => d.config.scene.order.join())).catch(e => e.message) !== order) wrong('the order is not kept');
  const live = await b.newPage({ viewport: shape === 'wide' ? { width: 960, height: 540 } : { width: 540, height: 960 } });
  live.on('pageerror', e => wrong('live: ' + e.message));
  await live.goto(U + '/overlay?m=scene');
  await live.waitForFunction(() => tell.avatar && tell.timer);
  await live.close();
  await sizes(all, shape, b, U);
  for (const m of all) {
    await p.click(`#layers [data-layer=${m}][data-act=choose]`);
    await p.locator('#layers .chosen').getByRole('button', { name: 'Remove' }).click();
  }
  if (await p.locator('#layers li, .piece').count()) wrong('something was left');
  return all.length;
}

/** In the page: how large the letters of each one are, and how much sticks out, in letters. */
const measure = all => Object.fromEntries(all.map(m => {
  const inside = frameOf(m).contentWindow, d = inside.document, range = d.createRange(), letters = parseFloat(d.documentElement.style.getPropertyValue('--size')), out = [0, 0];
  for (const e of d.getElementById(m).querySelectorAll('*')) {
    if (![...e.childNodes].some(n => n.nodeType === 3 && n.data.trim())) continue;
    range.selectNodeContents(e);
    for (const r of range.getClientRects()) {
      out[0] = Math.max(out[0], -r.left, r.right - inside.innerWidth);
      out[1] = Math.max(out[1], -r.top, r.bottom - inside.innerHeight);
    }
  }
  return [m, { letters, out: out.map(n => n / letters) }];
}));

/** What was placed before 1.2.5: with any room, everything has to be inside of it, with letters as large as fit. And since then: wherever
    it is put, everything is inside of the live, with the letters that were chosen. */
async function sizes(all, shape, b, U) {
  const p = await b.newPage({ viewport: shape === 'wide' ? { width: 1920, height: 1080 } : { width: 1080, height: 1920 } }), before = {};
  const { config } = await fetch(U + '/config').then(r => r.json());
  const put = places => fetch(U + '/config', { method: 'POST', headers: { 'X-Panel': '1' }, body: JSON.stringify({ scene: { ...config.scene, places } }) });
  await p.goto(U + '/overlay?m=scene&view');
  for (const [wide, tall] of [[100, 100], [30, 20], [100, 12], [18, 60], [12, 9]]) {
    await put(Object.fromEntries(all.map(m => [m, { x: 0, y: 0, wide, tall }])));
    await p.waitForFunction(([all, w]) => all.every(m => {
      const inside = frameOf(m)?.contentWindow;
      return inside?.document.getElementById(m)?.childNodes.length && Math.abs(inside.innerWidth - innerWidth * w / 100) < 2;
    }), [all, wide]);
    // A busy computer takes seconds to draw them all, and each one learns its new size when it is drawn.
    let wrong;
    for (const until = Date.now() + 10000; ; await pause(300)) {
      await p.evaluate(all => Promise.all(all.map(m => new Promise(done => {
        const { requestAnimationFrame } = frameOf(m).contentWindow;
        requestAnimationFrame(() => requestAnimationFrame(done));
      }))), all);
      await pause(300);
      wrong = [];
      for (const [m, { letters, out }] of Object.entries(await p.evaluate(measure, all))) {
        // The chat lets go of the oldest, and the credits roll by: those are cut on purpose, but never at the sides.
        if (!(letters > 0)) wrong.push(`${m} has no size`);
        if (out[0] > .3 || out[1] > .5 && !['feed', 'credits'].includes(m)) wrong.push(`${m} does not fit in ${wide} x ${tall} %: ${out}`);
        if (wide === 100 && tall === 100) before[m] = letters;
        if (wide === 30 && !(letters < before[m])) wrong.push(`the letters of ${m} do not shrink with its box: ${before[m]}, ${letters}`);
      }
      if (!wrong.length || Date.now() > until) break;
    }
    for (const w of wrong) bad.add(`${shape}: ${w}`);
  }
  const [W, H] = shape === 'wide' ? [1920, 1080] : [1080, 1920];
  for (const [across, down] of [[0, 0], [.5, .5], [1, 1]]) {
    await put(Object.fromEntries(all.map(m => [m, { frame: { x: across * (W - 300), y: down * (H - 200), wide: 300, tall: 200, letters: 100 } }])));
    let wrong;
    for (const until = Date.now() + 10000; ; await pause(300)) {
      wrong = await p.evaluate(all => all.flatMap(m => {
        const f = frameOf(m), e = f?.contentDocument?.getElementById(m);
        if (!e?.childNodes.length) return m === 'fireworks' ? [] : [`${m} is not seen`];
        const o = f.getBoundingClientRect(), r = BOXES.includes(m) ? new DOMRect(0, 0, o.width, o.height) : e.getBoundingClientRect(), letters = parseFloat(f.contentDocument.documentElement.style.getPropertyValue('--size'));
        return [...o.x + r.x < -1 || o.y + r.y < -1 || o.x + r.right > innerWidth + 1 || o.y + r.bottom > innerHeight + 1 ? [`${m} gets out of the live`] : [],
          ...!BOXES.includes(m) && Math.abs(letters - 44) > .6 ? [`the letters of ${m} are not those that were chosen: ${letters}`] : []];
      }), all);
      if (!wrong.length || Date.now() > until) break;
    }
    for (const w of wrong) bad.add(`${shape}, put at ${100 * across} %: ${w}`);
  }
  await p.close();
}

const PARTS = [['read', 'phrases', 'gifts'], ['voice', 'vtuber', 'history-page', 'settings', 'songs'], ['alerts', 'activities'],
  ['overlays', ...['feed', 'alerts', 'subtitles', 'gifters', 'likes', 'last', 'goals', 'viewers', 'timer', 'raffle', 'poll'].map(m => 'overlays/' + m)],
  ['song', 'duel', 'auction', 'points', 'quiz', 'throne', 'counters', 'gifts', 'race', 'credits', 'battle', 'fireworks'].map(m => 'overlays/' + m)];
(async () => {
  const b = await chromium.launch({ executablePath: process.env.CHROME });
  let used = 0;
  await Promise.all([...PARTS.map(async (part, n) => {
    const p = await open(b, await start(n));
    for (const where of part) {
      const some = await useAll(p, where);
      used += some;
      console.log(`ok: ${where}, ${some} controls`);
    }
  }), ...['tall', 'wide'].map(async (shape, n) => {
    const U = await start(PARTS.length + n);
    console.log(`ok: ${await layers(await open(b, U), shape, b, U)} overlays in the ${shape} scene`);
  })]);
  await b.close();
  if (used < 250) bad.add(`only ${used} controls: the page is not the one this expects`);
  for (const what of bad) console.log('FAILED: ' + what);
  if (!bad.size) console.log(`All good: ${used} controls.`);
  process.exitCode = bad.size ? 1 : 0;
})().catch(e => { console.error(e); process.exitCode = 1; }).finally(() => { apps.forEach(a => a.kill()); setTimeout(() => process.exit(), 500); });

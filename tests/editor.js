#!/usr/bin/env node
/* The editor of the main overlay, used like a person would: with the mouse, the keyboard, its buttons and its numbers. What the panel
   says has to be what is seen in the live.

     node tests/editor.js [program] [part…]        needs Playwright

   Each part has an app of its own, and they all run at the same time. */
const { chromium } = require('playwright'), { spawn } = require('child_process'), assert = require('assert'), fs = require('fs'), os = require('os'), path = require('path');
const EXE = process.argv[2] ?? path.join(__dirname, '../target/release/cenzontle-live'), FIRST = 8950, apps = [], errors = [];
const pause = ms => new Promise(r => setTimeout(r, ms)), show = r => r && ['x', 'y', 'wide', 'tall'].map(k => Math.round(r[k])).join(' ') + `, letters of ${r.letters?.toFixed(1)}`;

/** An app, its panel in the section of the overlays, and what the program shows. */
async function start(b, n, part, { width = 1300, height = 1000, scene } = {}) {
  const folder = fs.mkdtempSync(path.join(os.tmpdir(), 'editor-')), U = 'http://127.0.0.1:' + (FIRST + n), [W, H] = [1080, 1920];
  apps.push(spawn(EXE, ['--port', String(FIRST + n), '--no-voice'], { stdio: 'ignore', env: { ...process.env, XDG_CONFIG_HOME: folder, APPDATA: folder } }));
  for (let i = 0; !await fetch(U + '/config').then(r => r.ok, () => false); i++) {
    if (i > 60) throw new Error('the app does not answer');
    await pause(250);
  }
  const send = (where, d = {}) => fetch(U + where, { method: 'POST', headers: { 'X-Panel': '1' }, body: JSON.stringify(d) });
  if (scene) await send('/config', { scene });
  const p = await b.newPage({ locale: 'en-US', viewport: { width, height } }), live = await b.newPage({ viewport: { width: W, height: H } });
  for (const [page, name] of [[p, 'panel'], [live, 'live']]) page.on('pageerror', e => errors.push(`${part}, ${name}: ${e.message}`));
  p.setDefaultTimeout(6000);
  await p.goto(U + '/#overlays');
  await p.waitForFunction(() => savedOne.language);
  await p.evaluate(() => document.querySelector('#first-steps:not([hidden]) #start-close')?.click());
  await live.goto(U + '/overlay?m=scene&view');
  const ok = (what, right, more = '') => { assert(right, `${part}: ${what} ${more}`); console.log(`ok: ${part}: ${what}`); };
  const config = () => fetch(U + '/config').then(r => r.json()).then(d => d.config);
  const idle = () => p.waitForFunction(() => !moving && essence(config.scene) === essence(savedOne.scene));
  const inLive = m => live.evaluate(m => {
    const f = frameOf(m), e = f?.contentDocument?.getElementById(m);
    if (!e?.offsetWidth) return null;
    const o = f.getBoundingClientRect(), r = BOXES.includes(m) ? { x: 0, y: 0, width: o.width, height: o.height } : e.getBoundingClientRect();
    return { x: o.x + r.x, y: o.y + r.y, wide: r.width, tall: r.height, letters: parseFloat(f.contentDocument.documentElement.style.getPropertyValue('--size')) / 2 };
  }, m);
  const area = () => p.locator('.stage').boundingBox(), piece = m => p.locator(`.piece[data-m=${m}]`);
  /** Where it ends: when what is saved, what the panel frames and the live are the same. */
  const ends = async m => {
    await idle();
    let now, was, here, frame;
    for (let i = 0; i < 60; i++, await pause(80)) {
      [now, here] = [await inLive(m), await p.evaluate(m => whereIs(m), m)];
      const a = await area(), r = await piece(m).boundingBox(), s = a.width / W;
      frame = r && { x: (r.x - a.x) / s, y: (r.y - a.y) / s, wide: r.width / s, tall: r.height / s };
      if (now && was && frame && ['x', 'y', 'wide', 'tall'].every(k => Math.abs(now[k] - was[k]) < .3 && Math.abs(now[k] - here[k]) <= 1.6 && Math.abs(now[k] - frame[k]) < 2 / s)) return now;
      was = now;
    }
    assert.fail(`${part}: ${m} is not where the panel says: ${show(now)} in the live, ${show(here)} and ${show(frame)} in the panel`);
  };
  const add = async m => {
    await p.selectOption('#add-layer', m);
    await p.waitForFunction(m => (BOXES.includes(m) || shownAt(m)) && !added, m);
    return ends(m);
  };
  /** In pixels of the live. */
  const drag = async ([x, y], dx, dy, { keys = [], drop = true } = {}) => {
    const s = (await area()).width / W;
    for (const k of keys) await p.keyboard.down(k);
    await p.mouse.move(x, y);
    await p.mouse.down();
    for (const part of [.3, .7, 1]) await p.mouse.move(x + dx * s * part, y + dy * s * part, { steps: 2 });
    if (drop) await p.mouse.up();
    for (const k of keys) await p.keyboard.up(k);
  };
  const middle = async m => { const r = await piece(m).boundingBox(); return [r.x + r.width / 2, r.y + r.height / 2]; };
  const grip = async (m, side) => { const r = await piece(m).locator(`i[data-side=${side}]`).boundingBox(); return [r.x + r.width / 2, r.y + r.height / 2]; };
  const layer = (m, what) => p.click(`#layers [data-layer=${m}][data-act=${what}]`), tool = name => p.locator('#scene').getByRole('button', { name, exact: true });
  const near = (a, b, far = 2.5) => Math.abs(a - b) <= far, field = name => p.locator('#chosen').getByRole('spinbutton', { name, exact: true });
  return { U, W, H, p, live, ok, send, config, idle, ends, add, drag, middle, grip, layer, tool, near, field, piece, area };
}

const PARTS = {
  /** By a corner everything grows, letters too. By a side, only its width: neither its letters nor its top. */
  async corners(b, n) {
    const { W, H, p, ok, ends, add, drag, middle, grip, near } = await start(b, n, 'corners');
    for (const m of ['gifters', 'feed', 'wheel']) {
      const first = await add(m), free = { keys: ['Control'] };
      await p.locator('.stage').scrollIntoViewIfNeeded();
      await drag(await middle(m), 2000, 2000);
      let is = await ends(m);
      ok(`${m} gets to the right and to the bottom`, near(is.x + is.wide, W) && near(is.y + is.tall, H) && near(is.wide, first.wide) && near(is.letters, first.letters, .1), show(is));
      await drag(await middle(m), -2000, -2000);
      is = await ends(m);
      ok(`${m} gets to the left and to the top`, near(is.x, 0) && near(is.y, 0), show(is));
      await drag(await middle(m), 260, 430, free);
      is = await ends(m);
      ok(`${m} stays where it is left`, near(is.x, 260, 4) && near(is.y, 430, 4), show(is));
      for (const [side, times] of [['se', .7], ['nw', 1.2], ['ne', .8], ['sw', 1.25]]) {
        const was = is, corner = r => [side.includes('w') ? r.x + r.wide : r.x, side.includes('n') ? r.y + r.tall : r.y], by = (long, back) => long * (times - 1) * (side.includes(back) ? -1 : 1);
        await drag(await grip(m, side), by(was.wide, 'w'), by(was.tall, 'n'), free);
        is = await ends(m);
        const grown = is.wide / was.wide;
        ok(`${m}, by ${side}, grows with its letters, and the opposite corner stays`, near(grown, times, .06) && near(is.tall / was.tall, grown, .04) && near(is.letters / was.letters, grown, .05)
          && corner(is).every((c, i) => near(c, corner(was)[i])), `${show(was)} → ${show(is)}`);
      }
      if (m === 'wheel') { ok('the wheel has no width to change', await p.locator('.piece[data-m=wheel] i').count() === 4); continue; }
      // The names and the numbers of a list do not go in two lines: it can't be narrower than them.
      for (const [side, times] of m === 'feed' ? [['e', .8], ['w', .8], ['w', 1.2], ['e', 1.3]] : [['e', 1.4], ['w', 1.2], ['e', .75]]) {
        const was = is, right = r => r.x + r.wide;
        await drag(await grip(m, side), was.wide * (times - 1) * (side === 'w' ? -1 : 1), 0, free);
        is = await ends(m);
        ok(`${m}, by ${side}, only changes its width`, near(is.wide / was.wide, times, .04) && near(is.letters, was.letters, .1) && near(is.y, was.y) && near(...side === 'w' ? [right(is), right(was)] : [is.x, was.x]), `${show(was)} → ${show(is)}`);
      }
      if (m === 'feed') for (const [side, times] of [['s', 1.2], ['n', .8]]) {
        const was = is;
        await drag(await grip(m, side), 0, was.tall * (times - 1) * (side === 'n' ? -1 : 1), free);
        is = await ends(m);
        ok(`the chat, by ${side}, only changes its height`, near(is.tall / was.tall, times, .04) && near(is.wide, was.wide) && near(is.letters, was.letters, .1), `${show(was)} → ${show(is)}`);
      }
      if (m === 'feed') {
        const was = is;
        await drag(await grip(m, 'se'), was.wide * .3, was.tall * -.2, { keys: ['Control', 'Shift'] });
        is = await ends(m);
        ok('with Shift, a corner of the chat gives it any shape, and its letters stay', near(is.wide / was.wide, 1.3, .04) && near(is.tall / was.tall, .8, .04) && near(is.letters, was.letters, .1), `${show(was)} → ${show(is)}`);
      }
    }
  },

  /** What is done by dragging can be done without it. */
  async buttons(b, n) {
    const { p, ok, ends, add, drag, grip, tool, near, field, idle, config, send } = await start(b, n, 'buttons');
    const first = await add('goals');
    for (const [name, axis, at] of [['To the right', 'x', r => 1004 - r.wide], ['To the center', 'x', r => 540 - r.wide / 2], ['To the left', 'x', () => 76], ['To the bottom', 'y', r => 1344 - r.tall], ['To the middle', 'y', r => 758.5 - r.tall / 2], ['To the top', 'y', () => 173]]) {
      await tool(name).click();
      const is = await ends('goals');
      ok(`“${name}”, inside of what TikTok leaves free`, near(is[axis], at(is)), show(is));
    }
    await p.uncheck('#shaded');
    await tool('To the left').click();
    ok('without the shading, up to the edge', near((await ends('goals')).x, 0));
    await p.check('#shaded');
    await p.waitForFunction(() => document.querySelector('#chosen-note').textContent.includes('TikTok covers'));
    ok('it says when TikTok covers a part of it', true);
    for (const [name, key, value] of [['Left', 'x', 200], ['Top', 'y', 500], ['Wide', 'wide', 700]]) {
      await field(name).fill(String(value));
      await field(name).press('Enter');
      const is = await ends('goals');
      ok(`“${name}” is a number that can be typed`, near(is[key], value, 1.5) && near(is.letters, first.letters, .1), show(is));
    }
    ok('and nothing is said of what is seen whole', await p.locator('#chosen-note').textContent() === '');
    await field('Letter size').fill('30');
    await field('Letter size').press('Enter');
    let is = await ends('goals');
    ok('its letters, on their own: where it is does not change', near(is.letters, 30, .1) && near(is.x, 200) && near(is.y, 500) && near(is.wide, 700), show(is));
    await tool('Smaller letters').click();
    await tool('Smaller letters').click();
    is = await ends('goals');
    ok('one by one too', near(is.letters, 28, .1) && await field('Letter size').inputValue() === '28', show(is));
    await tool('Fit to its content').click();
    is = await ends('goals');
    ok('its width goes back to that of its content', !(await config()).scene.places.goals.frame.by_hand && is.wide !== 700 && await tool('Fit to its content').isDisabled(), show(is));
    await drag(await grip('goals', 'e'), 120, 0, { keys: ['Control'] });
    ok('a side fixes it again', (await ends('goals')).wide > is.wide + 80 && (await config()).scene.places.goals.frame.by_hand);
    await pause(500);
    await p.mouse.dblclick(...await grip('goals', 'e'));
    await idle();
    ok('and a double click on it does the same as the button', near((await ends('goals')).wide, is.wide));
    // The size for all of them reaches this one, in the same proportion.
    await p.locator('[name="style.size"]').fill('44');
    await p.locator('[name="style.size"]').press('Tab');
    await p.waitForFunction(() => seenLetters('goals') > 50);
    ok('“Letter size, for all” reaches this one too', near((await ends('goals')).letters, 56, .2) && await field('Letter size').inputValue() === '56');
    for (let i = 0; i < 40 && await tool('Undo').isEnabled(); i++) await tool('Undo').click();
    await idle();
    ok('all of it can be undone, up to the empty scene', await p.locator('.piece').count() === 0 && (await config()).style.size === 22);
    await p.keyboard.press('Control+Shift+Z');
    for (let i = 0; i < 40 && await tool('Redo').isEnabled(); i++) await p.keyboard.press('Control+y');
    is = await ends('goals');
    ok('and done again', near(is.letters, 56, .2), show(is));
    // Another device changes it: what was undone here is no longer possible.
    await send('/config', { scene: { ...(await config()).scene, places: { goals: { frame: { x: 300, y: 300, wide: 400, tall: 200, letters: 40 } } } } });
    await p.waitForFunction(() => config.scene.places.goals.frame.x === 300);
    is = await ends('goals');
    ok('what another device changes is seen here', near(is.x, 300) && await tool('Undo').isDisabled(), show(is));
  },

  async keys(b, n) {
    const { p, ok, ends, add, drag, middle, layer, near, config, idle, piece, area, W } = await start(b, n, 'keys');
    await add('gifters');
    const was = await ends('gifters'), places = async () => (await config()).scene.places, says = () => p.locator('#scene-says').textContent();
    await piece('gifters').focus();
    for (let i = 0; i < 3; i++) await p.keyboard.press('ArrowRight');
    await p.keyboard.press('Shift+ArrowDown');
    await p.keyboard.press('ArrowUp');
    let is = await ends('gifters');
    ok('the arrows move it one by one, and ten by ten with Shift', near(is.x, was.x + 3, .6) && near(is.y, was.y + 9, .6), `${show(was)} → ${show(is)}`);
    ok('it says how it ended', /Top gifters: Left \d+, Top \d+, Wide \d+, Tall \d+/.test(await says()), await says());
    await p.keyboard.press('Control+z');
    is = await ends('gifters');
    ok('several arrows in a row are undone at once', near(is.x, was.x, .6) && near(is.y, was.y, .6), show(is));
    ok('and it says so', (await says()).startsWith('Undone'), await says());
    ok('the keyboard stays in it', await piece('gifters').evaluate(e => e === document.activeElement));
    // Escape lets go of it where it was.
    await p.locator('.stage').scrollIntoViewIfNeeded();
    const steps = await p.evaluate(() => past.length);
    await drag(await middle('gifters'), 200, 200, { drop: false });
    await p.keyboard.press('Escape');
    await p.mouse.up();
    is = await ends('gifters');
    ok('Escape while it is dragged leaves it where it was', near(is.x, was.x, .6) && near(is.y, was.y, .6) && await p.evaluate(() => past.length) === steps, show(is));
    // Fixed: neither the mouse nor the arrows move it, and what is under it can be pressed.
    await layer('gifters', 'lock');
    await idle();
    await add('alerts');
    await drag(await middle('gifters'), 150, 150);
    await idle();
    await layer('gifters', 'choose');
    await piece('gifters').focus();
    await p.keyboard.press('ArrowRight');
    ok('it says that it is fixed', (await says()).includes('It is fixed'), await says());
    await p.keyboard.press('Delete');
    is = await ends('gifters');
    ok('fixed, it does not move', near(is.x, was.x, .6) && near(is.y, was.y, .6) && (await places()).gifters.locked && await p.locator('#letters').isDisabled(), show(is));
    ok('nor can it be stretched', await piece('gifters').locator('i:visible').count() === 0);
    await layer('gifters', 'lock');
    await p.waitForFunction(() => !savedOne.scene.places.gifters.locked);
    // One under another: pressing again goes to the next one.
    await p.evaluate(() => { for (const m of ['gifters', 'alerts']) Object.assign(frameOn(m), { x: 300, y: 600 }); return commit(); });
    await ends('alerts');
    const a = await area(), [x, y] = [a.x + 400 * a.width / W, a.y + 640 * a.width / W], chosen = () => p.evaluate(() => picked);
    await p.mouse.click(x, y);
    const one = await chosen();
    await pause(500);
    await p.mouse.click(x, y);
    const other = await chosen();
    await pause(500);
    await p.mouse.click(x, y);
    ok('pressing again in the same place goes to the one under it, and back', one === 'alerts' && other === 'gifters' && await chosen() === 'alerts', `${one}, ${other}`);
    // It sticks to the others and to the edges, and with Ctrl it does not.
    const box = await ends('gifters');
    await p.click('#layers [data-layer=gifters][data-act=choose]');
    await drag([(await piece('gifters').boundingBox()).x + 8, (await middle('gifters'))[1]], 76 - box.x + 9, 7, { drop: false });
    ok('a line shows what it sticks to', await p.locator('.guide[data-axis=x]').isVisible());
    await p.mouse.up();
    is = await ends('gifters');
    ok('near an edge it sticks to it', near(is.x, 76, .6), show(is));
    ok('and the line goes away', !await p.locator('.guide').first().isVisible());
    await drag(await middle('gifters'), 9, 60, { keys: ['Control'] });
    is = await ends('gifters');
    ok('with Ctrl it does not', near(is.x, 85, 2.1) && !near(is.x, 76, 1), show(is));
    const magnet = p.locator('#scene .tools [aria-pressed]');
    await magnet.click();
    await p.reload();
    await p.waitForFunction(() => savedOne.language && shownAt('gifters'));
    ok('it can be turned off, and it is remembered', await magnet.getAttribute('aria-pressed') === 'false');
    await magnet.click();
    // Out with the keyboard, and back.
    await layer('gifters', 'choose');
    await piece('gifters').focus();
    await p.keyboard.press('Delete');
    await p.waitForFunction(() => !savedOne.scene.places.gifters);
    ok('Delete takes it out, and the keyboard goes to “Undo”', await p.evaluate(() => document.activeElement.id === 'notice-button'));
    await p.keyboard.press('Enter');
    ok('which brings it back', near((await ends('gifters')).x, is.x));
    // Where something is typed, Ctrl+Z is of what was typed.
    await p.locator('[name="style.font"]').fill('Arial');
    await p.keyboard.press('Control+z');
    ok('in a text, Ctrl+Z only undoes the text', !!(await places()).gifters && await p.locator('[name="style.font"]').inputValue() === '');
  },

  async layers(b, n) {
    const { p, live, ok, ends, add, layer, near, config, idle, middle, piece, tool } = await start(b, n, 'layers');
    ok('a scene starts empty', await p.locator('.piece').count() === 0 && await tool('Undo').isDisabled());
    for (const m of ['feed', 'goals', 'gifters', 'viewers']) await add(m);
    const { scene } = await config(), all = Object.values(scene.places).map(o => o.frame);
    ok('what is added has a place, and nothing covers anything', all.every((a, i) => all.slice(i + 1).every(b => a.x + a.wide <= b.x || b.x + b.wide <= a.x || a.y + a.tall <= b.y || b.y + b.tall <= a.y)), JSON.stringify(all));
    ok('nor is it where TikTok writes', all.every(a => a.x >= 76 && a.x + a.wide <= 1004 && a.y >= 173 && a.y + a.tall <= 1344), JSON.stringify(all));
    ok('the last one is in front', scene.order.join() === 'viewers,gifters,goals,feed');
    await layer('viewers', 'backward');
    await layer('viewers', 'backward');
    await idle();
    ok('with a button it goes back', (await config()).scene.order.join() === 'gifters,goals,viewers,feed');
    ok('the keyboard keeps its place', await p.evaluate(() => document.activeElement.dataset.layer === 'viewers'));
    await p.locator('#layers').evaluate(e => e.scrollIntoView({ block: 'center' }));
    const handle = await p.locator('#layers li[data-layer=feed] .handle').boundingBox(), top = await p.locator('#layers li').first().boundingBox();
    await p.mouse.move(handle.x + 10, handle.y + 10);
    await p.mouse.down();
    await p.mouse.move(handle.x + 10, top.y + 4, { steps: 12 });
    await p.mouse.up();
    await idle();
    ok('and by dragging it, to the front', (await config()).scene.order[0] === 'feed');
    await live.waitForFunction(() => Number(frameOf('feed')?.style.zIndex) > Number(frameOf('gifters')?.style.zIndex));
    ok('the live follows the same order', true);
    await p.mouse.click(...await middle('goals'));
    ok('pressing the picture chooses the one that is seen there', await piece('goals').getAttribute('aria-pressed') === 'true');
    const before = await ends('goals');
    await layer('goals', 'hide');
    await live.waitForFunction(() => !frameOf('goals'));
    ok('hidden, it is not even in the live', await piece('goals').count() === 0 && (await config()).scene.places.goals.hidden && (await p.locator('#chosen-note').textContent()).startsWith('It is hidden'));
    await layer('goals', 'hide');
    const after = await ends('goals');
    ok('and it comes back to its place', ['x', 'y', 'wide', 'tall', 'letters'].every(k => near(before[k], after[k], .6)), `${show(before)} → ${show(after)}`);
    // The text of the other side: what grows does it from there, and until then nothing moves.
    await tool('To the right').click();
    await ends('goals');
    await p.selectOption('#chosen [name="style.overlays.goals.side"]', 'center');
    const centred = await ends('goals');
    ok('aligning its text does not move it', near(centred.x + centred.wide, 1004), show(centred));
    // What touches the right grows to the left, and at the bottom, upwards.
    await layer('viewers', 'choose');
    await tool('To the right').click();
    await tool('To the bottom').click();
    const small = await ends('viewers');
    await live.evaluate(() => { frameOf('viewers').contentDocument.getElementById('viewers').append(' of a very long live'); });
    const large = await live.evaluate(() => { const r = frameOf('viewers').contentDocument.getElementById('viewers').getBoundingClientRect(); return { x: r.x, y: r.y, wide: r.width, tall: r.height }; });
    ok('what is against an edge grows towards the other side', large.wide > small.wide + 50 && near(large.x + large.wide, 1004) && near(large.y + large.tall, 1344), `${show(small)} → ${show(large)}`);
    // In the other shape, and back.
    const tall = (await config()).scene;
    await p.selectOption('[name="scene.shape"]', 'wide');
    await idle();
    const wide = (await config()).scene;
    ok('in the other shape they are placed again', wide.shape === 'wide' && Object.values(wide.places).every(o => o.frame.x + o.frame.wide <= 1920 && o.frame.y + o.frame.tall <= 1080) && wide.order.join() === tall.order.join());
    await live.setViewportSize({ width: 1920, height: 1080 });
    await p.waitForFunction(() => whereIs('gifters').x === config.scene.places.gifters.frame.x);
    await tool('Undo').click();
    await idle();
    ok('undone, they are where they were', JSON.stringify((await config()).scene.places) === JSON.stringify(tall.places));
    await p.click('nav a[href="#read"]');
    await p.waitForFunction(() => !document.querySelector('.stage'));
    ok('its picture does not stay at work in another section', true);
  },

  /** A scene of 1.2.4, in percentages, is seen as before, and only changes its form when it is edited. */
  async earlier(b, n) {
    const scene = { shape: 'tall', order: ['gifters', 'feed', 'goals', 'timer'], places: {
      gifters: { x: 8, y: 10, wide: 60, tall: 30, across: 100, down: 40 }, feed: { x: 7, y: 44, wide: 60, tall: 20 },
      goals: { x: 40, y: 66, wide: 50, tall: 14 }, timer: { x: 10, y: 84, wide: 80, tall: 9, across: 50, down: 0 } } };
    const { p, ok, ends, layer, near, config, tool, drag, middle, idle } = await start(b, n, 'earlier', { scene });
    const were = {};
    for (const m of scene.order) were[m] = await ends(m);
    ok('its overlays are in their rooms', near(were.gifters.x + were.gifters.wide, .68 * 1080 - 12, 4) && near(were.timer.x + were.timer.wide / 2, 540, 4), scene.order.map(m => `${m} ${show(were[m])}`).join(' | '));
    ok('looking at them does not change them', !JSON.stringify((await config()).scene).includes('"frame"'));
    for (const m of scene.order) {
      await layer(m, 'choose');
      await p.locator(`.piece[data-m=${m}]`).focus();
      await p.keyboard.press('ArrowRight');
      const is = await ends(m);
      ok(`${m} does not jump on being moved for the first time`, near(is.x, were[m].x + 1, 2) && ['y', 'wide', 'tall'].every(k => near(is[k], were[m][k], 3)) && near(is.letters, were[m].letters, .6), `${show(were[m])} → ${show(is)}`);
    }
    ok('now each one has its frame', Object.values((await config()).scene.places).every(o => o.frame && o.across === undefined));
    for (let i = 0; i < 10 && await tool('Undo').isEnabled(); i++) { await tool('Undo').click(); await idle(); }
    const back = (await config()).scene;
    ok('and undoing it, it is as it was', Object.entries(scene.places).every(([m, o]) => Object.entries(o).every(([k, v]) => back.places[m][k] === v) && !back.places[m].frame), JSON.stringify(back.places));
    await layer('goals', 'choose');
    await drag(await middle('goals'), -200, 60, { keys: ['Control'] });
    const is = await ends('goals');
    ok('with the mouse neither', near(is.x, were.goals.x - 200, 4) && near(is.wide, were.goals.wide, 3) && near(is.letters, were.goals.letters, .6), `${show(were.goals)} → ${show(is)}`);
  },

  /** What is around it: the header, narrow windows and fingers. */
  async around(b, n) {
    const { p, ok, add, U, area } = await start(b, n, 'around', { width: 1100, height: 760 });
    for (const m of ['gifters', 'feed']) await add(m);
    // Nothing of the picture goes over the header, however it is scrolled.
    const over = await p.evaluate(async () => {
      const found = [], header = document.querySelector('header').getBoundingClientRect();
      for (const m of ['gifters', 'feed']) {
        chooseLayer(m);
        for (let y = 0; y < document.documentElement.scrollHeight; y += 40) {
          scrollTo(0, y);
          await new Promise(requestAnimationFrame);
          for (const e of document.querySelectorAll('.piece, .piece span, .piece i, .guide')) {
            const r = e.getBoundingClientRect();
            if (r.top > header.bottom || r.bottom < 0 || !r.width) continue;
            const x = Math.min(innerWidth - 1, Math.max(0, r.x + r.width / 2)), at = Math.max(1, Math.min(header.bottom - 2, r.y + r.height / 2));
            if (!document.elementFromPoint(x, at)?.closest('header')) found.push(`${m} at ${y}`);
          }
        }
      }
      return found;
    });
    ok('nothing of it goes over the header', !over.length, over.join());
    // Everything can be reached and nothing sticks out, whatever the window measures.
    for (const [width, height] of [[1920, 1000], [1366, 680], [1100, 760], [1000, 620], [820, 900], [390, 780]]) for (const shape of ['tall', 'wide']) {
      await p.setViewportSize({ width, height });
      await p.evaluate(s => { if (config.scene.shape !== s) { const c = document.querySelector('[name="scene.shape"]'); c.value = s; c.dispatchEvent(new Event('change', { bubbles: true })); } }, shape);
      await p.waitForFunction(() => !moving);
      const hidden = await p.evaluate(async () => {
        const out = [];
        for (const e of document.querySelectorAll('#scene :is(button:not(.piece), input, select)')) {
          if (!e.checkVisibility() || e.disabled) continue;
          e.scrollIntoView({ block: 'nearest' });
          await new Promise(requestAnimationFrame);
          const r = e.getBoundingClientRect(), seen = document.elementFromPoint(r.x + r.width / 2, r.y + r.height / 2);
          if (!seen || !e.contains(seen) && !seen.contains(e)) out.push(`${e.title || e.name || e.id || e.textContent} is under ${seen?.className || seen?.tagName}`);
        }
        return [...out, ...document.documentElement.scrollWidth > innerWidth ? ['it sticks out sideways'] : []];
      });
      ok(`${width} × ${height}, ${shape}: everything can be reached`, !hidden.length, hidden.join('; '));
      const a = await area();
      ok(`${width} × ${height}, ${shape}: the picture fits in the window`, a.width >= 270 && a.height <= height, JSON.stringify(a));
    }
    // In a phone, with a finger.
    const phone = await b.newContext({ hasTouch: true, isMobile: true, locale: 'en-US', viewport: { width: 390, height: 780 } }).then(c => c.newPage());
    phone.on('pageerror', e => errors.push('around, phone: ' + e.message));
    await phone.goto(U + '/#overlays');
    await phone.waitForFunction(() => savedOne.language && shownAt('gifters'));
    await phone.evaluate(() => chooseLayer('gifters'));
    const sizes = await phone.evaluate(() => [...document.querySelectorAll('.piece[aria-pressed=true] i')].filter(e => e.checkVisibility()).map(e => e.getBoundingClientRect()).map(r => Math.min(r.width, r.height)));
    ok('what it is stretched by can be grabbed with a finger', sizes.length >= 4 && sizes.every(n => n >= 44), sizes.join());
  },
};

(async () => {
  const wanted = process.argv.slice(3), b = await chromium.launch({ executablePath: process.env.CHROME }), parts = Object.entries(PARTS).filter(([name]) => !wanted.length || wanted.includes(name));
  const ended = await Promise.allSettled(parts.map(([, part], n) => part(b, n)));
  await b.close();
  // With the line of this file, for those that only say that they waited too long.
  const told = ({ message, stack }) => `${message.split('\n')[0]}   <- ${stack.match(/editor\.js:\d+/g)?.join(' ')}`;
  for (const e of [...ended.filter(e => e.reason).map(e => told(e.reason)), ...errors]) console.log('FAILED: ' + e);
  const good = !errors.length && ended.every(e => e.status === 'fulfilled');
  if (good) console.log('All good.');
  process.exitCode = good ? 0 : 1;
})().catch(e => { console.error(e); process.exitCode = 1; }).finally(() => { for (const a of apps) a.kill(); setTimeout(() => process.exit(), 200); });

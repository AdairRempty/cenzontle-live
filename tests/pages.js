// Opens every page in a browser and uses it like a person would, in both languages.
//
//   cargo build --release && node tests/pages.js [path of the executable]
//
// It needs Playwright. With CHROME, the path of a Chromium already installed is used.
const { spawn } = require('child_process'), assert = require('assert'), fs = require('fs'), os = require('os'), path = require('path');
const { chromium } = require('playwright');
const ROOT = path.join(__dirname, '..'), PORT = 8791, SIMULATED = 9191, U = `http://127.0.0.1:${PORT}`;
const folder = fs.mkdtempSync(path.join(os.tmpdir(), 'pages-'));
const texts = JSON.parse(fs.readFileSync(path.join(ROOT, 'src/web/languages/es.json'))).texts;
const children = [
  spawn('python3', [path.join(ROOT, 'tests/fake_tiktok.py'), SIMULATED, 5], { stdio: 'ignore' }),
  spawn(process.argv[2] ?? path.join(ROOT, 'target/release/cenzontle-live'), ['--port', PORT, '--no-voice'], { stdio: 'ignore', env: { ...process.env, XDG_CONFIG_HOME: folder, TTS_TEST_SERVER: '127.0.0.1:' + SIMULATED } }),
];
const pause = ms => new Promise(r => setTimeout(r, ms));
const config = () => fetch(U + '/config').then(r => r.json()).then(d => d.config);
/** Waits for the setting to be saved: writing and saving do not happen at the same time. */
async function saved(what, condition) {
  for (let i = 0; i < 80; i++, await pause(50)) if (condition(await config())) return console.log('ok:', what);
  assert.fail(`${what}: ${JSON.stringify(await config())}`);
}
/** Everything saved must come back the same: a field with a misspelled name would be ignored without a word. */
const lost = (sent, kept, path = '') => typeof sent !== 'object' || !sent ? []
  : Object.keys(sent).flatMap(k => kept?.[k] === undefined ? [`${path}.${k}`] : lost(sent[k], kept[k], `${path}.${k}`));
/** What only comes sometimes. */
const OPTIONAL = /\.(hidden|id|drawing|photo|text|speech)$/;
/** In the page: notes down every piece of data it asks for and the app does not send. */
function strict() {
  const seen = new Set();
  const watch = (o, path) => typeof o !== 'object' || !o ? o : new Proxy(o, {
    get(target, k, me) {
      if (typeof k === 'symbol' || k in target) return watch(Reflect.get(target, k, target), Array.isArray(target) ? path + '[]' : `${path}.${k}`);
      if (!/^\d+$|^toJSON$|^then$/.test(k) && !seen.has(path + k)) { seen.add(path + k); noted(`${path}.${k}`); }
    },
  });
  window.structuredClone = o => JSON.parse(JSON.stringify(o)); // the original does not take proxies
  const json = Response.prototype.json;
  Response.prototype.json = async function () {
    const u = new URL(this.url), data = await json.call(this);
    // The settings are edited in place, and that is checked when they are saved.
    return u.pathname === '/config' ? data : watch(data, u.pathname + (u.searchParams.get('m') ?? ''));
  };
}
const ok = (what, condition) => { assert(condition, what); console.log('ok:', what); };

(async () => {
  for (let i = 0; i < 50; i++, await pause(100)) if (await config().catch(() => null)) break;
  const b = await chromium.launch({ executablePath: process.env.CHROME }), errors = [], unknown = new Set();
  const open = async (locale, width, height, address) => {
    const p = await b.newPage({ viewport: { width, height }, locale, hasTouch: width < 500 });
    p.on('dialog', d => d.accept());
    p.setDefaultTimeout(6000);
    await p.addInitScript(strict);
    p.on('pageerror', e => errors.push(`${address}: ${e.message}`));
    // The browser may pick a connection the app has just closed: the pages ask again by themselves.
    p.on('console', m => m.type() === 'error' && !m.text().includes('ERR_SOCKET_NOT_CONNECTED') && errors.push(`${address}: ${m.text()}`));
    // The simulated pictures do not exist: whatever is not from the app gets an empty one.
    await p.route(url => url.origin !== U, r => r.fulfill({ contentType: 'image/svg+xml', body: '<svg xmlns="http://www.w3.org/2000/svg"/>' }));
    await p.exposeFunction('noted', u => unknown.add(u));
    // What gets lost when saving: the answer has to bring each thing that was sent.
    p.on('request', r => r.method() === 'POST' && r.url() === U + '/config' && r.response().then(async a => {
      if (a?.ok()) for (const l of lost(r.postDataJSON(), await config()))
        if (!/^\.style\.overlays\.\w+$/.test(l)) errors.push(`not saved: ${l}`); // an overlay with nothing of its own is not kept
    }, () => 0));
    await p.goto(U + address);
    await pause(400);
    return p;
  };
  const go = async (p, section) => { await p.click(`nav a[href="#${section}"]`); await pause(150); };
  const fits = async (what, p) => ok(`${what}: nothing sticks out sideways`, await p.evaluate(() => document.documentElement.scrollWidth <= innerWidth));

  // ---- The language of the menus and that of the live, in every combination ----
  const p = await open('es-MX', 1366, 900, '/');
  ok('a browser in Spanish gets the menus in Spanish', await p.textContent('nav a[href="#phrases"] span') === 'Frases');
  const live = p.locator('select[name=language]'), menus = p.locator('#ui_language'), phrase = p.locator('[name="phrases.follow"]');
  await go(p, 'phrases');
  for (const [menu, spoken, title, expected, button] of [
    ['es', 'en', 'Frases', '{nick} followed you!', '{gift}'],
    ['es', 'es', 'Frases', '¡{nick} te empezó a seguir!', '{regalo}'],
    ['en', 'es', 'Phrases', '¡{nick} te empezó a seguir!', '{regalo}'],
    ['en', 'en', 'Phrases', '{nick} followed you!', '{gift}'],
  ]) {
    if (await menus.inputValue() !== menu) { await Promise.all([p.waitForNavigation(), menus.selectOption(menu)]); await pause(400); }
    if (await live.inputValue() !== spoken) await live.selectOption(spoken);
    await saved(`menus in ${menu}, live in ${spoken}`, c => c.language === spoken && c.phrases.follow === expected);
    await pause(250);
    ok('  the menus stay in their language', await p.textContent('[data-page=phrases] h2') === title && await phrase.inputValue() === expected);
    const gift = p.locator('[name="phrases.gift"]'), box = p.locator('#phrase-list .box', { has: gift });
    await gift.fill('');
    await box.locator('.row button').nth(1).click();
    ok(`  the button inserts ${button}`, await gift.inputValue() === button);
    ok('  and the example understands it', (await p.textContent('#view-gift')).includes(spoken === 'es' ? 'una Rosa' : 'Rose'));
    await p.click('#restore-phrases');
    await saved('  restoring brings back the ones of the live', c => c.phrases.gift.length > 12 && c.phrases.follow === expected);
  }
  await p.locator('[name="phrases.follow"]').fill('Hey {nick}');
  await p.locator('[name="phrases.follow"]').blur();
  await saved('a phrase of your own', c => c.phrases.follow === 'Hey {nick}');
  await live.selectOption('es');
  await saved('changing the language respects it and changes the rest', c => c.phrases.follow === 'Hey {nick}' && c.phrases.share.includes('compartió') && c.songs.command === '!cancion');
  await pause(300);
  await p.click('#restore-phrases');
  await saved('restored', c => c.phrases.follow.includes('seguir'));
  await p.click('#notice-button');
  await saved('and it can be undone', c => c.phrases.follow === 'Hey {nick}');

  // ---- Limits ----
  await go(p, 'read');
  const limit = p.locator('.limit', { has: p.locator('[name=max_length]') }), box = limit.locator('[data-limit]'), number = limit.locator('[name=max_length]'), wrong = limit.locator('.bad');
  ok('without a limit there is no number to look at', !await box.isChecked() && !await number.isVisible());
  await box.check();
  await saved('ticking the box suggests one', c => c.max_length === 200);
  await number.fill('0');
  ok('0 is explained', await wrong.isVisible());
  await number.blur();
  await pause(300);
  ok('and not saved', (await config()).max_length === 200);
  await number.fill('80');
  await number.blur();
  await saved('a good number is', c => c.max_length === 80);
  await box.uncheck();
  await saved('unticking removes the limit', c => c.max_length === 0);

  // ---- Moderation ----
  const level = p.locator('[name="moderation.es"]');
  ok('the list of the live goes first', await p.locator('#moderation select').first().getAttribute('name') === 'moderation.es');
  await level.selectOption('strict');
  await saved('moderation by levels', c => c.moderation.es === 'strict' && c.moderation.en !== 'strict');
  const allowed = p.locator('[data-list=allowed_words] input').last();
  await allowed.fill('Mierda');
  await allowed.press('Enter');
  await saved('an allowed word', c => c.allowed_words.includes('mierda'));

  // ---- Songs ----
  await go(p, 'songs');
  await p.check('[name="songs.enabled"]');
  const who = n => p.locator(`[name="songs.who.${n}"]`);
  ok('with "everyone", the other boxes are not needed', await who('everyone').isVisible() && !await who('followers').isVisible());
  await who('everyone').uncheck();
  await who('followers').check();
  await saved('only followers can request', c => !c.songs.who.everyone && c.songs.who.followers && c.audience.everyone);

  // ---- Rules, gifts and the rest of the sections ----
  await go(p, 'alerts');
  await p.click('#new-rule');
  await saved('a new rule', c => c.rules.length === 1);
  const when = p.locator('#rules [data-key=when]');
  for (const kind of ['follow', 'subscription', 'likes', 'share', 'join', 'chat', 'goal', 'gift']) {
    await when.selectOption(kind);
    await saved(`  for ${kind}`, c => c.rules[0].when === kind);
    await pause(60);
    ok('  without losing the place', await when.evaluate(e => e === document.activeElement));
  }
  // Each action appears when it is added and leaves nothing behind when removed.
  const add = async a => { await p.evaluate(() => { document.querySelector('#rules .more').open = true; }); await p.click(`#rules [data-add=${a}]`); await pause(120); };
  const start = await config().then(c => c.rules[0]);
  await add('webhook');
  await p.fill('#rules [data-key=webhook]', 'https://example.com/x');
  await p.locator('#rules [data-key=webhook]').blur();
  await add('minecraft');
  await p.fill('#rules [data-key=minecraft]', 'say {nick}');
  await p.locator('#rules [data-key=minecraft]').blur();
  await add('wait');
  ok('the added action gets the focus', await p.locator('#rules [data-key=wait]').evaluate(e => e === document.activeElement));
  await p.fill('#rules [data-key=wait]', '7');
  await p.locator('#rules [data-key=wait]').blur();
  await saved('actions of a rule', c => c.rules[0].webhook === 'https://example.com/x' && c.rules[0].minecraft === 'say {nick}' && c.rules[0].wait === 7);
  ok('without Windows, OBS or points they are not offered', !await p.locator('#rules :is([data-add=keys], [data-add=obs], [data-add=cost], [data-add=wheel])').count());
  await p.reload();
  await pause(500);
  await p.click('#rules summary');
  ok('they are still there on coming back', (await p.locator('#rules [data-action]').evaluateAll(e => e.map(x => x.dataset.action))).join() === 'screen,minecraft,webhook,wait');
  for (const a of ['webhook', 'minecraft', 'wait']) { await p.click(`#rules [data-action=${a}] > button`); await pause(120); }
  await saved('and removed they leave nothing', c => JSON.stringify(c.rules[0]) === JSON.stringify(start));
  ok('keys have their name', await p.evaluate(() => [['a', 'KeyQ', {}], ['F5', 'F5', { ctrlKey: true }], ['!', 'Digit1', { shiftKey: true }], ['Shift', 'ShiftLeft', { shiftKey: true }], ['ñ', 'Semicolon', {}], ['Meta', 'MetaLeft', {}]]
    .map(([key, code, extra]) => keysOf(new KeyboardEvent('keydown', { key, code, ...extra }))).join()) === 'a,ctrl+f5,shift+1,shift,;,');

  await go(p, 'phrases');
  await p.click('#new-reminder');
  await p.locator('#reminders input').first().fill('Follow me');
  await p.locator('#reminders input[type=number]').fill('5');
  await p.locator('#reminders input[type=number]').blur();
  await saved('a reminder', c => c.reminders.length === 1 && c.reminders[0].text === 'Follow me' && c.reminders[0].minutes === 5 && c.reminders[0].show);

  await go(p, 'gifts');
  await p.fill('#gift-search', 'rosa');
  await pause(300);
  ok('gifts can be found in Spanish', (await p.textContent('#gifts-table tbody')).includes('Rose'));
  const one = p.locator('#gifts-table tbody tr', { hasText: 'Rose' }).first().locator('input');
  await one.first().fill('una Rosita');
  await one.first().blur();
  await saved('a gift with a name of your own', c => c.gifts.some(g => g.one === 'una Rosita' && g.many));
  await pause(200);
  await p.fill('#gift-search', '');
  await p.selectOption('#gift-filter', 'changed');
  ok('and it is in the list of the changed ones', await p.locator('#gifts-table tbody input').first().inputValue() === 'una Rosita');
  await go(p, 'voice');
  await p.fill('#voice-who', '@Ana_1');
  await p.press('#voice-who', 'Enter');
  await saved('a voice for someone', c => c.person_voices[0]?.who === '@ana_1');
  await go(p, 'activities');
  await p.fill('#raffle-word', 'yo');
  await p.click('#raffle-open');
  await p.locator('#poll-options input').first().fill('Rojo');
  await p.locator('#poll-options input').last().fill('Azul');
  await p.click('#poll-open');
  await p.click('#clock-button');
  await p.fill('#wheel [aria-label^=Add]', 'Sing, Dance');
  await p.press('#wheel [aria-label^=Add]', 'Enter');
  await saved('the options of the wheel', c => c.wheel.join() === 'Sing,Dance');
  await p.click('#wheel .primary');
  await p.waitForFunction(() => /Spinning/.test(document.querySelector('#wheel').innerText));
  await p.waitForFunction(() => /Sing|Dance/.test(document.querySelector('#wheel [role=status]').textContent), null, { timeout: 8000 });
  console.log('ok: the wheel spins and stops');
  await p.locator('#duel input').nth(0).fill('Red');
  await p.click('#duel button >> nth=0');
  ok('a duel needs both teams', await p.waitForSelector('#notice:not([hidden])').then(n => n.innerText()).then(t => t.includes('different name')));
  errors.splice(errors.findIndex(e => e.includes('400')), 1); // the browser notes down the refusal just asked for
  await p.locator('#duel input').nth(2).fill('Blue');
  await p.locator('#duel input').nth(3).fill('Rose');
  await p.locator('#duel input').nth(3).press('Enter');
  await p.waitForFunction(() => /Red – Blue · 00:0/.test(document.querySelector('#duel [role=status]').textContent));
  await p.locator('#auction input').nth(0).fill('A drawing');
  await p.locator('#auction input').nth(0).press('Enter');
  await p.waitForFunction(() => /A drawing · 00:0/.test(document.querySelector('#auction [role=status]').textContent));
  console.log('ok: a duel and an auction are opened');
  await p.check('[name="points.enabled"]');
  await saved('points', c => c.points.enabled && c.points.per_diamond > 0);
  await p.fill('header [name=username]', 'test');
  await p.click('#connection');
  await p.waitForFunction(() => document.querySelector('#state').className.includes('ok') || /connected/i.test(document.querySelector('#state').textContent));
  console.log('ok: connects from the panel');
  await pause(2500);
  ok('the chat shows up', await p.locator('#feed > *').count() > 2);
  const usual = p.viewportSize();
  for (const height of [860, 650]) {
    await p.setViewportSize({ width: 1280, height });
    await pause(400);
    const seen = await p.evaluate(() => ({
      quit: document.querySelector('#quit').getBoundingClientRect().bottom <= innerHeight, scrolls: document.querySelector('nav').scrollHeight - document.querySelector('nav').clientHeight,
      latest: (f => f.scrollHeight - f.scrollTop - f.clientHeight)(document.querySelector('#feed')),
    }));
    ok(`the menu and the latest message are seen whole, ${height} high ${JSON.stringify(seen)}`, seen.quit && seen.scrolls <= 0 && seen.latest < 30);
  }
  await p.setViewportSize(usual);
  await p.click('#points-people summary');
  const first = p.locator('#points-list li').first(), points = async () => Number((await first.innerText()).match(/: ([\d.,]+)/)[1].replace(/\D/g, ''));
  await first.waitFor();
  await p.fill('#points-search', (await first.innerText()).split(':')[0]);
  await pause(500);
  const had = await points();
  await p.fill('#points-amount', '100000');
  await first.locator('button').last().click();
  await pause(300);
  ok('points can be given', await points() >= had + 100000);

  // ---- A size for each overlay ----
  await go(p, 'overlays');
  const top = await open('en-US', 800, 600, '/overlay?m=likes&view'), letters = () => top.evaluate(() => getComputedStyle(document.body).fontSize);
  await pause(500);
  const normal = parseFloat(await letters());
  const field = name => p.locator(`[name="style.overlays.${name}"]`), gear = m => p.click(`#overlay-${m} [aria-expanded]`);
  await gear('likes');
  await field('likes.size').fill('200');
  await saved('the size of one overlay', c => c.style.overlays.likes?.size === 200);
  await pause(1500);
  ok('changes it on screen without a new link', parseFloat(await letters()) === normal * 2);
  await field('likes.title').uncheck();
  await field('likes.side').selectOption('right');
  await saved('its title and its place', c => c.style.overlays.likes?.title === false && c.style.overlays.likes.side === 'right');
  await pause(1500);
  ok('both show', await top.evaluate(() => !document.querySelector('h2') && document.querySelector('#likes').getBoundingClientRect().right > 780));
  await top.close();
  await p.click('#overlay-likes .editor > button');
  await saved('restoring leaves nothing of its own', c => !c.style.overlays.likes);
  await gear('feed');
  await p.check('#overlay-feed [data-limit]');
  await p.uncheck('#overlay-feed [data-kind=join]');
  await saved('messages that disappear, and without joins', c => c.style.overlays.feed?.seconds === 30 && c.style.overlays.feed.hide[0] === 'join');
  ok('only one editor at a time', await p.locator('.editor').count() === 1);
  await p.uncheck('#overlay-feed [data-limit]');
  await saved('and that stay', c => !c.style.overlays.feed?.seconds);
  await gear('feed');
  ok('the editor closes', await p.locator('.editor').count() === 0);

  // ---- Copy and restore ----
  await go(p, 'history-page');
  const [download] = await Promise.all([p.waitForEvent('download'), p.click('#backup')]);
  const copy = path.join(folder, 'copy.json'), before = await config();
  await download.saveAs(copy);
  await go(p, 'activities');
  await p.uncheck('[name="points.enabled"]');
  await saved('something changes', c => !c.points.enabled);
  await go(p, 'history-page');
  await p.setInputFiles('#restore-file', copy);
  await saved('and the copy brings everything back', c => JSON.stringify(c) === JSON.stringify(before));

  // ---- OBS ----
  const obs = spawn('python3', [path.join(ROOT, 'tests/fake_obs.py'), 4466], { stdio: 'ignore' });
  children.push(obs);
  await pause(400);
  await go(p, 'overlays');
  await p.fill('[name=obs_address]', '127.0.0.1:4466');
  await p.click('#obs-connect');
  await p.waitForSelector('#obs-control:not([hidden]) button');
  await pause(300);
  ok('the controls of OBS come out', /OBS|Streaming/.test(await p.innerText('#obs-control .obs-status')) && await p.locator('#obs-control button').count() > 3);

  // ---- Everything in Spanish: nothing left in English ----
  const spanish = await open('es-MX', 1366, 900, '/');
  await spanish.selectOption('#ui_language', 'es');
  await pause(900);
  const missing = await spanish.evaluate(known => {
    const seen = new Set(), nodes = document.createTreeWalker(document.body, NodeFilter.SHOW_TEXT);
    while (nodes.nextNode()) if (!nodes.currentNode.parentNode.closest('script, style, option, #feed')) seen.add(nodes.currentNode.data.trim());
    for (const e of document.querySelectorAll('[aria-label], [title], [placeholder]')) for (const a of ['aria-label', 'title', 'placeholder']) seen.add(e.getAttribute(a));
    return known.filter(k => seen.has(k));
  }, Object.entries(texts).filter(([en, es]) => en !== es && !Object.values(texts).includes(en)).map(([en]) => en));
  ok(`no English text in the Spanish panel ${missing}`, missing.length === 0);

  // ---- On a phone ----
  for (const locale of ['en-US', 'es-MX']) {
    const m = await open(locale, 360, 800, '/mobile');
    for (const section of ['voice', 'activities', 'more', 'live']) {
      await m.evaluate(s => { location.hash = s; }, section);
      await pause(200);
      await fits(`${locale} /mobile#${section}`, m);
    }
    for (const section of ['read', 'voice', 'phrases', 'gifts', 'alerts', 'activities', 'songs', 'overlays', 'vtuber', 'history-page']) {
      await m.goto(`${U}/#${section}`);
      await m.reload();
      await pause(250);
      await fits(`${locale} /#${section}`, m);
    }
    for (const page of ['/help#songs', '/terms', '/licenses']) {
      await m.goto(U + page);
      await pause(200);
      if (page !== '/licenses') await fits(locale + ' ' + page, m);
      if (page.startsWith('/help')) ok('help opens on the topic asked for', await m.locator('main:not([hidden]) details[data-theme=songs]').getAttribute('open') !== null);
      if (page.startsWith('/help')) ok('help says the version', await m.waitForFunction(() => /Cenzontle Live \d+\.\d+/.test(document.querySelector('main:not([hidden])').lastElementChild.textContent), null, { timeout: 5000 }).then(() => true, () => false));
    }
    await m.close();
  }

  // ---- The timer, by hand ----
  if ((await (await fetch(U + '/panel')).json()).timer.running) await fetch(U + '/timer', { method: 'POST', headers: { 'X-Panel': '1' } });
  for (const address of ['/#activities', '/mobile#activities']) {
    const p = await open('es-MX', address[1] === '#' ? 1366 : 360, 800, address), left = async () => (await (await fetch(U + '/panel')).json()).timer.remaining;
    const field = name => p.locator('#timer-time').getByLabel(name);
    await field('Horas').fill('1');
    await field('Minutos').fill('30');
    await p.locator('#timer-time').getByRole('button', { name: 'Poner este tiempo' }).click();
    await p.waitForFunction(() => document.querySelector('#clock').textContent === '01:30:00');
    await p.locator('#timer-time').getByRole('button', { name: '−1 min' }).click();
    await p.waitForFunction(() => document.querySelector('#clock').textContent === '01:29:00');
    await field('Minutos').fill('75');
    await p.locator('#timer-time').getByRole('button', { name: 'Poner este tiempo' }).click();
    await pause(300);
    ok(`${address}: the time is set by hand`, await left() === 4500000);
    if (process.env.CAPTURES) await p.locator('#timer-time').locator('..').screenshot({ path: path.join(process.env.CAPTURES, `timer${address.replace(/\W/g, '')}.png`) });
    await p.close();
  }

  // ---- The songs switch of the phone page always shows what is saved ----
  const m = await open('es-MX', 360, 800, '/mobile#activities'), songs = m.locator('#songs-enabled');
  const agrees = async (what, wanted) => {
    for (let i = 0; i < 40; i++, await pause(50)) if ((await config()).songs.enabled === wanted && await songs.isChecked() === wanted) return console.log('ok:', what);
    assert.fail(`${what}: seen ${await songs.isChecked()}, saved ${(await config()).songs.enabled}`);
  };
  const was = (await config()).songs.enabled;
  await pause(400);
  await songs.click();
  await agrees('the songs switch is saved', !was);
  let posts = 0;
  const known = errors.length;
  await m.route('**/config', r => r.request().method() === 'POST' && posts++ < 2 ? r.abort() : r.continue());
  await songs.click();
  await pause(700);
  await agrees('a tap that could not be saved goes back', !was);
  errors.length = known; // the browser complains about the request that this test cut
  await m.unroute('**/config');
  posts = 0;
  await m.route('**/config', async r => { if (r.request().method() === 'POST' && posts++ === 0) await pause(400); return r.continue(); });
  await songs.click();
  await songs.click();
  await pause(900);
  await agrees('two quick taps are saved in order', !was);
  await m.unroute('**/config');
  if (was !== (await config()).songs.enabled) await songs.click();

  // ---- In the panel, what could not be saved is saved when the app answers again ----
  {
    const p = await open('en-US', 1366, 900, '/#read'), before = (await config()).read_shares, noticed = errors.length;
    let down = true;
    await p.route(u => ['/config', '/panel'].includes(u.pathname), r => down ? r.abort() : r.continue());
    await p.locator('[name=read_shares]').click();
    await pause(500);
    ok('with the app down it is not saved', (await config()).read_shares === before);
    down = false;
    await saved('and it is saved by itself afterwards', c => c.read_shares === !before);
    errors.length = noticed;
    await p.locator('[name=read_shares]').click();
    await saved('as before', c => c.read_shares === before);
    await p.close();
  }

  // ---- TikTok wants to check that a person is there ----
  const answer = async (page, name, changes) => page.route(u => u.pathname === name, async r => {
    if (r.request().method() !== 'GET') return r.fulfill({ json: {} });
    const a = await r.fetch();
    return r.fulfill({ response: a, json: { ...await a.json(), ...changes } });
  });
  for (const address of ['/#read', '/mobile#live']) for (const locale of ['en-US', 'es-MX']) {
    const p = await open(locale, address[1] === '#' ? 1366 : 360, 800, '/terms');
    await answer(p, '/config', { can_visit: true });
    await answer(p, '/panel', { robot: true });
    await answer(p, '/visit-tiktok', {});
    await p.goto(U + address);
    await p.waitForSelector('#robot:not([hidden])');
    await fits(`${locale} ${address} with TikTok's check`, p);
    if (process.env.CAPTURES) await p.screenshot({ path: path.join(process.env.CAPTURES, `robot-${locale}${address.replace(/\W/g, '')}.png`) });
    const [asked] = await Promise.all([p.waitForRequest(r => r.url().endsWith('/visit-tiktok')), p.click('#visit')]);
    ok(`${locale} ${address}: the button asks for TikTok's page`, asked.method() === 'POST');
    await p.close();
  }

  // ---- Overlays ----
  const shows = { alerts: /./, feed: /Ana|Beto/, last: /Ana|Beto|Dani|Eli/, gifters: /1\./, likes: /1\./, viewers: /\d/, timer: /\d\d:\d\d:\d\d/, raffle: /yo/i, poll: /Rojo/, wheel: null, duel: /Red[^]*Blue/i, auction: /A drawing/, points: /1\./, goals: null, subtitles: null, avatar: null, song: null, audio: null };
  await Promise.all(Object.entries(shows).map(async ([module, what]) => {
    const o = await open('en-US', 800, 600, `/overlay?m=${module}&view`);
    if (what) await o.waitForFunction(r => new RegExp(r).test(document.body.innerText.trim()), what.source, { timeout: 20000 }).then(() => console.log(`ok: the ${module} overlay shows it`));
    if (module === 'avatar') ok('the avatar has both mouths', await o.evaluate(() => { const [a, b] = [...document.images].map(i => i.src); return a !== b && a.includes('%22%2F%3E') && !/mouth/i.test(a + b); }));
    await o.close();
  }));
  const missingData = [...unknown].filter(u => !OPTIONAL.test(u));
  ok(`the app sends everything the pages ask for ${missingData}`, missingData.length === 0);
  ok(`no errors in any page: ${errors}`, errors.length === 0);
  await b.close();
  console.log('All good.');
})().then(() => 0, e => { console.error(e); return 1; }).then(code => { children.forEach(h => h.kill()); process.exit(code); });

#!/usr/bin/env node
/* The small things of the panel and the phone view that make them easy to understand: why nothing is heard, what cannot work as it is,
   where the keyboard goes, what a screen reader says.

     node tests/panel.js [program] [part…]        needs Playwright

   Each part has an app of its own, and they all run at the same time. */
const { chromium } = require('playwright'), { spawn } = require('child_process'), assert = require('assert'), fs = require('fs'), os = require('os'), path = require('path');
const EXE = process.argv[2] ?? path.join(__dirname, '../target/release/cenzontle-live'), FIRST = 8970, apps = [], errors = [];
const pause = ms => new Promise(r => setTimeout(r, ms));

/** An app with a voice that is not muted, and its panel. */
async function start(b, n, part, { width = 1300, height = 900, section = 'read', settings, password, files = {} } = {}) {
  const folder = fs.mkdtempSync(path.join(os.tmpdir(), 'panel-')), U = 'http://127.0.0.1:' + (FIRST + n);
  for (const [name, content] of Object.entries(files)) {
    fs.mkdirSync(path.join(folder, 'cenzontle-live'), { recursive: true });
    fs.writeFileSync(path.join(folder, 'cenzontle-live', name), content);
  }
  apps.push(spawn(EXE, ['--port', String(FIRST + n), '--no-voice', ...password ? ['--password', password] : []], { stdio: 'ignore', env: { ...process.env, XDG_CONFIG_HOME: folder, APPDATA: folder } }));
  for (let i = 0; !await fetch(U + '/config').then(r => r.ok || !!password, () => false); i++) {
    if (i > 60) throw new Error('the app does not answer');
    await pause(250);
  }
  if (password) return { U, ok: (what, right, more = '') => { assert(right, `${part}: ${what} ${more}`); console.log(`ok: ${part}: ${what}`); } };
  const send = (where, d = {}) => fetch(U + where, { method: 'POST', headers: { 'X-Panel': '1' }, body: JSON.stringify(d) }).then(r => r.json());
  const config = () => fetch(U + '/config').then(r => r.json()).then(d => d.config), state = () => send('/block', { word: 'nothing-to-see', remove: true });
  // Without a voice it starts muted, and that is one of the things to look at.
  await send('/mute');
  await send('/config', { username: 'ana', ...settings });
  const ok = (what, right, more = '') => { assert(right, `${part}: ${what} ${more}`); console.log(`ok: ${part}: ${what}`); };
  const open = async (address, options) => {
    const context = await b.newContext({ locale: 'en-US', viewport: { width, height }, ...options }), p = await context.newPage();
    p.on('pageerror', e => errors.push(`${part}: ${e.message}`));
    p.on('dialog', d => d.accept());
    p.setDefaultTimeout(6000);
    p.setDefaultNavigationTimeout(30000); // they all open at the same time
    await p.goto(U + address);
    await p.waitForFunction(() => config?.language);
    return p;
  };
  /** Until it is saved, or until what is seen is so. */
  const until = async (what, condition) => {
    let last;
    for (let i = 0; i < 100; i++, await pause(50)) if (last = await condition()) return ok(what, true);
    ok(what, false, JSON.stringify(last));
  };
  const saved = (what, condition) => until(what, async () => condition(await config()));
  const p = await open('/#' + section);
  await p.evaluate(() => document.querySelector('#first-steps:not([hidden]) #start-close')?.click());
  await p.waitForFunction(() => panel);
  const notice = async () => await p.locator('#notice').isVisible() ? (await p.locator('#notice span').textContent()) : '';
  const focused = (page = p) => page.evaluate(() => { const e = document.activeElement; return e.id || e.name || e.getAttribute('aria-label') || e.tagName; });
  const go = async where => { await p.click(`nav a[href="#${where}"]`); await pause(100); };
  /** What a screen reader calls it. */
  const named = (page, role, name) => page.getByRole(role, { name, exact: true });
  return { p, U, folder: path.join(folder, 'cenzontle-live'), send, config, state, ok, open, until, saved, notice, focused, go, named };
}

const PARTS = {
  async header(b, n) {
    const { p, ok, send, until, named, notice, focused, go } = await start(b, n, 'header', { width: 1240, height: 700 });
    for (const width of [1366, 1240, 1100, 800]) {
      await p.setViewportSize({ width, height: 700 });
      for (const name of ['Pause', 'Mute', 'Skip message', 'Clear queue']) ok(`${width} px: “${name}” has its name`, await named(p, 'button', name).count() === 1);
      ok(`${width} px: nothing sticks out sideways`, await p.evaluate(() => document.documentElement.scrollWidth <= innerWidth));
    }
    ok('what each one does is explained', await p.getAttribute('[data-command=pause]', 'title') === 'Pause: messages wait' && await p.getAttribute('[data-command=mute]', 'title') === 'Mute: messages are dropped');
    await send('/pause');
    const place = () => p.locator('header .right').boundingBox();
    const before = await place();
    for (const text of ['one', 'two', 'three']) await send('/say', { text });
    await until('how many wait is on the button that clears them', async () => await p.locator('[data-command=clear] b').textContent() === '3');
    ok('and no button moves for it', JSON.stringify(await place()) === JSON.stringify(before));
    ok('it is part of its name', await named(p, 'button', 'Clear queue 3').count() === 1);
    await p.click('[data-command=clear]');
    await until('without any there is no number', async () => !await p.locator('[data-command=clear] b').isVisible());
    // Each state has a shape of its own: without its colours they are still different.
    const shapes = await p.evaluate(() => {
      const e = document.querySelector('#state'), was = e.dataset.phase, out = {};
      for (const phase of ['live', 'connecting', 'waiting', 'down', '']) {
        e.dataset.phase = phase;
        const s = getComputedStyle(e, '::before');
        out[phase] = [s.height, s.borderLeftWidth, s.borderRightWidth].join();
      }
      e.dataset.phase = was;
      return out;
    });
    ok('each state of the connection has a shape of its own', new Set([shapes.live, shapes.connecting, shapes.waiting, shapes.down]).size === 4, JSON.stringify(shapes));
    ok('the account says its platform, its name and how it is', /^TikTok, ana: ./.test(await p.locator('#chosen-accounts a').getAttribute('aria-label')));

    // Escape closes the notice, and the keyboard goes back to where it was.
    await p.setViewportSize({ width: 1300, height: 900 });
    await go('phrases');
    await p.fill('[name="phrases.follow"]', 'Hi {nick}');
    await p.locator('[name="phrases.follow"]').blur();
    await p.click('#restore-phrases');
    await p.waitForFunction(() => document.activeElement.id === 'notice-button');
    ok('what was restored can be undone from the keyboard', await notice() === 'Phrases restored.');
    await p.keyboard.press('Escape');
    ok('Escape closes the notice', await notice() === '');
    ok('and gives the keyboard back', await focused() === 'restore-phrases', await focused());

    // With very little height, what always stays in its place would leave no room to read.
    await p.setViewportSize({ width: 900, height: 380 });
    ok('in a very low window the header moves away', await p.evaluate(() => { scrollTo(0, 600); return document.querySelector('header').getBoundingClientRect().bottom <= 0 && scrollY > 300; }));
    ok('and the menu goes up to the edge', await p.evaluate(() => Math.abs(document.querySelector('nav').getBoundingClientRect().top) < 1));
  },

  async chat(b, n) {
    const { p, ok, send, until, open, focused } = await start(b, n, 'chat', { height: 700 });
    ok('the empty chat says what it is for', /block it or skip it/.test(await p.locator('#feed').evaluate(e => getComputedStyle(e, '::before').content)));
    ok('and how the keyboard moves in it', /Arrow keys/.test(await p.getAttribute('#feed', 'aria-description')));
    await p.evaluate(() => { window.first = document.querySelector('#stats dd'); });
    for (let i = 0; i < 40; i++) await send('/simulate', { kind: 'chat', who: 'Beto', message: 'message ' + i });
    await until('the chat goes on by itself', () => p.evaluate(() => atLatest && document.querySelector('#feed').textContent.includes('message 39')));
    ok('without anything to go to', !await p.locator('#at-end').isVisible());
    ok('each message takes up only what its text needs', await p.evaluate(() => [...document.querySelectorAll('#feed > .chat')].every(e => e.offsetHeight < 60)));
    ok('the figures are drawn only once', await p.evaluate(() => window.first.isConnected && document.querySelectorAll('#stats dd').length === 5));
    await p.evaluate(() => { document.querySelector('#feed').scrollTop = 0; });
    await p.waitForFunction(() => !atLatest);
    ok('reading what was said before does not announce anything', !await p.locator('#at-end').isVisible());
    await send('/simulate', { kind: 'chat', who: 'Beto', message: 'a new one' });
    await p.locator('#at-end').waitFor();
    ok('until something new arrives', await p.evaluate(() => document.querySelector('#feed').scrollTop < 5));
    await p.click('#at-end');
    await until('and it leads there', () => p.evaluate(() => atLatest && document.querySelector('#at-end').hidden));
    ok('with the keyboard in the chat', await focused() === 'feed');

    // Whoever missed a message can hear it again.
    await p.locator('#feed > div', { hasText: 'a new one' }).click();
    const asked = p.waitForRequest('**/say');
    await p.getByRole('button', { name: 'Read again' }).click();
    const said = (await asked).postDataJSON();
    ok('a message can be read again, with who wrote it', said.text === 'Beto: a new one', JSON.stringify(said));
    ok('and its menu closes', !await p.locator('#person').isVisible());

    // In a narrow window “Live now” has only the chat.
    await p.setViewportSize({ width: 900, height: 700 });
    await p.click('nav a[href="#now"]');
    await until('in “Live now” the keyboard goes to the chat', async () => await focused() === 'feed');
    await p.evaluate(() => document.querySelector('.skip').click());
    ok('and so does the link to the content', await focused() === 'feed');

    const phone = await open('/mobile', { viewport: { width: 390, height: 800 }, hasTouch: true, isMobile: true });
    ok('on the phone, the same', /block it or skip it/.test(await phone.getAttribute('#feed', 'data-empty')) && await phone.locator('#stats dd').count() === 5);
  },

  async voice(b, n) {
    const { p, ok, send, until, notice, open, go, state } = await start(b, n, 'voice', { section: 'voice' });
    const waiting = async () => (await state()).pending;
    await send('/pause');
    await p.click('#try-it');
    await until('with the voice paused, it says why nothing is heard', async () => await notice() === 'The voice is paused.');
    ok('and what was asked waits', await waiting() === 1);
    await send('/pause');
    await send('/clear');
    await p.waitForFunction(() => !panel.paused);
    await send('/mute');
    await p.waitForFunction(() => panel.muted);
    await p.click('#try-it');
    await until('with the voice muted, too', async () => await notice() === 'The voice is muted.');
    const again = p.waitForRequest('**/say');
    await p.click('#notice-button');
    ok('ending it asks for the same again', (await again).postDataJSON().text === await p.inputValue('#test'));
    ok('it is no longer muted', !(await state()).muted && await notice() === '');
    // Somebody else ended it while the notice was there: the command only turns it around.
    await send('/mute');
    await p.waitForFunction(() => panel.muted);
    await p.click('#try-it');
    await until('muted once more', async () => await notice() === 'The voice is muted.');
    await send('/mute');
    await p.waitForFunction(() => !panel.muted);
    await Promise.all([p.waitForResponse('**/say'), p.click('#notice-button')]);
    ok('if somebody else already did it, it is not muted again', !(await state()).muted);

    await send('/mute');
    await p.waitForFunction(() => panel.muted);
    await p.locator('aside summary').click();
    await p.locator('#simulate button', { hasText: 'Gift' }).click();
    await until('testing without going live says it as well', async () => await notice() === 'The voice is muted.');
    await p.keyboard.press('Escape');
    await go('read');
    await p.uncheck('[name=read_gifts]');
    await p.locator('#simulate button', { hasText: 'Gift' }).click();
    await until('but what is off is the first thing to know', async () => /unticked/.test(await notice()));

    const phone = await open('/mobile#voice', { viewport: { width: 390, height: 800 }, hasTouch: true, isMobile: true });
    await phone.waitForFunction(() => panel?.muted);
    await phone.fill('#say input', 'hello');
    await phone.click('#say button');
    await phone.locator('#notice', { hasText: 'The voice is muted.' }).waitFor();
    await phone.click('#notice-button');
    await until('and on the phone', async () => !(await state()).muted);
  },

  async read(b, n) {
    const { p, ok, saved, notice, until, open, named, go, focused } = await start(b, n, 'read');
    for (const name of ['Read aloud', 'Who to read', 'Limits', 'Blocked words']) ok(`“${name}” names what it has inside`, await named(p.locator('[data-page=read]'), 'group', name).count() === 1);
    ok('so two “Followers” can be told apart', await named(named(p, 'group', 'Who to read'), 'checkbox', 'Followers').count() + await named(named(p, 'group', 'Read aloud'), 'checkbox', 'Followers').count() >= 1);
    const nobody = p.locator('#nobody-heard');
    ok('there is nothing to say while somebody is heard', await nobody.textContent() === '');
    await p.uncheck('[name="audience.everyone"]');
    for (const c of await p.locator('[name^="audience."]:checked').all()) await c.uncheck();
    ok('without anybody ticked, it says so', await nobody.textContent() === "Nobody's chat is read: tick at least one.");
    await p.uncheck('[name=read_chat]');
    ok('whoever turned the chat off already knows', await nobody.textContent() === '');
    await p.check('[name=read_chat]');
    await p.check('[name="audience.moderators"]');
    ok('and with one it goes away', await nobody.textContent() === '');
    await saved('which is what is kept', c => c.read_chat && c.audience.moderators && !c.audience.everyone);

    // A blocked word is also looked for inside others.
    const words = p.locator('[data-list=blocked_words]'), field = words.locator('input'), chips = () => words.locator('li').allTextContents();
    await field.fill('spoiler, a, 猫');
    await field.press('Enter');
    await until('a single letter is warned about', async () => await notice() === '“a” is inside many words: it will block too much.');
    await saved('but whoever uses it decides', c => ['spoiler', 'a', '猫'].every(w => c.blocked_words.includes(w)));
    await p.click('#notice-button');
    await saved('undoing takes only that one away', c => c.blocked_words.join() === 'spoiler,猫');
    ok('and the keyboard stays in its field', (await focused()).startsWith('Add'), await focused());
    ok('the list shows the same', (await chips()).join() === 'spoiler,猫');
    await field.fill('fin');
    await field.press('Enter');
    await saved('three letters are a word', c => c.blocked_words.includes('fin'));
    ok('with nothing to warn about', !/inside many/.test(await notice()));

    await go('songs');
    await p.check('[name="songs.enabled"]');
    for (const c of await p.locator('[name^="songs.who."]:checked').all()) await c.uncheck();
    ok('songs that nobody can ask for are explained', await p.locator('#nobody-asks').textContent() === 'Nobody can request: tick at least one.');
    await p.check('[name="songs.who.everyone"]');
    ok('and with everyone it goes away', await p.locator('#nobody-asks').textContent() === '');

    const phone = await open('/mobile#voice', { viewport: { width: 390, height: 800 }, hasTouch: true, isMobile: true });
    ok('on the phone its groups have a name', await named(phone, 'group', 'Who to read').count() === 1 && await named(phone, 'group', 'What is read aloud').count() === 1);
    await phone.uncheck('[name="audience.moderators"]');
    ok('and it says that nobody is heard', await phone.locator('#nobody-heard').textContent() === "Nobody's chat is read: tick at least one.");
  },

  async platforms(b, n) {
    const { p, ok, send, config, open, until, go } = await start(b, n, 'platforms', { section: 'read' });
    const seen = page => page.locator('#stats dt:visible').allTextContents(), notes = p.locator('[data-page=read] [data-elsewhere]'), all = 'Watching,Diamonds,Likes,Followers,Messages';
    ok('with TikTok alone there is nothing to explain', !await notes.first().isVisible() && (await seen(p)).join() === all);
    const phone = await open('/mobile', { viewport: { width: 390, height: 800 } });
    const { platforms } = await config(), use = (tiktok, twitch) => send('/config', { platforms: { ...platforms, tiktok: { ...platforms.tiktok, on: tiktok }, twitch: { ...platforms.twitch, on: twitch, channel: 'ana_tv' } } });
    await use(true, true);
    await until('with another one, it says what is only for TikTok', async () => (await notes.allInnerTexts()).join('|') === 'Only chat arrives from Twitch, YouTube and Kick.|For TikTok. The others have their own choice: My accounts');
    ok('and the figures are still those of TikTok', (await seen(p)).join() === all);
    await use(false, true);
    for (const [page, where] of [[p, 'the panel'], [phone, 'the phone']]) await until(`${where}: without TikTok, only the messages are counted`, async () => (await seen(page)).join() === 'Messages');
    await notes.nth(1).locator('a').click();
    await until('the note leads to where it is chosen', () => p.evaluate(() => { const r = document.querySelector('#accounts').getBoundingClientRect(); return r.top >= 0 && r.top < innerHeight; }));
    await use(true, false);
    await until('and with TikTok again, everything is', async () => (await seen(phone)).join() === all && (await seen(p)).join() === all);
  },

  async download(b, n) {
    const { p, ok, send, until, focused, notice } = await start(b, n, 'download', { section: 'voice', height: 700 });
    // Nothing is downloaded here: what the app would say is written in its answers.
    const asked = [];
    let current = null;
    await p.route(/\/panel\?/, async r => {
      await pause(100);
      // Without the version it answers at once. The page may have cut it short.
      const a = await r.fetch({ url: r.request().url().replace(/v=\d+&/, '') }).catch(() => {});
      if (a) await r.fulfill({ response: a, json: { ...await a.json(), download: current } }).catch(() => {});
    });
    await p.route('**/voice-download*', async r => {
      const { voice } = r.request().postDataJSON() ?? {};
      asked.push(voice ? 'download ' + voice : 'cancel');
      current = voice ? { voice, received: 0, total: 64e6, preparing: false } : null;
      await r.fulfill({ json: await send('/block', { word: 'nothing-to-see', remove: true }) });
    });
    const goes = more => { current = { ...current, ...more }; };
    await p.selectOption('#cat-language', 'es-419');
    const all = p.locator('#catalog [data-download]'), bar = p.locator('#download'), text = p.locator('#download-text');
    ok('each voice says how much it is', (await all.allTextContents()).every(x => /^Download · \d+ MB$/.test(x)) && await all.count() > 4);
    ok('also by its name', /^Download · \d+ MB: claude \(Mexico, high quality\)$/.test(await p.locator('#catalog [aria-label*="claude (Mexico, high"]').first().getAttribute('aria-label')));
    const last = all.last(), name = (await last.getAttribute('aria-label')).split(': ')[1];
    await last.click();
    await until('its bar says which one, as the list does', async () => await text.textContent() === `Downloading ${name}: 0 / 64 MB`);
    const seen = () => bar.evaluate(e => { const r = e.getBoundingClientRect(), head = document.querySelector('header').getBoundingClientRect().bottom; return r.top >= head && r.bottom <= innerHeight; });
    await last.evaluate(e => e.scrollIntoView({ block: 'end' }));
    ok('it is seen from any place of the list', await seen());
    ok('another one cannot be downloaded meanwhile', await all.evaluateAll(l => l.every(x => x.disabled)));
    ok('but everything else still works', await p.locator('#catalog button:not([data-download])').evaluateAll(l => l.length > 0 && l.every(x => !x.disabled)));
    goes({ received: 31.7e6 });
    await until('it goes on', async () => await text.textContent() === `Downloading ${name}: 32 / 64 MB` && Math.abs(await p.locator('#download-bar').evaluate(e => e.value) - 0.495) < 0.01);
    goes({ received: 65e6 });
    await until('without going past its end', async () => await text.textContent() === `Downloading ${name}: 64 / 64 MB`);
    goes({ preparing: true });
    await until('and it says what it is doing at the end', async () => await text.textContent() === `Preparing ${name}`);
    await p.click('#download-cancel');
    await until('it can be cancelled', async () => !await bar.isVisible());
    ok('nothing is said as if it had failed', await notice() === 'Download cancelled.' && !await p.locator('#notice.error').count());
    ok('and the keyboard stays there', await p.evaluate(() => document.activeElement === document.querySelector('#download-voices h3')), await focused());
    ok('another one can already be chosen', await all.evaluateAll(l => l.every(x => !x.disabled)) && asked.join().endsWith(',cancel') && asked.length === 2, asked.join());
    await p.unroute('**/voice-download*');
    ok('the app understands it, even without anything to cancel', 'config' in await send('/voice-download-cancel'));
    for (const width of [1000, 390]) {
      await p.setViewportSize({ width, height: 700 });
      current = { voice: 'es_MX-claude-high', received: 1e6, total: 74e6, preparing: false };
      await bar.waitFor();
      await all.last().evaluate(e => e.scrollIntoView({ block: 'center' }));
      ok(`${width} px: it is seen, and nothing sticks out`, await seen() && await p.evaluate(() => document.documentElement.scrollWidth <= innerWidth && document.querySelector('main').scrollWidth <= document.querySelector('main').clientWidth));
    }
  },

  async phrases(b, n) {
    const { p, ok, saved, notice, until, focused, go } = await start(b, n, 'phrases', { section: 'phrases', settings: { language: 'es', read_follows: false, read_joins: false } });
    const view = key => p.locator('#view-' + key);
    ok('a phrase that is read says how', (await view('gift').textContent()).startsWith("You'll hear: “"), await view('gift').textContent());
    ok('one that is off does not promise it', /^“.*It is not read: it is off in What is read aloud$/.test(await view('follow').textContent()), await view('follow').textContent());
    ok('neither do the joins', /It is not read/.test(await view('join').textContent()));
    await view('follow').getByRole('link').click();
    await p.waitForFunction(() => location.hash === '#read');
    await p.check('[name=read_follows]');
    await go('phrases');
    ok('it leads to where it is turned on', (await view('follow').textContent()).startsWith("You'll hear: “"));

    // How a word sounds.
    const row = i => p.locator('#pronunciation tbody tr').nth(i), cell = (i, k) => row(i).locator('input').nth(k);
    await cell(0, 0).fill('gg');
    await cell(0, 0).press('Enter');
    ok('what is missing gets the keyboard', await cell(0, 1).evaluate(e => e === document.activeElement));
    await cell(0, 1).fill('good game');
    await cell(0, 1).press('Enter');
    await saved('a word with how it sounds', c => c.pronunciation.join() === 'gg=good game');
    await cell(0, 1).fill('');
    await cell(0, 1).blur();
    await saved('emptying it takes it away', c => !c.pronunciation.length);
    await until('and says so', async () => await notice() === 'Removed: gg');
    await p.click('#notice-button');
    await saved('it can be undone', c => c.pronunciation.join() === 'gg=good game');

    // The name of a gift goes back to the one of the app.
    await go('gifts');
    await p.fill('#gift-search', 'Rose');
    const gift = p.locator('#gifts-table tr', { has: p.locator('th', { hasText: /^Rose/ }) }).first(), one = gift.locator('input').first(), usual = await one.inputValue();
    await one.fill('a red rose');
    await one.blur();
    await saved('a name of your own', c => c.gifts.some(g => g.original === 'Rose' && g.one === 'a red rose'));
    await gift.getByRole('button', { name: 'Restore: Rose' }).click();
    await saved('restoring it', c => !c.gifts.length);
    await until('says what was restored', async () => await notice() === 'Restored: Rose');
    ok('and the keyboard can undo it', await focused() === 'notice-button' && await one.inputValue() === usual);
    await p.click('#notice-button');
    await saved('it comes back', c => c.gifts.some(g => g.original === 'Rose' && g.one === 'a red rose'));
    ok('also in the table', await one.inputValue() === 'a red rose');
  },

  async reminders(b, n) {
    const { p, ok, saved, until } = await start(b, n, 'reminders', { section: 'read' });
    await p.evaluate(() => { location.hash = document.querySelector('#new-reminder').closest('[data-page]').dataset.page; });
    await p.click('#new-reminder');
    const row = p.locator('#reminders > div').first(), button = name => row.getByRole('button', { name, exact: true });
    ok('without a message there is nothing to listen to', !await row.getByRole('button', { name: /^Listen/ }).count());
    await row.locator('input').first().fill('Follow me!');
    await row.locator('input').first().blur();
    ok('its buttons are named after it', await button('Listen: Follow me!').isVisible() && await button('Delete: Follow me!').isVisible());
    const asked = p.waitForRequest('**/say');
    await button('Listen: Follow me!').click();
    ok('it can be heard', (await asked).postDataJSON().text === 'Follow me!');
    await saved('it is kept', c => c.reminders[0]?.text === 'Follow me!');
    const waits = row.getByLabel('Only if someone wrote since the last time');
    ok('it is said whether anyone writes or not', !await waits.isChecked());
    await waits.check();
    await saved('unless it has to wait for someone', c => c.reminders[0].if_chat === true && c.reminders[0].minutes === 15);
    await row.getByLabel('Read', { exact: true }).uncheck();
    ok('shown only, it is still of use', await row.locator('[role=status]').textContent() === '');
    await row.getByLabel('Show', { exact: true }).uncheck();
    ok('without either, it says that it does nothing', await row.locator('[role=status]').textContent() === 'It does nothing: tick Read or Show.');
    await row.getByLabel('Read', { exact: true }).check();
    await until('until one is ticked', async () => await row.locator('[role=status]').textContent() === '');
  },

  async colors(b, n) {
    const { p, ok, saved, until, U } = await start(b, n, 'colors', { section: 'overlays' });
    await p.waitForFunction(() => stage);
    const general = p.locator('#looks ~ [data-seen]'), put = (name, value) => p.locator(`[name="${name}"]`).evaluate((e, v) => { e.value = v; e.dispatchEvent(new Event('input', { bubbles: true })); e.dispatchEvent(new Event('change', { bubbles: true })); }, value);
    for (const look of await p.locator('#looks button').evaluateAll(all => all.map(b => b.dataset.look))) {
      await p.click(`#looks [data-look="${look}"]`);
      ok(`the look “${look || 'classic'}” is seen well`, await general.textContent() === '', await general.textContent());
    }
    await p.click('#looks [data-look=""]');
    await put('style.text_color', '#303030');
    ok('dark letters on black are warned about', await general.textContent() === 'Text: hard to see. Choose a lighter color.', await general.textContent());
    await saved('but they are kept if that is what is wanted', c => c.style.text_color === '#303030');
    await p.click('#looks [data-look=paper]');
    await put('style.nick_color', '#ffffff');
    ok('on a light paper it is the other way round', await general.textContent() === 'Names: hard to see. Choose a darker color.', await general.textContent());
    await p.click('#looks [data-look=""]');
    // The colors of a single overlay.
    await p.selectOption('#add-layer', 'timer');
    await p.locator('#chosen [name="style.overlays.timer.own_colors"]').waitFor({ state: 'attached' });
    const own = p.locator('#chosen [data-seen]'), box = p.locator('[name="style.overlays.timer.own_colors"]');
    ok('an overlay with the general ones has nothing to say', await own.textContent() === '');
    await box.evaluate(e => { for (let d = e.closest('details'); d; d = d.parentElement.closest('details')) d.open = true; });
    await box.check();
    await put('style.overlays.timer.text_color', '#202020');
    await until('its own are looked at too', async () => await own.textContent() === 'Text: hard to see. Choose a lighter color.');

    // The avatar is seen while it is chosen.
    await p.click('nav a[href="#vtuber"]');
    const faces = () => p.locator('[data-face]').evaluateAll(all => all.map(e => [e.getAttribute('src').slice(0, 14), e.naturalWidth > 0]));
    await until('the included mascot shows its two mouths', async () => JSON.stringify(await faces()) === JSON.stringify([['data:image/svg+', true], ['data:image/svg+', true]].map(([a, b]) => [a.slice(0, 14), b])));
    ok('and they are different', await p.evaluate(() => new Set([...document.querySelectorAll('[data-face]')].map(e => e.src)).size === 2));
    const png = Buffer.from('iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAYAAAAfFcSJAAAADUlEQVR42mP8z8BQDwAEhQGAhKmMIQAAAABJRU5ErkJggg==', 'base64');
    await fetch(U + '/file?name=mine.png', { method: 'POST', headers: { 'X-Panel': '1' }, body: png });
    await p.reload();
    await p.waitForFunction(() => panel && config?.language);
    await p.selectOption('[name=avatar_closed]', 'a-mine.png');
    await until('a picture of your own takes its place', async () => (await p.locator('[data-face]').evaluateAll(all => all.every(e => e.getAttribute('src') === '/files/a-mine.png'))));
    const [view] = await Promise.all([p.context().waitForEvent('page'), p.click('#see-avatar')]);
    ok('and it can be seen moving', /m=avatar/.test(view.url()));
  },

  async songs(b, n) {
    const { p, U, ok, send, config, until, saved, notice, go, named } = await start(b, n, 'songs', { section: 'songs', settings: { songs: { enabled: true } } });
    let tabs = 0;
    p.context().on('page', () => tabs++);
    await p.click('#spotify-login');
    await until('without a Client ID it says so', async () => await notice() === "Paste your Spotify app's Client ID first.");
    ok('and the keyboard goes to its field', await p.evaluate(() => document.activeElement.name) === 'songs.spotify');
    await p.fill('[name="songs.spotify"]', '0123456789abcdef0123456789abcdef');
    await p.click('#spotify-login');
    await until('neither does it go on without the terms', async () => await notice() === 'Accept the terms of use first.' && await p.evaluate(() => document.activeElement.name) === 'songs.spotify_terms');
    ok('no tab was opened for nothing', tabs === 0);
    await p.check('[name="songs.spotify_terms"]');
    await p.click('#spotify-login');
    await until('with both, Spotify opens', async () => tabs === 1);

    // Which one goes next.
    await send('/config', { songs: { ...(await config()).songs, spotify: '' } });
    for (const text of ['One', 'Two', 'Three', 'Four']) await send('/song-request', { text });
    const row = name => p.locator('#songs-list li', { hasText: name }), list = () => p.locator('#songs-list li b').allTextContents(), first = name => named(p, 'button', 'Play next: ' + name);
    await until('the first one is what is being sung', async () => (await list()).join() === 'Two,Three,Four' && await p.locator('.current b').textContent() === 'One');
    ok('the one that goes next has nothing to go before', !await first('Two').count() && await first('Three').count() === 1 && await first('Four').count() === 1);
    await first('Four').focus();
    await p.keyboard.press('Enter');
    await until('any other can go next', async () => (await list()).join() === 'Four,Two,Three');
    ok('and the keyboard stays with that song, and not on a button that removes another', await p.evaluate(() => document.activeElement.matches('li') && document.activeElement.textContent.includes('Four')));
    const seen = await p.context().newPage();
    await seen.goto(U + '/overlay?m=song');
    await until('on screen there is only the one being sung', async () => (await seen.locator('#song').innerText()).trim() === 'One');
    await send('/config', { style: { ...(await config()).style, overlays: { song: { next: true } } } });
    await until('unless it is asked for: then, the next ones as well', async () => (await seen.locator('#song').innerText()).split(/\n+/).join() === 'One,Up next,1. Four,2. Two,3. Three');
    await send('/song-next');
    await until('and they go up one by one', async () => (await seen.locator('#song').innerText()).split(/\n+/).join() === 'Four,Up next,1. Two,2. Three');

    // The same command twice: only one would ever work.
    const field = name => p.locator(`[name="${name}"]`), says = where => p.locator(where).textContent(), wrong = name => field(name).getAttribute('aria-invalid');
    const { command, remove_command } = (await config()).songs;
    await field('songs.remove_command').fill(command.toUpperCase());
    ok('two equal commands are said while they are typed', await says('#songs-commands') === `“${command}” is in two commands: only one would work.` && await wrong('songs.command') === 'true' && await wrong('songs.remove_command') === 'true');
    await field('songs.remove_command').blur();
    await until('and they are not saved', async () => await notice() === 'Check the highlighted fields.' && (await config()).songs.remove_command === remove_command);
    await field('songs.remove_command').fill('!cancel');
    await field('songs.remove_command').blur();
    await saved('once they are different, they are', c => c.songs.remove_command === '!cancel');
    ok('and there is nothing to say', await says('#songs-commands') === '' && await wrong('songs.command') === 'false' && await notice() === '');
    await send('/config', { points: { ...(await config()).points, command: '!cancel' } });
    await pause(300);
    ok('one of the points that is off does not matter', await says('#songs-commands') === '');
    await send('/config', { points: { ...(await config()).points, enabled: true } });
    await until('with the points on, it does', async () => /^“!cancel” is in two/.test(await says('#songs-commands')));
    await p.uncheck('[name="songs.approve"]');
    await p.check('[name="songs.approve"]');
    await saved('but it does not stop anything else', c => c.songs.approve === true);
    await send('/config', { rules: [{ when: 'chat', filter: '!cancel', phrase: 'Hi' }, { when: 'chat', filter: '!hi', phrase: 'Hi' }] });
    await go('alerts');
    await until('nor would a rule with that command ever work, and its line says so', async () =>
      (await p.locator('#rules [data-rule] > summary').allTextContents()).join('|') === 'Chat message · !cancel · Not used: the app already has that command · Phrase|Chat message · !hi · Phrase');
  },

  /** Which one is in use, whether it has changes, and a way back from everything. */
  async profiles(b, n) {
    const { p, U, ok, send, config, open, until, saved, notice, focused, named } = await start(b, n, 'profiles', { section: 'settings' });
    const row = name => p.locator('#profiles li', { hasText: name }), note = async name => await row(name).locator('.note').count() ? row(name).locator('.note').textContent() : '';
    const offers = async name => (await row(name).locator('button').evaluateAll(all => all.map(e => e.getAttribute('aria-label').split(':')[0]))).join(), press = (what, name) => named(p, 'button', `${what}: ${name}`).click();
    const kept = name => fetch(`${U}/profiles?name=${name}`).then(r => r.json()), undo = () => p.click('#notice-button');
    const keep = async name => { await p.fill('#profile-name', name); await p.press('#profile-name', 'Enter'); };
    const volume = async to => { await p.evaluate(v => { const e = document.querySelector('[name=volume]'); e.value = v; e.dispatchEvent(new Event('change', { bubbles: true })); }, to); await until(`volume ${to}`, async () => (await config()).volume === to); };
    await keep('Singing');
    await until('the one just saved is the one in use', async () => await note('Singing') === 'In use' && await offers('Singing') === 'Delete');
    await volume(60);
    await until('after a change it says so', async () => await note('Singing') === 'In use, with changes' && await offers('Singing') === 'Discard changes,Save here,Delete');
    await press('Save here', 'Singing');
    await until('the changes can be saved in it', async () => await notice() === 'Saved in Singing' && (await kept('Singing')).volume === 60 && await note('Singing') === 'In use');
    ok('with a way back at hand', await focused() === 'notice-button');
    await send('/config', { volume: 59 });
    await until('it also knows of a change made elsewhere', async () => await note('Singing') === 'In use, with changes');
    await send('/config', { volume: 60 });
    await until('and of its way back', async () => await note('Singing') === 'In use');
    await undo();
    await until('and it goes back to how it was saved', async () => (await kept('Singing')).volume === 100 && await note('Singing') === 'In use, with changes');
    ok('without touching what there is now, and with the keyboard in its place', (await config()).volume === 60 && await notice() === '' && await focused() !== 'BODY', await focused());
    await press('Discard changes', 'Singing');
    await saved('or they can be discarded', c => c.volume === 100);
    await until('and that too can be undone', async () => await notice() === 'Profile: Singing' && await note('Singing') === 'In use');
    await undo();
    await saved('as it was', c => c.volume === 60);

    await keep('Playing');
    await until('only one of them is in use', async () => await note('Playing') === 'In use' && await note('Singing') === '' && await offers('Singing') === 'Use,Delete');
    await press('Use', 'Singing');
    await saved('changing to another', c => c.volume === 100 && c.profile === 'Singing');
    await undo();
    await saved('and back', c => c.volume === 60 && c.profile === 'Playing');
    await until('the list follows', async () => await note('Playing') === 'In use' && await note('Singing') === '');
    await press('Delete', 'Singing');
    await until('deleting one does not ask: it can be undone', async () => await notice() === 'Removed: Singing' && await row('Singing').count() === 0);
    await undo();
    await until('and it is the same one again', async () => await row('Singing').count() === 1 && (await kept('Singing')).volume === 100 && await note('Playing') === 'In use');
    await keep('Singing');
    await until('with the name of one that exists, it is saved on top of it', async () => await notice() === 'Saved in Singing' && (await kept('Singing')).volume === 60 && await note('Singing') === 'In use' && await note('Playing') === '');
    await undo();
    await until('and that can be undone as well', async () => (await kept('Singing')).volume === 100 && await note('Playing') === 'In use');

    // On the phone, in the middle of the live.
    const phone = await open('/mobile#more', { viewport: { width: 390, height: 800 }, hasTouch: true, isMobile: true }), list = phone.locator('#profiles select');
    await until('the phone says which one is in use', async () => await list.isVisible() && await list.inputValue() === 'Playing');
    await send('/config', { volume: 59 });
    await until('and whether it has changes', async () => await phone.locator('#profiles .note').textContent() === 'In use, with changes');
    await send('/config', { volume: 60 });
    await list.selectOption('Singing');
    await saved('and changes to another', c => c.volume === 100 && c.profile === 'Singing');
    await until('with its way back', async () => await phone.locator('#notice').isVisible() && /Profile: Singing/.test(await phone.locator('#notice').textContent()));
    await phone.click('#notice-button');
    await saved('there too', c => c.volume === 60 && c.profile === 'Playing');
    await until('and the list says the one of before', async () => await list.inputValue() === 'Playing');
    for (const name of ['Singing', 'Playing']) await send('/profile-delete', { name });
    await phone.reload();
    await phone.waitForFunction(() => config?.language);
    await pause(300);
    ok('without any it says nothing about them', !await list.isVisible());
  },

  /** Buttons of whoever streams: they are made in Alerts, and pressed under the chat, on the phone, with a shortcut or from another program. */
  async buttons(b, n) {
    const { p, U, ok, send, config, open, until, saved, notice, focused, go, named } = await start(b, n, 'buttons', { section: 'alerts' });
    const strip = page => page.locator('#my-buttons'), names = page => strip(page).locator('button').allTextContents(), box = i => p.locator(`#rules [data-rule="${i}"]`), key = (i, k) => box(i).locator(`[data-key=${k}]`);
    const list = () => p.locator('#rules [data-rule] > summary').allTextContents(), alerts = async () => (await fetch(U + '/state?m=alerts').then(r => r.json())).data.filter(Boolean);
    const write = async (i, k, text) => { await key(i, k).fill(text); await key(i, k).blur(); };
    ok('without any there is nothing new to see', !await strip(p).isVisible());
    await p.click('#new-button');
    await saved('one is added', c => c.rules.length === 1 && c.rules[0].when === 'button');
    ok('with the keyboard in its name', await p.evaluate(() => document.activeElement.dataset.key === 'filter') && await named(box(0), 'textbox', 'Name').count() === 1);
    ok('the list says that it has none', (await list())[0] === 'Button · Not used: it has no name · Nothing yet', (await list())[0]);
    ok('and it is not under the chat yet', !await strip(p).isVisible());
    await box(0).locator('.more summary').first().click();
    ok('only what makes sense in it is offered', await box(0).locator('[data-add=wait], [data-add=who], [data-add=cost], [data-add=label]').count() === 0 && await box(0).locator('[data-add=phrase]').count() === 1);
    await write(0, 'filter', '  Big   "clap" ');
    await saved('its name is kept as it was typed, without what would not fit in a command', c => c.rules[0].filter === 'Big clap');
    ok('it is under the chat', (await names(p)).join() === 'Big clap' && await key(0, 'filter').inputValue() === 'Big clap');
    await named(strip(p), 'button', 'Big clap').click();
    await until('one that does nothing says so', async () => await notice() === 'That button does nothing yet: choose what it does in Alerts.');
    await box(0).locator('[data-action=sound] select').first().selectOption(':applause');
    await saved('a sound', c => c.rules[0].sounds.files.join() === ':applause');
    await send('/pause');
    await named(strip(p), 'button', 'Big clap').click();
    await until('what is heard says that the voice is paused', async () => await notice() === 'The voice is paused.');
    ok('it is seen and heard that it was pressed', await strip(p).locator('.done').count() === 1 && await p.locator('#pressed').textContent() === 'Big clap ✓' && await p.locator('#pressed').getAttribute('role') === 'status');
    await until('and then it is as before', async () => await strip(p).locator('.done').count() === 0 && await p.locator('#pressed').textContent() === '');
    await send('/pause');

    // Two alike: the last one, as with the other rules.
    await box(0).locator('.more summary').first().click();
    await box(0).locator('[data-add=screen]').click();
    await saved('and an alert', c => c.rules[0].seconds > 0);
    await named(strip(p), 'button', 'Big clap').click();
    await until('without a phrase, the alert says its name', async () => (await alerts()).at(-1)?.text === 'Big clap');
    await named(box(0), 'button', 'Duplicate').click();
    await saved('a copy', c => c.rules.length === 2);
    ok('of two with the same name there is only one', (await names(p)).join() === 'Big clap' && /Not used: another one is the same/.test((await list())[0]));
    await write(1, 'filter', 'Sad trombone, because it did not work');
    await saved('with another name there are two', c => c.rules[1].filter.startsWith('Sad'));
    ok('and none is cut', (await names(p)).length === 2 && await strip(p).evaluate(e => [...e.children].every(b => b.scrollWidth <= b.clientWidth && b.scrollHeight <= b.clientHeight)));

    // Its shortcut goes by its name.
    await go('settings');
    await p.evaluate(() => { document.querySelector('#windows-hotkeys').hidden = false; }); // only shown on Windows
    await p.check('[name=hotkeys]');
    const keys = name => p.getByRole('textbox', { name, exact: true });
    await keys('Big clap').press('F9');
    await saved('it can have a shortcut', c => c.shortcuts['button Big clap'] === 'f9');
    ok('and the keyboard stays there', await keys('Big clap').evaluate(e => e === document.activeElement) && await keys('Big clap').inputValue() === 'F9');
    await keys('Skip message').press('F9');
    ok('that no other one can have', await p.textContent('#shortcuts-bad') === 'Already used by: Big clap', await p.textContent('#shortcuts-bad'));
    await go('alerts');
    if (!await box(0).evaluate(e => e.open)) await box(0).locator('summary').first().click();
    await write(0, 'filter', 'Applause');
    await saved('with another name, it keeps it', c => c.shortcuts['button Applause'] === 'f9' && !c.shortcuts['button Big clap']);
    ok('under the chat as well', (await names(p))[0] === 'Applause');
    const before = await config();
    await named(box(0), 'button', 'Delete').click();
    await saved('without it there is no shortcut', c => c.rules.length === 1 && !c.shortcuts['button Applause']);
    ok('nor button', (await names(p)).length === 1);
    await p.click('#notice-button');
    await saved('undoing it brings back both', c => JSON.stringify(c) === JSON.stringify(before));
    await until('also under the chat', async () => (await names(p)).length === 2);

    // From another program, as a Stream Deck does.
    if (!await box(0).evaluate(e => e.open)) await box(0).locator('summary').first().click();
    ok('it says how to press it from another program', await box(0).locator('.where code').textContent() === 'cenzontle-live --command "button Applause"', await box(0).locator('.where code').textContent());
    const seen = (await alerts()).length, run = command => new Promise(r => spawn(EXE, ['--command', command, '--port', new URL(U).port], { stdio: 'ignore' }).on('exit', r));
    ok('and it works', await run('button applause') === 0 && (await alerts()).length === seen + 1);
    ok('one that does not exist is an error', await run('button Nothing') !== 0);
    const press = (d, method = 'POST') => fetch(U + '/button', { method, headers: { 'X-Panel': '1' }, body: JSON.stringify(d) });
    ok('and it says why', (await press({ name: 'Nothing' })).status === 400 && /no button with that name/.test(await (await press({ name: 'Nothing' })).text()) && (await press({})).status === 400);

    // On the phone, in the middle of the live.
    for (const viewport of [{ width: 390, height: 800 }, { width: 320, height: 568 }, { width: 800, height: 360 }]) {
      const phone = await open('/mobile', { viewport, hasTouch: true, isMobile: true });
      await phone.waitForSelector('#my-buttons button');
      ok(`${viewport.width}×${viewport.height}: they fit, with room for a finger and for the chat`, await strip(phone).evaluate(e => [...e.children].every(b => {
        const r = b.getBoundingClientRect();
        return r.height >= 48 && r.width >= 48 && r.left >= 0 && r.right <= innerWidth && b.scrollWidth <= b.clientWidth;
      }) && document.querySelector('#feed').clientHeight >= 60 && document.documentElement.scrollWidth <= innerWidth));
      if (viewport.width !== 390) continue;
      const was = (await alerts()).length;
      await named(strip(phone), 'button', 'Applause').tap();
      await until('the phone presses them too', async () => (await alerts()).length === was + 1 && await strip(phone).locator('.done').count() === 1);
      await send('/config', { rules: (await config()).rules.map(r => ({ ...r, off: true })) });
      await until('one that is off is not there', async () => !await strip(phone).isVisible());
      await send('/config', { rules: before.rules });
      await until('and it comes back', async () => (await names(phone)).length === 2);
      // Someone with hundreds.
      const many = Array.from({ length: 300 }, (_, i) => ({ when: 'button', filter: i === 270 ? 'Canción triste' : 'Sound ' + (i + 1), sounds: { files: [':applause'] } }));
      ok('with a few there is no search', !await phone.locator('#button-search').isVisible() && !await p.locator('#button-search').isVisible());
      await send('/config', { rules: many });
      for (const [where, page] of [['the phone', phone], ['the panel', p]]) {
        await until(`${where} has the three hundred`, async () => (await names(page)).length === 300);
        ok('the chat keeps its room', await page.evaluate(() => document.querySelector('#feed').clientHeight >= 60 && document.querySelector('#my-buttons').clientHeight <= 220));
        const search = page.locator('#button-search');
        await search.fill('cancion');
        ok('the search leaves the one that was wanted, whatever its accents', await strip(page).locator('button:visible').allTextContents().then(l => l.join()) === 'Canción triste');
        await search.press('Enter');
        ok('and Enter goes to it', await page.evaluate(() => document.activeElement.textContent) === 'Canción triste');
        await search.fill('nothing like that');
        ok('without any, it says so', await strip(page).locator('button:visible').count() === 0 && await page.locator('#pressed').textContent() === 'Nothing found.' && await page.locator('#pressed').evaluate(e => e.clientHeight >= 10));
        await search.fill('');
      }
      await send('/config', { rules: before.rules });
      await until('with a few again, the search is gone', async () => (await names(phone)).length === 2 && !await phone.locator('#button-search').isVisible());
    }
  },

  /** A file that a power cut left in half: nothing else is lost, and it says so where it can be read. */
  async damaged(b, n) {
    const { p, U, ok, folder, send, until } = await start(b, n, 'damaged', { section: 'settings', files: { 'points.json': '[[7,"Ana",500', 'profiles.json': '{"Singing":' }, settings: { points: { enabled: true, per_message: 1 } } });
    const says = text => async () => (await p.locator('#feed .failure').allTextContents()).some(x => x.includes(text)), left = name => fs.readFileSync(path.join(folder, name + '.damaged'), 'utf8');
    await until('the profiles that could not be read are said', says('The profiles could not be read'));
    ok('and their file is still there', left('profiles.json') === '{"Singing":');
    await send('/profile-save', { name: 'Playing', profile: null });
    await fetch(U + '/points?n=5&q='); // they are read the first time that they are needed
    await until('and so are the points', says('The points could not be read'));
    ok('with theirs', left('points.json') === '[[7,"Ana",500' && await p.locator('#feed .failure').count() === 2);
    ok('it says where', (await p.locator('#feed .failure').allTextContents()).every(x => x.includes('.json.damaged')));
  },

  /** What a copy replaces can come back. */
  async copies(b, n) {
    const { p, U, ok, send, config, until, saved, notice, focused } = await start(b, n, 'copies', { section: 'settings', settings: { username: 'mine', volume: 70 } });
    const other = await fetch(U + '/backup').then(r => r.json());
    Object.assign(other.config, { username: 'theirs', volume: 20 });
    other.profiles = { Theirs: { volume: 20 } };
    await send('/config', { rules: [{ when: 'gift', min: 5, webhook: 'https://example.com/hook' }] });
    await send('/profile-save', { name: 'Mine' });
    const before = await config(), bring = async copy => {
      await p.setInputFiles('#restore-file', { name: 'copy.json', mimeType: 'application/json', buffer: Buffer.from(JSON.stringify(copy)) });
      await p.click('#copy button:has-text("Import")');
      await p.waitForSelector('#copy', { state: 'hidden' });
    };
    const names = async () => (await fetch(U + '/profiles').then(r => r.json())).names.join();
    await bring(other);
    await saved('the copy brings its own', c => c.username === 'theirs' && c.volume === 20 && !c.rules.length);
    await until('and there is a way back', async () => await notice() === 'Settings imported' && await focused() === 'notice-button');
    ok('its profiles are here', (await names()).includes('Theirs'), await names());
    await p.click('#notice-button');
    await saved('everything is as it was, with the addresses that no copy carries', c => JSON.stringify(c) === JSON.stringify(before));
    ok('and so are the profiles', await names() === 'Mine', await names());
    ok('there is only one way back', (await fetch(U + '/restore-undo', { method: 'POST', headers: { 'X-Panel': '1' }, body: '{}' })).status === 400);
    await until('and the panel shows it', async () => await p.locator('#profiles li').count() === 1 && await p.locator('[name=volume]').inputValue() === '70');
  },

  /** What is open is seen from anywhere, and opening something moves nothing else. */
  async rules(b, n) {
    const rule = more => ({ when: 'gift', filter: '', min: 0, who: '', ...more });
    const rules = [rule({ filter: 'rose', min: 5, phrase: 'Roses' }), rule({ when: 'follow', seconds: 5, effect: 'hearts' }), rule({ when: 'share' }), rule({ when: 'chat', phrase: 'Hi' })];
    const { p, ok, send, config, open, until, saved, notice, focused, go, named } = await start(b, n, 'rules', { section: 'alerts' });
    const list = () => p.locator('#rules [data-rule] > summary').allTextContents(), box = i => p.locator(`#rules [data-rule="${i}"]`), key = (i, name) => box(i).locator(`[data-key=${name}]`);
    const press = (i, name) => named(box(i), 'button', name).click(), instead = i => box(i).locator('.instead');
    ok('without rules it says what they are for', /a Rose plays a sound/.test(await p.locator('#rules-none').textContent()));
    await send('/config', { rules });
    await until('the list says what each one does, or that it does nothing yet', async () => JSON.stringify(await list()) === JSON.stringify(
      ['Gift · rose · ≥ 5 · Phrase', 'Follower · Alert on screen · Fireworks or hearts', 'Share · Nothing yet', 'Chat message · Not used: it has no command · Phrase']));
    ok('and then what they are for is not needed', !await p.locator('#rules-none').isVisible());

    // Off, without losing it.
    await box(0).locator('summary').first().click();
    const on = named(box(0), 'checkbox', 'On');
    await on.click();
    await saved('one can be off, without losing it', c => c.rules[0].off === true && c.rules[0].phrase === 'Roses');
    ok('and the list says so', (await list())[0] === 'Gift · rose · ≥ 5 · Off · Phrase' && await box(0).evaluate(e => e.classList.contains('unused')));
    await press(0, 'Test');
    await until('even so it can be tried', async () => /Test sent 5 roses|Test sent Rose/i.test(await p.locator('#feed').textContent()));
    ok('and nothing else would happen in a live', await instead(0).textContent() === '' && !await instead(0).isVisible());
    await on.click();
    await saved('and on again', c => c.rules[0].off === false);

    // A copy: it stays open, with the keyboard in what makes it different.
    await press(0, 'Duplicate');
    await saved('a copy goes next to it, equal', c => c.rules.length === 5 && JSON.stringify(c.rules[0]) === JSON.stringify(c.rules[1]));
    ok('with the keyboard in what it is for', await p.evaluate(() => document.activeElement.dataset.key === 'filter' && !!document.activeElement.closest('[data-rule="1"][open]')));
    ok('and it says what is missing', await notice() === 'Duplicated: change what makes it different.');
    ok('the first one says that it is no longer used', (await list())[0] === 'Gift · rose · ≥ 5 · Not used: another one is the same · Phrase');
    await box(0).locator('summary').first().click();
    await press(0, 'Test');
    await until('and testing it says which one a live would use', async () => await instead(0).textContent() === 'In a live, another rule goes first: Gift · rose · ≥ 5');
    await instead(0).getByRole('button').click();
    await until('and leads to it', () => p.evaluate(() => document.activeElement.dataset.key === 'when' && !!document.activeElement.closest('[data-rule="1"][open]')));
    await key(1, 'filter').fill('');
    await key(1, 'min').fill('100');
    await key(1, 'min').blur();
    await saved('once it is different', c => c.rules[1].filter === '' && c.rules[1].min === 100);
    ok('both are used', (await list()).filter(x => /^(Any g|G)ift/.test(x)).join('|') === 'Gift · rose · ≥ 5 · Phrase|Any gift · ≥ 100 · Phrase', (await list()).join('|'));

    // What it asked for as a gift means nothing for the rest, and nobody would see it.
    await key(1, 'when').selectOption('follow');
    await saved('changing when it happens leaves nothing hidden', c => c.rules[1].when === 'follow' && c.rules[1].min === 0);
    ok('two followers’ rules: only the last one is used', (await list()).filter(x => x.startsWith('Follower')).join('|') === 'Follower · Not used: another one is the same · Phrase|Follower · Alert on screen · Fireworks or hearts', (await list()).join('|'));
    await press(1, 'Test');
    await until('it says which one goes first', async () => /Follower$/.test(await instead(1).textContent()));

    // What cannot be done without connecting something leads to where that is done.
    await press(1, 'Delete');
    await saved('deleting it', c => c.rules.length === 4);
    await box(2).locator('summary').first().click();
    await box(2).locator('.more summary').click();
    await box(2).locator('[data-add=minecraft]').click();
    await box(2).locator('[data-action=minecraft] button', { hasText: 'Connect Minecraft' }).click();
    ok('a Minecraft command leads to where it is connected', await focused() === 'minecraft-password');

    // The same box for what is on sale.
    await send('/config', { points: { ...(await config()).points, enabled: true }, rules: [rule({ when: 'chat', filter: '!dance', cost: 50, phrase: 'Dance', label: 'I dance' })] });
    await go('activities');
    const sale = p.getByRole('checkbox', { name: 'On sale: I dance' });
    await sale.click();
    await saved('something can stop being on sale without losing it', c => c.rules[0].off === true && c.rules[0].cost === 50);
    ok('and it is still in the list', await sale.isVisible() && !await sale.isChecked());
    ok('its rule says so too', (await list()).join() === 'Chat message · !dance · Off · Phrase');

    // With the voice paused, only what is heard needs an explanation.
    await send('/config', { read_shares: false, rules: [rule({ when: 'share', effect: 'hearts' }), rule({ when: 'follow', phrase: 'Hi' })] });
    await send('/pause');
    await go('alerts');
    await until('the new rules arrive', async () => (await list()).length === 2);
    for (const [i, says] of [[1, 'The voice is paused.'], [0, '']]) {
      await p.evaluate(() => notify(''));
      if (!await box(i).evaluate(e => e.open)) await box(i).locator('summary').first().click();
      const answered = p.waitForResponse('**/test-rule');
      await press(i, 'Test');
      const { heard } = await (await answered).json();
      await pause(100);
      ok(`${heard ? 'what is heard' : 'what is only seen'} says “${says}”`, heard === !!says && await notice() === says);
    }
    const phone = await open('/#alerts', { viewport: { width: 390, height: 800 } });
    await phone.locator('#rules summary').first().click();
    ok('on a phone nothing sticks out sideways', await phone.evaluate(() => document.querySelector('main').scrollWidth <= document.querySelector('main').clientWidth));
  },

  async again(b, n) {
    const { p, U, ok, send, until, open, notice } = await start(b, n, 'again', { settings: { rules: [{ when: 'follow', seconds: 9 }] } });
    const alerts = async () => (await fetch(U + '/state?m=alerts').then(r => r.json())).data.map(a => a.text ?? null);
    const phone = await open('/mobile', { viewport: { width: 390, height: 800 }, hasTouch: true });
    /** Opens the menu of that line. */
    const menu = async (page, text) => {
      await page.locator('#feed .from-someone', { hasText: text }).last().click();
      return (await page.locator('#person button').allTextContents()).map(x => x.trim());
    };
    const press = (page, name) => page.locator('#person').getByRole('button', { name, exact: true }).click();
    await send('/simulate', { kind: 'follow', who: 'Zoe' });
    await send('/simulate', { kind: 'chat', who: 'Beto', message: 'hello there' });
    await p.locator('#feed .from-someone', { hasText: 'hello there' }).waitFor();
    ok('a message of the chat has no alert to show again', !(await menu(p, 'hello there')).includes('Show again'));
    await p.keyboard.press('Escape');
    const zoe = 'Zoe followed you!';
    for (const page of [p, phone]) {
      const where = page === p ? 'the panel' : 'the phone', before = (await alerts()).length;
      ok(`${where}: that of a follower can be shown again`, (await menu(page, zoe)).includes('Show again'));
      await press(page, 'Show again');
      await until(`${where}: and there it is`, async () => (await alerts()).length === before + 1 && (await alerts()).every(x => x === zoe));
      ok(`${where}: its menu closes`, !await page.locator('#person').isVisible());
    }
    ok('it is not written twice in the chat', await p.locator('#feed .from-someone', { hasText: zoe }).count() === 1);

    // Skipping it takes it off the screen, and says so if there was nothing left to skip.
    await menu(p, zoe);
    await press(p, 'Skip message');
    await until('skipping it takes it off the screen', async () => (await alerts()).every(x => x === null));
    ok('without saying anything', await notice() === '');
    await menu(p, zoe);
    await press(p, 'Skip message');
    await until('there is nothing left to skip, and it says so', async () => await notice() === 'It was already read.');

    // The app keeps only the latest ones, and nobody loses them because the chat goes fast.
    for (let i = 0; i < 40; i++) await send('/simulate', { kind: 'chat', message: 'quick ' + i });
    await p.locator('#feed .from-someone', { hasText: 'quick 39' }).waitFor();
    await menu(p, zoe);
    await press(p, 'Show again');
    await until('it can still be shown after a lot of chat', async () => (await alerts()).at(-1) === zoe);
    for (let i = 0; i < 30; i++) await send('/simulate', { kind: 'follow', who: 'Other ' + i });
    await menu(p, zoe);
    await press(p, 'Show again');
    await until('and if it is no longer kept, it says so', async () => (await notice()).startsWith('It is no longer kept'));
    await send('/pause');
    await menu(p, 'Other 29');
    await press(p, 'Show again');
    await until('with the voice paused, it says why it is not heard', async () => await notice() === 'The voice is paused.');
  },

  async games(b, n) {
    const { p, ok, send, until, open, go, focused, config, notice } = await start(b, n, 'games', { width: 1366, section: 'activities', settings: { points: { enabled: true } } });
    const NAMES = ['clock', 'counters', 'wheel', 'race', 'duel', 'auction', 'credits', 'raffle', 'poll', 'quiz'];
    const places = (page = p, names = NAMES) => page.evaluate(names => names.map(n => { const r = document.getElementById(n).closest('.box').getBoundingClientRect(); return `${n} ${Math.round(r.x)},${Math.round(r.y + scrollY)}`; }), names);
    const running = (page = p) => page.locator('#running button:visible').allTextContents(), mark = p.locator('nav [data-running]');
    ok('with nothing open, nothing says so', !await p.locator('#running').isVisible() && !await mark.isVisible());
    const before = await places();
    await send('/raffle', { word: 'me' });
    await until('an open giveaway is said on top', async () => (await running()).join() === 'Giveaway · 0');
    const after = await places();
    ok('and no other box moves', before.slice(0, 8).join() === after.slice(0, 8).join() && before[8] !== after[8], `${before} -> ${after}`);
    await send('/poll', { question: 'What do we play?', options: ['Minecraft', 'Roblox'] });
    await until('with how many there are in the menu', async () => await mark.textContent() === '2 running' && await mark.getAttribute('title') === '2 running');
    await p.evaluate(() => scrollTo(0, 0));
    await p.locator('#running button', { hasText: 'Poll' }).click();
    ok('its button goes to it', await p.evaluate(() => {
      const r = document.querySelector('#poll').closest('.box').getBoundingClientRect(), top = document.querySelector('header').getBoundingClientRect().bottom;
      return document.activeElement.textContent === 'Poll' && r.top >= top && r.bottom <= innerHeight;
    }), await focused());
    await go('alerts');
    ok('from another section it is still in the menu', await mark.isVisible());
    await go('activities');
    for (const [where, d] of [['/duel', { teams: [{ name: 'Red' }, { name: 'Blue' }], minutes: 1 }], ['/auction', { item: 'A drawing', minutes: 1 }], ['/quiz', { game: 'sum' }], ['/race', { word: 'go' }]]) await send(where, d);
    await until('each one with its name', async () => (await running()).join() === 'Giveaway · 0,Poll,Chat games,Marble race · 0,Duel,Auction');
    for (const width of [1366, 1000, 800, 390, 320]) {
      await p.setViewportSize({ width, height: 800 });
      ok(`${width} px: nothing sticks out sideways`, await p.evaluate(() => document.documentElement.scrollWidth <= innerWidth && document.querySelector('main').scrollWidth <= document.querySelector('main').clientWidth));
    }
    const phone = await open('/mobile#activities', { viewport: { width: 360, height: 800 }, hasTouch: true, isMobile: true });
    await until('the phone says it too', async () => (await running(phone)).length === 6);
    const dot = phone.locator('nav [data-running]');
    ok('with a dot in its menu, that also has words', await dot.isVisible() && await dot.textContent() === '6 running' && await dot.evaluate(e => e.offsetWidth <= 12));
    for (const width of [360, 320]) {
      await phone.setViewportSize({ width, height: 800 });
      ok(`the phone, ${width} px: nothing sticks out sideways`, await phone.evaluate(() => document.querySelector('main').scrollWidth <= innerWidth));
      ok(`${width} px: no button cuts a word`, await phone.evaluate(() => [...document.querySelectorAll('#activities .game-steps:not([hidden]) button')].every(b => b.offsetHeight <= 50)));
    }
    await phone.locator('#running button', { hasText: 'Auction' }).tap();
    ok('and its button goes to it', await phone.evaluate(() => { const r = document.querySelector('#auction').getBoundingClientRect(); return document.activeElement.textContent === 'Auction' && r.top >= 0 && r.top < innerHeight; }));
    for (const what of ['raffle-remove', 'poll-close', 'duel-end', 'auction-end', 'quiz-end', 'race-remove']) await send('/' + what);
    await until('what is over is no longer said', async () => !await p.locator('#running').isVisible() && !await mark.isVisible() && !await dot.isVisible());
    ok('although its result is still there', await p.locator('#poll-state').textContent().then(x => x.includes('Voting closed')) && await p.locator('#duel-state').textContent().then(x => x.includes('Finished')));
    // The clocks do not talk over the voice every second.
    const spoken = await p.evaluate(() => [...document.querySelectorAll('[data-page=activities] :is([role=status], [aria-live])')].filter(e => /\d\d:\d\d/.test(e.textContent)).length);
    ok('no clock is read again every second', spoken === 0 && await p.getAttribute('#clock', 'role') === 'timer');
    ok('the prize of a chat game is next to it', await p.locator('#quiz-prize').isVisible());
    // In the wheel more would not be readable: what does not fit is not lost in silence.
    const option = p.locator('#wheel input');
    await option.fill([...Array(26)].map((_, i) => 'Dare ' + (i + 1)).join(', '));
    await option.press('Enter');
    await until('a full wheel says so', async () => (await config()).wheel.length === 24 && await notice() === 'The wheel is full: only 24 fit. Left out: 2');
    ok('and what was left out can still be used', await option.inputValue() === 'Dare 25, Dare 26' && await option.evaluate(e => e === document.activeElement) && await p.locator('#wheel li').count() === 24);
    await p.evaluate(() => { location.hash = 'alerts'; });
    ok('and Minecraft, with the other programs that the rules use', await p.locator('[data-page=alerts] #minecraft-connect').isVisible());
  },

  /** Who enters, who wins, and the keyboard always in the box. */
  async raffle(b, n) {
    const { p, ok, send, until, open, focused, U } = await start(b, n, 'raffle', { section: 'activities' });
    const o = await b.newPage({ viewport: { width: 500, height: 200 } });
    await o.goto(U + '/overlay?m=raffle');
    const shown = text => until(`the overlay says “${text}”`, async () => (await o.locator('#raffle').innerText().catch(() => '')).replace(/\s+/g, ' ').trim() === text);
    const box = p.locator('#raffle'), does = name => box.getByRole('button', { name, exact: true }), inside = (page = p) => page.evaluate(() => document.querySelector('#raffle').contains(document.activeElement));
    await p.fill('#raffle-word', 'me');
    await p.press('#raffle-word', 'Enter');
    await does('Close entries').waitFor();
    ok('the keyboard does not get lost on opening it', await inside() && await focused() === 'BUTTON', await focused());
    ok('without anybody there is nobody to pick', await does('Pick a winner').isDisabled());
    await shown('Giveaway: type me 0 joined');
    await send('/simulate', { kind: 'chat', message: 'me' });
    await until('whoever enters is counted', async () => (await p.locator('#raffle-state').innerText()).includes('Participants: 1'));
    await does('Close entries').press('Enter');
    await does('Open again').waitFor();
    ok('closed, it says so', /«me» · Entries closed/.test(await p.locator('#raffle-state').innerText()));
    ok('and the same button opens it again', await does('Open again').evaluate(e => e === document.activeElement));
    await shown('Entries closed 1 joined');
    await does('Pick a winner').click();
    await until('whoever wins is said', async () => await box.locator('.news').innerText() === '🏆 Test' && await box.locator('.news').getAttribute('role') === 'status');
    await shown('Winner! Test');
    ok('with nobody else, there is not another one', await does('Pick another').isDisabled() && await inside());
    await does('Open again').click();
    await does('Close entries').waitFor();
    ok('opened again, whoever won is still in the list', /Winners:\s*1\. Test/.test(await p.locator('#raffle-state').innerText()) && !await box.locator('.news').isVisible());
    await shown('Giveaway: type me 1 joined');
    // Several, without waiting for that many people.
    const names = await p.evaluate(() => {
      setGames({ ...panel, raffle: { word: 'me', open: false, participants: 45, left: 20, winner: 'Zoe', winners: [...Array(19)].map((_, i) => 'u' + (i + 6)).concat('Zoe') } });
      return [...document.querySelectorAll('#raffle-state > :last-child > div')].map(e => e.textContent);
    });
    ok('of many winners, the last ones with their number', names.length === 22 && names[2] === '6. u6' && names.at(-1) === '25. Zoe', names.join(', '));
    await does('Remove').click();
    await until('removed, the overlay is empty', async () => !(await o.locator('#raffle').innerText()).trim());
    ok('and the keyboard is where the next one is written', await focused() === 'raffle-word', await focused());
    // With a finger, no keyboard opens by itself.
    const phone = await open('/mobile#activities', { viewport: { width: 360, height: 800 }, hasTouch: true, isMobile: true });
    await phone.fill('#raffle-word', 'me');
    await phone.tap('#raffle-open');
    await phone.locator('#raffle').getByRole('button', { name: 'Remove' }).tap();
    await until('on the phone, the keyboard does not open on removing it', () => phone.evaluate(() => document.activeElement.id === 'raffle-open'));
  },

  async poll(b, n) {
    const { p, ok, send, until, focused, U } = await start(b, n, 'poll', { section: 'activities' });
    const box = p.locator('#poll'), does = name => box.getByRole('button', { name, exact: true }), field = name => box.getByLabel(name, { exact: true });
    const o = await b.newPage({ viewport: { width: 500, height: 300 } });
    await o.goto(U + '/overlay?m=poll');
    const shown = () => o.locator('#poll').innerText().then(x => x.replace(/\s+/g, ' ').trim(), () => '');
    await field('Question').fill('What do we play?');
    await field('Option 1').fill('Minecraft');
    await field('Option 2').fill('Roblox');
    await does('Add option').click();
    ok('another option gets the keyboard', await field('Option 3').evaluate(e => e === document.activeElement));
    await field('Option 3').fill('Fortnite');
    await field('Minutes').fill('1');
    await field('Minutes').press('Enter');
    await does('Close voting').waitFor();
    ok('the keyboard goes to what can be done', await p.evaluate(() => document.querySelector('#poll').contains(document.activeElement)), await focused());
    await send('/simulate', { kind: 'chat', message: '2' });
    await until('each option says how many and which part', async () => /1\. Minecraft: 0 \(0 %\)\s+2\. Roblox: 1 \(100 %\)\s+3\. Fortnite: 0 \(0 %\)/.test(await p.locator('#poll-state').innerText()));
    ok('with a bar', await box.locator('.bar > div').evaluateAll(l => l.map(e => e.style.width).join()) === '0%,100%,0%');
    const left = () => box.locator('[role=timer]').textContent().then(x => { const [, m, s] = x.match(/00:(\d\d):(\d\d)/) ?? []; return m && 60 * m + Number(s); }), first = await left();
    ok('and what is left', first > 50 && first <= 60, first);
    await until('that goes down by itself', async () => await left() < first);
    ok('the overlay has the same clock', /0:5\d$/.test(await shown()), await shown());
    await does('Close voting').click();
    await until('closed, both say it', async () => /Voting closed/.test(await box.locator('[role=status]').first().textContent()) && /Voting closed$/.test(await shown()));
    ok('and there is no clock left', !/\d:\d\d/.test(await shown()) && !await left());
    ok('the keyboard did not get lost', await p.evaluate(() => document.querySelector('#poll').contains(document.activeElement)), await focused());
    await until('what was voted the most is said aloud', async () => (await p.locator('#feed').innerText()).includes('Most voted: Roblox, with 100%'));
    await box.locator('summary').click();
    await p.selectOption('#poll-right select', '2');
    await does('This one was right').click();
    await until('a prediction gets its answer', async () => (await p.locator('#poll-state').innerText()).includes('✅ 2. Roblox') && /✅ 2\. Roblox/.test(await shown()) && !/Voting closed/.test(await shown()));
    await does('Remove').click();
    await until('removed, it can be written again', async () => await field('Question').isVisible() && !await shown());
    ok('and what was written is still there', await field('Option 3').inputValue() === 'Fortnite');
    await field('Minutes').fill('');
    await does('Open').click();
    await does('Close voting').waitFor();
    ok('without minutes there is no clock', !await left() && !/\d:\d\d/.test(await shown()));
  },

  /** Nobody loses hours for a slip. */
  async timer(b, n) {
    const { p, ok, send, until, saved, notice, open, state } = await start(b, n, 'timer', { section: 'activities', settings: { timer: { minutes: 45 } } });
    const left = () => fetch(p.url().split('/#')[0] + '/panel').then(r => r.json()).then(d => d.timer), box = p.locator('#timer-time'), undo = p.locator('#notice-button');
    await box.getByLabel('Hours').fill('2');
    await box.getByRole('button', { name: 'Set the time' }).click();
    await until('the time is set', async () => (await left()).remaining === 7200000);
    ok('from nothing, there is nothing to undo', await notice() === '');
    await p.click('#clock-button');
    await until('it runs', async () => (await left()).running);
    await box.getByRole('button', { name: 'Reset' }).click();
    await until('starting over says what there was', async () => /^Timer: 0(1:59:\d\d|2:00:00) → 00:45:00$/.test(await notice()), await notice());
    ok('without asking first', (await left()).remaining === 2700000 && !(await left()).running);
    await send('/timer-set', { add: 60 }); // someone sends a gift before it is undone
    await undo.click();
    await until('and it goes back, with what was added meanwhile', async () => { const t = await left(); return t.running && t.remaining > 7230000 && t.remaining <= 7260000; });
    ok('the keyboard goes to its title', await p.evaluate(() => document.activeElement.textContent === 'Stream timer') && await notice() === '');
    await box.getByLabel('Minutes').fill('5');
    await box.getByLabel('Minutes').press('Enter');
    await until('another time too', async () => (await left()).remaining <= 300000 && / → 00:05:00$/.test(await notice()));
    await undo.click();
    await until('without stopping it', async () => { const t = await left(); return t.running && t.remaining > 7200000; });
    // How far the audience can take it.
    await p.locator('.box:has(#clock) summary').click();
    const limit = p.getByRole('checkbox', { name: 'Never more than (hours)' }), hours = p.getByRole('spinbutton', { name: 'Never more than (hours)' });
    ok('as it comes, the audience has no limit', !await limit.isChecked() && !await hours.isVisible());
    await limit.check();
    await saved('with one, a day', c => c.timer.most_hours === 24);
    await hours.fill('3');
    await hours.blur();
    await saved('or as many as they want', c => c.timer.most_hours === 3);
    await limit.uncheck();
    await saved('and it can go away', c => c.timer.most_hours === 0);
    const phone = await open('/mobile#activities', { viewport: { width: 360, height: 800 } });
    await phone.locator('#timer-time').getByRole('button', { name: 'Reset' }).click();
    await until('the phone can also undo it', async () => (await left()).remaining === 2700000 && await phone.locator('#notice-button').isVisible());
    await phone.locator('#notice-button').click();
    await until('in the same way', async () => (await left()).remaining > 7000000);
  },

  /** What is deleted comes back to its place. */
  async undo(b, n) {
    const { p, ok, send, until, saved, notice, focused, go, config, U } = await start(b, n, 'undo', { section: 'activities', settings: { points: { enabled: true, per_message: 5 }, wheel: ['Sing'] } });
    const undo = p.locator('#notice-button'), counters = () => fetch(U + '/panel').then(r => r.json()).then(d => d.counters.map(c => `${c.name} ${c.value}`).join());
    for (const [name, value] of [['Wins', 3], ['Deaths', 12], ['Falls', 0]]) await send('/counter-new', { name, value });
    await until('the counters are seen', async () => await p.locator('.counter').count() === 3);
    await p.click('[aria-label="Delete: Deaths"]');
    await until('a counter is deleted without asking', async () => await counters() === 'Wins 3,Falls 0' && await notice() === 'Removed: Deaths (12)');
    ok('the keyboard goes to the way back', await focused() === 'notice-button');
    await undo.click();
    await until('with its value, and in its place', async () => await counters() === 'Wins 3,Deaths 12,Falls 0');
    ok('and the keyboard, to its title', await p.evaluate(() => document.activeElement.textContent === 'Counters'));

    // The wheel, with what comes out twice as often, and lists where twice is of no use.
    const add = async (list, text) => { await p.locator(`[data-list="${list}"] .row input`).fill(text); await p.locator(`[data-list="${list}"] .row input`).press('Enter'); };
    await add('wheel', 'Sing, Dance');
    await saved('the wheel can have something twice', c => c.wheel.join() === 'Sing,Sing,Dance');
    await p.locator('#wheel li button').first().click();
    await saved('and only one of them is removed', c => c.wheel.join() === 'Sing,Dance');
    for (const _ of [1, 2]) await p.locator('#wheel li button').first().click();
    await saved('up to the last one', c => !c.wheel.length);
    await until('empty, it says what is missing', async () => await p.locator('#wheel-state').textContent() === 'Add what can come out.' && await p.locator('#wheel .primary').isDisabled());
    ok('next to the button that it is about', await p.locator('#wheel .primary').getAttribute('aria-describedby') === 'wheel-state');
    await go('read');
    await add('blocked_words', 'spoiler');
    await saved('a word is blocked', c => c.blocked_words.join() === 'spoiler');
    await add('blocked_words', 'SPOILER');
    await until('again, it says that it was already there', async () => await notice() === 'Already there: SPOILER');
    ok('and it is only once', (await config()).blocked_words.length === 1);

    // The points of everyone.
    await go('activities');
    const people = async q => (await fetch(U + '/points?n=20&q=').then(r => r.json()));
    await fetch(U + '/points', { method: 'POST', headers: { 'X-Panel': '1' }, body: '{}' }).catch(() => {});
    await p.click('#points-reset');
    await until('deleting them says how to go back', async () => await notice() === "Everyone's points were deleted." && await undo.isVisible());
    await undo.click();
    await until('and it can be undone', async () => await notice() === '', await notice());
    ok('the list is asked for again', Array.isArray((await people()).people ?? await people()));
  },

  async history(b, n) {
    const { p, ok, open, U } = await start(b, n, 'history');
    await p.evaluate(() => { location.hash = 'history-page'; });
    await p.locator('#history p').first().waitFor();
    ok('empty, it says how it is filled', /^No streams saved yet\.\s+They are saved by themselves when a live ends\.$/.test(await p.locator('#history').innerText()), await p.locator('#history').innerText());
    const people = [['Ana', 1200], ['Beto', 90], ['Eli', 5], ['Dani', 1]].map(([nick, value]) => ({ nick, value }));
    const lives = [{ username: 'ana', start: 1798000000, end: 1798007200, diamonds: 1295, likes: 4200, messages: 300, followers: 12, shares: 7, subscriptions: 2, max_viewers: 80, top_gifters: people, top_likes: [] }, { username: 'ana', start: 1797000000, end: 1797000600, diamonds: 0 }];
    for (const width of [1300, 390]) {
      const q = await open('/#read', { viewport: { width, height: 800 } });
      await q.route(U + '/history', r => r.fulfill({ json: lives }));
      await q.evaluate(() => { location.hash = 'history-page'; });
      const more = q.locator('#history button').first(), text = () => q.locator('#history').innerText().then(x => x.replace(/\s+/g, ' '));
      await more.waitFor();
      ok(`${width} px: each live has its date as its title`, await q.locator('#history tbody th[scope=row]').count() === 2 && /2026 @ana|\/26, .* @ana/.test(await text()), await text());
      ok(`${width} px: what an older one does not say is a 0`, !/NaN|undefined/.test(await text()));
      ok(`${width} px: whom to thank is not drawn until it is asked for`, !/Ana \(/.test(await text()) && await more.getAttribute('aria-expanded') === 'false' && /^More: .*@ana$/.test(await more.getAttribute('aria-label')));
      await more.click();
      ok(`${width} px: the first three`, /Shares: 7 Subscriptions: 2 Top gifters: Ana \(1,200\), Beto \(90\), Eli \(5\)/.test(await text()) && !/Dani/.test(await text()) && !/Top likers/.test(await text()), await text());
      ok(`${width} px: nothing sticks out sideways`, await q.evaluate(() => document.querySelector('main').scrollWidth <= document.querySelector('main').clientWidth));
      await more.click();
      ok(`${width} px: and it closes`, !/Ana \(/.test(await text()) && await more.getAttribute('aria-expanded') === 'false');
    }
  },

  async help(b, n) {
    const { p, ok, U, until } = await start(b, n, 'help');
    for (const [locale, word, title, none] of [['en-US', 'AVATAR', /VTuber|avatar/i, 'Nothing found.'], ['es-MX', 'cancion', /canci/i, 'No se encontró nada.']]) {
      const h = await b.newContext({ locale, viewport: { width: 390, height: 800 } }).then(c => c.newPage());
      h.on('pageerror', e => errors.push('help: ' + e.message));
      const asked = [];
      h.on('request', r => r.url().includes('/help/') && asked.push(r.url().split('/').pop()));
      await h.goto(U + '/help#obs');
      await until('the picture of the topic is seen', async () => await h.locator('main:not([hidden]) img[src$="obs.webp"]').evaluate(e => e.complete && e.naturalWidth > 0));
      ok('only those of the topic that is open are asked for', asked.join() === 'obs.webp', asked.join());
      ok('and they say what they show', await h.locator('img').evaluateAll(l => l.every(e => e.alt.length > 10 && e.width && e.loading === 'lazy')));
      const topics = h.locator('main:not([hidden]) details:visible'), all = await topics.count(), opened = () => h.locator('main:not([hidden]) details[open]').evaluateAll(l => l.map(e => e.dataset.theme).join());
      ok(`${locale}: it opens the topic of the link`, await opened() === 'obs');
      await h.fill('#search', word);
      const found = await topics.count();
      ok(`“${word}” leaves only what has it`, found > 0 && found < all && title.test(await topics.allInnerTexts().then(t => t.join())), `${found} of ${all}`);
      ok('with those topics open', await h.locator('main:not([hidden]) details:visible:not([open])').count() === 0);
      const plain = s => s.normalize('NFD').replace(/\p{M}/gu, '').toLowerCase();
      const lines = await h.locator('main:not([hidden]) details:visible').evaluateAll(l => l.flatMap(d => [...d.querySelectorAll('li, dt')].filter(e => e.checkVisibility()).map(e => [d.querySelector('summary').textContent, e.tagName === 'DT' ? e.textContent + e.nextElementSibling.textContent : (e.closest('ol') ?? e).textContent])));
      ok('and only the lines that have it', lines.length > 0 && lines.every(([a, b]) => plain(a + b).includes(plain(word))), JSON.stringify(lines.find(([a, b]) => !plain(a + b).includes(plain(word)))));
      await h.fill('#search', 'zzzzz');
      ok('without any, it says so', await topics.count() === 0 && await h.textContent('#nothing') === none);
      await h.fill('#search', '');
      ok('emptying it leaves everything as it was', await topics.count() === all && await opened() === 'obs' && await h.textContent('#nothing') === '');
      ok('no line is lost', await h.evaluate(() => !document.querySelector('details [hidden]')));
      await h.fill('#search', word);
      await h.evaluate(() => { location.hash = '#voice'; });
      await h.waitForFunction(() => document.querySelector('main:not([hidden]) [data-theme=voice]').open);
      ok('a link to a topic ends the search', await h.inputValue('#search') === '' && await topics.count() === all);
      ok('nothing sticks out sideways', await h.evaluate(() => document.documentElement.scrollWidth <= innerWidth));
    }
    // From the settings, to the topic of the commands.
    await p.click('nav a[href="#settings"]');
    const [asked] = await Promise.all([p.waitForRequest('**/help*'), p.locator('h3', { hasText: 'Keyboard shortcuts' }).locator('a.help').click()]);
    await until('the shortcuts lead to their topic', async () => p.url().endsWith('/help#programs') && !!asked);
  },

  async phone(b, n) {
    const { ok, send, until, open, state } = await start(b, n, 'phone', { settings: { username: '' } });
    const phone = await open('/mobile', { viewport: { width: 390, height: 800 }, hasTouch: true, isMobile: true });
    const pink = sel => phone.locator(sel).evaluate(e => getComputedStyle(e).backgroundColor === 'rgb(255, 107, 146)');
    await phone.locator('#start').waitFor();
    ok('while the account is asked for, connecting is the only main button', await pink('#start button') && await phone.locator('#listen').isVisible() && !await pink('#listen'));
    await send('/config', { username: 'ana' });
    await until('with an account, the voice is', async () => !await phone.locator('#start').isVisible() && await pink('#listen'));
    const clear = phone.locator('#clear-queue'), places = () => phone.locator('#buttonsBar button:not(#clear-queue)').evaluateAll(all => all.map(e => Math.round(e.getBoundingClientRect().y)).join());
    const before = await places();
    await send('/pause');
    for (const text of ['one', 'two', 'three']) await send('/say', { text });
    await until('with three waiting they are skipped one by one', async () => /\(3\)/.test(await phone.locator('[data-command=skip]').textContent()) && !await clear.isVisible());
    for (const text of ['four', 'five']) await send('/say', { text });
    await until('with more, they can be cleared at once', async () => await clear.isVisible() && await clear.textContent() === 'Clear queue (5)');
    ok('and no other button moves', await places() === before, `${before} -> ${await places()}`);
    await clear.click();
    await until('it empties the queue and leaves', async () => (await state()).pending === 0 && !await clear.isVisible());
    // On its side there is one button under the other.
    await phone.setViewportSize({ width: 800, height: 390 });
    const lying = await places();
    for (let i = 0; i < 5; i++) await send('/say', { text: 'again ' + i });
    await until('on its side too', () => clear.isVisible());
    ok('without moving the others either', await places() === lying, `${lying} -> ${await places()}`);
  },

  async login(b, n) {
    const { U, ok } = await start(b, n, 'login', { password: 'open sesame' });
    const visit = async (locale, remote) => {
      const p = await b.newContext({ locale, viewport: { width: 390, height: 700 } }).then(c => c.newPage());
      p.on('pageerror', e => errors.push('login: ' + e.message));
      // How the app serves it to whoever comes to control it from a phone.
      if (remote) await p.route(U + '/', async r => { const page = await r.fetch(); return r.fulfill({ response: page, body: (await page.text()).replace('<html ', '<html data-remote ') }); });
      await p.goto(U + '/');
      return p;
    };
    const p = await visit('en-US'), field = p.locator('[name=password]'), show = p.getByRole('checkbox', { name: 'Show password' });
    ok('the password is hidden', await field.getAttribute('type') === 'password' && !await p.locator('#where').isVisible());
    await show.check();
    ok('until whoever types it wants to see it', await field.getAttribute('type') === 'text');
    await show.uncheck();
    ok('and it hides again', await field.getAttribute('type') === 'password');
    await field.fill('wrong');
    await field.press('Enter');
    await p.locator('#error:not(:empty)').waitFor();
    ok('a wrong one is marked in its field', await field.getAttribute('aria-invalid') === 'true' && await field.evaluate(e => e === document.activeElement && e.getAttribute('aria-describedby').includes('error')));
    await field.fill('open sesame');
    await field.press('Enter');
    await p.locator('nav a[href="#voice"]').waitFor();
    ok('and the right one comes in', true);
    const code = await visit('es-MX', true);
    ok('whoever needs the code knows where it is before failing', await code.locator('#where').textContent() === 'Está en la computadora: Ajustes › Control remoto.' && await code.locator('#where').isVisible());
    ok('with nothing to show, because it is already seen', await code.locator('[name=password]').getAttribute('type') === 'text' && !await code.locator('#show').isVisible());
  },

  async guide(b, n) {
    const { p, ok, focused, notice } = await start(b, n, 'guide');
    await p.evaluate(() => { location.hash = '#start'; });
    await p.locator('#first-steps').waitFor();
    // Every step, one by one, without anything of its own to fill in.
    for (let i = 0; i < 12 && await p.locator('#guide-skip').isVisible(); i++) {
      const step = await p.locator('[data-step]:visible').getAttribute('data-step');
      ok(`the step “${step}” opens without an error`, await notice() === '', await notice());
      if (i) ok(`and the keyboard goes to its title`, await p.locator('[data-step]:visible h4').evaluate(e => e === document.activeElement), await focused());
      await p.click('#guide-skip');
      await p.waitForFunction(step => document.querySelector(`[data-step=${step}]`).hidden, step);
    }
    ok('up to the last one', await p.locator('[data-step=more]').isVisible() && await notice() === '');
  },
};

(async () => {
  const wanted = process.argv.slice(3), b = await chromium.launch({ executablePath: process.env.CHROME }), parts = Object.entries(PARTS).filter(([name]) => !wanted.length || wanted.includes(name));
  const ended = await Promise.allSettled(parts.map(([, part], n) => part(b, n)));
  await b.close();
  // With the line of this file, for those that only say that they waited too long.
  const told = ({ message, stack }) => `${message.split('\n')[0]}   <- ${stack.match(/panel\.js:\d+/g)?.join(' ')}`;
  for (const e of [...ended.map((e, i) => e.reason && `${parts[i][0]}: ${told(e.reason)}`).filter(Boolean), ...errors]) console.log('FAILED: ' + e);
  const good = !errors.length && ended.every(e => e.status === 'fulfilled');
  if (good) console.log('All good.');
  process.exitCode = good ? 0 : 1;
})().catch(e => { console.error(e); process.exitCode = 1; }).finally(() => { for (const a of apps) a.kill(); setTimeout(() => process.exit(), 200); });

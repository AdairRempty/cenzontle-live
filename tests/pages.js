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
const OPTIONAL = /\.(hidden|across|down|id|name|drawing|photo|text|speech|platform)$|\.platforms\.\w+$/;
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
  // The overlays get theirs as text, from the worker they share.
  const parse = JSON.parse;
  if (location.pathname === '/overlay') JSON.parse = text => watch(parse(text), '/state' + new URLSearchParams(location.search).get('m'));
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
        if (!/^\.style\.overlays\.\w+$|^\.moderation\.fr$/.test(l)) errors.push(`not saved: ${l}`); // an overlay with nothing of its own, or a language turned off, is not kept
    }, () => 0));
    await p.goto(U + address);
    await pause(400);
    return p;
  };
  const go = async (p, section) => { await p.click(`nav a[href="#${section}"]`); await pause(150); };
  const fits = async (what, p) => ok(`${what}: nothing sticks out sideways`, await p.evaluate(() => document.documentElement.scrollWidth <= innerWidth));

  // ---- The language of the menus and that of the live, in every combination ----
  const p = await open('es-MX', 1366, 900, '/');
  await p.waitForFunction(() => document.querySelector('nav a[href="#phrases"] span').textContent === 'Frases');
  console.log('ok: a browser in Spanish gets the menus in Spanish');
  const live = p.locator('select[name=language]'), menus = p.locator('#ui_language'), phrase = p.locator('[name="phrases.follow"]');
  await go(p, 'settings');
  ok('without a window of its own there is nothing to ask about it', process.platform === 'win32' || !await p.isVisible('#window-settings'));
  for (const [menu, spoken, title, expected, button] of [
    ['es', 'en', 'Frases', '{nick} followed you!', '{gift}'],
    ['es', 'es', 'Frases', '¡{nick} te empezó a seguir!', '{regalo}'],
    ['en', 'es', 'Phrases', '¡{nick} te empezó a seguir!', '{regalo}'],
    ['en', 'en', 'Phrases', '{nick} followed you!', '{gift}'],
  ]) {
    await go(p, 'settings');
    if (await menus.inputValue() !== menu) { await Promise.all([p.waitForNavigation(), menus.selectOption(menu)]); await pause(400); }
    if (await live.inputValue() !== spoken) await live.selectOption(spoken);
    await saved(`menus in ${menu}, live in ${spoken}`, c => c.language === spoken && c.phrases.follow === expected);
    await pause(250);
    await go(p, 'phrases');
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
  await go(p, 'settings');
  await live.selectOption('es');
  await saved('changing the language respects it and changes the rest', c => c.phrases.follow === 'Hey {nick}' && c.phrases.share.includes('compartió') && c.songs.command === '!cancion');
  await pause(300);
  await go(p, 'phrases');
  await p.click('#restore-phrases');
  await saved('restored', c => c.phrases.follow.includes('seguir'));
  await p.click('#notice-button');
  await saved('and it can be undone', c => c.phrases.follow === 'Hey {nick}');

  // ---- The guide of the first time ----
  const novice = await open('es-MX', 1200, 900, '/help'), guide = novice.locator('#first-steps'), unguided = await config();
  const next = () => novice.click('#guide-next'), on = name => novice.locator(`[data-step=${name}]:visible`).waitFor();
  await novice.click('main:not([hidden]) a[href="/#start"]');
  await guide.waitFor();
  ok('from the help, the guide starts at its first step', (await guide.innerText()).includes('1 / 9') && await novice.locator('[data-step]:visible').count() === 1);
  await novice.fill('#guide-username', '');
  await next();
  ok('without a username it waits for it', await novice.locator('#guide-username').evaluate(e => e === document.activeElement));
  await novice.click('#guide-platforms [data-platform=kick]');
  await novice.fill('#guide-username', 'someone');
  await novice.press('#guide-username', 'Enter');
  await saved('the username of another platform', c => c.platforms.kick.on && c.platforms.kick.channel === 'someone');
  await on('voice');
  await novice.selectOption('#guide-voice', 'robot');
  const spoke = novice.waitForRequest(U + '/say');
  await novice.click('#guide-listen');
  ok('a voice can be heard before keeping it', (await spoke).postDataJSON().voice === 'robot' && (await config()).voice === unguided.voice);
  await novice.click('#guide-skip');
  await on('read');
  ok('what is skipped stays as it was', (await config()).voice === unguided.voice);
  await novice.click('#guide-back');
  await on('voice');
  await novice.selectOption('#guide-voice', 'robot');
  await next();
  await saved('and with “Next” it is kept', c => c.voice === 'robot');
  await on('read');
  await novice.locator('[data-sets=read_likes]').setChecked(!unguided.read_likes);
  await next();
  await saved('what is read aloud', c => c.read_likes === !unguided.read_likes);
  await on('words');
  await novice.selectOption('#guide-level', 'strict');
  await next();
  await saved('what is blocked', c => c.moderation[c.language] === 'strict');
  await on('look');
  await novice.click('#guide-looks [data-look=night]');
  ok('a look is not kept until “Next”', (await config()).style.look !== 'night' && await novice.locator('#guide-looks [aria-pressed=true]').getAttribute('data-look') === 'night');
  await next();
  await saved('the look of the overlays', c => c.style.look === 'night' && c.style.nick_color === '#ffd166');
  await on('chat');
  await novice.selectOption('#guide-program', 'other');
  ok('whoever does not go live on TikTok gets it lying down', await novice.textContent('#guide-size') === '1920 × 1080');
  ok('it explains the program that was chosen', /OBS/.test(await novice.locator('[data-step]:visible ol').innerText()) && !/LIVE Studio/.test(await novice.locator('[data-step]:visible ol').innerText()));
  const tested = novice.waitForRequest(U + '/simulate');
  await novice.click('#guide-test');
  await tested;
  await saved('the message has where to show up', c => c.scene.shape === 'wide' && c.scene.order.join() === 'feed');
  await next();
  await on('alerts');
  const given = novice.waitForRequest(U + '/simulate');
  await novice.click('#guide-gift');
  ok('and a gift to see its alert', (await given).postDataJSON().kind === 'gift');
  await next();
  await on('goal');
  await novice.selectOption('#guide-goal', 'like_goal');
  await novice.fill('#guide-goal-number', '0');
  await next();
  ok('a goal of 0 is not one', await novice.locator('[data-step=goal]').isVisible());
  await novice.fill('#guide-goal-number', '700');
  await next();
  await saved('a goal', c => c.like_goal === 700 && c.follower_goal === unguided.follower_goal);
  await saved('and all of it in a single link', c => c.scene.order.join() === 'goals,alerts,feed');
  await on('more');
  ok('the last step can only be finished', !await novice.locator('#guide-skip').isVisible() && await novice.locator('[data-step]:visible a').count() === 5);
  await next();
  ok('it ends on the button that connects', await guide.isHidden() && await novice.locator('#connection').evaluate(e => e === document.activeElement));
  await novice.reload();
  await pause(600);
  ok('and does not come back by itself', await guide.isHidden());
  await novice.close();
  const { platforms, username, voice: itsVoice, read_likes, moderation, style, like_goal, scene } = unguided;
  await fetch(U + '/config', { method: 'POST', headers: { 'X-Panel': '1' }, body: JSON.stringify({ platforms, username, voice: itsVoice, read_likes, moderation, style, like_goal, scene }) });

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
  await p.selectOption('#moderation-add', 'fr');
  await saved('another language can be added', c => c.moderation.fr === 'light' && c.moderation.es === 'strict');
  ok('with its own menu, and it leaves the ones to add', await p.locator('[name="moderation.fr"]').inputValue() === 'light' && !await p.locator('#moderation-add option[value=fr]').count());
  await p.selectOption('[name="moderation.fr"]', 'off');
  await saved('and it leaves when turned off', c => !('fr' in c.moderation));
  const trials = p.locator('[name=trial_versions]');
  ok('trial versions are only for whoever asks for them', !(await config()).trial_versions && !await trials.isChecked());
  await p.evaluate(() => { location.hash = 'settings'; });
  const installed = fs.readFileSync(path.join(ROOT, 'Cargo.toml'), 'utf8').match(/^version = "(.+)"/m)[1];
  ok('the settings say which version is installed', await p.locator('#installed').innerText() === `You have version ${installed}`);
  await trials.check();
  await saved('they can be asked for', c => c.trial_versions);
  await p.uncheck('[name=check_updates]');
  ok('and without looking for updates there are none of those either', await trials.isHidden());
  await p.check('[name=check_updates]');
  await trials.uncheck();
  await saved('and left again', c => !c.trial_versions && c.check_updates);
  await p.evaluate(() => { location.hash = 'read'; });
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
  // Every moment the panel offers is one the app knows, and what is chosen is kept.
  const moments = await p.locator('#new-sound option').evaluateAll(l => l.map(o => o.value).filter(Boolean));
  for (const m of moments) { await p.selectOption('#new-sound', m); await p.waitForSelector(`#sound-${m}[open]`); }
  await p.selectOption('#sound-goal_likes select >> nth=0', ':bell');
  await p.locator('#sound-goal_likes label', { hasText: 'Tone' }).locator('select').selectOption('1');
  await p.locator('#sound-goal_likes label', { hasText: 'Without the voice' }).locator('input').check();
  const soundsOf = async () => (await config()).sounds;
  await saved(`the app keeps the sounds of the ${moments.length} moments`, c => moments.length > 15 && Object.keys(c.sounds).sort().join() === [...moments].sort().join() && c.sounds.goal_likes.only);
  assert.deepEqual((await soundsOf()).goal_likes, { files: [':fanfare', ':bell'], in_order: false, vary: 1, volume: 100, only: true });
  await p.click('#sound-goal_likes button:text("Listen")');
  for (const m of moments) { await p.click(`#sound-${m} .chips button >> nth=0`); if (m === 'goal_likes') await p.click(`#sound-${m} .chips button >> nth=0`); }
  await saved('without any sound, the moment goes away', c => !Object.keys(c.sounds).length);
  ok('  from the page too', !await p.locator('#sounds > *').count());
  // Whatever is uploaded is chosen where it was asked for.
  const upload = async (button, name, mimeType, buffer) => {
    const [chooser] = await Promise.all([p.waitForEvent('filechooser'), p.click(button)]);
    await chooser.setFiles({ name, mimeType, buffer });
  };
  const sound = Buffer.alloc(44 + 1600), image = await p.screenshot({ clip: { x: 0, y: 0, width: 40, height: 40 } });
  sound.write('RIFF'); sound.writeUInt32LE(36 + 1600, 4); sound.write('WAVEfmt ', 8); sound.write('data', 36); sound.writeUInt32LE(1600, 40);
  [[16, 4, 16], [20, 2, 1], [22, 2, 1], [24, 4, 8000], [28, 4, 16000], [32, 2, 2], [34, 2, 16]].forEach(([at, size, n]) => sound.writeUIntLE(n, at, size));
  const FILES = ['a-mi-risa.wav', 'a-star.png', 'a-mouth.png'];
  await p.selectOption('#new-sound', 'wheel');
  await upload('#sound-wheel button:has-text("Upload mine")', 'Mi Risá!.wav', 'audio/wav', sound);
  await saved('a sound of yours is uploaded and chosen at once', c => c.sounds.wheel?.files.join() === ':chime,' + FILES[0]);
  await upload('#sound-wheel button:has-text("Upload mine")', 'star.png', 'image/png', image);
  await p.waitForSelector('#notice.error');
  ok('a picture is not a sound, and it says so', /star\.png/.test(await p.textContent('#notice')) && (await config()).sounds.wheel.files.length === 2);
  await upload('#upload-button', 'star.png', 'image/png', image);
  await p.waitForSelector('#my-files [data-of=images] li');
  ok('they are kept apart, saying which ones are in use', /In use/.test(await p.textContent('#my-files [data-of=sounds] li')) && !/In use/.test(await p.textContent('#my-files [data-of=images] li')));
  await go(p, 'vtuber');
  await upload('[data-upload=avatar_open]', 'mouth.png', 'image/png', image);
  await saved('and the pictures of the avatar', c => c.avatar_open === FILES[2] && !c.avatar_closed);
  await p.selectOption('[name=avatar_open]', '');
  await saved('which can go back to the one of the app', c => !c.avatar_open);
  await go(p, 'alerts');
  for (const name of FILES) {
    await p.click(`#my-files [aria-label="Delete: ${name.slice(2)}"]`);
    await p.waitForSelector(`#my-files [aria-label="Delete: ${name.slice(2)}"]`, { state: 'detached' });
  }
  await p.locator('#sound-wheel button', { hasText: 'Delete' }).click();
  await saved('and deleted', c => !c.sounds.wheel);
  // With many sounds and many rules, the panel still answers at once and they can be found.
  const many = Array.from({ length: 45 }, (_, i) => `a-meme-${String(i).padStart(2, '0')}.wav`), post = (path, body) => fetch(U + path, { method: 'POST', headers: { 'X-Panel': '1' }, body });
  for (const name of many) await post('/file?name=' + name.slice(2), sound);
  const rulesBefore = (await config()).rules;
  await post('/config', JSON.stringify({ rules: [...many.map((f, i) => ({ when: 'gift', min: 5000 - i * 100, sounds: { files: [f] } })), { when: 'follow', sounds: { files: many.slice(0, 5) } }] }));
  await p.reload();
  await go(p, 'alerts');
  await p.locator('#rules section').first().waitFor();
  ok('many rules are kept by what they are for', (await p.locator('#rules h4').allTextContents()).join() === 'Gift (45),Follower (1)');
  ok('the cheapest first, saying what sounds', /^Gift · ≥ 600 · meme-44$/.test(await p.locator('#rules summary').first().textContent()) && /meme-00, meme-01, meme-02 \+2$/.test(await p.locator('#rules summary').last().textContent()));
  ok('the closed ones weigh nothing', !await p.locator('#rules :is(select, input)').count());
  await p.locator('#rules summary').first().click();
  ok('and they are filled in on opening', await p.locator('#rules [data-rule="44"] [data-key=min]').inputValue() === '600' && await p.locator('#rules .chips li').count() === 1);
  await p.locator('#rules summary').first().click();
  await p.fill('#rule-search', 'meme 07');
  ok('a rule can be looked for', (await p.locator('#rules summary:visible').allTextContents()).join() === 'Gift · ≥ 4300 · meme-07' && await p.locator('#rules h4:visible').count() === 1);
  await p.fill('#rule-search', 'nothing like it');
  ok('and it says when there is none', await p.textContent('#rules-none') === 'No results.');
  await p.fill('#rule-search', '');
  const rows = p.locator('#my-files [data-of=sounds] li');
  ok('the files come little by little', await rows.count() === 20 && await p.locator('#my-files [data-of=sounds] small').textContent() === '(45)');
  await p.locator('#my-files [data-of=sounds] > button').click();
  ok('and then the rest, without losing the place', await rows.count() === 45 && await rows.nth(20).locator('button').first().evaluate(e => e === document.activeElement));
  await p.fill('#file-search', 'MEME-4');
  await p.waitForFunction(() => document.querySelectorAll('#my-files [data-of=sounds] li').length === 5);
  await p.evaluate(() => { listened.play = async () => {}; });
  await rows.nth(0).locator('button').first().click();
  await rows.nth(1).locator('button').first().click();
  ok('only one is listened to', (await p.locator('#my-files [data-listen][title=Stop]').evaluateAll(b => b.map(x => x.ariaLabel))).join() === 'Stop: meme-41.wav');
  await rows.nth(1).locator('button').first().click();
  ok('and it can be stopped', !await p.locator('#my-files [data-listen][title=Stop]').count());
  await p.fill('#file-search', '');
  for (const name of many) await post('/file-delete', JSON.stringify({ name }));
  await post('/config', JSON.stringify({ rules: rulesBefore }));
  await p.reload();
  await go(p, 'alerts');
  await p.fill('[name=sounds_volume]', '40');
  await saved('the sounds have a volume of their own', c => c.sounds_volume === 40 && c.volume === 100);
  await p.fill('[name=sounds_volume]', '100');
  await saved('and it goes back', c => c.sounds_volume === 100);
  await go(p, 'settings');
  await p.click('#guide-again');
  await p.locator('#first-steps [data-step=account]').waitFor();
  console.log('ok: the welcome guide can be seen again from the settings');
  await p.click('#start-close');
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
  await add('who');
  await p.selectOption('#rules [data-key=who]', 'subscribers');
  await add('wait');
  ok('the added action gets the focus', await p.locator('#rules [data-key=wait]').evaluate(e => e === document.activeElement));
  await p.fill('#rules [data-key=wait]', '7');
  await p.locator('#rules [data-key=wait]').blur();
  await saved('actions of a rule', c => c.rules[0].webhook === 'https://example.com/x' && c.rules[0].minecraft === 'say {nick}' && c.rules[0].wait === 7 && c.rules[0].who === 'subscribers');
  ok('without Windows, OBS or points they are not offered', !await p.locator('#rules :is([data-add=keys], [data-add=obs], [data-add=cost], [data-add=wheel])').count());
  await p.reload();
  await pause(500);
  await p.click('#rules summary');
  ok('they are still there on coming back', (await p.locator('#rules [data-action]').evaluateAll(e => e.map(x => x.dataset.action))).join() === 'screen,minecraft,webhook,wait,who');
  for (const a of ['webhook', 'minecraft', 'wait', 'who']) { await p.click(`#rules [data-action=${a}] > button`); await pause(120); }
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
  await p.locator('#poll-options input').last().press('Enter');
  await p.click('#clock-button');
  await p.fill('#wheel [aria-label^=Add]', 'Sing, Dance');
  await p.press('#wheel [aria-label^=Add]', 'Enter');
  await saved('the options of the wheel', c => c.wheel.join() === 'Sing,Dance');
  await p.click('#wheel .primary');
  await p.waitForFunction(() => /Spinning/.test(document.querySelector('#wheel').innerText));
  await p.waitForFunction(() => /Sing|Dance/.test(document.querySelector('#wheel [role=status]').textContent), null, { timeout: 8000 });
  console.log('ok: the wheel spins and stops');
  // ---- What points buy, in a live in Spanish ----
  {
    const have = async () => (await config()).rules.filter(r => r.cost > 0);
    const old = await config(), post = c => fetch(U + '/config', { method: 'POST', headers: { 'X-Panel': '1' }, body: JSON.stringify(c) });
    await post({ points: { ...old.points, enabled: true }, wheel: [], rules: [] });
    await p.reload();
    await go(p, 'activities');
    await p.click('[data-reward=wheel]');
    ok('an empty wheel can not be sold, and it says why', /can come out/.test(await p.textContent('#notice')) && !(await have()).length && await p.locator('#wheel input').first().evaluate(e => e === document.activeElement));
    for (const what of ['message', 'timer', 'fireworks']) await p.click(`[data-reward=${what}]`);
    await saved('one click sells something, with its command and its price', c => c.rules.map(r => r.filter).join() === '!decir,!tiempo,!fuegos' && c.rules.every(r => r.when === 'chat' && r.cost > 0) && c.effects.fireworks);
    ok('what is already there is not offered again', !await p.locator('[data-reward=message]').isVisible() && await p.locator('[data-reward=hearts]').isVisible());
    await p.locator('#shop [data-key=cost]').first().fill('75');
    await p.locator('#shop [data-key=filter]').first().fill('!shout');
    await p.locator('#shop [data-key=filter]').first().blur();
    await saved('both can be changed there', c => c.rules[0].filter === '!shout' && c.rules[0].cost === 75);
    const o = await b.newPage({ viewport: { width: 540, height: 320 } });
    await o.goto(U + '/overlay?m=alerts');
    await o.waitForFunction(() => language);
    const says = async (message, what) => {
      await fetch(U + '/simulate', { method: 'POST', headers: { 'X-Panel': '1' }, body: JSON.stringify({ kind: 'chat', message }) });
      await o.waitForFunction(w => new RegExp(w).test(box.innerText.replace(/\s+/g, ' ')), what, { timeout: 15000 });
      ok(`${message}: ${(await o.evaluate(() => box.innerText)).replace(/\s+/g, ' ')}`, true);
    };
    await says('!tienda', 'Canjea tus puntos !shout Tu mensaje en pantalla 75 !tiempo Suma 1:00 al temporizador 200 !fuegos Fuegos artificiales 300');
    await says('!shout hello everyone', ': hello everyone');
    // It is only shown when there is room for it.
    for (let i = 0; i < 12 && !/tiene 0 puntos/.test(await o.evaluate(() => box.innerText)); i++) {
      await fetch(U + '/simulate', { method: 'POST', headers: { 'X-Panel': '1' }, body: JSON.stringify({ kind: 'chat', message: '!puntos' }) });
      await pause(900);
    }
    ok('how many they have', /tiene 0 puntos/.test(await o.evaluate(() => box.innerText)));
    await fetch(U + '/simulate', { method: 'POST', headers: { 'X-Panel': '1' }, body: JSON.stringify({ kind: 'gift', gift: 'Rose', count: 1, diamonds: 1 }) });
    ok('a gift does not wait behind what someone asked for', await o.waitForFunction(() => /te envió/.test(box.innerText), null, { timeout: 1500 }).then(() => true));
    await o.close();
    await p.click('#shop > :first-child button >> nth=0');
    ok('and the rest, in its rule', await p.locator('#rules details[open] [data-key=filter]').inputValue() === '!shout');
    await go(p, 'activities');
    await p.click('#shop > :first-child button >> nth=1');
    await saved('it is removed there too', c => c.rules.length === 2);
    await post({ points: old.points, wheel: old.wheel, rules: old.rules, effects: old.effects });
    await p.reload();
  }

  // ---- The credits at the end ----
  await go(p, 'activities');
  await p.fill('[name="credits.message"]', 'Bye bye!');
  await p.locator('[name="credits.message"]').blur();
  await saved('the goodbye of the credits', c => c.credits.message === 'Bye bye!' && !c.credits.after_timer);
  const film = await open('en-US', 400, 700, '/overlay?m=credits');
  ok('nothing shows until they start', !(await film.locator('.roll').count()));
  await p.click('#credits .primary, #credits button');
  await film.locator('.roll').waitFor();
  const height = () => film.locator('.roll').evaluate(e => e.getBoundingClientRect().top), atFirst = await height();
  await pause(500);
  ok('they go up, with pretend names before a live', await height() < atFirst && /Test 1/.test(await film.innerText('.roll')));
  ok('and the goodbye closes them', (await film.innerText('.roll > :last-child')) === 'Bye bye!');
  await p.locator('#credits button', { hasText: 'Stop' }).click();
  await film.locator('.roll').waitFor({ state: 'detached' });
  await film.close();
  // ---- The scoreboard of a battle ----
  const fight = await open('en-US', 540, 300, '/overlay?m=battle'), sides = [{ nick: 'Me', points: 30, ours: true }, { nick: '', points: 10, ours: false }];
  await fight.waitForFunction(() => language && style.size);
  await fight.evaluate(() => { receive = async () => {}; });
  const board = async d => { await fight.evaluate(d => paint.battle(d), d); return fight.locator('#battle').innerText(); };
  const going = await board({ open: true, t: 65000, sides, helpers: ['Ana'] });
  ok('the points of each side, what is left and who helps', /Me\s+30\s+1:0\d\s+Rival\s+10/.test(going) && /Ana/.test(going));
  ok('with its share of the bar', await fight.locator('.bar > *').evaluate(e => e.style.width) === '75%');
  ok('without a time there is no clock', !/\d:\d\d/.test(await board({ open: true, t: null, sides: [...sides, { nick: 'Third', points: 5, ours: false }], helpers: [] })));
  await board({ open: false, t: null, sides, helpers: [] });
  ok('at the end it says who won', await fight.locator('.won').innerText().then(x => x.startsWith('Me')) && await fight.locator('.won').count() === 1);
  ok('and then it leaves', !(await board(null)).trim());
  await fight.close();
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
  await p.locator('#poll-right summary').click();
  await p.selectOption('#poll-right select', { label: '2. Azul' });
  await p.click('#poll-right button');
  await p.waitForFunction(() => document.querySelector('#poll-state').textContent.includes('✅ 2. Azul') && document.querySelector('#poll-right').hidden);
  console.log('ok: a prediction gets its right answer, only once');
  await p.selectOption('#quiz select', 'number');
  await p.click('#quiz button >> nth=0');
  await p.waitForFunction(() => document.querySelector('#quiz').textContent.includes('1 – 100'));
  await p.click('#quiz button:text("End now")');
  await p.waitForFunction(() => /Nobody got it: \d+/.test(document.querySelector('#quiz').textContent));
  await p.click('#quiz button:text("Remove")');
  await p.waitForSelector('#quiz select');
  console.log('ok: a chat game is opened, ended and removed');
  await p.fill('#race input', 'go');
  await p.press('#race input', 'Enter');
  await p.waitForFunction(() => /«go»[^]*Participants: 0/.test(document.querySelector('#race').innerText));
  for (const who of ['Ana', 'Beto']) await fetch(U + '/simulate', { method: 'POST', headers: { 'X-Panel': '1' }, body: JSON.stringify({ kind: 'chat', message: 'go', who }) });
  await p.waitForFunction(() => /Participants: 2/.test(document.querySelector('#race').innerText));
  await p.click('#race button:text("Start the race")');
  await p.waitForFunction(() => document.querySelector('#race').innerText.includes('🏆'), null, { timeout: 25000 });
  console.log('ok: a marble race has a winner');
  await p.fill('#counters .row input', 'Deaths');
  await p.locator('#counters .row input').press('Enter');
  await p.click('[aria-label="One more: Deaths"]');
  await p.waitForFunction(() => document.querySelector('#counters input[type=number]').value === '1');
  // With settings from elsewhere halfway: what is being added must not vanish when they arrive.
  let arrive;
  const halfway = new Promise(r => arrive = r), requested = new Promise(r => p.route('**/config', async route => { r(); await halfway; await route.continue(); }, { times: 1 }));
  await p.evaluate(() => document.activeElement.blur());
  await fetch(U + '/config', { method: 'POST', headers: { 'X-Panel': '1' }, body: JSON.stringify({ like_goal: 777 }) });
  await requested;
  await p.click('#new-gift-goal');
  const arrived = p.waitForResponse(r => r.url().endsWith('/config'));
  arrive();
  await arrived;
  await p.waitForTimeout(200);
  ok('what is being added stays when settings from elsewhere arrive', await p.locator('#gift-goals input').count() === 2);
  await p.fill('#gift-goals input >> nth=0', 'Rose');
  await p.locator('#gift-goals input').nth(0).press('Tab');
  await saved('a goal for a gift', c => c.gift_goals[0]?.gift === 'Rose' && c.gift_goals[0].goal === 50 && c.counters[0].value === 1);
  await go(p, 'settings');
  await p.fill('#profile-name', 'Singing');
  await p.locator('#profile-name').press('Enter');
  await p.waitForSelector('[aria-label="Use: Singing"]');
  await fetch(U + '/config', { method: 'POST', headers: { 'X-Panel': '1' }, body: JSON.stringify({ volume: 31, ignored_users: ['@troll'] }) });
  await p.click('[aria-label="Use: Singing"]');
  await saved('a profile brings back the settings, but nobody who was blocked', c => c.volume !== 31 && c.ignored_users.includes('@troll'));
  await p.click('#notice-button');
  await saved('changing the profile can be undone', c => c.volume === 31 && c.ignored_users.includes('@troll'));
  const beforeReset = await config();
  await p.click('#factory');
  await saved('the default settings come back, but nobody who was blocked', c => c.volume === 100 && !c.gift_goals.length && !c.counters.length && c.ignored_users.includes('@troll'));
  await p.click('#notice-button');
  await saved('and it can be undone', c => JSON.stringify(c) === JSON.stringify(beforeReset));
  await p.evaluate(() => { document.querySelector('#windows-hotkeys').hidden = false; }); // only shown on Windows
  await p.check('[name=hotkeys]');
  const keys = p.locator('#shortcut-skip');
  ok('the usual shortcuts', await keys.inputValue() === 'Ctrl+Alt+S');
  await keys.press('Control+c');
  ok('a shortcut that would leave the computer without copying is refused', /other programs/.test(await p.textContent('#shortcuts-bad')) && await keys.inputValue() === 'Ctrl+Alt+S');
  await keys.press('Control+Alt+p');
  ok('and so is one already used', (await p.textContent('#shortcuts-bad')).includes('Pause'));
  await keys.press('Control+Shift+k');
  await saved('a new shortcut', c => c.shortcuts.skip === 'ctrl+shift+k' && c.shortcuts.pause === 'ctrl+alt+p');
  ok('it says it and keeps the focus', await keys.inputValue() === 'Ctrl+Shift+K' && await keys.evaluate(e => e === document.activeElement) && !await p.textContent('#shortcuts-bad'));
  await p.locator('#shortcut-wheel').press('F9');
  await keys.press('Backspace');
  await saved('one more, and one less', c => c.shortcuts.wheel === 'f9' && !c.shortcuts.skip);
  await p.uncheck('[name=hotkeys]');
  ok('turned off they are out of sight', !await p.locator('#shortcuts').isVisible());
  await fetch(U + '/config', { method: 'POST', headers: { 'X-Panel': '1' }, body: JSON.stringify({ volume: 100, ignored_users: [] }) });
  await go(p, 'activities');
  await p.check('[name="points.enabled"]');
  await saved('points', c => c.points.enabled && c.points.per_diamond > 0);
  await go(p, 'settings');
  await p.fill('[name=username]', 'test');
  await p.press('[name=username]', 'Tab');
  await go(p, 'activities');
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
  const first = p.locator('#points-list li').first(), points = async () => Number((await first.locator('.value').innerText()).replace(/\D/g, ''));
  await first.waitFor();
  await p.fill('#points-search', await first.locator('b').innerText());
  await pause(500);
  const had = await points();
  await p.fill('#points-amount', '100000');
  await first.locator('button').last().click();
  await pause(300);
  ok('points can be given', await points() >= had + 100000);
  ok('the button says how many, and the notice how it ended up', /^\+100[.,]?000$/.test(await first.locator('button').last().innerText()) && /→/.test(await p.innerText('#notice span')));
  await p.click('#notice-button');
  await pause(300);
  ok('giving points can be undone', await points() < had + 100000);

  // ---- A size for each overlay ----
  await go(p, 'overlays');
  const gear = async m => {
    if (!await p.isVisible('#urls')) await p.click('#one-by-one summary');
    await p.click(`#overlay-${m} [aria-expanded]`);
  };
  // A goal that is reached says who helped.
  await fetch(U + '/config', { method: 'POST', headers: { 'X-Panel': '1' }, body: JSON.stringify({ diamond_goal: 1 }) });
  const goals = await open('en-US', 400, 500, '/overlay?m=goals');
  await goals.waitForFunction(() => /🙌 \S/.test(document.body.innerText));
  console.log('ok: a goal that is reached says who helped');
  await goals.close();
  await fetch(U + '/config', { method: 'POST', headers: { 'X-Panel': '1' }, body: JSON.stringify({ diamond_goal: 0 }) });
  // Those that move: off they draw nothing, on they do, and quiet they stop.
  const moving = await Promise.all(['jar', 'fireworks', 'hearts'].map(m => open('en-US', 400, 500, `/overlay?m=${m}`)));
  await pause(500);
  ok('off, the effects draw nothing', !(await Promise.all(moving.map(o => o.locator('canvas, .heart').count()))).some(Boolean));
  await p.click('#one-by-one summary');
  ok('what is off can not be tried', await p.getByRole('button', { name: 'Try: Fireworks' }).isDisabled());
  for (const m of ['jar', 'fireworks', 'hearts']) await p.check(`[name="effects.${m}"]`);
  await gear('fireworks');
  await p.fill('[name="effects.fireworks_from"]', '90000');
  await p.locator('[name="effects.fireworks_from"]').blur();
  await saved('the effects are on', c => c.effects.jar && c.effects.fireworks && c.effects.hearts && c.effects.fireworks_from === 90000);
  await moving[0].waitForSelector('canvas');
  await moving[2].waitForSelector('.hearts', { state: 'attached' });
  const test = d => fetch(U + '/simulate', { method: 'POST', headers: { 'X-Panel': '1' }, body: JSON.stringify(d) });
  await test({ kind: 'gift', gift: 'Lion', count: 3, diamonds: 90000, who: 'Luna' });
  await test({ kind: 'likes', count: 40 });
  await moving[1].waitForFunction(() => /Luna[^]*0,000/.test(document.body.innerText));
  await p.getByRole('button', { name: 'Try: Fireworks' }).click();
  await moving[1].waitForFunction(() => /Test[^]*90,000/.test(document.body.innerText));
  console.log('ok: an effect can be tried');
  await moving[2].waitForSelector('.heart', { state: 'attached' });
  // The live never stops sending gifts: to see it rest, for a moment there are only three.
  await moving[0].evaluate(() => {
    const jar = window.realJar = paint.jar;
    paint.jar = d => jar(d && [1, 2, 3].map(n => ({ n: 1e6 + n, image: '', diamonds: 20 })));
    paint.jar([]);
  });
  await moving[0].waitForFunction(() => items.length === 3);
  await moving[0].waitForFunction(() => still >= 15 || drawings >= SETTLE);
  const places = () => moving[0].evaluate(() => JSON.stringify(items.map(i => [i.x, i.y])));
  const settled = await places(), high = await moving[0].evaluate(() => items.every(i => i.y > innerHeight * .8 && i.y < innerHeight));
  await pause(300);
  ok(`three gifts at the bottom of the jar, and still: ${settled}`, high && settled === await places());
  // Behind another window the browser draws nothing, for as long as it may be: those that come meanwhile fall afterwards.
  await moving[0].evaluate(async () => {
    const real = requestAnimationFrame, held = [];
    window.requestAnimationFrame = f => held.push(f);
    paint.jar = d => realJar(d && [1, 2, 3, 4, 5].map(n => ({ n: 1e6 + n, image: '', diamonds: n === 5 ? 30000 : 1 })));
    paint.jar([]);
    await new Promise(r => setTimeout(r, 5200));
    window.requestAnimationFrame = real;
    held.forEach(f => real(f));
  });
  await moving[0].waitForFunction(() => still >= 15 || drawings >= SETTLE);
  ok('those that came with the window behind another one fall too', await moving[0].evaluate(() => items.length === 5 && items.every(i => i.y > innerHeight * .5)));
  ok('and what is worth more takes more room', await moving[0].evaluate(() => { const [big, rose] = [5, 4].map(n => items.find(i => i.n === 1e6 + n).r); return big > 5 * rose; }));
  for (const m of ['jar', 'fireworks', 'hearts']) await p.uncheck(`[name="effects.${m}"]`);
  await moving[0].waitForFunction(() => !document.querySelector('canvas'));
  await moving[2].waitForFunction(() => !document.querySelector('.heart'));
  for (const o of moving) await o.close();
  // With a slow computer, what was turned on is still being saved when “Try” is pressed.
  await p.route('**/config', async r => { await pause(500); await r.continue(); });
  await p.check('[name="effects.fireworks"]');
  const [tried] = await Promise.all([p.waitForResponse('**/try-effect'), p.getByRole('button', { name: 'Try: Fireworks' }).click()]);
  ok('an effect can be tried right after turning it on', tried.ok());
  await p.unroute('**/config');
  await p.uncheck('[name="effects.fireworks"]');
  const top = await open('en-US', 800, 600, '/overlay?m=likes&view'), letters = () => top.evaluate(() => getComputedStyle(document.body).fontSize);
  await pause(500);
  const normal = parseFloat(await letters());
  const field = name => p.locator(`[name="style.overlays.${name}"]`);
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
  ok('only one editor at a time', await p.locator('#urls .editor').count() === 1);
  ok('and no field is twice', await p.evaluate(() => { const names = fields().map(c => c.name); return names.length === new Set(names).size; }));
  await p.uncheck('#overlay-feed [data-limit]');
  await saved('and that stay', c => !c.style.overlays.feed?.seconds);
  await gear('feed');
  ok('the editor closes', await p.locator('#urls .editor').count() === 0);

  // ---- Ready-made looks ----
  const unreadable = await p.evaluate(() => {
    const parts = c => c[0] === '#' ? [1, 3, 5].map(i => parseInt(c.slice(i, i + 2), 16)) : c.split(' ').map(Number);
    const light = c => parts(c).map(v => (v /= 255) <= .03928 ? v / 12.92 : ((v + .055) / 1.055) ** 2.4).reduce((s, v, i) => s + v * [.2126, .7152, .0722][i], 0);
    const contrast = (a, b) => { const [x, y] = [light(a), light(b)].sort((m, n) => n - m); return (x + .05) / (y + .05); };
    // Text, 4.5 to 1; what is not letters, 3 to 1: WCAG 2.2, level AA.
    return Object.entries(LOOKS).flatMap(([key, l]) => ['text', 'nick', 'gift', 'event', 'accent'].filter(k => contrast(l[k], l.paper) < (k === 'accent' ? 3 : 4.5)).map(k => `${key}.${k}`));
  });
  ok(`every look can be read: ${unreadable}`, unreadable.length === 0);
  await gear('likes');
  await p.check('[name="style.overlays.likes.own_colors"]');
  await p.locator('[name="style.overlays.likes.text_color"]').fill('#123456');
  await saved('an overlay with its own colors', c => c.style.overlays.likes?.text_color === '#123456');
  const wasLike = JSON.stringify((await config()).style), dressed = await open('es-MX', 800, 300, '/overlay?m=goals');
  ok('nothing to go back to yet', await p.locator('#look-undo').isHidden());
  await p.click('#looks [data-look=pastel]');
  await saved('one click changes all of them, the ones with their own colors too', c => c.style.look === 'pastel' && c.style.text_color === '#35264d' && c.style.background === 94 && !c.style.overlays.likes?.own_colors);
  ok('and says which one it is', await p.locator('#looks [aria-pressed=true]').getAttribute('data-look') === 'pastel');
  await dressed.waitForFunction(() => getComputedStyle(document.body).color === 'rgb(53, 38, 77)');
  console.log('ok: the overlay changes without a new link');
  await p.click('#looks [data-look=retro]');
  await saved('and another', c => c.style.look === 'retro');
  await p.click('#look-undo');
  await saved('it can go back to how it was before the first', c => JSON.stringify(c.style) === wasLike);
  await dressed.waitForFunction(() => getComputedStyle(document.body).color === 'rgb(255, 255, 255)');
  await dressed.close();
  await p.click('#overlay-likes .editor > button');
  await saved('and nothing is left behind', c => !c.style.overlays.likes);
  await gear('likes');

  const nameless = await p.evaluate(() => [...document.querySelectorAll('#config input[type=range]')].filter(c => !c.getAttribute('aria-label')).map(c => c.name));
  ok(`a screen reader says what each slider is for: ${nameless}`, nameless.length === 0);

  // ---- The main overlay: several in one link ----
  {
    ok('it goes first, and the rest are folded away under it', await p.evaluate(() => $('#main-overlay').compareDocumentPosition($('#urls')) === Node.DOCUMENT_POSITION_FOLLOWING));
    await p.click('#main-copy');
    await p.waitForFunction(() => document.activeElement === $('#add-layer'));
    console.log('ok: with nothing in it, copying its link goes to what can be added');
    // The points shop needs texts that arrive after the settings: opening the section meanwhile left the page half painted.
    const early = await b.newPage(), broken = [];
    early.on('pageerror', e => broken.push(e.message));
    await early.route('**/phrases?*', async r => { await pause(700); await r.continue(); });
    await early.goto(U + '/#overlays');
    for (const where of ['read', 'overlays', 'activities']) { await early.evaluate(h => { location.hash = h; }, where); await pause(150); }
    await early.waitForFunction(() => savedOne.language);
    ok(`the panel can be used while it loads: ${broken}`, !broken.length);
    await early.close();
    ok('a scene starts empty', await p.locator('.piece').count() === 0);
    ok('what TikTok covers has its name', (await p.locator('.stage .covered').allInnerTexts()).join() === 'Profile,Cut off,Cut off,TikTok chat,Buttons');
    await p.uncheck('#shaded');
    ok('and it can go away', !await p.locator('.stage .covered').first().isVisible());
    await p.check('#shaded');
    for (const m of ['feed', 'viewers', 'raffle', 'alerts']) await p.selectOption('#add-layer', m);
    await saved('what is added has a place, and nothing covers anything', c => {
      const all = Object.values(c.scene.places);
      return all.length === 4 && all.every((a, i) => all.slice(i + 1).every(b => a.x + a.wide <= b.x || b.x + b.wide <= a.x || a.y + a.tall <= b.y || b.y + b.tall <= a.y));
    });
    // The last one no longer fits.
    const seen = Object.entries((await config()).scene.places).filter(([m, a]) => m !== 'alerts' && !(a.x >= 7 && a.x + a.wide <= 93 && a.y >= 9 && a.y + a.tall <= 70));
    ok(`nor is it where TikTok writes: ${JSON.stringify(seen)}`, seen.length === 0);
    const together = await open('en-US', 1080, 1920, '/overlay?m=scene'), asked = new Set();
    await together.waitForFunction(() => /Ana|Beto/.test(frames.feed?.document.body?.innerText) && /\d/.test(frames.viewers?.document.body?.innerText));
    together.on('request', r => r.url().includes('/state?') && asked.add(new URL(r.url()).searchParams.get('m')));
    await pause(1600);
    ok(`one page asks for all of them: ${[...asked]}`, asked.size === 1 && asked.has('scene'));
    // What is inside grows with its box.
    const letters = () => together.evaluate(() => parseFloat(frames.viewers.document.documentElement.style.getPropertyValue('--size')));
    const usual = await letters();
    await together.evaluate(() => { const f = frameOf('viewers'); f.style.width = '80%'; f.style.height = '30%'; });
    await together.waitForFunction(s => parseFloat(frames.viewers.document.documentElement.style.getPropertyValue('--size')) > s * 1.4, usual);
    console.log(`ok: with a larger box the letters grow, from ${usual} to ${await letters()} px`);
    await together.evaluate(() => { const f = frameOf('viewers'); f.style.width = '20%'; f.style.height = '6%'; });
    await together.waitForFunction(s => parseFloat(frames.viewers.document.documentElement.style.getPropertyValue('--size')) < s * .7, usual);
    console.log(`ok: and with a smaller one they shrink, to ${await letters()} px`);
    // Whoever has nothing to show is not even loaded. It wakes up for what comes, and goes back to sleep.
    const loaded = m => together.evaluate(m => !!frames[m], m);
    const send = (where, d) => fetch(U + where, { method: 'POST', headers: { 'X-Panel': '1' }, body: JSON.stringify(d ?? {}) });
    await send('/raffle-remove');
    await pause(800);
    await together.reload();
    await together.waitForFunction(() => frames.feed?.document.body?.innerText);
    ok(`what has nothing to show is asleep: ${await together.evaluate(() => Object.keys(tell))}`, !await loaded('raffle'));
    await send('/raffle', { word: 'yo' });
    await together.waitForFunction(() => frames.raffle?.document.body?.innerText.includes('yo'));
    await send('/simulate', { kind: 'follow', who: 'Zoe' });
    await together.waitForFunction(() => frames.alerts?.document.body?.innerText.includes('Zoe'));
    await send('/raffle-remove');
    await together.waitForFunction(() => frames.raffle && frames.raffle.resting());
    await together.waitForFunction(() => { quiet.raffle = -1e9; rest(); return !frames.raffle; });
    ok('the one on screen does not sleep', await loaded('feed'));
    // These are called like functions of the page.
    const names = ['song', 'wheel', 'credits'];
    const { scene } = await config();
    await send('/config', { scene: { ...scene, places: { ...scene.places, ...Object.fromEntries(names.map(m => [m, { x: 0, y: 0, wide: 10, tall: 10 }])) } } });
    await together.waitForFunction(names => names.every(m => m in places), names);
    await together.evaluate(names => names.forEach(loadFrame), names);
    await together.waitForFunction(names => names.every(m => frameOf(m)?.contentWindow.resting && tell[m]), names);
    ok('all of them can sleep', await together.evaluate(names => { for (const m of names) quiet[m] = -1e9; rest(); return names.every(m => !frameOf(m)); }, names));
    await send('/config', { scene });
    await together.waitForFunction(() => !Object.keys(places).includes('song'));
    await send('/raffle', { word: 'otra yo' });
    await together.waitForFunction(() => frames.raffle?.document.body?.innerText.includes('otra')); // left open: it is looked at again further down
    const inScene = m => together.evaluate(m => { const r = document.querySelector(`iframe[name=${m}]`).getBoundingClientRect(); return [r.x / innerWidth, r.y / innerHeight, r.width / innerWidth].map(n => Math.round(100 * n)); }, m);
    await p.locator('.piece[data-m=viewers]').click();
    const slider = k => p.getByRole('slider', { name: { wide: 'Wide', x: 'Left', y: 'Top' }[k] });
    await slider('wide').press('End');
    await saved('the keyboard makes it wider, without leaving the scene', c => c.scene.places.viewers.wide === 100 && c.scene.places.viewers.x === 0);
    await slider('wide').fill('40');
    await saved('and narrower', c => c.scene.places.viewers.wide === 40);
    const area = await p.locator('.stage').boundingBox();
    const dragBy = async (x, y, dx, dy) => {
      await p.mouse.move(x, y);
      await p.mouse.down();
      await p.mouse.move(x + dx * area.width / 100, y + dy * area.height / 100, { steps: 4 });
      await p.mouse.up();
    };
    // The frame is around what is seen, here and in the live, and not around its room: with empty space, it would not get to the edges.
    const shownAt = (page, m) => page.evaluate(m => {
      const f = document.querySelector(`iframe[name=${m}]`), o = f.getBoundingClientRect(), r = f.contentDocument.getElementById(m).getBoundingClientRect();
      return [(o.x + r.x) / innerWidth, (o.y + r.y) / innerHeight, r.width / innerWidth, r.height / innerHeight].map(n => 100 * n);
    }, m);
    const frameAt = m => p.locator(`.piece[data-m=${m}]`).evaluate(e => ['left', 'top', 'width', 'height'].map(k => parseFloat(e.style[k])));
    /** Until the live agrees. */
    const ends = async (what, m, right) => {
      let now, frame;
      for (let i = 0; i < 40; i++) {
        [now, frame] = [await shownAt(together, m), await frameAt(m)];
        if (right(now) && now.every((n, k) => Math.abs(n - frame[k]) < 1)) return console.log('ok: ' + what);
        await pause(150);
      }
      ok(`${what}: ${now} in the live, ${frame} in the panel`, false);
    };
    const close = (a, b, far = 1.6) => Math.abs(a - b) <= far;
    const high = Number(await slider('y').inputValue());
    await slider('y').press('ArrowRight');
    await ends('and moves it', 'viewers', ([, y]) => close(y, high + 1, .6));
    await slider('x').press('End');
    await ends('up to the edge', 'viewers', ([x, , wide]) => close(x + wide, 100));
    await p.selectOption('#add-layer', 'gifters');
    for (const m of ['viewers', 'gifters']) {
      await together.waitForFunction(m => frameOf(m)?.contentDocument.getElementById(m)?.childNodes.length, m);
      const piece = p.locator(`.piece[data-m=${m}]`), middle = async () => { const r = await piece.boundingBox(); return [r.x + r.width / 2, r.y + r.height / 2]; };
      await p.click(`#layers [data-layer=${m}][data-act=choose]`);
      await piece.scrollIntoViewIfNeeded();
      Object.assign(area, await p.locator('.stage').boundingBox());
      await dragBy(...await middle(), 100, 100);
      await ends(`${m} gets to the right and to the bottom`, m, ([x, y, wide, tall]) => close(x + wide, 100) && close(y + tall, 100));
      await dragBy(...await middle(), -100, -100);
      await ends(`${m} gets to the left and to the top`, m, ([x, y]) => close(x, 0) && close(y, 0));
      await dragBy(...await middle(), 30, 20);
      await ends(`${m} stays where it is left`, m, ([x, y]) => close(x, 31) && close(y, 20.6));
      const was = await shownAt(together, m), corner = await piece.locator('i[data-side=se]').boundingBox();
      await dragBy(corner.x + corner.width / 2, corner.y + corner.height / 2, was[2] * .4, was[3] * .4);
      await ends(`${m} grows by a corner, and the opposite one stays`, m, ([x, y, wide, tall]) => close(x, was[0]) && close(y, was[1]) && close(wide, was[2] * 1.4, 4) && close(tall, was[3] * 1.4, 4));
      await p.waitForFunction(() => essence(config.scene) === essence(savedOne.scene));
      const full = (await shownAt(together, m))[2] / ((await config()).scene.places[m].wide - 2400 / 1080);
      ok(`${m} can be stretched by a side only if it takes all of its room: ${full.toFixed(2)}`, await piece.locator('i[data-side=e]').isVisible() === full > .96);
    }
    // A picture that arrives late, letters that finish loading: what is seen changes size without a new piece of data.
    const late = await p.evaluate(async () => {
      const f = [...stage.querySelector('iframe').contentDocument.querySelectorAll('iframe')].find(f => f.name === 'gifters');
      f.contentDocument.getElementById('gifters').style.paddingRight = '90px';
      for (let i = 0; i < 5; i++) await new Promise(requestAnimationFrame);
      return Math.abs(parseFloat(document.querySelector('.piece[data-m=gifters]').style.width) - shownAt('gifters').wide);
    });
    ok(`the frame follows what changes size by itself: ${late.toFixed(2)}`, late < .5);
    await p.locator('#layers .chosen').getByRole('button', { name: 'Remove' }).click();
    await saved('and it is taken out', c => !c.scene.places.gifters);
    // The chat uses all of its room: by each corner and each side, the opposite one stays where it was.
    const chatWas = (await config()).scene.places.feed;
    await p.evaluate(() => { Object.assign(config.scene.places.feed, { x: 25, y: 40, wide: 40, tall: 20 }); chooseLayer('feed'); return save(); });
    const piece = p.locator('.piece[data-m=feed]');
    await piece.scrollIntoViewIfNeeded();
    Object.assign(area, await p.locator('.stage').boundingBox());
    for (const [side, dx, dy] of [['nw', -.1, -.05], ['s', 0, .1], ['e', -.08, 0], ['n', 0, .06], ['w', .05, 0], ['se', .06, .05], ['ne', -.05, -.04], ['sw', -.06, .04]]) {
      const was = (await config()).scene.places.feed, grab = await piece.locator(`i[data-side=${side}]`).boundingBox(), x = grab.x + grab.width / 2, y = grab.y + grab.height / 2;
      await p.mouse.move(x, y);
      await p.mouse.down();
      await p.mouse.move(x + dx * area.width, y + dy * area.height, { steps: 4 });
      await p.mouse.up();
      const near = (a, b) => Math.abs(a - b) <= 1, [left, top] = [side.includes('w') ? 100 * dx : 0, side.includes('n') ? 100 * dy : 0];
      const wide = (side.includes('e') ? 100 * dx : 0) - left, tall = (side.includes('s') ? 100 * dy : 0) - top;
      await saved(`stretched by ${side}`, ({ scene: { places: { feed: v } } }) => near(v.x, was.x + left) && near(v.y, was.y + top) && near(v.wide, was.wide + wide) && near(v.tall, was.tall + tall)
        && (left || v.x === was.x) && (top || v.y === was.y) && JSON.stringify(v) !== JSON.stringify(was));
    }
    await p.evaluate(was => { config.scene.places.feed = was; Object.assign(config.scene.places.viewers, { x: 50, y: 42, wide: 40, tall: 10 }); paint(); return save(); }, chatWas);
    await pause(1000);
    ok('it moves on screen without a new link', Math.abs((await inScene('viewers'))[0] - 50) <= 1);
    const size = () => together.evaluate(() => parseFloat(frames.viewers.getComputedStyle(frames.viewers.document.body).fontSize)), whole = await size();
    await together.setViewportSize({ width: 540, height: 960 });
    await pause(300);
    ok('its letters follow the size of the source', Math.abs(await size() * 2 - whole) < 0.1);
    // The layers: the first one in the list is in front, here and in the live.
    const layer = (m, what) => p.click(`#layers [data-layer=${m}][data-act=${what}]`), height = m => together.evaluate(m => Number(frameOf(m)?.style.zIndex), m);
    await p.selectOption('#add-layer', 'credits');
    await saved('what is added goes in front', c => c.scene.order[0] === 'credits' && c.scene.places.credits.wide === 86);
    await p.frameLocator('.stage iframe').frameLocator('iframe[name=credits]').getByText('Ana').waitFor();
    console.log('ok: and the preview shows an example of it');
    for (let i = 0; i < 4; i++) await layer('credits', 'backward');
    await saved('with a button it goes to the back', c => c.scene.order.at(-1) === 'credits');
    ok('the keyboard keeps its place', await p.evaluate(() => document.activeElement.dataset.layer === 'credits'));
    await layer('feed', 'choose');
    const onTop = m => p.locator(`.piece[data-m=${m}]`).evaluate(e => { const r = e.getBoundingClientRect(); return document.elementFromPoint(r.x + r.width / 2, r.y + r.height / 2)?.closest('.piece') === e; });
    await layer('credits', 'choose');
    ok('the chosen one can be dragged even if it is under others', await onTop('credits'));
    const under = await p.locator('.piece[data-m=feed]').boundingBox();
    await p.mouse.click(under.x + under.width / 2, under.y + under.height / 2);
    ok('pressing the picture chooses the one that is seen there', await p.locator('.piece[data-m=feed]').getAttribute('aria-pressed') === 'true');
    await p.locator('#layers').evaluate(e => e.scrollIntoView({ block: 'center' }));
    const grip = await p.locator('#layers li[data-layer=feed] .handle').boundingBox(), top = await p.locator('#layers li').first().boundingBox();
    await p.mouse.move(grip.x + 10, grip.y + 10);
    await p.mouse.down();
    await p.mouse.move(grip.x + 10, top.y + 4, { steps: 12 });
    await p.mouse.up();
    await saved('and by dragging it, to the front', c => c.scene.order[0] === 'feed');
    await pause(1200);
    ok('the live follows the same order', await height('feed') > await height('viewers'));
    const from = (await config()).scene.places.feed.y;
    await p.locator('.piece[data-m=feed]').press('Shift+ArrowDown');
    await p.locator('.piece[data-m=feed]').press('ArrowUp');
    await saved('the arrows move it, and further with Shift', c => c.scene.places.feed.y === from + 9);
    await layer('viewers', 'hide');
    await saved('one can be hidden without losing its place', c => c.scene.places.viewers.hidden && c.scene.places.viewers.wide === 40);
    await together.waitForFunction(() => !frames.viewers);
    ok('hidden, it is not even in the live', await p.locator('.piece[data-m=viewers]').count() === 0);
    for (const m of ['credits', 'viewers']) {
      await layer(m, 'choose');
      await p.locator('#layers .chosen').getByRole('button', { name: 'Remove' }).click();
      await saved(`${m} is taken out`, c => !c.scene.places[m] && !c.scene.order.includes(m));
    }
    await p.click('#notice-button');
    await saved('and it can be undone', c => c.scene.places.viewers?.hidden && c.scene.order.includes('viewers'));
    await layer('viewers', 'choose');
    await p.locator('#layers .chosen').getByRole('button', { name: 'Remove' }).click();
    await saved('taking one out', c => !c.scene.places.viewers);
    await together.waitForFunction(() => !frames.viewers && frames.feed);
    await p.selectOption('[name="scene.shape"]', 'wide');
    await saved('in the other shape they are placed again', c => c.scene.shape === 'wide' && Object.keys(c.scene.places).length === 3);
    await together.close();
    await go(p, 'read');
    ok('its picture does not stay at work', await p.locator('.stage').count() === 0);
  }

  // ---- Copy and restore ----
  await go(p, 'settings');
  const choose = text => p.click(`#copy button:has-text("${text}")`);
  const saveCopy = async (option, share) => {
    await p.click('#backup');
    if (share) await p.uncheck('#copy input');
    const [download] = await Promise.all([p.waitForEvent('download'), choose(option)]);
    const to = path.join(folder, `${option}-${!!share}-${download.suggestedFilename()}`);
    await download.saveAs(to);
    await p.waitForSelector('#copy', { state: 'hidden' });
    return to;
  };
  const restoreCopy = async (from, option) => {
    await p.setInputFiles('#restore-file', from);
    await choose(option);
    await p.waitForSelector('#copy', { state: 'hidden' });
  };
  const before = await config();
  const inApp = async f => Buffer.from(await fetch(`${U}/files/${f}`).then(r => r.ok ? r.arrayBuffer() : new ArrayBuffer(0)));
  const alone = await saveCopy('Export');
  ok('without files, the copy is only the settings', alone.endsWith('.json') && JSON.parse(fs.readFileSync(alone)).config.username === before.username);
  await go(p, 'activities');
  await p.uncheck('[name="points.enabled"]');
  await saved('something changes', c => !c.points.enabled);
  await go(p, 'settings');
  await restoreCopy(alone, 'Import');
  await saved('and the copy brings everything back', c => JSON.stringify(c) === JSON.stringify(before));
  // With the files: those that are used and one that is not.
  const other = Buffer.concat([sound.subarray(0, 44), Buffer.alloc(1600, 7)]);
  for (const [name, data] of [['pipe.wav', sound], ['alone.wav', other], ['photo.png', image]]) { const r = await post('/file?name=' + name, data); assert(r.ok, `${name}: ${r.status} ${await r.text()}`); }
  await post('/config', JSON.stringify({ rules: [{ when: 'gift', min: 10, sounds: { files: ['a-pipe.wav', ':bell'] }, image: 'a-photo.png', seconds: 5 }] }));
  await p.reload();
  await go(p, 'settings');
  const withFiles = await config(), all = await saveCopy('Everything'), shared = await saveCopy('Everything', true), sharedAlone = await saveCopy('Only the settings', true);
  const python = code => require('child_process').execFileSync('python3', ['-c', 'import sys,zipfile\nz=zipfile.ZipFile(sys.argv[1])\n' + code, all], { encoding: 'utf8' }).trim();
  const found = python('print(z.testzip(), *sorted(z.namelist()))');
  ok(`any program opens the copy: ${found}`, found === 'None files/a-alone.wav files/a-photo.png files/a-pipe.wav settings.json');
  const text = fs.readFileSync(sharedAlone, 'utf8');
  ok('without personal information, it does not say who it is from', !JSON.parse(text).config && !JSON.parse(text).points && !text.includes(before.username) && text.includes('a-pipe.wav'));
  ok('and only takes the files that its rules use', !fs.readFileSync(shared).includes('a-alone.wav') && fs.readFileSync(shared).includes('a-photo.png'));
  // Another program may pack it again, compressed and inside a folder.
  const again = path.join(folder, 'again.zip');
  python(`o=zipfile.ZipFile(${JSON.stringify(again)},'w',zipfile.ZIP_DEFLATED)\nfor n in z.namelist(): o.writestr('my copy/'+n,z.read(n))\no.close()`);
  for (const f of ['a-pipe.wav', 'a-alone.wav', 'a-photo.png']) await post('/file-delete', JSON.stringify({ name: f }));
  await post('/config', JSON.stringify({ rules: [] }));
  await p.reload();
  await go(p, 'settings');
  await restoreCopy(all, 'Only the settings');
  await saved('only the settings come back if that is what is chosen', c => JSON.stringify(c) === JSON.stringify(withFiles));
  ok('and it says which files are missing', /: pipe\.wav, photo\.png$/.test(await p.textContent('#notice')) && !(await inApp('a-pipe.wav')).length);
  await restoreCopy(again, 'Everything');
  ok('or everything, just as it was', (await inApp('a-pipe.wav')).equals(sound) && (await inApp('a-alone.wav')).equals(other) && (await inApp('a-photo.png')).equals(image));
  // Someone else's, over what is here: nothing of whoever receives it is lost.
  await post('/file?name=pipe.wav', other);
  await post('/config', JSON.stringify({ username: 'receiver', rules: [], ignored_users: ['troll'] }));
  await p.reload();
  await go(p, 'settings');
  await restoreCopy(shared, 'Everything');
  await saved('the one from someone else respects who receives it', c => c.username === 'receiver' && c.ignored_users.join() === 'troll' && c.rules[0]?.sounds.files.join() === 'a-pipe-2.wav,:bell' && c.rules[0].image === 'a-photo.png');
  ok('and does not write over a file with the same name', (await inApp('a-pipe.wav')).equals(other) && (await inApp('a-pipe-2.wav')).equals(sound));
  const damaged = fs.readFileSync(all);
  damaged[damaged.indexOf('files/a-pipe.wav') + 100] ^= 255;
  fs.writeFileSync(again, damaged);
  await restoreCopy(again, 'Everything');
  ok('a damaged copy changes nothing', /damaged/.test(await p.textContent('#notice')) && (await config()).username === 'receiver');
  await p.setInputFiles('#restore-file', { name: 'x.zip', mimeType: 'application/zip', buffer: Buffer.from('nothing') });
  await p.waitForFunction(() => /not a copy/.test(document.querySelector('#notice').textContent));
  for (const f of ['a-pipe.wav', 'a-pipe-2.wav', 'a-alone.wav', 'a-photo.png']) await post('/file-delete', JSON.stringify({ name: f }));
  await post('/config', JSON.stringify(before));
  await p.reload();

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

  // ---- Streamer.bot: from the rule to its actions ----
  const bot = spawn('python3', [path.join(ROOT, 'tests/fake_streamerbot.py'), 8090, 'clave']);
  children.push(bot);
  let asked = '';
  bot.stdout.on('data', d => asked += d);
  await pause(400);
  await go(p, 'alerts');
  await p.click('#new-rule');
  await pause(120);
  const last = p.locator('#rules > :last-child');
  await last.locator('.more summary').click();
  await last.locator('[data-add=streamerbot]').click();
  await pause(120);
  await last.locator('[data-action=streamerbot] button', { hasText: 'Connect Streamer.bot' }).click();
  ok('the rule leads to where it is connected', await p.locator('#streamerbot-connect').evaluate(e => e === document.activeElement));
  await p.fill('[name=streamerbot_address]', 'ws://127.0.0.1:8090/');
  await p.fill('#streamerbot-password', 'clave');
  await p.click('#streamerbot-connect');
  await p.waitForFunction(() => document.querySelector('#streamerbot-actions').textContent.includes('Rain of hearts'));
  ok('the password is not left in sight', await p.inputValue('#streamerbot-password') === '' && await p.getAttribute('#streamerbot-password', 'placeholder') !== '');
  ok('its actions are suggested', (await p.locator('#streamerbot-list option').evaluateAll(o => o.map(x => x.value))).join() === 'Alarm,Rain of hearts,Thank you');
  await last.locator('[data-key=when]').selectOption('follow');
  await pause(200);
  await last.locator('[data-key=streamerbot]').fill('Alarm');
  await last.locator('[data-key=streamerbot]').blur();
  await saved('the action of the rule', c => c.rules.at(-1).streamerbot === 'Alarm' && c.streamerbot_address === '127.0.0.1:8090');
  await last.locator('button', { hasText: 'Test' }).click();
  for (let i = 0; i < 40 && !asked.includes('Alarm {'); i++) await pause(50);
  ok('testing the rule runs it, with its data', asked.includes('Alarm {') && asked.includes('"nick": "Test"') && asked.includes('"roles_follow": true'));

  // ---- Everything in Spanish: nothing left in English ----
  const spanish = await open('es-MX', 1366, 900, '/');
  await go(spanish, 'settings');
  await spanish.selectOption('#ui_language', 'es');
  await pause(900);
  const missing = await spanish.evaluate(known => {
    const seen = new Set(), nodes = document.createTreeWalker(document.body, NodeFilter.SHOW_TEXT);
    while (nodes.nextNode()) if (!nodes.currentNode.parentNode.closest('script, style, #feed')) seen.add(nodes.currentNode.data.trim());
    for (const e of document.querySelectorAll('[aria-label], [title], [placeholder]')) for (const a of ['aria-label', 'title', 'placeholder']) seen.add(e.getAttribute(a));
    return known.filter(k => seen.has(k));
  }, Object.entries(texts).filter(([en, es]) => en !== es && !Object.values(texts).includes(en)).map(([en]) => en));
  ok(`no English text in the Spanish panel ${missing}`, missing.length === 0);
  // And what nobody translated yet, in the pages as they are written and in the tables of names, of which only some are on screen.
  const SAME = /^(OBS|TikTok|VTuber|VTube Studio|Minecraft|Streamer\.bot|Spotify|Cenzontle Live|TikTok LIVE Studio|RCON|CSS|Client ID|Webhook|Stream Deck:|Segoe UI|Audio|ABCD-EFGH|\.nick .*)$/;
  const untranslated = await spanish.evaluate(async () => {
    const found = new Set();
    for (const page of ['/', '/mobile']) {
      const d = new DOMParser().parseFromString(await (await fetch(page)).text(), 'text/html'), nodes = d.createTreeWalker(d.body, NodeFilter.SHOW_TEXT);
      while (nodes.nextNode()) if (!nodes.currentNode.parentNode.closest('script, style, code')) found.add(nodes.currentNode.data.trim());
      for (const a of ['placeholder', 'aria-label', 'data-confirm', 'data-empty', 'title']) for (const e of d.querySelectorAll(`[${a}]`)) found.add(e.getAttribute(a));
    }
    const names = [SOUNDS, LEVELS, SIMULATED, QUALITIES, WHEN, IN_OBS, GROUPS, SHORTCUTS, OVERLAYS, QUIZZES, WHAT_IT_IS, ...Object.values(KINDS)].flatMap(x => Object.values(x));
    for (const n of [...names, ...Object.values(ACTIONS).map(a => a.name), ...[...Object.values(OBS_LIST), ...Object.values(MOMENTS)].map(l => l[0]), ...Object.values(OBS_PHASES).map(f => f[1])]) found.add(n);
    return [...found].filter(x => typeof x !== 'string' || /\p{L}{2}/u.test(x) && !(x in TEXTS));
  });
  ok(`everything has its translation ${JSON.stringify(untranslated.filter(x => !SAME.test(x)))}`, untranslated.every(x => SAME.test(x)));

  // ---- On a phone ----
  for (const locale of ['en-US', 'es-MX']) {
    const m = await open(locale, 360, 800, '/mobile');
    for (const section of ['voice', 'activities', 'more', 'live']) {
      await m.evaluate(s => { location.hash = s; }, section);
      await pause(200);
      await fits(`${locale} /mobile#${section}`, m);
    }
    for (const section of ['read', 'voice', 'phrases', 'gifts', 'alerts', 'activities', 'songs', 'overlays', 'vtuber', 'history-page', 'settings']) {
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

  // ---- Remote control: from the computer to the phone ----
  {
    const post = path => fetch(U + path, { method: 'POST', headers: { 'X-Panel': '1' } }), way = async () => (await fetch(U + '/remote-control')).json();
    ok('the remote control is closed until someone asks for it', !(await way()).on && await fetch(`http://127.0.0.1:${PORT + 1}/`).then(() => false, () => true));
    const p = await open('es-MX', 1366, 900, '/#settings');
    await p.getByLabel('Controlar esta app desde mi celular').check();
    await p.waitForFunction(() => !document.querySelector('#remote-way').hidden || !document.querySelector('#remote-alone').hidden);
    let { address, code, drawing } = await way();
    ok('the code has two halves', /^[A-Z2-9]{4}-[A-Z2-9]{4}$/.test(code));
    // Without a network there is nowhere to connect to, and it says so.
    ok('how to connect is on screen', address ? drawing.startsWith('M0 0h7') && await p.getByText(address).isVisible() && await p.getByText(code).isVisible() : await p.locator('#remote-alone').isVisible());
    if (process.env.CAPTURES) await p.locator('#remote').screenshot({ path: path.join(process.env.CAPTURES, 'remote.png') });
    await p.reload();
    await p.locator('#remote-switch').waitFor();
    await p.waitForFunction(() => document.querySelector('#remote-on').checked);
    ok('the next time it stays hidden until asked for: the panel may be on the live', !await p.locator('#remote-way').isVisible() && !(await p.locator('#remote-alone').isVisible() && address));

    const DOOR = `http://127.0.0.1:${PORT + 1}`, link = () => `${DOOR}/remote#${code.replace('-', '')}`;
    const phone = async (address, userAgent) => {
      const m = await b.newPage({ viewport: { width: 360, height: 800 }, locale: 'es-MX', hasTouch: true, userAgent });
      m.setDefaultTimeout(6000);
      m.on('dialog', d => d.accept());
      m.on('pageerror', e => errors.push(`${address}: ${e.message}`));
      await m.goto(address);
      return m;
    };
    const m = await phone(link());
    await m.waitForURL(DOOR + '/mobile');
    await m.locator('#feed').waitFor();
    await m.waitForFunction(() => config);
    ok('the link of the drawing opens the phone view', await m.evaluate(() => environment.remote && !location.hash));
    ok('a tap by mistake can not take the voice away', !await m.locator('#listen').isVisible());
    const muted = async () => (await (await fetch(U + '/panel')).json()).muted, before = await muted();
    await m.getByRole('button', { name: 'Silenciar' }).click();
    for (let i = 0; i < 40 && await muted() === before; i++) await pause(50);
    ok('the phone controls the app', await muted() !== before);
    await m.getByRole('button', { name: 'Silenciar' }).click();
    ok('the phone does not decide who comes in', !await m.evaluate(() => fetch('/remote-control').then(r => r.ok)) && !await m.evaluate(() => fetch('/remote-off', { method: 'POST', headers: { 'X-Panel': '1' } }).then(r => r.ok)));

    const stranger = await phone(DOOR);
    await stranger.getByLabel('Código').fill('aaaa-aaaa');
    await stranger.getByRole('button', { name: 'Entrar' }).click();
    await stranger.getByText('Ese no es el código.').waitFor();
    console.log('ok: a wrong code is explained');
    if (process.env.CAPTURES) await stranger.screenshot({ path: path.join(process.env.CAPTURES, 'remote-code.png') });

    if (address) {
      await p.getByRole('button', { name: 'Ver cómo conectarlo' }).click();
      await p.getByRole('button', { name: 'Cambiar el código' }).click();
      await p.waitForFunction(old => document.querySelector('#remote-code').textContent !== old, code);
    } else await post('/remote-code');
    const previous = code;
    ({ code } = await way());
    ok('the code changes', code !== previous);
    await m.getByLabel('Código').waitFor({ timeout: 25000 });
    console.log('ok: whoever was in has to type the new code');
    await stranger.getByLabel('Código').fill(' ' + code.toLowerCase() + ' ');
    await stranger.getByRole('button', { name: 'Entrar' }).click();
    await stranger.waitForURL(DOOR + '/mobile');
    console.log('ok: it is typed in any way');

    const app = await phone(link(), 'Mozilla/5.0 (Linux; Android 15) CenzontleLive');
    await app.waitForURL(DOOR + '/mobile');
    await app.evaluate(() => { location.hash = 'more'; });
    ok('in the Android app there is a way back', await app.getByRole('button', { name: 'Dejar de controlar la computadora' }).isVisible());

    await p.getByLabel('Controlar esta app desde mi celular').uncheck();
    for (let i = 0; i < 40 && (await way()).on; i++) await pause(50);
    ok('off, nobody answers any more', await fetch(DOOR).then(() => false, () => true));
    await Promise.all([p, m, stranger, app].map(x => x.close()));
  }

  // ---- Alone on an Android phone: nothing that needs an overlay, and a way to control the computer ----
  {
    const m = await b.newPage({ viewport: { width: 360, height: 800 }, locale: 'es-MX', hasTouch: true });
    m.setDefaultTimeout(6000);
    m.on('dialog', d => d.accept());
    m.on('pageerror', e => errors.push(`android: ${e.message}`));
    await m.route('**/config', async r => {
      if (r.request().method() !== 'GET') return r.continue();
      const answer = await r.fetch(), d = await answer.json();
      Object.assign(d, { android: true, no_speakers: true, can_remote: false, can_quit: false });
      d.config.username = '';
      for (const own of Object.values(d.config.platforms)) own.channel = '';
      return r.fulfill({ response: answer, json: d });
    });
    await m.route('**/computers', r => r.fulfill({ json: [{ name: 'SALA', address: '192.168.1.5:8766' }] }));
    const gone = [];
    await m.route('**/control?*', r => { gone.push(r.request().url()); return r.fulfill({ contentType: 'text/html', body: 'the app takes it from here' }); });
    await m.goto(U + '/mobile#activities');
    await m.waitForFunction(() => config);
    const seen = () => m.locator('#activities h2:visible').allTextContents();
    assert.deepStrictEqual((await seen()).map(x => x.trim()), ['Dinámicas', 'Canciones', 'Sorteo', 'Juegos de chat']);
    ok('only the game that is said aloud', await m.evaluate(() => [...whichQuiz.options].filter(o => !o.disabled).map(o => o.value).join() === 'questions'));
    await m.evaluate(() => { location.hash = 'live'; });
    if (process.env.CAPTURES) await m.screenshot({ path: path.join(process.env.CAPTURES, 'android-start.png') });
    await m.getByRole('link', { name: 'Controlar mi computadora desde aquí' }).click();
    const sheet = m.frameLocator('#sheet');
    await sheet.getByRole('button', { name: 'Buscar mi computadora' }).click();
    await sheet.getByRole('button', { name: 'SALA' }).waitFor();
    ok('the only one found is chosen', await sheet.locator('#remote-to').inputValue() === '192.168.1.5:8766');
    if (process.env.CAPTURES) await m.screenshot({ path: path.join(process.env.CAPTURES, 'android-remote.png') });
    await sheet.locator('#remote-with').fill('ABCD-EFGH');
    await sheet.getByRole('button', { name: 'Controlar mi computadora' }).click();
    await m.waitForURL('**/control?*');
    ok('the app learns where to go', gone.length === 1 && m.url() === U + '/control?to=192.168.1.5:8766#ABCD-EFGH');
    await m.goto(U + '/#activities');
    await m.waitForFunction(() => document.body.classList.contains('on-phone'));
    ok('nor in the settings of the games', (await m.locator('[data-page=activities] h3:visible').allTextContents()).every(x => !/Cronómetro|Encuesta|Contadores|Ruleta|Duelo|Subasta|canicas/.test(x)));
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

  // ---- Two panels at once: neither undoes what the other one saves ----
  {
    const [one, two] = [await open('en-US', 1366, 900, '/#phrases'), await open('en-US', 1366, 900, '/#phrases')], before = await config();
    const write = async (p, name, text) => { await p.fill(`[name="${name}"]`, text); await p.locator(`[name="${name}"]`).press('Tab'); };
    await one.locator('[name="phrases.follow"]').focus(); // someone typing does not see what arrives
    await write(two, 'phrases.share', 'Two {nick}');
    await saved('the second panel saves', c => c.phrases.share === 'Two {nick}');
    await pause(400);
    await write(one, 'phrases.follow', 'One {nick}');
    await saved('the first one saves without undoing it', c => c.phrases.follow === 'One {nick}' && c.phrases.share === 'Two {nick}');
    await one.waitForFunction(() => document.querySelector('[name="phrases.share"]').value === 'Two {nick}');
    console.log('ok: and then shows it');
    const words = p => p.locator('[data-list=blocked_words] input').first();
    for (const p of [one, two]) await go(p, 'read');
    await words(one).focus();
    await words(two).fill('Second');
    await words(two).press('Enter');
    await saved('a word from the second', c => c.blocked_words.length === before.blocked_words.length + 1);
    await pause(400);
    await words(one).fill('first');
    await words(one).press('Enter');
    await saved('and one from the first', c => c.blocked_words.length === before.blocked_words.length + 2);
    await fetch(U + '/config', { method: 'POST', headers: { 'X-Panel': '1' }, body: JSON.stringify({ phrases: before.phrases, blocked_words: before.blocked_words }) });
    await one.close();
    await two.close();
  }

  // ---- Another username while following a live ----
  {
    const p = await open('en-US', 1366, 900, '/#accounts'), button = () => p.textContent('#connection');
    ok('while following, the button disconnects', /Disconnect/.test(await button()));
    await p.locator('[name=username]').fill('another');
    ok('with another username typed, it connects', /^Connect$/.test(await button()));
    await p.locator('[name=username]').fill('test');
    ok('and with the same one it disconnects again', /Disconnect/.test(await button()));
    await p.close();
  }

  // ---- My accounts: one for each platform, with its voice and who is read ----
  {
    await fetch(U + '/config', { method: 'POST', headers: { 'X-Panel': '1' }, body: JSON.stringify({ username: 'test' }) });
    const p = await open('en-US', 1366, 900, '/#read'), row = key => p.locator(`.account[data-platform=${key}]`);
    await p.click('#chosen-accounts a');
    await p.locator('#accounts').waitFor();
    ok('the account in the header leads to its settings', await p.evaluate(() => document.querySelector('nav a[href="#settings"]').getAttribute('aria-current') === 'page'));
    ok('what is off shows only its line', !await row('kick').locator('details').isVisible());
    await row('kick').locator('input[name$=channel]').fill('https://kick.com/Some_Body');
    await row('kick').locator('input[name$=channel]').blur();
    await saved('typing a username turns that account on', c => c.platforms.kick.on && c.platforms.kick.channel === 'some_body');
    await row('kick').locator('summary').click();
    await row('kick').locator('select[name$=read]').selectOption('subscribers');
    await saved('who is read there', c => c.platforms.kick.read === 'subscribers' && c.platforms.twitch.read === '');
    await row('kick').locator('.own select').selectOption('device');
    await saved('and with which voice', c => c.platforms.kick.voice.voice === 'device' && !c.platforms.tiktok.voice.voice);
    await p.waitForFunction(() => document.querySelectorAll('#chosen-accounts a').length === 2);
    ok('both accounts are in the header, with their names for a screen reader', await p.locator('#chosen-accounts svg[aria-label=Kick]').count() === 1);
    const m = await open('es-MX', 360, 800, '/mobile');
    await m.waitForFunction(() => /^@test \+1$/.test(document.querySelector('#title span').textContent));
    await m.click('#title');
    await m.frameLocator('#sheet').locator('#accounts').waitFor();
    ok('on the phone, the name at the top opens them', true);
    await m.close();
    await row('kick').locator('input[type=checkbox]').uncheck();
    await saved('turning it off keeps its name', c => !c.platforms.kick.on && c.platforms.kick.channel === 'some_body');
    await row('twitch').locator('input[type=checkbox]').check();
    ok('turning one on without a name asks for it', await row('twitch').locator('input[name$=channel]').evaluate(e => e === document.activeElement));
    await row('twitch').locator('input[type=checkbox]').uncheck();
    await p.close();
  }

  // ---- The Songs section opens at its top, and long names fit on the phone ----
  for (const width of [1366, 360]) {
    const p = await open('en-US', width, 700, '/#songs');
    ok(`${width}: Songs opens at its top`, await p.evaluate(() => scrollY) === 0);
    await p.close();
  }
  {
    const send = (path, data) => fetch(U + path, { method: 'POST', headers: { 'X-Panel': '1' }, body: JSON.stringify(data ?? {}) });
    await send('/duel-remove');
    await send('/duel', { teams: [{ name: 'W'.repeat(40) }, { name: 'Blue', gift: 'Rose' }], minutes: 3 });
    const m = await open('es-MX', 360, 800, '/mobile#activities');
    ok('a long name does not widen Games', await m.evaluate(() => document.querySelector('main').scrollWidth <= innerWidth));
    await m.close();
    await send('/duel-remove');
    await send('/duel', { teams: [{ name: 'Red' }, { name: 'Blue', gift: 'Rose' }], minutes: 3 });
    for (let i = 0; i < 6; i++) await send('/simulate', { kind: 'chat', message: 'long message '.repeat(10) });
    const o = await open('en-US', 300, 200, '/overlay?m=feed');
    ok('the newest message of the chat overlay is seen whole', await o.evaluate(() => { const r = document.querySelector('.line:last-child').getBoundingClientRect(); return r.bottom <= innerHeight; }));
    await o.close();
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
    await p.unrouteAll({ behavior: 'ignoreErrors' }); // one may be halfway
    await p.close();
  }

  // ---- A newer version ----
  for (const locale of ['en-US', 'es-MX']) for (const store of [false, true]) {
    const p = await open(locale, store ? 360 : 1366, 800, '/terms');
    await answer(p, '/panel', { update: { version: '99.0.0', page: U + '/terms?new', store, here: false, updating: false } });
    await p.goto(U + '/#read');
    await p.waitForSelector('#update:not([hidden])');
    await fits(`${locale} with a newer version`, p);
    ok(`${locale}: it says which one, and who installs it`, /99\.0\.0/.test(await p.innerText('#update')) && await p.isVisible('#update .note') === store);
    if (!store) {
      const [page] = await Promise.all([p.context().waitForEvent('page'), p.click('#update-open')]);
      ok(`${locale}: the button opens its page`, page.url().endsWith('/terms?new') || (await page.waitForURL('**/terms?new'), true));
      await page.close();
    }
    await p.click('#update-close');
    await p.reload();
    await p.waitForFunction(() => panel);
    ok(`${locale}: closed once, it does not come back`, await p.isHidden('#update'));
    await p.unrouteAll({ behavior: 'ignoreErrors' });
    await p.close();
  }

  // Put in place from the panel itself.
  for (const locale of ['en-US', 'es-MX']) {
    const p = await open(locale, 360, 800, '/terms');
    const update = { version: '99.0.0', page: U + '/terms?new', store: false, here: true, updating: false };
    const phase = more => answer(p, '/panel', { update: { ...update, ...more }, connected: !!more.live });
    let asked = 0;
    await p.route('**/update', r => (asked++, r.fulfill({ json: {} })));
    await phase({ live: true });
    await p.goto(U + '/#read');
    await p.waitForSelector('#update:not([hidden])');
    await p.waitForSelector('#update-open:disabled');
    ok(`${locale}: in the middle of a live it can't be updated, and it says when`, await p.isVisible('#update .note'));
    await phase({});
    await p.waitForSelector('#update-open:enabled');
    await fits(`${locale} with a version that can be installed`, p);
    await p.click('#update-open');
    await p.waitForTimeout(200);
    ok(`${locale}: the button asks for it`, asked === 1);
    await phase({ updating: true });
    await p.waitForSelector('#update-open:disabled');
    ok(`${locale}: it says what is happening`, await p.isVisible('#update .note'));
    await fits(`${locale} while it updates`, p);
    const again = p.waitForEvent('load');
    await answer(p, '/panel', { update: null, app: '99.0.0' });
    await again;
    ok(`${locale}: with another version open, the panel opens again`, true);
    await p.unrouteAll({ behavior: 'ignoreErrors' });
    await p.close();
  }

  // ---- Overlays of any size: what there is to show always fits ----
  const best = [['Ana', 12500], ['Beto_oficial_mx', 8200], ['Dani', 430], ['Eli', 55], ['Fer', 9]].map(([nick, value], i) => ({ id: `${i}`, nick, value, photo: '' }));
  const cover = "data:image/svg+xml,<svg xmlns='http://www.w3.org/2000/svg' width='300' height='300'/>";
  const samples = {
    song: { title: 'Bohemian Rhapsody - Remastered 2011', artist: 'Queen', cover, duration: 354000, t: 90000, nick: 'Beto_oficial_mx', url: 'x' },
    duel: { open: true, t: 65000, teams: [{ name: 'Reds', total: 12500, gift: 'Rose' }, { name: 'Blues', total: 9800, gift: 'TikTok' }] },
    battle: { open: true, t: 65000, sides: [{ nick: 'Beto_oficial_mx', points: 125000, ours: true }, { nick: 'La_rival_de_hoy', points: 98000, ours: false }], helpers: ['Ana', 'Dani', 'Eli'] },
    auction: { open: true, t: 65000, item: 'A drawing', top: best }, points: best, gifters: best, likes: best,
    last: ['follow', 'gift', 'biggest'].map(what => ({ what, nick: 'Beto_oficial_mx', photo: '', drawing: '', text: what === 'follow' ? '' : 'Rose x5' })),
    goals: ['likes', 'followers', 'diamonds'].map(what => ({ what, current: 12000, goal: 50000, helped: ['Ana', 'Beto'] })),
    quiz: { game: 'questions', text: 'What is the capital of Australia?', answer: null, t: 30000 }, throne: { nick: 'Beto_oficial_mx', photo: '', text: 'Lion', diamonds: 29999 },
    counters: [{ name: 'Deaths', value: 12 }, { name: 'Wins', value: 3 }], gifts: [{ name: 'Rose', min: 0, cost: '', does: 'Spins the wheel' }, { name: 'Lion', min: 100, cost: '', does: 'Dance' }],
    viewers: 12345, timer: { running: false, remaining: 5025000 }, raffle: { open: true, word: 'participate', participants: 1234, winner: '' },
    poll: { question: 'What do we play?', right: null, options: ['Minecraft', 'Fortnite', 'Roblox'].map(text => ({ text, votes: 40 })) },
    subtitles: { speech: { text: 'Beto says: hello everyone, what a lovely live, greetings from Guadalajara' } }, wheel: { options: ['Dance', 'Sing', 'Nothing'], result: 1, t: 9000, nick: 'Beto_oficial_mx' },
    alerts: [{ n: 1e9, nick: 'Beto_oficial_mx', text: 'Beto_oficial_mx sent 5 Roses!', image: '', photo: '', drawing: cover, seconds: 60, hidden: false }],
  };
  await Promise.all(Object.entries(samples).map(async ([module, sample]) => {
    const o = await open('en-US', 540, 300, `/overlay?m=${module}`), cut = [];
    await o.waitForFunction(() => language && style.size);
    await o.evaluate(() => { receive = async () => {}; }); // the live goes on, and this is about the sample
    for (const [width, height] of [[540, 300], [270, 210], [160, 300], [300, 90], [180, 120]]) {
      await o.setViewportSize({ width, height });
      const left = await o.evaluate(async ([m, d]) => {
        last = 0;
        showing = null;
        paint[m](d);
        fit();
        await new Promise(r => setTimeout(r, 450)); // an alert comes in growing
        const text = document.createTreeWalker(box, NodeFilter.SHOW_TEXT), out = [];
        while (text.nextNode()) {
          const around = document.createRange(), cut = text.currentNode.parentElement.closest('.row .nick'); // those end in “…”
          around.selectNodeContents(text.currentNode);
          const r = (cut ?? around).getBoundingClientRect();
          if (r.left < -1 || r.top < -1 || r.right > innerWidth + 1 || r.bottom > innerHeight + 1) out.push(text.currentNode.data);
        }
        return out;
      }, [module, sample]);
      if (left.length) cut.push(`${width}x${height}: ${left}`);
    }
    ok(`the ${module} overlay fits in any size ${cut.join(' | ')}`, !cut.length);
    await o.close();
  }));

  // ---- The games, animated: the same is read, and the light ones do not even download it ----
  {
    const games = {
      duel: [samples.duel, { ...samples.duel, open: false, t: null }], battle: [samples.battle, { ...samples.battle, open: false, t: null }],
      auction: [{ ...samples.auction, top: [] }, samples.auction, { ...samples.auction, open: false, t: null }],
      raffle: [samples.raffle, { ...samples.raffle, open: false, winner: 'Beto_oficial_mx' }], poll: [samples.poll, { ...samples.poll, open: false, right: 1 }],
      quiz: [{ game: 'word', text: 'M_CK_NGB_RD', between: null, answer: null, winner: null, t: 30000 }, { game: 'word', text: 'M_CK_NGB_RD', between: null, answer: 'MOCKINGBIRD', winner: 'Ana', t: 0 }, { ...samples.quiz, answer: null, winner: null }],
      wheel: [{ ...samples.wheel, t: 0 }, samples.wheel],
      race: [{ word: 'yo', open: true, runners: best.map(({ nick }) => ({ nick, photo: '' })), order: null, t: 0, finished: false }, { word: 'yo', open: false, runners: best.map(({ nick }) => ({ nick, photo: '' })), order: [2, 0, 1, 4, 3], t: 5000, finished: false },
        { word: 'yo', open: false, runners: best.map(({ nick }) => ({ nick, photo: '' })), order: [2, 0, 1, 4, 3], t: 15000, finished: true }],
    };
    const looks = { duel: /12,500[^]*9,800/, battle: /125,000[^]*98,000/, auction: /Ana[^]*12,500/, raffle: /Beto_oficial_mx/, poll: /✅ 2\. Fortnite/, quiz: /capital of Australia/, wheel: /Sing/, race: /Dani/ };
    const choose = games => fetch(`${U}/config`, { method: 'POST', headers: { 'X-Panel': '1' }, body: JSON.stringify({ effects: { games } }) });
    const asked = [], opened = await Promise.all(Object.keys(games).map(async module => {
      const o = await open('en-US', 540, 480, `/overlay?m=${module}`);
      o.on('request', r => r.url().includes('animated.js') && asked.push(module));
      await o.waitForFunction(() => language && style.size);
      return [module, o];
    }));
    ok('as they come, the games are the light ones', !asked.length && await opened[0][1].evaluate(() => !style.animated && !drawn));
    await choose('animated');
    await Promise.all(opened.map(async ([module, o]) => {
      await o.waitForFunction(() => drawn && style.animated, null, { timeout: 20000 });
      await o.evaluate(() => { window.real = receive; window.other = [style, language]; receive = async () => {}; });
      const cut = [];
      for (const [width, height] of [[540, 480], [270, 260], [160, 300], [300, 120]]) {
        await o.setViewportSize({ width, height });
        for (const d of games[module]) {
          const left = await o.evaluate(async ([m, d]) => {
            paint[m](d);
            fit();
            await new Promise(r => setTimeout(r, 60));
            const text = document.createTreeWalker(box, NodeFilter.SHOW_TEXT), out = [];
            while (text.nextNode()) {
              if (text.currentNode.parentElement.closest('.track, .place .nick, .row .nick, svg')) continue;
              const around = document.createRange();
              around.selectNodeContents(text.currentNode);
              const r = around.getBoundingClientRect();
              if (r.left < -1 || r.right > innerWidth + 1 || r.bottom > innerHeight + 1) out.push(text.currentNode.data);
            }
            return out;
          }, [module, d]);
          if (left.length) cut.push(`${width}x${height}: ${left}`);
        }
      }
      ok(`the animated ${module} fits in any size ${cut.join(' | ')}`, !cut.length);
      const said = await o.evaluate(() => box.innerText);
      ok(`and says what the light one does: ${said.replace(/\s+/g, ' ').slice(0, 60)}`, looks[module].test(said));
    }));
    ok('each one downloads it once', asked.length === Object.keys(games).length);
    await opened[0][1].evaluate(() => { receive = window.real; });
    await Promise.all([opened[0][1].waitForNavigation(), choose('light')]);
    await opened[0][1].waitForFunction(() => language && style.size);
    ok('back to the light ones, the page starts over and lets go of it', await opened[0][1].evaluate(() => !drawn && document.scripts.length < 3));
    const p = await open('en-US', 1366, 800, '/#activities');
    await p.selectOption('[name="effects.games"]', 'animated');
    await saved('and it is chosen in Games', c => c.effects.games === 'animated');
    await choose('light');
    await Promise.all([p, ...opened.map(([, o]) => o)].map(o => o.close()));
  }

  // ---- Overlays ----
  const shows = { alerts: /./, feed: /Ana|Beto/, last: /Ana|Beto|Dani|Eli/, gifters: /1\./, likes: /1\./, viewers: /\d/, timer: /\d\d:\d\d:\d\d/, raffle: /yo/i, poll: /Rojo/, wheel: null, duel: /Red[^]*Blue/i, auction: /A drawing/, points: /1\./, goals: null, race: /🥇/, throne: null, quiz: null, jar: null, fireworks: null, hearts: null, subtitles: null, avatar: null, song: null, audio: null };
  await Promise.all(Object.entries(shows).map(async ([module, what]) => {
    const o = await open('en-US', 800, 600, `/overlay?m=${module}&view`);
    if (what) await o.waitForFunction(r => new RegExp(r).test(document.body.innerText.trim()), what.source, { timeout: 20000 }).then(() => console.log(`ok: the ${module} overlay shows it`));
    if (module === 'avatar') await o.waitForFunction(() => document.images.length > 1);
    if (module === 'avatar') ok('the avatar has both mouths', await o.evaluate(() => { const [a, b] = [...document.images].map(i => i.src); return a !== b && a.includes('%22%2F%3E') && !/mouth/i.test(a + b); }));
    await o.close();
  }));
  {
    const program = await b.newContext(), asking = [];
    const overlay = async (module, before) => {
      const o = await program.newPage();
      o.on('request', r => r.url().includes('/state') && asking.push(module));
      if (before) await o.addInitScript(before);
      await o.goto(`${U}/overlay?m=${module}`);
      return o;
    };
    const together = [await overlay('timer'), await overlay('feed')];
    const old = await overlay('timer', () => delete window.SharedWorker);
    await fetch(U + '/timer-set', { method: 'POST', headers: { 'X-Panel': '1' }, body: '{"seconds": 36000}' });
    for (const o of [together[0], old]) await o.waitForFunction(() => /^(10:00:00|09:59:5\d)$/.test(document.body.innerText.trim()));
    ok('the overlays of one program ask together, and without that each one on its own', asking.length > 0 && !asking.includes('feed') && await old.evaluate(() => !!now) && !await together[0].evaluate(() => !!now));
    await program.close();
  }
  const missingData = [...unknown].filter(u => !OPTIONAL.test(u));
  ok(`the app sends everything the pages ask for ${missingData}`, missingData.length === 0);
  ok(`no errors in any page: ${errors}`, errors.length === 0);
  await b.close();
  console.log('All good.');
})().then(() => 0, e => { console.error(e); return 1; }).then(code => { children.forEach(h => h.kill()); process.exit(code); });

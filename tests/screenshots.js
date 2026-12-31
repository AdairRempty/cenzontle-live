// The images in the README and the guides, taken from the real app with the simulated live:
//   cargo build --release && node tests/screenshots.js
// In English they go to docs/ and in Spanish to docs/es/. Each language is a run of its own: `screenshots.js es`.
// `screenshots.js es <program> steps` only takes those of the steps of the manual, which are the quickest, and `animated` that of the animated games.
const { spawn } = require('child_process'), fs = require('fs'), os = require('os'), path = require('path');
const { chromium } = require('playwright');
if (!['en', 'es'].includes(process.argv[2])) {
  const runs = ['en', 'es'].map(l => spawn(process.execPath, [__filename, l, ...process.argv.slice(2)], { stdio: 'inherit' }));
  Promise.all(runs.map(r => new Promise(done => r.on('exit', done)))).then(codes => process.exit(Math.max(...codes)));
  return;
}
const LANGUAGE = process.argv[2], EN = LANGUAGE === 'en', say = (en, es) => EN ? en : es;
const ROOT = path.join(__dirname, '..'), DOCS = path.join(ROOT, 'docs', EN ? '' : 'es'), PORT = EN ? 8790 : 8789, SIMULATED = EN ? 9190 : 9189, U = `http://127.0.0.1:${PORT}`;
const sleepFor = ms => new Promise(r => setTimeout(r, ms));
const folder = fs.mkdtempSync(path.join(os.tmpdir(), 'screenshots-'));
// A player that plays nothing: without speakers, the app would show its warnings in the images.
fs.writeFileSync(path.join(folder, 'pw-play'), '#!/bin/sh\nexec sleep 1\n', { mode: 0o755 });
const children = [
  spawn('python3', [path.join(ROOT, 'tests/fake_tiktok.py'), SIMULATED, 5, 'demo', LANGUAGE], { stdio: 'ignore' }),
  spawn(process.argv[3] ?? path.join(ROOT, 'target/release/cenzontle-live'), ['--port', PORT], { stdio: 'ignore', env: { ...process.env, PATH: folder + ':' + process.env.PATH, XDG_CONFIG_HOME: folder, TTS_TEST_SERVER: '127.0.0.1:' + SIMULATED } }),
];
const closeIt = () => children.forEach(h => h.kill());

/** Phone frame around a screenshot or a document. */
const phone = (inside, wide, high) => `<div style="width:${wide}px;height:${high}px;border:9px solid #05060a;outline:2px solid #4a4e5c;border-radius:38px;overflow:hidden;box-shadow:0 24px 70px #000b;position:relative;flex:none;background:#16171b">${inside}</div>`;
const image = (png, style) => `<img src="data:image/png;base64,${png.toString('base64')}" style="display:block;${style}">`;
const layer = (m, style) => `<iframe src="${U}/overlay?m=${m}" style="position:absolute;border:0;${style}"></iframe>`;
const card = (m, name, style) => `<div style="position:relative;border:1px solid #ffffff22;border-radius:16px;background:#0007;overflow:hidden;${style}"><div style="padding:14px 18px;font-weight:600;color:#cfd2dc">${name}</div>${layer(m, 'left:8px;right:0;top:46px;width:calc(100% - 16px);height:calc(100% - 52px)')}</div>`;
const BACKGROUND = 'margin:0;height:100vh;font:16px sans-serif;color:#fff;background:radial-gradient(90% 120% at 15% 0,#4a2440,transparent 60%),radial-gradient(80% 120% at 95% 100%,#163f49,transparent 60%),#121318';

(async () => {
  const b = await chromium.launch(), convert = await b.newPage();
  await sleepFor(1200);
  const send = (path, data) => fetch(U + path, { method: 'POST', headers: { 'X-Panel': '1' }, body: JSON.stringify(data ?? {}) }).then(async r => { if (!r.ok) throw new Error(path + ': ' + await r.text()); return r.json(); });
  const { config } = await fetch(U + '/config').then(r => r.json());
  Object.assign(config, { username: say('your_username', 'tu_usuario'), language: LANGUAGE, points: { ...config.points, enabled: true }, wheel: say(['Sing a song', 'Dance', '10 push-ups', 'Tell a joke', 'Truth or dare', 'Spin again'], ['Cantar', 'Bailar', '10 lagartijas', 'Contar un chiste', 'Verdad o reto', 'Gira otra vez']), voice: '', diamond_goal: 5000, like_goal: 3000, follower_goal: 50, max_nick_length: 20 });
  config.rules = [{ when: 'gift', filter: 'Galaxy', min: 0, sound: '', image: '', phrase: '', seconds: 5, vts: '', webhook: '', wait: 0 }];
  // In Spanish the app brings the list; in English each person names the gifts they want.
  if (EN) config.gifts = [['Rose', 'a Rose', 'Roses'], ['Finger Heart', 'a Finger Heart', 'Finger Hearts'], ['Doughnut', 'a Doughnut', 'Doughnuts'], ['Hand Hearts', 'a pair of Hand Hearts', 'Hand Hearts'], ['Galaxy', 'a whole Galaxy', 'Galaxies'], ['Perfume', 'a bottle of Perfume', 'bottles of Perfume'], ['Rosa', 'a pink Rosa', 'pink Rosas'], ['Paper Crane', 'a Paper Crane', 'Paper Cranes']].map(([original, one, many]) => ({ original, one, many }));
  await send('/config', config);
  await send('/connect');
  await sleepFor(500);
  /** Saves as WebP, which weighs a tenth. */
  async function save(name, png) {
    const data = await convert.evaluate(async url => {
      const i = new Image(); i.src = url; await i.decode();
      const c = Object.assign(document.createElement('canvas'), { width: i.width, height: i.height });
      c.getContext('2d').drawImage(i, 0, 0);
      return c.toDataURL('image/webp', .88);
    }, 'data:image/png;base64,' + png.toString('base64'));
    fs.writeFileSync(path.join(DOCS, name), Buffer.from(data.split(',')[1], 'base64'));
    console.log(name, Math.round(fs.statSync(path.join(DOCS, name)).size / 1024), 'KB');
  }
  /** `part` is what to keep of the page: a selector, with some air around it, and no taller than `most`. */
  async function capture(path, wide, high, before, part, most = 2000) {
    const c = await b.newContext({ viewport: { width: wide, height: high }, deviceScaleFactor: 2, locale: say('en-US', 'es-MX'), hasTouch: wide < 500 }), p = await c.newPage();
    await p.goto(U + path);
    await p.addStyleTag({ content: '#resources { visibility: hidden }' }); // the memory changes with each system
    await sleepFor(1200);
    await before?.(p);
    await p.mouse.move(0, 0);
    await sleepFor(400);
    const box = part && await p.locator(part).boundingBox();
    const png = await p.screenshot(box ? { clip: { x: box.x - 16, y: box.y - 16, width: box.width + 32, height: Math.min(box.height + 32, most) } } : {});
    await c.close();
    return png;
  }
  /** Frames each thing and gives it its number in the steps of the manual. */
  const mark = async (p, things) => {
    for (const [number, selector] of things) {
      // With its label, when it has one around.
      const { x, y, width, height } = await p.locator(selector).first().evaluate(e => (e.parentNode.matches('label:not(.row, header label)') ? e.parentNode : e).getBoundingClientRect().toJSON());
      await p.evaluate(([n, x, y, w, h]) => {
        document.body.insertAdjacentHTML('beforeend', `<div style="position:absolute;z-index:99;left:${x + scrollX - 4}px;top:${y + scrollY - 4}px;width:${w + 8}px;height:${h + 8}px;box-sizing:border-box;border:3px solid #ffd54a;border-radius:9px"></div>
          <div style="position:absolute;z-index:99;left:${x + scrollX + w - 10}px;top:${Math.max(y + scrollY - 17, 1)}px;width:24px;height:24px;border-radius:50%;background:#ffd54a;color:#16171b;font:700 15px/24px sans-serif;text-align:center">${n}</div>`);
      }, [number, x, y, width, height]);
    }
  };
  /** One part of the panel, with the numbers of its steps. */
  const step = (name, page, selector, things, { before, most } = {}) => async () => save(name + '.webp', await capture('/#' + page, 1280, 1700, async p => {
    await before?.(p);
    await sleepFor(300);
    await p.locator(selector).first().scrollIntoViewIfNeeded();
    await mark(p, things.map((t, n) => [n + 1, t]));
  }, selector, most));
  const box = inside => `.box:has(${inside})`, open = selector => p => p.locator(selector).first().evaluate(e => { e.open = true; });
  const inOrder = [
    step('try', 'read', 'aside details', ['#simulate button:nth-child(2)'], { before: open('aside details') }),
    step('voice', 'voice', box('[name=voice]'), ['[name=voice]', '[name=volume]', '[name=speed]', '#try-it', '#in-overlay']),
    step('voice-download', 'voice', '#download-voices', ['#cat-language', 'label:has(#cat-light)', '#catalog li > button'], { most: 420 }),
    step('moderation', 'read', '[data-page=read] ' + box('#moderation'), ['[name^="moderation."]', '#moderation-add', '#moderation-words summary'], { before: p => p.selectOption('#moderation-add', 'fr').then(() => sleepFor(400)).then(() => p.locator('[name="moderation.fr"]').blur()) }),
    step('words', 'read', '[data-page=read] .boxes:has([data-list=blocked_words])', ['[data-list=blocked_words] input', '[data-list=ignored_users] input', '[data-list=allowed_words] input']),
    step('phrases', 'phrases', '[data-page=phrases]', ['[name="phrases.gift"]'], { most: 430 }),
    step('pronunciation', 'phrases', box('#pronunciation'), ['#pronunciation tbody input:nth-of-type(1)', '#pronunciation tbody td:nth-child(2) input']),
    step('buttons', 'alerts', '#rules details[open]', ['#rules details[open] [data-key=filter]', '#rules details[open] [data-action=sound] select', `#rules details[open] button:has-text("${say('Test', 'Probar')}")`], { before: async p => {
      await p.click('#new-button');
      await p.fill('#rules details[open] [data-key=filter]', say('Applause', 'Aplauso'));
      await p.locator('#rules details[open] [data-key=filter]').blur();
      await p.selectOption('#rules details[open] [data-action=sound] select', ':applause');
      await p.locator('#rules details[open] [data-action=sound] select').first().blur();
    } }),
    step('moments', 'alerts', box('#sounds'), ['#new-sound', '#sounds select', `#sounds .fields button:has-text("${say('Listen', 'Escuchar')}")`], { before: p => p.selectOption('#new-sound', 'goal_diamonds').then(() => p.locator('#sounds select').first().blur()) }),
    step('streamerbot', 'alerts', box('#streamerbot-connect'), ['[name=streamerbot_address]', '#streamerbot-password', '#streamerbot-connect']),
    step('timer', 'activities', box('#clock'), ['details', '#clock-button'].map(x => box('#clock') + ' ' + x), { before: open(box('#clock') + ' details') }),
    step('goals', 'activities', box('#gift-goals'), ['.limit:has([name=diamond_goal])', '#new-gift-goal', '[name=goal_message]']),
    step('giveaway', 'activities', box('#raffle-word'), ['#raffle-word', '#raffle-open']),
    step('poll', 'activities', box('#poll-question'), ['#poll-question', '#poll-options', '#poll-open']),
    step('chat-games', 'activities', box('#quiz'), ['#quiz select', '#quiz button', box('#quiz') + ' summary']),
    step('race', 'activities', box('#race'), ['#race input', '#race button']),
    step('counters', 'activities', '#counters', ['#counters input', '#counters button']),
    step('wheel', 'activities', '#wheel', ['#wheel input', '#wheel button']),
    step('duel', 'activities', '#duel', ['#duel label:nth-of-type(1) input', '#duel label:nth-of-type(2) input', '#duel button']),
    step('auction', 'activities', '#auction', ['#auction input', '#auction button']),
    step('credits', 'activities', '#credits', ['#credits button', '[name="credits.message"]', 'label:has([name="credits.after_timer"])']),
    step('points', 'activities', box('[name="points.enabled"]'), ['label:has([name="points.enabled"])', '[name="points.name"]', '#shop-add', '#points-people summary'], { before: async p => { for (const k of ['message', 'timer']) await p.click(`[data-reward=${k}]`); } }),
    step('minecraft', 'alerts', box('#minecraft-connect'), ['[name=minecraft_address]', '#minecraft-password', '#minecraft-connect']),
    step('requests', 'songs', box('[name="songs.command"]'), ['[name="songs.command"]', '[name="songs.gift"]', 'label:has([name="songs.approve"])', '.audience:has([name="songs.who.everyone"])']),
    step('guide', 'start', '#first-steps', []),
    step('links', 'overlays', '#main-overlay', ['#program', '#add-layer', '#main-copy', '.piece[aria-pressed=true]'], { most: 760, before: async p => {
      await p.click('#layers [data-layer=alerts][data-act=choose]');
      await sleepFor(2500);
    } }),
    step('obs', 'overlays', box('#obs-connect'), ['[name=obs_address]', '#obs-password', '#obs-connect']),
    step('look', 'overlays', box('[name="style.size"]'), ['#looks [data-look=sea]', '[name="style.size"]', '[name="style.background"]', '[name="style.text_color"]']),
    step('avatar', 'vtuber', box('[name=avatar_closed]'), ['[data-upload=avatar_closed]', '[data-upload=avatar_open]']),
    step('vtube-studio', 'vtuber', box('[name=vts_address]'), ['[data-command=vts]']),
    step('updates', 'settings', box('[name=check_updates]'), ['label:has([name=check_updates])', '#trial-versions']),
    // With an example address, the same as in its test.
    step('remote', 'settings', '#remote', ['#remote-switch', '#remote-drawing', '#remote-way dl'], { before: async p => {
      const squares = fs.readFileSync(path.join(__dirname, 'qr.txt'), 'utf8').split('\n').flatMap((row, y) => [...row].map((c, x) => c === '#' ? `M${x} ${y}h1v1h-1z` : ''));
      await p.route('**/remote-control', r => r.fulfill({ json: { on: true, address: 'http://192.168.1.5:8766', code: 'ABCD-EFGH', drawing: squares.join('') } }));
      await p.evaluate(() => showRemote(true));
    } }),
    step('shortcuts', 'settings', box('#windows-hotkeys'), ['label:has([name=hotkeys])', '#shortcut-skip', 'li:has(#shortcut-clear) button'], { before: p => p.evaluate(() => {
      document.querySelector('[name=hotkeys]').checked = true;
      for (const c of document.querySelectorAll('#windows-hotkeys, #shortcuts')) c.hidden = false;
    }) }),
    step('profiles', 'settings', box('#profile-name'), ['#profile-name', '#profile-save', '#factory']),
    step('backup', 'settings', box('#backup'), ['#backup', '#restore']),
    step('backup-what', 'settings', '#copy', ['#copy label', '#copy .row :nth-child(1)', '#copy .row :nth-child(2)'], { before: async p => {
      await p.evaluate(() => { files = ['a-drums.wav', 'a-laugh.wav', 'a-party.webp']; });
      await p.click('#backup');
      // An open window is above everything, also the numbers: as a normal box, not.
      await p.locator('#copy').evaluate(d => { d.close(); d.show(); d.style.cssText = 'position:fixed;top:300px;z-index:9'; });
    } }),
  ];
  const place = (x, y, wide, tall) => ({ x, y, wide, tall });
  await send('/config', { scene: { shape: 'tall', places: { alerts: place(7, 11, 86, 14), goals: place(7, 26, 42, 16), gifters: place(51, 26, 42, 16), feed: place(7, 44, 60, 25) } } });
  // Four at a time, as each one only looks.
  if (process.argv[4] !== 'animated') await Promise.all([0, 1, 2, 3].map(async n => { for (let i = n; i < inOrder.length; i += 4) await inOrder[i](); }));
  if (process.argv[4] === 'steps') return b.close();
  if (process.argv[4] === 'animated') return animated();

  await send('/timer');
  await send('/poll', { question: say('What do we play today?', '¿Qué jugamos hoy?'), options: ['Minecraft', 'Mario Kart'] });
  await send('/duel', { teams: [{ name: say('Red', 'Rojo'), gift: 'Rose' }, { name: say('Blue', 'Azul'), gift: 'Finger Heart' }], minutes: 5 });
  await send('/auction', { item: say('A drawing', 'Un dibujo'), minutes: 5 });
  await send('/race', { word: say('me', 'yo') });
  await sleepFor(9000);

  async function compose(name, wide, high, html) {
    const c = await b.newContext({ viewport: { width: wide, height: high }, deviceScaleFactor: 2 }), p = await c.newPage();
    await c.route(url => /^http/.test(url.protocol) && url.origin !== U, r => r.abort()); // the simulated photos do not exist
    await p.goto(U + '/overlay?m=audio'); // from the same origin, the browser allows embedding the overlays
    await p.setContent(`<!doctype html><html lang="${LANGUAGE}"><meta charset="utf-8"><body style="${BACKGROUND}">${html}`);
    await sleepFor(4000);
    await p.evaluate(() => { document.body.style.fontFamily = 'sans-serif'; }); // sometimes it does not find it the first time
    await sleepFor(500);
    await save(name, await p.screenshot());
    await c.close();
  }

  /** The last one, as it leaves the games changed. */
  async function animated() {
    await send('/config', { effects: { games: 'animated' } });
    for (const what of ['duel', 'auction', 'poll', 'race']) await send(`/${what}-remove`);
    await send('/poll', { question: say('What do we play today?', '¿Qué jugamos hoy?'), options: ['Minecraft', 'Mario Kart'] });
    await send('/duel', { teams: [{ name: say('Red', 'Rojo'), gift: 'Rose' }, { name: say('Blue', 'Azul'), gift: 'Finger Heart' }], minutes: 5 });
    await send('/auction', { item: say('A drawing', 'Un dibujo'), minutes: 5 });
    await send('/race', { word: say('me', 'yo') });
    await send('/quiz', { game: 'letters' });
    for (let i = 0; i < 50 && (await fetch(U + '/state?m=race').then(r => r.json())).data.runners.length < 5; i++) await sleepFor(500);
    await send('/race-start');
    await send('/wheel');
    await sleepFor(1000);
    await compose('animated.webp', 1280, 860, `<div style="display:grid;grid-template-columns:repeat(3,1fr);grid-template-rows:1fr 1fr;gap:18px;padding:30px 40px;height:800px">
      ${[['wheel', say('Wheel', 'Ruleta')], ['race', say('Marble race', 'Carrera de canicas')], ['auction', say('Auction', 'Subasta')], ['duel', say('Duel', 'Duelo')], ['poll', say('Poll', 'Encuesta')], ['quiz', say('Chat game', 'Juego de chat')]].map(([m, n]) => card(m, n, '')).join('')}</div>`);
    await b.close();
  }

  const live = await capture('/mobile', 390, 800), desktop = await capture('/#voice', 1280, 860);
  await compose('cover.webp', 1280, 720, `<div style="position:absolute;left:50px;top:22px;border-radius:12px;overflow:hidden;outline:1px solid #4a4e5c;box-shadow:0 24px 70px #000a">${image(desktop, 'width:1010px')}</div>
    <div style="position:absolute;right:46px;top:84px">${phone(image(live, 'width:100%'), 270, 552)}</div>`);

  const gifts = await capture('/#gifts', 1280, 860, p => EN || p.fill('#gift-search', 'rosa'));
  await save('gifts.webp', gifts);

  const screens = [live, await capture('/mobile#voice', 390, 800), await capture('/mobile#activities', 390, 800), await capture('/mobile#more', 390, 800)];
  await compose('phone.webp', 1280, 640, `<div style="display:flex;justify-content:center;gap:34px;padding-top:38px">${screens.map(x => phone(image(x, 'width:100%'), 268, 548)).join('')}</div>`);

  // The real overlays, placed over a drawn live.
  const person = `<svg viewBox="0 0 330 640" style="position:absolute;inset:0;width:100%;height:100%"><defs><linearGradient id="a" x2="0" y2="1"><stop stop-color="#3b2a6b"/><stop offset="1" stop-color="#b2456e"/></linearGradient></defs><rect width="330" height="640" fill="url(#a)"/><circle cx="60" cy="110" r="70" fill="#ffffff12"/><circle cx="290" cy="220" r="95" fill="#ffffff10"/><path d="M45 640c0-150 40-215 120-215s120 65 120 215z" fill="#241a3d"/><circle cx="165" cy="330" r="66" fill="#f0b795"/><path d="M95 335c-8-75 25-105 70-105s80 30 70 105c-12-45-35-58-70-58s-58 13-70 58z" fill="#2b1b33"/><path d="M98 322a67 67 0 0 1 134 0" fill="none" stroke="#e8e8f0" stroke-width="9"/><rect x="88" y="315" width="20" height="38" rx="9" fill="#e8e8f0"/><rect x="222" y="315" width="20" height="38" rx="9" fill="#e8e8f0"/></svg>`;
  await compose('overlays.webp', 1280, 720, `<div style="display:flex;gap:44px;align-items:center;padding:36px 60px">
    ${phone(person + layer('goals', 'left:0;top:14px;width:100%;height:230px;zoom:.62') + layer('alerts', 'left:0;top:150px;width:100%;height:200px;zoom:.8') + layer('feed', 'left:0;bottom:0;width:100%;height:330px;zoom:.72'), 330, 640)}
    <div style="flex:1;display:grid;grid-template-columns:1fr 1fr;gap:18px">${[['gifters', say('Top gifters', 'Top de donadores')], ['poll', say('Poll', 'Encuesta')], ['timer', say('Timer', 'Temporizador')], ['avatar', 'Avatar']].map(([m, n]) => `<div style="position:relative;height:290px;border:1px solid #ffffff22;border-radius:16px;background:#0007;overflow:hidden"><div style="padding:14px 18px;font-weight:600;color:#cfd2dc">${n}</div>${layer(m, 'left:8px;right:0;top:48px;width:calc(100% - 8px);height:235px')}</div>`).join('')}</div></div>`);

  await send('/wheel');
  await sleepFor(1500);
  await compose('games.webp', 1280, 640, `<div style="display:grid;grid-template-columns:470px 1fr 1fr;grid-template-rows:1fr 1fr;gap:18px;padding:36px 60px;height:568px">
    ${card('wheel', say('Wheel', 'Ruleta'), 'grid-row:1/3')}${card('duel', say('Duel', 'Duelo'), 'grid-column:2/4')}${card('auction', say('Auction', 'Subasta'), '')}${card('points', say('Points', 'Puntos'), '')}</div>`);

  // Those that move: they only draw what comes once they are open.
  await send('/config', { effects: { jar: true, fireworks: true, hearts: true, fireworks_from: 90000 } });
  // Its people came in while the others were being taken: in a live, those of the tests can't.
  for (let i = 0; i < 40 && (await fetch(U + '/state?m=race').then(r => r.json())).data.runners.length < 5; i++) await sleepFor(500);
  await send('/race-start');
  const showing = compose('effects.webp', 1280, 640, `<div style="display:grid;grid-template-columns:repeat(4,1fr);gap:18px;padding:36px 60px;height:568px">
    ${card('race', say('Marble race', 'Carrera de canicas'), '')}${card('jar', say('Gift jar', 'Frasco de regalos'), '')}${card('fireworks', say('Fireworks', 'Fuegos artificiales'), '')}${card('hearts', say('Hearts', 'Corazones'), '')}</div>`);
  await sleepFor(1600);
  for (let i = 0; i < 7; i++) {
    await send('/simulate', { kind: 'gift', gift: 'Rose', count: 9, diamonds: i % 2 ? 9 : 9000, who: 'Luna' });
    if (i === 2) await send('/simulate', { kind: 'gift', gift: 'Lion', count: 1, diamonds: 90000, who: 'Luna' });
    await send('/simulate', { kind: 'likes', count: 40 });
    await sleepFor(300);
  }
  await showing;

  // The same overlays on a wide live, as they are seen in the streaming program.
  const wideLive = inside => `<div style="display:flex;justify-content:center;align-items:center;height:100%"><div style="position:relative;width:1140px;height:592px;border-radius:16px;overflow:hidden;outline:7px solid #05060a;box-shadow:0 0 0 9px #4a4e5c,0 24px 70px #000b;background:linear-gradient(#3b2a6b,#b2456e)">
    <svg viewBox="0 0 330 640" style="position:absolute;left:50%;bottom:0;height:106%;transform:translateX(-50%)"><rect x="143" y="380" width="44" height="70" fill="#e0a583"/>${person.slice(person.indexOf('<path'), person.indexOf('</svg>'))}</svg>${inside}</div></div>`;
  await send('/wheel'); // it goes away some seconds after stopping
  await sleepFor(1500);
  await compose('play.webp', 1280, 680, wideLive(layer('wheel', 'left:20px;top:40px;width:380px;height:530px') + layer('poll', 'right:16px;top:20px;width:340px;height:230px') + layer('duel', 'right:16px;bottom:20px;width:350px;height:240px')));
  await compose('stream.webp', 1280, 680, wideLive(layer('feed', 'left:16px;bottom:12px;width:330px;height:480px') + layer('goals', 'right:16px;top:16px;width:340px;height:260px') + layer('alerts', 'left:400px;top:22px;width:340px;height:260px') + layer('gifters', 'right:16px;bottom:12px;width:340px;height:260px')));

  // The panel, for the guides. The numbers are those of the steps in the manual.
  await save('first-live.webp', await capture('/#voice', 1280, 860, async p => {
    await p.locator('aside details').evaluate(e => { e.open = true; });
    await sleepFor(300);
    await mark(p, [[2, '#chosen-accounts'], [3, '#try-it'], [4, 'nav a[href="#overlays"]'], [5, '#simulate button:nth-child(2)']]);
  }));
  const part = (name, page, selector, before, most) => capture('/#' + page, 1280, 1700, before, selector, most).then(png => save(name, png));
  await part('voices.webp', 'voice', '#download-voices', null, 500);
  await part('read.webp', 'read', '[data-page=read]', async p => {
    await p.uncheck('[name="audience.everyone"]');
    await p.check('[name="audience.followers"]');
    await p.check('[name="audience.gifters"]');
    await p.locator('[name="audience.gifters"]').blur();
  }, 530);
  await save('block.webp', await capture('/#read', 1280, 860, async p => {
    await p.locator('#feed > *', { hasText: say('what are we playing', 'qué juego toca') }).last().click();
    await sleepFor(300);
  }, '#person'));
  await send('/config', { rules: config.rules }); // without those of the steps
  await part('rule.webp', 'alerts', '[data-page=alerts] .box:has(#rules)', async p => {
    await p.click('#rules summary');
    for (const [action, text] of [['phrase', say('{nick} sent a Galaxy, thank you!', '¡{nick} mandó una Galaxia, gracias!')], ['minecraft', 'effect give Steve speed 10']]) {
      await p.evaluate(() => { document.querySelector('#rules .more').open = true; });
      await p.click(`#rules [data-add=${action}]`);
      await p.fill(`#rules [data-key=${action}]`, text);
      await p.locator(`#rules [data-key=${action}]`).blur();
      await sleepFor(300);
    }
    await p.evaluate(() => { document.querySelector('#rules .more').open = true; });
  });
  await send('/config', { scene: { shape: 'tall', places: { goals: place(8, 11, 60, 18), alerts: place(8, 30, 84, 14), gifters: place(52, 47, 41, 21), feed: place(8, 46, 42, 23) } } });
  await part('one-link.webp', 'overlays', '#main-overlay', () => sleepFor(2500), 900);
  await part('overlay-look.webp', 'overlays', '#chosen', p => p.click('#layers [data-layer=feed][data-act=choose]'), 1100);
  await send('/config', { songs: { ...(await fetch(U + '/config').then(r => r.json())).config.songs, enabled: true } });
  for (const text of say(['Ode to Joy', 'Greensleeves', 'Für Elise'], ['Himno a la alegría', 'Cielito lindo', 'Para Elisa'])) await send('/song-request', { text });
  await part('songs.webp', 'songs', '[data-page=songs] .boxes', null, 382);
  await part('spotify.webp', 'songs', '[data-page=songs] .box:has(#spotify-callback)', p => p.evaluate(() => { const c = document.querySelector('#spotify-callback'); c.textContent = c.textContent.replace(/:\d+/, ':8765'); }));
  // What only shows on Windows, where most people see it.
  await part('settings.webp', 'settings', '[data-page=settings]', p => p.evaluate(() => { for (const c of document.querySelectorAll('#window-settings, #in-browser, #windows-hotkeys')) c.hidden = false; }));
  await part('accounts.webp', 'accounts', '#accounts', async p => {
    // Only drawn: saved, it would call the real ones.
    await p.evaluate(() => {
      for (const own of [config.platforms.twitch, config.platforms.kick]) Object.assign(own, { on: true, channel: config.username });
      paint();
    });
    await p.click('.account[data-platform=twitch] summary');
  });
  await part('person.webp', 'read', '#robot', p => p.addStyleTag({ content: '#robot[hidden] { display: block !important }' }));
  await animated();
})().then(closeIt, e => { closeIt(); console.error(e); process.exit(1); });

// The streaming program opens before the app, as it happens every day: the overlay that was already there has to wait for it, without
// pasting its link again. With a real browser that keeps its files, as OBS and LIVE Studio do:
//   cargo build --release && node tests/early.js
const { spawn } = require('child_process'), fs = require('fs'), http = require('http'), os = require('os'), path = require('path'), assert = require('assert');
const { chromium } = require('playwright');
const ROOT = path.join(__dirname, '..'), PORT = 8796, DOOR = 8797, U = `http://127.0.0.1:${PORT}`, folder = fs.mkdtempSync(path.join(os.tmpdir(), 'early-'));
const pause = ms => new Promise(r => setTimeout(r, ms));
const ok = (what, condition) => { assert(condition, what); console.log('ok:', what); };
let app, browser, door, asked = [];
async function openApp() {
  app = spawn(process.argv[2] ?? path.join(ROOT, 'target/release/cenzontle-live'), ['--port', PORT, '--no-voice'], { stdio: 'ignore', env: { ...process.env, XDG_CONFIG_HOME: folder, XDG_DATA_HOME: folder } });
  for (let i = 0; i < 100; i++, await pause(100)) if (await fetch(U + '/config').catch(() => null)) return;
  assert.fail('the app does not open');
}
const closeApp = () => new Promise(r => { app.on('exit', r); app.kill(); });
/** What the browser sees: the app behind a door, which can be closed. With `older`, the edition of the app, it says that it is another one. */
const openDoor = older => new Promise(r => {
  asked = [];
  door = http.createServer(async (q, a) => {
    asked.push(q.url);
    const answer = await fetch(U + (older ? q.url.replaceAll('older', older) : q.url)).catch(() => null);
    if (!answer) return a.destroy();
    let body = Buffer.from(await answer.arrayBuffer());
    if (older) body = Buffer.from(body.toString().replaceAll(older, 'older'));
    a.writeHead(answer.status, { 'Content-Type': answer.headers.get('content-type'), 'Cache-Control': answer.headers.get('cache-control'), 'Content-Length': body.length });
    a.end(body);
  }).listen(DOOR, '127.0.0.1', r);
});
const closeDoor = () => new Promise(r => { door.close(r); door.closeAllConnections(); });
/** Opens the streaming program, with the links it already had. As in LIVE Studio, each one is asked for only once. */
async function openProgram(...links) {
  // LIVE Studio does not take links with an IP: here the public name that gives it back is not asked for.
  browser = await chromium.launchPersistentContext(path.join(folder, 'program'), { executablePath: process.env.CHROME, args: ['--host-resolver-rules=MAP *.nip.io 127.0.0.1'] });
  return Promise.all(links.map(async l => { const p = await browser.newPage(); await p.goto(l).catch(() => 0); return p; }));
}
const says = (p, text) => p.waitForFunction(t => [document, ...[...document.querySelectorAll('iframe')].map(f => f.contentDocument)].some(d => d?.body?.innerText.includes(t)), text, { timeout: 15000 });
const send = (where, data) => fetch(U + where, { method: 'POST', headers: { 'X-Panel': '1' }, body: JSON.stringify(data ?? {}) });

(async () => {
  await openApp();
  await openDoor();
  const place = { x: 10, y: 10, wide: 80, tall: 40, hidden: false };
  const { config } = await fetch(U + '/config').then(r => r.json());
  await send('/config', { scene: { ...config.scene, places: { feed: place }, order: ['feed'] } });
  const LINKS = ['scene', 'feed', 'viewers', 'wheel'].map(m => `http://127.0.0.1.nip.io:${DOOR}/overlay?m=${m}&r=abc&winName=browser_1`);

  let pages = await openProgram(...LINKS);
  await send('/simulate', { kind: 'chat', who: 'Ana', message: 'first' });
  await Promise.all(pages.slice(0, 2).map(p => says(p, 'first')));
  console.log('ok: with the app open, as always');
  await browser.close();

  await closeDoor();
  await closeApp();
  pages = await openProgram(...LINKS);
  await pause(3000);
  const waiting = await Promise.all(pages.map(p => p.evaluate(() => typeof follow === 'function' && !document.body.innerText.trim())));
  ok(`with the app closed they wait, and nothing is seen: ${waiting}`, waiting.every(Boolean));
  await openApp();
  await openDoor();
  await send('/simulate', { kind: 'chat', who: 'Ana', message: 'second' });
  await Promise.all(pages.slice(0, 2).map(p => says(p, 'second')));
  console.log('ok: when the app opens they show what happens, without touching anything');
  // Each one on its own would ask more than once per second. The scene does it for its own.
  asked = [];
  await pause(4000);
  const alone = asked.filter(u => /[?&]m=(feed|viewers|wheel)\b/.test(u));
  ok(`and they go on asking together: ${asked.length}`, alone.length === 0 && asked.some(u => u.includes('all=')));

  // The app is updated while the program is closed: what it kept is from before.
  await browser.close();
  await closeDoor();
  const edition = (await fetch(U + '/state?m=feed').then(r => r.json())).edition;
  await openDoor(edition);
  await fs.promises.rm(path.join(folder, 'program'), { recursive: true, force: true });
  pages = await openProgram(...LINKS);
  ok('kept from an older version', await pages[1].evaluate(() => EDITION) === 'older');
  await pause(1000);
  await browser.close();
  await closeDoor();
  await openDoor();
  pages = await openProgram(...LINKS);
  await Promise.all(pages.map(p => p.waitForFunction(e => EDITION === e, edition, { timeout: 15000 })));
  await send('/simulate', { kind: 'chat', who: 'Ana', message: 'third' });
  await Promise.all(pages.slice(0, 2).map(p => says(p, 'third')));
  console.log('ok: after an update, they change by themselves to the new one');
  await pause(2500);
  const again = asked.filter(u => u.startsWith('/overlay') && !u.includes('inside')).length;
  ok(`only once: ${again}`, again <= LINKS.length);

  const kept = async u => (await fetch(U + u)).headers.get('cache-control') !== 'no-store';
  const never = ['/', '/mobile', '/config', '/state?m=feed', '/overlay?m=feed&view', '/overlay?m=feed&inside', '/overlay?m=audio&listen', '/common.js', '/common.js?e=older'];
  ok('nothing else is kept', !(await Promise.all(never.map(kept))).some(Boolean) && await kept('/overlay?m=feed') && await kept('/common.js?e=' + edition));
  console.log('All good.');
})().catch(e => { console.error(e); process.exitCode = 1; }).finally(async () => { await browser?.close().catch(() => 0); app?.kill(); process.exit(); });

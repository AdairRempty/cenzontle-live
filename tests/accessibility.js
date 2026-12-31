#!/usr/bin/env node
/* Goes through every page with axe, in both languages, looking for what gets in the way of people with disabilities:

     node tests/accessibility.js [program]        needs Playwright and axe-core

   It checks the automatic part of WCAG 2.2, level AA. It does not replace trying it with a screen reader. */
const { chromium } = require('playwright'), { spawn } = require('child_process'), fs = require('fs'), os = require('os'), path = require('path');
const AXE = fs.readFileSync(require.resolve('axe-core/axe.min.js'), 'utf8'), PORT = '8917', U = 'http://127.0.0.1:' + PORT;
const RULES = ['wcag2a', 'wcag2aa', 'wcag21a', 'wcag21aa', 'wcag22aa'];
const folder = fs.mkdtempSync(path.join(os.tmpdir(), 'accessibility-'));
const app = spawn(process.argv[2] ?? path.join(__dirname, '../target/release/cenzontle-live'), ['--port', PORT, '--no-voice'],
  { stdio: 'ignore', env: { ...process.env, XDG_CONFIG_HOME: folder, APPDATA: folder } });

(async () => {
  for (let i = 0; ; i++) {
    if (await fetch(U + '/config').then(r => r.ok, () => false)) break;
    if (i > 60) throw new Error('the app does not answer');
    await new Promise(r => setTimeout(r, 250));
  }
  // With something in the main overlay, so that its editor has everything that can be used in it.
  const frame = (x, y, wide, tall) => ({ frame: { x, y, wide, tall } });
  await fetch(U + '/config', { method: 'POST', headers: { 'X-Panel': '1' }, body: JSON.stringify({ scene: { places: { goals: frame(76, 173, 500, 200), feed: frame(76, 500, 700, 500), gifters: { ...frame(600, 173, 327, 387), locked: true } }, order: ['goals', 'gifters', 'feed'] } }) });
  const b = await chromium.launch({ executablePath: process.env.CHROME });
  let bad = 0;
  const both = ['/help', '/terms', '/overlay?m=goals&view'];
  await Promise.all([['en-US', 1200], ['es-MX', 1200], ['en-US', 390], ['es-MX', 390]].map(async ([locale, width]) => {
    const c = await b.newContext({ locale, viewport: { width, height: 800 } }), p = await c.newPage();
    let own = ['/mobile#live', '/mobile#voice', '/mobile#activities', '/mobile#more']; // a phone goes to its own view
    if (width > 500) {
      await p.goto(U + '/');
      own = await p.$$eval('[data-page]', l => [...new Set(l.map(e => e.dataset.page))].map(s => '/#' + s));
    }
    for (const address of [...own, ...both]) {
      await p.goto('about:blank');
      await p.goto(U + address);
      await p.waitForTimeout(500);
      await p.evaluate(() => { for (const d of document.querySelectorAll('details')) d.open = true; });
      await p.waitForTimeout(200);
      await p.evaluate(AXE);
      const { violations, passes } = await p.evaluate(rules => axe.run(document, { runOnly: rules }), RULES);
      if (!passes.length) throw new Error(address + ' was not checked');
      for (const v of violations) for (const n of v.nodes) {
        bad++;
        console.log(`FAILED: ${locale} ${width}px ${address}: ${v.id}: ${n.html.slice(0, 160)}\n        ${n.failureSummary.split('\n').slice(1).join(' ')}`);
      }
      console.log(`ok: ${locale} ${width}px ${address}, ${passes.length} rules`);
    }
  }));
  await b.close();
  if (bad) throw new Error(`${bad} barriers`);
  console.log('All good.');
})().then(() => app.kill(), e => { app.kill(); console.error(e); process.exit(1); });

// The pictures of the help that goes inside the app: small copies of those of the manual, after tests/screenshots.js.
//   node tests/help-pictures.js
// It takes the ones src/web/help.html names, leaves them in src/web/help/ and writes their size there, so that the page does not jump.
const fs = require('fs'), path = require('path');
const { chromium } = require('playwright');
const ROOT = path.join(__dirname, '..'), PAGE = path.join(ROOT, 'src/web/help.html'), TO = path.join(ROOT, 'src/web/help');
/** Of the manual's, which are twice as big as what they show. */
const PART = .72, QUALITY = .7;

(async () => {
  const b = await chromium.launch(), p = await b.newPage();
  let page = fs.readFileSync(PAGE, 'utf8'), total = 0;
  const names = [...new Set([...page.matchAll(/<img src="\/help\/([\w/-]+)\.webp"/g)].map(m => m[1]))];
  fs.rmSync(TO, { recursive: true, force: true });
  fs.mkdirSync(path.join(TO, 'es'), { recursive: true });
  for (const name of names) {
    const [data, width, height] = await p.evaluate(async ([url, part, quality]) => {
      const i = new Image(); i.src = url; await i.decode();
      const c = Object.assign(document.createElement('canvas'), { width: Math.round(i.width * part), height: Math.round(i.height * part) }), g = c.getContext('2d');
      g.imageSmoothingQuality = 'high';
      g.drawImage(i, 0, 0, c.width, c.height);
      return [c.toDataURL('image/webp', quality), Math.round(i.width / 2), Math.round(i.height / 2)];
    }, ['data:image/webp;base64,' + fs.readFileSync(path.join(ROOT, 'docs', name + '.webp'), 'base64'), PART, QUALITY]);
    const bytes = Buffer.from(data.split(',')[1], 'base64');
    fs.writeFileSync(path.join(TO, name + '.webp'), bytes);
    total += bytes.length;
    page = page.replaceAll(new RegExp(`(<img src="/help/${name}\\.webp")(?: width="\\d+" height="\\d+")?`, 'g'), `$1 width="${width}" height="${height}"`);
  }
  fs.writeFileSync(PAGE, page);
  console.log(names.length, 'pictures,', Math.round(total / 1024), 'KB');
  await b.close();
})();

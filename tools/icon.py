#!/usr/bin/env python3
"""Draws the app's icon, a mockingbird singing, in the formats the systems ask for:

  python3 tools/icon.py        needs Node with Playwright, to turn the drawing into images for Windows
"""
import base64, json, struct, subprocess
from pathlib import Path

ROOT = Path(__file__).parent.parent
PINK, PURPLE, BACKGROUND = "#ff6b93", "#c3b1f5", "#16171b"
# The eye is a hole: it runs the opposite way to the body.
BIRD = ("M296 128C322 128 342 138 352 154L418 132L368 182L412 202L357 212C364 244 376 268 368 304C358 354 310 384 254 381"
        "C234 380 216 375 203 367L124 432C104 446 78 420 92 400L172 312C206 268 232 238 238 200C242 156 264 128 296 128z"
        "M301 178a13 13 0 1 0 26 0a13 13 0 1 0 -26 0z")
WING = "M320 252C304 238 284 240 270 252C260 294 240 322 196 346C262 344 314 312 320 252z"
SONG = "M446 132a62 62 0 0 1 2 76M482 108a106 106 0 0 1 3 124"
# Everything fits in the circle to which some phones trim icons.
SCALE, X, Y = 0.79, 23, 35


def svg(song=True, place=f"translate({X} {Y}) scale({SCALE})"):
    waves = f'<path d="{SONG}" fill="none" stroke="{PURPLE}" stroke-width="20" stroke-linecap="round"/>' if song else ""
    return (f'<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 512 512"><rect width="512" height="512" rx="112" fill="{BACKGROUND}"/>'
            f'<g transform="{place}"><path d="{BIRD}" fill="{PINK}"/><path d="{WING}" fill="{PURPLE}"/>{waves}</g></svg>\n')


def png(drawings):
    """[(svg, size)] -> images."""
    code = """const { chromium } = require('playwright');
(async () => { const b = await chromium.launch(), out = [];
  for (const [svg, size] of JSON.parse(process.argv[1])) {
    const p = await b.newPage({ viewport: { width: size, height: size } });
    await p.setContent(`<style>body{margin:0}svg{display:block}</style>` + svg);
    out.push((await p.screenshot({ omitBackground: true })).toString('base64'));
  }
  console.log(JSON.stringify(out)); await b.close(); })()"""
    out = subprocess.run(["node", "-e", code, json.dumps(drawings)], check=True, capture_output=True, text=True).stdout
    return [base64.b64decode(i) for i in json.loads(out)]


def ico(images):
    """[(size, png)] -> .ico"""
    entries, data, start = b"", b"", 6 + 16 * len(images)
    for size, image in images:
        entries += struct.pack("<BBBBHHII", size % 256, size % 256, 0, 0, 1, 32, len(image), start + len(data))
        data += image
    return struct.pack("<HHH", 0, 1, len(images)) + entries + data


(ROOT / "src/web/icon.svg").write_text(svg())
(ROOT / "android/res/values/icon.xml").write_text(f"""<?xml version="1.0" encoding="utf-8"?>
<!-- Made by tools/icon.py -->
<resources>
  <string name="bird" translatable="false">{BIRD}</string>
  <string name="wing" translatable="false">{WING}</string>
  <string name="song" translatable="false">{SONG}</string>
</resources>
""")
# When it is tiny, the bird alone and bigger.
sizes = [16, 24, 32, 48, 256]
drawings = [svg(False, "translate(-46 -64) scale(1.14)") if s <= 32 else svg() for s in sizes]
images = png([(d.replace("<svg ", f'<svg width="{s}" height="{s}" '), s) for d, s in zip(drawings, sizes)])
(ROOT / "src/icon.ico").write_bytes(ico(list(zip(sizes, images))))
# For the Microsoft Store. Windows picks the one that fits each screen, so none is stretched: the name says its size.
folder = ROOT / "windows/icons"
folder.mkdir(exist_ok=True)
files = {f"{name}.scale-{scale}": (size * scale + 50) // 100 for name, size in (("small", 44), ("store", 50), ("medium", 150)) for scale in (100, 125, 150, 200, 400)}
# The taskbar and the lists ask for these, without a square of the system's colour behind.
files |= {f"small.targetsize-{size}_altform-unplated": size for size in sizes}
drawings = [svg(False, "translate(-46 -64) scale(1.14)") if s <= 32 else svg() for s in files.values()]
for (name, size), image in zip(files.items(), png([(d.replace("<svg ", f'<svg width="{s}" height="{s}" '), s) for d, s in zip(drawings, files.values())])):
    (folder / f"{name}.png").write_bytes(image)

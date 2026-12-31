// The copies of the settings, alone or with the sounds, images and videos. It is only downloaded when someone saves or restores one.
// With files, a copy is a normal .zip, that anyone can open: it is packed here, one file at a time, and the app does not have to hold
// them all in memory. They are not compressed again: images and videos already are.
document.head.append(el("style", { textContent: `
  #copy { width: min(94vw, 440px); margin: auto; padding: 16px 18px; color: inherit; background: #26282f; border: 1px solid var(--border); border-radius: 12px; }
  #copy::backdrop { background: #0006; }
  #copy > * + * { margin-top: 12px; }
  #copy h2 { font-size: 17px; }
  #copy .row button { flex: 1 1 auto; }
` }));

const SETTINGS_FILE = "settings.json", MAX_SIZE = 20 * 1024 * 1024;
/** Those that the app shows: see `type_of`. */
const FILE_NAME = /(?:^|\/)files\/([a-z0-9-]+\.(?:wav|png|jpg|jpeg|gif|webp|mp4|webm))$/i;
/** The one it gives to what is uploaded. Whoever put a file in its folder by hand may have used another. */
const safeName = name => "a-" + name.toLowerCase().replace(/^a-/, "").replace(/-+/g, "-").replace(/^-|-(?=\.)/g, "");
const CRC = Uint32Array.from({ length: 256 }, (_, n) => { for (let i = 0; i < 8; i++) n = n & 1 ? n >>> 1 ^ 0xedb88320 : n >>> 1; return n; });
const crcOf = bytes => { let c = ~0; for (const b of bytes) c = CRC[(c ^ b) & 255] ^ c >>> 8; return ~c >>> 0; };
/** Numbers of 2 or 4 bytes, one after another. */
function numbers(...all) {
  const v = new DataView(new ArrayBuffer(all.reduce((n, [size]) => n + size, 0)));
  let at = 0;
  for (const [size, value] of all) { size === 2 ? v.setUint16(at, value, true) : v.setUint32(at, value, true); at += size; }
  return v.buffer;
}
/** `entries`: name and what gives its Blob. */
async function pack(entries, progress) {
  const parts = [], index = [];
  let at = 0, indexSize = 0;
  for (const [i, [name, read]] of entries.entries()) {
    progress(i + 1);
    const blob = await read(), title = new TextEncoder().encode(name), crc = crcOf(new Uint8Array(await blob.arrayBuffer()));
    // Version, UTF-8 names, uncompressed, no time and the first day that fits, and then sizes.
    const common = [[2, 20], [2, 0x800], [2, 0], [2, 0], [2, 33], [4, crc], [4, blob.size], [4, blob.size], [2, title.length], [2, 0]];
    parts.push(numbers([4, 0x04034b50], ...common), title, blob);
    index.push(numbers([4, 0x02014b50], [2, 20], ...common, [2, 0], [2, 0], [2, 0], [4, 0], [4, at]), title);
    at += 30 + title.length + blob.size;
    indexSize += 46 + title.length;
  }
  return new Blob([...parts, ...index, numbers([4, 0x06054b50], [2, 0], [2, 0], [2, entries.length], [2, entries.length], [4, indexSize], [4, at], [2, 0])], { type: "application/zip" });
}
/** What is inside: name → what gives its Blob. Null if it is not a .zip. Also those that someone packed again with another program. */
async function unpack(zip) {
  const view = async (from, to) => new DataView(await zip.slice(from, to).arrayBuffer());
  const start = Math.max(0, zip.size - 65557), tail = await view(start, zip.size);
  let end = tail.byteLength - 22;
  while (end >= 0 && tail.getUint32(end, true) !== 0x06054b50) end--;
  if (end < 0) return null;
  const from = tail.getUint32(end + 16, true), index = await view(from, from + tail.getUint32(end + 12, true)), inside = new Map();
  for (let i = 0; i + 46 <= index.byteLength && index.getUint32(i, true) === 0x02014b50;) {
    const [method, crc, packed, size] = [index.getUint16(i + 10, true), index.getUint32(i + 16, true), index.getUint32(i + 20, true), index.getUint32(i + 24, true)];
    const [title, extra, comment, at] = [index.getUint16(i + 28, true), index.getUint16(i + 30, true), index.getUint16(i + 32, true), index.getUint32(i + 42, true)];
    const name = new TextDecoder().decode(new Uint8Array(index.buffer, i + 46, title)).replaceAll("\\", "/");
    inside.set(name, async () => {
      if (size > MAX_SIZE || ![0, 8].includes(method)) throw new Error(`${name}: ${t("is not a file that can be used here.")}`);
      const h = await view(at, at + 30), body = at + 30 + h.getUint16(26, true) + h.getUint16(28, true), data = zip.slice(body, body + packed);
      const blob = method ? await new Response(data.stream().pipeThrough(new DecompressionStream("deflate-raw"))).blob() : data;
      if (blob.size !== size || crcOf(new Uint8Array(await blob.arrayBuffer())) !== crc) throw new Error(`${name}: ${t("The copy is damaged.")}`);
      return blob;
    });
    i += 46 + title + extra + comment;
  }
  return inside;
}

/** The sounds and images some settings use. */
const usedIn = c => distinctNames([c.avatar_closed, c.avatar_open, ...(c.rules ?? []).flatMap(r => [...r.sounds?.files ?? [], r.image]), ...Object.values(c.sounds ?? {}).flatMap(s => s.files ?? [])]).filter(f => f[0] !== ":");
const howManyFiles = n => t(n === 1 ? "{} sound, image or video" : "{} sounds, images and videos").replace("{}", number(n));

/** Asks in a window of its own. Each option is its text and what it does; the first one is the main one. `after`: once it is closed. */
function ask(title, body, options, after) {
  const box = $("#copy") ?? el("dialog", { id: "copy", "aria-labelledby": "copy-title" }), status = el("p", { role: "status", className: "note" });
  const run = action => async () => {
    for (const b of box.querySelectorAll("button, input")) b.disabled = true;
    const done = await attempt(() => action(text => write(status, text)));
    box.close();
    if (done && after) attempt(after);
  };
  document.body.append(box);
  box.replaceChildren(el("h2", { id: "copy-title", textContent: t(title) }), ...body, status,
    el("div", { className: "row" }, ...options.map(([text, action], i) => button(text, run(action), i ? {} : { className: "primary" })), button(t("Cancel"), () => box.close())));
  // Halfway, what was already saved would not match the settings.
  box.oncancel = e => { if (box.querySelector("button:disabled")) e.preventDefault(); };
  box.showModal();
}

function saveCopy() {
  const personal = el("input", { type: "checkbox", checked: true }), date = new Date().toISOString().slice(0, 10);
  const give = (blob, extension) => {
    const url = URL.createObjectURL(blob);
    el("a", { href: url, download: `cenzontle-live-${date}.${extension}` }).click();
    setTimeout(() => URL.revokeObjectURL(url), 60000);
  };
  const settings = async () => { await lastSave; return request("/backup" + (personal.checked ? "" : "?share=1")); };
  const alone = async () => give(new Blob([JSON.stringify(await settings())], { type: "application/json" }), "json");
  const everything = async say => {
    const copy = await settings();
    // Without what is personal, only those its settings use: the rest nobody asked for.
    const those = personal.checked ? files : usedIn(copy.shared).filter(f => files.includes(f));
    const read = f => async () => {
      const r = await fetch("/files/" + f);
      if (!r.ok) throw new Error(`${fileName(f)}: ${await r.text()}`);
      return r.blob();
    };
    const entries = [[SETTINGS_FILE, async () => new Blob([JSON.stringify(copy)])], ...those.map(f => ["files/" + f, read(f)])];
    give(await pack(entries, n => say(`${t("Saving…")} ${n} / ${entries.length}`)), "zip");
  };
  ask("Export", [
    el("label", {}, personal, t("Include my personal information")),
    el("p", { className: "note" }, t("Your username, your accounts, who you block, your profiles and the points. Never passwords.")),
  ], files.length ? [[`${t("Everything")} (${howManyFiles(files.length)})`, everything], [t("Only the settings"), alone]] : [[t("Export"), alone]]);
}

/** Puts back the files. The ones here with the same name and something else inside stay: the new one gets another name, also in `copy`. */
async function putFiles(copy, inside, say) {
  const here = new Set(files), renamed = new Map();
  let i = 0;
  for (const [name, read] of inside) {
    say(`${t("Uploading…")} ${++i} / ${inside.length}`);
    const blob = await read();
    let free = safeName(name);
    if (here.has(free)) {
      const [mine, theirs] = await Promise.all([fetch("/files/" + free).then(r => r.arrayBuffer()), blob.arrayBuffer()]);
      if (mine.byteLength === theirs.byteLength && crcOf(new Uint8Array(mine)) === crcOf(new Uint8Array(theirs))) { renamed.set(name, free); continue; }
      const [, base, extension] = /^(.*)(\.[^.]+)$/.exec(free);
      for (let n = 2; here.has(free); n++) free = `${base.slice(0, 54)}-${n}${extension}`;
    }
    renamed.set(name, free);
    await send("/file?name=" + free.slice(2), blob);
    here.add(free);
  }
  return JSON.parse(JSON.stringify(copy), (_, v) => typeof v === "string" && renamed.get(v) || v);
}

async function restoreCopy(file) {
  let imported;
  const bad = () => new Error(t("That file is not a copy made by this app."));
  const all = await unpack(file).catch(() => null), settings = all && [...all].find(([name]) => name === SETTINGS_FILE || name.endsWith("/" + SETTINGS_FILE));
  if (all && !settings) throw bad();
  const blob = settings ? await settings[1]() : file, copy = await blob.text().then(JSON.parse).catch(() => { throw bad(); });
  if (!copy?.config && !copy?.shared) throw bad();
  const inside = [...all ?? []].map(([name, read]) => [FILE_NAME.exec(name)?.[1], read]).filter(([name]) => name);
  const restore = withFiles => async say => {
    await send("/restore", withFiles ? await putFiles(copy, inside, say) : copy);
    await load();
    const missing = usedIn(config).filter(f => !files.includes(f));
    const lost = !missing.length ? "" : `. ${t("Your rules use files that are not on this computer:")} ${missing.slice(0, 5).map(fileName).join(", ")}${missing.length > 5 ? "…" : ""}`;
    imported = () => withUndo(t("Settings imported") + lost, () => send("/restore-undo"), back => back ? showSettings(back) : showProfiles());
  };
  ask("Import", [
    el("p", {}, t(copy.shared ? "Its settings replace yours. Your username, your accounts, who you block, your profiles and the points stay." : "Replace the current settings and points with those of the copy?")),
    ...inside.length ? [el("p", {}, `${t("It also brings:")} ${howManyFiles(inside.length)}.`)] : [],
  ], inside.length ? [[t("Everything"), restore(true)], [t("Only the settings"), restore(false)]] : [[t("Import"), restore(false)]],
    () => imported?.());
}

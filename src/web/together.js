// A worker shared by every overlay open in the same program (OBS, LIVE Studio…). It asks the app once for all of
// them, and wakes a page only when what that page shows has changed. Each one asking on its own, more than once
// per second, was most of what the overlays cost.
importScripts("/common.js" + location.search);

/** To whoever has had no news for this long, the same is sent again: silence means that this worker ended. */
const REASSURE = 15000;
/** An open page asks again before this. */
const FORGET = 60000;

/** What the app last sent of each overlay, as text: cheap to compare and to hand over. */
const latest = new Map();
/** When each overlay was last asked for. */
const asked = new Map();
/** The pages waiting for news. After each answer they ask again: nothing has to notice that one was closed. */
const waiting = new Set();
let request, isNew = false;

self.onconnect = ({ ports: [port] }) => {
  const page = { port };
  port.onmessage = ({ data: module }) => {
    const opened = !page.module;
    Object.assign(page, { module, since: performance.now() });
    waiting.add(page);
    asked.set(module, page.since);
    if (!opened) return answer();
    // To a page just opened, what there is now: the time left of a countdown would be that of a while ago.
    latest.delete(module);
    isNew = true;
    if (request) request.hurry();
    else request = follow(address, receive, { min: 700, onFail: answer });
  };
};

function address(version) {
  for (const [module, when] of asked) if (performance.now() - when > FORGET) asked.delete(module);
  const v = isNew ? "" : version; // without one, the app answers at once
  isNew = false;
  return withKey(`/state?all=${[...asked.keys()]}&v=${v}`);
}
function receive({ all }) {
  for (const module in all) latest.set(module, JSON.stringify(all[module]));
  answer();
}
function answer() {
  for (const page of waiting) {
    const news = latest.get(page.module);
    // To one just opened it is told even that there is no news: the app is closed, and this worker is not.
    if ((!news || news === page.has) && page.told && performance.now() - page.since < REASSURE) continue;
    waiting.delete(page);
    page.told = true;
    page.port.postMessage(page.has = news);
  }
}

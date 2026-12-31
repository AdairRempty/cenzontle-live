// Song requests, the same in the panel and in the phone view: they are drawn in #songs.
document.head.append(Object.assign(document.createElement("style"), { textContent: `
  #song-requests { display: grid; gap: 12px; }
  #song-requests h3 { margin: 0; font-size: 15px; }
  #song-requests ul { list-style: none; margin: 0; padding: 0; max-height: 50vh; overflow-y: auto; }
  .song { display: flex; gap: 6px 10px; align-items: center; padding: 8px 0; }
  li.song { border-top: 1px solid var(--line); }
  .song > div { flex: 1; min-width: 0; overflow-wrap: anywhere; }
  .song img { width: 56px; height: 56px; object-fit: contain; border-radius: 4px; }
  .song a { color: inherit; }
  .song button { flex: none; width: 44px; min-height: 44px; padding: 0; }
  .song.current b { font-size: 17px; }
  #spotify-callback { overflow-wrap: anywhere; }
  .from-spotify { display: inline-flex; gap: 6px; align-items: center; font-size: 13px; color: var(--soft); }
  .from-spotify svg { width: 21px; height: 21px; fill: #1ed760; stroke: none; }
` }));

function buildSongs() {
  const text = el("input", { className: "grows", "aria-label": t("Add song"), placeholder: t("Add song"), maxLength: 200, autocomplete: "off" });
  const add = button("", () => {
    if (!text.value.trim()) return text.focus();
    sendSong("/song-request", { text: text.value }).then(ok => { if (ok) text.value = ""; });
  }, { title: t("Add song"), "aria-label": t("Add song") });
  add.append(icon("add"));
  text.addEventListener("keydown", e => { if (e.key === "Enter") { e.preventDefault(); add.click(); } });
  const clear = buttonWith("erase", "Clear the list", () => { if (confirm(t("Remove every song from the list?"))) sendSong("/songs-clear"); });
  $("#song-requests").append(
    el("div", { id: "songs-problem", className: "highlight", role: "status" }),
    el("div", { id: "songs-list" }),
    el("div", { className: "row" }, text, add),
    Object.assign(clear, { id: "songs-clear" }),
  );
}
const sendSong = (path, data) => attempt(() => send(path, data ?? {})).then(ok => { now.hurry(); return ok; });

let previousSongs;
/** `d`: what the app sends; null if it is not used. */
function setSongs(d) {
  if (previousSongs === undefined) buildSongs();
  // On the phone the switch is right here; in the panel it is one more setting. It is always painted: if a tap could
  // not be saved, it goes back to how things really are.
  const switchBox = $("#songs-enabled");
  if (switchBox && !saving) switchBox.checked = !!d?.enabled;
  const now = JSON.stringify(d);
  if (now === previousSongs) return;
  previousSongs = now;
  d ??= { enabled: false, spotify: "no", problem: "", current: null, requested: [] };
  const withSpotify = d.spotify === "yes", box = $("#songs-list"), focused = document.activeElement?.dataset?.song;
  const row = [...box.querySelectorAll("li")].indexOf(document.activeElement?.closest("li"));

  const problem = d.spotify === "signing_in" ? t("Connecting to Spotify…") : t(d.problem);
  $("#songs-problem").textContent = problem;
  $("#songs-problem").hidden = !problem;
  $("#songs-clear").hidden = !d.requested.length;

  // The name of each button says which song it is for; `data-song` lets the focus return to it when drawing
  // again.
  const action = (drawing, name, c, path, className = "") => {
    const b = button("", () => sendSong(path, { n: c.n }), { title: name, "aria-label": `${name}: ${c.title}`, className: className, "data-song": path + (c.n ?? "") });
    b.append(icon(drawing));
    return b;
  };
  const data = (c, extra) => {
    const title = el("b", { textContent: c.title });
    return el("div", {}, c.url ? el("a", { href: c.url, target: "_blank", rel: "noreferrer" }, title) : title,
      el("div", { className: "note", textContent: [c.artist, c.nick, extra].filter(Boolean).join(" · ") }));
  };
  const parts = [];
  if (d.current) {
    const a = d.current, box = el("div", { className: "song current" });
    if (a.cover) box.append(el("img", { src: a.cover, alt: "", referrerPolicy: "no-referrer" }));
    box.append(data(a, withSpotify && !a.playing ? t("paused") : ""), withSpotify ? action("skip", t("Skip song"), a, "/song-next") : action("ready", t("Done"), a, "/song-next"));
    parts.push(el("h3", { textContent: t("Now") }), box);
  }
  const waiting = d.requested.find(c => c.phase === "queue");
  if (d.requested.length) parts.push(el("h3", { textContent: `${t("List")} (${d.requested.length})` }), el("ul", {}, ...d.requested.map(c => {
    const extra = { searching: t("searching…"), sent: t("next") }[c.phase], row = el("li", { className: "song" }, data(c, extra));
    if (c.phase === "approve") row.append(action("ready", t("Accept"), c, "/song-approve", "primary"));
    // The first of those waiting already is the next one.
    if (c.phase === "queue" && c !== waiting) row.append(action("forward", t("Play next"), c, "/song-first"));
    row.append(action("remove", c.phase === "approve" ? t("Reject") : t("Remove song"), c, "/song-remove"));
    return row;
  })));
  if (!parts.length) parts.push(el("div", { className: "note", textContent: `${t("No requests.")} ${d.enabled && config?.songs ? config.songs.command + " Hey Jude" : ""}` }));
  if (withSpotify) parts.push(el("div", { className: "from-spotify" }, icon("spotify"), "Spotify"));
  const scrolled = box.querySelector("ul")?.scrollTop ?? 0;
  box.replaceChildren(...parts);
  if (scrolled && box.querySelector("ul")) box.querySelector("ul").scrollTop = scrolled;
  // A song that was put forward no longer has that button: the row itself is told, where it is now.
  const moved = focused?.startsWith("/song-first") && !box.querySelector(`[data-song="${focused}"]`) && box.querySelector(`[data-song="${focused.replace("first", "remove")}"]`)?.closest("li");
  if (moved) { moved.tabIndex = -1; moved.focus(); }
  // If its button is gone, the focus moves to the one that takes its place.
  else if (focused) (box.querySelector(`[data-song="${focused}"]`) ?? [...box.querySelectorAll("li")].slice(0, row + 1).at(-1)?.querySelector("button:last-child") ?? $("#song-requests input")).focus();

  const toApprove = d.requested.filter(c => c.phase === "approve").length;
  for (const bubble of document.querySelectorAll("[data-to-approve]")) {
    bubble.hidden = !toApprove;
    bubble.textContent = toApprove || "";
  }
  if (switchBox) $("#songs-in-use").hidden = !d.enabled && !d.requested.length && !d.current;
  if ($("#spotify-state")) {
    $("#spotify-state").textContent = problem || (withSpotify ? t("Connected") : "");
    $("#spotify-login").hidden = withSpotify;
    $("#spotify-logout").hidden = !withSpotify;
  }
}

// ---- Connect Spotify (only in the panel) ----
if ($("#spotify-login")) {
  $("#spotify-login").onclick = () => attempt(async () => {
    const id = form.elements["songs.spotify"], terms = form.elements["songs.spotify_terms"], missing = !id.value.trim() ? id : !terms.checked ? terms : null;
    missing?.focus();
    // In another tab: leaving this one would silence the voice, and Spotify can't be opened inside another
    // page. It has to be opened now; after waiting for a response, the browser would block it. In the Android
    // app there are no tabs: there, external things open only in the browser.
    const tab = missing || environment.android ? null : window.open("", "_blank");
    try {
      await save(); // the Client ID just pasted
      if (missing) throw new Error(missing === id ? t("Paste your Spotify app's Client ID first.") : t("Accept the terms of use first."));
      const { url } = await send("/spotify-login", {});
      if (!tab) return top.location.href = url;
      tab.opener = null;
      tab.location.href = url;
    } catch (e) { tab?.close(); throw e; }
  });
  $("#spotify-logout").onclick = () => sendSong("/spotify-logout");
  $("#spotify-copy").onclick = () => copyText(environment.spotify_callback);
}
/** The address to register in Spotify depends on where the panel is opened from. */
function setCallback() {
  const callback = environment.spotify_callback;
  $("#spotify-callback").textContent = callback ?? t("Spotify requires HTTPS: open the panel through your domain or on the app's computer.");
  $("#spotify-copy").hidden = !callback;
}
if ($("#songs-enabled")) $("#songs-enabled").onchange = e =>
  attempt(() => save({ songs: { ...config.songs, enabled: e.target.checked } })).then(() => now.hurry());

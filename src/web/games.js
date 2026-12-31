// The timer and the games, the same in the panel and in the phone view: they fill #timer-time, #raffle, #poll, #quiz, #race, #counters,
// #wheel, #credits, #duel and #auction. What is open is also said on top of all of them.
const startGame = (path, data) => attempt(() => send(path, data)).then(ok => { now.hurry(); return ok; });
const askFor = (text, extra = {}) => { const field = el("input", { autocomplete: "off", ...extra }); return [el("label", {}, t(text) + " ", field), field]; };
const minutesFor = (value, extra) => askFor("Minutes", { type: "number", min: 0.5, max: 600, step: "any", value, inputMode: "decimal", ...extra });
/** Another text for a button that has an icon. */
const relabel = (b, text) => { if (b.lastChild.data !== t(text)) b.lastChild.data = t(text); };

/** To the title of the box where `e` is. */
function toTitle(e) {
  const title = e.closest(".box").querySelector("h2, h3");
  title.tabIndex = -1;
  title.focus({ preventScroll: true });
}
/** Runs `change`. If it hid or turned off what had the keyboard, this goes to the next thing that can be done in `box`. */
function keepFocus(box, change) {
  const had = document.activeElement, inside = box.contains(had);
  change();
  if (!inside || !had.disabled && had.checkVisibility()) return;
  // On a phone, a field would open its keyboard without anybody asking for it.
  const what = matchMedia("(pointer: coarse)").matches ? "button, summary" : "button, input, select, summary";
  [...box.querySelectorAll(what)].find(e => !e.disabled && e.checkVisibility())?.focus();
}
/** Says what was done and how to go back. `gone`: what had the keyboard no longer exists. */
function offerUndo(box, text, back, gone) {
  notify(text, { button: t("Undo"), async action() {
    if (!await attempt(back)) return;
    notify("");
    toTitle(box);
    now.hurry();
  } });
  if (gone) $("#notice-button").focus();
}

// ---- Buttons of one's own: the rules that wait for a finger ----
document.head.append(el("style", { textContent: `
  #my-buttons { display: grid; grid-template-columns: repeat(auto-fill, minmax(min(100%, 104px), 1fr)); gap: 8px; max-height: min(30vh, 190px); overflow-y: auto; overscroll-behavior: contain; flex: none; }
  #my-buttons button { position: relative; min-height: 48px; padding: 6px 10px; line-height: 1.2; white-space: normal; overflow-wrap: anywhere; justify-content: center; }
  #my-buttons button[hidden] { display: none; }
  #button-search { flex: none; box-sizing: border-box; width: 100%; }
  #button-search:not([hidden]) ~ #my-buttons { border-top: 0; }
  #pressed.none { padding-bottom: 10px; }
  #my-buttons .done { border-color: var(--ok); }
  #my-buttons .done::after { content: "✓"; content: "✓" / ""; position: absolute; top: 1px; right: 5px; color: var(--ok); font-weight: 700; }` }));
/** Their names. Of two that are the same, the app uses the last one. */
const buttonNames = () => [...new Map(config.rules.filter(r => r.when === "button" && !r.off && r.filter.trim()).map(r => [simple(r.filter), r.filter])).values()];
let drawnButtons = "";
/** From here on they do not all fit, and with hundreds nobody would find theirs. */
const MANY_BUTTONS = 13;
const buttonSearch = el("input", { type: "search", id: "button-search", hidden: true, placeholder: t("Search for a button"), autocomplete: "off", oninput: findButtons,
  onkeydown(e) { if (e.key === "Enter") { e.preventDefault(); $("#my-buttons button:not([hidden])")?.focus(); } } });
buttonSearch.ariaLabel = buttonSearch.placeholder;
$("#my-buttons").before(buttonSearch);
function findButtons() {
  const wanted = buttonSearch.hidden ? "" : simple(buttonSearch.value);
  let found = 0;
  for (const b of $("#my-buttons").children) found += !(b.hidden = !simple(b.textContent).includes(wanted));
  $("#pressed").className = found ? "only-heard" : "note none";
  write($("#pressed"), found ? "" : t("Nothing found."));
}
/** Next to the chat, always at hand. Without any there is nothing new to see. Returns whether they are others. */
function setMyButtons() {
  const names = buttonNames(), box = $("#my-buttons"), now = JSON.stringify(names);
  if (now === drawnButtons) return;
  drawnButtons = now;
  box.hidden = !names.length;
  box.replaceChildren(...names.map(name => {
    const b = button(name, () => attempt(async () => {
      await hear("/button", { name });
      b.classList.add("done");
      write($("#pressed"), `${name} ✓`);
      clearTimeout(b.clear);
      b.clear = setTimeout(() => { b.classList.remove("done"); write($("#pressed"), ""); }, 1500);
    }));
    return b;
  }));
  buttonSearch.hidden = names.length < MANY_BUTTONS;
  findButtons();
  return true;
}

/** A slip of the finger could erase the hours of a marathon. What the audience adds before it is undone is not lost. */
async function changeTimer(path, data, after) {
  const timer = () => request(`/panel?from=${last}`).then(d => d.timer);
  let before;
  const done = await attempt(async () => { before = await timer(); await send(path, data); });
  now.hurry();
  if (done && before.remaining) offerUndo($("#timer-time"), `${t("Timer")}: ${clock(before.remaining)} → ${clock(after)}`, async () => {
    await send("/timer-set", { add: (before.remaining - after) / 1000 });
    if (before.running && !(await timer()).running) await send("/timer"); // starting over also stopped it
  });
  return done;
}

{ // A little more or less, or the exact time.
  const steps = [-10, -5, -1, 1, 5, 10].map(n => button(`${n < 0 ? "−" : "+"}${Math.abs(n)} min`, () => startGame("/timer-set", { add: n * 60 })));
  const parts = [["Hours", 99], ["Minutes", 5940], ["Seconds", 356400]].map(([name, max]) => askFor(name, { type: "number", min: 0, max, step: 1, placeholder: 0, inputMode: "numeric" }));
  const set = buttonWith("ready", "Set the time", () => {
    const fields = parts.map(p => p[1]), wrong = fields.find(f => !f.checkValidity());
    if (wrong) return wrong.reportValidity();
    if (fields.every(f => !f.value)) return fields[1].focus();
    const [hours, minutes, seconds] = fields.map(f => Number(f.value));
    const total = hours * 3600 + minutes * 60 + seconds;
    changeTimer("/timer-set", { seconds: total }, total * 1000).then(ok => { if (ok) for (const f of fields) f.value = ""; });
  });
  const reset = buttonWith("restore", "Reset", () => changeTimer("/timer-reset", undefined, config.timer.minutes * 60000), { id: "timer-reset", title: t("Back to its starting minutes") });
  const exact = el("div", { className: "exact-time" }, ...parts.map(p => p[0]), set);
  exact.addEventListener("keydown", e => { if (e.key === "Enter" && e.target.matches("input")) { e.preventDefault(); set.click(); } });
  document.head.append(el("style", { textContent: `
    .time-steps { display: grid; grid-template-columns: repeat(auto-fit, minmax(84px, 1fr)); gap: 8px; margin-bottom: 12px; }
    .time-steps button { padding-inline: 4px; white-space: nowrap; }
    .exact-time { display: grid; grid-template-columns: repeat(3, minmax(0, 1fr)); gap: 8px; align-items: end; }
    .exact-time input { width: 100%; }
    .exact-time button { grid-column: 1 / -1; }` }));
  $("#timer-time").append(el("div", { className: "time-steps" }, ...steps), exact, el("div", { className: "row", style: "margin-top: 12px" }, reset));
}

document.head.append(el("style", { textContent: `
  .news { font-size: 1.4em; font-weight: 650; color: var(--highlight); overflow-wrap: anywhere; }
  .news:empty { display: none; }
  .bar { height: 8px; margin: 3px 0 6px; border-radius: 4px; background: #3b3e48; }
  .bar div { height: 100%; border-radius: 4px; background: var(--accent); }
  #poll .wide { grid-column: 1 / -1; }
  @media (forced-colors: active) { .bar { border: 1px solid; } .bar div { background: Highlight; forced-color-adjust: none; } }` }));

/** A form to open something and, while it exists, how it is going. `beside`: what goes next to “Open”. `steps`: its buttons then, besides
    the one that removes it. Returns how to show it: `note` is said after `title`, `ms` is what is left, `news` is what a screen reader says
    when it changes, and `able`, which of the steps can be taken. */
function gameBox(name, { fields, beside = [], open, steps, extra = [], warning }) {
  const box = $("#" + name), go = buttonWith("try-it", "Open", open, { id: name + "-open" }), list = el("div");
  // The clock is apart: read again with every second, it would talk over the voice of the live.
  const called = el("span", { role: "status" }), left = el("span", { role: "timer" }), result = el("div", { className: "news", role: "status" });
  const erase = buttonWith("erase", "Remove", () => { if (confirm(t(warning))) startGame(`/${name}-remove`); });
  const [only, more] = fields, form = more ? el("div", {}, el("div", { className: "fields two-columns", style: "margin-bottom: 12px" }, ...fields), el("div", { className: "row" }, ...beside, go))
    : el("div", { className: "row", style: "align-items: end" }, only, go);
  if (!more) only.className = "grows";
  const state = el("div", { id: name + "-state", style: "margin-bottom: 8px", hidden: true }, el("div", {}, called, left), result, list);
  const buttons = el("div", { className: "row game-steps", hidden: true }, ...steps, erase);
  form.addEventListener("keydown", e => { if (e.key === "Enter" && e.target.matches("input")) { e.preventDefault(); go.click(); } });
  box.append(form, state, ...extra, buttons);
  return (d, how) => keepFocus(box, () => {
    form.hidden = !!d;
    state.hidden = buttons.hidden = !d;
    if (!d) return;
    const { title, note, ms = null, news = "", rows = [], able = [d.open] } = how;
    steps.forEach((b, i) => { b.disabled = !able[i]; });
    write(called, [title, note].filter(Boolean).join(" · "));
    write(left, ms === null ? "" : (title ? " · " : "") + clock(ms));
    write(result, news);
    const drawn = JSON.stringify(rows);
    if (list.dataset.drawn === drawn) return;
    list.dataset.drawn = drawn;
    // Each one is a text, or a text and its part of the whole.
    list.replaceChildren(...rows.map(r => typeof r === "string" ? el("div", { textContent: r })
      : el("div", { textContent: r[0] }, el("div", { className: "bar" }, el("div", { style: `width: ${100 * r[1]}%` })))));
  });
}
const stepOf = (drawing, text, path, extra) => buttonWith(drawing, text, () => startGame(path), extra);

const raffleWord = askFor("Word to enter", { id: "raffle-word", placeholder: t("e.g. me"), enterKeyHint: "go" });
const pick = stepOf("winner", "Pick a winner", "/winner", { className: "primary" });
const entries = buttonWith("ready", "Close entries", () => startGame(games.raffle.open ? "/raffle-close" : "/raffle-reopen"));
const showRaffle = gameBox("raffle", { fields: [raffleWord[0]], open: () => startGame("/raffle", { word: raffleWord[1].value }), steps: [pick, entries],
  warning: "Remove the giveaway? The list of participants is lost." });

const MAX_OPTIONS = 9; // the same as in games.rs
const pollQuestion = askFor("Question", { id: "poll-question" }), pollOptions = el("div", { id: "poll-options", className: "fields two-columns wide" }), pollMinutes = minutesFor("", { placeholder: t("optional") });
pollQuestion[0].className = "wide";
const anotherOption = buttonWith("add", "Add option", () => addOption().focus(), { id: "poll-another" });
function addOption() {
  const n = pollOptions.childElementCount + 1, [label, field] = askFor(`${t("Option")} ${n}`);
  pollOptions.append(label);
  anotherOption.hidden = n >= MAX_OPTIONS;
  return field;
}
addOption(); addOption();
/** For a prediction: which option turned out to be true. Taking part is free and only gives points, so it is not a bet. */
const pollRight = el("div", { id: "poll-right", hidden: true }), showRight = (() => {
  const which = el("select"), [prizeField, prize] = askFor("Points for whoever got it right", { type: "number", min: 0, max: 1000000, value: 10, inputMode: "numeric" });
  const give = buttonWith("winner", "This one was right", () => {
    if (confirm(`${t("This can't be undone.")} ${which.selectedOptions[0].text}`)) startGame("/poll-answer", { option: Number(which.value), points: Number(prize.value) || 0 });
  });
  pollRight.append(el("details", { style: "margin-block: 12px" }, el("summary", {}, t("Was it a prediction?")),
    el("div", { className: "fields two-columns", style: "margin-block: 8px" }, el("label", {}, t("Right answer") + " ", which), prizeField), give));
  return poll => {
    pollRight.hidden = !poll || poll.right !== null;
    prizeField.hidden = !config?.points?.enabled;
    const names = poll ? poll.options.map((o, i) => `${i + 1}. ${o.text}`) : [];
    if ([...which.options].map(o => o.text).join("\n") !== names.join("\n")) which.replaceChildren(...names.map((n, i) => new Option(n, i + 1)));
  };
})();
const showPoll = gameBox("poll", { fields: [pollQuestion[0], pollOptions, pollMinutes[0]], beside: [anotherOption], steps: [stepOf("ready", "Close voting", "/poll-close")], extra: [pollRight],
  open: () => startGame("/poll", { question: pollQuestion[1].value, options: [...pollOptions.querySelectorAll("input")].map(c => c.value), minutes: Number(pollMinutes[1].value) }),
  warning: "Remove the poll? The votes are lost." });

const spinWheel = buttonWith("wheel", "Spin", () => startGame("/wheel"), { className: "primary" }), wheelState = el("div", { role: "status" });
spinWheel.setAttribute("aria-describedby", wheelState.id = "wheel-state");
$("#wheel").firstElementChild.after(el("div", { className: "row" }, spinWheel, wheelState));

const credits = buttonWith("credits", "Start the credits", () => startGame("/credits"));
$("#credits").firstElementChild.after(el("div", { className: "row" }, credits));

const teams = [1, 2].map(n => [askFor(`Team ${n}`, { maxLength: 40 }), askFor("Its gift", { placeholder: t("optional") })]), duelMinutes = minutesFor(3);
for (const [, [, gift]] of teams) gift.setAttribute("list", "gifts-list");
const showDuel = gameBox("duel", { fields: [...teams.flat().map(f => f[0]), duelMinutes[0]], steps: [stepOf("ready", "End now", "/duel-end")],
  open: () => startGame("/duel", { teams: teams.map(([[, name], [, gift]]) => ({ name: name.value, gift: gift.value })), minutes: Number(duelMinutes[1].value) }),
  warning: "Remove the duel? The score is lost." });

const auctionItem = askFor("What is auctioned", { maxLength: 100 }), auctionMinutes = minutesFor(2);
const showAuction = gameBox("auction", { fields: [auctionItem[0], auctionMinutes[0]], steps: [stepOf("ready", "End now", "/auction-end")],
  open: () => startGame("/auction", { item: auctionItem[1].value, minutes: Number(auctionMinutes[1].value) }), warning: "Remove the auction? The amounts are lost." });

const QUIZZES = { word: "Hidden word", letters: "Jumbled letters", number: "Guess the number", sum: "Quick sums", questions: "My questions" };
const whichQuiz = el("select", {}, ...Object.entries(QUIZZES).map(([v, n]) => new Option(t(n), v)));
/** Without overlays, the audience can only follow what is said aloud. */
function onlySpokenGames(yes) {
  for (const o of whichQuiz.options) o.hidden = o.disabled = yes && o.value !== "questions";
  if (yes) whichQuiz.value = "questions";
}
const showQuiz = gameBox("quiz", { fields: [el("label", {}, t("Game") + " ", whichQuiz)], steps: [stepOf("ready", "End now", "/quiz-end")],
  open: () => startGame("/quiz", { game: whichQuiz.value }), warning: "Remove the game?" });

const raceWord = askFor("Word to enter", { maxLength: 40, placeholder: t("e.g. race") });
const showRace = gameBox("race", { fields: [raceWord[0]], steps: [stepOf("try-it", "Start the race", "/race-start")],
  open: () => startGame("/race", { word: raceWord[1].value }), warning: "Remove the race?" });

const showCounters = (() => {
  const box = $("#counters"), list = el("div"), name = el("input", { maxLength: 40, className: "grows", autocomplete: "off", placeholder: t("e.g. Deaths") });
  name.setAttribute("aria-label", t("New counter"));
  const add = buttonWith("add", "Add", () => name.value.trim() ? startGame("/counter-new", { name: name.value }).then(ok => { if (ok) name.value = ""; }) : name.focus());
  name.addEventListener("keydown", e => { if (e.key === "Enter") { e.preventDefault(); add.click(); } });
  document.head.append(el("style", { textContent: `
    #counters { container-type: inline-size; }
    .counter { display: grid; grid-template-columns: minmax(0, 1fr) auto 5.5em auto auto; gap: 8px; align-items: center; margin-bottom: 8px; }
    @container (max-width: 400px) {
      .counter { grid-template-columns: auto minmax(0, 1fr) auto auto; margin-bottom: 14px; }
      .counter span { grid-column: 1 / -1; margin-bottom: -4px; }
    }
    .counter span { overflow-wrap: anywhere; }
    .counter input { width: 100%; text-align: center; font-variant-numeric: tabular-nums; }
    .counter button { min-width: 44px; padding-inline: 8px; }` }));
  box.append(list, el("div", { className: "row" }, name, add));
  let names = "", values = [];
  return counters => {
    const now = JSON.stringify(counters.map(c => c.name));
    if (now !== names) {
      names = now;
      values = counters.map(c => el("input", { type: "number", step: 1, inputMode: "numeric" }));
      list.replaceChildren(...counters.map((c, i) => {
        const labelled = (text, control) => { control.setAttribute("aria-label", `${t(text)}: ${c.name}`); return control; };
        const step = (text, sign, n) => labelled(text, button(sign, () => startGame("/counter", { name: c.name, add: n })));
        labelled("Value", values[i]).onchange = () => startGame("/counter", { name: c.name, value: Math.round(Number(values[i].value) || 0) });
        const erase = labelled("Delete", button("", async () => {
          const { value } = games.counters[i];
          if (await startGame("/counter-delete", { name: c.name })) offerUndo(box, `${t("Removed")}: ${c.name} (${number(value)})`, () => send("/counter-new", { name: c.name, value, at: i }), true);
        }, { title: t("Delete"), className: "icon" }));
        erase.append(icon("erase"));
        return el("div", { className: "counter" }, el("span", { textContent: c.name }), step("One less", "−", -1), values[i], step("One more", "+", 1), erase);
      }));
    }
    counters.forEach((c, i) => { if (document.activeElement !== values[i] && values[i].value !== String(c.value)) values[i].value = c.value; });
  };
})();

/** What is open now. A poll that was forgotten keeps taking the “1” and the “2” of the chat, that nobody hears. */
const showRunning = (() => {
  const GAMES = { raffle: "Giveaway", poll: "Poll", quiz: "Chat games", race: "Marble race", duel: "Duel", auction: "Auction" };
  const buttons = Object.fromEntries(Object.keys(GAMES).map(name => [name, button("", () => { toTitle($("#" + name)); $("#" + name).closest(".box").scrollIntoView(); }, { hidden: true })]));
  const row = el("div", { id: "running", className: "row", role: "group", "aria-label": t("Running"), hidden: true }, el("span", { textContent: t("Running") + ":" }), ...Object.values(buttons));
  $("[data-page=activities] > h2, #activities h2").after(row); // in the line of the title, so that nothing moves when it shows
  return ({ raffle, poll, quiz, race, duel, auction }) => {
    const open = { raffle: raffle.word && (raffle.open || !raffle.winner), poll: poll.open, quiz: quiz?.open, race: race && !race.finished, duel: duel?.open, auction: auction?.open };
    const many = { raffle: raffle.participants, race: race?.runners.length };
    for (const [name, b] of Object.entries(buttons)) {
      b.hidden = !open[name];
      write(b, t(GAMES[name]) + (many[name] === undefined ? "" : ` · ${number(many[name])}`));
    }
    const n = Object.values(open).filter(Boolean).length;
    row.hidden = !n;
    for (const mark of document.querySelectorAll("nav [data-running]")) {
      if (mark.hidden === !n && mark.dataset.n === String(n)) continue;
      mark.hidden = !n;
      mark.dataset.n = n;
      mark.title = `${n} ${t("running")}`;
      mark.replaceChildren(String(n), el("span", { className: "only-heard", textContent: ` ${t("running")}` }));
    }
  };
})();

let games = null;
const WHEEL_STOPS = 5000; // the same as SPIN_MS in games.rs
/** `d`: what the app sends about everything live. */
function setGames(d) {
  games = d;
  showCounters(d.counters);
  showRunning(d);
  showGames();
}
function showGames() {
  spinWheel.disabled = !config?.wheel?.length;
  relabel(credits, games.credits ? "Stop the credits" : "Start the credits");
  // Where its options can't be written, an empty wheel is of no use.
  if (!$("#wheel").dataset.list) $("#wheel").hidden = spinWheel.disabled;
  const passed = performance.now() - games.arrived, { raffle, poll, wheel, duel, auction, quiz, race } = games, over = t("Finished");
  const left = (d, open = d.open) => open && d.t !== null ? Math.max(0, d.t - passed) : null;
  write(wheelState, !wheel ? spinWheel.disabled ? t("Add what can come out.") : "" : wheel.t + passed < WHEEL_STOPS ? t("Spinning…") : [wheel.nick, wheel.options[wheel.result]].filter(Boolean).join(": "));

  const won = raffle.participants - raffle.left;
  relabel(pick, won ? "Pick another" : "Pick a winner");
  relabel(entries, raffle.open ? "Close entries" : "Open again");
  showRaffle(raffle.word ? raffle : null, { title: `«${raffle.word}»`, note: raffle.open ? "" : t("Entries closed"), news: raffle.winner && `🏆 ${raffle.winner}`, able: [raffle.left > 0, true],
    rows: [`${t("Participants")}: ${number(raffle.participants)}`, ...raffle.winners.length > (raffle.winner ? 1 : 0) ? [`${t("Winners")}:`, ...raffle.winners.map((n, i) => `${won - raffle.winners.length + i + 1}. ${n}`)] : []] });

  const there = poll.options.length ? poll : null, votes = poll.options.reduce((n, o) => n + o.votes, 0) || 1;
  keepFocus($("#poll"), () => {
    showPoll(there, { title: poll.question, note: poll.open ? "" : t("Voting closed"), ms: left(poll), able: [poll.open],
      rows: poll.options.map((o, i) => [`${i === poll.right ? "✅ " : ""}${i + 1}. ${o.text}: ${number(o.votes)} (${Math.round(100 * o.votes / votes)} %)`, o.votes / votes]) });
    showRight(there);
  });

  showDuel(duel, duel && { title: duel.teams.map(e => e.name).join(" – "), note: duel.open ? "" : over, ms: left(duel), rows: duel.teams.map(e => `${e.name}: ${number(e.total)} 💎 · ${number(e.members)} ${t("people")}`) });
  const asking = quiz?.answer === null;
  showQuiz(quiz, quiz && { title: t(QUIZZES[quiz.game]), note: quiz.open ? "" : over, ms: left(quiz, asking), rows: [asking ? quiz.between?.join(" – ") ?? quiz.text : `${quiz.winner ? "🏆 " + quiz.winner : t("Nobody got it")}: ${quiz.answer}`] });
  const winner = race?.finished && race.runners[race.order[0]].nick;
  showRace(race, race && { title: `«${race.word}»`, note: winner ? over : "", rows: [winner ? `🏆 ${winner}` : `${t("Participants")}: ${number(race.runners.length)}`] });
  showAuction(auction, auction && { title: auction.item, note: auction.open ? "" : over, ms: left(auction), rows: auction.top.map((p, i) => `${i + 1}. ${p.nick}: ${number(p.value)} 💎`) });
}
/** Only what goes on by itself: the clocks and the wheel. The rest changes when the app says so. */
setInterval(() => { if (games && [games.wheel, games.poll, games.duel, games.quiz, games.auction].some(g => g?.t != null)) showGames(); }, 500);

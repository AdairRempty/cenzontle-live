// The time of the timer, the wheel, the duel, the auction and the counters, the same in the panel and in the phone view:
// they fill #timer-time, #wheel, #credits, #duel, #auction, #quiz, #race and #counters.
const startGame = (path, data) => attempt(() => send(path, data)).then(ok => { now.hurry(); return ok; });
const askFor = (text, extra = {}) => { const field = el("input", { autocomplete: "off", ...extra }); return [el("label", {}, t(text) + " ", field), field]; };
const minutesFor = value => askFor("Minutes", { type: "number", min: 0.5, max: 600, step: "any", value, inputMode: "decimal" });

{ // A little more or less, or the exact time.
  const steps = [-10, -5, -1, 1, 5, 10].map(n => button(`${n < 0 ? "−" : "+"}${Math.abs(n)} min`, () => startGame("/timer-set", { add: n * 60 })));
  const parts = [["Hours", 99], ["Minutes", 5940], ["Seconds", 356400]].map(([name, max]) => askFor(name, { type: "number", min: 0, max, step: 1, placeholder: 0, inputMode: "numeric" }));
  const set = buttonWith("ready", "Set the time", () => {
    const fields = parts.map(p => p[1]), wrong = fields.find(f => !f.checkValidity());
    if (wrong) return wrong.reportValidity();
    if (fields.every(f => !f.value)) return fields[1].focus();
    const [hours, minutes, seconds] = fields.map(f => Number(f.value));
    startGame("/timer-set", { seconds: hours * 3600 + minutes * 60 + seconds }).then(ok => { if (ok) for (const f of fields) f.value = ""; });
  });
  const exact = el("div", { className: "exact-time" }, ...parts.map(p => p[0]), set);
  exact.addEventListener("keydown", e => { if (e.key === "Enter" && e.target.matches("input")) { e.preventDefault(); set.click(); } });
  document.head.append(el("style", { textContent: `
    .time-steps { display: grid; grid-template-columns: repeat(auto-fit, minmax(84px, 1fr)); gap: 8px; margin-bottom: 12px; }
    .time-steps button { padding-inline: 4px; white-space: nowrap; }
    .exact-time { display: grid; grid-template-columns: repeat(3, minmax(0, 1fr)); gap: 8px; align-items: end; }
    .exact-time input { width: 100%; }
    .exact-time button { grid-column: 1 / -1; }` }));
  $("#timer-time").append(el("div", { className: "time-steps" }, ...steps), exact);
}

/** A form to open something and, while it exists, how it is going. Returns how to show it. */
function gameBox(box, fields, open, name, warning, [drawing, text, last] = ["ready", "End now", "end"]) {
  const go = buttonWith("try-it", "Open", open), state = el("div", { role: "status" }), list = el("div", { style: "margin-bottom: 8px" });
  const end = buttonWith(drawing, text, () => startGame(`/${name}-${last}`)), erase = buttonWith("erase", "Remove", () => { if (confirm(t(warning))) startGame(`/${name}-remove`); });
  const form = el("div", {}, el("div", { className: "fields two-columns", style: "margin-bottom: 12px" }, ...fields), el("div", { className: "row" }, go));
  const buttons = el("div", { className: "row two-columns" }, end, erase);
  form.addEventListener("keydown", e => { if (e.key === "Enter" && e.target.matches("input")) { e.preventDefault(); go.click(); } });
  box.append(form, state, list, buttons);
  return (d, title, rows, running = d?.open) => {
    form.hidden = !!d;
    state.hidden = list.hidden = buttons.hidden = !d;
    if (!d) return;
    end.disabled = !d.open;
    const text = title + (running ? "" : ` · ${t("Finished")}`), drawn = rows.join("\n");
    if (state.textContent !== text) state.textContent = text;
    if (list.dataset.drawn !== drawn) { list.dataset.drawn = drawn; list.replaceChildren(...rows.map(r => el("div", { textContent: r }))); }
  };
}

const spinWheel = buttonWith("wheel", "Spin", () => startGame("/wheel"), { className: "primary" }), wheelState = el("div", { role: "status" });
$("#wheel").firstElementChild.after(el("div", { className: "row" }, spinWheel, wheelState));

const credits = buttonWith("credits", "Start the credits", () => startGame("/credits"));
$("#credits").firstElementChild.after(el("div", { className: "row" }, credits));

const teams = [1, 2].map(n => [askFor(`Team ${n}`, { maxLength: 40 }), askFor("Its gift", { placeholder: t("optional") })]), duelMinutes = minutesFor(3);
for (const [, [, gift]] of teams) gift.setAttribute("list", "gifts-list");
const showDuel = gameBox($("#duel"), [...teams.flat().map(f => f[0]), duelMinutes[0]],
  () => startGame("/duel", { teams: teams.map(([[, name], [, gift]]) => ({ name: name.value, gift: gift.value })), minutes: Number(duelMinutes[1].value) }),
  "duel", "Remove the duel? The score is lost.");

const auctionItem = askFor("What is auctioned", { maxLength: 100 }), auctionMinutes = minutesFor(2);
const showAuction = gameBox($("#auction"), [auctionItem[0], auctionMinutes[0]],
  () => startGame("/auction", { item: auctionItem[1].value, minutes: Number(auctionMinutes[1].value) }),
  "auction", "Remove the auction? The amounts are lost.");

const QUIZZES = { word: "Hidden word", letters: "Jumbled letters", number: "Guess the number", sum: "Quick sums", questions: "My questions" };
const whichQuiz = el("select", {}, ...Object.entries(QUIZZES).map(([v, n]) => new Option(t(n), v)));
/** Without overlays, the audience can only follow what is said aloud. */
function onlySpokenGames(yes) {
  for (const o of whichQuiz.options) o.hidden = o.disabled = yes && o.value !== "questions";
  if (yes) whichQuiz.value = "questions";
}
const showQuiz = gameBox($("#quiz"), [el("label", {}, t("Game") + " ", whichQuiz)], () => startGame("/quiz", { game: whichQuiz.value }), "quiz", "Remove the game?");

const raceWord = askFor("Word to enter", { maxLength: 40, placeholder: t("e.g. race") });
const showRace = gameBox($("#race"), [raceWord[0]], () => startGame("/race", { word: raceWord[1].value }), "race", "Remove the race?", ["try-it", "Start the race", "start"]);

/** For a prediction: which option turned out to be true. Taking part is free and only gives points, so it is not a bet. */
const showRight = (() => {
  const which = el("select"), [prizeField, prize] = askFor("Points for whoever got it right", { type: "number", min: 0, max: 1000000, value: 10, inputMode: "numeric" });
  const give = buttonWith("winner", "This one was right", () => {
    if (confirm(`${t("This can't be undone.")} ${which.selectedOptions[0].text}`)) startGame("/poll-answer", { option: Number(which.value), points: Number(prize.value) || 0 });
  });
  $("#poll-right").append(el("details", { style: "margin-block: 12px" }, el("summary", {}, t("Was it a prediction?")),
    el("div", { className: "fields two-columns", style: "margin-block: 8px" }, el("label", {}, t("Right answer") + " ", which), prizeField), give));
  return poll => {
    $("#poll-right").hidden = !poll.options.length || poll.right !== null;
    prizeField.hidden = !config?.points?.enabled;
    const names = poll.options.map((o, i) => `${i + 1}. ${o.text}`);
    if ([...which.options].map(o => o.text).join("\n") !== names.join("\n")) which.replaceChildren(...names.map((n, i) => new Option(n, i + 1)));
  };
})();

const showCounters = (() => {
  const box = $("#counters"), list = el("div"), name = el("input", { maxLength: 40, className: "grows", autocomplete: "off", placeholder: t("e.g. Deaths") });
  name.setAttribute("aria-label", t("New counter"));
  const add = buttonWith("add", "Add", () => name.value.trim() ? startGame("/counter-new", { name: name.value }).then(ok => { if (ok) name.value = ""; }) : name.focus());
  name.addEventListener("keydown", e => { if (e.key === "Enter") { e.preventDefault(); add.click(); } });
  document.head.append(el("style", { textContent: `
    .counter { display: grid; grid-template-columns: minmax(0, 1fr) auto 5.5em auto auto; gap: 8px; align-items: center; margin-bottom: 8px; }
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
        const erase = labelled("Delete", button("", () => { if (confirm(`${t("Delete this counter?")} ${c.name}`)) startGame("/counter-delete", { name: c.name }); }, { title: t("Delete"), className: "icon" }));
        erase.append(icon("erase"));
        return el("div", { className: "counter" }, el("span", { textContent: c.name }), step("One less", "−", -1), values[i], step("One more", "+", 1), erase);
      }));
    }
    counters.forEach((c, i) => { if (document.activeElement !== values[i] && values[i].value !== String(c.value)) values[i].value = c.value; });
  };
})();

let games = null;
const WHEEL_STOPS = 5000; // the same as SPIN_MS in games.rs
/** `d`: what the app sends about everything live. */
function setGames(d) {
  games = d;
  showCounters(d.counters);
  tickGames();
}
function tickGames() {
  if (!games) return;
  spinWheel.disabled = !config?.wheel?.length;
  const next = t(games.credits ? "Stop the credits" : "Start the credits");
  if (credits.lastChild.data !== next) credits.lastChild.data = next;
  // Where its options can't be written, an empty wheel is of no use.
  if (!$("#wheel").dataset.list) $("#wheel").hidden = spinWheel.disabled;
  const passed = performance.now() - games.arrived, { wheel, duel, auction, quiz, race } = games, left = d => d.open ? ` · ${clock(Math.max(0, d.t - passed))}` : "";
  const result = !wheel ? "" : wheel.t + passed < WHEEL_STOPS ? t("Spinning…") : [wheel.nick, wheel.options[wheel.result]].filter(Boolean).join(": ");
  if (wheelState.textContent !== result) wheelState.textContent = result;
  showDuel(duel, duel && duel.teams.map(e => e.name).join(" – ") + left(duel), duel ? duel.teams.map(e => `${e.name}: ${number(e.total)} 💎 · ${number(e.members)} ${t("people")}`) : []);
  showQuiz(quiz, quiz && t(QUIZZES[quiz.game]) + (quiz.answer === null ? left(quiz) : ""), !quiz ? [] : quiz.answer !== null
    ? [`${quiz.winner ? "🏆 " + quiz.winner : t("Nobody got it")}: ${quiz.answer}`] : [quiz.between?.join(" – ") ?? quiz.text]);
  const winner = race?.finished && race.runners[race.order[0]].nick;
  showRace(race, race && `«${race.word}»`, !race ? [] : winner ? [`🏆 ${winner}`] : [`${t("Participants")}: ${number(race.runners.length)}`], !winner);
  showAuction(auction, auction && auction.item + left(auction), auction ? auction.top.map((p, i) => `${i + 1}. ${p.nick}: ${number(p.value)} 💎`) : []);
}
setInterval(tickGames, 500);

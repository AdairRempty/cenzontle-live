// The time of the timer, the wheel, the duel and the auction, the same in the panel and in the phone view: they fill
// #timer-time, #wheel, #duel and #auction.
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
function gameBox(box, fields, open, name, warning) {
  const go = buttonWith("try-it", "Open", open), state = el("div", { role: "status" }), list = el("div");
  const end = buttonWith("ready", "End now", () => startGame("/" + name + "-end")), erase = buttonWith("erase", "Remove", () => { if (confirm(t(warning))) startGame(`/${name}-remove`); });
  const form = el("div", {}, el("div", { className: "fields two-columns", style: "margin-bottom: 12px" }, ...fields), el("div", { className: "row" }, go));
  const buttons = el("div", { className: "row two-columns" }, end, erase);
  form.addEventListener("keydown", e => { if (e.key === "Enter" && e.target.matches("input")) { e.preventDefault(); go.click(); } });
  box.append(form, state, list, buttons);
  return (d, title, rows) => {
    form.hidden = !!d;
    state.hidden = list.hidden = buttons.hidden = !d;
    if (!d) return;
    end.disabled = !d.open;
    const text = title + (d.open ? "" : ` · ${t("Finished")}`), drawn = rows.join("\n");
    if (state.textContent !== text) state.textContent = text;
    if (list.dataset.drawn !== drawn) { list.dataset.drawn = drawn; list.replaceChildren(...rows.map(r => el("div", { textContent: r }))); }
  };
}

const spinWheel = buttonWith("wheel", "Spin", () => startGame("/wheel"), { className: "primary" }), wheelState = el("div", { role: "status" });
$("#wheel").firstElementChild.after(el("div", { className: "row" }, spinWheel, wheelState));

const teams = [1, 2].map(n => [askFor(`Team ${n}`, { maxLength: 40 }), askFor("Its gift", { placeholder: t("optional") })]), duelMinutes = minutesFor(3);
for (const [, [, gift]] of teams) gift.setAttribute("list", "gifts-list");
const showDuel = gameBox($("#duel"), [...teams.flat().map(f => f[0]), duelMinutes[0]],
  () => startGame("/duel", { teams: teams.map(([[, name], [, gift]]) => ({ name: name.value, gift: gift.value })), minutes: Number(duelMinutes[1].value) }),
  "duel", "Remove the duel? The score is lost.");

const auctionItem = askFor("What is auctioned", { maxLength: 100 }), auctionMinutes = minutesFor(2);
const showAuction = gameBox($("#auction"), [auctionItem[0], auctionMinutes[0]],
  () => startGame("/auction", { item: auctionItem[1].value, minutes: Number(auctionMinutes[1].value) }),
  "auction", "Remove the auction? The amounts are lost.");

let games = null;
const WHEEL_STOPS = 5000; // the same as SPIN_MS in games.rs
/** `d`: what the app sends about everything live. */
function setGames(d) {
  games = d;
  tickGames();
}
function tickGames() {
  if (!games) return;
  spinWheel.disabled = !config?.wheel?.length;
  // Where its options can't be written, an empty wheel is of no use.
  if (!$("#wheel").dataset.list) $("#wheel").hidden = spinWheel.disabled;
  const passed = performance.now() - games.arrived, { wheel, duel, auction } = games, left = d => d.open ? ` · ${clock(Math.max(0, d.t - passed))}` : "";
  const result = !wheel ? "" : wheel.t + passed < WHEEL_STOPS ? t("Spinning…") : [wheel.nick, wheel.options[wheel.result]].filter(Boolean).join(": ");
  if (wheelState.textContent !== result) wheelState.textContent = result;
  showDuel(duel, duel && duel.teams.map(e => e.name).join(" – ") + left(duel), duel ? duel.teams.map(e => `${e.name}: ${number(e.total)} 💎 · ${number(e.members)} ${t("people")}`) : []);
  showAuction(auction, auction && auction.item + left(auction), auction ? auction.top.map((p, i) => `${i + 1}. ${p.nick}: ${number(p.value)} 💎`) : []);
}
setInterval(tickGames, 500);

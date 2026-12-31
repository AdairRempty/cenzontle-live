// What each overlay would show, for the preview of the panel: with a live that has not begun, all of them would be empty and nobody
// would know what they are placing. overlay.html only loads this file for that, and draws it faded.
const samples = () => {
  const people = [["Ana", 1200], ["Beto", 850], ["Eli", 300], ["Dani", 120], ["Fer", 40]].map(([nick, value], i) => ({ id: `${i}`, nick, value, photo: "" }));
  const gift = t("example_gift"), line = (n, nick, text, kind = "chat") => ({ n, nick, text, kind, photo: "", drawing: "" });
  return {
    feed: [line(-3, "Ana", t("example_chat")), line(-2, "Beto", `Beto: ${gift} ×5`, "gift"), line(-1, "Eli", "💜")],
    alerts: { nick: "Beto", text: `Beto: ${gift} ×5`, photo: "", drawing: "", image: "" },
    subtitles: { speech: { text: `Ana: ${t("example_chat")}` } },
    gifters: people, likes: people, points: people,
    last: ["follow", "gift", "biggest"].map((what, i) => ({ what, nick: people[i].nick, photo: "", drawing: "", text: i ? `${gift} ×5` : "" })),
    goals: ["likes", "diamonds"].map(what => ({ what, current: 640, goal: 1000, helped: [] })),
    raffle: { open: true, word: "yo", participants: 24, winner: "" },
    poll: { question: t("example_poll"), open: true, t: null, right: null, options: [["Minecraft", 14], ["Roblox", 6]].map(([text, votes]) => ({ text, votes })) },
    song: { title: "Cielito lindo", artist: "Quirino Mendoza", cover: "", duration: 200000, t: 80000, nick: "Ana", url: "",
      next: [["La llorona", "Beto"], ["El rey", "Eli"], ["Bésame mucho", "Dani"]].map(([title, nick]) => ({ title, nick })) },
    wheel: { options: ["1", "2", "3", "4", "5", "6"], result: 1, t: 9000, nick: "" },
    duel: { open: false, t: 0, teams: [{ name: "A", total: 1200, gift: "" }, { name: "B", total: 850, gift: "" }] },
    battle: { open: true, t: null, sides: [{ nick: "Ana", points: 1200, ours: true }, { nick: "Beto", points: 850, ours: false }], helpers: ["Eli", "Dani"] },
    auction: { open: false, t: 0, item: t("example_item"), top: people },
    quiz: { game: "sum", text: "7 + 5", answer: "12", winner: "Ana", t: 0 },
    throne: { nick: "Beto", photo: "", text: gift, diamonds: 1200 },
    counters: [{ name: "🏆", value: 3 }, { name: "💀", value: 12 }],
    gifts: [{ name: gift, min: 0, cost: "", does: t("spins") }],
    race: { word: "yo", open: true, finished: false, order: [], t: 0, runners: people },
    credits: { lasts: 14000, t: 0, message: "", parts: [{ what: "gifts", names: ["Ana", "Beto"] }, { what: "follows", names: ["Eli", "Dani", "Fer"] }] },
    jar: [1, 1, 1, 30, 1, 1, 500, 1, 1, 1, 30, 1].map((diamonds, i) => ({ n: i - 20, image: "", diamonds })),
  }[module];
};

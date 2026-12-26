//! Quick games in the chat: the first one to type the answer wins. One round follows another until they are ended. The words
//! are inside the program and are read at the start of each round, so there is nothing in memory while nobody plays.

use crate::games::random;
use crate::text::{clean, without_accents};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

const ROUND_MS: u64 = 60_000;
/// What the answer stays on screen before the next round.
const REST_MS: u64 = 7_000;
const LETTER_EVERY_MS: u64 = 10_000;
/// With nobody answering for this many rounds, there is no point in going on.
const MAX_IGNORED: u32 = 5;
const MAX_NUMBER: i64 = 100;
const MAX_WORDS: usize = 500;
const MAX_QUESTIONS: usize = 200;
const MAX_TEXT: usize = 200;
/// Longer ones do not fit on a phone.
const MAX_WORD: usize = 20;

const WORDS: [(&str, &str); 2] = [("es", include_str!("words_es.txt")), ("en", include_str!("words_en.txt"))];

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
#[serde(default)]
pub struct Settings {
    /// Points for whoever wins, if they are on.
    pub prize: u32,
    /// If there are any, they are used instead of those of the app.
    pub words: Vec<String>,
    pub questions: Vec<Question>,
}

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Default)]
#[serde(default)]
pub struct Question {
    pub question: String,
    /// Several ways of saying it are separated with "/".
    pub answer: String,
}

impl Default for Settings {
    fn default() -> Self {
        Settings { prize: 10, words: vec![], questions: vec![] }
    }
}

impl Settings {
    pub fn normalize(mut self) -> Self {
        let tidy = |s: &str, max| s.trim().chars().take(max).collect::<String>();
        self.words = self.words.iter().map(|w| tidy(w, MAX_WORD)).filter(|w| w.chars().filter(|c| c.is_alphabetic()).count() > 1).take(MAX_WORDS).collect();
        self.questions = self.questions.iter().map(|q| Question { question: tidy(&q.question, MAX_TEXT), answer: tidy(&q.answer, MAX_TEXT) }).collect();
        self.questions.retain(|q| !q.question.is_empty() && q.answer.split('/').any(|a| same(a, a)));
        self.questions.truncate(MAX_QUESTIONS);
        self
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Game {
    /// A word with its letters hidden, which show up little by little or when someone says them.
    Word,
    /// Its letters in another order.
    Letters,
    Number,
    Sum,
    /// Those of the settings.
    Questions,
}

const GAMES: [(&str, Game); 5] =
    [("word", Game::Word), ("letters", Game::Letters), ("number", Game::Number), ("sum", Game::Sum), ("questions", Game::Questions)];

struct Round {
    /// What is asked. In `Word` it is not used: it is drawn from the answer and `seen`.
    text: String,
    answer: String,
    /// Letters already uncovered, without accents.
    seen: Vec<char>,
    /// Between which numbers it is.
    between: (i64, i64),
    since: u64,
    next_letter: u64,
    /// When the answer came out, and who got it right, if anybody.
    over: Option<(u64, String)>,
}

struct Match {
    game: Game,
    round: Round,
    ignored: u32,
    /// Ended by hand: there are no more rounds.
    ended: bool,
}

#[derive(Default)]
pub struct Quiz(Option<Match>);

/// What everyone has to find out about.
#[derive(Debug, PartialEq)]
pub enum News {
    /// To be read aloud.
    Asked(String),
    Won {
        answer: String,
    },
    Nobody {
        answer: String,
    },
}

/// Without accents, but the ñ is another letter.
fn plain(c: char) -> char {
    without_accents(&c.to_string()).chars().next().unwrap_or(c)
}

fn same(message: &str, answer: &str) -> bool {
    // “¡Piñata!” and “pinata” are the same: not every keyboard has an ñ.
    let simple =
        |t: &str| without_accents(&clean(t)).replace('ñ', "n").split(|c: char| !c.is_alphanumeric()).filter(|p| !p.is_empty()).collect::<Vec<_>>().join(" ");
    let message = simple(message);
    !message.is_empty() && answer.split('/').any(|a| simple(a) == message)
}

fn a_word(language: &str, s: &Settings) -> Option<String> {
    if !s.words.is_empty() {
        return Some(s.words[random(s.words.len())].clone());
    }
    let list = WORDS.iter().find(|(l, _)| *l == language)?.1;
    list.split_whitespace().nth(random(list.split_whitespace().count())).map(String::from)
}

fn shuffled(word: &str) -> String {
    let original: Vec<char> = word.to_uppercase().chars().filter(|c| c.is_alphanumeric()).collect();
    let mut letters = original.clone();
    // “ana” can only come out as “ana” or “aan”: a few tries are enough, and if not, it is an easy one.
    for _ in 0..5 {
        for i in (1..letters.len()).rev() {
            letters.swap(i, random(i + 1));
        }
        if letters != original {
            break;
        }
    }
    letters.iter().map(char::to_string).collect::<Vec<_>>().join(" ")
}

impl Round {
    fn new(game: Game, language: &str, s: &Settings, before: &str, now: u64) -> Option<Round> {
        // The same one twice in a row would look like a mistake.
        let another = |pick: &dyn Fn() -> Option<(String, String)>| {
            let mut chosen = pick()?;
            for _ in 0..5 {
                if chosen.1 != before {
                    break;
                }
                chosen = pick()?;
            }
            Some(chosen)
        };
        let (text, answer) = match game {
            Game::Word => another(&|| Some((String::new(), a_word(language, s)?)))?,
            Game::Letters => another(&|| a_word(language, s).map(|w| (shuffled(&w), w)))?,
            Game::Number => another(&|| Some((String::new(), (1 + random(MAX_NUMBER as usize)).to_string())))?,
            Game::Sum => {
                let (a, b) = (random(40) + 5, random(40) + 5);
                match random(3) {
                    0 => (format!("{a} + {b}"), (a + b).to_string()),
                    1 => (format!("{} − {}", a.max(b), a.min(b)), a.abs_diff(b).to_string()),
                    _ => (format!("{} × {}", a % 11 + 2, b % 11 + 2), ((a % 11 + 2) * (b % 11 + 2)).to_string()),
                }
            }
            Game::Questions => another(&|| s.questions.get(random(s.questions.len())).map(|q| (q.question.clone(), q.answer.clone())))?,
        };
        Some(Round { text, answer, seen: vec![], between: (1, MAX_NUMBER), since: now, next_letter: now + LETTER_EVERY_MS, over: None })
    }

    /// Those that can still be uncovered without giving the word away.
    fn hidden(&self) -> Vec<char> {
        let mut hidden: Vec<char> = self.answer.chars().filter(|c| c.is_alphanumeric()).map(plain).filter(|c| !self.seen.contains(c)).collect();
        hidden.sort_unstable();
        hidden.dedup();
        hidden
    }

    fn pattern(&self) -> String {
        let show = |c: char| match c {
            c if !c.is_alphanumeric() => c.to_string(),
            c if self.seen.contains(&plain(c)) => c.to_uppercase().to_string(),
            _ => "_".into(),
        };
        self.answer.chars().map(show).collect::<Vec<_>>().join(" ")
    }

    /// The first of the ways of saying it.
    fn solution(&self) -> String {
        self.answer.split('/').next().unwrap_or_default().trim().to_string()
    }
}

impl Quiz {
    pub fn open(&mut self, game: &str, language: &str, s: &Settings, now: u64) -> Result<Option<News>, &'static str> {
        let game = GAMES.iter().find(|(name, _)| *name == game).ok_or("That game does not exist.")?.1;
        let round = Round::new(game, language, s, "", now).ok_or(match game {
            Game::Questions => "Write some questions first.",
            _ => "There are no words in this language yet. Write your own.",
        })?;
        let news = Self::asked(game, &round);
        self.0 = Some(Match { game, round, ignored: 0, ended: false });
        Ok(news)
    }

    fn asked(game: Game, round: &Round) -> Option<News> {
        (game == Game::Questions).then(|| News::Asked(round.text.clone()))
    }

    /// Shows the answer and there are no more rounds.
    pub fn end(&mut self, now: u64) {
        if let Some(m) = &mut self.0 {
            m.ended = true;
            m.round.over.get_or_insert((now, String::new()));
        }
    }

    pub fn remove(&mut self) {
        self.0 = None;
    }

    /// true if the message was an attempt, which is not read.
    pub fn answer(&mut self, nick: &str, message: &str, now: u64) -> (bool, Option<News>) {
        let Some(m) = self.0.as_mut().filter(|m| m.round.over.is_none()) else { return (false, None) };
        let r = &mut m.round;
        if same(message, &r.answer) {
            r.over = Some((now, nick.into()));
            m.ignored = 0;
            return (true, Some(News::Won { answer: r.solution() }));
        }
        let message = message.trim();
        let attempt = match m.game {
            Game::Number => {
                let n = message.parse::<i64>().ok().filter(|n| (1..=MAX_NUMBER).contains(n));
                if let (Some(n), Ok(answer)) = (n, r.answer.parse::<i64>()) {
                    r.between = if n < answer { (r.between.0.max(n + 1), r.between.1) } else { (r.between.0, r.between.1.min(n - 1)) };
                }
                n.is_some()
            }
            Game::Sum => message.parse::<i64>().is_ok(),
            Game::Word => {
                let mut letters = message.chars();
                match (letters.next().map(plain), letters.next()) {
                    (Some(c), None) if c.is_alphabetic() => {
                        // The last one is for whoever says the word.
                        if r.hidden().contains(&c) && r.hidden().len() > 1 {
                            r.seen.push(c);
                        }
                        true
                    }
                    _ => false,
                }
            }
            Game::Letters | Game::Questions => false,
        };
        if attempt {
            m.ignored = 0;
        }
        (attempt, None)
    }

    /// What is due by now.
    pub fn step(&mut self, language: &str, s: &Settings, now: u64) -> Option<News> {
        let m = self.0.as_mut()?;
        if let Some((since, _)) = &m.round.over {
            if m.ended || now < since + REST_MS {
                return None;
            }
            // The words may have been erased in the meantime.
            let Some(round) = Round::new(m.game, language, s, &m.round.answer, now) else {
                m.ended = true;
                return None;
            };
            m.round = round;
            return Self::asked(m.game, &m.round);
        }
        if now >= m.round.since + ROUND_MS {
            m.round.over = Some((now, String::new()));
            m.ignored += 1;
            m.ended |= m.ignored >= MAX_IGNORED;
            return Some(News::Nobody { answer: m.round.solution() });
        }
        if m.game == Game::Word && now >= m.round.next_letter {
            m.round.next_letter = now + LETTER_EVERY_MS;
            let hidden = m.round.hidden();
            // Never more than half: the end of the round would give it away.
            if hidden.len() > 1 && m.round.seen.len() < hidden.len() {
                m.round.seen.push(hidden[random(hidden.len())]);
            }
        }
        None
    }

    pub fn next(&self) -> Option<u64> {
        let m = self.0.as_ref()?;
        match &m.round.over {
            Some(_) if m.ended => None,
            Some((since, _)) => Some(since + REST_MS),
            None if m.game == Game::Word => Some(m.round.next_letter.min(m.round.since + ROUND_MS)),
            None => Some(m.round.since + ROUND_MS),
        }
    }

    /// The answer only goes out when the round is over: anyone with the overlay's link could read it.
    pub fn json(&self, now: u64) -> Value {
        let Some(m) = &self.0 else { return Value::Null };
        let (r, name) = (&m.round, GAMES.iter().find(|(_, g)| *g == m.game).map_or("", |(n, _)| n));
        let text = if m.game == Game::Word { r.pattern() } else { r.text.clone() };
        let between = (m.game == Game::Number).then_some([r.between.0, r.between.1]);
        let left = (r.since + ROUND_MS).saturating_sub(now);
        let mut v = json!({"game": name, "text": text, "between": between, "open": !m.ended, "t": left, "answer": null, "winner": null});
        if let Some((_, winner)) = &r.over {
            v["answer"] = r.solution().into();
            v["winner"] = winner.as_str().into();
            v["t"] = 0.into();
        }
        v
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn quiz(game: &str, s: &Settings) -> Quiz {
        let mut q = Quiz::default();
        q.open(game, "es", s, 0).unwrap();
        q
    }

    fn answer(q: &Quiz) -> String {
        q.0.as_ref().unwrap().round.answer.clone()
    }

    #[test]
    fn a_hidden_word() {
        let s = Settings { words: vec!["Piñata".into()], ..Default::default() };
        let mut q = quiz("word", &s);
        assert_eq!(q.json(0)["text"], "_ _ _ _ _ _");
        assert_eq!(q.answer("Ana", " Á ", 1), (true, None));
        assert_eq!(q.json(1)["text"], "_ _ _ A _ A");
        assert_eq!((q.answer("Ana", "n", 1).0, q.json(1)["text"].clone()), (true, json!("_ _ _ A _ A")), "the ñ is another letter");
        assert!(q.json(1)["answer"].is_null(), "nobody can read it in the link");
        assert_eq!(q.answer("Ana", "buenas", 2), (false, None));
        assert_eq!(q.answer("Ana", "PIÑATA!", 3), (true, Some(News::Won { answer: "Piñata".into() })));
        assert_eq!((q.json(4)["answer"].clone(), q.json(4)["winner"].clone()), (json!("Piñata"), json!("Ana")));
        assert_eq!(q.answer("Beto", "piñata", 5), (false, None), "it was already over");
        assert!(same("pinata", "Piñata") && !same("piña", "Piñata"));
        assert_eq!(q.next(), Some(3 + REST_MS));
        q.step("es", &s, 3 + REST_MS);
        assert!(q.json(3 + REST_MS)["answer"].is_null());
    }

    #[test]
    fn letters_show_up_but_never_the_whole_word() {
        let s = Settings { words: vec!["tortuga".into()], ..Default::default() };
        let mut q = quiz("word", &s);
        while let Some(t) = q.next().filter(|t| *t < ROUND_MS) {
            assert_eq!(q.step("es", &s, t), None);
        }
        let seen = q.json(ROUND_MS - 1)["text"].as_str().unwrap().matches('_').count();
        assert!((1..7).contains(&seen), "{seen}");
        for c in "tortuga".chars() {
            q.answer("Ana", &c.to_string(), 1);
        }
        assert!(q.json(1)["text"].as_str().unwrap().contains('_'));
        assert_eq!(q.step("es", &s, ROUND_MS), Some(News::Nobody { answer: "tortuga".into() }));
    }

    #[test]
    fn a_number_gets_closer() {
        let s = Settings::default();
        let mut q = quiz("number", &s);
        q.0.as_mut().unwrap().round.answer = "40".into();
        for (said, between) in [("20", [21, 100]), ("70", [21, 69]), ("90", [21, 69]), ("10", [21, 69]), ("41", [21, 40])] {
            assert_eq!(q.answer("Ana", said, 1), (true, None));
            assert_eq!(q.json(1)["between"], json!(between));
        }
        assert_eq!((q.answer("Ana", "500", 1).0, q.answer("Ana", "tengo 40", 1).0), (false, false));
        assert_eq!(q.answer("Ana", "40", 1).1, Some(News::Won { answer: "40".into() }));
    }

    #[test]
    fn questions_and_sums() {
        let own = |answer: &str| {
            Settings { questions: vec![Question { question: "¿Capital de Francia?".into(), answer: answer.into() }], ..Default::default() }.normalize()
        };
        let mut q = Quiz::default();
        assert_eq!(q.open("questions", "es", &Settings::default(), 0), Err("Write some questions first."));
        assert_eq!(q.open("questions", "es", &own("París / Ciudad  Luz"), 0), Ok(Some(News::Asked("¿Capital de Francia?".into()))));
        assert_eq!((q.answer("Ana", "Madrid", 1).0, q.answer("Ana", "/", 1).0), (false, false));
        assert_eq!(q.answer("Ana", "ciudad luz", 1).1, Some(News::Won { answer: "París".into() }));
        assert!(own("🎉").questions.is_empty(), "nobody could type it");
        for _ in 0..50 {
            let q = quiz("sum", &Settings::default());
            let text = q.json(0)["text"].as_str().unwrap().to_string();
            let parts: Vec<&str> = text.split(' ').collect();
            let (a, b): (i64, i64) = (parts[0].parse().unwrap(), parts[2].parse().unwrap());
            let result = if parts[1] == "+" {
                a + b
            } else if parts[1] == "×" {
                a * b
            } else {
                a - b
            };
            assert_eq!(answer(&q), result.to_string(), "{text}");
        }
    }

    #[test]
    fn it_stops_if_nobody_plays() {
        let s = Settings::default();
        let mut q = quiz("letters", &s);
        let mut rounds = 0;
        while let Some(t) = q.next() {
            rounds += matches!(q.step("es", &s, t), Some(News::Nobody { .. })) as u32;
        }
        assert_eq!((rounds, q.json(0)["open"].clone()), (MAX_IGNORED, json!(false)));
        q.remove();
        assert!(q.json(0).is_null());
        assert_eq!(q.open("word", "xx", &s, 0), Err("There are no words in this language yet. Write your own."));
    }

    #[test]
    fn the_words_of_the_app_can_be_played() {
        for (language, list) in WORDS {
            let words: Vec<&str> = list.split_whitespace().collect();
            let mut sorted = words.clone();
            sorted.sort_unstable();
            sorted.dedup();
            assert!(sorted.len() == words.len() && words.len() > 100, "{language}: repeated or few");
            for w in words {
                assert!((3..=MAX_WORD).contains(&w.chars().count()) && w.chars().all(char::is_alphabetic) && w == w.to_lowercase() && same(w, w), "{w}");
            }
        }
    }
}

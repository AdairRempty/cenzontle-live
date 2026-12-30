//! What moves on screen just for show: gifts that fall into a jar, fireworks and hearts. All of it is drawn by the page of the
//! overlay (effects.js); here is only what there is to draw, and nothing is kept while they are off.

use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::collections::VecDeque;

/// In the jar. More would neither fit nor be told apart.
const MAX_IN_JAR: usize = 120;
/// Of a single gift: 500 roses would push out everyone else's.
const MAX_OF_ONE: i64 = 20;
const MAX_FIREWORKS: usize = 10;

/// Each costs the streaming program some memory, so they are off until someone turns them on.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
#[serde(default)]
pub struct Settings {
    pub jar: bool,
    pub fireworks: bool,
    /// From how many diamonds there are fireworks.
    pub fireworks_from: u32,
    pub hearts: bool,
    /// How those of `GAMES` are drawn.
    pub games: Form,
}

#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq)]
#[serde(rename_all = "snake_case")]
pub enum Form {
    Light,
    /// As a scene that moves: animated.js.
    Animated,
}

/// The overlays that have both forms.
pub const GAMES: [&str; 8] = ["raffle", "poll", "wheel", "duel", "auction", "quiz", "race", "battle"];

impl Default for Settings {
    fn default() -> Self {
        Settings { jar: false, fireworks: false, fireworks_from: 100, hearts: false, games: Form::Light }
    }
}

struct Item {
    n: u64,
    image: String,
    diamonds: i64,
}

struct Firework {
    n: u64,
    nick: String,
    photo: String,
    image: String,
    diamonds: i64,
}

/// What there is to draw of this live.
#[derive(Default)]
pub struct Effects {
    jar: VecDeque<Item>,
    fireworks: VecDeque<Firework>,
    hearts: i64,
    /// The number of the last one, for the page to know which it has not seen.
    n: u64,
}

impl Effects {
    /// `diamonds`: of all of them together. `person`: their nick and photo.
    pub fn gift(&mut self, image: &str, count: i64, diamonds: i64, (nick, photo): (&str, &str), c: &Settings) {
        if c.jar {
            for _ in 0..count.clamp(1, MAX_OF_ONE) {
                self.n += 1;
                if self.jar.len() == MAX_IN_JAR {
                    self.jar.pop_front();
                }
                self.jar.push_back(Item { n: self.n, image: image.into(), diamonds: diamonds / count.max(1) });
            }
        }
        if c.fireworks && diamonds >= c.fireworks_from.into() {
            self.n += 1;
            if self.fireworks.len() == MAX_FIREWORKS {
                self.fireworks.pop_front();
            }
            self.fireworks.push_back(Firework { n: self.n, nick: nick.into(), photo: photo.into(), image: image.into(), diamonds });
        }
    }

    pub fn likes(&mut self, n: i64, c: &Settings) {
        if c.hearts {
            self.hearts = self.hearts.saturating_add(n);
        }
    }

    /// Moves one of the three, because someone asked for it. false if it is off.
    pub fn show(&mut self, which: &str, who: (&str, &str), c: &Settings) -> bool {
        // Only that one: whoever has the three on asked for one.
        let one = Settings { jar: which == "jar" && c.jar, fireworks: which == "fireworks" && c.fireworks, hearts: which == "hearts" && c.hearts, ..*c };
        self.likes(15, &one);
        self.gift("", 5, one.fireworks_from.into(), who, &one);
        one.jar || one.fireworks || one.hearts
    }

    /// Those just turned off leave nothing behind.
    pub fn forget(&mut self, c: &Settings) {
        if !c.jar {
            self.jar = VecDeque::new();
        }
        if !c.fireworks {
            self.fireworks = VecDeque::new();
        }
    }

    /// null if it is off.
    pub fn json(&self, which: &str, c: &Settings) -> Value {
        match which {
            "jar" if c.jar => self.jar.iter().map(|i| json!({"n": i.n, "image": i.image, "diamonds": i.diamonds})).collect(),
            "fireworks" if c.fireworks => {
                self.fireworks.iter().map(|f| json!({"n": f.n, "nick": f.nick, "photo": f.photo, "image": f.image, "diamonds": f.diamonds})).collect()
            }
            "hearts" if c.hearts => json!({"likes": self.hearts}),
            _ => Value::Null,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn off_they_keep_nothing() {
        let (mut e, off) = (Effects::default(), Settings::default());
        e.gift("x", 5, 5000, ("Ana", ""), &off);
        e.likes(9, &off);
        assert_eq!((e.jar.capacity(), e.fireworks.capacity(), e.hearts), (0, 0, 0));
        assert!(["jar", "fireworks", "hearts"].iter().all(|w| e.json(w, &off).is_null()));
        let on = Settings { jar: true, fireworks: true, hearts: true, ..off.clone() };
        e.gift("x", 5, 5000, ("Ana", ""), &on);
        e.forget(&off);
        assert_eq!((e.jar.capacity(), e.fireworks.capacity()), (0, 0));
    }

    #[test]
    fn what_there_is_to_draw() {
        let (mut e, c) = (Effects::default(), Settings { jar: true, fireworks: true, hearts: true, ..Default::default() });
        e.gift("rose", 3, 3, ("Ana", "p"), &c); // not enough for fireworks
        e.gift("lion", 1, 500, ("Beto", "q"), &c);
        e.likes(15, &c);
        let jar = e.json("jar", &c);
        assert_eq!(
            (jar.as_array().unwrap().len(), &jar[0], &jar[3]),
            (4, &json!({"n": 1, "image": "rose", "diamonds": 1}), &json!({"n": 4, "image": "lion", "diamonds": 500}))
        );
        assert_eq!(e.json("fireworks", &c), json!([{"n": 5, "nick": "Beto", "photo": "q", "image": "lion", "diamonds": 500}]));
        assert_eq!(e.json("hearts", &c), json!({"likes": 15}));
        (0..200).for_each(|_| e.gift("rose", 999, 999, ("Ana", ""), &c));
        assert_eq!((e.jar.len(), e.fireworks.len()), (MAX_IN_JAR, MAX_FIREWORKS));
    }
}

//! Ready-made word lists, so that nobody has to set up moderation from scratch. Each language brings
//! its own, by level, in its language file; what the user adds or allows goes on top.
//!
//! Words are compared whole, so "disputa" is not blocked by "puta". A final `*` accepts any ending:
//! "pendej*" covers "pendejo" and "pendejadas".

use crate::languages;
use crate::text::{is_invisible, without_accents};
use std::collections::BTreeMap;
use std::sync::Arc;
use unicode_normalization::UnicodeNormalization;

/// From the most serious to the mildest: insults to groups and threats; insults and sexual content; swear
/// words. Each level includes the previous ones.
const LEVELS: [&str; 3] = ["light", "medium", "strict"];
const OFF: &str = "off";

/// The level of every language that has lists. The ones the user has not touched, also those added in a
/// later version, only block the most serious.
pub fn levels(chosen: &BTreeMap<String, String>) -> BTreeMap<String, String> {
    let valid = |l: &&String| *l == OFF || LEVELS.contains(&l.as_str());
    let level = |language: &String| chosen.get(language).filter(valid).map_or(LEVELS[0], String::as_str).to_string();
    languages::moderated().into_iter().map(|language| (language.clone(), level(&language))).collect()
}

/// The words blocked right now, already chosen from the lists. Every message goes through here, so they are
/// grouped by how they start: each word is compared with a few entries instead of thousands.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Filter(Arc<Lists>);

#[derive(Debug, Default, PartialEq)]
struct Lists {
    /// Sorted by their start and separated by commas.
    words: Box<str>,
    /// Each start, sorted, and where its words begin.
    groups: Box<[(Start, u32)]>,
}

/// The first letter and the next different one, which stretching ("ppputa") does not change.
type Start = (char, char);
/// In place of the second letter: there is none, or any will do.
const NOTHING: char = ' ';
const ANY: char = '*';

fn start(text: &str) -> Option<Start> {
    let first = text.chars().next()?;
    Some((first, text.chars().find(|c| *c != first).unwrap_or(NOTHING)))
}

impl Filter {
    /// `chosen`: what `levels` returns.
    pub fn new(chosen: &BTreeMap<String, String>, allowed: &[String]) -> Self {
        let allowed: Vec<_> = allowed.iter().map(|w| normalize(w)).collect();
        let lists: Vec<_> =
            chosen.iter().filter_map(|(language, level)| Some((languages::moderation(language), LEVELS.iter().position(|l| l == level)?))).collect();
        let texts = lists.iter().flat_map(|(list, last)| LEVELS[..=*last].iter().filter_map(|l| list[*l].as_str()));
        let words = texts.flat_map(|t| t.split(',')).map(str::trim).filter(|w| !allowed.iter().any(|a| contains(a, w)));
        let mut words: Vec<_> = words.filter_map(|w| Some((start(w)?, w))).collect();
        words.sort_unstable();
        words.dedup();
        let (mut text, mut groups) = (String::new(), Vec::<(Start, u32)>::new());
        for (start, word) in words {
            if groups.last().is_none_or(|(last, _)| *last != start) {
                groups.push((start, text.len() as u32));
            }
            text.push_str(word);
            text.push(',');
        }
        Filter(Arc::new(Lists { words: text.into(), groups: groups.into() }))
    }

    pub fn blocks(&self, text: &str) -> bool {
        let blocks = |text: &str| {
            let text = normalize(text);
            word_starts(&text).any(|word| {
                start(word).is_some_and(|(first, second)| [second, ANY].into_iter().any(|s| self.0.group((first, s)).any(|w| starts_with(word, w))))
            })
        };
        !self.0.groups.is_empty() && (blocks(text) || rejoined(text).is_some_and(|t| blocks(&t)))
    }
}

impl Lists {
    fn group(&self, start: Start) -> impl Iterator<Item = &str> {
        let place = |i: usize| self.groups.get(i).map_or(self.words.len(), |g| g.1 as usize);
        let words = self.groups.binary_search_by_key(&start, |g| g.0).map_or("", |i| &self.words[place(i)..place(i + 1)]);
        words.split_terminator(',')
    }
}

/// The letter behind a common disguise: "p3nd3jo", "put@". Signs only count inside a word, and "!" not at
/// its end, so that "¡puta!" is still that word.
fn undisguise(c: char, inside: bool, next: Option<char>) -> char {
    match c {
        '0' => 'o',
        '1' => 'i',
        '3' => 'e',
        '4' => 'a',
        '5' => 's',
        '7' => 't',
        '@' if inside => 'a',
        '$' if inside => 's',
        '€' if inside => 'e',
        '!' | '|' if inside && next.is_some_and(char::is_alphanumeric) => 'i',
        c => c,
    }
}

/// Without the signs that cut a word: "pu.ta", "pu-ta". Not the apostrophe or the comma, because of "he'll" and
/// "por,no". None if there are none, the most common.
pub fn rejoined(text: &str) -> Option<String> {
    const CUTS: [char; 6] = ['.', '-', '_', '·', '~', '*'];
    text.contains(CUTS).then(|| text.replace(CUTS, ""))
}

/// The signs `undisguise` takes for letters.
const DISGUISES: &str = "@$€!|";

/// Lowercase words separated by a space, without accents or disguises. Letters written apart
/// ("p u t a", "p.u.t.a") are put back together.
pub fn normalize(text: &str) -> String {
    // Plain text, the most common, needs neither of the two.
    let text = if text.is_ascii() { text.to_ascii_lowercase() } else { without_accents(&text.nfkc().filter(|c| !is_invisible(*c)).collect::<String>()) };
    let mut plain = String::with_capacity(text.len());
    for word in text.split_inclusive(|c: char| !c.is_alphanumeric() && !DISGUISES.contains(c)) {
        let digits = word.trim_matches(|c: char| !c.is_alphanumeric());
        // "455" is a number, not "ass". A digit on its own may be one of the letters of "s 3 x o".
        if digits.len() > 1 && digits.bytes().all(|b| b.is_ascii_digit()) {
            plain.push_str(word);
            continue;
        }
        let (mut letters, mut inside) = (word.chars().peekable(), false);
        while let Some(c) = letters.next() {
            let c = undisguise(c, inside, letters.peek().copied());
            inside = c.is_alphanumeric();
            plain.push(c);
        }
    }
    let mut out = String::with_capacity(plain.len());
    let mut previous_alone = false;
    for word in plain.split(|c: char| !c.is_alphanumeric()).filter(|w| !w.is_empty()) {
        let alone = word.chars().nth(1).is_none();
        if !out.is_empty() && !(alone && previous_alone) {
            out.push(' ');
        }
        out.push_str(word);
        previous_alone = alone;
    }
    out
}

/// The text from each of its words on.
fn word_starts(text: &str) -> impl Iterator<Item = &str> {
    std::iter::once(0).chain(text.match_indices(' ').map(|(i, _)| i + 1)).map(|i| &text[i..])
}

/// Whether `text` (already normalized) contains `entry` as whole words.
pub fn contains(text: &str, entry: &str) -> bool {
    word_starts(text).any(|t| starts_with(t, entry))
}

/// Accepts stretched letters: "puuuuta" is "puta". Two are not enough, because they can make another
/// word: "penne" is not "pene".
fn starts_with(text: &str, entry: &str) -> bool {
    let (entry, any_ending) = entry.strip_suffix('*').map_or((entry, false), |e| (e, true));
    if entry.is_empty() {
        return false;
    }
    let (mut text, mut entry) = (text.chars().peekable(), entry.chars().peekable());
    while let Some(c) = entry.next() {
        let wanted = 1 + std::iter::from_fn(|| entry.next_if_eq(&c)).count();
        let found = std::iter::from_fn(|| text.next_if_eq(&c)).count();
        let last = entry.peek().is_none();
        if found < wanted || found == 2 && wanted == 1 && !(last && any_ending) {
            return false;
        }
    }
    any_ending || text.peek().is_none_or(|c| *c == ' ')
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn whole_words_only() {
        let blocks = |text: &str, entry: &str| contains(&normalize(text), entry);
        assert!(blocks("Eres una PUTA!", "puta") && blocks("puta", "puta"));
        for harmless in ["en disputa", "computadora", "putativo"] {
            assert!(!blocks(harmless, "puta"), "{harmless}");
        }
        assert!(blocks("qué pendejadas", "pendej*") && !blocks("dependejo", "pendej*"));
        assert!(blocks("eres un hijo de puta, tío", "hijo de puta") && !blocks("hijo de putin", "hijo de puta"));
    }

    #[test]
    fn disguises() {
        let blocks = |text: &str, entry: &str| contains(&normalize(text), entry);
        for disguised in
            ["p u t a", "p.u.t.a", "PÚTA", "put@", "puuuuta", "una p u t a", "𝓹𝓾𝓽𝓪", "pu\u{200b}ta", "¡¡PUTA!!", "puta5 puta", "pu\u{336}ta", "pu\u{323}ta"]
        {
            assert!(blocks(disguised, "puta"), "{disguised}");
        }
        assert!(
            blocks("m13rda", "mierd*")
                && blocks("m!erda", "mierd*")
                && blocks("a$$hole", "asshole")
                && blocks("asssshole", "asshole")
                && !blocks("penne", "pene")
        );
        // Each letter counts as many times as the word has it: "pera" is a fruit.
        assert!(!blocks("pera", "perra") && blocks("perrrra", "perra"));
        // The ñ is a letter of its own.
        assert!(!blocks("cono", "coño") && blocks("coño", "coño"));
    }

    fn filter(chosen: &[(&str, &str)], allowed: &[&str]) -> Filter {
        let chosen = levels(&chosen.iter().map(|(l, n)| (l.to_string(), n.to_string())).collect());
        Filter::new(&chosen, &allowed.iter().map(|a| a.to_string()).collect::<Vec<_>>())
    }

    #[test]
    fn levels_by_language() {
        let off = filter(&[("es", "off"), ("en", "off")], &[]);
        assert!(off == Filter::default() && !off.blocks("matate"));
        assert!(filter(&[("es", "nonsense"), ("xx", "strict")], &[]) == filter(&[], &[]));
        // Without choosing anything, only the most serious.
        let light = filter(&[], &[]);
        assert!(light.blocks("mátate ya") && light.blocks("go k y s") && !light.blocks("qué pendejo") && !light.blocks("fuck"));
        let spanish = filter(&[("es", "medium")], &[]);
        assert!(spanish.blocks("matate") && spanish.blocks("qué pendejo") && !spanish.blocks("mierda") && !spanish.blocks("fuck"));
        let strict = filter(&[("es", "strict"), ("en", "strict")], &["mierda", "Idiota"]);
        assert!(strict.blocks("coño") && strict.blocks("shit") && !strict.blocks("mierda") && !strict.blocks("eres idiota"));
    }

    /// What people say in any live must pass, even with the strictest level.
    #[test]
    fn harmless_phrases_pass() {
        let strict = filter(&[("es", "strict"), ("en", "strict")], &[]);
        for phrase in [
            "hola bebé, saludos desde Colombia y Perú",
            "me gusta el color negro, qué computadora usas",
            "eres el mejor, te quiero mucho, así se juega",
            "cuánto cuesta el Chile Picante, manda un regalo",
            "disputa reputación diputado espectáculo artículo ridículo cálculo",
            "la analista sacó pecho y el cocinero cogió el autobús",
            "vamos Chile, viva México, arriba Argentina, qué onda güey",
            "mi perro y mi gata, ese pájaro, el sexto round, penalti",
            "hello from the class, assassin's creed bass guitar, classic",
            "I passed the exam, Scunthorpe, cocktail, peacock, Dickens, shiitake",
            "good game, nice shot, where are you from, analysis, therapist, grape",
            "ganaste 100 a 1, son las 5:30, top 10, 1v1, gg, F, k",
            "llevas 455 diamantes, 7175 likes, 73745 puntos",
        ] {
            for word in phrase.split_whitespace().chain([phrase]) {
                assert!(!strict.blocks(word), "{word}");
            }
        }
    }

    /// By default both lists are on at once: what one language considers serious must not be an everyday word
    /// in the other.
    #[test]
    fn everyday_words_of_other_languages_pass() {
        let light = filter(&[], &[]);
        for phrase in
            ["qué pedo güey", "saludos a Paki", "saludos a Kike", "le queda poco HP", "marica, qué golazo", "mi perra se llama Luna", "voy a coger el bus"]
        {
            assert!(!light.blocks(phrase), "{phrase}");
        }
    }

    /// The lists are compared with normalized text: an entry written differently would never match.
    #[test]
    fn lists_are_well_formed() {
        for language in languages::moderated() {
            let mut seen = std::collections::HashSet::new();
            for level in LEVELS {
                let list = languages::text(&language, "moderation", level);
                assert!(!list.is_empty(), "{language}: {level}");
                for entry in list.split(',').map(str::trim) {
                    assert_eq!(normalize(entry), entry.trim_end_matches('*'), "{language}");
                    assert!(seen.insert(entry.to_string()), "{language}: repeated {entry}");
                }
            }
        }
    }

    /// Grouping is only to go faster: the result has to be that of comparing with every entry.
    #[test]
    fn groups_miss_nothing() {
        let everything = filter(&[("es", "strict"), ("en", "strict")], &[]);
        let entries: Vec<_> = everything.0.words.split_terminator(',').collect();
        assert!(entries.len() > 300);
        for entry in entries {
            // The same as comparing without groups, with the entry alone and inside a sentence.
            for text in [entry.replace('*', ""), format!("so {}!", entry.replace('*', "x"))] {
                assert_eq!(everything.blocks(&text), contains(&normalize(&text), entry), "{text}");
            }
        }
        let lists = |words: [&'static str; 4]| {
            let mut groups: Vec<_> = words.iter().map(|w| (start(w).unwrap(), *w)).collect();
            groups.sort_unstable();
            groups
        };
        assert_eq!(lists(["kkk", "a*", "aab", "a la"]).iter().map(|g| g.0).collect::<Vec<_>>(), [('a', ' '), ('a', '*'), ('a', 'b'), ('k', ' ')]);
        for stretched in ["ppppppputa", "puuuuta", "putaaaa"] {
            assert!(everything.blocks(stretched), "{stretched}");
        }
    }

    #[test]
    fn nothing_to_compare() {
        assert!(!contains("", "puta") && !contains("hola", "") && !contains("hola", "*"));
        assert_eq!(normalize("😂 ¡¡!! ... @ $"), "");
    }

    #[test]
    fn a_word_cut_with_signs_is_still_that_word() {
        let medium = filter(&[("es", "medium")], &[]);
        for cut in ["pu.ta", "eres una pu-ta", "pen.dejo", "nig.ger", "n_igger"] {
            assert!(medium.blocks(cut), "{cut}");
        }
        for harmless in ["hola...puto el que lea", "he'll be back", "hazlo por,no te vayas", "no.te.vayas", "youtube.com", "45.5", "sub.scribe"] {
            assert_eq!(medium.blocks(harmless), harmless.contains("puto"), "{harmless}");
        }
        assert!(!filter(&[("en", "strict")], &[]).blocks("he'll be back at 4.55"));
    }
}

//! Ready-made word lists, so that nobody has to set up moderation from scratch. Each language brings
//! its own, by level, in its language file; what the user adds or allows goes on top.
//!
//! Words are compared whole, so "disputa" is not blocked by "puta". A final `*` accepts any ending:
//! "pendej*" covers "pendejo" and "pendejadas". What would be blocked by mistake, such as "Moby Dick", is in the
//! `harmless` of its language.

use crate::languages;
use crate::text::{is_invisible, undecorated, without_accents};
use std::collections::BTreeMap;
use std::sync::Arc;
use unicode_normalization::UnicodeNormalization;

/// From the most serious to the mildest: insults to groups and threats; insults and sexual content; swear
/// words. Each level includes the previous ones.
const LEVELS: [&str; 3] = ["light", "medium", "strict"];
const OFF: &str = "off";

/// Those with an interface of their own, which are the ones of most of those who watch.
const ALWAYS: [&str; 2] = ["en", "es"];

/// The level of each language in use. Those and the one of the live, if the user has not touched them, only block the most
/// serious. The others are not there until the user adds them, and leave when they are turned off.
pub fn levels(chosen: &BTreeMap<String, String>, live: &str) -> BTreeMap<String, String> {
    let level = |language: String| {
        let own = chosen.get(&language).filter(|l| *l == OFF || LEVELS.contains(&l.as_str()));
        let always = ALWAYS.contains(&language.as_str()) || language == live;
        let level = own.filter(|l| always || *l != OFF).cloned().or_else(|| always.then(|| LEVELS[0].into()))?;
        Some((language, level))
    };
    languages::moderated().into_iter().filter_map(level).collect()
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
    /// What never counts, also separated by commas.
    harmless: Box<str>,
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

fn entries(list: &str) -> impl Iterator<Item = &str> {
    list.split(',').map(str::trim).filter(|w| !w.is_empty())
}

/// Chinese and Japanese are written without spaces: there, a word can start and end anywhere.
fn unspaced(c: char) -> bool {
    matches!(c, '\u{3041}'..='\u{30ff}' | '\u{3400}'..='\u{9fff}' | '\u{20000}'..='\u{3134f}')
}

impl Filter {
    /// `chosen`: what `levels` returns. `live`: the language of the live.
    pub fn new(chosen: &BTreeMap<String, String>, live: &str, allowed: &[String]) -> Self {
        let allowed: Vec<_> = allowed.iter().map(|w| normalize(w)).collect();
        let lists: Vec<_> =
            chosen.iter().filter_map(|(language, level)| Some((language, languages::moderation(language), LEVELS.iter().position(|l| l == level)?))).collect();
        let mut words = Vec::new();
        for (language, list, last) in &lists {
            // "Con" is a swear word in French, and in Spanish it is in every other sentence. The list of the live's language always
            // counts whole.
            let others = lists.iter().map(|(l, ..)| l.as_str()).chain([live]).filter(|l| *l != language.as_str() && language.as_str() != live);
            let common: Vec<_> = others.filter_map(|l| list["common"][l].as_str()).flat_map(entries).collect();
            let theirs = LEVELS[..=*last].iter().filter_map(|l| list[*l].as_str()).flat_map(entries);
            words.extend(theirs.filter(|w| !common.contains(w) && !allowed.iter().any(|a| contains(a, w))).filter_map(|w| Some((start(w)?, w))));
        }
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
        let harmless: Vec<_> = lists.iter().filter_map(|(_, list, _)| list["harmless"].as_str()).filter(|h| !h.is_empty()).collect();
        // With everything off nothing is kept.
        let harmless = if groups.is_empty() { String::new() } else { harmless.join(",") };
        Filter(Arc::new(Lists { words: text.into(), groups: groups.into(), harmless: harmless.into() }))
    }

    pub fn blocks(&self, text: &str) -> bool {
        // What is harmless is only looked at in what would be blocked, almost never.
        let blocks = |text: &str| {
            let text = normalize(text);
            self.0.block(&text) && self.0.without_harmless(&text).is_none_or(|t| self.0.block(&t))
        };
        !self.0.groups.is_empty() && (blocks(text) || rejoined(text).is_some_and(|t| blocks(&t)))
    }
}

impl Lists {
    /// `text`, already normalized.
    fn block(&self, text: &str) -> bool {
        let found = |word: &str| {
            start(word).is_some_and(|(first, second)| [second, ANY].into_iter().any(|s| self.group((first, s)).any(|w| starts_with(word, w, true))))
        };
        word_starts(text).any(found) || split_words(text).any(|w| found(&w))
    }

    /// None if there was nothing harmless in it.
    fn without_harmless(&self, text: &str) -> Option<String> {
        let (mut out, mut rest, mut some) = (String::new(), text, false);
        while let Some(first) = rest.chars().next() {
            let known = self.harmless.split(',').map(str::trim).filter(|h| starts_with(rest, h, false)).max_by_key(|h| h.len());
            some |= known.is_some();
            let end = match known {
                // Where there are no spaces, what comes after it is another word.
                Some(known) if known.ends_with(unspaced) => known.len().min(rest.len()),
                None if unspaced(first) => first.len_utf8(),
                known => rest.match_indices(' ').nth(known.map_or(0, |h| h.matches(' ').count())).map_or(rest.len(), |(i, _)| i),
            };
            // Something has to stay in its place, or the words around it would make another phrase.
            out.push_str(if known.is_some() { "." } else { &rest[..end] });
            // But a word without spaces is still one: "他妈的".
            if known.is_some() || !unspaced(first) || rest[end..].starts_with(' ') {
                out.push(' ');
            }
            rest = rest[end..].trim_start();
        }
        some.then_some(out)
    }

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
    let text = if text.is_ascii() {
        text.to_ascii_lowercase()
    } else {
        in_our_letters(without_accents(&text.nfkc().filter(|c| !is_invisible(*c)).map(|c| undecorated(c).unwrap_or(c)).collect::<String>()))
    };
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

/// Halves of the most common insults, which on their own are nothing: "pu ta", "fu ck". Joining any two words would block
/// "por no saber" or "mi mamá da clases".
const HALVES: [&str; 35] = [
    "bron", "cabr", "chup", "ck", "cks", "cu", "cule", "culi", "erda", "estup", "fu", "gga", "gger", "ggot", "gili", "hij", "idio", "imbe", "jod", "malp",
    "maric", "mier", "nig", "nigg", "pende", "pendej", "pu", "puss", "rga", "rra", "rras", "ssy", "tch", "verg", "zorr",
];

/// Each two words that may be a single one cut in half, together.
fn split_words(text: &str) -> impl Iterator<Item = String> {
    let half = |w: &str| w.len() <= 6 && HALVES.binary_search(&w).is_ok();
    // A letter on its own was already joined by `normalize`, if it had to be.
    let word = |w: &str| w.chars().nth(1).is_some();
    text.split(' ').zip(text.split(' ').skip(1)).filter(move |(a, b)| word(a) && word(b) && (half(a) || half(b))).map(|(a, b)| format!("{a}{b}"))
}

/// The letters of other alphabets that look just like ours. Only in words that mix them: "мама" is a word in Russian.
pub fn look_alike(c: char) -> char {
    match c {
        'а' | 'α' => 'a',
        'в' | 'β' => 'b',
        'с' | 'ϲ' => 'c',
        'ԁ' => 'd',
        'е' | 'ё' | 'ε' => 'e',
        'һ' => 'h',
        'і' | 'ї' | 'ι' | 'ı' => 'i',
        'ј' => 'j',
        'к' | 'κ' => 'k',
        'м' => 'm',
        'п' | 'η' => 'n',
        'о' | 'ο' | 'σ' => 'o',
        'р' | 'ρ' => 'p',
        'ѕ' => 's',
        'т' | 'τ' => 't',
        'υ' | 'ц' => 'u',
        'ν' | 'ѵ' => 'v',
        'х' | 'χ' => 'x',
        'у' | 'γ' => 'y',
        c => c,
    }
}

/// `text` in lowercase.
fn in_our_letters(text: String) -> String {
    let foreign = |c: char| look_alike(c) != c;
    if !text.contains(foreign) {
        return text;
    }
    let word = |w: &str| if w.contains(|c: char| c.is_ascii_lowercase()) { w.chars().map(look_alike).collect() } else { w.to_string() };
    text.split_inclusive(char::is_whitespace).map(word).collect()
}

/// The text from each of its words on.
fn word_starts(text: &str) -> impl Iterator<Item = &str> {
    let mut previous = ' ';
    text.char_indices().filter(move |(_, c)| std::mem::replace(&mut previous, *c) == ' ' || unspaced(*c)).map(|(i, _)| &text[i..])
}

/// Whether `text` (already normalized) contains `entry` as whole words.
pub fn contains(text: &str, entry: &str) -> bool {
    word_starts(text).any(|t| starts_with(t, entry, false))
}

/// Accepts stretched letters: "puuuuta" is "puta". Two can make another word: if someone blocks "caro", "carro" has to pass.
/// `doubled`: with the ready-made lists they do count, because every word that it would block by mistake was looked for in a
/// dictionary and is in `harmless`.
fn starts_with(text: &str, entry: &str, doubled: bool) -> bool {
    let (entry, any_ending) = entry.strip_suffix('*').map_or((entry, false), |e| (e, true));
    if entry.is_empty() {
        return false;
    }
    let anywhere = entry.ends_with(unspaced);
    let (mut text, mut entry) = (text.chars().peekable(), entry.chars().peekable());
    while let Some(c) = entry.next() {
        let wanted = 1 + std::iter::from_fn(|| entry.next_if_eq(&c)).count();
        // Twice is another word there: "他妈妈的" speaks of his mother.
        let most = if unspaced(c) { wanted } else { usize::MAX };
        let found = std::iter::from_fn(|| text.next_if_eq(&c)).take(most).count();
        let last = entry.peek().is_none();
        if found < wanted || found == 2 && wanted == 1 && !doubled && !(last && any_ending) {
            return false;
        }
    }
    any_ending || anywhere || text.peek().is_none_or(|c| *c == ' ')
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
        filter_in("es", chosen, allowed)
    }

    fn filter_in(live: &str, chosen: &[(&str, &str)], allowed: &[&str]) -> Filter {
        let chosen = levels(&chosen.iter().map(|(l, n)| (l.to_string(), n.to_string())).collect(), live);
        Filter::new(&chosen, live, &allowed.iter().map(|a| a.to_string()).collect::<Vec<_>>())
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

    #[test]
    fn other_languages_only_when_added() {
        let blocks = |f: &Filter, text: &str| f.blocks(text);
        let none = filter(&[], &[]);
        for text in ["tu es un connard", "du hurensohn", "你是个傻逼", "ты мудак", "이 개새끼야"] {
            assert!(!blocks(&none, text), "{text}");
        }
        let all = filter(&[("fr", "strict"), ("de", "strict"), ("zh", "strict"), ("ru", "strict"), ("ko", "strict"), ("ja", "strict"), ("ar", "strict")], &[]);
        for text in ["tu es un connard", "du hurensohn", "你是个傻逼吧", "ты мудак", "МУДАК", "이 개새끼야", "お前マジで死ね", "يا شرموطة", "c0nnard", "傻逼"]
        {
            assert!(blocks(&all, text), "{text}");
        }
        // Everyday words: of Spanish, and with one of those inside where there are no spaces.
        let everyday = [
            "voy con mi amigo",
            "quiero caca de peluche",
            "me gusta el color negro",
            "i got it",
            "take a bite",
            "路口交通很好",
            "他妈妈来了",
            "我操作一下",
            "今日はパチンコに行く",
            "フェラーリかっこいい",
            "ジャクソンが好き",
            "你好，祝你生日快乐",
            "привет всем",
            "안녕하세요",
            "おはようございます",
        ];
        for text in everyday {
            assert!(!blocks(&all, text), "{text}");
        }
        // The one of the live counts whole, and one turned off leaves.
        assert!(blocks(&filter_in("fr", &[("fr", "strict")], &[]), "espèce de con"));
        let left = levels(&[("fr", "off"), ("es", "off")].map(|(l, n)| (l.to_string(), n.to_string())).into(), "es");
        assert_eq!(left.into_iter().collect::<Vec<_>>(), [("en", "light"), ("es", "off")].map(|(l, n)| (l.to_string(), n.to_string())));
        assert_eq!(levels(&BTreeMap::new(), "de").len(), 3);
    }

    /// The lists are compared with normalized text: an entry written differently would never match.
    #[test]
    fn lists_are_well_formed() {
        assert!(languages::moderated().len() > 20);
        for language in languages::moderated() {
            let lists = languages::moderation(&language);
            let mut seen = std::collections::HashSet::new();
            for level in LEVELS {
                let list = lists[level].as_str().unwrap();
                assert!(!list.is_empty(), "{language}: {level}");
                for entry in list.split(',').map(str::trim) {
                    assert_eq!(normalize(entry), entry.trim_end_matches('*'), "{language}");
                    assert!(seen.insert(entry.to_string()), "{language}: repeated {entry}");
                }
            }
            let everything = filter_in(&language, &[(&language, "strict")], &[]);
            for entry in entries(lists["harmless"].as_str().unwrap()) {
                let entry = entry.trim_end_matches('*');
                assert_eq!(normalize(entry), entry, "{language}");
                assert!(everything.0.block(entry) && !everything.blocks(entry), "{language}: {entry} was not blocked anyway");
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
    fn what_only_looks_like_an_insult() {
        let strict = filter(&[("es", "strict"), ("en", "strict")], &[]);
        for phrase in [
            "¿leíste Moby Dick?",
            "Dick Grayson es Robin",
            "me encontré la concha del mar en la playa",
            "un Mitsubishi Pajero",
            "mi mamá da clases",
            "por no saber",
            "put a coin, a bit chilly, the pen is red",
            "how do you assess it",
            "morrón, Cullera y shiitake",
            "мама мыла раму, рота, сука",
        ] {
            assert!(!strict.blocks(phrase), "{phrase}");
        }
        // But not as an excuse.
        for phrase in ["Moby Dick puta", "suck my Moby Dick", "la concha de tu madre", "la concha de la lora", "la concha del mono"] {
            assert!(strict.blocks(phrase), "{phrase}");
        }
        assert!(HALVES.is_sorted());
    }

    #[test]
    fn other_ways_of_hiding_it() {
        let medium = filter(&[("es", "medium"), ("en", "medium")], &[]);
        for phrase in [
            "pu ta",
            "eres una pu ta madre",
            "PUUTA",
            "hijo de putaa",
            "putta",
            "fu ck you",
            "pende jo",
            "рuta",
            "pυta",
            "putа madre",
            "сulerо",
            "pıto pendejо",
        ] {
            assert!(medium.blocks(phrase), "{phrase}");
        }
        // What someone blocks by hand is not in any dictionary: "carro" is not "caro".
        assert!(!contains("carro", "caro") && !contains("cerro", "cero") && contains("carrro", "caro"));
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

    /// For `tools/word_lists.py`, which tells what to try in the file of WORD_LISTS_WORK: the lists as they were written, and the
    /// most used words of each language. It leaves there the lists ready, and what each entry would block.
    #[test]
    #[ignore = "it is a tool"]
    fn prepare_the_word_lists() {
        use serde_json::{Value, json};
        let file = std::env::var("WORD_LISTS_WORK").unwrap();
        let work: Value = serde_json::from_slice(&std::fs::read(&file).unwrap()).unwrap();
        let text = |v: &Value| v.as_str().unwrap().to_string();
        let each = |v: &Value| v.as_object().unwrap().clone().into_iter();
        // Each word, and normalized.
        let words: Vec<(String, Vec<(String, String)>)> =
            each(&work["words"]).map(|(l, w)| (l, w.as_array().unwrap().iter().map(|w| (text(w), normalize(&text(w)))).collect())).collect();
        let mut done = serde_json::Map::new();
        for (language, levels) in each(&work["lists"]) {
            let ready = |entry: &Value| normalize(&text(entry)) + if text(entry).ends_with('*') { "*" } else { "" };
            let levels: Vec<(String, Vec<String>)> = each(&levels).map(|(l, w)| (l, w.as_array().unwrap().iter().map(ready).collect())).collect();
            let mut entries: Vec<_> = levels.iter().flat_map(|(_, w)| w).filter_map(|w| Some((start(w)?, w.as_str()))).collect();
            entries.sort_unstable();
            let blocked = |word: &str| {
                let found = |t: &str| {
                    let (first, _) = start(t)?;
                    let from = entries.partition_point(|e| e.0.0 < first);
                    entries[from..].iter().take_while(|e| e.0.0 == first).find(|e| starts_with(t, e.1, true)).map(|e| e.1)
                };
                word_starts(word).find_map(found)
            };
            let blocks: serde_json::Map<_, _> =
                words.iter().map(|(l, words)| (l.clone(), words.iter().filter_map(|(word, plain)| Some(json!([blocked(plain)?, word]))).collect())).collect();
            let levels: serde_json::Map<_, _> = levels.into_iter().map(|(l, w)| (l, w.into())).collect();
            done.insert(language, json!({"levels": levels, "blocks": blocks}));
        }
        std::fs::write(&file, Value::from(done).to_string()).unwrap();
    }
}

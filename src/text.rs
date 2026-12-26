//! Prepares the text for the voice: removes what must not be pronounced and adapts English words.

use unicode_normalization::{UnicodeNormalization, char::is_combining_mark};

/// Punctuation the voice uses for intonation without pronouncing it.
const PUNCTUATION: &str = ".,;:!?¡¿'’\"()-%$";

/// They are neither seen nor heard, but they split words: with one in the middle, "mala" would dodge its block.
pub fn is_invisible(c: char) -> bool {
    matches!(c, '\u{AD}' | '\u{34F}' | '\u{61C}' | '\u{115F}' | '\u{1160}' | '\u{17B4}' | '\u{17B5}' | '\u{180B}'..='\u{180F}')
        || matches!(c, '\u{200B}'..='\u{200F}' | '\u{202A}'..='\u{202E}' | '\u{2060}'..='\u{206F}' | '\u{3164}' | '\u{FE00}'..='\u{FE0F}')
        || matches!(c, '\u{FEFF}' | '\u{FFA0}' | '\u{E0000}'..='\u{E0FFF}')
}

/// Every mark over, under or across a letter, except those that make another letter: ñ, ã, å, ç and ş.
fn is_accent(c: char) -> bool {
    matches!(c, '\u{300}'..='\u{36F}') && !matches!(c, '\u{303}' | '\u{30A}' | '\u{327}')
}

/// For comparing: "mála" and "MALA" are "mala". The ñ is a different letter and is respected.
pub fn without_accents(text: &str) -> String {
    text.to_lowercase().nfd().filter(|c| !is_accent(*c)).nfc().collect()
}

/// "" if there is nothing left to read (only emojis or symbols).
pub fn clean(text: &str) -> String {
    let mut clean: Vec<char> = Vec::with_capacity(text.len());
    // NFKC turns the "fancy" letters in nicks (𝓢𝓹𝓲𝓭𝓮𝓻) into normal ones.
    for c in text.chars().filter(|c| !is_invisible(*c)).nfkc() {
        let previous = clean.last().copied();
        if is_combining_mark(c) {
            // Loose accents go with a letter; after an emoji they are only its variant.
            if previous.is_some_and(|p| p.is_alphanumeric() || is_combining_mark(p)) {
                clean.push(c);
            }
        } else if c.is_alphanumeric() {
            clean.push(c);
        } else if PUNCTUATION.contains(c) {
            if previous != Some(c) {
                clean.push(c); // "!!!!!" -> "!"
            }
        } else if previous.is_some_and(|p| p != ' ') {
            clean.push(' ');
        }
    }
    let text = shorten_repeats(&clean);
    let text = text.trim();
    if text.chars().any(char::is_alphanumeric) { text.to_string() } else { String::new() }
}

/// A letter or syllable (up to 4 letters) repeated more than 3 times is left at 3: "aaaaaa" -> "aaa", "ja ja ja
/// ja" -> "jajaja". Numbers are left alone.
fn shorten_repeats(text: &[char]) -> String {
    let mut output = String::new();
    let mut i = 0;
    while i < text.len() {
        let repeated = (1..=4).find_map(|n| {
            let syllable = text.get(i..i + n)?;
            if !syllable.iter().all(|c| c.is_alphabetic()) {
                return None;
            }
            let (mut end, mut times) = (i + n, 1);
            loop {
                let apart = text.get(end) == Some(&' ');
                let from = end + usize::from(apart);
                // "no no no nos" ends in another word, not in a fourth "no".
                let whole = !apart || text.get(from + n).is_none_or(|c| !c.is_alphabetic() || text.get(from..from + n) == text.get(from + n..from + 2 * n));
                match text.get(from..from + n) {
                    Some(s) if whole && equal(s, syllable) => (end, times) = (from + n, times + 1),
                    _ => break,
                }
            }
            (times > 3).then_some((syllable, end))
        });
        if let Some((syllable, end)) = repeated {
            for _ in 0..3 {
                output.extend(syllable);
            }
            i = end;
        } else {
            output.push(text[i]);
            i += 1;
        }
    }
    output
}

/// Is `written` by hand that nick? Capitals, accents, fancy letters and decorations don't matter: "caro" is
/// "𝓒𝓪𝓻𝓸 🔥". If whoever writes it adds an emoji, it is because it tells them apart: then it must be the same.
pub fn same_name(written: &str, nick: &str) -> bool {
    let (written, nick) = (written.trim(), nick.trim());
    fn letters(t: &str) -> impl Iterator<Item = char> {
        t.nfkd().filter(|c| c.is_alphanumeric()).flat_map(char::to_lowercase)
    }
    let decorated = written.chars().any(|c| !c.is_ascii() && !c.is_alphanumeric() && !is_combining_mark(c));
    if decorated || letters(written).next().is_none() {
        return written.chars().flat_map(char::to_lowercase).eq(nick.chars().flat_map(char::to_lowercase));
    }
    letters(written).eq(letters(nick))
}

fn equal(a: &[char], b: &[char]) -> bool {
    a.iter().zip(b).all(|(x, y)| x.to_lowercase().eq(y.to_lowercase()))
}

/// Replaces whole words with how they should sound: first the user's ("word=sound") and, in Spanish, the most
/// common English ones.
pub fn pronounce(text: &str, language: &str, own: &[String]) -> String {
    let mut output = String::with_capacity(text.len());
    let mut rest = text;
    while let Some(c) = rest.chars().next() {
        let letter = c.is_alphabetic();
        let end = rest.find(|c: char| c.is_alphabetic() != letter).unwrap_or(rest.len());
        let (stretch, next_id) = rest.split_at(end);
        let key = stretch.to_lowercase();
        let own_sound = own.iter().filter_map(|p| p.split_once('=')).find(|(p, _)| p.trim() == key).map(|(_, s)| s.trim());
        let common = || SOUNDS_LIKE.binary_search_by_key(&key.as_str(), |p| p.0).ok().filter(|_| language == "es").map(|i| SOUNDS_LIKE[i].1);
        output.push_str(own_sound.or_else(common).unwrap_or(stretch));
        rest = next_id;
    }
    output
}

/// Lowercase and in alphabetical order (searched by bisection).
static SOUNDS_LIKE: &[(&str, &str)] = &[
    ("baby", "beibi"),
    ("birthday", "bérdei"),
    ("boss", "bos"),
    ("bye", "bai"),
    ("chopper", "chóper"),
    ("cool", "cul"),
    ("creeper", "críper"),
    ("cringe", "crinch"),
    ("crush", "crosh"),
    ("discord", "díscord"),
    ("dj", "diyéi"),
    ("djs", "diyéis"),
    ("easy", "isi"),
    ("facebook", "féisbuc"),
    ("fire", "fáier"),
    ("follow", "fólou"),
    ("follower", "fólouer"),
    ("followers", "fólouers"),
    ("fortnite", "fórnait"),
    ("free", "fri"),
    ("freestyle", "fristáil"),
    ("friend", "frend"),
    ("friends", "frends"),
    ("funky", "fonqui"),
    ("game", "gueim"),
    ("gameplay", "gueimpléi"),
    ("gamer", "guéimer"),
    ("gamers", "guéimers"),
    ("games", "gueims"),
    ("gg", "yiyí"),
    ("gift", "guift"),
    ("gifts", "guifts"),
    ("girl", "guerl"),
    ("good", "gud"),
    ("halloween", "jálouin"),
    ("happy", "japi"),
    ("hello", "jelóu"),
    ("hey", "jei"),
    ("hi", "jai"),
    ("hip", "jip"),
    ("honey", "joni"),
    ("hop", "jop"),
    ("jeepney", "yipni"),
    ("jeepneys", "yipnis"),
    ("jet", "yet"),
    ("jets", "yets"),
    ("like", "laic"),
    ("likes", "laics"),
    ("live", "laiv"),
    ("lives", "laivs"),
    ("love", "lov"),
    ("minecraft", "máincraft"),
    ("morning", "mornin"),
    ("my", "mai"),
    ("nice", "nais"),
    ("night", "nait"),
    ("noob", "nub"),
    ("offline", "ofláin"),
    ("ok", "oquéi"),
    ("okay", "oquéi"),
    ("online", "onláin"),
    ("play", "plei"),
    ("player", "pléyer"),
    ("please", "plis"),
    ("queen", "cuin"),
    ("random", "rándom"),
    ("roblox", "róblox"),
    ("sakura", "sácura"),
    ("scooter", "escúter"),
    ("scooters", "escúters"),
    ("share", "cher"),
    ("shiba", "chiba"),
    ("shooter", "chúter"),
    ("show", "chou"),
    ("shows", "chous"),
    ("shuffle", "chófol"),
    ("skin", "esquín"),
    ("skins", "esquíns"),
    ("sorry", "sorri"),
    ("spidey", "espáidi"),
    ("spoiler", "espóiler"),
    ("stream", "estrim"),
    ("streamer", "estrímer"),
    ("streamers", "estrímers"),
    ("streaming", "estrímin"),
    ("streams", "estrims"),
    ("team", "tim"),
    ("thanks", "zenks"),
    ("the", "de"),
    ("tiktoker", "tictóquer"),
    ("tiktokers", "tictóquers"),
    ("truck", "troc"),
    ("trucks", "trocs"),
    ("twinkle", "tuínquel"),
    ("twinkles", "tuínquels"),
    ("what", "uát"),
    ("whatsapp", "guátsap"),
    ("wow", "uáu"),
    ("you", "yu"),
    ("youtube", "yutúb"),
    ("youtuber", "yutúber"),
];

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn invisible_letters() {
        assert_eq!(clean("ma\u{200B}l\u{AD}a \u{FEFF}hola\u{E0041}"), "mala hola");
        assert_eq!(without_accents("MÁLÀ cigüeña NIÑO"), "mala cigueña niño");
    }

    #[test]
    fn cleans() {
        for (input, output) in [
            ("𝓢𝓹𝓲𝓭𝓮𝓻 ｆｕｌｌ", "Spider full"),
            ("hola!!!!! *** qué tal 😀", "hola! qué tal"),
            ("❤️❤️ 😂", ""),
            ("???", ""),
            ("aaaaaaa", "aaa"),
            ("ja ja ja ja ja", "jajaja"),
            ("JaJAjajaja no", "JaJaJa no"),
            ("aaa 1000000", "aaa 1000000"),
            ("no no no nos vemos", "no no no nos vemos"),
            ("no no no no nos vemos", "nonono nos vemos"),
            ("", ""),
        ] {
            assert_eq!(clean(input), output, "{input}");
        }
    }

    #[test]
    fn pronounces_whole_words() {
        assert!(SOUNDS_LIKE.is_sorted_by_key(|p| p.0));
        assert_eq!(pronounce("Gracias por los LIKES, maxlikes!", "es", &[]), "Gracias por los laics, maxlikes!");
        assert_eq!(pronounce("likes", "en", &[]), "likes");
        assert_eq!(pronounce("Xiao y likes", "es", &["xiao = shiáo".into(), "likes=me gusta".into()]), "shiáo y me gusta");
    }
}

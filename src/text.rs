//! Prepares the text for the voice: removes what must not be pronounced and adapts English words.

use crate::moderation::look_alike;
use crate::phonetics;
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

/// For a search box: "Jesús" and "𝐉𝐞𝐬𝐮𝐬" are "jesus", and here the ñ is an n too. The emojis stay.
pub fn to_search(text: &str) -> String {
    text.nfkd().filter(|c| !is_combining_mark(*c) && !is_invisible(*c)).flat_map(char::to_lowercase).collect()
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

/// The letters of a language besides the Latin ones, which every voice reads: the first and the last of each group. Empty: only
/// the Latin ones.
fn alphabet(language: &str) -> &'static [(char, char)] {
    const HAN: (char, char) = ('\u{3400}', '\u{9FFF}');
    match language.split(['-', '_']).next().unwrap_or_default() {
        "ru" | "uk" | "bg" | "sr" | "mk" | "be" | "kk" | "ky" | "mn" | "tg" => &[('\u{400}', '\u{52F}')],
        "el" => &[('\u{370}', '\u{3FF}'), ('\u{1F00}', '\u{1FFF}')],
        "ja" => &[('\u{3005}', '\u{3007}'), ('\u{3041}', '\u{30FF}'), HAN],
        "zh" | "yue" => &[('\u{3005}', '\u{3007}'), HAN],
        "ko" => &[('\u{1100}', '\u{11FF}'), ('\u{3131}', '\u{318E}'), ('\u{AC00}', '\u{D7A3}')],
        "ar" | "fa" | "ur" | "ps" => &[('\u{620}', '\u{6FF}'), ('\u{750}', '\u{77F}')],
        "he" => &[('\u{591}', '\u{5F2}')],
        "hi" | "ne" | "mr" => &[('\u{900}', '\u{97F}')],
        "bn" | "as" => &[('\u{980}', '\u{9FF}')],
        "pa" => &[('\u{A00}', '\u{A7F}')],
        "gu" => &[('\u{A80}', '\u{AFF}')],
        "or" => &[('\u{B00}', '\u{B7F}')],
        "ta" => &[('\u{B80}', '\u{BFF}')],
        "te" => &[('\u{C00}', '\u{C7F}')],
        "kn" => &[('\u{C80}', '\u{CFF}')],
        "ml" => &[('\u{D00}', '\u{D7F}')],
        "si" => &[('\u{D80}', '\u{DFF}')],
        "th" => &[('\u{E00}', '\u{E7F}')],
        "lo" => &[('\u{E80}', '\u{EFF}')],
        "my" => &[('\u{1000}', '\u{109F}')],
        "ka" => &[('\u{10A0}', '\u{10FF}')],
        "am" | "ti" => &[('\u{1200}', '\u{137F}')],
        "km" => &[('\u{1780}', '\u{17FF}')],
        "hy" => &[('\u{530}', '\u{58F}')],
        // The Vietnamese letters with two marks, which the rest of the voices spell.
        "vi" => &[('\u{300}', '\u{323}'), ('\u{1A0}', '\u{1B0}'), ('\u{1EA0}', '\u{1EF9}')],
        _ => &[],
    }
}

/// The ones used to decorate nicks that Unicode does not relate to the normal ones: "ᴀɴᴀ".
pub fn undecorated(c: char) -> Option<char> {
    const SMALL_CAPITALS: &str = "ᴀʙᴄᴅᴇꜰɢʜɪᴊᴋʟᴍɴᴏᴘꞯʀꜱᴛᴜᴠᴡxʏᴢ";
    if c == 'ƒ' {
        return Some('f');
    }
    SMALL_CAPITALS.chars().zip('a'..='z').find(|(small, _)| *small == c).map(|(_, normal)| normal)
}

/// Leaves only what a voice of `language` can read, or, `by_sound`, `phonetics::spell` write for it: with any other letter it says
/// "Japanese letter" once for each one. The words the user taught it (`own`, as in `pronounce`) stay. `text` is already clean.
/// "" if nothing is left.
pub fn readable(text: &str, language: &str, own: &[String], by_sound: bool) -> String {
    if text.is_ascii() {
        return text.into();
    }
    let alphabet = alphabet(language);
    let read = |c: char| {
        let ours = c.is_ascii() || "¡¿’".contains(c) || matches!(c, '\u{C0}'..='\u{17F}' | '\u{218}'..='\u{21B}');
        if ours || alphabet.iter().any(|&(first, last)| (first..=last).contains(&c)) {
            return Some(c);
        }
        // "ạ" is an "a" for whoever does not know it.
        undecorated(c).or_else(|| std::iter::once(c).nfd().next().filter(char::is_ascii_alphabetic))
    };
    let has_ours = |t: &str| t.contains(|c: char| c.is_ascii_alphabetic());
    let spelled = by_sound && phonetics::reaches(language);
    let mut output = String::with_capacity(text.len());
    let (mut i, mut word_end, mut taught, mut mixed) = (0, 0, false, false);
    while let Some(c) = text[i..].chars().next() {
        if i >= word_end {
            word_end = text[i..].find(|c: char| !c.is_alphabetic()).map_or(text.len(), |n| i + n);
            let word = &text[i..word_end];
            taught = !word.is_ascii() && is_taught(word, own);
            // In a word that mixes them, the letters of other alphabets that look like ours are ours: "Саrlоs".
            mixed = alphabet.is_empty() && !word.is_ascii() && has_ours(word);
        }
        let piece = if spelled { phonetics::piece(&text[i..]) } else { "" };
        if !piece.is_empty() && !taught && !(mixed && phonetics::has_look_alikes(piece)) {
            i += piece.len();
            let skip_it = has_ours(text) && phonetics::is_decoration(piece) || phonetics::spell(piece, language).is_empty();
            if !skip_it {
                output.push_str(piece);
            } else if !output.is_empty() && !output.ends_with(' ') {
                output.push(' ');
            }
            continue;
        }
        i += c.len_utf8();
        let ours = if mixed && !c.is_ascii() { read(c).or_else(|| read(look_alike(c.to_lowercase().next().unwrap_or(c)))) } else { read(c) };
        match ours.or(taught.then_some(c)) {
            Some(' ') | None if output.is_empty() || output.ends_with(' ') => {}
            c => output.push(c.unwrap_or(' ')),
        }
    }
    let output = output.trim();
    if output.contains(char::is_alphanumeric) { output.into() } else { String::new() }
}

/// How the user said that `word`, in lowercase, has to sound.
fn own_sound<'a>(word: &str, own: &'a [String]) -> Option<&'a str> {
    own.iter().filter_map(|p| p.split_once('=')).find(|(p, _)| p.trim() == word).map(|(_, s)| s.trim())
}

fn is_taught(word: &str, own: &[String]) -> bool {
    !own.is_empty() && own_sound(&word.to_lowercase(), own).is_some()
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
        let common = || SOUNDS_LIKE.binary_search_by_key(&key.as_str(), |p| p.0).ok().filter(|_| language == "es").map(|i| SOUNDS_LIKE[i].1);
        output.push_str(own_sound(&key, own).or_else(common).unwrap_or(stretch));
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
    fn only_reads_its_alphabet() {
        let taught = ["さくら=sákura".to_string()];
        for (input, language, output) in [
            ("さくら", "es", "さくら"),
            ("さくら", "pt", ""),
            ("ーーー", "en", ""),
            ("ᄏᄏᄏ ㅠㅠ", "es", "ᄏᄏᄏ"),
            ("สวัสดี", "es", ""),
            ("Анна", "pt", ""),
            ("さくら 22", "pt", "22"),
            ("Ana さくら", "pt", "Ana"),
            ("ツAnaツ", "es", "Ana"),
            ("ツ", "es", "ツ"),
            ("hola世界mundo, ¿qué tal?", "es", "hola世界mundo, ¿qué tal?"),
            ("hola世界mundo, ¿qué tal?", "pt", "hola mundo, ¿qué tal?"),
            ("ᴀɴᴀ ʚSofiaɞ ƒer", "es", "ana Sofia fer"),
            ("Саrlоs", "es", "carlos"),
            ("Ñandú Łukasz Şule François", "es", "Ñandú Łukasz Şule François"),
            ("Nguyệt", "es", "Nguyet"),
            ("Nguyệt", "vi", "Nguyệt"),
            ("さくら 愛 Ana", "ja", "さくら 愛 Ana"),
            ("Анна さくら", "ru", "Анна"),
            ("हिन्दी", "hi", "हिन्दी"),
            ("हिन्दी", "en", "हिन्दी"),
            ("٣ hola", "es", "hola"),
        ] {
            assert_eq!(readable(&clean(input), language, &[], true), output, "{input} ({language})");
        }
        assert_eq!(readable("さくら 愛", "es", &taught, false), "さくら");
        assert_eq!(readable("Ana さくら Анна", "es", &[], false), "Ana");
        assert_eq!(pronounce("さくら", "es", &taught), "sákura");
    }

    #[test]
    fn pronounces_whole_words() {
        assert!(SOUNDS_LIKE.is_sorted_by_key(|p| p.0));
        assert_eq!(pronounce("Gracias por los LIKES, maxlikes!", "es", &[]), "Gracias por los laics, maxlikes!");
        assert_eq!(pronounce("likes", "en", &[]), "likes");
        assert_eq!(pronounce("Xiao y likes", "es", &["xiao = shiáo".into(), "likes=me gusta".into()]), "shiáo y me gusta");
    }
}

//! Writes how the letters of other alphabets sound, for a Spanish or English voice that doesn't know them: "さくら" is "sakura".
//! It is an approximation: tones and stress are lost, and Arabic does not write its vowels.
//!
//! Each alphabet is first turned into sounds, one character for each: the letters as in Spanish, `y` as in "you", `w` as in
//! "we" and the ones in `consonant`. Then the sounds are written the way each voice reads them. Nothing here is kept in
//! memory: the tables are part of the program, and the system only loads them if someone uses that alphabet.

use unicode_normalization::UnicodeNormalization;

/// Chinese: a syllable without tones and the characters that sound like that. Made by tools/characters.py.
const PINYIN: &str = include_str!("pinyin.txt");
/// Japanese: a character, how it sounds together with others and how it sounds alone. Made by tools/characters.py.
const KANJI: &str = include_str!("kanji.txt");

#[derive(Clone, Copy, PartialEq, Debug)]
enum Script {
    /// Chinese and Japanese, which share characters.
    Han,
    Hangul,
    Cyrillic,
    Greek,
    Arabic,
    Devanagari,
}

fn script(c: char) -> Option<Script> {
    Some(match c {
        '\u{3005}' | '\u{3041}'..='\u{3096}' | '\u{30A1}'..='\u{30FE}' | '\u{4E00}'..='\u{9FFF}' => Script::Han,
        '\u{1100}'..='\u{11FF}' | '\u{AC00}'..='\u{D7A3}' => Script::Hangul,
        '\u{400}'..='\u{52F}' => Script::Cyrillic,
        '\u{370}'..='\u{3FF}' | '\u{1F00}'..='\u{1FFF}' => Script::Greek,
        '\u{620}'..='\u{65F}' | '\u{670}'..='\u{6D3}' => Script::Arabic,
        '\u{900}'..='\u{963}' => Script::Devanagari,
        _ => return None,
    })
}

/// Whether there is a way to write sounds for the voices of `language`.
pub fn reaches(language: &str) -> bool {
    matches!(language.split(['-', '_']).next(), Some("es" | "en"))
}

/// The piece of a single alphabet that `text` starts with. "" if it is not one of these.
pub fn piece(text: &str) -> &str {
    let Some(first) = text.chars().next().and_then(script) else { return "" };
    &text[..text.find(|c| script(c) != Some(first)).unwrap_or(text.len())]
}

/// Whether its letters may be there because they look like ours: "Саrlоs".
pub fn has_look_alikes(piece: &str) -> bool {
    matches!(piece.chars().next().and_then(script), Some(Script::Cyrillic | Script::Greek))
}

/// Whether that piece only decorates a nick in our letters: "ツAnaツ", "乂Ana乂".
pub fn is_decoration(piece: &str) -> bool {
    let mut letters = piece.chars();
    matches!((letters.next(), letters.next()), (Some('\u{3041}'..='\u{30FE}' | '乂' | '彡' | '父' | '丶' | '么' | '卍' | '卐'), None))
}

/// `text` with every letter of these alphabets written the way a voice of `language` reads it. The rest stays.
pub fn spell(text: &str, language: &str) -> String {
    if text.is_ascii() || !reaches(language) {
        return text.into();
    }
    let mut output = String::with_capacity(text.len() * 2);
    let mut rest = text;
    while let Some(c) = rest.chars().next() {
        let piece = piece(rest);
        if piece.is_empty() {
            output.push(c);
            rest = &rest[c.len_utf8()..];
            continue;
        }
        rest = &rest[piece.len()..];
        let sounds = sounds(piece);
        let written = if language.starts_with("en") { in_english(&sounds) } else { in_spanish(&sounds) };
        if !written.is_empty() && output.ends_with(char::is_alphanumeric) {
            output.push(' ');
        }
        output += &written;
        if !written.is_empty() && rest.starts_with(char::is_alphanumeric) {
            output.push(' ');
        }
    }
    output
}

fn sounds(piece: &str) -> String {
    match piece.chars().next().and_then(script) {
        Some(Script::Han) if is_japanese(piece) => japanese(piece),
        Some(Script::Han) => chinese(piece),
        Some(Script::Hangul) => korean(piece),
        Some(Script::Cyrillic) => cyrillic(piece),
        Some(Script::Greek) => greek(piece),
        Some(Script::Arabic) => arabic(piece),
        Some(Script::Devanagari) => devanagari(piece),
        None => String::new(),
    }
}

// How to write the sounds.

fn is_vowel(c: char) -> bool {
    matches!(c, 'a' | 'e' | 'i' | 'o' | 'u')
}

/// The sounds that are not written with their letter, in Spanish and in English.
fn consonant(sound: char) -> Option<(&'static str, &'static str)> {
    Some(match sound {
        'S' => ("sh", "sh"),
        'C' => ("ch", "ch"),
        // As in "John".
        'J' => ("y", "j"),
        // The "zh" of Chinese.
        'V' => ("ch", "j"),
        // As in "measure".
        'Z' => ("y", "zh"),
        'T' => ("ts", "ts"),
        // As in "loch".
        'X' | 'h' => ("j", "h"),
        'G' => ("ng", "ng"),
        'D' => ("d", "th"),
        'Q' => ("z", "th"),
        'z' => ("s", "z"),
        _ => return None,
    })
}

fn in_spanish(sounds: &str) -> String {
    let mut output = String::new();
    let all: Vec<char> = sounds.chars().collect();
    for (i, &c) in all.iter().enumerate() {
        let previous = i.checked_sub(1).map(|i| all[i]);
        let next = all.get(i + 1).copied();
        // A double one makes another sound, like "ll", or none.
        if previous == Some(c) {
            continue;
        }
        let after_consonant = previous.is_some_and(|p| p.is_alphabetic() && !is_vowel(p));
        match c {
            'g' if matches!(next, Some('e' | 'i')) => output += "gu",
            'w' if previous == Some('g') && matches!(next, Some('e' | 'i')) => output.push('ü'),
            'w' => output.push('u'),
            'y' if after_consonant || !next.is_some_and(is_vowel) => output.push('i'),
            c => match consonant(c) {
                Some((written, _)) => output += written,
                None => output.push(c),
            },
        }
    }
    output
}

/// By syllables: together, English would change the vowels ("sakura" as "sack-you-rah").
fn in_english(sounds: &str) -> String {
    sounds.split(' ').map(english_word).filter(|w| !w.is_empty()).collect::<Vec<_>>().join(" ")
}

fn english_word(sounds: &str) -> String {
    let mut all: Vec<char> = Vec::new();
    for c in sounds.chars() {
        let after_consonant = all.last().is_some_and(|p| !is_vowel(*p));
        match c {
            c if all.last() == Some(&c) => {}
            // "kyo" would be "kigh-o" and "shwa", three letters.
            'y' if after_consonant => all.push('i'),
            'w' if after_consonant && !matches!(all.last(), Some('g' | 'k')) => all.push('u'),
            c => all.push(c),
        }
    }
    let mut syllables: Vec<String> = Vec::new();
    let mut i = 0;
    while i < all.len() {
        let start = i;
        while i < all.len() && !is_vowel(all[i]) {
            i += 1;
        }
        let mut syllable: String = all[start..i].iter().map(|&c| english_consonant(c)).collect();
        let Some(&vowel) = all.get(i) else {
            // Without a vowel of its own, it ends the one before.
            match syllables.last_mut() {
                Some(last) => *last += &syllable,
                None => syllables.push(syllable),
            }
            break;
        };
        i += 1;
        let pair = match (vowel, all.get(i)) {
            ('a', Some('i' | 'y')) => Some(match syllable.as_str() {
                "" => "eye",
                "g" => "uy",
                _ => "ye",
            }),
            ('a', Some('u')) => Some(if syllable.is_empty() { "ow" } else { "au" }),
            ('e', Some('i' | 'y')) => Some("ay"),
            ('o', Some('u')) => Some("oh"),
            _ => None,
        };
        // "kai-n", but "ka-yo".
        let open = |at: usize| all.get(at).is_none_or(|c| !is_vowel(*c)) && (all.get(at).is_none() || all.get(at + 1).is_some_and(|c| is_vowel(*c)));
        if let Some(pair) = pair.filter(|_| open(i + 1)) {
            syllable += pair;
            i += 1;
            syllables.push(syllable);
            continue;
        }
        // Of the consonants up to the next vowel, the last one starts its syllable; also the one before "l" and "r".
        let end = (i..all.len()).find(|&j| is_vowel(all[j])).unwrap_or(all.len());
        let between = end - i;
        let closing = if end == all.len() {
            between
        } else if between >= 2 && matches!(all[end - 1], 'l' | 'r' | 'w') && !matches!(all[end - 2], 'l' | 'r' | 'n' | 'm' | 'y' | 'w' | 'G') {
            between - 2
        } else {
            between.saturating_sub(1)
        };
        syllable += match (vowel, closing, all.get(i)) {
            ('a', ..) => "ah",
            ('e', 1.., Some('r')) => "ai",
            ('e', 1.., _) => "e",
            ('e', ..) => "eh",
            ('i', ..) => "ee",
            ('o', ..) => "oh",
            _ => "oo",
        };
        syllable.extend(all[i..i + closing].iter().map(|&c| match c {
            'X' => "k",
            'h' => "",
            c => english_consonant(c),
        }));
        i += closing;
        syllables.push(syllable);
    }
    syllables.join("-")
}

fn english_consonant(sound: char) -> &'static str {
    const PLAIN: &str = "bdfgklmnprstvwy";
    consonant(sound).map(|c| c.1).or_else(|| PLAIN.find(sound).map(|i| &PLAIN[i..=i])).unwrap_or_default()
}

// Japanese.

/// Common names and greetings: characters are read in another way in them.
const JAPANESE_WORDS: &str = "佐藤=さとう 鈴木=すずき 高橋=たかはし 田中=たなか 伊藤=いとう 渡辺=わたなべ 渡邊=わたなべ 山本=やまもと 中村=なかむら 小林=こばやし 加藤=かとう 吉田=よしだ \
    山田=やまだ 佐々木=ささき 山口=やまぐち 松本=まつもと 井上=いのうえ 木村=きむら 斎藤=さいとう 斉藤=さいとう 清水=しみず 山崎=やまざき 阿部=あべ 池田=いけだ \
    橋本=はしもと 石川=いしかわ 山下=やました 小川=おがわ 石井=いしい 長谷川=はせがわ 後藤=ごとう 岡田=おかだ 近藤=こんどう 前田=まえだ 藤田=ふじた 遠藤=えんどう \
    青木=あおき 坂本=さかもと 村上=むらかみ 太田=おおた 金子=かねこ 藤井=ふじい 福田=ふくだ 西村=にしむら 三浦=みうら 竹内=たけうち 中川=なかがわ 岡本=おかもと \
    松田=まつだ 原田=はらだ 中野=なかの 小野=おの 田村=たむら 藤原=ふじわら 中山=なかやま 石田=いしだ 小島=こじま 和田=わだ 森田=もりた 内田=うちだ 柴田=しばた \
    酒井=さかい 宮崎=みやざき 横山=よこやま 高木=たかぎ 安藤=あんどう 宮本=みやもと 大野=おおの 小山=こやま 工藤=くどう 今井=いまい 藤本=ふじもと 高田=たかだ 増田=ますだ \
    村田=むらた 上野=うえの 菅原=すがわら 黒田=くろだ 大塚=おおつか 桜井=さくらい 櫻井=さくらい 星野=ほしの 早川=はやかわ 黒崎=くろさき 太郎=たろう 一郎=いちろう \
    次郎=じろう 花子=はなこ 健太=けんた 翔太=しょうた 大輔=だいすけ 拓也=たくや 達也=たつや 直樹=なおき 和也=かずや 美咲=みさき 陽菜=ひな 結衣=ゆい 葵=あおい 蓮=れん \
    優子=ゆうこ 恵子=けいこ 幸子=さちこ 明美=あけみ 由美=ゆみ 真由美=まゆみ 千尋=ちひろ 健一=けんいち 裕子=ゆうこ 京子=きょうこ 桃子=ももこ 美穂=みほ 彩花=あやか \
    愛子=あいこ 日本=にほん 東京=とうきょう 大阪=おおさか 京都=きょうと 今日=きょう 明日=あした 昨日=きのう 大好=だいす 大丈夫=だいじょうぶ 可愛=かわい 上手=じょうず \
    下手=へた 友達=ともだち 一人=ひとり 愛し=あいし お母さん=おかあさん お父さん=おとうさん 私=わたし 僕=ぼく 俺=おれ 君=きみ 何=なに 笑=わら こんにちは=こんにちわ \
    こんばんは=こんばんわ";

fn is_kana(c: char) -> bool {
    matches!(c, '\u{3041}'..='\u{3096}' | '\u{30A1}'..='\u{30FE}')
}

/// The Japanese word that `text` starts with, and how it sounds in hiragana.
fn japanese_word(text: &str) -> Option<(&'static str, &'static str)> {
    JAPANESE_WORDS.split(' ').filter_map(|w| w.split_once('=')).filter(|(written, _)| text.starts_with(written)).max_by_key(|(written, _)| written.len())
}

/// Characters alone are Chinese, unless they start with a Japanese name.
fn is_japanese(piece: &str) -> bool {
    piece.contains(is_kana) || japanese_word(piece).is_some_and(|(written, _)| written.chars().nth(1).is_some())
}

fn japanese(piece: &str) -> String {
    let mut kana = String::new();
    let mut rest = piece;
    let mut before = None;
    while let Some(c) = rest.chars().next() {
        let after_kanji = before.is_some_and(|b| !is_kana(b));
        let separate = |kana: &mut String| {
            if !kana.is_empty() && !kana.ends_with(' ') {
                kana.push(' ');
            }
        };
        if let Some((written, sound)) = japanese_word(rest) {
            separate(&mut kana);
            kana += sound;
            before = written.chars().last();
            rest = &rest[written.len()..];
            continue;
        }
        rest = &rest[c.len_utf8()..];
        let next = rest.chars().next();
        match c {
            // The particle of "私は", "I".
            'は' if after_kanji => kana += "わ ",
            c if is_kana(c) => {
                let katakana = |c: char| c >= '\u{30A1}';
                if before.is_some_and(|b| is_kana(b) && katakana(b) != katakana(c) && b != 'ー' && c != 'ー') {
                    separate(&mut kana);
                }
                kana.push(c);
            }
            // The same as the one before.
            '々' => {
                let last = kana.rsplit(' ').next().unwrap_or_default().to_string();
                kana += &last;
            }
            c => {
                if before.is_some_and(is_kana) {
                    separate(&mut kana);
                }
                kana += kanji(c, after_kanji || next.is_some_and(|n| script(n).is_some() && !is_kana(n)), next);
            }
        }
        before = Some(c);
    }
    kana_sounds(&kana)
}

/// `together`: there are others next to it. `next`: what follows, which may be the ending of its word.
fn kanji(c: char, together: bool, next: Option<char>) -> &'static str {
    let Some(line) = KANJI.lines().find(|l| l.starts_with(c)) else { return "" };
    let (with_others, alone): (Vec<&str>, Vec<&str>) = line.split(' ').skip(1).partition(|s| s.starts_with(|c| c >= '\u{30A1}'));
    // "食べる" is "たべる": what is already written is not repeated. If the verb changes ("行きます", from "いく"), the consonant does not.
    let ending = next.filter(|n| ('\u{3041}'..='\u{3096}').contains(n)).and_then(|next| {
        let first = |c: char| kana_sound(c).chars().next().filter(|c| !is_vowel(*c));
        let same = |k: char| k == next;
        let similar = |k: char| first(k).is_some() && first(k) == first(next);
        let stem = |matches: &dyn Fn(char) -> bool| alone.iter().find_map(|s| s.char_indices().skip(1).find(|(_, k)| matches(*k)).map(|(i, _)| &s[..i]));
        stem(&same).or_else(|| stem(&similar))
    });
    let (with_others, alone) = (with_others.first().copied(), alone.first().copied());
    // "待って", from "まつ".
    let cut = alone.filter(|_| next == Some('っ')).and_then(|s| s.char_indices().last().filter(|(i, _)| *i > 0).map(|(i, _)| &s[..i]));
    ending.or(cut).or(if together { with_others.or(alone) } else { alone.or(with_others) }).unwrap_or_default()
}

fn kana_sound(c: char) -> &'static str {
    // From ぁ to ゖ, in the order of Unicode.
    const KANA: &str = "a a i i u u e e o o ka ga ki gi ku gu ke ge ko go sa za Si Ji su zu se ze so zo ta da Ci Ji - Tu zu te de to do na ni nu ne no \
        ha ba pa hi bi pi fu bu pu he be pe ho bo po ma mi mu me mo ya ya yu yu yo yo ra ri ru re ro wa wa i e o n vu ka ke";
    let c = if ('\u{30A1}'..='\u{30F6}').contains(&c) { u32::from(c) - 0x60 } else { u32::from(c) };
    c.checked_sub(0x3041).and_then(|i| KANA.split_whitespace().nth(i as usize)).filter(|s| *s != "-").unwrap_or_default()
}

fn kana_sounds(kana: &str) -> String {
    let mut output = String::new();
    for c in kana.chars() {
        if c == ' ' {
            output.push(' ');
            continue;
        }
        let sound = kana_sound(c);
        let last = output.chars().last();
        match c {
            'ゃ' | 'ゅ' | 'ょ' | 'ャ' | 'ュ' | 'ョ' if last == Some('i') => {
                output.pop();
                // "しゃ" is "sha", and "きゃ", "kya".
                output += if output.ends_with(['S', 'C', 'J']) { &sound[1..] } else { sound };
            }
            'ぁ' | 'ぃ' | 'ぅ' | 'ぇ' | 'ぉ' | 'ァ' | 'ィ' | 'ゥ' | 'ェ' | 'ォ' if last.is_some_and(is_vowel) => {
                output.pop();
                match output.chars().last() {
                    _ if last == sound.chars().next() => {}
                    // "ウィ" is "wi".
                    before if last == Some('u') && before.is_none_or(|b| is_vowel(b) || b == ' ') => output.push('w'),
                    _ => {}
                }
                output += sound;
            }
            // They only make the "o" longer: "ありがとう".
            'う' | 'ウ' if last == Some('o') => {}
            _ => output += sound,
        }
    }
    output
}

// Chinese.

fn chinese(piece: &str) -> String {
    let syllable = |c: char| PINYIN.lines().filter_map(|l| l.split_once(' ')).find(|(_, all)| all.contains(c)).map(|(s, _)| pinyin_sounds(s));
    piece.chars().filter_map(syllable).collect::<Vec<_>>().join(" ")
}

fn pinyin_sounds(syllable: &str) -> String {
    let start = syllable.find(|c| "aeiouvyw".contains(c)).unwrap_or(syllable.len());
    let (initial, ending) = syllable.split_at(start);
    let sound = match initial {
        "zh" => "V",
        "ch" | "q" => "C",
        "sh" | "x" => "S",
        "j" => "J",
        "z" | "c" => "T",
        other => other,
    };
    let palatal = matches!(initial, "j" | "q" | "x");
    // After those three, and "y", the "u" is the French one, which is closer to "yu".
    let ending = match ending {
        "ian" => "yen",
        "yan" => "yen",
        "ui" => "wei",
        "un" if palatal => "un",
        "yun" => "yun",
        "un" => "wen",
        "uan" if palatal => "wen",
        "yuan" => "yuen",
        "ue" => "we",
        "yue" => "yue",
        "ve" => "yue",
        "v" => "yu",
        "yi" => "i",
        "yin" => "in",
        "ying" => "ing",
        "you" => "you",
        "wu" => "u",
        "iu" => "yu",
        "ao" => "au",
        "yao" => "yau",
        "iao" => "yau",
        "ong" => "ung",
        "iong" => "yung",
        "yong" => "yung",
        "ia" => "ya",
        "iang" => "yang",
        "ie" => "ye",
        "ua" => "wa",
        "uo" => "wo",
        "uai" => "wai",
        "uang" => "wang",
        other => other,
    };
    let ending = if palatal { ending.strip_prefix('y').unwrap_or(ending) } else { ending };
    format!("{sound}{ending}").replace("ng", "G")
}

// Korean.

fn korean(piece: &str) -> String {
    const INITIAL: [&str; 19] = ["g", "k", "n", "d", "t", "r", "m", "b", "p", "s", "s", "", "J", "J", "C", "k", "t", "p", "h"];
    const VOWEL: [&str; 21] = ["a", "e", "ya", "ye", "o", "e", "yo", "ye", "o", "wa", "we", "we", "yo", "u", "wo", "we", "wi", "yu", "u", "i", "i"];
    // How each ending sounds before a consonant, and what of it stays and what goes to the next syllable before a vowel.
    const FINAL: [(&str, &str, &str); 28] = [
        ("", "", ""),
        ("k", "", "g"),
        ("k", "", "k"),
        ("k", "k", "s"),
        ("n", "", "n"),
        ("n", "n", "J"),
        ("n", "", "n"),
        ("t", "", "d"),
        ("l", "", "r"),
        ("k", "l", "g"),
        ("m", "l", "m"),
        ("l", "l", "b"),
        ("l", "l", "s"),
        ("l", "l", "t"),
        ("p", "l", "p"),
        ("l", "", "r"),
        ("m", "", "m"),
        ("p", "", "b"),
        ("p", "p", "s"),
        ("t", "", "s"),
        ("t", "", "s"),
        ("G", "G", ""),
        ("t", "", "J"),
        ("t", "", "C"),
        ("k", "", "k"),
        ("t", "", "t"),
        ("p", "", "p"),
        ("", "", ""),
    ];
    let parts = |c: char| u32::from(c).checked_sub(0xAC00).filter(|n| *n < 11_172).map(|n| ((n / 588) as usize, (n % 588 / 28) as usize, (n % 28) as usize));
    let mut output = String::new();
    let mut letters = piece.chars().peekable();
    while let Some(c) = letters.next() {
        let Some((initial, vowel, ending)) = parts(c) else {
            // "ㅋㅋㅋ" and "ㅎㅎㅎ" are laughs. The rest of the loose letters, like the "ㅠㅠ" that cries, are not read.
            if matches!(c, 'ᄏ' | 'ᄒ') {
                output += "ha";
            }
            continue;
        };
        // A final "l" makes the next "r" an "l".
        output += match initial {
            5 if output.ends_with('l') => "l",
            // "Kim".
            0 if output.is_empty() => "k",
            _ => INITIAL[initial],
        };
        output += VOWEL[vowel];
        let next = letters.peek().and_then(|c| parts(*c)).map(|p| p.0);
        let (closed, stays, goes) = FINAL[ending];
        match next {
            Some(11) => output.extend([stays, goes]),
            // "습니다" is "sumnida".
            Some(2 | 6) => {
                output += match closed {
                    "k" => "G",
                    "t" => "n",
                    "p" => "m",
                    other => other,
                }
            }
            _ => output += closed,
        }
    }
    output
}

// Russian, Ukrainian, Bulgarian, Serbian…

fn cyrillic(piece: &str) -> String {
    let mut output = String::new();
    for c in piece.chars().flat_map(char::to_lowercase) {
        let alone = output.chars().last().is_none_or(is_vowel);
        output += match c {
            'а' | 'ә' => "a",
            'б' => "b",
            'в' => "v",
            'г' | 'ґ' | 'ғ' => "g",
            'д' => "d",
            'е' if alone => "ye",
            'е' | 'э' => "e",
            'ё' if output.ends_with(['S', 'C', 'Z']) => "o",
            'ё' => "yo",
            'є' => "ye",
            'ж' | 'җ' => "Z",
            'з' | 'ѕ' => "z",
            'и' | 'і' | 'ы' => "i",
            'ї' => "yi",
            'й' if output.ends_with('i') => "",
            'й' | 'ј' => "y",
            'к' | 'қ' => "k",
            'л' => "l",
            'љ' => "ly",
            'м' => "m",
            'н' => "n",
            'њ' => "ny",
            'ң' => "G",
            'о' | 'ө' => "o",
            'п' => "p",
            'р' => "r",
            'с' => "s",
            'т' => "t",
            'у' | 'ү' | 'ұ' => "u",
            'ў' => "w",
            'ф' => "f",
            'х' => "X",
            'һ' => "h",
            'ц' => "T",
            'ч' | 'ћ' => "C",
            'ш' | 'щ' => "S",
            'ђ' | 'џ' => "J",
            'ю' => "yu",
            'я' => "ya",
            _ => "",
        };
    }
    output
}

fn greek(piece: &str) -> String {
    const PAIRS: [(&str, &str); 16] = [
        ("ου", "u"),
        ("αι", "e"),
        ("ει", "i"),
        ("οι", "i"),
        ("υι", "i"),
        ("αυ", "av"),
        ("ευ", "ev"),
        ("ηυ", "iv"),
        ("μπ", "b"),
        ("ντ", "d"),
        ("γκ", "g"),
        ("γγ", "Gg"),
        ("γχ", "GX"),
        ("τσ", "T"),
        ("τζ", "J"),
        ("σσ", "s"),
    ];
    // In "Μάιος" the accent on the first one says they are not a pair; so does the diaeresis.
    let plain: String = piece.to_lowercase().replace("άι", "α ι").replace("όι", "ο ι").replace("έι", "ε ι").replace(['ϊ', 'ΐ'], " ι").replace(['ϋ', 'ΰ'], " υ");
    let plain: String = plain.nfd().filter(|c| matches!(c, 'α'..='ω' | ' ')).collect();
    let mut output = String::new();
    let mut rest = plain.as_str();
    while let Some(c) = rest.chars().next() {
        if let Some((pair, sound)) = PAIRS.iter().find(|(p, _)| rest.starts_with(p)) {
            output += sound;
            rest = &rest[pair.len()..];
            continue;
        }
        rest = &rest[c.len_utf8()..];
        output += match c {
            'α' => "a",
            'β' => "v",
            'γ' if rest.starts_with(['ε', 'ι', 'η', 'υ']) => "y",
            'γ' => "g",
            'δ' => "D",
            'ε' => "e",
            'ζ' => "z",
            'η' | 'ι' | 'υ' => "i",
            'θ' => "Q",
            'κ' => "k",
            'λ' => "l",
            'μ' => "m",
            'ν' => "n",
            'ξ' => "ks",
            'ο' | 'ω' => "o",
            'π' => "p",
            'ρ' => "r",
            'σ' | 'ς' => "s",
            'τ' => "t",
            'φ' => "f",
            'χ' => "X",
            'ψ' => "ps",
            _ => "",
        };
    }
    output
}

// Arabic and Persian.

/// Arabic is written without its short vowels, so the most common names and greetings go here. The rest take an "a".
const ARABIC_WORDS: [(&str, &str); 50] = [
    ("محمد", "mohamed"),
    ("احمد", "ahmed"),
    ("محمود", "mahmud"),
    ("علي", "ali"),
    ("على", "ala"),
    ("حسن", "hasan"),
    ("حسين", "husein"),
    ("عمر", "omar"),
    ("عبد", "abd"),
    ("عبدالله", "abdala"),
    ("الله", "ala"),
    ("خالد", "Xalid"),
    ("يوسف", "yusuf"),
    ("مصطفى", "mustafa"),
    ("ابراهيم", "ibrahim"),
    ("كريم", "karim"),
    ("سعيد", "said"),
    ("طارق", "tarik"),
    ("حمزة", "hamza"),
    ("بلال", "bilal"),
    ("ياسين", "yasin"),
    ("امير", "amir"),
    ("عادل", "adel"),
    ("فاطمة", "fatima"),
    ("مريم", "maryam"),
    ("زينب", "zeinab"),
    ("سارة", "sara"),
    ("نور", "nur"),
    ("ليلى", "leila"),
    ("خديجة", "Xadiya"),
    ("عائشة", "aiSa"),
    ("امينة", "amina"),
    ("هدى", "huda"),
    ("سلمى", "salma"),
    ("رضا", "reda"),
    ("سلام", "salam"),
    ("السلام", "asalam"),
    ("عليكم", "aleikum"),
    ("مرحبا", "marhaba"),
    ("شكرا", "Sukran"),
    ("حبيبي", "habibi"),
    ("حبيبتي", "habibti"),
    ("انا", "ana"),
    ("من", "min"),
    ("في", "fi"),
    ("اهلا", "ahlan"),
    ("نعم", "naam"),
    ("رحمن", "rahman"),
    ("ناصر", "naser"),
    ("ام", "um"),
];

fn arabic(piece: &str) -> String {
    let plain: String = piece.chars().filter(|c| *c != 'ـ').map(|c| if matches!(c, 'أ' | 'إ' | 'آ' | 'ٱ') { 'ا' } else { c }).collect();
    let known = |w: &str| ARABIC_WORDS.iter().find(|(a, _)| *a == w).map(|(_, s)| s.to_string());
    if let Some(sound) = known(&plain) {
        return sound;
    }
    // "الـ" is the article.
    if let Some(rest) = plain.strip_prefix("ال").filter(|r| r.chars().count() > 2) {
        return format!("al {}", known(rest).unwrap_or_else(|| arabic_letters(rest)));
    }
    arabic_letters(&plain)
}

fn arabic_letters(text: &str) -> String {
    let letters: Vec<char> = text.chars().collect();
    let long = |c: char| matches!(c, 'ا' | 'و' | 'ي' | 'ی' | 'ى' | 'ة' | '\u{64B}'..='\u{652}');
    let mut output = String::new();
    for (i, &c) in letters.iter().enumerate() {
        let next = letters.get(i + 1).copied();
        let after_vowel = output.chars().last().is_none_or(is_vowel);
        let sound = match c {
            'ا' | 'ى' | 'ة' | '\u{64E}' | '\u{64B}' => "a",
            '\u{650}' | '\u{64D}' => "i",
            '\u{64F}' | '\u{64C}' => "u",
            'ب' => "b",
            'پ' => "p",
            'ت' | 'ط' => "t",
            'ث' => "Q",
            'ج' => "J",
            'چ' => "C",
            'ح' | 'ه' | 'ہ' | 'ھ' => "h",
            'خ' => "X",
            'د' | 'ض' => "d",
            'ذ' => "D",
            'ر' => "r",
            'ز' | 'ظ' => "z",
            'ژ' => "Z",
            'س' | 'ص' => "s",
            'ش' => "S",
            'غ' | 'گ' => "g",
            'ف' => "f",
            'ڤ' => "v",
            'ق' | 'ك' | 'ک' => "k",
            'ل' => "l",
            'م' => "m",
            'ن' | 'ں' => "n",
            // Consonants at the start or between vowels, and long vowels elsewhere.
            'و' if after_vowel && next.is_some() => "w",
            'و' => "u",
            'ي' | 'ی' | 'ئ' | 'ے' if after_vowel && next.is_some() => "y",
            'ي' | 'ی' | 'ئ' | 'ے' => "i",
            'ع' if next.is_some_and(|n| !long(n)) => "a",
            _ => "",
        };
        output += sound;
        let is_consonant = sound.chars().last().is_some_and(|s| !is_vowel(s));
        if is_consonant && next.is_some_and(|n| !long(n) && n != 'ع' && n != 'ء') {
            output.push('a');
        }
    }
    output
}

// Hindi, Marathi and Nepali.

fn devanagari(piece: &str) -> String {
    let letters: Vec<char> = piece.nfd().collect();
    let mut output = String::new();
    for (i, &c) in letters.iter().enumerate() {
        let mut next = letters.get(i + 1).copied();
        // The dot under a letter makes another one.
        let dot = next == Some('\u{93C}');
        if dot {
            next = letters.get(i + 2).copied();
        }
        let consonant = match c {
            'ज' | 'झ' if dot => "z",
            'फ' if dot => "f",
            'ख' if dot => "X",
            'ड' | 'ढ' if dot => "r",
            'क' | 'ख' => "k",
            'ग' | 'घ' => "g",
            'ङ' => "G",
            'च' | 'छ' => "C",
            'ज' | 'झ' => "J",
            'ञ' => "ny",
            'ट' | 'ठ' | 'त' | 'थ' => "t",
            'ड' | 'ढ' | 'द' | 'ध' => "d",
            'ण' | 'न' => "n",
            'प' => "p",
            'फ' => "f",
            'ब' | 'भ' => "b",
            'म' => "m",
            'य' => "y",
            'र' => "r",
            'ल' | 'ळ' => "l",
            'व' => "v",
            'श' | 'ष' => "S",
            'स' => "s",
            'ह' => "h",
            _ => "",
        };
        if !consonant.is_empty() {
            output += consonant;
            // Every consonant carries an "a", unless it has another vowel, is joined to the next one or ends the word.
            let has_its_own = next.is_none_or(|n| matches!(n, '\u{93E}'..='\u{94D}' | '\u{962}'));
            if !has_its_own || letters.len() == 1 {
                output.push('a');
            }
            continue;
        }
        output += match c {
            'अ' | 'आ' | '\u{93E}' => "a",
            'इ' | 'ई' | '\u{93F}' | '\u{940}' => "i",
            'उ' | 'ऊ' | '\u{941}' | '\u{942}' => "u",
            'ऋ' | '\u{943}' => "ri",
            'ए' | 'ऍ' | '\u{947}' | '\u{945}' => "e",
            'ऐ' | '\u{948}' => "ei",
            'ओ' | 'ऑ' | '\u{94B}' | '\u{949}' => "o",
            'औ' | '\u{94C}' => "au",
            '\u{902}' if next.is_some_and(|n| "पफबभम".contains(n)) => "m",
            '\u{901}' | '\u{902}' => "n",
            _ => "",
        };
    }
    output
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::config::Config;
    use crate::notices::blocked_by_sound;
    use crate::text::clean;

    #[test]
    fn each_alphabet() {
        for (written, spanish, english) in [
            ("さくら", "sakura", "sah-koo-rah"),
            ("こんにちは", "konichiua", "koh-nee-chee-wah"),
            ("ありがとう", "arigato", "ah-ree-gah-toh"),
            ("しょうた", "shota", "shoh-tah"),
            ("ウィリアム", "uiriamu", "wee-ree-ah-moo"),
            ("ヴァネッサ", "vanesa", "vah-neh-sah"),
            ("田中太郎", "tanaka taro", "tah-nah-kah tah-roh"),
            ("私はアナです", "uatashiua ana desu", "wah-tah-shee-wah ah-nah deh-soo"),
            ("食べる", "taberu", "tah-beh-roo"),
            ("行きます", "ikimasu", "ee-kee-mah-soo"),
            ("待って", "mate", "mah-teh"),
            ("你好", "ni jau", "nee hau"),
            ("王小明", "uang shau ming", "wahng shau meeng"),
            ("谢谢", "she she", "sheh sheh"),
            ("愛", "ai", "eye"),
            ("안녕하세요", "aniongjaseyo", "ah-nee-ohng-hah-seh-yoh"),
            ("김민지", "kiminyi", "kee-meen-jee"),
            ("감사합니다", "kamsajamnida", "kahm-sah-hahm-nee-dah"),
            ("ㅋㅋㅋ", "jajaja", "hah-hah-hah"),
            ("Привет", "privet", "pree-vet"),
            ("Сергей", "serguei", "sair-gay"),
            ("Дмитрий", "dmitri", "dmee-tree"),
            ("Γιώργος", "yiorgos", "yee-ohr-gohs"),
            ("Ευχαριστώ", "evjaristo", "ev-hah-rees-toh"),
            ("محمد", "mojamed", "moh-hah-med"),
            ("السلام عليكم", "asalam aleikum", "ah-sah-lahm ah-lay-koom"),
            ("नमस्ते", "namaste", "nah-mahs-teh"),
            ("हिन्दी", "jindi", "heen-dee"),
            ("Hola さくら, ¿qué tal?", "Hola sakura, ¿qué tal?", "Hola sah-koo-rah, ¿qué tal?"),
            ("holaさくらana", "hola sakura ana", "hola sah-koo-rah ana"),
        ] {
            let text = clean(written);
            assert_eq!((spell(&text, "es"), spell(&text, "en")), (spanish.into(), english.into()), "{written}");
            assert_eq!(spell(&text, "ja"), text);
        }
    }

    #[test]
    fn whatever_arrives_comes_out_in_our_letters() {
        for c in
            ('\u{370}'..='\u{1FFF}').chain('\u{3000}'..='\u{30FF}').chain(('\u{4E00}'..='\u{9FFF}').step_by(61)).chain(('\u{AC00}'..='\u{D7A3}').step_by(29))
        {
            // Alone, before and after another one: the endings depend on it.
            for text in [format!("{c}"), format!("{c}{c}"), format!("か{c}나{c}а{c}")] {
                let piece = piece(&text);
                for language in ["es", "en"] {
                    let written = spell(piece, language);
                    assert!(written.chars().all(|c| c.is_ascii_lowercase() || " -ü".contains(c)), "{piece}: {written}");
                }
            }
        }
    }

    #[test]
    fn names_do_not_sound_like_swear_words() {
        let mut c = Config::for_language("es");
        c.moderation = ["es", "en"].map(|l| (l.to_string(), "strict".to_string())).into();
        let c = c.normalize();
        let names = "さくら ゆうと はると ほたる しずく まこと しんじ ひとみ ちひろ ナルト サスケ 田中太郎 鈴木 高橋 王伟 李娜 张伟 刘洋 陈静 王芳 李静 王丽 张敏 李强 王磊 张军 \
                     김민지 박지훈 이수진 최유진 정국 지민 태형 석진 Анна Мария Катя Маша Наташа Сергей Дмитрий Владимир Путин Пётр Катерина Женя Настя Саша \
                     Μαρία Γιώργος Ελένη Κώστας محمد أحمد علي فاطمة مريم خالد يوسف नमस्ते राहुल प्रिया अमित पूजा";
        for name in names.split_whitespace() {
            assert!(!blocked_by_sound(&clean(name), &c), "{name}: {} {}", spell(name, "es"), spell(name, "en"));
        }
        for swear in ["пута", "プタ", "фак ю шит"] {
            assert!(blocked_by_sound(swear, &c), "{swear}");
        }
    }
}

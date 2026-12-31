//! How a gift is said depending on how many there are: "una Rosa", "3 Rosas", "veintiuna Rosas", "2 veces un Te
//! Quiero".
//!
//! The table is text inside the executable and is walked when a gift arrives: nothing is loaded into RAM, except 4 KB
//! once a name arrives that is not in its first column. For another language, just add its table in `table` and in
//! `by_name`. What the user writes goes before the table and works in any language.

use crate::config::GiftName;
use std::cmp::Ordering;
use std::sync::LazyLock;

/// "original name (tab) one, with article (tab) many". Without a natural plural (phrases and proper names), the
/// third column is empty. What takes no article is written "el regalo ¡Vamos!".
const ES: &str = include_str!("gifts_es.tsv");

/// Feminine nouns that take "un" in the singular: "un Hada", but "doscientas Hadas".
const FEMININE_WITH_UN: [&str; 13] = ["agua", "águila", "ala", "alma", "ancla", "ánfora", "arca", "aria", "arma", "arpa", "ave", "hacha", "hada"];

pub fn table(language: &str) -> &'static str {
    if language == "es" { ES } else { "" }
}

/// Where each row of the table begins, in the order of its translated name. Walking the whole table for each name it
/// does not have, several times per gift, was a fifth of all the CPU in a huge live.
fn by_name(language: &str) -> &'static [u32] {
    static OF_ES: LazyLock<Box<[u32]>> = LazyLock::new(|| {
        let ends = ES.match_indices('\n').map(|(i, _)| i as u32 + 1);
        let mut rows: Vec<_> = std::iter::once(0).chain(ends).filter(|r| name_in(ES, *r).is_some()).collect();
        // Of two with the same name, the first one of the table stays first.
        rows.sort_by(|a, b| lowercase(name_in(ES, *a).unwrap_or_default()).cmp(lowercase(name_in(ES, *b).unwrap_or_default())));
        rows.into()
    });
    if language == "es" { &OF_ES } else { &[] }
}

/// (one, many) of a row.
fn names(row: &str) -> Option<(&str, &str)> {
    row.split_once('\t')?.1.split_once('\t')
}

/// The same, of the row that begins there.
fn names_in(table: &'static str, start: u32) -> Option<(&'static str, &'static str)> {
    table[start as usize..].lines().next().and_then(names)
}

/// The translated name alone, without its article: "Rosa".
fn name_in(table: &'static str, start: u32) -> Option<&'static str> {
    let (_, name) = names_in(table, start)?.0.split_once(' ')?;
    Some(name.strip_prefix("regalo ").unwrap_or(name))
}

fn lowercase(name: &str) -> impl Iterator<Item = char> {
    name.chars().flat_map(char::to_lowercase)
}

/// TikTok puts curly apostrophes, hard spaces and extra spaces in some names.
fn normalize(name: &str) -> String {
    name.replace('’', "'").split_whitespace().collect::<Vec<_>>().join(" ").to_lowercase()
}

/// (one, many) from what the user wrote or the table.
fn search<'a>(name: &str, language: &str, own: &'a [GiftName]) -> Option<(&'a str, &'a str)> {
    let wanted = normalize(name);
    if let Some(p) = own.iter().find(|p| !p.one.is_empty() && normalize(&p.original) == wanted) {
        return Some((&p.one, &p.many));
    }
    let table = table(language);
    // TikTok sends some names already translated: "Rosa" instead of "Rose", "¡Vamos!" instead of "Come On!".
    let compare = |start: u32| lowercase(name_in(table, start).unwrap_or_default()).cmp(wanted.chars());
    let translated = || {
        let rows = by_name(language);
        let start = *rows.get(rows.partition_point(|r| compare(*r).is_lt()))?;
        names_in(table, start).filter(|_| compare(start).is_eq())
    };
    row(table, &wanted).and_then(names).or_else(translated)
}

/// A gift's row by its original name. The table is in alphabetical order: it is searched by bisection in the
/// text itself.
fn row<'a>(mut table: &'a str, normalized: &str) -> Option<&'a str> {
    while !table.is_empty() {
        let half = table.as_bytes()[..table.len() / 2].iter().rposition(|b| *b == b'\n').map_or(0, |i| i + 1);
        let row = table[half..].lines().next()?;
        let name = row.split('\t').next()?;
        match lowercase(name).cmp(normalized.chars()) {
            Ordering::Equal => return Some(row),
            Ordering::Less => table = table.get(half + row.len() + 1..).unwrap_or_default(),
            Ordering::Greater => table = &table[..half],
        }
    }
    None
}

/// This gift would be said with its original name because nobody has translated it.
pub fn missing(name: &str, language: &str, own: &[GiftName]) -> bool {
    !table(language).is_empty() && search(name, language, own).is_none()
}

/// `filter` can be a gift's full name, in English or translated, or just a part: "Rose" is only the Rose;
/// "coraz", any heart.
pub fn matches(name: &str, filter: &str, language: &str, own: &[GiftName]) -> bool {
    let (current, filter) = (normalize(name), normalize(filter));
    let translated = search(name, language, own);
    match search(&filter, language, own) {
        _ if current == filter => true,
        Some(f) => translated == Some(f),
        None => current.contains(&filter) || translated.is_some_and(|(one, _)| one.to_lowercase().contains(&filter)),
    }
}

/// `filter` is the whole name of the gift, as TikTok sends it or translated.
pub fn is_whole_name(name: &str, filter: &str, language: &str, own: &[GiftName]) -> bool {
    normalize(name) == normalize(filter) || search(filter, language, own).is_some_and(|f| search(name, language, own) == Some(f))
}

/// The name alone, to show it: "Rose" -> "Rosa". `matches` still understands it.
pub fn title(name: &str, language: &str, own: &[GiftName]) -> String {
    let Some((one, _)) = search(name, language, own) else { return name.trim().into() };
    let title = one.split_once(' ').filter(|(article, _)| ["un", "una", "unos", "unas", "el", "la", "los", "las"].contains(article)).map_or(one, |(_, n)| n);
    title.strip_prefix("regalo ").unwrap_or(title).into()
}

/// `voice`: spells out the numbers the voice would read with the wrong gender.
pub fn name_gift(name: &str, count: i64, language: &str, own: &[GiftName], voice: bool) -> String {
    let number = |feminine| if voice { spoken_count(count, feminine, language) } else { count.to_string() };
    let times = |what: &str| if language == "es" { format!("{} veces {what}", number(true)) } else { format!("{count} {what}") };
    match search(name, language, own) {
        Some((one, _)) if count == 1 => one.into(),
        Some((one, "")) => times(one),
        Some((one, many)) => format!("{} {many}", number(is_feminine(one))),
        None if count == 1 => name.into(),
        None if language == "en" => format!("{count} {}", english_plural(name)),
        // Without knowing its plural or gender, "3 veces Rose" is always correct.
        None => times(name),
    }
}

/// "Rose" -> "Roses". The Spanish table knows which ones are phrases or proper names, which stay as they are, just
/// like the ones that are not in it.
fn english_plural(name: &str) -> String {
    const NOT_JUST_A_NOUN: [&str; 17] = ["a", "an", "the", "of", "in", "on", "at", "to", "for", "with", "and", "my", "your", "you", "me", "it", "up"];
    let has_plural = row(ES, &normalize(name)).is_some_and(|row| row.split('\t').nth(2).is_some_and(|many| !many.is_empty()));
    let lower = name.to_lowercase();
    if !has_plural || !lower.ends_with(|c: char| c.is_ascii_lowercase()) || lower.split(' ').any(|w| NOT_JUST_A_NOUN.contains(&w)) {
        return name.into();
    }
    let ends = |endings: &[&str]| endings.iter().any(|e| lower.ends_with(e));
    let without = |n: usize| &name[..name.len() - n];
    if ends(&["fish", "music", "lightning"]) || ends(&["s"]) && !ends(&["ss"]) {
        name.into()
    } else if ends(&["goose"]) {
        without(4).to_string() + "eese"
    } else if ends(&["snowman", "woman", "bread man"]) {
        without(2).to_string() + "en"
    } else if ends(&["leaf", "wolf", "elf"]) {
        without(1).to_string() + "ves"
    } else if ends(&["ss", "sh", "ch", "x", "z", "potato"]) {
        name.to_string() + "es"
    } else if ends(&["y"]) && !ends(&["ay", "ey", "oy", "uy"]) {
        without(1).to_string() + "ies"
    } else {
        name.to_string() + "s"
    }
}

/// "una Rosa" and "unas Alas" yes; "un Hada" too.
fn is_feminine(one: &str) -> bool {
    let mut words = one.split(' ');
    match words.next() {
        Some("una" | "unas" | "la" | "las") => true,
        Some("un" | "el") => words.next().is_some_and(|p| FEMININE_WITH_UN.contains(&p.to_lowercase().as_str())),
        // "su primera Rosa"
        _ => words.next().is_some_and(|p| p.ends_with('a')),
    }
}

/// Voices read figures in the masculine and without shortening them: "veintiuno Rosas", "doscientos Rosas",
/// "uno like". Those cases are returned spelled out; the rest, in figures.
pub fn spoken_count(n: i64, feminine: bool, language: &str) -> String {
    let ends_in_one = n % 10 == 1 && n % 100 != 11;
    let with_hundreds = n % 1000 >= 200 || n / 1000 % 1000 >= 200;
    if language != "es" || !(1..1_000_000).contains(&n) || !(ends_in_one || feminine && with_hundreds) {
        return n.to_string();
    }
    let (thousands, rest) = (n / 1000, n % 1000);
    let mut parts = vec![];
    match thousands {
        0 => {}
        1 => parts.push("mil".to_string()),
        _ => parts.push(up_to_999(thousands, feminine) + " mil"),
    }
    if rest > 0 {
        parts.push(up_to_999(rest, feminine));
    }
    parts.join(" ")
}

fn up_to_999(n: i64, feminine: bool) -> String {
    const UP_TO_29: [&str; 30] = [
        "",
        "un",
        "dos",
        "tres",
        "cuatro",
        "cinco",
        "seis",
        "siete",
        "ocho",
        "nueve",
        "diez",
        "once",
        "doce",
        "trece",
        "catorce",
        "quince",
        "dieciséis",
        "diecisiete",
        "dieciocho",
        "diecinueve",
        "veinte",
        "veintiún",
        "veintidós",
        "veintitrés",
        "veinticuatro",
        "veinticinco",
        "veintiséis",
        "veintisiete",
        "veintiocho",
        "veintinueve",
    ];
    const TENS: [&str; 10] = ["", "", "", "treinta", "cuarenta", "cincuenta", "sesenta", "setenta", "ochenta", "noventa"];
    const HUNDREDS: [&str; 10] = ["", "ciento", "doscient", "trescient", "cuatrocient", "quinient", "seiscient", "setecient", "ochocient", "novecient"];
    let unit = |i: usize| match i {
        1 if feminine => "una",
        21 if feminine => "veintiuna",
        _ => UP_TO_29[i],
    };
    let (hundreds, rest) = ((n / 100) as usize, (n % 100) as usize);
    let mut text = match hundreds {
        0 => String::new(),
        1 if rest == 0 => "cien".into(),
        1 => "ciento".into(),
        c => format!("{}{}", HUNDREDS[c], if feminine { "as" } else { "os" }),
    };
    let smallest = match rest {
        0..30 => unit(rest).to_string(),
        _ if rest % 10 == 0 => TENS[rest / 10].into(),
        _ => format!("{} y {}", TENS[rest / 10], unit(rest % 10)),
    };
    if !text.is_empty() && !smallest.is_empty() {
        text.push(' ');
    }
    text + &smallest
}

#[cfg(test)]
mod tests {
    use super::*;

    fn voice(name: &str, n: i64) -> String {
        name_gift(name, n, "es", &[], true)
    }

    #[test]
    fn title_is_the_name_alone_and_still_matches() {
        let own = [GiftName { original: "Mishka".into(), one: "un Osito".into(), many: String::new() }];
        for (name, language, shown) in
            [("Rose", "es", "Rosa"), ("rosa", "es", "Rosa"), ("Mishka", "es", "Osito"), ("Rose", "en", "Rose"), ("Whatever", "es", "Whatever"), ("", "es", "")]
        {
            assert_eq!(title(name, language, &own), shown);
        }
        // Every gift in the table can be chosen as a team's and keeps being recognised.
        for row in ES.lines() {
            let name = row.split('\t').next().unwrap();
            assert!(matches(name, &title(name, "es", &[]), "es", &[]), "{row}");
        }
        assert!(matches("Mishka", "Osito", "es", &own));
    }

    #[test]
    fn plurals_in_english() {
        let n = |name: &str, count| name_gift(name, count, "en", &[], true);
        for (one, many) in [
            ("Rose", "Roses"),
            ("Galaxy", "Galaxies"),
            ("Finger Heart", "Finger Hearts"),
            ("Kiss", "Kisses"),
            ("Party Bus", "Party Bus"),
            ("Maple Leaf", "Maple Leaves"),
            ("Goldfish", "Goldfish"),
            ("Snowman", "Snowmen"),
            ("Relaxed Goose", "Relaxed Geese"),
            ("Bird of Paradise", "Bird of Paradise"),
            ("GG", "GGs"),
            ("Not In The Table", "Not In The Table"),
        ] {
            assert_eq!((n(one, 1), n(one, 3)), (one.to_string(), format!("3 {many}")));
        }
    }

    #[test]
    fn singular_and_plural() {
        assert_eq!(voice("Rose", 1), "una Rosa");
        assert_eq!(voice("ROSE ", 3), "3 Rosas");
        assert_eq!(voice("Pegasus", 1), "un Pegaso");
        assert_eq!(voice("Pegasus", 2), "2 Pegasos");
        // Phrases and proper names.
        assert_eq!(voice("Here We Go", 2), "2 veces el regalo ¡Ahí Vamos!");
        assert_eq!(voice("Henry", 2), "2 veces a Henry");
        // Names TikTok writes oddly.
        assert_eq!(voice("Lion’s  Mane", 1), voice("lion's mane", 1));
        assert_ne!(voice("Lion’s Mane", 1), "Lion’s Mane");
    }

    #[test]
    fn already_translated_by_tiktok() {
        assert_eq!(voice("Pegaso", 1), "un Pegaso");
        assert_eq!(voice("PEGASO", 3), "3 Pegasos");
        assert_eq!(voice("Águila Filipina", 2), "2 Águilas Filipinas");
        assert_eq!(voice("¡Vamos!", 1), "el regalo ¡Vamos!");
    }

    #[test]
    fn the_number_agrees_with_the_gender() {
        assert_eq!(voice("Rose", 21), "veintiuna Rosas");
        assert_eq!(voice("Rose", 200), "doscientas Rosas");
        assert_eq!(voice("Rose", 1000), "1000 Rosas");
        assert_eq!(voice("Rose", 2500), "dos mil quinientas Rosas");
        assert_eq!(voice("Pegasus", 21), "veintiún Pegasos");
        assert_eq!(voice("Pegasus", 200), "200 Pegasos");
        assert_eq!(voice("Philippine Eagle", 300), "trescientas Águilas Filipinas");
        assert_eq!(voice("My First Rose", 201), "doscientas una Rosas");
        // "veces" is feminine too.
        assert_eq!(voice("Here We Go", 31), "treinta y una veces el regalo ¡Ahí Vamos!");
        // On screen, always figures.
        assert_eq!(name_gift("Rose", 21, "es", &[], false), "21 Rosas");
    }

    #[test]
    fn numbers_that_already_sound_right_stay() {
        for (n, feminine, expected) in [
            (0, true, "0"),
            (1, false, "un"),
            (11, true, "11"),
            (100, true, "100"),
            (101, false, "ciento un"),
            (111, true, "111"),
            (500, false, "500"),
            (1001, true, "mil una"),
            (21_000, true, "21000"),
            (200_100, true, "doscientas mil cien"),
            (999_999, true, "novecientas noventa y nueve mil novecientas noventa y nueve"),
            (1_000_001, true, "1000001"),
            (-1, true, "-1"),
        ] {
            assert_eq!(spoken_count(n, feminine, "es"), expected, "{n}");
        }
        assert_eq!(spoken_count(21, true, "en"), "21");
    }

    #[test]
    fn filter_by_full_or_partial_name() {
        let c = |name, filter| matches(name, filter, "es", &[]);
        assert!(c("Rose", "rose") && c("Rose", "Rosa") && c("Pegasus", "pegaso"));
        assert!(!c("Rose Hand", "Rose") && !c("My First Rose", "rosa"));
        assert!(c("Infinite Heart", "corazón inf") && c("Infinite Heart", "infinite h"));
        assert!(matches("Rose Hand", "rose", "en", &[]));
        let whole = |name, filter| is_whole_name(name, filter, "es", &[]);
        assert!(
            whole("Rose", "rose") && whole("Rose", "Rosa") && whole("Nuevo", "nuevo") && !whole("Infinite Heart", "corazón inf") && !whole("Nuevo", "otro")
        );
    }

    #[test]
    fn untranslated() {
        assert_eq!(voice("Nuevo Regalo X", 1), "Nuevo Regalo X");
        assert_eq!(voice("Nuevo Regalo X", 3), "3 veces Nuevo Regalo X");
        assert_eq!(name_gift("Rose", 3, "en", &[], true), "3 Roses");
        assert!(missing("Nuevo Regalo X", "es", &[]) && !missing("Rose", "es", &[]) && !missing("Rose", "en", &[]));
    }

    #[test]
    fn the_users_names_go_first_in_any_language() {
        let own = |original: &str, one: &str, many: &str| GiftName { original: original.into(), one: one.into(), many: many.into() };
        let own = [own("Rose", "una Rosita", "Rositas"), own("gg", "un Bien Jugado", ""), own("vacío", "", "")];
        let say_it = |name, n, language| name_gift(name, n, language, &own, true);
        assert_eq!(say_it("Rose", 21, "es"), "veintiuna Rositas");
        assert_eq!(say_it("GG", 2, "es"), "2 veces un Bien Jugado");
        assert_eq!(say_it("ROSE", 3, "en"), "3 Rositas");
        assert_eq!(say_it("Vacío", 1, "es"), "Vacío");
        assert_eq!(say_it("Pegasus", 2, "es"), "2 Pegasos");
    }

    /// Each row of the table: [original, one, many].
    fn rows() -> impl Iterator<Item = [&'static str; 3]> {
        ES.lines().map(|l| l.split('\t').collect::<Vec<_>>().try_into().unwrap_or_else(|_| panic!("deben ser 3 columnas: {l}")))
    }

    #[test]
    fn finds_any_row() {
        for l in ES.lines() {
            assert_eq!(row(ES, &normalize(l.split('\t').next().unwrap())), Some(l));
        }
        for absent in ["", "0", "rosee", "zzz", "ñ"] {
            assert_eq!(row(ES, absent), None);
        }
    }

    /// The order by translated name is only to go faster: the result has to be that of walking the whole table.
    #[test]
    fn translated_names_are_found_as_if_walking_the_table() {
        let alone = |one: &'static str| one.split_once(' ').map(|(_, n)| n.strip_prefix("regalo ").unwrap_or(n)).unwrap();
        let walking = |name: &str| rows().find(|[_, one, _]| normalize(alone(one)) == normalize(name)).map(|[_, one, many]| (one, many));
        for [_, one, _] in rows() {
            let name = alone(one).to_uppercase();
            let expected = row(ES, &normalize(&name)).and_then(names).or_else(|| walking(&name));
            assert!(expected.is_some() && search(&name, "es", &[]) == expected, "{one}");
        }
        for absent in ["", "Regalo Raro", "una Rosa", "rosaa", "0", "zzz", "ñ"] {
            assert_eq!((walking(absent), search(absent, "es", &[])), (None, None), "{absent}");
        }
        assert_eq!(search("Rosa", "en", &[]), None);
    }

    /// Rules every row must meet, so nobody breaks the table when extending it.
    #[test]
    fn the_table_is_well_formed() {
        let mut previous = String::new();
        for [original, one, many] in rows() {
            let key = normalize(original);
            assert!(lowercase(original).eq(key.chars()), "{original}");
            assert!(previous < key, "repetido o sin ordenar: {original}");
            previous = key;
            for c in [one, many] {
                assert_eq!(c, c.split_whitespace().collect::<Vec<_>>().join(" "), "espacios de más: {original}");
                assert_eq!(crate::text::clean(c), c, "tiene algo que la voz no lee: {original}");
            }
            let (article, name) = one.split_once(' ').unwrap_or_else(|| panic!("sin artículo: {one}"));
            assert!(["un", "una", "unos", "unas", "el", "la", "a", "al", "su"].contains(&article), "sin artículo: {one}");
            assert!(!name.starts_with(['¡', '¿']), "un ¡Vamos! suena mal; mejor, el regalo ¡Vamos!: {one}");
            assert!(
                !["un ", "una ", "unos ", "unas ", "el ", "la ", "los ", "las "].iter().any(|a| many.starts_with(a)),
                "el plural no lleva artículo: {many}"
            );
            if ["a", "al"].contains(&article) || name.starts_with("regalo ") {
                assert!(many.is_empty(), "un nombre propio o una frase no tienen plural: {one}");
            }
        }
        assert!(rows().count() >= 1093);
    }

    /// So nobody writes "un Campana", "unas Globos", or "Peces" as the plural of "un Pez Globo".
    #[test]
    fn gender_and_plural_of_the_table() {
        const MASCULINE_IN_A: [&str; 14] =
            ["aroma", "bubbawubba", "capibara", "día", "gorila", "holograma", "koala", "libra", "mapa", "panda", "pianista", "sakura", "shiba", "ukulelista"];
        const FEMININE_IN_O: [&str; 3] = ["foto", "mano", "moto"];
        for [_, one, many] in rows() {
            let (article, name) = one.split_once(' ').unwrap();
            if !article.starts_with("un") {
                continue;
            }
            let feminine = is_feminine(one);
            let first = name.split(' ').next().unwrap().to_lowercase();
            let singular = if article.ends_with('s') { first.trim_end_matches('s') } else { &first };
            let exception = if feminine { FEMININE_IN_O.contains(&singular) } else { MASCULINE_IN_A.contains(&singular) };
            assert!(exception || !singular.ends_with(if feminine { 'o' } else { 'a' }), "¿seguro que es {article}?: {one}");
            if article.ends_with('s') {
                assert!(many.is_empty() || many == name, "ya está en plural: {one}");
            } else if !many.is_empty() {
                // The same words, each one equal or in plural: "Pez Globo", "Peces Globo".
                let root = |p: &str| p.chars().take(2).collect::<String>();
                let (singulars, plurals) = (name.split(' '), many.split(' '));
                assert_eq!(singulars.clone().count(), plurals.clone().count(), "{one}: {many}");
                assert!(singulars.zip(plurals).all(|(s, p)| s == p || root(s) == root(p) && p.ends_with(['s', 'n'])), "{one}: {many}");
            }
        }
    }
}

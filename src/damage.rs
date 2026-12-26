//! Only for tests: breaks good messages in many ways, always the same ones, to check that no reader stops with what arrives.

/// Numbers that tend to break sums and sizes: as bytes, as protobuf and as text.
const EXTREMES: [&[u8]; 9] = [
    &[0],
    &[0xff],
    &[0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0x7f],
    &[0x80, 0x80, 0x80, 0x80, 0x80, 0x80, 0x80, 0x80, 0x80, 1],
    b"9223372036854775807",
    b"-9223372036854775808",
    b"1e999",
    "\u{202e}ñ\u{0}😀".as_bytes(),
    b"\"}]{[\\u",
];

/// Calls `read` with each damaged copy. `DAMAGE=100000` asks for more than usual.
pub fn damage(whole: &[u8], mut read: impl FnMut(&[u8])) {
    let times = std::env::var("DAMAGE").ok().and_then(|n| n.parse().ok()).unwrap_or(3000);
    let mut seed: u64 = 0x9e37_79b9_7f4a_7c15;
    let mut below = |n: usize| {
        seed ^= seed << 13;
        seed ^= seed >> 7;
        seed ^= seed << 17;
        (seed % n.max(1) as u64) as usize
    };
    for _ in 0..times {
        let mut copy = whole.to_vec();
        for _ in 0..=below(5) {
            let (from, long) = (below(copy.len()), below(12));
            let to = (from + long).min(copy.len());
            match below(6) {
                0 => copy.truncate(from),
                1 => drop(copy.drain(from..to)),
                2 => copy.extend_from_within(from..to),
                3 => drop(copy.splice(from..to, EXTREMES[below(EXTREMES.len())].iter().copied())),
                4 => drop(copy.splice(from..from, EXTREMES[below(EXTREMES.len())].iter().copied())),
                _ => copy.get_mut(from).into_iter().for_each(|b| *b ^= 1 << below(8)),
            }
        }
        read(&copy);
    }
}

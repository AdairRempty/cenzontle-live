//! The code a phone reads with its camera. Always the same size (version 3, level L: 29 × 29 squares, up to 53 bytes), which
//! is enough for an address on the home network. See ISO/IEC 18004.

const SIZE: usize = 29;
/// Bytes with data, and those that repair what the camera reads badly.
const DATA: usize = 55;
const REPAIR: usize = 15;
/// Level L with mask 0, already with its own repair bits.
const FORMAT: u16 = 0b111011111000100;

/// None if the text does not fit. The dark squares, one row after another.
fn squares(text: &str) -> Option<[[bool; SIZE]; SIZE]> {
    let bytes = with_repair(&packed(text.as_bytes())?);
    let mut dark = [[false; SIZE]; SIZE];
    let mut taken = [[false; SIZE]; SIZE];
    let mut put = |x: usize, y: usize, on: bool| (dark[y][x], taken[y][x]) = (on, true);
    // The three big eyes, with the light edge around them, and the small one.
    for (cx, cy) in [(3, 3), (SIZE as i32 - 4, 3), (3, SIZE as i32 - 4)] {
        for (dx, dy) in (-4..=4).flat_map(|x| (-4..=4).map(move |y| (x, y))) {
            if let (Ok(x), Ok(y)) = (usize::try_from(cx + dx), usize::try_from(cy + dy))
                && x < SIZE
                && y < SIZE
            {
                put(x, y, ![2, 4].contains(&dx.abs().max(dy.abs())));
            }
        }
    }
    for (dx, dy) in (0..5).flat_map(|x| (0..5).map(move |y| (x, y))) {
        put(20 + dx, 20 + dy, dx.abs_diff(2).max(dy.abs_diff(2)) != 1);
    }
    for i in 8..SIZE - 8 {
        put(i, 6, i % 2 == 0);
        put(6, i, i % 2 == 0);
    }
    // Which level and mask it has, twice; and one that is always dark.
    for i in 0..15 {
        let on = FORMAT >> i & 1 == 1;
        let near = [0, 1, 2, 3, 4, 5, 7, 8][i.min(7)];
        if i < 8 {
            put(8, near, on);
            put(SIZE - 1 - i, 8, on);
        } else {
            put([7, 5, 4, 3, 2, 1, 0][i - 8], 8, on);
            put(8, SIZE - 15 + i, on);
        }
    }
    put(8, SIZE - 8, true);
    // The rest goes in columns two wide, from the right, going up and down in turns, and skipping the dotted column.
    let mut bits = bytes.iter().flat_map(|b| (0..8).rev().map(move |i| b >> i & 1 == 1));
    for (turn, right) in (1..SIZE).rev().step_by(2).map(|x| if x <= 6 { x - 1 } else { x }).enumerate() {
        for i in 0..SIZE {
            let y = if turn % 2 == 0 { SIZE - 1 - i } else { i };
            for x in [right, right - 1] {
                if !taken[y][x] {
                    dark[y][x] = bits.next().unwrap_or(false) ^ ((x + y) % 2 == 0);
                }
            }
        }
    }
    Some(dark)
}

/// What the text is, how long, the text and the filling.
fn packed(text: &[u8]) -> Option<Vec<u8>> {
    if text.len() > DATA - 2 {
        return None;
    }
    // Four bits say "bytes" and eight how many: everything after them is out of step by half a byte.
    let halves = [4, text.len() as u8 >> 4, text.len() as u8 & 15].into_iter().chain(text.iter().flat_map(|b| [b >> 4, b & 15])).chain([0]);
    let mut data: Vec<u8> = halves.collect::<Vec<_>>().chunks(2).map(|h| h[0] << 4 | h[1]).collect();
    data.extend([0xEC, 0x11].iter().cycle().take(DATA - data.len()));
    Some(data)
}

/// Reed-Solomon.
fn with_repair(data: &[u8]) -> Vec<u8> {
    let times = |a: u8, b: u8| (0..8).rev().fold(0u8, |r, i| (r << 1) ^ if r >> 7 == 1 { 0x1D } else { 0 } ^ if b >> i & 1 == 1 { a } else { 0 });
    let mut divisor = [0u8; REPAIR];
    divisor[REPAIR - 1] = 1;
    let mut root = 1;
    for _ in 0..REPAIR {
        for i in 0..REPAIR {
            divisor[i] = times(divisor[i], root) ^ divisor.get(i + 1).copied().unwrap_or(0);
        }
        root = times(root, 2);
    }
    let mut rest = [0u8; REPAIR];
    for b in data {
        let factor = b ^ rest[0];
        rest.rotate_left(1);
        rest[REPAIR - 1] = 0;
        rest.iter_mut().zip(divisor).for_each(|(r, d)| *r ^= times(d, factor));
    }
    [data, &rest].concat()
}

/// As the path of an SVG of 29 × 29, without the light edge it needs around it.
pub fn path(text: &str) -> Option<String> {
    let mut path = String::new();
    for (y, row) in squares(text)?.iter().enumerate() {
        let mut x = 0;
        for run in row.chunk_by(|a, b| a == b) {
            if run[0] {
                path += &format!("M{x} {y}h{}v1H{x}z", run.len());
            }
            x += run.len();
        }
    }
    Some(path)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn repairs_like_the_standard_says() {
        // What is left over divides everything exactly: evaluated at each root, it gives zero.
        let all = with_repair(&packed(b"http://192.168.1.5:8766/remote#ABCDEFGH").unwrap());
        assert_eq!(all.len(), DATA + REPAIR);
        let double = |a: u8| (a << 1) ^ if a >> 7 == 1 { 0x1D } else { 0 };
        for power in 0..REPAIR {
            let times_root = |v: u8| (0..power).fold(v, |v, _| double(v));
            assert_eq!(all.iter().fold(0, |v, b| times_root(v) ^ b), 0, "root {power}");
        }
    }

    /// Read once with zxing and with OpenCV: from then on it must not change.
    #[test]
    fn draws_what_cameras_read() {
        let drawn = squares("http://192.168.1.5:8766/remote#ABCDEFGH").unwrap();
        let rows: Vec<String> = drawn.iter().map(|r| r.iter().map(|d| if *d { '#' } else { '.' }).collect()).collect();
        // By lines: on Windows, git ends them in another way.
        assert_eq!(rows, include_str!("../tests/qr.txt").lines().collect::<Vec<_>>());
        assert!(path(&"a".repeat(53)).is_some() && path(&"a".repeat(54)).is_none());
    }
}

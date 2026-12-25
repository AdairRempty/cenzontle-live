//! Minimal protobuf reader and writer. The reader copies nothing: each field is a view over the received
//! message, and those that do not matter are skipped without allocating.

pub enum Wire<'a> {
    Int(u64),
    Bytes(&'a [u8]),
    /// fixed32/fixed64: not used, but we need to know how to skip them.
    Other,
}

impl<'a> Wire<'a> {
    pub fn integer(&self) -> i64 {
        if let Wire::Int(n) = self { *n as i64 } else { 0 }
    }

    pub fn bytes(&self) -> &'a [u8] {
        if let Wire::Bytes(b) = self { b } else { &[] }
    }

    pub fn text(&self) -> String {
        String::from_utf8_lossy(self.bytes()).into_owned()
    }
}

/// Walks the `(number, value)` fields. A truncated or corrupt message ends the iteration.
pub struct Fields<'a>(pub &'a [u8]);

impl<'a> Fields<'a> {
    fn varint(&mut self) -> Option<u64> {
        let mut n = 0u64;
        for i in 0..10 {
            let (&b, rest) = self.0.split_first()?;
            self.0 = rest;
            n |= u64::from(b & 0x7f) << (7 * i);
            if b & 0x80 == 0 {
                return Some(n);
            }
        }
        None
    }

    fn take_all(&mut self, n: usize) -> Option<&'a [u8]> {
        let (a, b) = self.0.split_at_checked(n)?;
        self.0 = b;
        Some(a)
    }
}

impl<'a> Iterator for Fields<'a> {
    type Item = (u32, Wire<'a>);

    fn next(&mut self) -> Option<Self::Item> {
        let key = self.varint()?;
        let value = match key & 7 {
            0 => Wire::Int(self.varint()?),
            1 => self.take_all(8).map(|_| Wire::Other)?,
            2 => {
                let n = usize::try_from(self.varint()?).ok()?;
                Wire::Bytes(self.take_all(n)?)
            }
            5 => self.take_all(4).map(|_| Wire::Other)?,
            _ => return None,
        };
        Some((u32::try_from(key >> 3).ok()?, value))
    }
}

#[derive(Default)]
pub struct Writer(pub Vec<u8>);

impl Writer {
    fn varint(&mut self, mut n: u64) {
        while n >= 0x80 {
            self.0.push(n as u8 | 0x80);
            n >>= 7;
        }
        self.0.push(n as u8);
    }

    pub fn integer(mut self, field: u32, n: u64) -> Self {
        self.varint(u64::from(field) << 3);
        self.varint(n);
        self
    }

    pub fn bytes(mut self, field: u32, b: &[u8]) -> Self {
        self.varint(u64::from(field) << 3 | 2);
        self.varint(b.len() as u64);
        self.0.extend_from_slice(b);
        self
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn round_trip() {
        let data = Writer::default().integer(1, u64::MAX).bytes(20, "ñandú".as_bytes()).0;
        let fields: Vec<_> = Fields(&data).collect();
        assert_eq!(fields.len(), 2);
        assert_eq!((fields[0].0, fields[0].1.integer()), (1, -1));
        assert_eq!((fields[1].0, fields[1].1.text()), (20, "ñandú".to_string()));
    }

    #[test]
    fn truncated_or_corrupt_does_not_fail() {
        let data = Writer::default().integer(1, 300).bytes(2, b"hola").0;
        for n in 0..data.len() {
            assert!(Fields(&data[..n]).count() < 2);
        }
        assert_eq!(Fields(&[0xff; 30]).count(), 0);
        // Huge declared length.
        assert_eq!(Fields(&[0x12, 0xff, 0xff, 0xff, 0xff, 0x7f, 1]).count(), 0);
    }
}

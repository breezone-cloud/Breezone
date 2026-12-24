//! The little of Protocol Buffers the push service of Google needs.

#[derive(Default)]
pub struct Message(pub Vec<u8>);

pub fn varint(mut n: u64) -> Vec<u8> {
    let mut out = vec![];
    loop {
        let b = (n & 0x7f) as u8;
        n >>= 7;
        if n == 0 {
            out.push(b);
            return out;
        }
        out.push(b | 0x80);
    }
}

/// A varint at the start of `data`, and its length; `None` when it is not whole.
pub fn read_varint(data: &[u8]) -> Option<(u64, usize)> {
    let mut n = 0u64;
    for (i, b) in data.iter().take(10).enumerate() {
        n |= u64::from(b & 0x7f) << (7 * i);
        if b & 0x80 == 0 {
            return Some((n, i + 1));
        }
    }
    None
}

impl Message {
    pub fn num(mut self, field: u64, n: u64) -> Self {
        self.0.extend(varint(field << 3));
        self.0.extend(varint(n));
        self
    }

    pub fn fixed(mut self, field: u64, n: u64) -> Self {
        self.0.extend(varint(field << 3 | 1));
        self.0.extend(n.to_le_bytes());
        self
    }

    pub fn bytes(mut self, field: u64, b: impl AsRef<[u8]>) -> Self {
        self.0.extend(varint(field << 3 | 2));
        self.0.extend(varint(b.as_ref().len() as u64));
        self.0.extend(b.as_ref());
        self
    }
}

#[derive(Debug, PartialEq)]
pub enum Field<'a> {
    Num(u64),
    Bytes(&'a [u8]),
}

/// The fields of a message, up to the first that is not whole.
pub fn fields(mut data: &[u8]) -> Vec<(u64, Field<'_>)> {
    let mut out = vec![];
    while let Some((key, n)) = read_varint(data) {
        data = &data[n..];
        let value = match key & 7 {
            0 => read_varint(data).map(|(v, n)| (Field::Num(v), n)),
            1 => data.get(..8).and_then(|b| b.try_into().ok()).map(|b| (Field::Num(u64::from_le_bytes(b)), 8)),
            2 => read_varint(data).and_then(|(len, n)| {
                let end = n.checked_add(usize::try_from(len).ok()?)?;
                Some((Field::Bytes(data.get(n..end)?), end))
            }),
            5 => data.get(..4).and_then(|b| b.try_into().ok()).map(|b| (Field::Num(u64::from(u32::from_le_bytes(b))), 4)),
            _ => None,
        };
        let Some((value, n)) = value else { break };
        out.push((key >> 3, value));
        data = &data[n..];
    }
    out
}

pub fn num(list: &[(u64, Field<'_>)], field: u64) -> Option<u64> {
    list.iter().find_map(|(f, v)| match v {
        Field::Num(n) if *f == field => Some(*n),
        _ => None,
    })
}

pub fn bytes<'a>(list: &[(u64, Field<'a>)], field: u64) -> Option<&'a [u8]> {
    list.iter().find_map(|(f, v)| match v {
        Field::Bytes(b) if *f == field => Some(*b),
        _ => None,
    })
}

pub fn text(list: &[(u64, Field<'_>)], field: u64) -> Option<String> {
    bytes(list, field).map(|b| String::from_utf8_lossy(b).into_owned())
}

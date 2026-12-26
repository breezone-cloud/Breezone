//! The little of protocol buffers a ComfoConnect gateway speaks: varints and length-delimited
//! fields, and its own frames around them.

#[derive(Default, Clone)]
pub struct Msg(pub Vec<u8>);

fn varint(mut v: u64, out: &mut Vec<u8>) {
    while v >= 0x80 {
        out.push((v as u8) | 0x80);
        v >>= 7;
    }
    out.push(v as u8);
}

impl Msg {
    pub fn int(mut self, field: u32, v: u64) -> Self {
        varint(u64::from(field) << 3, &mut self.0);
        varint(v, &mut self.0);
        self
    }

    pub fn bytes(mut self, field: u32, v: &[u8]) -> Self {
        varint((u64::from(field) << 3) | 2, &mut self.0);
        varint(v.len() as u64, &mut self.0);
        self.0.extend_from_slice(v);
        self
    }
}

fn read_varint(buf: &[u8], at: &mut usize) -> Option<u64> {
    let mut v = 0u64;
    for shift in (0..64).step_by(7) {
        let b = *buf.get(*at)?;
        *at += 1;
        v |= u64::from(b & 0x7f) << shift;
        if b < 0x80 {
            return Some(v);
        }
    }
    None
}

/// The fields read of a message.
#[derive(Default, Debug, Clone, PartialEq)]
pub struct Fields(Vec<(u32, u64, Vec<u8>)>);

impl Fields {
    pub fn read(buf: &[u8]) -> Option<Fields> {
        let (mut at, mut out) = (0, vec![]);
        while at < buf.len() {
            let key = read_varint(buf, &mut at)?;
            let field = u32::try_from(key >> 3).ok()?;
            match key & 7 {
                0 => out.push((field, read_varint(buf, &mut at)?, vec![])),
                2 => {
                    let n = usize::try_from(read_varint(buf, &mut at)?).ok()?;
                    let end = at.checked_add(n)?;
                    out.push((field, 0, buf.get(at..end)?.to_vec()));
                    at = end;
                }
                1 => at += 8,
                5 => at += 4,
                _ => return None,
            }
        }
        Some(Fields(out))
    }

    pub fn int(&self, field: u32) -> u64 {
        self.0.iter().find(|(f, ..)| *f == field).map_or(0, |(_, v, _)| *v)
    }

    pub fn bytes(&self, field: u32) -> &[u8] {
        self.0.iter().find(|(f, ..)| *f == field).map_or(&[], |(.., b)| b)
    }
}

pub type Id = [u8; 16];

/// What goes over the connection: a length, who speaks to whom, an operation, its message.
#[derive(Debug, Clone, PartialEq)]
pub struct Frame {
    pub kind: u64,
    pub result: u64,
    pub reference: u64,
    pub body: Fields,
}

/// Operation: type 1, result 2, reference 4.
pub fn frame(from: &Id, to: &Id, kind: u64, reference: u64, body: &Msg) -> Vec<u8> {
    let op = Msg::default().int(1, kind).int(4, reference);
    let mut out = ((34 + op.0.len() + body.0.len()) as u32).to_be_bytes().to_vec();
    out.extend(from);
    out.extend(to);
    out.extend((op.0.len() as u16).to_be_bytes());
    out.extend(&op.0);
    out.extend(&body.0);
    out
}

/// The next whole frame, taken off the stream; `Err` when the stream is lost.
pub fn take(buf: &mut Vec<u8>) -> Result<Option<Frame>, ()> {
    let Some(head) = buf.get(..4) else { return Ok(None) };
    let n = u32::from_be_bytes([head[0], head[1], head[2], head[3]]) as usize;
    if !(34..=1 << 16).contains(&n) {
        return Err(());
    }
    if buf.len() < 4 + n {
        return Ok(None);
    }
    let whole: Vec<u8> = buf.drain(..4 + n).skip(4).collect();
    let cut = 34 + usize::from(u16::from_be_bytes([whole[32], whole[33]]));
    let op = whole.get(34..cut).and_then(Fields::read).ok_or(())?;
    Ok(Some(Frame { kind: op.int(1), result: op.int(2), reference: op.int(4), body: Fields::read(&whole[cut..]).unwrap_or_default() }))
}

//! The frames of Google Cast: a length on 4 bytes (big-endian), then a `CastMessage` of protocol
//! buffers, whose payload is JSON text (`payload_utf8`) for all that is used here.

/// A frame longer than this is a lost stream (the protocol allows 64 KiB).
const MAX: usize = 1 << 20;

#[derive(Debug, Clone, PartialEq)]
pub struct Message {
    pub source: String,
    pub destination: String,
    pub namespace: String,
    pub payload: String,
}

fn varint(mut v: usize, out: &mut Vec<u8>) {
    while v >= 0x80 {
        out.push((v as u8) | 0x80);
        v >>= 7;
    }
    out.push(v as u8);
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

impl Message {
    pub fn framed(&self) -> Vec<u8> {
        // protocol_version = CASTV2_1_0 (0), and payload_type = STRING (0) before the payload.
        let mut body = vec![0x08, 0];
        let mut text = |field: u8, v: &str| {
            body.push(field << 3 | 2);
            varint(v.len(), &mut body);
            body.extend_from_slice(v.as_bytes());
        };
        text(2, &self.source);
        text(3, &self.destination);
        text(4, &self.namespace);
        body.extend([0x28, 0]);
        body.push(6 << 3 | 2);
        varint(self.payload.len(), &mut body);
        body.extend_from_slice(self.payload.as_bytes());
        let mut out = (body.len() as u32).to_be_bytes().to_vec();
        out.extend(body);
        out
    }

    /// `None` when it is not a message (a payload in bytes gives an empty one).
    pub fn parse(buf: &[u8]) -> Option<Message> {
        let mut m = Message { source: String::new(), destination: String::new(), namespace: String::new(), payload: String::new() };
        let mut at = 0;
        while at < buf.len() {
            let key = read_varint(buf, &mut at)?;
            match key & 7 {
                0 => {
                    read_varint(buf, &mut at)?;
                }
                2 => {
                    let n = usize::try_from(read_varint(buf, &mut at)?).ok()?;
                    let v = buf.get(at..at.checked_add(n)?)?;
                    at += n;
                    let slot = match key >> 3 {
                        2 => &mut m.source,
                        3 => &mut m.destination,
                        4 => &mut m.namespace,
                        6 => &mut m.payload,
                        _ => continue,
                    };
                    *slot = std::str::from_utf8(v).ok()?.to_string();
                }
                _ => return None,
            }
        }
        Some(m)
    }
}

/// The next whole message of a stream read in pieces, taken off `buf`. `Err` when the stream is
/// lost.
pub fn take(buf: &mut Vec<u8>) -> Result<Option<Message>, ()> {
    let Some(head) = buf.first_chunk::<4>() else { return Ok(None) };
    let n = u32::from_be_bytes(*head) as usize;
    if n > MAX {
        return Err(());
    }
    if buf.len() < 4 + n {
        return Ok(None);
    }
    let m = Message::parse(&buf[4..4 + n]).ok_or(())?;
    buf.drain(..4 + n);
    Ok(Some(m))
}

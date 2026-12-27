//! What this module needs of CoAP (RFC 7252), and of its answers in several blocks (RFC 7959).

pub const GET: u8 = 1;
pub const POST: u8 = 2;
pub const PUT: u8 = 3;

const URI_PATH: u16 = 11;
const BLOCK2: u16 = 23;

/// Its answer is to be acknowledged.
const CONFIRMABLE: u8 = 0;
const ACKNOWLEDGEMENT: u8 = 2;

#[derive(Debug, Clone, PartialEq)]
pub struct Message {
    pub kind: u8,
    /// `0x45`: 2.05.
    pub code: u8,
    pub id: u16,
    pub token: Vec<u8>,
    pub payload: Vec<u8>,
    /// This part's number, and whether others follow.
    pub block: Option<(u32, bool, u8)>,
}

/// A length or a difference of numbers, with what does not fit in four bits.
fn nibble(v: usize) -> (u8, Vec<u8>) {
    match v {
        0..=12 => (v as u8, vec![]),
        13..=268 => (13, vec![(v - 13) as u8]),
        _ => (14, ((v - 269) as u16).to_be_bytes().to_vec()),
    }
}

/// A request to `path` (`15001/65537`), for its `block`th part.
pub fn request(method: u8, path: &str, block: Option<(u32, u8)>, payload: &[u8], id: u16, token: u16) -> Vec<u8> {
    let mut out = vec![0x42, method];
    out.extend(id.to_be_bytes());
    out.extend(token.to_be_bytes());
    let mut options: Vec<(u16, Vec<u8>)> = path.split('/').map(|p| (URI_PATH, p.as_bytes().to_vec())).collect();
    if let Some((n, size)) = block {
        let v = n << 4 | u32::from(size);
        options.push((BLOCK2, v.to_be_bytes().into_iter().skip_while(|b| *b == 0).collect()));
    }
    let mut last = 0;
    for (number, value) in options {
        let ((delta, more_delta), (len, more_len)) = (nibble((number - last).into()), nibble(value.len()));
        out.push(delta << 4 | len);
        out.extend(more_delta);
        out.extend(more_len);
        out.extend(value);
        last = number;
    }
    if !payload.is_empty() {
        out.push(0xff);
        out.extend(payload);
    }
    out
}

/// Says a message that wants it was received.
pub fn acknowledgement(m: &Message) -> Option<Vec<u8>> {
    let [high, low] = m.id.to_be_bytes();
    (m.kind == CONFIRMABLE).then(|| vec![0x40 | ACKNOWLEDGEMENT << 4, 0, high, low])
}

pub fn parse(data: &[u8]) -> Option<Message> {
    let &[first, code, high, low, ref rest @ ..] = data else { return None };
    let (token, mut rest) = rest.split_at_checked(usize::from(first & 0xf))?;
    let mut m = Message { kind: first >> 4 & 3, code, id: u16::from_be_bytes([high, low]), token: token.to_vec(), payload: vec![], block: None };
    let mut number = 0usize;
    while let Some((&head, after)) = rest.split_first() {
        rest = after;
        if head == 0xff {
            m.payload = rest.to_vec();
            break;
        }
        let mut long = |n: u8| -> Option<usize> {
            match n {
                0..=12 => Some(n.into()),
                13 => {
                    let (&b, after) = rest.split_first()?;
                    rest = after;
                    Some(usize::from(b) + 13)
                }
                14 => {
                    let (b, after) = rest.split_at_checked(2)?;
                    rest = after;
                    Some(usize::from(u16::from_be_bytes([b[0], b[1]])) + 269)
                }
                _ => None,
            }
        };
        number += long(head >> 4)?;
        let len = long(head & 0xf)?;
        let (value, after) = rest.split_at_checked(len)?;
        rest = after;
        if number == usize::from(BLOCK2) && value.len() <= 3 {
            let v = value.iter().fold(0u32, |v, b| v << 8 | u32::from(*b));
            m.block = Some((v >> 4, v & 8 != 0, (v & 7) as u8));
        }
    }
    Some(m)
}

#[cfg(test)]
pub fn answer(to: &[u8], code: u8, block: Option<u32>, payload: &[u8]) -> Vec<u8> {
    let mut out = vec![0x40 | ACKNOWLEDGEMENT << 4 | 2, code, to[2], to[3], to[4], to[5]];
    if let Some(v) = block {
        out.extend([0xd1, (BLOCK2 - 13) as u8, v as u8]);
    }
    if !payload.is_empty() {
        out.push(0xff);
        out.extend(payload);
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_request() {
        let r = request(GET, "15001/65537", Some((1, 6)), b"", 7, 9);
        assert_eq!(r, [&[0x42, 1, 0, 7, 0, 9, 0xb5][..], b"15001", &[0x05], b"65537", &[0xc1, 0x16]].concat());
        let long = "x".repeat(300);
        assert_eq!(parse(&request(PUT, &long, None, b"{}", 1, 2)).unwrap().payload, b"{}");
    }

    #[test]
    fn an_answer() {
        let r = request(GET, "15001", None, b"", 7, 9);
        let m = parse(&answer(&r, 0x45, Some(0x1e), b"[1,2]")).unwrap();
        assert_eq!((m.code, m.token.clone(), m.block, m.payload.as_slice()), (0x45, vec![0, 9], Some((1, true, 6)), &b"[1,2]"[..]));
        assert_eq!(acknowledgement(&m), None);
        assert_eq!(acknowledgement(&Message { kind: CONFIRMABLE, ..m }), Some(vec![0x60, 0, 0, 7]));
        for cut in [&[][..], &[0x42, 1, 0], &[0x48, 1, 0, 7, 1], &[0x40, 1, 0, 7, 0xd5]] {
            assert_eq!(parse(cut), None);
        }
    }
}

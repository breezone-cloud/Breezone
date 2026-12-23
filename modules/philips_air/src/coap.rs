//! The little of CoAP (RFC 7252, 7641, 7959) these appliances and their client exchange over UDP.

pub const GET: u8 = 1;
pub const POST: u8 = 2;
const OBSERVE: u16 = 6;
const PATH: u16 = 11;
const BLOCK2: u16 = 23;
/// A message nobody has to acknowledge.
const NON: u8 = 1;
const CON: u8 = 0;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Message {
    confirm: bool,
    pub id: u16,
    pub code: u8,
    pub token: Vec<u8>,
    /// Number of the piece, more to come, size exponent.
    pub block: Option<(u32, bool, u8)>,
    pub payload: Vec<u8>,
}

fn option(out: &mut Vec<u8>, last: &mut u16, number: u16, value: &[u8]) {
    let split = |n: u16| match n {
        0..=12 => (n as u8, None),
        _ => (13, Some((n - 13) as u8)),
    };
    let (delta, more_delta) = split(number - *last);
    let (length, more_length) = split(value.len() as u16);
    out.push(delta << 4 | length);
    out.extend(more_delta);
    out.extend(more_length);
    out.extend(value);
    *last = number;
}

pub fn request(code: u8, id: u16, token: &[u8], path: &str, observe: bool, block: Option<(u32, u8)>, payload: &[u8]) -> Vec<u8> {
    let mut out = vec![0x40 | NON << 4 | token.len() as u8, code];
    out.extend(id.to_be_bytes());
    out.extend(token);
    let mut last = 0;
    if observe {
        option(&mut out, &mut last, OBSERVE, &[]);
    }
    for part in path.split('/') {
        option(&mut out, &mut last, PATH, part.as_bytes());
    }
    if let Some((number, size)) = block {
        let v = (number << 4 | u32::from(size)).to_be_bytes();
        let from = v.iter().position(|b| *b != 0).unwrap_or(4);
        option(&mut out, &mut last, BLOCK2, &v[from..]);
    }
    if !payload.is_empty() {
        out.push(0xff);
        out.extend(payload);
    }
    out
}

pub fn read(data: &[u8]) -> Option<Message> {
    let (first, code) = (*data.first()?, *data.get(1)?);
    if first >> 6 != 1 {
        return None;
    }
    let id = u16::from_be_bytes([*data.get(2)?, *data.get(3)?]);
    let mut at = 4 + usize::from(first & 0x0f);
    let token = data.get(4..at)?.to_vec();
    let (mut number, mut block) = (0u16, None);
    while let Some(&head) = data.get(at) {
        at += 1;
        if head == 0xff {
            break;
        }
        let mut long = |n: u8| -> Option<u16> {
            Some(match n {
                13 => {
                    at += 1;
                    u16::from(*data.get(at - 1)?) + 13
                }
                14 => {
                    at += 2;
                    u16::from_be_bytes([*data.get(at - 2)?, *data.get(at - 1)?]).checked_add(269)?
                }
                15 => return None,
                _ => u16::from(n),
            })
        };
        number = number.checked_add(long(head >> 4)?)?;
        let length = usize::from(long(head & 0x0f)?);
        let value = data.get(at..at + length)?;
        at += length;
        if number == BLOCK2 && length <= 3 {
            let v = value.iter().fold(0u32, |v, b| v << 8 | u32::from(*b));
            block = Some((v >> 4, v & 8 != 0, (v & 7) as u8));
        }
    }
    Some(Message { confirm: first >> 4 & 3 == CON, id, code, token, block, payload: data.get(at..).unwrap_or_default().to_vec() })
}

impl Message {
    /// What to answer to a message that wants to be acknowledged.
    pub fn received(&self) -> Option<Vec<u8>> {
        self.confirm.then(|| {
            let id = self.id.to_be_bytes();
            vec![0x60, 0, id[0], id[1]]
        })
    }
}

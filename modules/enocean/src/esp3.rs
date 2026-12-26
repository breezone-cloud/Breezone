//! The packets of an EnOcean transceiver on its serial line (« ESP3 »): `55`, the lengths of the
//! data and of the optional part, the type, a CRC of these; the two parts, and their CRC.

pub const RADIO: u8 = 1;
pub const RESPONSE: u8 = 2;
pub const COMMAND: u8 = 5;
pub const READ_BASE: u8 = 8;

/// Rocker switches, handles, detectors without a profile of their own.
pub const RPS: u8 = 0xf6;
/// Contacts.
pub const ONE_BYTE: u8 = 0xd5;
pub const FOUR_BYTES: u8 = 0xa5;
pub const VARIABLE: u8 = 0xd2;
/// A device that asks to be paired, and waits for an answer.
pub const TEACH: u8 = 0xd4;

const MOST: usize = 600;

#[derive(Debug, Clone, PartialEq)]
pub struct Packet {
    pub kind: u8,
    pub data: Vec<u8>,
}

/// What an emitter says.
#[derive(Debug, Clone, PartialEq)]
pub struct Telegram {
    pub rorg: u8,
    pub payload: Vec<u8>,
    pub sender: u32,
    pub status: u8,
}

fn crc(bytes: &[u8]) -> u8 {
    bytes.iter().fold(0, |crc, b| (0..8).fold(crc ^ b, |c: u8, _| if c & 0x80 != 0 { c << 1 ^ 0x07 } else { c << 1 }))
}

pub fn build(kind: u8, data: &[u8], optional: &[u8]) -> Vec<u8> {
    let length = (data.len() as u16).to_be_bytes();
    let header = [length[0], length[1], optional.len() as u8, kind];
    let mut out = vec![0x55];
    out.extend(header);
    out.push(crc(&header));
    out.extend(data);
    out.extend(optional);
    out.push(crc(&out[6..]));
    out
}

pub fn radio(rorg: u8, payload: &[u8], sender: u32, status: u8, to: u32) -> Vec<u8> {
    let mut data = vec![rorg];
    data.extend(payload);
    data.extend(sender.to_be_bytes());
    data.push(status);
    let mut optional = vec![3];
    optional.extend(to.to_be_bytes());
    optional.extend([0xff, 0]);
    build(RADIO, &data, &optional)
}

impl Packet {
    pub fn telegram(&self) -> Option<Telegram> {
        if self.kind != RADIO || self.data.len() < 7 {
            return None;
        }
        let (body, end) = self.data.split_at(self.data.len() - 5);
        Some(Telegram { rorg: body[0], payload: body[1..].to_vec(), sender: u32::from_be_bytes([end[0], end[1], end[2], end[3]]), status: end[4] })
    }
}

#[derive(Default)]
pub struct Reader(Vec<u8>);

impl Reader {
    pub fn feed(&mut self, bytes: &[u8]) -> Vec<Packet> {
        self.0.extend_from_slice(bytes);
        let mut out = vec![];
        loop {
            let start = self.0.iter().position(|b| *b == 0x55).unwrap_or(self.0.len());
            self.0.drain(..start);
            if self.0.len() < 6 {
                return out;
            }
            let (data, optional) = (usize::from(u16::from_be_bytes([self.0[1], self.0[2]])), usize::from(self.0[3]));
            let end = 6 + data + optional;
            if crc(&self.0[1..5]) != self.0[5] || end > MOST {
                // Not a start, a byte that looks like one.
                self.0.drain(..1);
                continue;
            }
            if self.0.len() <= end {
                return out;
            }
            if crc(&self.0[6..end]) == self.0[end] {
                out.push(Packet { kind: self.0[4], data: self.0[6..6 + data].to_vec() });
                self.0.drain(..=end);
            } else {
                self.0.drain(..1);
            }
        }
    }
}

//! The packets of the RFXtrx: `length, type, subtype, number, …`, one after the other.

/// Beyond, the stream was taken in the middle of a packet.
const LENGTHS: std::ops::RangeInclusive<u8> = 4..=0x40;

pub const CONTROL: u8 = 0x00;
pub const MESSAGE: u8 = 0x01;
pub const SENT: u8 = 0x02;
pub const LIGHTING1: u8 = 0x10;
pub const LIGHTING2: u8 = 0x11;
pub const LIGHTING5: u8 = 0x14;
pub const LIGHTING6: u8 = 0x15;
pub const RFY: u8 = 0x1a;
pub const SECURITY: u8 = 0x20;

pub const RESET: u8 = 0;
pub const STATUS: u8 = 2;
pub const START: u8 = 7;

#[derive(Default)]
pub struct Reader(Vec<u8>);

impl Reader {
    pub fn feed(&mut self, data: &[u8]) -> Vec<Vec<u8>> {
        self.0.extend(data);
        let mut out = vec![];
        while let Some(&n) = self.0.first() {
            if !LENGTHS.contains(&n) {
                self.0.clear();
                break;
            }
            let end = usize::from(n) + 1;
            if self.0.len() < end {
                break;
            }
            out.push(self.0.drain(..end).collect());
        }
        out
    }
}

pub fn packet(kind: u8, subtype: u8, number: u8, body: &[u8]) -> Vec<u8> {
    let mut p = vec![body.len() as u8 + 3, kind, subtype, number];
    p.extend(body);
    p
}

pub fn control(number: u8, command: u8) -> Vec<u8> {
    let mut body = [0; 10];
    body[0] = command;
    packet(CONTROL, 0, number, &body)
}

/// A Somfy RTS motor: the RFXtrx keeps the rolling code of this remote of its own.
pub fn rfy(number: u8, id: u32, command: u8) -> Vec<u8> {
    let [_, a, b, c] = id.to_be_bytes();
    packet(RFY, 0, number, &[a, b, c, 1, command, 0, 0, 0, 0])
}

/// A receiver which learns its remote (Chacon DiO, Nexa, KlikAanKlikUit…); level from 0 to 15.
pub fn ac(number: u8, id: u32, command: u8, level: u8) -> Vec<u8> {
    let [a, b, c, d] = id.to_be_bytes();
    packet(LIGHTING2, 0, number, &[a, b, c, d, 1, command, level, 0])
}

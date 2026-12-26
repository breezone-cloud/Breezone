//! The frames of the KLF 200: `0, length, command (2 bytes), payload, xor of all that precedes`,
//! in SLIP (between two `C0`; `C0` is written `DB DC` and `DB` `DB DD`).

const END: u8 = 0xc0;
const ESC: u8 = 0xdb;
/// Far more than the longest frame: a stream without an end is not one of a KLF 200.
const LONGEST: usize = 4096;

pub fn pack(command: u16, payload: &[u8]) -> Vec<u8> {
    let mut raw = vec![0, (payload.len() + 3) as u8];
    raw.extend(command.to_be_bytes());
    raw.extend(payload);
    raw.push(raw.iter().fold(0, |x, b| x ^ b));
    let mut out = vec![END];
    for b in raw {
        match b {
            END => out.extend([ESC, 0xdc]),
            ESC => out.extend([ESC, 0xdd]),
            b => out.push(b),
        }
    }
    out.push(END);
    out
}

fn open(raw: &[u8]) -> Option<(u16, Vec<u8>)> {
    let (sum, rest) = raw.split_last()?;
    let sound = rest.len() >= 4 && rest[0] == 0 && usize::from(rest[1]) == raw.len() - 2 && rest.iter().fold(0, |x, b| x ^ b) == *sum;
    sound.then(|| (u16::from_be_bytes([rest[2], rest[3]]), rest[4..].to_vec()))
}

/// The frames out of the stream, which cuts them anywhere.
#[derive(Default)]
pub struct Reader {
    raw: Vec<u8>,
    escaped: bool,
}

impl Reader {
    pub fn feed(&mut self, data: &[u8]) -> Vec<(u16, Vec<u8>)> {
        let mut out = vec![];
        for &b in data {
            match b {
                END => {
                    out.extend(open(&std::mem::take(&mut self.raw)));
                    self.escaped = false;
                }
                ESC => self.escaped = true,
                b => {
                    self.raw.push(match (std::mem::take(&mut self.escaped), b) {
                        (true, 0xdc) => END,
                        (true, 0xdd) => ESC,
                        (_, b) => b,
                    });
                    if self.raw.len() > LONGEST {
                        self.raw.clear();
                    }
                }
            }
        }
        out
    }
}

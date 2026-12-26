//! KNXnet/IP: `06 10, service, total length, body`, each number high byte first. A tunnel carries
//! the telegrams of the bus (cEMI). The addresses the interface answers to are given as zero, so
//! it answers where the question came from: it also works from a container.

pub const DESCRIBE: u16 = 0x0203;
pub const DESCRIPTION: u16 = 0x0204;
pub const CONNECT: u16 = 0x0205;
pub const CONNECTED: u16 = 0x0206;
pub const ALIVE: u16 = 0x0207;
pub const IS_ALIVE: u16 = 0x0208;
pub const DISCONNECT: u16 = 0x0209;
pub const DISCONNECTED: u16 = 0x020a;
pub const TUNNEL: u16 = 0x0420;
pub const TUNNEL_ACK: u16 = 0x0421;

const HERE: [u8; 8] = [8, 1, 0, 0, 0, 0, 0, 0];
const FROM_BUS: u8 = 0x29;
const TO_BUS: u8 = 0x11;
const ON_BUS: u8 = 0x2e;

pub fn pack(service: u16, body: &[u8]) -> Vec<u8> {
    let mut p = vec![6, 0x10];
    p.extend(service.to_be_bytes());
    p.extend((body.len() as u16 + 6).to_be_bytes());
    p.extend(body);
    p
}

pub fn open(p: &[u8]) -> Option<(u16, &[u8])> {
    let sound = p.len() >= 6 && p[..2] == [6, 0x10] && usize::from(u16::from_be_bytes([p[4], p[5]])) == p.len();
    sound.then(|| (u16::from_be_bytes([p[2], p[3]]), &p[6..]))
}

pub fn describe() -> Vec<u8> {
    pack(DESCRIBE, &HERE)
}

pub fn connect() -> Vec<u8> {
    pack(CONNECT, &[&HERE[..], &HERE[..], &[4, 4, 2, 0]].concat())
}

/// About a connection: is it alive, end it.
pub fn about(service: u16, channel: u8) -> Vec<u8> {
    pack(service, &[&[channel, 0][..], &HERE[..]].concat())
}

pub fn ack(channel: u8, number: u8) -> Vec<u8> {
    pack(TUNNEL_ACK, &[4, channel, number, 0])
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum What {
    Read,
    Response,
    Write,
}

/// A value on the bus: up to 6 bits go with the command, the others follow it.
#[derive(Debug, Clone, PartialEq)]
pub enum Data {
    Small(u8),
    Bytes(Vec<u8>),
}

#[derive(Debug, Clone, PartialEq)]
pub struct Telegram {
    pub to: u16,
    pub what: What,
    pub data: Data,
    /// The echo of one sent from here.
    pub ours: bool,
}

pub fn tunnel(channel: u8, number: u8, to: u16, what: What, data: &Data) -> Vec<u8> {
    let command = match what {
        What::Read => 0,
        What::Response => 0x40,
        What::Write => 0x80,
    };
    let (small, bytes): (u8, &[u8]) = match data {
        Data::Small(v) => (v & 0x3f, &[]),
        Data::Bytes(b) => (0, b),
    };
    let mut p = vec![4, channel, number, 0, TO_BUS, 0, 0xbc, 0xe0, 0, 0];
    p.extend(to.to_be_bytes());
    p.extend([bytes.len() as u8 + 1, 0, command | small]);
    p.extend(bytes);
    pack(TUNNEL, &p)
}

/// The telegram of a cEMI frame, when it is one for a group.
pub fn telegram(p: &[u8]) -> Option<Telegram> {
    let ours = match *p.first()? {
        FROM_BUS => false,
        ON_BUS => true,
        _ => return None,
    };
    let p = p.get(2 + usize::from(*p.get(1)?)..)?;
    let n = usize::from(*p.get(6)?);
    if p[1] & 0x80 == 0 || n == 0 || p.len() < 8 + n {
        return None;
    }
    let what = match (p[7] & 3, p[8] & 0xc0) {
        (0, 0) => What::Read,
        (0, 0x40) => What::Response,
        (0, 0x80) => What::Write,
        _ => return None,
    };
    let data = if n == 1 { Data::Small(p[8] & 0x3f) } else { Data::Bytes(p[9..8 + n].to_vec()) };
    Some(Telegram { to: u16::from_be_bytes([p[4], p[5]]), what, data, ours })
}

/// The name and the serial number of an interface, from its description.
pub fn description(body: &[u8]) -> Option<(String, String)> {
    let d = (body.len() >= 54 && body[1] == 1).then_some(body)?;
    let name = d[24..54].split(|b| *b == 0).next().unwrap_or_default().iter().map(|b| char::from(*b)).collect::<String>().trim().to_string();
    Some((name, d[8..14].iter().map(|b| format!("{b:02x}")).collect()))
}

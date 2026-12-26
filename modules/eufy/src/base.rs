//! A command to a base (or a camera alone), on the local network: UDP, no server between.
//!
//!   f130  → everyone                  « who is there? »
//!   f141  ← {identity}                a base, from a port of its choice; sent back, it opens a session
//!   f142  ← {identity}                open
//!   f1d0  {d1, stream, number, data}  a piece of data, both ways
//!   f1d1  {d1, stream, count, number} it was received
//!   f1e0 / f1e1                       still there? / yes
//!   f1f0                              the end
//!
//! A piece starts with `XZYH`, its command and its length. The first command asks for the key of
//! the others: encrypted with RSA, its private key kept by Eufy's servers.

use crate::crypt;
use breezone_module_sdk::{host, Error, Result};
use std::net::{Ipv4Addr, SocketAddrV4};

const PORT: u16 = 32_108;
const FIND_S: i64 = 6;
const ANSWER_S: i64 = 8;
const GATEWAY: u16 = 1100;
const CONTROL: u8 = 2;
/// The base itself, not one of its cameras.
const CHANNEL: u8 = 255;

pub struct Base<'a> {
    pub serial: &'a str,
    /// Its identity on the network: `SECHUBA-123456-ABCDE`.
    pub did: &'a str,
    pub ip: Option<Ipv4Addr>,
}

struct Session {
    sub: u32,
    to: SocketAddrV4,
    number: u16,
    key: Option<(u8, [u8; 16])>,
}

impl Drop for Session {
    fn drop(&mut self) {
        host::unsubscribe(self.sub);
    }
}

fn message(kind: u8, body: &[u8]) -> Vec<u8> {
    [&[0xf1, kind][..], &(body.len() as u16).to_be_bytes(), body].concat()
}

/// The 20 bytes of an identity.
fn identity(did: &str) -> Option<Vec<u8>> {
    let parts: Vec<&str> = did.split('-').collect();
    let [a, n, b] = parts[..] else { return None };
    let eight = |s: &str| {
        let mut v = s.as_bytes().to_vec();
        v.resize(8, 0);
        v
    };
    Some([eight(a), n.parse::<u32>().ok()?.to_be_bytes().to_vec(), eight(b)].concat())
}

/// The key of the bases that have no other.
fn plain_key(base: &Base<'_>) -> Option<[u8; 16]> {
    let tail = base.serial.get(base.serial.len().checked_sub(7)?..)?;
    let at = base.did.find('-')?;
    format!("{tail}{}", base.did.get(at..at + 9)?).as_bytes().try_into().ok()
}

fn failed(text: &str) -> Error {
    Error::Unreachable(text.into())
}

/// Listens for so many seconds, whether the base talks or not.
struct Wait {
    until: i64,
    /// The seconds without a word still allowed.
    quiet: i64,
}

impl Wait {
    fn new(seconds: i64) -> Wait {
        Wait { until: host::now() + seconds, quiet: seconds }
    }

    /// A datagram, or nothing for a second. `None`: the time is over.
    fn hear(&mut self, sub: u32) -> Option<Option<Vec<u8>>> {
        if self.quiet == 0 || host::now() >= self.until {
            return None;
        }
        let heard = host::receive(sub, 1000).ok();
        self.quiet -= i64::from(heard.is_none());
        Some(heard)
    }
}

impl Session {
    fn open(base: &Base<'_>) -> Result<Session> {
        let id = identity(base.did).ok_or_else(|| failed("the Eufy base does not answer on the local network"))?;
        let mut s = Session { sub: host::udp_open()?, to: SocketAddrV4::new(Ipv4Addr::BROADCAST, PORT), number: 0, key: None };
        let mut targets = vec![Ipv4Addr::BROADCAST];
        // From a container, only what is sent to an address arrives.
        if let Some(ip) = base.ip.filter(Ipv4Addr::is_private) {
            let [a, b, c, _] = ip.octets();
            targets.extend([ip, Ipv4Addr::new(a, b, c, 255)]);
        }
        let mut found = false;
        let call = |s: &Session| targets.iter().try_for_each(|t| host::send_to(s.sub, SocketAddrV4::new(*t, PORT), &message(0x30, &[0, 0])));
        call(&s)?;
        let mut wait = Wait::new(FIND_S);
        while let Some(heard) = wait.hear(s.sub) {
            let Some(data) = heard else {
                if !found {
                    call(&s)?;
                }
                continue;
            };
            let Some((from, m)) = host::from(&data) else { continue };
            // Another base of the house answers as well.
            if !found && m.starts_with(&[0xf1, 0x41]) && m.get(4..24) == Some(&id) {
                (s.to, found) = (from, true);
            }
            if !found || from != s.to {
                continue;
            }
            match m.get(1) {
                Some(0x42) => return Ok(s),
                Some(0x41) => s.send(0x41, &[&id[..], &[0; 3]].concat())?,
                _ => {}
            }
        }
        Err(failed("the Eufy base does not answer on the local network"))
    }

    fn send(&self, kind: u8, body: &[u8]) -> Result<()> {
        host::send_to(self.sub, self.to, &message(kind, body))
    }

    /// Sends a command and waits for what comes back, on the stream it comes on. `None`: received
    /// by the base, that said nothing more.
    fn ask(&mut self, command: u16, content: &[u8], answered: impl Fn(u8, &Piece) -> bool) -> Result<Option<Piece>> {
        let (level, content) = match &self.key {
            Some((level, key)) => (*level, crypt::blocks(key, content)),
            None => (0, content.to_vec()),
        };
        let number = self.number;
        self.number = self.number.wrapping_add(1);
        let mut body = vec![0xd1, 0];
        body.extend(number.to_be_bytes());
        body.extend(b"XZYH");
        body.extend(command.to_le_bytes());
        body.extend((content.len() as u16).to_le_bytes());
        body.extend([0, 0, 1, 0, CHANNEL, level, 0, 0]);
        body.extend(content);
        self.send(0xd0, &body)?;
        let mut wait = Wait::new(ANSWER_S);
        let mut received = false;
        let mut streams: [Vec<u8>; 4] = Default::default();
        let mut next: [Option<u16>; 4] = [None; 4];
        while let Some(heard) = wait.hear(self.sub) {
            let Some(data) = heard else {
                if !received {
                    self.send(0xd0, &body)?;
                } else if command != GATEWAY && wait.quiet <= ANSWER_S / 2 {
                    break;
                }
                continue;
            };
            let Some((_, m)) = host::from(&data).filter(|(from, _)| *from == self.to) else { continue };
            match m.get(..2) {
                Some([0xf1, 0xe0]) => self.send(0xe1, &[])?,
                Some([0xf1, 0xf0]) => return Err(failed("the Eufy base closed the session")),
                Some([0xf1, 0xd1]) if m.get(5) == Some(&0) => received |= m.get(8..).is_some_and(|all| all.as_chunks::<2>().0.contains(&number.to_be_bytes())),
                Some([0xf1, 0xd0]) if m.len() >= 8 => {
                    let (stream, n) = (m[5], u16::from_be_bytes([m[6], m[7]]));
                    self.send(0xd1, &[0xd1, stream, 0, 1, m[6], m[7]])?;
                    let (Some(kept), Some(next)) = (streams.get_mut(usize::from(stream)), next.get_mut(usize::from(stream))) else { continue };
                    // Sent again when our receipt was lost.
                    if next.is_some_and(|x| n != x) {
                        continue;
                    }
                    *next = Some(n.wrapping_add(1));
                    kept.extend(&m[8..]);
                    while let Some(p) = Piece::take(kept) {
                        if p.command == command && answered(stream, &p) {
                            return Ok(Some(p));
                        }
                    }
                }
                _ => {}
            }
        }
        if received {
            Ok(None)
        } else {
            Err(failed("the Eufy base does not answer on the local network"))
        }
    }
}

struct Piece {
    command: u16,
    /// 1: the result of a command.
    kind: u8,
    sealed: bool,
    data: Vec<u8>,
}

impl Piece {
    /// The next whole piece of a stream.
    fn take(stream: &mut Vec<u8>) -> Option<Piece> {
        let at = stream.windows(4).position(|w| w == b"XZYH")?;
        stream.drain(..at);
        let h = stream.get(..16)?;
        let len = u32::from_le_bytes([h[6], h[7], h[8], h[9]]) as usize;
        let (command, kind, sealed) = (u16::from_le_bytes([h[4], h[5]]), h[14], h[13] > 0);
        let data = stream.get(16..16usize.checked_add(len)?)?.to_vec();
        stream.drain(..16 + len);
        Some(Piece { command, kind, sealed, data })
    }
}

/// The key a base gives, opened with the private key Eufy keeps for it.
fn unwrap(pem: &str, sealed: &[u8]) -> Option<[u8; 16]> {
    use base64::Engine;
    use rsa::pkcs1::DecodeRsaPrivateKey;
    use rsa::pkcs8::DecodePrivateKey;
    let text: String = pem.lines().filter(|l| !l.starts_with("-----")).collect();
    let text = text.split("-----").find(|p| p.len() > 100).unwrap_or(&text).to_string();
    let der = base64::engine::general_purpose::STANDARD.decode(text.trim()).ok()?;
    let key = rsa::RsaPrivateKey::from_pkcs8_der(&der).or_else(|_| rsa::RsaPrivateKey::from_pkcs1_der(&der)).ok()?;
    let size = rsa::traits::PublicKeyParts::size(&key);
    key.decrypt(rsa::Pkcs1v15Encrypt, sealed.get(..size)?).ok()?.try_into().ok()
}

/// Sends `content` to a base as the command `command`. `pem` gives the private key of a number.
pub fn command(base: &Base<'_>, command: u16, content: &[u8], pem: impl Fn(u16) -> Result<Option<String>>) -> Result<()> {
    let plain = plain_key(base).ok_or_else(|| failed("the Eufy base does not answer on the local network"))?;
    let mut s = Session::open(base)?;
    let hello = s.ask(GATEWAY, &[], |stream, _| stream == CONTROL)?;
    let given = hello.and_then(|p| {
        let data = if p.sealed { crypt::unblock(&plain, &p.data) } else { p.data };
        Some((u16::from_le_bytes(data.get(..2)?.try_into().ok()?), data.get(4..)?.to_vec()))
    });
    s.key = Some(match given {
        Some((id, sealed)) => pem(id)?.and_then(|p| unwrap(&p, &sealed)).map_or((1, plain), |k| (2, k)),
        None => (1, plain),
    });
    let done = s.ask(command, content, |_, p| p.kind == 1);
    let _ = s.send(0xf0, &[]);
    let Some(p) = done? else { return Ok(()) };
    let data = match &s.key {
        Some((_, key)) if p.sealed => crypt::unblock(key, &p.data),
        _ => p.data,
    };
    match data.get(..4).map(|c| i32::from_le_bytes([c[0], c[1], c[2], c[3]])) {
        None | Some(0) => Ok(()),
        // The account only sees the house: its owner must make it an administrator.
        Some(-125) => Err(Error::Invalid("Eufy: this account may not command the base, make it an administrator of the home in the application".into())),
        Some(code) => Err(Error::Invalid(format!("the Eufy base refuses this change ({code})"))),
    }
}

//! The native API of ESPHome (TCP 6053), as a client speaks it: its protobuf messages by hand, its
//! frames in clear or encrypted (Noise), and the connection the modules keep open through Breezone.
//! Shared by the modules that talk to an ESPHome node (`esphome`, `bluetooth`).
//!
//! * Frames: in clear `0x00, varint(len), varint(type), message`; encrypted (the API key of the
//!   device, Noise_NNpsk0_25519_ChaChaPoly_SHA256, prologue "NoiseAPIInit\0\0")
//!   `0x01, u16(len), cipher(u16(type), u16(len), message)`.

use base64::engine::general_purpose::STANDARD;
use base64::Engine;
use breezone_module_sdk::{host, Error, Result};

pub const PORT: u16 = 6053;
/// How long a question waits for its answer.
const ANSWER_MS: u32 = 8_000;

// ---------------------------------------------------------------------------------------
// Protobuf, by hand: the few messages used
// ---------------------------------------------------------------------------------------

#[derive(Debug, Clone, PartialEq)]
pub enum Field {
    Varint(u64),
    Fixed32(u32),
    Fixed64(u64),
    Bytes(Vec<u8>),
}

pub fn put_varint(out: &mut Vec<u8>, mut v: u64) {
    loop {
        let b = (v & 0x7f) as u8;
        v >>= 7;
        if v == 0 {
            out.push(b);
            return;
        }
        out.push(b | 0x80);
    }
}

fn get_varint(data: &[u8], i: &mut usize) -> Option<u64> {
    let mut v = 0u64;
    for shift in (0..64).step_by(7) {
        let b = *data.get(*i)?;
        *i += 1;
        v |= u64::from(b & 0x7f) << shift;
        if b & 0x80 == 0 {
            return Some(v);
        }
    }
    None
}

/// A message being written.
#[derive(Default)]
pub struct Msg(pub Vec<u8>);

impl Msg {
    pub fn varint(mut self, field: u32, v: u64) -> Self {
        put_varint(&mut self.0, u64::from(field) << 3);
        put_varint(&mut self.0, v);
        self
    }
    pub fn bool(self, field: u32, v: bool) -> Self {
        self.varint(field, u64::from(v))
    }
    pub fn fixed32(mut self, field: u32, v: u32) -> Self {
        put_varint(&mut self.0, (u64::from(field) << 3) | 5);
        self.0.extend_from_slice(&v.to_le_bytes());
        self
    }
    pub fn float(self, field: u32, v: f32) -> Self {
        self.fixed32(field, v.to_bits())
    }
    pub fn string(self, field: u32, v: &str) -> Self {
        self.bytes(field, v.as_bytes())
    }
    pub fn bytes(mut self, field: u32, v: &[u8]) -> Self {
        put_varint(&mut self.0, (u64::from(field) << 3) | 2);
        put_varint(&mut self.0, v.len() as u64);
        self.0.extend_from_slice(v);
        self
    }
}

/// The fields of a message (a repeated one appears several times).
pub fn decode(data: &[u8]) -> Vec<(u32, Field)> {
    let mut out = vec![];
    let mut i = 0;
    while i < data.len() {
        let Some(tag) = get_varint(data, &mut i) else { break };
        let (field, wire) = ((tag >> 3) as u32, tag & 7);
        let value = match wire {
            0 => match get_varint(data, &mut i) {
                Some(v) => Field::Varint(v),
                None => break,
            },
            1 => {
                let Some(b) = data.get(i..i + 8) else { break };
                i += 8;
                Field::Fixed64(u64::from_le_bytes(b.try_into().unwrap_or_default()))
            }
            2 => {
                let Some(len) = get_varint(data, &mut i) else { break };
                let Some(b) = i.checked_add(len as usize).and_then(|end| data.get(i..end)) else { break };
                i += len as usize;
                Field::Bytes(b.to_vec())
            }
            5 => {
                let Some(b) = data.get(i..i + 4) else { break };
                i += 4;
                Field::Fixed32(u32::from_le_bytes(b.try_into().unwrap_or_default()))
            }
            _ => break,
        };
        out.push((field, value));
    }
    out
}

/// Reading the fields of a decoded message.
pub struct Fields(pub Vec<(u32, Field)>);

impl Fields {
    fn get(&self, n: u32) -> Option<&Field> {
        self.0.iter().find(|(f, _)| *f == n).map(|(_, v)| v)
    }
    pub fn string(&self, n: u32) -> String {
        match self.get(n) {
            Some(Field::Bytes(b)) => String::from_utf8_lossy(b).into_owned(),
            _ => String::new(),
        }
    }
    pub fn uint(&self, n: u32) -> u64 {
        match self.get(n) {
            Some(Field::Varint(v)) => *v,
            _ => 0,
        }
    }
    pub fn bool(&self, n: u32) -> bool {
        self.uint(n) != 0
    }
    pub fn fixed32(&self, n: u32) -> u32 {
        match self.get(n) {
            Some(Field::Fixed32(v)) => *v,
            _ => 0,
        }
    }
    pub fn float(&self, n: u32) -> Option<f32> {
        match self.get(n) {
            Some(Field::Fixed32(v)) => Some(f32::from_bits(*v)),
            _ => None,
        }
    }
    /// A repeated varint, packed or not.
    pub fn uints(&self, n: u32) -> Vec<u64> {
        let mut out = vec![];
        for (f, v) in &self.0 {
            if *f != n {
                continue;
            }
            match v {
                Field::Varint(x) => out.push(*x),
                Field::Bytes(b) => {
                    let mut i = 0;
                    while i < b.len() {
                        match get_varint(b, &mut i) {
                            Some(x) => out.push(x),
                            None => break,
                        }
                    }
                }
                _ => {}
            }
        }
        out
    }
}

// ---------------------------------------------------------------------------------------
// Frames: in clear, or Noise
// ---------------------------------------------------------------------------------------

const NOISE_PROLOGUE: &[u8] = b"NoiseAPIInit\x00\x00";
const NOISE_PATTERN: &str = "Noise_NNpsk0_25519_ChaChaPoly_SHA256";

pub fn io(e: impl std::fmt::Display) -> Error {
    Error::Unreachable(format!("ESPHome: {e}"))
}

/// Longest frame accepted (the pictures of a camera are the longest ones).
const MAX_FRAME: usize = 1 << 20;

/// A whole frame at the start of `buf`, taken out of it: its payload (the bytes after the header).
/// In clear: (type, message); encrypted: the cipher. `None`: not all of it is there yet.
pub fn take_frame(buf: &mut Vec<u8>) -> Result<Option<Frame>> {
    let Some(&first) = buf.first() else { return Ok(None) };
    match first {
        0x00 => {
            let mut i = 1;
            let Some(len) = get_varint(buf, &mut i) else { return Ok(None) };
            let Some(kind) = get_varint(buf, &mut i) else { return Ok(None) };
            let Some(end) = i.checked_add(len as usize).filter(|e| *e <= MAX_FRAME) else { return Err(io("frame too long")) };
            if buf.len() < end {
                return Ok(None);
            }
            let msg = buf[i..end].to_vec();
            buf.drain(..end);
            Ok(Some(Frame::Plain(kind as u16, msg)))
        }
        0x01 => {
            if buf.len() < 3 {
                return Ok(None);
            }
            let end = 3 + usize::from(u16::from_be_bytes([buf[1], buf[2]]));
            if buf.len() < end {
                return Ok(None);
            }
            let payload = buf[3..end].to_vec();
            buf.drain(..end);
            Ok(Some(Frame::Noise(payload)))
        }
        _ => Err(io("not the native API")),
    }
}

#[derive(Debug, PartialEq)]
pub enum Frame {
    Plain(u16, Vec<u8>),
    Noise(Vec<u8>),
}

/// The connection to the node: its subscription, what came and is not read yet, its encryption.
pub struct Link {
    pub subscription: u32,
    pub buf: Vec<u8>,
    noise: Option<snow::TransportState>,
    pub last_heard: i64,
    pub last_ping: i64,
}

impl Link {
    /// Opens the connection to a node (`host`, or `host:port`); nothing is said yet.
    pub fn open_to(address: &str) -> Result<Self> {
        let url = if address.contains(':') { format!("tcp://{address}") } else { format!("tcp://{address}:{PORT}") };
        let now = host::now();
        Ok(Self { subscription: host::subscribe(&url)?, buf: vec![], noise: None, last_heard: now, last_ping: now })
    }

    /// The client's hello: Breezone, and the version of the API it speaks.
    pub fn hello(&mut self) -> Result<()> {
        self.send(1, &Msg::default().string(1, "Breezone").varint(2, 1).varint(3, 10).0)
    }

    pub fn send(&mut self, kind: u16, msg: &[u8]) -> Result<()> {
        let frame = match &mut self.noise {
            None => {
                let mut f = vec![0x00];
                put_varint(&mut f, msg.len() as u64);
                put_varint(&mut f, u64::from(kind));
                f.extend_from_slice(msg);
                f
            }
            Some(t) => {
                let mut plain = Vec::with_capacity(msg.len() + 4);
                plain.extend_from_slice(&kind.to_be_bytes());
                plain.extend_from_slice(&(msg.len() as u16).to_be_bytes());
                plain.extend_from_slice(msg);
                let mut cipher = vec![0u8; plain.len() + 16];
                let n = t.write_message(&plain, &mut cipher).map_err(io)?;
                let mut f = vec![0x01, (n >> 8) as u8, n as u8];
                f.extend_from_slice(&cipher[..n]);
                f
            }
        };
        host::send(self.subscription, &frame)
    }

    /// A message from a frame (decrypted when the link is encrypted).
    pub fn open(&mut self, frame: Frame) -> Result<(u16, Vec<u8>)> {
        match (frame, &mut self.noise) {
            (Frame::Plain(kind, msg), None) => Ok((kind, msg)),
            (Frame::Noise(cipher), Some(t)) => {
                let mut plain = vec![0u8; cipher.len()];
                let n = t.read_message(&cipher, &mut plain).map_err(io)?;
                if n < 4 {
                    return Err(io("short frame"));
                }
                let kind = u16::from_be_bytes([plain[0], plain[1]]);
                let len = usize::from(u16::from_be_bytes([plain[2], plain[3]]));
                Ok((kind, plain[4..(4 + len).min(n)].to_vec()))
            }
            (Frame::Noise(_), None) => Err(Error::Invalid("ESPHome : l'appareil demande le chiffrement : donnez sa clé d'API".into())),
            (Frame::Plain(..), Some(_)) => Err(Error::Invalid("ESPHome : l'appareil n'est pas chiffré : retirez la clé".into())),
        }
    }

    /// The next frame, waited for during the call.
    pub fn next_frame(&mut self) -> Result<Frame> {
        loop {
            if let Some(f) = take_frame(&mut self.buf)? {
                self.last_heard = host::now();
                return Ok(f);
            }
            let more = host::receive(self.subscription, ANSWER_MS).map_err(|_| io("no answer"))?;
            self.buf.extend_from_slice(&more);
        }
    }

    /// The next message, waited for during the call (a ping of the node answered on the way).
    pub fn next_message(&mut self) -> Result<(u16, Vec<u8>)> {
        loop {
            let frame = self.next_frame()?;
            let (kind, msg) = self.open(frame)?;
            if kind == 7 {
                self.send(8, &[])?;
                continue;
            }
            return Ok((kind, msg));
        }
    }
}

/// The Noise handshake, with the API key (base64, 32 bytes).
pub fn handshake(link: &mut Link, key: &str) -> Result<()> {
    let psk: [u8; 32] = STANDARD
        .decode(key.trim())
        .ok()
        .and_then(|k| k.try_into().ok())
        .ok_or_else(|| Error::Invalid("ESPHome : la clé de chiffrement n'est pas valable (32 octets en base64)".into()))?;
    let params: snow::params::NoiseParams = NOISE_PATTERN.parse().map_err(io)?;
    let mut hs = snow::Builder::new(params).prologue(NOISE_PROLOGUE).map_err(io)?.psk(0, &psk).map_err(io)?.build_initiator().map_err(io)?;
    let mut msg = vec![0u8; 128];
    let n = hs.write_message(&[], &mut msg).map_err(io)?;
    let mut hello = vec![0x01, 0x00, 0x00];
    let len = (n + 1) as u16;
    hello.extend_from_slice(&[0x01, (len >> 8) as u8, len as u8, 0x00]);
    hello.extend_from_slice(&msg[..n]);
    host::send(link.subscription, &hello)?;
    // The server's hello: the protocol it chose, its name and MAC; then its answer.
    let Frame::Noise(server_hello) = link.next_frame()? else { return Err(Error::Invalid("ESPHome : l'appareil n'est pas chiffré : retirez la clé".into())) };
    if server_hello.first() != Some(&0x01) {
        return Err(io("unknown protocol"));
    }
    let Frame::Noise(answer) = link.next_frame()? else { return Err(io("handshake")) };
    if answer.first() != Some(&0x00) {
        let why = String::from_utf8_lossy(answer.get(1..).unwrap_or_default()).into_owned();
        return Err(if why.contains("MAC failure") { Error::Invalid("ESPHome : la clé de chiffrement est refusée".into()) } else { io(format!("handshake: {why}")) });
    }
    let mut out = vec![0u8; 128];
    hs.read_message(&answer[1..], &mut out).map_err(|_| Error::Invalid("ESPHome : la clé de chiffrement est refusée".into()))?;
    link.noise = Some(hs.into_transport_mode().map_err(io)?);
    Ok(())
}

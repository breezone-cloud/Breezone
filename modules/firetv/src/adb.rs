//! What is needed of ADB, Android's debugging protocol: its messages, the proof of a key, and the
//! output of one shell command at a time.

use base64::Engine as _;
use rsa::pkcs8::DecodePrivateKey;
use rsa::traits::PublicKeyParts;
use rsa::{BigUint, Pkcs1v15Sign, RsaPrivateKey};

pub const CNXN: u32 = 0x4e58_4e43;
pub const AUTH: u32 = 0x4854_5541;
pub const OPEN: u32 = 0x4e45_504f;
pub const OKAY: u32 = 0x5941_4b4f;
pub const CLSE: u32 = 0x4553_4c43;
pub const WRTE: u32 = 0x4554_5257;

/// `arg0` of AUTH: what its data is.
pub const TOKEN: u32 = 1;
pub const SIGNATURE: u32 = 2;
pub const PUBLIC_KEY: u32 = 3;

/// The first version of the protocol: each message carries the sum of its data.
const VERSION: u32 = 0x0100_0000;
const MAX_DATA: u32 = 4096;
const HEADER: usize = 24;
/// Longer, the stream is not ADB's.
const TOO_LONG: usize = 1 << 20;
/// An ADB key is 2048 bits: 64 words of 32.
const WORDS: usize = 64;

#[derive(Debug, Clone, PartialEq)]
pub struct Message {
    pub command: u32,
    pub arg0: u32,
    pub arg1: u32,
    pub data: Vec<u8>,
}

pub fn message(command: u32, arg0: u32, arg1: u32, data: &[u8]) -> Vec<u8> {
    let sum = data.iter().fold(0u32, |s, b| s.wrapping_add(u32::from(*b)));
    let mut out = Vec::with_capacity(HEADER + data.len());
    for word in [command, arg0, arg1, data.len() as u32, sum, !command] {
        out.extend(word.to_le_bytes());
    }
    out.extend_from_slice(data);
    out
}

pub fn hello() -> Vec<u8> {
    message(CNXN, VERSION, MAX_DATA, b"host::\0")
}

/// Takes the first whole message out of `buf`; `Err` when it is not ADB.
pub fn take(buf: &mut Vec<u8>) -> Result<Option<Message>, ()> {
    if buf.len() < HEADER {
        return Ok(None);
    }
    let word = |i: usize| u32::from_le_bytes([buf[4 * i], buf[4 * i + 1], buf[4 * i + 2], buf[4 * i + 3]]);
    let (command, arg0, arg1, length) = (word(0), word(1), word(2), word(3) as usize);
    if word(5) != !command || length > TOO_LONG {
        return Err(());
    }
    if buf.len() < HEADER + length {
        return Ok(None);
    }
    let data = buf[HEADER..HEADER + length].to_vec();
    buf.drain(..HEADER + length);
    Ok(Some(Message { command, arg0, arg1, data }))
}

pub fn key(pem: &str) -> Option<RsaPrivateKey> {
    RsaPrivateKey::from_pkcs8_pem(pem).ok().filter(|k| k.size() == WORDS * 4)
}

/// The token signed: it stands for a SHA-1 digest.
pub fn sign(key: &RsaPrivateKey, token: &[u8]) -> Option<Vec<u8>> {
    const SHA1: [u8; 15] = [0x30, 0x21, 0x30, 0x09, 0x06, 0x05, 0x2b, 0x0e, 0x03, 0x02, 0x1a, 0x05, 0x00, 0x04, 0x14];
    key.sign(Pkcs1v15Sign { hash_len: Some(20), prefix: SHA1.into() }, token).ok()
}

/// The public key as Android keeps it: the number of words, -1/n mod 2^32, n, 2^4096 mod n (least
/// significant word first) and the exponent, in base64, then a name.
pub fn public_key(key: &RsaPrivateKey, name: &str) -> Vec<u8> {
    let n = key.n();
    let padded = |v: &BigUint| {
        let mut b = v.to_bytes_le();
        b.resize(WORDS * 4, 0);
        b
    };
    let modulus = padded(n);
    let low = u32::from_le_bytes([modulus[0], modulus[1], modulus[2], modulus[3]]);
    // Newton's iteration: each turn doubles the bits of the inverse that are right (3 to begin).
    let inverse = (0..4).fold(low, |x, _| x.wrapping_mul(2u32.wrapping_sub(low.wrapping_mul(x))));
    let rr = (BigUint::from(1u8) << (WORDS * 64)) % n;
    let exponent = key.e().to_bytes_le().iter().rev().fold(0u32, |e, b| e << 8 | u32::from(*b));
    let mut raw = (WORDS as u32).to_le_bytes().to_vec();
    raw.extend(inverse.wrapping_neg().to_le_bytes());
    raw.extend(modulus);
    raw.extend(padded(&rr));
    raw.extend(exponent.to_le_bytes());
    format!("{} {name}\0", base64::engine::general_purpose::STANDARD.encode(raw)).into_bytes()
}

/// What the screen shows, from the output of [`STATE`].
#[derive(Debug, Default, Clone, PartialEq)]
pub struct Screen {
    pub on: bool,
    pub package: Option<String>,
    pub playing: Option<bool>,
}

pub const STATE: &str = "dumpsys power | grep -E 'mWakefulness=|Display Power: state='; dumpsys window | grep -E 'mCurrentFocus=|mFocusedApp='; dumpsys media_session | grep -E 'package=|state=PlaybackState'";

/// The package in `…{41a u0 com.example.app/com.example.Main}`.
fn package(line: &str) -> Option<String> {
    let before = &line[..line.find('/')?];
    let p = before.rsplit([' ', '{', '=']).next()?;
    (p.contains('.') && p.chars().all(|c| c.is_ascii_alphanumeric() || matches!(c, '.' | '_'))).then(|| p.to_string())
}

/// `state=PlaybackState {state=3, …` or, since Android 12, `{state=PLAYING(3), …`: 3 is playing.
fn playing(line: &str) -> Option<bool> {
    let state = line.split_once("PlaybackState")?.1.split_once("state=")?.1.split(',').next()?;
    let digits: String = state.chars().filter(char::is_ascii_digit).collect();
    Some(digits.parse::<u32>().ok()? == 3)
}

/// `None` when the output tells nothing of the power: a command that failed.
pub fn screen(output: &str) -> Option<Screen> {
    let (mut display, mut awake, mut focus, mut focused_app) = (None, None, None, None);
    let mut sessions: Vec<(String, bool)> = vec![];
    let mut of = None;
    for line in output.lines().map(str::trim) {
        if let Some(state) = line.strip_prefix("Display Power: state=") {
            display = Some(state.starts_with("ON"));
        } else if let Some(state) = line.strip_prefix("mWakefulness=") {
            awake = Some(state == "Awake");
        } else if line.starts_with("mCurrentFocus=") {
            focus = focus.or_else(|| package(line));
        } else if line.starts_with("mFocusedApp=") {
            focused_app = focused_app.or_else(|| package(line));
        } else if let Some(p) = line.strip_prefix("package=") {
            of = Some(p.to_string());
        } else if let (Some(p), Some(plays)) = (&of, playing(line)) {
            sessions.push((p.clone(), plays));
        }
    }
    let on = display.or(awake)?;
    if !on {
        return Some(Screen::default());
    }
    let package = focus.or(focused_app);
    let playing = package.as_ref().and_then(|p| {
        let mut own = sessions.iter().filter(|(of, _)| of == p).map(|(_, plays)| *plays).peekable();
        own.peek()?;
        Some(own.any(|plays| plays))
    });
    Some(Screen { on, package, playing })
}

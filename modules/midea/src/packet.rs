//! What travels between Breezone and the Wi-Fi module of a unit. A frame of the unit is carried
//! encrypted in a packet (`5a5a`); the recent modules (« V3 ») wrap that packet in another one
//! (`8370`), encrypted with a key agreed on by a handshake.

use aes::{Aes128, Aes256};
use breezone_module_sdk::{Error, Result};
use cbc::cipher::block_padding::NoPadding;
use cbc::cipher::{BlockModeDecrypt, BlockModeEncrypt, KeyIvInit};
use md5::Md5;
use sha2::{Digest, Sha256};

/// The key of every module, known by all: it only hides the frames.
const SIGN_KEY: &[u8] = b"xhdiwjnchekd4d512chdjx5d8e4c394D2D7S";
const BLOCK: usize = 16;
const HEAD: usize = 40;
const HANDSHAKE_REQUEST: u8 = 0;
const HANDSHAKE_RESPONSE: u8 = 1;
const ENCRYPTED_RESPONSE: u8 = 3;
const ENCRYPTED_REQUEST: u8 = 6;

/// What a search asks (UDP 6445): the `discovery.udp` of the manifest.
pub const HELLO: &str = "5a5a01114800920000000000000000000000000000000000000000000000000000000000000000007f75bd6b3e4f8b762e849c6e578d6590036e9d4342a50f1f569eb8ec918e92e5";

fn bad(what: &str) -> Error {
    Error::Invalid(format!("Midea: {what}"))
}

fn sign(data: &[u8]) -> [u8; 16] {
    let mut h = Md5::new();
    h.update(data);
    h.update(SIGN_KEY);
    h.finalize().into()
}

/// AES-128 in ECB, one block after the other: CBC with nothing to chain.
fn ecb(data: &[u8], decrypt: bool) -> Option<Vec<u8>> {
    let key: [u8; 16] = Md5::digest(SIGN_KEY).into();
    let mut out = Vec::with_capacity(data.len() + BLOCK);
    if decrypt {
        for block in data.chunks(BLOCK) {
            let mut b = block.to_vec();
            out.extend_from_slice(cbc::Decryptor::<Aes128>::new_from_slices(&key, &[0; BLOCK]).ok()?.decrypt_padded::<NoPadding>(&mut b).ok()?);
        }
        let pad = usize::from(*out.last()?);
        if pad == 0 || pad > BLOCK || !out.iter().rev().take(pad).all(|b| usize::from(*b) == pad) {
            return None;
        }
        out.truncate(out.len() - pad);
    } else {
        let pad = BLOCK - data.len() % BLOCK;
        let mut padded = data.to_vec();
        padded.resize(data.len() + pad, u8::try_from(pad).ok()?);
        for block in padded.chunks(BLOCK) {
            let mut b = block.to_vec();
            out.extend_from_slice(cbc::Encryptor::<Aes128>::new_from_slices(&key, &[0; BLOCK]).ok()?.encrypt_padded::<NoPadding>(&mut b, BLOCK).ok()?);
        }
    }
    Some(out)
}

fn cbc256(key: &[u8; 32], data: &[u8], decrypt: bool) -> Option<Vec<u8>> {
    let mut b = data.to_vec();
    let len = b.len();
    if decrypt {
        cbc::Decryptor::<Aes256>::new_from_slices(key, &[0; BLOCK]).ok()?.decrypt_padded::<NoPadding>(&mut b).ok()?;
    } else {
        cbc::Encryptor::<Aes256>::new_from_slices(key, &[0; BLOCK]).ok()?.encrypt_padded::<NoPadding>(&mut b, len).ok()?;
    }
    Some(b)
}

/// A frame in a packet for the unit `id`. `stamp`: hundredth, second, minute, hour, day, month,
/// year of the century, century.
pub fn wrap(id: u64, frame: &[u8], stamp: [u8; 8]) -> Result<Vec<u8>> {
    let sealed = ecb(frame, false).ok_or_else(|| bad("frame"))?;
    let length = u16::try_from(HEAD + sealed.len() + BLOCK).map_err(|_| bad("frame too long"))?;
    let mut p = vec![0x5a, 0x5a, 0x01, 0x11];
    p.extend(length.to_le_bytes());
    p.extend([0x20, 0, 0, 0, 0, 0]);
    p.extend(stamp);
    p.extend(id.to_le_bytes());
    p.extend([0; 12]);
    p.extend(sealed);
    let signature = sign(&p);
    p.extend(signature);
    Ok(p)
}

/// The frame of a packet, its signature checked.
pub fn unwrap(packet: &[u8]) -> Result<Vec<u8>> {
    if packet.len() < HEAD + BLOCK || !packet.starts_with(&[0x5a, 0x5a]) {
        return Err(bad("not a packet"));
    }
    let length = usize::from(u16::from_le_bytes([packet[4], packet[5]]));
    let packet = packet.get(..length).filter(|p| p.len() >= HEAD + BLOCK).ok_or_else(|| bad("packet cut short"))?;
    let (body, signature) = packet.split_at(length - BLOCK);
    if sign(body) != signature {
        return Err(bad("packet with a wrong signature"));
    }
    ecb(&body[HEAD..], true).ok_or_else(|| bad("packet that cannot be read"))
}

/// Takes the first whole packet out of what was received; `v3`: with its wrapping.
pub fn cut(buffer: &mut Vec<u8>, v3: bool) -> Option<Vec<u8>> {
    let mark: [u8; 2] = if v3 { [0x83, 0x70] } else { [0x5a, 0x5a] };
    let Some(start) = buffer.windows(2).position(|w| w == mark) else {
        // The first byte of the mark may be the last one received.
        let keep = usize::from(buffer.last() == Some(&mark[0]));
        buffer.drain(..buffer.len() - keep);
        return None;
    };
    buffer.drain(..start);
    if buffer.len() < 6 {
        return None;
    }
    let length = if v3 { usize::from(u16::from_be_bytes([buffer[2], buffer[3]])) + 8 } else { usize::from(u16::from_le_bytes([buffer[4], buffer[5]])).max(6) };
    (buffer.len() >= length).then(|| buffer.drain(..length).collect())
}

pub fn handshake(count: u16, token: &[u8]) -> Result<Vec<u8>> {
    let length = u16::try_from(token.len()).map_err(|_| bad("token"))?;
    let mut p = vec![0x83, 0x70];
    p.extend(length.to_be_bytes());
    p.extend([0x20, HANDSHAKE_REQUEST]);
    p.extend(count.to_be_bytes());
    p.extend(token);
    Ok(p)
}

/// The key of the session, from the unit's answer to the handshake; `None` when it refuses the
/// token, or when `key` does not go with it.
pub fn session_key(answer: &[u8], key: &[u8; 32]) -> Option<[u8; 32]> {
    if answer.len() < 8 || answer[5] & 0xf != HANDSHAKE_RESPONSE {
        return None;
    }
    let data = answer[8..].get(..64)?;
    let plain = cbc256(key, &data[..32], true)?;
    if Sha256::digest(&plain)[..] != data[32..] {
        return None;
    }
    let mut out = [0; 32];
    for (o, (a, b)) in out.iter_mut().zip(plain.iter().zip(key)) {
        *o = a ^ b;
    }
    Some(out)
}

pub fn seal(count: u16, session: &[u8; 32], data: &[u8]) -> Result<Vec<u8>> {
    let pad = (BLOCK - (data.len() + 2) % BLOCK) % BLOCK;
    let length = u16::try_from(data.len() + pad + 32).map_err(|_| bad("packet too long"))?;
    let mut head = vec![0x83, 0x70];
    head.extend(length.to_be_bytes());
    head.extend([0x20, u8::try_from(pad << 4).unwrap_or_default() | ENCRYPTED_REQUEST]);
    let mut plain = count.to_be_bytes().to_vec();
    plain.extend(data);
    let mut filler = vec![0; pad];
    // Only filler: the zeros do when there is no randomness.
    let _ = getrandom::fill(&mut filler);
    plain.extend(filler);
    let hash = Sha256::new().chain_update(&head).chain_update(&plain).finalize();
    let sealed = cbc256(session, &plain, false).ok_or_else(|| bad("packet"))?;
    head.extend(sealed);
    head.extend_from_slice(&hash);
    Ok(head)
}

/// The packet inside a wrapped one.
pub fn open(packet: &[u8], session: &[u8; 32]) -> Result<Vec<u8>> {
    if packet.len() < 6 + 2 * BLOCK + 32 || packet[5] & 0xf != ENCRYPTED_RESPONSE {
        return Err(bad("the unit answers with an error"));
    }
    let (head, rest) = packet.split_at(6);
    let (sealed, hash) = rest.split_at(rest.len() - 32);
    let plain = cbc256(session, sealed, true).ok_or_else(|| bad("wrapped packet cut short"))?;
    if Sha256::new().chain_update(head).chain_update(&plain).finalize()[..] != *hash {
        return Err(bad("wrapped packet with a wrong signature"));
    }
    let end = plain.len() - usize::from(head[5] >> 4);
    Ok(plain[2..end].to_vec())
}

/// What a unit says of itself when searched for.
#[derive(Clone, Debug, PartialEq)]
pub struct Unit {
    pub id: u64,
    pub port: u16,
    pub serial: String,
    /// 0xac: an air conditioner.
    pub kind: u8,
    pub v3: bool,
}

pub fn unit(answer: &[u8]) -> Option<Unit> {
    let v3 = answer.starts_with(&[0x83, 0x70]);
    let packet = if v3 { answer.get(8..answer.len().checked_sub(16)?)? } else { answer };
    if !packet.starts_with(&[0x5a, 0x5a]) || packet.len() < HEAD + BLOCK {
        return None;
    }
    let said = ecb(&packet[HEAD..packet.len() - BLOCK], true)?;
    let mut id = [0; 8];
    id[..6].copy_from_slice(&packet[20..26]);
    let serial = String::from_utf8_lossy(said.get(8..40)?).trim_matches(char::from(0)).to_string();
    // « net_ac_F7B4 »: the network it opened to be set up, its kind in the middle.
    let name = String::from_utf8_lossy(said.get(41..41 + usize::from(*said.get(40)?))?).into_owned();
    let kind = u8::from_str_radix(name.split('_').nth(1)?, 16).ok()?;
    Some(Unit { id: u64::from_le_bytes(id), port: u16::from_le_bytes([said[4], said[5]]), serial, kind, v3 })
}

/// What the cloud calls a unit to give its key; the order of the bytes depends on the unit.
pub fn udpid(id: u64, little: bool) -> String {
    let mut b = id.to_le_bytes()[..6].to_vec();
    if !little {
        b.reverse();
    }
    let h = Sha256::digest(&b);
    hex::encode(h[..16].iter().zip(&h[16..]).map(|(a, b)| a ^ b).collect::<Vec<u8>>())
}

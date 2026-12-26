//! What Eufy encrypts: the password and the answers of its servers (a secret shared by P-256, then
//! AES-256-CBC), the commands of a base (AES-128-ECB), the beginning of the pictures.

use aes::cipher::{BlockCipherDecrypt, BlockCipherEncrypt, BlockModeDecrypt, BlockModeEncrypt, KeyInit, KeyIvInit};
use aes::{Aes128, Aes256};
use base64::engine::general_purpose::STANDARD;
use base64::Engine;
use breezone_module_sdk::{Error, Result};
use cbc::cipher::block_padding::Pkcs7;
use md5::{Digest, Md5};
use sha2::Sha256;

/// The key of Eufy's servers for the sign-in: the same in every copy of the application.
pub const SERVER_KEY: &str = "04c5c00c4f8d1197cc7c3167c52bf7acb054d722f0ef08dcd7e0883236e0d72a3868d9750cb47fa4619248f3d83f0f662671dadc6e2d31c2f41db0161651c7c076";

pub fn hex(b: &[u8]) -> String {
    b.iter().map(|b| format!("{b:02x}")).collect()
}

pub fn unhex(s: &str) -> Option<Vec<u8>> {
    s.is_ascii().then_some(())?;
    s.as_bytes().chunks(2).map(|c| u8::from_str_radix(std::str::from_utf8(c).ok()?, 16).ok()).collect()
}

pub fn random<const N: usize>() -> Result<[u8; N]> {
    let mut b = [0; N];
    getrandom::fill(&mut b).map_err(|e| Error::Unreachable(format!("random: {e}")))?;
    Ok(b)
}

pub fn new_key() -> Result<p256::SecretKey> {
    loop {
        if let Ok(k) = p256::SecretKey::from_slice(&random::<32>()?) {
            return Ok(k);
        }
    }
}

/// Our public key, uncompressed, in hexadecimal.
pub fn public(key: &p256::SecretKey) -> String {
    hex(p256::EncodedPoint::from(key.public_key()).as_bytes())
}

/// The secret shared with a server whose public key is `theirs` (hexadecimal).
pub fn shared(key: &p256::SecretKey, theirs: &str) -> Option<[u8; 32]> {
    let theirs = p256::PublicKey::from_sec1_bytes(&unhex(theirs)?).ok()?;
    p256::ecdh::diffie_hellman(key.to_nonzero_scalar(), theirs.as_affine()).raw_secret_bytes().as_slice().try_into().ok()
}

fn iv(key: &[u8; 32]) -> [u8; 16] {
    std::array::from_fn(|i| key[i])
}

pub fn seal(key: &[u8; 32], text: &str) -> String {
    let len = text.len();
    let mut buf = text.as_bytes().to_vec();
    buf.resize(len + 16 - len % 16, 0);
    let sealed = cbc::Encryptor::<Aes256>::new(&(*key).into(), &iv(key).into()).encrypt_padded::<Pkcs7>(&mut buf, len);
    sealed.map(|s| STANDARD.encode(s)).unwrap_or_default()
}

pub fn open(key: &[u8; 32], sealed: &str) -> Option<Vec<u8>> {
    let mut buf = STANDARD.decode(sealed).ok()?;
    let plain = cbc::Decryptor::<Aes256>::new(&(*key).into(), &iv(key).into()).decrypt_padded::<Pkcs7>(&mut buf).ok()?;
    // The text may end with a zero.
    Some(plain.split(|b| *b == 0).next().unwrap_or_default().to_vec())
}

/// AES-128-ECB, the last block filled with zeros.
pub fn blocks(key: &[u8; 16], data: &[u8]) -> Vec<u8> {
    let cipher = Aes128::new(&(*key).into());
    let mut out = data.to_vec();
    out.resize(data.len().div_ceil(16).max(1) * 16, 0);
    for block in out.as_chunks_mut::<16>().0 {
        cipher.encrypt_block(block.into());
    }
    out
}

/// The inverse; what does not fill a block is left as it is.
pub fn unblock(key: &[u8; 16], data: &[u8]) -> Vec<u8> {
    let cipher = Aes128::new(&(*key).into());
    let mut out = data.to_vec();
    for block in out.as_chunks_mut::<16>().0 {
        cipher.decrypt_block(block.into());
    }
    out
}

/// What the serial number of a base adds up to, in the keys of its pictures.
fn suffix(did: &str) -> u32 {
    let digits: Vec<u32> = did.split('-').nth(1).unwrap_or_default().chars().filter_map(|c| c.to_digit(10)).collect();
    let n = |i: usize| digits.get(i).copied().unwrap_or(0);
    n(0) + n(1) + n(3) + if n(3) < 5 { n(3) } else { 0 } + n(5)
}

pub fn picture_key(serial: &str, did: &str, code: &str) -> Option<[u8; 16]> {
    let suffix = suffix(did);
    let from = (serial.chars().last()?.to_digit(16)? as usize + 10) % 10;
    let number: u64 = code.get(2..)?.trim_end_matches('\0').parse().ok()?;
    let seed = hex(&Md5::digest(format!("{}{number}", 1000 - suffix))).to_uppercase();
    let digest = Sha256::digest(format!("01{}{suffix}{seed}", serial.get(from..)?));
    let mut h: Vec<u16> = digest.iter().map(|b| u16::from(*b)).collect();
    let start = h[10];
    for i in 0..32 {
        let byte = h[i];
        let next = if i < 31 { h[i + 1] } else { start };
        if i == 31 || i % 2 == 1 {
            h[10] = next;
            if byte > 126 || next > 126 {
                h[i] = byte.abs_diff(next);
            }
        } else if byte < 125 || next < 125 {
            h[i] = byte + next;
        }
    }
    let key = hex(&h[16..].iter().map(|b| *b as u8).collect::<Vec<_>>()).to_uppercase();
    key.as_bytes()[..16].try_into().ok()
}

/// A picture in clear: only its beginning is encrypted. `None`: a format of the newer bases.
pub fn picture(did: &str, data: Vec<u8>) -> Option<Vec<u8>> {
    if data.starts_with(b"v2_eufysecurity") {
        return None;
    }
    if !data.starts_with(b"eufysecurity") || data.len() < 41 {
        return Some(data);
    }
    let text = |from: usize, to: usize| std::str::from_utf8(&data[from..to]).ok();
    let key = picture_key(text(13, 29)?, did, text(30, 40)?)?;
    let (head, rest) = data[41..].split_at((data.len() - 41).min(256));
    Some([unblock(&key, head), rest.to_vec()].concat())
}

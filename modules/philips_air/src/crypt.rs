//! How the appliances hide what they say: `key (8 hex) + AES-128-CBC (hex) + SHA-256 (hex)`, the
//! AES key and its vector made from the key of the message.

use aes::Aes128;
use cbc::cipher::block_padding::Pkcs7;
use cbc::cipher::{BlockModeDecrypt, BlockModeEncrypt, KeyIvInit};
use md5::Md5;
use sha2::{Digest, Sha256};

const HEAD: usize = 8;
const DIGEST: usize = 64;

fn secrets(key: &str) -> (Vec<u8>, Vec<u8>) {
    let mut both = hex::encode_upper(Md5::digest(format!("JiangPan{key}"))).into_bytes();
    let vector = both.split_off(16);
    (both, vector)
}

pub fn hide(key: &str, text: &str) -> Option<String> {
    let (secret, vector) = secrets(key);
    let mut data = text.as_bytes().to_vec();
    data.resize(text.len() + 16, 0);
    let sealed = cbc::Encryptor::<Aes128>::new_from_slices(&secret, &vector).ok()?.encrypt_padded::<Pkcs7>(&mut data, text.len()).ok()?;
    let mut out = format!("{key}{}", hex::encode_upper(sealed));
    let digest = hex::encode_upper(Sha256::digest(&out));
    out.push_str(&digest);
    Some(out)
}

pub fn show(text: &str) -> Option<String> {
    let text = text.trim();
    let (body, digest) = text.split_at_checked(text.len().checked_sub(DIGEST)?)?;
    if !hex::encode_upper(Sha256::digest(body)).eq_ignore_ascii_case(digest) {
        return None;
    }
    let (key, sealed) = body.split_at_checked(HEAD)?;
    let (secret, vector) = secrets(key);
    let mut data = hex::decode(sealed).ok()?;
    let open = cbc::Decryptor::<Aes128>::new_from_slices(&secret, &vector).ok()?.decrypt_padded::<Pkcs7>(&mut data).ok()?;
    String::from_utf8(open.to_vec()).ok()
}

/// The key of the next message.
pub fn next(key: &str) -> Option<String> {
    Some(format!("{:08X}", u32::from_str_radix(key, 16).ok()?.wrapping_add(1)))
}

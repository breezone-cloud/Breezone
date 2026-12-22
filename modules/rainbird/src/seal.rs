//! What goes to and comes from the controller: the SHA-256 of the text, an IV, then the text in
//! AES-256-CBC (ended by a zero, and padded with others), the key being the SHA-256 of the password.

use aes::Aes256;
use breezone_module_sdk::{serde_json, Error, Result, Value};
use cbc::cipher::block_padding::NoPadding;
use cbc::cipher::{BlockModeDecrypt, BlockModeEncrypt, KeyIvInit};
use sha2::{Digest, Sha256};

const HEAD: usize = 48;
const BLOCK: usize = 16;

pub fn seal(text: &str, password: &str) -> Result<Vec<u8>> {
    let mut iv = [0u8; BLOCK];
    getrandom::fill(&mut iv).map_err(|_| Error::Unreachable("no randomness".into()))?;
    let mut padded = text.as_bytes().to_vec();
    // None when the text is whole blocks already, as `pyrainbird` sends it.
    padded.resize(text.len().div_ceil(BLOCK) * BLOCK, 0);
    let len = padded.len();
    let key = Sha256::digest(password.as_bytes());
    let cipher = cbc::Encryptor::<Aes256>::new_from_slices(&key, &iv).map_err(|_| Error::Invalid("Rain Bird: bad key".into()))?;
    let sealed = cipher.encrypt_padded::<NoPadding>(&mut padded, len).map_err(|_| Error::Invalid("Rain Bird: bad length".into()))?.to_vec();
    let mut out = Sha256::digest(text.as_bytes()).to_vec();
    out.extend_from_slice(&iv);
    out.extend_from_slice(&sealed);
    Ok(out)
}

pub fn open(data: &[u8], password: &str) -> Result<Value> {
    let bad = || Error::Unreachable("Rain Bird: unreadable answer (is the password right?)".to_string());
    if data.len() < HEAD + BLOCK || !(data.len() - HEAD).is_multiple_of(BLOCK) {
        return Err(bad());
    }
    let key = Sha256::digest(password.as_bytes());
    let mut body = data[HEAD..].to_vec();
    let cipher = cbc::Decryptor::<Aes256>::new_from_slices(&key, &data[32..HEAD]).map_err(|_| bad())?;
    let text = cipher.decrypt_padded::<NoPadding>(&mut body).map_err(|_| bad())?;
    // Some firmwares pad with 0x10, some end with a line feed.
    let end = text.iter().rposition(|b| !matches!(b, 0 | 0x10 | b'\n' | b' ')).map_or(0, |i| i + 1);
    serde_json::from_slice(&text[..end]).map_err(|_| bad())
}

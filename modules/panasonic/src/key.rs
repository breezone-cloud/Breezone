//! The signature of the requests, `x-cfc-api-key`: a hash of the time and of the access, with two
//! words the app downloads. They come "encrypted" with a private key, which the public key of the
//! app opens (RSA with OAEP and SHA-256, used the other way round).

use base64::{engine::general_purpose::STANDARD, Engine};
use num_bigint::BigUint;
use sha2::{Digest, Sha256};

/// The modulus of the public key of the app; its exponent is 65537.
const MODULUS: &str = "da64499852c9773ce374a03fb73b9ae52f544156d297c95c43bf678dd493fe0348d69ae5a6ae0b5ac2cffb390a2491c6085f81bd051cfcb3a4f650c8da1ab024\
fb9226531692f6af4811585d85501c907ac1011f7cd23fc8b9b0becb75dad1177413037bf4ca2699acab5e0f52ae62461c812a924bbb500cf993636ee55fceb9";
const BYTES: usize = 128;
const HASH: usize = 32;

/// What an app name hash gives once in order: the app turns round each of its three pieces.
pub fn salt(hash: &str) -> String {
    let c: Vec<char> = hash.chars().collect();
    let cut = |from: usize, to: usize| c.get(from.min(c.len())..to.min(c.len())).unwrap_or_default().iter().rev().collect::<String>();
    [cut(0, 10), cut(10, 20), cut(20, c.len())].concat()
}

fn mask(seed: &[u8], over: &[u8]) -> Vec<u8> {
    let stream = (0u32..).flat_map(|n| Sha256::new().chain_update(seed).chain_update(n.to_be_bytes()).finalize());
    over.iter().zip(stream).map(|(a, b)| a ^ b).collect()
}

/// Opens one of the downloaded words.
pub fn open(sealed: &str) -> Option<String> {
    let modulus = BigUint::parse_bytes(MODULUS.as_bytes(), 16)?;
    let sealed = BigUint::from_bytes_be(&STANDARD.decode(sealed).ok()?);
    let plain = sealed.modpow(&BigUint::from(65537u32), &modulus).to_bytes_be();
    let mut block = vec![0; BYTES.checked_sub(plain.len())?];
    block.extend(plain);
    let (_, rest) = block.split_first().filter(|(b, _)| **b == 0)?;
    let (seed, data) = rest.split_at(HASH);
    let data = mask(&mask(data, seed), data);
    let (label, text) = data.split_at(HASH);
    if label != Sha256::digest(b"").as_slice() {
        return None;
    }
    let start = text.iter().position(|b| *b != 0).filter(|i| text[*i] == 1)?;
    String::from_utf8(text[start + 1..].to_vec()).ok().filter(|t| !t.is_empty())
}

/// `2026-12-24 09:30:00` for a Unix time.
pub fn stamp(at: i64) -> String {
    let (days, s) = (at.div_euclid(86_400), at.rem_euclid(86_400));
    // Days to a date of the civil calendar, by eras of 400 years that start on 1 March.
    let z = days + 719_468;
    let (era, doe) = (z.div_euclid(146_097), z.rem_euclid(146_097));
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let (d, m) = (doy - (153 * mp + 2) / 5 + 1, if mp < 10 { mp + 3 } else { mp - 9 });
    let y = yoe + era * 400 + i64::from(m <= 2);
    format!("{y:04}-{m:02}-{d:02} {:02}:{:02}:{:02}", s / 3600, s / 60 % 60, s % 60)
}

/// The signature of a request made at `at`.
pub fn sign(at: i64, access: &str, salt: &str, insert: &str) -> String {
    let hash = Sha256::digest(format!("Comfort Cloud{salt}{}Bearer {access}", at * 1000));
    let hash: String = hash.iter().map(|b| format!("{b:02x}")).collect();
    format!("{}{insert}{}", &hash[..9], &hash[9..])
}

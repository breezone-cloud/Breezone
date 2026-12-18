//! The encrypted archives inside a Home Assistant backup (the `securetar` format), read as they
//! come: never more than 64 KiB (v2) or a chunk of 1 MiB (v3) in memory.
//!
//! * v2: a header of 48 bytes (`SecureTar`, version, size of the plain text, salt of 16 bytes),
//!   then AES-128-CBC with PKCS#7 padding. The key is the password hashed 100 times with SHA-256;
//!   the IV, the key and the salt hashed 100 times. No MAC: a wrong key shows as text that is
//!   neither gzip nor tar.
//! * v3 (Home Assistant 2026.3 and later): a header of 136 bytes, the key from Argon2id (8 passes,
//!   16 MiB), a value that checks the password, then libsodium's secretstream (XChaCha20-Poly1305)
//!   in chunks of 1 MiB of plain text, the last one tagged final.
//! * v1 (no header, the oldest backups): not read, as Home Assistant itself no longer does.

use std::io::{self, BufRead, Read};

use aes::cipher::{BlockCipherDecrypt, BlockCipherEncrypt, KeyInit};
use dryoc::classic::crypto_pwhash::{crypto_pwhash, PasswordHashAlgorithm};
use dryoc::classic::crypto_secretstream_xchacha20poly1305 as stream;
use sha2::{Digest, Sha256};

pub const MAGIC: &[u8; 9] = b"SecureTar";
const V2_HEADER: usize = 48;
const V3_HEADER: usize = 136;
/// Plain text in each chunk of v3.
pub const V3_CHUNK: usize = 1024 * 1024;
const V3_ABYTES: usize = 17;
const V3_OPSLIMIT: u64 = 8;
const V3_MEMLIMIT: usize = 16 * 1024 * 1024;
const V3_PERSON: &[u8] = b"SecureTarv3";
const TAG_FINAL: u8 = 3;

#[derive(Debug)]
pub enum Error {
    /// Encrypted, and no key was given.
    KeyNeeded,
    /// The key does not open it.
    WrongKey,
    /// Encrypted the oldest way (no header), or not an archive at all.
    Unreadable,
    Io(io::Error),
}

impl From<io::Error> for Error {
    fn from(e: io::Error) -> Self {
        Error::Io(e)
    }
}

fn bad(what: &str) -> io::Error {
    io::Error::new(io::ErrorKind::InvalidData, what.to_string())
}

/// Opens an archive whose bytes are `inner` (`len` of them): a plain one as it is, an encrypted one
/// deciphered with `key`. What it gives starts like gzip or tar, or the key was wrong. The flag says
/// whether it was encrypted.
pub fn open<'a, R: Read + 'a>(mut inner: R, len: u64, key: Option<&str>) -> Result<(Box<dyn BufRead + 'a>, bool), Error> {
    let mut head = vec![0u8; len.min(512) as usize];
    inner.read_exact(&mut head)?;
    if !head.starts_with(MAGIC) {
        if !looks_plain(&head) {
            return Err(Error::Unreadable);
        }
        return Ok((Box::new(io::BufReader::new(io::Cursor::new(head).chain(inner))), false));
    }
    let key = key.map(str::trim).filter(|k| !k.is_empty()).ok_or(Error::KeyNeeded)?;
    let reader: Box<dyn Read + 'a> = match head.get(9) {
        Some(2) if head.len() >= V2_HEADER => {
            let salt: [u8; 16] = head[32..48].try_into().expect("16 bytes");
            let rest = io::Cursor::new(head[V2_HEADER..].to_vec()).chain(inner);
            Box::new(V2::new(rest, len - V2_HEADER as u64, key.as_bytes(), &salt))
        }
        Some(3) if head.len() >= V3_HEADER => {
            let rest = io::Cursor::new(head[V3_HEADER..].to_vec()).chain(inner);
            Box::new(V3::new(rest, len - V3_HEADER as u64, key.as_bytes(), &head[..V3_HEADER])?)
        }
        _ => return Err(Error::Unreadable),
    };
    let mut reader = io::BufReader::with_capacity(64 * 1024, reader);
    let first = reader.fill_buf()?;
    // v2 has no MAC: with a wrong key, the plain text is neither gzip nor tar.
    if !looks_plain(first) {
        return Err(Error::WrongKey);
    }
    Ok((Box::new(reader), true))
}

/// The start of a gzip stream or of a tar archive.
pub fn looks_plain(head: &[u8]) -> bool {
    head.starts_with(&[0x1f, 0x8b]) || head.get(257..262) == Some(b"ustar".as_slice())
}

/// The key and the IV of v2.
fn v2_key_iv(password: &[u8], salt: &[u8; 16]) -> ([u8; 16], [u8; 16]) {
    let mut k = password.to_vec();
    for _ in 0..100 {
        k = Sha256::digest(&k).to_vec();
    }
    let key: [u8; 16] = k[..16].try_into().expect("16 bytes");
    let mut iv = [key.as_slice(), salt.as_slice()].concat();
    for _ in 0..100 {
        iv = Sha256::digest(&iv).to_vec();
    }
    (key, iv[..16].try_into().expect("16 bytes"))
}

/// AES-128-CBC; the last block is held back until the end, for its padding.
struct V2<R> {
    inner: R,
    left: u64,
    cipher: aes::Aes128,
    prev: [u8; 16],
    out: Vec<u8>,
    at: usize,
    done: bool,
}

impl<R: Read> V2<R> {
    fn new(inner: R, len: u64, password: &[u8], salt: &[u8; 16]) -> Self {
        let (key, iv) = v2_key_iv(password, salt);
        V2 { inner, left: len, cipher: aes::Aes128::new(&key.into()), prev: iv, out: vec![], at: 0, done: false }
    }

    fn refill(&mut self) -> io::Result<()> {
        self.out.drain(..self.at);
        self.at = 0;
        if self.left == 0 {
            self.done = true;
            let pad = *self.out.last().ok_or_else(|| bad("empty encrypted archive"))? as usize;
            if !(1..=16).contains(&pad) || pad > self.out.len() || !self.out[self.out.len() - pad..].iter().all(|&b| b as usize == pad) {
                return Err(bad("encrypted archive badly padded"));
            }
            self.out.truncate(self.out.len() - pad);
            return Ok(());
        }
        if !self.left.is_multiple_of(16) {
            return Err(bad("encrypted archive of a wrong length"));
        }
        let want = self.left.min(64 * 1024) as usize;
        let start = self.out.len();
        self.out.resize(start + want, 0);
        self.inner.read_exact(&mut self.out[start..])?;
        self.left -= want as u64;
        for block in self.out[start..].as_chunks_mut::<16>().0 {
            let c: [u8; 16] = *block;
            let mut b = aes::Block::from(c);
            self.cipher.decrypt_block(&mut b);
            for (i, byte) in block.iter_mut().enumerate() {
                *byte = b[i] ^ self.prev[i];
            }
            self.prev = c;
        }
        Ok(())
    }
}

impl<R: Read> Read for V2<R> {
    fn read(&mut self, buf: &mut [u8]) -> io::Result<usize> {
        loop {
            let ready = if self.done { self.out.len() } else { self.out.len().saturating_sub(16) };
            if self.at < ready {
                let n = buf.len().min(ready - self.at);
                buf[..n].copy_from_slice(&self.out[self.at..self.at + n]);
                self.at += n;
                return Ok(n);
            }
            if self.done {
                return Ok(0);
            }
            self.refill()?;
        }
    }
}

/// A keyed BLAKE2b of nothing, salted, personalised with `SecureTarv3` (32 bytes), as PyNaCl does.
fn subkey(root: &[u8; 32], salt: &[u8]) -> io::Result<[u8; 32]> {
    use blake2::digest::Mac;
    let mac = blake2::Blake2bMac::<blake2::digest::consts::U32>::new_with_salt_and_personal(Some(root), salt, V3_PERSON).map_err(|_| bad("bad subkey"))?;
    Ok(mac.finalize().into_bytes().into())
}

/// The root key of v3.
fn v3_root(password: &[u8], salt: &[u8]) -> io::Result<[u8; 32]> {
    let mut root = [0u8; 32];
    crypto_pwhash(&mut root, password, salt, V3_OPSLIMIT, V3_MEMLIMIT, PasswordHashAlgorithm::Argon2id13).map_err(|e| bad(&format!("argon2: {e}")))?;
    Ok(root)
}

/// libsodium's secretstream, one chunk at a time.
struct V3<R> {
    inner: R,
    left: u64,
    state: stream::State,
    out: Vec<u8>,
    at: usize,
    finished: bool,
}

impl<R: Read> V3<R> {
    fn new(inner: R, len: u64, password: &[u8], head: &[u8]) -> Result<Self, Error> {
        let root = v3_root(password, &head[32..48])?;
        if !constant_eq(&subkey(&root, &head[48..64])?, &head[64..96]) {
            return Err(Error::WrongKey);
        }
        let key = subkey(&root, &head[96..112])?;
        let mut state = stream::State::new();
        let header: [u8; 24] = head[112..136].try_into().expect("24 bytes");
        stream::crypto_secretstream_xchacha20poly1305_init_pull(&mut state, &header, &key);
        Ok(V3 { inner, left: len, state, out: vec![], at: 0, finished: false })
    }

    fn refill(&mut self) -> io::Result<()> {
        let size = self.left.min((V3_CHUNK + V3_ABYTES) as u64) as usize;
        if size < V3_ABYTES {
            return Err(bad("encrypted archive cut short"));
        }
        let mut chunk = vec![0u8; size];
        self.inner.read_exact(&mut chunk)?;
        self.left -= size as u64;
        self.out.resize(size - V3_ABYTES, 0);
        self.at = 0;
        let mut tag = 0u8;
        stream::crypto_secretstream_xchacha20poly1305_pull(&mut self.state, &mut self.out, &mut tag, &chunk, None).map_err(|_| bad("encrypted chunk does not authenticate"))?;
        match (tag == TAG_FINAL, self.left == 0) {
            (true, true) => self.finished = true,
            (false, false) => {}
            _ => return Err(bad("encrypted archive ends in the wrong place")),
        }
        Ok(())
    }
}

impl<R: Read> Read for V3<R> {
    fn read(&mut self, buf: &mut [u8]) -> io::Result<usize> {
        loop {
            if self.at < self.out.len() {
                let n = buf.len().min(self.out.len() - self.at);
                buf[..n].copy_from_slice(&self.out[self.at..self.at + n]);
                self.at += n;
                return Ok(n);
            }
            if self.finished {
                return Ok(0);
            }
            self.refill()?;
        }
    }
}

fn constant_eq(a: &[u8], b: &[u8]) -> bool {
    a.len() == b.len() && a.iter().zip(b).fold(0u8, |acc, (x, y)| acc | (x ^ y)) == 0
}

/// Encrypts the way Home Assistant does: for the tests and the example backups.
pub mod write {
    use super::{stream, subkey, v2_key_iv, v3_root, BlockCipherEncrypt, KeyInit, MAGIC, TAG_FINAL, V3_ABYTES, V3_CHUNK};

    fn header(version: u8, len: usize) -> Vec<u8> {
        let mut out = MAGIC.to_vec();
        out.push(version);
        out.extend([0u8; 6]);
        out.extend((len as u64).to_be_bytes());
        out.extend([0u8; 8]);
        out
    }

    pub fn v2(plain: &[u8], password: &str, salt: [u8; 16]) -> Vec<u8> {
        let (key, iv) = v2_key_iv(password.as_bytes(), &salt);
        let cipher = aes::Aes128::new(&key.into());
        let mut out = header(2, plain.len());
        out.extend(salt);
        let pad = 16 - plain.len() % 16;
        let mut data = plain.to_vec();
        data.extend(std::iter::repeat_n(pad as u8, pad));
        let mut prev = iv;
        for block in data.as_chunks::<16>().0 {
            let b: [u8; 16] = std::array::from_fn(|i| block[i] ^ prev[i]);
            let mut b = aes::Block::from(b);
            cipher.encrypt_block(&mut b);
            prev = b.into();
            out.extend(prev);
        }
        out
    }

    pub fn v3(plain: &[u8], password: &str, salts: [[u8; 16]; 3]) -> Vec<u8> {
        let [root_salt, validation_salt, derivation_salt] = salts;
        let root = v3_root(password.as_bytes(), &root_salt).expect("a password always derives a root key");
        let check = subkey(&root, &validation_salt).expect("a 32-byte root always derives a subkey");
        let key = subkey(&root, &derivation_salt).expect("a 32-byte root always derives a subkey");
        let mut state = stream::State::new();
        let mut stream_header = [0u8; 24];
        stream::crypto_secretstream_xchacha20poly1305_init_push(&mut state, &mut stream_header, &key);
        let mut out = header(3, plain.len());
        for part in [&root_salt[..], &validation_salt, &check, &derivation_salt, &stream_header] {
            out.extend_from_slice(part);
        }
        let parts: Vec<&[u8]> = if plain.is_empty() { vec![&[]] } else { plain.chunks(V3_CHUNK).collect() };
        for (i, part) in parts.iter().enumerate() {
            let tag = if i + 1 == parts.len() { TAG_FINAL } else { 0 };
            let mut c = vec![0u8; part.len() + V3_ABYTES];
            stream::crypto_secretstream_xchacha20poly1305_push(&mut state, &mut c, part, None, tag).expect("the output is sized for the chunk and its tag");
            out.extend(c);
        }
        out
    }
}

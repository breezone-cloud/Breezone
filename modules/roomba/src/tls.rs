//! The client side of TLS 1.2 as the older robots speak it: RSA key exchange and AES-CBC, which
//! modern TLS libraries (the one of Breezone included) no longer offer.
//!
//! Without any I/O: the bytes received go to [`Tls::feed`], what it returns is to be sent. The
//! certificate of a robot is its own (nothing to check it against): the app does the same.

use aes::cipher::{BlockCipherDecrypt, BlockCipherEncrypt, KeyInit};
use aes::{Aes128, Aes256};
use breezone_module_sdk::{Error, Result};
use hmac::{Hmac, Mac};
use num_bigint::BigUint;
use sha1::Sha1;
use sha2::{Digest, Sha256};

const VERSION: [u8; 2] = [3, 3];
const CHANGE_CIPHER: u8 = 20;
const ALERT: u8 = 21;
const HANDSHAKE: u8 = 22;
const DATA: u8 = 23;
/// The largest record, with the room a cipher may add.
const MAX_RECORD: usize = (16 << 10) + 2048;
/// The largest message of the handshake (a chain of certificates).
const MAX_HANDSHAKE: usize = 64 << 10;

/// The suites offered, the best first: `TLS_RSA_WITH_AES_{128,256}_CBC_{SHA256,SHA}`.
const SUITES: [(u16, Suite); 4] = [
    (0x003c, Suite { key: 16, mac: MacKind::Sha256 }),
    (0x003d, Suite { key: 32, mac: MacKind::Sha256 }),
    (0x002f, Suite { key: 16, mac: MacKind::Sha1 }),
    (0x0035, Suite { key: 32, mac: MacKind::Sha1 }),
];

#[derive(Clone, Copy, Debug, PartialEq)]
enum MacKind {
    Sha1,
    Sha256,
}

#[derive(Clone, Copy, Debug)]
pub struct Suite {
    key: usize,
    mac: MacKind,
}

impl Suite {
    fn mac_len(self) -> usize {
        match self.mac {
            MacKind::Sha1 => 20,
            MacKind::Sha256 => 32,
        }
    }
}

fn hmac256(key: &[u8], parts: &[&[u8]]) -> Vec<u8> {
    let mut m = <Hmac<Sha256> as hmac::KeyInit>::new_from_slice(key).expect("any length");
    parts.iter().for_each(|p| m.update(p));
    m.finalize().into_bytes().to_vec()
}

fn hmac1(key: &[u8], parts: &[&[u8]]) -> Vec<u8> {
    let mut m = <Hmac<Sha1> as hmac::KeyInit>::new_from_slice(key).expect("any length");
    parts.iter().for_each(|p| m.update(p));
    m.finalize().into_bytes().to_vec()
}

/// The PRF of TLS 1.2 (RFC 5246, 5).
pub fn prf(secret: &[u8], label: &[u8], seed: &[u8], len: usize) -> Vec<u8> {
    let mut a = hmac256(secret, &[label, seed]);
    let mut out = vec![];
    while out.len() < len {
        out.extend(hmac256(secret, &[&a, label, seed]));
        a = hmac256(secret, &[&a]);
    }
    out.truncate(len);
    out
}

/// One direction of the connection, once its keys are in use.
pub struct Half {
    suite: Suite,
    mac_key: Vec<u8>,
    key: Vec<u8>,
    seq: u64,
}

enum Aes {
    A128(Aes128),
    A256(Aes256),
}

impl Aes {
    fn new(key: &[u8]) -> Aes {
        match <[u8; 16]>::try_from(key) {
            Ok(k) => Aes::A128(Aes128::new(&k.into())),
            Err(_) => Aes::A256(Aes256::new(&<[u8; 32]>::try_from(key).expect("16 or 32 bytes").into())),
        }
    }

    fn encrypt(&self, block: [u8; 16]) -> [u8; 16] {
        let mut b = block.into();
        match self {
            Aes::A128(c) => c.encrypt_block(&mut b),
            Aes::A256(c) => c.encrypt_block(&mut b),
        }
        b.into()
    }

    fn decrypt(&self, block: [u8; 16]) -> [u8; 16] {
        let mut b = block.into();
        match self {
            Aes::A128(c) => c.decrypt_block(&mut b),
            Aes::A256(c) => c.decrypt_block(&mut b),
        }
        b.into()
    }
}

fn xor(a: [u8; 16], b: [u8; 16]) -> [u8; 16] {
    std::array::from_fn(|i| a[i] ^ b[i])
}

fn unreadable() -> Error {
    Error::Unreachable("TLS: unreadable record".into())
}

impl Half {
    fn mac(&self, kind: u8, data: &[u8]) -> Vec<u8> {
        let (seq, len) = (self.seq.to_be_bytes(), (data.len() as u16).to_be_bytes());
        let parts: [&[u8]; 5] = [&seq, &[kind], &VERSION, &len, data];
        match self.suite.mac {
            MacKind::Sha1 => hmac1(&self.mac_key, &parts),
            MacKind::Sha256 => hmac256(&self.mac_key, &parts),
        }
    }

    /// The content of a record, with its MAC, enciphered.
    fn seal(&mut self, kind: u8, data: &[u8], iv: [u8; 16]) -> Vec<u8> {
        let mut plain = data.to_vec();
        plain.extend(self.mac(kind, data));
        let pad = 16 - plain.len() % 16;
        plain.extend(std::iter::repeat_n((pad - 1) as u8, pad));
        self.seq += 1;
        let aes = Aes::new(&self.key);
        let mut last = iv;
        let mut out = iv.to_vec();
        for b in plain.as_chunks::<16>().0 {
            last = aes.encrypt(xor(*b, last));
            out.extend(last);
        }
        out
    }

    fn open(&mut self, kind: u8, record: &[u8]) -> Result<Vec<u8>> {
        let (blocks, rest) = record.as_chunks::<16>();
        if blocks.len() < 2 || !rest.is_empty() {
            return Err(unreadable());
        }
        let aes = Aes::new(&self.key);
        let mut plain = vec![];
        for w in blocks.windows(2) {
            plain.extend(xor(aes.decrypt(w[1]), w[0]));
        }
        let pad = usize::from(*plain.last().ok_or_else(unreadable)?);
        let len = plain.len().checked_sub(pad + 1 + self.suite.mac_len()).ok_or_else(unreadable)?;
        let (data, tail) = plain.split_at(len);
        let (mac, padding) = tail.split_at(self.suite.mac_len());
        if mac != self.mac(kind, data) || padding.iter().any(|b| usize::from(*b) != pad) {
            return Err(unreadable());
        }
        self.seq += 1;
        Ok(data.to_vec())
    }
}

/// Where the random bytes come from (the bench gives its own).
pub type Random = fn(&mut [u8]) -> Result<()>;
/// The modulus and the exponent of a certificate (DER).
pub type KeyOf = fn(&[u8]) -> Result<(Vec<u8>, Vec<u8>)>;

pub struct Tls {
    random: Random,
    key_of: KeyOf,
    client_random: [u8; 32],
    server_random: [u8; 32],
    suite: Option<Suite>,
    server_key: Option<(Vec<u8>, Vec<u8>)>,
    certificate_asked: bool,
    master: Vec<u8>,
    /// Every message of the handshake, for its two « finished ».
    transcript: Vec<u8>,
    /// The keys of what the server will send, until it says it uses them.
    next_read: Option<Half>,
    read: Option<Half>,
    write: Option<Half>,
    received: Vec<u8>,
    handshake: Vec<u8>,
    pub ready: bool,
}

/// What came of some bytes: what to send back, and the data of the application.
#[derive(Default)]
pub struct Step {
    pub send: Vec<u8>,
    pub data: Vec<u8>,
}

fn record(kind: u8, body: &[u8]) -> Vec<u8> {
    let mut out = vec![kind, VERSION[0], VERSION[1]];
    out.extend((body.len() as u16).to_be_bytes());
    out.extend(body);
    out
}

fn message(kind: u8, body: &[u8]) -> Vec<u8> {
    let mut out = vec![kind];
    out.extend(&(body.len() as u32).to_be_bytes()[1..]);
    out.extend(body);
    out
}

fn u24(b: &[u8]) -> Option<usize> {
    Some(usize::from(*b.first()?) << 16 | usize::from(*b.get(1)?) << 8 | usize::from(*b.get(2)?))
}

fn malformed() -> Error {
    Error::Unreachable("TLS: unexpected handshake".into())
}

impl Tls {
    /// A connection, and the first bytes to send.
    pub fn start(random: Random, key_of: KeyOf) -> Result<(Tls, Vec<u8>)> {
        let mut client_random = [0u8; 32];
        random(&mut client_random)?;
        let mut hello = VERSION.to_vec();
        hello.extend(client_random);
        hello.push(0);
        // The suites, and the one that says « secure renegotiation » is known (never done).
        hello.extend(((SUITES.len() + 1) as u16 * 2).to_be_bytes());
        for (id, _) in SUITES {
            hello.extend(id.to_be_bytes());
        }
        hello.extend([0x00, 0xff, 1, 0]);
        // signature_algorithms: RSA with SHA-256, then SHA-1.
        let extensions = [0x00, 0x0d, 0x00, 0x06, 0x00, 0x04, 0x04, 0x01, 0x02, 0x01];
        hello.extend((extensions.len() as u16).to_be_bytes());
        hello.extend(extensions);
        let hello = message(1, &hello);
        let first = record(HANDSHAKE, &hello);
        let tls = Tls {
            random,
            key_of,
            client_random,
            server_random: [0; 32],
            suite: None,
            server_key: None,
            certificate_asked: false,
            master: vec![],
            transcript: hello,
            next_read: None,
            read: None,
            write: None,
            received: vec![],
            handshake: vec![],
            ready: false,
        };
        Ok((tls, first))
    }

    /// Data of the application, as the records to send.
    pub fn seal(&mut self, data: &[u8]) -> Result<Vec<u8>> {
        let mut out = vec![];
        for piece in data.chunks(8 << 10) {
            out.extend(self.sealed(DATA, piece)?);
        }
        Ok(out)
    }

    fn sealed(&mut self, kind: u8, data: &[u8]) -> Result<Vec<u8>> {
        let mut iv = [0u8; 16];
        (self.random)(&mut iv)?;
        let half = self.write.as_mut().ok_or_else(malformed)?;
        Ok(record(kind, &half.seal(kind, data, iv)))
    }

    pub fn feed(&mut self, bytes: &[u8]) -> Result<Step> {
        self.received.extend(bytes);
        let mut step = Step::default();
        while self.received.len() >= 5 {
            let len = usize::from(u16::from_be_bytes([self.received[3], self.received[4]]));
            if self.received[1] != 3 || len > MAX_RECORD {
                return Err(Error::Unreachable("not a TLS answer".into()));
            }
            if self.received.len() < 5 + len {
                break;
            }
            let kind = self.received[0];
            let rest = self.received.split_off(5 + len);
            let body = std::mem::replace(&mut self.received, rest).split_off(5);
            let body = match self.read.as_mut() {
                Some(half) => half.open(kind, &body)?,
                None => body,
            };
            match kind {
                CHANGE_CIPHER => self.read = Some(self.next_read.take().ok_or_else(malformed)?),
                ALERT => match body.as_slice() {
                    [1, d] if *d != 0 => {}
                    [_, 0] => return Err(Error::Unreachable("TLS: closed by the robot".into())),
                    [_, d] => return Err(Error::Unreachable(format!("TLS: alert {d}"))),
                    _ => return Err(malformed()),
                },
                HANDSHAKE => {
                    self.handshake.extend(body);
                    while let Some(len) = self.handshake.get(1..4).and_then(u24) {
                        if len > MAX_HANDSHAKE {
                            return Err(malformed());
                        }
                        if self.handshake.len() < 4 + len {
                            break;
                        }
                        let rest = self.handshake.split_off(4 + len);
                        let m = std::mem::replace(&mut self.handshake, rest);
                        step.send.extend(self.handle(&m)?);
                    }
                }
                DATA if self.ready => step.data.extend(body),
                _ => return Err(malformed()),
            }
        }
        Ok(step)
    }

    /// A message of the handshake, and what it makes send.
    fn handle(&mut self, m: &[u8]) -> Result<Vec<u8>> {
        let body = &m[4..];
        // Asked again once connected: no.
        if m[0] == 0 {
            return Ok(vec![]);
        }
        if self.ready {
            return Err(malformed());
        }
        if m[0] == 20 {
            let expected = prf(&self.master, b"server finished", &Sha256::digest(&self.transcript), 12);
            if self.read.is_none() || body != expected {
                return Err(Error::Unreachable("TLS: the handshake was altered".into()));
            }
            self.ready = true;
            return Ok(vec![]);
        }
        self.transcript.extend(m);
        match m[0] {
            2 if self.suite.is_none() => {
                let session = usize::from(*body.get(34).ok_or_else(malformed)?);
                let suite = body.get(35 + session..37 + session).ok_or_else(malformed)?;
                if body[..2] != VERSION {
                    return Err(Error::Unreachable(format!("TLS: version {}.{} not spoken", body[0], body[1])));
                }
                self.server_random.copy_from_slice(&body[2..34]);
                let id = u16::from_be_bytes([suite[0], suite[1]]);
                self.suite = Some(SUITES.iter().find(|(i, _)| *i == id).map(|(_, s)| *s).ok_or_else(|| Error::Unreachable(format!("TLS: suite {id:04x} not spoken")))?);
                Ok(vec![])
            }
            11 if self.server_key.is_none() => {
                let len = body.get(3..6).and_then(u24).ok_or_else(malformed)?;
                self.server_key = Some((self.key_of)(body.get(6..6 + len).ok_or_else(malformed)?)?);
                Ok(vec![])
            }
            13 => {
                self.certificate_asked = true;
                Ok(vec![])
            }
            14 if self.master.is_empty() => self.exchange_keys(),
            _ => Err(malformed()),
        }
    }

    /// The end of the client's side: the secret for the key of the robot, then « finished ».
    fn exchange_keys(&mut self) -> Result<Vec<u8>> {
        let suite = self.suite.ok_or_else(malformed)?;
        let (n, e) = self.server_key.clone().ok_or_else(malformed)?;
        let mut secret = [0u8; 48];
        (self.random)(&mut secret)?;
        secret[..2].copy_from_slice(&VERSION);
        let sealed = rsa_encrypt(&n, &e, &secret, self.random)?;
        let mut out = vec![];
        if self.certificate_asked {
            let none = message(11, &[0, 0, 0]);
            out.extend(record(HANDSHAKE, &none));
            self.transcript.extend(none);
        }
        let mut body = (sealed.len() as u16).to_be_bytes().to_vec();
        body.extend(sealed);
        let exchange = message(16, &body);
        out.extend(record(HANDSHAKE, &exchange));
        self.transcript.extend(exchange);

        self.master = prf(&secret, b"master secret", &[self.client_random, self.server_random].concat(), 48);
        let (client, server) = halves(&self.master, &self.client_random, &self.server_random, suite);
        self.write = Some(client);
        self.next_read = Some(server);
        out.extend(record(CHANGE_CIPHER, &[1]));
        let finished = message(20, &prf(&self.master, b"client finished", &Sha256::digest(&self.transcript), 12));
        out.extend(self.sealed(HANDSHAKE, &finished)?);
        self.transcript.extend(finished);
        Ok(out)
    }
}

/// The keys of each direction: the client's, the server's.
pub fn halves(master: &[u8], client: &[u8; 32], server: &[u8; 32], suite: Suite) -> (Half, Half) {
    let (mac, key) = (suite.mac_len(), suite.key);
    let block = prf(master, b"key expansion", &[*server, *client].concat(), 2 * (mac + key));
    let half = |m: usize, k: usize| Half { suite, mac_key: block[m..m + mac].to_vec(), key: block[k..k + key].to_vec(), seq: 0 };
    (half(0, 2 * mac), half(mac, 2 * mac + key))
}

/// PKCS#1 v1.5, for the key of the certificate.
fn rsa_encrypt(n: &[u8], e: &[u8], data: &[u8], random: Random) -> Result<Vec<u8>> {
    let size = n.len();
    if size < data.len() + 11 || size > 1024 {
        return Err(Error::Unreachable("TLS: key of the robot not usable".into()));
    }
    let mut pad = vec![0u8; size - data.len() - 3];
    random(&mut pad)?;
    pad.iter_mut().filter(|b| **b == 0).for_each(|b| *b = 0x5a);
    let mut block = vec![0, 2];
    block.extend(pad);
    block.push(0);
    block.extend(data);
    let c = BigUint::from_bytes_be(&block).modpow(&BigUint::from_bytes_be(e), &BigUint::from_bytes_be(n)).to_bytes_be();
    let mut out = vec![0; size - c.len()];
    out.extend(c);
    Ok(out)
}

#[cfg(test)]
pub mod fake {
    //! The robot's side of the handshake, for the bench.
    use super::*;

    pub struct Server {
        pub n: Vec<u8>,
        pub d: Vec<u8>,
        pub ask_certificate: bool,
        client_random: [u8; 32],
        transcript: Vec<u8>,
        master: Vec<u8>,
        read: Option<Half>,
        write: Option<Half>,
        next: Option<(Half, Half)>,
        received: Vec<u8>,
    }

    const RANDOM: [u8; 32] = [7; 32];

    impl Server {
        pub fn new(n: Vec<u8>, d: Vec<u8>) -> Server {
            Server { n, d, ask_certificate: true, client_random: [0; 32], transcript: vec![], master: vec![], read: None, write: None, next: None, received: vec![] }
        }

        pub fn seal(&mut self, data: &[u8]) -> Vec<u8> {
            record(DATA, &self.write.as_mut().unwrap().seal(DATA, data, [3; 16]))
        }

        /// What it answers, and the data it read.
        pub fn feed(&mut self, bytes: &[u8]) -> (Vec<u8>, Vec<u8>) {
            self.received.extend(bytes);
            let (mut out, mut data) = (vec![], vec![]);
            while self.received.len() >= 5 {
                let len = usize::from(u16::from_be_bytes([self.received[3], self.received[4]]));
                let (kind, body) = (self.received[0], self.received[5..5 + len].to_vec());
                self.received.drain(..5 + len);
                let body = match self.read.as_mut() {
                    Some(h) => h.open(kind, &body).unwrap(),
                    None => body,
                };
                match (kind, body[0]) {
                    (CHANGE_CIPHER, _) => {
                        let (r, w) = self.next.take().unwrap();
                        self.read = Some(r);
                        self.write = Some(w);
                    }
                    (DATA, _) => data.extend(body),
                    (HANDSHAKE, 1) => {
                        self.client_random.copy_from_slice(&body[6..38]);
                        self.transcript.extend(&body);
                        let mut hello = VERSION.to_vec();
                        hello.extend(RANDOM);
                        hello.extend([0, 0x00, 0x3c, 0]);
                        let mut all = message(2, &hello);
                        all.extend(message(11, &[0, 0, 7, 0, 0, 4, b'c', b'e', b'r', b't']));
                        if self.ask_certificate {
                            all.extend(message(13, &[1, 1, 0, 0]));
                        }
                        all.extend(message(14, &[]));
                        self.transcript.extend(&all);
                        // The messages of a handshake may be cut anywhere.
                        out.extend(record(HANDSHAKE, &all[..50]));
                        out.extend(record(HANDSHAKE, &all[50..]));
                    }
                    (HANDSHAKE, 16) => {
                        self.transcript.extend(&body);
                        let c = BigUint::from_bytes_be(&body[6..]);
                        let m = c.modpow(&BigUint::from_bytes_be(&self.d), &BigUint::from_bytes_be(&self.n)).to_bytes_be();
                        let secret = &m[m.len() - 48..];
                        self.master = prf(secret, b"master secret", &[self.client_random, RANDOM].concat(), 48);
                        self.next = Some(halves(&self.master, &self.client_random, &RANDOM, SUITES[0].1));
                    }
                    (HANDSHAKE, 20) => {
                        assert_eq!(body[4..], prf(&self.master, b"client finished", &Sha256::digest(&self.transcript), 12));
                        self.transcript.extend(&body);
                        let done = message(20, &prf(&self.master, b"server finished", &Sha256::digest(&self.transcript), 12));
                        out.extend(record(CHANGE_CIPHER, &[1]));
                        out.extend(record(HANDSHAKE, &self.write.as_mut().unwrap().seal(HANDSHAKE, &done, [3; 16])));
                    }
                    (HANDSHAKE, _) => self.transcript.extend(&body),
                    other => panic!("{other:?}"),
                }
            }
            (out, data)
        }
    }
}

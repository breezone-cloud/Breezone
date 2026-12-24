//! Google as a module's tests need it: its answers, and the notifications it would send.

use crate::proto::{varint, Message};
use crate::public;
use aes_gcm::aead::{Aead, KeyInit};
use aes_gcm::{Aes128Gcm, Nonce};
use base64::engine::general_purpose::{URL_SAFE, URL_SAFE_NO_PAD};
use base64::Engine;
use breezone_module_sdk::{host, json, serde_json, testing, Value};
use hkdf::Hkdf;
use sha2::Sha256;

pub fn packet(tag: u8, m: Message) -> Vec<u8> {
    [vec![tag], varint(m.0.len() as u64), m.0].concat()
}

/// Answers a registration; the token it gives is `fcm`.
pub fn google() {
    testing::answer("POST", "/checkin", 200, Message::default().fixed(7, 0x1234).fixed(8, 99).0);
    testing::answer("POST", "/c2dm/register3", 200, "token=address");
    testing::answer_json("POST", "/installations", &json!({"authToken": {"token": "inst", "expiresIn": "604800s"}, "refreshToken": "x", "fid": "f"}));
    testing::answer_json("POST", "/registrations", &json!({"token": "fcm"}));
}

/// What says the link is open: the version, then the login accepted.
pub fn welcome() -> Vec<u8> {
    [vec![41], packet(3, Message::default().bytes(1, "x"))].concat()
}

/// A notification sealed as Google sends it, for the address the module registered; `None` when
/// it registered none.
pub fn sealed(content: &Value) -> Option<Vec<u8>> {
    let kept: Value = serde_json::from_slice(&host::store_get("push")?).ok()?;
    let bytes = |k: &str| URL_SAFE_NO_PAD.decode(kept[k].as_str()?).ok();
    let to = public(&p256::SecretKey::from_slice(&bytes("key")?).ok()?);
    let sender = p256::SecretKey::from_slice(&[9; 32]).ok()?;
    let from = public(&sender);
    let shared = p256::ecdh::diffie_hellman(sender.to_nonzero_scalar(), p256::PublicKey::from_sec1_bytes(&to).ok()?.as_affine());
    let mut ikm = [0; 32];
    Hkdf::<Sha256>::new(Some(&bytes("secret")?), shared.raw_secret_bytes()).expand(b"Content-Encoding: auth\0", &mut ikm).ok()?;
    let context = [b"P-256\0\0\x41".as_slice(), &to, b"\0\x41", &from].concat();
    let salt = [3; 16];
    let keys = Hkdf::<Sha256>::new(Some(&salt), &ikm);
    let (mut key, mut nonce) = ([0; 16], [0; 12]);
    keys.expand(&[b"Content-Encoding: aesgcm\0", context.as_slice()].concat(), &mut key).ok()?;
    keys.expand(&[b"Content-Encoding: nonce\0", context.as_slice()].concat(), &mut nonce).ok()?;
    let plain = [vec![0, 0], content.to_string().into_bytes()].concat();
    let raw = Aes128Gcm::new_from_slice(&key).ok()?.encrypt(Nonce::from_slice(&nonce), plain.as_slice()).ok()?;
    let pair = |k: &str, v: String| Message::default().bytes(1, k).bytes(2, v).0;
    Some(packet(
        8,
        Message::default()
            .bytes(3, "sender")
            .bytes(7, pair("crypto-key", format!("dh={}", URL_SAFE.encode(from))))
            .bytes(7, pair("encryption", format!("salt={}", URL_SAFE.encode(salt))))
            .bytes(9, "0:1")
            .bytes(21, raw),
    ))
}

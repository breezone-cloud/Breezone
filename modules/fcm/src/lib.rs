//! The notifications an app receives, in real time, for the services that give their events in no
//! other way. They come through the push service of Google, as to a browser:
//!
//!   POST android.clients.google.com/checkin           → an identity {android_id, security_token}
//!   POST android.clients.google.com/c2dm/register3    → the token of a web push address
//!   POST firebaseinstallations…/installations         → an access to register with
//!   POST fcmregistrations…/registrations              → the token given to the service
//!   TLS  mtalk.google.com:5228                        → the messages (MCS), each acknowledged
//!
//! The messages are encrypted for the key made here (Web Push, `aesgcm`).

pub mod proto;
#[cfg(not(target_arch = "wasm32"))]
pub mod testing;

use aes_gcm::aead::{Aead, KeyInit};
use aes_gcm::{Aes128Gcm, Nonce};
use base64::engine::general_purpose::{GeneralPurpose, GeneralPurposeConfig, URL_SAFE, URL_SAFE_NO_PAD};
use base64::engine::DecodePaddingMode;
use base64::{alphabet, Engine};
use breezone_module_sdk::{host, json, serde_json, Error, Result, Value};
use hkdf::Hkdf;
use proto::{Field, Message};
use sha2::Sha256;

/// What tells an app to Google: public, the same in every copy of it.
pub struct App {
    /// The service, as the log names it.
    pub name: &'static str,
    pub project: &'static str,
    pub id: &'static str,
    pub key: &'static str,
}

/// The key of the web push senders that have none of their own.
const SENDER: &str = "BDOU99-h67HcA6JeFXHbSNMu7e2yNNu3RzoMj8TM4W88jITfq7ZmPvIM1Iv-4_l2LxQcYwhqby2xGpWwzjfAnG4";
const CHROME: &str = "94.0.4606.51";
const MTALK: &str = "tls://mtalk.google.com:5228";
const TIMEOUT_MS: u32 = 10_000;
const VERSION: u8 = 41;
const LARGEST: u64 = 1 << 20;
/// A question left without any answer for this long: the link is lost.
const SILENT_S: i64 = 20;
const RETRY_AT_MOST_S: i64 = 3600;

const PING: u8 = 0;
const PONG: u8 = 1;
const LOGIN: u8 = 2;
const LOGGED_IN: u8 = 3;
const CLOSE: u8 = 4;
const IQ: u8 = 7;
const DATA: u8 = 8;

const LENIENT: GeneralPurpose =
    GeneralPurpose::new(&alphabet::URL_SAFE, GeneralPurposeConfig::new().with_decode_padding_mode(DecodePaddingMode::Indifferent).with_decode_allow_trailing_bits(true));

pub fn random<const N: usize>() -> Result<[u8; N]> {
    let mut b = [0; N];
    getrandom::fill(&mut b).map_err(|e| Error::Unreachable(format!("random: {e}")))?;
    Ok(b)
}

pub fn uuid() -> Result<String> {
    let mut b: [u8; 16] = random()?;
    b[6] = b[6] & 0x0f | 0x40;
    b[8] = b[8] & 0x3f | 0x80;
    let h: String = b.iter().map(|b| format!("{b:02x}")).collect();
    Ok(format!("{}-{}-{}-{}-{}", &h[..8], &h[8..12], &h[12..16], &h[16..20], &h[20..]))
}

pub fn encode(s: &str) -> String {
    s.bytes()
        .map(|b| match b {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' => (b as char).to_string(),
            _ => format!("%{b:02X}"),
        })
        .collect()
}

pub struct Registration {
    android_id: u64,
    security_token: u64,
    key: p256::SecretKey,
    secret: [u8; 16],
    pub token: String,
}

impl Registration {
    fn load() -> Option<Self> {
        let v: Value = serde_json::from_slice(&host::store_get("push")?).ok()?;
        let bytes = |k: &str| LENIENT.decode(v[k].as_str()?).ok();
        Some(Registration {
            android_id: v["android_id"].as_u64()?,
            security_token: v["security_token"].as_u64()?,
            key: p256::SecretKey::from_slice(&bytes("key")?).ok()?,
            secret: bytes("secret")?.try_into().ok()?,
            token: v["token"].as_str()?.to_string(),
        })
    }

    fn save(&self) {
        let v = json!({
            "android_id": self.android_id,
            "security_token": self.security_token,
            "key": URL_SAFE_NO_PAD.encode(self.key.to_bytes()),
            "secret": URL_SAFE_NO_PAD.encode(self.secret),
            "token": self.token,
        });
        host::store_set("push", Some(v.to_string().as_bytes()));
    }

    fn new(app: &App) -> Result<Self> {
        let (android_id, security_token) = check_in()?;
        let key = loop {
            if let Ok(k) = p256::SecretKey::from_slice(&random::<32>()?) {
                break k;
            }
        };
        let mut r = Registration { android_id, security_token, key, secret: random()?, token: String::new() };

        let subtype = format!("wp:receiver.push.com#{}", uuid()?);
        let form = format!("app=org.chromium.linux&X-subtype={}&device={android_id}&sender={SENDER}", encode(&subtype));
        let login = format!("AidLogin {android_id}:{security_token}");
        let headers = [("Authorization", login.as_str()), ("Content-Type", "application/x-www-form-urlencoded")];
        // Google does not know an identity just given at once: « PHONE_REGISTRATION_ERROR ».
        let mut address = None;
        for attempt in 0..4 {
            if attempt > 0 {
                host::wait(1000);
            }
            let a = google("https://android.clients.google.com/c2dm/register3", &headers, form.as_bytes())?;
            address = String::from_utf8_lossy(&a).trim().strip_prefix("token=").map(str::to_string);
            if address.is_some() {
                break;
            }
        }
        let address = address.ok_or_else(|| failed("no address"))?;

        let mut fid: [u8; 17] = random()?;
        fid[0] = fid[0] & 0x0f | 0x70;
        let client = URL_SAFE.encode(json!({"heartbeats": [], "version": 2}).to_string());
        let headers = [("x-firebase-client", client.as_str()), ("x-goog-api-key", app.key), ("Content-Type", "application/json")];
        let asked = json!({"appId": app.id, "authVersion": "FIS_v2", "fid": &URL_SAFE_NO_PAD.encode(fid)[..22], "sdkVersion": "w:0.6.6"});
        let v = google(&format!("https://firebaseinstallations.googleapis.com/v1/projects/{}/installations", app.project), &headers, asked.to_string().as_bytes())?;
        let v: Value = serde_json::from_slice(&v).map_err(|_| failed("installation"))?;
        let access = v["authToken"]["token"].as_str().ok_or_else(|| failed("installation"))?;

        let headers = [("x-goog-api-key", app.key), ("x-goog-firebase-installations-auth", access), ("Content-Type", "application/json")];
        let web = json!({
            "applicationPubKey": null,
            "auth": URL_SAFE.encode(r.secret),
            "endpoint": format!("https://fcm.googleapis.com/fcm/send/{address}"),
            "p256dh": URL_SAFE.encode(public(&r.key)),
        });
        let v = google(&format!("https://fcmregistrations.googleapis.com/v1/projects/{}/registrations", app.project), &headers, json!({"web": web}).to_string().as_bytes())?;
        let v: Value = serde_json::from_slice(&v).map_err(|_| failed("registration"))?;
        r.token = v["token"].as_str().ok_or_else(|| failed("registration"))?.to_string();
        r.save();
        Ok(r)
    }

    /// The content of a message: `salt` and the key of its sender come beside it.
    pub fn open(&self, sender: &[u8], salt: &[u8], sealed: &[u8]) -> Option<Vec<u8>> {
        let theirs = p256::PublicKey::from_sec1_bytes(sender).ok()?;
        let shared = p256::ecdh::diffie_hellman(self.key.to_nonzero_scalar(), theirs.as_affine());
        let mut ikm = [0; 32];
        Hkdf::<Sha256>::new(Some(&self.secret), shared.raw_secret_bytes()).expand(b"Content-Encoding: auth\0", &mut ikm).ok()?;
        let context = [b"P-256\0\0\x41".as_slice(), &public(&self.key), b"\0\x41", sender].concat();
        let keys = Hkdf::<Sha256>::new(Some(salt), &ikm);
        let (mut key, mut nonce) = ([0; 16], [0; 12]);
        keys.expand(&[b"Content-Encoding: aesgcm\0", context.as_slice()].concat(), &mut key).ok()?;
        keys.expand(&[b"Content-Encoding: nonce\0", context.as_slice()].concat(), &mut nonce).ok()?;
        let cipher = Aes128Gcm::new_from_slice(&key).ok()?;
        let mut out = vec![];
        for (i, record) in sealed.chunks(4096 + 16).enumerate() {
            let mut n = nonce;
            for (a, b) in n[4..].iter_mut().zip((i as u64).to_be_bytes()) {
                *a ^= b;
            }
            let plain = cipher.decrypt(Nonce::from_slice(&n), record).ok()?;
            let padding = usize::from(u16::from_be_bytes(plain.get(..2)?.try_into().ok()?));
            out.extend(plain.get(2 + padding..)?);
        }
        Some(out)
    }
}

pub fn public(key: &p256::SecretKey) -> Vec<u8> {
    p256::EncodedPoint::from(key.public_key()).as_bytes().to_vec()
}

fn failed(what: &str) -> Error {
    Error::Unreachable(format!("push notifications: {what}"))
}

fn google(url: &str, headers: &[(&str, &str)], body: &[u8]) -> Result<Vec<u8>> {
    let a = host::request("POST", url, headers, Some(body), TIMEOUT_MS)?;
    if !(200..300).contains(&a.status) {
        return Err(failed(&format!("HTTP {}", a.status)));
    }
    Ok(a.body)
}

fn check_in() -> Result<(u64, u64)> {
    let chrome = Message::default().num(1, 3).bytes(2, CHROME).num(3, 1);
    let checkin = Message::default().num(12, 3).bytes(13, chrome.0);
    let asked = Message::default().bytes(4, checkin.0).num(14, 3).num(22, 0);
    let a = google("https://android.clients.google.com/checkin", &[("Content-Type", "application/x-protobuf")], &asked.0)?;
    let list = proto::fields(&a);
    match (proto::num(&list, 7), proto::num(&list, 8)) {
        (Some(id), Some(token)) if id != 0 => Ok((id, token)),
        _ => Err(failed("no identity")),
    }
}

struct Link {
    sub: u32,
    buffer: Vec<u8>,
    /// The version, told once, was read.
    greeted: bool,
    logged_in: bool,
    /// How many messages came, and how many were told received.
    count: u64,
    told: u64,
    /// When a question was asked, still without an answer.
    asked: Option<i64>,
}

impl Link {
    fn send(&self, tag: u8, message: Message) -> Result<()> {
        host::send(self.sub, &[vec![tag], proto::varint(message.0.len() as u64), message.0].concat())
    }

    /// A message that says how many were received, when it changed.
    fn receipt(&mut self) -> Message {
        if self.told == self.count {
            return Message::default();
        }
        self.told = self.count;
        Message::default().num(2, self.count)
    }

    /// The next whole message received; an error when it makes no sense.
    fn next(&mut self) -> Result<Option<(u8, Vec<u8>)>> {
        let start = usize::from(!self.greeted);
        let Some(tag) = self.buffer.get(start).copied() else { return Ok(None) };
        if !self.greeted && self.buffer[0] < 38 {
            return Err(failed("unknown version"));
        }
        let Some((len, n)) = proto::read_varint(&self.buffer[start + 1..]) else { return Ok(None) };
        if len > LARGEST {
            return Err(failed("message too long"));
        }
        let from = start + 1 + n;
        let to = from + len as usize;
        if self.buffer.len() < to {
            return Ok(None);
        }
        let body = self.buffer[from..to].to_vec();
        self.buffer.drain(..to);
        self.greeted = true;
        Ok(Some((tag, body)))
    }
}

pub struct Listener {
    app: &'static App,
    registration: Option<Registration>,
    link: Option<Link>,
    /// The messages received, told at the next login: Google does not send them again.
    received: Vec<String>,
    failures: u32,
    retry_at: i64,
}

impl Listener {
    pub fn new(app: &'static App) -> Self {
        Listener { app, registration: None, link: None, received: vec![], failures: 0, retry_at: 0 }
    }

    /// The events come: nothing else needs to be asked.
    pub fn listening(&self) -> bool {
        self.link.as_ref().is_some_and(|l| l.logged_in)
    }

    /// The token the service sends to; `None` while Google refuses one (asked again later).
    pub fn token(&mut self) -> Option<String> {
        if self.registration.is_none() {
            self.registration = Registration::load();
        }
        if self.registration.is_none() && host::now() >= self.retry_at {
            match Registration::new(self.app) {
                Ok(r) => self.registration = Some(r),
                Err(e) => self.failed(&e),
            }
        }
        self.registration.as_ref().map(|r| r.token.clone())
    }

    /// Another account: another address, that the former one does not reach.
    pub fn forget(&mut self) {
        self.close();
        host::store_set("push", None);
        *self = Listener::new(self.app);
    }

    pub fn failed(&mut self, e: &Error) {
        self.failures += 1;
        self.retry_at = host::now() + (30 << self.failures.min(7)).min(RETRY_AT_MOST_S);
        host::log(if self.failures == 1 { "warn" } else { "debug" }, &format!("{}: events not heard in real time ({e:?})", self.app.name));
    }

    pub fn close(&mut self) {
        if let Some(l) = self.link.take() {
            host::unsubscribe(l.sub);
        }
    }

    /// Keeps the link: opened when it is not, asked whether it still answers.
    pub fn keep(&mut self) {
        let now = host::now();
        if let Some(l) = &mut self.link {
            let lost = l.asked.is_some_and(|at| now - at >= SILENT_S);
            if !lost {
                if l.asked.is_some() {
                    return;
                }
                l.asked = Some(now);
                let receipt = l.receipt();
                if !l.logged_in || l.send(PING, receipt).is_ok() {
                    return;
                }
            }
            let refused = !l.logged_in;
            self.close();
            if refused {
                self.failed(&failed("no answer"));
            }
        }
        if now < self.retry_at {
            return;
        }
        if let Err(e) = self.connect() {
            self.close();
            self.failed(&e);
        }
    }

    fn connect(&mut self) -> Result<()> {
        let Some(r) = &self.registration else { return Ok(()) };
        let id = r.android_id.to_string();
        let mut login = Message::default()
            .bytes(1, CHROME)
            .bytes(2, "mcs.android.com")
            .bytes(3, &id)
            .bytes(4, &id)
            .bytes(5, r.security_token.to_string())
            .bytes(6, format!("android-{:x}", r.android_id))
            .bytes(8, Message::default().bytes(1, "new_vc").bytes(2, "1").0);
        for m in &self.received {
            login = login.bytes(10, m);
        }
        let login = login.num(12, 0).num(14, 1).num(16, 2).num(17, 1);
        let sub = host::subscribe(MTALK)?;
        self.link = Some(Link { sub, buffer: vec![], greeted: false, logged_in: false, count: 0, told: 0, asked: Some(host::now()) });
        host::send(sub, &[vec![VERSION, LOGIN], proto::varint(login.0.len() as u64), login.0].concat())
    }

    /// What arrived on the link: the notifications in it, deciphered.
    pub fn heard(&mut self, sub: u32, data: &[u8]) -> Vec<Value> {
        let mut out = vec![];
        let Some(link) = self.link.as_mut().filter(|l| l.sub == sub) else { return out };
        link.buffer.extend(data);
        link.asked = None;
        while let Some(link) = self.link.as_mut() {
            let (tag, body) = match link.next() {
                Ok(Some(m)) => m,
                Ok(None) => break,
                Err(e) => {
                    self.close();
                    self.failed(&e);
                    break;
                }
            };
            link.count += 1;
            match tag {
                LOGGED_IN if proto::bytes(&proto::fields(&body), 3).is_some() => {
                    // Google forgot this identity: another at the next attempt.
                    self.forget();
                    self.failed(&failed("login refused"));
                    break;
                }
                LOGGED_IN => {
                    link.logged_in = true;
                    self.failures = 0;
                    self.received.clear();
                }
                CLOSE => {
                    self.close();
                    break;
                }
                PING => {
                    let receipt = link.receipt();
                    let _ = link.send(PONG, receipt);
                }
                DATA => {
                    let list = proto::fields(&body);
                    if let Some(id) = proto::text(&list, 9) {
                        let ack = Message::default().num(1, 12).bytes(2, Message::default().bytes(1, &id).0);
                        let _ = link.send(IQ, Message::default().num(2, 1).bytes(3, "").bytes(7, ack.0));
                        self.received.push(id);
                    }
                    if let Some(v) = self.registration.as_ref().and_then(|r| notification(self.app, r, &list)) {
                        out.push(v);
                    }
                }
                PONG => {}
                _ => {}
            }
        }
        out
    }
}

/// `dh=…` or `salt=…` in what comes beside a message.
fn parameter(s: &str, name: &str) -> Option<Vec<u8>> {
    s.split([';', ',']).find_map(|p| p.trim().strip_prefix(name)?.strip_prefix('=')).and_then(|v| LENIENT.decode(v).ok())
}

fn notification(app: &App, r: &Registration, list: &[(u64, Field<'_>)]) -> Option<Value> {
    let beside = |name: &str| {
        list.iter().find_map(|(f, v)| match v {
            Field::Bytes(b) if *f == 7 => {
                let pair = proto::fields(b);
                (proto::text(&pair, 1)?.eq_ignore_ascii_case(name)).then(|| proto::text(&pair, 2)).flatten()
            }
            _ => None,
        })
    };
    let sender = parameter(&beside("crypto-key")?, "dh")?;
    let salt = parameter(&beside("encryption")?, "salt")?;
    let plain = r.open(&sender, &salt, proto::bytes(list, 21)?);
    if plain.is_none() {
        host::log("warn", &format!("{}: a notification cannot be read", app.name));
    }
    serde_json::from_slice(&plain?).ok()
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A message sealed by another implementation (the fixtures of `firebase-messaging`, MIT).
    #[test]
    fn a_message_sealed_elsewhere_opens() {
        let der = LENIENT
            .decode("MIGHAgEAMBMGByqGSM49AgEGCCqGSM49AwEHBG0wawIBAQQg-jTz69Lsq4oa49_5PMMkcqYFwkEGc5L-zGDwUwfY5eahRANCAATxB5t9kViOHW_BQpNCDOhvX_b8_7iXkYrlOuGOXZMmY5AV5shoM8M2TMpT2izb4OdBLqEJjZVO7EjFH9JmHLZ9")
            .unwrap();
        let r = Registration {
            android_id: 1,
            security_token: 1,
            key: p256::SecretKey::from_slice(&der[36..68]).unwrap(),
            secret: LENIENT.decode("_zGHqwp9rRP5cgzilMLvCA").unwrap().try_into().unwrap(),
            token: String::new(),
        };
        let sender = parameter("dh=BAGEFtID7WlmwzQ9pbjdRYAhfPe7Z8lA3ZGIPUh0SE3ikoY2PIrWUP0rmhpE4Kl8ImgMUDjKWrz0WmtLxORIHuw=", "dh").unwrap();
        let salt = parameter("salt=zZYXWVUTSRQ12yxwvutsrq==", "salt").unwrap();
        let sealed = base64::engine::general_purpose::STANDARD.decode("3vJvXzzGf1gF9D7eB6/ioZT+lWWstyY9B/Yjebjm7mU3YTg=").unwrap();
        assert_eq!(r.open(&sender, &salt, &sealed).unwrap(), br#"{ "foo" : "bar" }"#);
        assert!(r.open(&sender, &salt, &sealed[1..]).is_none());
    }
}

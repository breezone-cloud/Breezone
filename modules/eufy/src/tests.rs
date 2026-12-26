use super::*;
use breezone_module_fcm::testing::{google, sealed, welcome};
use breezone_module_sdk::{testing, Header};
use rsa::pkcs8::EncodePrivateKey;
use std::rc::Rc;

const MANIFEST: &str = include_str!("../manifest.json");
const NOW: i64 = 1_798_000_000;
const JPEG: [u8; 4] = [0xff, 0xd8, 0xff, 0xe0];
const DID: &str = "SECHUBA-123456-ABCDE";
const BASE: &str = "T8010N1234567890";

/// The key of Eufy's servers on the bench, once signed in.
fn theirs() -> p256::SecretKey {
    p256::SecretKey::from_slice(&[5; 32]).unwrap()
}

fn page(v: &Value) -> host::Answer {
    host::Answer { status: 200, headers: vec![Header { name: "content-type".into(), value: "application/json".into() }], body: v.to_string().into_bytes() }
}

/// An answer as `v2` gives it: encrypted for the key kept with the account.
fn secret(v: &Value) -> Value {
    let ours = host::account("eufy").unwrap()["key"].as_str().unwrap().to_string();
    let ours = p256::SecretKey::from_slice(&crypt::unhex(&ours).unwrap()).unwrap();
    let key = crypt::shared(&theirs(), &crypt::public(&ours)).unwrap();
    json!({"code": 0, "msg": "Succeed.", "data": crypt::seal(&key, &v.to_string())})
}

fn station(version: &str) -> Value {
    json!({"station_sn": BASE, "station_name": "Base", "station_model": "T8010", "main_sw_version": version, "device_type": 0, "ip_addr": "192.168.1.20", "p2p_did": DID,
        "member": {"admin_user_id": "admin1", "nick_name": "Moi"}, "params": [{"param_type": 1224, "param_value": "1"}]})
}

fn device(sn: &str, name: &str, kind: i64, params: &[(i64, &str)]) -> Value {
    let params: Vec<Value> = params.iter().map(|(k, v)| json!({"param_type": k, "param_value": v})).collect();
    json!({"device_sn": sn, "device_name": name, "device_type": kind, "station_sn": BASE, "status": 1, "params": params})
}

fn units() -> Value {
    let mut camera = device("T8114CAM", "Jardin", 8, &[(1101, "80")]);
    camera["cover_path"] = json!("https://security-app-eu.eufylife.com/cover.jpg?sig=1");
    json!([
        camera,
        device("T8210BELL", "Entrée", 7, &[(1101, "55")]),
        device("T8900DOOR", "Fenêtre", 2, &[(1550, "0"), (1101, "90")]),
        device("T8910PIR", "Couloir", 10, &[]),
        device("T8520LOCK", "Porte", 51, &[(6000, "4"), (6001, "70")]),
        device("T8960KEY", "Clavier", 11, &[]),
    ])
}

fn bench() {
    testing::reset();
    testing::set_now(NOW);
    testing::account(
        "eufy",
        &json!({"email": "me@example.com", "password": "s&cret", "country": "FR", "server_of": "FR", "server": "security-app-eu.eufylife.com", "openudid": "aa", "sn": "bb",
            "key": crypt::hex(&[7; 32]), "server_key": crypt::public(&theirs()), "access_token": "a0", "user_id": "user1", "expires_at": NOW + 900_000}),
    );
    testing::respond("POST", "/v2/house/station_list", |_, _| page(&secret(&json!([station("2.0.0.0")]))));
    testing::respond("POST", "/v2/house/device_list", |_, _| page(&secret(&units())));
    testing::answer_json("POST", "/v1/apppush/register_push_token", &json!({"code": 0}));
}

fn opened() -> Eufy {
    let e: Eufy = testing::open(json!({}), None);
    e.read().unwrap();
    e
}

fn listening() -> Eufy {
    bench();
    google();
    let e = opened();
    e.on_message(1, &welcome()).unwrap();
    e.read().unwrap();
    assert!(e.push.borrow().listening() && e.told.get());
    e
}

fn event(outer: Value, inner: &Value) -> Vec<u8> {
    use base64::Engine;
    let mut data = outer;
    data["payload"] = json!(base64::engine::general_purpose::STANDARD.encode(inner.to_string()));
    sealed(&json!({"from": "x", "data": data})).unwrap()
}

fn state(e: &Eufy, id: &str) -> State {
    e.read().unwrap().into_iter().find(|(k, _)| k == id).unwrap_or_else(|| panic!("{id}")).1
}

fn asked(what: &str) -> usize {
    testing::requests().iter().filter(|q| q.contains(what)).count()
}

fn set(option: &str) -> State {
    json!({"value": option}).as_object().cloned().unwrap()
}

#[test]
fn the_first_sign_in_asks_for_the_code_received_by_e_mail() {
    bench();
    testing::account("eufy", &json!({"email": "me@example.com", "password": "s&cret", "country": "fr"}));
    testing::answer_json("GET", "extend.eufylife.com/domain/FR", &json!({"code": 0, "data": {"domain": "security-app-eu.eufylife.com"}}));
    testing::respond("POST", "/v2/passport/login_sec", |headers, body| {
        assert!(headers.iter().all(|(k, _)| *k != "X-Auth-Token"));
        let b: Value = serde_json::from_slice(body).unwrap();
        assert!(!b.to_string().contains("s&cret"), "the password goes encrypted");
        match b["verify_code"].as_str() {
            None => page(&json!({"code": 26052, "data": {"auth_token": "half"}})),
            Some("123456") => page(
                &json!({"code": 0, "data": {"auth_token": "a1", "user_id": "user1", "token_expires_at": NOW + 900_000, "server_secret_info": {"public_key": crypt::public(&theirs())}}}),
            ),
            Some(_) => page(&json!({"code": 26050})),
        }
    });
    testing::answer_json("POST", "/v1/sms/send/verify_code", &json!({"code": 0}));
    testing::answer_json("POST", "/v1/app/trust_device/add", &json!({"code": 0}));
    let refused = |m: &str| assert!(matches!(Account::check(), Err(Error::Invalid(e)) if e == m));
    refused("Eufy has just sent a code by e-mail: type it in « Code » and connect again");
    host::account_update(&json!({"code": "000000"})).unwrap();
    refused("Eufy refuses the code: empty « Code » and connect again to receive another");
    assert_eq!(asked("/v1/sms/send"), 1, "a wrong code does not make another be sent");
    host::account_update(&json!({"code": "123456"})).unwrap();
    Account::check().unwrap();
    let kept = host::account("eufy").unwrap();
    assert!(kept.get("code").is_none_or(Value::is_null));
    assert_eq!((&kept["access_token"], asked("/trust_device/add")), (&json!("a1"), 1));
    assert_eq!(kept["shown"]["devices"], json!(["Jardin", "Entrée", "Fenêtre", "Couloir", "Porte", "Base"]));
}

#[test]
fn alone_the_module_never_makes_a_code_be_sent() {
    bench();
    host::account_update(&json!({"expires_at": NOW - 1})).unwrap();
    testing::answer_json("POST", "/v2/passport/login_sec", &json!({"code": 26052, "data": {"auth_token": "half"}}));
    let e: Eufy = testing::open(json!({}), None);
    for _ in 0..3 {
        assert!(matches!(e.read(), Err(Error::Invalid(_))));
    }
    assert_eq!((asked("/login_sec"), asked("/v1/sms/send")), (1, 0));
}

#[test]
fn each_device_shows_what_it_has() {
    bench();
    let e = opened();
    let s = testing::check(&e, MANIFEST);
    let mut references: Vec<&str> = s.keys().map(String::as_str).collect();
    references.sort_unstable();
    assert_eq!(
        references,
        ["T8010N1234567890/mode", "T8114CAM", "T8114CAM/battery", "T8210BELL", "T8210BELL/battery", "T8520LOCK/battery", "T8520LOCK/locked", "T8900DOOR", "T8910PIR"]
    );
    assert_eq!((&s["T8900DOOR"]["open"], &s["T8900DOOR"]["battery"], &s["T8910PIR"]["motion"]), (&json!(false), &json!(90.0), &json!(false)));
    let told = e.diagnostic().unwrap().to_string();
    assert!(["Jardin", BASE, "192.168", "admin1", "Moi", "1234567890"].iter().all(|w| !told.contains(w)), "{told}");
}

#[test]
fn a_ring_is_a_press_once_and_its_picture_follows() {
    let e = listening();
    let outer = json!({"type": "7", "station_sn": BASE, "device_sn": "T8210BELL", "event_time": ((NOW - 2) * 1000).to_string()});
    let picture = "https://zhixin-security-eu.s3.eu-central-1.amazonaws.com/x.jpg?sig=2";
    e.on_message(1, &event(outer.clone(), &json!({"a": 3103}))).unwrap();
    assert!(!state(&e, "T8210BELL").contains_key("image_at"));
    e.on_message(1, &event(outer, &json!({"a": 3103, "pic_url": picture}))).unwrap();
    assert_eq!(testing::presses(), [("T8210BELL".to_string(), 1, "single".to_string())]);
    assert_eq!(state(&e, "T8210BELL")["image_at"], NOW - 2);
    testing::answer("GET", "zhixin-security-eu", 200, JPEG);
    assert_eq!(e.picture("T8210BELL").unwrap().data, JPEG);
    // Too old to answer the door, then of a device of no one here.
    for (sn, t) in [("T8210BELL", NOW - 900), ("T8210ELSE", NOW)] {
        e.on_message(1, &event(json!({"station_sn": BASE, "device_sn": sn, "event_time": t * 1000}), &json!({"a": 3103}))).unwrap();
    }
    assert_eq!(testing::presses().len(), 1);
}

#[test]
fn the_events_move_the_detectors_the_lock_and_the_mode() {
    let e = listening();
    let tell = |sn: &str, inner: Value| e.on_message(1, &event(json!({"station_sn": BASE, "device_sn": sn, "event_time": NOW * 1000}), &inner)).unwrap();
    tell("T8114CAM", json!({"event_type": 3102}));
    tell("T8900DOOR", json!({"a": 3, "e": "1"}));
    tell("T8910PIR", json!({"a": 14}));
    tell("T8520LOCK", json!({"event_type": 258}));
    tell(BASE, json!({"a": 9, "arming": 63, "mode": 63}));
    assert_eq!((&state(&e, "T8114CAM")["motion"], &state(&e, "T8910PIR")["motion"]), (&json!(true), &json!(true)));
    assert_eq!((&state(&e, "T8900DOOR")["open"], &state(&e, "T8520LOCK/locked")["code"]), (&json!(true), &json!("no")));
    assert_eq!(state(&e, "T8010N1234567890/mode")["value"], "Désarmé");
    testing::set_now(NOW + 61);
    assert_eq!(state(&e, "T8114CAM")["motion"], false);
}

#[test]
fn another_account_starts_from_nothing() {
    let e = listening();
    e.on_message(1, &event(json!({"station_sn": BASE, "device_sn": "T8114CAM", "event_time": NOW * 1000}), &json!({"a": 3101}))).unwrap();
    assert!(state(&e, "T8114CAM").contains_key("last_event"));
    let old = host::store_get("push").unwrap();
    host::account_update(&json!({"user_id": "user2"})).unwrap();
    testing::set_now(NOW + LISTENING_S);
    assert!(!state(&e, "T8114CAM").contains_key("last_event"));
    assert_ne!(host::store_get("push").unwrap(), old);
}

type Noted = RefCell<Vec<(u16, Vec<u8>)>>;

/// A base on the bench: it answers from another port, gives a key only Eufy's servers can open,
/// and notes the commands it understands. `code`: what it says of a change.
fn base(code: i32) -> Rc<Noted> {
    let prime = |hex: &[u8]| rsa::BigUint::parse_bytes(hex, 16).unwrap();
    // Made for this test only.
    let primes = [
        prime(b"d72748598b1ede7ac84a3c8f2ce4fd9b769935b1ccaada09071e45b4189aee3111b15df523e214576bfd1d50fde450cb6810a8d04f1b571c7eb211f32d7f8335"),
        prime(b"e7badb2f34ff8a8f74ce83da449ff3a8d5651f78f67b90a96fc86e668256307655e93d843eac886019a6b21f9fb52e9a1bc5613f29a8c1cd9fcd3fa44b982b25"),
    ];
    let [p, q] = primes;
    let private = rsa::RsaPrivateKey::from_p_q(p, q, rsa::BigUint::from(65_537u32)).unwrap();
    let pem = private.to_pkcs8_der().unwrap();
    let pem = {
        use base64::Engine;
        format!("-----BEGIN PRIVATE KEY-----\n{}\n-----END PRIVATE KEY-----", base64::engine::general_purpose::STANDARD.encode(pem.as_bytes()))
    };
    testing::respond("POST", "/v2/app/cipher/get_ciphers", move |_, body| {
        assert_eq!(serde_json::from_slice::<Value>(body).unwrap()["cipher_ids"], json!([3]));
        page(&secret(&json!([{"cipher_id": 3, "private_key": pem}])))
    });
    let session = *b"0123456789abcdef";
    let sealed = private.to_public_key().encrypt(&mut Dice(1), rsa::Pkcs1v15Encrypt, &session).unwrap();
    let done = Rc::new(Noted::default());
    let noted = Rc::clone(&done);
    testing::answer_sent(move |_, sent| {
        let (to, m) = host::from(sent).unwrap();
        let back = |kind: u8, body: &[u8]| [&[192, 168, 1, 20, 0x40, 0x01, 0xf1, kind][..], &(body.len() as u16).to_be_bytes(), body].concat();
        let id = [&b"SECHUBA\0"[..], &123_456u32.to_be_bytes(), b"ABCDE\0\0\0"].concat();
        match m[1] {
            // Asked three ways, it answers one.
            0x30 if to.ip().octets() == [192, 168, 1, 20] => vec![[&[192, 168, 1, 21, 0x40, 0x02, 0xf1, 0x41, 0, 20][..], &[1; 20]].concat(), back(0x41, &id)],
            0x41 => {
                assert_eq!((to.port(), &m[4..24]), (0x4001, &id[..]));
                vec![back(0x42, &id)]
            }
            0xd0 => {
                let command = u16::from_le_bytes([m[12], m[13]]);
                let (level, data) = (m[21], &m[24..]);
                let plain = if level == 0 { data.to_vec() } else { crypt::unblock(&session, data) };
                noted.borrow_mut().push((command, plain));
                let piece = |stream: u8, n: u16, kind: u8, data: &[u8]| {
                    let head = [&b"XZYH"[..], &command.to_le_bytes(), &(data.len() as u32).to_le_bytes(), &[0, 0, 255, 0, kind, 0]].concat();
                    let all = [head, data.to_vec()].concat();
                    // Cut in two datagrams.
                    let (a, b) = all.split_at(20);
                    let part = |n: u16, d: &[u8]| back(0xd0, &[&[0xd1, stream][..], &n.to_be_bytes(), d].concat());
                    vec![part(n, a), part(n, a), part(n + 1, b)]
                };
                let receipt = back(0xd1, &[0xd1, 0, 0, 1, m[6], m[7]]);
                let answer = if command == 1100 { piece(2, 0, 0, &[&[3, 0, 0, 0][..], &sealed].concat()) } else { piece(0, 0, 1, &[&code.to_le_bytes()[..], &[0; 8]].concat()) };
                [vec![back(0xe0, &[]), receipt], answer].concat()
            }
            _ => vec![],
        }
    });
    done
}

/// Not for a secret: always the same draw.
struct Dice(u8);

impl rsa::rand_core::RngCore for Dice {
    fn next_u32(&mut self) -> u32 {
        rsa::rand_core::impls::next_u32_via_fill(self)
    }
    fn next_u64(&mut self) -> u64 {
        rsa::rand_core::impls::next_u64_via_fill(self)
    }
    fn fill_bytes(&mut self, dest: &mut [u8]) {
        for b in dest {
            self.0 = self.0.wrapping_mul(141).wrapping_add(59);
            *b = self.0;
        }
    }
    fn try_fill_bytes(&mut self, dest: &mut [u8]) -> std::result::Result<(), rsa::rand_core::Error> {
        self.fill_bytes(dest);
        Ok(())
    }
}

impl rsa::rand_core::CryptoRng for Dice {}

#[test]
fn the_mode_is_changed_on_the_base_itself() {
    bench();
    let done = base(0);
    let e = opened();
    e.act("T8010N1234567890/mode", "generic.select", "set", &set("Absent")).unwrap();
    let told = done.borrow().clone();
    let (command, content) = &told[1];
    assert_eq!((told.len(), told[0].0, *command), (2, 1100, 1224));
    assert_eq!((&content[..4], &content[4..10], content[10]), (&[0, 0, 0, 0][..], &b"admin1"[..], 0));
    assert_eq!(state(&e, "T8010N1234567890/mode")["value"], "Absent");
    assert!(e.act("T8010N1234567890/mode", "generic.select", "set", &set("Nulle part")).is_err());
    assert!(e.act("T8520LOCK/locked", "generic.switch", "set", &set("Absent")).is_err());
}

#[test]
fn a_base_of_today_takes_the_mode_as_json() {
    bench();
    testing::respond("POST", "/v2/house/station_list", |_, _| page(&secret(&json!([station("3.4.1.0")]))));
    let done = base(0);
    opened().act("T8010N1234567890/mode", "generic.select", "set", &set("Désarmé")).unwrap();
    let (command, content) = done.borrow()[1].clone();
    let content: Value = serde_json::from_slice(content.split(|b| *b == 0).next().unwrap()).unwrap();
    assert_eq!((command, &content["cmd"], &content["payload"]["mode_type"], &content["account_id"]), (1350, &json!(1224), &json!(63), &json!("admin1")));
}

#[test]
fn a_base_that_refuses_or_is_away_is_said() {
    bench();
    base(-125);
    let e = opened();
    let r = e.act("T8010N1234567890/mode", "generic.select", "set", &set("Absent"));
    assert!(matches!(&r, Err(Error::Invalid(m)) if m.contains("administrator")), "{r:?}");
    testing::answer_sent(|_, _| vec![]);
    let r = e.act("T8010N1234567890/mode", "generic.select", "set", &set("Absent"));
    assert!(matches!(&r, Err(Error::Unreachable(m)) if m == "the Eufy base does not answer on the local network"), "{r:?}");
    assert_eq!(state(&e, "T8010N1234567890/mode")["value"], "Maison");
}

#[test]
fn the_beginning_of_a_picture_is_decrypted() {
    let code = "1234567890";
    let key = crypt::picture_key(BASE, DID, code).unwrap();
    let clear: Vec<u8> = (0..400u16).map(|n| n as u8).collect();
    let sealed = [b"eufysecurity:", BASE.as_bytes(), b":", code.as_bytes(), b":", &crypt::blocks(&key, &clear[..256]), &clear[256..]].concat();
    assert_eq!(crypt::picture(DID, sealed), Some(clear));
    assert_eq!(crypt::picture(DID, JPEG.to_vec()), Some(JPEG.to_vec()));
    assert_eq!(crypt::picture(DID, b"v2_eufysecurity:x".to_vec()), None);
}

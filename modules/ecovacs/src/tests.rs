use super::*;
use aes_gcm::aead::{Aead, KeyInit};
use breezone_module_sdk::host::Answer;
use breezone_module_sdk::testing;
use std::rc::Rc;

const MANIFEST: &str = include_str!("../manifest.json");

fn ok(v: Value) -> Answer {
    Answer { status: 200, headers: vec![], body: v.to_string().into_bytes() }
}

fn query_of(url: &str, key: &str) -> Option<String> {
    url.split_once('?')?.1.split('&').find_map(|p| p.strip_prefix(&format!("{key}=")).map(str::to_string))
}

#[test]
fn the_manifest_is_valid() {
    let m: Value = serde_json::from_str(MANIFEST).unwrap();
    assert_eq!(m["id"], "ecovacs");
    assert_eq!(m["provides"]["traits"], json!(["vacuum@1.0"]));
}

#[test]
fn signed_as_the_app_does() {
    let mut p = pairs(&[("account", "a@b.fr"), ("password", "x"), ("requestId", "r"), ("authTimespan", "1000"), ("authTimeZone", "GMT-8")]);
    sign(&mut p, &pairs(&[("lang", "EN"), ("country", "fr")]), CLIENT_KEY, CLIENT_SECRET);
    // Computed apart with Python: md5 of the key, the sorted parameters and the secret.
    assert!(p.contains(&("authSign".into(), "31b975c9eea63b39707c491c7af62f06".into())));
    assert!(p.contains(&("authAppkey".into(), CLIENT_KEY.into())));
}

#[test]
fn the_servers_of_each_country() {
    let c = |country: &str| Cloud { country: country.into(), device_id: "d".into() };
    assert_eq!(c("FR").portal_url(), "https://portal-eu.ecouser.net");
    assert_eq!(c("US").portal_url(), "https://portal-na.ecouser.net");
    assert_eq!(c("JP").portal_url(), "https://portal-as.ecouser.net");
    assert_eq!(c("AU").portal_url(), "https://portal-ww.ecouser.net");
    assert_eq!(c("CN").portal_url(), "https://portal.ecouser.net");
    assert_eq!(c("GB").gl("api"), "https://gl-uk-api.ecovacs.com");
    assert_eq!(c("CN").gl("openapi"), "https://gl-cn-openapi.ecovacs.cn");
}

// ---------------------------------------------------------------- the cloud

/// A secret key of P-256 the fake Ecovacs encrypts with, and its public key as DER.
fn p256_key() -> (p256::SecretKey, Vec<u8>) {
    let secret = p256::SecretKey::from_slice(&[9u8; 32]).unwrap();
    let point = p256::EncodedPoint::from(secret.public_key());
    let mut der = hex_decode("3059301306072a8648ce3d020106082a8648ce3d030107034200");
    der.extend_from_slice(point.as_bytes());
    (secret, der)
}

fn hex_decode(s: &str) -> Vec<u8> {
    (0..s.len()).step_by(2).map(|i| u8::from_str_radix(&s[i..i + 2], 16).unwrap()).collect()
}

fn url_decode(s: &str) -> String {
    let b = s.as_bytes();
    let mut out = vec![];
    let mut i = 0;
    while i < b.len() {
        if b[i] == b'%' {
            out.push(u8::from_str_radix(&s[i + 1..i + 3], 16).unwrap());
            i += 3;
        } else {
            out.push(b[i]);
            i += 1;
        }
    }
    String::from_utf8(out).unwrap()
}

/// What ECIES gives back with the secret key.
fn ecies_open(secret: &p256::SecretKey, sealed: &[u8]) -> Vec<u8> {
    let public = p256::PublicKey::from_sec1_bytes(&sealed[..65]).unwrap();
    let shared = p256::ecdh::diffie_hellman(secret.to_nonzero_scalar(), public.as_affine());
    let mut k = [0u8; 32];
    shared.extract::<sha2::Sha256>(None).expand(&sealed[..65], &mut k).unwrap();
    let cipher = aes_gcm::Aes256Gcm::new_from_slice(&k).unwrap();
    cipher.decrypt(aes_gcm::Nonce::from_slice(&sealed[65..77]), &sealed[77..]).unwrap()
}

#[test]
fn the_e_mail_is_encrypted_with_the_key_ecovacs_gives() {
    let (secret, der) = p256_key();
    let sealed = crypt::encrypt(&der, b"a@b.fr").unwrap();
    assert_eq!(ecies_open(&secret, &sealed), b"a@b.fr");
    use rsa::pkcs8::EncodePublicKey;
    let private = rsa::RsaPrivateKey::new(&mut crypt::Rng, 1024).unwrap();
    let der = private.to_public_key().to_public_key_der().unwrap();
    let sealed = crypt::encrypt(der.as_bytes(), b"a@b.fr").unwrap();
    assert_eq!(private.decrypt(rsa::Pkcs1v15Encrypt, &sealed).unwrap(), b"a@b.fr");
    assert!(crypt::encrypt(b"not a key", b"a@b.fr").is_err());
}

fn devices() -> Value {
    json!({"result": "ok", "devices": [
        {"did": "r1", "class": "newer1", "resource": "res1", "company": "eco-ng", "nick": "Salon", "deviceName": "DEEBOT X1"},
        {"did": "r2", "class": "older1", "resource": "res2", "company": "eco-ng", "nick": "", "deviceName": "DEEBOT N8"},
        {"did": "m1", "class": "goat", "resource": "res3", "company": "eco-ng", "nick": "Tondeuse", "deviceName": "GOAT G1"},
        {"did": "x1", "class": "ls1ok3", "resource": "res4", "company": "eco-legacy", "nick": "Vieux", "deviceName": "DEEBOT 900"},
        {"did": "n1", "class": "noname", "resource": "res5", "company": "eco-ng", "nick": "Inconnu"}
    ]})
}

/// The cloud of Ecovacs: the password `secret`, the code `123456`.
fn cloud(confirm: bool) {
    let confirmed = Rc::new(std::cell::Cell::new(!confirm));
    let c = confirmed.clone();
    testing::respond("GET", "/user/login", move |_, _| {
        if c.get() {
            ok(json!({"code": "0000", "data": {"accessToken": "acc", "uid": "u1"}}))
        } else {
            ok(json!({"code": "1013", "msg": "verify device"}))
        }
    });
    let (_, der) = p256_key();
    let value = json!({"publicKey": STANDARD.encode(&der)}).to_string();
    testing::answer_json("GET", "/common/getConfig", &json!({"code": "0000", "data": [{"key": "PUBLIC.KEY.CONFIG", "value": value}]}));
    testing::answer_json("GET", "/user/sendEmailVerifyCode", &json!({"code": "0000", "data": {"verifyId": "v"}}));
    testing::answer_json("GET", "/user/verifyDevice", &json!({"code": "0000", "data": {"accessToken": "acc", "uid": "u1"}}));
    testing::answer_json("GET", "/v1/global/auth/getAuthCode", &json!({"code": "0000", "data": {"authCode": "ac"}}));
    testing::respond("POST", "/api/users/user.do", |_, body| {
        let b: Value = serde_json::from_slice(body).unwrap();
        match b["todo"].as_str() {
            Some("loginByItToken") => {
                assert_eq!((b["token"].as_str(), b["userId"].as_str(), b["country"].as_str()), (Some("ac"), Some("u1"), Some("FR")));
                ok(json!({"result": "ok", "token": "portal", "userId": "u1", "last": "604800000"}))
            }
            Some("GetDeviceList") => {
                assert_eq!(b["auth"]["token"], "portal");
                ok(devices())
            }
            _ => ok(json!({"result": "fail"})),
        }
    });
    testing::answer_json("POST", "/api/appsvr/app.do", &json!({"result": "ok", "devices": []}));
}

fn count(part: &str) -> usize {
    testing::requests().iter().filter(|r| r.contains(part)).count()
}

#[test]
fn the_account_gives_its_robots_and_keeps_no_password() {
    testing::reset();
    cloud(false);
    testing::account("ecovacs", &json!({"email": "a@b.fr", "password": "secret"}));
    Account::check().unwrap();
    let login = testing::requests().into_iter().find(|r| r.contains("/user/login")).unwrap();
    assert!(login.contains("gl-fr-api.ecovacs.com/v1/private/fr/EN/"), "{login}");
    assert_eq!(query_of(&login, "password").unwrap(), md5_hex(b"secret"));
    let a = host::account("ecovacs").unwrap();
    assert_eq!(a["password"], Value::Null);
    assert_eq!(a["password_md5"], md5_hex(b"secret"));
    assert_eq!(a["access_token"], "acc");
    assert_eq!(a["devices"]["r1"], json!({"name": "Salon", "model": "DEEBOT X1", "class": "newer1", "resource": "res1"}));
    assert_eq!(a["devices"]["r2"]["name"], "DEEBOT N8");
    assert_eq!(a["shown"], json!({"devices": ["Salon", "DEEBOT N8"], "not_handled": ["Tondeuse", "Inconnu", "Vieux"]}));
    // Checked again: the account's token is kept, no new sign-in.
    Account::check().unwrap();
    assert_eq!(count("/user/login"), 1);
    // The token no longer taken: the password's MD5 signs in again.
    testing::answer_json("GET", "/v1/global/auth/getAuthCode", &json!({"code": "1005", "msg": "token expired"}));
    assert!(Account::check().is_err());
    assert_eq!(count("/user/login"), 2);
}

#[test]
fn a_new_device_is_confirmed_with_the_code_e_mailed() {
    testing::reset();
    cloud(true);
    testing::account("ecovacs", &json!({"email": "a@b.fr", "password": "secret", "country": "fr"}));
    assert!(matches!(Account::check(), Err(Error::Invalid(m)) if m.contains("« Code »")));
    let sent = testing::requests().into_iter().find(|r| r.contains("/user/sendEmailVerifyCode")).unwrap();
    let sealed = STANDARD.decode(url_decode(&query_of(&sent, "encryptEmail").unwrap())).unwrap();
    assert_eq!(ecies_open(&p256_key().0, &sealed), b"a@b.fr");
    let a = host::account("ecovacs").unwrap();
    assert_eq!((a["password"].clone(), a["resume"].clone()), (Value::Null, json!(true)));
    let device_id = a["device_id"].as_str().unwrap().to_string();
    // The code, with the same device id as the sign-in.
    testing::account(
        "ecovacs",
        &json!({"email": "a@b.fr", "country": "fr", "password": "secret", "code": "123456", "password_md5": a["password_md5"], "device_id": device_id, "email_used": "a@b.fr", "country_used": "FR"}),
    );
    Account::check().unwrap();
    let verify = testing::requests().into_iter().find(|r| r.contains("/user/verifyDevice")).unwrap();
    assert!(verify.contains(&device_id) && query_of(&verify, "verifyCode").as_deref() == Some("123456"), "{verify}");
    let a = host::account("ecovacs").unwrap();
    assert_eq!((a["code"].clone(), a["device_id"].clone()), (Value::Null, json!(device_id)));
    assert!(a["devices"]["r1"].is_object());
}

#[test]
fn what_the_account_refuses_says_so() {
    testing::reset();
    cloud(false);
    testing::respond("GET", "/user/login", |_, _| ok(json!({"code": "1010", "msg": "wrong password"})));
    testing::account("ecovacs", &json!({"email": "a@b.fr", "password": "bad"}));
    assert!(matches!(Account::check(), Err(Error::Invalid(m)) if m.contains("mot de passe refusé")));
    testing::account("ecovacs", &json!({"email": "a@b.fr"}));
    assert!(matches!(Account::check(), Err(Error::Invalid(m)) if m.contains("mot de passe")));
    testing::reset();
    cloud(true);
    testing::answer_json("GET", "/user/verifyDevice", &json!({"code": "1012", "msg": "wrong code"}));
    testing::account("ecovacs", &json!({"email": "a@b.fr", "code": "000000"}));
    assert!(matches!(Account::check(), Err(Error::Invalid(m)) if m.contains("code d'Ecovacs est refusé")));
}

// ---------------------------------------------------------------- the robots

/// A robot behind the portal: answers the commands, records them with their data.
struct Fake {
    got: Vec<(String, String, Value)>,
    data: BTreeMap<&'static str, Value>,
    session_refused: bool,
    /// The commands a robot does not know, and how it says so.
    unknown: Vec<(&'static str, &'static str, Value)>,
}

/// The ways a robot may refuse a command it does not know: by the portal, or in its answer.
fn by_portal() -> Value {
    json!({"ret": "fail", "errno": 500, "error": "unknown command"})
}

fn by_robot() -> Value {
    json!({"ret": "ok", "resp": {"body": {"code": 20012, "msg": "unknown"}}})
}

fn robots() -> Rc<RefCell<Fake>> {
    let mut data = BTreeMap::new();
    data.insert("getCleanInfo_V2", json!({"state": "clean", "trigger": "app", "cleanState": {"motionState": "working", "content": {"type": "auto"}}}));
    data.insert("getCleanInfo", json!({"state": "idle"}));
    data.insert("getChargeState", json!({"isCharging": 0}));
    data.insert("getBattery", json!({"value": 76}));
    data.insert("getError", json!({"code": [0]}));
    data.insert("getSpeed", json!({"speed": 1}));
    data.insert("getStats", json!({"area": 23, "time": 1260, "type": "auto"}));
    let fake = Rc::new(RefCell::new(Fake { got: vec![], data, session_refused: false, unknown: vec![("r2", "getCleanInfo_V2", by_portal()), ("r2", "clean_V2", by_robot())] }));
    let f = fake.clone();
    testing::respond("POST", "/api/iot/devmanager.do", move |_, body| {
        let mut f = f.borrow_mut();
        let b: Value = serde_json::from_slice(body).unwrap();
        if f.session_refused && b["auth"]["token"] == "portal" {
            return ok(json!({"ret": "fail", "errno": 3, "error": "auth error"}));
        }
        let name = b["cmdName"].as_str().unwrap().to_string();
        let did = b["toId"].as_str().unwrap();
        f.got.push((did.to_string(), name.clone(), b["payload"]["body"]["data"].clone()));
        if let Some((_, _, answer)) = f.unknown.iter().find(|(r, n, _)| *r == did && *n == name) {
            return ok(answer.clone());
        }
        let data = f.data.get(name.as_str()).cloned().unwrap_or(Value::Null);
        ok(json!({"ret": "ok", "resp": {"header": {}, "body": {"code": 0, "msg": "ok", "data": data}}}))
    });
    testing::answer_json("GET", "/v1/global/auth/getAuthCode", &json!({"code": "0000", "data": {"authCode": "ac"}}));
    testing::answer_json("POST", "/api/users/user.do", &json!({"result": "ok", "token": "renewed", "userId": "u1", "last": "604800000"}));
    fake
}

fn account(uid: &str) {
    testing::account(
        "ecovacs",
        &json!({"email": "a@b.fr", "uid": uid, "access_token": "acc", "device_id": "0123456789abcdef0123456789abcdef", "country_used": "FR",
        "portal": {"token": "portal", "user_id": uid, "expires": host::now() + 3600},
        "devices": {
            "r1": {"name": "Salon", "model": "DEEBOT X1", "class": "newer1", "resource": "res1"},
            "r2": {"name": "Étage", "model": "DEEBOT N8", "class": "older1", "resource": "res2"}
        }}),
    );
}

fn params(v: Value) -> State {
    v.as_object().unwrap().clone()
}

#[test]
fn the_robots_are_read_and_driven() {
    testing::reset();
    let fake = robots();
    account("u1");
    let b: Ecovacs = testing::open(json!({}), None);
    let d = b.describe().unwrap();
    assert_eq!(d.devices.len(), 2);
    let read = b.read().unwrap();
    let s = &read.iter().find(|(r, _)| r == "r1").unwrap().1;
    assert_eq!(s["status"], "cleaning");
    assert_eq!(s["battery"], 76);
    assert_eq!(s["fan_speed"], "max");
    assert_eq!(s["fan_speeds"], json!(["quiet", "standard", "max", "max_plus"]));
    assert_eq!((s["area"].clone(), s["duration"].clone()), (json!(23.0), json!(21)));
    assert!(s.get("error").is_none());
    assert_eq!(read.iter().find(|(r, _)| r == "r2").unwrap().1["status"], "idle");
    let devmanager = testing::requests().into_iter().find(|r| r.contains("devmanager.do")).unwrap();
    assert!(devmanager.contains("portal-eu.ecouser.net") && devmanager.contains("mid=newer1") && devmanager.contains("u=u1"), "{devmanager}");

    fake.borrow_mut().got.clear();
    b.act("r1", TRAIT, "pause", &Map::new()).unwrap();
    b.act("r2", TRAIT, "start", &Map::new()).unwrap();
    b.act("r1", TRAIT, "dock", &Map::new()).unwrap();
    b.act("r1", TRAIT, "locate", &Map::new()).unwrap();
    b.act("r1", TRAIT, "set", &params(json!({"fan_speed": "quiet"}))).unwrap();
    assert!(b.act("r1", TRAIT, "set", &params(json!({"fan_speed": "turbo"}))).is_err());
    let got: Vec<(String, String, Value)> = fake.borrow().got.clone();
    assert_eq!(
        got,
        vec![
            ("r1".into(), "clean_V2".into(), json!({"act": "pause", "content": {"type": ""}})),
            ("r2".into(), "clean_V2".into(), json!({"act": "start", "content": {"type": "auto"}})),
            ("r2".into(), "clean".into(), json!({"act": "start", "type": "auto"})),
            ("r1".into(), "charge".into(), json!({"act": "go"})),
            ("r1".into(), "playSound".into(), json!({"count": 1, "sid": 30})),
            ("r1".into(), "setSpeed".into(), json!({"speed": 1000})),
        ]
    );
    // Paused: « start » resumes.
    fake.borrow_mut().data.insert("getCleanInfo_V2", json!({"state": "clean", "cleanState": {"motionState": "pause"}}));
    b.read().unwrap();
    b.act("r1", TRAIT, "start", &Map::new()).unwrap();
    assert_eq!(fake.borrow().got.last().unwrap().2, json!({"act": "resume", "content": {}}));
}

/// The names of the commands a robot got, then forgotten.
fn names(fake: &Rc<RefCell<Fake>>, did: &str) -> Vec<String> {
    let mut f = fake.borrow_mut();
    let n = f.got.iter().filter(|(r, n, _)| r == did && n.to_lowercase().contains("clean")).map(|(_, n, _)| n.clone()).collect();
    f.got.clear();
    n
}

#[test]
fn each_robot_is_asked_once_which_commands_it_takes() {
    testing::reset();
    let fake = robots();
    account("u1");
    let b: Ecovacs = testing::open(json!({}), None);
    b.read().unwrap();
    assert_eq!(names(&fake, "r2"), ["getCleanInfo_V2", "getCleanInfo"]);
    b.read().unwrap();
    assert_eq!(names(&fake, "r2"), ["getCleanInfo"]);
    b.act("r2", TRAIT, "start", &Map::new()).unwrap();
    assert_eq!(names(&fake, "r2"), ["clean_V2", "clean"]);
    b.act("r2", TRAIT, "stop", &Map::new()).unwrap();
    assert_eq!(names(&fake, "r2"), ["clean"]);
    let d = b.diagnostic().unwrap();
    assert_eq!(d["robots"][1], json!({"model": "DEEBOT N8", "class": "older1", "getCleanInfo_V2": false, "clean_V2": false}));

    // Between the two: `clean_V2` with the older state.
    fake.borrow_mut().unknown = vec![("r2", "getCleanInfo_V2", by_robot())];
    let b: Ecovacs = testing::open(json!({}), None);
    b.act("r2", TRAIT, "start", &Map::new()).unwrap();
    assert_eq!(names(&fake, "r2"), ["getCleanInfo_V2", "getCleanInfo", "clean_V2"]);
    b.act("r2", TRAIT, "stop", &Map::new()).unwrap();
    assert_eq!(names(&fake, "r2"), ["clean_V2"]);
    // An answer without a state is not one either.
    fake.borrow_mut().unknown = vec![("r2", "getCleanInfo_V2", json!({"ret": "ok", "resp": {"body": {"code": 0, "data": {}}}}))];
    let b: Ecovacs = testing::open(json!({}), None);
    assert_eq!(b.read().unwrap().len(), 2);
    assert_eq!(names(&fake, "r2"), ["getCleanInfo_V2", "getCleanInfo"]);
}

#[test]
fn a_robot_offline_teaches_nothing() {
    testing::reset();
    let fake = robots();
    account("u1");
    let offline = json!({"ret": "fail", "errno": 4200, "error": "endpoint offline"});
    fake.borrow_mut().unknown = vec![("r1", "getCleanInfo_V2", offline.clone()), ("r1", "clean_V2", offline)];
    let b: Ecovacs = testing::open(json!({}), None);
    assert_eq!(b.read().unwrap().len(), 1);
    assert_eq!(names(&fake, "r1"), ["getCleanInfo_V2"], "the older command is not tried");
    assert!(b.act("r1", TRAIT, "start", &Map::new()).is_err());
    assert_eq!(names(&fake, "r1"), ["getCleanInfo_V2"], "nothing started");
    // Back: found then.
    fake.borrow_mut().unknown.clear();
    b.act("r1", TRAIT, "start", &Map::new()).unwrap();
    assert_eq!(names(&fake, "r1"), ["getCleanInfo_V2", "clean_V2"]);
    // A command it no longer takes: asked again from the start at the next reading.
    fake.borrow_mut().unknown = vec![("r1", "getCleanInfo_V2", by_robot())];
    assert_eq!(b.read().unwrap().len(), 1);
    fake.borrow_mut().got.clear();
    assert_eq!(b.read().unwrap().len(), 2);
    assert_eq!(names(&fake, "r1"), ["getCleanInfo_V2", "getCleanInfo"]);
}

#[test]
fn a_session_refused_is_made_again_from_the_account() {
    testing::reset();
    let fake = robots();
    fake.borrow_mut().session_refused = true;
    account("u1");
    let b: Ecovacs = testing::open(json!({}), None);
    assert_eq!(b.read().unwrap().len(), 2);
    assert_eq!(count("getAuthCode"), 1, "made once, then kept");
}

#[test]
fn nothing_leaks_between_installations() {
    testing::reset();
    let fake = robots();
    account("u1");
    let b: Ecovacs = testing::open(json!({}), None);
    // A robot of another account is not driven.
    assert!(b.act("other", TRAIT, "start", &Map::new()).is_err());
    assert!(fake.borrow().got.is_empty());
    // A session made for one account is not used by another.
    fake.borrow_mut().session_refused = true;
    b.read().unwrap();
    assert!(b.portal.borrow().as_ref().is_some_and(|(u, _)| u == "u1"));
    fake.borrow_mut().session_refused = false;
    testing::account(
        "ecovacs",
        &json!({"email": "c@d.fr", "uid": "u2", "access_token": "acc2", "device_id": "fedcba9876543210fedcba9876543210", "country_used": "FR",
            "portal": {"token": "portal2", "user_id": "u2", "expires": host::now() + 3600},
            "devices": {"r9": {"name": "Autre", "class": "newer1", "resource": "res9"}}}),
    );
    fake.borrow_mut().got.clear();
    let read = b.read().unwrap();
    assert_eq!(read.iter().map(|(r, _)| r.as_str()).collect::<Vec<_>>(), ["r9"]);
    assert!(fake.borrow().got.iter().all(|(r, _, _)| r == "r9"));
    assert!(b.act("r1", TRAIT, "start", &Map::new()).is_err());
}

#[test]
fn states_and_commands() {
    let r = |info: Value, charge: Value, error: Value| Reading { info, charge, error, ..Default::default() };
    assert_eq!(status_of(&r(json!({"state": "idle"}), json!({"isCharging": 1}), json!({"code": [0]}))), "docked");
    assert_eq!(status_of(&r(json!({"state": "idle"}), json!({"isCharging": 0}), json!({"code": []}))), "idle");
    assert_eq!(status_of(&r(json!({"state": "goCharging"}), Value::Null, Value::Null)), "returning");
    assert_eq!(status_of(&r(json!({"state": "clean", "cleanState": {"motionState": "goCharging"}}), Value::Null, Value::Null)), "returning");
    assert_eq!(status_of(&r(json!({"state": "idle", "trigger": "alert"}), Value::Null, Value::Null)), "error");
    let s = state_of(&r(json!({"state": "idle"}), Value::Null, json!({"code": [0, 105]})));
    assert_eq!((s["status"].clone(), s["error"].clone(), s["error_code"].clone()), (json!("error"), json!("trapped"), json!(105)));
    assert_eq!(state_of(&r(Value::Null, Value::Null, json!({"code": [777]})))["error"], "other");
    assert!(state_of(&r(Value::Null, Value::Null, json!({"code": [100]}))).get("error").is_none());
    assert_eq!(command_of("stop", &Map::new(), false, false).unwrap(), ("clean", json!({"act": "stop"})));
    assert_eq!(command_of("start", &Map::new(), true, false).unwrap(), ("clean_V2", json!({"act": "start", "content": {"type": "auto"}})));
    assert_eq!(command_of("start", &Map::new(), false, true).unwrap(), ("clean", json!({"act": "resume"})));
    assert!(command_of("fly", &Map::new(), false, false).is_err());
}

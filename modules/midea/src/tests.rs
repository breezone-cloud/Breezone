use super::*;
use breezone_module_sdk::testing;
use sha2::{Digest, Sha256};
use std::rc::Rc;

const MANIFEST: &str = include_str!("../manifest.json");
/// Answers recorded from real units (the tests of `msmart-ng`).
const FOUND_V2: &str = "5a5a011178007a8000000000000000000000000060ca0000000e0000000000000000000001000000c08651cb1b88a167bdcf7d37534ef81312d39429bf9b2673f200b635fae369a560fa9655eab8344be22b1e3b024ef5dfd392dc3db64dbffb6a66fb9cd5ec87a78000cd9043833b9f76991e8af29f3496";
const FOUND_V3: &str = "837000c8200f00005a5a0111b8007a800000000061433702060817143daa00000086000000000000000001800000000041c7129527bc03ee009284a90c2fbd2f179764ac35b55e7fb0e4ab0de9298fa1a5ca328046c603fb1ab60079d550d03546b605180127fdb5bb33a105f5206b5f008bffba2bae272aa0c96d56b45c4afa33f826a0a4215d1dd87956a267d2dbd34bdfb3e16e33d88768cc4c3d0658937d0bb19369bf0317b24d3a4de9e6a13106f7ceb5acc6651ce53d684a32ce34dc3a4fbe0d4139de99cc88a0285e14657045";
/// 21 °C asked, 22 °C in the room, on, cooling.
const STATE: &str = "aa22ac00000000000303c0014566000000300010045cff2070000000000000008bed19";
const ID_V3: u64 = 147_334_558_165_565;
const TOKEN: [u8; 64] = [7; 64];
const KEY: [u8; 32] = [9; 32];

#[test]
fn the_units_say_who_they_are() {
    let u = packet::unit(&bytes(FOUND_V2)).unwrap();
    assert_eq!(u, packet::Unit { id: 15_393_162_840_672, port: 6444, serial: "000000P0000000Q1F0C9D153F7B40000".into(), kind: 0xac, v3: false });
    let u = packet::unit(&bytes(FOUND_V3)).unwrap();
    assert_eq!(u, packet::Unit { id: ID_V3, port: 6444, serial: "000000P0000000Q1B88C29C963BA0000".into(), kind: 0xac, v3: true });
    assert_eq!(packet::unit(b"<xml/>"), None);
    assert_eq!(packet::unit(&bytes(&FOUND_V2[..100])), None);
    let hello = bytes(packet::HELLO);
    assert_eq!((hello.len(), usize::from(hello[4])), (72, 72));
    assert!(MANIFEST.contains(packet::HELLO));
}

#[test]
fn the_search_tells_an_air_conditioner() {
    let found = Midea::identify("192.168.1.40", Some(&json!({"udp": {"port": 6445, "reply": FOUND_V3}}))).unwrap();
    assert_eq!((found.model.as_str(), found.device_id.as_deref(), found.unsupported), ("Midea", Some("147334558165565"), false));
    assert_eq!(Midea::identify("192.168.1.40", Some(&json!({"udp": {"port": 6445, "reply": "00"}}))), None);
}

#[test]
fn recorded_packets_are_read() {
    let v2 = bytes("5a5a01116800208000000000000000000000000060ca0000000e0000000000000000000001000000c6a90377a364cb55af337259514c6f96bf084e8c7a899b50b68920cdea36cecf11c882a88861d1f46cd87912f201218c66151f0c9fbe5941c5384e707c36ff76");
    assert_eq!(packet::unwrap(&v2).unwrap(), bytes(STATE));
    let v3 = bytes("8370008e2063ec2b8aeb17d4e3aff77094dde7fa65cf22671adf807f490a97b927347943626e9b4f58362cf34b97a0d641f8bf0c8fcbf69ad8cca131d2d7baa70ef048c5e3f3dc78da8af4598ff47aee762a0345c18815d91b50a24dedcacde0663c4ec5e73a963dc8bbbea9a593859996eb79dcfcc6a29b96262fcaa8ea6346366efea214e4a2e48caf83489475246b6fef90192b00");
    let session: [u8; 32] = bytes("55a0a178746a424bf1fc6bb74b9fb9e4515965048d24ce8dc72aca91597d05ab").try_into().unwrap();
    let frame = packet::unwrap(&packet::open(&v3, &session).unwrap()).unwrap();
    assert_eq!(hex::encode(&frame), "aa23ac00000000000303c00145660000003c0010045c6800000000000000000000018426");
    // Damaged, or with another key.
    let mut damaged = v3.clone();
    damaged[20] ^= 1;
    assert!(packet::open(&damaged, &session).is_err());
    assert!(packet::open(&v3, &[0; 32]).is_err());
    let mut damaged = v2;
    damaged[60] ^= 1;
    assert!(packet::unwrap(&damaged).is_err());
}

#[test]
fn a_packet_is_cut_out_of_what_is_received() {
    for (v3, whole) in [(false, bytes(FOUND_V2)), (true, packet::seal(1, &KEY, &bytes(FOUND_V2)).unwrap())] {
        let mut buffer = vec![1, 2, 3];
        assert_eq!(packet::cut(&mut buffer, v3), None);
        assert!(buffer.is_empty());
        for b in &whole[..whole.len() - 1] {
            buffer.push(*b);
            assert_eq!(packet::cut(&mut buffer, v3), None);
        }
        buffer.push(whole[whole.len() - 1]);
        buffer.push(0xff);
        assert_eq!(packet::cut(&mut buffer, v3).as_ref(), Some(&whole));
        assert_eq!(buffer, [0xff]);
    }
}

#[test]
fn recorded_states_are_read() {
    let read = |h: &str| state::read(&bytes(h)).unwrap();
    let s = read(STATE);
    assert_eq!((s.on, s.mode, s.setpoint, s.fan, s.room, s.outside), (true, 2, 21.0, 102, Some(21.0), None));
    // A checksum in place of the CRC, and shorter.
    let s = read("aa1eac00000000000003c0004b1e7f7f000000000069630000000000000d33");
    assert_eq!((s.on, s.setpoint, s.room, s.outside), (false, 27.0, Some(27.5), Some(24.5)));
    for (h, setpoint, room, outside) in [
        ("aa23ac00000000000203c00188647f7f000000000063450c0056190000000000000497c3", 24.0, 24.6, 9.5),
        ("aa23ac00000000000203c00188647f7f000000000067450c00750000000000000001a3b0", 24.0, 26.5, 9.7),
        ("aa23ac00000000000203c00188647f7f000080000064450c00501d00000000000001508e", 24.0, 25.0, 9.5),
    ] {
        let s = read(h);
        assert_eq!((s.setpoint, s.room, s.outside), (setpoint, Some(room), Some(outside)), "{h}");
    }
    assert_eq!(state::read(&bytes(&STATE.replace("4566", "4567"))), None);
}

#[test]
fn the_question_is_the_one_of_the_apps() {
    // Recorded, but for the version of its header (0x8d), which its last sum counts.
    let f = state::ask(1);
    assert_eq!(hex::encode(&f[10..f.len() - 1]), "418100ff03ff0002000000000000000000000000030169");
    assert_eq!(f[1], 0x21);
}

/// What a set frame asks, as a unit takes it, put back in the state it tells.
fn taken(set: &[u8]) -> Vec<u8> {
    let p = &set[10..set.len() - 2];
    assert_eq!((set[9], p[0], p.len()), (2, 0x40, 25));
    let mut out = [0u8; 24];
    out[0] = 0xc0;
    out[1] = p[1] & 1;
    out[2..4].copy_from_slice(&p[2..4]);
    out[7] = p[7];
    out[8] = p[8];
    out[9] = (p[9] & 0x80) >> 3 | p[9] & 0x28;
    out[10] = p[10];
    (out[11], out[12]) = (0x5c, 0xff);
    out[13] = p[18];
    out[19] = p[19];
    out[21] = p[21];
    let mut f = vec![0xaa, 0, 0xac, 0, 0, 0, 0, 0, 0, 2];
    f.extend(out);
    f.push(0);
    f[1] = u8::try_from(f.len()).unwrap();
    let sum = f[1..].iter().fold(0u8, |a, b| a.wrapping_add(*b)).wrapping_neg();
    f.push(sum);
    f
}

#[test]
fn a_setting_keeps_the_others() {
    let mut s = state::read(&bytes(STATE)).unwrap();
    for setpoint in [16.0, 16.5, 17.0, 21.5, 30.0] {
        s.setpoint = setpoint;
        let after = state::read(&taken(&state::set(&s, 1))).unwrap();
        assert_eq!(after.setpoint, setpoint);
        assert_eq!((after.mode, after.fan, after.on), (s.mode, s.fan, s.on));
    }
}

/// A unit that answers the search, then its state, wrapped (V3) or not; it applies what it is set.
/// Two pieces for each answer, after something else it had to say.
fn fake(v3: bool) {
    let state = Rc::new(RefCell::new(bytes(STATE)));
    let session: [u8; 32] = std::array::from_fn(|i| u8::try_from(i).unwrap() ^ KEY[i]);
    testing::answer_sent(move |sub, data| {
        let url = &testing::subscribed()[usize::try_from(sub).unwrap() - 1];
        if url.starts_with("udp://") {
            return if url.ends_with(":6445") { vec![bytes(if v3 { FOUND_V3 } else { FOUND_V2 })] } else { vec![] };
        }
        assert_eq!(url, "tcp://192.168.1.40:6444");
        if v3 && data[5] & 0xf == 0 {
            if data[8..] != TOKEN {
                return vec![vec![0x83, 0x70, 0, 5, 0x20, 0xf, 0, 0, b'E', b'R', b'R', b'O', b'R']];
            }
            let plain: Vec<u8> = (0..32).collect();
            let mut answer = vec![0x83, 0x70, 0, 64, 0x20, 1, 0, 1];
            answer.extend(sealed(&KEY, &plain));
            answer.extend(Sha256::digest(&plain));
            return vec![answer];
        }
        let packet = if v3 {
            let mut p = data.to_vec();
            // Sealed as a request, opened as an answer: the type is signed too.
            p[5] = p[5] & 0xf0 | 3;
            let end = p.len() - 32;
            let plain = unsealed(&session, &p[6..end]);
            let hash = Sha256::new().chain_update(&p[..6]).chain_update(&plain).finalize();
            p[end..].copy_from_slice(&hash);
            packet::open(&p, &session).unwrap()
        } else {
            data.to_vec()
        };
        let frame = packet::unwrap(&packet).unwrap();
        if frame[9] == 2 {
            *state.borrow_mut() = taken(&frame);
        }
        let out: Vec<u8> = [bytes("aa0bac0000000000000aa0a0ff"), state.borrow().clone()]
            .iter()
            .flat_map(|f| {
                let p = packet::wrap(1, f, [0; 8]).unwrap();
                if v3 {
                    as_answer(&packet::seal(2, &session, &p).unwrap(), &session)
                } else {
                    p
                }
            })
            .collect();
        let (a, b) = out.split_at(out.len() / 2);
        vec![a.to_vec(), b.to_vec()]
    });
}

fn sealed(key: &[u8; 32], data: &[u8]) -> Vec<u8> {
    use cbc::cipher::{block_padding::NoPadding, BlockModeEncrypt, KeyIvInit};
    let (mut b, n) = (data.to_vec(), data.len());
    cbc::Encryptor::<aes::Aes256>::new_from_slices(key, &[0; 16]).unwrap().encrypt_padded::<NoPadding>(&mut b, n).unwrap();
    b
}

fn unsealed(key: &[u8; 32], data: &[u8]) -> Vec<u8> {
    use cbc::cipher::{block_padding::NoPadding, BlockModeDecrypt, KeyIvInit};
    let mut b = data.to_vec();
    cbc::Decryptor::<aes::Aes256>::new_from_slices(key, &[0; 16]).unwrap().decrypt_padded::<NoPadding>(&mut b).unwrap();
    b
}

fn as_answer(request: &[u8], session: &[u8; 32]) -> Vec<u8> {
    let mut p = request.to_vec();
    let end = p.len() - 32;
    p[5] = p[5] & 0xf0 | 3;
    let plain = unsealed(session, &p[6..end]);
    let hash = Sha256::new().chain_update(&p[..6]).chain_update(&plain).finalize();
    p[end..].copy_from_slice(&hash);
    p
}

fn params(v: Value) -> State {
    v.as_object().unwrap().clone()
}

fn drives(m: &Midea) {
    let read = |m: &Midea| m.read().unwrap().remove(0).1;
    let st = &testing::check(m, MANIFEST)["unit"];
    assert_eq!((&st["on"], &st["mode"], &st["setpoint"], &st["room_temp"]), (&json!(true), &json!("cooling"), &json!(21.0), &json!(21.0)));
    assert_eq!(st["speed"], json!(0), "automatic");
    m.act("unit", "climate.zone", "set", &params(json!({"mode": "heating", "setpoint": 19.5, "speed": 50}))).unwrap();
    let st = read(m);
    assert_eq!((&st["on"], &st["mode"], &st["setpoint"], &st["speed"]), (&json!(true), &json!("heating"), &json!(19.5), &json!(60)));
    m.act("unit", "climate.zone", "set", &params(json!({"speed": 0}))).unwrap();
    assert_eq!(read(m)["speed"], json!(0), "automatic again");
    m.act("unit", "climate.zone", "set", &params(json!({"on": false}))).unwrap();
    let st = read(m);
    assert_eq!((&st["on"], &st["mode"], &st["setpoint"]), (&json!(false), &json!("stop"), &json!(19.5)));
    m.act("unit", "climate.zone", "set", &params(json!({"on": true, "setpoint": 45}))).unwrap();
    let st = read(m);
    assert_eq!((&st["mode"], &st["setpoint"]), (&json!("heating"), &json!(30.0)));
    assert!(m.act("unit", "climate.zone", "set", &params(json!({"mode": "aux_heating"}))).is_err());
    assert!(m.act("unit", "climate.zone", "set", &params(json!({}))).is_err());
}

fn source(account: bool) -> Midea {
    let config = if account { json!({"host": "192.168.1.40", "email": "camille@example.com"}) } else { json!({"host": "192.168.1.40"}) };
    testing::open(config, account.then(|| json!({"password": "secret"})))
}

fn tcp() -> usize {
    testing::subscribed().iter().filter(|u| u.starts_with("tcp://")).count()
}

#[test]
fn a_first_generation_unit_needs_no_account() {
    testing::reset();
    fake(false);
    let m = source(false);
    drives(&m);
    assert_eq!(m.describe().unwrap().identity.as_deref(), Some("midea-15393162840672"));
    assert_eq!((tcp(), testing::requests().len()), (1, 0), "one connection, no cloud");
}

fn header<'a>(headers: &'a [(&str, &str)], name: &str) -> &'a str {
    headers.iter().find(|(n, _)| *n == name).unwrap().1
}

fn said(v: &Value) -> host::Answer {
    host::Answer { status: 200, headers: vec![], body: v.to_string().into_bytes() }
}

/// Its cloud, that knows this account and gives the key under the second name of the unit.
fn smart_home_cloud() {
    testing::respond("POST", "alias=/v1/user/login/id/get", |_, body| {
        let v: Value = serde_json::from_slice(body).unwrap();
        assert_eq!((&v["appId"], &v["loginAccount"]), (&json!("1010"), &json!("camille@example.com")));
        said(&json!({"code": 0, "data": {"loginId": "login-1"}}))
    });
    testing::respond("POST", "alias=/mj/user/login", |_, body| {
        let v: Value = serde_json::from_slice(body).unwrap();
        // Worked out apart, in Python, from the account and `login-1`.
        assert_eq!(v["iotData"]["password"], PASSWORD);
        assert_eq!(v["iotData"]["iampwd"], IAM_PASSWORD);
        said(&json!({"code": "0", "data": {"mdata": {"accessToken": "access-1"}}}))
    });
    testing::respond("POST", "alias=/v1/iot/secure/getToken", |headers, body| {
        assert_eq!(header(headers, "accessToken"), "access-1");
        let v: Value = serde_json::from_slice(body).unwrap();
        assert_eq!(v["applianceCodes"], ID_V3.to_string());
        let (udpid, token) = (v["udpid"].as_str().unwrap(), if v["udpid"] == packet::udpid(ID_V3, false) { TOKEN } else { [1; 64] });
        said(&json!({"code": 0, "data": {"tokenlist": [{"udpId": udpid, "token": hex::encode(token), "key": hex::encode(KEY)}]}}))
    });
}

const PASSWORD: &str = "de2a6129af9d69b3bc7f2cbed35bdea44cdd41d5941ac935856660feec81791e";
const IAM_PASSWORD: &str = "24b2a6cd8fcee39eb4df81108cfc460e32823643460270a3e3d37b3e3dfa4ca4";
const NET_HOME_PASSWORD: &str = "704bfc13f51795e5673b22c113599433ff99c121343616281b48fdff07e172fd";

#[test]
fn a_recent_unit_gets_its_key_once() {
    testing::reset();
    fake(true);
    smart_home_cloud();
    let m = source(true);
    drives(&m);
    let asked = testing::requests().len();
    assert_eq!(asked, 4, "{:?}", testing::requests());
    // The first key was refused: one connection for each, the second kept.
    assert_eq!(tcp(), 2);
    // Opened again, without its account: the key was kept.
    let again = source(false);
    again.read().unwrap();
    assert_eq!(testing::requests().len(), asked);
}

#[test]
fn a_connection_lost_is_opened_again() {
    testing::reset();
    fake(true);
    smart_home_cloud();
    testing::set_now(1_800_000_000);
    let m = source(true);
    m.read().unwrap();
    let before = tcp();
    // The session ends after some hours.
    testing::set_now(1_800_000_000 + 12 * 3600);
    m.read().unwrap();
    assert_eq!(tcp(), before + 1);
    // The unit says nothing for a while, then is back.
    testing::answer_sent(|_, _| vec![]);
    assert!(matches!(m.read(), Err(Error::Unreachable(_))));
    fake(true);
    m.read().unwrap();
}

#[test]
fn a_recent_unit_asks_for_an_account() {
    testing::reset();
    fake(true);
    let Err(Error::Invalid(why)) = source(false).describe() else { panic!("no account") };
    assert_eq!(why, ACCOUNT);
    assert!(testing::requests().is_empty());
}

#[test]
fn an_account_refused_is_left_alone() {
    testing::reset();
    fake(true);
    testing::set_now(1_800_000_000);
    testing::answer_json("POST", "mp-prod.appsmb.com", &json!({"code": 3102, "msg": "wrong account"}));
    testing::answer_json("POST", "mapp.appsmb.com", &json!({"errorCode": "3101", "msg": "wrong password"}));
    let m = source(true);
    for _ in 0..3 {
        let Err(Error::Invalid(why)) = m.describe() else { panic!("refused") };
        assert_eq!(why, REFUSED);
    }
    assert_eq!(testing::requests().len(), 2, "asked once");
    testing::set_now(1_800_000_000 + 1801);
    assert!(m.describe().is_err());
    assert_eq!(testing::requests().len(), 4);
}

#[test]
fn a_cloud_out_of_reach_is_not_a_refusal() {
    testing::reset();
    fake(true);
    testing::answer("POST", "appsmb.com", 502, "");
    assert!(matches!(source(true).describe(), Err(Error::Unreachable(_))));
}

#[test]
fn a_net_home_plus_account_gives_the_key_too() {
    testing::reset();
    fake(true);
    testing::set_now(1_800_000_000);
    testing::answer_json("POST", "mp-prod.appsmb.com", &json!({"code": 3102, "msg": "wrong account"}));
    testing::respond("POST", "mapp.appsmb.com/v1/user/login/id/get", |_, body| {
        let body = String::from_utf8(body.to_vec()).unwrap();
        assert!(body.contains("appId=1017&") && body.contains("loginAccount=camille%40example.com&") && body.contains("stamp=20270115080000"), "{body}");
        said(&json!({"errorCode": "0", "result": {"loginId": "login-1"}}))
    });
    testing::respond("POST", "mapp.appsmb.com/v1/user/login", |_, body| {
        let body = String::from_utf8(body.to_vec()).unwrap();
        if !body.contains("password=") {
            return said(&json!({"errorCode": "0", "result": {"loginId": "login-1"}}));
        }
        assert!(body.contains(&format!("password={NET_HOME_PASSWORD}&")), "{body}");
        said(&json!({"errorCode": "0", "result": {"sessionId": "session-1"}}))
    });
    testing::respond("POST", "mapp.appsmb.com/v1/iot/secure/getToken", |_, body| {
        let body = String::from_utf8(body.to_vec()).unwrap();
        assert!(body.contains("sessionId=session-1&"), "{body}");
        let udpid = packet::udpid(ID_V3, true);
        said(&json!({"errorCode": "0", "result": {"tokenlist": [{"udpId": udpid, "token": hex::encode(TOKEN), "key": hex::encode(KEY)}]}}))
    });
    assert_eq!(testing::check(&source(true), MANIFEST)["unit"]["mode"], "cooling");
}

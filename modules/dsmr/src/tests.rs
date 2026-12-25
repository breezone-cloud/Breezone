use super::*;
use aes_gcm::aead::{consts::U12, Aead, KeyInit, Payload};
use aes_gcm::{aes::Aes128, AesGcm, Nonce};
use breezone_module_sdk::testing;

const MANIFEST: &str = include_str!("../manifest.json");

fn telegram(id: &str, power: &str) -> String {
    let text = format!(
        "/ISk5\\2MT382-1000\r\n\r\n1-3:0.2.8(50)\r\n0-0:1.0.0(261225120000W)\r\n0-0:96.1.1({id})\r\n1-0:1.8.1(001234.567*kWh)\r\n1-0:1.8.2(002000.000*kWh)\r\n1-0:2.8.1(000100.500*kWh)\r\n1-0:2.8.2(000000.000*kWh)\r\n0-0:96.14.0(0002)\r\n1-0:1.7.0({power}*kW)\r\n1-0:2.7.0(00.000*kW)\r\n1-0:32.7.0(230.1*V)\r\n1-0:21.7.0(01.000*kW)\r\n1-0:41.7.0(00.193*kW)\r\n1-0:61.7.0(00.000*kW)\r\n1-0:22.7.0(00.000*kW)\r\n1-0:42.7.0(00.000*kW)\r\n1-0:62.7.0(00.000*kW)\r\n0-1:24.1.0(003)\r\n0-1:96.1.0(4730303339)\r\n0-1:24.2.1(261225115500W)(00812.345*m3)\r\n0-2:24.1.0(007)\r\n0-2:24.2.1(261225115500W)(00042.100*m3)\r\n!"
    );
    format!("{text}{:04X}\r\n", telegram::crc(text.as_bytes()))
}

fn source(secret: Option<Value>) -> Dsmr {
    testing::open(json!({"host": "10.0.12.1", "port": 2001}), secret)
}

fn params(v: Value) -> State {
    v.as_object().unwrap().clone()
}

#[test]
fn a_meter_with_gas_and_water() {
    testing::reset();
    testing::set_now(1_000);
    let t = telegram("4B384547303034", "01.193");
    // The reader is joined in the middle of a telegram; the first whole one comes in two pieces.
    let (a, b) = t.split_at(300);
    testing::incoming(1, [&t[200..], a].concat());
    testing::incoming(1, b);
    let d = source(None);
    let x = d.describe().unwrap();
    assert_eq!((x.model.as_str(), x.identity.as_deref()), ("2MT382-1000", Some("dsmr-K8EG004")));
    let s = testing::check(&d, MANIFEST);
    assert_eq!(s["meter"], params(json!({"power": 1193.0, "energy_in": 3234.567, "energy_out": 100.5, "power_a": 1000.0, "power_b": 193.0, "power_c": 0.0, "voltage": 230.1})));
    assert_eq!((s["gas"]["value"].clone(), s["water"]["value"].clone()), (json!(812.345), json!(42.1)));
    assert_eq!(testing::subscribed(), ["tcp://10.0.12.1:2001"]);
    // What comes between two readings, a damaged telegram among it.
    d.on_message(1, telegram("4B384547303034", "02.500").as_bytes()).unwrap();
    d.on_message(1, telegram("4B384547303034", "09.000").replace("1-0:1.7.0(09", "1-0:1.7.0(08").as_bytes()).unwrap();
    assert_eq!(d.read().unwrap()[0].1["power"], json!(2500.0));
    // Silent for a minute: opened again.
    testing::set_now(1_100);
    assert!(matches!(d.read(), Err(Error::Unreachable(_))));
    assert_eq!(testing::subscribed().len(), 2);
}

#[test]
fn an_older_meter_and_a_belgian_one() {
    let old = "/KMP5 KA6U001585575011\r\n\r\n0-0:96.1.1(4B41)\r\n1-0:1.8.1(00300.000*kWh)\r\n1-0:1.8.2(00200.000*kWh)\r\n1-0:2.8.1(00000.000*kWh)\r\n1-0:1.7.0(0000.00*kW)\r\n1-0:2.7.0(0001.98*kW)\r\n0-1:24.1.0(3)\r\n0-1:24.3.0(121030140000)(00)(60)(1)(0-1:24.2.1)(m3)\r\n(00024.123)\r\n!\r\n";
    let m = Telegrams::new(None).feed(old.as_bytes()).unwrap().unwrap();
    assert_eq!((m.power, m.taken, m.volumes.clone()), (-1980.0, 500.0, vec![("gas", 24.123)]));
    let belgian = telegram::parse("/FLU5\\253769484_A\r\n1-0:1.8.0(10.5*kWh)\r\n1-0:1.7.0(0.1*kW)\r\n0-1:24.1.0(003)\r\n0-1:24.2.3(200512134558S)(00112.384*m3)\r\n").unwrap();
    assert_eq!((belgian.taken, belgian.volumes), (10.5, vec![("gas", 112.384)]));
    assert_eq!(telegram::parse(""), None);
}

#[test]
fn an_encrypted_meter_and_its_key() {
    let key = [0x11; 16];
    let title = *b"SAG12345";
    let counter = [0, 0, 0, 7];
    let clear = telegram("4B384547303035", "00.750");
    let aad = [&[0x30][..], &[0x00, 0x11, 0x22, 0x33, 0x44, 0x55, 0x66, 0x77, 0x88, 0x99, 0xAA, 0xBB, 0xCC, 0xDD, 0xEE, 0xFF]].concat();
    let nonce = [&title[..], &counter].concat();
    let sealed = AesGcm::<Aes128, U12, U12>::new(&key.into()).encrypt(Nonce::from_slice(&nonce), Payload { msg: clear.as_bytes(), aad: &aad }).unwrap();
    let mut frame = vec![0xDB, 8];
    frame.extend(title);
    frame.push(0x82);
    frame.extend(((sealed.len() + 5) as u16).to_be_bytes());
    frame.push(0x30);
    frame.extend(counter);
    frame.extend(sealed);
    for (given, right) in [(Some("11".repeat(16)), true), (Some("22".repeat(16)), false), (None, false)] {
        testing::reset();
        testing::incoming(1, frame.clone());
        let read = source(given.map(|k| json!({"key": k}))).read();
        assert_eq!(read.is_ok_and(|r| r[0].1["power"] == json!(750.0)), right);
    }
    assert!(Dsmr::open(json!({"host": "10.0.12.1"}), Some(json!({"key": "abc"}))).is_err());
}

#[test]
fn two_installations() {
    testing::reset();
    testing::incoming(1, telegram("41", "01.000"));
    testing::incoming(2, telegram("42", "02.000"));
    let (a, b) = (source(None), source(None));
    assert_eq!(a.read().unwrap()[0].1["power"], json!(1000.0));
    assert_eq!(b.describe().unwrap().identity.as_deref(), Some("dsmr-B"));
    // A telegram of the other reader is not taken.
    a.on_message(2, telegram("42", "02.000").as_bytes()).unwrap();
    assert_eq!(a.read().unwrap()[0].1["power"], json!(1000.0));
}

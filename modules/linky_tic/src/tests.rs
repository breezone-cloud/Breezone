#![allow(clippy::unwrap_used, reason = "tests")]
use super::*;
use breezone_module_sdk::testing;

const MANIFEST: &str = include_str!("../manifest.json");

/// A frame as the meter writes it, with its parity bits when `parity`.
fn tic(groups: &[&str], parity: bool) -> Vec<u8> {
    let mut out = vec![2];
    for g in groups {
        let tab = g.contains('\t');
        let counted = if tab { format!("{g}\t") } else { (*g).to_string() };
        let sum = (counted.bytes().map(u32::from).sum::<u32>() & 0x3f) as u8 + 0x20;
        out.push(b'\n');
        out.extend(g.bytes());
        out.extend([if tab { b'\t' } else { b' ' }, sum, b'\r']);
    }
    out.push(3);
    if parity {
        out.iter_mut().for_each(|b| *b |= (b.count_ones() as u8 & 1) << 7);
    }
    out
}

const HISTORICAL: [&str; 11] = [
    "ADCO 021861348497",
    "OPTARIF BBR(",
    "ISOUSC 45",
    "BBRHCJB 001000000",
    "BBRHPJB 002000000",
    "BBRHCJW 000100000",
    "BBRHPJW 000000500",
    "PTEC HPJW",
    "DEMAIN ROUG",
    "IINST 004",
    "PAPP 00920",
];
const STANDARD: [&str; 11] = [
    "ADSC\t061964000001",
    "DATE\tH261226120000\t",
    "LTARF\t HEURE  CREUSE  ",
    "EAST\t012345678",
    "EAIT\t000500000",
    "URMS1\t234",
    "PREF\t09",
    "SINSTS\t00000",
    "SMAXSN\tH261226031500\t05120",
    "SINSTI\t01250",
    "STGE\t0E3A0001",
];

fn source(ip: &str) -> LinkyTic {
    testing::open(json!({"host": ip}), None)
}

#[test]
fn the_historical_mode_with_its_parity_bits() {
    testing::reset();
    let bytes = tic(&HISTORICAL, true);
    // The end of a frame first, then one in two pieces.
    testing::incoming(1, [&bytes[60..], &bytes[..50]].concat());
    testing::incoming(1, bytes[50..].to_vec());
    let l = source("192.168.1.80");
    let d = l.describe().unwrap();
    assert_eq!((d.model.as_str(), d.identity.as_deref()), ("Linky (TIC historique)", Some("linky-021861348497")));
    let s = testing::check(&l, MANIFEST);
    assert_eq!(Value::Object(s["meter"].clone()), json!({"power": 920.0, "energy_in": 3100.5}));
    assert_eq!((&s["tariff"]["text"], &s["today"]["text"], &s["tomorrow"]["text"]), (&json!("Heures pleines, jour blanc"), &json!("Blanc"), &json!("Rouge")));
    assert_eq!(s["subscribed"]["value"], 9.0);
    assert_eq!(testing::subscribed(), ["tcp://192.168.1.80:2000"]);
}

#[test]
fn the_standard_mode_and_what_is_given_to_the_grid() {
    testing::reset();
    testing::incoming(1, tic(&STANDARD, false));
    let l = source("192.168.1.80");
    let s = testing::check(&l, MANIFEST);
    assert_eq!(Value::Object(s["meter"].clone()), json!({"power": -1250.0, "energy_in": 12345.678, "energy_out": 500.0, "voltage": 234.0}));
    assert_eq!((&s["tariff"]["text"], &s["today"]["text"], &s["tomorrow"]["text"]), (&json!("Heure creuse"), &json!("Blanc"), &json!("Rouge")));
    // The next frame comes by itself.
    l.on_message(1, &tic(&["ADSC\t061964000001", "EAST\t012345999", "SINSTS\t00400"], false)).unwrap();
    assert_eq!(l.read().unwrap()[0].1["power"], 400.0);
}

#[test]
fn a_wrong_group_is_left_out_and_noise_is_not_a_meter() {
    let mut bytes = tic(&HISTORICAL, false);
    let at = bytes.windows(4).position(|w| w == b"PTEC").unwrap();
    bytes[at + 6] = b'C';
    let m = frame::Frames::default().feed(&bytes).unwrap();
    assert_eq!((m.power, m.tariff), (920.0, None));
    assert!(frame::Frames::default().feed(&[2, 0x55, 0xaa, 10, 13, 3]).is_none());
    testing::reset();
    testing::incoming(1, vec![0x55; 40]);
    assert!(matches!(source("192.168.1.80").describe(), Err(Error::Unreachable(m)) if m.contains("speed")));
    testing::reset();
    assert!(matches!(source("192.168.1.80").describe(), Err(Error::Unreachable(m)) if m.contains("I1")));
}

#[test]
fn nothing_of_another_installation() {
    testing::reset();
    let (a, b) = (source("192.168.1.80"), source("192.168.7.80"));
    testing::incoming(1, tic(&HISTORICAL, false));
    testing::incoming(2, tic(&STANDARD, false));
    assert_eq!(a.describe().unwrap().identity.as_deref(), Some("linky-021861348497"));
    assert_eq!(b.describe().unwrap().identity.as_deref(), Some("linky-061964000001"));
    // What comes for one is not heard by the other.
    a.on_message(2, &tic(&["ADCO 1", "BASE 5", "PAPP 9"], false)).unwrap();
    assert_eq!(a.read().unwrap()[0].1["power"], 920.0);
}

use super::*;
use breezone_module_sdk::testing;

const MANIFEST: &str = include_str!("../manifest.json");

/// The registers of an inverter: what is not given is zero.
type Registers = &'static [(u16, &'static [u8])];

fn modbus(request: &[u8], registers: Registers, first_known: u16) -> Vec<u8> {
    let (first, count) = (u16::from_be_bytes([request[2], request[3]]), u16::from_be_bytes([request[4], request[5]]));
    let mut out = vec![0xAA, 0x55, request[0], 3];
    if first < first_known {
        out[3] = 0x83;
        out.push(2);
    } else {
        let mut bytes = vec![0; usize::from(count) * 2];
        for (r, v) in registers.iter().filter(|(r, _)| (first..first + count).contains(r)) {
            let at = usize::from(r - first) * 2;
            bytes[at..at + v.len()].copy_from_slice(v);
        }
        out.push(bytes.len() as u8);
        out.extend(bytes);
    }
    let c = crc(&out[2..]);
    out.extend(c.to_le_bytes());
    out
}

fn aa55(kind: [u8; 2], places: &[(usize, &[u8])], len: usize) -> Vec<u8> {
    let mut body = vec![0; len];
    for (at, v) in places {
        body[*at..at + v.len()].copy_from_slice(v);
    }
    let mut out = vec![0xAA, 0x55, 0x7F, 0xC0, kind[0], kind[1], len as u8];
    out.extend(body);
    let s = sum(&out);
    out.extend(s.to_be_bytes());
    out
}

const HYBRID: Registers = &[
    (35003, b"9010KETU21CW0001"),
    (35011, b"GW10K-ET\0\0"),
    (35105, &[0, 0, 0x0B, 0xB8]),
    (35109, &[0, 0, 0x03, 0xE8]),
    (35121, &[0x09, 0x06]),
    (35123, &[0x13, 0x88]),
    // 1500 W given to the grid; the battery charges at 800 W.
    (35140, &[0x05, 0xDC]),
    (35176, &[0x01, 0xA4]),
    (35182, &[0xFF, 0xFF, 0xFC, 0xE0]),
    (35184, &[0, 3]),
    (35191, &[0, 1, 0x86, 0xA0]),
    (35193, &[0, 0, 0, 0x7B]),
    (35195, &[0, 0, 0x27, 0x10]),
    (35200, &[0, 0, 0x13, 0x88]),
    (37007, &[0, 63]),
];

fn source(host_: &str) -> GoodWe {
    testing::open(json!({"host": host_}), None)
}

fn params(v: Value) -> State {
    v.as_object().unwrap().clone()
}

#[test]
fn the_check_codes_of_the_protocols() {
    // `F7 03 88 B8 00 21`, as the `goodwe` library sends it.
    assert_eq!(crc(&[0xF7, 0x03, 0x88, 0xB8, 0x00, 0x21]).to_le_bytes(), [0x3A, 0xC1]);
    assert_eq!(sum(&[0xAA, 0x55, 0xC0, 0x7F, 1, 2, 0]), 0x0241);
}

#[test]
fn a_hybrid_with_its_battery() {
    testing::reset();
    testing::answer_sent(|_, d| if d[0] == ET { vec![modbus(d, HYBRID, 35000)] } else { vec![] });
    let g = source("10.0.11.1");
    let d = g.describe().unwrap();
    assert_eq!((d.model.as_str(), d.identity.as_deref()), ("GoodWe GW10K-ET", Some("goodwe-9010KETU21CW0001")));
    let s = testing::check(&g, MANIFEST);
    assert_eq!(
        s["inverter"],
        params(json!({"power": 4000.0, "energy_today": 12.3, "energy_total": 10000.0, "temperature": 42.0, "voltage": 231.0, "frequency": 50.0, "panels": 0}))
    );
    assert_eq!(s["grid"], params(json!({"power": -1500.0, "energy_in": 500.0, "energy_out": 1000.0})));
    assert_eq!(s["battery"], params(json!({"soc": 63, "status": "charging", "power": 800.0})));
}

#[test]
fn a_grid_tied_inverter_without_a_meter() {
    testing::reset();
    const REGISTERS: Registers = &[(30004, b"5000DSNU21CW0002"), (30012, b"GW5000-NS\0"), (30103, &[0x0D, 0xAC]), (30104, &[0, 50]), (30144, &[0, 45]), (30145, &[0, 0, 0, 200])];
    testing::answer_sent(|_, d| match d[0] {
        0xAA => vec![aa55([1, 0x82], &[(5, b"GW5000-NS"), (31, b"5000DSNU21CW0002")], 64)],
        DT => vec![modbus(d, REGISTERS, 30001)],
        _ => vec![],
    });
    let s = testing::check(&source("10.0.11.2"), MANIFEST);
    assert_eq!(s.len(), 1);
    assert_eq!((s["inverter"]["power"].clone(), s["inverter"]["energy_today"].clone()), (json!(1750.0), json!(4.5)));
}

#[test]
fn an_older_hybrid() {
    testing::reset();
    testing::answer_sent(|_, d| {
        vec![match d[5] {
            2 => aa55([1, 0x82], &[(0, b"1010B"), (5, b"GW5048D-ES"), (31, b"5048ESU21CW00003")], 64),
            _ => aa55([1, 0x86], &[(0, &[0x0D, 0xAC]), (2, &[0, 40]), (10, &[2, 8]), (18, &[0, 100]), (26, &[81]), (30, &[2]), (38, &[0, 200]), (67, &[0, 30]), (80, &[2])], 100),
        }]
    });
    let s = testing::check(&source("10.0.11.3"), MANIFEST);
    assert_eq!((s["inverter"]["power"].clone(), s["grid"]["power"].clone()), (json!(1400.0), json!(200.0)));
    assert_eq!(s["battery"], params(json!({"soc": 81, "status": "discharging", "power": -520.0})));
}

#[test]
fn found_silent_and_another_installation() {
    testing::reset();
    assert!(matches!(source("10.0.11.4").read(), Err(Error::Unreachable(_))));
    testing::answer_sent(|_, d| if d[0] == ET { vec![modbus(d, HYBRID, 35000)] } else { vec![] });
    assert_eq!(GoodWe::identify("10.0.11.5", Some(&json!({"udp": {"reply": "00"}}))).unwrap().device_id.as_deref(), Some("9010KETU21CW0001"));
    assert!(GoodWe::identify("10.0.11.5", None).is_none());
    let other: GoodWe = testing::open(json!({"host": "10.0.11.5", "device_id": "5000DSNU21CW0002"}), None);
    assert!(matches!(other.read(), Err(Error::Unreachable(m)) if m.contains("another inverter")));
}

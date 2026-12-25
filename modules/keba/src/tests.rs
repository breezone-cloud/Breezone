use super::*;
use breezone_module_sdk::testing;

const MANIFEST: &str = include_str!("../manifest.json");

/// Chargers that answer on the port 7090 of the server, to every source listening there.
fn chargers(list: Vec<(&'static str, &'static str, i64)>) {
    testing::answer_sent(move |s, data| {
        let subscribed = testing::subscribed();
        let Some((ip, serial, plug)) = list.iter().find(|(ip, ..)| subscribed[s as usize - 1].contains(&format!("//{ip}:"))) else { return vec![] };
        let said = String::from_utf8_lossy(data).into_owned();
        let answer = match said.as_str() {
            "report 1" => json!({"ID": "1", "Product": "KC-P30-EC240422-E00", "Serial": serial, "Firmware": "P30 v 3.10.16"}).to_string(),
            "report 2" => json!({"ID": "2", "State": if *plug == 7 { 3 } else { 1 }, "Plug": plug, "Enable sys": 1, "Enable user": 1, "Max curr": 32000, "Curr HW": 16000, "Curr user": 13000}).to_string(),
            "report 3" => json!({"ID": "3", "U1": 230, "I1": 13010, "I2": 0, "I3": 0, "P": 2_990_000, "E pres": 52300, "E total": 12_345_670}).to_string(),
            "curr 32000" => "TCH-ERR:wrong parameter".into(),
            _ => "TCH-OK :done\n".into(),
        };
        let from = |ip: &str, body: &str| [&ip.parse::<Ipv4Addr>().unwrap().octets()[..], body.as_bytes()].concat();
        for (n, u) in subscribed.iter().enumerate().filter(|(_, u)| u.as_str() == "udp://0.0.0.0:7090") {
            let _ = u;
            // Another charger speaks on the same port first.
            testing::incoming(n as u32 + 1, from("10.0.9.250", r#"{"ID": "2", "State": 4}"#));
            testing::incoming(n as u32 + 1, from(ip, r#"{"E pres": 52300}"#));
            testing::incoming(n as u32 + 1, from(ip, &answer));
        }
        vec![]
    });
}

fn source(host_: &str) -> Keba {
    testing::open(json!({"host": host_}), None)
}

fn params(v: Value) -> State {
    v.as_object().unwrap().clone()
}

fn orders() -> Vec<String> {
    testing::sent().iter().map(|(_, b)| String::from_utf8_lossy(b).into_owned()).filter(|m| !m.starts_with("report")).collect()
}

#[test]
fn a_charge() {
    testing::reset();
    testing::set_now(1_000);
    chargers(vec![("10.0.9.1", "17619300", 7)]);
    let k = source("10.0.9.1");
    let d = k.describe().unwrap();
    assert_eq!((d.model.as_str(), d.identity.as_deref()), ("KEBA KeContact P30", Some("keba-17619300")));
    k.read().unwrap();
    testing::set_now(1_600);
    let s = testing::check(&k, MANIFEST);
    assert_eq!(
        s[REFERENCE],
        params(
            json!({"status": "charging", "vehicle": true, "paused": false, "locked": true, "session_energy": 5.23, "session_secs": 600, "limit": 13, "limit_min": 6, "limit_max": 16,
            "power": 2990.0, "voltage": 230.0, "phases": 1, "current": 13.0, "energy_in": 1234.567})
        )
    );
}

#[test]
fn commands() {
    testing::reset();
    chargers(vec![("10.0.9.2", "2", 5)]);
    let k = source("10.0.9.2");
    k.act(REFERENCE, "ev.charger", "start", &params(json!({"limit": 10, "energy": 7.5}))).unwrap();
    k.act(REFERENCE, "ev.charger", "stop", &State::new()).unwrap();
    assert_eq!(orders(), ["curr 10000", "setenergy 75000", "ena 1", "ena 0"]);
    assert!(matches!(k.act(REFERENCE, "ev.charger", "set_limit", &params(json!({"limit": 32}))), Err(Error::Invalid(m)) if m.contains("refuse")));
}

#[test]
fn two_installations_and_a_silent_charger() {
    testing::reset();
    chargers(vec![("10.0.9.3", "A", 7), ("10.0.9.4", "B", 0)]);
    let (a, b) = (source("10.0.9.3"), source("10.0.9.4"));
    assert_eq!(a.describe().unwrap().identity.as_deref(), Some("keba-A"));
    assert_eq!(b.describe().unwrap().identity.as_deref(), Some("keba-B"));
    assert_eq!(b.read().unwrap()[0].1["status"], "available");
    assert!(matches!(source("10.0.9.5").read(), Err(Error::Unreachable(m)) if m.contains("UDP")));
    let moved: Keba = testing::open(json!({"host": "10.0.9.4", "device_id": "A"}), None);
    assert!(moved.describe().is_err());
}

use super::*;
use breezone_module_sdk::testing;

const MANIFEST: &str = include_str!("../manifest.json");
const NRI: &str = r#"<?xml version="1.0" encoding="utf-8"?><response status="ok"><device id="TX-NR686"><brand>ONKYO</brand><model>TX-NR686</model><friendlyname>Salon</friendlyname><macaddress>0009B0E1F2A3</macaddress>
<zonelist count="3"><zone id="1" value="1" name="Main" volmax="80" volstep="0"/><zone id="2" value="1" name="Zone2" volmax="80" volstep="0"/><zone id="3" value="0" name="Zone3" volmax="80"/></zonelist>
<selectorlist count="4"><selector id="10" value="1" name="Blu-ray" zone="03"/><selector id="2b" value="1" name="NET" zone="01"/><selector id="80" value="1" name="Source" zone="02"/><selector id="23" value="0" name="CD" zone="03"/></selectorlist></device></response>"#;

fn told(sent: &[u8]) -> String {
    take(&mut sent.to_vec()).map(|(c, v)| format!("{c}{v}")).unwrap()
}

fn receiver(says: &'static [(&'static str, &'static str)]) {
    testing::answer_sent(move |_, sent| {
        let line = told(sent);
        let Some((_, v)) = line.strip_suffix("QSTN").and_then(|c| says.iter().find(|(k, _)| *k == c)) else { return vec![] };
        // The volume of someone turning the knob, then the answer in two pieces.
        let mut all = packet("MVL30");
        all.extend(packet(&format!("{}{v}\x1a\r\n", &line[..3])));
        let rest = all.split_off(20);
        vec![all, rest]
    });
}

fn commands() -> Vec<String> {
    testing::sent().iter().map(|(_, b)| told(b)).filter(|l| !l.ends_with("QSTN")).collect()
}

fn params(v: Value) -> State {
    v.as_object().unwrap().clone()
}

#[test]
fn a_receiver_and_its_zones() {
    testing::reset();
    receiver(&[("NRI", NRI), ("PWR", "01"), ("MVL", "30"), ("AMT", "00"), ("SLI", "2B"), ("NST", "Pxx"), ("NTI", "Aerodynamic"), ("NAT", "Daft Punk"), ("ZPW", "00")]);
    let o: Onkyo = testing::open(json!({"host": "10.0.6.1"}), None);
    let d = o.describe().unwrap();
    assert_eq!((d.model.as_str(), d.identity.as_deref()), ("ONKYO TX-NR686", Some("onkyo-0009b0e1f2a3")));
    assert_eq!(d.devices.iter().map(|d| d.name.as_str()).collect::<Vec<_>>(), ["Salon", "Salon · Zone 2"]);
    let s = testing::check(&o, MANIFEST);
    assert_eq!(
        s["main"],
        params(
            json!({"on": true, "volume": 60, "muted": false, "input": "NET", "inputs": ["Blu-ray", "NET"], "playing": true, "title": "Daft Punk · Aerodynamic", "model": "ONKYO TX-NR686"})
        )
    );
    assert_eq!(s["zone2"], params(json!({"on": false, "inputs": ["Blu-ray"], "model": "ONKYO TX-NR686"})));
    assert_eq!(testing::subscribed(), ["tcp://10.0.6.1:60128"]);
    // The knob turned: read again, once.
    for _ in 0..2 {
        o.on_message(1, &packet("MVL20")).unwrap();
    }
    assert_eq!(testing::changed_count(), 1);
    o.act("main", "media.tv", "set", &params(json!({"on": true, "volume": 50, "muted": true}))).unwrap();
    o.act("zone2", "media.tv", "select_input", &params(json!({"input": "Blu-ray"}))).unwrap();
    o.act("zone2", "media.tv", "key", &params(json!({"key": "volume_up"}))).unwrap();
    assert_eq!(commands(), ["PWR01", "MVL28", "AMT01", "SLZ10", "ZVLUP"]);
    assert!(o.act("zone2", "media.tv", "select_input", &params(json!({"input": "NET"}))).is_err());
    assert!(o.act("zone3", "media.tv", "set", &params(json!({"on": true}))).is_err());
}

#[test]
fn an_older_receiver_with_its_scale() {
    testing::reset();
    receiver(&[("PWR", "01"), ("MVL", "30"), ("AMT", "01"), ("SLI", "02"), ("NRI", "N/A"), ("ZPW", "N/A")]);
    let o: Onkyo = testing::open(json!({"host": "10.0.6.2", "steps": "100"}), None);
    assert_eq!(o.describe().unwrap().devices.len(), 1);
    let s = testing::check(&o, MANIFEST);
    assert_eq!((s["main"]["volume"].clone(), s["main"]["input"].clone(), s["main"]["muted"].clone()), (json!(48), json!("GAME"), json!(true)));
}

#[test]
fn found_silent_or_another_one() {
    testing::reset();
    let hex: String = packet("ECNTX-NR686/60128/DX/0009B0E1F2A3").iter().map(|b| format!("{b:02x}")).collect();
    let found = Onkyo::identify("10.0.6.3", Some(&json!({"udp": {"reply": hex}}))).unwrap();
    assert_eq!((found.model.as_str(), found.device_id.as_deref()), ("TX-NR686", Some("0009b0e1f2a3")));
    assert!(Onkyo::identify("10.0.6.3", None).is_none());
    let silent: Onkyo = testing::open(json!({"host": "10.0.6.4"}), None);
    assert!(matches!(silent.read(), Err(Error::Unreachable(_))));
    // The receiver of another installation behind the same address is not taken for this one.
    receiver(&[("PWR", "01"), ("NRI", NRI)]);
    let other: Onkyo = testing::open(json!({"host": "10.0.6.5", "device_id": "0009B0FFFFFF"}), None);
    assert!(matches!(other.read(), Err(Error::Unreachable(m)) if m.contains("another receiver")));
}

use super::*;
use breezone_module_sdk::host::Answer;
use breezone_module_sdk::testing;
use std::rc::Rc;

/// As an SLZB-MR1 answers (pysmlight's fixtures), with two radios.
fn info(mac: &str) -> Value {
    json!({"Info": {
        "wifi_mode": 0, "coord_mode": 0, "device_ip": "192.168.1.62", "fw_channel": "dev", "hostname": "SLZB-MR1",
        "MAC": mac, "model": "SLZB-MR1", "sw_version": "v2.7.1", "zb_hw": "EFR32MG21", "zb_version": 20240510, "zb_type": 0,
        "radios": [
            {"chip_index": 0, "zb_hw": "EFR32MG21", "zb_version": 20240510, "zb_type": 0, "zb_channel": 1},
            {"chip_index": 1, "zb_hw": "CC2652P7", "zb_version": 20240716, "zb_type": 2, "zb_channel": 1}
        ]
    }})
}

#[derive(Default)]
struct Adapter {
    leds_off: RefCell<bool>,
    night: RefCell<bool>,
    commands: RefCell<Vec<String>>,
}

/// A fake adapter at `ip`, asking `user:password` when given.
fn adapter(ip: &str, mac: &str, auth: Option<&str>) -> Rc<Adapter> {
    let a = Rc::new(Adapter::default());
    let expected = auth.map(|a| format!("Basic {}", base64::engine::general_purpose::STANDARD.encode(a)));
    let allowed = move |headers: &[(&str, &str)]| expected.as_deref().is_none_or(|e| headers.iter().any(|(k, v)| *k == "Authorization" && *v == e));
    let denied = || Answer { status: 401, headers: vec![], body: b"401 Unauthorized".to_vec() };
    let ok = |body: String| Answer { status: 200, headers: vec![], body: body.into_bytes() };
    let (al, i) = (allowed.clone(), info(mac));
    testing::respond("GET", &format!("http://{ip}/ha_info"), move |h, _| if al(h) { ok(i.to_string()) } else { denied() });
    let (al, me) = (allowed.clone(), a.clone());
    testing::respond("GET", &format!("http://{ip}/ha_sensors"), move |h, _| {
        if !al(h) {
            return denied();
        }
        ok(json!({"Sensors": {
            "esp32_temp": "39.44", "zb_temp": "35.76", "zb_temp2": 34.2, "uptime": 700, "socket_uptime": 120, "ram_usage": 91,
            "ethernet": true, "wifi_connected": false, "disable_leds": *me.leds_off.borrow(), "night_mode": *me.night.borrow()
        }})
        .to_string())
    });
    let (al, me) = (allowed.clone(), a.clone());
    testing::respond("GET", &format!("http://{ip}/api2"), move |h, _| {
        if !al(h) {
            return denied();
        }
        me.commands.borrow_mut().push("cmd".into());
        ok("ok".into())
    });
    let me = a.clone();
    testing::respond("POST", &format!("http://{ip}/settings/saveParams"), move |h, body| {
        if !allowed(h) {
            return denied();
        }
        let body = String::from_utf8_lossy(body).to_string();
        assert!(h.contains(&("Content-Type", "application/x-www-form-urlencoded")));
        assert!(body.starts_with("pageId=8&") && body.ends_with("&ha=true"), "{body}");
        for kv in body.split('&') {
            match kv {
                "disableLeds=on" => *me.leds_off.borrow_mut() = true,
                "disableLeds=off" => *me.leds_off.borrow_mut() = false,
                "nightMode=on" => *me.night.borrow_mut() = true,
                "nightMode=off" => *me.night.borrow_mut() = false,
                _ => {}
            }
        }
        ok("ok".into())
    });
    a
}

fn open(config: Value, secret: Option<Value>) -> Smlight {
    Smlight::open(config, secret).unwrap()
}

fn get<'a>(states: &'a [(String, State)], r: &str) -> &'a State {
    &states.iter().find(|(x, _)| x == r).unwrap_or_else(|| panic!("{r}")).1
}

fn adapter_state(s: &Smlight) -> Value {
    let r = s.read().unwrap();
    assert_eq!(r.len(), 1, "one device");
    Value::Object(get(&r, "adapter").clone())
}

fn params(v: Value) -> State {
    v.as_object().unwrap().clone()
}

#[test]
fn an_adapter_is_one_device_with_its_radios() {
    testing::reset();
    adapter("10.0.0.20", "DD:88:FC:AA:EE:FF", None);
    let s = open(json!({"host": "10.0.0.20", "device_id": "dd88fcaaeeff"}), None);
    let d = s.describe().unwrap();
    assert_eq!((d.model.as_str(), d.firmware.as_deref(), d.identity.as_deref()), ("SMLIGHT SLZB-MR1", Some("v2.7.1"), Some("dd88fcaaeeff")));
    let devices: Vec<(String, String, Vec<String>, String)> = d.devices.into_iter().map(|d| (d.reference, d.kind, d.traits, d.name)).collect();
    assert_eq!(devices, [("adapter".to_string(), "radio.adapter".to_string(), vec!["radio.adapter@1".to_string()], "SLZB-MR1".to_string())], "no words of a language in its name");
    assert_eq!(
        adapter_state(&s),
        json!({
            "connected": true, "link": "ethernet", "radios": ["EFR32MG21", "CC2652P7"],
            "radio1": "EFR32MG21", "radio1_role": "zigbee_coordinator", "radio1_temperature": 35.8,
            "radio2": "CC2652P7", "radio2_role": "thread", "radio2_temperature": 34.2,
            "cpu_temperature": 39.4, "leds": true, "night_mode": false
        }),
        "temperatures sent as text or as numbers"
    );
    let diag = s.diagnostic().unwrap();
    assert_eq!(diag["radios"][1], json!({"chip": "CC2652P7", "firmware": 20240716, "role": "thread"}));
}

#[test]
fn restarts_and_lights() {
    testing::reset();
    let a = adapter("10.0.0.20", "DD:88:FC:AA:EE:FF", None);
    let s = open(json!({"host": "10.0.0.20"}), None);
    s.describe().unwrap();
    s.act("adapter", "radio.adapter", "restart", &State::new()).unwrap();
    s.act("adapter", "radio.adapter", "restart_radio", &params(json!({"radio": "EFR32MG21"}))).unwrap();
    s.act("adapter", "radio.adapter", "restart_radio", &params(json!({"radio": "CC2652P7"}))).unwrap();
    let asked: Vec<String> = testing::requests().into_iter().filter(|r| r.contains("/api2")).collect();
    assert_eq!(
        asked,
        ["GET http://10.0.0.20/api2?action=4&cmd=3", "GET http://10.0.0.20/api2?action=4&cmd=1", "GET http://10.0.0.20/api2?action=4&cmd=1&idx=1"],
        "as pysmlight sends them: no idx for the first radio"
    );
    assert_eq!(a.commands.borrow().len(), 3);
    s.act("adapter", "radio.adapter", "set_leds", &params(json!({"on": false}))).unwrap();
    s.act("adapter", "radio.adapter", "set_night_mode", &params(json!({"on": true}))).unwrap();
    let st = adapter_state(&s);
    assert_eq!((st["leds"].clone(), st["night_mode"].clone()), (json!(false), json!(true)));
    assert_eq!(testing::changed_count(), 5);
    assert!(matches!(s.act("adapter", "radio.adapter", "set_leds", &State::new()), Err(Error::Invalid(_))));
    assert!(matches!(s.act("adapter", "radio.adapter", "restart_radio", &params(json!({"radio": "CC2674P10"}))), Err(Error::Invalid(_))));
    assert!(matches!(s.act("adapter", "generic.button", "press", &State::new()), Err(Error::Unsupported(_))));
}

#[test]
fn its_web_interface_password() {
    testing::reset();
    adapter("10.0.0.21", "DD:88:FC:00:00:01", Some("admin:secret"));
    let without = open(json!({"host": "10.0.0.21"}), None);
    assert!(matches!(without.describe(), Err(Error::Invalid(e)) if e.contains("interface web")));
    let wrong = open(json!({"host": "10.0.0.21", "username": "admin"}), Some(json!({"password": "nope"})));
    assert!(matches!(wrong.describe(), Err(Error::Invalid(_))));
    let right = open(json!({"host": "10.0.0.21", "username": "admin"}), Some(json!({"password": "secret"})));
    assert_eq!(right.describe().unwrap().identity.as_deref(), Some("dd88fc000001"));
    right.act("adapter", "radio.adapter", "set_night_mode", &params(json!({"on": true}))).unwrap();
    assert!(!right.diagnostic().unwrap().to_string().contains("secret"));
}

#[test]
fn an_old_firmware_is_asked_to_be_updated() {
    testing::reset();
    testing::answer("GET", "http://10.0.0.22/ha_info", 404, "Not found");
    let s = open(json!({"host": "10.0.0.22"}), None);
    assert!(matches!(s.describe(), Err(Error::Unsupported(e)) if e.contains("mettez-le à jour")));
}

#[test]
fn one_radio_before_2_5_and_on_wifi() {
    testing::reset();
    testing::answer_json(
        "GET",
        "http://10.0.0.23/ha_info",
        &json!({"Info": {"MAC": "DD:88:FC:AA:EE:00", "model": "SLZB-06P10", "sw_version": "v2.3.6", "zb_hw": "CC2674P10", "zb_version": 20240315, "zb_type": 0}}),
    );
    testing::answer_json(
        "GET",
        "http://10.0.0.23/ha_sensors",
        &json!({"Sensors": {"esp32_temp": 41.0, "zb_temp": 36.0, "uptime": 5, "socket_uptime": 0, "ethernet": false, "wifi_connected": true}}),
    );
    let s = open(json!({"host": "10.0.0.23"}), None);
    assert_eq!(s.describe().unwrap().devices.len(), 1);
    let st = adapter_state(&s);
    assert_eq!((st["connected"].clone(), st["link"].clone(), st["radios"].clone()), (json!(false), json!("wifi"), json!(["CC2674P10"])));
    assert!(st.get("radio2").is_none() && st.get("leds").is_none(), "not said: not shown as off");
}

/// The Z-Wave slot of an Ultima left empty is no radio.
#[test]
fn an_empty_slot_is_no_radio() {
    testing::reset();
    testing::answer_json(
        "GET",
        "http://10.0.0.25/ha_info",
        &json!({"Info": {"MAC": "DD:88:FC:AA:EE:01", "model": "SLZB-Ultima3", "sw_version": "v3.0.0", "radios": [
            {"chip_index": 0, "zb_hw": "EFR32MG24", "zb_version": 20250101, "zb_type": 0},
            {"chip_index": 1, "zb_hw": "", "zb_version": -1, "zb_type": -1}
        ]}}),
    );
    testing::answer_json("GET", "http://10.0.0.25/ha_sensors", &json!({"Sensors": {"zb_temp": 30.0, "ethernet": true}}));
    let s = open(json!({"host": "10.0.0.25"}), None);
    let st = adapter_state(&s);
    assert_eq!(st["radios"], json!(["EFR32MG24"]));
    assert!(st.get("radio2").is_none());
}

/// Radio 1 in "Thread + OTBR running on device" (as an SLZB-MR1U answers in v3.4.8): its border
/// router is read on port 8080; of its dataset only the channel is kept, never the network key.
#[test]
fn a_radio_that_is_a_thread_border_router() {
    testing::reset();
    testing::answer_json(
        "GET",
        "http://10.0.0.26/ha_info",
        &json!({"Info": {"MAC": "90:DA:72:00:00:01", "model": "SLZB-MR1U", "sw_version": "v3.4.8", "radios": [
            {"chip_index": 0, "zb_hw": "EFR32MG21", "zb_version": 20241105, "zb_type": 8},
            {"chip_index": 1, "zb_hw": "CC2652P7", "zb_version": 20240316, "zb_type": 0}
        ]}}),
    );
    testing::answer_json("GET", "http://10.0.0.26/ha_sensors", &json!({"Sensors": {"ethernet": true, "socket2_uptime": 6, "otbr_uptime": 17, "otbr_status": 2}}));
    testing::answer_json("GET", "http://10.0.0.26:8080/node", &json!({"NetworkName": "SLZB-a403", "ExtPanId": "5af5e4f0e40db163", "State": 4, "Rloc16": 45056, "NumOfRouter": 1}));
    testing::answer_json(
        "GET",
        "http://10.0.0.26:8080/node/dataset/active",
        &json!({"NetworkKey": "00112233445566778899aabbccddeeff", "NetworkName": "SLZB-a403", "PanId": 41987, "Channel": 15, "PSKc": "ffeeddccbbaa99887766554433221100"}),
    );
    let s = open(json!({"host": "10.0.0.26"}), None);
    let st = adapter_state(&s);
    assert_eq!(st["radio1_role"], "thread");
    assert_eq!(
        (&st["thread_radio"], &st["thread_address"], &st["thread_network"], &st["thread_channel"], &st["thread_state"], &st["thread_routers"]),
        (&json!("EFR32MG21"), &json!("10.0.0.26:8080"), &json!("SLZB-a403"), &json!(15), &json!("leader"), &json!(1))
    );
    let all = st.to_string();
    assert!(!all.contains("00112233") && !all.contains("ffeeddcc"), "no key of the network");
    // Its border router stopped: the radio is still told, its network not.
    testing::answer("GET", "http://10.0.0.26:8080/node", 503, b"");
    let st = adapter_state(&s);
    assert_eq!((&st["thread_state"], st.get("thread_network")), (&json!("disabled"), None));
}

#[test]
fn found_by_the_network_search() {
    testing::reset();
    adapter("10.0.0.20", "DD:88:FC:AA:EE:FF", None);
    let f = Smlight::identify("10.0.0.20", None).unwrap();
    assert_eq!((f.model.as_str(), f.device_id.as_deref(), f.firmware.as_deref()), ("SMLIGHT SLZB-MR1", Some("dd88fcaaeeff"), Some("v2.7.1")));
    // Behind its password: only when it announced itself.
    adapter("10.0.0.21", "DD:88:FC:00:00:01", Some("admin:secret"));
    assert!(Smlight::identify("10.0.0.21", None).is_none());
    assert!(Smlight::identify("10.0.0.21", Some(&json!({"service": "_slzb-06._tcp"}))).unwrap().note.is_some());
    testing::answer_json("GET", "http://10.0.0.24/ha_info", &json!({"Info": {"model": "SomethingElse"}}));
    assert!(Smlight::identify("10.0.0.24", None).is_none());
}

/// Two homes, each with its adapter (at the same address on their own network, one asking a
/// password): each source reads only its own, never takes the other for it, never shows a password.
#[test]
fn nothing_leaks_between_two_installations() {
    testing::reset();
    adapter("10.0.0.20", "DD:88:FC:AA:EE:FF", None);
    let mine = open(json!({"host": "10.0.0.20", "device_id": "DD:88:FC:AA:EE:FF"}), None);
    assert_eq!(mine.describe().unwrap().identity.as_deref(), Some("dd88fcaaeeff"));
    // Another adapter now answers at that address: refused, not read as ours.
    adapter("10.0.0.20", "DD:88:FC:00:00:03", None);
    let mine = open(json!({"host": "10.0.0.20", "device_id": "dd88fcaaeeff"}), None);
    assert!(matches!(mine.read(), Err(Error::Unreachable(e)) if e.contains("address changed")));
    // The other home's, behind its password.
    adapter("10.0.0.20", "DD:88:FC:00:00:02", Some("them:theirs"));
    let theirs = open(json!({"host": "10.0.0.20", "username": "them", "device_id": "dd88fc000002"}), Some(json!({"password": "theirs"})));
    assert!(theirs.read().is_ok());
    assert!(matches!(mine.read(), Err(Error::Invalid(_))), "our source has not their password");
    assert!(!theirs.diagnostic().unwrap().to_string().contains("theirs"));
}

#[test]
fn the_manifest_is_valid() {
    let m: Value = serde_json::from_str(include_str!("../manifest.json")).unwrap();
    assert_eq!(m["version"], env!("CARGO_PKG_VERSION"));
    assert_eq!(m["discovery"]["mdns"][0]["service"], "_slzb-06._tcp");
}

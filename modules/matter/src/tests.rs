use super::*;
use breezone_module_sdk::testing;

const MANIFEST: &str = include_str!("../manifest.json");

fn bytes(value: Value) -> Vec<u8> {
    value.to_string().into_bytes()
}

fn device_type(id: u64) -> Value {
    json!([{"0": id, "1": 1}])
}

/// The shape a Matter server 1.6.1 gave for a bridge of virtual devices, trimmed.
fn bridge() -> Value {
    json!({"node_id": 1, "available": true, "is_bridge": true, "attributes": {
        "0/29/0": device_type(22), "0/40/3": "Probe bridge",
        "1/29/0": device_type(14),
        "2/29/0": device_type(268), "2/57/5": "Lamp", "2/6/0": false, "2/8/0": 127, "2/768/7": 250,
        "2/768/16395": 153, "2/768/16396": 500, "2/768/16394": 16, "2/768/8": 2,
        "3/29/0": device_type(266), "3/57/5": "Plug", "3/6/0": true,
        "4/29/0": device_type(21), "4/57/5": "Door", "4/69/0": true,
        "5/29/0": device_type(770), "5/57/5": "Thermometer", "5/1026/0": 2150
    }})
}

fn others() -> Value {
    json!({"node_id": 2, "available": true, "attributes": {
        "0/40/5": "Remote", "0/47/12": 160,
        "1/29/0": device_type(15), "1/59/1": 0, "1/59/65532": 22,
        "2/29/0": device_type(15), "2/59/1": 0, "2/59/65532": 22,
        "3/29/0": device_type(514), "3/514/0": 0,
        "4/29/0": device_type(514), "4/258/14": 2500,
        "5/29/0": device_type(263), "5/1030/0": 1, "5/1030/1": 1,
        "6/29/0": device_type(118), "6/92/1": 2
    }})
}

fn server(nodes: Value) -> Matter {
    testing::reset();
    testing::incoming(1, bytes(json!({"schema_version": 15, "sdk_version": "matter-server/1.6.1"})));
    testing::incoming(1, bytes(json!({"message_id": "listen", "result": nodes})));
    testing::open(json!({"host": "192.168.1.40"}), None)
}

fn params(value: Value) -> State {
    value.as_object().unwrap().clone()
}

#[test]
fn devices_and_their_states() {
    let m = server(json!([bridge(), others()]));
    let described = m.describe().unwrap();
    let found: Vec<(&str, &str, &str)> = described.devices.iter().map(|d| (d.reference.as_str(), d.kind.as_str(), d.name.as_str())).collect();
    assert_eq!(
        found,
        vec![
            ("server", "other", "Matter"),
            ("1/2", "light", "Lamp"),
            ("1/3", "switch.relay", "Plug"),
            ("1/4", "sensor", "Door"),
            ("1/5", "sensor", "Thermometer"),
            ("2/1", "remote", "Remote · 1"),
            ("2/3", "other", "Remote · 3"),
            ("2/4", "shutter", "Remote · 4"),
            ("2/5", "sensor", "Remote · 5"),
            ("2/6", "sensor", "Remote · 6"),
        ]
    );
    let s = testing::check(&m, MANIFEST);
    assert_eq!(s["server"]["devices"], 2);
    assert_eq!(s["2/3"]["code"], "unsupported");
    assert_eq!((&s["1/2"]["on"], &s["1/2"]["brightness"], &s["1/2"]["color_temp"], &s["1/2"]["color_temp_max"]), (&json!(false), &json!(50), &json!(4000), &json!(6540)));
    assert_eq!((&s["1/3"]["on"], &s["1/4"]["open"], &s["1/5"]["temperature"]), (&json!(true), &json!(false), &json!(21.5)));
    assert_eq!((&s["2/1"]["buttons"], &s["2/4"]["position"]), (&json!(2), &json!(75)));
    assert_eq!((&s["2/5"]["presence"], &s["2/5"]["battery"]), (&json!(true), &json!(80.0)));
    assert_eq!((&s["2/6"]["smoke"], &s["2/6"]["battery"]), (&json!(true), &json!(80.0)));
}

#[test]
fn commands_events_and_presses() {
    let m = server(json!([bridge(), others()]));
    m.describe().unwrap();
    m.act("1/2", "light", "set", &params(json!({"on": true, "brightness": 100, "color_temp": 4000}))).unwrap();
    m.act("2/4", "cover.position", "set", &params(json!({"position": 75}))).unwrap();
    assert!(m.act("1/4", "switch.relay", "set", &params(json!({"on": true}))).is_err());
    let sent: Vec<Value> = testing::sent().iter().map(|(_, d)| serde_json::from_slice(d).unwrap()).collect();
    assert_eq!(sent[0]["command"], "start_listening");
    assert_eq!((&sent[1]["args"]["command_name"], &sent[1]["args"]["payload"]["level"]), (&json!("moveToLevelWithOnOff"), &json!(254)));
    assert_eq!((&sent[2]["args"]["command_name"], &sent[2]["args"]["payload"]["colorTemperatureMireds"]), (&json!("moveToColorTemperature"), &json!(250)));
    assert_eq!((&sent[3]["args"]["endpoint_id"], &sent[3]["args"]["payload"]["liftPercent100thsValue"]), (&json!(4), &json!(2500)));

    m.on_message(1, &bytes(json!({"event": "attribute_updated", "data": [1, "4/69/0", false]}))).unwrap();
    let double = json!({"node_id": 2, "endpoint_id": 2, "cluster_id": 59, "event_id": 6, "data": {"totalNumberOfPressesCounted": 2}});
    m.on_message(1, &bytes(json!({"event": "node_event", "data": double}))).unwrap();
    assert_eq!(testing::presses(), vec![("2/1".to_string(), 2, "double".to_string())]);
    assert!(testing::changed_count() > 0);
    assert_eq!(testing::check(&m, MANIFEST)["1/4"]["open"], true);

    m.on_message(1, &bytes(json!({"event": "node_removed", "data": 2}))).unwrap();
    assert_eq!(m.describe().unwrap().devices.len(), 5);
}

#[test]
fn colours_both_ways() {
    let mut node = bridge();
    node["attributes"]["2/768/16394"] = json!(1);
    node["attributes"]["2/768/0"] = json!(0);
    node["attributes"]["2/768/1"] = json!(254);
    let m = server(json!([node]));
    assert_eq!(testing::check(&m, MANIFEST)["1/2"]["color"], "#ff0000");
    m.act("1/2", "light", "set", &params(json!({"color": "#00ff00"}))).unwrap();
    let last: Value = serde_json::from_slice(&testing::sent().last().unwrap().1).unwrap();
    assert_eq!((&last["args"]["payload"]["hue"], &last["args"]["payload"]["saturation"]), (&json!(85), &json!(254)));
}

/// An Aqara E1 radiator valve shared by an M3 hub: a bridged thermostat that only heats, trimmed.
fn aqara_m3() -> Value {
    json!({"node_id": 7, "available": true, "is_bridge": true, "attributes": {
        "0/29/0": device_type(22), "0/40/1": "Aqara", "0/40/3": "Aqara Hub M3",
        "1/29/0": device_type(14),
        "2/29/0": device_type(769), "2/57/5": "Radiateur chambre", "2/57/1": "Aqara",
        "2/47/12": 174,
        "2/513/0": 1950, "2/513/18": 2100, "2/513/21": 500, "2/513/22": 3000,
        "2/513/27": 2, "2/513/28": 4, "2/513/65532": 1
    }})
}

#[test]
fn a_radiator_valve_is_a_climate_zone() {
    let m = server(json!([aqara_m3()]));
    let described = m.describe().unwrap();
    let valve = described.devices.iter().find(|d| d.reference == "7/2").unwrap();
    assert_eq!((valve.kind.as_str(), valve.name.as_str(), valve.traits.clone()), ("climate.zone", "Radiateur chambre", vec!["climate.zone@1".to_string()]));
    let s = &testing::check(&m, MANIFEST)["7/2"];
    assert_eq!((&s["on"], &s["room_temp"], &s["setpoint"], &s["heat_setpoint"]), (&json!(true), &json!(19.5), &json!(21.0), &json!(21.0)));
    assert_eq!((&s["mode"], &s["demand"], &s["battery"]), (&json!("heating"), &json!(true), &json!(87.0)));
    assert!(s.get("temperature").is_none(), "its temperature is that of the zone");

    m.act("7/2", "climate.zone", "set", &params(json!({"setpoint": 22.5}))).unwrap();
    m.act("7/2", "climate.zone", "set", &params(json!({"on": false, "setpoint": 40}))).unwrap();
    assert!(m.act("7/2", "climate.zone", "set", &params(json!({"mode": "cooling"}))).is_err(), "a valve only heats");
    assert!(m.act("7/2", "climate.zone", "set", &params(json!({"cool_setpoint": 24}))).is_err());
    let sent: Vec<Value> = testing::sent().iter().map(|(_, d)| serde_json::from_slice(d).unwrap()).collect();
    assert_eq!((&sent[1]["command"], &sent[1]["args"]), (&json!("write_attribute"), &json!({"node_id": 7, "attribute_path": "2/513/18", "value": 2250})));
    assert_eq!((&sent[2]["args"]["attribute_path"], &sent[2]["args"]["value"]), (&json!("2/513/28"), &json!(0)));
    assert_eq!((&sent[3]["args"]["attribute_path"], &sent[3]["args"]["value"]), (&json!("2/513/18"), &json!(3000)));
    assert_eq!(sent.len(), 4);

    m.on_message(1, &bytes(json!({"event": "attribute_updated", "data": [7, "2/513/28", 0]}))).unwrap();
    let s = &testing::check(&m, MANIFEST)["7/2"];
    assert_eq!((&s["on"], &s["mode"], &s["demand"]), (&json!(false), &json!("stop"), &json!(false)));
    m.act("7/2", "climate.zone", "set", &params(json!({"on": true}))).unwrap();
    let last: Value = serde_json::from_slice(&testing::sent().last().unwrap().1).unwrap();
    assert_eq!((&last["args"]["attribute_path"], &last["args"]["value"]), (&json!("2/513/28"), &json!(4)));
}

#[test]
fn nothing_of_another_server_shows() {
    server(json!([bridge()])).describe().unwrap();
    let other = server(json!([]));
    assert_eq!(other.describe().unwrap().devices.len(), 1);
    assert!(other.act("1/3", "switch.relay", "set", &params(json!({"on": false}))).is_err());
    server(json!([aqara_m3()])).describe().unwrap();
    let other = server(json!([bridge()]));
    assert!(other.describe().unwrap().devices.iter().all(|d| d.reference != "7/2" && d.name != "Radiateur chambre"));
    assert!(other.act("7/2", "climate.zone", "set", &params(json!({"setpoint": 20}))).is_err());
    server(json!([fan_and_lock()])).describe().unwrap();
    let other = server(json!([bridge()]));
    assert!(other.describe().unwrap().devices.iter().all(|d| !d.reference.starts_with("9/")));
    assert!(other.act("9/1", "fan", "set", &params(json!({"on": true}))).is_err());
    assert!(other.act("9/2", "lock", "set", &params(json!({"locked": false}))).is_err());
}

#[test]
fn addresses_and_silence() {
    assert_eq!(websocket("192.168.1.2").as_deref(), Some("ws://192.168.1.2:5580/ws"));
    assert_eq!(websocket("http://nas.local:5599/").as_deref(), Some("ws://nas.local:5599/ws"));
    assert_eq!(websocket(" "), None);
    testing::reset();
    let m: Matter = testing::open(json!({"host": "192.168.1.40"}), None);
    assert!(m.read().is_err());
}

#[test]
fn network_survey_and_adding() {
    let m = server(json!([bridge()]));
    m.describe().unwrap();
    m.act("server", "network.mesh", "scan", &State::new()).unwrap();
    assert_eq!(testing::check(&m, MANIFEST)["server"]["scanning"], true);
    let map = json!({"nodes": [{"id": "1", "node_id": 1, "kind": "matter", "network_type": "wifi", "available": true},
        {"id": "ap", "kind": "wifi_ap", "network_type": "wifi", "ssid": "secret"}], "connections": [{"source": "1", "target": "ap", "strength": "strong"}]});
    m.on_message(1, &bytes(json!({"message_id": "topology", "result": map}))).unwrap();
    let state = testing::check(&m, MANIFEST)["server"].clone();
    assert_eq!(state["nodes"][0], json!({"id": "1", "ref": "1", "role": "end", "network": "wifi", "online": true}));
    assert_eq!((&state["nodes"][1]["role"], &state["links"][0]["strength"]), (&json!("hub"), &json!("strong")));
    // No name of a device nor of a network in the map.
    assert!(!state["nodes"].to_string().contains("secret") && !state["nodes"].to_string().contains("Lamp"));

    assert!(m.act("server", "network.mesh", "add", &params(json!({"code": "123"}))).is_err());
    m.act("server", "network.mesh", "add", &params(json!({"code": "3497-011-2332"}))).unwrap();
    let last: Value = serde_json::from_slice(&testing::sent().last().unwrap().1).unwrap();
    assert_eq!(last["args"], json!({"code": "34970112332", "network_only": true}));
    m.on_message(1, &bytes(json!({"message_id": "add", "error_code": 1, "details": "not found"}))).unwrap();
    let state = testing::check(&m, MANIFEST)["server"].clone();
    assert_eq!((&state["adding"], &state["add_error"]), (&json!("failed"), &json!("not found")));
    assert!(m.act("server", "network.mesh", "remove", &params(json!({"node": "9"}))).is_err());

    // A device the phone put on the network: taken over there, at its address.
    m.act("server", "network.mesh", "add_on_network", &params(json!({"pin": "20202021", "address": "fd12:3456::7"}))).unwrap();
    let last: Value = serde_json::from_slice(&testing::sent().last().unwrap().1).unwrap();
    assert_eq!((&last["command"], &last["args"]), (&json!("commission_on_network"), &json!({"setup_pin_code": 20202021, "ip_addr": "fd12:3456::7"})));
    assert_eq!(testing::check(&m, MANIFEST)["server"]["adding"], "running");
    for bad in [
        json!({"pin": "0", "address": "192.168.1.9"}),
        json!({"pin": "99999999", "address": "192.168.1.9"}),
        json!({"pin": "12a", "address": "192.168.1.9"}),
        json!({"pin": "20202021", "address": "lamp.local"}),
        json!({"pin": "20202021"}),
    ] {
        assert!(m.act("server", "network.mesh", "add_on_network", &params(bad.clone())).is_err(), "{bad}");
    }
}

#[test]
fn a_server_is_recognised_on_the_network() {
    testing::reset();
    testing::answer_json("GET", "http://192.168.1.40:5580/health", &json!({"version": "1.6.1", "node_count": 2}));
    let found = Matter::identify("192.168.1.40", None).unwrap();
    assert_eq!((found.model.as_str(), found.firmware.as_deref()), ("Matter Server", Some("1.6.1")));
    testing::answer_json("GET", "http://192.168.1.41:5580/health", &json!({"status": "ok"}));
    assert!(Matter::identify("192.168.1.41", None).is_none());
}

/// A ceiling fan with three speeds and auto, rocking and a reverse direction, and a door lock that
/// can also pull its latch, trimmed from what a Matter server gives.
fn fan_and_lock() -> Value {
    json!({"node_id": 9, "available": true, "attributes": {
        "0/40/5": "Salon", "0/47/12": 140,
        "1/29/0": device_type(43), "1/6/0": true,
        "1/514/0": 2, "1/514/1": 2, "1/514/2": 50, "1/514/3": 48, "1/514/7": 3, "1/514/8": 0, "1/514/11": 0, "1/514/65532": 63,
        "2/29/0": device_type(10), "2/257/0": 1, "2/257/65532": 4096
    }})
}

#[test]
fn a_fan_and_a_lock() {
    let m = server(json!([fan_and_lock()]));
    let described = m.describe().unwrap();
    let kinds: Vec<(&str, &str)> = described.devices.iter().map(|d| (d.reference.as_str(), d.kind.as_str())).collect();
    assert!(kinds.contains(&("9/1", "fan")) && kinds.contains(&("9/2", "lock")), "{kinds:?}");
    let fan = described.devices.iter().find(|d| d.reference == "9/1").unwrap();
    assert_eq!(fan.traits, vec!["fan@1".to_string()], "its on/off is the fan's, not a relay");
    let s = testing::check(&m, MANIFEST);
    let f = &s["9/1"];
    assert_eq!((&f["on"], &f["speed"], &f["preset"], &f["oscillating"], &f["direction"]), (&json!(true), &json!(48), &json!("Moyen"), &json!(false), &json!("forward")));
    assert_eq!(f["presets"], json!(["Faible", "Moyen", "Fort", "Auto"]));
    let l = &s["9/2"];
    assert_eq!((&l["locked"], &l["status"], &l["openable"], &l["battery"]), (&json!(true), &json!("locked"), &json!(true), &json!(70.0)));

    m.act("9/1", "fan", "set", &params(json!({"speed": 80}))).unwrap();
    m.act("9/1", "fan", "set", &params(json!({"preset": "Auto", "oscillating": true, "direction": "reverse"}))).unwrap();
    m.act("9/1", "fan", "set", &params(json!({"on": false}))).unwrap();
    m.act("9/1", "fan", "set", &params(json!({"on": true}))).unwrap();
    assert!(m.act("9/1", "fan", "set", &params(json!({"preset": "Intelligent"}))).is_err(), "not in its sequence");
    m.act("9/2", "lock", "set", &params(json!({"locked": false}))).unwrap();
    m.act("9/2", "lock", "open", &State::new()).unwrap();
    let sent: Vec<Value> = testing::sent().iter().skip(1).map(|(_, d)| serde_json::from_slice(d).unwrap()).collect();
    let writes: Vec<(String, Value)> =
        sent.iter().filter(|m| m["command"] == "write_attribute").map(|m| (m["args"]["attribute_path"].as_str().unwrap().to_string(), m["args"]["value"].clone())).collect();
    assert_eq!(
        writes,
        vec![
            ("1/514/2".to_string(), json!(80)),
            ("1/514/0".to_string(), json!(5)),
            ("1/514/8".to_string(), json!(1)),
            ("1/514/11".to_string(), json!(1)),
            ("1/514/0".to_string(), json!(0)),
            ("1/514/0".to_string(), json!(4)),
        ]
    );
    let locks: Vec<&Value> = sent.iter().filter(|m| m["command"] == "device_command").collect();
    assert_eq!((&locks[0]["args"]["command_name"], &locks[0]["args"]["timed_request_timeout_ms"]), (&json!("unlockDoor"), &json!(10_000)));
    assert_eq!(locks[1]["args"]["command_name"], "unboltDoor");

    // Off, and a lock that cannot pull its latch.
    let mut node = fan_and_lock();
    node["attributes"]["1/514/0"] = json!(0);
    node["attributes"]["1/514/3"] = json!(0);
    node["attributes"]["2/257/0"] = json!(2);
    node["attributes"]["2/257/65532"] = json!(0);
    let m = server(json!([node]));
    let s = testing::check(&m, MANIFEST);
    assert_eq!((&s["9/1"]["on"], &s["9/2"]["status"], &s["9/2"]["openable"]), (&json!(false), &json!("unlocked"), &json!(false)));
    assert!(m.act("9/2", "lock", "open", &State::new()).is_err());
}

/// With a Thread border router given, the Matter server gets its network (read from it, as hex)
/// once per connection, and new devices may be taken onto it over its Bluetooth; the network key
/// is never in the states nor in the logs.
#[test]
fn the_thread_network_of_a_border_router() {
    testing::reset();
    testing::incoming(1, bytes(json!({"schema_version": 15, "sdk_version": "matter-server/1.6.1", "bluetooth_enabled": true})));
    testing::incoming(1, bytes(json!({"message_id": "listen", "result": []})));
    let dataset = "0e080000000000010000000300000f35060004001fffe00208";
    testing::answer("GET", "http://192.168.1.62:8080/node/dataset/active", 200, format!("{dataset}\n"));
    let m: Matter = testing::open(json!({"host": "192.168.1.40", "thread_border_router": "192.168.1.62:8080"}), None);
    let states = m.read().unwrap();
    m.read().unwrap();
    let given: Vec<Value> = testing::sent().iter().map(|(_, d)| serde_json::from_slice::<Value>(d).unwrap()).filter(|m| m["command"] == "set_thread_dataset").collect();
    assert_eq!(given.len(), 1, "once per connection");
    // The border router formed another network: given again, at the next check only.
    let count = || testing::sent().iter().filter(|(_, d)| serde_json::from_slice::<Value>(d).unwrap()["command"] == "set_thread_dataset").count();
    testing::answer("GET", "http://192.168.1.62:8080/node/dataset/active", 200, "0e08000000000002");
    m.read().unwrap();
    assert_eq!(count(), 1);
    let now = host::now();
    for (later, times) in [(THREAD_CHECK_S, 2), (2 * THREAD_CHECK_S, 2)] {
        // The server said something meanwhile: the connection is the same.
        m.connection.borrow_mut().as_mut().unwrap().1 = now + later;
        testing::set_now(now + later);
        m.read().unwrap();
        assert_eq!(count(), times);
    }
    assert_eq!(given[0]["args"]["dataset"], dataset);
    m.act("server", "network.mesh", "add", &params(json!({"code": "3497-011-2332"}))).unwrap();
    let last: Value = serde_json::from_slice(&testing::sent().last().unwrap().1).unwrap();
    assert_eq!(last["args"]["network_only"], false);
    assert!(!format!("{states:?}").contains(dataset));
    assert!(!format!("{:?}", testing::logs()).contains(dataset));

    // A server without Bluetooth reaches only the devices already on the network (the phone puts
    // new ones there), border router or not.
    testing::reset();
    testing::incoming(1, bytes(json!({"schema_version": 15, "sdk_version": "matter-server/1.6.1", "bluetooth_enabled": false})));
    testing::incoming(1, bytes(json!({"message_id": "listen", "result": []})));
    testing::answer("GET", "http://192.168.1.62:8080/node/dataset/active", 200, format!("{dataset}\n"));
    let m: Matter = testing::open(json!({"host": "192.168.1.40", "thread_border_router": "192.168.1.62:8080"}), None);
    m.read().unwrap();
    m.act("server", "network.mesh", "add", &params(json!({"code": "3497-011-2332"}))).unwrap();
    let last: Value = serde_json::from_slice(&testing::sent().last().unwrap().1).unwrap();
    assert_eq!(last["args"]["network_only"], true);

    // Without one, as before; a border router that answers nothing gives nothing.
    let m = server(json!([]));
    m.read().unwrap();
    m.act("server", "network.mesh", "add", &params(json!({"code": "3497-011-2332"}))).unwrap();
    let sent: Vec<Value> = testing::sent().iter().map(|(_, d)| serde_json::from_slice(d).unwrap()).collect();
    assert!(sent.iter().all(|m| m["command"] != "set_thread_dataset"));
    assert_eq!(sent.last().unwrap()["args"]["network_only"], true);
    assert!(Matter::open(json!({"host": "192.168.1.40", "thread_border_router": "x y"}), None).is_err());
}

/// The border routers the server heard, as it gives them: an SLZB and the three routers of a Nest
/// Wifi, two separate networks.
fn border_routers() -> Value {
    json!([
        {"extAddressHex": "7E8654F1B6AC6403", "addresses": ["192.168.1.62", "fe80::90da:72ff:fef6:c188"], "extendedPanIdHex": "5AF5E4F0E40DB163",
         "hostname": "SLZB-MR1U.local", "networkName": "SLZB-a403", "vendorName": "OpenThread", "modelName": "BorderRouter"},
        {"extAddressHex": "5EB8A50DE95F5583", "addresses": ["192.168.1.38"], "extendedPanIdHex": "799F0B2B7AEF3EE1",
         "hostname": "7e91c748ff3829dcc87ef4416b2530b5.local", "networkName": "NEST-PAN-67BC", "vendorName": "Google Inc.", "modelName": "Nest Wifi Router"},
        {"extAddressHex": "7A5DF4EBEB855BBE", "addresses": ["192.168.1.26"], "extendedPanIdHex": "799F0B2B7AEF3EE1",
         "hostname": "869cfc52fc262e98d8a075566b251361.local", "networkName": "NEST-PAN-67BC", "vendorName": "Google Inc.", "modelName": "Nest Wifi Router"},
        {"extAddressHex": "62C1B2A40E7D019F", "addresses": ["192.168.1.45"], "extendedPanIdHex": "799F0B2B7AEF3EE1",
         "hostname": "fuchsia-1c53-f9f6-978f.local", "networkName": "NEST-PAN-67BC", "vendorName": "Google Inc.", "modelName": "Google Nest Hub"}
    ])
}

/// Before any device, the map shows the border routers, named as they announce themselves, each with
/// the number of its Thread network: the one chosen for Matter first. Never the name of a network.
#[test]
fn the_map_shows_the_border_routers_by_their_names() {
    let m = server(json!([]));
    m.act("server", "network.mesh", "scan", &State::new()).unwrap();
    let asked: Vec<Value> = testing::sent().iter().map(|(_, d)| serde_json::from_slice(d).unwrap()).collect();
    assert!(asked.iter().any(|m| m["command"] == "get_thread_border_routers"), "{asked:?}");
    m.on_message(1, &bytes(json!({"message_id": "topology", "result": {"nodes": [], "connections": []}}))).unwrap();
    m.on_message(1, &bytes(json!({"message_id": "routers", "result": border_routers()}))).unwrap();
    let nodes = testing::check(&m, MANIFEST)["server"]["nodes"].clone();
    let labels: Vec<&str> = nodes.as_array().unwrap().iter().map(|n| n["label"].as_str().unwrap()).collect();
    assert_eq!(labels, ["SLZB-MR1U", "Nest Wifi Router #5583", "Nest Wifi Router #5BBE", "Google Nest Hub #019F"]);
    assert_eq!(nodes[0], json!({"id": "thread:7E8654F1B6AC6403", "ref": null, "role": "hub", "network": "thread", "online": true, "label": "SLZB-MR1U", "group": 1}));
    let groups: Vec<&Value> = nodes.as_array().unwrap().iter().map(|n| &n["group"]).collect();
    assert_eq!(groups, [&json!(1), &json!(2), &json!(2), &json!(2)]);
    assert!(!nodes.to_string().contains("SLZB-a403") && !nodes.to_string().contains("NEST-PAN") && !nodes.to_string().contains("799F0B2B"));

    // The SLZB chosen for Matter: every network still drawn, its own first and marked.
    testing::reset();
    testing::incoming(1, bytes(json!({"schema_version": 15, "sdk_version": "matter-server/1.6.1"})));
    testing::incoming(1, bytes(json!({"message_id": "listen", "result": []})));
    let m: Matter = testing::open(json!({"host": "192.168.1.40", "thread_border_router": "192.168.1.62:8080"}), None);
    m.read().unwrap();
    m.on_message(1, &bytes(json!({"message_id": "routers", "result": border_routers()}))).unwrap();
    let nodes = testing::check(&m, MANIFEST)["server"]["nodes"].clone();
    assert_eq!(nodes.as_array().unwrap().len(), 4, "{nodes}");
    assert_eq!((&nodes[0]["label"], &nodes[0]["group"], &nodes[0]["matter"]), (&json!("SLZB-MR1U"), &json!(1), &json!(true)));
    assert_eq!((&nodes[1]["group"], &nodes[1]["matter"]), (&json!(2), &Value::Null));

    // The network of the Nest chosen for the phone: theirs first and marked.
    testing::reset();
    testing::incoming(1, bytes(json!({"schema_version": 15, "sdk_version": "matter-server/1.6.1"})));
    testing::incoming(1, bytes(json!({"message_id": "listen", "result": []})));
    let nest: Matter = testing::open(json!({"host": "192.168.1.40", "thread_network": "799f0b2b7aef3ee1"}), None);
    nest.read().unwrap();
    nest.on_message(1, &bytes(json!({"message_id": "routers", "result": border_routers()}))).unwrap();
    let nodes = testing::check(&nest, MANIFEST)["server"]["nodes"].clone();
    let marked: Vec<(&Value, &Value, &Value)> = nodes.as_array().unwrap().iter().map(|n| (&n["label"], &n["group"], &n["matter"])).collect();
    assert_eq!(marked[0], (&json!("SLZB-MR1U"), &json!(2), &Value::Null), "{nodes}");
    assert_eq!(marked[1], (&json!("Nest Wifi Router #5583"), &json!(1), &json!(true)), "{nodes}");

    // Once a device is added, the server draws the border router itself: named, not twice.
    let map =
        json!({"nodes": [{"id": "br1", "kind": "border_router", "network_type": "thread", "ext_address": "7e8654f1b6ac6403", "network_name": "SLZB-a403"}], "connections": []});
    m.on_message(1, &bytes(json!({"message_id": "topology", "result": map}))).unwrap();
    let nodes = testing::check(&m, MANIFEST)["server"]["nodes"].clone();
    assert_eq!(nodes[0], json!({"id": "br1", "ref": null, "role": "hub", "network": "thread", "online": true, "label": "SLZB-MR1U", "group": 1, "matter": true}));
    assert_eq!(nodes.as_array().unwrap().len(), 4, "{nodes}");
}

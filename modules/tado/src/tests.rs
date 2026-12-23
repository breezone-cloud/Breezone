use super::*;
use breezone_module_sdk::{testing, Header};
use std::cell::Cell;
use std::rc::Rc;

const MANIFEST: &str = include_str!("../manifest.json");
const NOW: i64 = 1_800_000_000;

/// The states of a V3+ home, as tado° writes them.
fn states() -> Value {
    let heating = |power: &str, t: Value, inside: f64, demand: f64| {
        json!({"tadoMode": "HOME", "setting": {"type": "HEATING", "power": power, "temperature": t}, "overlayType": null, "link": {"state": "ONLINE"},
            "activityDataPoints": {"heatingPower": {"type": "PERCENTAGE", "percentage": demand}},
            "sensorDataPoints": {"insideTemperature": {"celsius": inside, "fahrenheit": 70.0}, "humidity": {"type": "PERCENTAGE", "percentage": 40.5}}})
    };
    let mut offline = heating("ON", json!({"celsius": 19}), 18.0, 0.0);
    offline["link"] = json!({"state": "OFFLINE", "reason": {"code": "disconnectedDevice"}});
    json!({"zoneStates": {
        "0": {"tadoMode": "HOME", "setting": {"type": "HOT_WATER", "power": "ON", "temperature": null}, "link": {"state": "ONLINE"}, "activityDataPoints": {}, "sensorDataPoints": {}},
        "1": heating("ON", json!({"celsius": 21, "fahrenheit": 69.8}), 19.45, 60.0),
        "2": heating("OFF", Value::Null, 17.0, 0.0),
        "3": {"tadoMode": "HOME", "setting": {"type": "AIR_CONDITIONING", "power": "ON", "mode": "COOL", "temperature": {"celsius": 24}, "fanLevel": "LEVEL2", "verticalSwing": "ON"},
            "link": {"state": "ONLINE"}, "activityDataPoints": {"acPower": {"value": "ON"}}, "sensorDataPoints": {"insideTemperature": {"celsius": 26.1}, "humidity": {"percentage": 50}}},
        "4": offline
    }})
}

fn quota(left: i64, day: i64) -> Vec<Header> {
    let h = |name: &str, value: String| Header { name: name.into(), value };
    vec![h("RateLimit-Policy", format!("\"perday\";q={day};w=86400")), h("RateLimit", format!("\"perday\";r={left}"))]
}

fn account() {
    testing::reset();
    testing::set_now(NOW);
    testing::access_token("ACCESS");
}

/// A V3+ home whose account has `day` requests a day; how many were taken.
fn home(day: i64) -> Rc<Cell<i64>> {
    account();
    testing::account("tado", &json!({"refresh_token": "R", "homes": [{"id": 7, "name": "Maison", "x": false}]}));
    testing::answer_json(
        "GET",
        "/homes/7/zones",
        &json!([
            {"id": 0, "name": "Eau chaude", "type": "HOT_WATER"}, {"id": 1, "name": "Salon", "type": "HEATING"}, {"id": 2, "name": "Chambre", "type": "HEATING"},
            {"id": 3, "name": "Bureau", "type": "AIR_CONDITIONING"}, {"id": 4, "name": "Cave", "type": "HEATING"}
        ]),
    );
    testing::answer_json("GET", "/zones/0/capabilities", &json!({"type": "HOT_WATER", "canSetTemperature": false}));
    testing::answer_json(
        "GET",
        "/zones/3/capabilities",
        &json!({"type": "AIR_CONDITIONING",
            "COOL": {"temperatures": {"celsius": {"min": 18, "max": 30, "step": 1}}, "fanLevel": ["LEVEL1", "LEVEL2", "LEVEL3", "LEVEL4", "AUTO"], "verticalSwing": ["OFF", "ON"]},
            "HEAT": {"temperatures": {"celsius": {"min": 16, "max": 22, "step": 1}}, "fanLevel": ["LEVEL1", "AUTO"], "verticalSwing": ["OFF", "ON"]},
            "FAN": {"fanLevel": ["LEVEL1", "LEVEL2"]},
            "initialStates": {"mode": "COOL", "modes": {"HEAT": {"temperature": {"celsius": 21}, "fanLevel": "LEVEL1", "verticalSwing": "OFF"}}}}),
    );
    testing::answer_json("GET", "/defaultOverlay", &json!({"terminationCondition": {"type": "TIMER", "durationInSeconds": 1800}}));
    let taken = Rc::new(Cell::new(0));
    let count = Rc::clone(&taken);
    testing::respond("GET", "/homes/7/zoneStates", move |headers, _| {
        assert!(headers.contains(&("Authorization", "Bearer ACCESS")));
        count.set(count.get() + 1);
        host::Answer { status: 200, headers: quota(day - count.get(), day), body: states().to_string().into_bytes() }
    });
    taken
}

/// Keeps the body of the orders `method` at `url`.
fn orders(method: &str, url: &str) -> Rc<RefCell<Vec<Value>>> {
    let sent = Rc::new(RefCell::new(vec![]));
    let kept = Rc::clone(&sent);
    testing::respond(method, url, move |_, body| {
        kept.borrow_mut().push(serde_json::from_slice(body).unwrap_or(Value::Null));
        host::Answer { status: 200, headers: vec![], body: vec![] }
    });
    sent
}

fn open() -> Tado {
    testing::open(json!({}), None)
}

fn params(v: Value) -> State {
    v.as_object().unwrap().clone().into_iter().collect()
}

#[test]
fn a_home_is_read() {
    home(100);
    let s = testing::check(&open(), MANIFEST);
    let salon = &s["7-1"];
    assert_eq!((salon["on"].clone(), salon["mode"].clone(), salon["setpoint"].as_f64(), salon["room_temp"].as_f64()), (json!(true), json!("heating"), Some(21.0), Some(19.45)));
    assert_eq!((salon["demand"].clone(), salon["humidity"].clone()), (json!(true), json!(41)));
    assert_eq!((s["7-2"]["on"].clone(), s["7-2"]["mode"].clone(), s["7-2"].get("setpoint")), (json!(false), json!("stop"), None));
    assert_eq!((s["7-3"]["mode"].clone(), s["7-3"]["speed"].clone(), s["7-3"]["demand"].clone()), (json!("cooling"), json!(50), json!(true)));
    assert_eq!((s["7-0"]["on"].clone(), s["7-away"]["on"].clone()), (json!(true), json!(false)));
    assert!(!s.contains_key("7-4"), "out of reach");
}

#[test]
fn the_requests_of_a_free_account_last_the_day() {
    let taken = home(100);
    let mut t = open();
    t.describe().unwrap();
    for minute in 0..24 * 60 {
        testing::set_now(NOW + minute * 60);
        assert_eq!(t.read().unwrap().len(), 5);
        if minute % 300 == 0 {
            // Restarted: what was read is not asked again.
            t = open();
        }
    }
    let all = testing::requests().len();
    assert!((50..=60).contains(&taken.get()), "{} readings", taken.get());
    assert!(all <= 70, "{all} requests in the day");
}

#[test]
fn a_subscription_is_read_every_minute() {
    let taken = home(20_000);
    let t = open();
    for minute in 0..60 {
        testing::set_now(NOW + minute * 60);
        t.read().unwrap();
    }
    assert_eq!(taken.get(), 60);
}

#[test]
fn no_request_is_made_once_the_day_is_used_up() {
    home(100);
    let t = open();
    t.read().unwrap();
    testing::respond("PUT", "/overlay", |_, _| host::Answer {
        status: 429,
        headers: vec![Header { name: "ratelimit".into(), value: "\"perday\";r=0;t=900".into() }],
        body: vec![],
    });
    let order = || t.act("7-1", CLIMATE, "set", &params(json!({"setpoint": 20})));
    assert!(matches!(order(), Err(Error::Unreachable(m)) if m == api::SPENT));
    let before = testing::requests().len();
    assert!(order().is_err());
    assert_eq!(testing::requests().len(), before, "it waits for the refill");
    assert_eq!(t.read().unwrap().len(), 5, "the last state is still told");
    orders("PUT", "/overlay");
    testing::set_now(NOW + 901);
    order().unwrap();
}

#[test]
fn a_room_is_set_until_when_its_user_chose() {
    home(100);
    let t = open();
    t.read().unwrap();
    let sent = orders("PUT", "/homes/7/zones/1/overlay");
    t.act("7-1", CLIMATE, "set", &params(json!({"setpoint": 19.5}))).unwrap();
    assert_eq!(
        sent.borrow()[0],
        json!({"setting": {"type": "HEATING", "power": "ON", "temperature": {"celsius": 19.5}}, "termination": {"typeSkillBasedApp": "TIMER", "durationInSeconds": 1800}})
    );
    t.act("7-1", CLIMATE, "set", &params(json!({"on": false}))).unwrap();
    assert_eq!(sent.borrow()[1]["setting"], json!({"type": "HEATING", "power": "OFF"}));
    let s: BTreeMap<String, State> = t.read().unwrap().into_iter().collect();
    assert_eq!((s["7-1"]["on"].clone(), s["7-1"]["demand"].clone()), (json!(false), json!(false)), "told without another request");
    // On again: at the setpoint it had.
    t.act("7-1", CLIMATE, "set", &params(json!({"on": true}))).unwrap();
    assert_eq!(sent.borrow()[2]["setting"]["temperature"], json!({"celsius": 19.5}));
    assert_eq!(testing::requests().iter().filter(|r| r.contains("defaultOverlay")).count(), 1);
    assert!(matches!(t.act("7-1", CLIMATE, "set", &params(json!({"mode": "cooling"}))), Err(Error::Unsupported(_))));
    assert!(matches!(t.act("8-1", CLIMATE, "set", &params(json!({"on": true}))), Err(Error::Invalid(_))));
}

#[test]
fn an_air_conditioner_gets_all_its_mode_takes() {
    home(100);
    let t = open();
    t.read().unwrap();
    let sent = orders("PUT", "/homes/7/zones/3/overlay");
    let set = |p: Value| {
        t.act("7-3", CLIMATE, "set", &params(p)).unwrap();
        sent.borrow().last().unwrap()["setting"].clone()
    };
    assert_eq!(
        set(json!({"speed": 100})),
        json!({"type": "AIR_CONDITIONING", "power": "ON", "mode": "COOL", "fanLevel": "LEVEL4", "verticalSwing": "ON", "temperature": {"celsius": 24.0}})
    );
    // 24 °C is too much for its heating.
    assert_eq!(
        set(json!({"mode": "heating"})),
        json!({"type": "AIR_CONDITIONING", "power": "ON", "mode": "HEAT", "fanLevel": "LEVEL1", "verticalSwing": "OFF", "temperature": {"celsius": 22.0}})
    );
    assert_eq!(set(json!({"mode": "fan", "speed": 0})), json!({"type": "AIR_CONDITIONING", "power": "ON", "mode": "FAN", "fanLevel": "LEVEL1"}));
    assert!(matches!(t.act("7-3", CLIMATE, "set", &params(json!({"mode": "dry"}))), Err(Error::Unsupported(_))));
}

#[test]
fn an_air_conditioner_starts_again_as_it_was() {
    home(20_000);
    let t = open();
    t.read().unwrap();
    let sent = orders("PUT", "/homes/7/zones/3/overlay");
    let on = |t: &Tado| {
        t.act("7-3", CLIMATE, "set", &params(json!({"on": true}))).unwrap();
        sent.borrow().last().unwrap()["setting"].clone()
    };
    t.act("7-3", CLIMATE, "set", &params(json!({"mode": "heating", "setpoint": 20}))).unwrap();
    let heating = sent.borrow()[0]["setting"].clone();
    t.act("7-3", CLIMATE, "set", &params(json!({"on": false}))).unwrap();
    assert_eq!(on(&t), heating);
    // Switched off from the tado° app, then Breezone restarted.
    testing::respond("GET", "/homes/7/zoneStates", |_, _| {
        let mut s = states();
        s["zoneStates"]["3"]["setting"] = json!({"type": "AIR_CONDITIONING", "power": "OFF"});
        host::Answer { status: 200, headers: quota(19_000, 20_000), body: s.to_string().into_bytes() }
    });
    testing::set_now(NOW + 120);
    t.read().unwrap();
    assert_eq!(on(&open()), heating);
}

#[test]
fn the_hot_water_the_schedules_and_the_presence() {
    home(100);
    let t = open();
    t.read().unwrap();
    let water = orders("PUT", "/homes/7/zones/0/overlay");
    t.act("7-0", SWITCH, "set", &params(json!({"on": true}))).unwrap();
    assert_eq!(water.borrow()[0]["setting"], json!({"type": "HOT_WATER", "power": "ON"}));
    let presence = orders("PUT", "/homes/7/presenceLock");
    t.act("7-away", SWITCH, "set", &params(json!({"on": true}))).unwrap();
    assert_eq!(presence.borrow()[0], json!({"homePresence": "AWAY"}));
    // Without the presence of the phones, back home is an order too.
    let automatic = orders("DELETE", "/homes/7/presenceLock");
    let back = |state: Value| {
        testing::answer_json("GET", "/homes/7/state", &state);
        t.act("7-away", SWITCH, "set", &params(json!({"on": false}))).unwrap();
        (presence.borrow().len(), automatic.borrow().len())
    };
    assert_eq!(back(json!({"presence": "AWAY", "presenceLocked": true})), (2, 0));
    assert_eq!(back(json!({"presence": "AWAY", "presenceLocked": true, "showSwitchToAutoGeofencingButton": false})), (3, 0));
    assert_eq!(back(json!({"presence": "AWAY", "presenceLocked": true, "showSwitchToAutoGeofencingButton": true})), (3, 1));
    assert_eq!(back(json!({"presence": "HOME", "presenceLocked": false})), (3, 2));
    assert_eq!(presence.borrow()[1], json!({"homePresence": "HOME"}));
    let resumed = orders("DELETE", "/homes/7/overlay?rooms=1,2,3,4");
    t.act("7-resume", BUTTON, "press", &State::new()).unwrap();
    assert_eq!(resumed.borrow().len(), 1);
}

#[test]
fn a_tado_x_home() {
    account();
    testing::account("tado", &json!({"refresh_token": "R", "homes": [{"id": 9, "name": "Chalet", "x": true}]}));
    testing::answer_json(
        "GET",
        "hops.tado.com/homes/9/roomsAndDevices",
        &json!({"rooms": [{"roomId": 2, "roomName": "Salon", "deviceManualControlTermination": {"type": "NEXT_TIME_BLOCK", "durationInSeconds": null}, "devices": []}], "otherDevices": []}),
    );
    testing::answer_json(
        "GET",
        "hops.tado.com/homes/9/rooms",
        &json!([{"id": 2, "name": "Salon", "sensorDataPoints": {"insideTemperature": {"value": 22.2}, "humidity": {"percentage": 62}},
            "setting": {"power": "ON", "temperature": {"value": 21}}, "manualControlTermination": null, "heatingPower": {"percentage": 0}, "connection": {"state": "CONNECTED"}}]),
    );
    testing::answer_json(
        "GET",
        "hops.tado.com/homes/9/roomsAndDevices",
        &json!({"rooms": [{"roomId": 2, "roomName": "Salon", "deviceManualControlTermination": {"type": "NEXT_TIME_BLOCK", "durationInSeconds": null}, "devices": []}], "otherDevices": []}),
    );
    let t = open();
    let s = testing::check(&t, MANIFEST);
    assert_eq!((s["9-2"]["room_temp"].as_f64(), s["9-2"]["setpoint"].as_f64(), s["9-2"]["demand"].clone()), (Some(22.2), Some(21.0), json!(false)));
    assert!(!s.contains_key("9-away"));
    let sent = orders("POST", "hops.tado.com/homes/9/rooms/2/manualControl");
    t.act("9-2", CLIMATE, "set", &params(json!({"setpoint": 23}))).unwrap();
    t.act("9-2", CLIMATE, "set", &params(json!({"mode": "stop"}))).unwrap();
    assert_eq!(sent.borrow()[0], json!({"setting": {"power": "ON", "temperature": {"value": 23.0}}, "termination": {"type": "NEXT_TIME_BLOCK"}}));
    assert_eq!(sent.borrow()[1]["setting"], json!({"power": "OFF", "temperature": null}));
    let resumed = orders("POST", "/homes/9/quickActions/resumeSchedule");
    t.act("9-resume", BUTTON, "press", &State::new()).unwrap();
    assert_eq!(resumed.borrow().len(), 1);
}

#[test]
fn the_account_is_linked_with_a_code() {
    account();
    testing::account("tado", &json!({}));
    testing::answer_json(
        "POST",
        "login.tado.com/oauth2/device_authorize",
        &json!({"device_code": "DEVICE", "expires_in": 300, "interval": 5, "user_code": "7BQ5ZQ", "verification_uri": "https://login.tado.com/oauth2/device"}),
    );
    Account::check().unwrap();
    let a = host::account("tado").unwrap();
    assert_eq!((a["pending"].clone(), a["shown"]["link"]["code"].clone()), (json!(true), json!("7BQ5ZQ")));

    testing::answer("POST", "login.tado.com/oauth2/token", 400, r#"{"error": "authorization_pending"}"#);
    Account::check().unwrap();
    assert_eq!(host::account("tado").unwrap()["device_code"], "DEVICE", "the same code still waits");

    testing::account("tado", &json!({"device_code": "DEVICE", "shown": {"link": {"code": "7BQ5ZQ"}}}));
    testing::answer_json("POST", "login.tado.com/oauth2/token", &json!({"access_token": "ACCESS", "expires_in": 599, "refresh_token": "R1"}));
    testing::answer_json("GET", "/me", &json!({"homes": [{"id": 7, "name": "Maison"}, {"id": 9, "name": "Chalet"}]}));
    testing::answer_json("GET", "/homes/7", &json!({"generation": "PRE_LINE_X"}));
    testing::answer_json("GET", "/homes/9", &json!({"generation": "LINE_X"}));
    Account::check().unwrap();
    let a = host::account("tado").unwrap();
    assert_eq!((a["refresh_token"].clone(), a.get("device_code"), a.get("pending"), a["expires_at"].clone()), (json!("R1"), None, None, json!(NOW + 599)));
    assert_eq!(a["shown"], json!({"link": null, "name": "Maison, Chalet"}));
    assert_eq!(homes_of(&a).iter().map(|h| (h.id, h.x)).collect::<Vec<_>>(), [(7, false), (9, true)]);
}

#[test]
fn a_code_not_confirmed_in_time_gives_way_to_another() {
    account();
    testing::account("tado", &json!({"device_code": "OLD"}));
    testing::answer("POST", "login.tado.com/oauth2/token", 400, r#"{"error": "expired_token"}"#);
    testing::answer_json("POST", "login.tado.com/oauth2/device_authorize", &json!({"device_code": "NEW", "user_code": "AAAA11"}));
    Account::check().unwrap();
    assert_eq!(host::account("tado").unwrap()["device_code"], "NEW");
}

#[test]
fn a_tado_x_room_ends_only_as_tado_x_knows() {
    account();
    testing::account("tado", &json!({"refresh_token": "R", "homes": [{"id": 9, "name": "Chalet", "x": true}]}));
    testing::answer_json("GET", "hops.tado.com/homes/9/rooms", &json!([]));
    let room = |id: i64, end: Value| json!({"roomId": id, "roomName": "Salon", "deviceManualControlTermination": end, "devices": []});
    testing::answer_json(
        "GET",
        "hops.tado.com/homes/9/roomsAndDevices",
        &json!({"rooms": [room(1, Value::Null), room(2, json!({"type": "TADO_MODE"})), room(3, json!({"type": "MANUAL"}))]}),
    );
    let t = open();
    t.describe().unwrap();
    for (id, end) in [(1, "NEXT_TIME_BLOCK"), (2, "NEXT_TIME_BLOCK"), (3, "MANUAL")] {
        let sent = orders("POST", &format!("hops.tado.com/homes/9/rooms/{id}/manualControl"));
        t.act(&format!("9-{id}"), CLIMATE, "set", &params(json!({"setpoint": 20}))).unwrap();
        assert_eq!(sent.borrow()[0]["termination"], json!({"type": end}));
    }
    assert!(!testing::requests().iter().any(|r| r.contains("defaultOverlay")));
}

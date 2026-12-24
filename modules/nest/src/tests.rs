use super::*;
use breezone_module_sdk::{serde_json, testing};
use std::rc::Rc;
use thermostat::{CLIMATE, SWITCH};

const MANIFEST: &str = include_str!("../manifest.json");
const NOW: i64 = 1_800_000_000;
const LIST: &str = "/v1/enterprises/project-1/devices";

type Asked = Rc<RefCell<Vec<(String, Value)>>>;

fn params(v: Value) -> State {
    v.as_object().cloned().unwrap_or_default()
}

fn thermostat(id: &str, changes: Value) -> Value {
    let mut traits = json!({
        "Info": {"customName": ""}, "Connectivity": {"status": "ONLINE"}, "Humidity": {"ambientHumidityPercent": 41.6}, "Temperature": {"ambientTemperatureCelsius": 19.759_995},
        "Fan": {"timerMode": "OFF"}, "ThermostatHvac": {"status": "HEATING"}, "ThermostatMode": {"availableModes": ["HEAT", "COOL", "HEATCOOL", "OFF"], "mode": "HEAT"},
        "ThermostatEco": {"availableModes": ["MANUAL_ECO", "OFF"], "mode": "OFF", "heatCelsius": 15.0, "coolCelsius": 27.0}, "ThermostatTemperatureSetpoint": {"heatCelsius": 20.488_89}});
    for (k, v) in changes.as_object().cloned().unwrap_or_default() {
        traits[k] = v;
    }
    let traits: Map<String, Value> = traits.as_object().cloned().unwrap_or_default().into_iter().map(|(k, v)| (format!("sdm.devices.traits.{k}"), v)).collect();
    json!({"name": format!("enterprises/project-1/devices/{id}"), "type": "sdm.devices.types.THERMOSTAT", "traits": traits,
        "parentRelations": [{"parent": "enterprises/project-1/structures/s/rooms/r", "displayName": "Couloir"}]})
}

fn answer(status: u16, body: &Value) -> host::Answer {
    host::Answer { status, headers: vec![], body: body.to_string().into_bytes() }
}

fn serve(list: &Value) -> Asked {
    testing::reset();
    testing::set_now(NOW);
    testing::access_token("ACCESS");
    testing::account(ACCOUNT, &json!({"project_id": "project-1", "client_id": "id", "client_secret": "s", "refresh_token": "R"}));
    let asked = Asked::default();
    let (log, body) = (Rc::clone(&asked), json!({ "devices": list }));
    testing::respond("GET", LIST, move |h, _| {
        assert!(h.contains(&("Authorization", "Bearer ACCESS")));
        log.borrow_mut().push(("read".into(), Value::Null));
        answer(200, &body)
    });
    for id in ["t1", "t2"] {
        let log = Rc::clone(&asked);
        testing::respond("POST", &format!("{LIST}/{id}:executeCommand"), move |_, b| {
            let v: Value = serde_json::from_slice(b).unwrap();
            log.borrow_mut().push((v["command"].as_str().unwrap().trim_start_matches("sdm.devices.commands.").into(), v["params"].clone()));
            answer(200, &json!({}))
        });
    }
    asked
}

/// What was asked since the last time.
fn taken(asked: &Asked) -> Vec<(String, Value)> {
    std::mem::take(&mut *asked.borrow_mut())
}

fn sent(name: &str, v: Value) -> (String, Value) {
    (name.into(), v)
}

fn open() -> Nest {
    testing::open(json!({}), None)
}

#[test]
fn a_thermostat_that_heats() {
    let camera = json!({"name": "enterprises/project-1/devices/c1", "type": "sdm.devices.types.CAMERA", "traits": {}});
    let asked = serve(&json!([thermostat("t1", json!({})), camera]));
    let n = open();
    let names: Vec<String> = n.describe().unwrap().devices.into_iter().map(|d| d.name).collect();
    assert_eq!(names, ["Couloir", "Couloir · Eco", "Couloir · ventilateur"], "without a name of its own: its room; no camera");
    let states = testing::check(&n, MANIFEST);
    assert_eq!(states["t1"], params(json!({"on": true, "mode": "heating", "setpoint": 20.5, "room_temp": 19.8, "humidity": 42, "demand": true})));
    assert_eq!((&states["t1/eco"]["on"], &states["t1/fan"]["on"]), (&json!(false), &json!(false)));
    assert_eq!(n.rooms().unwrap()[0].references, ["t1", "t1/eco", "t1/fan"]);
    assert_eq!(taken(&asked).len(), 1, "read once");

    let set = |v: Value| n.act("t1", CLIMATE, "set", &params(v));
    set(json!({"setpoint": 21.5})).unwrap();
    set(json!({"setpoint": 45})).unwrap();
    assert_eq!(
        taken(&asked),
        [sent("ThermostatTemperatureSetpoint.SetHeat", json!({"heatCelsius": 21.5})), sent("ThermostatTemperatureSetpoint.SetHeat", json!({"heatCelsius": 32.0}))]
    );
    assert_eq!(n.read().unwrap()[0].1["setpoint"], 32.0, "told at once, before Google does");
    set(json!({"mode": "cooling", "setpoint": 24})).unwrap();
    assert_eq!(taken(&asked), [sent("ThermostatMode.SetMode", json!({"mode": "COOL"})), sent("ThermostatTemperatureSetpoint.SetCool", json!({"coolCelsius": 24.0}))]);
    n.act("t1/fan", SWITCH, "set", &params(json!({"on": true}))).unwrap();
    n.act("t1/fan", SWITCH, "set", &params(json!({"on": false}))).unwrap();
    assert_eq!(taken(&asked), [sent("Fan.SetTimer", json!({"timerMode": "ON", "duration": "43200s"})), sent("Fan.SetTimer", json!({"timerMode": "OFF"}))]);
    assert!(set(json!({})).is_err() && set(json!({"mode": "dry"})).is_err());
    assert!(taken(&asked).is_empty());
}

#[test]
fn off_then_on_goes_back_to_the_mode_it_had() {
    let asked = serve(&json!([thermostat("t1", json!({"ThermostatMode": {"availableModes": ["HEAT", "COOL", "OFF"], "mode": "COOL"}}))]));
    let n = open();
    n.read().unwrap();
    let set = |v: Value| n.act("t1", CLIMATE, "set", &params(v));
    set(json!({"on": false})).unwrap();
    assert_eq!(n.read().unwrap()[0].1["mode"], "stop");
    assert!(set(json!({"setpoint": 20})).is_err(), "off: no setpoint to set");
    taken(&asked);
    set(json!({"on": true})).unwrap();
    set(json!({"on": true})).unwrap();
    assert_eq!(taken(&asked), [sent("ThermostatMode.SetMode", json!({"mode": "COOL"}))], "already on: nothing to send");
}

#[test]
fn eco_gives_its_own_temperatures_and_ends_with_a_setpoint() {
    let asked = serve(&json!([thermostat(
        "t1",
        json!({"ThermostatEco": {"availableModes": ["MANUAL_ECO", "OFF"], "mode": "MANUAL_ECO", "heatCelsius": 15.0, "coolCelsius": 27.0}, "ThermostatTemperatureSetpoint": {}})
    )]));
    let n = open();
    let states = testing::check(&n, MANIFEST);
    assert_eq!((&states["t1"]["setpoint"], &states["t1/eco"]["on"]), (&json!(15.0), &json!(true)));
    taken(&asked);
    n.act("t1/eco", SWITCH, "set", &params(json!({"on": true}))).unwrap();
    assert!(taken(&asked).is_empty(), "Google refuses the mode it already has");
    n.act("t1", CLIMATE, "set", &params(json!({"setpoint": 20}))).unwrap();
    assert_eq!(taken(&asked), [sent("ThermostatEco.SetMode", json!({"mode": "OFF"})), sent("ThermostatTemperatureSetpoint.SetHeat", json!({"heatCelsius": 20.0}))]);
    n.act("t1/eco", SWITCH, "set", &params(json!({"on": true}))).unwrap();
    assert_eq!(taken(&asked), [sent("ThermostatEco.SetMode", json!({"mode": "MANUAL_ECO"}))]);
}

#[test]
fn the_two_setpoints_of_the_automatic_mode() {
    let auto = json!({"ThermostatMode": {"availableModes": ["HEAT", "COOL", "HEATCOOL", "OFF"], "mode": "HEATCOOL"}, "ThermostatTemperatureSetpoint": {"heatCelsius": 19.0, "coolCelsius": 24.0}});
    let asked = serve(&json!([thermostat("t1", auto)]));
    let n = open();
    let states = testing::check(&n, MANIFEST);
    assert_eq!((&states["t1"]["setpoint"], &states["t1"]["heat_setpoint"], &states["t1"]["cool_setpoint"]), (&json!(21.5), &json!(19.0), &json!(24.0)));
    taken(&asked);
    let range = |v: Value| {
        n.act("t1", CLIMATE, "set", &params(v)).unwrap();
        let v = taken(&asked).pop().unwrap().1;
        (v["heatCelsius"].as_f64().unwrap(), v["coolCelsius"].as_f64().unwrap())
    };
    assert_eq!(range(json!({"setpoint": 22.5})), (20.0, 25.0), "both move");
    assert_eq!(range(json!({"heat_setpoint": 24.5})), (24.5, 26.2), "pushes the other");
    assert_eq!(range(json!({"heat_setpoint": 18, "cool_setpoint": 26})), (18.0, 26.0));
    let (low, high) = range(json!({"heat_setpoint": 40, "cool_setpoint": 41}));
    assert!(low < high && high <= 32.0);
}

#[test]
fn google_not_answering_or_asked_too_much() {
    let asked = serve(&json!([thermostat("t1", json!({}))]));
    let n = open();
    n.read().unwrap();
    assert_eq!(taken(&asked).len(), 1);
    testing::respond("GET", LIST, |_, _| answer(429, &json!({"error": {"message": "Rate limited."}})));
    testing::set_now(NOW + 60);
    assert_eq!(n.read().unwrap().len(), 3, "what was read is told again");
    let asked = testing::requests().len();
    testing::set_now(NOW + 90);
    n.read().unwrap();
    assert_eq!(testing::requests().len(), asked, "left alone for a minute");
    testing::set_now(NOW + 2 * STALE_S);
    assert!(matches!(n.read(), Err(Error::Unreachable(e)) if e == api::BUSY));

    testing::respond("GET", LIST, |_, _| answer(404, &json!({"error": {"message": "Enterprise project-1 not found."}})));
    testing::set_now(NOW + 3 * STALE_S);
    assert!(matches!(n.read(), Err(Error::Invalid(e)) if e.contains("project id")));
}

#[test]
fn a_thermostat_offline_has_no_state() {
    serve(&json!([thermostat("t1", json!({"Connectivity": {"status": "OFFLINE"}}))]));
    let n = open();
    assert_eq!(n.describe().unwrap().devices.len(), 3);
    assert!(n.read().unwrap().is_empty());
}

#[test]
fn the_account_is_linked_with_the_address_reached() {
    testing::reset();
    testing::set_now(NOW);
    testing::access_token("ACCESS");
    let typed = |code: Value| testing::account(ACCOUNT, &json!({"project_id": " project-1 ", "client_id": "a&b", "client_secret": "s", "code": code}));
    typed(Value::Null);
    let Err(Error::Invalid(told)) = Account::check() else { panic!("no code yet") };
    assert!(told.contains("partnerconnections/project-1/auth?") && told.contains("client_id=a%26b&") && told.contains("access_type=offline"), "{told}");

    let form = Rc::new(RefCell::new(String::new()));
    let keep = Rc::clone(&form);
    testing::respond("POST", "/oauth2/v4/token", move |_, b| {
        *keep.borrow_mut() = String::from_utf8_lossy(b).into_owned();
        answer(200, &json!({"access_token": "A", "refresh_token": "R", "expires_in": 3599}))
    });
    testing::answer_json("GET", LIST, &json!({"devices": [thermostat("t1", json!({}))]}));
    typed(json!("https://www.google.com/?code=4%2F0Abc-_1&scope=https://www.googleapis.com/auth/sdm.service"));
    Account::check().unwrap();
    assert!(form.borrow().contains("code=4%2F0Abc-_1&redirect_uri=https%3A%2F%2Fwww.google.com"), "{}", form.borrow());
    let kept = host::account(ACCOUNT).unwrap();
    assert_eq!((&kept["refresh_token"], &kept["shown"]["devices"]), (&json!("R"), &json!(["Couloir"])));
    assert!(kept["code"].is_null(), "a code serves once");

    testing::respond("POST", "/oauth2/v4/token", |_, _| answer(400, &json!({"error": "invalid_grant"})));
    typed(json!("old"));
    assert!(matches!(Account::check(), Err(Error::Invalid(e)) if e.contains("invalid_grant")));
    testing::account(ACCOUNT, &json!({"project_id": "../other", "client_id": "i", "client_secret": "s", "refresh_token": "R"}));
    assert!(Account::check().is_err());
}

/// Two installations, each with its own project: one never reaches the other's thermostats.
#[test]
fn nothing_of_another_account_is_reached() {
    let asked = serve(&json!([thermostat("t1", json!({}))]));
    let n = open();
    n.read().unwrap();
    testing::account(ACCOUNT, &json!({"project_id": "project-2", "client_id": "id2", "client_secret": "s", "refresh_token": "R2"}));
    testing::answer_json("GET", "/v1/enterprises/project-2/devices", &json!({"devices": []}));
    taken(&asked);
    assert!(n.read().unwrap().is_empty());
    assert!(n.act("t1", CLIMATE, "set", &params(json!({"setpoint": 30}))).is_err());
    assert!(taken(&asked).is_empty());
}

#[test]
fn the_diagnostic_tells_no_name() {
    serve(&json!([thermostat("t1", json!({"Info": {"customName": "Chez Jean"}}))]));
    let n = open();
    n.read().unwrap();
    let text = n.diagnostic().unwrap().to_string();
    assert!(text.contains("ThermostatMode") && !text.contains("Jean") && !text.contains("Couloir") && !text.contains("t1"));
}

//! Reading the home of the boxes other than Home Assistant (Gladys, Jeedom, Domoticz, openHAB), then taking
//! it over. Every home here is made up, in the tables of the real ones.

mod support;

use std::io::Write;

use breezone_server::import::model::{Home, Source};
use breezone_server::import::{read, ReadError};
use serde_json::{json, Value};
use sqlx::{AssertSqlSafe, ConnectOptions, Connection};

/// A secret of an integration: never in a report.
const HUE_SECRET: &str = "made-up-hue-application-key";
/// Secrets as Jeedom itself encrypted them with `made-up-jeedom-key`.
const SEALED_HUE: &str = "crypt:T5jMoqmsUsJXC+xj+oVXCpxncfRkDKzUBGeq6L5Si+K/EN1uFE46TzJt23XCE9hNavmiT8ANTBPGtk5bD1K36AvjsjPTdpZAFPkfxog/8u0=";
const SEALED_LOGIN: &str = "crypt:t07tV4/Sr6xr/ZI0XqCsw3s6cm+cADo7VQE+KIh03i8FJWXgNqHuAoDjSsPP/xNdVi8b/cGa0VfbL8/c7qMO2dvMa+G3MX2SR3LCG+TJADk=";
const SEALED_CAMERA: &str = "crypt:GOrdxGgkGaYytGB+oZYOya3+nxl4Rmg3RTwuASRvpl6wTO+f8JO8NoIeAiPb/0U8jCNKv+cLEoKUevVQh3C9ag==";

fn sql(v: &Value) -> String {
    match v {
        Value::Null => "NULL".into(),
        Value::String(s) => format!("'{}'", s.replace('\'', "''")),
        Value::Bool(b) => i32::from(*b).to_string(),
        Value::Number(n) => n.to_string(),
        v => format!("'{}'", v.to_string().replace('\'', "''")),
    }
}

/// A table: its name, its columns, its rows.
struct Table(&'static str, &'static str, Vec<Value>);

impl Table {
    fn rows(&self) -> impl Iterator<Item = String> + '_ {
        self.2.iter().map(|r| r.as_array().unwrap().iter().map(sql).collect::<Vec<_>>().join(", "))
    }
}

/// An SQLite file. Blocking.
fn database(tables: &[Table]) -> Vec<u8> {
    let mut script = String::new();
    for t in tables {
        script.extend([format!("CREATE TABLE {} ({});", t.0, t.1.split(' ').map(|c| format!("\"{c}\"")).collect::<Vec<_>>().join(", "))]);
        t.rows().for_each(|r| script.extend([format!("INSERT INTO {} VALUES ({r});", t.0)]));
    }
    let mut id = [0u8; 8];
    rand::fill(&mut id[..]);
    let path = breezone_server::scratch::dir().join(format!("made-{}.db", hex::encode(id)));
    let runtime = tokio::runtime::Builder::new_current_thread().enable_all().build().unwrap();
    runtime.block_on(async {
        let mut c = sqlx::sqlite::SqliteConnectOptions::new().filename(&path).create_if_missing(true).connect().await.unwrap();
        sqlx::raw_sql(AssertSqlSafe(script)).execute(&mut c).await.unwrap();
        c.close().await.unwrap();
    });
    let data = std::fs::read(&path).unwrap();
    std::fs::remove_file(&path).unwrap();
    data
}

fn take(source: Source, file: &[u8]) -> Result<Home, ReadError> {
    read(source, file, None, &breezone_server::scratch::dir().join("import-aside"))
}

// ---- Gladys ------------------------------------------------------------------------------------

fn gladys(hue: &str) -> Vec<u8> {
    let feature = |device: &str, selector: &str, category: &str, kind: &str| {
        let max = if kind == "brightness" { 254 } else { 100 };
        json!([device, selector, selector, format!("x:{selector}"), category, kind, category == "opening-sensor", null, 0, max])
    };
    let scene = |name: &str, active: bool, triggers: Value, actions: Value| json!([name, name.to_lowercase(), active, triggers, actions]);
    let set = |feature: &str, value: Value| json!({"type": "device.set-value", "device_feature": feature, "value": value});
    let at_ten = json!([{"type": "time.changed", "scheduler_type": "every-week", "days_of_the_week": ["friday", "monday"], "time": "22:00"}]);
    let night = json!({"type": "condition.check-time", "after": "22:00", "before": "06:00"});
    let dark = json!({"type": "condition.only-continue-if", "conditions": [{"device_feature": "lamp-on", "operator": "=", "value": 0}]});
    let door = |value: i32| json!([{"type": "device.new-state", "device_feature": "door", "operator": "=", "value": value, "for_duration": 120000}]);
    let otherwise = json!([[{"type": "message.send", "text": "Porte"}], [{"type": "delay", "value": 30, "unit": "seconds"}], [set("blind-position", json!(30))]]);
    let last_value = json!({"variable": "0.0.last_value", "operator": "!=", "value": 0});
    database(&[
        Table("t_house", "id name selector", vec![json!(["h1", "Maison d'essai", "maison"])]),
        Table("t_room", "id house_id name", vec![json!(["r1", "h1", "Salon"]), json!(["r2", "h1", "Chambre"])]),
        Table(
            "t_service",
            "id name",
            vec![json!(["s1", "philips-hue"]), json!(["s2", "mqtt"]), json!(["s3", "tasmota"]), json!(["s4", "zigbee2mqtt"]), json!(["s5", "made-up"]), json!(["s6", "unused"])],
        ),
        Table(
            "t_device",
            "id service_id room_id name selector model external_id",
            vec![
                json!(["bridge", "s1", null, "Pont Hue", "pont", "BSB002", "philips-hue-bridge:001788000001"]),
                json!(["lamp", "s1", "r1", "Lampe du salon", "lampe", "LCT015", "philips-hue-light:001788000001:1"]),
                json!(["bed", "s1", "r2", "Lampe de la chambre", "chevet", null, "philips-hue-light:001788000001:2"]),
                json!(["porte", "s2", null, "Porte", "porte", null, "mqtt:porte"]),
                json!(["prise", "s3", "r2", "Prise", "prise", null, "tasmota:192.0.2.21"]),
                json!(["volet", "s4", "r1", "Volet", "volet", null, "zigbee2mqtt:volet"]),
                json!(["odd", "s5", null, "Chose", "chose", "M1", "made-up:1"]),
            ],
        ),
        Table(
            "t_device_feature",
            "device_id name selector external_id category type read_only unit min max",
            vec![
                feature("lamp", "lamp-on", "light", "binary"),
                feature("lamp", "lamp-level", "light", "brightness"),
                feature("lamp", "lamp-color", "light", "color"),
                feature("bed", "bed-on", "light", "binary"),
                feature("porte", "door", "opening-sensor", "binary"),
                feature("prise", "plug", "switch", "binary"),
                feature("volet", "blind", "shutter", "state"),
                feature("volet", "blind-position", "shutter", "position"),
                feature("odd", "odd-on", "switch", "binary"),
            ],
        ),
        Table(
            "t_device_param",
            "device_id name value",
            vec![
                json!(["bridge", "BRIDGE_IP_ADDRESS", hue]),
                json!(["bridge", "BRIDGE_USERNAME", HUE_SECRET]),
                json!(["prise", "protocol", "http"]),
                json!(["prise", "password", "made-up-tasmota"]),
            ],
        ),
        Table(
            "t_variable",
            "name value service_id user_id",
            vec![
                json!(["GLADYS_VERSION", "v5.3.8", null, null]),
                json!(["MQTT_URL", "mqtt://192.0.2.9:1884", "s2", null]),
                json!(["MQTT_USERNAME", "maison", "s2", null]),
                json!(["MQTT_PASSWORD", "made-up-password", "s2", null]),
            ],
        ),
        Table(
            "t_scene",
            "name selector active triggers actions",
            vec![
                scene(
                    "Soir",
                    true,
                    Value::Null,
                    json!([[set("lamp-level", json!(101.6)), {"type": "light.turn-off", "devices": ["chevet"]}], [{"type": "delay", "value": 2, "unit": "minutes"}], [set("blind", json!(-1))]]),
                ),
                scene("Nuit", true, json!([]), json!([[night], [{"type": "light.turn-off", "devices": ["lampe"]}]])),
                scene("Coucher", true, at_ten, json!([[night, dark], [{"type": "scene.start", "scene": "soir"}]])),
                scene(
                    "Porte ouverte",
                    false,
                    door(0),
                    json!([[{"type": "condition.if-then-else", "if": [dark], "then": [[set("lamp-color", json!(0xff0000))]], "else": otherwise}]]),
                ),
                scene(
                    "Porte fermée",
                    true,
                    door(1),
                    json!([[{"type": "device.get-value", "device_feature": "door"}], [{"type": "condition.only-continue-if", "conditions": [last_value]}], [set("plug", json!(1))]]),
                ),
                scene("Tard", true, door(0), json!([[set("plug", json!(1))], [dark], [set("plug", json!(0))]])),
                scene("Calculée", true, door(0), json!([[{"type": "device.set-value", "device_feature": "lamp-level", "evaluate_value": "{{0.0.last_value}} * 2"}]])),
                scene(
                    "Attentes",
                    true,
                    json!([]),
                    json!([[{"type": "delay", "value": 5, "unit": "minutes"}, {"type": "delay", "value": 10, "unit": "minutes"}], [{"type": "light.turn-off", "devices": ["lampe"]}]]),
                ),
                scene("Ailleurs", true, door(0), json!([[set("odd-on", json!(1))]])),
                scene("Partie", true, json!([{"type": "house.empty", "house": "maison"}]), json!([[{"type": "light.turn-off", "devices": ["lampe", "chevet"]}]])),
            ],
        ),
    ])
}

// ---- Jeedom ------------------------------------------------------------------------------------

type Line = (&'static str, String, Value);

/// Scenarios as Jeedom keeps them: blocks, their parts, the lines of each part.
#[derive(Default)]
struct Scenarios {
    scenarios: Vec<Value>,
    blocks: Vec<Value>,
    parts: Vec<Value>,
    lines: Vec<Value>,
}

impl Scenarios {
    fn block(&mut self, kind: &str, parts: Vec<(&str, Vec<Line>)>) -> i64 {
        let id = self.blocks.len() as i64 + 1;
        self.blocks.push(json!([id, kind, {"enable": "1"}]));
        for (n, (kind, lines)) in parts.into_iter().enumerate() {
            let part = self.parts.len() + 1;
            self.parts.push(json!([part, n, id, kind, "action", {"enable": "1"}]));
            for (n, (kind, expression, options)) in lines.into_iter().enumerate() {
                self.lines.push(json!([self.lines.len() + 1, n, part, kind, expression, options]));
            }
        }
        id
    }

    /// A scenario of a single block.
    fn add(&mut self, name: &str, (active, mode): (bool, &str), triggers: Value, schedule: Value, block: i64) {
        self.scenarios.push(json!([self.scenarios.len() + 1, name, active, mode, schedule, [block], triggers]));
    }
}

fn jeedom(hue: &str) -> Vec<u8> {
    let act = |expression: &str, options: Value| -> Line { ("action", expression.into(), options) };
    let when = |expression: &str| -> (&str, Vec<Line>) { ("if", vec![("condition", expression.into(), json!({}))]) };
    let none = json!({});
    let mut s = Scenarios::default();
    let soir = vec![
        act("#2#", json!({"enable": "1"})),
        act("#4#", json!({"slider": "40"})),
        act("#6#", json!({"enable": "0"})),
        act("log", json!({"message": "x"})),
        act("sleep", json!({"duration": "120"})),
        act("#9#", none.clone()),
    ];
    let b = s.block("action", vec![("action", soir)]);
    s.add("Soir", (true, "provoke"), json!([""]), json!([]), b);
    let b = s.block("action", vec![("action", vec![act("scenario", json!({"action": "start", "scenario_id": "1"}))])]);
    s.add("Coucher", (true, "schedule"), json!([]), json!(["0 22 * * 1-5"]), b);
    let otherwise = vec![act("message", json!({"title": "Porte", "message": "ouverte"})), act("#10#", json!({"slider": "30"}))];
    let b = s.block("if", vec![when("#1# == 0 ET (#time# >= 2200 OU #time# < 600)"), ("then", vec![act("#5#", json!({"color": "#ff0000"}))]), ("else", otherwise)]);
    s.add("Porte ouverte", (false, "provoke"), json!(["#11# == 0"]), json!([]), b);
    let b = s.block("code", vec![("code", vec![("code", "$scenario->setLog(1);".into(), none.clone())])]);
    s.add("Code", (true, "provoke"), json!(["#11#"]), json!([]), b);
    let b = s.block("if", vec![when("average(#1#, 1 hour) > 3"), ("then", vec![act("#6#", none.clone())])]);
    s.add("Calculée", (true, "provoke"), json!(["#11#"]), json!([]), b);
    let b = s.block("action", vec![("action", vec![act("#6#", none.clone())])]);
    s.add("Répétée", (true, "all"), json!(["#11#"]), json!("*/5 * * * *"), b);
    let inner = s.block("if", vec![when("#1#"), ("then", vec![act("#6#", none.clone())])]);
    let b = s.block("if", vec![when("#1#"), ("then", vec![("element", inner.to_string(), none.clone())])]);
    s.add("Imbriquée", (true, "provoke"), json!(["#11#"]), json!([]), b);
    let brief = act("sleep", json!({"duration": "30"}));
    let b = s.block("action", vec![("action", vec![act("#2#", none.clone()), brief.clone(), act("#6#", none.clone()), act("#4#", json!({"slider": "0"}))])]);
    s.add("Portail", (true, "provoke"), json!([]), json!([]), b);
    let b = s.block("action", vec![("action", vec![act("#2#", none.clone()), brief, act("#6#", none.clone())])]);
    s.add("Deux lampes", (true, "provoke"), json!([]), json!([]), b);
    let b = s.block("action", vec![("action", vec![act("#6#", none.clone())])]);
    s.add("Souvent", (true, "schedule"), json!([]), json!(["0 8,12,16,20 * * *"]), b);
    let b = s.block("action", vec![("action", vec![act("#6#", none.clone()), act("sleep", json!({"duration": "90000"})), act("#9#", none.clone())])]);
    s.add("Longue", (true, "schedule"), json!([]), json!(["0 8 * * *"]), b);
    let b = s.block("action", vec![("action", vec![act("#21#", none)])]);
    s.add("Virtuelle", (true, "provoke"), json!(["#11#"]), json!([]), b);

    let cmd = |id: i64, eq: i64, name: &str, kind: &str, sub: &str, generic: Option<&str>| json!([id, eq, "x", name, name, {}, kind, sub, "", null, generic]);
    let eq = |id: i64, name: &str, logical: &str, room: Option<i64>, plugin: &str, conf: Value| json!([id, name, logical, room, plugin, conf, 1, id != 8]);
    let camera = json!({"ip": "192.0.2.30", "username": "cam", "password": SEALED_CAMERA, "cameraStreamAccessUrl": "rtsp://#username#:#password#@#ip#/live"});
    let tables = [
        Table("history", "cmd_id datetime value", vec![json!([1, "2026-12-01", "); INSERT INTO `object` VALUES (9,'Faux',NULL);"])]),
        Table("object", "id name father_id", vec![json!([1, "Maison d'essai", null]), json!([2, "Étage", 1]), json!([3, "Salon", 1]), json!([4, "Chambre", 2])]),
        Table(
            "eqLogic",
            "id name logicalId object_id eqType_name configuration isVisible isEnable",
            vec![
                eq(1, "Lampe du salon", "1", Some(3), "philipsHue", json!({"bridge": 1})),
                eq(2, "Lampe de la chambre", "2", Some(4), "philipsHue", json!({"bridge": 1})),
                eq(3, "Volet", "0x00158d00000000b1", Some(3), "z2m", json!({})),
                eq(4, "Porte", "porte", None, "mqtt2", json!({})),
                eq(5, "Caméra", "", Some(3), "camera", camera),
                eq(6, "Mode", "", None, "virtual", json!({})),
                eq(7, "Chose", "", None, "madeup", json!({"model": "M1"})),
                eq(8, "Éteinte", "", None, "madeup", json!({})),
            ],
        ),
        Table(
            "cmd",
            "id eqLogic_id eqType logicalId name configuration type subType unite value generic_type",
            vec![
                cmd(1, 1, "Etat", "info", "binary", Some("LIGHT_STATE_BOOL")),
                cmd(2, 1, "On", "action", "other", Some("LIGHT_ON")),
                cmd(4, 1, "Luminosité", "action", "slider", Some("LIGHT_SLIDER")),
                cmd(5, 1, "Couleur", "action", "color", Some("LIGHT_SET_COLOR")),
                cmd(6, 2, "Off", "action", "other", Some("LIGHT_OFF")),
                cmd(9, 3, "Descendre", "action", "other", Some("FLAP_DOWN")),
                cmd(10, 3, "Régler", "action", "slider", Some("FLAP_SLIDER")),
                cmd(11, 4, "Ouverture", "info", "binary", Some("OPENING")),
                cmd(21, 6, "On", "action", "other", None),
                cmd(22, 7, "On", "action", "other", None),
            ],
        ),
        Table(
            "config",
            "plugin key value",
            vec![
                json!(["core", "name", "Maison d'essai"]),
                json!(["philipsHue", "bridge_ip1", hue]),
                json!(["philipsHue", "bridge_username1", SEALED_HUE]),
                json!(["mqtt2", "mode", "remote"]),
                json!(["mqtt2", "remote::ip", "192.0.2.9"]),
                json!(["mqtt2", "remote::port", "1884"]),
                json!(["mqtt2", "mqtt::password", SEALED_LOGIN]),
            ],
        ),
        Table("scenario", "id name isActive mode schedule scenarioElement trigger", s.scenarios),
        Table("scenarioElement", "id type options", s.blocks),
        Table("scenarioSubElement", "id order scenarioElement_id type subtype options", s.parts),
        Table("scenarioExpression", "id order scenarioSubElement_id type expression options", s.lines),
    ];
    let mut dump = String::from("-- MariaDB dump\n");
    for t in &tables {
        let columns: String = t.1.split(' ').map(|c| format!("  `{c}` text DEFAULT NULL,\n")).collect();
        dump.extend([format!("CREATE TABLE `{}` (\n{columns}  PRIMARY KEY (`id`)\n) ENGINE=InnoDB;\n", t.0)]);
        // A dump writes a backslash twice.
        let rows: Vec<String> = t.rows().map(|r| format!("({})", r.replace('\\', "\\\\"))).collect();
        dump.extend([format!("INSERT INTO `{}` VALUES\n{};\n", t.0, rows.join(",\n"))]);
    }
    archive(&[("./DB_backup.sql", dump.as_bytes()), ("./core/config/version", b"4.5.2\n"), ("./data/jeedom_encryption.key", b"made-up-jeedom-key"), ("./index.php", b"<?php")])
}

fn archive(files: &[(&str, &[u8])]) -> Vec<u8> {
    let mut tar = tar::Builder::new(vec![]);
    for (name, data) in files {
        let mut h = tar::Header::new_gnu();
        h.set_size(data.len() as u64);
        h.set_mode(0o600);
        h.set_mtime(1_798_000_000);
        tar.append_data(&mut h, name, *data).unwrap();
    }
    let mut gz = flate2::write::GzEncoder::new(vec![], flate2::Compression::fast());
    gz.write_all(&tar.into_inner().unwrap()).unwrap();
    gz.finish().unwrap()
}

// ---- Domoticz ----------------------------------------------------------------------------------

fn b64(s: &str) -> String {
    use base64::Engine;
    base64::engine::general_purpose::STANDARD.encode(s)
}

fn domoticz(hue: &str, version: i64) -> Vec<u8> {
    let (address, port) = hue.split_once(':').unwrap_or((hue, "80"));
    let device =
        |id: i64, hardware: i64, unique: &str, name: &str, kind: i64, switch: i64, options: &str| json!([id, hardware, unique, 1, name, id != 8, kind, 73, switch, options]);
    let timer = |device: i64, (time, kind): (&str, i64), (cmd, level): (i64, i64), days: i64, (random, plan): (i64, i64)| {
        json!([1, device, time, kind, cmd, level, "", random, plan, days])
    };
    let step = |scene: i64, device: i64, (cmd, level): (i64, i64), (on, off): (i64, i64), order: i64| json!([scene, device, cmd, level, "", on, off, order]);
    let levels = format!("SelectorStyle:0;LevelNames:{};LevelOffHidden:false", b64("Arrêt|Lecture|Film"));
    database(&[
        Table(
            "Preferences",
            "Key nValue sValue",
            vec![json!(["Title", 0, "Maison d'essai"]), json!(["Domoticz_Version", 0, "2026.4"]), json!(["DB_Version", version, ""]), json!(["ActiveTimerPlan", 0, ""])],
        ),
        Table(
            "Hardware",
            "ID Name Enabled Type Address Port Username Password Extra",
            vec![
                json!([1, "Pont Hue", 1, 38, address, port, HUE_SECRET, "", ""]),
                json!([2, "MQTT", 1, 125, "192.0.2.9", 1884, "maison", "made-up-password", ""]),
                json!([3, "MQTT aussi", 1, 43, "192.0.2.9", 1884, "maison", "made-up-password", ""]),
                json!([4, "Virtuel", 1, 15, "", 0, "", "", ""]),
                json!([5, "Greffon", 1, 94, "", 0, "", "", "MadeUp"]),
                json!([6, "Coupé", 0, 94, "", 0, "", "", "Off"]),
            ],
        ),
        Table(
            "DeviceStatus",
            "ID HardwareID DeviceID Unit Name Used Type SubType SwitchType Options",
            vec![
                device(1, 1, "00000001", "Lampe du salon", 244, 7, ""),
                device(2, 1, "00000002", "Lampe de la chambre", 244, 7, ""),
                device(3, 2, "0x00158d00000000b1_cover_zigbee2mqtt", "Volet", 244, 13, ""),
                device(4, 2, "0x00158d00000000b1_battery_zigbee2mqtt", "Volet pile", 243, 0, ""),
                device(5, 2, "ambiance", "Ambiance", 244, 18, &levels),
                device(6, 4, "0014055", "Consigne", 242, 0, ""),
                device(7, 5, "x1", "Chose", 244, 0, ""),
                device(8, 2, "heard", "Entendu", 244, 0, ""),
            ],
        ),
        Table("Plans", "ID Name", vec![json!([1, "$Hidden Devices"]), json!([2, "Salon"]), json!([3, "Chambre"])]),
        Table("DeviceToPlansMap", "DeviceRowID DevSceneType PlanID", vec![json!([1, 0, 1]), json!([1, 0, 2]), json!([2, 0, 3]), json!([3, 0, 2]), json!([1, 1, 3])]),
        Table("Scenes", "ID Name SceneType", vec![json!([1, "Soir", 0]), json!([2, "Lampes", 1])]),
        Table(
            "SceneDevices",
            "SceneRowID DeviceRowID Cmd Level Color OnDelay OffDelay Order",
            vec![step(1, 2, (0, 0), (0, 0), 2), step(1, 1, (1, 40), (0, 120), 1), step(1, 3, (1, 30), (60, 0), 3), step(2, 1, (1, 100), (0, 0), 1), step(2, 2, (1, 50), (0, 0), 2)],
        ),
        Table(
            "Timers",
            "Active DeviceRowID Time Type Cmd Level Color UseRandomness TimerPlan Days",
            vec![
                timer(1, ("22:00", 2), (0, 40), 0x1f, (0, 0)),
                timer(1, ("00:15", 4), (0, 40), 0x80, (0, 0)),
                timer(1, ("23:30", 2), (1, 100), 0x200, (0, 1)),
                timer(1, ("12:00", 2), (0, 40), 0x80, (1, 0)),
                timer(3, ("07:30", 2), (1, 100), 0x100, (0, 0)),
                timer(5, ("20:00", 2), (0, 20), 0x80, (0, 0)),
                timer(5, ("20:00", 9), (0, 10), 0x80, (0, 0)),
                timer(2, ("06:00", 2), (0, 60), 0x80, (0, 0)),
                timer(2, ("10:00", 2), (0, 60), 0x80, (0, 0)),
                timer(2, ("14:00", 2), (0, 60), 0x80, (0, 0)),
                timer(2, ("18:00", 2), (0, 60), 0x80, (0, 0)),
                timer(2, ("22:00", 2), (0, 60), 0x80, (0, 1)),
                timer(2, ("04:00", 4), (0, 60), 0x80, (0, 0)),
            ],
        ),
        Table("SetpointTimers", "Active DeviceRowID Time Type Temperature TimerPlan Days", vec![json!([1, 6, "06:30", 2, 20.5, 0, 128])]),
        Table(
            "SceneTimers",
            "Active SceneRowID Time Type Cmd TimerPlan Days",
            vec![json!([1, 1, "22:00", 2, 0, 0, 31]), json!([1, 2, "00:30", 3, 1, 0, 128]), json!([1, 1, "23:00", 2, 0, 0, 96]), json!([1, 1, "23:30", 2, 0, 1, 128])],
        ),
        Table("EventMaster", "Name Interpreter Status", vec![json!(["Nuit", "dzVents", 1]), json!(["Vieux", "Blockly", 0])]),
        Table(
            "Cameras",
            "ID Name Enabled Address Port Protocol Username Password ImageURL",
            vec![json!([1, "Caméra", 1, "192.0.2.30", 80, 0, b64("cam"), b64("made-up-camera"), "snap.jpg?p=#PASSWORD"])],
        ),
    ])
}

// ---- What is read ------------------------------------------------------------------------------

/// The rooms, with their floor.
/// A zip of files, not compressed.
fn zip(files: &[(&str, String)]) -> Vec<u8> {
    let mut out = vec![];
    for (name, text) in files {
        let size = (text.len() as u32).to_le_bytes();
        out.extend([&b"PK\x03\x04\x14\0"[..], &[0; 12], &size, &size, &(name.len() as u16).to_le_bytes(), &[0; 2], name.as_bytes(), text.as_bytes()].concat());
    }
    out.extend(b"PK\x01\x02");
    out
}

/// A home of openHAB, set up in its pages but for the garden. `old`: as the versions before 5 kept it.
fn openhab(hue: &str, old: bool) -> Vec<u8> {
    let keep = |all: Vec<(&str, Value)>| {
        json!(all.into_iter().map(|(k, v)| (k.to_string(), json!({"class": "made.up.Class", "value": v}))).collect::<serde_json::Map<_, _>>()).to_string()
    };
    let uid = |id: &str| if old { json!({"segments": id.split(':').collect::<Vec<_>>()}) } else { json!(id) };
    let config = |c: Value| if old { json!({ "properties": c }) } else { c };
    let channel = |thing: &str, id: &str, kind: &str, tags: &[&str], c: Value| json!({"uid": uid(&format!("{thing}:{id}")), "channelTypeUID": uid(kind), "defaultTags": tags, "configuration": config(c)});
    let thing = |id: &str, bridge: Option<&str>, label: &str, c: Value, channels: Vec<Value>| {
        let kind = id.split(':').take(2).collect::<Vec<_>>().join(":");
        let mut t = json!({"label": label, "configuration": config(c), "properties": {}, "channels": channels});
        t["thingTypeUID"] = uid(&kind);
        t["bridgeUID"] = bridge.map_or(Value::Null, uid);
        (id.to_string(), t)
    };
    let topics = |state: &str| json!({"stateTopic": state, "commandTopic": format!("{state}/set")});
    let (lamp, bed, blind, door) = ("hue:device:pont:salon", "hue:device:pont:chambre", "mqtt:topic:maison:volet", "mqtt:topic:maison:porte");
    let things = vec![
        thing("hue:bridge-api2:pont", None, "Pont Hue", json!({"ipAddress": hue, "applicationKey": HUE_SECRET}), vec![]),
        thing(
            lamp,
            Some("hue:bridge-api2:pont"),
            "hue 1",
            json!({"resourceId": "00000000-0000-4000-8000-000000000001"}),
            vec![channel(lamp, "color", "hue:color", &["Control", "Light"], json!({}))],
        ),
        thing(bed, Some("hue:bridge-api2:pont"), "Lampe de la chambre", json!({}), vec![channel(bed, "brightness", "system:brightness", &[], json!({}))]),
        thing("mqtt:broker:maison", None, "Broker", json!({"host": "192.0.2.20", "port": 1883, "username": "box", "password": "made-up-password", "secure": false}), vec![]),
        thing(blind, Some("mqtt:broker:maison"), "Volet", json!({}), vec![channel(blind, "position", "mqtt:rollershutter", &[], topics("zigbee2mqtt/Volet"))]),
        thing(
            door,
            Some("mqtt:broker:maison"),
            "Porte",
            json!({}),
            vec![
                channel(door, "contact", "mqtt:contact", &[], topics("maison/porte")),
                channel(door, "temp", "mqtt:number", &[], json!({"stateTopic": "maison/temp", "unit": "°C"})),
            ],
        ),
        thing(
            "ipcamera:generic:entree",
            None,
            "Caméra",
            json!({"ipAddress": "192.0.2.30", "username": "box", "password": "made-up-password", "snapshotUrl": "http://192.0.2.30/snap.jpg?p=made-up-camera"}),
            vec![],
        ),
        thing("telegram:telegramBot:un", None, "Robot", json!({"botToken": "made-up-token"}), vec![channel("telegram:telegramBot:un", "last", "telegram:text", &[], json!({}))]),
        thing(
            "telegram:telegramBot:deux",
            None,
            "Autre robot",
            json!({"botToken": "made-up-other"}),
            vec![channel("telegram:telegramBot:deux", "last", "telegram:text", &[], json!({}))],
        ),
        thing("madeup:thing:chose", None, "Chose", json!({"host": "192.0.2.40"}), vec![]),
        thing("astro:sun:local", None, "Soleil", json!({}), vec![channel("astro:sun:local", "set#event", "astro:rangeEvent", &[], json!({"offset": -30}))]),
    ];
    let item = |name: &'static str, kind: &str, label: &str, groups: &[&str], tags: &[&str]| (name, json!({"itemType": kind, "label": label, "groupNames": groups, "tags": tags}));
    let items = vec![
        item("gRdc", "Group", "Rez-de-chaussée", &[], &["GroundFloor"]),
        item("gSalon", "Group", "Salon", &["gRdc"], &["LivingRoom"]),
        item("gChambre", "Group", "Chambre", &["gRdc"], &["Bedroom"]),
        item("gLampe", "Group", "Lampe du salon", &["gSalon"], &["Lightbulb"]),
        item("gLampes", "Group", "Lampes", &[], &[]),
        item("Lampe_Couleur", "Color", "Couleur", &["gLampe", "gLampes"], &["Control", "Light"]),
        item("Chambre_Lampe", "Dimmer", "Lampe", &["gChambre", "gLampes"], &[]),
        item("Volet_Position", "Rollershutter", "Volet", &["gChambre"], &[]),
        item("Porte_Contact", "Contact", "Porte", &["gSalon"], &["OpenState"]),
        item("Porte_Temp", "Number:Temperature", "Température", &["gSalon"], &["Measurement", "Temperature"]),
        item("Robot_Texte", "String", "Dernier message", &["gRdc"], &[]),
        item("Autre_Texte", "String", "Dernier message", &[], &[]),
        item("Mode_Nuit", "Switch", "Mode nuit", &["gLampes"], &[]),
    ];
    let link = |item: &str, channel: &str| (format!("{item} -> {channel}"), json!({"itemName": item, "channelUID": if old { uid(channel) } else { json!({ "uid": channel }) }}));
    let links = [
        ("Lampe_Couleur", format!("{lamp}:color")),
        ("Chambre_Lampe", format!("{bed}:brightness")),
        ("Volet_Position", format!("{blind}:position")),
        ("Porte_Contact", format!("{door}:contact")),
        ("Porte_Temp", format!("{door}:temp")),
        ("Robot_Texte", "telegram:telegramBot:un:last".into()),
        ("Autre_Texte", "telegram:telegramBot:deux:last".into()),
    ];
    let links: Vec<_> = links.iter().map(|(i, c)| link(i, c)).collect();
    let module = |(kind, c): &(&str, Value)| json!({"id": "1", "type": kind, "configuration": config(c.clone())});
    let rule = |id: &'static str, name: &str, when: &[(&str, Value)], tests: &[(&str, Value)], then: &[(&str, Value)]| {
        let all = |l: &[(&str, Value)]| l.iter().map(module).collect::<Vec<_>>();
        (id, json!({"uid": id, "name": name, "tags": [], "triggers": all(when), "conditions": all(tests), "actions": all(then)}))
    };
    let set = |item: &str, command: &str| ("core.ItemCommandAction", json!({"itemName": item, "command": command}));
    let hour = |time: &str| ("timer.TimeOfDayTrigger", json!({ "time": time }));
    let is = |item: &str, op: &str, state: &str| ("core.ItemStateCondition", json!({"itemName": item, "operator": op, "state": state}));
    let changed = |item: &str, state: Value| ("core.ItemStateChangeTrigger", json!({"itemName": item, "state": state}));
    let rules = vec![
        rule("soir", "Soir", &[], &[], &[set("Lampe_Couleur", "0,100,40"), set("Volet_Position", "70"), set("Mode_Nuit", "ON")]),
        rule("eteindre", "Tout éteindre", &[], &[], &[set("gLampes", "OFF")]),
        rule(
            "reveil",
            "Réveil",
            &[("timer.GenericCronTrigger", json!({"cronExpression": "0 30 7 ? * MON-FRI *"}))],
            &[],
            &[set("Chambre_Lampe", "50"), set("Volet_Position", "UP")],
        ),
        rule(
            "coucher",
            "Coucher",
            &[("core.ChannelEventTrigger", json!({"channelUID": "astro:sun:local:set#event", "event": "START"}))],
            &[("timer.DayOfWeekCondition", json!({"days": ["SAT", "SUN"]}))],
            &[("core.RunRuleAction", json!({"ruleUIDs": ["eteindre"]}))],
        ),
        rule(
            "porte",
            "Porte ouverte",
            &[changed("Porte_Contact", json!("OPEN"))],
            &[("core.TimeOfDayCondition", json!({"startTime": "22:00", "endTime": "06:00"})), is("Lampe_Couleur", "=", "OFF")],
            &[set("Lampe_Couleur", "ON")],
        ),
        rule("chaud", "Trop chaud", &[changed("Porte_Temp", Value::Null)], &[is("Porte_Temp", ">", "26 °C")], &[set("Volet_Position", "DOWN")]),
        rule("ferme", "Volet fermé", &[hour("23:00")], &[is("Volet_Position", ">=", "80")], &[set("Lampe_Couleur", "OFF")]),
        rule("change", "Au changement", &[changed("Porte_Temp", Value::Null)], &[], &[set("Lampe_Couleur", "OFF")]),
        rule("groupe", "Un groupe", &[("core.GroupStateChangeTrigger", json!({"groupName": "gLampes", "state": "ON"}))], &[], &[set("Volet_Position", "UP")]),
        rule("code", "Script", &[hour("08:00")], &[], &[("script.ScriptAction", json!({"type": "application/javascript", "script": "made-up-password"}))]),
        rule("enchaine", "Enchaîne", &[hour("08:00")], &[], &[("core.RunRuleAction", json!({"ruleUIDs": ["reveil"]}))]),
        rule("nuit", "Mode nuit", &[hour("22:00")], &[], &[set("Mode_Nuit", "ON")]),
    ];
    let things = keep(things.iter().map(|(k, v)| (k.as_str(), v.clone())).collect());
    let links = keep(links.iter().map(|(k, v)| (k.as_str(), v.clone())).collect());
    zip(&[
        ("backup.properties", "version=5.3.0\ntimestamp=26_12_31-10_34_06\n".into()),
        ("conf/items/readme.txt", "Your items".into()),
        ("conf/items/jardin.items", "Switch Arrosage".into()),
        ("conf/automation/js/node_modules/openhab/index.js", "library".into()),
        ("userdata/jsondb/backup/1--org.openhab.core.thing.Thing.json", "an older one".into()),
        ("userdata/jsondb/org.openhab.core.thing.Thing.json", things),
        ("userdata/jsondb/org.openhab.core.items.Item.json", keep(items)),
        ("userdata/jsondb/org.openhab.core.thing.link.ItemChannelLink.json", links),
        ("userdata/jsondb/automation_rules.json", keep(rules)),
        ("userdata/jsondb/automation_rules_disabled.json", keep(vec![("chaud", json!(true))])),
    ])
}

fn rooms(h: &Home) -> Vec<(&str, Option<&str>)> {
    h.rooms.iter().map(|r| (r.name.as_str(), r.floor.as_ref().and_then(|f| h.floors.iter().find(|x| x.id == *f)).map(|f| f.name.as_str()))).collect()
}

/// The room of a device and the kind of its integration.
fn device<'a>(h: &'a Home, name: &str) -> (Option<&'a str>, Option<&'a str>) {
    let d = h.devices.iter().find(|d| d.name == name).unwrap_or_else(|| panic!("{name}"));
    let room = d.room.as_ref().and_then(|r| h.rooms.iter().find(|x| x.id == *r)).map(|r| r.name.as_str());
    (room, d.integration.as_ref().and_then(|i| h.integrations.iter().find(|x| x.id == *i)).map(|i| i.kind.as_str()))
}

fn settings(h: &Home, kind: &str) -> Value {
    let i = h.integrations.iter().find(|i| i.kind == kind).unwrap_or_else(|| panic!("{kind}: {:?}", h.integrations));
    serde_json::from_str::<Value>(i.settings.expose()).unwrap()["data"].clone()
}

/// Steps, shortly: what is driven, how, with what.
fn steps(v: &Value) -> Vec<Value> {
    let one = |d: &Value| match &d["drive"] {
        Value::Null => d.clone(),
        drive => json!([drive["thing"]["name"], drive["ways"][0]["trait"], drive["ways"][0]["params"]]),
    };
    v.as_array().unwrap().iter().map(one).collect()
}

/// What a scene does, and what it leaves.
fn scene(h: &Home, name: &str) -> (Vec<Value>, Vec<String>) {
    let s = h.scenes.iter().find(|s| s.name == name).unwrap_or_else(|| panic!("{name}: {:?}", h.scenes));
    (steps(&json!(s.steps)), s.left.iter().map(|n| n.reason.fr.clone()).collect())
}

/// The rule of an automation, or why there is none.
fn rule(h: &Home, name: &str) -> Result<Value, String> {
    let a = h.automations.iter().find(|a| a.name == name).unwrap_or_else(|| panic!("{name}: {:?}", h.automations));
    a.rule.as_ref().map(|r| json!(r)).map_err(|e| e.fr.clone())
}

fn why(h: &Home, name: &str) -> String {
    rule(h, name).expect_err(name)
}

fn enabled(h: &Home, name: &str) -> bool {
    h.automations.iter().find(|a| a.name == name).unwrap().enabled
}

const LAMP: &str = "Lampe du salon";

fn lamp(params: Value) -> Value {
    json!([LAMP, "light", params])
}

fn blind(position: i64) -> Value {
    json!(["Volet", "cover.position", {"position": position}])
}

fn wait(seconds: i64) -> Value {
    json!({"fixed": {"kind": "wait", "seconds": seconds}})
}

fn tell(message: &str) -> Value {
    json!({"fixed": {"kind": "notify", "message": message}})
}

fn at(time: &str, days: &[u32]) -> Value {
    json!({"fixed": {"kind": "time", "time": time, "days": days}})
}

fn hours(from: &str, to: &str) -> Value {
    json!({"fixed": {"kind": "hours", "from": from, "to": to}})
}

/// The value first expected of a trigger or a condition.
fn expected(v: &Value) -> &Value {
    &v["holds"]["signs"][0]["is"]["value"]
}

#[test]
fn a_gladys_is_read() {
    let h = take(Source::Gladys, &gladys("192.0.2.10")).unwrap();
    assert_eq!((h.name.as_deref(), h.version.as_deref()), (Some("Maison d'essai"), Some("5.3.8")));
    assert_eq!(rooms(&h), [("Salon", None), ("Chambre", None)]);
    assert_eq!(h.devices.len(), 6, "the bridge is not one: {:?}", h.devices);
    assert_eq!((device(&h, LAMP), device(&h, "Prise")), ((Some("Salon"), Some("hue")), (Some("Chambre"), Some("tasmota"))));
    assert_eq!((device(&h, "Volet"), device(&h, "Chose")), ((Some("Salon"), None), (None, Some("made-up"))));
    assert_eq!(h.integrations.len(), 4, "not those of which nothing is used: {:?}", h.integrations);
    assert_eq!(settings(&h, "hue"), json!({"host": "192.0.2.10", "api_key": HUE_SECRET}));
    assert_eq!(settings(&h, "mqtt"), json!({"broker": "192.0.2.9", "port": 1884, "username": "maison", "password": "made-up-password"}));
    assert_eq!((&settings(&h, "tasmota")["host"], &settings(&h, "tasmota")["password"]), (&json!("192.0.2.21"), &json!("made-up-tasmota")));

    let soir = vec![lamp(json!({"on": true, "brightness": 40})), json!(["Lampe de la chambre", "light", {"on": false}]), wait(120), blind(0)];
    assert_eq!(scene(&h, "Soir"), (soir, vec![]));
    assert_eq!(scene(&h, "Nuit"), (vec![], vec!["une routine ne vérifie pas de condition".to_string()]), "never done whatever the hour");

    let r = rule(&h, "Coucher").unwrap();
    assert_eq!((&r["when"][0], &r["steps"]), (&at("22:00", &[1, 5]), &json!([{"scene": {"id": "0", "name": "Soir"}}])));
    assert_eq!((&r["conditions"][0], expected(&r["conditions"][1])), (&hours("22:00", "06:00"), &json!(false)));
    // 0 is an open door.
    let r = rule(&h, "Porte ouverte").unwrap();
    assert!(!enabled(&h, "Porte ouverte") && enabled(&h, "Coucher"));
    assert_eq!((expected(&r["when"][0]), &r["when"][0]["holds"]["for_minutes"]), (&json!(true), &json!(2)));
    assert_eq!(steps(&r["steps"]), [lamp(json!({"on": true, "color": "#ff0000"}))]);
    assert_eq!(steps(&r["otherwise"]), [tell("Porte"), wait(30), blind(30)]);
    let r = rule(&h, "Porte fermée").unwrap();
    assert_eq!((expected(&r["when"][0]), expected(&r["conditions"][0])), (&json!(false), &json!(false)));
    assert_eq!(rule(&h, "Partie").unwrap()["when"][0]["fixed"]["home"], false);

    assert_eq!(scene(&h, "Attentes").0, [wait(600), lamp(json!({"on": false}))], "both waits run at once");
    assert_eq!(why(&h, "Tard"), "vérifie une condition en cours de route");
    assert_eq!(why(&h, "Calculée"), "utilise une valeur calculée");
    assert_eq!(why(&h, "Ailleurs"), "« Chose » vient de « made-up », que Breezone ne gère pas encore");
}

#[test]
fn a_jeedom_is_read() {
    let h = take(Source::Jeedom, &jeedom("192.0.2.10")).unwrap();
    assert_eq!((h.name.as_deref(), h.version.as_deref()), (Some("Maison d'essai"), Some("4.5.2")));
    assert!(h.made_at.as_deref().is_some_and(|t| t.starts_with("2026-12-")), "{:?}", h.made_at);
    assert_eq!(rooms(&h), [("Salon", None), ("Chambre", Some("Étage"))], "the object above them all is the home");
    assert_eq!(h.devices.len(), 7, "not the one turned off");
    assert_eq!((device(&h, LAMP), device(&h, "Volet"), device(&h, "Mode")), ((Some("Salon"), Some("hue")), (Some("Salon"), None), (None, Some("own"))));
    assert_eq!(settings(&h, "hue"), json!({"host": "192.0.2.10", "api_key": HUE_SECRET}), "deciphered");
    assert_eq!(settings(&h, "mqtt"), json!({"broker": "192.0.2.9", "port": "1884", "username": "maison", "password": "made-up-password"}));
    assert_eq!(settings(&h, "generic")["stream_source"], "rtsp://cam:made-up-camera@192.0.2.30/live");

    let soir = vec![lamp(json!({"on": true})), lamp(json!({"on": true, "brightness": 40})), wait(120), blind(0)];
    assert_eq!(scene(&h, "Soir"), (soir, vec![]), "without the line turned off");
    let r = rule(&h, "Coucher").unwrap();
    assert_eq!((&r["when"][0], &r["steps"]), (&at("22:00", &[1, 2, 3, 4, 5]), &json!([{"scene": {"id": "1", "name": "Soir"}}])));
    // 0 is an open door.
    let r = rule(&h, "Porte ouverte").unwrap();
    assert!(!enabled(&h, "Porte ouverte"));
    assert_eq!(r["when"][0]["holds"]["signs"][0], json!({"trait": "sensor.contact", "field": "open", "is": {"value": true}}));
    assert_eq!((&r["joined"], expected(&r["conditions"][0])), (&json!("all"), &json!(false)));
    assert_eq!(r["conditions"][1], json!({"any": [hours("22:00", "00:00"), hours("00:00", "06:00")]}));
    assert_eq!(steps(&r["steps"]), [lamp(json!({"on": true, "color": "#ff0000"}))]);
    assert_eq!(steps(&r["otherwise"]), [tell("Porte · ouverte"), blind(30)]);

    let (none, left) = scene(&h, "Portail");
    assert_eq!((none, left[0].as_str()), (vec![], "commande deux fois le même appareil, avec une attente qui n'est pas en minutes entières"), "never on then off at once");
    let (both, left) = scene(&h, "Deux lampes");
    assert_eq!((both.len(), left), (2, vec!["une attente qui n'est pas en minutes entières n'est pas reprise".to_string()]));
    assert_eq!((why(&h, "Souvent"), why(&h, "Longue")), ("plus de 3 déclencheurs".into(), "attend plus de 24 heures".into()), "told before the import");

    assert_eq!(why(&h, "Code"), "contient un bloc de code");
    assert_eq!(why(&h, "Calculée"), "condition non comprise : average(« Lampe du salon · Etat », 1 hour) > 3");
    assert_eq!(why(&h, "Répétée"), "déclencheur « */5 * * * * » non géré");
    assert_eq!(why(&h, "Imbriquée"), "des tests dans un test");
    assert_eq!(why(&h, "Virtuelle"), "« Mode » n'existe que dans l'autre box");
}

#[test]
fn a_domoticz_is_read() {
    let h = take(Source::Domoticz, &domoticz("192.0.2.10", 170)).unwrap();
    assert_eq!((h.name.as_deref(), h.version.as_deref()), (Some("Maison d'essai"), Some("2026.4")));
    assert_eq!(rooms(&h), [("Salon", None), ("Chambre", None)], "not the hidden one");
    assert_eq!((device(&h, LAMP), device(&h, "Chose")), ((Some("Salon"), Some("hue")), (None, Some("MadeUp"))));
    let zigbee: Vec<_> = h.devices.iter().filter(|d| d.integration.is_none()).map(|d| (d.name.as_str(), d.room.is_some())).collect();
    assert_eq!(zigbee, [("Volet", true)], "one device for all it measures and does");
    assert!(h.devices.iter().all(|d| d.name != "Entendu"));
    assert_eq!(h.integrations.iter().map(|i| i.kind.as_str()).collect::<Vec<_>>(), ["hue", "mqtt", "own", "MadeUp", "generic"], "one broker, nothing turned off");
    assert_eq!(settings(&h, "hue")["api_key"], HUE_SECRET);
    assert_eq!(settings(&h, "generic")["still_image_url"], "http://192.0.2.30:80/snap.jpg?p=made-up-camera");

    // Each waits on its own: the shutter a minute, the lamp turned off after two.
    let (on, off) = (lamp(json!({"on": true, "brightness": 40})), lamp(json!({"on": false})));
    let bed = |params: Value| json!(["Lampe de la chambre", "light", params]);
    assert_eq!(scene(&h, "Soir"), (vec![on.clone(), bed(json!({"on": false})), wait(60), blind(30), wait(60), off.clone()], vec![]));
    assert_eq!(scene(&h, "Lampes · Off").0, [off, bed(json!({"on": false}))]);
    assert_eq!(scene(&h, "Lampes · On").0[1], bed(json!({"on": true, "brightness": 50})));

    // Two timers that do the same thing are one automation; the one that cannot be read stays out.
    let same: Vec<_> = h.automations.iter().filter(|a| a.name == format!("{LAMP} · 40 %")).collect();
    assert_eq!(same.len(), 2);
    let r = json!(same[0].rule.as_ref().unwrap());
    assert_eq!(r["when"], json!([at("22:00", &[1, 2, 3, 4, 5]), {"fixed": {"kind": "sun", "event": "sunset", "offset_minutes": 15, "days": []}}]));
    assert_eq!(steps(&r["steps"]), [on]);
    assert_eq!(same[1].rule.as_ref().unwrap_err().fr, "part à une heure au hasard");
    let turned_off = format!("{LAMP} · Off");
    assert!(!enabled(&h, &turned_off), "of a plan not in use");
    assert_eq!(rule(&h, &turned_off).unwrap()["when"][0], at("23:30", &[6, 7]));
    assert_eq!(steps(&rule(&h, "Volet · 0 %").unwrap()["steps"]), [blind(0)]);
    assert_eq!(steps(&rule(&h, "Ambiance · Film").unwrap()["steps"]), [json!(["Ambiance", "generic.select", {"value": "Film"}])]);
    assert!(why(&h, "Ambiance · Lecture").starts_with("suit un calendrier"));
    assert_eq!(why(&h, "Consigne · 20.5 °C"), "« Consigne » n'existe que dans l'autre box");
    let r = rule(&h, "Soir · On").unwrap();
    assert_eq!((&r["when"], &r["steps"]), (&json!([at("22:00", &[1, 2, 3, 4, 5]), at("23:00", &[6, 7])]), &json!([{"scene": {"id": "1", "name": "Soir"}}])));
    assert_eq!((rule(&h, "Soir · On (2)").unwrap()["when"][0].clone(), enabled(&h, "Soir · On (2)")), (at("23:30", &[]), false), "the one of another plan");
    // An automation starts in three ways at most, and has a name of its own.
    let times = |name: &str| rule(&h, name).unwrap()["when"].as_array().unwrap().iter().map(|w| w["fixed"]["time"].as_str().unwrap().to_string()).collect::<Vec<_>>();
    assert_eq!(times("Lampe de la chambre · 60 %"), ["06:00", "10:00", "14:00"]);
    assert_eq!((times("Lampe de la chambre · 60 % (2)"), times("Lampe de la chambre · 60 % (3)")), (vec!["18:00".to_string()], vec!["22:00".to_string()]));
    let far = h.automations.iter().filter_map(|a| a.rule.as_ref().err()).filter(|e| e.fr.starts_with("à plus de 3 heures")).count();
    assert_eq!(far, 1, "and does not keep the others out");
    let r = rule(&h, "Lampes · Off").unwrap();
    assert_eq!((&r["steps"][0]["scene"]["name"], &r["when"][0]["fixed"]["offset_minutes"]), (&json!("Lampes · Off"), &json!(-30)));
    assert_eq!((why(&h, "Nuit"), enabled(&h, "Vieux")), ("écrite en dzVents".into(), false));

    // Before, « On » closed some shutters.
    let old = take(Source::Domoticz, &domoticz("192.0.2.10", 155)).unwrap();
    assert!(why(&old, "Volet · 0 %").starts_with("le sens de ce volet"));
}

#[test]
fn an_openhab_is_read() {
    let h = take(Source::OpenHab, &openhab("192.0.2.10", false)).unwrap();
    assert_eq!((h.version.as_deref(), h.made_at.as_deref()), (Some("5.3.0"), Some("2026-12-31T10:34:06")));
    assert_eq!(h.files, ["jardin.items"], "told, not read");
    assert_eq!(rooms(&h), [("Chambre", Some("Rez-de-chaussée")), ("Rez-de-chaussée", None), ("Salon", Some("Rez-de-chaussée"))]);
    assert_eq!(device(&h, "Robot"), (Some("Rez-de-chaussée"), Some("telegram_bot")), "directly in the floor, which is then a room");
    assert_eq!(h.floors[0].level, Some(0));
    assert_eq!((device(&h, LAMP), device(&h, "Lampe de la chambre")), ((Some("Salon"), Some("hue")), (Some("Chambre"), Some("hue"))), "the name of its equipment");
    assert_eq!((device(&h, "Porte"), device(&h, "Chose")), ((Some("Salon"), Some("mqtt")), (None, Some("madeup"))));
    assert_eq!(h.integrations.iter().map(|i| i.kind.as_str()).collect::<Vec<_>>(), ["hue", "generic", "madeup", "mqtt", "telegram_bot", "telegram_bot"], "the sun is none");
    let tokens: Vec<_> =
        h.integrations.iter().filter(|i| i.kind == "telegram_bot").map(|i| serde_json::from_str::<Value>(i.settings.expose()).unwrap()["data"]["api_key"].clone()).collect();
    assert_eq!(tokens, ["made-up-other", "made-up-token"], "each keeps its own access");
    assert_eq!(settings(&h, "hue"), json!({"host": "192.0.2.10", "api_key": HUE_SECRET}));
    assert_eq!(settings(&h, "mqtt"), json!({"broker": "192.0.2.20", "port": "1883", "username": "box", "password": "made-up-password"}));
    assert_eq!(settings(&h, "generic")["still_image_url"], "http://192.0.2.30/snap.jpg?p=made-up-camera");

    let (red, left) = scene(&h, "Soir");
    assert_eq!((red[0][0].clone(), red[0][2]["brightness"].clone(), red[1].clone()), (json!(LAMP), json!(40), blind(30)), "openHAB counts what is closed");
    assert_eq!(left, ["« Mode nuit » n'est pas rattaché à un appareil"]);
    let bed = |params: Value| json!(["Lampe de la chambre", "light", params]);
    let off = lamp(json!({"on": false}));
    assert_eq!(scene(&h, "Tout éteindre"), (vec![bed(json!({"on": false})), off.clone()], vec![]), "each light of the group");

    let r = rule(&h, "Réveil").unwrap();
    assert_eq!((&r["when"], steps(&r["steps"])), (&json!([at("07:30", &[1, 2, 3, 4, 5])]), vec![bed(json!({"on": true, "brightness": 50})), blind(100)]));
    let r = rule(&h, "Coucher").unwrap();
    assert_eq!(r["when"], json!([{"fixed": {"kind": "sun", "event": "sunset", "offset_minutes": -30, "days": []}}]));
    assert_eq!((&r["conditions"][0]["fixed"]["days"], &r["steps"]), (&json!([6, 7]), &json!([{"scene": {"id": "eteindre", "name": "Tout éteindre"}}])));
    let r = rule(&h, "Porte ouverte").unwrap();
    assert_eq!((expected(&r["when"][0]), &r["conditions"][0], r["conditions"].as_array().unwrap().len()), (&json!(true), &hours("22:00", "06:00"), 2));
    let r = rule(&h, "Trop chaud").unwrap();
    assert_eq!((r["when"].as_array().unwrap().len(), steps(&r["steps"]), enabled(&h, "Trop chaud")), (1, vec![blind(0)], false), "when it goes above");
    assert_eq!(steps(&rule(&h, "Volet fermé").unwrap()["steps"]), [off]);
    assert_eq!(why(&h, "Au changement"), "part à n'importe quel changement d'état");
    assert_eq!(why(&h, "Un groupe"), "suit l'état d'un groupe");
    assert_eq!(why(&h, "Script"), "contient un bloc de code");
    assert!(why(&h, "Enchaîne").contains("Réveil"));
    assert_eq!(why(&h, "Mode nuit"), "« Mode nuit » n'est pas rattaché à un appareil");

    // What the versions before 5 keep one level lower is the same home.
    let old = take(Source::OpenHab, &openhab("192.0.2.10", true)).unwrap();
    let names = |h: &Home| h.devices.iter().map(|d| (d.name.clone(), d.room.clone())).collect::<Vec<_>>();
    assert_eq!((names(&old), scene(&old, "Soir"), old.automations.len()), (names(&h), scene(&h, "Soir"), h.automations.len()));
    assert_eq!((settings(&old, "mqtt"), rule(&old, "Coucher")), (settings(&h, "mqtt"), rule(&h, "Coucher")));

    // Everything in text files: read, with nothing in it but their names.
    let texts = take(Source::OpenHab, &zip(&[("conf/things/maison.things", "Thing".into()), ("conf/rules/soir.rules", "rule".into())])).unwrap();
    assert_eq!((texts.files, texts.devices.len()), (vec!["maison.things".to_string(), "soir.rules".into()], 0));
}

#[test]
fn what_is_not_a_backup_of_the_box_is_refused() {
    let (g, d, j) = (gladys("192.0.2.10"), domoticz("192.0.2.10", 170), jeedom("192.0.2.10"));
    for (source, file) in [(Source::Gladys, &d), (Source::Domoticz, &g), (Source::Domoticz, &j)] {
        assert!(matches!(take(source, file), Err(ReadError::NoConfiguration | ReadError::NotABackup)), "{source:?}");
    }
    assert!(matches!(take(Source::Jeedom, &g), Err(ReadError::NotABackup)));
    assert!(matches!(take(Source::Jeedom, &archive(&[("./index.php", b"<?php")])), Err(ReadError::NoConfiguration)));
    let o = openhab("192.0.2.10", false);
    assert!(matches!(take(Source::OpenHab, &j), Err(ReadError::NotABackup)));
    assert!(matches!(take(Source::OpenHab, &zip(&[("photo.jpg", "x".into())])), Err(ReadError::NoConfiguration)));
    assert!(matches!(take(Source::OpenHab, &zip(&[("userdata/jsondb/automation_rules.json", "{\"a\"".into())])), Err(ReadError::Broken(_))));
    for source in [Source::Gladys, Source::Jeedom, Source::Domoticz, Source::OpenHab] {
        for file in [&b""[..], b"x", b"not a backup of anything, only some text that is long enough"] {
            assert!(take(source, file).is_err());
        }
    }
    // Cut short: said, never half read.
    assert!(take(Source::Jeedom, &j[..j.len() / 2]).is_err());
    assert!(take(Source::OpenHab, &o[..o.len() / 2]).is_err());
    assert!(take(Source::Gladys, &g[..g.len() / 2]).is_err());
}

// ---- The import --------------------------------------------------------------------------------

#[cfg(feature = "wasm")]
async fn serve(router: axum::Router) -> u16 {
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let port = listener.local_addr().unwrap().port();
    tokio::spawn(async move { axum::serve(listener, router).await.unwrap() });
    port
}

/// A bridge of two lights, which takes the key the box had.
#[cfg(feature = "wasm")]
async fn fake_hue() -> u16 {
    use axum::extract::Path;
    use axum::routing::get;
    use axum::{Json, Router};
    let light = |name: &str| json!({"name": name, "type": "Dimmable light", "state": {"on": false, "bri": 254, "reachable": true}});
    let about = json!({"name": "Hue Bridge", "bridgeid": "001788FFFE000001", "modelid": "BSB002", "swversion": "1978688000", "apiversion": "1.78.0"});
    let keyed = |v: Value| {
        get(move |Path(key): Path<String>| {
            let v = if key == HUE_SECRET { v.clone() } else { json!([{"error": {"type": 1}}]) };
            async move { Json(v) }
        })
    };
    let open = about.clone();
    let hue = Router::new()
        .route("/api/config", get(move || async move { Json(open) }))
        .route("/api/{key}/config", keyed(about))
        .route("/api/{key}/lights", keyed(json!({"1": light(LAMP), "2": light("Lampe de la chambre")})))
        .route("/api/{key}/groups", keyed(json!({})))
        .route("/api/{key}/scenes", keyed(json!({})));
    serve(hue).await
}

/// Each box in turn, on the same server: what the first brought is there for the others, and
/// nothing of another installation is taken for it nor touched.
#[cfg(feature = "wasm")]
#[tokio::test]
async fn each_box_is_taken_over_without_a_secret_told_nor_another_home_touched() {
    use reqwest::StatusCode;
    const SECRETS: [&str; 6] = ["made-up-token", "made-up-other", HUE_SECRET, "made-up-password", "made-up-camera", "made-up-tasmota"];
    let silent = |text: &str| SECRETS.iter().all(|s| !text.contains(s));

    let dir = breezone_server::scratch::dir().join(format!("breezone-import-boxes-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    let state = breezone_server::init_state(support::config(&dir)).await.unwrap();
    let base = format!("http://127.0.0.1:{}", serve(breezone_server::app(state.clone())).await);
    let http = reqwest::Client::new();
    let v: Value = http.post(format!("{base}/api/setup")).json(&json!({"username": "admin", "password": "motdepasse1"})).send().await.unwrap().json().await.unwrap();
    let admin = v["access_token"].as_str().unwrap().to_string();
    let call = |method: &str, path: &str, body: Option<Value>| {
        let r = http.request(method.parse().unwrap(), format!("{base}{path}")).bearer_auth(&admin);
        let r = if let Some(b) = body { r.json(&b) } else { r };
        async move {
            let r = r.send().await.unwrap();
            let (status, text) = (r.status(), r.text().await.unwrap());
            assert!(silent(&text), "{text}");
            (status, serde_json::from_str::<Value>(&text).unwrap_or(Value::Null))
        }
    };

    // Another Breezone server, whose room and light have the names of those of the box.
    let db = &state.db;
    let node = breezone_server::db::insert_source(db, breezone_server::node_devices::NODE_DRIVER, "Gîte", "{}").await.unwrap();
    let theirs = breezone_server::db::insert_room(db, "Salon", 9).await.unwrap().id;
    sqlx::query("INSERT INTO devices (source, source_ref, kind, name, room_id, position, created_at, source_id) VALUES ('driver', 'node-lamp', 'light', ?, ?, 0, 0, ?)")
        .bind(LAMP)
        .bind(theirs)
        .bind(node)
        .execute(db)
        .await
        .unwrap();
    let elsewhere = || async {
        let row: (i64, Option<String>, Option<i64>) = sqlx::query_as("SELECT id, name, room_id FROM devices WHERE source_ref = 'node-lamp'").fetch_one(db).await.unwrap();
        row
    };
    let before = elsewhere().await;

    let hue = format!("127.0.0.1:{}", fake_hue().await);
    let made = move || [("gladys", gladys(&hue)), ("jeedom", jeedom(&hue)), ("domoticz", domoticz(&hue, 170)), ("openhab", openhab(&hue, false))];
    let mut salon = None;
    for (n, (source, file)) in tokio::task::spawn_blocking(made).await.unwrap().into_iter().enumerate() {
        let r = http.post(format!("{base}/api/import/analyze?source={source}")).bearer_auth(&admin).body(file).send().await.unwrap();
        let (status, text) = (r.status(), r.text().await.unwrap());
        assert_eq!(status, StatusCode::OK, "{source}: {text}");
        assert!(silent(&text), "{source}: {text}");
        let report: Value = serde_json::from_str(&text).unwrap();
        assert!(std::fs::read_dir(dir.join("import")).map_or(true, |mut d| d.next().is_none()), "the database is not kept");
        let of = |domain: &str| report["integrations"].as_array().unwrap().iter().find(|i| i["domain"] == domain).cloned().unwrap_or_else(|| panic!("{domain}: {report}"));
        assert_eq!((of("hue")["status"].clone(), of("mqtt")["need"].clone()), (json!("ready"), Value::Null), "{source}");
        assert_eq!(report["radios"]["zigbee2mqtt"], 1, "{source}");
        let missing = report["missing"].to_string();
        assert_eq!(report["missing"]["integrations"].as_array().unwrap().len(), 1, "{source}: {missing}");
        assert!(["192.0.2", "Salon", "Maison d'essai", "Lampe"].iter().all(|p| !missing.contains(p)), "{missing}");

        let id_of =
            |list: &str, name: &str| report[list].as_array().unwrap().iter().find(|x| x["name"] == name).unwrap_or_else(|| panic!("{source} {name}: {report}"))["id"].clone();
        // What only drives the lamps: the shutter waits for its radio network.
        let (scene, automation) = match source {
            "gladys" => ("Soir", "Partie"),
            "jeedom" => ("Soir", "Coucher"),
            "openhab" => ("Tout éteindre", "Coucher"),
            _ => ("Lampes · Off", "Lampe du salon · Off"),
        };
        let choice = json!({
            "rooms": [{"id": id_of("rooms", "Salon"), "name": "Salon"}, {"id": id_of("rooms", "Chambre"), "name": "Chambre"}],
            "integrations": [of("hue")["id"]],
            "scenes": [id_of("scenes", scene)],
            "automations": [id_of("automations", automation)]
        });
        let (s, begun) = call("POST", &format!("/api/import/{}/run", report["id"].as_str().unwrap()), Some(choice)).await;
        assert_eq!(s, StatusCode::ACCEPTED, "{source}: {begun}");
        let mut done = begun;
        for _ in 0..600 {
            if done["running"] == false {
                break;
            }
            tokio::time::sleep(std::time::Duration::from_millis(100)).await;
            done = call("GET", "/api/import/last", None).await.1;
        }
        assert_eq!((done["running"].clone(), done["silent"].clone(), done["integrations"]["done"].clone()), (json!(false), json!([]), json!(1)), "{source}: {done}");
        assert!(silent(&breezone_server::db::get_setting(db, "import_last").await.unwrap().unwrap()), "{source}");

        let devices = call("GET", "/api/devices", None).await.1;
        let mine = |name: &str| devices.as_array().unwrap().iter().find(|d| d["name"] == name && d["id"] != before.0).unwrap_or_else(|| panic!("{source}: {devices}")).clone();
        let (lamp, bed) = (mine(LAMP), mine("Lampe de la chambre"));
        if n == 0 {
            assert_eq!(done["rooms"], json!({"created": 2, "merged": 0}), "not the room of the other server");
            salon = lamp["room_id"].as_i64();
            assert!(salon.is_some_and(|r| r != theirs), "{lamp}");
        } else {
            assert_eq!((done["rooms"].clone(), done["already"].clone()), (json!({"created": 0, "merged": 2}), json!(1)), "{source}: {done}");
        }
        assert_eq!(lamp["room_id"].as_i64(), salon);
        assert_eq!(elsewhere().await, before, "{source}");
        assert_eq!(call("GET", "/api/sources", None).await.1.as_array().unwrap().iter().filter(|s| s["driver"] == "hue").count(), 1, "the bridge is known");

        let (routines, automations) = (call("GET", "/api/routines", None).await.1, call("GET", "/api/automations", None).await.1);
        let named = |list: &Value, name: &str| list.as_array().unwrap().iter().find(|r| r["name"] == name).cloned();
        let turn_off = |d: &Value| json!({"device_id": d["id"], "trait": "light", "action": "set", "params": {"on": false}});
        match source {
            "gladys" => {
                let left = named(&automations, "Partie").unwrap_or_else(|| panic!("{done}"));
                assert_eq!((left["enabled"].clone(), left["actions"].as_array().unwrap().len()), (json!(false), 2), "{left}");
                assert_eq!((left["actions"][0]["device_id"].clone(), left["actions"][1]["device_id"].clone()), (lamp["id"].clone(), bed["id"].clone()), "{left}");
            }
            "domoticz" => {
                let r = named(&routines, "Lampes · Off").unwrap_or_else(|| panic!("{done}"));
                assert_eq!(r["actions"], json!([turn_off(&lamp), turn_off(&bed)]));
                assert_eq!(named(&automations, "Lampe du salon · Off").unwrap_or_else(|| panic!("{done}"))["actions"][0]["device_id"], lamp["id"]);
            }
            "openhab" => {
                assert_eq!(report["left"]["files"], json!(["jardin.items"]));
                let r = named(&routines, "Tout éteindre").unwrap_or_else(|| panic!("{done}"));
                assert_eq!(r["actions"], json!([turn_off(&bed), turn_off(&lamp)]));
            }
            _ => {}
        }
        if ["gladys", "jeedom"].contains(&source) {
            assert!(named(&routines, "Soir").is_none() && done["pending"].to_string().contains("Soir"), "waits for its shutter: {done}");
        }
    }
    let _ = std::fs::remove_dir_all(&dir);
}

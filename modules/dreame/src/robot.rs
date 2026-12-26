//! What a Dreame robot says and takes: properties `siid.piid`, actions `siid.aiid`.

use breezone_module_sdk::{json, serde_json, Error, Map, Result, State, Value};
use std::collections::BTreeMap;

pub type Props = BTreeMap<(i64, i64), Value>;

const STATE: (i64, i64) = (2, 1);
const ERROR: (i64, i64) = (2, 2);
const BATTERY: (i64, i64) = (3, 1);
const CHARGING: (i64, i64) = (3, 2);
const TASK: (i64, i64) = (4, 1);
const MINUTES: (i64, i64) = (4, 2);
const AREA: (i64, i64) = (4, 3);
const SUCTION: (i64, i64) = (4, 4);
const TASK_STATUS: (i64, i64) = (4, 7);
const PAUSED: (i64, i64) = (4, 17);
/// The settings of the app, a JSON list of `{k, v}`; one is written alone.
pub const SETTINGS: (i64, i64) = (4, 50);
const READ: [(i64, i64); 10] = [STATE, ERROR, BATTERY, CHARGING, TASK, MINUTES, AREA, SUCTION, TASK_STATUS, PAUSED];

/// The suction powers, as the app names them.
const FANS: [&str; 4] = ["quiet", "standard", "turbo", "max"];

/// The models that still number their states the old way above 18.
const OLD_STATES: &str = " p2008 p2009 p2027 p2028 p2028a p2029 p2036 p2041 p2041o p2114a p2114o p2140 p2140a p2140o p2140p p2140q p2148o p2149o p2150a p2150b p2150o p2156o p2157 p2187 p2259 r2104 r2205 r2209 r2210 r2211o r2216o r2228 r2228d r2228o r2228z r2232a r2232b r2232c r2232d r2233 r2240 r2243 r2246 r2247 r2250 r2251a r2251o r2254 r2257o r2260 r2312 r2312a r2322 r2328 r2380 r2380r r2388 r2458a r2458h r2459a r2459h r2459k r2459r r2463r r2471 r2478r r2478v r2567a r2567r r2569c r2569r r2570 ";
/// The ones that changed with a firmware: from which build.
const CHANGED: [(&str, i64); 16] = [
    ("r2332", 5),
    ("r2367", 5),
    ("r2313", 1019),
    ("r2316", 1019),
    ("r2316p", 1019),
    ("r2355", 1019),
    ("r2360", 1019),
    ("r2360w", 1019),
    ("r2398", 1019),
    ("r2421", 1019),
    ("r2253", 1051),
    ("r2263", 1051),
    ("r2273", 1051),
    ("r2273a", 1051),
    ("r2317", 1114),
    ("r2386", 1114),
];

/// Codes the app shows as a notice: the robot goes on.
const NOTICES: [i64; 22] = [9, 10, 20, 47, 51, 56, 68, 70, 71, 72, 75, 82, 85, 107, 114, 117, 121, 122, 123, 129, 213, 214];

/// Whether a robot numbers its states the old way.
pub fn old_states(model: &str, firmware: &str) -> bool {
    let key = model.rsplit('.').next().unwrap_or_default();
    // `4.3.9_1114`: the build is 1114.
    let build = firmware.split_once('_').and_then(|(_, b)| b.parse().ok()).unwrap_or(1);
    !key.is_empty() && (OLD_STATES.contains(&format!(" {key} ")) || CHANGED.iter().any(|(m, from)| *m == key && build < *from))
}

/// The request that reads the state.
pub fn asked() -> Value {
    READ.iter().enumerate().map(|(i, (s, p))| json!({"did": i.to_string(), "siid": s, "piid": p})).collect()
}

/// The properties a robot gave: those it has.
pub fn props(result: &Value) -> Props {
    result
        .as_array()
        .into_iter()
        .flatten()
        .filter(|p| p["code"] == 0 && !p["value"].is_null())
        .filter_map(|p| Some(((p["siid"].as_i64()?, p["piid"].as_i64()?), p["value"].clone())))
        .collect()
}

fn number(p: &Props, key: (i64, i64)) -> Option<i64> {
    let v = p.get(&key)?;
    v.as_i64().or_else(|| v.as_f64().map(|f| f as i64)).or_else(|| v.as_str()?.trim().parse().ok())
}

fn has_task(p: &Props) -> bool {
    number(p, TASK_STATUS).is_some_and(|t| t != 0 && t != 11) || number(p, PAUSED).is_some_and(|n| n > 0) || matches!(number(p, TASK), Some(2 | 4 | 18..=23 | 25))
}

/// The status of the trait; `None` when the robot does not tell.
pub fn status_of(p: &Props, old: bool) -> Option<&'static str> {
    if number(p, ERROR).is_some_and(|e| e > 0 && !NOTICES.contains(&e)) {
        return Some("error");
    }
    let state = match (number(p, STATE)?, old) {
        (19 | 21, true) => return Some("cleaning"),
        (20 | 24..=26, true) => return Some("docked"),
        (23, true) => return Some("paused"),
        (s, _) => s,
    };
    Some(match state {
        2 if has_task(p) => "paused",
        2 if matches!(number(p, CHARGING), Some(1 | 3)) => "docked",
        2 | 14 | 29 => "idle",
        4 => "error",
        3 | 21 | 95 | 99 | 102 | 106 | 108 | 115 => "paused",
        5 | 10 | 17 | 18 | 28 | 31 | 118 | 121 => "returning",
        6 | 8 | 9 | 13 | 16 | 19 | 20 | 22 | 24 | 30 | 32..=36 | 103..=105 | 116 | 117 => "docked",
        1 | 7 | 11 | 12 | 15 | 23 | 25..=27 | 37 | 38 | 96..=98 | 101 | 107 | 109 | 113 | 114 | 120 | 122 | 140..=147 => "cleaning",
        _ => "idle",
    })
}

/// An error code of the robot, as a value of the trait.
pub fn error_of(code: i64) -> &'static str {
    match code {
        1 | 6 => "wheels_suspended",
        2 => "cliff_sensor",
        3 | 5 => "bumper_stuck",
        8 => "no_dustbin",
        9 | 10 | 105 | 107 | 213 => "no_water_tank",
        12 => "main_brush_jammed",
        13 => "side_brush_jammed",
        15 | 16 | 31 | 32 | 228 => "wheels_jammed",
        17 | 18 | 47 | 63 | 64 | 80 | 81 | 90..=99 | 200 | 226 => "trapped",
        20 | 75 => "low_battery",
        19 | 21 | 28 | 1000 => "charging_error",
        48 | 49 | 56 | 79 | 217 => "lidar_blocked",
        _ => "other",
    }
}

/// The state of the trait; `None` until the robot tells what it does.
pub fn state_of(p: &Props, old: bool) -> Option<State> {
    let mut out = Map::new();
    out.insert("status".into(), json!(status_of(p, old)?));
    if let Some(b) = number(p, BATTERY) {
        out.insert("battery".into(), json!(b.clamp(0, 100)));
    }
    if let Some(f) = number(p, SUCTION).and_then(|s| FANS.get(usize::try_from(s).ok()?)) {
        out.insert("fan_speed".into(), json!(f));
        out.insert("fan_speeds".into(), json!(FANS));
    }
    // A notice is only told when it says something of the robot.
    if let Some(e) = number(p, ERROR).filter(|e| *e > 0 && !(NOTICES.contains(e) && error_of(*e) == "other")) {
        out.insert("error".into(), json!(error_of(e)));
        out.insert("error_code".into(), json!(e));
    }
    if let Some(a) = number(p, AREA).filter(|a| *a >= 0) {
        out.insert("area".into(), json!(a));
    }
    if let Some(m) = number(p, MINUTES).filter(|m| *m >= 0) {
        out.insert("duration".into(), json!(m));
    }
    Some(out)
}

/// The request of an action of the trait: its method and its parameters.
pub fn order(did: &str, action: &str, params: &State) -> Result<(&'static str, Value)> {
    let (siid, aiid) = match action {
        "start" => (2, 1),
        "pause" => (2, 2),
        "stop" => (4, 2),
        "dock" => (3, 1),
        "locate" => (7, 1),
        "set" => {
            let wanted = params.get("fan_speed").and_then(Value::as_str).ok_or_else(|| Error::Invalid("puissance manquante".into()))?;
            let level = FANS.iter().position(|f| *f == wanted).ok_or_else(|| Error::Invalid(format!("puissance inconnue : {wanted}")))?;
            return Ok(set(did, SUCTION, json!(level)));
        }
        _ => return Err(Error::Unsupported(format!("vacuum.{action}"))),
    };
    Ok(("action", json!({"did": did, "siid": siid, "aiid": aiid, "in": []})))
}

fn set(did: &str, (siid, piid): (i64, i64), value: Value) -> (&'static str, Value) {
    ("set_properties", json!([{"did": did, "siid": siid, "piid": piid, "value": value}]))
}

/// The « max suction » of the app wins over the power chosen: what turns it off, when it is on.
pub fn boost_off(did: &str, p: &Props) -> Option<(&'static str, Value)> {
    let settings: Value = serde_json::from_str(p.get(&SETTINGS)?.as_str()?).ok()?;
    let on = settings.as_array()?.iter().any(|s| s["k"] == "SuctionMax" && s["v"].as_i64().unwrap_or(0) > 0);
    on.then(|| set(did, SETTINGS, json!(json!({"k": "SuctionMax", "v": 0}).to_string())))
}

/// Whether the robot did what was asked: the code of an action, of a property.
pub fn done(result: &Value) -> bool {
    let r = if result.is_array() { &result[0] } else { result };
    r["code"] == 0
}

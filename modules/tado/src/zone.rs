//! A zone of tado°: its state in the words of Breezone, and the settings to send.

use breezone_module_sdk::{json, Error, Result, State, Value};

pub const HEATING: &str = "HEATING";
pub const AIR: &str = "AIR_CONDITIONING";
pub const HOT_WATER: &str = "HOT_WATER";

const MODES: &[(&str, &str)] = &[("COOL", "cooling"), ("HEAT", "heating"), ("DRY", "dry"), ("FAN", "fan"), ("AUTO", "auto")];
/// What an air conditioner takes beside its mode: the name in its capabilities, and in a setting
/// (the last two are those of older controls).
const EXTRAS: &[(&str, &str)] =
    &[("fanLevel", "fanLevel"), ("verticalSwing", "verticalSwing"), ("horizontalSwing", "horizontalSwing"), ("light", "light"), ("fanSpeeds", "fanSpeed"), ("swings", "swing")];
const HOT_WATER_C: f64 = 50.0;
const ROOM_C: f64 = 20.0;

/// The setpoint of a setting: `celsius` on V3+, `value` on X.
pub fn setpoint(setting: &Value) -> Option<f64> {
    setting["temperature"]["celsius"].as_f64().or(setting["temperature"]["value"].as_f64())
}

/// The fan levels of a mode, the slowest first, without the automatic one.
fn levels(cap: &Value) -> Vec<&str> {
    let all = cap["fanLevel"].as_array().or(cap["fanSpeeds"].as_array());
    let order = ["SILENT", "LEVEL1", "LEVEL2", "LEVEL3", "LEVEL4", "LEVEL5", "LOW", "MIDDLE", "HIGH"];
    order.into_iter().filter(|l| all.is_some_and(|a| a.iter().any(|v| v == l))).collect()
}

/// A level as a share of the fastest; 0: automatic.
fn speed(cap: &Value, setting: &Value) -> Option<usize> {
    let told = setting["fanLevel"].as_str().or(setting["fanSpeed"].as_str())?;
    let levels = levels(cap);
    match levels.iter().position(|l| *l == told) {
        Some(at) => Some((at + 1) * 100 / levels.len()),
        None => (told == "AUTO").then_some(0),
    }
}

/// Writes a setting in a state.
pub fn settle(zone: &Value, setting: &Value, s: &mut State) {
    let on = setting["power"] == "ON";
    s.insert("on".into(), json!(on));
    if zone["type"] == HOT_WATER {
        return;
    }
    let mode = match (on, setting["mode"].as_str()) {
        (false, _) => "stop",
        (true, Some(m)) => MODES.iter().find(|(t, _)| *t == m).map_or("auto", |(_, b)| b),
        (true, None) => "heating",
    };
    s.insert("mode".into(), json!(mode));
    match setpoint(setting) {
        Some(t) => s.insert("setpoint".into(), json!(t)),
        None => s.remove("setpoint"),
    };
    let cap = setting["mode"].as_str().map_or(&Value::Null, |m| &zone["caps"][m]);
    match speed(cap, setting) {
        Some(v) => s.insert("speed".into(), json!(v)),
        None => s.remove("speed"),
    };
    if !on {
        s.insert("demand".into(), json!(false));
    }
}

/// The state of a zone; none when its device is out of reach.
pub fn state(zone: &Value, v: &Value) -> Option<State> {
    if v["link"]["state"] == "OFFLINE" || v["connection"]["state"] == "DISCONNECTED" || !v["setting"].is_object() {
        return None;
    }
    let mut s = State::new();
    if zone["type"] != HOT_WATER {
        let inside = &v["sensorDataPoints"]["insideTemperature"];
        if let Some(t) = inside["celsius"].as_f64().or(inside["value"].as_f64()) {
            s.insert("room_temp".into(), json!(t));
        }
        if let Some(h) = v["sensorDataPoints"]["humidity"]["percentage"].as_f64() {
            s.insert("humidity".into(), json!(h.round() as i64));
        }
        let power = v["activityDataPoints"]["heatingPower"]["percentage"].as_f64().or(v["heatingPower"]["percentage"].as_f64());
        s.insert("demand".into(), json!(power.is_some_and(|p| p > 0.0) || v["activityDataPoints"]["acPower"]["value"] == "ON"));
    }
    settle(zone, &v["setting"], &mut s);
    Some(s)
}

/// How long an order lasts; `key` is the name of its type, which differs between generations.
pub fn termination(end: &Value, key: &str) -> Value {
    let mut out = json!({key: end["type"].as_str().unwrap_or("TADO_MODE")});
    if end["type"] == "TIMER" {
        out["durationInSeconds"] = json!(end["durationInSeconds"].as_i64().unwrap_or(3600));
    }
    out
}

fn within(t: f64, temperatures: &Value, or: (f64, f64)) -> f64 {
    let c = &temperatures["celsius"];
    let (min, max) = (c["min"].as_f64().unwrap_or(or.0), c["max"].as_f64().unwrap_or(or.1));
    (t.clamp(min, max.max(min)) * 10.0).round() / 10.0
}

/// The setting to send for an order, from the one it has (`now`; the last one it
/// had, when it is off) and the last setpoint known.
pub fn order(zone: &Value, now: &Value, last: Option<f64>, params: &State) -> Result<Value> {
    let kind = zone["type"].as_str().unwrap_or(HEATING);
    let on = params.get("on").and_then(Value::as_bool);
    let mode = params.get("mode").and_then(Value::as_str);
    let asked = params.get("setpoint").and_then(Value::as_f64);
    let speed = params.get("speed").and_then(Value::as_f64);
    if on.is_none() && mode.is_none() && asked.is_none() && speed.is_none() {
        return Err(Error::Invalid("nothing to change".into()));
    }
    let x = zone["x"] == true;
    let mut out = if x { json!({}) } else { json!({"type": kind}) };
    if on == Some(false) || mode == Some("stop") {
        out["power"] = json!("OFF");
        if x {
            out["temperature"] = Value::Null;
        }
        return Ok(out);
    }
    out["power"] = json!("ON");
    let wanted = asked.or_else(|| setpoint(now)).or(last);
    match kind {
        AIR => air(zone, now, wanted, mode, speed, &mut out)?,
        HOT_WATER => {
            if zone["caps"]["canSetTemperature"] == true {
                out["temperature"] = json!({"celsius": within(wanted.unwrap_or(HOT_WATER_C), &zone["caps"]["temperatures"], (30.0, 65.0))});
            }
        }
        _ => {
            if let Some(m) = mode.filter(|m| *m != "heating") {
                return Err(Error::Unsupported(format!("tado°: no mode {m}")));
            }
            let t = within(wanted.unwrap_or(ROOM_C), &Value::Null, (5.0, if x { 30.0 } else { 25.0 }));
            out["temperature"] = if x { json!({"value": t}) } else { json!({"celsius": t}) };
        }
    }
    Ok(out)
}

/// An air conditioner wants everything its mode takes: what it has now, else its first choice.
fn air(zone: &Value, now: &Value, wanted: Option<f64>, mode: Option<&str>, speed: Option<f64>, out: &mut Value) -> Result<()> {
    let caps = &zone["caps"];
    let current = now["mode"].as_str().filter(|m| caps[*m].is_object()).or(caps["initialStates"]["mode"].as_str());
    let first = || MODES.iter().map(|(t, _)| *t).find(|t| caps[*t].is_object());
    let target = match mode {
        Some(m) => MODES.iter().find(|(_, b)| *b == m).map(|(t, _)| *t),
        None => current.or_else(first),
    };
    let target = target.filter(|t| caps[*t].is_object()).ok_or_else(|| Error::Unsupported(format!("tado°: no mode {}", mode.unwrap_or("known"))))?;
    let cap = &caps[target];
    let base = if now["mode"] == target { now } else { &caps["initialStates"]["modes"][target] };
    out["mode"] = json!(target);
    for (choices, key) in EXTRAS {
        let Some(choices) = cap[*choices].as_array().filter(|c| !c.is_empty()) else { continue };
        let has = |v: &Value| choices.contains(v);
        let quiet = ["AUTO", "OFF"].iter().map(|v| json!(v)).find(|v| has(v));
        out[*key] = Some(base[*key].clone()).filter(|v| has(v)).or(quiet).unwrap_or_else(|| choices[0].clone());
    }
    if let Some(v) = speed {
        let levels = levels(cap);
        let key = if cap["fanLevel"].is_array() { "fanLevel" } else { "fanSpeed" };
        if v > 0.0 && !levels.is_empty() {
            let at = (v.min(100.0) / 100.0 * levels.len() as f64).ceil() as usize;
            out[key] = json!(levels[at.clamp(1, levels.len()) - 1]);
        } else if v <= 0.0 && cap[if key == "fanLevel" { key } else { "fanSpeeds" }].as_array().is_some_and(|c| c.contains(&json!("AUTO"))) {
            out[key] = json!("AUTO");
        }
    }
    if cap["temperatures"].is_object() {
        let t = wanted.or_else(|| setpoint(base)).unwrap_or(ROOM_C + 2.0);
        out["temperature"] = json!({"celsius": within(t, &cap["temperatures"], (16.0, 30.0))});
    }
    Ok(())
}

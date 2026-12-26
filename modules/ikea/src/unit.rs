//! What the hub says of a device, as devices of Breezone, and the way back.

use breezone_module_sdk::{device, json, DeviceInfo, State, Value};
use std::collections::BTreeMap;

pub struct Press {
    pub button: u32,
    pub kind: &'static str,
    pub at: i64,
}

pub struct Part {
    pub device: DeviceInfo,
    pub state: State,
    pub room: Option<String>,
}

const FAN: [&str; 4] = ["auto", "low", "medium", "high"];

/// `6c1c…_2` → its device and the number of the part; a device in one part is the first.
pub fn split(id: &str) -> (&str, u32) {
    id.rsplit_once('_').and_then(|(base, n)| Some((base, n.parse().ok()?))).unwrap_or((id, 1))
}

pub fn press(pattern: &Value) -> Option<&'static str> {
    match pattern.as_str()? {
        "singlePress" => Some("single"),
        "doublePress" => Some("double"),
        "longPress" => Some("long"),
        _ => None,
    }
}

fn state(pairs: &[(&str, Value)]) -> State {
    pairs.iter().filter(|(_, v)| !v.is_null()).map(|(k, v)| (k.to_string(), v.clone())).collect()
}

/// The buttons that say they are pressed: the remotes tied to a lamp only tell their battery.
fn presses(d: &Value) -> bool {
    let says = |v: &Value| v["canSend"].as_array().into_iter().flatten().any(|p| press(p).is_some());
    d["type"] == "controller" && (matches!(d["deviceType"].as_str(), Some("shortcutController" | "genericSwitch")) || says(&d["capabilities"]))
}

/// A hue (degrees) and a saturation (0 to 1), at full brightness, as `#rrggbb`.
fn hex(h: f64, s: f64) -> String {
    let part = |n: f64| {
        let k = (n + h / 60.0) % 6.0;
        let v = 1.0 - s.clamp(0.0, 1.0) * k.min(4.0 - k).clamp(0.0, 1.0);
        (v * 255.0).round() as u8
    };
    format!("#{:02x}{:02x}{:02x}", part(5.0), part(3.0), part(1.0))
}

fn hue(color: &str) -> Option<(f64, f64)> {
    let h = color.strip_prefix('#').filter(|h| h.len() == 6 && h.is_ascii())?;
    let part = |i: usize| u8::from_str_radix(&h[i..i + 2], 16).ok().map(|v| f64::from(v) / 255.0);
    let (r, g, b) = (part(0)?, part(2)?, part(4)?);
    let max = r.max(g).max(b);
    let d = max - r.min(g).min(b);
    let hue = if d == 0.0 {
        0.0
    } else if max == r {
        ((g - b) / d).rem_euclid(6.0)
    } else if max == g {
        (b - r) / d + 2.0
    } else {
        (r - g) / d + 4.0
    };
    Some(((hue * 600.0).round() / 10.0, if max == 0.0 { 0.0 } else { (d / max * 1000.0).round() / 1000.0 }))
}

/// Every part of the devices, in the order of the hub.
pub fn parts(all: &[Value], pressed: &BTreeMap<String, Press>) -> Vec<Part> {
    let mut out: Vec<Part> = vec![];
    for d in all {
        let (Some(id), a) = (d["id"].as_str(), &d["attributes"]) else { continue };
        if id.is_empty() || !id.chars().all(|c| c.is_ascii_alphanumeric() || matches!(c, '-' | '_')) {
            continue;
        }
        let (base, number) = split(id);
        let word = |k: &str| a[k].as_str().map(str::trim).filter(|n| !n.is_empty());
        let name = word("customName").or(word("model")).unwrap_or("IKEA");
        let room = d["room"]["name"].as_str().map(str::to_string);
        let mut add = |part: &str, kind: &str, traits: &[&str], label: &str, s: State| {
            let reference = if part.is_empty() { id.to_string() } else { format!("{id}/{part}") };
            let name = if label.is_empty() { name.to_string() } else { format!("{name} – {label}") };
            out.push(Part { device: device(reference, kind, traits, name), state: s, room: room.clone() });
        };
        let n = |k: &str| a[k].as_f64();
        let battery = json!(n("batteryPercentage"));
        let on = json!(a["isOn"] == true);
        let measure = |v: f64, unit: Value| state(&[("value", json!(v)), ("unit", unit)]);
        match d["deviceType"].as_str().unwrap_or_default() {
            "light" => {
                let bound = |k: &str| a[k].as_i64().filter(|v| *v > 0);
                // Coldest first, for the hub.
                let range = bound("colorTemperatureMin").zip(bound("colorTemperatureMax")).map(|(x, y)| (x.min(y), x.max(y)));
                let color = n("colorHue").zip(n("colorSaturation"));
                let colored = color.is_some() && a["colorMode"] == "color";
                let mode = if colored { json!("color") } else { json!(range.map(|_| "white")) };
                let s = [
                    ("on", on),
                    ("brightness", json!(n("lightLevel").map(|l| l.round() as i64))),
                    ("color_temp", json!(bound("colorTemperature").filter(|_| range.is_some() && !colored))),
                    ("color_temp_min", json!(range.map(|r| r.0))),
                    ("color_temp_max", json!(range.map(|r| r.1))),
                    ("color", json!(color.map(|(h, s)| hex(h, s)))),
                    ("mode", mode),
                    ("reachable", json!(d["isReachable"] != false)),
                ];
                add("", "light", &["light@1"], "", state(&s));
            }
            "outlet" => {
                let mut traits = vec!["switch.relay@1"];
                let mut s = state(&[("on", on)]);
                if let Some(p) = n("currentActivePower") {
                    traits.push("energy.power@1");
                    s.extend(state(&[("power", json!(p)), ("voltage", json!(n("currentVoltage"))), ("current", json!(n("currentAmps")))]));
                }
                if let Some(e) = n("totalEnergyConsumed") {
                    traits.push("energy.meter@1");
                    s.extend(state(&[("energy_in", json!(e))]));
                }
                add("", "switch.relay", &traits, "", s);
            }
            "blinds" => {
                let opening = |k: &str| json!(n(k).map(|l| (100.0 - l).round().clamp(0.0, 100.0) as i64));
                let moving = match a["blindsState"].as_str() {
                    Some("up") => json!("opening"),
                    Some("down") => json!("closing"),
                    Some(_) => json!("stopped"),
                    None => Value::Null,
                };
                if n("blindsCurrentLevel").is_some() {
                    let s = [("position", opening("blindsCurrentLevel")), ("target", opening("blindsTargetLevel")), ("moving", moving), ("stoppable", json!(true))];
                    add("", "blind", &["cover.position@1"], "", state(&s));
                }
            }
            "airPurifier" => {
                let mode = a["fanMode"].as_str().unwrap_or("off");
                let s = [
                    ("on", json!(mode != "off")),
                    ("speed", json!(n("motorState").map(|m| (m * 2.0).round().clamp(0.0, 100.0) as i64))),
                    ("preset", json!(FAN.iter().find(|p| **p == mode))),
                    ("presets", json!(FAN)),
                ];
                add("", "fan", &["fan@1"], "", state(&s));
                if let Some(v) = n("currentPM25") {
                    add("pm25", "sensor", &["generic.sensor@1"], "particules PM2,5", measure(v, json!("µg/m³")));
                }
                if let Some((spent, life)) = n("filterElapsedTime").zip(n("filterLifetime")).filter(|(_, l)| *l > 0.0) {
                    add("filter", "sensor", &["generic.sensor@1"], "filtre restant", measure((100.0 - spent / life * 100.0).round().clamp(0.0, 100.0), json!("%")));
                }
            }
            "environmentSensor" => {
                let s = state(&[("temperature", json!(n("currentTemperature"))), ("humidity", json!(n("currentRH"))), ("co2", json!(n("currentCO2"))), ("battery", battery)]);
                add("", "sensor", &["environment.sensor@1"], "", s);
                if let Some(v) = n("currentPM25") {
                    add("pm25", "sensor", &["generic.sensor@1"], "particules PM2,5", measure(v, json!("µg/m³")));
                }
                if let Some(v) = n("vocIndex") {
                    add("voc", "sensor", &["generic.sensor@1"], "indice de composés volatils", measure(v, Value::Null));
                }
            }
            "openCloseSensor" => add("", "sensor", &["sensor.contact@1"], "", state(&[("open", json!(a["isOpen"] == true)), ("battery", battery)])),
            "waterSensor" => add("", "sensor", &["sensor.leak@1"], "", state(&[("leak", json!(a["waterLeakDetected"] == true)), ("battery", battery)])),
            "motionSensor" | "occupancySensor" => add("", "sensor", &["sensor.motion@1"], "", state(&[("motion", json!(a["isDetected"] == true)), ("battery", battery)])),
            "lightSensor" if n("illuminance").is_some() => add("", "sensor", &["environment.sensor@1"], "luminosité", state(&[("illuminance", json!(n("illuminance")))])),
            _ if presses(d) => {
                // The buttons of a remote are one device, told by its first part.
                let numbers: Vec<u32> = all.iter().filter(|o| presses(o)).filter_map(|o| o["id"].as_str()).map(split).filter(|(b, _)| *b == base).map(|(_, n)| n).collect();
                if numbers.iter().min() == Some(&number) {
                    let last = pressed.get(base);
                    let s = [
                        ("buttons", json!(numbers.iter().max())),
                        ("last_button", json!(last.map(|p| p.button))),
                        ("last_press", json!(last.map(|p| p.kind))),
                        ("last_at", json!(last.map(|p| p.at))),
                    ];
                    add("", "button", &["button@1"], "", state(&s));
                    if let Some(b) = n("batteryPercentage") {
                        add("battery", "sensor", &["generic.sensor@1"], "batterie", measure(b, json!("%")));
                    }
                }
            }
            _ if d["type"] == "controller" && number == 1 => {
                if let Some(b) = n("batteryPercentage") {
                    add("battery", "sensor", &["generic.sensor@1"], "batterie", measure(b, json!("%")));
                }
            }
            _ => {}
        }
        if let ("blinds", Some(b)) = (d["deviceType"].as_str().unwrap_or_default(), n("batteryPercentage")) {
            add("battery", "sensor", &["generic.sensor@1"], "batterie", measure(b, json!("%")));
        }
    }
    out
}

/// The attributes an order changes, in the order to send them.
pub fn changes(d: &Value, part: &str, action: &str, params: &State) -> Option<Vec<(&'static str, Value)>> {
    if !part.is_empty() {
        return None;
    }
    let on = params.get("on").and_then(Value::as_bool);
    let number = |k: &str| params.get(k).and_then(Value::as_f64);
    let mut out = vec![];
    match (d["deviceType"].as_str()?, action) {
        ("light", "set") => {
            if on == Some(false) {
                return Some(vec![("isOn", json!(false))]);
            }
            let level = number("brightness");
            if level.is_some_and(|l| l < 1.0) {
                return Some(vec![("isOn", json!(false))]);
            }
            if on == Some(true) || level.is_some() && d["attributes"]["isOn"] != true {
                out.push(("isOn", json!(true)));
            }
            if let Some(l) = level {
                out.push(("lightLevel", json!(l.round().clamp(1.0, 100.0) as i64)));
            }
            if let Some(k) = number("color_temp") {
                out.push(("colorTemperature", json!(k.round() as i64)));
            }
            if let Some((h, s)) = params.get("color").and_then(Value::as_str).and_then(hue) {
                out.push(("colorHue", json!(h)));
                out.push(("colorSaturation", json!(s)));
            }
        }
        ("outlet", "set") => out.push(("isOn", json!(on?))),
        ("blinds", "set") => out.push(("blindsTargetLevel", json!((100.0 - number("position")?).round().clamp(0.0, 100.0) as i64))),
        ("blinds", "stop") => out.push(("blindsState", json!("stopped"))),
        ("airPurifier", "set") => {
            if on == Some(false) {
                out.push(("fanMode", json!("off")));
            } else if let Some(p) = params.get("preset").and_then(Value::as_str) {
                out.push(("fanMode", json!(FAN.iter().find(|f| **f == p)?)));
            } else if let Some(s) = number("speed") {
                out.push(("motorState", json!((s / 2.0).round().clamp(0.0, 50.0) as i64)));
            } else if on == Some(true) {
                out.push(("fanMode", json!("auto")));
            }
        }
        _ => return None,
    }
    (!out.is_empty()).then_some(out)
}

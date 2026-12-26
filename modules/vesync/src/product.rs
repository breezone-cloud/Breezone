//! What each product of VeSync says and takes. Two generations of names: `enabled`, `level`,
//! `mode`… then `powerSwitch`, `manualSpeedLevel`, `workMode`…

use crate::cloud::Listed;
use breezone_module_sdk::{device, json, DeviceInfo, Error, Result, State, Value};

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Kind {
    Purifier,
    Humidifier,
    Fan,
    /// The plugs of 10 and 15 A, which measure.
    Plug,
    /// ESW10, which does not.
    SimplePlug,
}

use Kind::*;

/// A mode: its name in Breezone, its word for the device.
type Mode = (&'static str, &'static str);

const AUTO: Mode = ("Auto", "auto");
const MANUAL: Mode = ("Manuel", "manual");
const SLEEP: Mode = ("Nuit", "sleep");

#[derive(Debug)]
pub struct Model {
    pub kind: Kind,
    /// The second generation of names.
    new: bool,
    modes: &'static [Mode],
    levels: i64,
    /// Measures the particles.
    air: bool,
    /// How its `deviceType` starts.
    types: &'static [&'static str],
}

const fn model(kind: Kind, new: bool, modes: &'static [Mode], levels: i64, air: bool, types: &'static [&'static str]) -> Model {
    Model { kind, new, modes, levels, air, types }
}

const MODELS: &[Model] = &[
    model(Purifier, false, &[MANUAL, SLEEP], 3, false, &["Core200S", "LAP-C201S", "LAP-C202S"]),
    model(Purifier, false, &[AUTO, MANUAL, SLEEP], 3, true, &["Core300S", "LAP-C301S", "LAP-C302S"]),
    model(Purifier, false, &[AUTO, MANUAL, SLEEP], 4, true, &["Core400S", "LAP-C401S", "Core600S", "LAP-C601S"]),
    model(Purifier, true, &[AUTO, MANUAL, SLEEP, ("Animaux", "pet")], 4, true, &["LAP-V102S", "LAP-V201S", "LAP-V201-"]),
    model(Purifier, true, &[AUTO, MANUAL, SLEEP, ("Turbo", "turbo")], 3, true, &["LAP-EL551S"]),
    model(Purifier, true, &[AUTO, MANUAL, SLEEP], 3, true, &["LAP-B851S", "LAP-BAY-MAX01S"]),
    model(Humidifier, false, &[AUTO, SLEEP, MANUAL], 9, false, &["Classic300S", "LUH-A601S", "LUH-A602S", "LUH-O451S-WEU"]),
    model(Humidifier, false, &[AUTO, MANUAL], 9, false, &["Classic200S"]),
    model(Humidifier, false, &[AUTO, MANUAL], 2, false, &["Dual200S", "LUH-D301S"]),
    model(Humidifier, false, &[AUTO, SLEEP, MANUAL, ("Humidité", "humidity")], 9, false, &["LUH-O451S", "LUH-O601S"]),
    model(Humidifier, true, &[("Auto", "humidity"), SLEEP, MANUAL], 9, false, &["LUH-A603S"]),
    model(Humidifier, true, &[AUTO, SLEEP, MANUAL], 9, false, &["LUH-M101S"]),
    model(Humidifier, true, &[("Auto", "autoPro"), SLEEP, ("Humidité", "humidity"), MANUAL], 9, false, &["LEH-S601S", "LEH-S602S"]),
    model(Humidifier, true, &[("Auto", "autoPro"), SLEEP, MANUAL], 2, false, &["LEH-B381S"]),
    model(Fan, true, &[("Normal", "normal"), ("Turbo", "turbo"), AUTO, ("Nuit", "advancedSleep")], 12, false, &["LTF-F422S"]),
    model(Plug, false, &[], 0, false, &["ESW01-", "ESW03-", "ESW15-"]),
    model(SimplePlug, false, &[], 0, false, &["ESW10-"]),
];

const HUMIDITY: (i64, i64) = (30, 80);

pub fn find(kind: &str) -> Option<&'static Model> {
    MODELS.iter().find(|m| m.types.iter().any(|t| kind.starts_with(t)))
}

fn yes(v: &Value) -> Option<bool> {
    match v {
        Value::Bool(b) => Some(*b),
        Value::Number(n) => Some(n.as_i64()? != 0),
        Value::String(s) => match s.as_str() {
            "on" | "1" => Some(true),
            "off" | "0" => Some(false),
            _ => None,
        },
        _ => None,
    }
}

fn number(v: &Value) -> Option<f64> {
    v.as_f64().or_else(|| v.as_str()?.trim().parse().ok())
}

fn within(v: &Value, min: i64, max: i64) -> Option<i64> {
    v.as_i64().filter(|n| (min..=max).contains(n))
}

/// What to send: the method, its data.
pub type Order = (&'static str, Value);

impl Model {
    /// How its state is asked.
    pub fn asked(&self) -> Order {
        match self.kind {
            Purifier => ("getPurifierStatus", json!({})),
            Humidifier => ("getHumidifierStatus", json!({})),
            Fan => ("getTowerFanStatus", json!({})),
            Plug => ("deviceDetail", json!({})),
            SimplePlug => ("getSwitch", json!({"id": 0})),
        }
    }

    pub fn devices(&self, d: &Listed) -> Vec<DeviceInfo> {
        let part = |p: &str, kind: &str, one: &str, label: &str| device(format!("{}/{p}", d.cid), kind, &[one], format!("{} – {label}", d.name));
        let main = |kind: &str, all: &[&str]| device(d.cid.clone(), kind, all, d.name.clone());
        match self.kind {
            Purifier => {
                let mut out = vec![main("fan", &["fan@1"])];
                if self.air {
                    out.push(part("pm25", "sensor", "generic.sensor@1", "PM2,5"));
                }
                out.push(part("filter", "sensor", "generic.sensor@1", "filtre"));
                out.push(part("lock", "switch", "generic.switch@1", "sécurité enfants"));
                out.push(part("display", "switch", "generic.switch@1", "écran"));
                out
            }
            Humidifier => vec![
                main("switch", &["generic.switch@1"]),
                part("humidity", "sensor", "environment.sensor@1", "humidité"),
                part("target", "other", "generic.number@1", "humidité voulue"),
                part("mode", "other", "generic.select@1", "mode"),
                part("mist", "other", "generic.number@1", "brume"),
                part("water", "sensor", "generic.sensor@1", "réservoir d'eau"),
            ],
            Fan => vec![main("fan", &["fan@1"])],
            Plug => vec![main("switch.relay", &["switch.relay@1", "energy.power@1"])],
            SimplePlug => vec![main("switch.relay", &["switch.relay@1"])],
        }
    }

    fn mode(&self, word: &Value) -> Option<&'static str> {
        self.modes.iter().find(|(_, w)| word == w).map(|(n, _)| *n)
    }

    fn percent(&self, level: i64) -> i64 {
        (level.clamp(1, self.levels) * 100 + self.levels / 2) / self.levels
    }

    fn level(&self, percent: f64) -> i64 {
        ((percent / 100.0 * self.levels as f64).ceil() as i64).clamp(1, self.levels)
    }

    /// The states, from the answer of the device; a value it does not give is left out.
    pub fn states(&self, d: &Listed, r: &Value) -> Vec<(String, State)> {
        let mut out = vec![];
        let mut put = |part: &str, v: Value| {
            if let Value::Object(mut s) = v {
                s.retain(|_, v| !v.is_null());
                out.push((if part.is_empty() { d.cid.clone() } else { format!("{}/{part}", d.cid) }, s));
            }
        };
        let either = |new: &str, old: &str| if self.new { &r[new] } else { &r[old] };
        let names: Vec<&str> = self.modes.iter().map(|(n, _)| *n).collect();
        let on = match self.kind {
            Plug => yes(&r["deviceStatus"]),
            _ => yes(either("powerSwitch", "enabled")),
        };
        let Some(on) = on else { return vec![] };
        let mode = self.mode(either("workMode", "mode"));
        match self.kind {
            Purifier | Fan => {
                let manual = matches!(mode, Some("Manuel" | "Normal"));
                let level = if !self.new {
                    &r["level"]
                } else if manual {
                    &r["manualSpeedLevel"]
                } else {
                    &r["fanSpeedLevel"]
                };
                // 0 and 255: stopped.
                let speed = within(level, 1, 12).filter(|_| on).map(|l| self.percent(l));
                let swings = (self.kind == Fan).then(|| yes(&r["oscillationSwitch"])).flatten();
                put("", json!({"on": on, "speed": speed, "preset": mode, "presets": names, "oscillating": swings}));
                if self.kind == Purifier {
                    if let Some(v) = within(either("PM25", "air_quality_value"), 0, 1000).filter(|_| self.air) {
                        put("pm25", json!({"value": v, "unit": "µg/m³"}));
                    }
                    if let Some(v) = within(either("filterLifePercent", "filter_life"), 0, 100) {
                        put("filter", json!({"value": v, "unit": "%"}));
                    }
                    if let Some(v) = yes(either("childLockSwitch", "child_lock")) {
                        put("lock", json!({"on": v}));
                    }
                    let old = if r["configuration"]["display"].is_null() { &r["display"] } else { &r["configuration"]["display"] };
                    if let Some(v) = yes(if self.new { &r["screenSwitch"] } else { old }) {
                        put("display", json!({"on": v}));
                    }
                }
            }
            Humidifier => {
                put("", json!({"on": on}));
                if let Some(v) = within(&r["humidity"], 0, 100) {
                    put("humidity", json!({"humidity": v}));
                }
                // 0 until it was ever set.
                if let Some(v) = within(if self.new { &r["targetHumidity"] } else { &r["configuration"]["auto_target_humidity"] }, HUMIDITY.0, HUMIDITY.1) {
                    put("target", json!({"value": v, "min": HUMIDITY.0, "max": HUMIDITY.1, "step": 1, "unit": "%"}));
                }
                if let Some(m) = mode {
                    put("mode", json!({"value": m, "options": names}));
                }
                if let Some(v) = within(either("virtualLevel", "mist_virtual_level"), 1, 12) {
                    put("mist", json!({"value": v, "min": 1, "max": self.levels, "step": 1}));
                }
                if let Some(v) = yes(either("waterLacksState", "water_lacks")) {
                    put("water", json!({"text": if v { "À remplir" } else { "Rempli" }}));
                }
            }
            Plug => put("", json!({"on": on, "power": number(&r["power"]).unwrap_or(0.0).max(0.0), "voltage": number(&r["voltage"]).filter(|v| *v > 0.0)})),
            SimplePlug => put("", json!({"on": on})),
        }
        out
    }

    /// What to send for an action on a part of the device, in order.
    pub fn orders(&self, part: &str, trait_name: &str, action: &str, params: &State) -> Result<Vec<Order>> {
        let no = || Error::Unsupported(format!("{part}: {trait_name}.{action}"));
        if action != "set" {
            return Err(no());
        }
        let flag = |k: &str| params.get(k).and_then(Value::as_bool);
        let on = || flag("on").ok_or_else(|| Error::Invalid("on is required".into()));
        let value = || params.get("value").and_then(Value::as_f64).ok_or_else(|| Error::Invalid("value is required".into()));
        // The same thing, with the names of each generation.
        let names = |new: Value, old: Value| if self.new { new } else { old };
        let power = |on: bool| ("setSwitch", names(json!({"powerSwitch": u8::from(on), "switchIdx": 0}), json!({"enabled": on, "id": 0})));
        let speed = |level: i64| ("setLevel", names(json!({"levelIdx": 0, "manualSpeedLevel": level, "levelType": "wind"}), json!({"id": 0, "level": level, "type": "wind"})));
        let word = |name: &str| self.modes.iter().find(|(n, _)| *n == name).map(|(_, w)| *w).ok_or_else(|| Error::Invalid(format!("unknown mode « {name} »")));
        Ok(match (self.kind, part, trait_name) {
            (Purifier | Fan, "", "fan") => {
                let wanted = params.get("speed").and_then(Value::as_f64);
                if flag("on") == Some(false) || wanted.is_some_and(|s| s <= 0.0) {
                    return Ok(vec![power(false)]);
                }
                let mut out = vec![];
                if flag("on") == Some(true) {
                    out.push(power(true));
                }
                if let Some(p) = params.get("preset").and_then(Value::as_str) {
                    out.push(match (self.kind, word(p)?) {
                        // Its speed is what makes a purifier manual.
                        (Purifier, "manual") => speed(wanted.map_or(1, |s| self.level(s))),
                        (Purifier, w) => ("setPurifierMode", names(json!({"workMode": w}), json!({"mode": w}))),
                        (_, w) => ("setTowerFanMode", json!({"workMode": w})),
                    });
                } else if let Some(s) = wanted {
                    out.push(speed(self.level(s)));
                }
                if let Some(o) = flag("oscillating").filter(|_| self.kind == Fan) {
                    out.push(("setOscillationSwitch", json!({"oscillationSwitch": u8::from(o)})));
                }
                out
            }
            (Purifier, "lock", "generic.switch") => vec![("setChildLock", names(json!({"childLockSwitch": u8::from(on()?)}), json!({"child_lock": on()?})))],
            (Purifier, "display", "generic.switch") => vec![("setDisplay", names(json!({"screenSwitch": u8::from(on()?)}), json!({"state": on()?})))],
            (Humidifier, "", "generic.switch") => vec![power(on()?)],
            (Humidifier, "target", "generic.number") => {
                let v = (value()?.round() as i64).clamp(HUMIDITY.0, HUMIDITY.1);
                vec![("setTargetHumidity", names(json!({"targetHumidity": v}), json!({"target_humidity": v})))]
            }
            (Humidifier, "mist", "generic.number") => {
                let v = (value()?.round() as i64).clamp(1, self.levels);
                let method = if self.types.contains(&"LUH-M101S") { "virtualLevel" } else { "setVirtualLevel" };
                vec![(method, names(json!({"levelIdx": 0, "virtualLevel": v, "levelType": "mist"}), json!({"id": 0, "level": v, "type": "mist"})))]
            }
            (Humidifier, "mode", "generic.select") => {
                let w = word(params.get("value").and_then(Value::as_str).unwrap_or_default())?;
                vec![("setHumidityMode", names(json!({"workMode": w}), json!({"mode": w})))]
            }
            (Plug, "", "switch.relay") => vec![("deviceStatus", json!({"status": if on()? { "on" } else { "off" }}))],
            (SimplePlug, "", "switch.relay") => vec![("setSwitch", json!({"id": 0, "enabled": on()?}))],
            _ => return Err(no()),
        })
    }
}

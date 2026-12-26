//! A device of Enki: what its model can do says what is read and shown.

use breezone_module_sdk::{json, Error, Map, Result, State, Value};
use cloud_account::{asked, number, round, shown, text, wants, Shown};

type At = (&'static str, &'static str);

const LIGHTING: At = ("/api-enki-lighting-prod/v1/lighting", "3OVsNulRsUXfr7Hze54OHx8l6qDu2UcE");
const AIRFLOW: At = ("/api-enki-airflow-prod/v1/airflow", "hder4GeBrdbzQlV2R22dm2a9pbfTTHPj");
const POWER: At = ("/api-enki-power-prod/v1/power", "DZ9MSuTT7sQxJWxxkBokAGvIt57qVl9N");
const SHUTTER: At = ("/api-enki-rolling-prod/v1/shutter", "QegWuQR3zSKLlJZ2OITv94vjtSaaPkDp");
const CLIMATE: At = ("/api-enki-temperature-humidity-sensor-prod/v1/sensors", "5Oqfse9MTtAWdfxwhlSPrOVO4gwqfgku");
const CONTACT: At = ("/api-enki-contact-sensor-prod/v1/sensors", "YlTcpTzG8Fm2z52MN89laCGnCx6ldbWx");
const PRESENCE: At = ("/api-enki-presence-detector-prod/v1/sensors", "b5A3sQcYHpRta3SqGXwH9T9GNaNHpj96");
const LIGHT_LEVEL: At = ("/api-enki-luminosity-sensor-prod/v1/sensors", "IofVn8vtD1xGGLPvbW9hn1oHfbcWW5Ks");
const BATTERY: At = ("/api-enki-battery-health-prod/v1/sensors", "4o6CgR2B5fsq8eJw3VUk1GDs02Y6zKO3");
const WATER: At = ("/api-enki-water-leak-detector-prod/v1/detectors", "TZckkGN2S5wHuImS8BSdJ9dfuTfDxgHi");
const SMOKE: At = ("/api-enki-smoke-detector-prod/v1/sensors", "0lMCF6VlYjC1TKsbHLgQkNrbwsfQ69wz");
const HEATING: At = ("/api-enki-thermostat-prod/v1/heating", "2t3Qtt6jSI98PQc89kIlvDo7maleKL8l");
const CONSUMPTION: At = ("/api-enki-consumption-prod/v1/consumption", "63NAgKMjnVEkRwVpoRS78vQUBR0uNwkF");
const AIRCO: At = ("/api-enki-equation-airco-prod/v1/equation-airco", "Nntj37xS5lih1qqFy8SbyHWKG5NEhSCm");

const STATE_S: i64 = 50;
const SLOW_S: i64 = 300;
const RARE_S: i64 = 6 * 3600;
/// What was asked shows this long before it is read again.
const HOLD_S: i64 = 15;

/// What can be read, where, and how often.
pub const READS: &[(&str, At, i64)] = &[
    ("check_light_state", LIGHTING, STATE_S),
    ("check_electrical_power", POWER, STATE_S),
    ("check_fan_speed", AIRFLOW, STATE_S),
    ("check_fan_rotation_direction", AIRFLOW, SLOW_S),
    ("check_airflow_mode", AIRFLOW, SLOW_S),
    ("check_shutter_position", SHUTTER, STATE_S),
    ("check_roller_shutter_state", SHUTTER, STATE_S),
    ("check_current_temperature", CLIMATE, SLOW_S),
    ("check_current_humidity", CLIMATE, SLOW_S),
    ("check_contact_sensor_state", CONTACT, STATE_S),
    ("check_vibration_detection", CONTACT, STATE_S),
    ("check_motion_detection", PRESENCE, STATE_S),
    ("check_motion_detector_state", PRESENCE, STATE_S),
    ("check_presence_detection", PRESENCE, STATE_S),
    ("check_occupancy", PRESENCE, STATE_S),
    ("check_illuminance_level", LIGHT_LEVEL, SLOW_S),
    ("check_battery_health", BATTERY, RARE_S),
    ("check_water_sensor_state", WATER, STATE_S),
    ("check_smoke_alarm_status", SMOKE, STATE_S),
    ("check_thermostat_target_temperature", HEATING, STATE_S),
    ("check_thermostat_running_state", HEATING, STATE_S),
    ("check_pilot_wire_state", HEATING, STATE_S),
    ("check_instant_consumption", CONSUMPTION, STATE_S),
    ("check_airconditioner_state", AIRCO, STATE_S),
];

const FROST: f64 = 7.0;
const PILOT: [(&str, &str); 6] = [("COMFORT", "comfort"), ("COMFORT_1", "comfort_1"), ("COMFORT_2", "comfort_2"), ("ECO", "eco"), ("FROST_PROTECTION", "frost"), ("OFF", "off")];
const AIR_MODES: [(&str, &str); 5] = [("AUTO", "auto"), ("COOL", "cooling"), ("DRY", "dry"), ("FAN", "fan"), ("HEAT", "heating")];

/// A command, and what the device should say once it is done.
pub struct Call {
    pub node: String,
    pub service: At,
    pub what: String,
    pub body: Option<Value>,
    /// A temperature that holds until the program resumes.
    pub exception: Option<f64>,
    then: Option<(&'static str, Value)>,
}

pub struct Node {
    pub id: String,
    pub home: String,
    pub name: String,
    pub model: String,
    /// The family: `lights`, `ceiling_fans`…
    family: String,
    can: Vec<String>,
    bounds: Value,
    /// Its readings: their place in [`READS`], and when they are next due.
    pub reads: Vec<(usize, i64)>,
    said: Map<String, Value>,
    /// The temperature a radiator goes back to.
    warm: f64,
}

fn yes(v: &Value) -> Option<bool> {
    match v {
        Value::Bool(b) => Some(*b),
        Value::String(s) => match s.to_uppercase().as_str() {
            "ON" | "MOTION_DETECTED" | "VIBRATION_DETECTED" | "OPEN" | "OPENED" | "WATER_DETECTED" | "WET" | "LEAK" | "OCCUPIED" | "PRESENCE_DETECTED" | "ACTIVE" => Some(true),
            "OFF" | "CLOSED" | "DRY" | "UNOCCUPIED" | "INACTIVE" => Some(false),
            s if s.starts_with("NO_") => Some(false),
            _ => None,
        },
        _ => None,
    }
}

/// `#rrggbb` from a hue and a saturation of 0 to 1.
fn rgb(hue: f64, saturation: f64) -> String {
    let part = |n: f64| {
        let k = (n + hue * 6.0).rem_euclid(6.0);
        ((1.0 - saturation * k.min(4.0 - k).clamp(0.0, 1.0)) * 255.0).round() as u8
    };
    format!("#{:02x}{:02x}{:02x}", part(5.0), part(3.0), part(1.0))
}

fn hue(color: &str) -> Option<(f64, f64)> {
    let hex = color.trim_start_matches('#');
    let n = |at: usize| Some(f64::from(u8::from_str_radix(hex.get(at..at + 2)?, 16).ok()?));
    let (r, g, b) = (n(0)?, n(2)?, n(4)?);
    let (max, min) = (r.max(g).max(b), r.min(g).min(b));
    let d = max - min;
    let h = if d == 0.0 {
        0.0
    } else if max == r {
        ((g - b) / d).rem_euclid(6.0)
    } else if max == g {
        (b - r) / d + 2.0
    } else {
        (r - g) / d + 4.0
    };
    Some((round(h / 6.0, 4), round(if max == 0.0 { 0.0 } else { d / max }, 4)))
}

fn kelvin(v: &Value) -> Option<i64> {
    v.as_str()?.trim_matches(|c: char| !c.is_ascii_digit()).parse().ok()
}

impl Node {
    pub fn new(home: &str, item: &Value) -> Option<Node> {
        let m = &item["metadata"];
        if item["isEnabled"] == false {
            return None;
        }
        Some(Node {
            id: text(m, "nodeId")?,
            home: home.into(),
            name: text(&item["title"], "label").unwrap_or_else(|| "Enki".into()),
            model: text(m, "deviceId")?,
            family: text(m, "deviceType").unwrap_or_default(),
            can: vec![],
            bounds: Value::Null,
            reads: vec![],
            said: Map::new(),
            warm: 19.0,
        })
    }

    /// What its model can do.
    pub fn able(&mut self, model: &Value) {
        self.can = model["capabilities"].as_array().into_iter().flatten().filter_map(|c| c.as_str().map(str::to_string)).collect();
        self.bounds = model["possibleValues"].clone();
        if self.family.is_empty() {
            self.family = text(model, "type").unwrap_or_default();
        }
        self.reads = READS.iter().enumerate().filter(|(_, r)| self.can(r.0)).map(|(i, _)| (i, 0)).collect();
    }

    /// What was known of it before the list was read again.
    pub fn keep(&mut self, old: &mut Node) {
        self.said = std::mem::take(&mut old.said);
        self.warm = old.warm;
        for r in &mut self.reads {
            r.1 = old.reads.iter().find(|o| o.0 == r.0).map_or(0, |o| o.1);
        }
    }

    pub fn wait(&mut self, read: usize, until: i64) {
        self.reads.iter_mut().filter(|r| r.0 == read).for_each(|r| r.1 = until);
    }

    pub fn take(&mut self, what: &str, v: Value) {
        self.said.insert(what.into(), v);
        if let Some(t) = self.number("check_thermostat_target_temperature").filter(|t| *t > self.range("change_thermostat_target_temperature", (FROST, 28.0, 0.5)).0) {
            self.warm = t;
        }
    }

    fn can(&self, what: &str) -> bool {
        self.can.iter().any(|c| c == what)
    }

    fn value(&self, what: &str) -> &Value {
        self.said.get(what).map_or(&Value::Null, |v| &v["lastReportedValue"])
    }

    fn number(&self, what: &str) -> Option<f64> {
        number(self.value(what))
    }

    fn yes(&self, what: &str) -> Option<bool> {
        yes(self.value(what))
    }

    fn range(&self, what: &str, other: (f64, f64, f64)) -> (f64, f64, f64) {
        let r = &self.bounds[what]["range"];
        let n = |k: &str, o: f64| number(&r[k]).unwrap_or(o);
        let (min, max, step) = (n("min", other.0), n("max", other.1), n("step", other.2));
        if min < max && step > 0.0 {
            (min, max, step)
        } else {
            other
        }
    }

    fn words(&self, what: &str) -> Vec<&str> {
        self.bounds[what]["values"].as_array().into_iter().flatten().filter_map(Value::as_str).collect()
    }

    /// Some fans list a light state their light never tells: it is then switched by its power.
    fn dims(&self) -> bool {
        self.can("check_light_state") && (!self.can("switch_electrical_power") || self.bounds["change_light_state"].is_object())
    }

    fn whites(&self) -> Vec<i64> {
        let mut out: Vec<i64> = self.words("change_color_temperature").into_iter().filter_map(|w| kelvin(&json!(w))).collect();
        out.sort_unstable();
        out
    }

    fn battery(&self) -> Option<i64> {
        match self.value("check_battery_health").as_str()? {
            "GOOD" => Some(80),
            "LOW" | "LOW_INTERNAL_BATTERY_OF_DEVICE" => Some(30),
            "CRITICAL" => Some(5),
            "REPLACE" => Some(1),
            _ => None,
        }
    }

    fn light(&self) -> Option<Value> {
        let v = self.value("check_light_state");
        let on = yes(&v["power"])?;
        let (white, color) = (self.can("change_color_temperature"), self.can("change_hue"));
        let top = self.range("change_brightness", (0.0, 1.0, 0.01)).1;
        let whites = self.whites();
        let colored = color && v["colorMode"] == "hs";
        let seen = |v: &Value| Some(rgb(number(&v["hue"])?, number(&v["saturation"])?));
        Some(json!({
            "on": on,
            "brightness": number(&v["brightness"]).map(|b| (b / top * 100.0).round().clamp(0.0, 100.0) as i64),
            "color_temp": if white && !colored { kelvin(&v["colorTemperature"]) } else { None },
            "color_temp_min": white.then(|| whites.first().copied().unwrap_or(2700)),
            "color_temp_max": white.then(|| whites.last().copied().unwrap_or(6500)),
            "color": if colored { seen(v) } else { None },
            "mode": (white && color).then_some(if colored { "color" } else { "white" }),
        }))
    }

    /// Its outlets: a plain device has one, without a number.
    fn outlets(&self) -> Vec<(String, bool)> {
        let Some(v) = self.said.get("check_electrical_power") else { return vec![] };
        let many: Vec<(String, bool)> = v["endpoints"]
            .as_array()
            .into_iter()
            .flatten()
            .filter_map(|e| Some((text(e, "id").or_else(|| e["id"].as_i64().map(|i| i.to_string()))?, yes(&e["lastReportedValue"])?)))
            .collect();
        match (many.len(), yes(&v["lastReportedValue"])) {
            (0 | 1, Some(on)) => vec![(String::new(), on)],
            _ => many,
        }
    }

    pub fn shown(&self) -> Vec<Shown> {
        let mut out = vec![];
        let battery = self.battery();
        let at = |part: &str| if part.is_empty() { self.id.clone() } else { format!("{}/{part}", self.id) };
        let fan = self.number("check_fan_speed");
        if let Some(speed) = fan {
            let top = self.range("change_fan_speed", (0.0, 6.0, 1.0)).1;
            let direction = match self.value("check_fan_rotation_direction").as_str() {
                Some("CLOCKWISE") => Some("forward"),
                Some("COUNTERCLOCKWISE") => Some("reverse"),
                _ => None,
            };
            let breeze = self.value("check_airflow_mode").as_str().map(|m| if m == "BREEZE" { "Brise" } else { "Manuel" });
            let presets = breeze.map(|_| ["Manuel", "Brise"]);
            out.push(shown(
                at(""),
                "fan",
                "fan@1",
                &self.name,
                json!({"on": speed > 0.0, "speed": (speed / top * 100.0).round() as i64, "direction": direction, "preset": breeze, "presets": presets}),
            ));
        }
        let light = self.dims().then(|| self.light()).flatten();
        let (part, name) = if fan.is_some() { ("light", format!("{} – lumière", self.name)) } else { ("", self.name.clone()) };
        let lit = light.is_some();
        if let Some(v) = light {
            out.push(shown(at(part), "light", "light@1", name, v));
        }
        if !lit && self.can("switch_electrical_power") {
            let outlets = self.outlets();
            let lamp = self.family.contains("light") || fan.is_some();
            for (i, (id, on)) in outlets.iter().enumerate() {
                let (kind, of) = if lamp { ("light", "light@1") } else { ("switch.relay", "switch.relay@1") };
                let name = match (outlets.len() > 1, fan.is_some()) {
                    (true, true) => format!("{} – lumière {}", self.name, i + 1),
                    (true, false) => format!("{} – {}", self.name, i + 1),
                    (false, true) => format!("{} – lumière", self.name),
                    _ => self.name.clone(),
                };
                let part = if id.is_empty() && fan.is_none() { String::new() } else { format!("power{id}") };
                out.push(shown(at(&part), kind, of, name, json!({"on": on})));
            }
        }
        if let Some(p) = self.number("check_shutter_position") {
            let moving = match self.value("check_roller_shutter_state").as_str() {
                Some("OPENING") => Some("opening"),
                Some("CLOSING") => Some("closing"),
                Some(_) => Some("stopped"),
                None => None,
            };
            let stoppable = self.can("stop_change_shutter_position");
            out.push(shown(at(""), "cover.position", "cover.position@1", &self.name, json!({"position": p.round() as i64, "moving": moving, "stoppable": stoppable})));
        }
        out.extend(self.heat(&at));
        for (what, part, kind, of, key, name) in [
            ("check_contact_sensor_state", "contact", "sensor.contact", "sensor.contact@1", "open", ""),
            ("check_vibration_detection", "vibration", "sensor.vibration", "sensor.vibration@1", "vibration", " – vibration"),
            ("check_motion_detection", "motion", "sensor.motion", "sensor.motion@1", "motion", ""),
            ("check_motion_detector_state", "detector", "sensor.motion", "sensor.motion@1", "motion", ""),
            ("check_presence_detection", "presence", "sensor.presence", "sensor.presence@1", "presence", ""),
            ("check_occupancy", "occupancy", "sensor.presence", "sensor.presence@1", "presence", " – présence"),
            ("check_water_sensor_state", "leak", "sensor.leak", "sensor.leak@1", "leak", ""),
            ("check_smoke_alarm_status", "smoke", "sensor.smoke", "sensor.smoke@1", "smoke", ""),
        ] {
            if let Some(on) = self.yes(what) {
                out.push(shown(at(part), kind, of, format!("{}{name}", self.name), json!({key: on, "battery": battery})));
            }
        }
        if let Some(w) = self.number("check_instant_consumption") {
            let unit = self.said["check_instant_consumption"]["unit"].as_str().unwrap_or("W");
            let w = if unit.eq_ignore_ascii_case("kW") { w * 1000.0 } else { w };
            if unit.to_lowercase().ends_with('w') || unit.eq_ignore_ascii_case("WATT") {
                out.push(shown(at("consumption"), "energy.power", "energy.power@1", format!("{} – puissance", self.name), json!({"power": w})));
            }
        }
        out
    }

    fn heat(&self, at: &dyn Fn(&str) -> String) -> Vec<Shown> {
        let mut out = vec![];
        let (room, humidity) = (self.number("check_current_temperature"), self.number("check_current_humidity"));
        let mut told = false;
        if let Some(mode) = self.value("check_pilot_wire_state").as_str().and_then(|m| PILOT.iter().find(|(w, _)| *w == m)) {
            let words = self.words("switch_pilot_wire_mode");
            let modes: Vec<&str> = PILOT.iter().filter(|(w, _)| words.is_empty() || words.contains(w)).map(|(_, m)| *m).collect();
            out.push(shown(at(""), "climate.heater", "climate.heater@1", &self.name, json!({"mode": mode.1, "modes": modes, "room_temp": room})));
            told = true;
        } else if let Some(t) = self.number("check_thermostat_target_temperature") {
            let running = self.value("check_thermostat_running_state").as_str().unwrap_or_default();
            let on = t > self.range("change_thermostat_target_temperature", (FROST, 28.0, 0.5)).0;
            let mode = if !on {
                "stop"
            } else if running == "COOL" {
                "cooling"
            } else {
                "heating"
            };
            let v = json!({"on": on, "demand": matches!(running, "HEAT" | "COOL"), "setpoint": t, "room_temp": room, "humidity": humidity.map(|h| h.round() as i64), "mode": mode, "battery": self.battery()});
            out.push(shown(at(""), "climate.zone", "climate.zone@1", &self.name, v));
            told = true;
        }
        let air = self.value("check_airconditioner_state");
        if let Some(on) = yes(&air["power"]) {
            let mode = AIR_MODES.iter().find(|(w, _)| air["operatingMode"] == *w).map(|(_, m)| *m);
            let v = json!({"on": on, "demand": on, "setpoint": number(&air["targetTemperature"]), "room_temp": number(&air["currentTemperature"]), "mode": if on { mode } else { Some("stop") }});
            out.push(shown(at(""), "climate.zone", "climate.zone@1", &self.name, v));
        }
        let lux = self.number("check_illuminance_level");
        if !told && (room.is_some() || humidity.is_some() || lux.is_some()) {
            let v = json!({"temperature": room, "humidity": humidity, "illuminance": lux, "battery": self.battery()});
            out.push(shown(at("air"), "environment.sensor", "environment.sensor@1", &self.name, v));
        }
        out
    }

    fn call(&self, service: At, what: &str, body: Option<Value>, then: Option<(&'static str, Value)>) -> Call {
        Call { node: self.id.clone(), service, what: what.into(), body, exception: None, then }
    }

    /// The value a reading gives once a command is done.
    fn plain(&self, service: At, what: &str, value: Value, read: &'static str) -> Call {
        self.call(service, what, Some(json!({"value": value})), Some((read, json!({"lastReportedValue": value}))))
    }

    pub fn order(&self, part: &str, trait_name: &str, action: &str, p: &State) -> Result<Option<Call>> {
        let on = p.get("on").and_then(Value::as_bool);
        let asks = |k: &str| p.get(k).and_then(Value::as_f64);
        let name = trait_name.split('@').next().unwrap_or_default();
        Ok(Some(match (name, action) {
            ("fan", "set") if self.said.contains_key("check_fan_speed") => {
                let top = self.range("change_fan_speed", (0.0, 6.0, 1.0)).1;
                if let Some(d) = p.get("direction").and_then(Value::as_str) {
                    let v = if d == "reverse" { "COUNTERCLOCKWISE" } else { "CLOCKWISE" };
                    return Ok(Some(self.plain(AIRFLOW, "change-fan-rotation-direction", json!(v), "check_fan_rotation_direction")));
                }
                if let Some(m) = p.get("preset").and_then(Value::as_str) {
                    let v = if m == "Brise" { "BREEZE" } else { "MANUAL" };
                    return Ok(Some(self.plain(AIRFLOW, "change-airflow-mode", json!(v), "check_airflow_mode")));
                }
                let speed = match (on, asks("speed")) {
                    (Some(false), _) => 0.0,
                    (_, Some(s)) if s <= 0.0 => 0.0,
                    (_, Some(s)) => (s / 100.0 * top).round().clamp(1.0, top),
                    (Some(true), None) => self.number("check_fan_speed").filter(|s| *s > 0.0).unwrap_or(1.0),
                    _ => return Ok(None),
                };
                self.plain(AIRFLOW, "change-fan-speed", json!(speed as i64), "check_fan_speed")
            }
            ("light", "set") if !part.starts_with("power") && self.dims() => return self.relight(p, on).map(Some),
            ("light" | "switch.relay", "set") if self.can("switch_electrical_power") => {
                let word = if wants(p)? { "ON" } else { "OFF" };
                let id = part.trim_start_matches("power");
                if !self.outlets().iter().any(|(o, _)| o == id) {
                    return Ok(None);
                }
                if id.is_empty() {
                    return Ok(Some(self.plain(POWER, "switch-electrical-power", json!(word), "check_electrical_power")));
                }
                let mut v = self.said["check_electrical_power"].clone();
                for e in v["endpoints"].as_array_mut().into_iter().flatten() {
                    if e["id"].as_str() == Some(id) || e["id"].as_i64().is_some_and(|i| i.to_string() == id) {
                        e["lastReportedValue"] = json!(word);
                    }
                }
                self.call(POWER, &format!("switch-electrical-power?endpoints={id}"), Some(json!({"value": word})), Some(("check_electrical_power", v)))
            }
            ("cover.position", "set") => {
                let to = asked(p, "position", 0.0, 100.0, 1.0)? as i64;
                if self.can("change_shutter_position") {
                    self.plain(SHUTTER, "change-shutter-position", json!(to), "check_shutter_position")
                } else {
                    self.call(SHUTTER, "switch-roller-shutter", Some(json!({"value": if to >= 50 { "OPEN" } else { "CLOSED" }})), None)
                }
            }
            ("cover.position", "stop") if self.can("stop_change_shutter_position") => self.call(SHUTTER, "stop-change-shutter-position", None, None),
            ("climate.heater", "set") => {
                let mode = p.get("mode").and_then(Value::as_str).unwrap_or_default();
                let word = PILOT.iter().find(|(_, m)| *m == mode).ok_or_else(|| Error::Invalid(format!("{mode}: no such choice")))?.0;
                self.plain(HEATING, "switch-pilot-wire-mode", json!(word), "check_pilot_wire_state")
            }
            ("climate.zone", "set") if self.can("change_airconditioner_state") => return Ok(self.recool(p, on)),
            ("climate.zone", "set") if self.can("change_thermostat_target_temperature") => {
                let (min, max, step) = self.range("change_thermostat_target_temperature", (FROST, 28.0, 0.5));
                let stops = on == Some(false) || p.get("mode").and_then(Value::as_str) == Some("stop");
                let t = if stops {
                    min
                } else if let Some(key) = ["setpoint", "heat_setpoint"].into_iter().find(|k| p.contains_key(*k)) {
                    asked(p, key, min, max, step)?
                } else if on == Some(true) || p.contains_key("mode") {
                    self.warm
                } else {
                    return Ok(None);
                };
                let mut c = self.plain(HEATING, "change-thermostat-target-temperature", json!(t), "check_thermostat_target_temperature");
                c.exception = Some(t);
                c
            }
            _ => return Ok(None),
        }))
    }

    /// The whole state of the light goes with each change.
    fn relight(&self, p: &State, on: Option<bool>) -> Result<Call> {
        let mut v = self.value("check_light_state").as_object().cloned().unwrap_or_default();
        v.retain(|_, v| !v.is_null());
        let (min, top, _) = self.range("change_brightness", (0.0, 1.0, 0.01));
        if let Some(b) = p.get("brightness").and_then(Value::as_f64) {
            v.insert("brightness".into(), json!(round((b / 100.0 * top).clamp(min, top), 3)));
        }
        if let Some(color) = p.get("color").and_then(Value::as_str).filter(|_| self.can("change_hue")) {
            let (h, s) = hue(color).ok_or_else(|| Error::Invalid(format!("{color}: no such choice")))?;
            v.remove("colorTemperature");
            v.extend([("hue".to_string(), json!(h)), ("saturation".into(), json!(s)), ("colorMode".into(), json!("hs"))]);
        } else if let Some(k) = p.get("color_temp").and_then(Value::as_i64).filter(|_| self.can("change_color_temperature")) {
            let k = self.whites().into_iter().min_by_key(|w| (w - k).abs()).unwrap_or(k.clamp(2700, 6500));
            v.remove("hue");
            v.remove("saturation");
            v.insert("colorTemperature".into(), json!(format!("T{k}K")));
            if self.can("change_hue") {
                v.insert("colorMode".into(), json!("ct"));
            }
        }
        v.insert("power".into(), json!(if on == Some(false) { "OFF" } else { "ON" }));
        let v = Value::Object(v);
        Ok(self.call(LIGHTING, "change-light-state", Some(v.clone()), Some(("check_light_state", json!({"lastReportedValue": v})))))
    }

    /// The whole state of the air conditioner goes with each change.
    fn recool(&self, p: &State, on: Option<bool>) -> Option<Call> {
        let mut v = self.value("check_airconditioner_state").as_object()?.clone();
        let mode = p.get("mode").and_then(Value::as_str);
        if let Some((word, _)) = AIR_MODES.iter().find(|(_, m)| Some(*m) == mode) {
            v.insert("operatingMode".into(), json!(word));
            v.insert("power".into(), json!("ON"));
        }
        if let Some(t) = ["setpoint", "cool_setpoint", "heat_setpoint"].iter().find_map(|k| p.get(*k)?.as_f64()) {
            v.insert("targetTemperature".into(), json!(t.round().clamp(16.0, 31.0)));
        }
        if let Some(on) = on.or((mode == Some("stop")).then_some(false)) {
            v.insert("power".into(), json!(if on { "ON" } else { "OFF" }));
        }
        let v = Value::Object(v);
        Some(self.call(AIRCO, "change-airconditioner-state", Some(v.clone()), Some(("check_airconditioner_state", json!({"lastReportedValue": v})))))
    }

    /// Shows what was asked until the device says it itself.
    pub fn expect(&mut self, c: Call, now: i64) {
        let Some((read, v)) = c.then else {
            self.reads.iter_mut().for_each(|r| {
                if READS[r.0].1 == c.service {
                    r.1 = 0
                }
            });
            return;
        };
        self.take(read, v);
        if let Some(i) = READS.iter().position(|r| r.0 == read) {
            self.wait(i, now + HOLD_S);
        }
    }

    /// What tells the hardware apart, not where it is nor whose it is.
    pub fn diagnostic(&self) -> Value {
        json!({"model": self.model, "family": self.family, "can": self.can, "said": self.said.iter().map(|(k, v)| (k.clone(), v["lastReportedValue"].clone())).collect::<Map<_, _>>()})
    }
}

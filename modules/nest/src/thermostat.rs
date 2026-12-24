//! A Nest thermostat as Google writes it, its state in the words of Breezone, and the orders.

use breezone_module_sdk::{device, json, DeviceInfo, Error, Map, Result, State, Value};

pub const CLIMATE: &str = "climate.zone";
pub const SWITCH: &str = "generic.switch";

/// Google's modes, with Breezone's.
const MODES: &[(&str, &str)] = &[("HEAT", "heating"), ("COOL", "cooling"), ("HEATCOOL", "auto")];
const MIN: f64 = 10.0;
const MAX: f64 = 32.0;
/// The two setpoints of the automatic mode are kept this far from each other.
const GAP: f64 = 1.7;
/// Their distance when the thermostat does not tell them.
const WIDTH: f64 = 3.0;
/// How long the fan runs when it is turned on: the most Google takes.
const FAN_FOR: &str = "43200s";

const ECO: &str = "ThermostatEco";
const MODE: &str = "ThermostatMode";
const SETPOINT: &str = "ThermostatTemperatureSetpoint";

/// An order to send: the command, its parameters.
pub type Order = (&'static str, Value);

#[derive(Clone, Debug)]
pub struct Thermostat {
    pub id: String,
    pub v: Value,
}

fn round(t: f64) -> f64 {
    (t * 10.0).round() / 10.0
}

impl Thermostat {
    pub fn from(v: &Value) -> Option<Thermostat> {
        if v["type"].as_str() != Some("sdm.devices.types.THERMOSTAT") {
            return None;
        }
        let id = v["name"].as_str()?.rsplit('/').next().filter(|id| !id.is_empty())?;
        Some(Thermostat { id: id.to_string(), v: v.clone() })
    }

    fn told(&self, name: &str) -> &Value {
        &self.v["traits"][format!("sdm.devices.traits.{name}")]
    }

    fn tell(&mut self, name: &str, value: Value) {
        self.v["traits"][format!("sdm.devices.traits.{name}")] = value;
    }

    /// The room Google put it in.
    pub fn room(&self) -> Option<&str> {
        self.v["parentRelations"].as_array()?.iter().find(|p| p["parent"].as_str().is_some_and(|p| p.contains("/rooms/")))?["displayName"].as_str().filter(|n| !n.is_empty())
    }

    pub fn name(&self) -> String {
        let own = self.told("Info")["customName"].as_str().filter(|n| !n.trim().is_empty());
        own.or_else(|| self.room()).unwrap_or("Thermostat Nest").to_string()
    }

    pub fn mode(&self) -> &str {
        self.told(MODE)["mode"].as_str().unwrap_or("OFF")
    }

    fn offers(&self, name: &str, mode: &str) -> bool {
        self.told(name)["availableModes"].as_array().is_some_and(|l| l.iter().any(|m| m == mode))
    }

    fn eco(&self) -> bool {
        self.told(ECO)["mode"] == "MANUAL_ECO"
    }

    /// The heating and cooling setpoints followed now.
    fn setpoints(&self) -> (Option<f64>, Option<f64>) {
        let from = self.told(if self.eco() { ECO } else { SETPOINT });
        (from["heatCelsius"].as_f64(), from["coolCelsius"].as_f64())
    }

    pub fn devices(&self) -> Vec<DeviceInfo> {
        let name = self.name();
        let mut out = vec![device(self.id.clone(), "thermostat", &["climate.zone@1"], name.clone())];
        if self.offers(ECO, "MANUAL_ECO") {
            out.push(device(format!("{}/eco", self.id), "switch", &["generic.switch@1"], format!("{name} · Eco")));
        }
        // The trait may be there without a fan to drive.
        if self.told("Fan")["timerMode"].is_string() {
            out.push(device(format!("{}/fan", self.id), "switch", &["generic.switch@1"], format!("{name} · ventilateur")));
        }
        out
    }

    pub fn states(&self) -> Vec<(String, State)> {
        if self.told("Connectivity")["status"] == "OFFLINE" {
            return vec![];
        }
        let mode = self.mode();
        let mut s = Map::new();
        s.insert("on".into(), json!(mode != "OFF"));
        s.insert("mode".into(), json!(MODES.iter().find(|(g, _)| *g == mode).map_or("stop", |(_, b)| *b)));
        s.insert("demand".into(), json!(matches!(self.told("ThermostatHvac")["status"].as_str(), Some("HEATING" | "COOLING"))));
        if let Some(t) = self.told("Temperature")["ambientTemperatureCelsius"].as_f64() {
            s.insert("room_temp".into(), json!(round(t)));
        }
        if let Some(h) = self.told("Humidity")["ambientHumidityPercent"].as_f64() {
            s.insert("humidity".into(), json!(h.round() as i64));
        }
        let (heat, cool) = self.setpoints();
        let main = match (mode, heat, cool) {
            ("HEAT", h, _) => h,
            ("COOL", _, c) => c,
            // Two setpoints: the middle of them, which moves both.
            ("HEATCOOL", Some(h), Some(c)) => {
                s.insert("heat_setpoint".into(), json!(round(h)));
                s.insert("cool_setpoint".into(), json!(round(c)));
                Some(f64::midpoint(h, c))
            }
            _ => None,
        };
        if let Some(t) = main {
            s.insert("setpoint".into(), json!(round(t)));
        }
        let mut out = vec![(self.id.clone(), s)];
        let mut switch = |part: &str, on: bool| out.push((format!("{}/{part}", self.id), Map::from_iter([("on".to_string(), json!(on))])));
        if self.offers(ECO, "MANUAL_ECO") {
            switch("eco", self.eco());
        }
        if let Some(timer) = self.told("Fan")["timerMode"].as_str() {
            switch("fan", timer == "ON");
        }
        out
    }

    /// The orders of an action; none is sent of one that cannot be done in full. `last` is the mode
    /// it had before it was turned off.
    pub fn orders(&self, part: &str, trait_name: &str, params: &State, last: Option<&str>) -> Result<Vec<Order>> {
        let on = params.get("on").and_then(Value::as_bool);
        match (part, trait_name) {
            ("", CLIMATE) => self.climate(params, on, last),
            ("eco", SWITCH) => {
                let on = on.ok_or_else(|| Error::Invalid("`on` is required".into()))?;
                // Google refuses the mode it already has.
                Ok(if on == self.eco() { vec![] } else { vec![eco(on)] })
            }
            ("fan", SWITCH) => {
                let on = on.ok_or_else(|| Error::Invalid("`on` is required".into()))?;
                Ok(vec![("Fan.SetTimer", if on { json!({"timerMode": "ON", "duration": FAN_FOR}) } else { json!({"timerMode": "OFF"}) })])
            }
            _ => Err(Error::Unsupported(format!("{part}: {trait_name}"))),
        }
    }

    fn climate(&self, params: &State, on: Option<bool>, last: Option<&str>) -> Result<Vec<Order>> {
        let asked = params.get("mode").and_then(Value::as_str);
        let number = |k: &str| params.get(k).and_then(Value::as_f64);
        let (main, heat, cool) = (number("setpoint"), number("heat_setpoint"), number("cool_setpoint"));
        let now = self.mode();
        let usable = |m: &str| m != "OFF" && self.offers(MODE, m);
        let mode = if on == Some(false) || asked == Some("stop") {
            "OFF"
        } else if let Some(a) = asked {
            MODES.iter().find(|(g, b)| *b == a && usable(g)).map(|(g, _)| *g).ok_or_else(|| Error::Unsupported("Google Nest: this thermostat does not have that mode".into()))?
        } else if on == Some(true) && now == "OFF" {
            last.filter(|m| usable(m))
                .or_else(|| MODES.iter().map(|(g, _)| *g).find(|m| usable(m)))
                .ok_or_else(|| Error::Unsupported("Google Nest: this thermostat does not have that mode".into()))?
        } else {
            now
        };
        let sets = main.or(heat).or(cool).is_some();
        if on.is_none() && asked.is_none() && !sets {
            return Err(Error::Invalid("nothing to set".into()));
        }
        let mut out = vec![];
        // A mode or a setpoint asked for: what Eco would otherwise ignore.
        if self.eco() && mode != "OFF" && (asked.is_some() || sets) {
            out.push(eco(false));
        }
        if mode != now {
            out.push(("ThermostatMode.SetMode", json!({"mode": mode})));
        }
        if sets && mode != "OFF" {
            // What it told of its setpoints is that of the mode it leaves.
            let known = if out.is_empty() { self.setpoints() } else { (None, None) };
            out.push(target(mode, (main, heat, cool), known)?);
        } else if sets && on != Some(false) && asked != Some("stop") {
            return Err(Error::Invalid("Google Nest: the thermostat is off, turn it on to set its temperature".into()));
        }
        Ok(out)
    }

    /// What an order changes, until it is read again.
    pub fn settle(&mut self, (command, params): &Order) {
        let field = |k: &str| params[k].clone();
        match *command {
            "ThermostatEco.SetMode" => {
                self.v["traits"][format!("sdm.devices.traits.{ECO}")]["mode"] = field("mode");
                self.tell(SETPOINT, json!({}));
            }
            "ThermostatMode.SetMode" => {
                self.v["traits"][format!("sdm.devices.traits.{MODE}")]["mode"] = field("mode");
                self.tell(SETPOINT, json!({}));
            }
            "Fan.SetTimer" => self.tell("Fan", json!({"timerMode": field("timerMode")})),
            _ => self.tell(SETPOINT, params.clone()),
        }
    }
}

fn eco(on: bool) -> Order {
    ("ThermostatEco.SetMode", json!({"mode": if on { "MANUAL_ECO" } else { "OFF" }}))
}

/// The order that sets the temperature in a mode, from what is asked (the setpoint, the heating
/// one, the cooling one) and the setpoints known.
fn target(mode: &str, (main, heat, cool): (Option<f64>, Option<f64>, Option<f64>), known: (Option<f64>, Option<f64>)) -> Result<Order> {
    let missing = || Error::Invalid("Google Nest: this mode needs its own setpoint: heating, cooling or both".into());
    match mode {
        "HEAT" => Ok(("ThermostatTemperatureSetpoint.SetHeat", json!({"heatCelsius": main.or(heat).ok_or_else(missing)?.clamp(MIN, MAX)}))),
        "COOL" => Ok(("ThermostatTemperatureSetpoint.SetCool", json!({"coolCelsius": main.or(cool).ok_or_else(missing)?.clamp(MIN, MAX)}))),
        _ => {
            let (low, high) = match (heat, cool, main) {
                (Some(h), Some(c), _) => (h, c.max(h + GAP)),
                // One of them: it pushes the other when they are too close.
                (Some(h), None, _) => (h, known.1.ok_or_else(missing)?.max(h + GAP)),
                (None, Some(c), _) => (known.0.ok_or_else(missing)?.min(c - GAP), c),
                (None, None, m) => {
                    let half = match known {
                        (Some(h), Some(c)) => (c - h).max(GAP) / 2.0,
                        _ => WIDTH / 2.0,
                    };
                    let m = m.ok_or_else(missing)?.clamp(MIN + half, MAX - half);
                    (m - half, m + half)
                }
            };
            let low = low.clamp(MIN, MAX - GAP);
            Ok(("ThermostatTemperatureSetpoint.SetRange", json!({"heatCelsius": low, "coolCelsius": high.clamp(low + GAP, MAX)})))
        }
    }
}

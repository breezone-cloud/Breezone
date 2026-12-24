//! A Sensibo: its state in the words of Breezone, and its orders.

use breezone_module_sdk::{device, json, DeviceInfo, Error, Result, State, Value};

const CLIMATE: &str = "climate.zone";
const FAN: &str = "fan";
const SWITCH: &str = "generic.switch";
const AIR: &str = "environment.sensor";
const SENSOR: &str = "generic.sensor";

const MODES: &[(&str, &str)] = &[("cool", "cooling"), ("heat", "heating"), ("fan", "fan"), ("dry", "dry"), ("auto", "auto")];
/// The fan levels Sensibo has names for, from the slowest.
const LEVELS: &[&str] = &["quiet", "low", "medium_low", "medium", "medium_high", "high", "strong"];
/// The setpoint of a mode that had none before.
const DEFAULT_C: f64 = 22.0;

pub const SPEED: &str = "Sensibo: the air conditioner does not have that fan speed in this mode";
pub const SETPOINT: &str = "Sensibo: this mode has no setpoint to set";
pub const REMOTE: &str = "Sensibo: no remote control is chosen for this device: finish its setup in the Sensibo app";

#[derive(Clone, Debug)]
pub struct Pod {
    pub id: String,
    pub name: String,
    pub raw: Value,
}

/// What an order sends.
#[derive(Debug, PartialEq)]
pub enum Order {
    /// The whole state of the air conditioner.
    Air(Value),
    /// Climate React on or off.
    React(bool),
}

fn put(s: &mut State, key: &str, v: Option<f64>) {
    if let Some(v) = v {
        s.insert(key.into(), json!(v));
    }
}

fn state(pairs: &[(&str, Value)]) -> State {
    pairs.iter().map(|(k, v)| (k.to_string(), v.clone())).collect()
}

fn words(v: &Value) -> Vec<&str> {
    v.as_array().into_iter().flatten().filter_map(Value::as_str).collect()
}

/// Its speeds, from the slowest, as the service writes them; without the automatic one.
fn speeds(caps: &Value) -> Vec<&str> {
    let rank = |l: &str| LEVELS.iter().position(|k| k.eq_ignore_ascii_case(l));
    let mut out: Vec<&str> = words(&caps["fanLevels"]).into_iter().filter(|l| rank(l).is_some()).collect();
    out.sort_by_key(|l| rank(l));
    out
}

fn automatic(caps: &Value) -> Option<&str> {
    words(&caps["fanLevels"]).into_iter().find(|l| l.eq_ignore_ascii_case("auto"))
}

/// The level of a speed in %, 0 being the automatic one.
fn level(caps: &Value, percent: f64) -> Result<&str> {
    let speeds = speeds(caps);
    let rank = (percent.clamp(0.0, 100.0) / 100.0 * speeds.len() as f64).ceil() as usize;
    if percent <= 0.0 { automatic(caps) } else { speeds.get(rank.saturating_sub(1)).copied() }.ok_or_else(|| Error::Unsupported(SPEED.into()))
}

impl Pod {
    pub fn all(list: &[Value]) -> Vec<Pod> {
        let homes: std::collections::BTreeSet<&str> = list.iter().filter_map(|v| v["location"]["id"].as_str()).collect();
        let pod = |v: &Value| {
            let room = v["room"]["name"].as_str().map(str::trim).filter(|n| !n.is_empty()).unwrap_or("Sensibo");
            let home = v["location"]["name"].as_str().filter(|n| homes.len() > 1 && !n.trim().is_empty());
            let mut raw = v.clone();
            if let Some(o) = raw.as_object_mut() {
                // It holds the address of the home.
                o.remove("location");
            }
            Some(Pod { id: v["id"].as_str().filter(|i| !i.is_empty())?.to_string(), name: home.map_or_else(|| room.to_string(), |h| format!("{} · {room}", h.trim())), raw })
        };
        list.iter().filter_map(pod).collect()
    }

    fn modes(&self) -> &Value {
        &self.raw["remoteCapabilities"]["modes"]
    }

    /// What the air conditioner can do in a mode.
    fn caps(&self, mode: &str) -> &Value {
        &self.modes()[mode]
    }

    fn purifier(&self) -> bool {
        self.raw["productModel"].as_str().is_some_and(|m| m.starts_with("pure"))
    }

    fn drives(&self) -> bool {
        self.modes().as_object().is_some_and(|m| !m.is_empty())
    }

    fn conditioner(&self) -> bool {
        self.drives() && !self.purifier()
    }

    fn mode(&self) -> &str {
        self.raw["acState"]["mode"].as_str().unwrap_or_default()
    }

    fn fahrenheit(&self) -> bool {
        self.raw["temperatureUnit"].as_str().or(self.raw["acState"]["temperatureUnit"].as_str()) == Some("F")
    }

    fn measure(&self, name: &str) -> Option<f64> {
        self.raw["measurements"][name].as_f64()
    }

    /// The temperature and the humidity of the room: those of the sensor chosen as the main one.
    fn room(&self) -> (Option<f64>, Option<f64>) {
        let main = &self.raw["mainMeasurementsSensor"]["measurements"];
        let of = |name: &str| main[name].as_f64().or_else(|| self.measure(name));
        (of("temperature"), of("humidity"))
    }

    fn motions(&self) -> impl Iterator<Item = (&str, &Value)> {
        self.raw["motionSensors"].as_array().into_iter().flatten().filter_map(|s| Some((s["id"].as_str()?, s)))
    }

    /// Its numbers with no trait of their own.
    fn others(&self) -> Vec<(&'static str, &'static str, &'static str, f64)> {
        let list = if self.purifier() {
            // An index there, not a density.
            vec![("quality", "qualité de l'air (1 bonne, 3 mauvaise)", "", "pm25")]
        } else {
            vec![("pm25", "PM2,5", "µg/m³", "pm25"), ("tvoc", "COV", "ppb", "tvoc")]
        };
        list.into_iter().filter_map(|(part, name, unit, k)| Some((part, name, unit, self.measure(k).filter(|v| k != "pm25" || !self.purifier() || *v > 0.0)?))).collect()
    }

    /// Its air, for what the card of the air conditioner does not tell.
    fn air(&self) -> State {
        let mut s = State::new();
        if !self.conditioner() {
            let (t, h) = self.room();
            put(&mut s, "temperature", t);
            put(&mut s, "humidity", h);
        }
        put(&mut s, "co2", self.measure("co2"));
        s
    }

    pub fn devices(&self) -> Vec<DeviceInfo> {
        let (id, name) = (&self.id, &self.name);
        let mut out = vec![];
        if self.conditioner() {
            out.push(device(id.clone(), CLIMATE, &["climate.zone@1"], name.clone()));
            if self.raw["smartMode"].is_object() {
                out.push(device(format!("{id}/react"), SWITCH, &["generic.switch@1"], format!("{name} · Climate React")));
            }
        } else if self.drives() {
            out.push(device(id.clone(), FAN, &["fan@1"], name.clone()));
        }
        if !self.air().is_empty() {
            out.push(device(format!("{id}/air"), AIR, &["environment.sensor@1"], format!("{name} · air")));
        }
        for (part, what, _, _) in self.others() {
            out.push(device(format!("{id}/{part}"), SENSOR, &["generic.sensor@1"], format!("{name} · {what}")));
        }
        if self.raw["roomIsOccupied"].is_boolean() {
            out.push(device(format!("{id}/presence"), "sensor.presence", &["sensor.presence@1"], format!("{name} · présence")));
        }
        for (i, (sensor, _)) in self.motions().enumerate() {
            let n = if i == 0 { String::new() } else { format!(" {}", i + 1) };
            out.push(device(format!("{id}/motion-{sensor}"), "sensor.motion", &["sensor.motion@1"], format!("{name} · mouvement{n}")));
            out.push(device(format!("{id}/room-{sensor}"), AIR, &["environment.sensor@1"], format!("{name} · capteur{n}")));
        }
        out
    }

    /// None of what is out of reach.
    pub fn states(&self) -> Vec<(String, State)> {
        let id = &self.id;
        let alive = |v: &Value| v["connectionStatus"]["isAlive"].as_bool().unwrap_or(true);
        let mut out = vec![];
        if !alive(&self.raw) {
            return out;
        }
        let ac = &self.raw["acState"];
        if let Some(on) = ac["on"].as_bool().filter(|_| self.drives()) {
            let caps = self.caps(self.mode());
            let speeds = speeds(caps);
            let now = ac["fanLevel"].as_str().unwrap_or_default();
            let rank = speeds.iter().position(|l| l.eq_ignore_ascii_case(now)).map(|i| (i + 1) * 100 / speeds.len());
            let mut s = state(&[("on", json!(on))]);
            if self.conditioner() {
                let mode = if on { MODES.iter().find(|(k, _)| *k == self.mode()).map_or("auto", |(_, m)| m) } else { "stop" };
                s.extend(state(&[("mode", json!(mode)), ("demand", json!(on && mode != "fan"))]));
                let (t, h) = self.room();
                put(&mut s, "room_temp", t);
                if let Some(h) = h {
                    s.insert("humidity".into(), json!(h.round() as i64));
                }
                let setpoint = ac["targetTemperature"].as_f64().map(|t| if self.fahrenheit() { ((t - 32.0) / 1.8 * 10.0).round() / 10.0 } else { t });
                put(&mut s, "setpoint", setpoint);
                if let Some(v) = rank.or_else(|| now.eq_ignore_ascii_case("auto").then_some(0)) {
                    s.insert("speed".into(), json!(v));
                }
            } else if let Some(v) = rank {
                s.insert("speed".into(), json!(v));
            }
            out.push((id.clone(), s));
        }
        if let Some(on) = self.raw["smartMode"]["enabled"].as_bool().filter(|_| self.conditioner()) {
            out.push((format!("{id}/react"), state(&[("on", json!(on))])));
        }
        let air = self.air();
        if !air.is_empty() {
            out.push((format!("{id}/air"), air));
        }
        for (part, _, unit, v) in self.others() {
            let mut s = state(&[("value", json!(v))]);
            if !unit.is_empty() {
                s.insert("unit".into(), json!(unit));
            }
            out.push((format!("{id}/{part}"), s));
        }
        if let Some(there) = self.raw["roomIsOccupied"].as_bool() {
            out.push((format!("{id}/presence"), state(&[("presence", json!(there))])));
        }
        for (sensor, v) in self.motions().filter(|(_, v)| alive(v)) {
            if let Some(m) = v["measurements"]["motion"].as_bool() {
                out.push((format!("{id}/motion-{sensor}"), state(&[("motion", json!(m))])));
            }
            let mut s = State::new();
            put(&mut s, "temperature", v["measurements"]["temperature"].as_f64());
            put(&mut s, "humidity", v["measurements"]["humidity"].as_f64());
            if !s.is_empty() {
                out.push((format!("{id}/room-{sensor}"), s));
            }
        }
        out
    }

    pub fn order(&self, part: &str, trait_name: &str, params: &State) -> Result<Order> {
        match (part, trait_name) {
            ("", CLIMATE | FAN) if !self.drives() => Err(Error::Unsupported(REMOTE.into())),
            ("", CLIMATE) if self.conditioner() => self.set(params, params.get("mode").and_then(Value::as_str)),
            ("", FAN) if self.purifier() => self.set(params, None),
            ("react", SWITCH) if self.conditioner() => params.get("on").and_then(Value::as_bool).map(Order::React).ok_or_else(|| Error::Invalid("`on` is required".into())),
            _ => Err(Error::Unsupported(format!("{part}: {trait_name}"))),
        }
    }

    /// The whole state an order leads to: the infrared remote sends everything each time.
    fn set(&self, params: &State, mode: Option<&str>) -> Result<Order> {
        let (setpoint, speed) = (params.get("setpoint").and_then(Value::as_f64), params.get("speed").and_then(Value::as_f64));
        let on = params.get("on").and_then(Value::as_bool);
        let mut out = self.raw["acState"].as_object().cloned().unwrap_or_default();
        out.remove("timestamp");
        // The speed 0 of a purifier is not a speed.
        if on == Some(false) || mode == Some("stop") || (self.purifier() && on.is_none() && speed.is_some_and(|v| v <= 0.0)) {
            out.insert("on".into(), json!(false));
            return Ok(Order::Air(out.into()));
        }
        if on.is_none() && mode.is_none() && setpoint.is_none() && speed.is_none() {
            return Err(Error::Invalid("nothing to change".into()));
        }
        if on == Some(true) || mode.is_some() || (self.purifier() && speed.is_some()) {
            out.insert("on".into(), json!(true));
        }
        let code = match mode {
            Some(m) => MODES.iter().find(|(k, b)| *b == m && self.caps(k).is_object()).map(|(k, _)| *k).ok_or_else(|| Error::Unsupported(format!("Sensibo: no mode {m}")))?,
            // Never used yet: any mode the remote has.
            None if self.caps(self.mode()).is_object() => self.mode(),
            None => self.modes().as_object().and_then(|m| m.keys().next()).map_or("", String::as_str),
        };
        let caps = self.caps(code);
        out.insert("mode".into(), json!(code));

        // What the former mode had and this one does not is not sent.
        for (key, list) in [("fanLevel", "fanLevels"), ("swing", "swing"), ("horizontalSwing", "horizontalSwing"), ("light", "light")] {
            let allowed = words(&caps[list]);
            let kept = out.get(key).and_then(Value::as_str).and_then(|now| allowed.iter().find(|a| a.eq_ignore_ascii_case(now)));
            match kept.or(allowed.first()) {
                Some(v) => out.insert(key.into(), json!(v)),
                None => out.remove(key),
            };
        }
        if let Some(v) = speed.filter(|v| !self.purifier() || *v > 0.0) {
            out.insert("fanLevel".into(), json!(level(caps, v)?));
        }
        let unit = if self.fahrenheit() { "F" } else { "C" };
        let to = |c: f64| if self.fahrenheit() { c * 1.8 + 32.0 } else { c };
        let allowed: Vec<f64> = caps["temperatures"][unit]["values"].as_array().into_iter().flatten().filter_map(Value::as_f64).collect();
        let wanted = setpoint.map(to).or_else(|| self.raw["acState"]["targetTemperature"].as_f64()).unwrap_or_else(|| to(DEFAULT_C));
        match allowed.iter().min_by(|a, b| (*a - wanted).abs().total_cmp(&(*b - wanted).abs())) {
            Some(t) => {
                // Whole degrees are told so.
                out.insert("targetTemperature".into(), if t.fract() == 0.0 { json!(*t as i64) } else { json!(t) });
                out.insert("temperatureUnit".into(), json!(unit));
            }
            None if setpoint.is_some() => return Err(Error::Unsupported(SETPOINT.into())),
            None => {
                out.remove("targetTemperature");
                out.remove("temperatureUnit");
            }
        }
        Ok(Order::Air(out.into()))
    }
}

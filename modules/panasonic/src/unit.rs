//! An air conditioner of Comfort Cloud: its state in the words of Breezone, and its orders.

use breezone_module_sdk::{device, json, DeviceInfo, Error, Map, Result, State, Value};

pub const CLIMATE: &str = "climate.zone";
const SENSOR: &str = "environment.sensor";

/// The mode, its code and the field that tells whether the unit has it.
const MODES: &[(i64, &str, &str)] = &[(0, "auto", "autoMode"), (1, "dry", "dryMode"), (2, "cooling", "coolMode"), (3, "heating", "heatMode"), (4, "fan", "fanMode")];
/// Two more that some units tell: the air purifier alone, and drying clothes.
const PURIFIER: i64 = 5;
const CLOTHES: i64 = 6;

/// The heat pumps and the water heaters of the account, which other addresses read.
const WATER: [&str; 2] = ["2", "11"];
/// The ducted and commercial units, which may have fewer fan speeds.
const DUCTED: [&str; 6] = ["4", "5", "6", "8", "9", "10"];

const SETPOINT_C: (f64, f64) = (16.0, 30.0);
/// What the service tells for a temperature it does not know is 126.
const PLAUSIBLE_C: (f64, f64) = (-50.0, 70.0);

pub const SPEED: &str = "Panasonic: this unit does not have that fan speed";

#[derive(Clone, Debug)]
pub struct Unit {
    pub id: String,
    /// Its name for the service, which holds its serial number.
    pub guid: String,
    pub name: String,
    kind: String,
    pub state: Map<String, Value>,
    /// Not asked itself before then, but what the service kept of it: it did not answer.
    pub away_until: i64,
    /// When its state was told.
    pub seen_at: i64,
}

impl Unit {
    /// The air conditioners of the account, whatever group they are filed in.
    pub fn all(list: &Value) -> Vec<Unit> {
        let groups: Vec<(&Value, Vec<&Value>)> = list["groupList"]
            .as_array()
            .into_iter()
            .flatten()
            .map(|g| (g, g["deviceList"].as_array().or(g["deviceIdList"].as_array()).into_iter().flatten().filter(|d| d.is_object()).collect()))
            .filter(|(_, d): &(_, Vec<_>)| !d.is_empty())
            .collect();
        let mut out: Vec<Unit> = vec![];
        for (g, devices) in &groups {
            let group = g["groupName"].as_str().filter(|n| groups.len() > 1 && !n.trim().is_empty());
            for u in devices.iter().filter_map(|d| Unit::from(d, group)) {
                if out.iter().all(|o| o.id != u.id) {
                    out.push(u);
                }
            }
        }
        out
    }

    fn from(v: &Value, group: Option<&str>) -> Option<Unit> {
        let kind = v["deviceType"].as_str().map(str::to_string).or_else(|| v["deviceType"].as_i64().map(|n| n.to_string())).unwrap_or_default();
        if WATER.contains(&kind.as_str()) || v["dhwFlg"] == true || !v["parameters"].is_object() {
            return None;
        }
        let guid = v["deviceGuid"].as_str().filter(|g| !g.is_empty())?.to_string();
        let name = v["deviceName"].as_str().map(str::trim).filter(|n| !n.is_empty()).unwrap_or("Climatiseur");
        let mut unit = Unit {
            id: v["deviceHashGuid"].as_str().filter(|h| !h.is_empty()).map_or_else(|| guid.clone(), str::to_string),
            name: group.map_or_else(|| name.to_string(), |g| format!("{} · {name}", g.trim())),
            guid,
            kind,
            state: Map::new(),
            away_until: 0,
            seen_at: 0,
        };
        // Its state in the list is not the one of now: only what the unit can do is noted.
        unit.note(v, |k| k != "parameters");
        Some(unit)
    }

    fn note(&mut self, v: &Value, told: impl Fn(&str) -> bool) {
        self.state.extend(v.as_object().into_iter().flatten().filter(|(k, v)| told(k) && !v.is_null() && !v.is_object() && !v.is_array()).map(|(k, v)| (k.clone(), v.clone())));
    }

    /// Notes what the service tells of it, or an order it took.
    pub fn settle(&mut self, v: &Value) {
        self.note(v, |_| true);
        self.note(&v["parameters"], |_| true);
    }

    fn code(&self, name: &str) -> i64 {
        self.state.get(name).and_then(Value::as_i64).unwrap_or(-1)
    }

    /// Not said to be missing.
    fn can(&self, name: &str) -> bool {
        self.state.get(name).and_then(Value::as_bool).unwrap_or(true)
    }

    fn celsius(&self, name: &str) -> Option<f64> {
        self.state.get(name).and_then(Value::as_f64).filter(|t| (PLAUSIBLE_C.0..=PLAUSIBLE_C.1).contains(t))
    }

    /// The codes of its fan speeds, from the slowest.
    fn speeds(&self) -> &'static [i64] {
        match self.code("fanSpeedMode") {
            0 if DUCTED.contains(&self.kind.as_str()) => &[],
            3 if DUCTED.contains(&self.kind.as_str()) => &[1, 3, 5],
            _ => &[1, 2, 3, 4, 5],
        }
    }

    fn outdoor(&self) -> String {
        format!("{}/outdoor", self.id)
    }

    pub fn devices(&self) -> Vec<DeviceInfo> {
        let mut out = vec![device(self.id.clone(), CLIMATE, &["climate.zone@1"], self.name.clone())];
        if self.celsius("outTemperature").is_some() {
            out.push(device(self.outdoor(), SENSOR, &["environment.sensor@1"], format!("{} · extérieur", self.name)));
        }
        out
    }

    /// None while its state is unknown.
    pub fn states(&self) -> Vec<(String, State)> {
        if !self.state.contains_key("operate") {
            return vec![];
        }
        let on = self.code("operate") == 1;
        let running = self.code("operationMode");
        let mode = match running {
            _ if !on => "stop",
            PURIFIER => "fan",
            CLOTHES => "dry",
            m => MODES.iter().find(|(c, _, _)| *c == m).map_or("auto", |(_, m, _)| m),
        };
        let mut s = State::from_iter([("on".to_string(), json!(on)), ("mode".to_string(), json!(mode)), ("demand".to_string(), json!(on && mode != "fan"))]);
        if let Some(t) = self.celsius("insideTemperature") {
            s.insert("room_temp".into(), json!(t));
        }
        // 0 while it dries clothes.
        if let Some(t) = self.celsius("temperatureSet").filter(|t| *t > 0.0) {
            s.insert("setpoint".into(), json!(t));
        }
        let (speed, speeds) = (self.code("fanSpeed"), self.speeds());
        let level = if speed == 0 { Some(0) } else { speeds.iter().position(|c| *c == speed).map(|i| i + 1) };
        if let Some(level) = level.filter(|_| !speeds.is_empty()) {
            s.insert("speed".into(), json!(level * 100 / speeds.len()));
        }
        let mut out = vec![(self.id.clone(), s)];
        if let Some(t) = self.celsius("outTemperature") {
            out.push((self.outdoor(), State::from_iter([("temperature".to_string(), json!(t))])));
        }
        out
    }

    /// The fields an order changes.
    pub fn order(&self, params: &State) -> Result<Value> {
        let mode = params.get("mode").and_then(Value::as_str);
        let on = params.get("on").and_then(Value::as_bool);
        if on == Some(false) || mode == Some("stop") {
            return Ok(json!({"operate": 0}));
        }
        let mut out = json!({});
        if on == Some(true) || mode.is_some() {
            out["operate"] = json!(1);
        }
        if let Some(m) = mode {
            let (code, _, _) = MODES.iter().find(|(_, b, has)| *b == m && (m == "fan" || self.can(has))).ok_or_else(|| Error::Unsupported(format!("Panasonic: no mode {m}")))?;
            out["operationMode"] = json!(code);
            // Its own automatic mode would take over: the app turns it off as well.
            if self.code("iAuto") == 2 {
                out["iAuto"] = json!(1);
            }
        }
        if let Some(t) = params.get("setpoint").and_then(Value::as_f64) {
            out["temperatureSet"] = json!(((t * 2.0).round() / 2.0).clamp(SETPOINT_C.0, SETPOINT_C.1));
        }
        if let Some(v) = params.get("speed").and_then(Value::as_f64) {
            let speeds = self.speeds();
            let level = (v.clamp(0.0, 100.0) / 100.0 * speeds.len() as f64).ceil() as usize;
            let code = if level == 0 { Some(&0) } else { speeds.get(level - 1) };
            out["fanSpeed"] = json!(code.filter(|_| !speeds.is_empty()).ok_or_else(|| Error::Unsupported(SPEED.into()))?);
        }
        if out.as_object().is_some_and(Map::is_empty) {
            return Err(Error::Invalid("nothing to change".into()));
        }
        Ok(out)
    }
}

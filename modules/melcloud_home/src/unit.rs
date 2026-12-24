//! A unit of MELCloud Home: its state in the words of Breezone, and the fields of an order.

use breezone_module_sdk::{device, json, DeviceInfo, Error, Map, Result, State, Value};
use std::collections::BTreeMap;

const CLIMATE: &str = "climate.zone";
const SWITCH: &str = "generic.switch";
const NUMBER: &str = "generic.number";
const SENSOR: &str = "environment.sensor";

/// By name; some units tell the code of the older MELCloud instead.
const MODES: &[(&str, &str, &str)] = &[("Heat", "1", "heating"), ("Dry", "2", "dry"), ("Cool", "3", "cooling"), ("Fan", "7", "fan"), ("Automatic", "8", "auto")];
const SPEEDS: &[&str] = &["Auto", "One", "Two", "Three", "Four", "Five"];

const AIR_FIELDS: &[&str] =
    &["power", "operationMode", "setFanSpeed", "vaneHorizontalDirection", "vaneVerticalDirection", "setTemperature", "temperatureIncrementOverride", "inStandbyMode"];
const WATER_FIELDS: &[&str] = &[
    "power",
    "setTankWaterTemperature",
    "forcedHotWaterMode",
    "setTemperatureZone1",
    "setTemperatureZone2",
    "operationModeZone1",
    "operationModeZone2",
    "inStandbyMode",
    "setHeatFlowTemperatureZone1",
    "setCoolFlowTemperatureZone1",
    "setHeatFlowTemperatureZone2",
    "setCoolFlowTemperatureZone2",
];
/// The bounds of a zone of a heat pump: those the service tells are not reliable.
const ZONE_C: (f64, f64) = (10.0, 30.0);
const TANK_C: (f64, f64) = (40.0, 60.0);

pub const WHOLE: &str = "MELCloud: a zone cannot stop alone: use the switch of the heat pump, which also stops the hot water";
pub const FLOW: &str = "MELCloud: this zone follows the water temperature: it has no room setpoint";

#[derive(Clone, Debug)]
pub struct Unit {
    pub id: String,
    pub name: String,
    /// A heat pump (air to water), else an air conditioner.
    pub water: bool,
    pub connected: bool,
    pub caps: Value,
    pub settings: BTreeMap<String, String>,
}

/// The settings an order changes: the name in the settings, and the value.
pub type Changes = Vec<(String, Value)>;

pub fn text(v: &Value) -> Option<String> {
    match v {
        Value::String(s) => Some(s.clone()),
        Value::Bool(b) => Some(if *b { "True" } else { "False" }.into()),
        Value::Number(n) => Some(n.to_string()),
        _ => None,
    }
}

fn rounded(t: f64, step: f64, (min, max): (f64, f64)) -> f64 {
    ((t / step).round() * step).clamp(min, max.max(min))
}

fn put(s: &mut State, key: &str, v: Option<Value>) {
    if let Some(v) = v {
        s.insert(key.into(), v);
    }
}

impl Unit {
    pub fn from(v: &Value, water: bool, home: Option<&str>) -> Option<Unit> {
        let name = v["givenDisplayName"].as_str().filter(|n| !n.trim().is_empty()).unwrap_or(if water { "Pompe à chaleur" } else { "Climatiseur" });
        Some(Unit {
            id: v["id"].as_str()?.to_string(),
            name: home.map_or_else(|| name.to_string(), |h| format!("{h} · {name}")),
            water,
            connected: v["isConnected"] != false,
            caps: v["capabilities"].clone(),
            settings: v["settings"].as_array().into_iter().flatten().filter_map(|s| Some((s["name"].as_str()?.to_string(), text(&s["value"])?))).collect(),
        })
    }

    fn get(&self, name: &str) -> &str {
        self.settings.get(name).map_or("", String::as_str)
    }

    fn flag(&self, name: &str) -> bool {
        self.get(name).eq_ignore_ascii_case("true")
    }

    fn number(&self, name: &str) -> Option<f64> {
        self.get(name).parse::<f64>().ok().filter(|n| n.is_finite())
    }

    fn tank(&self) -> bool {
        self.caps["hasHotWater"].as_bool().unwrap_or_else(|| self.number("TankWaterTemperature").is_some())
    }

    fn zones(&self) -> &'static [u8] {
        if self.caps["hasZone2"] == true {
            &[1, 2]
        } else {
            &[1]
        }
    }

    /// Whether stopping a zone would stop something else too.
    fn shared(&self) -> bool {
        self.tank() || self.zones().len() > 1
    }

    fn tank_bounds(&self) -> (f64, f64) {
        let c = |k: &str, or: f64| self.caps[k].as_f64().filter(|t| (20.0..=80.0).contains(t)).unwrap_or(or);
        (c("minSetTankTemperature", TANK_C.0), c("maxSetTankTemperature", TANK_C.1))
    }

    fn speeds(&self) -> usize {
        self.caps["numberOfFanSpeeds"].as_u64().map_or(5, |n| n as usize).min(5)
    }

    fn mode(&self) -> &'static str {
        let m = self.get("OperationMode");
        MODES.iter().find(|(name, code, _)| *name == m || *code == m).map_or("auto", |(_, _, b)| b)
    }

    pub fn devices(&self) -> Vec<DeviceInfo> {
        let (id, name) = (&self.id, &self.name);
        if !self.water {
            return vec![device(id.clone(), CLIMATE, &["climate.zone@1"], name.clone())];
        }
        let zones = self.zones();
        let mut out: Vec<DeviceInfo> = zones
            .iter()
            .map(|z| device(format!("{id}/zone{z}"), CLIMATE, &["climate.zone@1"], if zones.len() > 1 { format!("{name} · zone {z}") } else { name.clone() }))
            .collect();
        if self.shared() {
            out.push(device(format!("{id}/power"), SWITCH, &["generic.switch@1"], format!("{name} · marche générale")));
        }
        if self.tank() {
            out.push(device(format!("{id}/tank"), SENSOR, &["environment.sensor@1"], format!("{name} · eau chaude")));
            out.push(device(format!("{id}/tank-setpoint"), NUMBER, &["generic.number@1"], format!("{name} · eau chaude voulue")));
            out.push(device(format!("{id}/hot-water-now"), SWITCH, &["generic.switch@1"], format!("{name} · eau chaude en priorité")));
        }
        if self.number("OutdoorTemperature").is_some() {
            out.push(device(format!("{id}/outdoor"), SENSOR, &["environment.sensor@1"], format!("{name} · extérieur")));
        }
        out
    }

    /// The states of its devices; none while it is out of reach.
    pub fn states(&self) -> Vec<(String, State)> {
        if !self.connected || self.settings.is_empty() {
            return vec![];
        }
        let id = &self.id;
        let one = |key: &str, v: Value| State::from_iter([(key.to_string(), v)]);
        if !self.water {
            return vec![(id.clone(), self.air())];
        }
        let mut out: Vec<(String, State)> = self.zones().iter().map(|z| (format!("{id}/zone{z}"), self.zone(*z))).collect();
        if self.shared() {
            out.push((format!("{id}/power"), one("on", json!(self.flag("Power")))));
        }
        if self.tank() {
            if let Some(t) = self.number("TankWaterTemperature") {
                out.push((format!("{id}/tank"), one("temperature", json!(t))));
            }
            if let Some(t) = self.number("SetTankWaterTemperature") {
                let (min, max) = self.tank_bounds();
                let s = json!({"value": t, "min": min, "max": max, "step": 1, "unit": "°C"});
                out.push((format!("{id}/tank-setpoint"), s.as_object().cloned().unwrap_or_default().into_iter().collect()));
            }
            out.push((format!("{id}/hot-water-now"), one("on", json!(self.flag("ForcedHotWaterMode")))));
        }
        if let Some(t) = self.number("OutdoorTemperature") {
            out.push((format!("{id}/outdoor"), one("temperature", json!(t))));
        }
        out
    }

    fn air(&self) -> State {
        let on = self.flag("Power");
        let mode = if on { self.mode() } else { "stop" };
        let mut s = State::new();
        s.insert("on".into(), json!(on));
        s.insert("mode".into(), json!(mode));
        s.insert("demand".into(), json!(on && mode != "fan"));
        put(&mut s, "room_temp", self.number("RoomTemperature").map(|t| json!(t)));
        put(&mut s, "setpoint", self.number("SetTemperature").map(|t| json!(t)));
        let told = self.get("SetFanSpeed");
        let level = SPEEDS.iter().position(|n| *n == told).or_else(|| told.parse::<usize>().ok()).filter(|l| *l <= self.speeds());
        put(&mut s, "speed", level.map(|l| json!(if l == 0 { 0 } else { l * 100 / self.speeds() })));
        s
    }

    fn zone(&self, z: u8) -> State {
        let on = self.flag("Power");
        let follows = self.get(&format!("OperationModeZone{z}"));
        let cools = follows.starts_with("Cool");
        let busy = !matches!(self.get("OperationMode"), "" | "Stop" | "HotWater" | "Standby" | "Defrost" | "Legionella" | "FreezeStat");
        let mut s = State::new();
        s.insert("on".into(), json!(on));
        s.insert(
            "mode".into(),
            json!(if !on {
                "stop"
            } else if cools {
                "cooling"
            } else {
                "heating"
            }),
        );
        s.insert("demand".into(), json!(on && busy));
        put(&mut s, "room_temp", self.number(&format!("RoomTemperatureZone{z}")).filter(|t| *t > -30.0).map(|t| json!(t)));
        if follows.ends_with("RoomTemperature") {
            put(&mut s, "setpoint", self.number(&format!("SetTemperatureZone{z}")).map(|t| json!(t)));
        }
        s
    }

    /// What an order for one of its devices changes.
    pub fn order(&self, part: &str, trait_name: &str, params: &State) -> Result<Changes> {
        let flag = || params.get("on").and_then(Value::as_bool).ok_or_else(|| Error::Invalid("`on` is required".into()));
        let change = |name: &str, v: Value| Ok(vec![(name.to_string(), v)]);
        match (part, trait_name) {
            ("", CLIMATE) if !self.water => self.order_air(params),
            ("zone1", CLIMATE) if self.water => self.order_zone(1, params),
            ("zone2", CLIMATE) if self.water && self.zones().contains(&2) => self.order_zone(2, params),
            ("power", SWITCH) if self.water => change("Power", json!(flag()?)),
            ("hot-water-now", SWITCH) if self.water && self.tank() => change("ForcedHotWaterMode", json!(flag()?)),
            ("tank-setpoint", NUMBER) if self.water && self.tank() => {
                let t = params.get("value").and_then(Value::as_f64).ok_or_else(|| Error::Invalid("`value` is required".into()))?;
                change("SetTankWaterTemperature", json!(rounded(t, 1.0, self.tank_bounds())))
            }
            _ => Err(Error::Unsupported(format!("{part}: {trait_name}"))),
        }
    }

    fn order_air(&self, params: &State) -> Result<Changes> {
        let mode = params.get("mode").and_then(Value::as_str);
        let on = params.get("on").and_then(Value::as_bool);
        if on == Some(false) || mode == Some("stop") {
            return Ok(vec![("Power".into(), json!(false))]);
        }
        let mut out: Changes = vec![];
        let target = mode.unwrap_or_else(|| self.mode());
        if let Some(m) = mode {
            let has = |k: &str| self.caps[k] != false;
            let known = MODES.iter().find(|(_, _, b)| *b == m).filter(|_| match m {
                "heating" => has("hasHeatOperationMode"),
                "cooling" => has("hasCoolOperationMode"),
                "dry" => has("hasDryOperationMode"),
                "auto" => has("hasAutoOperationMode"),
                _ => true,
            });
            let (name, ..) = known.ok_or_else(|| Error::Unsupported(format!("MELCloud: no mode {m}")))?;
            out.push(("Power".into(), json!(true)));
            out.push(("OperationMode".into(), json!(name)));
        } else if on == Some(true) {
            out.push(("Power".into(), json!(true)));
        }
        if let Some(t) = params.get("setpoint").and_then(Value::as_f64) {
            let (min, max) = match target {
                "heating" => ("minTempHeat", "maxTempHeat"),
                "auto" => ("minTempAutomatic", "maxTempAutomatic"),
                _ => ("minTempCoolDry", "maxTempCoolDry"),
            };
            let bounds = (self.caps[min].as_f64().unwrap_or(16.0), self.caps[max].as_f64().unwrap_or(31.0));
            let step = if self.caps["hasHalfDegreeIncrements"] == true { 0.5 } else { 1.0 };
            out.push(("SetTemperature".into(), json!(rounded(t, step, bounds))));
        }
        if let Some(v) = params.get("speed").and_then(Value::as_f64) {
            let n = self.speeds();
            let level = if v <= 0.0 { 0 } else { ((v.min(100.0) / 100.0 * n as f64).ceil() as usize).min(n) };
            if n == 0 || (level == 0 && self.caps["hasAutomaticFanSpeed"] == false) {
                return Err(Error::Unsupported("MELCloud: this unit does not have that fan speed".into()));
            }
            out.push(("SetFanSpeed".into(), json!(SPEEDS[level])));
        }
        if out.is_empty() {
            return Err(Error::Invalid("nothing to change".into()));
        }
        Ok(out)
    }

    fn order_zone(&self, z: u8, params: &State) -> Result<Changes> {
        let mode = params.get("mode").and_then(Value::as_str);
        let on = params.get("on").and_then(Value::as_bool);
        if on == Some(false) || mode == Some("stop") {
            return if self.shared() { Err(Error::Unsupported(WHOLE.into())) } else { Ok(vec![("Power".into(), json!(false))]) };
        }
        let asked = params.get("setpoint").and_then(Value::as_f64);
        if on.is_none() && mode.is_none() && asked.is_none() {
            return Err(Error::Invalid("nothing to change".into()));
        }
        let key = format!("OperationModeZone{z}");
        let mut follows = self.get(&key).to_string();
        let mut out: Changes = vec![];
        if on == Some(true) || mode.is_some() {
            out.push(("Power".into(), json!(true)));
        }
        if let Some(m) = mode {
            let (from, to) = match m {
                "heating" => ("Cool", "Heat"),
                "cooling" if self.get("HasCoolingMode").eq_ignore_ascii_case("true") || self.caps["hasCoolingMode"] == true => ("Heat", "Cool"),
                _ => return Err(Error::Unsupported(format!("MELCloud: no mode {m}"))),
            };
            // The zone keeps following the room or the water; a curve is only for heating.
            if let Some(what) = follows.strip_prefix(from).map(str::to_string) {
                follows = format!("{to}{}", if what == "Curve" { "RoomTemperature" } else { &what });
                out.push((key, json!(follows)));
            }
        }
        if let Some(t) = asked {
            if !follows.is_empty() && !follows.ends_with("RoomTemperature") {
                return Err(Error::Unsupported(FLOW.into()));
            }
            out.push((format!("SetTemperatureZone{z}"), json!(rounded(t, 0.5, ZONE_C))));
        }
        Ok(out)
    }

    /// Where an order goes, and its body: every field, null when it does not change.
    pub fn message(&self, changes: &Changes) -> (String, Value) {
        let (path, fields) = if self.water { ("atwunit", WATER_FIELDS) } else { ("ataunit", AIR_FIELDS) };
        let mut body: Map<String, Value> = fields.iter().map(|f| ((*f).to_string(), Value::Null)).collect();
        for (name, v) in changes {
            body.insert(format!("{}{}", name[..1].to_lowercase(), &name[1..]), v.clone());
        }
        (format!("/monitor/{path}/{}", self.id), Value::Object(body))
    }
}

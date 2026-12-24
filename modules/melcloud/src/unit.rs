//! A unit of MELCloud: its state in the words of Breezone, and the fields of an order.

use breezone_module_sdk::{device, json, DeviceInfo, Error, Map, Result, State, Value};

const CLIMATE: &str = "climate.zone";
const SWITCH: &str = "generic.switch";
const NUMBER: &str = "generic.number";
const SENSOR: &str = "environment.sensor";

const MODES: &[(i64, &str)] = &[(1, "heating"), (2, "dry"), (3, "cooling"), (7, "fan"), (8, "auto")];

/// What an order changes, as `EffectiveFlags` tells it.
const POWER: i64 = 0x01;
const MODE: i64 = 0x02;
const SETPOINT: i64 = 0x04;
const FAN: i64 = 0x08;
const ZONE_MODE: [i64; 2] = [0x08, 0x10];
const ZONE_SETPOINT: [i64; 2] = [0x0002_0000_0080, 0x0008_0000_0200];
const HOT_WATER_NOW: i64 = 0x1_0000;
const TANK_SETPOINT: i64 = 0x1_0000_0000_0020;

/// What a zone of a heat pump follows: the room or the water when heating, a curve, the same
/// when cooling.
const HEAT_ROOM: i64 = 0;
const HEAT_FLOW: i64 = 1;
const CURVE: i64 = 2;
const COOL_ROOM: i64 = 3;
const COOL_FLOW: i64 = 4;

const ZONE_C: (f64, f64) = (10.0, 30.0);
const TANK_MIN_C: f64 = 40.0;
/// What the service tells for a sensor that does not exist.
const ABSENT_C: f64 = -39.0;

pub const WHOLE: &str = "MELCloud: a zone cannot stop alone: use the switch of the heat pump, which also stops the hot water";
pub const FLOW: &str = "MELCloud: this zone follows the water temperature: it has no room setpoint";

#[derive(Clone, Debug)]
pub struct Unit {
    pub id: i64,
    pub building: i64,
    pub name: String,
    /// A heat pump (air to water), else an air conditioner.
    pub water: bool,
    pub state: Map<String, Value>,
}

/// The fields an order changes, and their flags.
#[derive(Default, Debug, PartialEq)]
pub struct Changes {
    pub flags: i64,
    pub fields: Vec<(String, Value)>,
}

impl Changes {
    fn set(&mut self, flag: i64, name: impl Into<String>, v: Value) {
        self.flags |= flag;
        self.fields.push((name.into(), v));
    }

    fn one(flag: i64, name: &str, v: Value) -> Result<Changes> {
        let mut c = Changes::default();
        c.set(flag, name, v);
        Ok(c)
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
    /// None for what is neither an air conditioner nor a heat pump (a ventilation unit).
    pub fn from(v: &Value, home: Option<&str>) -> Option<Unit> {
        let water = match v["Type"].as_i64().or(v["Device"]["DeviceType"].as_i64())? {
            0 => false,
            1 => true,
            _ => return None,
        };
        let mut state = v["Device"].as_object()?.clone();
        for k in ["Zone1Name", "Zone2Name"] {
            if v[k].is_string() {
                state.insert(k.into(), v[k].clone());
            }
        }
        let name = v["DeviceName"].as_str().filter(|n| !n.trim().is_empty()).unwrap_or(if water { "Pompe à chaleur" } else { "Climatiseur" });
        let name = home.map_or_else(|| name.to_string(), |h| format!("{h} · {name}"));
        Some(Unit { id: v["DeviceID"].as_i64()?, building: v["BuildingID"].as_i64()?, name, water, state })
    }

    /// Notes what the service answers to an order.
    pub fn settle(&mut self, v: &Value) {
        for (k, v) in v.as_object().into_iter().flatten().filter(|(_, v)| !v.is_null()) {
            // The list has another name for it.
            if k == "SetFanSpeed" {
                self.state.insert("FanSpeed".into(), v.clone());
                self.state.insert("AutomaticFanSpeed".into(), json!(v.as_f64() == Some(0.0)));
            }
            self.state.insert(k.clone(), v.clone());
        }
    }

    fn flag(&self, name: &str) -> bool {
        self.state.get(name).and_then(Value::as_bool).unwrap_or(false)
    }

    /// Not said to be missing.
    fn can(&self, name: &str) -> bool {
        self.state.get(name).and_then(Value::as_bool).unwrap_or(true)
    }

    fn number(&self, name: &str) -> Option<f64> {
        self.state.get(name).and_then(Value::as_f64)
    }

    fn code(&self, name: &str) -> i64 {
        self.number(name).map_or(-1, |n| n as i64)
    }

    fn celsius(&self, name: &str) -> Option<Value> {
        self.number(name).filter(|t| *t > ABSENT_C).map(|t| json!(t))
    }

    fn tank(&self) -> bool {
        self.flag("HasHotWaterTank")
    }

    fn zones(&self) -> Vec<usize> {
        let mut out = vec![];
        if self.can("HasThermostatZone1") {
            out.push(1);
        }
        if self.flag("HasZone2") && self.can("HasThermostatZone2") {
            out.push(2);
        }
        out
    }

    /// Whether the heat pump is more than one zone: stopping it stops something else too.
    fn shared(&self) -> bool {
        self.tank() || self.zones().len() != 1
    }

    fn tank_bounds(&self) -> (f64, f64) {
        (TANK_MIN_C, self.number("MaxTankTemperature").filter(|t| *t > TANK_MIN_C).unwrap_or(60.0))
    }

    fn speeds(&self) -> usize {
        self.number("NumberOfFanSpeeds").map_or(5, |n| n as usize)
    }

    pub fn devices(&self) -> Vec<DeviceInfo> {
        let (id, name) = (self.id, &self.name);
        if !self.water {
            return vec![device(id.to_string(), CLIMATE, &["climate.zone@1"], name.clone())];
        }
        let zones = self.zones();
        let zone_name = |z: usize| match self.state.get(&format!("Zone{z}Name")).and_then(Value::as_str).filter(|n| !n.trim().is_empty()) {
            _ if zones.len() == 1 => name.clone(),
            Some(n) => format!("{name} · {n}"),
            None => format!("{name} · zone {z}"),
        };
        let mut out: Vec<DeviceInfo> = zones.iter().map(|z| device(format!("{id}/zone{z}"), CLIMATE, &["climate.zone@1"], zone_name(*z))).collect();
        if self.shared() {
            out.push(device(format!("{id}/power"), SWITCH, &["generic.switch@1"], format!("{name} · marche générale")));
        }
        if self.tank() {
            out.push(device(format!("{id}/tank"), SENSOR, &["environment.sensor@1"], format!("{name} · eau chaude")));
            if self.can("CanSetTankTemperature") {
                out.push(device(format!("{id}/tank-setpoint"), NUMBER, &["generic.number@1"], format!("{name} · eau chaude voulue")));
            }
            out.push(device(format!("{id}/hot-water-now"), SWITCH, &["generic.switch@1"], format!("{name} · eau chaude en priorité")));
        }
        if self.celsius("OutdoorTemperature").is_some() {
            out.push(device(format!("{id}/outdoor"), SENSOR, &["environment.sensor@1"], format!("{name} · extérieur")));
        }
        out
    }

    /// The states of its devices; none while it is out of reach.
    pub fn states(&self) -> Vec<(String, State)> {
        if self.flag("Offline") || !self.state.contains_key("Power") {
            return vec![];
        }
        let id = self.id;
        let one = |key: &str, v: Value| State::from_iter([(key.to_string(), v)]);
        if !self.water {
            return vec![(id.to_string(), self.air())];
        }
        let mut out: Vec<(String, State)> = self.zones().into_iter().map(|z| (format!("{id}/zone{z}"), self.zone(z))).collect();
        if self.shared() {
            out.push((format!("{id}/power"), one("on", json!(self.flag("Power")))));
        }
        if self.tank() {
            if let Some(t) = self.celsius("TankWaterTemperature") {
                out.push((format!("{id}/tank"), one("temperature", t)));
            }
            if let Some(t) = self.celsius("SetTankWaterTemperature").filter(|_| self.can("CanSetTankTemperature")) {
                let (min, max) = self.tank_bounds();
                let s = json!({"value": t, "min": min, "max": max, "step": 1, "unit": "°C"});
                out.push((format!("{id}/tank-setpoint"), s.as_object().cloned().unwrap_or_default().into_iter().collect()));
            }
            out.push((format!("{id}/hot-water-now"), one("on", json!(self.flag("ForcedHotWaterMode")))));
        }
        if let Some(t) = self.celsius("OutdoorTemperature") {
            out.push((format!("{id}/outdoor"), one("temperature", t)));
        }
        out
    }

    fn mode(&self) -> &'static str {
        let code = self.code("OperationMode");
        MODES.iter().find(|(c, _)| *c == code).map_or("auto", |(_, m)| m)
    }

    fn air(&self) -> State {
        let on = self.flag("Power");
        let mode = if on { self.mode() } else { "stop" };
        let mut s = State::new();
        s.insert("on".into(), json!(on));
        s.insert("mode".into(), json!(mode));
        s.insert("demand".into(), json!(on && mode != "fan"));
        put(&mut s, "room_temp", self.celsius("RoomTemperature"));
        put(&mut s, "setpoint", self.celsius("SetTemperature"));
        let n = self.speeds();
        let level = if self.flag("AutomaticFanSpeed") { 0 } else { usize::try_from(self.code("FanSpeed")).unwrap_or(usize::MAX) };
        if n > 0 && level <= n {
            s.insert("speed".into(), json!(level * 100 / n));
        }
        s
    }

    fn zone(&self, z: usize) -> State {
        let on = self.flag("Power");
        let follows = self.code(&format!("OperationModeZone{z}"));
        let mut s = State::new();
        s.insert("on".into(), json!(on));
        s.insert(
            "mode".into(),
            json!(if !on {
                "stop"
            } else if matches!(follows, COOL_ROOM | COOL_FLOW) {
                "cooling"
            } else {
                "heating"
            }),
        );
        // 2 and 3: the zones, rather than the hot water, a defrost or a rest.
        s.insert("demand".into(), json!(on && matches!(self.code("OperationMode"), 2 | 3) && !self.flag(&format!("IdleZone{z}"))));
        put(&mut s, "room_temp", self.celsius(&format!("RoomTemperatureZone{z}")));
        if matches!(follows, HEAT_ROOM | COOL_ROOM) {
            put(&mut s, "setpoint", self.celsius(&format!("SetTemperatureZone{z}")));
        }
        s
    }

    /// What an order for one of its devices changes.
    pub fn order(&self, part: &str, trait_name: &str, params: &State) -> Result<Changes> {
        let flag = || params.get("on").and_then(Value::as_bool).ok_or_else(|| Error::Invalid("`on` is required".into()));
        match (part, trait_name) {
            ("", CLIMATE) if !self.water => self.order_air(params),
            ("zone1", CLIMATE) if self.water && self.zones().contains(&1) => self.order_zone(1, params),
            ("zone2", CLIMATE) if self.water && self.zones().contains(&2) => self.order_zone(2, params),
            ("power", SWITCH) if self.water => Changes::one(POWER, "Power", json!(flag()?)),
            ("hot-water-now", SWITCH) if self.water && self.tank() => Changes::one(HOT_WATER_NOW, "ForcedHotWaterMode", json!(flag()?)),
            ("tank-setpoint", NUMBER) if self.water && self.tank() => {
                let t = params.get("value").and_then(Value::as_f64).ok_or_else(|| Error::Invalid("`value` is required".into()))?;
                Changes::one(TANK_SETPOINT, "SetTankWaterTemperature", json!(rounded(t, 1.0, self.tank_bounds())))
            }
            _ => Err(Error::Unsupported(format!("{part}: {trait_name}"))),
        }
    }

    fn order_air(&self, params: &State) -> Result<Changes> {
        let mode = params.get("mode").and_then(Value::as_str);
        let on = params.get("on").and_then(Value::as_bool);
        if on == Some(false) || mode == Some("stop") {
            return Changes::one(POWER, "Power", json!(false));
        }
        let mut out = Changes::default();
        let target = mode.unwrap_or_else(|| self.mode());
        if let Some(m) = mode {
            let known = MODES.iter().find(|(_, b)| *b == m).filter(|_| match m {
                "heating" => self.can("CanHeat"),
                "cooling" => self.can("CanCool"),
                "dry" => self.can("CanDry"),
                "auto" => self.can("ModelSupportsAuto"),
                _ => true,
            });
            let (code, _) = known.ok_or_else(|| Error::Unsupported(format!("MELCloud: no mode {m}")))?;
            out.set(POWER, "Power", json!(true));
            out.set(MODE, "OperationMode", json!(code));
        } else if on == Some(true) {
            out.set(POWER, "Power", json!(true));
        }
        if let Some(t) = params.get("setpoint").and_then(Value::as_f64) {
            let (min, max) = match target {
                "heating" => ("MinTempHeat", "MaxTempHeat"),
                "auto" => ("MinTempAutomatic", "MaxTempAutomatic"),
                _ => ("MinTempCoolDry", "MaxTempCoolDry"),
            };
            let bounds = (self.number(min).unwrap_or(16.0), self.number(max).unwrap_or(31.0));
            let step = self.number("TemperatureIncrement").filter(|s| *s > 0.0).unwrap_or(0.5);
            out.set(SETPOINT, "SetTemperature", json!(rounded(t, step, bounds)));
        }
        if let Some(v) = params.get("speed").and_then(Value::as_f64) {
            let n = self.speeds();
            let level = if v <= 0.0 { 0 } else { ((v.min(100.0) / 100.0 * n as f64).ceil() as usize).min(n) };
            if n == 0 || (level == 0 && !self.can("HasAutomaticFanSpeed")) {
                return Err(Error::Unsupported("MELCloud: this unit does not have that fan speed".into()));
            }
            out.set(FAN, "SetFanSpeed", json!(level));
        }
        if out.fields.is_empty() {
            return Err(Error::Invalid("nothing to change".into()));
        }
        Ok(out)
    }

    fn order_zone(&self, z: usize, params: &State) -> Result<Changes> {
        let mode = params.get("mode").and_then(Value::as_str);
        let on = params.get("on").and_then(Value::as_bool);
        if on == Some(false) || mode == Some("stop") {
            return if self.shared() { Err(Error::Unsupported(WHOLE.into())) } else { Changes::one(POWER, "Power", json!(false)) };
        }
        let asked = params.get("setpoint").and_then(Value::as_f64);
        if on.is_none() && mode.is_none() && asked.is_none() {
            return Err(Error::Invalid("nothing to change".into()));
        }
        let key = format!("OperationModeZone{z}");
        let mut follows = self.code(&key);
        let mut out = Changes::default();
        if on == Some(true) || mode.is_some() {
            out.set(POWER, "Power", json!(true));
        }
        if let Some(m) = mode {
            // The zone keeps following the room or the water; a curve is only for heating.
            let to = match (m, follows) {
                ("heating", COOL_ROOM) => HEAT_ROOM,
                ("heating", COOL_FLOW) => HEAT_FLOW,
                ("heating", same) => same,
                ("cooling", _) if !self.flag("CanCool") => return Err(Error::Unsupported("MELCloud: no mode cooling".into())),
                ("cooling", HEAT_ROOM | CURVE) => COOL_ROOM,
                ("cooling", HEAT_FLOW) => COOL_FLOW,
                ("cooling", same) => same,
                _ => return Err(Error::Unsupported(format!("MELCloud: no mode {m}"))),
            };
            if to != follows {
                follows = to;
                out.set(ZONE_MODE[z - 1], key, json!(to));
            }
        }
        if let Some(t) = asked {
            if !matches!(follows, HEAT_ROOM | COOL_ROOM) {
                return Err(Error::Unsupported(FLOW.into()));
            }
            out.set(ZONE_SETPOINT[z - 1], format!("SetTemperatureZone{z}"), json!(rounded(t, 0.5, ZONE_C)));
        }
        Ok(out)
    }
}

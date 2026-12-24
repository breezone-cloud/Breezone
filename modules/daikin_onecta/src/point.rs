//! A management point of Onecta (a zone, a hot water tank) as Daikin writes it, its state in the
//! words of Breezone, and the characteristics to send.

use breezone_module_sdk::{device, json, DeviceInfo, Error, Result, State, Value};

const CLIMATE: &str = "climate.zone";
const SWITCH: &str = "generic.switch";
const NUMBER: &str = "generic.number";
const SENSOR: &str = "environment.sensor";

const MODES: &[(&str, &str)] =
    &[("heating", "heating"), ("cooling", "cooling"), ("auto", "auto"), ("dry", "dry"), ("fanOnly", "fan"), ("heatingDay", "heating"), ("heatingNight", "heating")];
const ROOM: &str = "roomTemperature";
const HOT_WATER: &str = "domesticHotWaterTemperature";
/// What a heat pump sends in its circuit, beside the room: the reference, the target, the name.
const WATER: &[(&str, &str, &str)] = &[("water", "leavingWaterTemperature", "température d'eau voulue"), ("offset", "leavingWaterOffset", "décalage de la loi d'eau")];

pub const NO_SETPOINT: &str = "Daikin Onecta: this mode has no setpoint to set";

/// A change to send: the characteristic, the path in it (empty: the whole of it), the value.
#[derive(Debug, PartialEq)]
pub struct Change {
    pub characteristic: &'static str,
    pub path: String,
    pub value: Value,
}

impl Change {
    fn new(characteristic: &'static str, path: impl Into<String>, value: Value) -> Change {
        Change { characteristic, path: path.into(), value }
    }

    pub fn body(&self) -> Value {
        if self.path.is_empty() {
            json!({"value": self.value})
        } else {
            json!({"value": self.value, "path": self.path})
        }
    }
}

#[derive(Clone, Debug)]
pub struct Point {
    pub gateway: String,
    pub id: String,
    pub name: String,
    pub connected: bool,
    /// As Daikin writes it, without its schedules and its history.
    pub v: Value,
}

/// The points of a gateway that Breezone knows.
pub fn points(gateway: &Value) -> Vec<Point> {
    let Some(id) = gateway["id"].as_str() else { return vec![] };
    let all: Vec<&Value> = gateway["managementPoints"].as_array().into_iter().flatten().collect();
    let named = |p: &Value| p["name"]["value"].as_str().map(str::trim).filter(|n| !n.is_empty()).map(str::to_string);
    let zones: Vec<&&Value> = all.iter().filter(|p| p["managementPointType"] == "climateControl" && p["operationMode"].is_object()).collect();
    let home =
        zones.iter().find_map(|p| named(p)).or_else(|| all.iter().find_map(|p| named(p).filter(|_| p["managementPointType"] == "gateway"))).unwrap_or_else(|| "Daikin".into());
    let mut out = vec![];
    for p in &all {
        let Some(point) = p["embeddedId"].as_str() else { continue };
        let name = match p["managementPointType"].as_str() {
            Some("climateControl") => match zones.iter().position(|z| z["embeddedId"] == p["embeddedId"]) {
                // An air purifier: neither mode nor temperature.
                None => continue,
                Some(0) => home.clone(),
                Some(n) => named(p).filter(|n| *n != home).unwrap_or_else(|| format!("{home} · zone {}", n + 1)),
            },
            Some("domesticHotWaterTank" | "domesticHotWaterFlowThrough") => format!("{home} · {}", named(p).filter(|n| *n != home).unwrap_or_else(|| "eau chaude".into())),
            _ => continue,
        };
        let mut v = (*p).clone();
        if let Some(o) = v.as_object_mut() {
            o.retain(|k, _| !matches!(k.as_str(), "schedule" | "consumptionData" | "holidayMode"));
        }
        out.push(Point { gateway: id.into(), id: point.into(), name, connected: gateway["isCloudConnectionUp"]["value"] == true, v });
    }
    out
}

impl Point {
    pub fn from(v: &Value) -> Option<Point> {
        let text = |k: &str| v[k].as_str().map(str::to_string);
        Some(Point { gateway: text("gateway")?, id: text("id")?, name: text("name")?, connected: v["connected"] == true, v: v["v"].clone() })
    }

    pub fn to_json(&self) -> Value {
        json!({"gateway": self.gateway, "id": self.id, "name": self.name, "connected": self.connected, "v": self.v})
    }

    pub fn reference(&self) -> String {
        format!("{}/{}", self.gateway, self.id)
    }

    fn zone(&self) -> bool {
        self.v["managementPointType"] == "climateControl"
    }

    fn settable(&self, key: &str) -> bool {
        self.v[key]["settable"] == true
    }

    /// Without this characteristic, the point cannot be off.
    fn on(&self) -> bool {
        self.v["onOffMode"]["value"] != "off"
    }

    /// The mode it has, as Daikin says it.
    fn native(&self) -> &str {
        self.v["operationMode"]["value"].as_str().unwrap_or("heating")
    }

    fn target(&self, mode: &str, what: &str) -> &Value {
        &self.v["temperatureControl"]["value"]["operationModes"][mode]["setpoints"][what]
    }

    fn sensed(&self, what: &str) -> Option<f64> {
        self.v["sensoryData"]["value"][what]["value"].as_f64()
    }

    /// Whether a target can be set, in one mode at least.
    fn sets(&self, what: &str) -> bool {
        self.v["temperatureControl"]["value"]["operationModes"].as_object().is_some_and(|m| m.values().any(|m| m["setpoints"][what]["settable"] == true))
    }

    fn fan(&self, mode: &str) -> &Value {
        &self.v["fanControl"]["value"]["operationModes"][mode]["fanSpeed"]
    }

    /// The speeds of a mode, the slowest first: « quiet » (none), then the fixed ones.
    fn speeds(&self, mode: &str) -> Vec<Option<i64>> {
        let fan = self.fan(mode);
        let has = |m: &str| fan["currentMode"]["values"].as_array().is_some_and(|v| v.iter().any(|x| x == m));
        let mut out = if has("quiet") { vec![None] } else { vec![] };
        let fixed = &fan["modes"]["fixed"];
        if let (true, Some(min), Some(max)) = (has("fixed"), fixed["minValue"].as_i64(), fixed["maxValue"].as_i64()) {
            out.extend((min..=max.min(min + 20)).map(Some));
        }
        out
    }

    pub fn devices(&self) -> Vec<DeviceInfo> {
        let (r, name) = (self.reference(), &self.name);
        let mut out = vec![];
        if self.zone() {
            out.push(device(r.clone(), CLIMATE, &["climate.zone@1"], name.clone()));
            for (part, _, label) in WATER.iter().filter(|(_, what, _)| self.sets(what)) {
                out.push(device(format!("{r}/{part}"), NUMBER, &["generic.number@1"], format!("{name} · {label}")));
            }
            if self.sensed("outdoorTemperature").is_some() {
                out.push(device(format!("{r}/outdoor"), SENSOR, &["environment.sensor@1"], format!("{name} · extérieur")));
            }
            return out;
        }
        if self.settable("onOffMode") {
            out.push(device(r.clone(), SWITCH, &["generic.switch@1"], name.clone()));
        }
        if self.sensed("tankTemperature").is_some() {
            out.push(device(format!("{r}/tank"), SENSOR, &["environment.sensor@1"], format!("{name} · température")));
        }
        if self.sets(HOT_WATER) {
            out.push(device(format!("{r}/setpoint"), NUMBER, &["generic.number@1"], format!("{name} · température voulue")));
        }
        if self.settable("powerfulMode") {
            out.push(device(format!("{r}/boost"), SWITCH, &["generic.switch@1"], format!("{name} · chauffe rapide")));
        }
        out
    }

    fn number(&self, what: &str) -> Option<State> {
        let t = self.target(self.native(), what);
        let s =
            json!({"value": t["value"].as_f64()?, "min": t["minValue"].as_f64()?, "max": t["maxValue"].as_f64()?, "step": t["stepValue"].as_f64().unwrap_or(1.0), "unit": "°C"});
        Some(s.as_object()?.clone().into_iter().collect())
    }

    /// The states of its devices; none while it is out of reach.
    pub fn states(&self) -> Vec<(String, State)> {
        if !self.connected {
            return vec![];
        }
        let r = self.reference();
        let one = |key: &str, v: Value| State::from_iter([(key.to_string(), v)]);
        let mut out = vec![];
        if self.zone() {
            out.push((r.clone(), self.climate()));
            out.extend(WATER.iter().filter(|(_, what, _)| self.sets(what)).filter_map(|(part, what, _)| Some((format!("{r}/{part}"), self.number(what)?))));
            out.extend(self.sensed("outdoorTemperature").map(|t| (format!("{r}/outdoor"), one("temperature", json!(t)))));
            return out;
        }
        if self.settable("onOffMode") {
            out.push((r.clone(), one("on", json!(self.on()))));
        }
        out.extend(self.sensed("tankTemperature").map(|t| (format!("{r}/tank"), one("temperature", json!(t)))));
        if self.sets(HOT_WATER) {
            out.extend(self.number(HOT_WATER).map(|s| (format!("{r}/setpoint"), s)));
        }
        if self.settable("powerfulMode") {
            out.push((format!("{r}/boost"), one("on", json!(self.v["powerfulMode"]["value"] == "on"))));
        }
        out
    }

    fn climate(&self) -> State {
        let on = self.on();
        let native = self.native();
        // « humidification » is not a mode of Breezone: none is told.
        let mode = if on { MODES.iter().find(|(d, _)| *d == native).map(|(_, b)| *b) } else { Some("stop") };
        let mut s = State::new();
        s.insert("on".into(), json!(on));
        s.insert("demand".into(), json!(on && mode != Some("fan")));
        let mut put = |k: &str, v: Option<Value>| {
            if let Some(v) = v {
                s.insert(k.into(), v);
            }
        };
        put("mode", mode.map(|m| json!(m)));
        put("room_temp", self.sensed(ROOM).map(|t| json!(t)));
        put("humidity", self.sensed("roomHumidity").map(|h| json!(h.round() as i64)));
        put("setpoint", self.target(native, ROOM)["value"].as_f64().map(|t| json!(t)));
        let fan = self.fan(native);
        let speeds = self.speeds(native);
        let level = match fan["currentMode"]["value"].as_str() {
            Some("auto") => Some(0),
            Some("quiet") => speeds.iter().position(Option::is_none).map(|i| i + 1),
            Some("fixed") => speeds.iter().position(|l| l.is_some() && *l == fan["modes"]["fixed"]["value"].as_i64()).map(|i| i + 1),
            _ => None,
        };
        put("speed", level.map(|l| json!(if l == 0 { 0 } else { l * 100 / speeds.len() })));
        s
    }

    /// The changes an order for one of its devices takes, all checked before the first is sent.
    pub fn order(&self, part: &str, trait_name: &str, params: &State) -> Result<Vec<Change>> {
        let flag = || {
            let on = params.get("on").and_then(Value::as_bool).ok_or_else(|| Error::Invalid("`on` is required".into()))?;
            Ok::<Value, Error>(json!(if on { "on" } else { "off" }))
        };
        let value = || params.get("value").and_then(Value::as_f64).ok_or_else(|| Error::Invalid("`value` is required".into()));
        match (part, trait_name) {
            ("", CLIMATE) if self.zone() => self.order_climate(params),
            ("", SWITCH) if !self.zone() && self.settable("onOffMode") => Ok(vec![Change::new("onOffMode", "", flag()?)]),
            ("boost", SWITCH) if self.settable("powerfulMode") => Ok(vec![Change::new("powerfulMode", "", flag()?)]),
            ("setpoint", NUMBER) if !self.zone() => Ok(vec![self.setpoint(self.native(), HOT_WATER, value()?)?]),
            (_, NUMBER) => {
                let (_, what, _) = WATER.iter().find(|(p, ..)| *p == part && self.zone()).ok_or_else(|| Error::Unsupported(part.to_string()))?;
                Ok(vec![self.setpoint(self.native(), what, value()?)?])
            }
            _ => Err(Error::Unsupported(format!("{part}: {trait_name}"))),
        }
    }

    fn setpoint(&self, mode: &str, what: &str, asked: f64) -> Result<Change> {
        let t = self.target(mode, what);
        if t["settable"] != true {
            return Err(Error::Unsupported(NO_SETPOINT.into()));
        }
        let step = t["stepValue"].as_f64().filter(|s| *s > 0.0).unwrap_or(0.5);
        let (min, max) = (t["minValue"].as_f64().unwrap_or(asked), t["maxValue"].as_f64().unwrap_or(asked));
        let to = ((asked / step).round() * step).clamp(min, max.max(min));
        Ok(Change::new("temperatureControl", format!("/operationModes/{mode}/setpoints/{what}"), json!((to * 10.0).round() / 10.0)))
    }

    fn order_climate(&self, params: &State) -> Result<Vec<Change>> {
        let mode = params.get("mode").and_then(Value::as_str);
        let on = params.get("on").and_then(Value::as_bool);
        let power = |to: &str| {
            if self.settable("onOffMode") {
                Ok(Change::new("onOffMode", "", json!(to)))
            } else {
                Err(Error::Unsupported("Daikin Onecta: this zone cannot be turned on or off".into()))
            }
        };
        if on == Some(false) || mode == Some("stop") {
            return Ok(vec![power("off")?]);
        }
        let mut out = vec![];
        // What was read may be minutes old: what is asked is sent, even when it seems to be so.
        if (on == Some(true) || mode.is_some()) && (self.v["onOffMode"].is_object() || on == Some(true)) {
            out.push(power("on")?);
        }
        let mut native = self.native();
        if let Some(m) = mode {
            let known: Vec<&str> = self.v["operationMode"]["values"].as_array().into_iter().flatten().filter_map(Value::as_str).collect();
            let same = |d: &str| MODES.iter().any(|(n, b)| *n == d && *b == m);
            if !same(native) || known.contains(&native) {
                native = known
                    .iter()
                    .copied()
                    .find(|k| *k == native && same(k))
                    .or_else(|| known.iter().copied().find(|k| same(k)))
                    .ok_or_else(|| Error::Unsupported(format!("Daikin Onecta: no mode {m}")))?;
            }
            if self.settable("operationMode") {
                out.push(Change::new("operationMode", "", json!(native)));
            } else if native != self.native() {
                return Err(Error::Unsupported(format!("Daikin Onecta: no mode {m}")));
            }
        }
        if let Some(t) = params.get("setpoint").and_then(Value::as_f64) {
            out.push(self.setpoint(native, ROOM, t)?);
        }
        if let Some(v) = params.get("speed").and_then(Value::as_f64) {
            let path = format!("/operationModes/{native}/fanSpeed");
            let current = &self.fan(native)["currentMode"];
            let speeds = self.speeds(native);
            let auto = current["values"].as_array().is_some_and(|a| a.iter().any(|x| x == "auto"));
            if current["settable"] != true || (v <= 0.0 && !auto) || (v > 0.0 && speeds.is_empty()) {
                return Err(Error::Unsupported("Daikin Onecta: this mode does not have that fan speed".into()));
            }
            let to = if v <= 0.0 { "auto" } else { "fixed" };
            let level = speeds.get(((v.clamp(0.0, 100.0) / 100.0 * speeds.len() as f64).ceil() as usize).max(1) - 1).copied().flatten();
            let to = if v > 0.0 && level.is_none() { "quiet" } else { to };
            out.push(Change::new("fanControl", format!("{path}/currentMode"), json!(to)));
            if let Some(l) = level.filter(|_| v > 0.0) {
                out.push(Change::new("fanControl", format!("{path}/modes/fixed"), json!(l)));
            }
        }
        if out.is_empty() {
            return Err(Error::Invalid("nothing to change".into()));
        }
        Ok(out)
    }

    /// Notes a change that Daikin took.
    pub fn settle(&mut self, c: &Change) {
        let mut at = &mut self.v[c.characteristic];
        if !c.path.is_empty() {
            at = &mut at["value"];
        }
        for k in c.path.split('/').filter(|k| !k.is_empty()) {
            at = &mut at[k];
        }
        at["value"] = c.value.clone();
    }
}

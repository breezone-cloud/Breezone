//! One appliance: what its features tell, and what they take.

use breezone_module_sdk::{device, json, serde_json, DeviceInfo, Error, Result, State, Value};

const CLIMATE: &str = "climate.zone@1";
const SWITCH: &str = "generic.switch@1";
const NUMBER: &str = "generic.number@1";
const SELECT: &str = "generic.select@1";
const SENSOR: &str = "generic.sensor@1";
const AIR: &str = "environment.sensor@1";

const DHW: &str = "heating.dhw.temperature.main";
const DHW_MODE: &str = "heating.dhw.operating.modes.active";
const CHARGE: &str = "heating.dhw.oneTimeCharge";
const VENT_MODE: &str = "ventilation.operating.modes.active";
const VENT_LEVEL: &str = "ventilation.operating.modes.permanent";

/// The words of Viessmann a list shows.
const WORDS: &[(&str, &str)] = &[
    ("off", "Arrêt"),
    ("eco", "Éco"),
    ("efficient", "Économique"),
    ("efficientWithMinComfort", "Économique, confort minimal"),
    ("balanced", "Équilibré"),
    ("comfort", "Confort"),
    ("permanent", "Vitesse fixe"),
    ("ventilation", "Programme"),
    ("sensorDriven", "Selon les sondes"),
    ("sensorOverride", "Programme et sondes"),
    ("standby", "Veille"),
    ("standard", "Standard"),
    ("levelOne", "Vitesse 1"),
    ("levelTwo", "Vitesse 2"),
    ("levelThree", "Vitesse 3"),
    ("levelFour", "Vitesse 4"),
];

/// Reference, label, feature, unit of the plain measures.
const MEASURES: &[(&str, &str, &str, &str)] = &[
    ("supply", "départ", "heating.boiler.sensors.temperature.commonSupply", "°C"),
    ("boiler", "chaudière", "heating.boiler.sensors.temperature.main", "°C"),
    ("return", "retour", "heating.sensors.temperature.return", "°C"),
    ("primary", "circuit primaire", "heating.primaryCircuit.sensors.temperature.supply", "°C"),
    ("secondary", "circuit secondaire", "heating.secondaryCircuit.sensors.temperature.supply", "°C"),
    ("buffer", "ballon tampon", "heating.bufferCylinder.sensors.temperature.main", "°C"),
    ("pressure", "pression", "heating.sensors.pressure.supply", "bar"),
    ("modulation", "modulation", "heating.burners.0.modulation", "%"),
    ("flow", "débit d'air", "ventilation.volumeFlow.current.input", "m³/h"),
];

/// Reference, label, and the two features that count a day.
const DAYS: &[(&str, &str, &str, &str)] = &[
    ("gas_heating", "gaz du chauffage aujourd'hui", "heating.gas.consumption.summary.heating", "heating.gas.consumption.heating"),
    ("gas_dhw", "gaz de l'eau chaude aujourd'hui", "heating.gas.consumption.summary.dhw", "heating.gas.consumption.dhw"),
    ("power_heating", "électricité du chauffage aujourd'hui", "heating.power.consumption.summary.heating", "heating.power.consumption.heating"),
    ("power_dhw", "électricité de l'eau chaude aujourd'hui", "heating.power.consumption.summary.dhw", "heating.power.consumption.dhw"),
];

/// An appliance behind a gateway, with its features by name.
pub struct Unit {
    pub site: String,
    pub gateway: String,
    pub id: String,
    pub name: String,
    pub features: serde_json::Map<String, Value>,
}

/// A command to send: feature, command, parameters.
#[derive(Debug, PartialEq)]
pub struct Order(pub String, pub &'static str, pub Value);

fn word(w: &str) -> String {
    WORDS.iter().find(|(k, _)| *k == w).map_or(w, |(_, fr)| fr).to_string()
}

fn state(pairs: &[(&str, Value)]) -> State {
    pairs.iter().filter(|(_, v)| !v.is_null()).map(|(k, v)| (k.to_string(), v.clone())).collect()
}

fn yes(on: bool) -> State {
    state(&[("code", json!(if on { "yes" } else { "no" }))])
}

/// What a circuit does for a mode of Viessmann.
fn mode_of(mode: &str) -> Option<&'static str> {
    Some(match mode {
        // Hot water only: the circuit does not heat.
        "standby" | "dhw" => "stop",
        "heating" | "dhwAndHeating" | "forcedNormal" | "forcedReduced" => "heating",
        "cooling" => "cooling",
        "heatingCooling" | "dhwAndHeatingCooling" => "auto",
        _ => return None,
    })
}

/// The modes of Viessmann for one of Breezone: the first the circuit takes is sent. Off keeps the
/// hot water when it can.
fn modes_for(mode: &str) -> &'static [&'static str] {
    match mode {
        "stop" => &["dhw", "standby"],
        "heating" => &["dhwAndHeating", "heating"],
        "cooling" => &["cooling"],
        "auto" => &["dhwAndHeatingCooling", "heatingCooling"],
        _ => &[],
    }
}

fn within(value: f64, limits: &Value) -> f64 {
    let (min, max) = (limits["min"].as_f64(), limits["max"].as_f64());
    let step = limits["stepping"].as_f64().filter(|s| *s > 0.0);
    let v = step.map_or(value, |s| min.unwrap_or(0.0) + ((value - min.unwrap_or(0.0)) / s).round() * s);
    let v = max.map_or(v, |m| v.min(m));
    (min.map_or(v, |m| v.max(m)) * 100.0).round() / 100.0
}

impl Unit {
    pub fn reference(&self) -> String {
        format!("{}/{}", self.gateway, self.id)
    }

    fn property(&self, feature: &str, key: &str) -> &Value {
        self.features.get(feature).map_or(&Value::Null, |f| &f["properties"][key]["value"])
    }

    fn number(&self, feature: &str) -> Option<f64> {
        self.property(feature, "value").as_f64()
    }

    fn value(&self, feature: &str) -> Option<&str> {
        self.property(feature, "value").as_str()
    }

    fn flag(&self, feature: &str) -> Option<bool> {
        self.property(feature, "active").as_bool()
    }

    fn limits(&self, feature: &str, command: &str, param: &str) -> Option<&Value> {
        let c = &self.features.get(feature)?["commands"][command];
        (c.is_object() && c["isExecutable"] != false).then(|| &c["params"][param]["constraints"])
    }

    /// What a list takes, when there is a choice.
    fn choices(&self, feature: &str, command: &str, param: &str) -> Vec<String> {
        let list = self.limits(feature, command, param).and_then(|l| l["enum"].as_array());
        list.into_iter().flatten().filter_map(|v| v.as_str().map(str::to_string)).collect()
    }

    /// In W or kWh, whatever Viessmann tells it in.
    fn energy(&self, feature: &str, key: &str) -> Option<f64> {
        let p = &self.features.get(feature)?["properties"][key];
        let v = p["value"].as_f64()?;
        Some(match p["unit"].as_str().unwrap_or_default() {
            "kilowatt" => v * 1000.0,
            "wattHour" => v / 1000.0,
            _ => v,
        })
    }

    fn circuits(&self) -> Vec<String> {
        match self.property("heating.circuits", "enabled").as_array() {
            Some(list) => list.iter().map(|v| v.as_str().map_or_else(|| v.to_string(), str::to_string)).collect(),
            None => (0..4).map(|n| n.to_string()).filter(|n| self.features.contains_key(&format!("heating.circuits.{n}"))).collect(),
        }
    }

    fn rooms(&self) -> Vec<String> {
        (0..30).map(|n| n.to_string()).filter(|n| self.number(&format!("rooms.{n}.sensors.temperature")).is_some()).collect()
    }

    /// The program that heats a circuit now, when its temperature can be told.
    fn program(&self, circuit: &str) -> Option<String> {
        let base = format!("heating.circuits.{circuit}.operating.programs");
        let active = self.value(&format!("{base}.active"))?;
        let feature = format!("{base}.{active}");
        self.property(&feature, "temperature").is_number().then_some(feature)
    }

    /// Something burns or a compressor runs, for the heating.
    fn runs(&self) -> Option<bool> {
        let mut any = None;
        for kind in ["burners", "compressors"] {
            for n in 0..4 {
                if let Some(on) = self.flag(&format!("heating.{kind}.{n}")) {
                    any = Some(any.unwrap_or(false) || on);
                }
            }
        }
        any
    }

    fn today(&self, summary: &str, days: &str) -> Option<(f64, &'static str)> {
        let of = |feature: &str, key: &str| -> Option<(f64, String)> {
            let p = &self.features.get(feature)?["properties"][key];
            let v = p["value"].as_f64().or_else(|| p["value"][0].as_f64())?;
            Some((v, p["unit"].as_str().unwrap_or_default().to_string()))
        };
        let (v, unit) = of(summary, "currentDay").or_else(|| of(days, "day"))?;
        Some((v, if unit == "cubicMeter" { "m³" } else { "kWh" }))
    }

    fn tank(&self) -> Option<f64> {
        ["heating.dhw.sensors.temperature.dhwCylinder", "heating.dhw.sensors.temperature.hotWaterStorage"].iter().find_map(|f| self.number(f))
    }

    /// Its parts, with their traits, their names and what they tell.
    pub fn parts(&self) -> Vec<(DeviceInfo, State)> {
        let r = self.reference();
        let mut out = vec![];
        let mut add = |part: &str, kind: &str, traits: &[&str], label: &str, s: State| {
            let name = if label.is_empty() { self.name.clone() } else { format!("{} – {label}", self.name) };
            out.push((device(format!("{r}/{part}"), kind, traits, name), s));
        };
        self.heating(&mut add);
        self.hot_water(&mut add);
        self.air(&mut add);
        self.energy_parts(&mut add);
        out
    }

    fn heating(&self, add: &mut impl FnMut(&str, &str, &[&str], &str, State)) {
        let circuits = self.circuits();
        for n in &circuits {
            let base = format!("heating.circuits.{n}");
            let Some(mode) = self.value(&format!("{base}.operating.modes.active")).and_then(mode_of) else { continue };
            let name = self.property(&base, "name").as_str().filter(|n| !n.trim().is_empty()).map(str::to_string);
            let label = name.unwrap_or_else(|| if circuits.len() > 1 { format!("chauffage {}", n.parse::<u32>().unwrap_or(0) + 1) } else { "chauffage".into() });
            let on = mode != "stop";
            let s = state(&[
                ("on", json!(on)),
                ("mode", json!(mode)),
                ("demand", json!(on && self.property(&format!("{base}.circulation.pump"), "status").as_str().map_or(self.runs() == Some(true), |p| p == "on"))),
                ("setpoint", json!(self.program(n).and_then(|p| self.property(&p, "temperature").as_f64()))),
                ("room_temp", json!(self.number(&format!("{base}.sensors.temperature.room")))),
            ]);
            add(&format!("circuit/{n}"), "climate.zone", &[CLIMATE], &label, s);
        }
        if let Some(v) = self.number("trv.temperature") {
            // Its lowest setpoint is its frost guard: a valve has no other way to be off.
            let low = self.limits("trv.temperature", "setTargetTemperature", "temperature").and_then(|l| l["min"].as_f64()).unwrap_or(8.0);
            let on = v > low;
            let s = state(&[
                ("on", json!(on)),
                ("mode", json!(if on { "heating" } else { "stop" })),
                ("setpoint", json!(v)),
                ("demand", json!(on && self.property("trv.valve.position", "position").as_f64().unwrap_or(0.0) > 0.0)),
                ("room_temp", json!(self.number("device.sensors.temperature"))),
                ("battery", json!(self.property("device.power.battery", "level").as_f64())),
            ]);
            add("valve", "climate.zone", &[CLIMATE], "", s);
        } else if let Some(t) = self.number("device.sensors.temperature") {
            let s = state(&[
                ("temperature", json!(t)),
                ("humidity", json!(self.number("device.sensors.humidity"))),
                ("battery", json!(self.property("device.power.battery", "level").as_f64())),
            ]);
            add("sensor", "sensor", &[AIR], "", s);
        }
        for n in self.rooms() {
            let base = format!("rooms.{n}");
            let s = state(&[
                ("temperature", json!(self.number(&format!("{base}.sensors.temperature")))),
                ("humidity", json!(self.number(&format!("{base}.sensors.humidity")))),
                ("co2", json!(self.property(&format!("{base}.co2"), "concentration").as_f64())),
            ]);
            add(&format!("room/{n}"), "sensor", &[AIR], &format!("pièce {}", n.parse::<u32>().unwrap_or(0) + 1), s);
        }
        if let Some(t) = self.number("heating.sensors.temperature.outside") {
            add("outside", "sensor", &[AIR], "extérieur", state(&[("temperature", json!(t))]));
        }
        if let Some(on) = self.runs() {
            add("runs", "sensor", &[SENSOR], "en marche", yes(on));
        }
        for (part, label, feature, unit) in MEASURES {
            if let Some(v) = self.number(feature) {
                add(part, "sensor", &[SENSOR], label, state(&[("value", json!(v)), ("unit", json!(unit))]));
            }
        }
        for (part, label, summary, days) in DAYS {
            if let Some((v, unit)) = self.today(summary, days) {
                add(part, "sensor", &[SENSOR], label, state(&[("value", json!(v)), ("unit", json!(unit))]));
            }
        }
    }

    fn hot_water(&self, add: &mut impl FnMut(&str, &str, &[&str], &str, State)) {
        if self.flag("heating.dhw") == Some(false) {
            return;
        }
        if let Some(t) = self.tank() {
            add("dhw", "sensor", &[AIR], "eau chaude", state(&[("temperature", json!(t))]));
        }
        if let (Some(v), Some(l)) = (self.number(DHW), self.limits(DHW, "setTargetTemperature", "temperature")) {
            let s = state(&[
                ("value", json!(v)),
                ("unit", json!("°C")),
                ("min", json!(l["min"].as_f64().unwrap_or(10.0))),
                ("max", json!(l["max"].as_f64().unwrap_or(60.0))),
                ("step", json!(l["stepping"].as_f64().unwrap_or(1.0))),
            ]);
            add("dhw_setpoint", "generic.number", &[NUMBER], "eau chaude, température voulue", s);
        }
        self.list(add, "dhw_mode", "eau chaude, mode", DHW_MODE, self.value(DHW_MODE), "setMode", "mode");
        if let (Some(on), true) = (self.flag(CHARGE), self.limits(CHARGE, "activate", "").is_some()) {
            add("dhw_boost", "generic.switch", &[SWITCH], "eau chaude, chauffe rapide", state(&[("on", json!(on))]));
        }
    }

    #[allow(clippy::too_many_arguments, reason = "one option of the appliance, said in one place")]
    fn list(&self, add: &mut impl FnMut(&str, &str, &[&str], &str, State), part: &str, label: &str, feature: &str, now: Option<&str>, command: &str, param: &str) {
        let choices = self.choices(feature, command, param);
        if let (Some(now), true) = (now, choices.len() > 1) {
            let options: Vec<String> = choices.iter().map(|c| word(c)).collect();
            add(part, "generic.select", &[SELECT], label, state(&[("value", json!(word(now))), ("options", json!(options))]));
        }
    }

    fn air(&self, add: &mut impl FnMut(&str, &str, &[&str], &str, State)) {
        self.list(add, "vent_mode", "ventilation", VENT_MODE, self.value(VENT_MODE), "setMode", "mode");
        let level = self.property("ventilation.operating.state", "level").as_str();
        self.list(add, "vent_level", "vitesse", VENT_LEVEL, level, "setLevel", "level");
        for (part, label, place) in [("vent_in", "air soufflé", "supply"), ("vent_out", "air extrait", "extract")] {
            let t = self.number(&format!("ventilation.sensors.temperature.{place}"));
            if t.is_some() {
                let s = state(&[("temperature", json!(t)), ("humidity", json!(self.number(&format!("ventilation.sensors.humidity.{place}"))))]);
                add(part, "sensor", &[AIR], label, s);
            }
        }
    }

    fn energy_parts(&self, add: &mut impl FnMut(&str, &str, &[&str], &str, State)) {
        const POWER: &str = "energy.power@1";
        if let Some(soc) = self.number("ess.stateOfCharge") {
            let power = self.energy("ess.power", "value").unwrap_or(0.0).abs();
            let (status, power) = match self.value("ess.operationState") {
                Some("charge") => ("charging", power),
                Some("discharge") => ("discharging", -power),
                _ => ("idle", 0.0),
            };
            let s = state(&[("soc", json!(soc.round() as i64)), ("status", json!(status)), ("power", json!(power))]);
            add("battery", "energy.battery", &["energy.battery@1", POWER], "batterie", s);
        }
        if let (Some(power), Some(energy)) = (self.energy("pcc.transfer.power.exchange", "value"), self.energy("pcc.transfer.consumption.total", "value")) {
            let s = state(&[("power", json!(power)), ("energy_in", json!(energy)), ("energy_out", json!(self.energy("pcc.transfer.feedIn.total", "value")))]);
            add("grid", "energy.meter", &[POWER, "energy.meter@1"], "réseau", s);
        }
        let day = self.energy("photovoltaic.production.cumulated", "currentDay");
        if let (Some(power), Some(day)) = (self.energy("photovoltaic.production.current", "value"), day) {
            let total = self.energy("photovoltaic.production.cumulated", "lifeCycle");
            let s = state(&[("power", json!(power)), ("energy_today", json!(day)), ("energy_total", json!(total)), ("panels", json!(0))]);
            add("solar", "solar.inverter", &[POWER, "solar.inverter@1"], "production solaire", s);
        }
    }

    /// What to send for an order on one of its parts.
    pub fn order(&self, part: &str, params: &State) -> Result<Vec<Order>> {
        let refused = || Error::Invalid("this device does not take this order".into());
        let number = |k: &str| params.get(k).and_then(Value::as_f64);
        let on = params.get("on").and_then(Value::as_bool);
        let one = |feature: &str, command: &'static str, v: Value| Ok(vec![Order(feature.into(), command, v)]);
        let choice = |feature: &str, command: &'static str, param: &str| {
            let wanted = params.get("value").and_then(Value::as_str).unwrap_or_default();
            let raw = self.choices(feature, command, param).into_iter().find(|c| word(c) == wanted).ok_or_else(refused)?;
            one(feature, command, json!({ param: raw }))
        };
        match part {
            "dhw_setpoint" => {
                let l = self.limits(DHW, "setTargetTemperature", "temperature").ok_or_else(refused)?;
                one(DHW, "setTargetTemperature", json!({"temperature": within(number("value").ok_or_else(refused)?, l)}))
            }
            "dhw_mode" => choice(DHW_MODE, "setMode", "mode"),
            "dhw_boost" => one(CHARGE, if on.ok_or_else(refused)? { "activate" } else { "deactivate" }, json!({})),
            "vent_mode" => choice(VENT_MODE, "setMode", "mode"),
            "vent_level" => choice(VENT_LEVEL, "setLevel", "level"),
            "valve" => {
                let l = self.limits("trv.temperature", "setTargetTemperature", "temperature").ok_or_else(refused)?;
                let off = on == Some(false) || params.get("mode").is_some_and(|m| m == "stop");
                let low = l["min"].as_f64().unwrap_or(8.0);
                let wanted = number("setpoint").or(number("heat_setpoint"));
                let now = self.number("trv.temperature").unwrap_or(low);
                // Switched on again without a temperature: a mild one.
                let v = if off { low } else { wanted.unwrap_or(if now > low { now } else { 19.0 }) };
                one("trv.temperature", "setTargetTemperature", json!({"temperature": within(v, l)}))
            }
            _ => {
                let n = part.strip_prefix("circuit/").filter(|n| self.circuits().iter().any(|c| c == n)).ok_or_else(refused)?;
                self.order_circuit(n, params)
            }
        }
    }

    fn order_circuit(&self, n: &str, params: &State) -> Result<Vec<Order>> {
        let feature = format!("heating.circuits.{n}.operating.modes.active");
        let now = self.value(&feature).unwrap_or_default();
        let taken = self.choices(&feature, "setMode", "mode");
        let named = params.get("mode").and_then(Value::as_str);
        let wanted = match (params.get("on").and_then(Value::as_bool), named) {
            (Some(false), _) => Some("stop"),
            (_, Some(m)) => Some(m),
            (Some(true), None) if mode_of(now) == Some("stop") => ["auto", "heating"].into_iter().find(|m| modes_for(m).iter().any(|v| taken.iter().any(|t| t == v))),
            _ => None,
        };
        let mut out = vec![];
        if let Some(w) = wanted.filter(|w| mode_of(now) != Some(*w)) {
            let raw = modes_for(w).iter().find(|v| taken.iter().any(|t| t == *v)).ok_or_else(|| Error::Invalid("this heating circuit does not have this mode".into()))?;
            out.push(Order(feature, "setMode", json!({"mode": raw})));
        }
        if let Some(t) = params.get("setpoint").or(params.get("heat_setpoint")).and_then(Value::as_f64) {
            let none = || Error::Invalid("the temperature cannot be changed in the current program of this circuit".into());
            let program = self.program(n).ok_or_else(none)?;
            let l = self.limits(&program, "setTemperature", "targetTemperature").ok_or_else(none)?;
            out.push(Order(program, "setTemperature", json!({"targetTemperature": within(t, l)})));
        }
        Ok(out)
    }

    /// What an order changed, before Viessmann tells it.
    pub fn settle(&mut self, o: &Order) {
        let Order(feature, command, v) = o;
        let (key, value) = match *command {
            "setMode" => ("value", v["mode"].clone()),
            "setTargetTemperature" => ("value", v["temperature"].clone()),
            "setTemperature" => ("temperature", v["targetTemperature"].clone()),
            "activate" => ("active", json!(true)),
            "deactivate" => ("active", json!(false)),
            "setLevel" => {
                if let Some(f) = self.features.get_mut("ventilation.operating.state") {
                    f["properties"]["level"]["value"] = v["level"].clone();
                }
                return;
            }
            _ => return,
        };
        if let Some(f) = self.features.get_mut(feature) {
            f["properties"][key]["value"] = value;
        }
    }
}

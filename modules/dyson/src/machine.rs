//! What the fields of a machine say, and what to send to change them.

use breezone_module_sdk::{device, json, DeviceInfo, Error, Map, Result, State, Value};

/// The presets of the `fan` trait.
const MANUAL: &str = "manual";
const AUTO: &str = "auto";
const NIGHT: &str = "night";

#[derive(Debug, Default, Clone)]
pub struct Machine {
    pub state: Map<String, Value>,
    pub air: Map<String, Value>,
}

/// The measures of the air and the filters: reference, name, fields (the first that is there), what a unit of the
/// machine is worth, unit.
const MEASURES: [(&str, &str, &[&str], f64, &str); 8] = [
    ("pm25", "PM2,5", &["p25r", "pm25"], 1.0, "µg/m³"),
    ("pm10", "PM10", &["p10r", "pm10"], 1.0, "µg/m³"),
    ("voc", "COV (indice)", &["va10"], 0.1, ""),
    ("no2", "NO₂ (indice)", &["noxl"], 0.1, ""),
    ("hcho", "formaldéhyde", &["hchr"], 0.001, "mg/m³"),
    ("dust", "particules (indice)", &["pact"], 1.0, ""),
    ("hepa", "filtre HEPA", &["hflr"], 1.0, "%"),
    ("carbon", "filtre à charbon", &["cflr"], 1.0, "%"),
];

/// A change comes as the value of before and the one of now.
fn now(v: &Value) -> Value {
    v.as_array().and_then(|a| a.get(1)).unwrap_or(v).clone()
}

fn number(v: Option<&Value>) -> Option<f64> {
    // « OFF », « INIT », « FAIL », « NONE » and « INV » are no measure.
    v?.as_str()?.trim().parse().ok()
}

fn four(n: f64) -> Value {
    json!(format!("{:04}", n.round() as i64))
}

impl Machine {
    /// Takes a message of the machine; whether it was its state, or its measures.
    pub fn hear(&mut self, message: &Value) -> (bool, bool) {
        let fields = |v: &Value| v.as_object().map(|o| o.iter().map(|(k, v)| (k.clone(), now(v))).collect::<Map<_, _>>());
        match message["msg"].as_str() {
            Some("CURRENT-STATE" | "STATE-CHANGE") => {
                self.state.extend(fields(&message["product-state"]).unwrap_or_default());
                (true, false)
            }
            Some("ENVIRONMENTAL-CURRENT-SENSOR-DATA") => {
                self.air = fields(&message["data"]).unwrap_or_default();
                (false, true)
            }
            _ => (false, false),
        }
    }

    fn is(&self, field: &str, value: &str) -> bool {
        self.state.get(field).and_then(Value::as_str) == Some(value)
    }

    fn has(&self, field: &str) -> bool {
        self.state.contains_key(field)
    }

    /// The first machines (« Link ») have one field for off, manual and automatic.
    fn link(&self) -> bool {
        self.has("fmod")
    }

    fn on(&self) -> bool {
        if self.link() {
            !self.is("fmod", "OFF")
        } else {
            self.is("fpwr", "ON")
        }
    }

    fn preset(&self) -> &'static str {
        if self.is("nmod", "ON") {
            NIGHT
        } else if self.is("fmod", "AUTO") || self.is("auto", "ON") {
            AUTO
        } else {
            MANUAL
        }
    }

    fn speed(&self) -> Option<i64> {
        number(self.state.get("fnsp")).map(|s| (s * 10.0) as i64)
    }

    fn power(&self, on: bool) -> (String, Value) {
        match (self.link(), on) {
            (false, _) => ("fpwr".into(), json!(if on { "ON" } else { "OFF" })),
            (true, false) => ("fmod".into(), json!("OFF")),
            (true, true) => ("fmod".into(), json!(if self.is("fmod", "AUTO") { "AUTO" } else { "FAN" })),
        }
    }

    fn measured(&self, fields: &[&str]) -> Option<f64> {
        fields.iter().find_map(|f| number(self.air.get(*f).or_else(|| self.state.get(*f))))
    }

    pub fn devices(&self, name: &str) -> Vec<DeviceInfo> {
        let mut out = vec![device("fan", "fan", &["fan@1"], name)];
        if self.has("hmod") {
            out.push(device("heat", "climate.zone", &["climate.zone@1"], format!("{name} · chauffage")));
        }
        if self.has("hume") {
            out.push(device("humidifier", "generic.switch", &["generic.switch@1"], format!("{name} · humidification")));
            out.push(device("humidity", "generic.number", &["generic.number@1"], format!("{name} · humidité voulue")));
        }
        if self.air.contains_key("tact") || self.air.contains_key("hact") {
            out.push(device("air", "environment.sensor", &["environment.sensor@1"], format!("{name} · air")));
        }
        for (reference, label, fields, ..) in MEASURES {
            // A cartridge that does not exist in this machine says « INV ».
            if fields.iter().any(|f| self.air.contains_key(*f) || self.has(f) && !self.is(f, "INV")) {
                out.push(device(reference, "generic.sensor", &["generic.sensor@1"], format!("{name} · {label}")));
            }
        }
        out
    }

    pub fn read(&self) -> Vec<(String, State)> {
        let mut out = vec![];
        let mut put = |reference: &str, v: Value| {
            if let Value::Object(mut s) = v {
                s.retain(|_, v| !v.is_null());
                out.push((reference.to_string(), s));
            }
        };
        let swings = self.state.get("oson").map(|_| self.is("oson", "ON") || self.is("oson", "OION"));
        put("fan", json!({"on": self.on(), "speed": self.speed(), "preset": self.preset(), "presets": [MANUAL, AUTO, NIGHT], "oscillating": swings}));
        let kelvins = number(self.air.get("tact")).map(|t| t / 10.0 - 273.15).map(|t| (t * 10.0).round() / 10.0);
        let humidity = number(self.air.get("hact"));
        if self.has("hmod") {
            let heats = self.is("hmod", "HEAT");
            let mode = match (self.on(), heats) {
                (false, _) => "stop",
                (_, true) => "heating",
                _ => "fan",
            };
            put(
                "heat",
                json!({
                    "on": self.on(), "mode": mode, "setpoint": number(self.state.get("hmax")).map(|t| (t / 10.0 - 273.0).round()),
                    "room_temp": kelvins, "humidity": humidity.map(|h| h as i64), "speed": self.speed(), "demand": self.on() && self.is("hsta", "HEAT"),
                }),
            );
        }
        if self.has("hume") {
            put("humidifier", json!({"on": self.is("hume", "HUMD")}));
            if let Some(v) = number(self.state.get("humt")) {
                put("humidity", json!({"value": v, "min": 30, "max": 70, "unit": "%"}));
            }
        }
        if self.air.contains_key("tact") || self.air.contains_key("hact") {
            put("air", json!({"temperature": kelvins, "humidity": humidity, "co2": number(self.air.get("co2r"))}));
        }
        for (reference, _, fields, worth, unit) in MEASURES {
            if let Some(v) = self.measured(fields) {
                put(reference, json!({"value": (v * worth * 1000.0).round() / 1000.0, "unit": (!unit.is_empty()).then_some(unit)}));
            }
        }
        out
    }

    /// The fields to send for an action.
    pub fn change(&self, reference: &str, trait_name: &str, action: &str, params: &State) -> Result<Map<String, Value>> {
        let flag = |k: &str| params.get(k).and_then(Value::as_bool);
        let num = |k: &str| params.get(k).and_then(Value::as_f64);
        let word = |k: &str| params.get(k).and_then(Value::as_str);
        let mut f = Map::new();
        if action != "set" {
            return Err(Error::Unsupported(format!("{reference}: {trait_name}.{action}")));
        }
        match (reference, trait_name) {
            ("fan", "fan") => {
                self.set_speed(&mut f, num("speed"));
                if let Some(p) = word("preset") {
                    match p {
                        NIGHT => _ = f.insert("nmod".into(), json!("ON")),
                        AUTO | MANUAL => {
                            f.insert("nmod".into(), json!("OFF"));
                            if self.link() {
                                f.insert("fmod".into(), json!(if p == AUTO { "AUTO" } else { "FAN" }));
                            } else {
                                f.insert("auto".into(), json!(if p == AUTO { "ON" } else { "OFF" }));
                            }
                        }
                        _ => return Err(Error::Invalid(format!("unknown preset « {p} »"))),
                    }
                }
                if let (Some(swing), Some(was)) = (flag("oscillating"), self.state.get("oson").and_then(Value::as_str)) {
                    // Some machines say OION and OIOF, others ON and OFF.
                    f.insert(
                        "oson".into(),
                        json!(if was.starts_with("OI") {
                            if swing {
                                "OION"
                            } else {
                                "OIOF"
                            }
                        } else if swing {
                            "ON"
                        } else {
                            "OFF"
                        }),
                    );
                    if swing && !self.link() {
                        f.extend([self.power(true)]);
                        let angles = ["osal", "osau"].map(|k| self.state.get(k).cloned());
                        if let [Some(low), Some(high)] = angles {
                            f.extend([("ancp".to_string(), json!("CUST")), ("osal".to_string(), low), ("osau".to_string(), high)]);
                        } else if let Some(a) = self.state.get("ancp") {
                            f.insert("ancp".into(), a.clone());
                        }
                    }
                }
            }
            ("heat", "climate.zone") => {
                self.set_speed(&mut f, num("speed"));
                if let Some(t) = num("setpoint") {
                    f.insert("hmax".into(), four((t.clamp(1.0, 37.0) + 273.0) * 10.0));
                    // The machine takes both together: a setpoint alone does not start the heating.
                    f.insert("hmod".into(), self.state.get("hmod").cloned().unwrap_or_else(|| json!("OFF")));
                }
                match word("mode") {
                    Some("stop") => f.extend([self.power(false)]),
                    Some(m @ ("heating" | "fan")) => {
                        f.insert("hmod".into(), json!(if m == "heating" { "HEAT" } else { "OFF" }));
                        f.extend([self.power(true)]);
                    }
                    Some(m) => return Err(Error::Unsupported(format!("Dyson: no mode {m}"))),
                    None => {}
                }
            }
            ("humidifier", "generic.switch") => {
                if let Some(on) = flag("on") {
                    f.insert("hume".into(), json!(if on { "HUMD" } else { "OFF" }));
                }
                return Ok(f);
            }
            ("humidity", "generic.number") => {
                if let Some(v) = num("value") {
                    f.insert("humt".into(), four(v.clamp(30.0, 70.0)));
                    f.insert("haut".into(), json!("OFF"));
                }
                return Ok(f);
            }
            _ => return Err(Error::Unsupported(format!("{reference}: {trait_name}.{action}"))),
        }
        match flag("on") {
            Some(false) => f.extend([self.power(false)]),
            // A speed or a preset already says how it starts.
            Some(true) if !f.contains_key("fmod") => f.extend([self.power(true)]),
            _ => {}
        }
        Ok(f)
    }

    fn set_speed(&self, f: &mut Map<String, Value>, speed: Option<f64>) {
        match speed {
            Some(s) if s <= 0.0 => f.extend([self.power(false)]),
            Some(s) => {
                f.insert("fnsp".into(), four((s / 10.0).ceil().clamp(1.0, 10.0)));
                f.insert(if self.link() { "fmod" } else { "fpwr" }.into(), json!(if self.link() { "FAN" } else { "ON" }));
            }
            None => {}
        }
    }
}

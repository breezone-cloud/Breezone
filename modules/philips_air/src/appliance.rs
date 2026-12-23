//! What the fields of an appliance say, and what to send to change them. Three generations of
//! names (`pwr`, `D03-02`, `D03102`); the settings of each model are in `models.json`.

use breezone_module_sdk::{device, json, serde_json, DeviceInfo, Error, Map, Result, State, Value};

pub type Fields = Map<String, Value>;

/// The fields that may hold a thing, by generation.
const MODEL: [&str; 3] = ["modelid", "D01-05", "D01S05"];
const NAME: [&str; 3] = ["name", "D01-03", "D01S03"];
const FIRMWARE: [&str; 4] = ["swversion", "D01-21", "D01S12", "WifiVersion"];
const POWER: [(&str, &str, &str); 3] = [("pwr", "1", "0"), ("D03-02", "ON", "OFF"), ("D03102", "1", "0")];
/// The water tank is empty.
const NO_WATER: [i64; 2] = [32768, 49408];

/// Measures: reference, name, fields, unit.
const MEASURES: [(&str, &str, &[&str], &str); 3] = [
    ("pm25", "PM2,5", &["pm25", "D03-33", "D03221"], "µg/m³"),
    ("allergens", "allergènes (indice)", &["iaql", "D03-32", "D03120"], ""),
    ("gas", "gaz (niveau)", &["tvoc", "D03122"], ""),
];

/// What is left, what it had.
type Life = (&'static str, &'static str);

/// Filters: reference, name, fields.
const FILTERS: [(&str, &str, &[Life]); 3] = [
    ("filter", "filtre", &[("fltsts1", "flttotal1"), ("D05-14", "D05-08"), ("D0540E", "D05408")]),
    ("carbon", "filtre à charbon", &[("fltsts2", "flttotal2")]),
    ("wick", "mèche", &[("wicksts", "wicktotal")]),
];

/// The settings of a model.
#[derive(Debug, Clone)]
pub struct Settings(Value);

#[derive(Debug, Clone)]
pub struct Appliance {
    pub fields: Fields,
    settings: Option<Settings>,
}

fn table() -> Vec<Value> {
    serde_json::from_str(include_str!("models.json")).unwrap_or_default()
}

/// A number may come as a text, by generation.
fn text(v: &Value) -> String {
    v.as_str().map(str::to_string).unwrap_or_else(|| v.to_string())
}

fn number(v: &Value) -> Option<f64> {
    v.as_f64().or_else(|| v.as_str()?.trim().parse().ok())
}

fn first<'a>(f: &'a Fields, names: &[&str]) -> Option<&'a Value> {
    names.iter().find_map(|n| f.get(*n)).filter(|v| !v.is_null())
}

fn word(f: &Fields, names: &[&str]) -> Option<String> {
    names.iter().find_map(|n| f.get(*n)?.as_str()).map(str::trim).filter(|t| !t.is_empty()).map(str::to_string)
}

impl Appliance {
    pub fn new(fields: Fields) -> Self {
        let model = word(&fields, &MODEL).unwrap_or_default();
        // Two generations of a model have the same name: the field of the power tells them apart.
        let fits = |m: &Value| -> Option<usize> {
            fields.get(m["power"][0].as_str()?)?;
            m["models"].as_array()?.iter().filter_map(Value::as_str).filter(|id| model.starts_with(id)).map(str::len).max()
        };
        let settings = table().into_iter().filter_map(|m| Some((fits(&m)?, m))).max_by_key(|(n, _)| *n).map(|(_, m)| Settings(m));
        Appliance { fields, settings }
    }

    pub fn model(&self) -> String {
        word(&self.fields, &MODEL).map(|m| m.chars().take(9).collect()).unwrap_or_else(|| "?".into())
    }

    pub fn name(&self) -> String {
        word(&self.fields, &NAME).unwrap_or_else(|| format!("Philips {}", self.model()))
    }

    pub fn firmware(&self) -> Option<String> {
        word(&self.fields, &FIRMWARE)
    }

    fn setting(&self, k: &str) -> &Value {
        self.settings.as_ref().map_or(&Value::Null, |s| &s.0[k])
    }

    /// Orders are to be given one by one, slowly.
    pub fn one_by_one(&self) -> bool {
        self.setting("one_by_one") == true
    }

    pub fn has_power(&self) -> bool {
        POWER.iter().any(|(k, ..)| self.fields.contains_key(*k))
    }

    pub fn on(&self) -> bool {
        POWER.iter().any(|(k, on, _)| self.fields.get(*k).is_some_and(|v| text(v) == *on))
    }

    pub fn power(&self, on: bool) -> Fields {
        let (k, yes, no) = POWER.into_iter().find(|(k, ..)| self.fields.contains_key(*k)).unwrap_or(POWER[0]);
        let v = if on { yes } else { no };
        Fields::from_iter([(k.to_string(), v.parse::<i64>().ok().filter(|_| k == "D03102").map_or_else(|| json!(v), |n| json!(n)))])
    }

    fn matches(&self, pattern: &Value) -> bool {
        pattern.as_object().is_some_and(|p| p.iter().all(|(k, v)| self.fields.get(k).is_some_and(|f| text(f) == text(v))))
    }

    fn presets(&self) -> Vec<(&str, &Value)> {
        self.setting("presets").as_array().into_iter().flatten().filter_map(|p| Some((p[0].as_str()?, &p[1]))).collect()
    }

    fn speeds(&self) -> &[Value] {
        self.setting("speeds").as_array().map_or(&[], Vec::as_slice)
    }

    fn speed(&self) -> Option<usize> {
        let speeds = self.speeds();
        speeds.iter().position(|s| self.matches(s)).map(|i| (i + 1) * 100 / speeds.len())
    }

    fn swing(&self) -> Option<(&str, &Value)> {
        let s = self.setting("swing");
        Some((s[0].as_str()?, &s[1])).filter(|(k, _)| self.fields.contains_key(*k))
    }

    /// The field of the humidity asked for, its bounds and its step.
    fn humidity(&self) -> Option<(&str, f64, f64, f64)> {
        let h = self.setting("humidity");
        Some((h[0].as_str()?, h[1].as_f64()?, h[2].as_f64()?, h[3].as_f64()?)).filter(|(k, ..)| self.fields.contains_key(*k))
    }

    fn heats(&self) -> bool {
        self.setting("heat").is_object() && self.fields.contains_key("D0310E")
    }

    fn temperature(&self) -> Option<f64> {
        let tenths = self.fields.get("D03224").and_then(number).map(|t| t / 10.0);
        tenths.or_else(|| self.fields.get("temp").and_then(number))
    }

    fn moisture(&self) -> Option<f64> {
        first(&self.fields, &["rh", "D03125"]).and_then(number)
    }

    fn water(&self) -> Option<f64> {
        let level = self.fields.get("wl").and_then(number)?;
        let empty = self.fields.get("err").and_then(Value::as_i64).is_some_and(|e| NO_WATER.contains(&e));
        Some(if empty { 0.0 } else { level })
    }

    /// What is left of a filter, in percent, or in hours when its life is not told.
    fn left(&self, fields: &[Life]) -> Option<(f64, &'static str)> {
        let (left, total) = fields.iter().find_map(|(l, t)| Some((number(self.fields.get(*l)?)?, self.fields.get(*t).and_then(number))))?;
        Some(match total.filter(|t| *t > 0.0) {
            Some(t) => ((left / t * 100.0).round().clamp(0.0, 100.0), "%"),
            None => (left, "h"),
        })
    }

    pub fn devices(&self) -> Vec<DeviceInfo> {
        let name = self.name();
        let mut out = vec![device("fan", "fan", &["fan@1"], name.clone())];
        if self.heats() {
            out.push(device("heat", "climate.zone", &["climate.zone@1"], format!("{name} · chauffage")));
        }
        if self.humidity().is_some() {
            if self.fields.contains_key("func") {
                out.push(device("humidifier", "generic.switch", &["generic.switch@1"], format!("{name} · humidification")));
            }
            out.push(device("humidity", "generic.number", &["generic.number@1"], format!("{name} · humidité voulue")));
        }
        if self.temperature().is_some() || self.moisture().is_some() {
            out.push(device("air", "environment.sensor", &["environment.sensor@1"], format!("{name} · air")));
        }
        let mut sensor = |reference: &str, label: &str| out.push(device(reference, "generic.sensor", &["generic.sensor@1"], format!("{name} · {label}")));
        for (reference, label, fields, _) in MEASURES {
            if first(&self.fields, fields).is_some() {
                sensor(reference, label);
            }
        }
        if self.water().is_some() {
            sensor("water", "eau");
        }
        for (reference, label, fields) in FILTERS {
            if self.left(fields).is_some() {
                sensor(reference, label);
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
        let on = self.on();
        let presets = self.presets();
        let names: Vec<&str> = presets.iter().map(|(n, _)| *n).collect();
        put(
            "fan",
            json!({
                "on": on,
                "speed": self.speed().filter(|_| on),
                "preset": presets.iter().find(|(_, p)| self.matches(p)).map(|(n, _)| *n),
                "presets": (!names.is_empty()).then_some(names),
                "oscillating": self.swing().map(|(k, _)| self.fields.get(k).and_then(number).is_some_and(|v| v != 0.0)),
            }),
        );
        if self.heats() {
            let heating = self.fields.get("D0310A").and_then(number) == Some(3.0);
            let mode = match (on, heating) {
                (false, _) => "stop",
                (_, true) => "heating",
                _ => "fan",
            };
            put("heat", json!({"on": on, "mode": mode, "setpoint": self.fields.get("D0310E").and_then(number), "room_temp": self.temperature(), "demand": on && heating}));
        }
        if let Some((k, min, max, step)) = self.humidity() {
            if let Some(f) = self.fields.get("func") {
                put("humidifier", json!({"on": on && f == "PH"}));
            }
            if let Some(v) = self.fields.get(k).and_then(number) {
                put("humidity", json!({"value": v, "min": min, "max": max, "step": step, "unit": "%"}));
            }
        }
        if self.temperature().is_some() || self.moisture().is_some() {
            put("air", json!({"temperature": self.temperature(), "humidity": self.moisture()}));
        }
        let mut measure = |reference: &str, v: Option<f64>, unit: &str| {
            if let Some(v) = v {
                put(reference, json!({"value": v, "unit": (!unit.is_empty()).then_some(unit)}));
            }
        };
        for (reference, _, fields, unit) in MEASURES {
            measure(reference, first(&self.fields, fields).and_then(number), unit);
        }
        measure("water", self.water(), "%");
        for (reference, _, fields) in FILTERS {
            if let Some((v, unit)) = self.left(fields) {
                measure(reference, Some(v), unit);
            }
        }
        out
    }

    /// The fields to send for an action.
    pub fn change(&self, reference: &str, trait_name: &str, action: &str, params: &State) -> Result<Fields> {
        let flag = |k: &str| params.get(k).and_then(Value::as_bool);
        let num = |k: &str| params.get(k).and_then(Value::as_f64);
        let told = |k: &str| params.get(k).and_then(Value::as_str);
        let add = |f: &mut Fields, v: &Value| f.extend(v.as_object().cloned().unwrap_or_default());
        let no = || Error::Unsupported(format!("{reference}: {trait_name}.{action}"));
        let mut f = Fields::new();
        if action != "set" {
            return Err(no());
        }
        match (reference, trait_name) {
            ("fan", "fan") => {
                if flag("on") == Some(false) || num("speed").is_some_and(|s| s <= 0.0) {
                    return Ok(self.power(false));
                }
                if flag("on") == Some(true) {
                    f = self.power(true);
                }
                if let Some(s) = num("speed") {
                    let speeds = self.speeds();
                    let at = ((s / 100.0 * speeds.len() as f64).ceil() as usize).clamp(1, speeds.len().max(1)) - 1;
                    add(&mut f, speeds.get(at).ok_or_else(|| Error::Unsupported(format!("Philips {}: speeds unknown to this module", self.model())))?);
                }
                if let Some(p) = told("preset") {
                    let presets = self.presets();
                    let (_, v) = presets.iter().find(|(n, _)| *n == p).ok_or_else(|| Error::Invalid(format!("unknown preset « {p} »")))?;
                    add(&mut f, v);
                }
                if let (Some(swing), Some((k, on))) = (flag("oscillating"), self.swing()) {
                    f.insert(k.into(), if swing { on.clone() } else { json!(0) });
                }
            }
            ("heat", "climate.zone") if self.heats() => {
                match (flag("on"), told("mode")) {
                    (Some(false), _) | (_, Some("stop")) => return Ok(self.power(false)),
                    (_, Some(m @ ("heating" | "fan"))) => add(&mut f, &self.setting("heat")[m]),
                    (_, Some(m)) => return Err(Error::Unsupported(format!("Philips: no mode {m}"))),
                    (Some(true), None) => f = self.power(true),
                    (None, None) => {}
                }
                if let Some(t) = num("setpoint") {
                    f.insert("D0310E".into(), json!(t.clamp(1.0, 37.0).round() as i64));
                }
            }
            ("humidifier", "generic.switch") => {
                if let Some(on) = flag("on") {
                    f.insert("func".into(), json!(if on { "PH" } else { "P" }));
                }
            }
            ("humidity", "generic.number") => {
                let (k, min, max, step) = self.humidity().ok_or_else(no)?;
                if let Some(v) = num("value") {
                    f.insert(k.into(), json!(((v.clamp(min, max) / step).round() * step) as i64));
                }
            }
            _ => return Err(no()),
        }
        Ok(f)
    }
}

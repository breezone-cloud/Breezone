//! Zendure SolarFlow batteries (800, 1600, 2400) on the local network: the HTTP interface of
//! « zenSDK », without an account. GET `/properties/report` gives everything, POST
//! `/properties/write` `{"sn", "properties": {…}}` changes some.
//!
//! The latest firmwares (EN 18031) keep it off until an energy manager (HEMS) was added once in
//! the Zendure app, then left.

#[cfg(test)]
mod tests;

use breezone_module_sdk::{device, host, json, module, Described, Driver, Error, Found, Result, State, Value};
use modbus::{battery_state, round, Kept};

const TIMEOUT_MS: u32 = 5_000;
const JSON: (&str, &str) = ("Content-Type", "application/json; charset=UTF-8");
const MODES: [&str; 2] = ["Charge", "Décharge"];

pub struct Zendure {
    host: String,
    device_id: Option<String>,
    /// Serial number and model.
    me: Kept<(String, String)>,
}

fn report(host_: &str, timeout_ms: u32) -> Result<Value> {
    let (status, v) = host::get_json(&format!("http://{host_}/properties/report"), timeout_ms)?;
    if status >= 400 || !v["properties"].is_object() || !v["sn"].is_string() {
        return Err(Error::Invalid("not a Zendure device".into()));
    }
    Ok(v)
}

/// (serial number, model) of a report.
fn who(v: &Value) -> (String, String) {
    let product = v["product"].as_str().map(str::trim).filter(|p| !p.is_empty()).unwrap_or("SolarFlow");
    (v["sn"].as_str().unwrap_or_default().to_string(), format!("Zendure {product}"))
}

fn at(v: &Value, k: &str) -> Option<f64> {
    v["properties"][k].as_f64()
}

/// The charge limits come in tenths of a percent on some firmwares: ten times 70 to 100.
fn percent_scale(v: &Value) -> f64 {
    if at(v, "socSet").is_some_and(|s| s > 100.0) {
        10.0
    } else {
        1.0
    }
}

/// An adjustable value: reference, property, name, unit, minimum, maximum and step.
struct Setting {
    reference: &'static str,
    property: &'static str,
    name: &'static str,
    unit: &'static str,
    min: f64,
    max: f64,
    step: f64,
}

/// Those this device has, with the most it charges and gives.
fn settings(v: &Value) -> Vec<Setting> {
    let most = |k: &str, otherwise: f64| at(v, k).filter(|w| *w > 0.0).unwrap_or(otherwise);
    let all = [
        Setting { reference: "charge", property: "inputLimit", name: "Puissance de charge", unit: "W", min: 0.0, max: most("chargeMaxLimit", 1000.0), step: 10.0 },
        Setting { reference: "output", property: "outputLimit", name: "Puissance de décharge", unit: "W", min: 0.0, max: most("inverseMaxPower", 800.0), step: 10.0 },
        Setting { reference: "min_soc", property: "minSoc", name: "Charge minimale", unit: "%", min: 0.0, max: 50.0, step: 1.0 },
        Setting { reference: "max_soc", property: "socSet", name: "Charge maximale", unit: "%", min: 70.0, max: 100.0, step: 1.0 },
    ];
    all.into_iter().filter(|s| at(v, s.property).is_some()).collect()
}

fn battery(v: &Value) -> State {
    let w = |k: &str| at(v, k).unwrap_or(0.0);
    let mut s = battery_state(Some(w("electricLevel")), w("outputPackPower") - w("packInputPower"));
    s.insert("output_power".into(), json!(w("outputHomePower").max(0.0)));
    if let Some(solar) = at(v, "solarInputPower") {
        s.insert("solar_power".into(), json!(solar.max(0.0)));
    }
    s
}

impl Zendure {
    fn report(&self) -> Result<Value> {
        let v = report(&self.host, TIMEOUT_MS).map_err(|e| match e {
            Error::Unreachable(_) => {
                Error::Unreachable("the battery does not answer: in the Zendure app, add an energy manager (HEMS) then leave it, to turn on its local access".into())
            }
            e => e,
        })?;
        let me = who(&v);
        if self.device_id.as_ref().is_some_and(|id| *id != me.0) {
            return Err(Error::Invalid("another battery answers at this address: scan the network again".into()));
        }
        self.me.get_or(|| Ok(me))?;
        Ok(v)
    }

    fn write(&self, properties: Value) -> Result<()> {
        let sn = match self.me.get_or(|| Err(Error::Invalid(String::new()))) {
            Ok((sn, _)) => sn,
            Err(_) => who(&self.report()?).0,
        };
        let body = json!({"sn": sn, "properties": properties}).to_string();
        let a = host::request("POST", &format!("http://{}/properties/write", self.host), &[JSON], Some(body.as_bytes()), TIMEOUT_MS)?;
        if a.status >= 400 || a.json().is_ok_and(|v| v["success"] == false) {
            return Err(Error::Invalid(format!("the battery refuses this change (HTTP {})", a.status)));
        }
        Ok(())
    }
}

impl Driver for Zendure {
    fn open(config: Value, _secret: Option<Value>) -> Result<Self> {
        let id = config["device_id"].as_str().map(str::trim).filter(|d| !d.is_empty()).map(str::to_string);
        Ok(Zendure { host: modbus::host_of(&config)?, device_id: id, me: Kept::default() })
    }

    fn describe(&self) -> Result<Described> {
        let v = self.report()?;
        let (sn, model) = who(&v);
        if at(&v, "electricLevel").is_none() {
            return Err(Error::Unsupported("this Zendure device has no battery".into()));
        }
        let mut devices = vec![device("battery", "energy.battery", &["energy.battery@1", "energy.power@1"], model.clone())];
        if at(&v, "acMode").is_some() {
            devices.push(device("mode", "generic.select", &["generic.select@1"], "Sens de la batterie"));
        }
        devices.extend(settings(&v).iter().map(|s| device(s.reference, "generic.number", &["generic.number@1"], s.name)));
        Ok(Described { model, firmware: None, identity: Some(sn), devices })
    }

    fn read(&self) -> Result<Vec<(String, State)>> {
        let v = self.report()?;
        let mut out = vec![("battery".to_string(), battery(&v))];
        if let Some(mode) = at(&v, "acMode") {
            let mut s = State::new();
            s.insert("value".into(), json!(MODES[usize::from(mode != 1.0)]));
            s.insert("options".into(), json!(MODES));
            out.push(("mode".into(), s));
        }
        let scale = percent_scale(&v);
        for d in settings(&v) {
            let value = at(&v, d.property).unwrap_or(0.0);
            let mut s = State::new();
            s.insert("value".into(), json!(if d.unit == "%" { round(value / scale, 0) } else { value }));
            for (k, n) in [("min", d.min), ("max", d.max), ("step", d.step)] {
                s.insert(k.into(), json!(n));
            }
            s.insert("unit".into(), json!(d.unit));
            out.push((d.reference.into(), s));
        }
        Ok(out)
    }

    fn act(&self, reference: &str, trait_name: &str, action: &str, params: &State) -> Result<()> {
        let value = params.get("value");
        if (reference, trait_name, action) == ("mode", "generic.select", "set") {
            let n = MODES.iter().position(|m| value.and_then(Value::as_str) == Some(m)).ok_or_else(|| Error::Invalid("mode not known".into()))?;
            // `smartMode`: not written to the flash memory, which automations would wear out.
            return self.write(json!({"smartMode": 1, "acMode": n + 1}));
        }
        let v = self.report()?;
        let list = settings(&v);
        let Some(d) = list.iter().find(|d| d.reference == reference && (trait_name, action) == ("generic.number", "set")) else {
            return Err(Error::Unsupported(format!("{reference}: {trait_name}.{action}")));
        };
        let n = value.and_then(Value::as_f64).filter(|n| (d.min..=d.max).contains(n)).ok_or_else(|| Error::Invalid(format!("from {} to {} {}", d.min, d.max, d.unit)))?;
        let n = round(n, 0) as i64;
        self.write(match d.reference {
            // A power only counts in its own direction.
            "charge" => json!({"smartMode": 1, "acMode": 1, "inputLimit": n}),
            "output" => json!({"smartMode": 1, "acMode": 2, "outputLimit": n}),
            _ => json!({ d.property: n * percent_scale(&v) as i64 }),
        })
    }

    fn diagnostic(&self) -> Result<Value> {
        let mut v = self.report()?;
        v["sn"] = json!("…");
        for p in v["packData"].as_array_mut().into_iter().flatten() {
            p["sn"] = json!("…");
        }
        Ok(v)
    }

    fn identify(host_: &str, _announced: Option<&Value>) -> Option<Found> {
        let v = report(host_.split(':').next().unwrap_or(host_), 2_500).ok()?;
        at(&v, "electricLevel")?;
        let (sn, model) = who(&v);
        Some(Found { model, device_id: Some(sn), ..Found::default() })
    }
}

module!(Zendure);

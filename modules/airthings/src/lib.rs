//! Airthings air monitors, through the consumer API of their cloud, with an API client the user
//! makes on their site (`consumer-api-doc.airthings.com`):
//!
//!   POST accounts-api.airthings.com/v1/token (Basic id:secret) {grant_type: "client_credentials"}
//!   GET  consumer-api.airthings.com/v1/accounts · /accounts/{id}/devices · /accounts/{id}/sensors
//!
//! 120 requests an hour: the values are asked every five minutes, the list of devices only when it
//! is described.

#[cfg(test)]
mod tests;

use base64::Engine;
use breezone_module_sdk::{device, host, json, module, Described, DeviceInfo, Driver, Error, Result, State, Value};
use std::cell::RefCell;

const TOKEN: &str = "https://accounts-api.airthings.com/v1/token";
const API: &str = "https://consumer-api.airthings.com/v1";
const TIMEOUT_MS: u32 = 20_000;
const MAX_PAGES: usize = 20;
/// Of their own: reference, name, unit, and the types of the service.
const MEASURES: [(&str, &str, &str, &str); 7] = [
    ("radon", "radon", "Bq/m³", "radonShortTermAvg"),
    ("radon_long", "radon, moyenne longue", "Bq/m³", "radonLongTermAvg"),
    ("voc", "COV", "ppb", "voc"),
    ("pm1", "PM1", "µg/m³", "pm1"),
    ("pm25", "PM2,5", "µg/m³", "pm25"),
    ("pm10", "PM10", "µg/m³", "pm10"),
    ("noise", "bruit", "dB", "sla"),
];
/// Those of `environment.sensor@1`.
const AIR: [(&str, &str); 5] = [("temp", "temperature"), ("humidity", "humidity"), ("pressure", "pressure"), ("co2", "co2"), ("lux", "illuminance")];

pub struct Airthings {
    id: String,
    secret: String,
    /// The token, and until when.
    token: RefCell<Option<(String, i64)>>,
    accounts: RefCell<Vec<String>>,
}

/// In the unit shown: the service answers in metric units, but says the one it used.
fn converted(value: f64, unit: &str) -> f64 {
    let u = unit.to_lowercase();
    let v = match u.as_str() {
        "f" => (value - 32.0) / 1.8,
        u if u.starts_with("pci") => value * 37.0,
        "pa" => value / 100.0,
        "kpa" => value * 10.0,
        "inhg" => value * 33.8639,
        _ => value,
    };
    (v * 10.0).round() / 10.0
}

fn valid(id: &str) -> bool {
    !id.is_empty() && id.chars().all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_')
}

/// The states of a device, from its line of `/sensors`.
fn states(serial: &str, r: &Value) -> Vec<(String, State)> {
    let sensors = r["sensors"].as_array().cloned().unwrap_or_default();
    let measured = |kind: &str| {
        let s = sensors.iter().find(|s| s["sensorType"] == kind)?;
        Some(converted(s["value"].as_f64()?, s["unit"].as_str().unwrap_or_default()))
    };
    let mut air: State = AIR.iter().filter_map(|(theirs, ours)| Some(((*ours).to_string(), json!(measured(theirs)?)))).collect();
    let mut out = vec![];
    if !air.is_empty() {
        if let Some(b) = r["batteryPercentage"].as_f64() {
            air.insert("battery".into(), json!(b));
        }
        out.push((serial.to_string(), air));
    }
    for (key, _, unit, kind) in MEASURES {
        if let Some(v) = measured(kind) {
            out.push((format!("{serial}/{key}"), State::from_iter([("value".to_string(), json!(v)), ("unit".to_string(), json!(unit))])));
        }
    }
    out
}

/// The devices of a monitor, from what it says it measures.
fn devices(d: &Value) -> Vec<DeviceInfo> {
    let Some(serial) = d["serialNumber"].as_str().filter(|s| valid(s)) else { return vec![] };
    let name = d["name"].as_str().map(str::trim).filter(|n| !n.is_empty()).unwrap_or("Airthings");
    let has = |kind: &str| d["sensors"].as_array().is_some_and(|s| s.iter().any(|x| x == kind));
    let mut out = vec![];
    if AIR.iter().any(|(theirs, _)| has(theirs)) {
        out.push(device(serial, "sensor", &["environment.sensor@1"], name));
    }
    out.extend(
        MEASURES.iter().filter(|(.., kind)| has(kind)).map(|(key, label, ..)| device(format!("{serial}/{key}"), "sensor", &["generic.sensor@1"], format!("{name} – {label}"))),
    );
    out
}

impl Airthings {
    fn token(&self) -> Result<String> {
        let now = host::now();
        if let Some((t, _)) = self.token.borrow().as_ref().filter(|(_, until)| now < *until) {
            return Ok(t.clone());
        }
        let auth = format!("Basic {}", base64::engine::general_purpose::STANDARD.encode(format!("{}:{}", self.id, self.secret)));
        let a = host::request("POST", TOKEN, &[("Authorization", &auth), ("Content-Type", "application/json")], Some(br#"{"grant_type":"client_credentials"}"#), TIMEOUT_MS)?;
        let v = a.json().unwrap_or(Value::Null);
        let token = v["access_token"].as_str().filter(|t| a.status == 200 && t.chars().all(|c| c.is_ascii_graphic()));
        let Some(token) = token else {
            return Err(match a.status {
                400 | 401 | 403 => Error::Invalid("Airthings refuse ce client API : vérifiez son identifiant et son secret".into()),
                s => Error::Unreachable(format!("Airthings: HTTP {s}")),
            });
        };
        let until = now + v["expires_in"].as_i64().unwrap_or(3600) - 120;
        *self.token.borrow_mut() = Some((token.to_string(), until));
        Ok(token.to_string())
    }

    fn get(&self, path: &str) -> Result<Value> {
        let auth = format!("Bearer {}", self.token()?);
        let a = host::request("GET", &format!("{API}{path}"), &[("Authorization", &auth)], None, TIMEOUT_MS)?;
        match a.status {
            200 => a.json(),
            401 => {
                // Asked again at the next reading.
                *self.token.borrow_mut() = None;
                Err(Error::Unreachable("Airthings: the token ended".into()))
            }
            429 => Err(Error::Unreachable("Airthings : trop de demandes, réessayez plus tard".into())),
            s => Err(Error::Unreachable(format!("Airthings: HTTP {s}"))),
        }
    }

    fn accounts(&self) -> Result<Vec<String>> {
        if self.accounts.borrow().is_empty() {
            let v = self.get("/accounts")?;
            *self.accounts.borrow_mut() = v["accounts"].as_array().into_iter().flatten().filter_map(|a| a["id"].as_str()).filter(|i| valid(i)).map(str::to_string).collect();
        }
        Ok(self.accounts.borrow().clone())
    }
}

impl Driver for Airthings {
    fn open(config: Value, secret: Option<Value>) -> Result<Self> {
        let id = config["client_id"].as_str().map(str::trim).filter(|s| !s.is_empty());
        let secret = secret.and_then(|s| s["client_secret"].as_str().map(|p| p.trim().to_string())).filter(|s| !s.is_empty());
        let (id, secret) = id.zip(secret).ok_or_else(|| Error::Invalid("donnez l'identifiant et le secret du client API Airthings".into()))?;
        Ok(Airthings { id: id.to_string(), secret, token: RefCell::default(), accounts: RefCell::default() })
    }

    fn describe(&self) -> Result<Described> {
        let mut all = vec![];
        for account in self.accounts()? {
            let v = self.get(&format!("/accounts/{account}/devices"))?;
            all.extend(v["devices"].as_array().into_iter().flatten().flat_map(devices));
        }
        if all.is_empty() {
            return Err(Error::Invalid("aucun capteur Airthings dans ce compte".into()));
        }
        Ok(Described { model: "Airthings".into(), firmware: None, identity: self.accounts.borrow().first().map(|a| format!("airthings-{a}")), devices: all })
    }

    fn read(&self) -> Result<Vec<(String, State)>> {
        let mut out = vec![];
        for account in self.accounts()? {
            for page in 1..=MAX_PAGES {
                let more = if page > 1 { format!("&pageNumber={page}") } else { String::new() };
                let v = self.get(&format!("/accounts/{account}/sensors?unit=metric{more}"))?;
                for r in v["results"].as_array().into_iter().flatten() {
                    if let Some(serial) = r["serialNumber"].as_str().filter(|s| valid(s)) {
                        out.extend(states(serial, r));
                    }
                }
                if v["hasNext"] != true || v["totalPages"].as_u64().is_some_and(|t| page as u64 >= t) {
                    break;
                }
            }
        }
        Ok(out)
    }

    fn act(&self, reference: &str, trait_name: &str, action: &str, _params: &State) -> Result<()> {
        Err(Error::Unsupported(format!("{reference}: {trait_name}.{action}")))
    }
}

module!(Airthings);

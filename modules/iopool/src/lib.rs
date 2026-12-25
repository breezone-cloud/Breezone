//! iopool pool analysers, through the public API of their cloud, with the key of the account:
//!
//!   GET https://api.iopool.com/v1/pools (x-api-key)
//!     → [{id, title, mode, hasAnActionRequired, latestMeasure: {temperature, ph, orp}, advice: {filtrationDuration}}]
//!
//! The probe measures every quarter of an hour at most.

#[cfg(test)]
mod tests;

use breezone_module_sdk::{device, host, json, module, Described, Driver, Error, Result, State, Value};

const API: &str = "https://api.iopool.com/v1/pools";
/// Reference, name, unit.
const MEASURES: [(&str, &str, &str); 3] = [("ph", "pH", "pH"), ("orp", "redox", "mV"), ("filtration", "filtration conseillée", "h")];

pub struct Iopool {
    key: String,
}

fn refused() -> Error {
    Error::Invalid("iopool refuse cette clé API : copiez celle de son application".into())
}

fn measure(pool: &Value, what: &str) -> Option<f64> {
    let v = if what == "filtration" { &pool["advice"]["filtrationDuration"] } else { &pool["latestMeasure"][what] };
    v.as_f64()
}

impl Iopool {
    fn pools(&self) -> Result<Vec<(String, Value)>> {
        let a = host::request("GET", API, &[("x-api-key", &self.key), ("Accept", "application/json")], None, 20_000)?;
        match a.status {
            200 => {}
            401 | 403 => return Err(refused()),
            s => return Err(Error::Unreachable(format!("iopool: HTTP {s}"))),
        }
        let v = a.json()?;
        let all = v.as_array().ok_or_else(|| Error::Unreachable("iopool: unexpected answer".into()))?;
        let valid = |id: &&str| !id.is_empty() && id.chars().all(|c| c.is_ascii_alphanumeric() || matches!(c, '-' | '_'));
        Ok(all.iter().filter_map(|p| Some((p["id"].as_str().filter(valid)?.to_string(), p.clone()))).collect())
    }
}

impl Driver for Iopool {
    fn open(_config: Value, secret: Option<Value>) -> Result<Self> {
        let key = secret.and_then(|s| s["api_key"].as_str().map(|k| k.trim().to_string())).filter(|k| !k.is_empty() && k.chars().all(|c| c.is_ascii_graphic()));
        Ok(Iopool { key: key.ok_or_else(refused)? })
    }

    fn describe(&self) -> Result<Described> {
        let pools = self.pools()?;
        let mut devices = vec![];
        for (id, p) in &pools {
            let name = p["title"].as_str().map(str::trim).filter(|t| !t.is_empty()).unwrap_or("Piscine");
            devices.push(device(id.clone(), "sensor", &["environment.sensor@1"], name));
            devices.extend(MEASURES.iter().map(|(key, label, _)| device(format!("{id}/{key}"), "sensor", &["generic.sensor@1"], format!("{name} – {label}"))));
            devices.push(device(format!("{id}/action"), "sensor", &["generic.sensor@1"], format!("{name} – action à faire")));
        }
        let first = pools.first().ok_or_else(|| Error::Invalid("aucun bassin dans ce compte iopool".into()))?;
        Ok(Described { model: "iopool".into(), firmware: None, identity: Some(format!("iopool-{}", first.0)), devices })
    }

    fn read(&self) -> Result<Vec<(String, State)>> {
        let one = |k: &str, v: Value| State::from_iter([(k.to_string(), v)]);
        let mut out = vec![];
        for (id, p) in self.pools()? {
            if let Some(t) = measure(&p, "temperature") {
                out.push((id.clone(), one("temperature", json!((t * 10.0).round() / 10.0))));
            }
            for (key, _, unit) in MEASURES {
                if let Some(v) = measure(&p, key) {
                    let mut s = one("value", json!((v * 100.0).round() / 100.0));
                    s.insert("unit".into(), json!(unit));
                    out.push((format!("{id}/{key}"), s));
                }
            }
            if let Some(needed) = p["hasAnActionRequired"].as_bool() {
                out.push((format!("{id}/action"), one("code", json!(if needed { "yes" } else { "no" }))));
            }
        }
        Ok(out)
    }

    fn act(&self, reference: &str, trait_name: &str, action: &str, _params: &State) -> Result<()> {
        Err(Error::Unsupported(format!("{reference}: {trait_name}.{action}")))
    }
}

module!(Iopool);

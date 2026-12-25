//! Hunter Hydrawise irrigation controllers, through the official API of their cloud
//! (`api.hydrawise.com/api/v1`, a key made by the user):
//!
//!   GET customerdetails.php?type=controllers → {customer_id, controllers: [{controller_id, name, last_contact}]}
//!   GET statusschedule.php?controller_id= → {relays: [{relay_id, relay, name, time, run}]}, `time` 1: watering
//!   GET setzone.php?action=run|stop&relay_id=&period_id=999&custom={seconds}
//!
//! 30 requests in 5 minutes. A zone is a `generic.switch@1`, not a relay: « switch all the plugs
//! on » must not water the garden.

#[cfg(test)]
mod tests;

use breezone_module_sdk::{device, host, json, module, Described, Driver, Error, Result, State, Value};
use std::cell::RefCell;

const API: &str = "https://api.hydrawise.com/api/v1";
const TIMEOUT_MS: u32 = 20_000;
const MINUTES: i64 = 15;
const MAX_MINUTES: i64 = 180;

pub struct Hydrawise {
    key: String,
    minutes: i64,
    /// Id and name.
    controllers: RefCell<Vec<(i64, String)>>,
}

/// A number, or a text of one.
fn number(v: &Value) -> Option<i64> {
    v.as_i64().or_else(|| v.as_str()?.trim().parse().ok())
}

fn zones(v: &Value) -> impl Iterator<Item = (i64, &Value)> {
    v["relays"].as_array().into_iter().flatten().filter_map(|r| Some((number(&r["relay_id"])?, r)))
}

impl Hydrawise {
    fn get(&self, path: &str) -> Result<Value> {
        let joint = if path.contains('?') { '&' } else { '?' };
        // The key goes in the address: it must not come out in an error.
        let a = host::request("GET", &format!("{API}/{path}{joint}api_key={}", self.key), &[("Accept", "application/json")], None, TIMEOUT_MS).map_err(|e| match e {
            Error::Unreachable(m) => Error::Unreachable(m.replace(&self.key, "…")),
            e => e,
        })?;
        match a.status {
            200 => {
                let v = a.json()?;
                if v["message_type"] == "error" {
                    return Err(Error::Invalid(format!("Hydrawise: {}", v["message"].as_str().unwrap_or("refused").chars().take(160).collect::<String>())));
                }
                Ok(v)
            }
            // A key it does not know is a 404.
            401 | 403 | 404 => Err(Error::Invalid("Hydrawise refuse cette clé API : copiez celle de votre compte".into())),
            429 => Err(Error::Unreachable("Hydrawise : trop de demandes, réessayez dans quelques minutes".into())),
            s => Err(Error::Unreachable(format!("Hydrawise: HTTP {s}"))),
        }
    }

    fn load(&self) -> Result<Value> {
        let v = self.get("customerdetails.php?type=controllers")?;
        let read = |c: &Value| Some((number(&c["controller_id"])?, c["name"].as_str().unwrap_or("Hydrawise").trim().to_string()));
        let mut all: Vec<_> = v["controllers"].as_array().into_iter().flatten().filter_map(read).collect();
        if all.is_empty() {
            all.extend(number(&v["controller_id"]).map(|id| (id, "Hydrawise".to_string())));
        }
        *self.controllers.borrow_mut() = all;
        Ok(v)
    }

    fn controllers(&self) -> Result<Vec<(i64, String)>> {
        if self.controllers.borrow().is_empty() {
            self.load()?;
        }
        Ok(self.controllers.borrow().clone())
    }
}

impl Driver for Hydrawise {
    fn open(config: Value, secret: Option<Value>) -> Result<Self> {
        let key = secret.and_then(|s| s["api_key"].as_str().map(|k| k.trim().to_string())).filter(|k| !k.is_empty() && k.chars().all(|c| c.is_ascii_alphanumeric() || c == '-'));
        let key = key.ok_or_else(|| Error::Invalid("Hydrawise refuse cette clé API : copiez celle de votre compte".into()))?;
        Ok(Hydrawise { key, minutes: config["minutes"].as_i64().unwrap_or(MINUTES).clamp(1, MAX_MINUTES), controllers: RefCell::default() })
    }

    fn describe(&self) -> Result<Described> {
        let customer = self.load()?;
        let controllers = self.controllers()?;
        let mut devices = vec![];
        for (id, controller) in &controllers {
            let v = self.get(&format!("statusschedule.php?controller_id={id}"))?;
            for (zone, r) in zones(&v) {
                let name =
                    r["name"].as_str().map(str::trim).filter(|n| !n.is_empty()).map_or_else(|| format!("Arrosage zone {}", number(&r["relay"]).unwrap_or(zone)), str::to_string);
                let name = if controllers.len() > 1 { format!("{controller} – {name}") } else { name };
                devices.push(device(format!("zone-{zone}"), "generic.switch", &["generic.switch@1"], name));
            }
        }
        if devices.is_empty() {
            return Err(Error::Invalid("aucune zone d'arrosage dans ce compte Hydrawise".into()));
        }
        Ok(Described { model: "Hydrawise".into(), firmware: None, identity: number(&customer["customer_id"]).map(|c| format!("hydrawise-{c}")), devices })
    }

    fn read(&self) -> Result<Vec<(String, State)>> {
        let mut out = vec![];
        for (id, _) in self.controllers()? {
            let v = self.get(&format!("statusschedule.php?controller_id={id}"))?;
            // `time`: the seconds until the next run, 1 while it runs.
            out.extend(zones(&v).map(|(zone, r)| (format!("zone-{zone}"), State::from_iter([("on".to_string(), json!(number(&r["time"]) == Some(1)))]))));
        }
        Ok(out)
    }

    fn act(&self, reference: &str, trait_name: &str, action: &str, params: &State) -> Result<()> {
        let zone = reference.strip_prefix("zone-").and_then(|z| z.parse::<i64>().ok()).filter(|_| action == "set");
        let zone = zone.ok_or_else(|| Error::Unsupported(format!("{reference}: {trait_name}.{action}")))?;
        let on = params.get("on").and_then(Value::as_bool).ok_or_else(|| Error::Invalid("nothing to change".into()))?;
        let order = if on { format!("action=run&relay_id={zone}&period_id=999&custom={}", self.minutes * 60) } else { format!("action=stop&relay_id={zone}") };
        self.get(&format!("setzone.php?{order}"))?;
        host::changed();
        Ok(())
    }
}

module!(Hydrawise);

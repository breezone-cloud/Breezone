//! go-e chargers (V3 and later), on the local network: the HTTP API v2 (`/api/status`,
//! `/api/set`), which is turned on in the go-e app.

#[cfg(test)]
mod tests;

use breezone_module_sdk::{device, host, json, module, Described, Driver, Error, Found, Result, State, Value};

const TIMEOUT_MS: u32 = 5_000;
const REFERENCE: &str = "charger";
const KEYS: &str = "sse,typ,var,fna,fwv,car,alw,nrg,wh,eto,amp,ama,frc,err,cdi,dwo";

pub struct GoE {
    host: String,
    serial: Option<String>,
}

fn round(v: f64, digits: i32) -> f64 {
    let f = 10f64.powi(digits);
    (v * f).round() / f
}

/// The state of the charger, as its traits describe it.
fn state(v: &Value) -> State {
    let mut s = State::new();
    let car = v["car"].as_i64().unwrap_or(0);
    let failed = v["err"].as_i64().is_some_and(|e| e != 0);
    s.insert(
        "status".into(),
        json!(match car {
            _ if failed => "fault",
            1 => "available",
            2 => "charging",
            3 | 4 => "plugged",
            _ => "fault",
        }),
    );
    if (1..=4).contains(&car) {
        s.insert("vehicle".into(), json!(car != 1));
    }
    // 1: charging forbidden, by Breezone or by the app.
    s.insert("paused".into(), json!(v["frc"] == 1));
    s.insert("locked".into(), json!(false));
    s.insert("session_energy".into(), json!(round(v["wh"].as_f64().unwrap_or(0.0) / 1000.0, 2)));
    let lasted = v["cdi"]["value"].as_i64().filter(|_| v["cdi"]["type"] == 1).unwrap_or(0) / 1000;
    s.insert("session_secs".into(), json!(lasted.max(0)));
    if let Some(a) = v["amp"].as_i64() {
        s.insert("limit".into(), json!(a));
    }
    s.insert("limit_min".into(), json!(6));
    let hardware = if v["var"] == 11 { 16 } else { 32 };
    s.insert("limit_max".into(), json!(v["ama"].as_i64().filter(|a| *a >= 6).unwrap_or(hardware).min(hardware)));
    if let Some(wh) = v["dwo"].as_f64().filter(|w| *w > 0.0) {
        s.insert("energy_goal".into(), json!(round(wh / 1000.0, 2)));
    }
    let nrg = |i: usize| v["nrg"][i].as_f64();
    s.insert("power".into(), json!(round(nrg(11).unwrap_or(0.0), 0)));
    if let Some(u) = nrg(0).filter(|u| *u > 0.0) {
        s.insert("voltage".into(), json!(round(u, 1)));
    }
    if car == 2 {
        let used = (4..7).filter(|i| nrg(*i).is_some_and(|a| a > 0.5)).count();
        if used > 0 {
            s.insert("phases".into(), json!(used));
        }
        if used == 1 {
            s.insert("current".into(), json!(round((4..7).filter_map(nrg).fold(0.0, f64::max), 1)));
        }
        for (i, k) in [(7, "power_a"), (8, "power_b"), (9, "power_c")] {
            if let Some(w) = nrg(i).filter(|_| used > 1) {
                s.insert(k.into(), json!(round(w, 0)));
            }
        }
    }
    s.insert("energy_in".into(), json!(round(v["eto"].as_f64().unwrap_or(0.0) / 1000.0, 3)));
    s
}

impl GoE {
    fn get(&self, path: &str) -> Result<Value> {
        let a = host::request("GET", &format!("http://{}{path}", self.host), &[("Accept", "application/json")], None, TIMEOUT_MS)?;
        match a.status {
            200 => a.json(),
            403 | 404 => Err(Error::Invalid("activez « HTTP API v2 locale » dans l'application go-e (Internet, Paramètres avancés)".into())),
            400 | 422 => Err(Error::Invalid("la borne go-e refuse ce réglage".into())),
            s => Err(Error::Unreachable(format!("go-e {}: HTTP {s}", self.host))),
        }
    }

    fn status(&self) -> Result<Value> {
        let v = self.get(&format!("/api/status?filter={KEYS}"))?;
        let found = v["sse"].as_str().ok_or_else(|| Error::Invalid(format!("{}: not a go-e charger", self.host)))?;
        if let Some(expected) = self.serial.as_ref().filter(|e| *e != found) {
            return Err(Error::Unreachable(format!("{} is now another charger ({found}, not {expected}): give its new address", self.host)));
        }
        Ok(v)
    }

    fn set(&self, settings: &str) -> Result<()> {
        self.get(&format!("/api/set?{settings}"))?;
        host::changed();
        Ok(())
    }
}

/// 6 to 32 A, whatever the model: the charger keeps to its own maximum.
fn amps(params: &State) -> Option<i64> {
    params.get("limit").and_then(Value::as_i64).map(|a| a.clamp(6, 32))
}

impl Driver for GoE {
    fn open(config: Value, _secret: Option<Value>) -> Result<Self> {
        let host_ = config["host"].as_str().map(str::trim).unwrap_or_default();
        if host_.is_empty() || !host_.chars().all(|c| c.is_ascii_alphanumeric() || matches!(c, '.' | '-')) {
            return Err(Error::Invalid("invalid go-e address".into()));
        }
        Ok(GoE { host: host_.to_string(), serial: config["device_id"].as_str().filter(|s| !s.is_empty()).map(str::to_string) })
    }

    fn describe(&self) -> Result<Described> {
        let v = self.status()?;
        let name = v["fna"].as_str().map(str::trim).filter(|n| !n.is_empty()).unwrap_or("go-e").to_string();
        Ok(Described {
            model: v["typ"].as_str().unwrap_or("go-eCharger").replace('_', " "),
            firmware: v["fwv"].as_str().map(str::to_string),
            identity: v["sse"].as_str().map(|s| format!("goe-{s}")),
            devices: vec![device(REFERENCE, "ev.charger", &["ev.charger@1", "energy.power@1", "energy.meter@1"], name)],
        })
    }

    fn read(&self) -> Result<Vec<(String, State)>> {
        Ok(vec![(REFERENCE.into(), state(&self.status()?))])
    }

    fn act(&self, reference: &str, trait_name: &str, action: &str, params: &State) -> Result<()> {
        match (trait_name, action) {
            ("ev.charger", "set_limit") => {
                let a = amps(params).ok_or_else(|| Error::Invalid("`limit` is required".into()))?;
                self.set(&format!("amp={a}"))
            }
            ("ev.charger", "start") => {
                let goal = params.get("energy").and_then(Value::as_f64).filter(|e| *e > 0.0).map_or("null".to_string(), |e| (e * 1000.0).round().to_string());
                let limit = amps(params).map(|a| format!("&amp={a}")).unwrap_or_default();
                self.set(&format!("dwo={goal}{limit}&frc=2"))
            }
            ("ev.charger", "stop") => self.set("frc=1"),
            _ => Err(Error::Unsupported(format!("{reference}: {trait_name}.{action}"))),
        }
    }

    fn identify(host_: &str, _announced: Option<&Value>) -> Option<Found> {
        let v = GoE { host: host_.to_string(), serial: None }.status().ok()?;
        let name = v["fna"].as_str().unwrap_or_default();
        Some(Found {
            model: v["typ"].as_str().unwrap_or("go-eCharger").replace('_', " "),
            note: (!name.is_empty()).then(|| format!("« {name} »")),
            device_id: v["sse"].as_str().map(str::to_string),
            firmware: v["fwv"].as_str().map(str::to_string),
            ..Found::default()
        })
    }
}

module!(GoE);

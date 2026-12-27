//! Microinverters (Hoymiles, TSUN, Solenso) read by an OpenDTU gateway, on the local network.
//!
//! `GET /api/livedata/status` lists the inverters; `?inv=<serial>` gives one of them: `AC` (what it
//! gives), `DC` (each panel) and `INV` (itself), each value as `{"v", "u", "d"}`. Older versions
//! give everything in the first answer. Reading is open unless the gateway says otherwise; the
//! limit of power wants the administration password: `POST /api/limit/config`.

use base64::Engine as _;
use breezone_module_sdk::{host, json, module, Described, Driver, Error, Found, Result, State, Value};
use solar::{num, Days, Inverter, Level, Panel, Plant};

const TIMEOUT_MS: u32 = 6000;
/// A limit in percent of the power of the inverter, forgotten when it restarts: its memory wears
/// out when it is written often.
const RELATIVE: u8 = 1;

/// A value in its base unit: W, V, A, kWh.
fn value(v: &Value) -> Option<f64> {
    let by = match v["u"].as_str() {
        Some("Wh") => 0.001,
        Some("kW") => 1000.0,
        Some("mA") => 0.001,
        _ => 1.0,
    };
    num(&v["v"]).map(|n| n * by)
}

/// A serial number goes in addresses.
fn serial_of(v: &Value) -> Option<String> {
    v["serial"].as_str().map(str::to_string).or_else(|| v["serial"].as_u64().map(|n| n.to_string())).filter(|s| !s.is_empty() && s.bytes().all(|b| b.is_ascii_alphanumeric()))
}

fn inverter(v: &Value) -> Option<(Inverter, Option<f64>)> {
    let serial = serial_of(v)?;
    let name = v["name"].as_str().map(str::trim).filter(|n| !n.is_empty()).unwrap_or(&serial).to_string();
    // The last values stay after the inverter fell asleep.
    let awake = v["reachable"].as_bool().unwrap_or(true);
    let live = |x: &Value| value(x).map(|n| if awake { n } else { 0.0 });
    let (ac, own) = (&v["AC"]["0"], &v["INV"]["0"]);
    let mut panels = vec![];
    for (n, p) in v["DC"].as_object().into_iter().flatten() {
        let Some(port) = n.parse::<u16>().ok().and_then(|n| n.checked_add(1)) else { continue };
        let own_name = p["name"]["u"].as_str().or_else(|| p["name"].as_str()).map(str::trim).filter(|n| !n.is_empty());
        panels.push(Panel {
            port,
            name: Some(own_name.map_or_else(|| format!("{name} panneau {port}"), |n| format!("{name} {n}"))),
            volts: live(&p["Voltage"]),
            amps: live(&p["Current"]),
            watts: live(&p["Power"]),
            today: value(&p["YieldDay"]),
            total: value(&p["YieldTotal"]),
        });
    }
    panels.sort_by_key(|p| p.port);
    let sum = |f: fn(&Panel) -> Option<f64>| panels.iter().filter_map(f).reduce(|a, b| a + b);
    let limit = v["limit_relative"].as_f64().filter(|l| (0.0..=100.0).contains(l));
    Some((
        Inverter {
            key: format!("inverter:{serial}"),
            power: live(&ac["Power"]).unwrap_or(0.0),
            voltage: live(&ac["Voltage"]).or_else(|| live(&ac["Voltage Ph1-N"])),
            frequency: live(&ac["Frequency"]),
            temperature: value(&own["Temperature"]).filter(|_| awake),
            today: value(&own["YieldDay"]).or_else(|| sum(|p| p.today)),
            total: value(&own["YieldTotal"]).or_else(|| sum(|p| p.total)),
            name,
            panels,
        },
        limit,
    ))
}

pub struct OpenDtu {
    host: String,
    password: Option<String>,
    days: Days,
}

impl OpenDtu {
    fn call(&self, method: &str, path: &str, body: Option<&[u8]>) -> Result<Value> {
        let mut headers = vec![];
        let auth = self.password.as_ref().map(|p| format!("Basic {}", base64::engine::general_purpose::STANDARD.encode(format!("admin:{p}"))));
        if let Some(a) = &auth {
            headers.push(("Authorization", a.as_str()));
        }
        if body.is_some() {
            headers.push(("Content-Type", "application/x-www-form-urlencoded"));
        }
        let answer = host::request(method, &format!("http://{}{path}", self.host), &headers, body, TIMEOUT_MS)?;
        match answer.status {
            200 => answer.json(),
            401 | 403 => Err(Error::Invalid("OpenDTU refuses: check its administration password".into())),
            s => Err(Error::Invalid(format!("OpenDTU answered {s}"))),
        }
    }

    fn plant(&self) -> Result<Plant> {
        let all = self.call("GET", "/api/livedata/status", None)?;
        let listed = all["inverters"].as_array().ok_or_else(|| Error::Unsupported("not an OpenDTU gateway".into()))?;
        let mut plant = Plant::default();
        for one in listed {
            let Some(serial) = serial_of(one) else { continue };
            let detail = if one["AC"].is_object() { one.clone() } else { self.call("GET", &format!("/api/livedata/status?inv={serial}"), None)?["inverters"][0].clone() };
            let Some((found, limit)) = inverter(&detail) else { continue };
            // The limit cannot be set without the password.
            if let (Some(value), true) = (limit, self.password.is_some()) {
                plant.levels.push(Level {
                    key: format!("{}/limit", found.key),
                    name: format!("{} limite de puissance", found.name),
                    value,
                    max: 100.0,
                    step: 1.0,
                    unit: "%".into(),
                    ..Level::default()
                });
            }
            plant.inverters.push(found);
        }
        Ok(plant)
    }
}

impl Driver for OpenDtu {
    fn open(config: Value, secret: Option<Value>) -> Result<Self> {
        let password = solar::secret_of(secret.as_ref(), "password");
        Ok(OpenDtu { host: modbus::host_of(&config)?, password, days: Days::new(&config) })
    }

    fn describe(&self) -> Result<Described> {
        Ok(Described { model: "OpenDTU".into(), firmware: None, devices: self.plant()?.devices(), identity: None })
    }

    fn read(&self) -> Result<Vec<(String, State)>> {
        Ok(self.plant()?.states(&self.days))
    }

    fn act(&self, reference: &str, trait_name: &str, action: &str, params: &State) -> Result<()> {
        let serial = reference.strip_prefix("inverter:").and_then(|r| r.strip_suffix("/limit")).filter(|s| s.bytes().all(|b| b.is_ascii_alphanumeric()));
        match (serial, trait_name, action) {
            (Some(serial), "generic.number", "set") => {
                let percent = solar::wanted_level(params, 0.0, 100.0)?.round();
                let data = json!({"serial": serial, "limit_type": RELATIVE, "limit_value": percent}).to_string();
                let escaped = solar::escaped(&data);
                let said = self.call("POST", "/api/limit/config", Some(format!("data={escaped}").as_bytes()))?;
                if said["type"].as_str().is_some_and(|t| t != "success") {
                    return Err(Error::Invalid(format!("OpenDTU: {}", said["message"].as_str().unwrap_or("the limit was refused"))));
                }
                Ok(())
            }
            _ => Err(Error::Unsupported(format!("{reference}: {trait_name}.{action}"))),
        }
    }

    fn identify(host_: &str, announced: Option<&Value>) -> Option<Found> {
        if announced.is_some() {
            return None;
        }
        let (status, v) = host::get_json(&format!("http://{host_}/api/livedata/status"), 2500).ok()?;
        (status == 200 && v["inverters"].is_array() && v["total"]["YieldTotal"].is_object()).then(|| Found { model: "OpenDTU".into(), ..Found::default() })
    }
}

module!(OpenDtu);

#[cfg(test)]
mod tests;

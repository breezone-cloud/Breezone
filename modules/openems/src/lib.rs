//! OpenEMS energy managers, Fenecon's FEMS (Home, Industrial, Commercial) among them, through the
//! REST API of the edge device, on the local network.
//!
//! `GET /rest/channel/_sum/<pattern>` gives the values of the whole installation; FEMS answers on
//! port 80, OpenEMS on 8084. The user is always `x`, only the password counts: `user` (reading
//! only) unless it was changed. Powers are in W, energies in Wh; the grid is positive when the
//! house takes, the battery when it gives (turned round here).

use base64::Engine as _;
use breezone_module_sdk::{host, module, Described, Driver, Error, Found, Result, State, Value};
use solar::{num, Battery, Days, Inverter, Meter, Plant};
use std::cell::Cell;
use std::collections::BTreeMap;

const PORTS: [u16; 2] = [80, 8084];
const TIMEOUT_MS: u32 = 6000;
const CHANNELS: &str = "/rest/channel/_sum/(Ess(Soc|DischargePower|Capacity)|Grid(ActivePower(L[123])?|BuyActiveEnergy|SellActiveEnergy)|Production(ActivePower|ActiveEnergy))";

pub struct OpenEms {
    host: String,
    port: Option<u16>,
    found: Cell<Option<u16>>,
    password: String,
    days: Days,
}

fn url(host_: &str, port: u16) -> String {
    // The signs of a pattern are not welcome in an address.
    let path: String = CHANNELS.chars().map(|c| if c.is_ascii_alphanumeric() || matches!(c, '/' | '_') { c.to_string() } else { format!("%{:02X}", c as u32) }).collect();
    format!("http://{host_}:{port}{path}")
}

fn values_of(v: &Value) -> BTreeMap<String, f64> {
    v.as_array().into_iter().flatten().filter_map(|c| Some((c["address"].as_str()?.strip_prefix("_sum/")?.to_string(), num(&c["value"])?))).collect()
}

fn ask(host_: &str, port: u16, password: &str, timeout_ms: u32) -> Result<BTreeMap<String, f64>> {
    let auth = format!("Basic {}", base64::engine::general_purpose::STANDARD.encode(format!("x:{password}")));
    let answer = host::request("GET", &url(host_, port), &[("Authorization", &auth)], None, timeout_ms)?;
    match answer.status {
        200 => {
            let values = values_of(&answer.json()?);
            if values.is_empty() {
                return Err(Error::Unsupported("not an OpenEMS device".into()));
            }
            Ok(values)
        }
        401 | 403 => Err(Error::Invalid("OpenEMS refuses this password: it is « user » unless it was changed".into())),
        404 => Err(Error::Unsupported("no REST API here: turn on the « REST/JSON Api » application of the energy manager".into())),
        s => Err(Error::Invalid(format!("OpenEMS answered {s}"))),
    }
}

impl OpenEms {
    fn values(&self) -> Result<BTreeMap<String, f64>> {
        let ports: Vec<u16> = self.port.or(self.found.get()).map_or_else(|| PORTS.to_vec(), |p| vec![p]);
        let mut said = Error::Unreachable("no answer".into());
        for port in ports {
            match ask(&self.host, port, &self.password, TIMEOUT_MS) {
                Ok(v) => {
                    self.found.set(Some(port));
                    return Ok(v);
                }
                // A refusal says more than a port that is closed.
                Err(e) if matches!(said, Error::Unreachable(_)) => said = e,
                Err(_) => {}
            }
        }
        Err(said)
    }

    fn plant(&self) -> Result<Plant> {
        let values = self.values()?;
        let v = |k: &str| values.get(k).copied();
        let kwh = |k: &str| v(k).map(|wh| wh / 1000.0);
        let mut plant = Plant::default();
        plant.inverters.push(Inverter {
            key: "inverter".into(),
            name: "OpenEMS production".into(),
            power: v("ProductionActivePower").unwrap_or(0.0),
            total: kwh("ProductionActiveEnergy"),
            ..Inverter::default()
        });
        plant.meters.push(Meter {
            key: "meter".into(),
            name: "OpenEMS réseau".into(),
            power: v("GridActivePower").unwrap_or(0.0),
            phases: [v("GridActivePowerL1"), v("GridActivePowerL2"), v("GridActivePowerL3")],
            energy_in: kwh("GridBuyActiveEnergy"),
            energy_out: kwh("GridSellActiveEnergy"),
            ..Meter::default()
        });
        if v("EssSoc").is_some() {
            plant.batteries.push(Battery {
                key: "battery".into(),
                name: "OpenEMS batterie".into(),
                soc: v("EssSoc"),
                power: -v("EssDischargePower").unwrap_or(0.0),
                capacity: kwh("EssCapacity"),
            });
        }
        Ok(plant)
    }
}

impl Driver for OpenEms {
    fn open(config: Value, secret: Option<Value>) -> Result<Self> {
        Ok(OpenEms {
            host: modbus::host_of(&config)?,
            port: modbus::port_of(&config)?,
            found: Cell::default(),
            password: solar::secret_of(secret.as_ref(), "password").unwrap_or_else(|| "user".into()),
            days: Days::new(&config),
        })
    }

    fn describe(&self) -> Result<Described> {
        Ok(Described { model: "OpenEMS".into(), firmware: None, devices: self.plant()?.devices(), identity: None })
    }

    fn read(&self) -> Result<Vec<(String, State)>> {
        Ok(self.plant()?.states(&self.days))
    }

    fn act(&self, reference: &str, trait_name: &str, action: &str, _params: &State) -> Result<()> {
        Err(Error::Unsupported(format!("{reference}: {trait_name}.{action}")))
    }

    fn identify(host_: &str, announced: Option<&Value>) -> Option<Found> {
        if announced.is_some() {
            return None;
        }
        let port = PORTS.into_iter().find(|p| ask(host_, *p, "user", 2500).is_ok())?;
        Some(Found { model: "OpenEMS".into(), port: Some(port), ..Found::default() })
    }
}

module!(OpenEms);

#[cfg(test)]
mod tests {
    use super::*;
    use breezone_module_sdk::{json, testing};
    use modbus::bench::field;

    const MANIFEST: &str = include_str!("../manifest.json");

    fn channels(battery: bool) -> Value {
        let mut all = vec![
            ("GridActivePower", json!(-900)),
            ("GridActivePowerL1", json!(-300)),
            ("GridActivePowerL2", json!(-300)),
            ("GridActivePowerL3", json!(-300)),
            ("GridBuyActiveEnergy", json!(1_250_000)),
            ("GridSellActiveEnergy", json!(4_500_000)),
            ("ProductionActivePower", json!(5200)),
            ("ProductionActiveEnergy", json!(9_876_543)),
            ("EssCapacity", Value::Null),
        ];
        if battery {
            all.extend([("EssSoc", json!(81)), ("EssDischargePower", json!(-3000))]);
        }
        json!(all.into_iter().map(|(k, v)| json!({"address": format!("_sum/{k}"), "type": "INTEGER", "accessMode": "RO", "unit": "", "value": v})).collect::<Vec<_>>())
    }

    #[test]
    fn an_installation_on_the_second_port() {
        testing::reset();
        testing::set_now(1_766_800_000);
        let address = url("192.168.1.45", 8084);
        assert!(address.starts_with("http://192.168.1.45:8084/rest/channel/_sum/%28Ess%28Soc%7C"), "{address}");
        let body = channels(true).to_string().into_bytes();
        testing::respond("GET", &address, move |headers, _| {
            assert_eq!(headers, [("Authorization", "Basic eDp1c2Vy")]);
            host::Answer { status: 200, body: body.clone(), headers: vec![] }
        });
        let me: OpenEms = testing::open(json!({"host": "192.168.1.45"}), None);
        let s = testing::check(&me, MANIFEST);
        assert_eq!((field(&s, "inverter", "power"), field(&s, "inverter", "energy_total")), (&json!(5200.0), &json!(9876.543)));
        assert_eq!((field(&s, "meter", "power"), field(&s, "meter", "power_b"), field(&s, "meter", "energy_in")), (&json!(-900.0), &json!(-300.0), &json!(1250.0)));
        assert_eq!((field(&s, "battery", "power"), field(&s, "battery", "soc")), (&json!(3000.0), &json!(81)));
        assert_eq!(testing::requests().len(), 3, "the port that answers is kept");
        assert_eq!(OpenEms::identify("192.168.1.45", None).unwrap().port, Some(8084));
    }

    #[test]
    fn without_a_battery_and_a_wrong_password() {
        testing::reset();
        testing::set_now(1_766_800_000);
        testing::answer_json("GET", &url("192.168.1.45", 80), &channels(false));
        let me: OpenEms = testing::open(json!({"host": "192.168.1.45"}), None);
        assert!(!testing::check(&me, MANIFEST).contains_key("battery"));
        testing::reset();
        testing::answer("GET", &url("192.168.1.45", 80), 401, "");
        let me: OpenEms = testing::open(json!({"host": "192.168.1.45"}), None);
        assert!(matches!(me.read(), Err(Error::Invalid(_))));
    }
}

//! Solar-Log data loggers (Base, 300 to 2000, with a firmware 4.2.7 or later) by their JSON
//! interface, on the local network: `POST /getjp` {"801": {"170": null}}.
//!
//! The totals are open to all. The battery (858) and the power of each inverter (782) are only
//! given when the open JSON interface is allowed to read them: without it they are left out.

use breezone_module_sdk::{host, json, module, Described, Driver, Error, Found, Result, State, Value};
use solar::{num, Battery, Days, Inverter, Meter, Panel, Plant};

const TIMEOUT_MS: u32 = 8000;
const MAX_INVERTERS: u16 = 32;

pub struct SolarLog {
    host: String,
    days: Days,
}

/// What `query` asks; `None` when the Solar-Log keeps it for itself.
fn ask(host_: &str, query: &Value, timeout_ms: u32) -> Result<Option<Value>> {
    let headers = [("Content-Type", "text/html"), ("X-SL-CSRF-PROTECTION", "1")];
    let answer = host::request("POST", &format!("http://{host_}/getjp"), &headers, Some(query.to_string().as_bytes()), timeout_ms)?;
    let text = String::from_utf8_lossy(&answer.body);
    if text.contains("ACCESS DENIED") || text.contains("QUERY IMPOSSIBLE") {
        return Ok(None);
    }
    if answer.status != 200 {
        return Err(Error::Invalid(format!("the Solar-Log answered {}", answer.status)));
    }
    answer.json().map(Some)
}

fn plant_of(all: &Value, battery: &Value, inverters: &Value, known: impl Fn(u16) -> bool) -> Plant {
    let v = |k: &str| num(&all[k]);
    let kwh = |k: &str| v(k).map(|wh| wh / 1000.0);
    let mut plant = Plant::default();
    // Each inverter by its number; those that are not there say « Err ».
    let panels = (0..MAX_INVERTERS)
        .filter_map(|n| Some((n, num(&inverters[n.to_string()])?)))
        .filter(|(n, watts)| *watts > 0.0 || known(*n))
        .map(|(n, watts)| Panel { port: n + 1, name: Some(format!("Onduleur {} (Solar-Log)", n + 1)), watts: Some(watts), ..Panel::default() })
        .collect();
    plant.inverters.push(Inverter {
        key: "inverter".into(),
        name: "Solar-Log production".into(),
        power: v("101").unwrap_or(0.0),
        voltage: v("103"),
        today: kwh("105"),
        total: kwh("109"),
        panels,
        ..Inverter::default()
    });
    // A meter of the consumption, on those that have one: what is taken is what is missing.
    if v("115").is_some_and(|wh| wh > 0.0) {
        let stored = num(&battery[2]).unwrap_or(0.0) - num(&battery[3]).unwrap_or(0.0);
        plant.meters.push(Meter { key: "meter".into(), name: "Solar-Log réseau".into(), power: v("110").unwrap_or(0.0) + stored - v("101").unwrap_or(0.0), ..Meter::default() });
        plant.meters.push(Meter {
            key: "consumption".into(),
            name: "Solar-Log consommation".into(),
            power: v("110").unwrap_or(0.0),
            energy_in: kwh("115"),
            load: true,
            ..Meter::default()
        });
    }
    if let (Some(soc), Some(charges), Some(gives)) = (num(&battery[1]), num(&battery[2]), num(&battery[3])) {
        plant.batteries.push(Battery { key: "battery".into(), name: "Solar-Log batterie".into(), soc: Some(soc), power: charges - gives, capacity: None });
    }
    plant
}

impl SolarLog {
    fn plant(&self) -> Result<Plant> {
        let said = ask(&self.host, &json!({"801": {"170": null}}), TIMEOUT_MS)?;
        let all = said.map(|v| v["801"]["170"].clone()).filter(Value::is_object);
        let all = all.ok_or_else(|| Error::Unsupported("the Solar-Log does not open its JSON interface: allow it in its settings (Data, Open JSON interface)".into()))?;
        // After it starts, the Solar-Log gives a date of 1999 and nothing else.
        if all["100"].as_str().is_some_and(|d| d.split(' ').next().is_some_and(|d| d.ends_with(".99"))) {
            return Err(Error::Unreachable("the Solar-Log is starting".into()));
        }
        let more = |code: &str| ask(&self.host, &json!({ code: null }), TIMEOUT_MS).map(|v| v.map(|v| v[code].clone()).unwrap_or_default());
        let (battery, inverters) = (more("858")?, more("782")?);
        for n in 0..MAX_INVERTERS {
            let key = format!("inverter:{n}");
            if num(&inverters[n.to_string()]).is_some_and(|w| w > 0.0) && host::store_get(&key).is_none() {
                host::store_set(&key, Some(b"1"));
            }
        }
        Ok(plant_of(&all, &battery, &inverters, |n| host::store_get(&format!("inverter:{n}")).is_some()))
    }
}

impl Driver for SolarLog {
    fn open(config: Value, _secret: Option<Value>) -> Result<Self> {
        Ok(SolarLog { host: modbus::host_of(&config)?, days: Days::new(&config) })
    }

    fn describe(&self) -> Result<Described> {
        Ok(Described { model: "Solar-Log".into(), firmware: None, devices: self.plant()?.devices(), identity: None })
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
        let v = ask(host_, &json!({"801": {"170": null}}), 2500).ok()??;
        v["801"]["170"]["109"].is_number().then(|| Found { model: "Solar-Log".into(), ..Found::default() })
    }
}

module!(SolarLog);

#[cfg(test)]
mod tests {
    use super::*;
    use breezone_module_sdk::testing;
    use modbus::bench::field;

    const MANIFEST: &str = include_str!("../manifest.json");
    const URL: &str = "http://192.168.1.77/getjp";

    fn serve(open: bool, consumption: f64) {
        testing::reset();
        testing::set_now(1_766_800_000);
        testing::respond("POST", URL, move |_, body| {
            let q: Value = host::Answer { status: 200, body: body.to_vec(), headers: vec![] }.json().unwrap();
            let v = if q["801"].is_object() {
                json!({"801": {"170": {"100": "27.12.26 12:00:00", "101": 3200, "102": 3300, "103": 231, "104": 480, "105": 8100, "109": 54_321_000, "110": 900, "115": consumption, "116": 9000}}})
            } else if !open {
                json!({q.as_object().unwrap().keys().next().unwrap().as_str(): "ACCESS DENIED"})
            } else if q.as_object().unwrap().contains_key("858") {
                json!({"858": [51.2, 70, 1000, 0]})
            } else {
                json!({"782": {"0": "2000", "1": "1200", "2": "0", "3": "Err"}})
            };
            host::Answer { status: 200, body: v.to_string().into_bytes(), headers: vec![] }
        });
    }

    #[test]
    fn everything_open() {
        serve(true, 7_000_000.0);
        let me: SolarLog = testing::open(json!({"host": "192.168.1.77"}), None);
        let s = testing::check(&me, MANIFEST);
        let v = |r: &str, k: &str| field(&s, r, k).clone();
        assert_eq!(
            (v("inverter", "power"), v("inverter", "energy_today"), v("inverter", "energy_total"), v("inverter", "panels")),
            (json!(3200.0), json!(8.1), json!(54_321.0), json!(2))
        );
        assert_eq!((v("pv:2", "power"), v("consumption", "energy_in")), (json!(1200.0), json!(7000.0)));
        // 900 used and 1 000 stored of the 3 200 produced: the rest goes to the grid.
        assert_eq!((v("meter", "power"), v("battery", "power"), v("battery", "soc")), (json!(-1300.0), json!(1000.0), json!(70)));
        assert!(SolarLog::identify("192.168.1.77", None).is_some());
    }

    #[test]
    fn only_the_totals() {
        serve(false, 0.0);
        let me: SolarLog = testing::open(json!({"host": "192.168.1.77"}), None);
        let s = testing::check(&me, MANIFEST);
        assert_eq!(s.keys().collect::<Vec<_>>(), ["inverter"]);
        testing::reset();
        testing::answer("POST", URL, 200, r#"{"801":{"170":"ACCESS DENIED"}}"#);
        assert!(matches!(me.read(), Err(Error::Unsupported(_))));
    }
}

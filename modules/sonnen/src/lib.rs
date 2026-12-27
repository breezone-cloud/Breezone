//! sonnenBatterie storage systems by their own API, on the local network.
//!
//! `GET /api/v2/status` says the powers and the charge, without a token. With the token shown on
//! the page of the battery (Software integration), `/powermeter` gives the counters, `/battery` its
//! size and `/configurations` the mode and the charge kept.
//!
//! sonnen counts the grid positive when the house gives and the battery positive when it gives:
//! both are turned round here.

use breezone_module_sdk::{host, json, module, Described, Driver, Error, Found, Result, State, Value};
use solar::{num, Battery, Choice, Days, Inverter, Level, Meter, Plant};

const TIMEOUT_MS: u32 = 6000;
const MODES: [(&str, &str); 3] = [("2", "Autoconsommation"), ("10", "Heures creuses"), ("1", "Manuel")];

pub struct Sonnen {
    host: String,
    token: Option<String>,
    days: Days,
}

/// The lifetime energy of the meters that measure the production, in kWh.
fn produced(meters: &Value) -> Option<f64> {
    let own = meters.as_array().into_iter().flatten().filter(|m| m["direction"].as_str() == Some("production"));
    own.filter_map(|m| num(&m["kwh_imported"])).reduce(|a, b| a + b)
}

fn plant_of(status: &Value, meters: &Value, battery: &Value, settings: &Value) -> Plant {
    let v = |k: &str| num(&status[k]);
    let mut plant = Plant::default();
    plant.inverters.push(Inverter {
        key: "inverter".into(),
        name: "sonnen production".into(),
        power: v("Production_W").unwrap_or(0.0),
        voltage: v("Uac"),
        frequency: v("Fac"),
        total: produced(meters),
        ..Inverter::default()
    });
    plant.meters.push(Meter { key: "meter".into(), name: "sonnen réseau".into(), power: -v("GridFeedIn_W").unwrap_or(0.0), ..Meter::default() });
    plant.batteries.push(Battery {
        key: "battery".into(),
        name: "sonnenBatterie".into(),
        soc: v("USOC"),
        power: -v("Pac_total_W").unwrap_or(0.0),
        capacity: num(&battery["fullchargecapacitywh"]).map(|wh| wh / 1000.0),
    });
    let text = |k: &str| settings[k].as_str().map(str::to_string).or_else(|| settings[k].as_u64().map(|n| n.to_string()));
    if let Some(mode) = text("EM_OperatingMode") {
        let name = MODES.iter().find(|(c, _)| *c == mode).map_or("Autre", |(_, n)| n);
        plant.choices.push(Choice {
            key: "battery/mode".into(),
            name: "Mode de la batterie".into(),
            value: name.into(),
            options: MODES.iter().map(|(_, n)| (*n).to_string()).collect(),
        });
    }
    if let Some(value) = num(&settings["EM_USOC"]) {
        plant.levels.push(Level {
            key: "battery/reserve".into(),
            name: "Charge gardée pour une coupure".into(),
            value,
            max: 100.0,
            step: 1.0,
            unit: "%".into(),
            ..Level::default()
        });
    }
    plant
}

impl Sonnen {
    fn call(&self, method: &str, path: &str, body: Option<&str>) -> Result<Value> {
        let mut headers = vec![];
        if let Some(t) = &self.token {
            headers.push(("Auth-Token", t.as_str()));
        }
        if body.is_some() {
            headers.push(("Content-Type", "application/x-www-form-urlencoded"));
        }
        let answer = host::request(method, &format!("http://{}/api/v2{path}", self.host), &headers, body.map(str::as_bytes), TIMEOUT_MS)?;
        match answer.status {
            200 | 201 => answer.json(),
            401 => Err(Error::Invalid("the sonnenBatterie refuses this token: copy it again from its page, Software integration".into())),
            403 => Err(Error::Invalid("the sonnenBatterie refuses: another service drives it".into())),
            s => Err(Error::Invalid(format!("the sonnenBatterie answered {s} to {path}"))),
        }
    }

    fn plant(&self) -> Result<Plant> {
        let mut plant = self.asked()?;
        for i in plant.inverters.iter_mut().filter(|i| i.total.is_none()) {
            i.today = Some(self.days.count(&i.key, i.power));
        }
        Ok(plant)
    }

    fn asked(&self) -> Result<Plant> {
        let status = self.call("GET", "/status", None)?;
        if status["USOC"].is_null() {
            return Err(Error::Unsupported("not a sonnenBatterie, or a version too old for its API v2".into()));
        }
        if self.token.is_none() {
            return Ok(plant_of(&status, &Value::Null, &Value::Null, &Value::Null));
        }
        let meters = self.call("GET", "/powermeter", None)?;
        // Not all the versions have these.
        let battery = self.call("GET", "/battery", None).unwrap_or_default();
        let settings = self.call("GET", "/configurations", None).unwrap_or_default();
        Ok(plant_of(&status, &meters, &battery, &settings))
    }

    fn set(&self, name: &str, value: &str) -> Result<()> {
        if self.token.is_none() {
            return Err(Error::Invalid("the token of the sonnenBatterie is required to set it".into()));
        }
        self.call("PUT", "/configurations", Some(&format!("{name}={value}"))).map(|_| ())
    }
}

impl Driver for Sonnen {
    fn open(config: Value, secret: Option<Value>) -> Result<Self> {
        Ok(Sonnen { host: modbus::host_of(&config)?, token: solar::secret_of(secret.as_ref(), "token"), days: Days::new(&config) })
    }

    fn describe(&self) -> Result<Described> {
        Ok(Described { model: "sonnenBatterie".into(), firmware: None, devices: self.plant()?.devices(), identity: None })
    }

    fn read(&self) -> Result<Vec<(String, State)>> {
        Ok(self.plant()?.states(&self.days))
    }

    fn act(&self, reference: &str, trait_name: &str, action: &str, params: &State) -> Result<()> {
        match (reference, trait_name, action) {
            ("battery/mode", "generic.select", "set") => self.set("EM_OperatingMode", solar::wanted_choice(params, &MODES)?),
            ("battery/reserve", "generic.number", "set") => self.set("EM_USOC", &format!("{:.0}", solar::wanted_level(params, 0.0, 100.0)?)),
            _ => Err(Error::Unsupported(format!("{reference}: {trait_name}.{action}"))),
        }
    }

    fn diagnostic(&self) -> Result<Value> {
        self.call("GET", "/status", None).map(|s| json!({ "status": s }))
    }

    fn identify(host_: &str, announced: Option<&Value>) -> Option<Found> {
        if announced.is_some() {
            return None;
        }
        let (status, v) = host::get_json(&format!("http://{host_}/api/v2/status"), 2500).ok()?;
        (status == 200 && v["USOC"].is_number() && !v["GridFeedIn_W"].is_null()).then(|| Found { model: "sonnenBatterie".into(), ..Found::default() })
    }
}

module!(Sonnen);

#[cfg(test)]
mod tests {
    use super::*;
    use breezone_module_sdk::testing;
    use modbus::bench::field;

    const MANIFEST: &str = include_str!("../manifest.json");
    const API: &str = "http://192.168.1.70/api/v2";

    fn start() {
        testing::reset();
        testing::set_now(1_766_800_000);
        testing::answer_json(
            "GET",
            &format!("{API}/status"),
            &json!({"Consumption_W": 400, "Production_W": 2600, "GridFeedIn_W": 700, "Pac_total_W": -1500, "USOC": 62, "RSOC": 65, "Uac": 231, "Fac": 50.01, "BatteryCharging": true}),
        );
    }

    #[test]
    fn without_a_token() {
        start();
        let me: Sonnen = testing::open(json!({"host": "192.168.1.70"}), None);
        let s = testing::check(&me, MANIFEST);
        assert_eq!((field(&s, "inverter", "power"), field(&s, "meter", "power")), (&json!(2600.0), &json!(-700.0)));
        assert_eq!((field(&s, "battery", "power"), field(&s, "battery", "soc"), s.len()), (&json!(1500.0), &json!(62), 3));
        testing::set_now(1_766_800_600);
        let s = testing::check(&me, MANIFEST);
        assert_eq!(field(&s, "inverter", "energy_today"), &json!(0.433), "counted from the power");
        assert!(Sonnen::identify("192.168.1.70", None).is_some());
        assert!(me.act("battery/reserve", "generic.number", "set", json!({"value": 20}).as_object().unwrap()).is_err());
    }

    #[test]
    fn with_a_token() {
        start();
        testing::answer_json(
            "GET",
            &format!("{API}/powermeter"),
            &json!([{"direction": "production", "kwh_imported": 5321.4}, {"direction": "consumption", "kwh_imported": 9000.0}]),
        );
        testing::answer_json("GET", &format!("{API}/battery"), &json!({"fullchargecapacitywh": 10_450.0}));
        testing::answer_json("GET", &format!("{API}/configurations"), &json!({"EM_OperatingMode": "2", "EM_USOC": "10"}));
        testing::respond("PUT", &format!("{API}/configurations"), |headers, body| {
            assert!(headers.contains(&("Auth-Token", "abc")));
            assert!(body == b"EM_OperatingMode=10" || body == b"EM_USOC=30");
            host::Answer { status: 200, body: b"{}".to_vec(), headers: vec![] }
        });
        let me: Sonnen = testing::open(json!({"host": "192.168.1.70"}), Some(json!({"token": "abc"})));
        let s = testing::check(&me, MANIFEST);
        assert_eq!((field(&s, "inverter", "energy_total"), field(&s, "battery", "capacity")), (&json!(5321.4), &json!(10.45)));
        assert_eq!((field(&s, "battery/mode", "value"), field(&s, "battery/reserve", "value")), (&json!("Autoconsommation"), &json!(10.0)));
        me.act("battery/mode", "generic.select", "set", json!({"value": "Heures creuses"}).as_object().unwrap()).unwrap();
        me.act("battery/reserve", "generic.number", "set", json!({"value": 30}).as_object().unwrap()).unwrap();
    }
}

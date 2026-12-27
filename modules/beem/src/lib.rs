//! Beem Energy (Beem Kit, Beem On, Beem Battery) through the cloud of its application.
//!
//! * `POST /user/login` {email, password}: a token good for an hour;
//! * `GET /devices`: the batteries and the kits;
//! * `POST /box/summary` {month, year}: each kit's power (`wattHour`, in W in spite of its name)
//!   and the day's production (Wh);
//! * `GET /batteries/{id}/last-known-data`: the powers of a battery (positive when it charges, and
//!   when the house gives to the grid: turned round here) and its lifetime counters (kWh);
//! * `POST /batteries/{id}/data-stream`: the battery sends its values for half an hour;
//! * `GET|PATCH /batteries/{id}/control-parameters`: its mode and the charge kept.
//!
//! Beem blocks who asks too often (429): nothing is asked for a while then.

use breezone_module_sdk::{host, json, module, Described, Driver, Error, Found, Result, State, Value};
use chrono::Datelike;
use solar::{num, Battery, Choice, Days, Inverter, Level, Meter, Panel, Plant};
use std::cell::{Cell, RefCell};
use std::collections::BTreeMap;

const HOST: &str = "https://api-x.beem.energy/beemapp";
const TIMEOUT_MS: u32 = 15_000;
const TOKEN_S: i64 = 3300;
const DEVICES_S: i64 = 3600;
const STREAM_S: i64 = 900;
const PAUSE_S: i64 = 1200;
const REFUSED_S: i64 = 3600;
const REFUSED: &str = "Beem refuses this address or password: check them in the Beem application, then type them again";
const BUSY: &str = "Beem receives too many requests: nothing is asked for 20 minutes";
/// A kit that has said nothing for this long produces nothing.
const ASLEEP_S: i64 = 3600;
const MODES: [(&str, &str); 3] = [("auto", "Automatique"), ("advanced", "Avancé"), ("pause", "En pause")];

pub struct Beem {
    email: String,
    password: String,
    days: Days,
    token: RefCell<Option<(i64, String)>>,
    devices: RefCell<Option<(i64, Value)>>,
    /// When each battery was last asked to send its values.
    streams: RefCell<BTreeMap<i64, i64>>,
    paused_until: Cell<i64>,
    refused_until: Cell<i64>,
}

fn date_s(v: &Value) -> Option<i64> {
    chrono::DateTime::parse_from_rfc3339(v.as_str()?).ok().map(|t| t.timestamp())
}

/// The kits: one inverter each.
fn kit(b: &Value) -> Option<Inverter> {
    let id = b["boxId"].as_i64()?;
    let awake = date_s(&b["lastProduction"]).is_none_or(|at| host::now() - at < ASLEEP_S);
    Some(Inverter {
        key: format!("inverter:{id}"),
        name: b["name"].as_str().map(str::trim).filter(|n| !n.is_empty()).map_or_else(|| "Beem Kit".into(), |n| format!("Beem {n}")),
        power: num(&b["wattHour"]).filter(|_| awake).unwrap_or(0.0),
        today: num(&b["totalDay"]).map(|wh| wh / 1000.0),
        ..Inverter::default()
    })
}

fn battery(d: &Value, live: &Value, settings: &Value) -> Option<Plant> {
    let id = d["id"].as_i64()?;
    let v = |k: &str| num(&live[k]);
    let name = d["name"].as_str().map(str::trim).filter(|n| !n.is_empty()).unwrap_or("Battery");
    let mut plant = Plant::default();
    let panels = (1..=3u16).filter_map(|n| Some(Panel { port: n, watts: Some(v(&format!("mppt{n}Power"))?), ..Panel::default() })).collect();
    let power = v("solarPower").unwrap_or(0.0);
    plant.inverters.push(Inverter { key: format!("inverter:battery{id}"), name: format!("Beem {name} production"), power, panels, ..Inverter::default() });
    if let Some(given) = v("meterPower") {
        plant.meters.push(Meter {
            key: format!("meter:{id}"),
            name: format!("Beem {name} réseau"),
            power: -given,
            energy_in: v("totalEnergyImported"),
            energy_out: v("totalEnergyExported"),
            ..Meter::default()
        });
    }
    let key = format!("battery:{id}");
    plant.batteries.push(Battery { key: key.clone(), name: format!("Beem {name}"), soc: v("soc"), power: v("batteryPower").unwrap_or(0.0), capacity: num(&d["capacityInKwh"]) });
    if let Some(mode) = settings["mode"].as_str() {
        plant.choices.push(Choice {
            key: format!("{key}/mode"),
            name: format!("Beem {name} mode"),
            value: MODES.iter().find(|(c, _)| *c == mode).map_or("Autre", |(_, n)| n).into(),
            options: MODES.iter().map(|(_, n)| (*n).to_string()).collect(),
        });
    }
    if let Some(value) = num(&settings["minSoc"]) {
        plant.levels.push(Level {
            key: format!("{key}/reserve"),
            name: format!("Beem {name} charge minimale (mode avancé)"),
            value,
            max: 100.0,
            step: 1.0,
            unit: "%".into(),
            ..Level::default()
        });
    }
    Some(plant)
}

impl Beem {
    fn send(&self, method: &str, path: &str, token: Option<&str>, body: Option<&Value>) -> Result<host::Answer> {
        let now = host::now();
        if now < self.refused_until.get() {
            return Err(Error::Invalid(REFUSED.into()));
        }
        if now < self.paused_until.get() {
            return Err(Error::Unreachable(BUSY.into()));
        }
        let auth = token.map(|t| format!("Bearer {t}"));
        let mut headers = vec![("Content-Type", "application/json")];
        if let Some(a) = &auth {
            headers.push(("Authorization", a));
        }
        let body = body.map(Value::to_string);
        let answer = host::request(method, &format!("{HOST}{path}"), &headers, body.as_deref().map(str::as_bytes), TIMEOUT_MS)?;
        if answer.status == 429 {
            self.paused_until.set(now + PAUSE_S);
            return Err(Error::Unreachable(BUSY.into()));
        }
        Ok(answer)
    }

    fn token(&self) -> Result<String> {
        if let Some((until, t)) = self.token.borrow().as_ref() {
            if host::now() < *until {
                return Ok(t.clone());
            }
        }
        let answer = self.send("POST", "/user/login", None, Some(&json!({"email": self.email, "password": self.password})))?;
        if matches!(answer.status, 400 | 401 | 403 | 404) {
            // A wrong password is not tried again and again: the account would be locked.
            self.refused_until.set(host::now() + REFUSED_S);
            return Err(Error::Invalid(REFUSED.into()));
        }
        let token = answer.json().ok().and_then(|v| v["accessToken"].as_str().map(str::to_string)).ok_or_else(|| Error::Unreachable(format!("Beem answered {}", answer.status)))?;
        *self.token.borrow_mut() = Some((host::now() + TOKEN_S, token.clone()));
        Ok(token)
    }

    fn call(&self, method: &str, path: &str, body: Option<&Value>) -> Result<Value> {
        let mut answer = self.send(method, path, Some(&self.token()?), body)?;
        if answer.status == 401 {
            self.token.take();
            answer = self.send(method, path, Some(&self.token()?), body)?;
        }
        match answer.status {
            200..=299 if answer.body.is_empty() => Ok(Value::Null),
            200..=299 => answer.json(),
            424 => Err(Error::Unreachable("the Beem battery did not answer in time".into())),
            500..=599 => Err(Error::Unreachable(format!("Beem answered {}", answer.status))),
            s => Err(Error::Invalid(format!("Beem answered {s}"))),
        }
    }

    fn devices(&self) -> Result<Value> {
        if let Some((at, known)) = self.devices.borrow().as_ref() {
            if host::now() - at < DEVICES_S {
                return Ok(known.clone());
            }
        }
        let found = self.call("GET", "/devices", None)?;
        *self.devices.borrow_mut() = Some((host::now(), found.clone()));
        Ok(found)
    }

    /// The last values of a battery, which is asked to go on sending them.
    fn live(&self, id: i64) -> Result<Value> {
        let due = self.streams.borrow().get(&id).is_none_or(|at| host::now() - at >= STREAM_S);
        if due {
            // Without it the values are older, but there.
            if self.call("POST", &format!("/batteries/{id}/data-stream?clientId=breezone-{id}"), Some(&json!({}))).is_ok() {
                self.streams.borrow_mut().insert(id, host::now());
            }
        }
        self.call("GET", &format!("/batteries/{id}/last-known-data"), None)
    }

    fn plant(&self) -> Result<Plant> {
        let devices = self.devices()?;
        let empty = vec![];
        let batteries = devices["batteries"].as_array().unwrap_or(&empty);
        let kits = devices["beemboxes"].as_array().is_some_and(|b| !b.is_empty()) || batteries.iter().any(|b| b["beemboxes"].as_array().is_some_and(|x| !x.is_empty()));
        let mut plant = Plant::default();
        if kits {
            let today = chrono::DateTime::from_timestamp(host::now(), 0).unwrap_or_default().with_timezone(&self.days.tz());
            let all = self.call("POST", "/box/summary", Some(&json!({"month": today.month(), "year": today.year()})))?;
            plant.inverters.extend(all.as_array().into_iter().flatten().filter_map(kit));
        }
        for d in batteries {
            let Some(id) = d["id"].as_i64() else { continue };
            let live = self.live(id)?;
            let settings = self.call("GET", &format!("/batteries/{id}/control-parameters"), None).unwrap_or_default();
            if let Some(mut found) = battery(d, &live, &settings) {
                // Beem gives no energy for the panels of a battery.
                for i in &mut found.inverters {
                    i.today = Some(self.days.count(&i.key, i.power));
                    let key = i.key.clone();
                    for p in &mut i.panels {
                        p.today = Some(self.days.count(&format!("{}:{}", key.replacen("inverter", "pv", 1), p.port), p.watts.unwrap_or(0.0)));
                    }
                }
                plant.append(found);
            }
        }
        if plant == Plant::default() {
            return Err(Error::Unsupported("no Beem kit nor battery on this account".into()));
        }
        Ok(plant)
    }

    /// The settings go back whole, as the application sends them.
    fn change(&self, id: i64, name: &str, value: Value) -> Result<()> {
        let path = format!("/batteries/{id}/control-parameters");
        let mut all = self.call("GET", &path, None)?;
        let fields = all.as_object_mut().ok_or_else(|| Error::Invalid("Beem did not give the settings of the battery".into()))?;
        fields.remove("isOverridden");
        fields.remove("overriddenBy");
        fields.insert(name.into(), value);
        self.call("PATCH", &path, Some(&all)).map(|_| ())
    }
}

impl Driver for Beem {
    fn open(config: Value, secret: Option<Value>) -> Result<Self> {
        let email = config["email"].as_str().map(str::trim).filter(|e| e.contains('@')).map(str::to_string);
        let password = secret.as_ref().and_then(|s| s["password"].as_str()).filter(|p| !p.is_empty()).map(str::to_string);
        let (Some(email), Some(password)) = (email, password) else {
            return Err(Error::Invalid("the address and the password of the Beem account are required".into()));
        };
        Ok(Beem {
            email,
            password,
            days: Days::new(&config),
            token: RefCell::default(),
            devices: RefCell::default(),
            streams: RefCell::default(),
            paused_until: Cell::default(),
            refused_until: Cell::default(),
        })
    }

    fn describe(&self) -> Result<Described> {
        self.devices.take();
        Ok(Described { model: "Beem Energy".into(), firmware: None, devices: self.plant()?.devices(), identity: Some(self.email.to_ascii_lowercase()) })
    }

    fn read(&self) -> Result<Vec<(String, State)>> {
        Ok(self.plant()?.states(&self.days))
    }

    fn act(&self, reference: &str, trait_name: &str, action: &str, params: &State) -> Result<()> {
        let chosen = reference.strip_prefix("battery:").and_then(|r| r.split_once('/')).and_then(|(id, what)| Some((id.parse::<i64>().ok()?, what)));
        match (chosen, trait_name, action) {
            (Some((id, "mode")), "generic.select", "set") => self.change(id, "mode", json!(solar::wanted_choice(params, &MODES)?)),
            (Some((id, "reserve")), "generic.number", "set") => self.change(id, "minSoc", json!(solar::wanted_level(params, 0.0, 100.0)?.round() as i64)),
            _ => Err(Error::Unsupported(format!("{reference}: {trait_name}.{action}"))),
        }
    }

    fn identify(_host: &str, _announced: Option<&Value>) -> Option<Found> {
        None
    }
}

module!(Beem);

#[cfg(test)]
mod tests {
    use super::*;
    use breezone_module_sdk::testing;
    use modbus::bench::field;

    const MANIFEST: &str = include_str!("../manifest.json");

    fn url(path: &str) -> String {
        format!("{HOST}{path}")
    }

    fn start(devices: &Value) -> Beem {
        testing::reset();
        testing::set_now(1_766_833_200);
        testing::answer_json("POST", &url("/user/login"), &json!({"accessToken": "tok", "userId": 12}));
        testing::answer_json("GET", &url("/devices"), devices);
        testing::open(json!({"email": "someone@example.com"}), Some(json!({"password": "secret"})))
    }

    #[test]
    fn a_kit() {
        let me = start(&json!({"beemboxes": [{"id": 7}], "batteries": []}));
        testing::respond("POST", &url("/box/summary"), |headers, body| {
            assert!(headers.contains(&("Authorization", "Bearer tok")));
            assert_eq!(body, br#"{"month":12,"year":2025}"#);
            let v = json!([
                {"boxId": 7, "name": "Terrasse", "lastProduction": "2025-12-27T10:55:00.000Z", "wattHour": 212, "totalDay": 640, "totalMonth": 9000},
                {"boxId": 8, "name": "Garage", "lastProduction": "2025-12-26T16:00:00.000Z", "wattHour": 30, "totalDay": 0}
            ]);
            host::Answer { status: 201, body: v.to_string().into_bytes(), headers: vec![] }
        });
        let s = testing::check(&me, MANIFEST);
        assert_eq!((field(&s, "inverter:7", "power"), field(&s, "inverter:7", "energy_today")), (&json!(212.0), &json!(0.64)));
        assert_eq!(field(&s, "inverter:8", "power"), &json!(0.0), "asleep since the day before");
        assert_eq!(testing::requests().iter().filter(|r| r.contains("login")).count(), 1);
    }

    #[test]
    fn a_battery() {
        let me = start(&json!({"batteries": [{"id": 5, "serialNumber": "RX7000001", "name": "Maison", "capacityInKwh": 6.7}]}));
        testing::answer_json("POST", &url("/batteries/5/data-stream?clientId=breezone-5"), &json!({}));
        testing::answer_json(
            "GET",
            &url("/batteries/5/last-known-data"),
            &json!({"solarPower": 2400, "batteryPower": 1700, "meterPower": 300, "soc": 71, "mppt1Power": 1300, "mppt2Power": 1100, "totalEnergyImported": 812.5, "totalEnergyExported": 402.1}),
        );
        testing::answer_json("GET", &url("/batteries/5/control-parameters"), &json!({"mode": "auto", "minSoc": 20, "isOverridden": false, "allowChargeFromGrid": false}));
        testing::respond("PATCH", &url("/batteries/5/control-parameters"), |_, body| {
            let v = host::Answer { status: 200, body: body.to_vec(), headers: vec![] }.json().unwrap();
            assert_eq!(v, json!({"mode": "advanced", "minSoc": 20, "allowChargeFromGrid": false}));
            host::Answer { status: 200, body: vec![], headers: vec![] }
        });
        let s = testing::check(&me, MANIFEST);
        let v = |r: &str, k: &str| field(&s, r, k).clone();
        assert_eq!((v("inverter:battery5", "power"), v("pv:battery5:2", "power")), (json!(2400.0), json!(1100.0)));
        assert_eq!((v("meter:5", "power"), v("meter:5", "energy_in"), v("battery:5", "power"), v("battery:5", "soc")), (json!(-300.0), json!(812.5), json!(1700.0), json!(71)));
        assert_eq!((v("battery:5/mode", "value"), v("battery:5/reserve", "value")), (json!("Automatique"), json!(20.0)));
        me.act("battery:5/mode", "generic.select", "set", json!({"value": "Avancé"}).as_object().unwrap()).unwrap();
        assert_eq!(testing::requests().iter().filter(|r| r.contains("data-stream")).count(), 1);
        testing::set_now(1_766_833_200 + 600);
        let s = testing::check(&me, MANIFEST);
        assert_eq!((field(&s, "inverter:battery5", "energy_today"), field(&s, "pv:battery5:1", "energy_today")), (&json!(0.4), &json!(0.217)));
    }

    #[test]
    fn a_refusal_and_too_many_requests() {
        let me = start(&json!({}));
        testing::answer("POST", &url("/user/login"), 401, "{}");
        assert!(matches!(me.read(), Err(Error::Invalid(_))));
        assert!(me.read().is_err());
        assert_eq!(testing::requests().len(), 1, "a wrong password is not tried again at once");

        let me = start(&json!({}));
        testing::answer("GET", &url("/devices"), 429, "");
        assert!(matches!(me.read(), Err(Error::Unreachable(_))));
        let before = testing::requests().len();
        assert!(me.read().is_err());
        assert_eq!(testing::requests().len(), before);
    }
}

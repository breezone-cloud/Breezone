//! AlphaESS storage systems through their official open API (openapi.alphaess.com): an AppID and an
//! AppSecret created on open.alphaess.com, where the systems are then added by serial number.
//!
//! Each request carries `sign` = SHA-512 of the AppID, the AppSecret and the time in seconds.
//! `getEssList` lists the systems, `getLastPowerData` gives the powers (the grid positive when the
//! house takes, the battery when it gives: turned round here), `getOneDateEnergyBySn` the energies of
//! the day, `getSumDataForCustomer` the lifetime production.

use breezone_module_sdk::{host, module, Described, Driver, Error, Found, Result, State, Value};
use sha2::{Digest, Sha512};
use solar::{num, Battery, Days, Inverter, Meter, Panel, Plant};
use std::cell::{Cell, RefCell};
use std::collections::BTreeMap;

const HOST: &str = "https://openapi.alphaess.com/api";
const TIMEOUT_MS: u32 = 15_000;
const ENERGY_S: i64 = 600;
const LIST_S: i64 = 86_400;
const REFUSED_S: i64 = 3600;
const REFUSED: &str = "AlphaESS refuses this AppID or AppSecret: check them on open.alphaess.com";

#[derive(Debug, Clone, Default, PartialEq)]
struct System {
    serial: String,
    model: String,
    capacity: Option<f64>,
}

/// Energies of the day, and the lifetime production, in kWh.
#[derive(Debug, Clone, Copy, Default)]
struct Energy {
    today: Option<f64>,
    total: Option<f64>,
    taken: Option<f64>,
    given: Option<f64>,
}

pub struct AlphaEss {
    id: String,
    secret: String,
    days: Days,
    systems: RefCell<Option<(i64, Vec<System>)>>,
    energy: RefCell<BTreeMap<String, (i64, Energy)>>,
    refused: Cell<i64>,
}

fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|b| format!("{b:02x}")).collect()
}

fn plant_of(system: &System, many: bool, live: &Value, energy: Energy) -> Plant {
    let v = |k: &str| num(&live[k]);
    let suffix = if many { format!(":{}", system.serial) } else { String::new() };
    let named = |what: &str| if many { format!("AlphaESS {what} {}", system.serial) } else { format!("AlphaESS {what}") };
    let detail = &live["ppvDetail"];
    let panels = (1..=4u16).filter_map(|n| Some((n, num(&detail[format!("ppv{n}")])?))).map(|(port, watts)| Panel { port, watts: Some(watts), ..Panel::default() }).collect();
    let grid = &live["pgridDetail"];
    let phases = ["pmeterL1", "pmeterL2", "pmeterL3"].map(|k| num(&grid[k]));
    let mut plant = Plant::default();
    plant.inverters.push(Inverter {
        key: format!("inverter{suffix}"),
        name: named(&system.model),
        power: v("ppv").unwrap_or(0.0),
        today: energy.today,
        total: energy.total,
        panels,
        ..Inverter::default()
    });
    plant.meters.push(Meter {
        key: format!("meter{suffix}"),
        name: named("réseau"),
        power: v("pgrid").unwrap_or(0.0),
        phases: if phases[1].is_some_and(|w| w != 0.0) { phases } else { [None; 3] },
        energy_in: energy.taken,
        energy_out: energy.given,
        ..Meter::default()
    });
    plant.batteries.push(Battery { key: format!("battery{suffix}"), name: named("batterie"), soc: v("soc"), power: -v("pbat").unwrap_or(0.0), capacity: system.capacity });
    plant
}

impl AlphaEss {
    fn call(&self, path: &str) -> Result<Value> {
        let now = host::now();
        if self.refused.get() > 0 && now - self.refused.get() < REFUSED_S {
            return Err(Error::Invalid(REFUSED.into()));
        }
        let time = now.to_string();
        let sign = hex(&Sha512::digest(format!("{}{}{time}", self.id, self.secret).as_bytes()));
        let headers = [("appId", self.id.as_str()), ("timeStamp", time.as_str()), ("sign", sign.as_str()), ("Content-Type", "application/json")];
        let answer = host::request("GET", &format!("{HOST}{path}"), &headers, None, TIMEOUT_MS)?;
        let said = answer.json().map_err(|_| Error::Unreachable(format!("AlphaESS answered {}", answer.status)))?;
        match said["code"].as_i64() {
            Some(200) => Ok(said["data"].clone()),
            // Unknown AppID, signature refused.
            Some(6002 | 6005 | 6007 | 6009) => {
                self.refused.set(now);
                Err(Error::Invalid(REFUSED.into()))
            }
            Some(6053) => Err(Error::Unreachable("AlphaESS receives too many requests".into())),
            code => Err(Error::Invalid(format!("AlphaESS: error {} {}", code.unwrap_or(-1), said["msg"].as_str().unwrap_or_default()))),
        }
    }

    fn systems(&self) -> Result<Vec<System>> {
        if let Some((at, known)) = self.systems.borrow().as_ref() {
            if host::now() - at < LIST_S {
                return Ok(known.clone());
            }
        }
        let said = self.call("/getEssList")?;
        let found: Vec<System> = (said.as_array().into_iter().flatten())
            .filter_map(|s| {
                let serial = s["sysSn"].as_str().filter(|s| !s.is_empty() && s.bytes().all(|b| b.is_ascii_alphanumeric()))?.to_string();
                Some(System { serial, model: s["minv"].as_str().unwrap_or("onduleur").to_string(), capacity: num(&s["cobat"]) })
            })
            .collect();
        if found.is_empty() {
            return Err(Error::Unsupported("no system on this AlphaESS account: add it by its serial number on open.alphaess.com".into()));
        }
        *self.systems.borrow_mut() = Some((host::now(), found.clone()));
        Ok(found)
    }

    fn energy(&self, serial: &str) -> Result<Energy> {
        if let Some((_, known)) = self.energy.borrow().get(serial).filter(|(at, _)| host::now() - at < ENERGY_S) {
            return Ok(*known);
        }
        let day = self.call(&format!("/getOneDateEnergyBySn?sysSn={serial}&queryDate={}", self.days.date()))?;
        let all = self.call(&format!("/getSumDataForCustomer?sysSn={serial}"))?;
        let found = Energy { today: num(&day["epv"]), total: num(&all["epvtotal"]), taken: num(&day["eInput"]), given: num(&day["eOutput"]) };
        self.energy.borrow_mut().insert(serial.to_string(), (host::now(), found));
        Ok(found)
    }

    fn plant(&self) -> Result<Plant> {
        let systems = self.systems()?;
        let mut plant = Plant::default();
        for s in &systems {
            let live = self.call(&format!("/getLastPowerData?sysSn={}", s.serial))?;
            plant.append(plant_of(s, systems.len() > 1, &live, self.energy(&s.serial)?));
        }
        Ok(plant)
    }
}

impl Driver for AlphaEss {
    fn open(config: Value, secret: Option<Value>) -> Result<Self> {
        let id = config["app_id"].as_str().map(str::trim).filter(|i| !i.is_empty() && i.bytes().all(|b| b.is_ascii_graphic()));
        let key = solar::secret_of(secret.as_ref(), "app_secret");
        match (id, key) {
            (Some(id), Some(secret)) => {
                Ok(AlphaEss { id: id.into(), secret, days: Days::new(&config), systems: RefCell::default(), energy: RefCell::default(), refused: Cell::default() })
            }
            _ => Err(Error::Invalid("the AppID and the AppSecret of AlphaESS are required".into())),
        }
    }

    fn describe(&self) -> Result<Described> {
        let first = self.systems()?[0].clone();
        Ok(Described { model: format!("AlphaESS {}", first.model), firmware: None, devices: self.plant()?.devices(), identity: Some(first.serial) })
    }

    fn read(&self) -> Result<Vec<(String, State)>> {
        Ok(self.plant()?.states(&self.days))
    }

    fn act(&self, reference: &str, trait_name: &str, action: &str, _params: &State) -> Result<()> {
        Err(Error::Unsupported(format!("{reference}: {trait_name}.{action}")))
    }

    fn identify(_host: &str, _announced: Option<&Value>) -> Option<Found> {
        None
    }
}

module!(AlphaEss);

#[cfg(test)]
mod tests {
    use super::*;
    use breezone_module_sdk::{json, testing};
    use modbus::bench::field;

    const MANIFEST: &str = include_str!("../manifest.json");

    fn ok(path: &str, data: &Value) {
        testing::answer_json("GET", &format!("{HOST}{path}"), &json!({"code": 200, "msg": "Success", "data": data}));
    }

    fn start(serials: &[&str]) -> AlphaEss {
        testing::reset();
        testing::set_now(1_766_800_000);
        ok("/getEssList", &json!(serials.iter().map(|s| json!({"sysSn": s, "minv": "SMILE5-INV", "cobat": 10.1, "popv": 6.0})).collect::<Vec<_>>()));
        for s in serials {
            ok(
                &format!("/getLastPowerData?sysSn={s}"),
                &json!({"ppv": 3100.0, "ppvDetail": {"ppv1": 1600.0, "ppv2": 1500.0, "ppv3": null}, "pload": 600.0, "soc": 45.2, "pgrid": -500.0, "pgridDetail": {"pmeterL1": -500.0, "pmeterL2": 0.0}, "pbat": -2000.0}),
            );
            ok(&format!("/getOneDateEnergyBySn?sysSn={s}&queryDate=2025-12-27"), &json!({"epv": 9.4, "eInput": 1.2, "eOutput": 3.3}));
            ok(&format!("/getSumDataForCustomer?sysSn={s}"), &json!({"epvtotal": 12_345.6}));
        }
        testing::open(json!({"app_id": "alpha1"}), Some(json!({"app_secret": "s3cret"})))
    }

    #[test]
    fn a_system() {
        let me = start(&["AL2002021090001"]);
        let s = testing::check(&me, MANIFEST);
        let v = |r: &str, k: &str| field(&s, r, k).clone();
        assert_eq!(
            (v("inverter", "power"), v("inverter", "energy_today"), v("inverter", "energy_total"), v("pv:2", "power")),
            (json!(3100.0), json!(9.4), json!(12_345.6), json!(1500.0))
        );
        assert_eq!((v("meter", "power"), v("meter", "energy_out"), v("meter", "power_a")), (json!(-500.0), json!(3.3), Value::Null));
        assert_eq!((v("battery", "power"), v("battery", "soc"), v("battery", "capacity")), (json!(2000.0), json!(45), json!(10.1)));
        let before = testing::requests().len();
        me.read().unwrap();
        assert_eq!(testing::requests().len() - before, 1, "the energies less often");
    }

    #[test]
    fn two_systems_and_a_refusal() {
        let me = start(&["AL1", "AL2"]);
        let s = testing::check(&me, MANIFEST);
        assert_eq!((field(&s, "battery:AL2", "soc"), field(&s, "pv:AL1:1", "inverter")), (&json!(45), &json!("inverter:AL1")));

        let me = start(&["AL1"]);
        testing::answer_json("GET", &format!("{HOST}/getEssList"), &json!({"code": 6007, "msg": "sign check error"}));
        assert!(matches!(me.read(), Err(Error::Invalid(m)) if m == REFUSED));
        let before = testing::requests().len();
        assert!(me.read().is_err());
        assert_eq!(testing::requests().len(), before);
    }
}

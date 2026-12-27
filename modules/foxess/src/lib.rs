//! FoxESS inverters through the official API of FoxCloud (« Open API », a key created on the site).
//!
//! * `POST /op/v0/device/list` {currentPage, pageSize}: the inverters;
//! * `POST /op/v1/device/real/query` {sns, variables}: their last values, in kW, V, A;
//! * `GET /op/v0/device/generation?sn=`: today's energy and the lifetime one, in kWh;
//! * `GET|POST /op/v0/device/battery/soc/get|set`: the charge kept.
//!
//! Each request is signed by the MD5 of the path, the key and the time, joined by the four
//! characters `\r\n` as they are written here, not by line ends. FoxESS wants a second between two
//! requests and allows 1440 a day for each inverter; its values change every five minutes or so.
//! The local Modbus is not used: its registers change from one model to the next.

use breezone_module_sdk::{host, json, module, Described, Driver, Error, Found, Result, State, Value};
use md5::{Digest, Md5};
use solar::{num, Battery, Days, Inverter, Level, Meter, Panel, Plant};
use std::cell::{Cell, RefCell};
use std::collections::BTreeMap;

const HOST: &str = "https://www.foxesscloud.com";
const TIMEOUT_MS: u32 = 15_000;
const BETWEEN_MS: u32 = 1100;
/// How often what moves slowly is asked: the energies, then the settings.
const ENERGY_S: i64 = 900;
const SETTINGS_S: i64 = 3600;
/// What FoxESS did not give is asked again after this long: the requests of a day are counted.
const AGAIN_S: i64 = 900;
const LIST_S: i64 = 86_400;
const MAX_INPUTS: u16 = 6;
/// A key refused is tried again only then.
const REFUSED_S: i64 = 3600;
const REFUSED: &str = "FoxESS refuses this API key: create another one on foxesscloud.com, then type it here";

#[derive(Debug, Clone, Default)]
struct Device {
    serial: String,
    model: String,
}

/// Today's energy and the lifetime one.
type Energy = (Option<f64>, Option<f64>);
/// The charge kept off the grid, then on it.
type Reserve = (f64, f64);

/// Something asked now and then, with when it was.
type Dated<T> = Option<(i64, T)>;

/// What moves slowly: its last value, and when it is to be asked again.
struct Slow<T> {
    due: i64,
    last: Option<T>,
}

impl<T> Default for Slow<T> {
    fn default() -> Self {
        Slow { due: 0, last: None }
    }
}

impl<T: Clone> Slow<T> {
    /// After an error of FoxESS, the last value stays.
    fn get(&mut self, every_s: i64, ask: impl FnOnce() -> Result<Option<T>>) -> Result<Option<T>> {
        let now = host::now();
        if now >= self.due {
            match ask() {
                Ok(v) => *self = Slow { due: now + every_s, last: v },
                Err(Error::Invalid(m)) if m != REFUSED => self.due = now + AGAIN_S,
                Err(e) => return Err(e),
            }
        }
        Ok(self.last.clone())
    }
}

/// The energies come with the day they are of.
#[derive(Default)]
struct Kept {
    energy: Slow<(String, Energy)>,
    reserve: Slow<Reserve>,
}

pub struct FoxEss {
    key: String,
    days: Days,
    devices: RefCell<Dated<Vec<Device>>>,
    slow: RefCell<BTreeMap<String, Kept>>,
    asked: Cell<bool>,
    refused: Cell<i64>,
}

fn fresh<T: Clone>(kept: &Dated<T>, for_s: i64) -> Option<T> {
    kept.as_ref().filter(|(at, _)| (0..for_s).contains(&(host::now() - at))).map(|(_, v)| v.clone())
}

fn signature(path: &str, key: &str, ms: i64) -> String {
    Md5::digest(format!(r"{path}\r\n{key}\r\n{ms}").as_bytes()).iter().map(|b| format!("{b:02x}")).collect()
}

/// A serial number goes in addresses.
fn plain(serial: &str) -> bool {
    !serial.is_empty() && serial.bytes().all(|b| b.is_ascii_alphanumeric())
}

/// The variables asked: the more there are, the longer FoxESS takes.
fn variables() -> Vec<String> {
    let mut all: Vec<String> =
        ["pvPower", "generationPower", "feedinPower", "gridConsumptionPower", "batChargePower", "batDischargePower", "SoC", "invTemperation", "RVolt", "RFreq"]
            .map(str::to_string)
            .to_vec();
    for n in 1..=MAX_INPUTS {
        all.extend([format!("pv{n}Volt"), format!("pv{n}Current"), format!("pv{n}Power")]);
    }
    all
}

/// The devices of an inverter from its last values.
fn plant_of(d: &Device, many: bool, values: &BTreeMap<String, f64>, energy: Energy, reserve: Option<Reserve>) -> Plant {
    let v = |k: &str| values.get(k).copied();
    let watts = |k: &str| v(k).map(|kw| kw * 1000.0);
    let suffix = if many { format!(":{}", d.serial) } else { String::new() };
    let named = |what: &str| if many { format!("FoxESS {what} {}", d.serial) } else { format!("FoxESS {what}") };
    let mut plant = Plant::default();

    let panels = (1..=MAX_INPUTS)
        // FoxESS gives an input the inverter does not have at zero, or not at all.
        .filter(|n| v(&format!("pv{n}Volt")).is_some_and(|x| x > 0.0) || *n == 1 || host::store_get(&format!("pv:{}:{n}", d.serial)).is_some())
        .map(|n| Panel { port: n, volts: v(&format!("pv{n}Volt")), amps: v(&format!("pv{n}Current")), watts: watts(&format!("pv{n}Power")), ..Panel::default() })
        .collect();
    plant.inverters.push(Inverter {
        key: format!("inverter{suffix}"),
        name: format!("FoxESS {}", d.model),
        power: watts("pvPower").or_else(|| watts("generationPower")).unwrap_or(0.0),
        voltage: v("RVolt"),
        frequency: v("RFreq"),
        temperature: v("invTemperation"),
        today: energy.0,
        total: energy.1,
        panels,
    });
    if v("gridConsumptionPower").is_some() || v("feedinPower").is_some() {
        plant.meters.push(Meter {
            key: format!("meter{suffix}"),
            name: named("réseau"),
            power: watts("gridConsumptionPower").unwrap_or(0.0) - watts("feedinPower").unwrap_or(0.0),
            ..Meter::default()
        });
    }
    // Without a battery, FoxESS says a charge of zero.
    if v("SoC").is_some_and(|s| s > 0.0) || reserve.is_some() {
        let key = format!("battery{suffix}");
        plant.batteries.push(Battery {
            key: key.clone(),
            name: named("batterie"),
            soc: v("SoC"),
            power: watts("batChargePower").unwrap_or(0.0) - watts("batDischargePower").unwrap_or(0.0),
            capacity: None,
        });
        if let Some((_, on_grid)) = reserve {
            plant.levels.push(Level {
                key: format!("{key}/reserve"),
                name: "Charge minimale de la batterie".into(),
                value: on_grid,
                min: 10.0,
                max: 100.0,
                step: 1.0,
                unit: "%".into(),
            });
        }
    }
    plant
}

impl FoxEss {
    /// `path` is signed; `query` is not.
    fn call(&self, method: &str, path: &str, query: &str, body: Option<Value>) -> Result<Value> {
        if (1..REFUSED_S).contains(&(host::now() - self.refused.get() + 1)) {
            return Err(Error::Invalid(REFUSED.into()));
        }
        if self.asked.replace(true) {
            host::wait(BETWEEN_MS);
        }
        let ms = host::now() * 1000;
        let (time, sign) = (ms.to_string(), signature(path, &self.key, ms));
        let headers = [("token", self.key.as_str()), ("lang", "en"), ("timestamp", time.as_str()), ("signature", sign.as_str()), ("Content-Type", "application/json")];
        let body = body.map(|b| b.to_string());
        let answer = host::request(method, &format!("{HOST}{path}{query}"), &headers, body.as_deref().map(str::as_bytes), TIMEOUT_MS)?;
        let said = if answer.status == 401 { json!({"errno": 41808}) } else { answer.json().map_err(|_| Error::Unreachable(format!("FoxESS answered {}", answer.status)))? };
        match said["errno"].as_i64() {
            Some(0) => Ok(said["result"].clone()),
            Some(41808 | 41809) => {
                self.refused.set(host::now());
                Err(Error::Invalid(REFUSED.into()))
            }
            Some(40400 | 40402) => Err(Error::Unreachable("FoxESS receives too many requests with this key today".into())),
            code => Err(Error::Invalid(format!("FoxESS: error {} {}", code.unwrap_or(-1), said["msg"].as_str().unwrap_or_default()))),
        }
    }

    fn devices(&self) -> Result<Vec<Device>> {
        if let Some(known) = fresh(&self.devices.borrow(), LIST_S) {
            return Ok(known);
        }
        let said = self.call("POST", "/op/v0/device/list", "", Some(json!({"currentPage": 1, "pageSize": 25})))?;
        let found: Vec<Device> = (said["data"].as_array().into_iter().flatten())
            .filter_map(|d| {
                let serial = d["deviceSN"].as_str().filter(|s| plain(s))?.to_string();
                Some(Device { serial, model: d["deviceType"].as_str().unwrap_or("onduleur").to_string() })
            })
            .collect();
        if found.is_empty() {
            return Err(Error::Unsupported("no inverter on this FoxESS account".into()));
        }
        *self.devices.borrow_mut() = Some((host::now(), found.clone()));
        Ok(found)
    }

    /// The last values of each inverter, by serial number.
    fn live(&self, devices: &[Device]) -> Result<BTreeMap<String, BTreeMap<String, f64>>> {
        let sns: Vec<&str> = devices.iter().map(|d| d.serial.as_str()).collect();
        let said = self.call("POST", "/op/v1/device/real/query", "", Some(json!({"sns": sns, "variables": variables()})))?;
        let mut out = BTreeMap::new();
        for one in said.as_array().into_iter().flatten() {
            let Some(serial) = one["deviceSN"].as_str() else { continue };
            let values = one["datas"].as_array().into_iter().flatten().filter_map(|d| Some((d["variable"].as_str()?.to_string(), num(&d["value"])?))).collect();
            out.insert(serial.to_string(), values);
        }
        Ok(out)
    }

    /// The energies and the charge kept: none for an inverter that does not give it (no battery).
    fn slow(&self, serial: &str) -> Result<(Energy, Option<Reserve>)> {
        let mut all = self.slow.borrow_mut();
        let kept = all.entry(serial.to_string()).or_default();
        let day = self.days.date();
        let energy = kept.energy.get(ENERGY_S, || {
            let v = self.call("GET", "/op/v0/device/generation", &format!("?sn={serial}"), None)?;
            Ok(Some((day.clone(), (num(&v["today"]), num(&v["cumulative"])))))
        })?;
        // What was counted the day before is not today's.
        let energy = energy.map_or((None, None), |(d, (today, total))| (today.filter(|_| d == day), total));
        let reserve = kept.reserve.get(SETTINGS_S, || self.reserve(serial))?;
        Ok((energy, reserve))
    }

    fn reserve(&self, serial: &str) -> Result<Option<Reserve>> {
        let v = self.call("GET", "/op/v0/device/battery/soc/get", &format!("?sn={serial}"), None)?;
        Ok(num(&v["minSoc"]).zip(num(&v["minSocOnGrid"])).filter(|(_, on)| *on > 0.0))
    }

    fn plant(&self) -> Result<Plant> {
        let devices = self.devices()?;
        let live = self.live(&devices)?;
        let none = BTreeMap::new();
        let mut plant = Plant::default();
        for d in &devices {
            let values = live.get(&d.serial).unwrap_or(&none);
            // An input seen once stays, at night too.
            for n in 2..=MAX_INPUTS {
                let key = format!("pv:{}:{n}", d.serial);
                if values.get(&format!("pv{n}Volt")).is_some_and(|x| *x > 0.0) && host::store_get(&key).is_none() {
                    host::store_set(&key, Some(b"1"));
                }
            }
            let (energy, reserve) = self.slow(&d.serial)?;
            plant.append(plant_of(d, devices.len() > 1, values, energy, reserve));
        }
        Ok(plant)
    }
}

impl Driver for FoxEss {
    fn open(config: Value, secret: Option<Value>) -> Result<Self> {
        let key = solar::secret_of(secret.as_ref(), "api_key").unwrap_or_default();
        if key.is_empty() || !key.bytes().all(|b| b.is_ascii_graphic()) {
            return Err(Error::Invalid("the API key of FoxESS is required".into()));
        }
        Ok(FoxEss { key, days: Days::new(&config), devices: RefCell::default(), slow: RefCell::default(), asked: Cell::default(), refused: Cell::default() })
    }

    fn describe(&self) -> Result<Described> {
        let devices = self.devices()?;
        Ok(Described { model: format!("FoxESS {}", devices[0].model), firmware: None, devices: self.plant()?.devices(), identity: Some(devices[0].serial.clone()) })
    }

    fn read(&self) -> Result<Vec<(String, State)>> {
        Ok(self.plant()?.states(&self.days))
    }

    fn act(&self, reference: &str, trait_name: &str, action: &str, params: &State) -> Result<()> {
        let devices = self.devices()?;
        let chosen = devices.iter().find(|d| reference == "battery/reserve" || reference == format!("battery:{}/reserve", d.serial));
        match (chosen, trait_name, action) {
            (Some(d), "generic.number", "set") => {
                let wanted = solar::wanted_level(params, 10.0, 100.0)?.round();
                // Both are written together. The charge kept off the grid stays, but cannot be above
                // the other one: without knowing it, nothing is written.
                let (off, _) = self.reserve(&d.serial)?.ok_or_else(|| Error::Invalid("FoxESS does not give the charge this battery keeps".into()))?;
                let off = off.min(wanted);
                self.call("POST", "/op/v0/device/battery/soc/set", "", Some(json!({"sn": d.serial, "minSoc": off, "minSocOnGrid": wanted})))?;
                self.slow.borrow_mut().entry(d.serial.clone()).or_default().reserve = Slow { due: host::now() + SETTINGS_S, last: Some((off, wanted)) };
                Ok(())
            }
            _ => Err(Error::Unsupported(format!("{reference}: {trait_name}.{action}"))),
        }
    }

    fn identify(_host: &str, _announced: Option<&Value>) -> Option<Found> {
        None
    }
}

module!(FoxEss);

#[cfg(test)]
mod tests;

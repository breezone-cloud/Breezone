//! SolaX inverters through their Wi-Fi or LAN dongle, on the local network.
//!
//! The dongle answers `POST /` with `optType=ReadRealTimeData&pwd=…` (the password is its serial
//! number unless it was changed) by the registers of the inverter, as a list of numbers:
//! `{"sn", "ver", "type", "data": […], "information": […]}`. What each place of the list is
//! depends on the type. Some old dongles take the parameters in the address only.
//!
//! SolaX counts the power of the grid positive when the house gives: turned round here.

use breezone_module_sdk::{host, json, module, Described, Driver, Error, Found, Result, State, Value};
use solar::{num, Battery, Days, Inverter, Meter, Panel, Plant};
use std::cell::Cell;

const TIMEOUT_MS: u32 = 8000;

/// Where a value is in the list: one number, or two (the low word first).
#[derive(Debug, Clone, Copy)]
enum At {
    One(usize),
    Two(usize),
}
use At::{One, Two};

/// What the list of a type holds. Volts and amps are in tenths, frequencies in hundredths.
struct Map {
    types: &'static [u64],
    name: &'static str,
    /// The active powers, added together.
    ac: &'static [usize],
    volts: usize,
    frequency: usize,
    /// Volts, amps, watts of each input.
    panels: &'static [(usize, usize, usize)],
    today: Option<usize>,
    total: At,
    temperature: Option<usize>,
    /// Power given, energy given, energy taken (hundredths of kWh).
    grid: (At, At, At),
    /// Power (positive when it charges), then charge.
    batteries: &'static [(usize, usize)],
}

const MAPS: &[Map] = &[
    Map {
        types: &[15],
        name: "X1 Hybrid G4",
        ac: &[2],
        volts: 0,
        frequency: 3,
        panels: &[(4, 6, 8), (5, 7, 9)],
        today: Some(13),
        total: Two(11),
        temperature: Some(26),
        grid: (One(32), Two(34), Two(36)),
        batteries: &[(16, 18)],
    },
    Map {
        types: &[14],
        name: "X3 Hybrid G4",
        ac: &[6, 7, 8],
        volts: 0,
        frequency: 16,
        panels: &[(10, 12, 14), (11, 13, 15)],
        today: Some(82),
        total: Two(80),
        temperature: Some(54),
        grid: (Two(34), Two(86), Two(88)),
        batteries: &[(41, 103)],
    },
    Map {
        types: &[25],
        name: "X3 Ultra",
        ac: &[6, 7, 8],
        volts: 0,
        frequency: 16,
        panels: &[(10, 12, 14), (11, 13, 15), (129, 130, 131)],
        today: None,
        total: Two(80),
        temperature: Some(54),
        grid: (Two(34), Two(86), Two(88)),
        batteries: &[(41, 103), (134, 140)],
    },
    Map {
        types: &[5],
        name: "X3 Hybrid",
        ac: &[6, 7, 8],
        volts: 0,
        frequency: 15,
        panels: &[(9, 11, 13), (10, 12, 14)],
        today: Some(112),
        total: Two(89),
        temperature: None,
        grid: (One(65), Two(67), Two(69)),
        batteries: &[(26, 28)],
    },
    Map {
        types: &[16],
        name: "X3 MIC, X3 PRO",
        ac: &[6, 7, 8],
        volts: 0,
        frequency: 18,
        panels: &[(9, 12, 15), (10, 13, 16), (11, 14, 17)],
        today: Some(24),
        total: Two(22),
        temperature: None,
        grid: (Two(72), Two(74), Two(76)),
        batteries: &[],
    },
    Map {
        types: &[4, 8],
        name: "X1 Boost, X1 Mini, X1 Smart",
        ac: &[2],
        volts: 0,
        frequency: 9,
        panels: &[(3, 5, 7), (4, 6, 8)],
        today: Some(13),
        total: Two(11),
        temperature: Some(39),
        grid: (One(48), Two(50), Two(52)),
        batteries: &[],
    },
    Map {
        types: &[18, 22],
        name: "X1 G4",
        ac: &[3],
        volts: 0,
        frequency: 2,
        panels: &[(4, 8, 13), (5, 9, 14)],
        today: Some(21),
        total: Two(19),
        temperature: None,
        grid: (Two(72), Two(74), Two(76)),
        batteries: &[],
    },
];

/// What the dongle answered.
struct Answer {
    map: &'static Map,
    data: Vec<f64>,
    serial: String,
}

impl Answer {
    fn new(v: &Value) -> Result<Answer> {
        let kind = v["type"].as_u64().ok_or_else(|| Error::Unsupported("this SolaX dongle speaks an older protocol, which is not supported".into()))?;
        let map = MAPS.iter().find(|m| m.types.contains(&kind)).ok_or_else(|| Error::Unsupported(format!("SolaX inverter of type {kind}: not supported yet")))?;
        let data: Vec<f64> = v["data"].as_array().into_iter().flatten().map(|n| num(n).unwrap_or(0.0)).collect();
        if data.len() < 80 {
            return Err(Error::Invalid("the SolaX dongle answered without the values of the inverter".into()));
        }
        let serial = v["information"][2].as_str().map(str::trim).filter(|s| !s.is_empty()).or_else(|| v["sn"].as_str()).unwrap_or_default().to_string();
        Ok(Answer { map, data, serial })
    }

    fn raw(&self, i: usize) -> f64 {
        self.data.get(i).copied().unwrap_or(0.0)
    }

    fn signed(&self, i: usize) -> f64 {
        let v = self.raw(i);
        if v > 32_767.0 {
            v - 65_536.0
        } else {
            v
        }
    }

    fn whole(&self, at: At) -> f64 {
        match at {
            One(i) => self.raw(i),
            Two(i) => self.raw(i) + 65_536.0 * self.raw(i + 1),
        }
    }

    /// Some dongles leave the high word at zero below zero: the low one then has the sign.
    fn whole_signed(&self, at: At) -> f64 {
        match at {
            Two(i) if self.raw(i + 1) != 0.0 => {
                let v = self.whole(at);
                if v > 2_147_483_647.0 {
                    v - 4_294_967_296.0
                } else {
                    v
                }
            }
            Two(i) | One(i) => self.signed(i),
        }
    }

    fn plant(&self) -> Plant {
        let m = self.map;
        let panels: Vec<Panel> = (1..)
            .zip(m.panels)
            .map(|(port, (v, a, w))| Panel { port, volts: Some(self.raw(*v) / 10.0), amps: Some(self.raw(*a) / 10.0), watts: Some(self.raw(*w)), ..Panel::default() })
            .collect();
        // With a battery, what the inverter gives is not what its panels produce.
        let power = if m.batteries.is_empty() { m.ac.iter().map(|i| self.signed(*i)).sum::<f64>() } else { m.panels.iter().map(|(_, _, w)| self.raw(*w)).sum::<f64>() };
        let mut plant = Plant::default();
        plant.inverters.push(Inverter {
            key: "inverter".into(),
            name: format!("SolaX {}", m.name),
            power,
            voltage: Some(self.raw(m.volts) / 10.0),
            frequency: Some(self.raw(m.frequency) / 100.0),
            temperature: m.temperature.map(|i| self.signed(i)),
            today: m.today.map(|i| self.raw(i) / 10.0),
            total: Some(self.whole(m.total) / 10.0),
            panels,
        });
        let (given, fed, taken) = (self.whole_signed(m.grid.0), self.whole(m.grid.1) / 100.0, self.whole(m.grid.2) / 100.0);
        plant.meters.push(Meter { key: "meter".into(), name: "SolaX réseau".into(), power: -given, energy_in: Some(taken), energy_out: Some(fed), ..Meter::default() });
        for (n, (power, soc)) in (1..).zip(m.batteries) {
            // The second one is an option: empty and still, it is not there.
            if n > 1 && self.raw(*soc) == 0.0 {
                continue;
            }
            let (key, name) = if n == 1 { ("battery".to_string(), "SolaX batterie".to_string()) } else { (format!("battery:{n}"), format!("SolaX batterie {n}")) };
            plant.batteries.push(Battery { key, name, soc: Some(self.raw(*soc)), power: self.signed(*power), capacity: None });
        }
        plant
    }
}

pub struct Solax {
    host: String,
    password: String,
    days: Days,
    /// Whether the parameters go in the address.
    in_query: Cell<bool>,
}

fn ask(host_: &str, password: &str, in_query: bool, timeout_ms: u32) -> Result<Value> {
    let form = format!("optType=ReadRealTimeData&pwd={}", solar::escaped(password));
    // The dongles only answer to their own network and to this address of SolaX's application.
    let headers = [("X-Forwarded-For", "5.8.8.8"), ("Content-Type", "application/x-www-form-urlencoded")];
    let answer = if in_query {
        host::request("POST", &format!("http://{host_}/?{form}"), &headers[..1], None, timeout_ms)?
    } else {
        host::request("POST", &format!("http://{host_}/"), &headers, Some(form.as_bytes()), timeout_ms)?
    };
    if answer.status != 200 {
        return Err(Error::Invalid(format!("the SolaX dongle answered {}", answer.status)));
    }
    answer.json().map_err(|_| Error::Invalid("the SolaX dongle did not answer with values: check the serial number of the dongle".into()))
}

impl Solax {
    fn answer(&self) -> Result<Answer> {
        let first = self.in_query.get();
        let known = ask(&self.host, &self.password, first, TIMEOUT_MS);
        match known {
            Ok(v) if v["data"].is_array() => Answer::new(&v),
            Err(e @ Error::Unreachable(_)) => Err(e),
            said => {
                let v = ask(&self.host, &self.password, !first, TIMEOUT_MS)?;
                if !v["data"].is_array() {
                    said?;
                    return Err(Error::Invalid("the SolaX dongle refuses its password: it is its serial number unless it was changed".into()));
                }
                self.in_query.set(!first);
                Answer::new(&v)
            }
        }
    }
}

impl Driver for Solax {
    fn open(config: Value, secret: Option<Value>) -> Result<Self> {
        let password = solar::secret_of(secret.as_ref(), "password").unwrap_or_default();
        Ok(Solax { host: modbus::host_of(&config)?, password, days: Days::new(&config), in_query: Cell::new(false) })
    }

    fn describe(&self) -> Result<Described> {
        let a = self.answer()?;
        let devices = a.plant().devices();
        Ok(Described { model: format!("SolaX {}", a.map.name), firmware: None, devices, identity: Some(a.serial).filter(|s| !s.is_empty()) })
    }

    fn read(&self) -> Result<Vec<(String, State)>> {
        Ok(self.answer()?.plant().states(&self.days))
    }

    fn act(&self, reference: &str, trait_name: &str, action: &str, _params: &State) -> Result<()> {
        Err(Error::Unsupported(format!("{reference}: {trait_name}.{action}")))
    }

    fn diagnostic(&self) -> Result<Value> {
        let a = self.answer()?;
        Ok(json!({ "types": a.map.types, "data": a.data }))
    }

    /// The dongle says nothing without its serial number: it is not looked for.
    fn identify(_host: &str, _announced: Option<&Value>) -> Option<Found> {
        None
    }
}

module!(Solax);

#[cfg(test)]
mod tests;

//! MSunPV solar routers of Ard-Tek, on the local network.
//!
//! `GET /status.xml` holds lists separated by `;`: `inAns` (powers, outputs, temperatures),
//! `cptVals` (counters, in hexadecimal, tenths of Wh), `cmdPos` (the commands, bits in
//! hexadecimal) and `paramSys` (model, serial number, versions). `POST /index.xml` with `parS=` writes
//! the commands back, in decimal.
//!
//! The grid is positive when the house takes; the production is counted below zero there.

use breezone_module_sdk::{host, json, module, Described, Driver, Error, Found, Result, State, Value};
use solar::{Choice, Days, Inverter, Meter, Plant, Reading};

const TIMEOUT_MS: u32 = 8000;
/// The outputs: their name, and where their two bits are in the first command (forced, automatic).
const OUTPUTS: [(&str, &str, u8); 2] = [("tank", "Ballon", 0), ("heater", "Radiateur", 2)];
const MODES: [(u32, &str); 3] = [(0b10, "Automatique"), (0b01, "Marche forcée"), (0b00, "Arrêt")];
const COMMANDS: usize = 8;

struct Status {
    answers: Vec<f64>,
    counters: Vec<i64>,
    commands: Vec<u32>,
    system: Vec<String>,
}

/// The text of a tag.
fn tag<'a>(xml: &'a str, name: &str) -> Option<&'a str> {
    let from = xml.find(&format!("<{name}>"))? + name.len() + 2;
    let len = xml[from..].find(&format!("</{name}>"))?;
    Some(xml[from..from + len].trim())
}

/// A number in hexadecimal, signed on the length it is written with.
fn hex(text: &str) -> i64 {
    let v = i64::from_str_radix(text, 16).unwrap_or(0);
    let bits = 4 * text.len() as u32;
    if (4..=60).contains(&bits) && v >= 1 << (bits - 1) {
        v - (1 << bits)
    } else {
        v
    }
}

impl Status {
    fn parse(xml: &str) -> Option<Status> {
        let list = |name: &str| tag(xml, name).map(|t| t.split(';').map(str::trim).map(str::to_string).collect::<Vec<String>>());
        let mut found = Status {
            answers: list("inAns")?.iter().map(|v| v.replace(',', ".").parse().unwrap_or(0.0)).collect(),
            counters: list("cptVals")?.iter().map(|v| hex(v)).collect(),
            commands: list("cmdPos")?.iter().filter_map(|v| u32::from_str_radix(v, 16).ok()).collect(),
            system: list("paramSys")?,
        };
        // What the house, the tank and the heater took is never below zero: their first digit is not a sign.
        let written = list("cptVals")?;
        for i in [0, 4, 5] {
            if let (Some(counter), Some(text)) = (found.counters.get_mut(i), written.get(i)) {
                *counter = hex(&format!("00{text}"));
            }
        }
        (found.answers.len() >= 8 && found.counters.len() >= 4 && found.system.len() >= 8).then_some(found)
    }

    /// The big model counts its outputs in W, the small one says how open they are.
    fn in_watts(&self) -> bool {
        self.system[5].contains("4_4") || self.system[5].contains("4x4")
    }

    fn plant(&self) -> Plant {
        let mut plant = Plant::default();
        // Tenths of Wh, whatever their sign.
        let kwh = |i: usize| self.counters.get(i).map(|v| v.abs() as f64 / 10_000.0);
        plant.inverters.push(Inverter {
            key: "inverter".into(),
            name: "MSunPV production".into(),
            power: -self.answers[1],
            today: kwh(2),
            total: self.counters.get(3).map(|v| v.abs() as f64 / 10.0),
            ..Inverter::default()
        });
        plant.meters.push(Meter {
            key: "meter".into(),
            name: "MSunPV réseau".into(),
            power: self.answers[0],
            // Counters of the day: Breezone takes what they add from one read to the next.
            energy_in: kwh(0),
            energy_out: kwh(1),
            ..Meter::default()
        });
        for (n, (key, name, shift)) in OUTPUTS.into_iter().enumerate() {
            let value = self.answers[2 + n];
            if self.in_watts() {
                plant.meters.push(Meter { key: key.into(), name: format!("MSunPV {name}"), power: value, energy_in: kwh(4 + n), load: true, ..Meter::default() });
            } else {
                plant.readings.push(Reading { key: key.into(), name: format!("MSunPV {name} ouverture"), value: (value / 4.0).round(), unit: "%".into() });
            }
            if let Some(bits) = self.commands.first() {
                let now = bits >> shift & 0b11;
                plant.choices.push(Choice {
                    key: format!("{key}/mode"),
                    name: format!("MSunPV {name} mode"),
                    // Both bits: the router follows the forced one.
                    value: MODES.iter().find(|(c, _)| *c == now).map_or(MODES[1].1, |(_, n)| n).into(),
                    options: MODES.iter().map(|(_, n)| (*n).to_string()).collect(),
                });
            }
        }
        for (i, key, name) in [(5, "temperature:tank", "MSunPV Ballon"), (6, "temperature:bathroom", "MSunPV Salle de bain"), (7, "temperature:room", "MSunPV Pièce")] {
            // Without a sensor, the router says zero or a value no sensor gives.
            let t = self.answers[i];
            if t != 0.0 && (-40.0..=120.0).contains(&t) {
                plant.readings.push(Reading { key: key.into(), name: name.into(), value: t, unit: "°C".into() });
            }
        }
        plant
    }

    /// The commands written back, with the two bits of an output changed.
    fn with(&self, shift: u8, mode: u32) -> Option<String> {
        let mut all = self.commands.get(..COMMANDS)?.to_vec();
        // Only the first four bits are commands of the outputs.
        all[0] = all[0] & !(0b11 << shift) | mode << shift;
        Some(all.iter().map(|v| format!("{v};")).collect())
    }
}

pub struct MsunPv {
    host: String,
    days: Days,
}

fn status(host_: &str, timeout_ms: u32) -> Result<Status> {
    let answer = host::request("GET", &format!("http://{host_}/status.xml"), &[], None, timeout_ms)?;
    if answer.status != 200 {
        return Err(Error::Invalid(format!("the router answered {}", answer.status)));
    }
    Status::parse(&String::from_utf8_lossy(&answer.body)).ok_or_else(|| Error::Unsupported("not an MSunPV router".into()))
}

impl Driver for MsunPv {
    fn open(config: Value, _secret: Option<Value>) -> Result<Self> {
        Ok(MsunPv { host: modbus::host_of(&config)?, days: Days::new(&config) })
    }

    fn describe(&self) -> Result<Described> {
        let s = status(&self.host, TIMEOUT_MS)?;
        Ok(Described {
            model: format!("MSunPV {}", s.system[5]).trim().to_string(),
            firmware: s.system.get(9).cloned().filter(|v| !v.is_empty()),
            devices: s.plant().devices(),
            identity: Some(s.system[7].clone()).filter(|v| !v.is_empty()),
        })
    }

    fn read(&self) -> Result<Vec<(String, State)>> {
        Ok(status(&self.host, TIMEOUT_MS)?.plant().states(&self.days))
    }

    fn act(&self, reference: &str, trait_name: &str, action: &str, params: &State) -> Result<()> {
        let output = OUTPUTS.iter().find(|(key, _, _)| reference.strip_suffix("/mode") == Some(key));
        match (output, trait_name, action) {
            (Some((_, _, shift)), "generic.select", "set") => {
                let mode = solar::wanted_choice(params, &MODES)?;
                let commands = status(&self.host, TIMEOUT_MS)?.with(*shift, mode).ok_or_else(|| Error::Invalid("the router did not give its commands".into()))?;
                let headers = [("Content-Type", "application/x-www-form-urlencoded")];
                let body = format!("parS={}", solar::escaped(&commands));
                let answer = host::request("POST", &format!("http://{}/index.xml", self.host), &headers, Some(body.as_bytes()), TIMEOUT_MS)?;
                if answer.status == 200 {
                    Ok(())
                } else {
                    Err(Error::Invalid(format!("the router answered {}", answer.status)))
                }
            }
            _ => Err(Error::Unsupported(format!("{reference}: {trait_name}.{action}"))),
        }
    }

    fn diagnostic(&self) -> Result<Value> {
        let answer = host::request("GET", &format!("http://{}/status.xml", self.host), &[], None, TIMEOUT_MS)?;
        Ok(json!({ "status": String::from_utf8_lossy(&answer.body) }))
    }

    fn identify(host_: &str, announced: Option<&Value>) -> Option<Found> {
        if announced.is_some() {
            return None;
        }
        let s = status(host_, 2500).ok()?;
        Some(Found { model: "MSunPV".into(), device_id: Some(s.system[7].clone()).filter(|v| !v.is_empty()), ..Found::default() })
    }
}

module!(MsunPv);

#[cfg(test)]
mod tests {
    use super::*;
    use breezone_module_sdk::testing;
    use modbus::bench::field;

    const MANIFEST: &str = include_str!("../manifest.json");
    const URL: &str = "http://192.168.1.88/status.xml";

    fn xml(model: &str, commands: &str) -> String {
        format!(
            "<xml><rtcc>1;2</rtcc><inAns>-320,5;-1850,0;200,0;0,0;231,2;52,4;0,0;19,5;0,0;0,0;0,0;0,0;0,0;0,0;0,0;0,0;</inAns>\
             <cmdPos>{commands}</cmdPos><cptVals>9C40;FFFFB1E0;FFFE7960;FFFF63C0;7530;0;</cptVals>\
             <paramSys>12:00:00;27/12/2026;On;00:00;1;{model};5.0.1;0000211;104d;104a</paramSys><rssi>-60;60</rssi></xml>"
        )
    }

    fn start(model: &str, commands: &str) -> MsunPv {
        testing::reset();
        testing::set_now(1_766_800_000);
        testing::answer("GET", URL, 200, xml(model, commands));
        testing::open(json!({"host": "192.168.1.88"}), None)
    }

    #[test]
    fn the_big_model() {
        let me = start("MS_PV4_4d", "2;0;0;0;0;0;0;2;");
        assert_eq!(me.describe().unwrap().identity.as_deref(), Some("0000211"));
        let s = testing::check(&me, MANIFEST);
        let v = |r: &str, k: &str| field(&s, r, k).clone();
        assert_eq!((v("inverter", "power"), v("inverter", "energy_today"), v("inverter", "energy_total")), (json!(1850.0), json!(10.0), json!(4000.0)));
        assert_eq!((v("meter", "power"), v("meter", "energy_out")), (json!(-320.5), json!(2.0)));
        assert_eq!(v("meter", "energy_in"), json!(4.0), "9C40 is not below zero");
        assert_eq!(
            (v("tank", "power"), v("tank", "energy_in"), v("tank/mode", "value"), v("heater/mode", "value")),
            (json!(200.0), json!(3.0), json!("Automatique"), json!("Arrêt"))
        );
        assert_eq!((v("temperature:tank", "temperature"), s.contains_key("temperature:bathroom")), (json!(52.4), false));
    }

    #[test]
    fn the_small_model_and_its_commands() {
        let me = start("MS_PV2_2d", "A;0;0;0;0;0;0;8;");
        let s = testing::check(&me, MANIFEST);
        assert_eq!((field(&s, "tank", "value"), field(&s, "tank", "unit")), (&json!(50.0), &json!("%")));
        testing::respond("POST", "http://192.168.1.88/index.xml", |_, body| {
            // 1010 in bits: the tank goes to 01, the heater stays automatic.
            assert_eq!(String::from_utf8_lossy(body), "parS=9%3B0%3B0%3B0%3B0%3B0%3B0%3B8%3B");
            host::Answer { status: 200, body: vec![], headers: vec![] }
        });
        me.act("tank/mode", "generic.select", "set", json!({"value": "Marche forcée"}).as_object().unwrap()).unwrap();
        assert!(me.act("other/mode", "generic.select", "set", json!({"value": "Arrêt"}).as_object().unwrap()).is_err());
    }

    #[test]
    fn a_tank_that_took_much() {
        let me = start("MS_PV4_4d", "2;0;0;0;0;0;0;2;");
        testing::answer("GET", URL, 200, xml("MS_PV4_4d", "2;0;0;0;0;0;0;2;").replace("7530;0;", "9C40;8F0;"));
        let s = testing::check(&me, MANIFEST);
        assert_eq!((field(&s, "tank", "energy_in"), field(&s, "heater", "energy_in")), (&json!(4.0), &json!(0.229)));
    }

    #[test]
    fn numbers_and_what_is_not_a_router() {
        assert_eq!((hex("FFFF"), hex("7FFF"), hex("0"), hex("FFFFFFFF")), (-1, 32_767, 0, -1));
        testing::reset();
        testing::answer("GET", URL, 200, "<html></html>");
        assert!(MsunPv::identify("192.168.1.88", None).is_none());
    }
}

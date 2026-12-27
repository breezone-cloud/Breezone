//! F1ATB solar routers (ESP32), on the local network.
//!
//! Lists of text, their groups separated by the character 29 and their fields by 30:
//!
//! * `GET /ajax_data`: the date, the source and the temperatures; the house; the load the surplus
//!   goes to. For both: W taken, W given, then Wh of the day and lifetime Wh, taken and given;
//! * `GET /ajax_etatActions`: from the fifth group, an action each: number, name, opening
//!   (% or On/Off), minutes left forced on (below zero: off);
//! * `GET /ForceAction?NumAction=&Force=`: forces it for so many minutes, 0 gives it back.

use breezone_module_sdk::{host, module, Described, Driver, Error, Found, Result, State, Value};
use solar::{Choice, Days, Meter, Plant, Reading};

const GROUP: char = '\u{1d}';
const FIELD: char = '\u{1e}';
const TIMEOUT_MS: u32 = 8000;
/// The router wants an end: half a day, written again by the next choice.
const FORCED_MIN: i32 = 720;
const MODES: [(i32, &str); 3] = [(0, "Automatique"), (FORCED_MIN, "Marche forcée"), (-FORCED_MIN, "Arrêt forcé")];
/// What a sensor that is not there gives is -127.
const NO_SENSOR: f64 = -100.0;

pub struct Router {
    host: String,
    days: Days,
}

fn get(host_: &str, path: &str, timeout_ms: u32) -> Result<String> {
    let answer = host::request("GET", &format!("http://{host_}{path}"), &[], None, timeout_ms)?;
    if answer.status != 200 {
        return Err(Error::Invalid(format!("the router answered {} to {path}", answer.status)));
    }
    Ok(String::from_utf8_lossy(&answer.body).into_owned())
}

fn groups(text: &str) -> Vec<Vec<&str>> {
    text.split(GROUP).map(|g| g.split(FIELD).map(str::trim).collect()).collect()
}

fn number(group: &[&str], i: usize) -> Option<f64> {
    group.get(i)?.replace(',', ".").parse::<f64>().ok().filter(|n| n.is_finite())
}

/// The house, the load and the temperatures. None when it is not such a router.
fn measured(text: &str) -> Option<Plant> {
    let all = groups(text);
    let (head, house) = (all.first()?, all.get(1)?);
    let kwh = |g: &[&str], i: usize| number(g, i).map(|wh| wh / 1000.0);
    let mut plant = Plant::default();
    plant.meters.push(Meter {
        key: "meter".into(),
        name: "F1ATB réseau".into(),
        power: number(house, 0)? - number(house, 1)?,
        energy_in: kwh(house, 6),
        energy_out: kwh(house, 7),
        ..Meter::default()
    });
    if let Some(power) = all.get(2).and_then(|g| number(g, 0)) {
        plant.meters.push(Meter { key: "routed".into(), name: "F1ATB surplus routé".into(), power, energy_in: kwh(&all[2], 6), load: true, ..Meter::default() });
    }
    for (i, t) in head.get(5).into_iter().flat_map(|t| t.split('|')).enumerate() {
        if let Some(value) = t.trim().parse::<f64>().ok().filter(|t| *t > NO_SENSOR) {
            plant.readings.push(Reading { key: format!("temperature:{i}"), name: format!("F1ATB température {}", i + 1), value, unit: "°C".into() });
        }
    }
    Some(plant)
}

fn actions(text: &str, plant: &mut Plant) {
    for a in groups(text).iter().skip(4) {
        let (Some(id), Some(name), Some(opening)) = (a.first().and_then(|n| n.parse::<u8>().ok()), a.get(1), a.get(2)) else { continue };
        let name = if name.is_empty() { format!("F1ATB action {id}") } else { format!("F1ATB {name}") };
        let value = match opening.to_ascii_lowercase().as_str() {
            "on" => 100.0,
            "off" => 0.0,
            v => v.parse().unwrap_or(0.0),
        };
        plant.readings.push(Reading { key: format!("opening:{id}"), name: format!("{name} ouverture"), value, unit: "%".into() });
        let forced = number(a, 3).unwrap_or(0.0);
        let mode = if forced > 0.0 {
            MODES[1].1
        } else if forced < 0.0 {
            MODES[2].1
        } else {
            MODES[0].1
        };
        plant.choices.push(Choice { key: format!("mode:{id}"), name: format!("{name} mode"), value: mode.into(), options: MODES.iter().map(|(_, n)| (*n).to_string()).collect() });
    }
}

impl Router {
    fn plant(&self) -> Result<Plant> {
        let mut plant = measured(&get(&self.host, "/ajax_data", TIMEOUT_MS)?).ok_or_else(|| Error::Unsupported("not an F1ATB router".into()))?;
        actions(&get(&self.host, "/ajax_etatActions", TIMEOUT_MS)?, &mut plant);
        Ok(plant)
    }
}

impl Driver for Router {
    fn open(config: Value, _secret: Option<Value>) -> Result<Self> {
        Ok(Router { host: modbus::host_of(&config)?, days: Days::new(&config) })
    }

    fn describe(&self) -> Result<Described> {
        Ok(Described { model: "F1ATB".into(), firmware: None, devices: self.plant()?.devices(), identity: None })
    }

    fn read(&self) -> Result<Vec<(String, State)>> {
        Ok(self.plant()?.states(&self.days))
    }

    fn act(&self, reference: &str, trait_name: &str, action: &str, params: &State) -> Result<()> {
        match (reference.strip_prefix("mode:").and_then(|n| n.parse::<u8>().ok()), trait_name, action) {
            (Some(id), "generic.select", "set") => {
                let minutes = solar::wanted_choice(params, &MODES)?;
                get(&self.host, &format!("/ForceAction?NumAction={id}&Force={minutes}"), TIMEOUT_MS).map(|_| ())
            }
            _ => Err(Error::Unsupported(format!("{reference}: {trait_name}.{action}"))),
        }
    }

    fn identify(host_: &str, announced: Option<&Value>) -> Option<Found> {
        if announced.is_some() {
            return None;
        }
        measured(&get(host_, "/ajax_data", 2500).ok()?)?;
        Some(Found { model: "F1ATB".into(), ..Found::default() })
    }
}

module!(Router);

#[cfg(test)]
mod tests {
    use super::*;
    use breezone_module_sdk::{json, testing};
    use modbus::bench::field;

    const MANIFEST: &str = include_str!("../manifest.json");

    fn text(groups: &[&[&str]]) -> String {
        groups.iter().map(|g| g.join("\u{1e}")).collect::<Vec<String>>().join("\u{1d}")
    }

    fn start() -> Router {
        testing::reset();
        testing::set_now(1_766_833_200);
        let data = text(&[
            &["", "27/12/2026 11:00:00", "UxIx2", "", "", "54.5|-127.0|-127.0|-127.0"],
            &["0", "245", "10", "300", "3200", "1800", "5400000", "910000"],
            &["1250", "0", "1300", "0", "2600", "0", "1450000", "0"],
        ]);
        testing::answer("GET", "http://192.168.1.45/ajax_data", 200, data);
        let actions = text(&[&["54.5"], &["UxIx2"], &[""], &["2"], &["0", "Ballon", "62", "0"], &["1", "Pompe", "Off", "-35"], &[""]]);
        testing::answer("GET", "http://192.168.1.45/ajax_etatActions", 200, actions);
        testing::open(json!({"host": "192.168.1.45"}), None)
    }

    #[test]
    fn a_router() {
        let me = start();
        let s = testing::check(&me, MANIFEST);
        let v = |r: &str, k: &str| field(&s, r, k).clone();
        assert_eq!((v("meter", "power"), v("meter", "energy_in"), v("meter", "energy_out")), (json!(-245.0), json!(5400.0), json!(910.0)));
        assert_eq!((v("routed", "power"), v("routed", "energy_in"), v("temperature:0", "temperature")), (json!(1250.0), json!(1450.0), json!(54.5)));
        assert_eq!(
            (v("opening:0", "value"), v("mode:0", "value"), v("opening:1", "value"), v("mode:1", "value")),
            (json!(62.0), json!("Automatique"), json!(0.0), json!("Arrêt forcé"))
        );
        assert_eq!(s.len(), 7, "the sensors that are not there are left out");
    }

    #[test]
    fn an_action_is_forced() {
        let me = start();
        let set = |v: &str| me.act("mode:0", "generic.select", "set", json!({ "value": v }).as_object().unwrap());
        testing::answer("GET", "http://192.168.1.45/ForceAction?NumAction=0&Force=720", 200, "OK");
        testing::answer("GET", "http://192.168.1.45/ForceAction?NumAction=0&Force=0", 200, "OK");
        set("Marche forcée").unwrap();
        set("Automatique").unwrap();
        assert!(set("Autre").is_err());
    }

    #[test]
    fn another_device() {
        start();
        assert!(Router::identify("192.168.1.45", None).is_some());
        testing::answer("GET", "http://192.168.1.45/ajax_data", 200, "<html></html>");
        assert!(Router::identify("192.168.1.45", None).is_none());
    }
}

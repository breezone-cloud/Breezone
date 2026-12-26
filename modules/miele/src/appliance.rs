//! What an appliance of Miele says (`ident`, `state`), as devices of Breezone, and what may be
//! asked of it. Nothing that heats food is ever driven from Breezone, but its light.

use breezone_module_sdk::{device, json, DeviceInfo, Error, Result, State, Value};

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Family {
    /// Washing machines and dryers.
    Laundry,
    Dishwasher,
    /// Anything that cooks in a cavity.
    Oven,
    Hob,
    Coffee,
    Hood,
    /// Fridges, freezers, wine units.
    Cold,
    Robot,
    Other,
}

use Family::*;

// `processAction`
const START: i64 = 1;
const STOP: i64 = 2;
const PAUSE: i64 = 3;

/// No value for Miele: the least number of 16 bits, hundredths of a degree or not.
const LOWEST: f64 = -27_315.0;

/// Suction of a robot: its program, its name in Breezone.
const SPEEDS: [(i64, &str); 3] = [(4, "quiet"), (1, "standard"), (3, "turbo")];

#[derive(Debug, Clone)]
pub struct Appliance {
    pub id: String,
    pub name: String,
    pub kind: i64,
    pub family: Family,
    state: Value,
    /// Of each zone of a fridge, as Miele tells them: (least, most).
    pub ranges: Vec<Option<(f64, f64)>>,
}

fn family(kind: i64) -> Family {
    match kind {
        1..=6 | 24 => Laundry,
        7..=9 => Dishwasher,
        12 | 13 | 15 | 16 | 25 | 31 | 45 | 67 | 73 => Oven,
        14 | 27 | 74 => Hob,
        17 => Coffee,
        18 => Hood,
        19..=21 | 32..=34 | 68 => Cold,
        23 => Robot,
        _ => Other,
    }
}

fn kind_name(kind: i64) -> &'static str {
    match kind {
        1 | 3 | 5 => "Lave-linge",
        2 | 4 | 6 => "Sèche-linge",
        24 => "Lave-linge séchant",
        7..=9 => "Lave-vaisselle",
        16 => "Micro-ondes",
        25 => "Tiroir chauffant",
        12 | 13 | 15 | 31 | 45 | 67 | 73 => "Four",
        14 | 27 | 74 => "Table de cuisson",
        17 => "Machine à café",
        18 => "Hotte",
        19 => "Réfrigérateur",
        20 => "Congélateur",
        21 => "Réfrigérateur-congélateur",
        32..=34 | 68 => "Cave à vin",
        23 => "Aspirateur",
        _ => "Appareil Miele",
    }
}

fn minutes(v: &Value) -> i64 {
    v[0].as_i64().unwrap_or(0) * 60 + v[1].as_i64().unwrap_or(0)
}

fn degrees(v: &Value) -> Option<f64> {
    v["value_raw"].as_f64().filter(|r| *r > LOWEST).map(|r| r / 100.0)
}

fn state(pairs: &[(&str, Value)]) -> State {
    pairs.iter().map(|(k, v)| (k.to_string(), v.clone())).collect()
}

impl Appliance {
    pub fn new(id: &str, v: &Value) -> Self {
        let kind = v["ident"]["type"]["value_raw"].as_i64().unwrap_or(0);
        let named = v["ident"]["deviceName"].as_str().map(str::trim).filter(|n| !n.is_empty());
        Appliance { id: id.into(), name: named.unwrap_or(kind_name(kind)).into(), kind, family: family(kind), state: v["state"].clone(), ranges: vec![] }
    }

    fn status(&self) -> i64 {
        self.state["status"]["value_raw"].as_i64().unwrap_or(0)
    }

    pub fn connected(&self) -> bool {
        !matches!(self.status(), 0 | 255)
    }

    /// A program is set or runs.
    pub fn busy(&self) -> bool {
        matches!(self.status(), 3..=6 | 9 | 11)
    }

    /// Its program has just ended.
    pub fn finished(&self) -> bool {
        self.status() == 7
    }

    fn status_text(&self) -> &'static str {
        match self.status() {
            1 => "Éteint",
            2 => "Prêt",
            3 | 4 => "Départ différé",
            // A fridge is always in use.
            5 => "En cours",
            6 => "En pause",
            7 => "Terminé",
            8 => "En erreur",
            9 => "Interrompu",
            10 => "Inactif",
            11 => "Arrêt cuve pleine",
            12 => "Entretien",
            13 => "Congélation rapide",
            14 => "Refroidissement rapide",
            15 => "Préchauffage rapide",
            146 => "Refroidissement et congélation rapides",
            147 => "Nettoyage automatique",
            0 | 255 => "Déconnecté",
            _ => "Inconnu",
        }
    }

    fn timed(&self) -> bool {
        matches!(self.family, Laundry | Dishwasher | Oven)
    }

    fn driven(&self) -> bool {
        matches!(self.family, Laundry | Dishwasher)
    }

    fn uses_water(&self) -> bool {
        matches!(self.kind, 1 | 3 | 5 | 7..=9 | 24)
    }

    fn has_light(&self) -> bool {
        matches!(self.kind, 12 | 13 | 15..=18 | 31..=34 | 45 | 68 | 73)
    }

    fn cools_fast(&self) -> bool {
        matches!(self.kind, 19 | 21)
    }

    fn freezes_fast(&self) -> bool {
        matches!(self.kind, 20 | 21 | 68)
    }

    /// The zones of a fridge that have a temperature.
    fn zones(&self) -> Vec<usize> {
        let all = self.state["temperature"].as_array().map_or(0, Vec::len).min(3);
        (0..all).filter(|i| degrees(&self.state["temperature"][*i]).is_some()).collect()
    }

    fn zone_name(&self, i: usize, zones: usize) -> String {
        match (self.kind, i) {
            _ if zones == 1 => "température".into(),
            (21, 0) => "température du réfrigérateur".into(),
            (21, 1) => "température du congélateur".into(),
            _ => format!("température de la zone {}", i + 1),
        }
    }

    pub fn devices(&self) -> Vec<DeviceInfo> {
        if self.family == Robot {
            return vec![device(self.id.clone(), "vacuum", &["vacuum@1"], self.name.clone())];
        }
        let mut out = vec![device(self.id.clone(), "appliance", &["generic.sensor@1"], self.name.clone())];
        let mut add = |part: &str, kind: &str, one: &str, label: &str| out.push(device(format!("{}/{part}", self.id), kind, &[one], format!("{} – {label}", self.name)));
        if self.timed() || self.family == Coffee {
            add("program", "sensor", "generic.sensor@1", "programme");
        }
        if !matches!(self.family, Hob | Hood | Other) && self.state["signalDoor"].is_boolean() {
            add("door", "sensor", "sensor.contact@1", "porte");
        }
        if self.driven() || matches!(self.family, Coffee | Hood) {
            add("power", "switch", "generic.switch@1", "marche");
        }
        if self.has_light() {
            add("light", "light", "light@1", "lumière");
        }
        if self.family == Oven {
            add("temperature", "sensor", "generic.sensor@1", "température");
        }
        if self.driven() {
            add("energy", "sensor", "generic.sensor@1", "énergie du programme");
            if self.uses_water() {
                add("water", "sensor", "generic.sensor@1", "eau du programme");
            }
            add("start", "other", "generic.button@1", "lancer le programme");
            add("stop", "other", "generic.button@1", "arrêter le programme");
        }
        if self.family == Cold {
            let zones = self.zones();
            for i in &zones {
                let label = self.zone_name(*i, zones.len());
                add(&format!("temperature{}", i + 1), "sensor", "generic.sensor@1", &label);
                add(&format!("target{}", i + 1), "other", "generic.number@1", &format!("{label}, consigne"));
            }
            if self.cools_fast() {
                add("supercooling", "switch", "generic.switch@1", "refroidissement rapide");
            }
            if self.freezes_fast() {
                add("superfreezing", "switch", "generic.switch@1", "congélation rapide");
            }
        }
        if self.timed() {
            add("finished", "other", "button@1", "programme terminé");
        }
        out
    }

    /// The least and the most a zone may be set to.
    fn range(&self, i: usize) -> (f64, f64) {
        self.ranges.get(i).copied().flatten().unwrap_or(match (self.kind, i) {
            (20, _) | (21 | 68, 1..) => (-28.0, -14.0),
            (32..=34 | 68, _) => (5.0, 20.0),
            _ => (1.0, 9.0),
        })
    }

    pub fn states(&self) -> Vec<(String, State)> {
        if self.family == Robot {
            return self.connected().then(|| (self.id.clone(), self.robot())).into_iter().collect();
        }
        let s = &self.state;
        let value = |v: f64, unit: &str| state(&[("value", json!(v)), ("unit", json!(unit))]);
        let mut main = state(&[("text", json!(if self.family == Cold && self.status() == 5 { "En marche" } else { self.status_text() }))]);
        let left = minutes(&s["remainingTime"]) + if matches!(self.status(), 3 | 4) { minutes(&s["startTime"]) } else { 0 };
        if self.timed() && self.busy() && left > 0 {
            main.insert("value".into(), json!(left));
            main.insert("unit".into(), json!("min"));
        }
        let mut out = vec![(self.id.clone(), main)];
        if !self.connected() {
            return out;
        }
        let mut put = |part: &str, st: State| out.push((format!("{}/{part}", self.id), st));
        if self.timed() || self.family == Coffee {
            let said = |k: &str| s[k]["value_localized"].as_str().map(str::trim).filter(|t| !t.is_empty() && self.status() != 1);
            let text: Vec<&str> = [said("ProgramID"), said("programPhase")].into_iter().flatten().collect();
            put("program", state(&[("text", json!(if text.is_empty() { "—".to_string() } else { text.join(" – ") }))]));
        }
        if let Some(open) = s["signalDoor"].as_bool() {
            put("door", state(&[("open", json!(open))]));
        }
        let on = json!(self.status() != 1);
        if self.driven() || matches!(self.family, Coffee | Hood) {
            put("power", state(&[("on", on)]));
        }
        if let Some(l) = s["light"].as_i64().filter(|l| self.has_light() && matches!(l, 1 | 2)) {
            put("light", state(&[("on", json!(l == 1))]));
        }
        if self.family == Oven {
            if let Some(t) = degrees(&s["temperature"][0]) {
                put("temperature", value(t, "°C"));
            }
        }
        if self.driven() {
            let used = |k: &str| s["ecoFeedback"][k]["value"].as_f64();
            if let Some(e) = used("currentEnergyConsumption") {
                put("energy", value(e, "kWh"));
            }
            if let Some(w) = used("currentWaterConsumption").filter(|_| self.uses_water()) {
                put("water", value(w, "L"));
            }
        }
        if self.family == Cold {
            for i in self.zones() {
                if let Some(t) = degrees(&s["temperature"][i]) {
                    put(&format!("temperature{}", i + 1), value(t, "°C"));
                }
                if let Some(t) = degrees(&s["targetTemperature"][i]) {
                    let (min, max) = self.range(i);
                    put(&format!("target{}", i + 1), state(&[("value", json!(t)), ("min", json!(min)), ("max", json!(max)), ("step", json!(1)), ("unit", json!("°C"))]));
                }
            }
            if self.cools_fast() {
                put("supercooling", state(&[("on", json!(matches!(self.status(), 14 | 146)))]));
            }
            if self.freezes_fast() {
                put("superfreezing", state(&[("on", json!(matches!(self.status(), 13 | 146)))]));
            }
        }
        out
    }

    fn robot(&self) -> State {
        let phase = self.state["programPhase"]["value_raw"].as_i64().unwrap_or(0);
        let (status, error) = match phase {
            5889 | 5892 => ("cleaning", None),
            5890 => ("returning", None),
            5891 | 5910 => ("paused", None),
            5893 => ("error", Some("wheels_suspended")),
            5895 => ("error", Some("no_dustbin")),
            5896 | 5900 => ("error", Some("wheels_jammed")),
            5897 => ("error", Some("main_brush_jammed")),
            5894 | 5898 | 5899 => ("error", Some("other")),
            5903 | 5904 => ("docked", None),
            _ => ("idle", None),
        };
        let mut s = state(&[("status", json!(status)), ("fan_speeds", json!(SPEEDS.map(|(_, n)| n)))]);
        if let Some(e) = error {
            s.insert("error".into(), json!(e));
        }
        if let Some(b) = self.state["batteryLevel"].as_i64() {
            s.insert("battery".into(), json!(b.clamp(0, 100)));
        }
        if let Some((_, n)) = SPEEDS.iter().find(|(p, _)| self.state["ProgramID"]["value_raw"] == *p) {
            s.insert("fan_speed".into(), json!(n));
        }
        s
    }

    /// The body to send for an action on a part of the appliance.
    pub fn command(&self, part: &str, trait_name: &str, action: &str, params: &State) -> Result<Value> {
        let on = || params.get("on").and_then(Value::as_bool).ok_or_else(|| Error::Invalid("on is required".into()));
        let process = |n: i64| Ok(json!({"processAction": n}));
        // Only the parts it has: an oven has no `power`, no `start`.
        let reference = if part.is_empty() { self.id.clone() } else { format!("{}/{part}", self.id) };
        if self.devices().iter().any(|d| d.reference == reference) {
            match (part, trait_name, action) {
                ("power", "generic.switch", "set") => return Ok(if on()? { json!({"powerOn": true}) } else { json!({"powerOff": true}) }),
                ("light", "light", "set") => return Ok(json!({"light": if on()? { 1 } else { 2 }})),
                ("supercooling", "generic.switch", "set") => return process(if on()? { 6 } else { 7 }),
                ("superfreezing", "generic.switch", "set") => return process(if on()? { 4 } else { 5 }),
                ("start", "generic.button", "press") => return process(START),
                ("stop", "generic.button", "press") => return process(STOP),
                ("target1" | "target2" | "target3", "generic.number", "set") => {
                    let zone = part.trim_start_matches("target").parse::<usize>().unwrap_or(1);
                    let (min, max) = self.range(zone - 1);
                    let t = params.get("value").and_then(Value::as_f64).ok_or_else(|| Error::Invalid("value is required".into()))?;
                    return Ok(json!({"targetTemperature": [{"zone": zone, "value": t.clamp(min, max).round() as i64}]}));
                }
                ("", "vacuum", "start") => return process(START),
                ("", "vacuum", "pause") => return process(PAUSE),
                // It has no order to go back: stopped, it goes to its base.
                ("", "vacuum", "stop" | "dock") => return process(STOP),
                ("", "vacuum", "set") => {
                    let wanted = params.get("fan_speed").and_then(Value::as_str).unwrap_or_default();
                    let (program, _) = SPEEDS.iter().find(|(_, n)| *n == wanted).ok_or_else(|| Error::Unsupported(format!("vacuum: {wanted}")))?;
                    return Ok(json!({"programId": program}));
                }
                _ => {}
            }
        }
        Err(Error::Unsupported(format!("{reference}: {trait_name}.{action}")))
    }
}

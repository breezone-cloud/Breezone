//! The sensors heard: what each last said, whatever the relay, and the devices Breezone makes of
//! them. They are kept with the source: a door that has not moved since Breezone restarted is
//! still there.

use crate::advert::{address_of, written, Address};
use crate::bthome::{Heard, Reading};
use breezone_module_sdk::{device, json, serde_json, DeviceInfo, Map, State, Value};
use std::collections::BTreeMap;

/// A sensor that speaks regularly and says nothing for this long: its last values are no longer
/// shown.
const SILENT_S: i64 = 3_600;
/// The same packet again after this long is a new one (the reference does the same).
const REPEAT_S: i64 = 4;
/// An encrypted sensor silent for this long may count from anywhere again.
const RESTART_S: i64 = 86_400;
/// The most sensors kept: those silent for the longest go first.
const MOST: usize = 200;
/// Advertisements in a row the key does not open before it is said to be wrong.
const WRONG: u32 = 3;

/// Where a measure goes.
#[derive(Clone, Copy, PartialEq)]
enum Slot {
    /// A field of a trait of the sensor.
    Main(&'static str),
    /// A device of its own (`generic.sensor`).
    Extra,
    /// The same, for an alarm.
    YesNo,
}

type Measure = (&'static [u8], &'static str, &'static str, &'static str, f64, Slot);

/// The measures: their objects, their key (the field of the trait), their name and unit when they
/// make a device of their own, what they are multiplied by, where they go.
#[rustfmt::skip]
const MEASURES: &[Measure] = &[
    (&[0x02, 0x45, 0x57, 0x58], "temperature", "température", "°C", 1.0, Slot::Main("environment.sensor@1")),
    (&[0x03, 0x2e], "humidity", "humidité", "%", 1.0, Slot::Main("environment.sensor@1")),
    (&[0x04], "pressure", "pression", "hPa", 1.0, Slot::Main("environment.sensor@1")),
    (&[0x05], "illuminance", "luminosité", "lx", 1.0, Slot::Main("environment.sensor@1")),
    (&[0x12], "co2", "CO₂", "ppm", 1.0, Slot::Main("environment.sensor@1")),
    (&[0x11, 0x1a, 0x1b, 0x2d], "open", "", "", 1.0, Slot::Main("sensor.contact@1")),
    (&[0x21], "motion", "", "", 1.0, Slot::Main("sensor.motion@1")),
    (&[0x23, 0x25], "presence", "", "", 1.0, Slot::Main("sensor.presence@1")),
    (&[0x20], "leak", "", "", 1.0, Slot::Main("sensor.leak@1")),
    (&[0x29], "smoke", "", "", 1.0, Slot::Main("sensor.smoke@1")),
    (&[0x2c], "vibration", "", "", 1.0, Slot::Main("sensor.vibration@1")),
    (&[0x0b, 0x5c], "power", "puissance", "W", 1.0, Slot::Main("energy.power@1")),
    (&[0x0a, 0x4d], "energy_in", "énergie", "kWh", 1.0, Slot::Main("energy.meter@1")),
    (&[0x14, 0x2f], "moisture", "humidité du sol", "%", 1.0, Slot::Extra),
    (&[0x56], "conductivity", "conductivité", "µS/cm", 1.0, Slot::Extra),
    (&[0x08], "dew_point", "point de rosée", "°C", 1.0, Slot::Extra),
    (&[0x0d], "pm25", "PM2,5", "µg/m³", 1.0, Slot::Extra),
    (&[0x0e], "pm10", "PM10", "µg/m³", 1.0, Slot::Extra),
    (&[0x13], "tvoc", "COV", "µg/m³", 1.0, Slot::Extra),
    (&[0x46], "uv", "indice UV", "", 1.0, Slot::Extra),
    (&[0x06], "weight", "poids", "kg", 1.0, Slot::Extra),
    (&[0x07], "weight", "poids", "kg", 0.453_592_37, Slot::Extra),
    (&[0x09, 0x3d, 0x3e, 0x59, 0x5a, 0x5b], "count", "compteur", "", 1.0, Slot::Extra),
    (&[0x3f], "rotation", "inclinaison", "°", 1.0, Slot::Extra),
    (&[0x40], "distance", "distance", "m", 0.001, Slot::Extra),
    (&[0x41], "distance", "distance", "m", 1.0, Slot::Extra),
    (&[0x44, 0x62], "speed", "vitesse", "m/s", 1.0, Slot::Extra),
    (&[0x5e], "direction", "direction", "°", 1.0, Slot::Extra),
    (&[0x5f], "precipitation", "pluie", "mm", 1.0, Slot::Extra),
    (&[0x47, 0x4e], "volume", "volume", "L", 1.0, Slot::Extra),
    (&[0x48], "volume", "volume", "L", 0.001, Slot::Extra),
    (&[0x55], "storage", "volume stocké", "L", 1.0, Slot::Extra),
    (&[0x49], "flow", "débit", "m³/h", 1.0, Slot::Extra),
    (&[0x4f], "water", "eau", "L", 1.0, Slot::Extra),
    (&[0x4b, 0x4c], "gas", "gaz", "m³", 1.0, Slot::Extra),
    (&[0x17], "co_alarm", "monoxyde de carbone", "", 1.0, Slot::YesNo),
    (&[0x1c], "gas_alarm", "alarme gaz", "", 1.0, Slot::YesNo),
    (&[0x2b], "tamper", "boîtier ouvert", "", 1.0, Slot::YesNo),
    (&[0x26], "problem", "problème", "", 1.0, Slot::YesNo),
    (&[0x15], "battery_low", "batterie faible", "", 1.0, Slot::YesNo),
    // Not measures by themselves: they go with the power, the battery with the sensors.
    (&[0x0c, 0x4a], "voltage", "", "", 1.0, Slot::Main("")),
    (&[0x43, 0x5d], "current", "", "", 1.0, Slot::Main("")),
    (&[0x01], "battery", "batterie", "%", 1.0, Slot::Main("")),
];

/// The names the Shelly sensors give themselves.
const MODELS: &[(&str, &str)] = &[
    ("SBBT-002C", "Shelly BLU Button"),
    ("SBBT-102C", "Shelly BLU Button"),
    ("SBDW-002C", "Shelly BLU Door/Window"),
    ("SBMO-003Z", "Shelly BLU Motion"),
    ("SBHT-003C", "Shelly BLU H&T"),
    ("SBHT-103C", "Shelly BLU H&T"),
    ("SBHT-203C", "Shelly BLU H&T"),
    ("SBBT-004CEU", "Shelly BLU Wall Switch 4"),
    ("SBBT-004CUS", "Shelly BLU RC Button 4"),
];

/// What a button says (object `3A`): the press Breezone knows, if any. Three presses are not
/// one of them; `0x80` is a button held, told again until it is let go.
fn press_of(event: u8) -> Option<&'static str> {
    match event {
        0x01 => Some("single"),
        0x02 => Some("double"),
        0x04 | 0x80 => Some("long"),
        _ => None,
    }
}

#[derive(Debug, Clone, Default, PartialEq)]
struct Sensor {
    name: Option<String>,
    /// Each measure by its key; the second of a kind has `_2` after it.
    values: BTreeMap<String, f64>,
    buttons: u32,
    sleepy: bool,
    heard: i64,
    counter: Option<u32>,
    /// Encrypted, and its key is missing or wrong.
    locked: bool,
    // What follows is not kept.
    /// The last events, to know their repeats: the packet and its objects.
    last: Option<Reading>,
    held: Vec<bool>,
    refused: u32,
}

/// `temperature_2` is a second `temperature`.
fn measure(key: &str) -> Option<(&'static str, &'static str, f64, Slot, u32)> {
    let (base, rank) = match key.rsplit_once('_') {
        Some((b, n)) if n.bytes().all(|c| c.is_ascii_digit()) => (b, n.parse().ok()?),
        _ => (key, 1),
    };
    MEASURES.iter().find(|m| m.1 == base).map(|(_, _, label, unit, factor, slot)| (*label, *unit, *factor, *slot, rank))
}

impl Sensor {
    /// Whether this is only a repeat of what was just heard (sent several times, or heard by
    /// another relay), or older than it.
    fn repeats(&self, reading: &Reading, now: i64) -> bool {
        if let (Some(new), Some(old)) = (reading.counter, self.counter) {
            // Lower: replayed, unless it started again (a new battery), from the start or from
            // anywhere after a long silence.
            return new == old || (new < old && new >= 100 && now - self.heard < RESTART_S);
        }
        let Some(last) = &self.last else { return false };
        if now - self.heard > REPEAT_S {
            return false;
        }
        match (reading.packet(), last.packet()) {
            (Some(new), Some(old)) => new == old || old.wrapping_sub(new) < 64,
            _ => reading.objects == last.objects,
        }
    }

    /// Takes in a reading: whether something changed, and the presses it tells.
    fn take(&mut self, reading: Reading, now: i64) -> (bool, Vec<(u32, &'static str)>) {
        if self.repeats(&reading, now) {
            // The packet is not taken as heard now: a sensor that repeats one for long is still heard.
            if reading.counter.is_none_or(|c| self.counter == Some(c)) {
                self.heard = now;
            }
            return (false, vec![]);
        }
        let mut seen: BTreeMap<&str, u32> = BTreeMap::new();
        let mut changed = self.heard == 0 || self.locked || now - self.heard > SILENT_S;
        let (mut buttons, mut presses) = (vec![], vec![]);
        for o in &reading.objects {
            if o.id == 0x3a {
                buttons.push(o.value as u8);
                continue;
            }
            let Some((_, key, _, _, factor, _)) = MEASURES.iter().find(|m| m.0.contains(&o.id)) else { continue };
            let rank = seen.entry(key).and_modify(|n| *n += 1).or_insert(1);
            let key = if *rank == 1 { (*key).to_string() } else { format!("{key}_{rank}") };
            let value = (o.value * factor * 1e4).round() / 1e4;
            changed |= self.values.insert(key, value) != Some(value);
        }
        // A button that never says anything (one to pair a thermometer) is not one.
        if self.buttons > 0 || buttons.iter().any(|b| *b != 0) || reading.objects.iter().all(|o| matches!(o.id, 0x00 | 0x01 | 0x3a | 0x60 | 0xf0..)) {
            let count = self.buttons.max(buttons.len() as u32);
            changed |= count != self.buttons;
            self.buttons = count;
        }
        self.held.resize(self.held.len().max(buttons.len()), false);
        for (i, event) in buttons.into_iter().enumerate() {
            let held = std::mem::replace(&mut self.held[i], event == 0x80);
            if let Some(press) = press_of(event).filter(|_| !(held && event == 0x80)) {
                presses.push((i as u32 + 1, press));
            }
        }
        (self.locked, self.refused, self.sleepy, self.heard) = (false, 0, reading.sleepy, now);
        self.counter = reading.counter.or(self.counter);
        self.last = Some(reading);
        (changed, presses)
    }

    /// The traits of the sensor itself.
    fn traits(&self) -> Vec<&'static str> {
        let mut out: Vec<&str> = vec![];
        for (_, key, .., slot) in MEASURES {
            if let Slot::Main(t) = slot {
                if !t.is_empty() && !out.contains(t) && self.values.contains_key(*key) {
                    out.push(t);
                }
            }
        }
        if self.buttons > 0 {
            out.push("button@1");
        }
        out
    }

    /// Whether the battery has a place among the traits of the sensor itself.
    fn shows_battery(traits: &[&str]) -> bool {
        traits.iter().any(|t| t.starts_with("sensor.") || t.starts_with("environment."))
    }

    /// The measures that make a device of their own.
    fn extras(&self) -> Vec<(&str, String)> {
        let own_battery = !Self::shows_battery(&self.traits());
        let mut out = vec![];
        for key in self.values.keys() {
            let Some((label, _, _, slot, rank)) = measure(key) else { continue };
            let alone = !matches!(slot, Slot::Main(_)) || (key == "battery" && own_battery) || (rank > 1 && !label.is_empty());
            if alone {
                out.push((key.as_str(), if rank > 1 { format!("{label} {rank}") } else { label.to_string() }));
            }
        }
        out
    }

    fn name(&self, address: &Address) -> String {
        let end = format!("{:02X}{:02X}", address[4], address[5]);
        match &self.name {
            None => format!("Capteur Bluetooth {end}"),
            Some(n) => match MODELS.iter().find(|(m, _)| m == n) {
                Some((_, model)) => format!("{model} {end}"),
                // The homemade ones often end their name with their address.
                None if n.to_uppercase().ends_with(&end) => n.clone(),
                None => format!("{n} {end}"),
            },
        }
    }

    fn silent(&self, now: i64) -> bool {
        !self.sleepy && now - self.heard > SILENT_S
    }

    fn devices(&self, address: &Address, out: &mut Vec<DeviceInfo>) {
        let (id, name) = (reference(address), self.name(address));
        if self.locked {
            out.push(device(format!("{id}/locked"), "generic.sensor", &["generic.sensor@1"], format!("{name} · chiffré, clé à donner")));
            return;
        }
        let traits = self.traits();
        if !traits.is_empty() {
            let kind = match traits[0] {
                "button@1" => "remote",
                "energy.power@1" => "energy.power",
                "energy.meter@1" => "energy.meter",
                _ => "sensor",
            };
            out.push(device(id.clone(), kind, &traits, name.clone()));
        }
        for (key, label) in self.extras() {
            out.push(device(format!("{id}/{key}"), "generic.sensor", &["generic.sensor@1"], format!("{name} · {label}")));
        }
    }

    fn states(&self, address: &Address, now: i64, out: &mut Vec<(String, State)>) {
        let id = reference(address);
        if self.locked {
            // What its key goes with.
            out.push((format!("{id}/locked"), State::from_iter([("text".to_string(), json!(written(address)))])));
            return;
        }
        if self.silent(now) {
            return;
        }
        let traits = self.traits();
        let mut s = State::new();
        for (key, v) in &self.values {
            let Some((.., Slot::Main(t), 1)) = measure(key) else { continue };
            match (key.as_str(), t) {
                ("battery", _) if !Self::shows_battery(&traits) => {}
                ("battery", _) => {
                    s.insert(key.clone(), json!(v.clamp(0.0, 100.0)));
                }
                // The voltage of a battery is not that of a circuit.
                ("voltage" | "current", _) if !traits.contains(&"energy.power@1") => {}
                (_, t) if t.starts_with("sensor.") => {
                    s.insert(key.clone(), json!(*v != 0.0));
                }
                _ => {
                    s.insert(key.clone(), json!(v));
                }
            }
        }
        if self.buttons > 0 {
            s.insert("buttons".into(), json!(self.buttons));
        }
        if !s.is_empty() {
            out.push((id.clone(), s));
        }
        for (key, _) in self.extras() {
            let (Some(v), Some((_, unit, _, slot, _))) = (self.values.get(key), measure(key)) else { continue };
            let mut s = State::new();
            if slot == Slot::YesNo {
                s.insert("code".into(), json!(if *v != 0.0 { "yes" } else { "no" }));
            } else {
                s.insert("value".into(), json!(v));
                if !unit.is_empty() {
                    s.insert("unit".into(), json!(unit));
                }
            }
            out.push((format!("{id}/{key}"), s));
        }
    }
}

/// What a sensor is known by: its address.
fn reference(address: &Address) -> String {
    address.iter().map(|b| format!("{b:02x}")).collect()
}

#[derive(Default)]
pub struct Sensors {
    all: BTreeMap<Address, Sensor>,
    /// Something to keep.
    pub dirty: bool,
}

impl Sensors {
    /// Takes in what was heard: whether something changed, and the presses (reference, button,
    /// press).
    pub fn hear(&mut self, heard: Heard, name: Option<String>, now: i64) -> (bool, Vec<(String, u32, &'static str)>) {
        let (address, reading, wrong) = match heard {
            Heard::Reading(r) => (r.address, Some(r), false),
            Heard::Locked(a) => (a, None, false),
            Heard::WrongKey(a) => (a, None, true),
            // Not from the sensor, or its key was given for nothing: not taken.
            Heard::Unsafe(_) => return (false, vec![]),
        };
        // Nothing Breezone knows in it: not a sensor to show.
        if !self.all.contains_key(&address) {
            if reading.as_ref().is_some_and(|r| !r.objects.iter().any(|o| o.id == 0x3a || MEASURES.iter().any(|m| m.0.contains(&o.id)))) {
                return (false, vec![]);
            }
            if self.all.len() >= MOST {
                if let Some(oldest) = self.all.iter().min_by_key(|(_, s)| s.heard).map(|(a, _)| *a) {
                    self.all.remove(&oldest);
                }
            }
        }
        let sensor = self.all.entry(address).or_default();
        let mut changed = false;
        if name.is_some() && sensor.name != name {
            (sensor.name, changed) = (name, true);
        }
        let mut presses = vec![];
        match reading {
            Some(r) => {
                let (c, p) = sensor.take(r, now);
                changed |= c;
                presses = p.into_iter().map(|(button, press)| (reference(&address), button, press)).collect();
            }
            None => {
                sensor.refused += 1;
                // A garbled advertisement does not take a key back.
                if !sensor.locked && (!wrong || sensor.counter.is_none() || sensor.refused >= WRONG) {
                    (sensor.locked, changed) = (true, true);
                }
                if sensor.locked {
                    sensor.heard = now;
                }
            }
        }
        self.dirty |= changed;
        (changed, presses)
    }

    pub fn devices(&self) -> Vec<DeviceInfo> {
        let mut out = vec![];
        self.all.iter().for_each(|(a, s)| s.devices(a, &mut out));
        out
    }

    pub fn states(&self, now: i64) -> Vec<(String, State)> {
        let mut out = vec![];
        self.all.iter().for_each(|(a, s)| s.states(a, now, &mut out));
        out
    }

    pub fn to_json(&self) -> Value {
        let of = |s: &Sensor| json!({"name": s.name, "values": s.values, "buttons": s.buttons, "sleepy": s.sleepy, "heard": s.heard, "counter": s.counter, "locked": s.locked});
        Value::Object(Map::from_iter(self.all.iter().map(|(a, s)| (written(a), of(s)))))
    }

    /// The sensors kept; what cannot be read is left out.
    pub fn from_bytes(kept: &[u8]) -> Self {
        let kept: Map<String, Value> = serde_json::from_slice(kept).unwrap_or_default();
        let of = |v: &Value| Sensor {
            name: v["name"].as_str().map(str::to_string),
            values: v["values"].as_object().into_iter().flatten().filter_map(|(k, v)| Some((k.clone(), v.as_f64()?))).collect(),
            buttons: v["buttons"].as_u64().unwrap_or(0) as u32,
            sleepy: v["sleepy"] == true,
            heard: v["heard"].as_i64().unwrap_or(0),
            counter: v["counter"].as_u64().map(|c| c as u32),
            locked: v["locked"] == true,
            ..Sensor::default()
        };
        Self { all: kept.iter().filter_map(|(a, v)| Some((address_of(a)?, of(v)))).collect(), dirty: false }
    }
}

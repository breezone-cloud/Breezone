//! The appliances of Atlantic's own platform: numbered capabilities, all texts.

use breezone_module_sdk::{json, Error, Result, State, Value};
use cloud_account::{asked, choice, flag, measure, number_of, round, select, shown, switch, text, wants, Shown};
use std::collections::BTreeMap;

/// The mode of a room or of an appliance, and Breezone's word.
const MODES: [(i64, &str); 6] = [(0, "stop"), (1, "auto"), (3, "cooling"), (4, "heating"), (7, "fan"), (8, "dry")];
/// Which bits of 100022 say that the unit has a mode.
const MODE_BITS: [(i64, i64); 6] = [(0, 1), (1, 6), (3, 8), (4, 16), (7, 128), (8, 256)];
const SPEEDS: [(i64, &str); 4] = [(5, "Auto"), (1, "Lente"), (2, "Moyenne"), (3, "Rapide")];
/// Bits of 105011, the mode they stand for, its name.
const WATER_MODES: [(i64, i64, &str); 4] = [(1, 0, "Manuel"), (2, 2, "Éco et confort"), (4, 3, "Éco+"), (8, 4, "Programme")];

const MODE: i64 = 7;
const TARGET: i64 = 40;
const COLD_TARGET: i64 = 177;
const WATER_MODE: i64 = 87;
const WATER_ON: i64 = 86;
const WATER_BOOST: i64 = 165;
const PROGRAM: i64 = 184;
const OVERRIDE: i64 = 157;
const OVERRIDE_TIME: i64 = 158;
const FAN: i64 = 100_801;

#[derive(Debug, Clone, Copy, PartialEq)]
enum Kind {
    Climate,
    Water,
    /// Told, not commanded: what heats several rooms.
    Other,
}

pub struct Appliance {
    pub id: i64,
    pub name: String,
    product: i64,
    kind: Kind,
    held: BTreeMap<i64, String>,
}

pub fn appliances(setup: &Value) -> Vec<Appliance> {
    let list = |k: &str| setup[k].as_array().cloned().unwrap_or_default();
    let zones: Vec<(i64, String)> = list("zones").iter().filter_map(|z| Some((z["id"].as_i64()?, text(z, "name")?))).collect();
    let mut out = vec![];
    for d in list("devices") {
        let (Some(id), product) = (d["deviceId"].as_i64(), d["productId"].as_i64().unwrap_or(0)) else { continue };
        let family = text(&d, "modelFamily").unwrap_or_default();
        let kind = match product {
            // Driven through the bridge's platform; the zones of a ducted heat pump, whose room
            // says it all; the boxes and the remote controls.
            1..=3 | 6 | 31..=40 | 44 | 63 | 65..=96 | 112 | 113 | 124 => continue,
            7 | 47 | 62 => Kind::Water,
            _ if family == "Connectivity_Box" => continue,
            _ if family.contains("Water_Heater") => Kind::Water,
            54 | 58..=61 => Kind::Other,
            _ => Kind::Climate,
        };
        let held: BTreeMap<i64, String> = d["capabilities"].as_array().into_iter().flatten().filter_map(|c| Some((c["capabilityId"].as_i64()?, said(&c["value"])?))).collect();
        let zone = zones.iter().find(|(z, _)| Some(*z) == d["zoneId"].as_i64()).map(|(_, n)| n.clone()).filter(|_| kind == Kind::Climate);
        let named = |k: &str| text(&d, k).filter(|n| !n.trim_matches('-').is_empty());
        let name = named("customName").or(zone).or_else(|| named("longName")).or_else(|| named("name")).unwrap_or_else(|| "Cozytouch".into());
        out.push(Appliance { id, name, product, kind, held });
    }
    out
}

fn said(v: &Value) -> Option<String> {
    match v {
        Value::String(s) => Some(s.trim().to_string()),
        Value::Null => None,
        other => Some(other.to_string()),
    }
}

impl Appliance {
    pub fn set(&mut self, capability: i64, value: String) {
        self.held.insert(capability, value);
    }

    pub fn diagnostic(&self) -> Value {
        json!({"id": self.id, "product": self.product, "capabilities": self.held})
    }

    fn n(&self, capability: i64) -> Option<f64> {
        self.held.get(&capability)?.parse().ok().filter(|v: &f64| v.is_finite())
    }

    fn int(&self, capability: i64) -> Option<i64> {
        self.n(capability).map(|v| v as i64)
    }

    fn on(&self, capability: i64) -> Option<bool> {
        self.held.get(&capability).map(|v| !matches!(v.as_str(), "0" | "false" | ""))
    }

    /// A temperature: a probe that is not there says −327.68.
    fn degrees(&self, capability: i64) -> Option<f64> {
        self.n(capability).filter(|t| (-60.0..150.0).contains(t)).map(|t| round(t, 1))
    }

    fn range(&self, min: i64, max: i64, or: (f64, f64)) -> (f64, f64) {
        match (self.degrees(min), self.degrees(max)) {
            (Some(a), Some(b)) if a < b => (a, b),
            _ => or,
        }
    }

    /// Only electric radiators in this room: it cannot cool.
    fn heats_only(&self) -> bool {
        const HEATERS: i64 = 16 | 32 | 64 | 128 | 256;
        match self.int(103_026) {
            Some(g) if g != 0 => g & !HEATERS == 0,
            _ => matches!(self.product, 4 | 41 | 53 | 64 | 121),
        }
    }

    fn mode_id(&self) -> Option<i64> {
        [MODE, 8].into_iter().find(|c| self.held.contains_key(c))
    }

    fn modes(&self) -> Vec<(i64, &'static str)> {
        let mask = self.int(100_022).filter(|m| *m != 0);
        let has = |id: i64| match mask {
            Some(m) => MODE_BITS.iter().any(|(k, bit)| *k == id && m & bit != 0),
            None => !self.heats_only() || matches!(id, 0 | 4),
        };
        MODES.into_iter().filter(|(id, _)| *id == 0 || has(*id) && (!self.heats_only() || *id == 4)).collect()
    }

    /// The setpoint in force, its bounds.
    fn target(&self) -> (i64, (f64, f64)) {
        let cold = matches!(self.mode_id().and_then(|m| self.int(m)), Some(3 | 8)) && self.held.contains_key(&COLD_TARGET);
        if cold {
            (COLD_TARGET, self.range(162, 163, (18.0, 30.0)))
        } else {
            (TARGET, self.range(160, 161, (7.0, 28.0)))
        }
    }

    fn water_modes(&self) -> Vec<(i64, &'static str)> {
        let mask = self.int(105_011).filter(|m| m & 15 != 0).unwrap_or(1 | 4 | 8);
        let now = self.int(WATER_MODE);
        WATER_MODES.into_iter().filter(|(bit, id, _)| mask & bit != 0 || now == Some(*id)).map(|(_, id, w)| (id, w)).collect()
    }

    /// The setpoint of its water, its bounds.
    fn water_target(&self) -> Option<(i64, (f64, f64))> {
        let id = if self.kind == Kind::Water { [231, 22] } else { [22, 231] }.into_iter().find(|c| self.degrees(*c).is_some())?;
        Some((id, if self.kind == Kind::Water { self.range(253, 252, (50.0, 65.0)) } else { (40.0, 62.0) }))
    }

    fn speeds(&self) -> Vec<(i64, &'static str)> {
        let offered: &[i64] = match self.int(100_800) {
            Some(0) => &[1, 2, 3],
            Some(1) => &[1, 3],
            Some(3) => &[1, 3, 5],
            Some(4) => &[5],
            _ => &[1, 2, 3, 5],
        };
        SPEEDS.into_iter().filter(|(id, _)| offered.contains(id)).collect()
    }

    pub fn shown(&self) -> Vec<Shown> {
        let id = self.id;
        let name = |label: &str| format!("{} – {label}", self.name);
        let mut out = vec![];
        if let Some(mode) = self.mode_id().filter(|_| self.kind == Kind::Climate).and_then(|m| self.int(m)) {
            let word = MODES.iter().find(|(k, _)| *k == mode).map_or("heating", |(_, w)| w);
            // 153: 1 heats, 2 cools; else, what the system says it does.
            let demand = self.int(153).or_else(|| self.int(181)).map_or(mode != 0, |a| a != 0) && mode != 0;
            let speaks = !matches!(mode, 0 | 7);
            out.push(shown(
                id.to_string(),
                "climate.zone",
                "climate.zone@1",
                self.name.clone(),
                json!({"on": mode != 0, "mode": word, "demand": demand, "room_temp": self.degrees(117), "setpoint": self.degrees(self.target().0).filter(|_| speaks)}),
            ));
            if let Some(p) = self.on(PROGRAM) {
                out.push(switch(format!("{id}/program"), name("programme"), p));
            }
            if self.held.contains_key(&FAN) && !self.heats_only() {
                let speeds = self.speeds();
                if let Some((_, w)) = speeds.iter().find(|(s, _)| Some(*s) == self.int(FAN)) {
                    out.push(select(format!("{id}/fan"), name("ventilation"), w, &speeds.iter().map(|(_, w)| *w).collect::<Vec<_>>()));
                }
            }
            if let Some(b) = self.on(104_044).filter(|_| self.heats_only()) {
                out.push(switch(format!("{id}/boost"), name("boost"), b));
            }
        }
        if let Some(on) = self.on(WATER_ON) {
            out.push(switch(format!("{id}/water"), name("eau chaude"), on));
        }
        if let Some(now) = self.int(WATER_MODE).filter(|_| self.kind == Kind::Water) {
            let modes = self.water_modes();
            if let Some((_, w)) = modes.iter().find(|(m, _)| *m == now) {
                out.push(select(format!("{id}/water-mode"), name("mode"), w, &modes.iter().map(|(_, w)| *w).collect::<Vec<_>>()));
            }
        }
        if let Some((c, (min, max))) = self.water_target() {
            if let Some(t) = self.degrees(c) {
                out.push(number_of(format!("{id}/water-target"), name("eau chaude, température voulue"), t, (min, max, 1.0), "°C"));
            }
        }
        if let Some(b) = self.on(WATER_BOOST) {
            out.push(switch(format!("{id}/water-boost"), name("boost de l'eau chaude"), b));
        }
        for (ids, key, label) in [(&[265, 111, 267][..], "tank", "eau"), (&[119], "outdoor", "extérieur")] {
            if let Some(t) = ids.iter().find_map(|c| self.degrees(*c)) {
                out.push(shown(format!("{id}/{key}"), "sensor", "environment.sensor@1", name(label), json!({"temperature": t})));
            }
        }
        for (c, key, label, unit) in [
            (271, "hot", "eau chaude disponible", "%"),
            (293, "showers", "douches disponibles", ""),
            (268, "v40", "eau à 40 °C disponible", "L"),
            (109, "flow", "départ", "°C"),
            (278, "power", "puissance", "W"),
        ] {
            if let Some(v) = self.n(c).filter(|v| *v >= 0.0) {
                out.push(measure(format!("{id}/{key}"), name(label), round(v, 1), unit));
            }
        }
        // Counters in Wh.
        for (c, key, label) in [(57, "energy", "consommation du chauffage"), (59, "water-energy", "consommation de l'eau chaude")] {
            if let Some(v) = self.n(c).filter(|v| *v > 0.0) {
                out.push(shown(format!("{id}/{key}"), "energy.meter", "energy.meter@1", name(label), json!({"energy_in": round(v / 1000.0, 2)})));
            }
        }
        if let Some(e) = [150, 290, 303].iter().find_map(|c| self.int(*c)) {
            let mut f = flag(format!("{id}/alert"), name("défaut"), e != 0);
            if e != 0 {
                f.state.insert("text".into(), json!(format!("Code {e}")));
            }
            out.push(f);
        }
        out
    }

    /// The capabilities to write for a command, in order.
    pub fn order(&self, part: &str, trait_name: &str, params: &State) -> Result<Option<Vec<(i64, String)>>> {
        let bit = |c: i64| -> Result<Option<Vec<(i64, String)>>> {
            let Some(now) = self.held.get(&c) else { return Ok(None) };
            let words = matches!(now.as_str(), "true" | "false");
            let on = wants(params)?;
            Ok(Some(vec![(c, if words { on.to_string() } else { i64::from(on).to_string() })]))
        };
        let pick = |c: i64, all: Vec<(i64, &str)>| -> Result<Option<Vec<(i64, String)>>> {
            let i = choice(params, &all.iter().map(|(_, w)| *w).collect::<Vec<_>>())?;
            Ok(Some(vec![(c, all[i].0.to_string())]))
        };
        match part {
            "program" => bit(PROGRAM),
            "boost" => bit(104_044),
            "water" => bit(WATER_ON),
            "water-boost" => bit(WATER_BOOST),
            "water-mode" => pick(WATER_MODE, self.water_modes()),
            "fan" if self.held.contains_key(&FAN) => pick(FAN, self.speeds()),
            "water-target" => {
                let Some((c, (min, max))) = self.water_target() else { return Ok(None) };
                Ok(Some(vec![(c, format!("{:.1}", asked(params, "value", min, max, 1.0)?))]))
            }
            "" if trait_name == "climate.zone" => self.zone(params),
            _ => Ok(None),
        }
    }

    fn zone(&self, params: &State) -> Result<Option<Vec<(i64, String)>>> {
        let Some(id) = self.mode_id() else { return Ok(None) };
        let modes = self.modes();
        // In a room of a system, the whole house heats or cools; the room only goes on or off.
        let house = self.int(102_020);
        let now = self.int(id).unwrap_or(0);
        let mut out = vec![];
        let wanted = match (params.get("mode").and_then(Value::as_str), params.get("on").and_then(Value::as_bool)) {
            (Some("stop"), _) | (None, Some(false)) => Some(0),
            (Some(m), _) => Some(
                modes.iter().find(|(_, w)| *w == m).map(|(k, _)| *k).filter(|k| house.is_none_or(|h| h == *k)).ok_or_else(|| Error::Unsupported(format!("{}: {m}", self.name)))?,
            ),
            (None, Some(true)) if now != 0 => None,
            (None, Some(true)) => match house {
                Some(0) => return Err(Error::Invalid("Cozytouch: the whole system is stopped, choose its mode in the application first".into())),
                Some(h) => Some(h),
                None => modes.iter().map(|(k, _)| *k).find(|k| *k == 4).or_else(|| modes.iter().map(|(k, _)| *k).find(|k| *k != 0)),
            },
            (None, None) => None,
        };
        if let Some(m) = wanted.filter(|m| *m != now) {
            out.push((id, m.to_string()));
        }
        if params.contains_key("setpoint") {
            let mut after = Appliance { id: self.id, name: String::new(), product: self.product, kind: self.kind, held: self.held.clone() };
            if let Some(m) = wanted {
                after.set(id, m.to_string());
            }
            let (c, (min, max)) = after.target();
            let step = self.n(294).filter(|s| *s > 0.0).unwrap_or(0.5);
            let t = format!("{:.1}", asked(params, "setpoint", min, max, step)?);
            // Under its programme, a setpoint holds for a while, as in the application.
            let held = |c: i64, v: &str| self.held.get(&c).map(String::as_str) == Some(v);
            if held(PROGRAM, "1") && held(OVERRIDE, "0") {
                out.push((OVERRIDE, "1".into()));
                out.push((c, t));
                out.extend(self.held.get(&OVERRIDE_TIME).map(|d| (OVERRIDE_TIME, d.clone())));
            } else {
                out.push((c, t));
            }
        }
        Ok(Some(out))
    }
}

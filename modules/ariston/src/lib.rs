//! The Ariston, Chaffoteaux and Elco boilers, heat pumps and water heaters, through the Ariston
//! NET account:
//!
//!   POST accounts/login {usr, pwd}                    → the access (header `ar.authToken`)
//!   GET  remote/plants, velis/plants                  → heating systems, water heaters
//!   GET  remote/plants/{gw}/features                  → the zones of a system
//!   POST remote/dataItems/{gw}/get, /set              → what is read and set, by name and zone
//!   GET  velis/{family}/{gw}, POST …/mode, /switch    → a water heater
//!
//! Ariston blocks an account that asks too much: one call by appliance and by reading.

#[cfg(test)]
mod tests;

use breezone_module_sdk::{host, json, module, Described, Driver, Error, Result, Service, State, Value};
use cloud_account::{asked, choice, devices, flag, measure, need, number_of, round, select, shown, states, switch, text, unsupported, wants, Maker, Shown, REFUSED_S};
use std::cell::{Cell, RefCell};

const API: &str = "https://www.ariston-net.remotethermo.com/api/v2/";
const AGENT: &str = "RestSharp/106.11.7.0";
const ARISTON: Maker = Maker { kind: "ariston", name: "Ariston NET" };
/// The access has no end of its own: Ariston says when it refuses it.
const ACCESS_S: i64 = 30 * 86_400;
const FRESH_S: i64 = 120;
const LIST_S: i64 = 12 * 3600;
/// What was asked shows this long before it is read again.
const HOLD_S: i64 = 45;

const PLANT_ITEMS: [&str; 8] = ["PlantMode", "IsFlameOn", "IsHeatingPumpOn", "HeatingCircuitPressure", "OutsideTemp", "ChFlowTemp", "DhwTemp", "DhwStorageTemperature"];
const ZONE_ITEMS: [&str; 4] = ["ZoneMeasuredTemp", "ZoneComfortTemp", "ZoneMode", "ZoneHeatRequest"];
const PLANT_MODES: [&str; 7] = ["Été (eau chaude)", "Hiver", "Chauffage seul", "Rafraîchissement", "Rafraîchissement seul", "Arrêt", "Vacances"];

/// A family of water heaters: how it is read and commanded.
struct Family {
    id: i64,
    name: &'static str,
    path: &'static str,
    mode_path: &'static str,
    mode_field: &'static str,
    modes: &'static [(i64, &'static str)],
    now: &'static str,
    target: Option<&'static str>,
    heating: Option<&'static str>,
}

const MED: &str = "medPlantData";
const EVO: &[(i64, &str)] = &[(1, "Manuel"), (5, "Programme")];
const LUX: &[(i64, &str)] = &[(1, "Manuel"), (5, "Programme"), (9, "Boost")];
const fn med(id: i64, name: &'static str, modes: &'static [(i64, &'static str)]) -> Family {
    Family { id, name, path: MED, mode_path: "medPlantData/{gw}/mode", mode_field: "mode", modes, now: "temp", target: Some("reqTemp"), heating: Some("heatReq") }
}
const FAMILIES: [Family; 8] = [
    // Set by the number of showers, not by a temperature.
    Family {
        id: 1,
        name: "Velis Evo",
        path: "plantData",
        mode_path: "medPlantData/{gw}/mode",
        mode_field: "mode",
        modes: &[(1, "Manuel"), (5, "Programme"), (8, "Éco")],
        now: "temp",
        target: None,
        heating: Some("state"),
    },
    Family {
        id: 2,
        name: "Lydos Hybrid",
        path: "sePlantData",
        mode_path: "sePlantData/{gw}/mode",
        mode_field: "mode",
        modes: &[(1, "i-Memory"), (2, "Green"), (6, "Programme"), (7, "Boost")],
        now: "temp",
        target: Some("reqTemp"),
        heating: Some("heatReq"),
    },
    med(3, "Lydos", LUX),
    Family {
        id: 4,
        name: "Nuos Split",
        path: "slpPlantData",
        mode_path: "slpPlantData/{gw}/operativeMode",
        mode_field: "opMode",
        modes: &[(0, "Green"), (1, "Confort"), (2, "Rapide"), (3, "i-Memory")],
        now: "waterTemp",
        target: Some("comfortTemp"),
        heating: None,
    },
    med(5, "Andris 2", EVO),
    med(6, "Velis Evo 2", EVO),
    med(7, "Lux 2", EVO),
    med(8, "Lux", LUX),
];

fn login(account: &Value) -> Result<Value> {
    ARISTON.held(account)?;
    let body = json!({"usr": need(account, "email")?, "pwd": need(account, "password")?}).to_string();
    let a = ARISTON.send("POST", &format!("{API}accounts/login"), &[("User-Agent", AGENT), ("Accept", "application/json"), ("Content-Type", "application/json")], Some(&body))?;
    let access = text(&a.json().unwrap_or(Value::Null), "token").filter(|_| a.status < 300).ok_or_else(|| ARISTON.hold(ARISTON.refused(), REFUSED_S))?;
    Ok(json!({"access_token": access, "expires_at": host::now() + ACCESS_S}))
}

fn call(method: &str, path: &str, body: Option<&Value>) -> Result<Value> {
    let body = body.map(Value::to_string);
    let answer = ARISTON.call(login, |token| {
        let headers = [("User-Agent", AGENT), ("Accept", "application/json"), ("ar.authToken", token), ("Content-Type", "application/json")];
        let mut a = ARISTON.send(method, &format!("{API}{path}"), &headers, body.as_deref())?;
        // How it says that an access ended.
        if matches!(a.status, 403 | 405) {
            a.status = 401;
        }
        Ok(a)
    })?;
    if answer.0 == 404 {
        return Ok(Value::Null);
    }
    ARISTON.good(answer)
}

enum Kind {
    /// A heating system, with its features and its zones (number, name).
    System {
        features: Value,
        zones: Vec<(i64, String)>,
    },
    Heater {
        family: &'static Family,
    },
}

struct Plant {
    gw: String,
    name: String,
    kind: Kind,
    data: Value,
    until: i64,
}

fn plants() -> Result<Vec<Plant>> {
    let mut out = vec![];
    for path in ["remote/plants", "velis/plants"] {
        for p in call("GET", path, None)?.as_array().into_iter().flatten() {
            let Some(gw) = text(p, "gw").filter(|g| g.chars().all(|c| c.is_ascii_alphanumeric() || c == '-')) else { continue };
            if out.iter().any(|o: &Plant| o.gw == gw) {
                continue;
            }
            let kind = match p["sys"].as_i64() {
                Some(3) => {
                    let features = call("GET", &format!("remote/plants/{gw}/features"), None)?;
                    let zones = features["zones"].as_array().into_iter().flatten().filter(|z| z["isHidden"].as_bool() != Some(true));
                    let zones = zones.filter_map(|z| Some((z["num"].as_i64()?, text(z, "name").unwrap_or_default()))).collect();
                    Kind::System { features, zones }
                }
                Some(4) => match FAMILIES.iter().find(|f| Some(f.id) == p["wheType"].as_i64()) {
                    Some(family) => Kind::Heater { family },
                    None => continue,
                },
                _ => continue,
            };
            let name = text(p, "name").unwrap_or_else(|| "Ariston".into());
            out.push(Plant { gw, name, kind, data: Value::Null, until: 0 });
        }
    }
    Ok(out)
}

impl Plant {
    fn refresh(&mut self) -> Result<()> {
        let now = host::now();
        if now < self.until {
            return Ok(());
        }
        self.data = match &self.kind {
            Kind::System { features, zones } => {
                let plant = PLANT_ITEMS.iter().map(|id| json!({"id": id, "zn": 0}));
                let zoned = zones.iter().flat_map(|(n, _)| ZONE_ITEMS.iter().map(move |id| json!({"id": id, "zn": n})));
                let items: Vec<Value> = plant.chain(zoned).collect();
                let body = json!({"useCache": false, "items": items, "features": features, "culture": "fr-FR"});
                call("POST", &format!("remote/dataItems/{}/get?umsys=si", self.gw), Some(&body))?
            }
            Kind::Heater { family } => call("GET", &format!("velis/{}/{}", family.path, self.gw), None)?,
        };
        self.until = now + FRESH_S;
        Ok(())
    }

    fn item(&self, id: &str, zone: i64) -> &Value {
        let all = self.data["items"].as_array();
        all.and_then(|a| a.iter().find(|i| i["id"].as_str() == Some(id) && i["zone"].as_i64().unwrap_or(0) == zone)).unwrap_or(&Value::Null)
    }

    fn value(&self, id: &str, zone: i64) -> Option<f64> {
        self.item(id, zone)["value"].as_f64()
    }

    /// A probe that is not there says its highest value.
    fn probe(&self, id: &str) -> Option<f64> {
        self.value(id, 0).filter(|v| self.item(id, 0)["max"].as_f64() != Some(*v))
    }

    fn range(&self, id: &str, zone: i64, or: (f64, f64, f64)) -> (f64, f64, f64) {
        let i = self.item(id, zone);
        let (min, max) = (i["min"].as_f64().unwrap_or(or.0), i["max"].as_f64().unwrap_or(or.1));
        if min >= max {
            return or;
        }
        (min, max, i["step"].as_f64().filter(|s| *s > 0.0).unwrap_or(or.2))
    }

    fn cools(&self) -> bool {
        matches!(self.value("PlantMode", 0).map(|m| m as i64), Some(3 | 4))
    }

    fn plant_modes(&self) -> Vec<(i64, &'static str)> {
        let offered = self.item("PlantMode", 0)["options"].as_array().into_iter().flatten().filter_map(Value::as_i64);
        offered.filter_map(|m| Some((m, *PLANT_MODES.get(usize::try_from(m).ok()?)?))).collect()
    }

    fn shown(&self) -> Vec<Shown> {
        let mut out = vec![];
        let gw = &self.gw;
        let name = |label: &str| format!("{} – {label}", self.name);
        match &self.kind {
            Kind::System { zones, .. } => {
                for (n, label) in zones {
                    let Some(mode) = self.value("ZoneMode", *n) else { continue };
                    let label = if label.is_empty() { format!("zone {n}") } else { label.clone() };
                    let mode = match mode as i64 {
                        0 => "stop",
                        3 => "auto",
                        _ if self.cools() => "cooling",
                        _ => "heating",
                    };
                    out.push(shown(
                        format!("{gw}/z{n}"),
                        "climate.zone",
                        "climate.zone@1",
                        name(&label),
                        json!({
                            "on": mode != "stop",
                            "mode": mode,
                            "room_temp": self.value("ZoneMeasuredTemp", *n).filter(|t| *t > 0.0),
                            "setpoint": self.value("ZoneComfortTemp", *n),
                            "demand": mode != "stop" && self.value("ZoneHeatRequest", *n).is_some_and(|r| r != 0.0),
                        }),
                    ));
                }
                let modes = self.plant_modes();
                if let Some((_, word)) = self.value("PlantMode", 0).and_then(|m| modes.iter().find(|(id, _)| *id == m as i64)) {
                    out.push(select(format!("{gw}/mode"), name("mode"), word, &modes.iter().map(|(_, w)| *w).collect::<Vec<_>>()));
                }
                if let Some(t) = self.value("DhwTemp", 0).filter(|t| *t > 0.0) {
                    out.push(number_of(format!("{gw}/water"), name("eau chaude, température voulue"), t, self.range("DhwTemp", 0, (35.0, 65.0, 1.0)), "°C"));
                }
                for (id, key, label) in [("DhwStorageTemperature", "tank", "ballon"), ("OutsideTemp", "outdoor", "extérieur")] {
                    if let Some(t) = self.probe(id) {
                        out.push(shown(format!("{gw}/{key}"), "sensor", "environment.sensor@1", name(label), json!({"temperature": t})));
                    }
                }
                for (id, key, label, unit) in [("ChFlowTemp", "flow", "départ", "°C"), ("HeatingCircuitPressure", "pressure", "pression du circuit", "bar")] {
                    if let Some(v) = self.value(id, 0) {
                        out.push(measure(format!("{gw}/{key}"), name(label), round(v, 1), unit));
                    }
                }
                for (id, key, label) in [("IsFlameOn", "flame", "brûleur"), ("IsHeatingPumpOn", "pump", "pompe à chaleur")] {
                    if let Some(v) = self.value(id, 0) {
                        out.push(flag(format!("{gw}/{key}"), name(label), v != 0.0));
                    }
                }
            }
            Kind::Heater { family } => {
                let d = &self.data;
                if let Some(on) = d["on"].as_bool() {
                    out.push(switch(format!("{gw}/on"), self.name.clone(), on));
                }
                if let Some(t) = d[family.now].as_f64() {
                    out.push(shown(format!("{gw}/tank"), "sensor", "environment.sensor@1", name("eau"), json!({"temperature": round(t, 1)})));
                }
                if let Some(t) = family.target.and_then(|k| d[k].as_f64()) {
                    out.push(number_of(format!("{gw}/water"), name("température voulue"), t, HEATER_RANGE, "°C"));
                }
                if let Some((_, word)) = d[family.mode_field].as_i64().and_then(|m| family.modes.iter().find(|(id, _)| *id == m)) {
                    out.push(select(format!("{gw}/mode"), name("mode"), word, &family.modes.iter().map(|(_, w)| *w).collect::<Vec<_>>()));
                }
                if let Some(h) = family.heating.and_then(|k| d[k].as_bool()) {
                    out.push(flag(format!("{gw}/heating"), name("chauffe"), h));
                }
                if let Some(s) = d["avShw"].as_f64() {
                    out.push(measure(format!("{gw}/showers"), name("douches disponibles"), s.max(0.0).round(), ""));
                }
            }
        }
        out
    }

    fn set_item(&mut self, id: &str, zone: i64, value: f64) -> Result<()> {
        let Kind::System { features, .. } = &self.kind else { return Err(ARISTON.unexpected()) };
        let before = self.value(id, zone).unwrap_or(value);
        let item = json!({"id": id, "prevValue": before, "value": value, "zone": zone});
        let items = json!([item]);
        call("POST", &format!("remote/dataItems/{}/set?umsys=si", self.gw), Some(&json!({"items": items, "features": features})))?;
        for i in self.data["items"].as_array_mut().into_iter().flatten() {
            if i["id"].as_str() == Some(id) && i["zone"].as_i64().unwrap_or(0) == zone {
                i["value"] = json!(value);
            }
        }
        Ok(())
    }

    fn act(&mut self, part: &str, reference: &str, trait_name: &str, action: &str, params: &State) -> Result<()> {
        let refused = || unsupported(reference, trait_name, action);
        match &self.kind {
            Kind::System { .. } => match (part, part.strip_prefix('z').and_then(|n| n.parse::<i64>().ok())) {
                (_, Some(n)) if trait_name == "climate.zone" => {
                    let offered: Vec<i64> = self.item("ZoneMode", n)["options"].as_array().into_iter().flatten().filter_map(Value::as_i64).collect();
                    let takes = |mode: i64| offered.is_empty() || offered.contains(&mode);
                    let manual = if offered.contains(&2) { 2 } else { 1 };
                    let wanted = match (params.get("mode").and_then(Value::as_str), params.get("on").and_then(Value::as_bool)) {
                        (Some("stop"), _) | (None, Some(false)) => Some(0),
                        (Some("auto"), _) => Some(3),
                        (Some(m @ ("heating" | "cooling")), _) if (m == "cooling") == self.cools() => Some(manual),
                        (None, Some(true)) => Some(if takes(3) { 3 } else { manual }),
                        (Some(_), _) => return Err(refused()),
                        (None, None) => None,
                    };
                    if let Some(mode) = wanted {
                        if !takes(mode) {
                            return Err(refused());
                        }
                        self.set_item("ZoneMode", n, mode as f64)?;
                    }
                    if params.contains_key("setpoint") {
                        let (min, max, step) = self.range("ZoneComfortTemp", n, (5.0, 30.0, 0.5));
                        self.set_item("ZoneComfortTemp", n, asked(params, "setpoint", min, max, step)?)?;
                    }
                }
                ("mode", _) => {
                    let modes = self.plant_modes();
                    let mode = modes[choice(params, &modes.iter().map(|(_, w)| *w).collect::<Vec<_>>())?].0;
                    self.set_item("PlantMode", 0, mode as f64)?;
                }
                ("water", _) => {
                    let (min, max, step) = self.range("DhwTemp", 0, (35.0, 65.0, 1.0));
                    self.set_item("DhwTemp", 0, asked(params, "value", min, max, step)?)?;
                }
                _ => return Err(refused()),
            },
            Kind::Heater { family } => {
                let (gw, family) = (self.gw.clone(), *family);
                match part {
                    "on" => {
                        let on = wants(params)?;
                        call("POST", &format!("velis/{}/{gw}/switch", family.path), Some(&json!(on)))?;
                        self.data["on"] = json!(on);
                    }
                    "mode" => {
                        let mode = family.modes[choice(params, &family.modes.iter().map(|(_, w)| *w).collect::<Vec<_>>())?].0;
                        call("POST", &format!("velis/{}", family.mode_path.replace("{gw}", &gw)), Some(&json!({"new": mode})))?;
                        self.data[family.mode_field] = json!(mode);
                    }
                    "water" => {
                        let key = family.target.ok_or_else(refused)?;
                        let t = asked(params, "value", HEATER_RANGE.0, HEATER_RANGE.1, HEATER_RANGE.2)?;
                        if family.id == 4 {
                            let low = self.data["reducedTemp"].as_f64().unwrap_or(0.0);
                            let body = json!({"new": {"comfort": t, "reduced": low}, "old": {"comfort": self.data[key], "reduced": low}});
                            call("POST", &format!("velis/{}/{gw}/temperatures", family.path), Some(&body))?;
                        } else {
                            call("POST", &format!("velis/{}/{gw}/temperature", family.path), Some(&json!({"new": t})))?;
                        }
                        self.data[key] = json!(t);
                    }
                    _ => return Err(refused()),
                }
            }
        }
        self.until = host::now() + HOLD_S;
        host::changed();
        Ok(())
    }
}

/// What every water heater takes; one that stops lower says so itself.
const HEATER_RANGE: (f64, f64, f64) = (40.0, 75.0, 1.0);

pub struct Ariston {
    plants: RefCell<Vec<Plant>>,
    listed_at: Cell<i64>,
}

impl Ariston {
    fn refresh(&self) -> Result<()> {
        let mut kept = self.plants.borrow_mut();
        let now = host::now();
        if kept.is_empty() || now - self.listed_at.get() >= LIST_S {
            *kept = plants()?;
            self.listed_at.set(now);
        }
        if kept.is_empty() {
            return Err(ARISTON.empty());
        }
        kept.iter_mut().try_for_each(Plant::refresh)
    }
}

impl Driver for Ariston {
    fn open(_config: Value, _secret: Option<Value>) -> Result<Self> {
        Ok(Ariston { plants: RefCell::default(), listed_at: Cell::default() })
    }

    fn describe(&self) -> Result<Described> {
        self.refresh()?;
        let all = self.plants.borrow();
        let model = match &all[0].kind {
            Kind::Heater { family } => format!("Ariston {}", family.name),
            Kind::System { .. } => "Ariston NET".into(),
        };
        let shown: Vec<Shown> = all.iter().flat_map(Plant::shown).collect();
        Ok(Described { model, firmware: None, identity: Some(format!("ariston-{}", all[0].gw)), devices: devices(&shown) })
    }

    fn read(&self) -> Result<Vec<(String, State)>> {
        self.refresh()?;
        Ok(states(self.plants.borrow().iter().flat_map(Plant::shown).collect()))
    }

    fn act(&self, reference: &str, trait_name: &str, action: &str, params: &State) -> Result<()> {
        if self.plants.borrow().is_empty() {
            self.refresh()?;
        }
        let mut all = self.plants.borrow_mut();
        let found = reference.split_once('/').and_then(|(gw, part)| Some((all.iter_mut().find(|p| p.gw == gw)?, part)));
        let (plant, part) = found.ok_or_else(|| unsupported(reference, trait_name, action))?;
        plant.act(part, reference, trait_name, action, params)
    }

    fn diagnostic(&self) -> Result<Value> {
        self.refresh()?;
        Ok(json!({"plants": self.plants.borrow().iter().map(|p| p.data.clone()).collect::<Vec<_>>()}))
    }
}

pub struct Account;

impl Service for Account {
    fn check() -> Result<()> {
        ARISTON.restart()?;
        ARISTON.tell(&plants()?.into_iter().map(|p| p.name).collect::<Vec<_>>())
    }

    fn query(contract: &str, query: &str, _params: Value) -> Result<Value> {
        Err(Error::Unsupported(format!("{contract} {query}")))
    }
}

module!(driver: Ariston, service: Account);

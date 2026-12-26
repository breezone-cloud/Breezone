//! An installation: its zones, its hot water, its radiator valves. Everything is given in three
//! lists (state, properties, configuration) joined by the index of each thing. The two families of
//! controls differ by a few names and addresses.

use crate::SERVICE;
use breezone_module_sdk::{json, Result, State, Value};
use cloud_account::{asked, choice, flag, measure, number_of, round, select, shown, switch, text, wants, Shown};

const VETO: &str = "QUICK_VETO";
const BOOST: &str = "CYLINDER_BOOST";
/// How long a setpoint holds under a program.
const VETO_H: f64 = 3.0;
const WATER_MODES: [&str; 3] = ["Manuel", "Programme", "Arrêt"];

pub struct System {
    pub id: String,
    pub name: String,
    /// A control of the first family (VRC 700, MiPro).
    pub old: bool,
    pub valves: bool,
    pub data: Value,
    pub rooms: Value,
    pub faults: Value,
    pub until: i64,
}

/// A call to make, and what it changes: a section, an index, a field, its value.
pub struct Order {
    pub method: &'static str,
    pub url: String,
    pub body: Option<Value>,
    then: Vec<(&'static str, i64, &'static str, Value)>,
}

fn order(method: &'static str, url: String, body: Value, then: Vec<(&'static str, i64, &'static str, Value)>) -> Order {
    Order { method, url, body: (!body.is_null()).then_some(body), then }
}

impl System {
    pub fn new(id: String, name: String, old: bool, valves: bool) -> Self {
        System { id, name, old, valves, data: Value::Null, rooms: Value::Null, faults: Value::Null, until: 0 }
    }

    /// The start of its id names it: the whole is forty characters.
    fn key(&self) -> &str {
        self.id.get(..12).unwrap_or(&self.id)
    }

    pub fn base(&self) -> String {
        if self.old {
            format!("{SERVICE}/vrc700/v1/systems/{}", self.id)
        } else {
            format!("{SERVICE}/end-user-app-api/v1/systems/{}/tli", self.id)
        }
    }

    pub fn facility(&self) -> String {
        format!("{SERVICE}/end-user-app-api/v1/api/v1/ambisense/facilities/{}", self.id)
    }

    fn water(&self) -> &'static str {
        if self.data["state"]["dhw"].is_array() {
            "dhw"
        } else {
            "domesticHotWater"
        }
    }

    /// What a list of a section tells of an index.
    fn of(&self, section: &str, list: &str, index: i64) -> &Value {
        self.data[section][list].as_array().and_then(|a| a.iter().find(|x| x["index"].as_i64() == Some(index))).unwrap_or(&Value::Null)
    }

    fn indexes(&self, list: &str) -> Vec<i64> {
        self.data["state"][list].as_array().into_iter().flatten().filter_map(|x| x["index"].as_i64()).collect()
    }

    fn heating(&self, i: i64) -> &Value {
        &self.of("configuration", "zones", i)["heating"]
    }

    fn mode(&self, i: i64) -> &'static str {
        match self.heating(i)["operationModeHeating"].as_str() {
            Some("OFF") => "stop",
            Some("TIME_CONTROLLED" | "AUTO") => "auto",
            _ => "heating",
        }
    }

    fn veto(&self, i: i64) -> bool {
        self.of("state", "zones", i)["currentSpecialFunction"].as_str() == Some(VETO)
    }

    fn setpoint(&self, i: i64) -> Option<f64> {
        let h = self.heating(i);
        let by_hand = h[if self.old { "dayTemperatureHeating" } else { "manualModeSetpointHeating" }].as_f64();
        let now = self.of("state", "zones", i)["desiredRoomTemperatureSetpoint"].as_f64();
        // The control says 0 for « nothing wanted ».
        let first = if self.mode(i) == "heating" && !self.veto(i) { [by_hand, now] } else { [now, by_hand] };
        first.into_iter().flatten().find(|t| (5.0..=30.0).contains(t)).map(|t| round(t, 1))
    }

    fn water_mode(&self, i: i64) -> &'static str {
        let c = self.of("configuration", self.water(), i);
        match c["operationModeDhw"].as_str().or_else(|| c["operationModeDomesticHotWater"].as_str()) {
            Some("OFF") => WATER_MODES[2],
            Some("TIME_CONTROLLED" | "AUTO") => WATER_MODES[1],
            _ => WATER_MODES[0],
        }
    }

    fn water_range(&self, i: i64) -> (f64, f64, f64) {
        let p = self.of("properties", self.water(), i);
        let (min, max) = (p["minSetpoint"].as_f64().unwrap_or(35.0), p["maxSetpoint"].as_f64().unwrap_or(65.0));
        (min.min(max), max.max(min + 1.0), 1.0)
    }

    fn room(&self, i: i64) -> Option<&Value> {
        self.rooms.as_array()?.iter().find(|r| r["roomIndex"].as_i64() == Some(i)).map(|r| &r["roomConfiguration"])
    }

    pub fn shown(&self) -> Vec<Shown> {
        let key = self.key();
        let mut out = vec![];
        for i in self.indexes("zones") {
            let p = self.of("properties", "zones", i);
            if p["isActive"].as_bool() == Some(false) {
                continue;
            }
            let state = self.of("state", "zones", i);
            let name = text(&self.of("configuration", "zones", i)["general"], "name").unwrap_or_else(|| format!("Zone {}", i + 1));
            let circuit = self.of("state", "circuits", p["associatedCircuitIndex"].as_i64().unwrap_or(0));
            let mode = self.mode(i);
            let demand = mode != "stop" && matches!(circuit["circuitState"].as_str(), Some("HEATING" | "COOLING"));
            let degrees = |k: &str| state[k].as_f64().map(|v| round(v, 1));
            let zone = json!({"on": mode != "stop", "mode": mode, "demand": demand, "setpoint": self.setpoint(i).filter(|_| mode != "stop"), "room_temp": degrees("currentRoomTemperature"), "humidity": degrees("currentRoomHumidity")});
            out.push(shown(format!("{key}/zone{i}"), "climate.zone", "climate.zone@1", name.clone(), zone));
            if self.veto(i) {
                out.push(switch(format!("{key}/veto{i}"), format!("{name} – dérogation en cours"), true));
            }
        }
        for r in self.rooms.as_array().into_iter().flatten() {
            let (Some(i), c) = (r["roomIndex"].as_i64(), &r["roomConfiguration"]) else { continue };
            let mode = match c["operationMode"].as_str().unwrap_or_default().to_lowercase().as_str() {
                "off" => "stop",
                "auto" => "auto",
                _ => "heating",
            };
            let name = text(c, "name").unwrap_or_else(|| format!("Pièce {}", i + 1));
            let (now, want) = (c["currentTemperature"].as_f64(), c["temperatureSetpoint"].as_f64());
            // The valves do not tell whether they are open: colder than wanted, they are.
            let demand = mode != "stop" && now.zip(want).is_some_and(|(n, w)| n < w);
            let zone = json!({"on": mode != "stop", "mode": mode, "demand": demand, "room_temp": now, "humidity": c["currentHumidity"].as_f64(), "setpoint": want.filter(|_| mode != "stop")});
            out.push(shown(format!("{key}/room{i}"), "climate.zone", "climate.zone@1", name.clone(), zone));
            if let Some(open) = c["windowState"].as_bool() {
                out.push(shown(format!("{key}/window{i}"), "sensor.contact", "sensor.contact@1", format!("{name} – fenêtre"), json!({"open": open})));
            }
            let low = c["devices"].as_array().into_iter().flatten().any(|d| d["lowBat"].as_bool() == Some(true));
            out.push(flag(format!("{key}/battery{i}"), format!("{name} – pile faible"), low));
        }
        for i in self.indexes(self.water()) {
            let state = self.of("state", self.water(), i);
            if let Some(t) = state["currentDhwTemperature"].as_f64().or_else(|| state["currentDomesticHotWaterTemperature"].as_f64()) {
                out.push(shown(format!("{key}/tank{i}"), "sensor", "environment.sensor@1", "Eau chaude – ballon", json!({"temperature": round(t, 1)})));
            }
            if let Some(t) = self.of("configuration", self.water(), i)["tappingSetpoint"].as_f64() {
                out.push(number_of(format!("{key}/water{i}"), "Eau chaude – température voulue", round(t, 1), self.water_range(i), "°C"));
            }
            out.push(select(format!("{key}/watermode{i}"), "Eau chaude – mode", self.water_mode(i), &WATER_MODES));
            out.push(switch(format!("{key}/boost{i}"), "Eau chaude – boost", state["currentSpecialFunction"].as_str() == Some(BOOST)));
        }
        let s = &self.data["state"]["system"];
        if let Some(t) = s["outdoorTemperature"].as_f64() {
            out.push(shown(format!("{key}/outdoor"), "sensor", "environment.sensor@1", format!("{} – extérieur", self.name), json!({"temperature": round(t, 1)})));
        }
        if let Some(p) = s["systemWaterPressure"].as_f64() {
            out.push(measure(format!("{key}/pressure"), format!("{} – pression du circuit", self.name), round(p, 1), "bar"));
        }
        let doing = match s["energyManagerState"].as_str() {
            _ if s["systemOff"].as_bool() == Some(true) => "Éteinte",
            Some("HEATING") => "Chauffe",
            Some("COOLING") => "Rafraîchit",
            Some("DHW" | "DOMESTIC_HOT_WATER") => "Chauffe l'eau",
            _ => "En attente",
        };
        out.push(shown(format!("{key}/doing"), "sensor", "generic.sensor@1", format!("{} – activité", self.name), json!({"text": doing})));
        let faults: Vec<String> = self
            .faults
            .as_array()
            .into_iter()
            .flatten()
            .flat_map(|d| d["codes"].as_array().into_iter().flatten())
            .filter_map(|c| text(c, "title").or_else(|| text(c, "code")))
            .collect();
        let mut alert = flag(format!("{key}/alert"), format!("{} – défaut", self.name), !faults.is_empty());
        if !faults.is_empty() {
            alert.state.insert("text".into(), json!(faults.join(", ")));
        }
        out.push(alert);
        out
    }

    /// Shows what an order leads to.
    pub fn expect(&mut self, done: &Order) {
        for (section, index, field, value) in &done.then {
            if *section == "rooms" {
                if let Some(r) = self.rooms.as_array_mut().and_then(|a| a.iter_mut().find(|r| r["roomIndex"].as_i64() == Some(*index))) {
                    r["roomConfiguration"][*field] = value.clone();
                }
                continue;
            }
            let (section, list) = section.split_once('.').unwrap_or((section, ""));
            let list = if list == "water" { self.water() } else { list };
            if let Some(x) = self.data[section][list].as_array_mut().and_then(|a| a.iter_mut().find(|x| x["index"].as_i64() == Some(*index))) {
                match field.split_once('.') {
                    Some((a, b)) => x[a][b] = value.clone(),
                    None => x[*field] = value.clone(),
                }
            }
        }
    }

    pub fn order(&self, part: &str, params: &State) -> Result<Option<Vec<Order>>> {
        let what = part.trim_end_matches(|c: char| c.is_ascii_digit());
        let Ok(i) = part[what.len()..].parse::<i64>() else { return Ok(None) };
        let known = match what {
            "zone" | "veto" => self.indexes("zones").contains(&i),
            "room" => self.room(i).is_some(),
            _ => self.indexes(self.water()).contains(&i),
        };
        if !known {
            return Ok(None);
        }
        let base = self.base();
        let control = format!("{SERVICE}/system-control/v1/systems/{}", self.id);
        Ok(Some(match what {
            "zone" => self.zone(i, params)?,
            "veto" if !wants(params)? => vec![self.end_veto(i)],
            "room" => self.valve(i, params)?,
            "water" => {
                let (min, max, step) = self.water_range(i);
                let t = asked(params, "value", min, max, step)?;
                let then = vec![("configuration.water", i, "tappingSetpoint", json!(t))];
                if self.old {
                    vec![order("PATCH", format!("{control}/domestic-hot-water/{i}/tapping-setpoint"), json!({"setpoint": t}), then)]
                } else {
                    vec![order("PATCH", format!("{base}/domestic-hot-water/{i}/temperature"), json!({"setpoint": t as i64}), then)]
                }
            }
            "watermode" => {
                let words = if self.old { ["DAY", "AUTO", "OFF"] } else { ["MANUAL", "TIME_CONTROLLED", "OFF"] };
                let v = words[choice(params, &WATER_MODES)?];
                let field = if self.water() == "dhw" { "operationModeDhw" } else { "operationModeDomesticHotWater" };
                vec![order("PATCH", format!("{base}/domestic-hot-water/{i}/operation-mode"), json!({"operationMode": v}), vec![("configuration.water", i, field, json!(v))])]
            }
            "boost" => {
                let on = wants(params)?;
                let then = vec![("state.water", i, "currentSpecialFunction", json!(if on { BOOST } else { "REGULAR" }))];
                vec![order(if on { "POST" } else { "DELETE" }, format!("{base}/domestic-hot-water/{i}/boost"), if on { json!({}) } else { Value::Null }, then)]
            }
            _ => return Ok(None),
        }))
    }

    fn veto_url(&self, i: i64) -> String {
        if self.old {
            format!("{}/zone/{i}/heating/quick-veto", self.base())
        } else {
            format!("{}/zones/{i}/quick-veto", self.base())
        }
    }

    fn end_veto(&self, i: i64) -> Order {
        order("DELETE", self.veto_url(i), Value::Null, vec![("state.zones", i, "currentSpecialFunction", json!("NONE"))])
    }

    /// The mode a command asks for, `now` being the present one.
    fn asked_mode<'a>(params: &'a State, now: &str) -> Option<&'a str> {
        match (params.get("mode").and_then(Value::as_str), params.get("on").and_then(Value::as_bool)) {
            (Some(m), _) => Some(m),
            (None, Some(false)) => Some("stop"),
            (None, Some(true)) if now == "stop" => Some("auto"),
            _ => None,
        }
    }

    fn zone(&self, i: i64, params: &State) -> Result<Vec<Order>> {
        let mut out = vec![];
        let mut mode = self.mode(i);
        if let Some(m) = Self::asked_mode(params, mode) {
            let v = match (m, self.old) {
                ("stop", _) => "OFF",
                ("auto", false) => "TIME_CONTROLLED",
                ("auto", true) => "AUTO",
                ("heating", false) => "MANUAL",
                ("heating", true) => "DAY",
                _ => return Err(breezone_module_sdk::Error::Unsupported(format!("Vaillant: {m}"))),
            };
            if self.veto(i) {
                out.push(self.end_veto(i));
            }
            let base = if self.old { format!("{SERVICE}/system-control/v1/systems/{}", self.id) } else { self.base() };
            out.push(order(
                "PATCH",
                format!("{base}/zones/{i}/heating-operation-mode"),
                json!({"operationMode": v}),
                vec![("configuration.zones", i, "heating.operationModeHeating", json!(v))],
            ));
            mode = m;
        }
        if params.contains_key("setpoint") {
            let t = asked(params, "setpoint", 5.0, 30.0, 0.5)?;
            let veto = self.veto(i) && out.is_empty();
            let now = ("state.zones", i, "desiredRoomTemperatureSetpoint", json!(t));
            out.push(if veto {
                order("PATCH", self.veto_url(i), json!({"desiredRoomTemperatureSetpoint": t}), vec![now])
            } else if mode == "auto" {
                let then = vec![now, ("state.zones", i, "currentSpecialFunction", json!(VETO))];
                order("POST", self.veto_url(i), json!({"desiredRoomTemperatureSetpoint": t, "duration": VETO_H}), then)
            } else if self.old {
                let then = vec![now, ("configuration.zones", i, "heating.dayTemperatureHeating", json!(t))];
                order("PATCH", format!("{}/zone/{i}/heating/comfort-room-temperature", self.base()), json!({"comfortRoomTemperature": t}), then)
            } else {
                let then = vec![now, ("configuration.zones", i, "heating.manualModeSetpointHeating", json!(t))];
                order("PATCH", format!("{}/zones/{i}/manual-mode-setpoint", self.base()), json!({"setpoint": t, "type": "HEATING"}), then)
            });
        }
        Ok(out)
    }

    fn valve(&self, i: i64, params: &State) -> Result<Vec<Order>> {
        let url = |what: &str| format!("{}/rooms/{i}/configuration/{what}", self.facility());
        let now = self.room(i).and_then(|r| r["operationMode"].as_str()).unwrap_or_default().to_lowercase();
        let mut auto = now == "auto";
        let mut out = vec![];
        if let Some(m) = Self::asked_mode(params, if now == "off" { "stop" } else { "" }) {
            let v = match m {
                "stop" => "off",
                "auto" => "auto",
                "heating" => "manual",
                _ => return Err(breezone_module_sdk::Error::Unsupported(format!("Vaillant: {m}"))),
            };
            out.push(order("PUT", url("operation-mode"), json!({"operationMode": v}), vec![("rooms", i, "operationMode", json!(v))]));
            auto = v == "auto";
        }
        if params.contains_key("setpoint") {
            let t = asked(params, "setpoint", 5.0, 30.0, 0.5)?;
            let then = vec![("rooms", i, "temperatureSetpoint", json!(t))];
            out.push(if auto {
                order("PUT", url("quick-veto"), json!({"temperatureSetpoint": t, "duration": (VETO_H * 60.0) as i64}), then)
            } else {
                order("PUT", url("temperature-setpoint"), json!({"temperatureSetpoint": t}), then)
            });
        }
        Ok(out)
    }
}

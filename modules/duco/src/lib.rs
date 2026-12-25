//! Duco ventilation units on the local network, through the HTTP API of their Connectivity Board 2:
//!
//!   GET  /info?module=General&submodule=Board → {General: {Board: {SerialBoardBox, BoxName, …}}}
//!   GET  /info/nodes → {Nodes: [{Node, General: {Type, Name}, Ventilation: {…}, Sensor: {…}}]}
//!   GET  /action/nodes → the ventilation states each node accepts
//!   POST /action/nodes/{node} {Action: "SetVentilationState", Val}
//!
//! Every value comes wrapped: `{"Val": 42}`. Node 1 is the box itself, the others its valves and
//! room sensors.

#[cfg(test)]
mod tests;

use breezone_module_sdk::{device, host, json, module, Described, Driver, Error, Result, State, Value};
use std::cell::RefCell;
use std::collections::HashMap;

const TIMEOUT_MS: u32 = 10_000;
/// The states shown, among those a node accepts: timed ones last 15, 30 or 45 minutes.
const STATES: [(&str, &str); 17] = [
    ("AUTO", "Automatique"),
    ("CNT1", "Niveau 1"),
    ("CNT2", "Niveau 2"),
    ("CNT3", "Niveau 3"),
    ("MAN1", "Niveau 1, 15 min"),
    ("MAN2", "Niveau 2, 15 min"),
    ("MAN3", "Niveau 3, 15 min"),
    ("MAN1x2", "Niveau 1, 30 min"),
    ("MAN2x2", "Niveau 2, 30 min"),
    ("MAN3x2", "Niveau 3, 30 min"),
    ("MAN1x3", "Niveau 1, 45 min"),
    ("MAN2x3", "Niveau 2, 45 min"),
    ("MAN3x3", "Niveau 3, 45 min"),
    ("EMPT", "Absence"),
    ("AUT1", "Automatique 1"),
    ("AUT2", "Automatique 2"),
    ("AUT3", "Automatique 3"),
];

fn shown(state: &str) -> &str {
    STATES.iter().find(|(s, _)| *s == state).map_or(state, |(_, n)| n)
}

/// What a value holds, wrapped or not.
fn val(v: &Value) -> &Value {
    v.get("Val").unwrap_or(v)
}

fn text(v: &Value) -> Option<String> {
    val(v).as_str().map(str::trim).filter(|s| !s.is_empty()).map(str::to_string)
}

pub struct Duco {
    host: String,
    /// The states each node accepts, asked once.
    accepted: RefCell<HashMap<i64, Vec<String>>>,
}

fn nodes(v: &Value) -> impl Iterator<Item = (i64, &Value)> {
    v["Nodes"].as_array().into_iter().flatten().filter_map(|n| Some((val(&n["Node"]).as_i64()?, n)))
}

/// CO₂, humidity and temperature of a node.
fn climate(n: &Value) -> State {
    let mut s = State::new();
    for (theirs, ours) in [("Co2", "co2"), ("Rh", "humidity"), ("Temp", "temperature")] {
        // 0 ppm or 0 % is a sensor that is not there.
        if let Some(x) = val(&n["Sensor"][theirs]).as_f64().filter(|x| ours == "temperature" || *x > 0.0) {
            s.insert(ours.into(), json!(x));
        }
    }
    s
}

impl Duco {
    fn call(&self, method: &str, path: &str, body: Option<&Value>) -> Result<Value> {
        let body = body.map(Value::to_string);
        let a = host::request(method, &format!("http://{}{path}", self.host), &[("Content-Type", "application/json")], body.as_ref().map(|b| b.as_bytes()), TIMEOUT_MS)?;
        match a.status {
            200 => a.json(),
            404 => Err(Error::Invalid("cette adresse ne répond pas comme un boîtier Duco : il lui faut une Connectivity Board 2 à jour".into())),
            s => Err(Error::Unreachable(format!("Duco {}: HTTP {s}", self.host))),
        }
    }

    fn accepted(&self) -> Result<()> {
        if !self.accepted.borrow().is_empty() {
            return Ok(());
        }
        let v = self.call("GET", "/action/nodes", None)?;
        let mut all = self.accepted.borrow_mut();
        for (id, n) in nodes(&v) {
            let action = n["Actions"].as_array().into_iter().flatten().find(|a| a["Action"] == "SetVentilationState");
            let has = |s: &str| action.and_then(|a| a["Enum"].as_array()).is_some_and(|e| e.iter().any(|x| x == s));
            let states: Vec<String> = STATES.iter().filter(|(s, _)| has(s)).map(|(s, _)| (*s).to_string()).collect();
            if !states.is_empty() {
                all.insert(id, states);
            }
        }
        Ok(())
    }

    /// The nodes with a ventilation of their own: state and flow.
    fn ventilates(&self, id: i64, n: &Value) -> bool {
        self.accepted.borrow().contains_key(&id) && text(&n["Ventilation"]["State"]).is_some()
    }
}

impl Driver for Duco {
    fn open(config: Value, _secret: Option<Value>) -> Result<Self> {
        let h = config["host"].as_str().map(|h| h.trim().trim_start_matches("http://").trim_end_matches('/')).unwrap_or_default();
        if h.is_empty() || !h.chars().all(|c| c.is_ascii_alphanumeric() || matches!(c, '.' | '-' | ':')) {
            return Err(Error::Invalid("invalid address".into()));
        }
        Ok(Duco { host: h.to_string(), accepted: RefCell::default() })
    }

    fn describe(&self) -> Result<Described> {
        let board = self.call("GET", "/info?module=General&submodule=Board", None)?;
        let b = &board["General"]["Board"];
        let model = text(&b["BoxName"]).ok_or_else(|| Error::Invalid("cette adresse ne répond pas comme un boîtier Duco : il lui faut une Connectivity Board 2 à jour".into()))?;
        self.accepted.borrow_mut().clear();
        self.accepted()?;
        let all = self.call("GET", "/info/nodes", None)?;
        let mut devices = vec![];
        for (id, n) in nodes(&all) {
            let kind = text(&n["General"]["Type"]).unwrap_or_default();
            let name = text(&n["General"]["Name"]).unwrap_or_else(|| if kind == "BOX" { "VMC".into() } else { format!("VMC – {kind} {id}") });
            if self.ventilates(id, n) {
                devices.push(device(format!("mode-{id}"), "select", &["generic.select@1"], format!("{name} – mode")));
                if val(&n["Ventilation"]["FlowLvlTgt"]).is_number() {
                    devices.push(device(format!("flow-{id}"), "sensor", &["generic.sensor@1"], format!("{name} – débit")));
                }
            }
            if !climate(n).is_empty() {
                devices.push(device(format!("air-{id}"), "sensor", &["environment.sensor@1"], name));
            }
        }
        Ok(Described {
            model: format!("Duco {}", model.to_lowercase()),
            firmware: text(&b["SwVersion"]),
            identity: text(&b["SerialBoardBox"]).map(|s| format!("duco-{s}")),
            devices,
        })
    }

    fn read(&self) -> Result<Vec<(String, State)>> {
        self.accepted()?;
        let all = self.call("GET", "/info/nodes", None)?;
        let of = |v: Value| v.as_object().cloned().unwrap_or_default();
        let mut out = vec![];
        for (id, n) in nodes(&all) {
            if self.ventilates(id, n) {
                let now = text(&n["Ventilation"]["State"]).unwrap_or_default();
                let accepted = self.accepted.borrow();
                let options: Vec<&str> = accepted.get(&id).into_iter().flatten().map(|s| shown(s)).collect();
                out.push((format!("mode-{id}"), of(json!({"value": shown(&now), "options": options}))));
                if let Some(flow) = val(&n["Ventilation"]["FlowLvlTgt"]).as_f64() {
                    out.push((format!("flow-{id}"), of(json!({"value": flow, "unit": "%"}))));
                }
            }
            let air = climate(n);
            if !air.is_empty() {
                out.push((format!("air-{id}"), air));
            }
        }
        Ok(out)
    }

    fn act(&self, reference: &str, trait_name: &str, action: &str, params: &State) -> Result<()> {
        let id = reference.strip_prefix("mode-").and_then(|i| i.parse::<i64>().ok()).filter(|_| (trait_name, action) == ("generic.select", "set"));
        let id = id.ok_or_else(|| Error::Unsupported(format!("{reference}: {trait_name}.{action}")))?;
        self.accepted()?;
        let said = params.get("value").and_then(Value::as_str).unwrap_or_default();
        let state = self.accepted.borrow().get(&id).and_then(|all| all.iter().find(|s| shown(s) == said).cloned());
        let state = state.ok_or_else(|| Error::Invalid(format!("{said}: no such choice")))?;
        let v = self.call("POST", &format!("/action/nodes/{id}"), Some(&json!({"Action": "SetVentilationState", "Val": state})))?;
        if v["Result"].as_str().is_some_and(|r| r != "SUCCESS") {
            return Err(Error::Invalid(format!("Duco: {}", v["Result"])));
        }
        host::changed();
        Ok(())
    }
}

module!(Duco);

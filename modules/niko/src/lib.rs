//! Niko Home Control, first generation (the controller 550-00508 and its gateway), on the local
//! network: lamps, dimmers, shutters, scenes and the temperature of the thermostats.
//!
//! JSON over TCP, port 8000, without a password: `{"cmd":"listactions"}` and the like, answered on
//! a line each. After `startevents`, the changes come by themselves on the same link.

use breezone_module_sdk::{device, host, json, module, Described, DeviceInfo, Driver, Error, Found, Result, State, Value};
use lights::{Lamp, Wanted};
use std::cell::{Cell, RefCell};

const PORT: u16 = 8000;
const TIMEOUT_MS: u32 = 6000;
const MAX_LINE: usize = 1 << 20;
/// What a shutter takes in place of a level.
const UP: i64 = 255;
const DOWN: i64 = 254;
const STOP: i64 = 253;

pub struct Niko {
    host: String,
    line: Cell<Option<u32>>,
    buffer: RefCell<Vec<u8>>,
    actions: RefCell<Vec<Value>>,
    /// The names of the places, by number.
    places: RefCell<Vec<(i64, String)>>,
}

/// A number written as one or as text.
fn int(v: &Value) -> Option<i64> {
    v.as_i64().or_else(|| v.as_str()?.trim().parse().ok())
}

fn action(a: &Value, places: &[(i64, String)]) -> Option<(DeviceInfo, State)> {
    let id = int(&a["id"])?;
    let place = int(&a["location"]).and_then(|l| places.iter().find(|(id, _)| *id == l)).map(|(_, n)| n.as_str());
    let name = a["name"].as_str().map(str::trim).filter(|n| !n.is_empty()).map_or_else(|| format!("Niko {id}"), str::to_string);
    let name = match place {
        Some(p) if !name.to_lowercase().contains(&p.to_lowercase()) => format!("{name} ({p})"),
        _ => name,
    };
    let level = int(&a["value1"]).unwrap_or(0);
    let mut s = State::new();
    Some(match int(&a["type"])? {
        0 => (device(format!("scene:{id}"), "generic.button", &["generic.button@1"], name), s),
        1 => (device(format!("lamp:{id}"), "light", &["light@1"], name), Lamp { on: level > 0, ..Lamp::default() }.state()),
        2 => (device(format!("dimmer:{id}"), "light", &["light@1"], name), Lamp { on: level > 0, brightness: Some(level.clamp(0, 100)), ..Lamp::default() }.state()),
        4 | 5 => {
            s.insert("position".into(), json!(level.clamp(0, 100)));
            s.insert("stoppable".into(), json!(true));
            (device(format!("shutter:{id}"), "cover.position", &["cover.position@1"], name), s)
        }
        _ => return None,
    })
}

fn thermostat(t: &Value) -> Option<(DeviceInfo, State)> {
    let id = int(&t["id"])?;
    let measured = int(&t["measured"]).filter(|m| *m > 0)?;
    let mut s = State::new();
    s.insert("temperature".into(), json!(measured as f64 / 10.0));
    Some((device(format!("thermostat:{id}"), "environment.sensor", &["environment.sensor@1"], t["name"].as_str().unwrap_or("Thermostat")), s))
}

/// The level a dimmer comes back to is written when it goes off, here or at its button.
fn goes_off(old: &Value, level: i64) {
    let before = int(&old["value1"]).unwrap_or(0);
    if let (Some(id), Some(2), true) = (int(&old["id"]), int(&old["type"]), before > 0 && level == 0) {
        host::store_set(&format!("level:{id}"), Some(before.to_string().as_bytes()));
    }
}

impl Niko {
    /// The whole messages of what was received.
    fn feed(&self, data: &[u8]) -> Vec<Value> {
        let mut buffer = self.buffer.borrow_mut();
        if buffer.len() + data.len() > MAX_LINE {
            buffer.clear();
        }
        buffer.extend(data);
        let mut out = vec![];
        while let Some(end) = buffer.iter().position(|b| matches!(b, b'\r' | b'\n')) {
            let line: Vec<u8> = buffer.drain(..=end).collect();
            out.extend(host::Answer { status: 200, headers: vec![], body: line }.json().ok());
        }
        out
    }

    /// Keeps the new levels of an event. Whether one changed.
    fn told(&self, m: &Value) -> bool {
        if m["event"] != "listactions" {
            return false;
        }
        let mut actions = self.actions.borrow_mut();
        let mut changed = false;
        for new in m["data"].as_array().into_iter().flatten() {
            let Some(level) = int(&new["value1"]) else { continue };
            if let Some(a) = actions.iter_mut().find(|a| int(&a["id"]) == int(&new["id"])) {
                changed |= int(&a["value1"]) != Some(level);
                goes_off(a, level);
                a["value1"] = json!(level);
            }
        }
        changed
    }

    /// The level of a dimmer that is on.
    fn level(&self, id: &str) -> Option<i64> {
        let actions = self.actions.borrow();
        let a = actions.iter().find(|a| int(&a["id"]).is_some_and(|i| i.to_string() == id))?;
        int(&a["value1"]).filter(|l| *l > 0)
    }

    fn close(&self) {
        if let Some(l) = self.line.take() {
            host::unsubscribe(l);
        }
        self.buffer.borrow_mut().clear();
    }

    fn ask_on(&self, line: u32, order: &Value) -> Result<Value> {
        host::send(line, order.to_string().as_bytes())?;
        loop {
            let mut found = None;
            for m in self.feed(&host::receive(line, TIMEOUT_MS)?) {
                if m["cmd"] == order["cmd"] {
                    found = Some(m["data"].clone());
                } else {
                    self.told(&m);
                }
            }
            if let Some(data) = found {
                return match int(&data["error"]).unwrap_or(0) {
                    0 => Ok(data),
                    e => Err(Error::Invalid(format!("the controller refused it (error {e})"))),
                };
            }
        }
    }

    fn ask(&self, order: &Value) -> Result<Value> {
        for again in [true, false] {
            let line = match self.line.get() {
                Some(l) => l,
                None => {
                    let l = host::subscribe(&format!("tcp://{}:{PORT}", self.host))?;
                    self.line.set(Some(l));
                    self.ask_on(l, &json!({"cmd": "startevents"})).inspect_err(|_| self.close())?;
                    l
                }
            };
            match self.ask_on(line, order) {
                // The controller closed the link: once more on a new one.
                Err(Error::Unreachable(m)) => {
                    self.close();
                    if !again {
                        return Err(Error::Unreachable(m));
                    }
                }
                r => return r,
            }
        }
        Err(Error::Unreachable("the controller does not answer".into()))
    }

    fn list(&self, cmd: &str) -> Result<Vec<Value>> {
        Ok(self.ask(&json!({ "cmd": cmd }))?.as_array().cloned().unwrap_or_default())
    }

    fn all(&self) -> Result<Vec<(DeviceInfo, State)>> {
        let actions = self.list("listactions")?;
        for old in self.actions.borrow().iter() {
            if let Some(level) = actions.iter().find(|a| int(&a["id"]) == int(&old["id"])).and_then(|a| int(&a["value1"])) {
                goes_off(old, level);
            }
        }
        *self.actions.borrow_mut() = actions;
        let places = self.places.borrow();
        let mut out: Vec<(DeviceInfo, State)> = self.actions.borrow().iter().filter_map(|a| action(a, &places)).collect();
        // Not every controller has thermostats.
        out.extend(self.list("listthermostat").unwrap_or_default().iter().filter_map(thermostat));
        Ok(out)
    }

    fn execute(&self, id: &str, value: i64) -> Result<()> {
        let id: i64 = id.parse().map_err(|_| Error::Invalid("no such action".into()))?;
        self.ask(&json!({"cmd": "executeactions", "id": id, "value1": value})).map(|_| ())
    }
}

impl Driver for Niko {
    fn open(config: Value, _secret: Option<Value>) -> Result<Self> {
        Ok(Niko { host: lights::host_of(&config)?, line: Cell::default(), buffer: RefCell::default(), actions: RefCell::default(), places: RefCell::default() })
    }

    fn describe(&self) -> Result<Described> {
        let system = self.ask(&json!({"cmd": "systeminfo"}))?;
        let places = self.list("listlocations").unwrap_or_default();
        *self.places.borrow_mut() = places.iter().filter_map(|p| Some((int(&p["id"])?, p["name"].as_str()?.trim().to_string()))).filter(|(_, n)| !n.is_empty()).collect();
        Ok(Described {
            model: "Niko Home Control".into(),
            firmware: system["swversion"].as_str().map(str::to_string),
            identity: None,
            devices: self.all()?.into_iter().map(|(d, _)| d).collect(),
        })
    }

    fn read(&self) -> Result<Vec<(String, State)>> {
        Ok(self.all()?.into_iter().map(|(d, s)| (d.reference, s)).collect())
    }

    fn act(&self, reference: &str, trait_name: &str, action: &str, params: &State) -> Result<()> {
        let (kind, id) = reference.split_once(':').unwrap_or_default();
        match (kind, trait_name, action) {
            ("scene", "generic.button", "press") => self.execute(id, 100)?,
            ("lamp", "light", "set") => self.execute(id, if Wanted::of(params)?.on { 100 } else { 0 })?,
            ("dimmer", "light", "set") => {
                let w = Wanted::of(params)?;
                let last = format!("level:{id}");
                let level = match (w.on, w.brightness) {
                    (false, _) => 0,
                    (true, Some(b)) => b,
                    (true, None) => self.level(id).or_else(|| String::from_utf8(host::store_get(&last)?).ok()?.parse().ok()).unwrap_or(100),
                };
                self.execute(id, level)?;
                if level > 0 {
                    host::store_set(&last, Some(level.to_string().as_bytes()));
                }
                self.told(&json!({"event": "listactions", "data": [{"id": id, "value1": level}]}));
            }
            ("shutter", "cover.position", "stop") => self.execute(id, STOP)?,
            // A shutter goes to its ends: the controller takes no position.
            ("shutter", "cover.position", "set") => {
                let open = params.get("position").and_then(Value::as_i64).ok_or_else(|| Error::Invalid("position is needed".into()))?;
                self.execute(id, if open >= 50 { UP } else { DOWN })?;
            }
            _ => return Err(Error::Unsupported(format!("{reference}: {trait_name}.{action}"))),
        }
        host::changed();
        Ok(())
    }

    fn on_message(&self, subscription: u32, data: &[u8]) -> Result<()> {
        if self.line.get() != Some(subscription) {
            return Ok(());
        }
        let mut changed = false;
        for m in self.feed(data) {
            changed |= self.told(&m);
        }
        if changed {
            host::changed();
        }
        Ok(())
    }

    fn identify(host_: &str, _announced: Option<&Value>) -> Option<Found> {
        let me = Niko::open(json!({ "host": host_ }), None).ok()?;
        let system = me.ask(&json!({"cmd": "systeminfo"}));
        me.close();
        let v = system.ok().filter(|v| v["swversion"].is_string())?;
        Some(Found { model: "Niko Home Control".into(), firmware: v["swversion"].as_str().map(str::to_string), ..Found::default() })
    }
}

module!(Niko);

#[cfg(test)]
mod tests {
    use super::*;
    use breezone_module_sdk::testing;

    const MANIFEST: &str = include_str!("../manifest.json");

    fn controller(q: &[u8]) -> Vec<Vec<u8>> {
        let q = host::Answer { status: 200, headers: vec![], body: q.to_vec() }.json().unwrap();
        let data = match q["cmd"].as_str().unwrap() {
            "systeminfo" => json!({"swversion": "1.10.0.40209", "api": "1.19"}),
            "listlocations" => json!([{"id": 0, "name": ""}, {"id": 1, "name": "Salon"}]),
            "listactions" => json!([
                {"id": 0, "name": "Tout éteindre", "type": 0, "location": 0, "value1": 0},
                {"id": 1, "name": "Plafonnier", "type": 1, "location": 1, "value1": 100},
                {"id": 2, "name": "Lampe salon", "type": 2, "location": 1, "value1": 35},
                {"id": 3, "name": "Volet", "type": 4, "location": 1, "value1": 100}
            ]),
            "listthermostat" => json!([{"id": 0, "name": "Séjour", "location": 1, "measured": 215, "setpoint": 200, "mode": 0}]),
            "executeactions" => {
                host::store_set("sent", Some(q.to_string().as_bytes()));
                json!({"error": 0})
            }
            _ => json!({"error": 0}),
        };
        let line = format!("{}\r\n", json!({"cmd": q["cmd"], "data": data}));
        // In two pieces, as TCP may give them.
        let (a, b) = line.split_at(line.len() / 3 * 2);
        vec![a.as_bytes().to_vec(), b.as_bytes().to_vec()]
    }

    fn start() -> Niko {
        testing::reset();
        testing::answer_sent(|_, q| controller(q));
        testing::open(json!({"host": "192.168.1.65"}), None)
    }

    #[test]
    fn a_house() {
        let me = start();
        let described = me.describe().unwrap();
        assert_eq!(described.devices.iter().map(|d| d.name.as_str()).collect::<Vec<&str>>(), ["Tout éteindre", "Plafonnier (Salon)", "Lampe salon", "Volet (Salon)", "Séjour"]);
        let s = testing::check(&me, MANIFEST);
        assert_eq!(
            (&s["lamp:1"]["on"], &s["dimmer:2"]["brightness"], &s["shutter:3"]["position"], &s["thermostat:0"]["temperature"]),
            (&json!(true), &json!(35), &json!(100), &json!(21.5))
        );
        me.on_message(1, b"{\"event\":\"listactions\",\"data\":[{\"id\":1,\"value1\":0}]}\r\n").unwrap();
        assert_eq!((testing::changed_count(), me.actions.borrow()[1]["value1"].clone()), (1, json!(0)));
    }

    #[test]
    fn orders() {
        let me = start();
        let act = |r: &str, t: &str, a: &str, v: Value| {
            me.act(r, t, a, v.as_object().unwrap()).unwrap();
            let sent = host::Answer { status: 200, headers: vec![], body: host::store_get("sent").unwrap() }.json().unwrap();
            (sent["id"].as_i64().unwrap(), sent["value1"].as_i64().unwrap())
        };
        assert_eq!(act("scene:0", "generic.button", "press", json!({})), (0, 100));
        assert_eq!(act("dimmer:2", "light", "set", json!({"brightness": 60})), (2, 60));
        assert_eq!(act("dimmer:2", "light", "set", json!({"on": false})), (2, 0));
        assert_eq!(act("dimmer:2", "light", "set", json!({"on": true})), (2, 60), "as it was");
        assert_eq!(act("shutter:3", "cover.position", "set", json!({"position": 0})), (3, 254));
        assert_eq!(act("shutter:3", "cover.position", "stop", json!({})), (3, 253));
    }

    #[test]
    fn a_dimmer_keeps_its_level() {
        let me = start();
        me.read().unwrap();
        let set = |v: Value| {
            me.act("dimmer:2", "light", "set", v.as_object().unwrap()).unwrap();
            host::Answer { status: 200, headers: vec![], body: host::store_get("sent").unwrap() }.json().unwrap()["value1"].as_i64().unwrap()
        };
        assert_eq!(set(json!({"on": true})), 35, "already on");
        assert_eq!((set(json!({"on": false})), set(json!({"on": true}))), (0, 35));
        // Dimmed, then turned off, at its button.
        me.on_message(1, b"{\"event\":\"listactions\",\"data\":[{\"id\":2,\"value1\":70}]}\r\n").unwrap();
        me.on_message(1, b"{\"event\":\"listactions\",\"data\":[{\"id\":2,\"value1\":0}]}\r\n").unwrap();
        assert_eq!(set(json!({"on": true})), 70);
    }

    #[test]
    fn a_link_that_was_closed() {
        let me = start();
        me.read().unwrap();
        testing::answer_sent(|line, q| if line == 1 { vec![] } else { controller(q) });
        me.read().unwrap();
        assert_eq!(testing::subscribed(), ["tcp://192.168.1.65:8000"; 2]);
        testing::answer_sent(|_, _| vec![]);
        assert!(me.read().is_err());
        assert!(Niko::identify("192.168.1.65", None).is_none());
    }
}

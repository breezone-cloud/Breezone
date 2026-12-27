//! Sunology kits and batteries (PLAY, CITY, HOME, STOREY…) through the STREAM Connect hub, on the
//! local network: `ws://hub:20199/ws`.
//!
//! The hub talks by itself, in JSON `{event, data}`. `productInfo` gives the devices as the link
//! opens; `solarEvent`, `batteryEvent`, `gridEvent` and `onOffEvent` give their values as they
//! change, a field that did not being left out. A power is positive when it is taken: by a battery
//! that charges, or by the house from the grid.

use breezone_module_sdk::{host, json, module, Described, Driver, Error, Found, Result, State, Value};
use solar::{num, Battery, Choice, Days, Inverter, Meter, Panel, Plant};
use std::cell::{Cell, RefCell};

const PORT: u16 = 20199;
/// Without a word for this long, the link is opened again.
const SILENT_S: i64 = 180;
const HELLO_MS: u32 = 8000;
/// The first values come within seconds: they are waited for when the source is added.
const FIRST_MS: u32 = 3000;
const FIRST_MESSAGES: usize = 40;
const MODES: [(&str, &str); 3] = [("FLOW", "Automatique"), ("FORCED_ON", "Marche forcée"), ("FORCED_OFF", "Arrêt forcé")];

/// A device of the hub, and all it said so far.
struct Unit {
    id: String,
    product: String,
    said: Value,
    /// It gave values, not only its description.
    heard: bool,
}

/// Writes what is new over what is known, at any depth.
fn merge(known: &mut Value, new: &Value) {
    match (known, new) {
        (Value::Object(known), Value::Object(new)) => {
            for (k, v) in new {
                merge(known.entry(k.clone()).or_insert(Value::Null), v);
            }
        }
        // The inputs of an inverter: each has its number.
        (Value::Array(known), Value::Array(new)) if new.iter().all(|v| v["mpptIndex"].is_number()) => {
            for v in new {
                match known.iter_mut().find(|k| k["mpptIndex"] == v["mpptIndex"]) {
                    Some(k) => merge(k, v),
                    None => known.push(v.clone()),
                }
            }
        }
        (known, new) => *known = new.clone(),
    }
}

impl Unit {
    fn label(&self) -> String {
        let model = match self.product.as_str() {
            "PLAY_MAX" => "PLAY Max",
            "HOME_PV" => "HOME",
            "STREAM_METER" => "STREAM Meter",
            "ERL_GEN2" => "Linky",
            "STREAM_OUTLET" => "Prise",
            "LEGRAND_CONTACTOR" => "Contacteur",
            other => other,
        };
        let name = self.said["name"].as_str().map(str::trim).filter(|n| !n.is_empty() && *n != self.id);
        name.map_or_else(|| format!("Sunology {model}"), str::to_string)
    }

    fn solar(&self, plant: &mut Plant) {
        let s = &self.said;
        let panels: Vec<Panel> = (s["mppts"].as_array().into_iter().flatten())
            .filter_map(|m| {
                Some(Panel {
                    // Counted from 0 or from 1, by the model: only its order matters.
                    port: m["mpptIndex"].as_u64()? as u16,
                    volts: num(&m["pvV"]),
                    amps: num(&m["pvI"]),
                    watts: num(&m["pvP"]),
                    total: num(&m["totalGen"]).map(|wh| wh / 1000.0),
                    ..Panel::default()
                })
            })
            .collect();
        let total = panels.iter().filter_map(|p| p.total).reduce(|a, b| a + b);
        // With a battery behind the panels, what the microinverter gives is not what they produce.
        let (panels_w, given) = (num(&s["pvP"]), num(&s["miP"]));
        let power = if self.product == "PLAY_MAX" { panels_w.or(given) } else { given.or(panels_w) };
        plant.inverters.push(Inverter { key: format!("inverter:{}", self.id), name: self.label(), power: power.unwrap_or(0.0), total, panels, ..Inverter::default() });
    }

    fn battery(&self, plant: &mut Plant) {
        // The values are in `battery` or beside it, by the version of the hub.
        let of = |k: &str| num(&self.said["battery"][k]).or_else(|| num(&self.said[k]));
        let name = if self.product == "PLAY_MAX" { format!("{} batterie", self.label()) } else { self.label() };
        // Wh, or kWh for a value too small to be.
        let capacity = of("capacity").map(|c| if c >= 100.0 { c / 1000.0 } else { c });
        plant.batteries.push(Battery { key: format!("battery:{}", self.id), name, soc: of("batPct"), power: of("batPow").or_else(|| of("batP")).unwrap_or(0.0), capacity });
    }

    /// The clamps of a meter: each measures what it was set for.
    fn clamps(&self, plant: &mut Plant) {
        for (field, suffix, name) in [("electricalData", "", ""), ("electricalDataP1", ":1", " 1"), ("electricalDataP2", ":2", " 2"), ("electricalDataP3", ":3", " 3")] {
            let role = self.said["features"][field].as_str().unwrap_or("UNUSED");
            let v = |k: &str| num(&self.said[field][k]);
            let kwh = |k: &str| v(k).map(|wh| wh / 1000.0);
            let (key, name) = (format!("{}{suffix}", self.id), format!("{}{name}", self.label()));
            let power = v("power").unwrap_or(0.0);
            if role.starts_with("PROD") {
                plant.inverters.push(Inverter { key: format!("inverter:{key}"), name, power: power.abs(), total: kwh("prodTot"), voltage: v("voltage"), ..Inverter::default() });
            } else if role.starts_with("GRID") || role.starts_with("LOAD") {
                let load = role.starts_with("LOAD");
                let phase = |p: &str| num(&self.said[format!("electricalData{p}")]["power"]).filter(|_| suffix.is_empty());
                plant.meters.push(Meter {
                    key: format!("meter:{key}"),
                    name,
                    power,
                    phases: [phase("P1"), phase("P2"), phase("P3")],
                    voltage: v("voltage"),
                    energy_in: kwh("consoTot"),
                    energy_out: kwh("prodTot").filter(|_| !load),
                    load,
                });
            }
        }
    }

    fn fill(&self, plant: &mut Plant) {
        let s = &self.said;
        match self.product.as_str() {
            "PLAY" | "PLAY2" | "CITY" | "HOME_PV" => self.solar(plant),
            "PLAY_MAX" => {
                self.solar(plant);
                self.battery(plant);
            }
            "STOREY" | "KYP" => self.battery(plant),
            "STREAM_METER" => self.clamps(plant),
            "ERL_GEN2" => plant.meters.push(Meter {
                key: format!("meter:{}", self.id),
                name: self.label(),
                // Apparent powers (VA): a Linky gives no other.
                power: num(&s["appPowerUsage"]).unwrap_or(0.0) - num(&s["appPowerProd"]).unwrap_or(0.0),
                energy_in: num(&s["indexesErl"]["energyConsumedTotal"]).map(|wh| wh / 1000.0),
                energy_out: num(&s["indexesErl"]["energyProducedTotal"]).map(|wh| wh / 1000.0),
                ..Meter::default()
            }),
            "STREAM_OUTLET" | "LEGRAND_CONTACTOR" => {
                let v = |k: &str| num(&s["electricalData"][k]);
                plant.meters.push(Meter {
                    key: format!("load:{}", self.id),
                    name: self.label(),
                    power: v("power").unwrap_or(0.0),
                    voltage: v("voltage"),
                    energy_in: v("consoTot").map(|wh| wh / 1000.0),
                    load: true,
                    ..Meter::default()
                });
                if let Some(mode) = s["features"]["flowNode"]["mode"].as_str() {
                    plant.choices.push(Choice {
                        key: format!("mode:{}", self.id),
                        name: format!("{} mode", self.label()),
                        value: MODES.iter().find(|(c, _)| *c == mode).map_or("Autre", |(_, n)| n).into(),
                        options: MODES.iter().map(|(_, n)| (*n).to_string()).collect(),
                    });
                }
            }
            _ => {}
        }
    }
}

pub struct Sunology {
    host: String,
    port: u16,
    days: Days,
    socket: Cell<Option<u32>>,
    last_heard: Cell<i64>,
    hub: RefCell<Option<(String, Option<String>)>>,
    units: RefCell<Vec<Unit>>,
}

impl Sunology {
    /// Keeps what a message says. Whether it changes a device.
    fn told(&self, data: &[u8]) -> bool {
        self.last_heard.set(host::now());
        let Ok(message) = host::Answer { status: 200, headers: vec![], body: data.to_vec() }.json() else { return false };
        let data = &message["data"];
        match message["event"].as_str().unwrap_or_default() {
            "productInfo" => {
                if data["productName"] == "STREAM_CONNECT" {
                    let Some(id) = data["id"].as_str() else { return false };
                    *self.hub.borrow_mut() = Some((id.to_string(), data["fwVersion"].as_str().map(str::to_string)));
                    for d in data["devices"].as_array().into_iter().flatten() {
                        self.product(d);
                    }
                } else {
                    self.product(data);
                }
                true
            }
            "solarEvent" | "batteryEvent" | "gridEvent" | "onOffEvent" => {
                let mut units = self.units.borrow_mut();
                let Some(unit) = units.iter_mut().find(|u| data["id"] == u.id.as_str()) else { return false };
                merge(&mut unit.said, data);
                unit.heard = true;
                true
            }
            _ => false,
        }
    }

    fn product(&self, d: &Value) {
        let (Some(id), Some(product)) = (d["id"].as_str(), d["productName"].as_str()) else { return };
        let mut units = self.units.borrow_mut();
        match units.iter_mut().find(|u| u.id == id) {
            Some(u) => {
                // The clamps no longer used are left out.
                if d["features"].is_object() {
                    u.said["features"] = Value::Null;
                }
                merge(&mut u.said, d);
            }
            None => units.push(Unit { id: id.into(), product: product.into(), said: d.clone(), heard: false }),
        }
    }

    fn close(&self) {
        if let Some(s) = self.socket.take() {
            host::unsubscribe(s);
        }
    }

    /// The link, opened when there is none or when it says nothing any more.
    fn link(&self) -> Result<u32> {
        if let Some(s) = self.socket.get() {
            if host::now() - self.last_heard.get() < SILENT_S {
                return Ok(s);
            }
            self.close();
        }
        let s = host::subscribe(&format!("ws://{}:{}/ws", self.host, self.port))?;
        self.socket.set(Some(s));
        self.hub.take();
        let mut patience = FIRST_MESSAGES;
        while self.hub.borrow().is_none() {
            patience -= 1;
            let heard = if patience == 0 { Err(Error::Unsupported("not a STREAM Connect hub".into())) } else { host::receive(s, HELLO_MS) };
            match heard {
                Ok(data) => _ = self.told(&data),
                Err(e) => {
                    self.close();
                    return Err(e);
                }
            }
        }
        Ok(s)
    }

    /// The devices, those that gave no value yet too when `all`.
    fn plant(&self, all: bool) -> Plant {
        let mut plant = Plant::default();
        self.units.borrow().iter().filter(|u| all || u.heard).for_each(|u| u.fill(&mut plant));
        plant
    }
}

impl Driver for Sunology {
    fn open(config: Value, _secret: Option<Value>) -> Result<Self> {
        Ok(Sunology {
            host: modbus::host_of(&config)?,
            port: modbus::port_of(&config)?.unwrap_or(PORT),
            days: Days::new(&config),
            socket: Cell::default(),
            last_heard: Cell::default(),
            hub: RefCell::default(),
            units: RefCell::default(),
        })
    }

    fn describe(&self) -> Result<Described> {
        let s = self.link()?;
        // The inputs of an inverter are known from its first values.
        for _ in 0..FIRST_MESSAGES {
            if self.units.borrow().iter().all(|u| u.heard) {
                break;
            }
            let Ok(data) = host::receive(s, FIRST_MS) else { break };
            self.told(&data);
        }
        let hub = self.hub.borrow().clone();
        Ok(Described { model: "Sunology STREAM Connect".into(), firmware: hub.as_ref().and_then(|h| h.1.clone()), devices: self.plant(true).devices(), identity: hub.map(|h| h.0) })
    }

    fn read(&self) -> Result<Vec<(String, State)>> {
        self.link()?;
        Ok(self.plant(false).states(&self.days))
    }

    fn act(&self, reference: &str, trait_name: &str, action: &str, params: &State) -> Result<()> {
        match (reference.strip_prefix("mode:"), trait_name, action) {
            (Some(id), "generic.select", "set") => {
                let mode = solar::wanted_choice(params, &MODES)?;
                let features = json!({"flowNode": {"mode": mode}});
                let order = json!({"event": "hubCommand", "data": {"deviceConfig": {"id": id, "features": features}}}).to_string();
                if host::send(self.link()?, order.as_bytes()).is_err() {
                    // The hub closed the link since the last read.
                    self.close();
                    host::send(self.link()?, order.as_bytes())?;
                }
                if let Some(u) = self.units.borrow_mut().iter_mut().find(|u| u.id == id) {
                    merge(&mut u.said, &json!({ "features": features }));
                }
                host::changed();
                Ok(())
            }
            _ => Err(Error::Unsupported(format!("{reference}: {trait_name}.{action}"))),
        }
    }

    fn on_message(&self, subscription: u32, data: &[u8]) -> Result<()> {
        if self.socket.get() == Some(subscription) && self.told(data) {
            host::changed();
        }
        Ok(())
    }

    fn diagnostic(&self) -> Result<Value> {
        Ok(json!({ "devices": self.units.borrow().iter().map(|u| u.said.clone()).collect::<Vec<Value>>() }))
    }

    fn identify(_host: &str, announced: Option<&Value>) -> Option<Found> {
        let service = announced?["service"].as_str()?;
        service.starts_with("_solarhome.").then(|| Found { model: "Sunology STREAM Connect".into(), ..Found::default() })
    }
}

module!(Sunology);

#[cfg(test)]
mod tests {
    use super::*;
    use breezone_module_sdk::testing;
    use modbus::bench::field;

    const MANIFEST: &str = include_str!("../manifest.json");
    const NOW: i64 = 1_766_833_200;

    fn hub(devices: &Value) -> String {
        json!({"event": "productInfo", "data": {"id": "28372FE80001", "productName": "STREAM_CONNECT", "fwVersion": "HB2026W39.1", "devices": devices}}).to_string()
    }

    fn start(messages: &[String]) -> Sunology {
        testing::reset();
        testing::set_now(NOW);
        let me: Sunology = testing::open(json!({"host": "192.168.1.20"}), None);
        for m in messages {
            testing::incoming(1, m.as_bytes());
        }
        me
    }

    fn event(name: &str, data: &Value) -> String {
        json!({"event": name, "data": data}).to_string()
    }

    #[test]
    fn a_house() {
        let me = start(&[
            hub(&json!([
                {"id": "P1", "productName": "PLAY_MAX", "battery": {"capacity": 2150}},
                {"id": "S1", "productName": "STOREY", "name": "Cave", "battery": {"capacity": 2200}},
                {"id": "M1", "productName": "STREAM_METER", "features": {"electricalDataP1": "GRID", "electricalDataP2": "PRODUCER", "electricalDataP3": "LOAD"}},
                {"id": "L1", "productName": "ERL_GEN2"},
                {"id": "X1", "productName": "SOMETHING_NEW"}
            ])),
            event(
                "solarEvent",
                &json!({"id": "P1", "pvP": 410, "miP": 150, "batP": 260, "batPct": 64, "mppts": [{"mpptIndex": 1, "pvP": 210, "pvV": 38.5, "pvI": 5.45, "totalGen": 120_000}, {"mpptIndex": 2, "pvP": 200, "totalGen": 110_000}]}),
            ),
            event("batteryEvent", &json!({"id": "S1", "status": "DISCHARGING", "battery": {"batPow": -600, "batPct": 41}})),
            event(
                "gridEvent",
                &json!({"id": "M1", "electricalDataP1": {"power": -320, "voltage": 236.2, "consoTot": 4_512_000, "prodTot": 802_000}, "electricalDataP2": {"power": -900, "prodTot": 1_000_000}, "electricalDataP3": {"power": 75}}),
            ),
            event("gridEvent", &json!({"id": "L1", "appPowerUsage": 0, "appPowerProd": 350, "indexesErl": {"energyConsumedTotal": 9_000_000, "energyProducedTotal": 70_000}})),
            event("onOffEvent", &json!({"id": "X1", "onOff": true})),
        ]);
        let s = testing::check(&me, MANIFEST);
        assert_eq!(testing::subscribed(), ["ws://192.168.1.20:20199/ws"]);
        let v = |r: &str, k: &str| field(&s, r, k).clone();
        assert_eq!((v("inverter:P1", "power"), v("inverter:P1", "energy_total"), v("pv:P1:2", "power")), (json!(410.0), json!(230.0), json!(200.0)));
        assert_eq!(
            (v("battery:P1", "power"), v("battery:P1", "capacity"), v("battery:S1", "power"), v("battery:S1", "soc")),
            (json!(260.0), json!(2.15), json!(-600.0), json!(41))
        );
        assert_eq!(
            (v("meter:M1:1", "power"), v("meter:M1:1", "energy_out"), v("inverter:M1:2", "power"), v("meter:M1:3", "power")),
            (json!(-320.0), json!(802.0), json!(900.0), json!(75.0))
        );
        assert_eq!((v("meter:L1", "power"), v("meter:L1", "energy_in")), (json!(-350.0), json!(9000.0)));

        // A field left out keeps its value.
        me.on_message(1, event("solarEvent", &json!({"id": "P1", "mppts": [{"mpptIndex": 2, "pvP": 90}]})).as_bytes()).unwrap();
        let s: std::collections::HashMap<_, _> = me.read().unwrap().into_iter().collect();
        assert_eq!((field(&s, "pv:P1:2", "power"), field(&s, "pv:P1:1", "power"), field(&s, "inverter:P1", "power")), (&json!(90.0), &json!(210.0), &json!(410.0)));
        assert_eq!(testing::changed_count(), 1);
    }

    #[test]
    fn an_outlet_is_forced_on() {
        let me = start(&[
            hub(&json!([{"id": "O1", "productName": "STREAM_OUTLET", "features": {"flowNode": {"mode": "FLOW", "enabled": true}}}])),
            event("onOffEvent", &json!({"id": "O1", "onOff": true, "electricalData": {"power": 1200, "voltage": 231, "consoTot": 5500}})),
        ]);
        let s = testing::check(&me, MANIFEST);
        assert_eq!((field(&s, "load:O1", "power"), field(&s, "load:O1", "energy_in"), field(&s, "mode:O1", "value")), (&json!(1200.0), &json!(5.5), &json!("Automatique")));
        me.act("mode:O1", "generic.select", "set", json!({"value": "Marche forcée"}).as_object().unwrap()).unwrap();
        let sent: Value = host::Answer { status: 200, headers: vec![], body: testing::sent()[0].1.clone() }.json().unwrap();
        assert_eq!(sent, json!({"event": "hubCommand", "data": {"deviceConfig": {"id": "O1", "features": {"flowNode": {"mode": "FORCED_ON"}}}}}));
        let s: std::collections::HashMap<_, _> = me.read().unwrap().into_iter().collect();
        assert_eq!(field(&s, "mode:O1", "value"), &json!("Marche forcée"));
    }

    #[test]
    fn a_silent_link_is_opened_again() {
        let me = start(&[hub(&json!([{"id": "P1", "productName": "PLAY"}]))]);
        assert_eq!(me.read().unwrap(), vec![], "nothing was measured yet");
        testing::set_now(NOW + SILENT_S);
        testing::incoming(2, hub(&json!([])));
        me.read().unwrap();
        assert_eq!(testing::subscribed().len(), 2);
        testing::set_now(NOW + 2 * SILENT_S);
        assert!(me.read().is_err(), "nobody answers any more");
    }
}

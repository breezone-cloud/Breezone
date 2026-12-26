//! Marstek Venus batteries on the local network: their « Open API », JSON-RPC over UDP 30000, off
//! until it is turned on in the Marstek app.
//!
//!   → {"id": 1, "method": "ES.GetStatus", "params": {"id": 0}}
//!   ← {"id": 1, "src": "VenusE 3.0-<mac>", "result": {…}} or {"id": 1, "error": {"code", "message"}}
//!
//! A battery hears nothing for a second or two after an answer, and some firmwares turn this API
//! off again when it is asked too often: few questions, one reading a minute, and `Bat.GetStatus`
//! never (the question suspected of it).

#[cfg(test)]
mod tests;

use breezone_module_sdk::{device, host, json, module, serde_json, Described, Driver, Error, Found, Result, State, Value};
use modbus::{battery_state, round, Kept};
use std::cell::{Cell, RefCell};

const PORT: u16 = 30000;
const ANSWER_MS: u32 = 7_000;
const PAUSE_MS: u32 = 2_000;
const METHOD_NOT_FOUND: i64 = -32601;
/// How long the battery keeps a power it is given, unless told again.
const FORCED_S: i64 = 4 * 3600;

/// Name shown, name of the API.
const MODES: [(&str, &str); 4] = [("Autoconsommation", "Auto"), ("IA", "AI"), ("Manuel", "Manual"), ("Puissance imposée", "Passive")];

#[derive(Debug, Clone, PartialEq)]
struct Battery {
    model: String,
    /// Without its Bluetooth address, its serial number is not known: none.
    id: Option<String>,
    firmware: Option<String>,
    /// The most it takes or gives, in watts.
    power: f64,
    /// Units of `total_pv_energy` and of the energies of the meter, in Wh.
    meter_wh: f64,
    meter: bool,
}

pub struct Marstek {
    host: String,
    port: u16,
    device_id: Option<String>,
    link: Cell<Option<u32>>,
    asked: Cell<u32>,
    /// A question was asked already: the next one waits.
    pause: Cell<bool>,
    battery: Kept<Battery>,
    forced: Cell<f64>,
    unknown: RefCell<Vec<&'static str>>,
}

/// Numbers come as numbers, or as texts.
fn number(v: &Value) -> Option<f64> {
    v.as_f64().or_else(|| v.as_str()?.trim().parse().ok())
}

/// `24:21:5E:DB:17:8F` or `24215edb178f`, as the latter.
fn mac(s: &str) -> Option<String> {
    let hex: String = s.trim().chars().filter(|c| !matches!(c, ':' | '-')).collect::<String>().to_ascii_lowercase();
    (hex.len() == 12 && hex.bytes().all(|b| b.is_ascii_hexdigit()) && hex.bytes().any(|b| b != b'0')).then_some(hex)
}

/// What a battery is, from its answer to `Marstek.GetDevice`.
fn battery(src: &str, v: &Value) -> Option<Battery> {
    let said = v["device"].as_str().map(str::trim).filter(|d| !d.is_empty())?;
    let name = said.to_ascii_lowercase().replace(['-', '_', ' '], "");
    let family = |starts: &[&str]| starts.iter().any(|s| name.starts_with(s));
    let (model, power, shares_channel) = match () {
        () if family(&["venusemini", "vnsem"]) => ("Venus E mini", 2500.0, false),
        () if family(&["venuse3", "vnse3"]) => ("Venus E 3.0", 2500.0, false),
        () if name == "venuse" || family(&["venuse2", "vnse2", "hmg"]) => ("Venus E", 2500.0, true),
        () if family(&["venusa", "vnsa"]) => ("Venus A", 1500.0, false),
        () if family(&["venusc"]) => ("Venus C", 2500.0, true),
        () if family(&["venusd", "vnsd"]) => ("Venus D", 2200.0, false),
        () => (said, 2500.0, false),
    };
    let version = number(&v["ver"]);
    // Four digits are those of the app: 1476 is 147.6.
    let control = version.map_or(0.0, |n| if (1000.0..2000.0).contains(&n) { n / 10.0 } else { n });
    Some(Battery {
        model: format!("Marstek {model}"),
        // Never `wifi_mac`: it is the access point's on some.
        id: v["ble_mac"].as_str().and_then(mac).or_else(|| mac(src.rsplit('-').next()?)),
        firmware: version.map(|n| n.to_string()),
        power,
        meter_wh: if control >= 150.0 { 0.1 } else { 1.0 },
        meter: !shares_channel || control >= 155.0,
    })
}

/// 65526 is -10: some send a negative power as 16 bits without a sign.
fn signed(w: f64) -> f64 {
    if (32_768.0..65_536.0).contains(&w) {
        w - 65_536.0
    } else {
        w
    }
}

impl Marstek {
    fn new(host_: String, port: u16, device_id: Option<String>) -> Marstek {
        Marstek {
            host: host_,
            port,
            device_id,
            link: Cell::new(None),
            asked: Cell::new(0),
            pause: Cell::new(false),
            battery: Kept::default(),
            forced: Cell::new(0.0),
            unknown: RefCell::default(),
        }
    }

    /// The answer to a question: (who answers, result), `None` when this battery does not know it.
    fn ask(&self, method: &str, params: &Value) -> Result<Option<(String, Value)>> {
        let link = match self.link.get() {
            Some(l) => l,
            None => {
                let l = host::udp(&format!("udp://{}:{}", self.host, self.port))?;
                self.link.set(Some(l));
                l
            }
        };
        if self.pause.replace(true) {
            host::wait(PAUSE_MS);
        }
        let id = self.asked.get() % 60_000 + 1;
        self.asked.set(id);
        host::send(link, json!({"id": id, "method": method, "params": params}).to_string().as_bytes())?;
        // Late answers to other questions may come first.
        for _ in 0..5 {
            let Ok(said) = host::receive(link, ANSWER_MS) else { break };
            let Ok(v) = serde_json::from_slice::<Value>(&said) else { continue };
            if number(&v["id"]) != Some(f64::from(id)) {
                continue;
            }
            if v["result"].is_object() {
                return Ok(Some((v["src"].as_str().unwrap_or_default().to_string(), v["result"].clone())));
            }
            if v["error"]["code"].as_i64() == Some(METHOD_NOT_FOUND) {
                return Ok(None);
            }
            return Err(Error::Invalid(format!("the battery refuses {method}: {}", v["error"]["message"].as_str().unwrap_or("no reason given"))));
        }
        Err(Error::Unreachable("the battery does not answer: turn on the local API (Open API) in the Marstek app".into()))
    }

    /// A question some firmwares do not know, asked once then.
    fn try_ask(&self, method: &'static str) -> Result<Value> {
        if self.unknown.borrow().contains(&method) {
            return Ok(Value::Null);
        }
        Ok(match self.ask(method, &json!({"id": 0}))? {
            Some((_, v)) => v,
            None => {
                self.unknown.borrow_mut().push(method);
                Value::Null
            }
        })
    }

    fn battery(&self) -> Result<Battery> {
        self.battery.get_or(|| {
            let found = self.ask("Marstek.GetDevice", &json!({"ble_mac": "0"}))?.and_then(|(src, v)| battery(&src, &v));
            let found = found.ok_or_else(|| Error::Invalid("not a Marstek battery".into()))?;
            match (&self.device_id, &found.id) {
                (Some(expected), Some(id)) if expected != id => Err(Error::Invalid("another battery answers at this address: scan the network again".into())),
                _ => Ok(found),
            }
        })
    }

    fn set_mode(&self, mode: &str, power: f64) -> Result<()> {
        let config = match mode {
            "Auto" => json!({"mode": mode, "auto_cfg": {"enable": 1}}),
            "AI" => json!({"mode": mode, "ai_cfg": {"enable": 1}}),
            "Passive" => json!({"mode": mode, "passive_cfg": {"power": power, "cd_time": FORCED_S}}),
            // Its hours are those of the app: writing the mode alone would need one of them.
            _ => return Err(Error::Unsupported("the manual mode is chosen in the Marstek app, with its hours".into())),
        };
        let done = self.ask("ES.SetMode", &json!({"id": 0, "config": config}))?;
        if done.is_none_or(|(_, v)| v["set_result"] == false) {
            return Err(Error::Invalid("the battery did not take this mode".into()));
        }
        Ok(())
    }
}

/// The meter (a clamp on the grid), when one is linked: `power` positive when the home takes.
fn meter_state(b: &Battery, v: &Value) -> Option<State> {
    let v = Some(v).filter(|v| number(&v["ct_state"]) == Some(1.0))?;
    let phases = ["a_power", "b_power", "c_power"].map(|k| number(&v[k]));
    let total = number(&v["total_power"]).or_else(|| phases.iter().flatten().copied().reduce(|a, b| a + b))?;
    let mut s = State::new();
    s.insert("power".into(), json!(round(total, 0)));
    if phases[1..].iter().flatten().any(|w| *w != 0.0) {
        for (k, w) in ["power_a", "power_b", "power_c"].iter().zip(phases) {
            s.insert((*k).into(), json!(w.unwrap_or(0.0)));
        }
    }
    // Zero: not counted by this firmware.
    if let Some(e) = number(&v["input_energy"]).filter(|e| *e > 0.0) {
        s.insert("energy_in".into(), json!(round(e * b.meter_wh / 1000.0, 3)));
        s.insert("energy_out".into(), json!(round(number(&v["output_energy"]).unwrap_or(0.0) * b.meter_wh / 1000.0, 3)));
    }
    Some(s)
}

fn battery_of(es: &Value) -> State {
    let at = |k: &str| number(&es[k]);
    let solar = at("pv_power").unwrap_or(0.0);
    let given = signed(at("ongrid_power").unwrap_or(0.0)) + signed(at("offgrid_power").unwrap_or(0.0));
    // Older firmwares do not tell what enters the battery: what is left.
    let power = at("bat_power").unwrap_or(solar - given);
    let soc = at("bat_soc").filter(|s| *s > 0.0 || at("bat_cap") != Some(0.0));
    let mut s = battery_state(Some(soc.unwrap_or(0.0)), power);
    s.insert("output_power".into(), json!(round(given.max(0.0), 0)));
    if solar > 0.0 {
        s.insert("solar_power".into(), json!(round(solar, 0)));
    }
    if let Some(wh) = at("bat_cap").filter(|c| *c > 0.0) {
        s.insert("capacity".into(), json!(round(wh / 1000.0, 2)));
    }
    s
}

impl Driver for Marstek {
    fn open(config: Value, _secret: Option<Value>) -> Result<Self> {
        let id = config["device_id"].as_str().and_then(mac);
        Ok(Marstek::new(modbus::host_of(&config)?, modbus::port_of(&config)?.unwrap_or(PORT), id))
    }

    fn describe(&self) -> Result<Described> {
        self.unknown.borrow_mut().clear();
        let b = self.battery()?;
        let mut devices = vec![
            device("battery", "energy.battery", &["energy.battery@1", "energy.power@1"], b.model.clone()),
            device("mode", "generic.select", &["generic.select@1"], "Mode de la batterie"),
            device("forced", "generic.number", &["generic.number@1"], "Puissance imposée"),
        ];
        let meter = if b.meter { meter_state(&b, &self.try_ask("EM.GetStatus")?) } else { None };
        if let Some(s) = meter {
            let traits: &[&str] = if s.contains_key("energy_in") { &["energy.power@1", "energy.meter@1"] } else { &["energy.power@1"] };
            devices.push(device("meter", "energy.meter", traits, "Compteur du réseau"));
        }
        Ok(Described { model: b.model, firmware: b.firmware, identity: b.id, devices })
    }

    fn read(&self) -> Result<Vec<(String, State)>> {
        let b = self.battery()?;
        let es = self.try_ask("ES.GetStatus")?;
        let mut out = vec![("battery".to_string(), battery_of(&es))];
        let mode = self.try_ask("ES.GetMode")?;
        let shown = match &mode["mode"] {
            Value::Number(n) => n.as_u64().and_then(|n| MODES.get(n as usize)),
            v => MODES.iter().find(|(_, api)| v.as_str().is_some_and(|m| m.eq_ignore_ascii_case(api))),
        };
        let mut s = State::new();
        s.insert("value".into(), json!(shown.map_or_else(|| mode["mode"].as_str().unwrap_or_default(), |(name, _)| name)));
        s.insert("options".into(), json!(MODES.map(|(name, _)| name)));
        out.push(("mode".into(), s));
        let mut s = State::new();
        for (k, v) in [("value", self.forced.get()), ("min", -b.power), ("max", b.power), ("step", 50.0)] {
            s.insert(k.into(), json!(v));
        }
        s.insert("unit".into(), json!("W"));
        out.push(("forced".into(), s));
        if b.meter {
            out.extend(meter_state(&b, &self.try_ask("EM.GetStatus")?).map(|s| ("meter".to_string(), s)));
        }
        Ok(out)
    }

    /// `forced`: positive to charge, negative to give, as the power of the battery is shown.
    fn act(&self, reference: &str, trait_name: &str, action: &str, params: &State) -> Result<()> {
        let value = params.get("value");
        match (reference, trait_name, action) {
            ("mode", "generic.select", "set") => {
                let (_, api) = MODES.iter().find(|(name, _)| value.and_then(Value::as_str) == Some(name)).ok_or_else(|| Error::Invalid("mode not known".into()))?;
                self.set_mode(api, -self.forced.get())
            }
            ("forced", "generic.number", "set") => {
                let max = self.battery()?.power;
                let w = value.and_then(Value::as_f64).filter(|w| w.abs() <= max).ok_or_else(|| Error::Invalid(format!("from -{max} to {max} W")))?;
                self.set_mode("Passive", round(-w, 0))?;
                self.forced.set(w);
                Ok(())
            }
            _ => Err(Error::Unsupported(format!("{reference}: {trait_name}.{action}"))),
        }
    }

    /// The answer to the hello of the search says it all; without it, the battery is asked.
    fn identify(host_: &str, announced: Option<&Value>) -> Option<Found> {
        let said = announced.and_then(|a| a["udp"]["reply"].as_str()).and_then(unhex).and_then(|b| serde_json::from_slice::<Value>(&b).ok());
        let found = match said {
            Some(v) => battery(v["src"].as_str().unwrap_or_default(), &v["result"])?,
            None => Marstek::new(host_.split(':').next()?.to_string(), PORT, None).battery().ok()?,
        };
        Some(Found { model: found.model, firmware: found.firmware, device_id: found.id, ..Found::default() })
    }

    fn close(&self) {
        if let Some(l) = self.link.take() {
            host::unsubscribe(l);
        }
    }
}

fn unhex(s: &str) -> Option<Vec<u8>> {
    (0..s.len()).step_by(2).map(|i| u8::from_str_radix(s.get(i..i + 2)?, 16).ok()).collect()
}

module!(Marstek);

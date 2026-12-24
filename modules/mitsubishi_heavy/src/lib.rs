//! Mitsubishi Heavy Industries air conditioners with a WF-RAC Wi-Fi module, on the local network,
//! as `pywfrac` (Home Assistant) speaks to them.
//!
//! A unit answers whoever reads it, but takes orders only from the clients it knows, and it has
//! four places for them: Breezone takes one at the first order and gives it back when the unit is
//! removed. The latest firmwares have no such places.

mod degrees;
pub mod state;
#[cfg(test)]
mod tests;

use breezone_module_sdk::{device, host, module, Described, Driver, Error, Found, Result, State, Value};
use serde_json::json;
use state::{Mode, Unit};
use std::cell::{Cell, RefCell};

use breezone_module_sdk::serde_json;

const PORT: u16 = 51443;
const ANSWER_MS: u32 = 10_000;
/// The module of the unit drops requests closer than this.
const BETWEEN_MS: u32 = 1000;

pub const FULL: &str = "Mitsubishi Heavy: the unit already knows four clients: remove one in the Smart M-Air app";
pub const BUSY: &str = "Mitsubishi Heavy: another application has just driven this unit: try again in a minute";
const NO_UNIT: &str = "Mitsubishi Heavy: no WF-RAC module answers at this address";

/// What a unit says it is.
#[derive(Clone)]
struct Who {
    id: String,
    mac: Option<String>,
}

struct Told {
    unit: Unit,
    firmware: Option<String>,
    /// Orders are given in the name of the unit itself.
    recent: bool,
}

pub struct MitsubishiHeavy {
    host: String,
    who: RefCell<Option<Who>>,
    secure: Cell<Option<bool>>,
    asked: Cell<bool>,
    /// The format of the orders the unit took, whatever its firmware says.
    proven: Cell<Option<bool>>,
}

/// A field that is a number, or its text.
fn number(v: &Value) -> Option<i64> {
    v.as_i64().or_else(|| v.as_str()?.trim().parse().ok())
}

/// Whether a unit knows its clients by its own MAC address: what the application of the
/// manufacturer decides from the model and the firmwares.
fn recent(model: u8, contents: &Value) -> bool {
    let firmware = |part: &str| number(&contents[part]["firmVer"]).unwrap_or(0);
    if model == 3 {
        firmware("wireless") >= 40
    } else {
        matches!(firmware("mcu"), 140..=199 | 220..=299)
    }
}

pub fn mode_of(mode: Mode) -> &'static str {
    match mode {
        Mode::Auto => "auto",
        Mode::Cool => "cooling",
        Mode::Heat => "heating",
        Mode::Fan => "fan",
        Mode::Dry => "dry",
    }
}

fn mode_from(name: &str) -> Option<Mode> {
    [Mode::Auto, Mode::Cool, Mode::Heat, Mode::Fan, Mode::Dry].into_iter().find(|m| mode_of(*m) == name)
}

/// The setpoint in half degrees, within what the mode takes.
fn halves(celsius: f64, mode: Mode) -> u8 {
    let low = if mode == Mode::Cool { 16.0 } else { 18.0 };
    (celsius.clamp(low, 30.0) * 2.0).round() as u8
}

impl MitsubishiHeavy {
    fn new(address: &str) -> Self {
        MitsubishiHeavy { host: address.to_string(), who: RefCell::default(), secure: Cell::default(), asked: Cell::default(), proven: Cell::default() }
    }

    fn send(&self, secure: bool, command: &str, body: &[u8]) -> Result<Value> {
        if self.asked.replace(true) {
            host::wait(BETWEEN_MS);
        }
        let headers = [("Content-Type", "application/json")];
        let scheme = if secure { "https" } else { "http" };
        let url = format!("{scheme}://{}:{PORT}/beaver/command/{command}", self.host);
        let answer = if secure {
            // The module signs its certificate itself.
            host::request_insecure("POST", &url, &headers, Some(body), ANSWER_MS)?
        } else {
            host::request("POST", &url, &headers, Some(body), ANSWER_MS)?
        };
        if answer.status >= 400 {
            return Err(Error::Invalid(format!("Mitsubishi Heavy: {command}: HTTP {}", answer.status)));
        }
        answer.json()
    }

    /// `as_unit`: in the name of the unit (its MAC address), as the recent firmwares want orders.
    fn post(&self, command: &str, as_unit: Option<&str>, who: Option<&Who>, contents: Option<Value>) -> Result<Value> {
        let client = who.map(client).unwrap_or_else(|| "breezone".into());
        let mut request = json!({
            "apiVer": if as_unit.is_some() { "2.0" } else { "1.0" },
            "command": command,
            "deviceId": client,
            "operatorId": as_unit.unwrap_or(&client),
            "timestamp": host::now(),
        });
        if as_unit.is_some() && command == "setAirconStat" {
            request["opemode"] = json!(0);
        }
        if let Some(c) = contents {
            request["contents"] = c;
        }
        let body = request.to_string().into_bytes();
        if let Some(secure) = self.secure.get() {
            let answer = self.send(secure, command, &body);
            if matches!(answer, Err(Error::Unreachable(_))) {
                // Another unit may take its address.
                self.secure.set(None);
                *self.who.borrow_mut() = None;
            }
            return answer;
        }
        // The first firmwares speak without TLS, the others only with.
        let (secure, answer) = match self.send(false, command, &body) {
            Ok(v) => (false, v),
            Err(first) => (true, self.send(true, command, &body).map_err(|e| if matches!(e, Error::Unreachable(_)) { first } else { e })?),
        };
        self.secure.set(Some(secure));
        Ok(answer)
    }

    fn who(&self) -> Result<Who> {
        if let Some(w) = self.who.borrow().clone() {
            return Ok(w);
        }
        let answer = self.post("getDeviceInfo", None, None, None)?;
        let text = |k: &str| answer["contents"][k].as_str().filter(|t| !t.is_empty()).map(str::to_string);
        let w = Who { id: text("airconId").ok_or_else(|| Error::Invalid(NO_UNIT.into()))?, mac: text("macAddress") };
        *self.who.borrow_mut() = Some(w.clone());
        Ok(w)
    }

    fn state(&self) -> Result<Told> {
        let who = self.who()?;
        let answer = self.post("getAirconStat", None, Some(&who), Some(json!({"airconId": who.id})))?;
        let contents = &answer["contents"];
        let Some(unit) = contents["airconStat"].as_str().and_then(state::read) else {
            // The Wi-Fi module is there, but heard nothing from the unit yet.
            return Err(Error::Unreachable(format!("Mitsubishi Heavy: the unit does not tell its state (result {})", answer["result"])));
        };
        let firmware = |part: &str| number(&contents[part]["firmVer"]).map(|v| v.to_string());
        Ok(Told { recent: recent(unit.model, contents), firmware: firmware("wireless").or_else(|| firmware("mcu")), unit })
    }

    fn register(&self, who: &Who, as_unit: Option<&str>) -> Result<Option<i64>> {
        let contents = json!({"accountId": as_unit.map(str::to_string).unwrap_or_else(|| client(who)), "airconId": who.id, "remote": 0, "timezone": "UTC"});
        Ok(number(&self.post("updateAccountInfo", as_unit, Some(who), Some(contents))?["result"]))
    }

    fn order(&self, recent: bool, unit: &Unit) -> Result<()> {
        let who = self.who()?;
        let stat = state::write(unit)?;
        let mac = who.mac.as_deref();
        let name = |recent: bool| if recent { mac } else { None };
        let set = |as_unit: Option<&str>| -> Result<Option<i64>> {
            Ok(number(&self.post("setAirconStat", as_unit, Some(&who), Some(json!({"airconId": who.id, "airconStat": stat})))?["result"]))
        };
        let mut recent = self.proven.get().unwrap_or(recent);
        let mut result = set(name(recent))?;
        if matches!(result, Some(2 | 10 | 20)) {
            let mut known = self.register(&who, name(recent))?;
            if matches!(known, Some(10 | 20)) && mac.is_some() {
                recent = !recent;
                known = self.register(&who, name(recent))?;
            }
            match known {
                Some(2) => return Err(Error::Invalid(FULL.into())),
                Some(1 | 11 | 12) => return Err(Error::Invalid(BUSY.into())),
                _ => result = set(name(recent))?,
            }
        }
        match result {
            None | Some(0) => {
                self.proven.set(Some(recent));
                Ok(())
            }
            Some(1 | 11 | 12) => Err(Error::Invalid(BUSY.into())),
            Some(code) => Err(Error::Invalid(format!("Mitsubishi Heavy: the unit refuses the order (result {code})"))),
        }
    }
}

/// The same for every Breezone of the home: they share one place in the unit.
fn client(who: &Who) -> String {
    format!("breezone-{}", who.id.to_lowercase())
}

impl Driver for MitsubishiHeavy {
    fn open(config: Value, _secret: Option<Value>) -> Result<Self> {
        let address = config["host"].as_str().map(str::trim).filter(|h| !h.is_empty());
        Ok(MitsubishiHeavy::new(address.ok_or_else(|| Error::Invalid("the address of the Mitsubishi Heavy unit is required".into()))?))
    }

    fn describe(&self) -> Result<Described> {
        let who = self.who()?;
        let told = self.state()?;
        let mut devices = vec![device("unit", "climate.zone", &["climate.zone@1"], "Climatiseur Mitsubishi Heavy")];
        if told.unit.outside.is_some() {
            devices.push(device("outside", "environment.sensor", &["environment.sensor@1"], "Climatiseur Mitsubishi Heavy · extérieur"));
        }
        Ok(Described { model: "Mitsubishi Heavy WF-RAC".into(), firmware: told.firmware, identity: Some(who.id.to_lowercase()), devices })
    }

    fn read(&self) -> Result<Vec<(String, State)>> {
        let u = self.state()?.unit;
        let mut st = State::new();
        st.insert("on".into(), json!(u.on));
        st.insert("mode".into(), json!(if u.on { mode_of(u.mode) } else { "stop" }));
        st.insert("setpoint".into(), json!(f64::from(u.setpoint) / 2.0));
        if let Some(t) = u.room {
            st.insert("room_temp".into(), json!(t));
        }
        if let Some(f) = u.fan {
            st.insert("speed".into(), json!(f * 25));
        }
        st.insert("demand".into(), json!(u.on && u.compressor));
        let mut all = vec![("unit".into(), st)];
        if let Some(t) = u.outside {
            all.push(("outside".into(), State::from_iter([("temperature".to_string(), json!(t))])));
        }
        Ok(all)
    }

    fn act(&self, reference: &str, trait_name: &str, action: &str, params: &State) -> Result<()> {
        if (reference, trait_name, action) != ("unit", "climate.zone", "set") {
            return Err(Error::Unsupported(format!("{reference}: {trait_name}.{action}")));
        }
        if params.is_empty() {
            return Err(Error::Invalid("nothing to change".into()));
        }
        // The whole state is sent: it starts from the latest.
        let told = self.state()?;
        let mut u = told.unit;
        match (params.get("on").and_then(Value::as_bool), params.get("mode").and_then(Value::as_str)) {
            (_, Some("stop")) | (Some(false), None) => u.on = false,
            (on, Some(m)) => {
                let mode = mode_from(m).ok_or_else(|| Error::Unsupported(format!("Mitsubishi Heavy: no mode {m}")))?;
                if mode != u.mode {
                    u.mode = mode;
                    u.setpoint = halves(f64::from(u.setpoint) / 2.0, mode);
                }
                u.on = on != Some(false);
            }
            (Some(true), None) => u.on = true,
            (None, None) => {}
        }
        if let Some(t) = params.get("setpoint").and_then(Value::as_f64) {
            u.setpoint = halves(t, u.mode);
        }
        if let Some(v) = params.get("speed").and_then(Value::as_f64) {
            // 0 is automatic, for Breezone as for the unit.
            u.fan = Some((v / 25.0).ceil().clamp(0.0, 4.0) as u8);
        }
        self.order(told.recent, &u)?;
        host::changed();
        Ok(())
    }

    fn diagnostic(&self) -> Result<Value> {
        let told = self.state()?;
        Ok(json!({"secure": self.secure.get(), "recent": told.recent, "firmware": told.firmware, "state": format!("{:?}", told.unit)}))
    }

    fn identify(address: &str, _announced: Option<&Value>) -> Option<Found> {
        let who = MitsubishiHeavy::new(address).who().ok()?;
        Some(Found { model: "Mitsubishi Heavy WF-RAC".into(), device_id: Some(who.id.to_lowercase()), ..Found::default() })
    }

    /// Gives back Breezone's place among the four of the unit.
    fn forget(config: Value, secret: Option<Value>) -> Result<()> {
        let unit = Self::open(config, secret)?;
        // The recent firmwares know no client but the unit itself: nothing of Breezone's there.
        if unit.state()?.recent {
            return Ok(());
        }
        let who = unit.who()?;
        unit.post("deleteAccountInfo", None, Some(&who), Some(json!({"accountId": client(&who), "airconId": who.id}))).map(|_| ())
    }
}

module!(MitsubishiHeavy);

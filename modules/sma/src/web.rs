//! The web page of an SMA inverter (« WebConnect »), in HTTPS with its own certificate, or HTTP on
//! the older ones.
//!
//!   POST /dyn/login.json {"right": "usr" | "istl", "pass"} → {"result": {"sid"}} (null: refused),
//!        {"err": 503}: too many sessions, which it keeps for some minutes
//!   POST /dyn/getValues.json?sid= {"destDev": [], "keys": […]}
//!        → {"result": {<device>: {<key>: {"1": [{"val"}, …]}}}}

use crate::Values;
use breezone_module_sdk::{host, json, Error, Result, Value};
use std::cell::{Cell, RefCell};

const TIMEOUT_MS: u32 = 8_000;
/// The session is kept in the store: a restart does not take another one.
const SESSION: &str = "session";

const POWER: &str = "6100_40263F00";
const TODAY: &str = "6400_00262200";
const TOTAL: &str = "6400_00260100";
const VOLTAGE: &str = "6100_00464800";
const FREQUENCY: &str = "6100_00465700";
const TEMPERATURE: &str = "6102_40633E00";
const STRINGS: &str = "6380_40251E00";
const GIVEN: &str = "6100_40463600";
const TAKEN: &str = "6100_40463700";
const GIVEN_TOTAL: &str = "6400_00462400";
const TAKEN_TOTAL: &str = "6400_00462500";
const SOC: &str = "6100_00295A00";
const CHARGE: &str = "6100_00496900";
const DISCHARGE: &str = "6100_00496A00";
const SERIAL: &str = "6800_00A21E00";
const NAME: &str = "6800_10821E00";
const VERSION: &str = "6800_00823400";
const KEYS: [&str; 17] = [POWER, TODAY, TOTAL, VOLTAGE, FREQUENCY, TEMPERATURE, STRINGS, GIVEN, TAKEN, GIVEN_TOTAL, TAKEN_TOTAL, SOC, CHARGE, DISCHARGE, SERIAL, NAME, VERSION];

pub struct Web {
    host: String,
    password: String,
    /// `https` or `http`, once known.
    scheme: Cell<Option<&'static str>>,
    sid: RefCell<Option<String>>,
    /// A refused password is not tried again: the inverter locks itself after some.
    refused: Cell<bool>,
}

fn post(base: &str, path: &str, body: &Value, timeout_ms: u32) -> Result<Value> {
    let a = host::request_insecure("POST", &format!("{base}{path}"), &[("Content-Type", "application/json")], Some(body.to_string().as_bytes()), timeout_ms)?;
    a.json().map_err(|_| Error::Invalid("this is not the web page of an SMA inverter".into()))
}

/// Whether this address has such a page: it says whether it wants a session.
pub fn is_there(h: &str) -> bool {
    ["https", "http"].iter().any(|s| {
        let said = post(&format!("{s}://{h}"), "/dyn/getValues.json", &json!({"destDev": [], "keys": [POWER]}), 2_000);
        said.is_ok_and(|v| v["err"].is_number() || v["result"].is_object())
    })
}

/// The values of a key, one for each input or battery.
fn all(v: &Value) -> Vec<&Value> {
    match v {
        Value::Array(list) => list.iter().map(|e| &e["val"]).collect(),
        Value::Object(o) if o.contains_key("val") => vec![&v["val"]],
        Value::Object(o) => o.values().next().map(all).unwrap_or_default(),
        _ => vec![],
    }
}

fn values(result: &Value) -> Values {
    // One device, itself: the others, behind it, come after.
    let me = result.as_object().and_then(|o| o.values().next()).unwrap_or(&Value::Null);
    let number = |k: &str| all(&me[k]).first().and_then(|v| v.as_f64());
    let text = |k: &str| all(&me[k]).first().and_then(|v| v.as_str().map(str::to_string).or_else(|| v.as_u64().map(|n| n.to_string()))).filter(|t| !t.trim().is_empty());
    Values {
        serial: text(SERIAL),
        name: text(NAME).map(|n| if n.starts_with("SMA") { n } else { format!("SMA {n}") }),
        firmware: text(VERSION),
        power: number(POWER),
        today: number(TODAY),
        total: number(TOTAL),
        voltage: number(VOLTAGE).map(|v| v / 100.0),
        frequency: number(FREQUENCY).map(|v| v / 100.0),
        temperature: number(TEMPERATURE).map(|v| v / 10.0),
        inputs: all(&me[STRINGS]).iter().filter(|v| v.is_number()).count(),
        taken: number(TAKEN),
        given: number(GIVEN),
        taken_total: number(TAKEN_TOTAL),
        given_total: number(GIVEN_TOTAL),
        soc: number(SOC),
        charge: number(CHARGE),
        discharge: number(DISCHARGE),
    }
}

impl Web {
    pub fn new(host_: &str, password: &str) -> Web {
        let sid = host::store_get(SESSION).and_then(|b| String::from_utf8(b).ok());
        Web { host: host_.into(), password: password.into(), scheme: Cell::new(None), sid: RefCell::new(sid), refused: Cell::new(false) }
    }

    fn post(&self, path: &str, body: &Value) -> Result<Value> {
        if let Some(s) = self.scheme.get() {
            return post(&format!("{s}://{}", self.host), path, body, TIMEOUT_MS);
        }
        let mut said = Error::Unreachable("no answer".into());
        for s in ["https", "http"] {
            match post(&format!("{s}://{}", self.host), path, body, TIMEOUT_MS) {
                Ok(v) => {
                    self.scheme.set(Some(s));
                    return Ok(v);
                }
                Err(e) => said = e,
            }
        }
        Err(said)
    }

    fn login(&self) -> Result<String> {
        let refused = || Error::Invalid("the SMA inverter refuses this password (the one of its user, 12 characters at most)".into());
        if self.refused.get() {
            return Err(refused());
        }
        for right in ["usr", "istl"] {
            let v = self.post("/dyn/login.json", &json!({"right": right, "pass": self.password}))?;
            if v["err"] == 503 {
                return Err(Error::Unreachable("the SMA inverter has too many sessions open: close its web page, or wait some minutes".into()));
            }
            if let Some(sid) = v["result"]["sid"].as_str() {
                host::store_set(SESSION, Some(sid.as_bytes()));
                self.sid.replace(Some(sid.to_string()));
                return Ok(sid.to_string());
            }
        }
        self.refused.set(true);
        Err(refused())
    }

    pub fn values(&self) -> Result<Values> {
        for _ in 0..2 {
            let kept = self.sid.borrow().clone();
            let sid = match kept {
                Some(s) => s,
                None => self.login()?,
            };
            let v = self.post(&format!("/dyn/getValues.json?sid={sid}"), &json!({"destDev": [], "keys": KEYS}))?;
            if v["result"].as_object().is_some_and(|o| !o.is_empty()) {
                return Ok(values(&v["result"]));
            }
            // The session has expired.
            self.sid.replace(None);
        }
        Err(Error::Unreachable("the SMA inverter does not keep the session".into()))
    }

    /// Its sessions are few: this one is given back.
    pub fn logout(&self) {
        if let Some(sid) = self.sid.take() {
            host::store_set(SESSION, None);
            let _ = self.post(&format!("/dyn/logout.json?sid={sid}"), &json!({}));
        }
    }
}

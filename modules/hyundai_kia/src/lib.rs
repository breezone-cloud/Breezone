//! Hyundai and Kia cars of Europe, through the account of Bluelink or Kia Connect.
//!
//!   GET  /api/v1/spa/vehicles                          → the cars
//!   GET  /api/v1/spa/vehicles/{id}/status/latest       → the last state a car sent, without waking it
//!   POST /api/v1/spa/vehicles/{id}/control/{charge, door, temperature}
//!   GET, POST the same under `ccs2/` for the recent cars, whose commands ask for the PIN
//!   POST /api/v1/spa/vehicles/{id}/charge/target       → the limits of the charge
//!
//! The cloud allows some 200 calls a day: the cars are read every 15 minutes, never woken up. A
//! car sends its state by itself when it is used, plugged in or commanded.

mod account;
mod brand;
mod status;

use account::Session;
use breezone_module_sdk::{host, json, module, Described, Driver, Error, Result, Service, State, Value};
use car::{Can, Car, Command, Told};
use std::cell::{Cell, RefCell};

const EVERY_S: i64 = 900;
const SOON_S: i64 = 90;
const PIN: &str = "this car asks for the PIN of the app: type it in, in the account";
const PIN_REFUSED: &str = "Hyundai / Kia refuses the PIN: check it in the account";

struct Unit {
    /// Its id for the cloud; the one of the devices is its VIN, which does not change.
    id: String,
    recent: bool,
    car: Car,
    /// The limit of the fast charges, sent with the other one.
    fast: f64,
}

pub struct HyundaiKia {
    session: RefCell<Option<Session>>,
    units: RefCell<Vec<Unit>>,
    control: RefCell<Option<(i64, String)>>,
    next: Cell<i64>,
    told: Told,
}

/// What the cloud says of a call that failed.
enum Failed {
    Ended,
    Forgotten,
    Other(Error),
}

fn failure(status: u16, v: &Value) -> Option<Failed> {
    let other = |e: Error| Some(Failed::Other(e));
    if v["retCode"] == "F" {
        let code = v["resCode"].as_str().unwrap_or_default();
        return match code {
            "7501" => Some(Failed::Ended),
            "4002" => Some(Failed::Forgotten),
            "4004" => other(Error::Invalid("the car is still busy with the command before".into())),
            "4005" => other(Error::Invalid("this car does not take this command".into())),
            "4081" | "9999" | "5031" => other(Error::Unreachable("the car does not answer: it may be out of the network".into())),
            "5091" => other(Error::Unreachable("Hyundai / Kia: too many calls today, trying again later".into())),
            c => other(Error::Unreachable(format!("Hyundai / Kia: error {c}"))),
        };
    }
    match status {
        200..=299 if !v.is_null() => None,
        401 => Some(Failed::Ended),
        s => other(Error::Unreachable(format!("Hyundai / Kia: HTTP {s}"))),
    }
}

/// The temperature kept for the next start of the climate control.
fn wanted(vin: &str) -> f64 {
    host::store_get(&format!("wanted:{vin}")).and_then(|v| String::from_utf8(v).ok()?.parse().ok()).unwrap_or(21.0)
}

impl HyundaiKia {
    fn new(session: Option<Session>) -> Self {
        HyundaiKia { session: RefCell::new(session), units: RefCell::default(), control: RefCell::default(), next: Cell::new(0), told: Told::default() }
    }

    fn session(&self) -> Result<Session> {
        let mut s = self.session.borrow_mut();
        if s.is_none() {
            *s = Some(Session::kept()?);
        }
        let s = s.as_mut().ok_or_else(|| Error::Unreachable("Hyundai / Kia".into()))?;
        if s.ended() {
            s.renew()?;
        }
        Ok(s.clone())
    }

    fn again(&self, with: impl Fn(&mut Session) -> Result<()>) -> Result<()> {
        self.control.borrow_mut().take();
        self.session.borrow_mut().as_mut().map_or(Ok(()), with)
    }

    /// One call to the cloud of the cars: tried again with another access, or another « phone ».
    fn call(&self, method: &str, path: &str, recent: bool, with_pin: bool, body: Option<&Value>) -> Result<Value> {
        for again in [false, true] {
            let s = self.session()?;
            let control = if with_pin { Some(self.control(&s)?) } else { None };
            let stamp = account::stamp(s.brand, host::now());
            let mut headers = vec![
                ("Authorization", control.as_deref().unwrap_or(&s.access)),
                ("ccsp-service-id", s.brand.service),
                ("ccsp-application-id", s.brand.app),
                ("Stamp", stamp.as_str()),
                ("ccsp-device-id", s.device.as_str()),
                ("Ccuccs2protocolsupport", if recent { "1" } else { "0" }),
                ("User-Agent", account::AGENT),
                ("Content-Type", "application/json"),
            ];
            headers.extend(control.as_deref().map(|c| ("AuthorizationCCSP", c)));
            // The older cars ask for the « phone » in the body.
            let text = body.map(|b| {
                let mut b = b.clone();
                if let Some(o) = b.as_object_mut().filter(|o| o.contains_key("deviceId")) {
                    o.insert("deviceId".into(), json!(s.device));
                }
                b.to_string()
            });
            let a = host::request(method, &format!("{}/api/{path}", s.brand.api), &headers, text.as_deref().map(str::as_bytes), account::TIMEOUT_MS)?;
            let v = a.json().unwrap_or(Value::Null);
            match failure(a.status, &v) {
                None => return Ok(v),
                Some(Failed::Ended) if !again => self.again(Session::renew)?,
                Some(Failed::Forgotten) if !again => self.again(Session::register)?,
                Some(Failed::Other(e)) => return Err(e),
                Some(_) => break,
            }
        }
        Err(Error::Unreachable("Hyundai / Kia: HTTP 401".into()))
    }

    /// What the PIN gives for some minutes: the right to command a recent car.
    fn control(&self, s: &Session) -> Result<String> {
        let now = host::now();
        if let Some((_, c)) = self.control.borrow().as_ref().filter(|(until, _)| *until > now) {
            return Ok(c.clone());
        }
        let account = host::account("hyundai_kia")?;
        let pin = account["pin"].as_str().map(str::trim).filter(|p| !p.is_empty()).ok_or_else(|| Error::Invalid(PIN.into()))?;
        let headers = [("Authorization", s.access.as_str()), ("User-Agent", account::AGENT), ("Content-Type", "application/json")];
        let body = json!({"deviceId": s.device, "pin": pin}).to_string();
        let a = host::request("PUT", &format!("{}/api/v1/user/pin?token=", s.brand.api), &headers, Some(body.as_bytes()), account::TIMEOUT_MS)?;
        let v = a.json().unwrap_or(Value::Null);
        let token = v["controlToken"].as_str().ok_or_else(|| {
            if a.status >= 500 {
                Error::Unreachable(format!("Hyundai / Kia: HTTP {}", a.status))
            } else {
                Error::Invalid(PIN_REFUSED.into())
            }
        })?;
        let token = format!("Bearer {token}");
        *self.control.borrow_mut() = Some((now + v["expiresTime"].as_i64().unwrap_or(600) - 30, token.clone()));
        Ok(token)
    }

    fn list(&self) -> Result<()> {
        let v = self.call("GET", "v1/spa/vehicles", false, false, None)?;
        let brand = self.session()?.brand.name;
        let units = v["resMsg"]["vehicles"].as_array().into_iter().flatten().filter_map(|c| {
            let id = c["vehicleId"].as_str()?.to_string();
            let vin = c["vin"].as_str().filter(|v| !v.is_empty()).unwrap_or(&id).to_string();
            let model = c["vehicleName"].as_str().unwrap_or_default();
            let flag = &c["ccuCCS2ProtocolSupport"];
            let recent = flag.as_i64().or_else(|| flag.as_str()?.parse().ok()).is_some_and(|f| f != 0);
            Some(Unit { id, recent, car: Car { id: vin, name: format!("{brand} {model}").trim().to_string(), ..Car::default() }, fast: 80.0 })
        });
        *self.units.borrow_mut() = units.collect();
        self.next.set(0);
        Ok(())
    }

    fn read_car(&self, u: &mut Unit) -> Result<()> {
        if u.recent {
            let v = self.call("GET", &format!("v1/spa/vehicles/{}/ccs2/carstatus/latest", u.id), true, false, None)?;
            let state = &v["resMsg"]["state"]["Vehicle"];
            status::recent(&mut u.car, state);
            u.fast = state.pointer("/Green/ChargingInformation/TargetSoC/Quick").and_then(Value::as_f64).unwrap_or(u.fast);
        } else {
            let v = self.call("GET", &format!("v1/spa/vehicles/{}/status/latest", u.id), false, false, None)?;
            let info = &v["resMsg"]["vehicleStatusInfo"];
            status::first(&mut u.car, info);
            let limits = info["vehicleStatus"]["evStatus"]["reservChargeInfos"]["targetSOClist"].as_array();
            u.fast = limits.and_then(|l| l.iter().find(|l| l["plugType"] == 0)?["targetSOClevel"].as_f64()).unwrap_or(u.fast);
        }
        let c = &mut u.car;
        let electric = c.soc.is_some() && c.charging.is_some();
        c.can = Can {
            lock: true,
            climate_on: true,
            climate_off: true,
            charge_on: electric,
            charge_off: electric,
            temperature: Some((16, 30)),
            limit: c.limit.map(|_| (50, 100, 10)),
            ..Can::default()
        };
        c.wanted = Some(wanted(&c.id));
        Ok(())
    }

    fn refresh(&self) -> Result<()> {
        if self.units.borrow().is_empty() {
            self.list()?;
        }
        let now = host::now();
        if now < self.next.get() {
            return Ok(());
        }
        let mut units = self.units.borrow_mut();
        let (mut failed, mut last) = (0, Ok(()));
        for u in units.iter_mut() {
            if let Err(e) = self.read_car(u) {
                failed += 1;
                last = Err(e);
            }
        }
        self.next.set(now + EVERY_S);
        if failed > 0 && failed == units.len() {
            return last;
        }
        Ok(())
    }

    fn cars(&self) -> Vec<Car> {
        let now = host::now();
        let mut cars: Vec<Car> = self.units.borrow().iter().map(|u| u.car.clone()).collect();
        cars.iter_mut().for_each(|c| self.told.over(c, now));
        cars
    }

    /// A command, in the way of the car.
    fn command(&self, u: &Unit, what: &str, first: Value, recent: &Value) -> Result<()> {
        if u.recent {
            return self.call("POST", &format!("v2/spa/vehicles/{}/ccs2/control/{what}", u.id), true, true, Some(recent)).map(|_| ());
        }
        let mut body = first;
        body["deviceId"] = json!("");
        self.call("POST", &format!("v1/spa/vehicles/{}/control/{what}", u.id), false, false, Some(&body)).map(|_| ())
    }

    fn climate(&self, u: &Unit, on: bool) -> Result<()> {
        const MINUTES: u32 = 10;
        if !on {
            let first = json!({"action": "stop", "hvacType": 0, "options": {"defrost": true, "heating1": 1}, "tempCode": "10H", "unit": "C"});
            return self.command(u, "temperature", first, &json!({"command": "stop"}));
        }
        let t = wanted(&u.car.id);
        let first = json!({"action": "start", "hvacType": 0, "options": {"defrost": false, "heating1": 0, "igniOnDuration": MINUTES}, "tempCode": status::code(t), "unit": "C"});
        let seats = json!({"drvSeatClimateState": null, "psgSeatClimateState": null, "rrSeatClimateState": null, "rlSeatClimateState": null});
        let recent = json!({
            "command": "start", "ignitionDuration": MINUTES, "strgWhlHeating": null, "hvacTempType": 1, "hvacTemp": t, "sideRearMirrorHeating": 0,
            "drvSeatLoc": "L", "seatClimateInfo": seats, "tempUnit": "C", "windshieldFrontDefogState": false,
        });
        self.command(u, "temperature", first, &recent)
    }
}

impl Driver for HyundaiKia {
    fn open(_config: Value, _secret: Option<Value>) -> Result<Self> {
        Ok(Self::new(None))
    }

    fn describe(&self) -> Result<Described> {
        self.list()?;
        self.refresh()?;
        let devices = self.cars().iter().flat_map(Car::devices).collect();
        Ok(Described { model: self.session()?.brand.name.into(), firmware: None, identity: None, devices })
    }

    fn read(&self) -> Result<Vec<(String, State)>> {
        self.refresh()?;
        Ok(self.cars().iter().flat_map(Car::states).collect())
    }

    fn act(&self, reference: &str, trait_name: &str, action: &str, params: &State) -> Result<()> {
        self.refresh()?;
        let cars = self.cars();
        let (car, part) = car::of(&cars, reference)?;
        let what = car.command(part, trait_name, action, params)?;
        let units = self.units.borrow();
        let u = units.iter().find(|u| u.car.id == car.id).ok_or_else(|| Error::Unsupported(format!("{reference}: unknown device")))?;
        let simple = |path: &str, word: &str| self.command(u, path, json!({"action": word}), &json!({"command": word}));
        match what {
            Command::Lock(on) => simple("door", if on { "close" } else { "open" })?,
            Command::Charge(on) => simple("charge", if on { "start" } else { "stop" })?,
            Command::Climate(on) => self.climate(u, on)?,
            Command::Temperature(t) => host::store_set(&format!("wanted:{}", car.id), Some(((t * 2.0).round() / 2.0).to_string().as_bytes())),
            Command::Limit(v) => {
                let body = json!({"targetSOClist": [{"plugType": 0, "targetSOClevel": u.fast}, {"plugType": 1, "targetSOClevel": (v / 10.0).round() * 10.0}]});
                self.call("POST", &format!("v1/spa/vehicles/{}/charge/target", u.id), u.recent, false, Some(&body))?;
            }
            Command::Horn | Command::Lights => return Err(Error::Unsupported(format!("{reference}: {trait_name}.{action}"))),
        }
        let now = host::now();
        self.told.add(&car.id, what, now);
        self.next.set(self.next.get().min(now + SOON_S));
        host::changed();
        Ok(())
    }

    fn diagnostic(&self) -> Result<Value> {
        self.refresh()?;
        Ok(json!({"cars": self.units.borrow().iter().map(|u| json!({"name": u.car.name, "recent": u.recent, "soc": u.car.soc, "limit": u.car.limit})).collect::<Vec<_>>()}))
    }
}

pub struct Account;

impl Service for Account {
    fn check() -> Result<()> {
        account::HYUNDAI_KIA.release()?;
        let session = account::sign_in(&host::account("hyundai_kia")?)?;
        let all = HyundaiKia::new(Some(session));
        all.list()?;
        let names: Vec<String> = all.units.borrow().iter().map(|u| u.car.name.clone()).collect();
        if names.is_empty() {
            return Err(Error::Invalid("Hyundai / Kia: no car is linked to this account".into()));
        }
        host::account_update(&json!({"shown": {"devices": names}}))
    }

    fn query(contract: &str, query: &str, _params: Value) -> Result<Value> {
        Err(Error::Unsupported(format!("{contract} {query}")))
    }
}

module!(driver: HyundaiKia, service: Account);

#[cfg(test)]
mod tests;

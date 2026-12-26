//! Charging stations that speak OCPP 1.6 (JSON), of any brand: the station connects to Breezone,
//! which is its « central system ». The messages are those of the specification of the Open Charge
//! Alliance; what the stations really do of them, as the `ocpp` integration of Home Assistant met it.

mod meter;
#[cfg(test)]
mod tests;

use breezone_module_sdk::{device, host, json, module, serde_json, Described, Driver, Error, Result, State, Value};
use meter::Readings;
use std::cell::{Cell, RefCell};
use std::collections::{BTreeMap, VecDeque};

/// The badge Breezone starts a charge with.
const BADGE: &str = "BREEZONE";
const KEPT: &str = "station";
/// A station that loses its Wi-Fi for a moment keeps its last state.
const AWAY_AT_MOST: i64 = 120;
/// How many transactions already over are remembered.
const ENDED: usize = 20;
const ANSWER_MS: u32 = 1_000;
/// What a station needs to answer, in turns of `ANSWER_MS`.
const TURNS: u32 = 15;
const ANSWER_SECS: i64 = 20;
const LIMITS: std::ops::RangeInclusive<i64> = 6..=32;
/// The identifier of the charging profile of Breezone: the next one replaces it.
const PROFILE: i64 = 8;
const MEASURES: [&str; 3] =
    ["Energy.Active.Import.Register,Power.Active.Import,Current.Import,Voltage", "Energy.Active.Import.Register,Power.Active.Import", "Energy.Active.Import.Register"];

#[derive(Default, Clone)]
struct Transaction {
    id: i64,
    started: i64,
    /// The meter then (Wh); unknown when it began before Breezone knew the station.
    from_wh: Option<f64>,
}

#[derive(Default)]
struct Connector {
    status: String,
    transaction: Option<Transaction>,
    readings: Readings,
    /// The energy and the duration of the last charge, once over.
    last: (f64, i64),
    goal: Option<f64>,
    limit: Option<i64>,
}

#[derive(Default)]
struct Station {
    /// The name it connects with.
    name: String,
    boot: Value,
    connectors: BTreeMap<i64, Connector>,
    /// The number of the last transaction given.
    transactions: i64,
    /// The last ones over or refused: what the station still says of them begins nothing.
    ended: VecDeque<i64>,
    here: bool,
    left: Option<i64>,
    /// It takes watts, not amperes.
    watts: bool,
    stack: i64,
}

pub struct Ocpp {
    name: Option<String>,
    password: Option<String>,
    badges: Vec<String>,
    link: Cell<Option<u32>>,
    station: RefCell<Station>,
    /// The requests to send, one at a time as OCPP wants it.
    queue: RefCell<VecDeque<(&'static str, Value)>>,
    /// The one it has not answered yet: its number, its action, since when.
    waiting: RefCell<Option<(String, &'static str, i64)>>,
    answered: RefCell<Option<(String, Result<Value>)>>,
    number: Cell<u32>,
    /// The connectors described with their energy.
    metered: RefCell<Vec<i64>>,
}

fn text(v: &Value) -> String {
    v.as_str().map(|s| s.trim().to_string()).unwrap_or_default()
}

fn integer(v: &Value) -> Option<i64> {
    v.as_i64().or_else(|| v.as_str()?.trim().parse().ok())
}

fn reference(connector: i64) -> String {
    if connector == 1 {
        "charger".into()
    } else {
        format!("charger-{connector}")
    }
}

fn iso(at: i64) -> String {
    chrono::DateTime::from_timestamp(at, 0).map(|t| t.format("%Y-%m-%dT%H:%M:%SZ").to_string()).unwrap_or_default()
}

/// The time the station gives, unless its clock is wrong.
fn time(v: &Value) -> i64 {
    let now = host::now();
    let given = v.as_str().and_then(|s| chrono::DateTime::parse_from_rfc3339(s).ok()).map(|t| t.timestamp());
    given.filter(|t| (now - 7 * 86_400..=now).contains(t)).unwrap_or(now)
}

fn round(v: f64, digits: i32) -> f64 {
    let f = 10f64.powi(digits);
    (v * f).round() / f
}

impl Station {
    fn end(&mut self, id: i64) {
        if !self.ended.contains(&id) {
            self.ended.push_back(id);
        }
        if self.ended.len() > ENDED {
            self.ended.pop_front();
        }
    }
}

impl Connector {
    fn energy(&self) -> f64 {
        let Some(t) = &self.transaction else { return self.last.0 };
        let Some(now) = self.readings.energy_wh else { return 0.0 };
        match t.from_wh {
            // Some stations count from zero at each charge.
            Some(from) if now < from => now / 1000.0,
            Some(from) => (now - from) / 1000.0,
            None => 0.0,
        }
    }

    fn secs(&self) -> i64 {
        self.transaction.as_ref().map_or(self.last.1, |t| (host::now() - t.started).max(0))
    }

    fn close(&mut self, stop_wh: Option<f64>, at: i64) {
        self.readings.energy_wh = stop_wh.or(self.readings.energy_wh);
        let energy = self.energy();
        if let Some(t) = self.transaction.take() {
            self.last = (energy, (at - t.started).max(0));
        }
        self.goal = None;
        self.readings.rest();
    }

    fn state(&self) -> State {
        let mut s = State::new();
        let vehicle = matches!(self.status.as_str(), "Preparing" | "Charging" | "SuspendedEV" | "SuspendedEVSE" | "Finishing") || self.transaction.is_some();
        let charging = self.status == "Charging";
        s.insert(
            "status".into(),
            json!(match self.status.as_str() {
                "Faulted" | "Unavailable" => "fault",
                _ if charging => "charging",
                _ if vehicle => "plugged",
                _ => "available",
            }),
        );
        s.insert("vehicle".into(), json!(vehicle));
        s.insert("paused".into(), json!(self.status == "SuspendedEVSE"));
        s.insert("locked".into(), json!(false));
        s.insert("session_energy".into(), json!(round(self.energy(), 2)));
        s.insert("session_secs".into(), json!(self.secs()));
        s.insert("limit_min".into(), json!(LIMITS.start()));
        s.insert("limit_max".into(), json!(LIMITS.end()));
        if let Some(l) = self.limit {
            s.insert("limit".into(), json!(l));
        }
        if let Some(g) = self.goal {
            s.insert("energy_goal".into(), json!(g));
        }
        let r = &self.readings;
        s.insert("power".into(), json!(if charging { round(r.power(), 0) } else { 0.0 }));
        if let Some(v) = r.voltage {
            s.insert("voltage".into(), json!(round(v, 0)));
        }
        if charging {
            if let Some(n) = r.phases() {
                s.insert("phases".into(), json!(n));
            }
            if let Some(a) = r.single_current() {
                s.insert("current".into(), json!(round(a, 1)));
            }
        }
        if let Some(e) = r.energy_wh {
            s.insert("energy_in".into(), json!(round(e / 1000.0, 3)));
        }
        s
    }
}

impl Ocpp {
    /// Awaits the station, from the first call on.
    fn link(&self) -> Result<u32> {
        if let Some(l) = self.link.get() {
            return Ok(l);
        }
        let kept = Some(self.station.borrow().name.clone()).filter(|n| !n.is_empty());
        let name = self.name.clone().or(kept).unwrap_or_else(|| "*".into());
        let link = host::accept("ocpp", &name, "ocpp1.6", self.password.as_deref())?;
        self.link.set(Some(link));
        Ok(link)
    }

    fn restore(&self) {
        let Some(v) = host::store_get(KEPT).and_then(|b| serde_json::from_slice::<Value>(&b).ok()) else { return };
        let mut s = self.station.borrow_mut();
        s.name = text(&v["name"]);
        s.boot = v["boot"].clone();
        s.transactions = v["transactions"].as_i64().unwrap_or(0);
        s.ended = v["ended"].as_array().into_iter().flatten().filter_map(Value::as_i64).collect();
        for c in v["connectors"].as_array().into_iter().flatten() {
            let t = &c["transaction"];
            let connector = Connector {
                status: text(&c["status"]),
                transaction: t["id"].as_i64().map(|id| Transaction { id, started: t["started"].as_i64().unwrap_or_else(host::now), from_wh: t["from_wh"].as_f64() }),
                readings: Readings::known(c["energy_wh"].as_f64()),
                last: (c["last_energy"].as_f64().unwrap_or(0.0), c["last_secs"].as_i64().unwrap_or(0)),
                goal: c["goal"].as_f64(),
                limit: c["limit"].as_i64(),
            };
            s.connectors.insert(c["id"].as_i64().unwrap_or(1), connector);
        }
    }

    fn keep(&self) {
        let s = self.station.borrow();
        let connectors: Vec<Value> = s
            .connectors
            .iter()
            .map(|(id, c)| {
                json!({
                    "id": id, "status": c.status, "energy_wh": c.readings.energy_wh, "goal": c.goal, "limit": c.limit,
                    "last_energy": c.last.0, "last_secs": c.last.1,
                    "transaction": c.transaction.as_ref().map(|t| json!({"id": t.id, "started": t.started, "from_wh": t.from_wh})),
                })
            })
            .collect();
        let v = json!({"name": s.name, "boot": s.boot, "transactions": s.transactions, "ended": s.ended, "connectors": connectors});
        host::store_set(KEPT, Some(v.to_string().as_bytes()));
    }

    fn say(&self, frame: &Value) -> Result<()> {
        host::send(self.link()?, frame.to_string().as_bytes())
    }

    /// Sends the next request, once the one before is answered (or lost).
    fn pump(&self) -> Result<()> {
        let mut waiting = self.waiting.borrow_mut();
        if waiting.as_ref().is_some_and(|w| host::now() - w.2 < ANSWER_SECS) || !self.station.borrow().here {
            return Ok(());
        }
        *waiting = None;
        let Some((action, payload)) = self.queue.borrow_mut().pop_front() else { return Ok(()) };
        self.number.set(self.number.get().wrapping_add(1));
        let id = format!("bz-{}-{}", host::now(), self.number.get());
        self.say(&json!([2, id, action, payload]))?;
        *waiting = Some((id, action, host::now()));
        Ok(())
    }

    fn later(&self, action: &'static str, payload: Value) {
        self.queue.borrow_mut().push_back((action, payload));
    }

    /// Asks the station and waits for its answer, handling what it says meanwhile.
    fn ask(&self, action: &'static str, payload: Value) -> Result<Value> {
        if !self.station.borrow().here {
            return Err(self.absent());
        }
        let link = self.link()?;
        self.queue.borrow_mut().push_front((action, payload));
        let mut mine: Option<String> = None;
        for _ in 0..TURNS {
            if mine.is_none() {
                self.pump()?;
                mine = self.waiting.borrow().as_ref().filter(|w| w.1 == action).map(|w| w.0.clone());
            }
            if let Ok(data) = host::receive(link, ANSWER_MS) {
                self.heard(&data)?;
            }
            let answer = self.answered.borrow_mut().take();
            if let Some((_, answer)) = answer.filter(|(id, _)| Some(id) == mine.as_ref()) {
                return answer;
            }
        }
        self.queue.borrow_mut().retain(|(a, _)| *a != action);
        Err(Error::Unreachable("OCPP: the station does not answer".into()))
    }

    fn order(&self, action: &'static str, payload: Value) -> Result<()> {
        let answer = self.ask(action, payload)?;
        match answer["status"].as_str() {
            Some("Accepted") => Ok(()),
            _ => Err(Error::Invalid("OCPP: the station refuses this command".into())),
        }
    }

    /// What Breezone wants of a station that has just connected.
    fn greet(&self) {
        self.queue.borrow_mut().clear();
        *self.waiting.borrow_mut() = None;
        if self.station.borrow().boot.is_null() {
            self.later("TriggerMessage", json!({"requestedMessage": "BootNotification"}));
        }
        self.later("GetConfiguration", json!({"key": ["ChargingScheduleAllowedChargingRateUnit", "ChargeProfileMaxStackLevel"]}));
        self.later("ChangeConfiguration", json!({"key": "MeterValueSampleInterval", "value": "30"}));
        self.later("ChangeConfiguration", json!({"key": "MeterValuesSampledData", "value": MEASURES[0]}));
        self.later("TriggerMessage", json!({"requestedMessage": "StatusNotification"}));
        self.later("TriggerMessage", json!({"requestedMessage": "MeterValues"}));
    }

    fn heard(&self, data: &[u8]) -> Result<()> {
        match data {
            [host::ARRIVED, name @ ..] => {
                {
                    let mut s = self.station.borrow_mut();
                    let name = String::from_utf8_lossy(name).into_owned();
                    if !name.is_empty() {
                        s.name = name;
                    }
                    (s.here, s.left) = (true, None);
                }
                self.keep();
                self.greet();
                host::changed();
            }
            [host::LEFT] => {
                let mut s = self.station.borrow_mut();
                (s.here, s.left) = (false, Some(host::now()));
            }
            _ => {
                let Ok(frame) = serde_json::from_slice::<Value>(data) else { return Ok(()) };
                let id = text(&frame[1]);
                match frame[0].as_i64() {
                    Some(2) => {
                        let answer = match self.called(frame[2].as_str().unwrap_or_default(), &frame[3]) {
                            Some(payload) => json!([3, id, payload]),
                            None => json!([4, id, "NotImplemented", "", {}]),
                        };
                        self.say(&answer)?;
                    }
                    Some(3) => self.done(id, Ok(frame[2].clone())),
                    Some(4) => self.done(id, Err(Error::Invalid("OCPP: the station refuses this command".into()))),
                    _ => {}
                }
            }
        }
        self.pump()
    }

    /// The answer to one of our requests.
    fn done(&self, id: String, answer: Result<Value>) {
        let action = {
            let mut waiting = self.waiting.borrow_mut();
            match waiting.take() {
                Some((w, action, _)) if w == id => action,
                other => {
                    *waiting = other;
                    return;
                }
            }
        };
        if let (Ok(a), "GetConfiguration") = (&answer, action) {
            let of = |key: &str| a["configurationKey"].as_array().into_iter().flatten().find(|k| k["key"] == key).map(|k| text(&k["value"]));
            let mut s = self.station.borrow_mut();
            // "Current", "Power" or both.
            s.watts = of("ChargingScheduleAllowedChargingRateUnit").is_some_and(|u| !u.is_empty() && !u.contains("Current") && !u.split(',').any(|u| u.trim() == "A"));
            s.stack = of("ChargeProfileMaxStackLevel").and_then(|l| l.parse().ok()).unwrap_or(1);
        }
        *self.answered.borrow_mut() = Some((id, answer));
    }

    /// A request of the station, and what to answer; `None` for one Breezone does not know.
    fn called(&self, action: &str, p: &Value) -> Option<Value> {
        let connector = integer(&p["connectorId"]).unwrap_or(0);
        let answer = match action {
            "BootNotification" => {
                let serial = [&p["chargePointSerialNumber"], &p["chargeBoxSerialNumber"]].map(text).into_iter().find(|s| !s.is_empty()).unwrap_or_default();
                self.station.borrow_mut().boot = json!({
                    "vendor": text(&p["chargePointVendor"]), "model": text(&p["chargePointModel"]), "firmware": text(&p["firmwareVersion"]),
                    "serial": serial,
                });
                json!({"currentTime": iso(host::now()), "interval": 300, "status": "Accepted"})
            }
            "Heartbeat" => return Some(json!({"currentTime": iso(host::now())})),
            "Authorize" => return Some(json!({"idTagInfo": {"status": self.allowed(&p["idTag"])}})),
            "StatusNotification" => {
                // The connector 0 is the station as a whole.
                if connector > 0 {
                    let mut s = self.station.borrow_mut();
                    let c = s.connectors.entry(connector).or_default();
                    c.status = text(&p["status"]);
                    if let Some(id) = c.transaction.as_ref().filter(|_| c.status == "Available").map(|t| t.id) {
                        // It ended while Breezone was away.
                        c.close(None, host::now());
                        s.end(id);
                    }
                }
                json!({})
            }
            "StartTransaction" => {
                let status = self.allowed(&p["idTag"]);
                let (started, from_wh) = (time(&p["timestamp"]), meter::number(&p["meterStart"]));
                let mut s = self.station.borrow_mut();
                let next = s.transactions + 1;
                let c = s.connectors.entry(connector.max(1)).or_default();
                // Told again when our answer got lost.
                let again = c.transaction.as_ref().filter(|t| t.started == started && t.from_wh == from_wh).map(|t| t.id);
                let id = again.unwrap_or(next);
                let mut over = None;
                if again.is_none() && status == "Accepted" {
                    over = c.transaction.replace(Transaction { id, started, from_wh }).map(|t| t.id);
                    c.readings.energy_wh = from_wh.or(c.readings.energy_wh);
                } else if again.is_none() {
                    over = Some(id);
                }
                if let Some(over) = over {
                    s.end(over);
                }
                s.transactions = s.transactions.max(id);
                json!({"transactionId": id, "idTagInfo": {"status": status}})
            }
            "StopTransaction" => {
                let id = integer(&p["transactionId"]);
                let mut s = self.station.borrow_mut();
                if let Some(c) = s.connectors.values_mut().find(|c| c.transaction.as_ref().map(|t| t.id) == id) {
                    c.close(meter::number(&p["meterStop"]), time(&p["timestamp"]));
                }
                if let Some(id) = id {
                    s.end(id);
                }
                json!({"idTagInfo": {"status": "Accepted"}})
            }
            "MeterValues" => {
                self.measured(connector, p);
                json!({})
            }
            "DataTransfer" => return Some(json!({"status": "UnknownVendorId"})),
            "DiagnosticsStatusNotification" | "FirmwareStatusNotification" => return Some(json!({})),
            _ => return None,
        };
        self.keep();
        host::changed();
        Some(answer)
    }

    fn measured(&self, connector: i64, p: &Value) {
        let mut s = self.station.borrow_mut();
        // The meter of the whole station, told on the connector 0: the one of its only connector.
        let connector = match connector {
            0 if s.connectors.len() > 1 => return,
            0 => s.connectors.keys().next().copied().unwrap_or(1),
            n => n,
        };
        let id = integer(&p["transactionId"]).filter(|id| *id > 0);
        s.transactions = s.transactions.max(id.unwrap_or(0));
        let ended = id.is_some_and(|id| s.ended.contains(&id));
        let c = s.connectors.entry(connector).or_default();
        for v in p["meterValue"].as_array().into_iter().flatten() {
            c.readings.take(v);
        }
        // A charge begun before Breezone knew the station.
        if let Some(id) = id.filter(|id| !ended && c.transaction.as_ref().map(|t| t.id) != Some(*id)) {
            c.transaction = Some(Transaction { id, started: host::now(), from_wh: c.readings.energy_wh });
        }
        let reached = c.goal.is_some_and(|g| c.energy() >= g);
        if let Some(t) = c.transaction.as_ref().filter(|_| reached) {
            let id = t.id;
            c.goal = None;
            self.later("RemoteStopTransaction", json!({"transactionId": id}));
        }
    }

    fn allowed(&self, badge: &Value) -> &'static str {
        let badge = text(badge);
        if self.badges.is_empty() || badge == BADGE || self.badges.iter().any(|b| b.eq_ignore_ascii_case(&badge)) {
            "Accepted"
        } else {
            host::log("info", &format!("badge refused: {badge}"));
            "Invalid"
        }
    }

    /// Where the station has to connect.
    fn absent(&self) -> Error {
        match host::lan_url("/link/ocpp") {
            Ok(url) => {
                let url = url.replacen("http", "ws", 1);
                Error::Unreachable(format!("OCPP: the station is not connected. In its app, give the address of the OCPP server: {url}"))
            }
            Err(e) => e,
        }
    }

    /// Sets the current, on the whole station, else for the charges of the connector.
    fn limit(&self, connector: i64, amps: i64) -> Result<()> {
        let (unit, rate, stack) = {
            let s = self.station.borrow();
            let readings = s.connectors.get(&connector).map(|c| &c.readings);
            let phases = readings.and_then(Readings::phases).unwrap_or(1) as f64;
            let watts = amps as f64 * phases * readings.and_then(|r| r.voltage).unwrap_or(230.0);
            if s.watts {
                ("W", watts.round(), s.stack)
            } else {
                ("A", amps as f64, s.stack)
            }
        };
        let mut refused = Ok(());
        for (on, purpose) in [(0, "ChargePointMaxProfile"), (connector, "TxDefaultProfile")] {
            // Some only take a level below the highest they tell.
            for level in [stack, stack - 1].into_iter().filter(|l| *l >= 0) {
                let profile = json!({
                    "connectorId": on,
                    "csChargingProfiles": {
                        "chargingProfileId": PROFILE + on, "stackLevel": level, "chargingProfileKind": "Relative", "chargingProfilePurpose": purpose,
                        "chargingSchedule": {"chargingRateUnit": unit, "chargingSchedulePeriod": [{"startPeriod": 0, "limit": rate}]},
                    },
                });
                refused = self.order("SetChargingProfile", profile);
                if !matches!(refused, Err(Error::Invalid(_))) {
                    break;
                }
            }
            if !matches!(refused, Err(Error::Invalid(_))) {
                break;
            }
        }
        refused?;
        if let Some(c) = self.station.borrow_mut().connectors.get_mut(&connector) {
            c.limit = Some(amps);
        }
        Ok(())
    }
}

impl Driver for Ocpp {
    fn open(config: Value, secret: Option<Value>) -> Result<Self> {
        let filled = |v: &Value| Some(text(v)).filter(|s| !s.is_empty());
        let name = filled(&config["id"]);
        if name.as_ref().is_some_and(|n| !n.chars().all(|c| c.is_ascii_alphanumeric() || matches!(c, '-' | '_' | '.' | ':'))) {
            return Err(Error::Invalid("OCPP: the identifier of the station has only letters, digits and - _ . :".into()));
        }
        let me = Ocpp {
            name,
            password: secret.as_ref().and_then(|s| filled(&s["password"])),
            badges: text(&config["badges"]).split([',', ';', ' ', '\n']).filter(|b| !b.is_empty()).map(str::to_string).collect(),
            link: Cell::default(),
            station: RefCell::default(),
            queue: RefCell::default(),
            waiting: RefCell::default(),
            answered: RefCell::default(),
            number: Cell::default(),
            metered: RefCell::default(),
        };
        me.restore();
        Ok(me)
    }

    fn describe(&self) -> Result<Described> {
        self.link()?;
        let s = self.station.borrow();
        let of = |k: &str| text(&s.boot[k]);
        let model = [of("vendor"), of("model")].into_iter().filter(|p| !p.is_empty()).collect::<Vec<_>>().join(" ");
        let model = if model.is_empty() { "OCPP".to_string() } else { model };
        let mut metered = vec![];
        let devices = s
            .connectors
            .iter()
            .map(|(id, c)| {
                let mut traits = vec!["ev.charger@1", "energy.power@1"];
                // Without its first value, the meter would seem to start from zero.
                if c.readings.energy_wh.is_some() {
                    traits.push("energy.meter@1");
                    metered.push(*id);
                }
                let name = if s.connectors.len() > 1 { format!("{model} {id}") } else { model.clone() };
                device(reference(*id), "ev.charger", &traits, name)
            })
            .collect();
        *self.metered.borrow_mut() = metered;
        let serial = [of("serial"), s.name.clone()].into_iter().find(|v| !v.is_empty());
        Ok(Described { model, firmware: Some(of("firmware")).filter(|f| !f.is_empty()), identity: serial.map(|v| format!("ocpp-{v}")), devices })
    }

    fn read(&self) -> Result<Vec<(String, State)>> {
        self.link()?;
        self.pump()?;
        let s = self.station.borrow();
        let away = !s.here && s.left.is_none_or(|t| host::now() - t > AWAY_AT_MOST);
        if away {
            return Err(self.absent());
        }
        let metered = self.metered.borrow();
        let mut out = vec![];
        for (id, c) in &s.connectors {
            let mut state = c.state();
            if state.contains_key("energy_in") && !metered.contains(id) {
                // Unknown to Breezone: it asks again what the station has, its meter now included.
                out.push((format!("{}-meter", reference(*id)), State::new()));
                state.remove("energy_in");
            }
            out.push((reference(*id), state));
        }
        Ok(out)
    }

    fn act(&self, reference: &str, trait_name: &str, action: &str, params: &State) -> Result<()> {
        let connector = match reference.strip_prefix("charger") {
            Some("") => 1,
            Some(n) => n.trim_start_matches('-').parse().unwrap_or(1),
            None => return Err(Error::Unsupported(reference.into())),
        };
        let limit = params.get("limit").and_then(Value::as_i64).map(|a| a.clamp(*LIMITS.start(), *LIMITS.end()));
        let running = self.station.borrow().connectors.get(&connector).and_then(|c| c.transaction.as_ref().map(|t| t.id));
        match (trait_name, action) {
            ("ev.charger", "set_limit") => self.limit(connector, limit.ok_or_else(|| Error::Invalid("`limit` is required".into()))?)?,
            ("ev.charger", "start") => {
                if let Some(l) = limit {
                    self.limit(connector, l)?;
                }
                if running.is_none() {
                    self.order("RemoteStartTransaction", json!({"connectorId": connector, "idTag": BADGE}))?;
                }
                if let Some(c) = self.station.borrow_mut().connectors.get_mut(&connector) {
                    c.goal = params.get("energy").and_then(Value::as_f64).filter(|e| *e > 0.0);
                }
            }
            ("ev.charger", "stop") => {
                if let Some(id) = running {
                    self.order("RemoteStopTransaction", json!({"transactionId": id}))?;
                }
            }
            _ => return Err(Error::Unsupported(format!("{reference}: {trait_name}.{action}"))),
        }
        self.keep();
        host::changed();
        Ok(())
    }

    fn on_message(&self, subscription: u32, data: &[u8]) -> Result<()> {
        if Some(subscription) == self.link.get() {
            self.heard(data)?;
        }
        Ok(())
    }

    fn diagnostic(&self) -> Result<Value> {
        let s = self.station.borrow();
        let connectors: Vec<Value> = s.connectors.iter().map(|(id, c)| json!({"id": id, "status": c.status, "transaction": c.transaction.is_some()})).collect();
        Ok(json!({"connected": s.here, "station": s.boot, "connectors": connectors, "watts": s.watts, "stack": s.stack}))
    }
}

module!(Ocpp);

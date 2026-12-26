//! Enki, the smart home of Leroy Merlin, through the servers of its application. Each kind of
//! reading has its own service, with its own key (those the application carries):
//!
//!   GET  {homes}                                  → the homes
//!   GET  {bff}/dashboard/homes/{home}             → the devices of a home
//!   GET  {referentiel}/devices/{model}            → what a model can do, and within which bounds
//!   GET  {service}/{node}/check-…                 → {lastReportedValue, endpoints}
//!   POST {service}/{node}/change-… {value}        → a command

mod node;
#[cfg(test)]
mod tests;

use breezone_module_sdk::{host, json, module, Described, Driver, Error, Result, Scene, Service, State, Value};
use cloud_account::{devices, encode, form, need, states, text, unsupported, Maker, Shown, REFUSED_S};
use node::{Call, Node, READS};
use std::cell::{Cell, RefCell};
use std::collections::HashMap;

const SIGN_IN: &str = "https://keycloak-prod.iot.leroymerlin.fr/realms/enki/protocol/openid-connect/token";
const API: &str = "https://enki.api.devportal.adeo.cloud";
const AGENT: &str = "Enki/2.26.3 (iPhone; iOS 18.0; Scale/3.00) Enki";
const ENKI: Maker = Maker { kind: "enki", name: "Enki" };
const LIST_S: i64 = 6 * 3600;
/// The readings of one pass: the others wait for the next.
const READINGS: usize = 40;
/// The end of what the application calls an exception to the program.
const EXCEPTION_S: i64 = 24 * 3600;

const HOMES: (&str, &str) = ("/api-enki-home-prod/v1/homes", "FULsxyI3x1f7MtLVOsP6V1DeAPmBQJCB");
const DASHBOARD: (&str, &str) = ("/api-enki-mobile-bff-prod/v1/dashboard/homes", "Bco7qBHRHOQiSVcEHdgS0rijpebMBwkB");
const MODELS: (&str, &str) = ("/api-enki-referentiel-agg-prod/v1/devices", "3uk9rlaIUgBsz1tEPV7GQMhhGfRwPFJY");
const EXCEPTIONS: (&str, &str) = ("/api-enki-command-override-prod/v1/override-commands", "1E4MjXFFSuKKULDytsNnGC3bKX4RV3Wc");
const SCENARIOS: (&str, &str) = ("/api-enki-scenario-prod/v1/scenarios", "PCnbndkIqlfXwXGhFkqSWWMn4HcWza9J");

fn login(account: &Value) -> Result<Value> {
    let ask = |fields: &[(&str, &str)]| {
        ENKI.send("POST", SIGN_IN, &[("Content-Type", "application/x-www-form-urlencoded"), ("Accept", "application/json"), ("User-Agent", AGENT)], Some(&form(fields)))
    };
    let kept = |a: &host::Answer| {
        let v = a.json().unwrap_or(Value::Null);
        let access = text(&v, "access_token").filter(|_| a.status == 200)?;
        Some(json!({"access_token": access, "expires_at": host::now() + v["expires_in"].as_i64().unwrap_or(300), "refresh_token": text(&v, "refresh_token")}))
    };
    if let Some(refresh) = text(account, "refresh_token") {
        if let Some(k) = kept(&ask(&[("grant_type", "refresh_token"), ("client_id", "enki-front"), ("refresh_token", &refresh)])?) {
            return Ok(k);
        }
    }
    ENKI.held(account)?;
    let (email, password) = (need(account, "email")?, need(account, "password")?);
    let a = ask(&[("grant_type", "password"), ("client_id", "enki-front"), ("username", &email), ("password", &password)])?;
    kept(&a).ok_or_else(|| if matches!(a.status, 400 | 401) { ENKI.hold(ENKI.refused(), REFUSED_S) } else { ENKI.unexpected() })
}

fn call(method: &str, (path, key): (&str, &str), home: Option<&str>, body: Option<&Value>) -> Result<(u16, Value)> {
    thread_local!(static CALLS: Cell<u128> = const { Cell::new(0) });
    let count = CALLS.with(|c| c.replace(c.get() + 1));
    let trace = format!("iOS_{:032X}", (host::now() as u128) << 64 | count);
    let body = body.map(Value::to_string);
    ENKI.call(login, |token| {
        let bearer = format!("Bearer {token}");
        let mut headers = vec![("Authorization", bearer.as_str()), ("Accept", "application/json"), ("User-Agent", AGENT), ("X-Correlation-Id", &trace), ("X-Gateway-APIKey", key)];
        headers.extend(home.map(|h| ("homeId", h)));
        headers.extend(body.as_ref().map(|_| ("Content-Type", "application/json")));
        ENKI.send(method, &format!("{API}{path}"), &headers, body.as_deref())
    })
}

fn homes() -> Result<Vec<String>> {
    let v = ENKI.good(call("GET", HOMES, None, None)?)?;
    Ok(v["items"].as_array().ok_or_else(|| ENKI.unexpected())?.iter().filter_map(|h| text(h, "id")).collect())
}

/// The devices of the account, before what each can do is known.
fn nodes() -> Result<Vec<Node>> {
    let mut out: Vec<Node> = vec![];
    for home in homes()? {
        let v = ENKI.good(call("GET", (&format!("{}/{}?hasGroups=true", DASHBOARD.0, encode(&home)), DASHBOARD.1), Some(&home), None)?)?;
        for item in v["sections"].as_array().into_iter().flatten().flat_map(|s| s["items"].as_array().into_iter().flatten()) {
            if let Some(n) = Node::new(&home, item).filter(|n| out.iter().all(|o| o.id != n.id)) {
                out.push(n);
            }
        }
    }
    Ok(out)
}

pub struct Enki {
    all: RefCell<Vec<Node>>,
    models: RefCell<HashMap<String, Value>>,
    listed_at: Cell<i64>,
}

impl Enki {
    fn list(&self) -> Result<()> {
        let mut fresh = nodes()?;
        let mut models = self.models.borrow_mut();
        for n in &mut fresh {
            if !models.contains_key(&n.model) {
                let (status, v) = call("GET", (&format!("{}/{}?version=2.26.0", MODELS.0, encode(&n.model)), MODELS.1), Some(&n.home), None)?;
                // A model it does not know can do nothing.
                let v = if status == 404 { Value::Null } else { ENKI.good((status, v))? };
                models.insert(n.model.clone(), v);
            }
            n.able(&models[&n.model]);
        }
        let mut all = self.all.borrow_mut();
        for n in &mut fresh {
            if let Some(o) = all.iter_mut().find(|o| o.id == n.id) {
                n.keep(o);
            }
        }
        *all = fresh;
        Ok(())
    }

    fn refresh(&self) -> Result<()> {
        let now = host::now();
        if self.all.borrow().is_empty() || now - self.listed_at.get() >= LIST_S {
            self.list()?;
            self.listed_at.set(now);
        }
        let mut all = self.all.borrow_mut();
        if all.iter().all(|n| n.reads.is_empty()) {
            return Err(ENKI.empty());
        }
        let mut due: Vec<(i64, usize, usize)> = all.iter().enumerate().flat_map(|(i, n)| n.reads.iter().filter(|r| now >= r.1).map(move |r| (r.1, i, r.0))).collect();
        due.sort_unstable();
        due.truncate(READINGS);
        let (mut good, mut bad) = (0, None);
        for (_, i, r) in due {
            let (what, service, every) = READS[r];
            let n = &mut all[i];
            let path = format!("{}/{}/{}", service.0, encode(&n.id), what.replace('_', "-"));
            // One service out of order must not hide the others.
            match call("GET", (&path, service.1), Some(&n.home), None) {
                Ok((status, v)) if status < 300 => {
                    n.take(what, v);
                    n.wait(r, now + every);
                    good += 1;
                }
                // Nothing said yet, or a service this device does not have.
                Ok((403 | 404, _)) => {
                    n.wait(r, now + 1800);
                    good += 1;
                }
                Ok((status, _)) => bad = Some(Error::Unreachable(format!("Enki: HTTP {status}"))),
                Err(e @ Error::Invalid(_)) => return Err(e),
                Err(e) => bad = Some(e),
            }
            if good == 0 && bad.is_some() {
                break;
            }
        }
        bad.filter(|_| good == 0).map_or(Ok(()), Err)
    }

    fn shown(&self) -> Vec<Shown> {
        self.all.borrow().iter().flat_map(Node::shown).collect()
    }

    fn send(home: &str, c: &Call) -> Result<()> {
        let refused = || Error::Invalid("Enki: the device refuses this command".into());
        if let Some(value) = &c.exception {
            let (y, m, d) = cloud_account::date((host::now() + EXCEPTION_S).div_euclid(86_400));
            let s = (host::now() + EXCEPTION_S).rem_euclid(86_400);
            let ends = format!("{y:04}-{m:02}-{d:02}T{:02}:{:02}:{:02}.000Z", s / 3600, s / 60 % 60, s % 60);
            let body = json!({"homeId": home, "nodeId": c.node, "type": "DEROGATION", "capabilityId": "change_thermostat_target_temperature", "value": value, "endTime": ends});
            match call("POST", EXCEPTIONS, Some(home), Some(&body))? {
                // A thermostat without a program takes the temperature itself.
                (404 | 405 | 501, _) => {}
                (400 | 422, _) => return Err(refused()),
                other => return ENKI.good(other).map(|_| ()),
            }
        }
        match call("POST", (&format!("{}/{}/{}", c.service.0, encode(&c.node), c.what), c.service.1), Some(home), c.body.as_ref())? {
            (400 | 404 | 409 | 422, _) => Err(refused()),
            other => ENKI.good(other).map(|_| ()),
        }
    }
}

impl Driver for Enki {
    fn open(_config: Value, _secret: Option<Value>) -> Result<Self> {
        Ok(Enki { all: RefCell::default(), models: RefCell::default(), listed_at: Cell::default() })
    }

    fn describe(&self) -> Result<Described> {
        self.refresh()?;
        let identity = self.all.borrow().first().map(|n| format!("enki-{}", n.home));
        Ok(Described { model: "Enki".into(), firmware: None, identity, devices: devices(&self.shown()) })
    }

    fn read(&self) -> Result<Vec<(String, State)>> {
        self.refresh()?;
        Ok(states(self.shown()))
    }

    fn act(&self, reference: &str, trait_name: &str, action: &str, params: &State) -> Result<()> {
        if self.all.borrow().is_empty() {
            self.refresh()?;
        }
        let mut all = self.all.borrow_mut();
        let (id, part) = reference.split_once('/').unwrap_or((reference, ""));
        let none = || unsupported(reference, trait_name, action);
        let n = all.iter_mut().find(|n| n.id == id).ok_or_else(none)?;
        let c = n.order(part, trait_name, action, params)?.ok_or_else(none)?;
        Self::send(&n.home, &c)?;
        n.expect(c, host::now());
        drop(all);
        host::changed();
        Ok(())
    }

    fn scenes(&self) -> Result<Vec<Scene>> {
        let mut out = vec![];
        for home in homes()? {
            let (status, v) = call("GET", (&format!("{}?homeId={}", SCENARIOS.0, encode(&home)), SCENARIOS.1), Some(&home), None)?;
            if status == 404 {
                continue;
            }
            for s in ENKI.good((status, v))?["items"].as_array().into_iter().flatten() {
                if let (Some(id), Some(name)) = (text(s, "id"), text(s, "label")) {
                    out.push(Scene { id: format!("{home}/{id}"), name, room: None, references: vec![] });
                }
            }
        }
        Ok(out)
    }

    fn activate_scene(&self, id: &str) -> Result<()> {
        let (home, id) = id.split_once('/').ok_or_else(|| Error::Invalid(format!("{id}: unknown scene")))?;
        ENKI.good(call("POST", (&format!("{}/{}/activate", SCENARIOS.0, encode(id)), SCENARIOS.1), Some(home), None)?).map(|_| ())
    }

    fn diagnostic(&self) -> Result<Value> {
        self.refresh()?;
        Ok(json!({"devices": self.all.borrow().iter().map(Node::diagnostic).collect::<Vec<_>>()}))
    }
}

pub struct Account;

impl Service for Account {
    fn check() -> Result<()> {
        ENKI.restart()?;
        ENKI.tell(&nodes()?.into_iter().map(|n| n.name).collect::<Vec<_>>())
    }

    fn query(contract: &str, query: &str, _params: Value) -> Result<Value> {
        Err(Error::Unsupported(format!("{contract} {query}")))
    }
}

module!(driver: Enki, service: Account);

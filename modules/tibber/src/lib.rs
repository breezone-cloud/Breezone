//! Tibber: the prices of the user's contract (`tariff.offers@1`), and the power of the home as its
//! Pulse or Watty reader measures it. Everything through their GraphQL API, with a personal token;
//! the live power comes on a WebSocket (`graphql-transport-ws`).

#[cfg(test)]
mod tests;

use base64::Engine;
use breezone_module_sdk::{device, host, json, module, serde_json, Described, Driver, Error, Result, Service, State, Value};
use std::cell::{Cell, RefCell};
use std::collections::HashMap;

const ACCOUNT: &str = "tibber";
const API: &str = "https://api.tibber.com/v1-beta/gql";
const LIVE: &str = "wss://websocket-api.tibber.com/v1-beta/gql/subscriptions";
/// Tibber wants the name of the program.
const AGENT: &str = "Breezone";
/// A reader measures every 10 s at most; after that long it is asked again.
const SILENT_S: i64 = 120;
const FIRST_S: i64 = 12;
/// Tibber limits how often its live service is opened.
const REOPEN_S: i64 = 60;

fn token() -> Result<String> {
    let a = host::account(ACCOUNT).map_err(|_| Error::Invalid("connectez votre compte Tibber".into()))?;
    let t = a["token"].as_str().map(str::trim).filter(|t| !t.is_empty() && t.chars().all(|c| c.is_ascii_graphic()));
    t.map(str::to_string).ok_or_else(|| Error::Invalid("connectez votre compte Tibber".into()))
}

fn ask(query: &str, variables: &Value) -> Result<Value> {
    let auth = format!("Bearer {}", token()?);
    let body = json!({"query": query, "variables": variables}).to_string();
    let a = host::request("POST", API, &[("Authorization", &auth), ("Content-Type", "application/json"), ("User-Agent", AGENT)], Some(body.as_bytes()), 20_000)?;
    let v = a.json().unwrap_or(Value::Null);
    let error = &v["errors"][0];
    if matches!(a.status, 401 | 403) || error["extensions"]["code"] == "UNAUTHENTICATED" {
        return Err(Error::Invalid("Tibber refuse ce jeton : créez-en un autre sur developer.tibber.com".into()));
    }
    if a.status != 200 || v["data"].is_null() {
        return Err(Error::Unreachable(format!("Tibber: {}", error["message"].as_str().map_or_else(|| format!("HTTP {}", a.status), str::to_string))));
    }
    Ok(v["data"].clone())
}

#[derive(Clone, Debug, PartialEq)]
struct Home {
    id: String,
    name: String,
    /// Its power is measured (Pulse, Watty).
    live: bool,
    contract: bool,
}

/// An id of Tibber: it is written in a request.
fn valid(id: &str) -> bool {
    !id.is_empty() && id.chars().all(|c| c.is_ascii_alphanumeric() || c == '-')
}

fn homes() -> Result<Vec<Home>> {
    let v = ask("{ viewer { homes { id appNickname address { address1 } features { realTimeConsumptionEnabled } currentSubscription { status } } } }", &json!({}))?;
    let read = |(i, h): (usize, &Value)| {
        let name = [&h["appNickname"], &h["address"]["address1"]].into_iter().filter_map(|n| n.as_str()).map(str::trim).find(|n| !n.is_empty());
        Some(Home {
            id: h["id"].as_str().filter(|i| valid(i))?.to_string(),
            name: name.map_or_else(|| format!("Tibber {}", i + 1), str::to_string),
            live: h["features"]["realTimeConsumptionEnabled"] == true,
            contract: h["currentSubscription"].is_object(),
        })
    };
    Ok(v["viewer"]["homes"].as_array().into_iter().flatten().enumerate().filter_map(read).collect())
}

pub struct Tibber {
    homes: RefCell<Vec<Home>>,
    socket: Cell<Option<u32>>,
    opened: Cell<i64>,
    /// By home: when, and its state.
    last: RefCell<HashMap<String, (i64, State)>>,
}

/// A live measure, as a power: what is given to the grid counts below zero.
fn measure(m: &Value) -> State {
    let n = |k: &str| m[k].as_f64();
    let mut s = State::new();
    s.insert("power".into(), json!(n("power").unwrap_or(0.0) - n("powerProduction").unwrap_or(0.0)));
    if let Some(v) = n("voltagePhase1").filter(|v| *v > 0.0) {
        s.insert("voltage".into(), json!(v));
    }
    s
}

impl Tibber {
    fn live(&self) -> Vec<Home> {
        self.homes.borrow().iter().filter(|h| h.live).cloned().collect()
    }

    fn close(&self) {
        if let Some(s) = self.socket.take() {
            host::unsubscribe(s);
        }
    }

    fn open_live(&self) -> Result<u32> {
        let token = token()?;
        self.opened.set(host::now());
        let s = host::subscribe_with(LIVE, &[("Sec-WebSocket-Protocol", "graphql-transport-ws"), ("User-Agent", AGENT)], false)?;
        self.socket.set(Some(s));
        host::send(s, json!({"type": "connection_init", "payload": {"token": token}}).to_string().as_bytes())?;
        Ok(s)
    }

    fn heard(&self, socket: u32, data: &[u8]) -> Result<()> {
        let v: Value = serde_json::from_slice(data).unwrap_or(Value::Null);
        match v["type"].as_str() {
            Some("connection_ack") => {
                for h in self.live() {
                    let query = format!("subscription {{ liveMeasurement(homeId: \"{}\") {{ timestamp power powerProduction voltagePhase1 }} }}", h.id);
                    host::send(socket, json!({"id": h.id, "type": "subscribe", "payload": {"query": query}}).to_string().as_bytes())?;
                }
            }
            Some("ping") => host::send(socket, br#"{"type":"pong"}"#)?,
            Some("next") => {
                let m = &v["payload"]["data"]["liveMeasurement"];
                if let Some(id) = v["id"].as_str().filter(|_| m.is_object()) {
                    self.last.borrow_mut().insert(id.to_string(), (host::now(), measure(m)));
                }
            }
            Some("error" | "complete") => self.close(),
            _ => {}
        }
        Ok(())
    }
}

impl Driver for Tibber {
    fn open(_config: Value, _secret: Option<Value>) -> Result<Self> {
        Ok(Tibber { homes: RefCell::default(), socket: Cell::new(None), opened: Cell::new(0), last: RefCell::default() })
    }

    fn describe(&self) -> Result<Described> {
        *self.homes.borrow_mut() = homes()?;
        let live = self.live();
        if live.is_empty() {
            return Err(Error::Invalid("aucun logement de ce compte n'a de Tibber Pulse : ses prix se choisissent dans les réglages de l'électricité".into()));
        }
        let devices = live.into_iter().map(|h| device(h.id, "energy.power", &["energy.power@1"], h.name)).collect();
        Ok(Described { model: "Tibber Pulse".into(), firmware: None, identity: None, devices })
    }

    fn read(&self) -> Result<Vec<(String, State)>> {
        if self.homes.borrow().is_empty() {
            *self.homes.borrow_mut() = homes()?;
        }
        let now = host::now();
        let fresh = |at: i64| now - at < SILENT_S;
        if !self.last.borrow().values().any(|(at, _)| fresh(*at)) && now - self.opened.get() >= REOPEN_S {
            self.close();
            let s = self.open_live()?;
            while self.last.borrow().values().all(|(at, _)| !fresh(*at)) && host::now() - now < FIRST_S {
                let Ok(data) = host::receive(s, FIRST_S as u32 * 1000) else { break };
                self.heard(s, &data)?;
            }
        }
        let out: Vec<(String, State)> = self.last.borrow().iter().filter(|(_, (at, _))| fresh(*at)).map(|(id, (_, s))| (id.clone(), s.clone())).collect();
        if out.is_empty() {
            return Err(Error::Unreachable("Tibber n'envoie aucune mesure : vérifiez que le Pulse est en ligne dans l'application Tibber".into()));
        }
        Ok(out)
    }

    fn act(&self, reference: &str, trait_name: &str, action: &str, _params: &State) -> Result<()> {
        Err(Error::Unsupported(format!("{reference}: {trait_name}.{action}")))
    }

    fn on_message(&self, subscription: u32, data: &[u8]) -> Result<()> {
        if self.socket.get() == Some(subscription) {
            self.heard(subscription, data)?;
        }
        Ok(())
    }

    fn close(&self) {
        Tibber::close(self);
    }
}

fn label(fr: &str, en: &str, es: &str) -> Value {
    json!({"fr": fr, "en": en, "es": es})
}

/// The homes with a contract, as kept with the account.
fn known_homes() -> Vec<(String, String)> {
    let a = host::account(ACCOUNT).unwrap_or(Value::Null);
    let read = |h: &Value| Some((h["id"].as_str().filter(|i| valid(i))?.to_string(), h["name"].as_str()?.to_string()));
    a["homes"].as_array().into_iter().flatten().filter_map(read).collect()
}

fn offers() -> Value {
    let known = known_homes();
    let mut params = vec![];
    if known.len() > 1 {
        let labels: breezone_module_sdk::Map<String, Value> = known.iter().map(|(id, name)| (id.clone(), label(name, name, name))).collect();
        params.push(json!({"name": "home", "type": "enum", "values": known.iter().map(|(id, _)| id).collect::<Vec<_>>(), "value_labels": labels, "label": label("Logement", "Home", "Vivienda")}));
    }
    json!([{"id": "contract", "name": label("Tibber (votre contrat)", "Tibber (your contract)", "Tibber (su contrato)"), "supplier": "Tibber", "countries": ["NO", "SE", "DE", "NL"], "dynamic": true, "params": params}])
}

fn prices(params: &Value) -> Result<Value> {
    let day = |k: &str| params[k].as_str().filter(|d| d.len() == 10 && d.chars().all(|c| c.is_ascii_digit() || c == '-')).map(str::to_string);
    let (from, until) = day("from").zip(day("until")).ok_or_else(|| Error::Invalid("`from`, `until`: YYYY-MM-DD expected".into()))?;
    let asked = params["params"]["home"].as_str().filter(|h| valid(h)).map(str::to_string);
    let first = || known_homes().into_iter().next().map(|(id, _)| id).or_else(|| homes().ok()?.into_iter().find(|h| h.contract).map(|h| h.id));
    let home = asked.or_else(first).ok_or_else(|| Error::Invalid("ce compte Tibber n'a pas de contrat en cours".into()))?;
    let query = "query ($home: ID!) { viewer { home(id: $home) { currentSubscription { priceInfo(resolution: QUARTER_HOURLY) { today { total startsAt currency } tomorrow { total startsAt currency } } } } } }";
    let v = ask(query, &json!({"home": home}))?;
    let info = &v["viewer"]["home"]["currentSubscription"]["priceInfo"];
    let mut all: Vec<Value> = ["today", "tomorrow"].iter().flat_map(|d| info[*d].as_array().cloned().unwrap_or_default()).collect();
    if all.first().and_then(|p| p["startsAt"].as_str()).is_none_or(|t| t[..10.min(t.len())] > *from.as_str()) {
        // The days before: by the hour, after a place in time.
        let after = base64::engine::general_purpose::STANDARD.encode(format!("{from}T00:00:00.000+00:00"));
        // The first hours of a day begin the evening before in UTC: a day more is taken.
        let query = "query ($home: ID!, $after: String) { viewer { home(id: $home) { currentSubscription { priceInfoRange(resolution: HOURLY, first: 744, after: $after) { edges { node { total startsAt currency } } } } } } }";
        if let Ok(v) = ask(query, &json!({"home": home, "after": after})) {
            let start = all.first().and_then(|p| p["startsAt"].as_str()).unwrap_or("9999").to_string();
            let before = v["viewer"]["home"]["currentSubscription"]["priceInfoRange"]["edges"].as_array().into_iter().flatten().map(|e| e["node"].clone()).collect::<Vec<_>>();
            all.splice(0..0, before.into_iter().filter(|p| p["startsAt"].as_str().is_some_and(|t| t < start.as_str())));
        }
    }
    if let (Some(wanted), Some(has)) = (params["currency"].as_str(), all.first().and_then(|p| p["currency"].as_str())) {
        if wanted != has {
            return Err(Error::Invalid(format!("les prix de ce contrat Tibber sont en {has}, pas en {wanted}")));
        }
    }
    let starts: Vec<(&str, f64)> = all.iter().filter_map(|p| Some((p["startsAt"].as_str()?, p["total"].as_f64()?))).collect();
    let mut out = vec![];
    for (i, (start, price)) in starts.iter().enumerate() {
        let day = &start[..10.min(start.len())];
        if day < from.as_str() || day > until.as_str() {
            continue;
        }
        // Until the next price; the last one lasts as long as the others.
        let end = match starts.get(i + 1) {
            Some((next, _)) => next.to_string(),
            None => midnight_after(start),
        };
        out.push(json!({"start": start, "end": end, "price": price}));
    }
    Ok(Value::Array(out))
}

/// The end of the day of `start`, in its own offset.
fn midnight_after(start: &str) -> String {
    let (day, rest) = start.split_at(10.min(start.len()));
    // No day has 24:00 in RFC 3339: its last second.
    let offset = rest.rfind(['+', '-', 'Z']).map_or("Z", |i| &rest[i..]);
    format!("{day}T23:59:59{offset}")
}

pub struct Account;

impl Service for Account {
    fn check() -> Result<()> {
        let homes = homes()?;
        let kept: Vec<Value> = homes.iter().filter(|h| h.contract).map(|h| json!({"id": h.id, "name": h.name})).collect();
        host::account_update(&json!({"homes": kept, "shown": {"devices": homes.iter().map(|h| &h.name).collect::<Vec<_>>()}}))
    }

    fn query(contract: &str, query: &str, params: Value) -> Result<Value> {
        match (contract, query) {
            ("tariff.offers@1", "offers") => Ok(offers()),
            ("tariff.offers@1", "prices") => prices(&params),
            _ => Err(Error::Unsupported(format!("{contract} {query}"))),
        }
    }
}

module!(driver: Tibber, service: Account);

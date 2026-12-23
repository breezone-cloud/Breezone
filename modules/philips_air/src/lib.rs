//! Philips air purifiers, humidifiers, fans and heaters (Air+ app), on the local network, as
//! `aioairctrl` and `philips-airpurifier-coap` (Home Assistant) speak to them: encrypted CoAP, no
//! account.

mod appliance;
mod coap;
mod crypt;
#[cfg(test)]
mod tests;

use appliance::{Appliance, Fields};
use breezone_module_sdk::{host, json, module, serde_json, Described, Driver, Error, Found, Result, State, Value};
use std::cell::{Cell, RefCell};

const PORT: u16 = 5683;
const STATUS: &str = "sys/dev/status";
const CONTROL: &str = "sys/dev/control";
const SYNC: &str = "sys/dev/sync";
const ANSWER_MS: u32 = 5000;
/// The newest state is kept: the appliance also tells it when it changes.
const QUIET_MS: u32 = 60;
const HEARD: usize = 40;
/// Between two orders of a model that wants them one by one.
const SLOW_MS: u32 = 1000;
/// UDP loses messages.
const TRIES: usize = 3;
/// The largest state is some kilobytes, in pieces of 1 KB at most.
const PIECES: u32 = 64;

/// The client's half of the first exchange, any 8 hexadecimal digits: the search sends these.
const HELLO_TOKEN: &[u8] = b"BZ";

const NO_ANSWER: &str = "Philips: no air appliance answers at this address";

struct Link {
    subscription: u32,
    /// The key of the last message sent.
    key: String,
    count: u16,
}

impl Drop for Link {
    fn drop(&mut self) {
        host::unsubscribe(self.subscription);
    }
}

pub struct PhilipsAir {
    host: String,
    link: RefCell<Option<Link>>,
    last: RefCell<Option<Appliance>>,
    count: Cell<u16>,
}

fn sync_key(m: &coap::Message) -> Option<String> {
    let key = std::str::from_utf8(&m.payload).ok()?.trim();
    (key.len() == 8 && key.bytes().all(|b| b.is_ascii_hexdigit())).then(|| key.to_uppercase())
}

fn reported(text: &[u8]) -> Option<Fields> {
    let shown = crypt::show(std::str::from_utf8(text).ok()?)?;
    let v: Value = serde_json::from_str(&shown).ok()?;
    v["state"]["reported"].as_object().cloned()
}

impl Link {
    fn next(&mut self) -> u16 {
        self.count = self.count.wrapping_add(1);
        self.count
    }

    /// The next message with this token.
    fn hear(&self, token: &[u8], wait_ms: u32) -> Result<coap::Message> {
        for _ in 0..HEARD {
            let Some(m) = coap::read(&host::receive(self.subscription, wait_ms)?) else { continue };
            if let Some(ack) = m.received() {
                host::send(self.subscription, &ack)?;
            }
            // An empty message only says the request came.
            if m.token == token && m.code != 0 {
                return Ok(m);
            }
        }
        Err(Error::Unreachable(NO_ANSWER.into()))
    }

    /// Asks, and puts the pieces of the answer together.
    fn ask(&mut self, code: u8, path: &str, observe: bool, payload: &[u8]) -> Result<(Vec<u8>, Vec<u8>)> {
        let id = self.next();
        // One token for the state: asked again, it replaces the former subscription to it.
        let token = if observe { b"ST".to_vec() } else { id.to_be_bytes().to_vec() };
        host::send(self.subscription, &coap::request(code, id, &token, path, observe, None, payload))?;
        let m = self.hear(&token, ANSWER_MS)?;
        Ok((self.whole(path, m)?, token))
    }

    fn whole(&mut self, path: &str, first: coap::Message) -> Result<Vec<u8>> {
        if first.code >> 5 != 2 {
            return Err(Error::Unreachable(format!("Philips: {path}: CoAP {}.{:02}", first.code >> 5, first.code & 0x1f)));
        }
        let mut all = first.payload;
        let mut block = first.block;
        while let Some((number, true, size)) = block.filter(|(n, ..)| *n < PIECES) {
            let id = self.next();
            let token = id.to_be_bytes();
            host::send(self.subscription, &coap::request(coap::GET, id, &token, path, false, Some((number + 1, size)), &[]))?;
            let m = self.hear(&token, ANSWER_MS)?;
            all.extend(m.payload);
            block = m.block;
        }
        Ok(all)
    }

    fn sync(&mut self) -> Result<()> {
        let id = self.next();
        let mine = format!("{:08X}", (host::now() as u32).wrapping_mul(2_654_435_761) ^ u32::from(id));
        let token = id.to_be_bytes();
        host::send(self.subscription, &coap::request(coap::POST, id, &token, SYNC, false, None, mine.as_bytes()))?;
        self.key = sync_key(&self.hear(&token, ANSWER_MS)?).ok_or_else(|| Error::Invalid(NO_ANSWER.into()))?;
        Ok(())
    }

    fn state(&mut self) -> Result<Fields> {
        let (text, token) = self.ask(coap::GET, STATUS, true, &[])?;
        let mut last = reported(&text);
        for _ in 0..HEARD {
            let Ok(m) = self.hear(&token, QUIET_MS) else { break };
            last = reported(&self.whole(STATUS, m)?).or(last);
        }
        last.ok_or_else(|| Error::Unreachable("Philips: the appliance does not tell its state".into()))
    }

    /// Whether the appliance took it.
    fn set(&mut self, fields: &Fields) -> Result<bool> {
        let mut desired = json!({"CommandType": "app", "DeviceId": "", "EnduserId": ""});
        for (k, v) in fields {
            desired[k] = v.clone();
        }
        let key = crypt::next(&self.key).ok_or_else(|| Error::Invalid(NO_ANSWER.into()))?;
        let text = crypt::hide(&key, &json!({"state": {"desired": desired}}).to_string()).ok_or_else(|| Error::Invalid("Philips: order not encrypted".into()))?;
        self.key = key;
        let (answer, _) = self.ask(coap::POST, CONTROL, false, text.as_bytes())?;
        Ok(serde_json::from_slice::<Value>(&answer).is_ok_and(|v| v["status"] == "success"))
    }
}

impl PhilipsAir {
    fn new(address: &str) -> Self {
        PhilipsAir { host: address.to_string(), link: RefCell::default(), last: RefCell::default(), count: Cell::new((host::now() & 0x7fff) as u16) }
    }

    fn connect(&self) -> Result<Link> {
        let subscription = host::udp(&format!("udp://{}:{PORT}", self.host))?;
        let mut link = Link { subscription, key: String::new(), count: self.count.get() };
        link.sync()?;
        Ok(link)
    }

    /// Does `what` on the link kept, opened again when nothing answers.
    fn with<T>(&self, what: impl Fn(&mut Link) -> Result<T>) -> Result<T> {
        let mut last = Error::Unreachable(NO_ANSWER.into());
        for _ in 0..TRIES {
            let kept = self.link.borrow_mut().take();
            let done = kept.map_or_else(|| self.connect(), Ok).and_then(|mut link| {
                let v = what(&mut link)?;
                self.count.set(link.count);
                *self.link.borrow_mut() = Some(link);
                Ok(v)
            });
            match done {
                Err(e @ Error::Unreachable(_)) => last = e,
                done => return done,
            }
        }
        Err(last)
    }

    fn state(&self) -> Result<Appliance> {
        let a = Appliance::new(self.with(Link::state)?);
        if !a.has_power() {
            return Err(Error::Unsupported(format!("Philips {}: this appliance is not known to this module", a.model())));
        }
        *self.last.borrow_mut() = Some(a.clone());
        Ok(a)
    }

    fn order(&self, fields: &Fields) -> Result<()> {
        self.with(|link| {
            for _ in 0..TRIES {
                if link.set(fields)? {
                    return Ok(());
                }
                // The appliance and Breezone no longer have the same key.
                link.sync()?;
            }
            Err(Error::Invalid("Philips: the appliance refuses the order".into()))
        })
    }
}

impl Driver for PhilipsAir {
    fn open(config: Value, _secret: Option<Value>) -> Result<Self> {
        let address = config["host"].as_str().map(str::trim).filter(|h| !h.is_empty());
        Ok(PhilipsAir::new(address.ok_or_else(|| Error::Invalid("the address of the Philips appliance is required".into()))?))
    }

    fn describe(&self) -> Result<Described> {
        let a = self.state()?;
        let identity = a.fields.get("DeviceId").and_then(Value::as_str).filter(|i| !i.is_empty()).map(str::to_lowercase);
        Ok(Described { model: format!("Philips {}", a.model()), firmware: a.firmware(), identity, devices: a.devices() })
    }

    fn read(&self) -> Result<Vec<(String, State)>> {
        Ok(self.state()?.read())
    }

    fn act(&self, reference: &str, trait_name: &str, action: &str, params: &State) -> Result<()> {
        let kept = self.last.borrow().clone();
        let a = match kept.filter(|a| !a.one_by_one()) {
            Some(a) => a,
            None => self.state()?,
        };
        let fields = a.change(reference, trait_name, action, params)?;
        if fields.is_empty() {
            return Err(Error::Invalid("nothing to change".into()));
        }
        if a.one_by_one() {
            // The AC1214 wants to be on first, and reaches its speeds only from its mode « A ».
            let (power, rest): (Fields, Fields) = fields.into_iter().partition(|(k, _)| k == "pwr");
            let mut steps = vec![];
            if !power.is_empty() || !a.on() {
                steps.push(if power.is_empty() { a.power(true) } else { power });
            }
            if !rest.is_empty() {
                let mode = |f: &Fields| f.get("mode").and_then(Value::as_str).map(str::to_string);
                if mode(&rest).is_some_and(|m| m != "A") && mode(&a.fields).is_some_and(|m| m != "M" && m != "A") {
                    steps.push(Fields::from_iter([("mode".to_string(), json!("A"))]));
                }
                steps.push(rest);
            }
            for (i, s) in steps.iter().enumerate() {
                if i > 0 {
                    host::wait(SLOW_MS);
                }
                self.order(s)?;
            }
        } else {
            self.order(&fields)?;
        }
        host::changed();
        Ok(())
    }

    fn diagnostic(&self) -> Result<Value> {
        let mut fields = self.state()?.fields;
        fields.retain(|k, _| !matches!(k.as_str(), "DeviceId" | "EnduserId"));
        Ok(Value::Object(fields))
    }

    /// An appliance that answered the search gave a key: it is then asked what it is.
    fn identify(address: &str, announced: Option<&Value>) -> Option<Found> {
        if let Some(a) = announced {
            let reply = hex::decode(a.get("udp")?.get("reply")?.as_str()?).ok()?;
            let m = coap::read(&reply).filter(|m| m.token == HELLO_TOKEN)?;
            sync_key(&m)?;
        }
        let a = PhilipsAir::new(address).state().ok()?;
        let id = a.fields.get("DeviceId").and_then(Value::as_str).map(str::to_lowercase);
        Some(Found { model: format!("Philips {}", a.model()), note: Some(format!("« {} »", a.name())), device_id: id, firmware: a.firmware(), ..Found::default() })
    }

    fn close(&self) {
        *self.link.borrow_mut() = None;
    }
}

module!(PhilipsAir);

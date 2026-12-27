//! The IKEA TRÅDFRI gateway (the white round one, before DIRIGERA), on the local network: lamps,
//! plugs and blinds. CoAP over DTLS, port 5684; every name is a number.
//!
//! The security code under the gateway only opens the account of an application: `POST 15011/9063`
//! gives a key of its own, kept here. Then `15001` lists the devices, `15004` the rooms.

mod coap;

use breezone_module_sdk::{device, host, json, module, Described, DeviceInfo, Driver, Error, Found, HardwareRoom, Result, State, Value};
use lights::{Lamp, Wanted};
use std::cell::{Cell, RefCell};

const PORT: u16 = 5684;
const TIMEOUT_MS: u32 = 2500;
/// A datagram may be lost: how many times a question is asked.
const TRIES: usize = 3;
/// How long the list of the devices is kept.
const LIST_S: i64 = 600;
const KEY: &str = "key";
/// How often another key is asked when the one kept opens nothing: the gateway may only be off.
const RENEW_S: i64 = 3600;

const DEVICES: &str = "15001";
const GROUPS: &str = "15004";
const ACCOUNT: &str = "15011/9063";
const GATEWAY: &str = "15011/15012";
const NAME: &str = "9001";
const ID: &str = "9003";
const REACHABLE: &str = "9019";
const LAMP: &str = "3311";
const PLUG: &str = "3312";
const BLIND: &str = "15015";
const ON: &str = "5850";
const LEVEL: &str = "5851";
const MIREDS: &str = "5711";
const HUE: &str = "5707";
const SATURATION: &str = "5708";
const FADE: &str = "5712";
const POSITION: &str = "5536";
const STOP: &str = "5523";
const MAX_LEVEL: f64 = 254.0;
const MAX_HUE: f64 = 65_535.0;
const MAX_SATURATION: f64 = 65_279.0;
/// The whites of its lamps: 454 to 250 mireds.
const WHITES: (i64, i64) = (2200, 4000);

pub struct Tradfri {
    host: String,
    code: String,
    line: Cell<Option<u32>>,
    next: Cell<u16>,
    ids: RefCell<Option<(i64, Vec<i64>)>>,
    /// When another key may be asked.
    renew_at: Cell<i64>,
}

fn json_of(body: Vec<u8>) -> Result<Value> {
    host::Answer { status: 200, headers: vec![], body }.json()
}

/// The devices Breezone shows of one of the gateway, and how they are. A remote gives none.
fn shown(d: &Value) -> Option<(DeviceInfo, State)> {
    let id = d[ID].as_i64()?;
    let name = d[NAME].as_str().map(str::trim).filter(|n| !n.is_empty()).map_or_else(|| format!("TRÅDFRI {id}"), str::to_string);
    let reachable = d[REACHABLE].as_i64() != Some(0);
    let mut s = State::new();
    if let Some(l) = d[LAMP].get(0) {
        let level = l[LEVEL].as_f64();
        let (hue, saturation) = (l[HUE].as_f64(), l[SATURATION].as_f64());
        let kelvin = l[MIREDS].as_i64().filter(|m| *m > 0).map(lights::mireds);
        let lamp = Lamp {
            on: l[ON].as_i64() == Some(1),
            brightness: level.map(|v| lights::percent(v, MAX_LEVEL)),
            whites: l[MIREDS].is_number().then_some(WHITES),
            kelvin,
            colors: hue.is_some(),
            color: hue.zip(saturation).filter(|(_, s)| *s > 0.0).map(|(h, s)| lights::rgb_from_hsv(h * 360.0 / MAX_HUE, (s / MAX_SATURATION).min(1.0), 1.0)),
            reachable: Some(reachable),
        };
        return Some((device(format!("lamp:{id}"), "light", &["light@1"], name), lamp.state()));
    }
    // The others have no field to say they are away: without a state, they are.
    if let Some(p) = d[PLUG].get(0) {
        if reachable {
            s.insert("on".into(), json!(p[ON].as_i64() == Some(1)));
        }
        return Some((device(format!("plug:{id}"), "switch.relay", &["switch.relay@1"], name), s));
    }
    if let Some(b) = d[BLIND].get(0) {
        if reachable {
            // 100 is closed there.
            s.insert("position".into(), json!(100 - (b[POSITION].as_f64().unwrap_or(0.0).round() as i64).clamp(0, 100)));
            s.insert("stoppable".into(), json!(true));
        }
        return Some((device(format!("blind:{id}"), "cover.position", &["cover.position@1"], name), s));
    }
    None
}

/// What to write, in order: a lamp takes one change at a time, and a colour only when it is on.
fn orders(w: &Wanted) -> Vec<Value> {
    if !w.on {
        return vec![json!({ ON: 0 })];
    }
    let faded = |mut v: Value| {
        if let Some(ms) = w.fade_ms {
            v[FADE] = json!(ms / 100);
        }
        v
    };
    let mut out = vec![match w.brightness {
        Some(b) => faded(json!({ LEVEL: lights::share(b, MAX_LEVEL) })),
        None => json!({ ON: 1 }),
    }];
    if let Some(k) = w.kelvin {
        out.push(faded(json!({ MIREDS: lights::mireds(k.clamp(WHITES.0, WHITES.1)).clamp(250, 454) })));
    }
    if let Some(c) = w.color {
        let (h, s, _) = lights::hsv_of(c);
        out.push(faded(json!({ HUE: (h * MAX_HUE / 360.0).round() as i64, SATURATION: (s * MAX_SATURATION).round() as i64 })));
    }
    out
}

impl Tradfri {
    fn open_line(&self, identity: &str, key: &str) -> Result<u32> {
        host::dtls(&format!("dtls://{}:{PORT}", self.host), identity, key.as_bytes())
    }

    fn close(&self) {
        if let Some(l) = self.line.take() {
            host::unsubscribe(l);
        }
    }

    /// The link, with the key of this source: asked once with the security code.
    fn line(&self) -> Result<u32> {
        if let Some(l) = self.line.get() {
            return Ok(l);
        }
        let kept = host::store_get(KEY).and_then(|b| String::from_utf8(b).ok());
        let kept = match kept.as_deref().and_then(|k| k.split_once(' ')) {
            Some((identity, key)) => (identity.to_string(), key.to_string()),
            None => self.register()?,
        };
        let l = self.open_line(&kept.0, &kept.1)?;
        self.line.set(Some(l));
        Ok(l)
    }

    fn register(&self) -> Result<(String, String)> {
        let wrong = |e: Error| match e {
            Error::Unreachable(m) => Error::Unreachable(format!("the gateway does not answer, or the security code is wrong ({m})")),
            e => e,
        };
        let line = self.open_line("Client_identity", &self.code).map_err(wrong)?;
        // Never the same twice: the gateway gives no second key to a name.
        let identity = format!("breezone{}", host::now());
        let answer = self.exchange(line, coap::POST, ACCOUNT, None, json!({ "9090": identity }).to_string().as_bytes());
        host::unsubscribe(line);
        let key = json_of(answer.map_err(wrong)?.payload)?["9091"].as_str().map(str::to_string);
        let key = key.ok_or_else(|| Error::Invalid("the gateway gave no key".into()))?;
        host::store_set(KEY, Some(format!("{identity} {key}").as_bytes()));
        Ok((identity, key))
    }

    /// A question and its answer.
    fn exchange(&self, line: u32, method: u8, path: &str, block: Option<(u32, u8)>, payload: &[u8]) -> Result<coap::Message> {
        let n = self.next.get().wrapping_add(1);
        self.next.set(n);
        let question = coap::request(method, path, block, payload, n, n);
        let mut lost = Error::Unreachable("the gateway does not answer".into());
        for _ in 0..TRIES {
            host::send(line, &question)?;
            // An empty acknowledgement may come first, or the late answer to another question.
            loop {
                let m = match host::receive(line, TIMEOUT_MS) {
                    Ok(data) => coap::parse(&data),
                    Err(e) => {
                        lost = e;
                        break;
                    }
                };
                let Some(m) = m else { continue };
                if let Some(ack) = coap::acknowledgement(&m) {
                    host::send(line, &ack)?;
                }
                if m.token != n.to_be_bytes() || m.code == 0 {
                    continue;
                }
                return match m.code {
                    0x40..=0x5f => Ok(m),
                    c => Err(Error::Invalid(format!("the gateway refused {path} ({}.{:02})", c >> 5, c & 0x1f))),
                };
            }
        }
        Err(lost)
    }

    fn call(&self, method: u8, path: &str, payload: &[u8]) -> Result<Vec<u8>> {
        let whole = |line: u32| {
            let mut m = self.exchange(line, method, path, None, payload)?;
            let mut body = std::mem::take(&mut m.payload);
            while let Some((n, true, size)) = m.block {
                m = self.exchange(line, coap::GET, path, Some((n + 1, size)), &[])?;
                body.append(&mut m.payload);
            }
            Ok(body)
        };
        let known = self.line.get().is_some();
        let had_key = host::store_get(KEY).is_some();
        let mut answer = self.line().and_then(whole);
        if known && matches!(answer, Err(Error::Unreachable(_))) {
            // The gateway forgets a link that said nothing for a while, or when it restarts.
            self.close();
            answer = self.line().and_then(whole);
        }
        if !matches!(answer, Err(Error::Unreachable(_))) {
            return answer;
        }
        self.close();
        // Reset or replaced, a gateway does not know the key any more: the code gives another one. The
        // old one stays until then.
        if had_key && host::now() >= self.renew_at.get() {
            self.renew_at.set(host::now() + RENEW_S);
            self.register()?;
            answer = self.line().and_then(whole).inspect_err(|_| self.close());
        }
        answer
    }

    fn get(&self, path: &str) -> Result<Value> {
        json_of(self.call(coap::GET, path, &[])?)
    }

    fn list(&self, path: &str) -> Result<Vec<i64>> {
        Ok(self.get(path)?.as_array().into_iter().flatten().filter_map(Value::as_i64).collect())
    }

    fn all(&self) -> Result<Vec<(DeviceInfo, State)>> {
        let now = host::now();
        let known = self.ids.borrow().as_ref().filter(|(at, _)| now - at < LIST_S).map(|(_, ids)| ids.clone());
        let ids = match known {
            Some(ids) => ids,
            None => self.list(DEVICES)?,
        };
        let mut out = vec![];
        // Only those that are shown are asked again.
        let mut useful = vec![];
        for id in ids {
            let d = match self.get(&format!("{DEVICES}/{id}")) {
                // Removed since it was listed.
                Err(Error::Invalid(_)) => continue,
                d => d?,
            };
            if let Some(found) = shown(&d) {
                useful.push(id);
                out.push(found);
            }
        }
        let mut ids = self.ids.borrow_mut();
        let at = ids.as_ref().map(|(at, _)| *at).filter(|at| now - at < LIST_S).unwrap_or(now);
        *ids = Some((at, useful));
        Ok(out)
    }

    fn put(&self, id: i64, kind: &str, value: &Value) -> Result<()> {
        self.call(coap::PUT, &format!("{DEVICES}/{id}"), json!({ kind: [value] }).to_string().as_bytes()).map(|_| ())
    }
}

impl Driver for Tradfri {
    fn open(config: Value, secret: Option<Value>) -> Result<Self> {
        let code = lights::secret_of(secret.as_ref(), "code").ok_or_else(|| Error::Invalid("the security code, under the gateway, is required".into()))?;
        Ok(Tradfri { host: lights::host_of(&config)?, code, line: Cell::default(), next: Cell::default(), ids: RefCell::default(), renew_at: Cell::default() })
    }

    fn describe(&self) -> Result<Described> {
        self.ids.take();
        let devices = self.all()?.into_iter().map(|(d, _)| d).collect();
        let g = self.get(GATEWAY).unwrap_or_default();
        Ok(Described { model: "IKEA TRÅDFRI".into(), firmware: g["9029"].as_str().map(str::to_string), identity: g["9081"].as_str().map(|i| format!("tradfri-{i}")), devices })
    }

    fn read(&self) -> Result<Vec<(String, State)>> {
        // A device that is away has no state: Breezone shows it so.
        Ok(self.all()?.into_iter().filter(|(_, s)| !s.is_empty()).map(|(d, s)| (d.reference, s)).collect())
    }

    fn act(&self, reference: &str, trait_name: &str, action: &str, params: &State) -> Result<()> {
        let (kind, id) = reference.split_once(':').and_then(|(k, id)| Some((k, id.parse::<i64>().ok()?))).unwrap_or_default();
        match (kind, trait_name, action) {
            ("lamp", "light", "set") => {
                for order in orders(&Wanted::of(params)?) {
                    self.put(id, LAMP, &order)?;
                }
            }
            ("plug", "switch.relay", "set") => {
                let on = params.get("on").and_then(Value::as_bool).ok_or_else(|| Error::Invalid("on is needed".into()))?;
                self.put(id, PLUG, &json!({ ON: u8::from(on) }))?;
            }
            ("blind", "cover.position", "stop") => self.put(id, BLIND, &json!({ STOP: 0 }))?,
            ("blind", "cover.position", "set") => {
                let open = params.get("position").and_then(Value::as_i64).ok_or_else(|| Error::Invalid("position is needed".into()))?;
                self.put(id, BLIND, &json!({ POSITION: (100 - open.clamp(0, 100)) as f64 }))?;
            }
            _ => return Err(Error::Unsupported(format!("{reference}: {trait_name}.{action}"))),
        }
        host::changed();
        Ok(())
    }

    fn rooms(&self) -> Result<Vec<HardwareRoom>> {
        let known: Vec<String> = self.all()?.into_iter().map(|(d, _)| d.reference).collect();
        let mut out = vec![];
        for id in self.list(GROUPS)? {
            let g = self.get(&format!("{GROUPS}/{id}"))?;
            let members: Vec<i64> = g["9018"]["15002"][ID].as_array().into_iter().flatten().filter_map(Value::as_i64).collect();
            let references: Vec<String> = known.iter().filter(|r| r.split_once(':').and_then(|(_, n)| n.parse().ok()).is_some_and(|n| members.contains(&n))).cloned().collect();
            // « SuperGroup »: every device of the house.
            if let Some(name) = g[NAME].as_str().filter(|n| *n != "SuperGroup" && !references.is_empty()) {
                out.push(HardwareRoom { name: name.to_string(), references });
            }
        }
        Ok(out)
    }

    fn identify(_host: &str, announced: Option<&Value>) -> Option<Found> {
        // `gw-b072bf257a41`: other devices speak CoAP.
        let name = announced?["name"].as_str()?.to_ascii_lowercase();
        let mac = name.strip_prefix("gw-")?.get(..12)?.to_string();
        mac.bytes().all(|b| b.is_ascii_hexdigit()).then(|| Found { model: "IKEA TRÅDFRI".into(), mac: Some(mac), ..Found::default() })
    }
}

module!(Tradfri);

#[cfg(test)]
mod tests;

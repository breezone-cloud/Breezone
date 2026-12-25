//! Onkyo, Pioneer (2016 and later) and Integra receivers, on the local network: eISCP over TCP
//! 60128, as `pyeiscp` (Home Assistant) speaks it. The receiver describes itself (`NRI`): model,
//! zones, inputs with the names given to them; an older one that does not gets the usual inputs.

#[cfg(test)]
mod tests;

use breezone_module_sdk::{device, host, json, module, Described, Driver, Error, Found, Result, State, Value};
use std::cell::{Cell, RefCell};
use std::collections::HashMap;

const PORT: u16 = 60128;
const ANSWER_MS: u32 = 1_500;

struct Zone {
    reference: &'static str,
    name: &'static str,
    power: &'static str,
    volume: &'static str,
    mute: &'static str,
    input: &'static str,
    /// Its bit in the zones of an input.
    bit: u32,
}

const ZONES: [Zone; 3] = [
    Zone { reference: "main", name: "", power: "PWR", volume: "MVL", mute: "AMT", input: "SLI", bit: 1 },
    Zone { reference: "zone2", name: "Zone 2", power: "ZPW", volume: "ZVL", mute: "ZMT", input: "SLZ", bit: 2 },
    Zone { reference: "zone3", name: "Zone 3", power: "PW3", volume: "VL3", mute: "MT3", input: "SL3", bit: 4 },
];

/// The inputs of a receiver that does not describe itself.
const INPUTS: [(&str, &str); 14] = [
    ("10", "BD/DVD"),
    ("01", "CBL/SAT"),
    ("00", "STB/DVR"),
    ("02", "GAME"),
    ("11", "STRM BOX"),
    ("05", "PC"),
    ("03", "AUX"),
    ("12", "TV"),
    ("23", "CD"),
    ("22", "PHONO"),
    ("24", "FM"),
    ("25", "AM"),
    ("2B", "NET"),
    ("2E", "BLUETOOTH"),
];

#[derive(Clone, Debug, PartialEq)]
struct Input {
    code: String,
    name: String,
    zones: u32,
}

#[derive(Clone, Debug)]
struct Unit {
    model: String,
    name: String,
    id: Option<String>,
    zones: Vec<&'static str>,
    inputs: Vec<Input>,
    steps: Option<f64>,
}

pub struct Onkyo {
    host: String,
    id: Option<String>,
    steps: Option<f64>,
    unit: RefCell<Option<Unit>>,
    socket: Cell<Option<u32>>,
    buffer: RefCell<Vec<u8>>,
    /// The last value of each command, to tell a change made on the receiver.
    known: RefCell<HashMap<String, String>>,
}

fn packet(line: &str) -> Vec<u8> {
    let data = format!("!1{line}\r");
    let mut out = b"ISCP".to_vec();
    out.extend(16u32.to_be_bytes());
    out.extend((data.len() as u32).to_be_bytes());
    out.extend([1, 0, 0, 0]);
    out.extend(data.as_bytes());
    out
}

/// The first whole message of `buffer` (command, value), taken out of it.
fn take(buffer: &mut Vec<u8>) -> Option<(String, String)> {
    loop {
        let start = buffer.windows(4).position(|w| w == b"ISCP")?;
        buffer.drain(..start);
        let size = |at: usize| buffer.get(at..at + 4).and_then(|b| b.try_into().ok()).map(|b| u32::from_be_bytes(b) as usize);
        let (head, data) = (size(4)?, size(8)?);
        if !(16..=64).contains(&head) || data > 512 * 1024 {
            buffer.drain(..4);
            continue;
        }
        if buffer.len() < head + data {
            return None;
        }
        let message: Vec<u8> = buffer.drain(..head + data).skip(head).collect();
        let line = String::from_utf8_lossy(&message);
        let line = line.trim_end_matches(|c: char| c.is_control());
        if let Some(said) = line.find('!').and_then(|at| line.get(at + 2..)).filter(|s| s.is_char_boundary(3) && s.len() >= 3) {
            return Some((said[..3].to_string(), said[3..].to_string()));
        }
    }
}

/// What the receiver says of itself.
fn described(xml: &str) -> Option<Unit> {
    let doc = roxmltree::Document::parse(xml.get(xml.find('<')?..)?).ok()?;
    let text = |tag: &str| doc.descendants().find(|n| n.has_tag_name(tag)).and_then(|n| n.text()).map(str::trim).filter(|t| !t.is_empty()).map(str::to_string);
    let model = text("model")?;
    let used = |n: &roxmltree::Node<'_, '_>| n.attribute("value") == Some("1");
    let zones: Vec<roxmltree::Node<'_, '_>> = doc.descendants().filter(|n| n.has_tag_name("zone") && used(n)).collect();
    let mut references: Vec<&'static str> =
        ZONES.iter().enumerate().filter(|(i, _)| zones.iter().any(|z| z.attribute("id") == Some(&(i + 1).to_string()))).map(|(_, z)| z.reference).collect();
    if references.is_empty() {
        references.push("main");
    }
    let mut inputs: Vec<Input> = vec![];
    for n in doc.descendants().filter(|n| n.has_tag_name("selector") && used(n)) {
        let code = n.attribute("id").unwrap_or_default().to_uppercase();
        // 80 is « as the main zone ».
        if code.len() != 2 || code == "80" {
            continue;
        }
        let given = n.attribute("name").map(str::trim).filter(|s| !s.is_empty()).unwrap_or(&code).to_string();
        let name = if inputs.iter().any(|i| i.name == given) { format!("{given} ({code})") } else { given };
        let zones = n.attribute("zone").and_then(|z| u32::from_str_radix(z, 16).ok()).unwrap_or(1);
        inputs.push(Input { code, name, zones });
    }
    let brand = text("brand").unwrap_or_default();
    Some(Unit {
        name: text("friendlyname").unwrap_or_else(|| model.clone()),
        model: format!("{brand} {model}").trim().to_string(),
        id: text("macaddress").or_else(|| text("deviceid")).map(|m| plain(&m)).filter(|m| !m.is_empty()),
        zones: references,
        inputs,
        steps: zones.first().and_then(|z| z.attribute("volmax")).and_then(|v| v.parse().ok()).filter(|v| *v >= 1.0),
    })
}

fn plain(id: &str) -> String {
    id.chars().filter(char::is_ascii_alphanumeric).collect::<String>().to_lowercase()
}

impl Onkyo {
    fn new(host_: &str) -> Onkyo {
        Onkyo { host: host_.to_string(), id: None, steps: None, unit: RefCell::default(), socket: Cell::new(None), buffer: RefCell::default(), known: RefCell::default() }
    }

    fn close(&self) {
        if let Some(s) = self.socket.take() {
            host::unsubscribe(s);
        }
        self.buffer.borrow_mut().clear();
    }

    fn send(&self, line: &str) -> Result<u32> {
        if let Some(s) = self.socket.get() {
            if host::send(s, &packet(line)).is_ok() {
                return Ok(s);
            }
            // The receiver closed it (standby, restart): once more on a new one.
            self.close();
        }
        let s = host::subscribe(&format!("tcp://{}:{PORT}", self.host))?;
        self.socket.set(Some(s));
        host::send(s, &packet(line)).inspect_err(|_| self.close())?;
        Ok(s)
    }

    /// Asks for `command` and waits for its answer; `None` when the receiver has nothing to say.
    fn ask(&self, command: &str) -> Result<Option<String>> {
        let s = self.send(&format!("{command}QSTN"))?;
        let until = host::now() + 4;
        loop {
            while let Some((c, value)) = take(&mut self.buffer.borrow_mut()) {
                self.known.borrow_mut().insert(c.clone(), value.clone());
                if c == command {
                    return Ok((value != "N/A").then_some(value));
                }
            }
            match host::receive(s, ANSWER_MS) {
                Ok(data) if host::now() <= until => self.buffer.borrow_mut().extend(data),
                _ => return Ok(None),
            }
        }
    }

    fn load(&self) -> Result<Unit> {
        // Any receiver answers this one: without it, it is something else.
        let power = self.ask("PWR")?;
        if power.is_none() {
            self.close();
            return Err(Error::Unreachable(format!("{}: no answer from the receiver", self.host)));
        }
        let mut u = match self.ask("NRI")?.and_then(|xml| described(&xml)) {
            Some(u) => u,
            None => {
                let mut zones = vec!["main"];
                for z in &ZONES[1..] {
                    if self.ask(z.power)?.is_some() {
                        zones.push(z.reference);
                    }
                }
                Unit { model: "Onkyo".into(), name: "Onkyo".into(), id: None, zones, inputs: vec![], steps: None }
            }
        };
        if u.inputs.is_empty() {
            u.inputs = INPUTS.iter().map(|(code, name)| Input { code: code.to_string(), name: name.to_string(), zones: 7 }).collect();
        }
        if let (Some(expected), Some(found)) = (&self.id, &u.id) {
            if expected != found {
                self.close();
                return Err(Error::Unreachable(format!("{} is now another receiver ({found}): give its new address", self.host)));
            }
        }
        u.id = u.id.or_else(|| self.id.clone());
        *self.unit.borrow_mut() = Some(u.clone());
        Ok(u)
    }

    fn unit(&self) -> Result<Unit> {
        let known = self.unit.borrow().clone();
        known.map_or_else(|| self.load(), Ok)
    }

    fn steps(&self, u: &Unit) -> f64 {
        self.steps.or(u.steps).unwrap_or(80.0)
    }
}

impl Driver for Onkyo {
    fn open(config: Value, _secret: Option<Value>) -> Result<Self> {
        let host_ = config["host"].as_str().map(str::trim).unwrap_or_default();
        if host_.is_empty() || !host_.chars().all(|c| c.is_ascii_alphanumeric() || matches!(c, '.' | '-')) {
            return Err(Error::Invalid("invalid receiver address".into()));
        }
        let mut o = Onkyo::new(host_);
        o.id = config["device_id"].as_str().map(plain).filter(|s| !s.is_empty());
        o.steps = config["steps"].as_str().and_then(|s| s.parse().ok()).filter(|s| *s >= 1.0);
        Ok(o)
    }

    fn describe(&self) -> Result<Described> {
        let u = self.load()?;
        let devices = ZONES
            .iter()
            .filter(|z| u.zones.contains(&z.reference))
            .map(|z| device(z.reference, "media.tv", &["media.tv@1"], if z.name.is_empty() { u.name.clone() } else { format!("{} · {}", u.name, z.name) }))
            .collect();
        Ok(Described { model: u.model, firmware: None, identity: u.id.map(|i| format!("onkyo-{i}")), devices })
    }

    fn read(&self) -> Result<Vec<(String, State)>> {
        let u = self.unit()?;
        let mut out = vec![];
        for z in ZONES.iter().filter(|z| u.zones.contains(&z.reference)) {
            let Some(power) = self.ask(z.power)? else {
                self.close();
                return Err(Error::Unreachable(format!("{}: no answer from the receiver", self.host)));
            };
            let mut s = State::new();
            let on = power == "01";
            s.insert("on".into(), json!(on));
            s.insert("model".into(), json!(u.model));
            let inputs: Vec<&Input> = u.inputs.iter().filter(|i| i.zones & z.bit != 0).collect();
            s.insert("inputs".into(), json!(inputs.iter().map(|i| &i.name).collect::<Vec<_>>()));
            if on {
                if let Some(v) = self.ask(z.volume)?.and_then(|v| i64::from_str_radix(&v, 16).ok()) {
                    s.insert("volume".into(), json!(((v as f64 / self.steps(&u) * 100.0).round() as i64).clamp(0, 100)));
                }
                if let Some(m) = self.ask(z.mute)? {
                    s.insert("muted".into(), json!(m == "01"));
                }
                if let Some(code) = self.ask(z.input)? {
                    let name = inputs.iter().find(|i| i.code == code).map(|i| i.name.clone());
                    // What plays on the network player, while it is the input.
                    if z.reference == "main" && matches!(code.as_str(), "27" | "28" | "29" | "2A" | "2B" | "2C" | "2D" | "2E") {
                        if let Some(playing) = self.ask("NST")?.and_then(|n| n.chars().next()) {
                            s.insert("playing".into(), json!(matches!(playing, 'P' | 'F' | 'R')));
                        }
                        let told: HashMap<&str, String> =
                            ["NAT", "NTI"].into_iter().filter_map(|c| Some((c, self.ask(c).ok()??.trim().to_string()))).filter(|(_, v)| !v.is_empty()).collect();
                        let title: Vec<&str> = ["NAT", "NTI"].iter().filter_map(|c| told.get(c)).map(String::as_str).collect();
                        if !title.is_empty() {
                            s.insert("title".into(), json!(title.join(" · ")));
                        }
                    }
                    s.insert("input".into(), json!(name.unwrap_or(code)));
                }
            }
            out.push((z.reference.to_string(), s));
        }
        Ok(out)
    }

    fn act(&self, reference: &str, trait_name: &str, action: &str, params: &State) -> Result<()> {
        let u = self.unit()?;
        let z = ZONES.iter().find(|z| z.reference == reference && u.zones.contains(&z.reference) && trait_name == "media.tv");
        let z = z.ok_or_else(|| Error::Unsupported(format!("{reference}: {trait_name}.{action}")))?;
        let mut commands: Vec<String> = vec![];
        match action {
            "set" => {
                let flag = |name: &str| params.get(name).and_then(Value::as_bool).map(u8::from);
                if let Some(on) = flag("on") {
                    commands.push(format!("{}{on:02}", z.power));
                }
                if let Some(v) = params.get("volume").and_then(Value::as_f64) {
                    commands.push(format!("{}{:02X}", z.volume, (v.clamp(0.0, 100.0) / 100.0 * self.steps(&u)).round() as i64));
                }
                if let Some(m) = flag("muted") {
                    commands.push(format!("{}{m:02}", z.mute));
                }
            }
            "select_input" => {
                let wanted = params.get("input").and_then(Value::as_str).unwrap_or_default();
                let input = u.inputs.iter().find(|i| i.zones & z.bit != 0 && i.name == wanted).ok_or_else(|| Error::Invalid(format!("{wanted}: no such input")))?;
                commands.push(format!("{}{}", z.input, input.code));
            }
            "key" => commands.push(match params.get("key").and_then(Value::as_str).unwrap_or_default() {
                "volume_up" => format!("{}UP", z.volume),
                "volume_down" => format!("{}DOWN", z.volume),
                "mute" => format!("{}TG", z.mute),
                k if z.reference == "main" => match k {
                    "up" => "OSDUP",
                    "down" => "OSDDOWN",
                    "left" => "OSDLEFT",
                    "right" => "OSDRIGHT",
                    "ok" => "OSDENTER",
                    "back" => "OSDEXIT",
                    "home" => "OSDHOME",
                    "menu" => "OSDMENU",
                    "play_pause" => "NTCP/P",
                    _ => return Err(Error::Unsupported(format!("{reference}: {k}"))),
                }
                .into(),
                k => return Err(Error::Unsupported(format!("{reference}: {k}"))),
            }),
            _ => return Err(Error::Unsupported(format!("{reference}: {trait_name}.{action}"))),
        }
        for c in &commands {
            self.send(c)?;
            // The receiver wants 50 ms between two messages.
            host::wait(50);
        }
        host::changed();
        Ok(())
    }

    /// What the receiver says by itself: a button pressed, its remote.
    fn on_message(&self, subscription: u32, data: &[u8]) -> Result<()> {
        if self.socket.get() != Some(subscription) {
            return Ok(());
        }
        self.buffer.borrow_mut().extend(data);
        let mut changed = false;
        while let Some((c, value)) = take(&mut self.buffer.borrow_mut()) {
            if ZONES.iter().any(|z| [z.power, z.volume, z.mute, z.input].contains(&c.as_str())) || matches!(c.as_str(), "NST" | "NTI" | "NAT") {
                changed |= self.known.borrow_mut().insert(c, value.clone()).is_some_and(|before| before != value);
            }
        }
        if changed {
            host::changed();
        }
        Ok(())
    }

    fn identify(host_: &str, announced: Option<&Value>) -> Option<Found> {
        let reply = announced?.get("udp")?.get("reply")?.as_str()?;
        let mut bytes: Vec<u8> = (0..reply.len() / 2).filter_map(|i| u8::from_str_radix(reply.get(i * 2..i * 2 + 2)?, 16).ok()).collect();
        // `!1ECNTX-NR686/60128/DX/0009B0E1F2A3`
        let (_, value) = take(&mut bytes).filter(|(c, _)| c == "ECN")?;
        let parts: Vec<&str> = value.split('/').collect();
        let id = plain(parts.get(3)?);
        let name = Onkyo::new(host_).load().map(|u| u.name).ok().filter(|n| !n.eq_ignore_ascii_case(parts[0]));
        Some(Found { model: parts[0].trim().to_string(), note: name.map(|n| format!("« {n} »")), device_id: Some(id).filter(|i| !i.is_empty()), ..Found::default() })
    }
}

module!(Onkyo);

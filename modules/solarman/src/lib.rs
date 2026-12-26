//! Inverters behind a Solarman logger, the Wi-Fi or Ethernet stick many makers sell with theirs:
//! Deye and its rebrands (Sunsynk, Sol-Ark), Sofar, Solis. The logger passes Modbus requests to the
//! inverter by its local protocol V5 ([`v5`]); what each inverter keeps where is in [`profiles`].
//!
//! Each frame carries the serial number of the logger: it says it on UDP port 48899, or on its web
//! page (`/status.html`, admin/admin unless changed); it can be typed too.
//!
//! The kind of inverter is found by asking what only it answers: the first register of a Deye, the
//! serial number of a Sofar, the input registers of a Solis.
//!
//! Read only. The Deye micro-inverters, whose logger is the same, are for the `deye` module. At
//! night, the logger of an inverter without a battery goes off with it.

mod profiles;
mod v5;

use base64::engine::general_purpose::STANDARD;
use base64::Engine;
use breezone_module_sdk::{device, host, json, module, Described, DeviceInfo, Driver, Error, Found, Map, Result, State, Value};
use modbus::{Block, Kept, Registers, Stream};
use profiles::{Deye, Flow, Profile};
use std::cell::Cell;

const PORT: u16 = 8899;
const HELLO_PORT: u16 = 48899;
const HELLO: &[u8] = b"WIFIKIT-214028-READ";
const TIMEOUT_MS: u32 = 6000;
/// Milliseconds between two requests: a logger copes badly with more.
const SPACING_MS: u32 = 300;

// ---------------------------------------------------------------------------------------
// The serial number of the logger
// ---------------------------------------------------------------------------------------

/// "192.168.1.45,98D863112233,2712345678": what a logger answers to the hello. The Wi-Fi modules of
/// other makers answer it with a name.
fn logger_of(reply: &[u8]) -> Option<u32> {
    String::from_utf8_lossy(reply).split(',').nth(2)?.trim().trim_end_matches('\0').parse().ok()
}

fn ask_logger(host_: &str) -> Result<u32> {
    let s = host::udp(&format!("udp://{host_}:{HELLO_PORT}"))?;
    let reply = host::send(s, HELLO).and_then(|()| host::receive(s, 2000));
    host::unsubscribe(s);
    logger_of(&reply?).ok_or_else(|| Error::Invalid("not a Solarman logger".into()))
}

/// `var cover_mid = "2712345678";` of the status page.
fn page_logger(host_: &str, password: &str) -> Result<u32> {
    let auth = format!("Basic {}", STANDARD.encode(format!("admin:{password}")));
    let a = host::request("GET", &format!("http://{host_}/status.html"), &[("Authorization", &auth)], None, 5000)?;
    if a.status == 401 {
        return Err(Error::Invalid("the logger refuses its password (web page)".into()));
    }
    let page = String::from_utf8_lossy(&a.body);
    page.split_once("var cover_mid")
        .and_then(|(_, rest)| rest.split('"').nth(1))
        .and_then(|v| v.trim().parse().ok())
        .ok_or_else(|| Error::Invalid("the logger does not say its serial number: type it in (10 digits, on its label)".into()))
}

// ---------------------------------------------------------------------------------------
// The inverter
// ---------------------------------------------------------------------------------------

#[derive(Debug, Clone)]
struct Inverter {
    profile: &'static Profile,
    serial: Option<String>,
    rated_w: Option<f64>,
    inputs: usize,
}

impl Inverter {
    fn maker(&self) -> &'static str {
        match self.profile.id.split('_').next() {
            Some("sofar") => "Sofar",
            Some("solis") => "Solis",
            _ => "Deye",
        }
    }

    /// "Deye hybride monophasé (8 kW)".
    fn model(&self) -> String {
        let rated = self.rated_w.map(|w| format!(" ({} kW)", modbus::round(w / 1000.0, 1))).unwrap_or_default();
        format!("{} {}{rated}", self.maker(), self.profile.title)
    }
}

pub struct Solarman {
    host: String,
    password: String,
    /// Serial number of the inverter expected at this address (from the scanner).
    device_id: Option<String>,
    forced: Option<&'static Profile>,
    stream: Stream,
    logger: Kept<u32>,
    inverter: Kept<Inverter>,
    sequence: Cell<u8>,
    asked: Cell<bool>,
}

impl Solarman {
    fn logger(&self) -> Result<u32> {
        self.logger.get_or(|| ask_logger(&self.host).or_else(|_| page_logger(&self.host, &self.password)))
    }

    /// Registers, or nothing when the inverter refuses them or does not answer its logger. When
    /// `sure`, asked again on a new connection if the logger says nothing.
    fn registers(&self, kind: Registers, (start, count): (u16, u16), sure: bool) -> Result<Option<Block>> {
        let logger = self.logger()?;
        if self.asked.replace(true) {
            host::wait(SPACING_MS);
        }
        let sequence = self.sequence.get().wrapping_add(1);
        self.sequence.set(sequence);
        let request = v5::request(logger, sequence, &modbus::read_pdu(kind, start, count));
        let take = |buffer: &mut Vec<u8>| v5::take(buffer, logger, sequence);
        let said = if sure { self.stream.ask(&request, take) } else { self.stream.once(&request, &take) };
        match said? {
            v5::Said::Pdu(pdu) => Ok(modbus::registers_of(&pdu, kind, count)?.ok().map(|regs| Block { start, regs })),
            v5::Said::Nothing => Ok(None),
        }
    }

    /// The same, while the kind of inverter is not known: a logger may stay silent on registers its
    /// inverter does not have.
    fn perhaps(&self, kind: Registers, range: (u16, u16)) -> Result<Option<Block>> {
        match self.registers(kind, range, false) {
            Err(Error::Unreachable(_)) => Ok(None),
            other => other,
        }
    }

    fn deye(&self) -> Result<Option<(Deye, Block)>> {
        let info = self.perhaps(Registers::Holding, profiles::DEYE_INFO)?;
        Ok(info.and_then(|b| Some((profiles::deye_kind(b.u16(0)?).filter(|_| serial_of(&b, 3, 5).is_some())?, b))))
    }

    fn deye_inverter(&self, profile: &'static Profile, b: &Block) -> Inverter {
        // The three-phase hybrids keep these four registers further.
        let at = if profile.more.is_some() { 0x14 } else { 0x10 };
        let inputs = b.u16(at + 2).map(|v| usize::from((v & 0x0f00) >> 8)).filter(|n| (1..=profile.inputs.len()).contains(n)).unwrap_or(2);
        let rated_w = b.u32_low(at).map(|w| f64::from(w) / 10.0).filter(|w| (500.0..=200_000.0).contains(w));
        Inverter { profile, serial: serial_of(b, 3, 5), rated_w, inputs }
    }

    /// Sofar and Solis do not say how many inputs they have: two, or as many as were seen.
    fn inverter_of(&self, id: &str, serial: Option<String>) -> Result<Inverter> {
        let profile = profiles::profile(id).ok_or_else(|| Error::Invalid(format!("{id}: no such model")))?;
        let kept = host::store_get("inputs").and_then(|b| b.first().copied()).map_or(2, usize::from);
        let mut inputs = kept.clamp(2, profile.inputs.len());
        let blocks = self.blocks(profile, inputs)?;
        if let Some(last) = profile.inputs.iter().rposition(|i| i.voltage.of(&blocks).is_some_and(|v| v > 10.0)).filter(|last| *last >= inputs) {
            inputs = last + 1;
            host::store_set("inputs", Some(&[inputs as u8]));
        }
        Ok(Inverter { profile, serial, rated_w: None, inputs })
    }

    fn sofar_serial(&self) -> Result<Option<String>> {
        Ok(self.perhaps(Registers::Holding, (0x0445, 8))?.and_then(|b| serial_of(&b, 0x0445, 8)))
    }

    fn find(&self) -> Result<Inverter> {
        // A port that is closed says it at once.
        self.logger()?;
        self.stream.open()?;
        if let Some(profile) = self.forced {
            return match profile.id.split('_').next() {
                Some("deye") => {
                    let info = self.registers(Registers::Holding, profiles::DEYE_INFO, true)?.ok_or_else(silent)?;
                    Ok(self.deye_inverter(profile, &info))
                }
                Some("sofar") => self.inverter_of(profile.id, self.sofar_serial()?),
                _ => self.inverter_of(profile.id, None),
            };
        }
        match self.deye()? {
            Some((Deye::Known(id), info)) => {
                let profile = profiles::profile(id).ok_or_else(|| Error::Invalid(format!("{id}: no such model")))?;
                return Ok(self.deye_inverter(profile, &info));
            }
            Some((Deye::Micro, _)) => return Err(Error::Unsupported("a Deye micro-inverter: use the module « Deye (micro-inverter) »".into())),
            None => {}
        }
        if let Some(serial) = self.sofar_serial()? {
            let battery = self.perhaps(Registers::Holding, (0x0604, 6))?.is_some_and(|b| b.u16(0x0604).is_some_and(|v| v > 0) && b.u16(0x0608).is_some_and(|soc| soc <= 100));
            return self.inverter_of(if battery { "sofar_hybrid" } else { "sofar" }, Some(serial));
        }
        let alive = |b: Option<Block>| b.is_some_and(|b| b.regs.iter().any(|r| *r != 0));
        for id in ["solis_hybrid", "solis"] {
            let range = profiles::profile(id).map_or((0, 1), |p| p.blocks[0]);
            if alive(self.perhaps(Registers::Input, range)?) {
                return self.inverter_of(id, None);
            }
        }
        // Nothing at all: the inverter may only be off.
        self.registers(Registers::Holding, (0, 1), true)?.ok_or_else(silent)?;
        Err(Error::Unsupported("inverter not known behind this logger: choose its model, or send the diagnostics".into()))
    }

    fn inverter(&self) -> Result<Inverter> {
        self.inverter.get_or(|| {
            let found = self.find()?;
            match (&self.device_id, &found.serial) {
                (Some(expected), Some(serial)) if expected != serial => Err(Error::Invalid(format!("another inverter answers at this address ({serial}): scan the network again"))),
                _ => Ok(found),
            }
        })
    }

    fn blocks(&self, profile: &Profile, inputs: usize) -> Result<Vec<Block>> {
        let more = profile.more.filter(|_| inputs > 4);
        profile.blocks.iter().chain(&more).map(|range| self.registers(profile.registers, *range, true)?.ok_or_else(silent)).collect()
    }

    fn identity(&self, inv: &Inverter) -> Result<String> {
        match &inv.serial {
            Some(s) => Ok(s.clone()),
            None => Ok(format!("logger-{}", self.logger()?)),
        }
    }
}

fn silent() -> Error {
    Error::Unreachable("the logger answers, not the inverter behind it (it may be off for the night)".into())
}

fn serial_of(b: &Block, at: u16, count: u16) -> Option<String> {
    b.text(at, count).filter(|s| s.len() >= 8 && s.chars().all(|c| c.is_ascii_alphanumeric()))
}

fn devices_of(inv: &Inverter) -> Vec<DeviceInfo> {
    let maker = inv.maker();
    let mut out = vec![device("inverter", "solar.inverter", &["energy.power@1", "solar.inverter@1"], format!("{maker} {}", inv.profile.title))];
    for port in 1..=inv.inputs {
        out.push(device(format!("pv:{port}"), "solar.panel", &["solar.panel@1"], format!("Entrée {port} ({maker})")));
    }
    if inv.profile.grid.is_some() {
        out.push(device("meter", "energy.meter", &["energy.power@1", "energy.meter@1"], format!("{maker} réseau")));
    }
    if inv.profile.battery.is_some() {
        out.push(device("battery", "energy.battery", &["energy.battery@1", "energy.power@1"], format!("{maker} batterie")));
    }
    out
}

fn states_of(inv: &Inverter, blocks: &[Block]) -> Vec<(String, State)> {
    let p = inv.profile;
    let mut out = vec![];
    let mut sum = 0.0;
    for (port, input) in (1..).zip(&p.inputs[..inv.inputs]) {
        let watts = input.watts(blocks).unwrap_or(0.0);
        sum += watts;
        let mut s = State::new();
        s.insert("power".into(), json!(modbus::round(watts, 1)));
        for (k, reg, decimals) in [("voltage", input.voltage, 1), ("current", input.current, 2)] {
            if let Some(v) = reg.of(blocks) {
                s.insert(k.into(), json!(modbus::round(v, decimals)));
            }
        }
        // The inverter has no counter for each input.
        s.insert("energy_today".into(), json!(0.0));
        s.insert("inverter".into(), json!("inverter"));
        s.insert("port".into(), json!(port));
        out.push((format!("pv:{port}"), s));
    }

    let mut s = State::new();
    s.insert("power".into(), json!(modbus::round(p.power.and_then(|r| r.of(blocks)).unwrap_or(sum), 1)));
    s.insert("energy_today".into(), json!(modbus::round(p.today.of(blocks).unwrap_or(0.0), 2)));
    if let Some(t) = p.total.of(blocks).filter(|t| *t > 0.0) {
        s.insert("energy_total".into(), json!(modbus::round(t, 1)));
    }
    // A Deye whose probe says nothing leaves 0: -100 °C.
    if let Some(t) = p.temperature.of(blocks).filter(|t| (-40.0..=150.0).contains(t)) {
        s.insert("temperature".into(), json!(modbus::round(t, 1)));
    }
    if let Some(f) = p.frequency.and_then(|r| r.of(blocks)).filter(|f| *f > 0.0) {
        s.insert("frequency".into(), json!(modbus::round(f, 2)));
    }
    s.insert("panels".into(), json!(inv.inputs));
    out.push(("inverter".into(), s));

    if let Some(grid) = &p.grid {
        let phases: Vec<f64> = grid.power.iter().filter_map(|r| r.of(blocks)).collect();
        let mut s = State::new();
        s.insert("power".into(), json!(modbus::round(phases.iter().sum(), 1)));
        s.insert("energy_in".into(), json!(modbus::round(grid.taken.of(blocks).unwrap_or(0.0), 1)));
        if let Some(e) = grid.given.of(blocks) {
            s.insert("energy_out".into(), json!(modbus::round(e, 1)));
        }
        out.push(("meter".into(), s));
    }
    if let Some(battery) = &p.battery {
        // Out of 0 to 100, the battery did not answer the inverter: its last values stay.
        if let Some(soc) = battery.soc.of(blocks).filter(|s| (0.0..=100.0).contains(s)) {
            let power = battery.power.of(blocks).unwrap_or(0.0);
            let power = match battery.flow {
                Flow::Signed => power,
                Flow::Direction(at) => match blocks.iter().find_map(|b| b.u16(at)) {
                    Some(1) => -power.abs(),
                    _ => power.abs(),
                },
            };
            out.push(("battery".into(), modbus::battery_state(Some(soc), power)));
        }
    }
    out
}

impl Driver for Solarman {
    fn open(config: Value, secret: Option<Value>) -> Result<Self> {
        let host_ = modbus::host_of(&config)?;
        let logger = match &config["serial"] {
            Value::String(s) if !s.trim().is_empty() => {
                Some(s.trim().parse::<u32>().map_err(|_| Error::Invalid("the logger serial number is a number (10 digits, on its label)".into()))?)
            }
            v => v.as_u64().and_then(|n| u32::try_from(n).ok()),
        };
        let forced = match config["model"].as_str().map(str::trim).filter(|m| !m.is_empty() && *m != "auto") {
            Some(id) => Some(profiles::profile(id).ok_or_else(|| Error::Invalid(format!("{id}: no such model")))?),
            None => None,
        };
        let known = Kept::default();
        if let Some(logger) = logger {
            known.get_or(|| Ok(logger))?;
        }
        Ok(Solarman {
            stream: Stream::new(&format!("{host_}:{PORT}"), 0, TIMEOUT_MS),
            host: host_,
            password: secret.and_then(|s| s["password"].as_str().map(str::to_string)).filter(|p| !p.is_empty()).unwrap_or_else(|| "admin".into()),
            device_id: config["device_id"].as_str().map(str::trim).filter(|d| !d.is_empty()).map(str::to_string),
            forced,
            logger: known,
            inverter: Kept::default(),
            sequence: Cell::new((host::now() & 0xff) as u8),
            asked: Cell::new(false),
        })
    }

    fn describe(&self) -> Result<Described> {
        let inv = self.inverter()?;
        Ok(Described { model: inv.model(), firmware: None, devices: devices_of(&inv), identity: Some(self.identity(&inv)?) })
    }

    fn read(&self) -> Result<Vec<(String, State)>> {
        let inv = self.inverter()?;
        Ok(states_of(&inv, &self.blocks(inv.profile, inv.inputs)?))
    }

    fn act(&self, reference: &str, trait_name: &str, action: &str, _params: &State) -> Result<()> {
        Err(Error::Unsupported(format!("{reference}: {trait_name}.{action}")))
    }

    fn diagnostic(&self) -> Result<Value> {
        let mut d = Map::new();
        let hex = |kind: Registers, range: (u16, u16)| match self.registers(kind, range, false) {
            Ok(Some(b)) => b.hex(),
            Ok(None) => "refused".into(),
            Err(e) => modbus::message(&e),
        };
        d.insert("info".into(), json!(hex(Registers::Holding, profiles::DEYE_INFO)));
        match self.inverter() {
            Ok(inv) => {
                d.insert("model".into(), json!(inv.profile.id));
                d.insert("inputs".into(), json!(inv.inputs));
                let blocks: Map<String, Value> = inv.profile.blocks.iter().map(|range| (format!("{:#06x}", range.0), json!(hex(inv.profile.registers, *range)))).collect();
                d.insert("blocks".into(), Value::Object(blocks));
            }
            Err(e) => {
                d.insert("error".into(), json!(modbus::message(&e)));
            }
        }
        Ok(Value::Object(d))
    }

    fn identify(host_: &str, announced: Option<&Value>) -> Option<Found> {
        let mut config = json!({"host": host_});
        if let Some(said) = announced {
            let reply = said["udp"]["reply"].as_str()?;
            let bytes: Vec<u8> = (0..reply.len() / 2).map(|i| u8::from_str_radix(reply.get(2 * i..2 * i + 2)?, 16).ok()).collect::<Option<_>>()?;
            config["serial"] = json!(logger_of(&bytes)?);
        }
        let me = Solarman::open(config, None).ok()?;
        let inv = me.inverter().ok()?;
        Some(Found {
            model: inv.model(),
            device_id: Some(me.identity(&inv).ok()?),
            note: me.logger().ok().map(|l| format!("boîtier Solarman {l}")),
            port: Some(PORT),
            ..Found::default()
        })
    }
}

module!(Solarman);

#[cfg(test)]
mod tests;

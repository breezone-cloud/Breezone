//! What the modules of solar inverters share: a connection kept open ([`Stream`]), Modbus TCP on it
//! ([`Link`]) and the values of the registers read ([`Block`]).
//!
//! Many inverters accept one client only, and some want a pause after the connection before they
//! answer: a connection per request does not suit them. Breezone does not say when the other end
//! closed: a request that fails on a connection already used is asked once more on a new one.

use breezone_module_sdk::{host, Error, Result, State, Value};
use std::cell::{Cell, RefCell};

/// Registers a request reads at most (Modbus allows 125).
const MAX_READ: u16 = 120;
/// Bytes kept while waiting for the rest of an answer.
const MAX_BUFFER: usize = 8192;

// ---------------------------------------------------------------------------------------
// A connection kept open
// ---------------------------------------------------------------------------------------

/// A TCP connection to a device, opened at the first request and kept for the next ones.
pub struct Stream {
    url: String,
    /// Milliseconds the device wants between the connection and the first request.
    settle_ms: u32,
    timeout_ms: u32,
    open: Cell<Option<u32>>,
}

impl Stream {
    /// `addr`: `host:port`.
    pub fn new(addr: &str, settle_ms: u32, timeout_ms: u32) -> Stream {
        Stream { url: format!("tcp://{addr}"), settle_ms, timeout_ms, open: Cell::new(None) }
    }

    /// Opens the connection, for who wants to know whether the port is open.
    pub fn open(&self) -> Result<()> {
        self.connect().map(|_| ())
    }

    fn connect(&self) -> Result<u32> {
        if let Some(s) = self.open.get() {
            return Ok(s);
        }
        let s = host::subscribe(&self.url)?;
        self.open.set(Some(s));
        if self.settle_ms > 0 {
            host::wait(self.settle_ms);
        }
        Ok(s)
    }

    pub fn close(&self) {
        if let Some(s) = self.open.take() {
            host::unsubscribe(s);
        }
    }

    /// Sends `request` and waits for its answer: `take` removes from the bytes received the frames
    /// it has read, and says the answer once it is there (what is not one is skipped).
    pub fn ask<T>(&self, request: &[u8], take: impl Fn(&mut Vec<u8>) -> Result<Option<T>>) -> Result<T> {
        let reused = self.open.get().is_some();
        match self.once(request, &take) {
            Err(Error::Unreachable(_)) if reused => self.once(request, &take),
            other => other,
        }
    }

    /// The same, without a second try: to know whether a device answers a question.
    pub fn once<T>(&self, request: &[u8], take: &impl Fn(&mut Vec<u8>) -> Result<Option<T>>) -> Result<T> {
        let answer = self.exchange(request, take);
        if answer.is_err() {
            // What comes late must not be taken for the answer to the next request.
            self.close();
        }
        answer
    }

    fn exchange<T>(&self, request: &[u8], take: &impl Fn(&mut Vec<u8>) -> Result<Option<T>>) -> Result<T> {
        let s = self.connect()?;
        host::send(s, request)?;
        let mut buffer = vec![];
        loop {
            buffer.extend(host::receive(s, self.timeout_ms)?);
            if let Some(answer) = take(&mut buffer)? {
                return Ok(answer);
            }
            if buffer.len() > MAX_BUFFER {
                return Err(Error::Invalid("the device does not speak the protocol expected".into()));
            }
        }
    }
}

impl Drop for Stream {
    fn drop(&mut self) {
        self.close();
    }
}

// ---------------------------------------------------------------------------------------
// Modbus
// ---------------------------------------------------------------------------------------

/// What a device answers to a request: its data, or the code of a Modbus exception (an address it
/// does not have, a value it refuses).
pub type Answer<T> = std::result::Result<T, u8>;

pub fn exception(code: u8) -> Error {
    let why = match code {
        1 => " (function not known)",
        2 => " (address not known)",
        3 => " (value refused)",
        5 | 6 => " (busy)",
        10 | 11 => " (the inverter does not answer behind its gateway)",
        _ => "",
    };
    Error::Invalid(format!("Modbus exception {code}{why}"))
}

/// The function of a request that reads registers.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Registers {
    /// Function 3.
    Holding,
    /// Function 4.
    Input,
}

impl Registers {
    pub fn function(self) -> u8 {
        match self {
            Registers::Holding => 3,
            Registers::Input => 4,
        }
    }
}

/// The request (function and data) that reads `count` registers.
pub fn read_pdu(kind: Registers, address: u16, count: u16) -> Vec<u8> {
    let mut pdu = vec![kind.function()];
    pdu.extend(address.to_be_bytes());
    pdu.extend(count.to_be_bytes());
    pdu
}

/// The registers of an answer to [`read_pdu`]; what follows them is ignored.
pub fn registers_of(pdu: &[u8], kind: Registers, count: u16) -> Result<Answer<Vec<u16>>> {
    match pdu {
        [f, code, ..] if *f == kind.function() | 0x80 => Ok(Err(*code)),
        [f, bytes, data @ ..] if *f == kind.function() => {
            let n = usize::from(count) * 2;
            let data = data.get(..n).filter(|_| usize::from(*bytes) == n).ok_or_else(|| Error::Invalid(format!("{bytes} bytes for {count} registers")))?;
            Ok(Ok(data.chunks(2).map(|c| u16::from_be_bytes([c[0], c[1]])).collect()))
        }
        _ => Err(Error::Invalid("unexpected Modbus answer".into())),
    }
}

/// Modbus TCP on a connection kept open.
pub struct Link {
    stream: Stream,
    transaction: Cell<u16>,
}

impl Link {
    pub fn new(addr: &str, settle_ms: u32, timeout_ms: u32) -> Link {
        Link { stream: Stream::new(addr, settle_ms, timeout_ms), transaction: Cell::new(0) }
    }

    fn frame(&self, unit: u8, pdu: &[u8]) -> (u16, Vec<u8>) {
        let t = self.transaction.get().wrapping_add(1);
        self.transaction.set(t);
        let mut out = Vec::with_capacity(pdu.len() + 7);
        out.extend(t.to_be_bytes());
        out.extend([0, 0]);
        out.extend((pdu.len() as u16 + 1).to_be_bytes());
        out.push(unit);
        out.extend(pdu);
        (t, out)
    }

    fn ask(&self, unit: u8, pdu: &[u8]) -> Result<Vec<u8>> {
        let (t, frame) = self.frame(unit, pdu);
        self.stream.ask(&frame, |buffer| take_tcp(buffer, t))
    }

    /// See [`Stream::open`].
    pub fn connect(&self) -> Result<()> {
        self.stream.open()
    }

    /// Whether `unit` answers a read: without a second try, for units that may not exist.
    pub fn probe(&self, unit: u8, address: u16, count: u16) -> Result<Answer<Vec<u16>>> {
        let (t, frame) = self.frame(unit, &read_pdu(Registers::Holding, address, count));
        let pdu = self.stream.once(&frame, &|buffer: &mut Vec<u8>| take_tcp(buffer, t))?;
        registers_of(&pdu, Registers::Holding, count)
    }

    /// Holding registers, in several requests when they are many; `Err(code)` when the device
    /// refuses them (a block it does not have).
    pub fn try_read(&self, unit: u8, address: u16, count: u16) -> Result<Answer<Block>> {
        self.try_read_of(Registers::Holding, unit, address, count)
    }

    /// The same, for either kind of registers.
    pub fn try_read_of(&self, kind: Registers, unit: u8, address: u16, count: u16) -> Result<Answer<Block>> {
        let mut regs: Vec<u16> = Vec::with_capacity(count.into());
        while regs.len() < usize::from(count) {
            let done = regs.len() as u16;
            let n = (count - done).min(MAX_READ);
            let pdu = self.ask(unit, &read_pdu(kind, address + done, n))?;
            match registers_of(&pdu, kind, n)? {
                Ok(more) => regs.extend(more),
                Err(code) => return Ok(Err(code)),
            }
        }
        Ok(Ok(Block { start: address, regs }))
    }

    pub fn read(&self, unit: u8, address: u16, count: u16) -> Result<Block> {
        self.try_read(unit, address, count)?.map_err(exception)
    }

    /// Writes holding registers: one with function 6, several with function 16.
    pub fn write(&self, unit: u8, address: u16, values: &[u16]) -> Result<()> {
        let mut pdu = vec![];
        if let [value] = values {
            pdu.push(6);
            pdu.extend(address.to_be_bytes());
            pdu.extend(value.to_be_bytes());
        } else {
            pdu.push(16);
            pdu.extend(address.to_be_bytes());
            pdu.extend((values.len() as u16).to_be_bytes());
            pdu.push((values.len() * 2) as u8);
            pdu.extend(values.iter().flat_map(|v| v.to_be_bytes()));
        }
        let answer = self.ask(unit, &pdu)?;
        match answer.as_slice() {
            [f, code, ..] if *f == pdu[0] | 0x80 => Err(exception(*code)),
            // The address, then the value or the count.
            a if a.get(..5) == pdu.get(..5) => Ok(()),
            _ => Err(Error::Invalid("the device did not take the value".into())),
        }
    }

    /// One bit: a coil (`input` false) or a discrete input.
    pub fn bit(&self, unit: u8, input: bool, address: u16) -> Result<bool> {
        let mut pdu = vec![if input { 2 } else { 1 }];
        pdu.extend(address.to_be_bytes());
        pdu.extend([0, 1]);
        match self.ask(unit, &pdu)?.as_slice() {
            [f, code, ..] if *f == pdu[0] | 0x80 => Err(exception(*code)),
            [f, 1, bits, ..] if *f == pdu[0] => Ok(bits & 1 == 1),
            _ => Err(Error::Invalid("unexpected Modbus answer".into())),
        }
    }

    pub fn write_coil(&self, unit: u8, address: u16, on: bool) -> Result<()> {
        let mut pdu = vec![5];
        pdu.extend(address.to_be_bytes());
        pdu.extend([if on { 0xff } else { 0 }, 0]);
        match self.ask(unit, &pdu)?.as_slice() {
            [0x85, code, ..] => Err(exception(*code)),
            a if a.get(..5) == Some(&pdu[..]) => Ok(()),
            _ => Err(Error::Invalid("the device did not take the value".into())),
        }
    }

    pub fn close(&self) {
        self.stream.close();
    }
}

/// The answer to `transaction` in what came; the answers to others (late ones) are dropped.
fn take_tcp(buffer: &mut Vec<u8>, transaction: u16) -> Result<Option<Vec<u8>>> {
    loop {
        let [t1, t2, p1, p2, l1, l2, ..] = buffer[..] else { return Ok(None) };
        let len = usize::from(u16::from_be_bytes([l1, l2]));
        if [p1, p2] != [0, 0] || !(3..=260).contains(&len) {
            return Err(Error::Invalid("the device does not speak Modbus TCP".into()));
        }
        if buffer.len() < 6 + len {
            return Ok(None);
        }
        let frame: Vec<u8> = buffer.drain(..6 + len).collect();
        if u16::from_be_bytes([t1, t2]) == transaction {
            return Ok(Some(frame[7..].to_vec()));
        }
    }
}

// ---------------------------------------------------------------------------------------
// The values of registers
// ---------------------------------------------------------------------------------------

/// Registers read, asked by their address. What is not in it is `None`.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Block {
    pub start: u16,
    pub regs: Vec<u16>,
}

impl Block {
    pub fn u16(&self, address: u16) -> Option<u16> {
        self.regs.get(usize::from(address.checked_sub(self.start)?)).copied()
    }

    pub fn i16(&self, address: u16) -> Option<i16> {
        self.u16(address).map(|v| v as i16)
    }

    /// 32 bits, high word first (the order of Modbus).
    pub fn u32(&self, address: u16) -> Option<u32> {
        Some(u32::from(self.u16(address)?) << 16 | u32::from(self.u16(address.checked_add(1)?)?))
    }

    pub fn i32(&self, address: u16) -> Option<i32> {
        self.u32(address).map(|v| v as i32)
    }

    /// 64 bits, high word first.
    pub fn u64(&self, address: u16) -> Option<u64> {
        Some(u64::from(self.u32(address)?) << 32 | u64::from(self.u32(address.checked_add(2)?)?))
    }

    /// 32 bits, low word first.
    pub fn u32_low(&self, address: u16) -> Option<u32> {
        self.u32(address).map(|v| v.rotate_left(16))
    }

    /// A float (IEEE 754), low word first; one that is not a number is nothing.
    pub fn f32_low(&self, address: u16) -> Option<f64> {
        // The largest floats, which SolarEdge writes for « nothing », are far above any value.
        self.u32_low(address).map(f32::from_bits).filter(|f| f.is_finite() && f.abs() < 1e30).map(f64::from)
    }

    /// Text, two characters a register, up to its first zero.
    pub fn text(&self, address: u16, count: u16) -> Option<String> {
        let from = usize::from(address.checked_sub(self.start)?);
        let bytes: Vec<u8> = self.regs.get(from..from + usize::from(count))?.iter().flat_map(|r| r.to_be_bytes()).take_while(|b| *b != 0).collect();
        let text: String = String::from_utf8_lossy(&bytes).chars().filter(|c| !c.is_control() && *c != '\u{fffd}').collect();
        Some(text.trim().to_string()).filter(|t| !t.is_empty())
    }

    /// For the diagnostics.
    pub fn hex(&self) -> String {
        self.regs.iter().map(|r| format!("{r:04X}")).collect::<Vec<_>>().join(" ")
    }
}

/// `v` with `decimals` decimals, and no « -0 ».
pub fn round(v: f64, decimals: i32) -> f64 {
    let f = 10f64.powi(decimals);
    (v * f).round() / f + 0.0
}

/// Watts under which a battery counts as idle.
const IDLE_W: f64 = 10.0;

/// The state of a battery: `power` positive when it charges.
pub fn battery_state(soc: Option<f64>, power: f64) -> State {
    let status = if power > IDLE_W {
        "charging"
    } else if power < -IDLE_W {
        "discharging"
    } else {
        "idle"
    };
    let mut s = State::new();
    if let Some(soc) = soc {
        s.insert("soc".into(), (soc.round().clamp(0.0, 100.0) as i64).into());
    }
    s.insert("status".into(), status.into());
    s.insert("power".into(), round(power, 1).into());
    s.insert("output_power".into(), round((-power).max(0.0), 1).into());
    s
}

// ---------------------------------------------------------------------------------------
// The form of a source
// ---------------------------------------------------------------------------------------

/// The address typed (`host`), without a port.
pub fn host_of(config: &Value) -> Result<String> {
    let host = config["host"].as_str().map(str::trim).unwrap_or_default();
    if host.is_empty() || host.len() > 253 || !host.chars().all(|c| c.is_ascii_alphanumeric() || matches!(c, '.' | '-')) {
        return Err(Error::Invalid("invalid address".into()));
    }
    Ok(host.to_string())
}

fn number(v: &Value) -> Option<u64> {
    v.as_u64().or_else(|| v.as_str()?.trim().parse().ok())
}

/// The port typed, `None` when the field is empty.
pub fn port_of(config: &Value) -> Result<Option<u16>> {
    match &config["port"] {
        Value::Null => Ok(None),
        Value::String(s) if s.trim().is_empty() => Ok(None),
        v => number(v).and_then(|p| u16::try_from(p).ok()).filter(|p| *p > 0).map(Some).ok_or_else(|| Error::Invalid("invalid port".into())),
    }
}

/// The Modbus units typed ("1" or "1, 2"), none when the field is empty.
pub fn units_of(config: &Value) -> Result<Vec<u8>> {
    let typed = match &config["unit"] {
        Value::String(s) => s.clone(),
        Value::Number(n) => n.to_string(),
        _ => String::new(),
    };
    let mut units = vec![];
    for part in typed.split([',', ';', ' ']).filter(|p| !p.is_empty()) {
        let unit = part.parse::<u8>().ok().filter(|u| *u <= 247).ok_or_else(|| Error::Invalid(format!("{part}: not a Modbus unit (0 to 247)")))?;
        if !units.contains(&unit) {
            units.push(unit);
        }
    }
    Ok(units)
}

/// The text of an error, to say it with something else.
pub fn message(e: &Error) -> String {
    match e {
        Error::Unreachable(m) | Error::Invalid(m) | Error::Unsupported(m) => m.clone(),
    }
}

/// Something found out once and kept (what is behind an address), until it is forgotten.
#[derive(Debug)]
pub struct Kept<T>(RefCell<Option<T>>);

impl<T> Default for Kept<T> {
    fn default() -> Self {
        Kept(RefCell::new(None))
    }
}

impl<T: Clone> Kept<T> {
    pub fn get_or(&self, find: impl FnOnce() -> Result<T>) -> Result<T> {
        if let Some(v) = self.0.borrow().clone() {
            return Ok(v);
        }
        let v = find()?;
        *self.0.borrow_mut() = Some(v.clone());
        Ok(v)
    }

    pub fn forget(&self) {
        *self.0.borrow_mut() = None;
    }
}

/// A device for the tests of the modules: units that answer Modbus TCP from their registers.
pub mod bench {
    use super::Value;
    use std::collections::BTreeMap;

    /// The registers of the units, by (unit, address). A unit without any does not answer; an
    /// address missing is refused (exception 2).
    #[derive(Debug, Clone, Default)]
    pub struct Device {
        pub regs: BTreeMap<(u8, u16), u16>,
    }

    impl Device {
        pub fn put(&mut self, unit: u8, address: u16, values: &[u16]) {
            for (i, v) in values.iter().enumerate() {
                self.regs.insert((unit, address + i as u16), *v);
            }
        }

        /// `count` registers at zero.
        pub fn zero(&mut self, unit: u8, address: u16, count: u16) {
            self.put(unit, address, &vec![0; count.into()]);
        }

        pub fn text(&mut self, unit: u8, address: u16, text: &str, count: u16) {
            let mut bytes = text.as_bytes().to_vec();
            bytes.resize(usize::from(count) * 2, 0);
            let regs: Vec<u16> = bytes.chunks(2).map(|c| u16::from_be_bytes([c[0], c[1]])).collect();
            self.put(unit, address, &regs);
        }

        pub fn u32(&mut self, unit: u8, address: u16, value: u32) {
            self.put(unit, address, &[(value >> 16) as u16, value as u16]);
        }

        pub fn u32_low(&mut self, unit: u8, address: u16, value: u32) {
            self.put(unit, address, &[value as u16, (value >> 16) as u16]);
        }

        pub fn f32_low(&mut self, unit: u8, address: u16, value: f32) {
            self.u32_low(unit, address, value.to_bits());
        }

        /// The answer (function and data) of `unit` to a request.
        pub fn pdu(&mut self, unit: u8, request: &[u8]) -> Option<Vec<u8>> {
            if !self.regs.keys().any(|(u, _)| *u == unit) {
                return None;
            }
            let word = |i: usize| u16::from_be_bytes([request[i], request[i + 1]]);
            let (function, address) = (request[0], word(1));
            Some(match function {
                // Coils and discrete inputs are kept with the registers.
                1 | 2 => match self.regs.get(&(unit, address)) {
                    Some(v) => vec![function, 1, u8::from(*v != 0)],
                    None => vec![function | 0x80, 2],
                },
                5 => {
                    self.regs.insert((unit, address), u16::from(word(3) != 0));
                    request.to_vec()
                }
                3 | 4 => {
                    let regs: Option<Vec<u16>> = (0..word(3)).map(|i| self.regs.get(&(unit, address + i)).copied()).collect();
                    match regs {
                        Some(regs) => [vec![function, (regs.len() * 2) as u8], regs.iter().flat_map(|r| r.to_be_bytes()).collect()].concat(),
                        None => vec![function | 0x80, 2],
                    }
                }
                6 => {
                    self.regs.insert((unit, address), word(3));
                    request.to_vec()
                }
                16 => {
                    for i in 0..word(3) {
                        self.regs.insert((unit, address + i), word(6 + 2 * usize::from(i)));
                    }
                    request[..5].to_vec()
                }
                _ => vec![function | 0x80, 1],
            })
        }

        /// The answer of Modbus TCP, in two pieces as the network may bring it.
        pub fn tcp(&mut self, request: &[u8]) -> Vec<Vec<u8>> {
            let Some(pdu) = self.pdu(request[6], &request[7..]) else { return vec![] };
            let mut out = request[..4].to_vec();
            out.extend((pdu.len() as u16 + 1).to_be_bytes());
            out.push(request[6]);
            out.extend(pdu);
            let rest = out.split_off(5);
            vec![out, rest]
        }
    }

    /// The value of a field, for the tests.
    pub fn field<'a>(states: &'a std::collections::HashMap<String, super::State>, reference: &str, name: &str) -> &'a Value {
        states.get(reference).and_then(|s| s.get(name)).unwrap_or(&Value::Null)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use breezone_module_sdk::{json, testing};
    use std::rc::Rc;

    fn device() -> bench::Device {
        let mut d = bench::Device::default();
        d.put(1, 100, &(0..200).collect::<Vec<u16>>());
        d
    }

    fn serve(device: bench::Device) -> Rc<RefCell<bench::Device>> {
        testing::reset();
        let shared = Rc::new(RefCell::new(device));
        let answers = Rc::clone(&shared);
        testing::answer_sent(move |_, request| answers.borrow_mut().tcp(request));
        shared
    }

    #[test]
    fn reads_long_blocks_on_one_connection() {
        serve(device());
        let link = Link::new("192.168.1.10:502", 1500, 1000);
        let b = link.read(1, 100, 200).unwrap();
        assert_eq!((b.regs.len(), b.u16(100), b.u16(299), b.u16(300)), (200, Some(0), Some(199), None));
        assert_eq!(testing::subscribed(), ["tcp://192.168.1.10:502"]);
        assert_eq!(testing::sent().len(), 2, "120 registers, then 80");
        assert_eq!(testing::waited_ms(), 1500, "one pause, after the connection");
    }

    #[test]
    fn a_block_refused_is_not_an_unreachable_device() {
        serve(device());
        let link = Link::new("192.168.1.10:502", 0, 1000);
        assert_eq!(link.try_read(1, 40000, 2).unwrap(), Err(2));
        assert!(matches!(link.read(1, 40000, 2), Err(Error::Invalid(_))));
        assert_eq!(testing::subscribed().len(), 1, "the connection is kept");
        assert!(matches!(link.probe(9, 100, 1), Err(Error::Unreachable(_))));
    }

    #[test]
    fn a_connection_closed_by_the_device_is_opened_again_once() {
        testing::reset();
        let device = RefCell::new(device());
        // The first connection answers once, then nothing more.
        let answered = Cell::new(false);
        testing::answer_sent(move |s, request| if s == 1 && answered.replace(true) { vec![] } else { device.borrow_mut().tcp(request) });
        let link = Link::new("192.168.1.10:502", 0, 1000);
        assert_eq!(link.read(1, 101, 1).unwrap().regs, [1]);
        assert_eq!(link.read(1, 102, 1).unwrap().regs, [2]);
        assert_eq!(testing::subscribed().len(), 2);
    }

    #[test]
    fn a_late_answer_is_skipped() {
        let late = [0, 1, 0, 0, 0, 5, 1, 3, 2, 0, 9];
        let mut buffer = [&late[..], &[0, 2, 0, 0, 0, 5, 1, 3, 2, 0, 7]].concat();
        assert_eq!(take_tcp(&mut buffer, 2).unwrap(), Some(vec![3, 2, 0, 7]));
        assert!(buffer.is_empty());
        assert_eq!(take_tcp(&mut late.to_vec(), 2).unwrap(), None);
        assert!(take_tcp(&mut b"HTTP/1.1 400".to_vec(), 2).is_err());
    }

    #[test]
    fn writes_one_register_or_several() {
        let shared = serve(device());
        let link = Link::new("192.168.1.10:502", 0, 1000);
        link.write(1, 110, &[5]).unwrap();
        link.write(1, 120, &[7, 8]).unwrap();
        let d = shared.borrow();
        assert_eq!((d.regs[&(1, 110)], d.regs[&(1, 120)], d.regs[&(1, 121)]), (5, 7, 8));
        let functions: Vec<u8> = testing::sent().iter().map(|(_, f)| f[7]).collect();
        assert_eq!(functions, [6, 16]);
    }

    #[test]
    fn bits_are_read_and_written() {
        serve(device());
        let link = Link::new("192.168.1.10:502", 0, 1000);
        assert!(!link.bit(1, false, 100).unwrap() && link.bit(1, true, 101).unwrap());
        link.write_coil(1, 100, true).unwrap();
        assert!(link.bit(1, false, 100).unwrap());
        assert!(matches!(link.bit(1, false, 9), Err(Error::Invalid(_))));
    }

    #[test]
    fn values_in_both_word_orders() {
        let b = Block { start: 10, regs: vec![0xffff, 0xfffe, 0x0000, 0x42c8, 0x0000, 0x7fc0, 0xffff, 0xff7f, 0x5345, 0x3530, 0x0041] };
        assert_eq!((b.i32(10), b.u32_low(10)), (Some(-2), Some(0xfffe_ffff)));
        assert_eq!((b.f32_low(12), b.f32_low(14), b.f32_low(16)), (Some(100.0), None, None));
        assert_eq!(b.text(18, 3).as_deref(), Some("SE50"));
        assert_eq!((b.u16(9), b.u32(20)), (None, None));
    }

    #[test]
    fn the_form() {
        assert_eq!(host_of(&json!({"host": " 192.168.1.10 "})).unwrap(), "192.168.1.10");
        assert!(host_of(&json!({"host": "http://x"})).is_err());
        assert_eq!((port_of(&json!({"port": ""})).unwrap(), port_of(&json!({"port": "1502"})).unwrap(), port_of(&json!({})).unwrap()), (None, Some(1502), None));
        assert!(port_of(&json!({"port": "abc"})).is_err());
        assert_eq!(units_of(&json!({"unit": "1, 2,1"})).unwrap(), [1, 2]);
        assert_eq!(units_of(&json!({"unit": 3})).unwrap(), [3]);
        assert!(units_of(&json!({"unit": "300"})).is_err());
    }

    #[test]
    fn a_battery() {
        assert_eq!(Value::Object(battery_state(Some(54.6), -1200.0)), json!({"soc": 55, "status": "discharging", "power": -1200.0, "output_power": 1200.0}));
        assert_eq!(battery_state(None, 4.0)["status"], "idle");
    }
}

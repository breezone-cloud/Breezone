//! The local protocol of the APsystems gateways (ECU-R, ECU-B, ECU-C): a line of text on TCP 8899,
//! a binary frame back: `APS`, `11`, its length less one (4 digits), the command (4 digits), the
//! data, `END` and one byte. Numbers have their high byte first.

use breezone_module_sdk::{Error, Result};

#[derive(Debug, Clone, PartialEq)]
pub struct Ecu {
    pub id: String,
    pub firmware: Option<String>,
    pub power: f64,
    /// kWh.
    pub today: f64,
    pub total: f64,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Inverter {
    pub uid: String,
    pub online: bool,
    pub frequency: f64,
    pub temperature: Option<f64>,
    pub voltage: f64,
    /// Watts of each panel.
    pub panels: Vec<f64>,
}

pub fn ecu_model(id: &str) -> &'static str {
    match id.get(..4) {
        Some("2160") => "ECU-R",
        Some("2162") => "ECU-R-Pro",
        Some("2163") => "ECU-B",
        Some("2150") => "ECU-C",
        Some("2030") => "ECU-3",
        _ => "ECU",
    }
}

pub fn inverter_model(uid: &str) -> &'static str {
    match uid.get(..2) {
        Some("10") => "YC500",
        Some("40") => "YC600",
        Some("50") => "YC1000",
        Some("70") => "DS3",
        Some("80") => "QS1",
        Some("90") => "QT2",
        _ => "Micro-onduleur",
    }
}

pub const ECU_QUERY: &str = "APS1100160001END\n";

pub fn inverter_query(ecu: &str) -> String {
    format!("APS1100280002{ecu}END\n")
}

/// The first whole frame of what came, `None` while it is not all there.
pub fn take(buffer: &mut Vec<u8>) -> Result<Option<Vec<u8>>> {
    let foreign = || Error::Invalid("not an APsystems gateway".into());
    let n = buffer.len().min(3);
    if buffer[..n] != b"APS"[..n] {
        return Err(foreign());
    }
    let Some(digits) = buffer.get(5..9) else { return Ok(None) };
    let len = std::str::from_utf8(digits).ok().and_then(|d| d.parse::<usize>().ok()).filter(|l| *l >= 16).ok_or_else(foreign)? + 1;
    if buffer.len() < len {
        return Ok(None);
    }
    let frame: Vec<u8> = buffer.drain(..len).collect();
    if &frame[len - 4..len - 1] != b"END" {
        return Err(foreign());
    }
    Ok(Some(frame))
}

struct Frame<'a>(&'a [u8]);

impl<'a> Frame<'a> {
    /// The data ends before `END` and its last byte.
    fn open(frame: &'a [u8], command: &[u8]) -> Result<Frame<'a>> {
        if frame.get(9..13) != Some(command) {
            return Err(Error::Invalid("unexpected answer of the APsystems gateway".into()));
        }
        Ok(Frame(&frame[..frame.len() - 4]))
    }

    fn bytes(&self, at: usize, n: usize) -> Result<&'a [u8]> {
        self.0.get(at..at + n).ok_or_else(|| Error::Invalid("answer of the APsystems gateway cut short".into()))
    }

    fn uint(&self, at: usize, n: usize) -> Result<f64> {
        Ok(self.bytes(at, n)?.iter().fold(0.0, |v, b| v * 256.0 + f64::from(*b)))
    }

    fn text(&self, at: usize, n: usize) -> Option<String> {
        let t: String = self.bytes(at, n).ok()?.iter().map(|b| char::from(*b)).filter(|c| c.is_ascii_graphic() || *c == ' ').collect();
        Some(t.trim().to_string()).filter(|t| !t.is_empty())
    }
}

pub fn ecu(frame: &[u8]) -> Result<Ecu> {
    let f = Frame::open(frame, b"0001")?;
    let id = f.text(13, 12).filter(|id| id.len() == 12 && id.bytes().all(|b| b.is_ascii_alphanumeric())).ok_or_else(|| Error::Invalid("not an APsystems gateway".into()))?;
    let sized = |at: usize| f.text(at, 3).and_then(|n| n.parse().ok()).and_then(|n| f.text(at + 3, n));
    let firmware = match f.bytes(25, 2)? {
        b"01" => sized(52),
        b"02" => sized(49),
        _ => None,
    };
    Ok(Ecu { firmware, total: f.uint(27, 4)? / 10.0, power: f.uint(31, 4)?, today: f.uint(35, 4)? / 100.0, id })
}

/// The micro-inverters, as the gateway heard them last (each five minutes).
pub fn inverters(frame: &[u8]) -> Result<Vec<Inverter>> {
    let f = Frame::open(frame, b"0002")?;
    // None paired yet.
    if f.0.len() < 26 {
        return Ok(vec![]);
    }
    let count = f.uint(17, 2)? as usize;
    let mut out = vec![];
    let mut at = 26;
    for _ in 0..count {
        let uid: String = f.bytes(at, 6)?.iter().map(|b| format!("{b:02x}")).collect();
        // Where the power of each panel is, where the voltage is, and how long the block is.
        let (panels, voltage, size): (&[usize], usize, usize) = match f.bytes(at + 7, 2)? {
            b"01" | b"04" => (&[13, 17], 15, 21),
            b"02" | b"05" => (&[13, 17, 21, 25], 15, 27),
            b"03" => (&[13, 17, 19, 21], 15, 23),
            // Unknown: where the next one starts is unknown too.
            _ => break,
        };
        let online = f.uint(at + 6, 1)? != 0.0;
        out.push(Inverter {
            online,
            frequency: f.uint(at + 9, 2)? / 10.0,
            temperature: online.then(|| f.uint(at + 11, 2).map(|t| t - 100.0)).transpose()?,
            voltage: f.uint(at + voltage, 2)?,
            panels: panels.iter().map(|p| f.uint(at + p, 2)).collect::<Result<_>>()?,
            uid,
        });
        at += size;
    }
    Ok(out)
}

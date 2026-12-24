//! Inkbird, in clear in the manufacturer data (whose identifier is itself part of the data): the
//! thermometers that broadcast (IBS-TH, IBS-TH2, IBS-P02B, ITH-11-B, ITH-13-B, ITH-21-B, IAM-T2)
//! and the meat probes (iBBQ). Those that must be connected to are not read.

use crate::advert::{has_service, makers, Address};
use crate::reading::{bytes, Reading};

const SERVICE: u16 = 0xfff0;
const ITH: u16 = 9289;
const IAM_T2: u16 = 12884;

pub fn knows(name: &str) -> bool {
    let n = name.to_lowercase();
    model(&n).is_some() || bbq(&n)
}

fn bbq(name: &str) -> bool {
    name.contains("ibbq") || name.contains("xbbq")
}

/// By the name (in lower case): the model, and the length of what it sends.
fn model(name: &str) -> Option<(&'static str, usize)> {
    Some(match name {
        "sps" => ("IBS-TH", 9),
        "tps" => ("IBS-TH2", 9),
        "ibs-p02b" => ("IBS-P02B", 18),
        "ith-11-b" => ("ITH-11-B", 18),
        "ith-13-b" => ("ITH-13-B", 18),
        "ith-21-b" => ("ITH-21-B", 18),
        _ => return None,
    })
}

/// `data`: the manufacturer data, its identifier included; `advert` the whole advertisement.
pub fn read(name: &str, data: &[u8], advert: &[u8], address: Address) -> Option<(Reading, String)> {
    let name = name.to_lowercase();
    let id = u16::from_le_bytes(bytes(data, 0)?);
    let mut r = Reading::new(address);
    let signed = |at| bytes(data, at).map(|b| f64::from(i16::from_le_bytes(b)));
    let word = |at| bytes(data, at).map(u16::from_le_bytes);
    if bbq(&name) && matches!(data.len(), 12 | 14 | 18 | 22) {
        // Beside another, this one is something else.
        if id == 2 && makers(advert).count() > 1 {
            return None;
        }
        for (n, at) in (1..).zip((10..data.len()).step_by(2)) {
            // No probe plugged in.
            if word(at)? != 0xffff {
                r.nth("probe", n, signed(at)? / 10.0);
            }
        }
        return Some((r, "Inkbird iBBQ".into()));
    }
    if id == IAM_T2 && data.len() == 17 && data[2..4] == [0x00, 0x62] {
        let big = |at| bytes(data, at).map(i16::from_be_bytes).map(|v| f64::from(v) / 10.0);
        let t = big(10)?;
        // Its battery is not understood.
        r.set("temperature", if data[9] & 0x02 != 0 { (t - 32.0) * 5.0 / 9.0 } else { t });
        r.set("humidity", big(12)?);
        r.set("co2", f64::from(u16::from_be_bytes(bytes(data, 14)?)));
        return Some((r.plausible()?, "Inkbird IAM-T2".into()));
    }
    let model = match model(&name) {
        Some((m, length)) if length == data.len() => m,
        // Heard without its name.
        None if id == ITH && data.len() == 18 && data.ends_with(&[0; 3]) && has_service(advert, SERVICE) => "ITH",
        _ => return None,
    };
    if data.len() == 9 {
        let humidity = word(2)?;
        r.set("temperature", signed(0)? / 100.0);
        // The IBS-P01B, which has the name of the IBS-TH2, measures no humidity.
        if model == "IBS-TH" || !matches!(humidity, 0 | 0xffff) {
            r.set("humidity", f64::from(humidity) / 100.0);
        }
        r.set("battery", f64::from(data[7]));
    } else {
        r.set("temperature", signed(6)? / 10.0);
        if word(8)? != 0 {
            r.set("humidity", f64::from(word(8)?) / 10.0);
        }
        r.set("battery", f64::from(data[10]));
    }
    Some((r.plausible()?, format!("Inkbird {model}")))
}

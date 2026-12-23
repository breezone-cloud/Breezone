//! The frames of an air conditioner: asking its state, reading it, and setting it. A unit takes
//! its settings all at once: what Breezone does not change is sent back as it was read.

/// The settings and measures of a unit.
#[derive(Clone, Debug, PartialEq)]
pub struct Unit {
    pub on: bool,
    pub setpoint: f64,
    /// 1 auto, 2 cooling, 3 dry, 4 heating, 5 fan, 6 dry chosen by the unit.
    pub mode: u8,
    /// 1 to 100, 102 when automatic.
    pub fan: u8,
    pub room: Option<f64>,
    pub outside: Option<f64>,
    pub error: u8,
    swing: u8,
    turbo: bool,
    aux_only: bool,
    follow_me: bool,
    eco: bool,
    purifier: bool,
    aux: bool,
    sleep: bool,
    fahrenheit: bool,
    humidity: u8,
    frost: bool,
}

pub const AUTO_FAN: u8 = 102;
const AIR_CONDITIONER: u8 = 0xac;
const SET: u8 = 2;
const ASK: u8 = 3;

/// CRC-8 of Dallas/Maxim.
fn crc(data: &[u8]) -> u8 {
    data.iter().fold(0, |crc, b| (0..8).fold(crc ^ b, |c, _| if c & 1 == 1 { (c >> 1) ^ 0x8c } else { c >> 1 }))
}

fn sum(data: &[u8]) -> u8 {
    data.iter().fold(0u8, |a, b| a.wrapping_add(*b)).wrapping_neg()
}

fn frame(kind: u8, count: u8, body: &[u8]) -> Vec<u8> {
    let mut payload = body.to_vec();
    payload.push(count);
    payload.push(crc(&payload));
    let length = u8::try_from(payload.len() + 10).unwrap_or(u8::MAX);
    let mut f = vec![0xaa, length, AIR_CONDITIONER, 0, 0, 0, 0, 0, 0, kind];
    f.extend(payload);
    f.push(sum(&f[1..]));
    f
}

pub fn ask(count: u8) -> Vec<u8> {
    let mut body = [0; 21];
    body[..8].copy_from_slice(&[0x41, 0x81, 0x00, 0xff, 0x03, 0xff, 0x00, 0x02]);
    body[20] = 0x03;
    frame(ASK, count, &body)
}

fn temperature(raw: u8, tenths: u8, fahrenheit: bool) -> Option<f64> {
    if raw == 0xff {
        return None;
    }
    let t = (f64::from(raw) - 50.0) / 2.0;
    let sign = if t < 0.0 { -1.0 } else { 1.0 };
    Some(match tenths {
        1..=9 if !fahrenheit => t.trunc() + sign * f64::from(tenths) / 10.0,
        5.. => t.trunc() + sign * 0.5,
        _ => t,
    })
}

/// The state in a frame; `None` when it is about something else, or damaged.
pub fn read(f: &[u8]) -> Option<Unit> {
    if f.len() < 12 || f[0] != 0xaa || f[2] != AIR_CONDITIONER || sum(&f[1..f.len() - 1]) != f[f.len() - 1] {
        return None;
    }
    let p = &f[10..f.len() - 2];
    if p.len() < 17 || p[0] != 0xc0 {
        return None;
    }
    let half = if p[2] & 0x10 != 0 { 0.5 } else { 0.0 };
    let setpoint = match p[13] & 0x1f {
        0 => f64::from(p[2] & 0xf) + 16.0,
        wide => f64::from(wide) + 12.0,
    } + half;
    let fahrenheit = p[10] & 0x04 != 0;
    Some(Unit {
        on: p[1] & 1 != 0,
        setpoint,
        mode: p[2] >> 5,
        fan: p[3] & 0x7f,
        room: temperature(p[11], p[15] & 0xf, fahrenheit),
        outside: temperature(p[12], p[15] >> 4, fahrenheit),
        error: p[16],
        swing: p[7] & 0xf,
        turbo: p[8] & 0x20 != 0 || p[10] & 0x02 != 0,
        aux_only: p[8] & 0x40 != 0,
        follow_me: p[8] & 0x80 != 0,
        eco: p[9] & 0x10 != 0,
        purifier: p[9] & 0x20 != 0,
        aux: p[9] & 0x08 != 0,
        sleep: p[10] & 0x01 != 0,
        fahrenheit,
        humidity: p.get(19).map_or(40, |h| h & 0x7f),
        frost: p.get(21).is_some_and(|b| b & 0x80 != 0),
    })
}

fn bit(on: bool, mask: u8) -> u8 {
    if on {
        mask
    } else {
        0
    }
}

pub fn set(u: &Unit, count: u8) -> Vec<u8> {
    // Checked by the caller: 16 to 30.
    let whole = u.setpoint.trunc() as u8;
    let (near, wide) = if (17..=30).contains(&whole) { (whole - 16, 0) } else { (0, whole.saturating_sub(12) & 0x1f) };
    let body = [
        0x40,
        // From an app, without a beep.
        0x02 | bit(u.on, 1),
        near | bit(u.setpoint.fract() > 0.0, 0x10) | (u.mode & 7) << 5,
        u.fan,
        0x7f,
        0x7f,
        0,
        0x30 | u.swing,
        bit(u.follow_me, 0x80) | bit(u.turbo, 0x20),
        bit(u.eco, 0x80) | bit(u.purifier, 0x20) | bit(u.aux, 0x08),
        bit(u.sleep, 0x01) | bit(u.turbo, 0x02) | bit(u.fahrenheit, 0x04),
        0,
        0,
        0,
        0,
        0,
        0,
        0,
        wide,
        u.humidity,
        0,
        bit(u.frost, 0x80),
        bit(u.aux_only, 0x08),
        0,
    ];
    frame(SET, count, &body)
}

//! What the modules of lamps share: colours, the state of a lamp as Breezone wants it, what an
//! action asks, and the memory of the lamps that never say how they are.

use breezone_module_sdk::{host, json, Error, Result, State, Value};

pub type Rgb = [u8; 3];

/// "#rrggbb".
pub fn hex_of(c: Rgb) -> String {
    format!("#{:02x}{:02x}{:02x}", c[0], c[1], c[2])
}

pub fn rgb_of(hex: &str) -> Option<Rgb> {
    let h = hex.trim().trim_start_matches('#');
    if h.len() != 6 || !h.is_ascii() {
        return None;
    }
    let p = |i: usize| u8::from_str_radix(&h[i..i + 2], 16).ok();
    Some([p(0)?, p(2)?, p(4)?])
}

/// Hue (0 to 360), saturation and value (0 to 1).
pub fn hsv_of(c: Rgb) -> (f64, f64, f64) {
    let [r, g, b] = c.map(|v| f64::from(v) / 255.0);
    let max = r.max(g).max(b);
    let d = max - r.min(g).min(b);
    let hue = if d == 0.0 {
        0.0
    } else if max == r {
        60.0 * ((g - b) / d).rem_euclid(6.0)
    } else if max == g {
        60.0 * ((b - r) / d + 2.0)
    } else {
        60.0 * ((r - g) / d + 4.0)
    };
    (hue, if max == 0.0 { 0.0 } else { d / max }, max)
}

pub fn rgb_from_hsv(hue: f64, saturation: f64, value: f64) -> Rgb {
    let f = |n: f64| {
        let k = (n + hue / 60.0).rem_euclid(6.0);
        value - value * saturation * k.min(4.0 - k).clamp(0.0, 1.0)
    };
    [f(5.0), f(3.0), f(1.0)].map(|v| (v * 255.0).round() as u8)
}

/// The colour at its brightest, and how bright it is (%).
pub fn split(c: Rgb) -> (Rgb, i64) {
    let max = c.into_iter().max().unwrap_or(0);
    if max == 0 {
        return ([255; 3], 0);
    }
    (c.map(|v| (f64::from(v) * 255.0 / f64::from(max)).round() as u8), percent(f64::from(max), 255.0))
}

/// The colour at `percent` of its brightest.
pub fn at(c: Rgb, percent: i64) -> Rgb {
    split(c).0.map(|v| (f64::from(v) * percent as f64 / 100.0).round() as u8)
}

/// `value` out of `max` in %: a lamp that is barely on is at 1, not at 0.
pub fn percent(value: f64, max: f64) -> i64 {
    if value <= 0.0 {
        0
    } else {
        ((value * 100.0 / max).round() as i64).clamp(1, 100)
    }
}

/// A percentage out of `max`: never 0 for a lamp that should be on.
pub fn share(percent: i64, max: f64) -> i64 {
    ((percent as f64 * max / 100.0).round() as i64).clamp(i64::from(percent > 0), max as i64)
}

/// Kelvins as mireds, and back.
pub fn mireds(kelvin: i64) -> i64 {
    (1_000_000.0 / kelvin.max(1) as f64).round() as i64
}

/// How a lamp is.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Lamp {
    pub on: bool,
    /// %; none for a lamp that is only on or off.
    pub brightness: Option<i64>,
    /// The whites it can give, K; none when it has one white only.
    pub whites: Option<(i64, i64)>,
    pub kelvin: Option<i64>,
    /// It can show colours: `color`, or white while there is none.
    pub colors: bool,
    pub color: Option<Rgb>,
    pub reachable: Option<bool>,
}

impl Lamp {
    pub fn state(&self) -> State {
        let mut s = State::new();
        s.insert("on".into(), json!(self.on));
        if let Some(b) = self.brightness {
            s.insert("brightness".into(), json!(b.clamp(0, 100)));
        }
        if let Some((low, high)) = self.whites {
            s.insert("color_temp_min".into(), json!(low));
            s.insert("color_temp_max".into(), json!(high));
            if let Some(k) = self.kelvin {
                s.insert("color_temp".into(), json!(k.clamp(low, high)));
            }
        }
        if self.colors {
            // Always there: a lamp without it is taken for one that has no colours.
            s.insert("color".into(), json!(hex_of(self.color.unwrap_or([255; 3]))));
        }
        if self.colors || self.whites.is_some() {
            s.insert("mode".into(), json!(if self.color.is_some() { "color" } else { "white" }));
        }
        if let Some(r) = self.reachable {
            s.insert("reachable".into(), json!(r));
        }
        s
    }

    /// The lamp once it did what is asked.
    pub fn after(&self, w: &Wanted) -> Lamp {
        let mut l = self.clone();
        l.on = w.on;
        if l.brightness.is_some() {
            // Turned on from nothing: a lamp at 0 % would stay dark.
            l.brightness = w.brightness.or(l.brightness.filter(|b| *b > 0 || !w.on)).or(Some(100));
        }
        if let Some(k) = w.kelvin.filter(|_| l.whites.is_some()) {
            l.kelvin = Some(k);
            l.color = None;
        }
        if let Some(c) = w.color.filter(|_| l.colors) {
            l.color = Some(split(c).0);
        }
        l
    }
}

/// What an action `set` of `light` asks.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Wanted {
    /// A brightness or a colour turns the lamp on by itself.
    pub on: bool,
    pub brightness: Option<i64>,
    pub kelvin: Option<i64>,
    pub color: Option<Rgb>,
    pub fade_ms: Option<u64>,
}

impl Wanted {
    pub fn of(params: &State) -> Result<Wanted> {
        let int = |k: &str| params.get(k).and_then(Value::as_i64);
        let color = match params.get("color").and_then(Value::as_str) {
            Some(hex) => Some(rgb_of(hex).ok_or_else(|| Error::Invalid(format!("not a colour: {hex}")))?),
            None => None,
        };
        let w = Wanted {
            on: params.get("on").and_then(Value::as_bool).unwrap_or(true),
            brightness: int("brightness").map(|b| b.clamp(1, 100)),
            kelvin: int("color_temp"),
            color,
            fade_ms: params.get("transition_ms").and_then(Value::as_u64),
        };
        if params.contains_key("on") || w.brightness.is_some() || w.kelvin.is_some() || w.color.is_some() {
            Ok(w)
        } else {
            Err(Error::Invalid("nothing to set".into()))
        }
    }
}

/// What a lamp that never answers was last asked, over `like`: what it can do.
pub fn remembered(reference: &str, like: &Lamp) -> Lamp {
    let kept = host::store_get(&format!("lamp:{reference}")).and_then(|b| host::Answer { status: 200, headers: vec![], body: b }.json().ok()).unwrap_or(Value::Null);
    Lamp {
        on: kept["on"].as_bool().unwrap_or(false),
        brightness: like.brightness.map(|b| kept["brightness"].as_i64().unwrap_or(b)),
        kelvin: like.whites.and_then(|_| kept["kelvin"].as_i64().or(like.kelvin)),
        color: kept["color"].as_str().and_then(rgb_of).filter(|_| like.colors),
        ..like.clone()
    }
}

pub fn remember(reference: &str, lamp: &Lamp) {
    let kept = json!({"on": lamp.on, "brightness": lamp.brightness, "kelvin": lamp.kelvin, "color": lamp.color.map(hex_of)});
    host::store_set(&format!("lamp:{reference}"), Some(kept.to_string().as_bytes()));
}

/// The address of the form.
pub fn host_of(config: &Value) -> Result<String> {
    let h = config["host"].as_str().map(str::trim).unwrap_or_default();
    if h.is_empty() || !h.chars().all(|c| c.is_ascii_alphanumeric() || matches!(c, '.' | '-')) {
        return Err(Error::Invalid("invalid address".into()));
    }
    Ok(h.to_string())
}

/// A field of a secret (a password, a token), when it is filled.
pub fn secret_of(secret: Option<&Value>, name: &str) -> Option<String> {
    secret?[name].as_str().map(str::trim).filter(|s| !s.is_empty()).map(str::to_string)
}

#[cfg(test)]
mod tests {
    use super::*;
    use breezone_module_sdk::testing;

    fn wanted(v: Value) -> Result<Wanted> {
        Wanted::of(v.as_object().unwrap())
    }

    #[test]
    fn colours() {
        for c in [[255, 0, 0], [0, 255, 0], [0, 0, 255], [255, 128, 0], [12, 200, 90], [255, 255, 255], [0, 0, 0]] {
            let (h, s, v) = hsv_of(c);
            assert_eq!(rgb_from_hsv(h, s, v), c);
            assert_eq!(rgb_of(&hex_of(c)), Some(c));
        }
        assert_eq!(hsv_of([0, 0, 255]).0, 240.0);
        assert_eq!(split([128, 0, 64]), ([255, 0, 128], 50));
        assert_eq!(at([10, 0, 0], 50), [128, 0, 0]);
        assert_eq!((percent(1.0, 255.0), percent(0.0, 255.0), share(1, 100.0), share(50, 254.0), share(0, 255.0)), (1, 0, 1, 127, 0));
        assert_eq!((rgb_of("rouge"), rgb_of("#12345"), rgb_of("éa234")), (None, None, None));
    }

    #[test]
    fn a_lamp_after_an_action() {
        let lamp = Lamp { brightness: Some(0), whites: Some((2700, 6500)), colors: true, ..Lamp::default() };
        let on = lamp.after(&wanted(json!({"on": true})).unwrap());
        assert_eq!((on.on, on.brightness), (true, Some(100)));
        let red = on.after(&wanted(json!({"color": "#800000", "brightness": 30})).unwrap());
        let s = red.state();
        assert_eq!((&s["color"], &s["brightness"], &s["mode"]), (&json!("#ff0000"), &json!(30), &json!("color")));
        let s = red.after(&wanted(json!({"color_temp": 9000})).unwrap()).state();
        assert_eq!((&s["color"], &s["color_temp"], &s["mode"]), (&json!("#ffffff"), &json!(6500), &json!("white")));
        assert!(wanted(json!({"transition_ms": 100})).is_err() && wanted(json!({"color": "x"})).is_err());
    }

    #[test]
    fn a_lamp_that_never_answers() {
        testing::reset();
        let like = Lamp { brightness: Some(100), colors: true, ..Lamp::default() };
        assert!(!remembered("1", &like).on);
        let lamp = like.after(&wanted(json!({"color": "#00ff00", "brightness": 40})).unwrap());
        remember("1", &lamp);
        assert_eq!(remembered("1", &like), lamp);
        assert_eq!(remembered("2", &like).color, None);
    }
}

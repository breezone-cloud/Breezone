//! DLNA / UPnP media renderers of any brand, on the local network, as `async_upnp_client` (Home
//! Assistant) drives them: SOAP on the `AVTransport` and `RenderingControl` services of the
//! description of the device, found by SSDP (its port is anyone's guess).
//!
//! Hardware a module of its own drives better (Sonos, Samsung and LG televisions, Bose, HEOS,
//! MusicCast…) is not offered by the search; it can still be added by its address.

#[cfg(test)]
mod tests;
mod upnp;

use breezone_module_sdk::{device, host, json, module, Described, Driver, Error, Found, Result, State, Value};
use std::cell::RefCell;
use upnp::{Renderer, AV, RC};

const TIMEOUT_MS: u32 = 5_000;
/// How long a renderer may take to be ready to play what it was given.
const READY_TRIES: u32 = 10;
const READY_MS: u32 = 500;

pub struct Dlna {
    /// An address, or that of the description.
    host: String,
    udn: Option<String>,
    unit: RefCell<Option<Renderer>>,
}

fn seconds(hms: &str) -> Option<i64> {
    // "0:03:25.500", "NOT_IMPLEMENTED"
    let parts: Vec<&str> = hms.trim().split(':').collect();
    let [h, m, s] = parts.as_slice() else { return None };
    Some(h.parse::<i64>().ok()? * 3600 + m.parse::<i64>().ok()? * 60 + s.split('.').next()?.parse::<i64>().ok()?)
}

fn hms(s: i64) -> String {
    format!("{}:{:02}:{:02}", s / 3600, s / 60 % 60, s % 60)
}

/// The type of a file, told to renderers that want it before they take it.
fn mime(url: &str) -> &'static str {
    let path = url.split(['?', '#']).next().unwrap_or_default().to_lowercase();
    match path.rsplit('.').next().unwrap_or_default() {
        "flac" => "audio/flac",
        "wav" => "audio/wav",
        "ogg" | "oga" | "opus" => "audio/ogg",
        "m4a" | "mp4" | "aac" => "audio/mp4",
        _ => "audio/mpeg",
    }
}

fn metadata(url: &str, params: &State) -> String {
    let text = |k: &str| params.get(k).and_then(Value::as_str).map(str::trim).filter(|t| !t.is_empty()).map(upnp::escape);
    let tag = |k: &str, open: &str, close: &str| text(k).map(|t| format!("<{open}>{t}</{close}>")).unwrap_or_default();
    format!(
        r#"<DIDL-Lite xmlns="urn:schemas-upnp-org:metadata-1-0/DIDL-Lite/" xmlns:dc="http://purl.org/dc/elements/1.1/" xmlns:upnp="urn:schemas-upnp-org:metadata-1-0/upnp/"><item id="0" parentID="-1" restricted="1"><dc:title>{}</dc:title>{}{}{}<upnp:class>object.item.audioItem.musicTrack</upnp:class><res protocolInfo="http-get:*:{}:*">{}</res></item></DIDL-Lite>"#,
        text("title").unwrap_or_else(|| "Breezone".into()),
        tag("artist", "dc:creator", "dc:creator"),
        tag("artist", "upnp:artist", "upnp:artist"),
        tag("art", "upnp:albumArtURI", "upnp:albumArtURI"),
        mime(url),
        upnp::escape(url)
    )
}

impl Dlna {
    fn renderer(&self) -> Result<Renderer> {
        if let Some(r) = self.unit.borrow().clone() {
            return Ok(r);
        }
        let r = upnp::find(&self.host)?;
        if self.udn.as_ref().is_some_and(|u| *u != r.udn) {
            return Err(Error::Unreachable(format!("another player answers at {}", self.host)));
        }
        *self.unit.borrow_mut() = Some(r.clone());
        Ok(r)
    }

    fn soap(&self, service: &str, action: &str, args: &[(&str, &str)]) -> Result<Vec<(String, String)>> {
        let r = self.renderer()?;
        let answer = r.soap(service, action, args);
        if matches!(answer, Err(Error::Unreachable(_))) {
            // Restarted, it may have changed its port: looked for again at the next call.
            *self.unit.borrow_mut() = None;
        }
        answer
    }

    fn av(&self, action: &str, args: &[(&str, &str)]) -> Result<Vec<(String, String)>> {
        self.soap(AV, action, args)
    }

    fn transport(&self) -> Result<String> {
        Ok(upnp::value(&self.av("GetTransportInfo", &[])?, "CurrentTransportState").unwrap_or_default().to_uppercase())
    }

    /// What it can do now; empty when it does not say.
    fn can(&self) -> String {
        self.av("GetCurrentTransportActions", &[]).ok().and_then(|a| upnp::value(&a, "Actions")).unwrap_or_default().to_lowercase()
    }

    fn play_url(&self, params: &State) -> Result<()> {
        let given = params.get("url").and_then(Value::as_str).unwrap_or_default();
        let url = if given.starts_with('/') { host::lan_url(given)? } else { given.to_string() };
        if !url.starts_with("http://") && !url.starts_with("https://") {
            return Err(Error::Invalid("only http:// addresses are played".into()));
        }
        // Many refuse another file while they play; stopped already, some call it an error.
        if matches!(self.transport()?.as_str(), "PLAYING" | "PAUSED_PLAYBACK" | "TRANSITIONING") {
            let _ = self.av("Stop", &[]);
        }
        self.av("SetAVTransportURI", &[("CurrentURI", &url), ("CurrentURIMetaData", &metadata(&url, params))])?;
        for _ in 0..READY_TRIES {
            if self.transport()? == "PLAYING" {
                return Ok(());
            }
            let can = self.can();
            if can.is_empty() || can.contains("play") {
                break;
            }
            host::wait(READY_MS);
        }
        self.av("Play", &[("Speed", "1")])?;
        Ok(())
    }

    fn set(&self, params: &State) -> Result<()> {
        let r = self.renderer()?;
        if let Some(v) = params.get("volume").and_then(Value::as_i64) {
            let raw = (v.clamp(0, 100) * r.max_volume + 50) / 100;
            self.soap(RC, "SetVolume", &[("Channel", "Master"), ("DesiredVolume", &raw.to_string())])?;
        }
        if let Some(m) = params.get("muted").and_then(Value::as_bool) {
            self.soap(RC, "SetMute", &[("Channel", "Master"), ("DesiredMute", if m { "1" } else { "0" })])?;
        }
        match params.get("playing").and_then(Value::as_bool) {
            Some(true) => drop(self.av("Play", &[("Speed", "1")])?),
            Some(false) => {
                let can = self.can();
                // A live radio cannot be paused.
                if can.is_empty() || can.contains("pause") {
                    self.av("Pause", &[]).or_else(|_| self.av("Stop", &[]))?;
                } else {
                    self.av("Stop", &[])?;
                }
            }
            None => {}
        }
        Ok(())
    }

    fn mode(&self) -> Result<(bool, &'static str)> {
        let mode = upnp::value(&self.av("GetTransportSettings", &[])?, "PlayMode").unwrap_or_default();
        Ok(match mode.as_str() {
            "SHUFFLE" | "RANDOM" => (true, "off"),
            "REPEAT_ONE" => (false, "one"),
            "REPEAT_ALL" => (false, "all"),
            _ => (false, "off"),
        })
    }
}

impl Driver for Dlna {
    fn open(config: Value, _secret: Option<Value>) -> Result<Self> {
        let host_ = config["host"].as_str().map(str::trim).filter(|h| !h.is_empty()).ok_or_else(|| Error::Invalid("the address is required".into()))?;
        Ok(Dlna { host: host_.to_string(), udn: config["device_id"].as_str().filter(|u| !u.is_empty()).map(str::to_string), unit: RefCell::default() })
    }

    fn describe(&self) -> Result<Described> {
        *self.unit.borrow_mut() = None;
        let r = self.renderer()?;
        Ok(Described {
            model: r.title(),
            firmware: None,
            // Kept by Breezone as `device_id`: as `open` and the search know it.
            identity: (!r.udn.is_empty()).then_some(r.udn),
            devices: vec![device("player", "speaker", &["media.player@1"], r.name)],
        })
    }

    fn read(&self) -> Result<Vec<(String, State)>> {
        let r = self.renderer()?;
        let state = self.transport()?;
        let mut s = State::new();
        s.insert("playing".into(), json!(matches!(state.as_str(), "PLAYING" | "TRANSITIONING")));
        // A renderer without a volume of its own (a player wired to an amplifier) is at full.
        let volume = self.soap(RC, "GetVolume", &[("Channel", "Master")]).ok().and_then(|a| upnp::value(&a, "CurrentVolume")?.parse::<i64>().ok());
        s.insert("volume".into(), json!(volume.map_or(100, |v| (v * 100 + r.max_volume / 2) / r.max_volume).clamp(0, 100)));
        if let Some(m) = self.soap(RC, "GetMute", &[("Channel", "Master")]).ok().and_then(|a| upnp::value(&a, "CurrentMute")) {
            s.insert("muted".into(), json!(matches!(m.to_lowercase().as_str(), "1" | "true" | "yes")));
        }
        if !matches!(state.as_str(), "STOPPED" | "NO_MEDIA_PRESENT") {
            if let Ok(p) = self.av("GetPositionInfo", &[]) {
                s.extend(upnp::track(&upnp::value(&p, "TrackMetaData").unwrap_or_default(), &r.location));
                if let Some(d) = upnp::value(&p, "TrackDuration").and_then(|d| seconds(&d)).filter(|d| *d > 0) {
                    s.insert("track_duration".into(), json!(d));
                }
                if let Some(at) = upnp::value(&p, "RelTime").and_then(|t| seconds(&t)) {
                    s.insert("track_position".into(), json!(at));
                }
            }
            if let Ok((shuffle, repeat)) = self.mode() {
                s.insert("shuffle".into(), json!(shuffle));
                s.insert("repeat".into(), json!(repeat));
            }
        }
        Ok(vec![("player".into(), s)])
    }

    fn act(&self, reference: &str, trait_name: &str, action: &str, params: &State) -> Result<()> {
        if trait_name != "media.player" {
            return Err(Error::Unsupported(format!("{reference}: {trait_name}.{action}")));
        }
        match action {
            "set" => self.set(params)?,
            "next" => drop(self.av("Next", &[])?),
            "previous" => drop(self.av("Previous", &[])?),
            "seek" => {
                let at = params.get("position").and_then(Value::as_i64).unwrap_or(0).max(0);
                self.av("Seek", &[("Unit", "REL_TIME"), ("Target", &hms(at))])?;
            }
            "play_mode" => {
                // One mode for both: what is not asked is kept, shuffling first.
                let (shuffle, repeat) = self.mode().unwrap_or((false, "off"));
                let asked = params.get("shuffle").and_then(Value::as_bool);
                let repeat_asked = params.get("repeat").and_then(Value::as_str);
                let shuffle = asked.unwrap_or(shuffle && repeat_asked.is_none_or(|r| r == "off"));
                let mode = match (shuffle, repeat_asked.unwrap_or(repeat)) {
                    (true, _) => "SHUFFLE",
                    (_, "one") => "REPEAT_ONE",
                    (_, "all") => "REPEAT_ALL",
                    _ => "NORMAL",
                };
                self.av("SetPlayMode", &[("NewPlayMode", mode)])?;
            }
            "play_url" => self.play_url(params)?,
            _ => return Err(Error::Unsupported(format!("DLNA: {action}"))),
        }
        host::changed();
        Ok(())
    }

    fn identify(host_: &str, announced: Option<&Value>) -> Option<Found> {
        let reply = announced?["udp"]["reply"].as_str()?;
        let r = upnp::describe(&upnp::location(&upnp::unhex(reply)?, host_)?).ok()?;
        if r.driven_elsewhere() {
            return None;
        }
        // Its description is kept as its address: SSDP may not answer one that asks alone.
        Some(Found { model: format!("{} · {}", r.title(), r.name), device_id: Some(r.udn.clone()), host: Some(r.location), ..Found::default() })
    }

    fn diagnostic(&self) -> Result<Value> {
        let r = self.renderer()?;
        Ok(json!({"manufacturer": r.maker, "model": r.model, "max_volume": r.max_volume, "transport": self.transport()?, "actions": self.can()}))
    }
}

module!(Dlna);

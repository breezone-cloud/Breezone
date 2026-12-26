//! What routines, timers and automations ask of the devices, written once: an action of a trait of
//! a device (held for a moment when `for_ms` is set, see `pulse`), and the same action on every
//! device of a type in a room or anywhere. Their JSON is the one each of them stored before.

use crate::automations::Context;
use crate::devices::{self, ActionInput, DeviceView};
use crate::error::{ApiError, ApiResult};
use crate::hub::ZoneCommand;
use crate::AppState;
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};

/// An action of a trait of a device, as `POST /api/devices/{id}/actions` takes it.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct DeviceCommand {
    pub device_id: i64,
    #[serde(rename = "trait")]
    pub trait_name: String,
    pub action: String,
    #[serde(default)]
    pub params: Map<String, Value>,
    /// A light set for that many milliseconds only (50 … 3 600 000), then put back.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub for_ms: Option<i64>,
    /// What the light does after `for_ms`: back as it was (default) or off.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub then: Option<crate::pulse::Then>,
}

impl DeviceCommand {
    pub fn input(&self) -> ActionInput {
        ActionInput { trait_name: self.trait_name.clone(), action: self.action.clone(), params: self.params.clone() }
    }

    /// A device there is, an action of one of its traits with valid parameters, a pulse it can do.
    pub fn check(&self, devices: &[DeviceView]) -> ApiResult<()> {
        crate::pulse::check(&self.trait_name, &self.action, self.for_ms, self.then)?;
        let view = devices.iter().find(|v| v.id == self.device_id).ok_or_else(unknown_device)?;
        check_action(view, &self.input())
    }

    /// Drives the device now, the rights of `actor` checked by the caller.
    pub async fn run(&self, state: &AppState, actor: &str) -> ApiResult<()> {
        match self.for_ms {
            Some(ms) => crate::pulse::act(state, self.device_id, &self.input(), ms, self.then.unwrap_or_default(), actor).await,
            None => devices::act(state, self.device_id, &self.input(), actor).await,
        }
    }

    /// Like [`Self::run`], for a scene: a device kept on stays on.
    pub async fn run_unless_kept(&self, state: &AppState, actor: &str) -> ApiResult<()> {
        match self.for_ms {
            Some(ms) => crate::pulse::act(state, self.device_id, &self.input(), ms, self.then.unwrap_or_default(), actor).await,
            None => devices::act_unless_kept(state, self.device_id, &self.input(), actor).await,
        }
    }
}

/// The same action on every device of a module of a type, in a room or anywhere ("les volets du
/// salon"): found when it runs, so that a device added later follows.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct GroupCommand {
    /// See `devices::TYPES`.
    pub device_type: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub room_id: Option<i64>,
    #[serde(rename = "trait")]
    pub trait_name: String,
    pub action: String,
    #[serde(default)]
    pub params: Map<String, Value>,
}

impl GroupCommand {
    pub fn input(&self) -> ActionInput {
        ActionInput { trait_name: self.trait_name.clone(), action: self.action.clone(), params: self.params.clone() }
    }

    /// Its devices now.
    pub fn members<'a>(&self, ctx: &'a Context) -> Vec<&'a DeviceView> {
        ctx.members(&self.device_type, self.room_id, &self.trait_name)
    }

    /// A known type and room, at least one device, and an action every one of them can do.
    pub fn check(&self, ctx: &Context) -> ApiResult<()> {
        if !devices::TYPES.contains(&self.device_type.as_str()) {
            return Err(ApiError::bad_request("unknown device type"));
        }
        if self.room_id.is_some_and(|r| !ctx.rooms.contains_key(&r)) {
            return Err(ApiError::bad_request(crate::text!("pièce introuvable", "unknown room", "estancia desconocida")));
        }
        let members = self.members(ctx);
        if members.is_empty() {
            return Err(empty_group());
        }
        let input = self.input();
        members.into_iter().try_for_each(|d| check_action(d, &input))
    }

    /// Drives each of its devices `allowed` lets through, even after one fails: one result per
    /// device. A device kept on stays on.
    pub async fn run(&self, state: &AppState, ctx: &Context, actor: &str, allowed: impl Fn(&DeviceView) -> bool) -> Vec<ApiResult<()>> {
        let input = self.input();
        let members: Vec<i64> = self.members(ctx).iter().filter(|d| allowed(d)).map(|d| d.id).collect();
        if members.is_empty() {
            return vec![Err(empty_group())];
        }
        let mut out = Vec::with_capacity(members.len());
        for id in members {
            out.push(devices::act_unless_kept(state, id, &input, actor).await);
        }
        out
    }
}

/// An action of one of the device's traits, with valid parameters; a zone has to change something.
pub fn check_action(view: &DeviceView, input: &ActionInput) -> ApiResult<()> {
    devices::check_action(view, input)?;
    if (input.trait_name.as_str(), input.action.as_str()) == ("climate.zone", "set") && ZoneCommand::from_value_strict(Value::Object(input.params.clone()))?.is_empty() {
        return Err(ApiError::bad_request("every action must change at least one setting"));
    }
    // An announcement kept without its text would only fail once run. Elsewhere an empty text may
    // mean something (the colour of a track given back to its deck).
    let action = view.trait_def(&input.trait_name).and_then(|t| t.action(&input.action));
    let empty = |name: &str| input.params.get(name).and_then(Value::as_str).is_some_and(|s| s.trim().is_empty());
    if input.trait_name.starts_with("voice.") && action.is_some_and(|a| a.params.iter().any(|p| !p.optional && empty(&p.name))) {
        return Err(ApiError::bad_request(crate::text!("il manque un texte dans une action", "a text is missing in an action", "falta un texto en una acción")));
    }
    Ok(())
}

fn unknown_device() -> ApiError {
    ApiError::bad_request(crate::text!("appareil introuvable", "unknown device", "dispositivo desconocido"))
}

pub fn empty_group() -> ApiError {
    ApiError::bad_request(crate::text!("aucun appareil dans ce groupe", "no device in this group", "ningún dispositivo en este grupo"))
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn reads_and_writes_the_json_stored_before() {
        let stored = json!({"device_id": 7, "trait": "light", "action": "set", "params": {"on": true}, "for_ms": 500});
        let c: DeviceCommand = serde_json::from_value(stored.clone()).unwrap();
        assert_eq!((c.device_id, c.trait_name.as_str(), c.for_ms), (7, "light", Some(500)));
        assert_eq!(serde_json::to_value(&c).unwrap(), stored);
        let bare: DeviceCommand = serde_json::from_value(json!({"device_id": 7, "trait": "light", "action": "set"})).unwrap();
        assert_eq!(serde_json::to_value(&bare).unwrap(), json!({"device_id": 7, "trait": "light", "action": "set", "params": {}}));

        let group = json!({"device_type": "shutter", "room_id": 2, "trait": "cover.position", "action": "set", "params": {"position": 0}});
        let g: GroupCommand = serde_json::from_value(group.clone()).unwrap();
        assert_eq!(serde_json::to_value(&g).unwrap(), group);
    }

    #[test]
    fn an_announcement_is_not_kept_without_its_text() {
        let view: DeviceView = DeviceView { kind: "speaker".into(), traits: vec!["voice.speech@1".into()], ..crate::automations::test_device(1) };
        let say = |text: &str| check_action(&view, &serde_json::from_value(json!({"trait": "voice.speech", "action": "say", "params": {"text": text}})).unwrap());
        assert!(say("Le linge est prêt").is_ok() && say("  ").is_err());

        let deck: DeviceView = DeviceView { kind: "speaker".into(), traits: vec!["audio.deck@1".into()], ..crate::automations::test_device(1) };
        let own_color = json!({"trait": "audio.deck", "action": "set_track_color", "params": {"title": "So What", "color": ""}});
        assert!(check_action(&deck, &serde_json::from_value(own_color).unwrap()).is_ok());
    }
}

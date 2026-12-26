//! Comfort profiles: what the heating and the air conditioning of the home are set to.
//!
//! A **profile** ("Confort", "Éco", "Absent") gives the zones and the air conditioners a setpoint
//! for the heat and one for the cold (or switches them off), the pilot-wire heaters a mode, and may
//! give a room something else or leave it alone. It keeps the mode of the zones, unless it says
//! which one it wants. **When** a profile applies is up to the automations and the scenes: the step
//! "follow a comfort profile" ([`ComfortCommand`]) names one, or the one the automations plan at
//! that hour.
//!
//! What is off stays off, unless a profile switched it off (`comfort_off`). A heater on its own
//! schedule is left to it, as a charger on that of its app.

use crate::automations::plan::{self, Effect, RealTariff, Segment, Subject, World};
use crate::automations::{Automation, Context};
use crate::db::{self, AutomationRow, ComfortProfileRow};
use crate::devices::{self, ActionInput, DeviceView};
use crate::error::{ApiError, ApiResult};
use crate::i18n::Text;
use crate::price::DayColor;
use crate::routines::RoutineAction;
use crate::AppState;
use chrono::{Duration, NaiveDate, TimeZone};
use serde::{Deserialize, Serialize};
use serde_json::{json, Map, Value};
use std::collections::{HashMap, HashSet};

pub const MAX_PROFILES: usize = 20;
pub const HEATER: &str = "climate.heater";
pub const ZONE: &str = "climate.zone";
/// The modes a profile may give a pilot-wire heater.
const HEATER_MODES: [&str; 6] = ["comfort", "comfort_1", "comfort_2", "eco", "frost", "off"];
/// The setpoints a profile may give (°C); a zone keeps within its own.
const MIN: f64 = 5.0;
const MAX: f64 = 35.0;
/// A device a profile has just switched off may still tell it is on for that long (seconds).
const SETTLE: i64 = 120;

/// Heat, or cold.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Season {
    Heat,
    Cool,
}

impl Season {
    fn mode(self) -> &'static str {
        match self {
            Self::Heat => "heating",
            Self::Cool => "cooling",
        }
    }
}

/// A setpoint (°C), or `"off"`.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Level {
    Setpoint(f64),
    Off,
}

impl Serialize for Level {
    fn serialize<S: serde::Serializer>(&self, s: S) -> Result<S::Ok, S::Error> {
        match self {
            Self::Setpoint(v) => s.serialize_f64(*v),
            Self::Off => s.serialize_str("off"),
        }
    }
}

impl<'de> Deserialize<'de> for Level {
    fn deserialize<D: serde::Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        let v = Value::deserialize(d)?;
        match (v.as_f64(), v.as_str()) {
            (Some(t), _) => Ok(Self::Setpoint(t)),
            (_, Some("off")) => Ok(Self::Off),
            _ => Err(serde::de::Error::custom("a setpoint, or \"off\"")),
        }
    }
}

/// What a room has instead of the rest of the home.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct RoomSettings {
    pub room_id: i64,
    /// The profile changes nothing there.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub leave: bool,
    /// As the rest of the home without.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub heat: Option<Level>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub cool: Option<Level>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub heater: Option<String>,
}

/// What a profile sets (`None`: left as it is).
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct Settings {
    /// The mode of the zones and the air conditioners.
    #[serde(default)]
    pub mode: Option<Season>,
    /// Of what heats.
    #[serde(default)]
    pub heat: Option<Level>,
    /// Of what cools.
    #[serde(default)]
    pub cool: Option<Level>,
    /// The mode of the pilot-wire heaters.
    #[serde(default)]
    pub heater: Option<String>,
    #[serde(default)]
    pub rooms: Vec<RoomSettings>,
}

/// A profile as it is written.
#[derive(Debug, Clone, PartialEq, Deserialize)]
pub struct ProfileInput {
    pub name: String,
    #[serde(default)]
    pub color: Option<String>,
    #[serde(flatten)]
    pub settings: Settings,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Profile {
    pub id: i64,
    pub name: String,
    pub color: Option<String>,
    #[serde(flatten)]
    pub settings: Settings,
}

impl Profile {
    /// `None` for a row this version cannot read.
    pub fn of(row: ComfortProfileRow) -> Option<Self> {
        Some(Self { settings: serde_json::from_str(&row.definition).ok()?, id: row.id, name: row.name, color: row.color })
    }
}

pub fn validate(p: &ProfileInput) -> ApiResult<()> {
    let bad = |t: Text| Err(ApiError::bad_request(t));
    let n = p.name.trim().chars().count();
    if n == 0 || n > 60 {
        return bad(crate::text!("nom de 1 à 60 caractères", "a name of 1 to 60 characters", "nombre de 1 a 60 caracteres"));
    }
    if p.color.as_deref().is_some_and(|c| c.len() > 20) {
        return bad(Text::plain("color: 20 characters at most"));
    }
    let s = &p.settings;
    let level = |l: &Option<Level>| !matches!(l, Some(Level::Setpoint(t)) if !(MIN..=MAX).contains(t));
    let heater = |h: &Option<String>| h.as_deref().is_none_or(|h| HEATER_MODES.contains(&h));
    if !level(&s.heat) || !level(&s.cool) || !s.rooms.iter().all(|r| level(&r.heat) && level(&r.cool)) {
        return bad(crate::text!("température de {0} à {1} °C", "temperature from {0} to {1} °C", "temperatura de {0} a {1} °C", MIN, MAX));
    }
    if !heater(&s.heater) || !s.rooms.iter().all(|r| heater(&r.heater)) {
        return bad(crate::text!("mode de radiateur inconnu", "unknown heater mode", "modo de radiador desconocido"));
    }
    let rooms: HashSet<i64> = s.rooms.iter().map(|r| r.room_id).collect();
    if rooms.len() != s.rooms.len() {
        return bad(crate::text!("une exception par pièce au plus", "one exception per room at most", "una excepción por estancia como máximo"));
    }
    if s.mode.is_none() && s.heat.is_none() && s.cool.is_none() && s.heater.is_none() && s.rooms.iter().all(|r| r.heat.is_none() && r.cool.is_none() && r.heater.is_none()) {
        return bad(crate::text!("ce profil ne règle rien", "this profile sets nothing", "este perfil no ajusta nada"));
    }
    Ok(())
}

/// Follow a comfort profile: a step of an automation, an action of a scene.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct ComfortCommand {
    /// `None`: the one the automations plan at this hour, device by device.
    #[serde(default)]
    pub profile_id: Option<i64>,
    /// `None`: the whole home.
    #[serde(default)]
    pub room_id: Option<i64>,
}

impl ComfortCommand {
    /// A profile and a room there, and something to drive.
    pub fn check(&self, ctx: &Context) -> ApiResult<()> {
        if self.profile_id.is_some_and(|id| !ctx.comfort.profiles.contains_key(&id)) {
            return Err(unknown_profile());
        }
        if self.room_id.is_some_and(|r| !ctx.rooms.contains_key(&r)) {
            return Err(ApiError::bad_request(crate::text!("pièce introuvable", "unknown room", "estancia desconocida")));
        }
        if ctx.comfort_members(self.room_id).is_empty() {
            return Err(nothing_to_drive());
        }
        Ok(())
    }
}

pub fn unknown_profile() -> ApiError {
    ApiError::bad_request(crate::text!("profil de confort introuvable", "unknown comfort profile", "perfil de confort desconocido"))
}

pub fn nothing_to_drive() -> ApiError {
    ApiError::bad_request(crate::text!("ni chauffage ni climatisation ici", "no heating nor air conditioning here", "ni calefacción ni climatización aquí"))
}

/// What a zone of an Airzone installation accepts.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Limits {
    pub min: Option<f64>,
    pub max: Option<f64>,
    /// The modes of its system (empty: not told).
    pub modes: Vec<String>,
    pub double: bool,
    pub fahrenheit: bool,
}

/// What the comfort profiles need of the home.
#[derive(Debug, Clone, Default)]
pub struct Comfort {
    pub profiles: HashMap<i64, Profile>,
    pub limits: HashMap<i64, Limits>,
    /// Switched off by a profile.
    pub off: HashSet<i64>,
    /// The mode chosen for a heater load shedding or an open window holds.
    pub chosen: HashMap<i64, String>,
}

impl Comfort {
    pub async fn load(state: &AppState, devices: &[DeviceView], installations: &[crate::hub::InstallationView]) -> ApiResult<Self> {
        let mut limits = HashMap::new();
        for z in installations.iter().flat_map(|i| &i.zones) {
            let at = |d: &&DeviceView| d.installation_id == Some(z.installation_id) && d.reference["system_id"] == z.system_id && d.reference["zone_id"] == z.zone_id;
            if let Some(d) = devices.iter().find(at) {
                let modes = z.modes.iter().filter_map(|m| json!(m).as_str().map(String::from)).collect();
                limits.insert(d.id, Limits { min: z.min_temp, max: z.max_temp, modes, double: z.double_setpoint, fahrenheit: z.units == "fahrenheit" });
            }
        }
        Ok(Self {
            profiles: profiles(&state.db).await?.into_iter().map(|p| (p.id, p)).collect(),
            limits,
            off: db::comfort_off(&state.db).await?.into_iter().map(|(id, _)| id).collect(),
            chosen: state.shedding.engine().await.holds.into_iter().map(|(id, h)| (id, h.chosen)).collect(),
        })
    }
}

pub async fn profiles(db: &db::Db) -> sqlx::Result<Vec<Profile>> {
    Ok(db::list_comfort_profiles(db).await?.into_iter().filter_map(Profile::of).collect())
}

// ---------------------------------------------------------------------------------------
// What a profile does to a device
// ---------------------------------------------------------------------------------------

/// What a profile does to a device now.
#[derive(Debug, Clone, PartialEq)]
pub enum Decision {
    Send {
        trait_name: &'static str,
        params: Map<String, Value>,
        /// Off because of the profile (true), or no longer (false).
        off: bool,
    },
    /// A heater on its own schedule: left to it.
    Schedule,
    /// Off, and not by a profile: left off.
    Asleep,
    /// The profile says nothing for it.
    Nothing,
}

fn params(pairs: Vec<(&str, Value)>) -> Map<String, Value> {
    pairs.into_iter().map(|(k, v)| (k.to_string(), v)).collect()
}

/// The mode of a profile among those the heater has: one that heats less rather than more.
fn heater_mode(wanted: &str, state: &Value) -> Option<String> {
    let modes: Vec<&str> = state.get("modes").and_then(Value::as_array).map(|m| m.iter().filter_map(Value::as_str).collect()).unwrap_or_default();
    let order: &[&str] = match wanted {
        "comfort_1" => &["comfort_1", "comfort"],
        "comfort_2" => &["comfort_2", "comfort_1", "eco"],
        "frost" => &["frost", "eco"],
        "off" => &["off", "frost"],
        other => return (modes.is_empty() || modes.contains(&other)).then(|| other.to_string()),
    };
    order.iter().find(|m| modes.is_empty() || modes.contains(m)).map(|m| (*m).to_string())
}

/// What `profile` does to `d`, as it is now.
pub fn decide(comfort: &Comfort, profile: &Profile, d: &DeviceView) -> Decision {
    let s = &profile.settings;
    let room = d.room_id.and_then(|r| s.rooms.iter().find(|x| x.room_id == r));
    if room.is_some_and(|r| r.leave) {
        return Decision::Nothing;
    }
    let by_profile = comfort.off.contains(&d.id);
    if d.trait_version(HEATER).is_some() {
        let Some(mode) = room.and_then(|r| r.heater.as_deref()).or(s.heater.as_deref()).and_then(|m| heater_mode(m, &d.state)) else { return Decision::Nothing };
        let now = comfort.chosen.get(&d.id).map(String::as_str).or_else(|| d.state.get("mode").and_then(Value::as_str));
        return match now {
            Some("schedule") => Decision::Schedule,
            Some("off") if !by_profile => Decision::Asleep,
            _ => Decision::Send { trait_name: HEATER, off: mode == "off", params: params(vec![("mode", json!(mode))]) },
        };
    }
    let (heat, cool) = (room.and_then(|r| r.heat).or(s.heat), room.and_then(|r| r.cool).or(s.cool));
    let on = d.state.get("on").and_then(Value::as_bool).unwrap_or(false);
    if !on && !by_profile {
        return Decision::Asleep;
    }
    let limits = comfort.limits.get(&d.id).cloned().unwrap_or_default();
    let now = d.state.get("mode").and_then(Value::as_str);
    // A zone without a mode only heats; one whose system does not have the mode keeps its own.
    let wanted = s.mode.map(Season::mode).filter(|m| now.is_some_and(|n| n != *m) && (limits.modes.is_empty() || limits.modes.iter().any(|x| x == m)));
    let has = |k: &str| d.state.get(k).is_some_and(|v| !v.is_null());
    let double = if limits.modes.is_empty() { has("heat_setpoint") && has("cool_setpoint") } else { limits.double };
    let sides: Vec<(&str, Option<Level>)> = match wanted.or(now) {
        None | Some("heating" | "aux_heating") => vec![(if double { "heat_setpoint" } else { "setpoint" }, heat)],
        Some("cooling") => vec![(if double { "cool_setpoint" } else { "setpoint" }, cool)],
        // One setpoint for the heat and the cold: a profile has two, none is the right one.
        Some("auto") if double => vec![("heat_setpoint", heat), ("cool_setpoint", cool)],
        Some(_) => vec![],
    };
    if !sides.is_empty() && sides.iter().all(|(_, l)| *l == Some(Level::Off)) {
        return Decision::Send { trait_name: ZONE, params: params(vec![("on", json!(false))]), off: true };
    }
    let mut out = vec![];
    for (key, level) in sides {
        if let Some(Level::Setpoint(t)) = level {
            let t = if limits.fahrenheit { t * 9.0 / 5.0 + 32.0 } else { t };
            let t = t.min(limits.max.unwrap_or(f64::MAX)).max(limits.min.unwrap_or(f64::MIN));
            out.push((key, json!((t * 10.0).round() / 10.0)));
        }
    }
    if let Some(m) = wanted {
        out.push(("mode", json!(m)));
    }
    if !on && !out.is_empty() {
        out.push(("on", json!(true)));
    }
    if out.is_empty() {
        return Decision::Nothing;
    }
    Decision::Send { trait_name: ZONE, params: params(out), off: false }
}

/// Keeps who switched the device off, once a decision is applied.
pub async fn remember(db: &db::Db, device_id: i64, off: bool, known: bool) -> sqlx::Result<()> {
    if off || known {
        db::set_comfort_off(db, device_id, off).await?;
    }
    Ok(())
}

/// Forgets the devices a profile switched off that are on again (by hand, by another automation):
/// switched off again since, they are left off.
pub async fn forget_switched_on(state: &AppState) -> ApiResult<()> {
    let marked = db::comfort_off(&state.db).await?;
    if marked.is_empty() {
        return Ok(());
    }
    let devices = devices::list(state).await?;
    let chosen = state.shedding.engine().await.holds;
    for (id, _) in marked.into_iter().filter(|(_, at)| db::now() - at > SETTLE) {
        let on = devices.iter().find(|d| d.id == id && d.available).is_some_and(|d| {
            let mode = chosen.get(&id).map(|h| h.chosen.as_str()).or_else(|| d.state.get("mode").and_then(Value::as_str));
            if d.trait_version(HEATER).is_some() {
                mode.is_some_and(|m| m != "off")
            } else {
                d.state.get("on").and_then(Value::as_bool) == Some(true)
            }
        });
        if on {
            db::set_comfort_off(&state.db, id, false).await?;
        }
    }
    Ok(())
}

/// The profile each device gets from a command (absent: none planned for it).
pub async fn resolve(state: &AppState, ctx: &Context, cmd: ComfortCommand) -> ApiResult<Vec<(i64, Option<Profile>)>> {
    let ids: Vec<i64> = ctx.comfort_members(cmd.room_id).iter().map(|d| d.id).collect();
    if let Some(id) = cmd.profile_id {
        let p = ctx.comfort.profiles.get(&id).ok_or_else(unknown_profile)?;
        return Ok(ids.into_iter().map(|d| (d, Some(p.clone()))).collect());
    }
    let outlook = Outlook::load(state, 1).await?;
    Ok(ids
        .into_iter()
        .map(|id| {
            let planned = ctx.device(id).and_then(|d| outlook.planned(d, ctx.now)).and_then(|p| ctx.comfort.profiles.get(&p).cloned());
            (id, planned)
        })
        .collect())
}

/// Sends a decision to a device; a heater held by load shedding or an open window gets its mode
/// when it is let go.
pub async fn send(state: &AppState, d: &DeviceView, trait_name: &str, params: &Map<String, Value>, actor: &str) -> ApiResult<()> {
    if hold(state, d.id, trait_name, params).await {
        return Ok(());
    }
    devices::apply(state, d, &ActionInput { trait_name: trait_name.into(), action: "set".into(), params: params.clone() }, actor).await
}

/// The heater is held: its mode is kept for when it is let go.
pub async fn hold(state: &AppState, device_id: i64, trait_name: &str, params: &Map<String, Value>) -> bool {
    match params.get("mode").and_then(Value::as_str) {
        Some(mode) if trait_name == HEATER => state.shedding.choose(state, device_id, mode).await,
        _ => false,
    }
}

/// A zone or a heater of this home, which a profile sets (`elsewhere`: an installation another
/// Breezone server shares).
pub fn drives(d: &DeviceView, elsewhere: impl Fn(i64) -> bool) -> bool {
    d.node_id.is_none() && !d.installation_id.is_some_and(elsewhere) && (d.trait_version(ZONE).is_some() || d.trait_version(HEATER).is_some())
}

/// Applies a command now (a scene, the menu of the climate page), to the devices `allowed` lets
/// through; one result per device driven.
pub async fn run(state: &AppState, cmd: ComfortCommand, actor: &str, allowed: impl Fn(&DeviceView) -> bool) -> ApiResult<Vec<(i64, ApiResult<()>)>> {
    let ctx = Context::load(state).await?;
    let mut out = vec![];
    for (id, profile) in resolve(state, &ctx, cmd).await? {
        let (Some(d), Some(p)) = (ctx.device(id).filter(|d| allowed(d)), profile) else { continue };
        if let Decision::Send { trait_name, params, off } = decide(&ctx.comfort, &p, d) {
            let r = send(state, d, trait_name, &params, actor).await;
            if r.is_ok() {
                remember(&state.db, id, off, ctx.comfort.off.contains(&id)).await?;
            }
            out.push((id, r));
        }
    }
    Ok(out)
}

// ---------------------------------------------------------------------------------------
// What the automations plan
// ---------------------------------------------------------------------------------------

/// How far back a rule may have set what still holds: a week, for those of some days only.
pub const BACK: i64 = 7 * 24 * 3600;

/// The enabled automations and what they are played with: the tariff, the sun, the scenes.
pub struct Outlook {
    pub rules: Vec<(AutomationRow, Automation)>,
    pub scenes: HashMap<i64, Vec<RoutineAction>>,
    pub colors: HashMap<NaiveDate, DayColor>,
    pub today: NaiveDate,
    pub tz: chrono_tz::Tz,
    tariffs: crate::price::Tariffs,
    coords: Option<(f64, f64)>,
}

impl Outlook {
    pub async fn load(state: &AppState, days: i64) -> ApiResult<Self> {
        let tz = state.cfg.timezone;
        let today = crate::rollup::local_day(db::now(), tz);
        Ok(Self {
            rules: db::list_automations(&state.db).await?.into_iter().filter_map(|row| Automation::of(&row).map(|r| (row, r))).collect(),
            scenes: db::list_routines(&state.db)
                .await?
                .iter()
                .map(|r| {
                    let v = crate::routines::to_view(r);
                    (v.id, v.actions)
                })
                .collect(),
            colors: crate::tempo::colors(&state.db, today - Duration::seconds(BACK), today + Duration::days(days)).await?,
            today,
            tz,
            tariffs: crate::api::tariffs_of_home(state).await?,
            coords: state.weather.place(None).await.map(|p| (p.lat, p.lon)),
        })
    }

    pub fn midnight(&self, day: NaiveDate) -> i64 {
        self.tz.from_local_datetime(&day.and_time(chrono::NaiveTime::MIN)).earliest().map_or(0, |t| t.timestamp())
    }

    /// The device as the plan looks at it.
    pub fn subject(&self, d: &DeviceView) -> Subject<'_> {
        Subject::Climate(plan::Climate {
            device_id: d.id,
            room_id: d.room_id,
            zone: d.installation_id.and_then(|i| Some((i, d.reference["system_id"].as_i64()?, d.reference["zone_id"].as_i64()?))),
            traits: [ZONE, HEATER].into_iter().filter(|t| d.trait_version(t).is_some()).collect(),
            scenes: &self.scenes,
        })
    }

    /// The whole home, whatever its rooms.
    pub fn home(&self) -> Subject<'_> {
        Subject::Climate(plan::Climate { device_id: 0, room_id: None, zone: None, traits: vec![], scenes: &self.scenes })
    }

    /// What the enabled rules tell it over a stretch of time.
    pub fn segments(&self, subject: &Subject<'_>, from: i64, until: i64) -> Vec<Segment> {
        let color = |d: NaiveDate| self.colors.get(&d).copied();
        let real = RealTariff { tariffs: &self.tariffs, colors: &color, tz: self.tz };
        let world = World { tz: self.tz, coords: self.coords, tariff: &real, real: true, back: BACK };
        let rules: Vec<(i64, &Automation)> = self.rules.iter().filter(|(row, r)| row.enabled && plan::drives(r, subject)).map(|(row, r)| (row.id, r)).collect();
        plan::segments(&world, &rules, subject, from, until).0
    }

    /// The profile the automations plan for a device at `at`.
    fn planned(&self, d: &DeviceView, at: i64) -> Option<i64> {
        let segments = self.segments(&self.subject(d), at, at + 1);
        segments.first().and_then(|s| match s.effect {
            Some(Effect::Comfort { profile_id }) => Some(profile_id),
            _ => None,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn device(id: i64, kind: &str, room_id: Option<i64>, state: Value) -> DeviceView {
        DeviceView { kind: kind.into(), traits: vec![format!("{kind}@1")], installation_id: None, source_id: Some(1), room_id, state, ..crate::automations::test_device(id) }
    }

    fn profile(settings: Value) -> Profile {
        Profile { id: 1, name: "Éco".into(), color: None, settings: serde_json::from_value(settings).unwrap() }
    }

    fn sent(d: Decision) -> Value {
        match d {
            Decision::Send { params, .. } => Value::Object(params),
            other => panic!("{other:?}"),
        }
    }

    #[test]
    fn a_profile_keeps_the_mode_and_gives_its_setpoint() {
        let eco = profile(json!({"heat": 17, "cool": 27, "heater": "eco"}));
        let c = Comfort::default();
        let zone = |mode: &str| device(1, ZONE, None, json!({"on": true, "mode": mode, "setpoint": 21}));
        assert_eq!(sent(decide(&c, &eco, &zone("heating"))), json!({"setpoint": 17.0}));
        assert_eq!(sent(decide(&c, &eco, &zone("cooling"))), json!({"setpoint": 27.0}));
        assert_eq!(decide(&c, &eco, &zone("fan")), Decision::Nothing);
        assert_eq!(decide(&c, &eco, &zone("auto")), Decision::Nothing, "one setpoint for both");
        let double = device(1, ZONE, None, json!({"on": true, "mode": "auto", "heat_setpoint": 20, "cool_setpoint": 25}));
        assert_eq!(sent(decide(&c, &eco, &double)), json!({"heat_setpoint": 17.0, "cool_setpoint": 27.0}));
        assert_eq!(sent(decide(&c, &eco, &device(1, ZONE, None, json!({"on": true, "setpoint": 21})))), json!({"setpoint": 17.0}), "a thermostat without a mode heats");
    }

    #[test]
    fn a_profile_changes_the_mode_when_it_says_so_and_the_system_has_it() {
        let winter = profile(json!({"mode": "heat", "heat": 20, "cool": 25}));
        let zone = device(1, ZONE, None, json!({"on": true, "mode": "cooling", "setpoint": 25}));
        assert_eq!(sent(decide(&Comfort::default(), &winter, &zone)), json!({"setpoint": 20.0, "mode": "heating"}));
        let cold_only = Comfort { limits: HashMap::from([(1, Limits { modes: vec!["cooling".into()], ..Default::default() })]), ..Default::default() };
        assert_eq!(sent(decide(&cold_only, &winter, &zone)), json!({"setpoint": 25.0}));
    }

    #[test]
    fn what_is_off_stays_off_unless_a_profile_switched_it_off() {
        let comfort = profile(json!({"heat": 20, "cool": 25, "heater": "comfort"}));
        let off = device(1, ZONE, None, json!({"on": false, "mode": "cooling", "setpoint": 27}));
        let heater = device(2, HEATER, None, json!({"mode": "off"}));
        let mut c = Comfort::default();
        assert_eq!(decide(&c, &comfort, &off), Decision::Asleep);
        assert_eq!(decide(&c, &comfort, &heater), Decision::Asleep);
        c.off = HashSet::from([1, 2]);
        assert_eq!(sent(decide(&c, &comfort, &off)), json!({"setpoint": 25.0, "on": true}));
        assert_eq!(sent(decide(&c, &comfort, &heater)), json!({"mode": "comfort"}));
        // Switched off by a profile, and it says so.
        let away = profile(json!({"heat": 12, "cool": "off", "heater": "frost"}));
        let on = device(1, ZONE, None, json!({"on": true, "mode": "cooling", "setpoint": 25}));
        assert_eq!(decide(&Comfort::default(), &away, &on), Decision::Send { trait_name: ZONE, params: params(vec![("on", json!(false))]), off: true });
    }

    #[test]
    fn a_heater_on_its_schedule_is_left_to_it_and_a_missing_mode_is_replaced() {
        let away = profile(json!({"heater": "frost"}));
        let c = Comfort::default();
        assert_eq!(decide(&c, &away, &device(1, HEATER, None, json!({"mode": "schedule"}))), Decision::Schedule);
        assert_eq!(sent(decide(&c, &away, &device(1, HEATER, None, json!({"mode": "comfort", "modes": ["comfort", "eco"]})))), json!({"mode": "eco"}));
        // Held in Hors-gel by an open window: what was chosen before counts.
        let held = Comfort { chosen: HashMap::from([(1, "schedule".to_string())]), ..Default::default() };
        assert_eq!(decide(&held, &away, &device(1, HEATER, None, json!({"mode": "frost"}))), Decision::Schedule);
    }

    #[test]
    fn a_room_has_its_own_settings_and_a_zone_keeps_within_its_limits() {
        let away = profile(json!({"heat": 12, "heater": "eco", "rooms": [{"room_id": 3, "heater": "comfort", "heat": 19}, {"room_id": 4, "leave": true}]}));
        let c = Comfort { limits: HashMap::from([(1, Limits { min: Some(15.0), max: Some(30.0), modes: vec!["heating".into()], ..Default::default() })]), ..Default::default() };
        let zone = |room| device(1, ZONE, room, json!({"on": true, "mode": "heating", "setpoint": 20}));
        assert_eq!(sent(decide(&c, &away, &zone(None))), json!({"setpoint": 15.0}));
        assert_eq!(sent(decide(&c, &away, &zone(Some(3)))), json!({"setpoint": 19.0}));
        assert_eq!(decide(&c, &away, &zone(Some(4))), Decision::Nothing);
        assert_eq!(sent(decide(&c, &away, &device(2, HEATER, Some(3), json!({"mode": "eco"})))), json!({"mode": "comfort"}));
    }

    #[test]
    fn a_profile_is_checked() {
        let input = |v: Value| serde_json::from_value::<ProfileInput>(v).unwrap();
        assert!(validate(&input(json!({"name": "Éco", "heat": 17, "cool": "off", "heater": "eco"}))).is_ok());
        assert!(validate(&input(json!({"name": "Éco"}))).is_err(), "sets nothing");
        assert!(validate(&input(json!({"name": " ", "heat": 17}))).is_err());
        assert!(validate(&input(json!({"name": "Éco", "heat": 60}))).is_err());
        assert!(validate(&input(json!({"name": "Éco", "heater": "schedule"}))).is_err());
        assert!(validate(&input(json!({"name": "Éco", "heat": 17, "rooms": [{"room_id": 1, "heat": 18}, {"room_id": 1, "leave": true}]}))).is_err());
        assert!(serde_json::from_value::<ProfileInput>(json!({"name": "Éco", "heat": "on"})).is_err());
    }
}

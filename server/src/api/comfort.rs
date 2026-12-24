//! Comfort profiles, what the automations plan for the heating and the air conditioning, and a
//! profile applied now (see `comfort`).

use crate::access::Access;
use crate::auth::{AdminUser, AuthUser};
use crate::automations::plan::{self, DaySegment, Effect, Segment, Subject};
use crate::automations::{Automation, Context, Step, Summary};
use crate::comfort::{self, ComfortCommand, Outlook, Profile, ProfileInput};
use crate::db::{self, AutomationRow};
use crate::devices;
use crate::error::{ApiError, ApiResult};
use crate::price::DayColor;
use crate::routines::{to_view, RoutineAction};
use crate::AppState;
use axum::extract::{Path, State};
use axum::http::StatusCode;
use axum::Json;
use chrono::{Datelike, Duration};
use serde::Serialize;
use serde_json::json;

use super::charging::{summary, RuleRef};

/// Days shown on the frieze of a device.
const DAYS: i64 = 3;
/// Two days whose changes are this close are shown as one (minutes: a rule on the sun).
const ALIKE: u32 = 15;

#[derive(Serialize)]
pub(super) struct ProfileView {
    #[serde(flatten)]
    pub profile: Profile,
    /// The automations and the scenes that apply it (those this user sees).
    pub automations: Vec<RuleRef>,
    pub scenes: Vec<RuleRef>,
}

/// The automations this user sees, with the home they look at.
async fn seen(state: &AppState, access: &Access, ctx: &Context) -> ApiResult<Vec<(AutomationRow, Automation)>> {
    let mut out = vec![];
    for row in db::list_automations(&state.db).await? {
        let Some(rule) = Automation::of(&row) else { continue };
        if super::automations::sees(state, access, &rule, ctx).await? {
            out.push((row, rule));
        }
    }
    Ok(out)
}

fn applies(rule: &Automation, profile_id: i64) -> bool {
    rule.steps().any(|s| matches!(s, Step::Comfort(c) if c.profile_id == Some(profile_id)))
}

async fn profile_views(state: &AppState, user: &AuthUser) -> ApiResult<Vec<ProfileView>> {
    let access = Access::of(&state.db, user).await?;
    let ctx = Context::load(state).await?;
    let rules = seen(state, &access, &ctx).await?;
    let scopes = crate::routines::DeviceScopes::load(state).await?;
    let scenes: Vec<_> = db::list_routines(&state.db).await?.iter().map(to_view).filter(|r| access.sees_scopes(&scopes.of(&r.actions))).collect();
    let uses = |a: &RoutineAction, id: i64| matches!(a, RoutineAction::Comfort(c) if c.comfort.profile_id == Some(id));
    Ok(comfort::profiles(&state.db)
        .await?
        .into_iter()
        .map(|p| ProfileView {
            automations: rules.iter().filter(|(_, r)| applies(r, p.id)).map(|(row, _)| RuleRef { id: row.id, name: row.name.clone() }).collect(),
            scenes: scenes.iter().filter(|s| s.actions.iter().any(|a| uses(a, p.id))).map(|s| RuleRef { id: s.id, name: s.name.clone() }).collect(),
            profile: p,
        })
        .collect())
}

fn missing() -> ApiError {
    ApiError::not_found("comfort profile not found")
}

pub(super) async fn list_profiles(State(state): State<AppState>, user: AuthUser) -> ApiResult<Json<Vec<ProfileView>>> {
    Ok(Json(profile_views(&state, &user).await?))
}

async fn one(state: &AppState, user: &AuthUser, id: i64) -> ApiResult<ProfileView> {
    profile_views(state, user).await?.into_iter().find(|p| p.profile.id == id).ok_or_else(missing)
}

pub(super) async fn create_profile(State(state): State<AppState>, admin: AdminUser, Json(p): Json<ProfileInput>) -> ApiResult<(StatusCode, Json<ProfileView>)> {
    comfort::validate(&p)?;
    if db::list_comfort_profiles(&state.db).await?.len() >= comfort::MAX_PROFILES {
        return Err(ApiError::bad_request(format!("{} comfort profiles at most", comfort::MAX_PROFILES)));
    }
    let id = db::insert_comfort_profile(&state.db, p.name.trim(), p.color.as_deref(), &json!(p.settings).to_string()).await?;
    Ok((StatusCode::CREATED, Json(one(&state, &admin.0, id).await?)))
}

pub(super) async fn update_profile(State(state): State<AppState>, admin: AdminUser, Path(id): Path<i64>, Json(p): Json<ProfileInput>) -> ApiResult<Json<ProfileView>> {
    comfort::validate(&p)?;
    if !db::update_comfort_profile(&state.db, id, p.name.trim(), p.color.as_deref(), &json!(p.settings).to_string()).await? {
        return Err(missing());
    }
    Ok(Json(one(&state, &admin.0, id).await?))
}

/// The automations that applied it say so when they run; what it set is left as it is.
pub(super) async fn delete_profile(State(state): State<AppState>, _admin: AdminUser, Path(id): Path<i64>) -> ApiResult<StatusCode> {
    if !db::delete_comfort_profile(&state.db, id).await? {
        return Err(missing());
    }
    Ok(StatusCode::NO_CONTENT)
}

/// Applies a profile now (`{profile_id, room_id}`), to what this user may drive.
pub(super) async fn apply(State(state): State<AppState>, user: AuthUser, Json(cmd): Json<ComfortCommand>) -> ApiResult<Json<serde_json::Value>> {
    let access = Access::of(&state.db, &user).await?;
    let ctx = Context::load(&state).await?;
    cmd.check(&ctx)?;
    let may = |d: &devices::DeviceView| access.can_control_module(&devices::module_device(d));
    if !ctx.comfort_members(cmd.room_id).into_iter().any(may) {
        return Err(ApiError::forbidden(crate::text!("vous ne pilotez rien ici", "you control nothing here", "no controla nada aquí")));
    }
    let results = comfort::run(&state, cmd, &user.username, may).await?;
    let failed = results.iter().filter(|(_, r)| r.is_err()).count();
    let what = ctx.describe_comfort(&cmd);
    let text = if failed == 0 {
        crate::text!("Confort · {0} ({1} appareil(s))", "Comfort · {0} ({1} device(s))", "Confort · {0} ({1} dispositivo(s))", what.arg(), results.len())
    } else {
        crate::text!("Confort · {0} : {1} échec(s) sur {2}", "Comfort · {0}: {1} failure(s) out of {2}", "Confort · {0}: {1} fallo(s) de {2}", what.arg(), failed, results.len())
    };
    state.hub.log("command", if failed == 0 { "info" } else { "warn" }, None, Some(&user.username), text, None).await;
    let results: Vec<_> = results.into_iter().map(|(id, r)| json!({ "device_id": id, "ok": r.is_ok(), "error": r.err().map(|e| e.message) })).collect();
    Ok(Json(json!({ "results": results })))
}

// ---------------------------------------------------------------------------------------
// What the automations plan
// ---------------------------------------------------------------------------------------

/// Days that go alike.
#[derive(Serialize, Debug, PartialEq)]
pub(super) struct WeekView {
    /// 1 (Monday) to 7 (Sunday).
    pub days: Vec<u32>,
    pub segments: Vec<DaySegment>,
}

#[derive(Serialize)]
pub(super) struct RuleView {
    pub id: i64,
    pub name: String,
    pub enabled: bool,
    pub summary: Summary,
    /// One of its triggers is at a time: it shows on the friezes.
    pub placed: bool,
}

#[derive(Serialize)]
pub(super) struct PlanView {
    /// The whole home over a week (the rules of a room only are not there), Monday first.
    pub week: Vec<WeekView>,
    /// The rules that follow a profile, by themselves or by a scene.
    pub automations: Vec<RuleView>,
}

fn day_segments(segments: &[Segment], start: i64, end: i64) -> Vec<DaySegment> {
    let minutes = |ts: i64| (((ts - start).max(0) / 60) as u32).min(24 * 60);
    let mut out: Vec<DaySegment> = vec![];
    for s in segments.iter().filter(|s| s.end > start && s.start < end) {
        let one = DaySegment { start: minutes(s.start.max(start)), end: if s.end >= end { 24 * 60 } else { minutes(s.end) }, effect: s.effect };
        match out.last_mut().filter(|p| p.effect == one.effect) {
            Some(p) => p.end = one.end,
            None => out.push(one),
        }
    }
    out
}

fn alike(a: &[DaySegment], b: &[DaySegment]) -> bool {
    a.len() == b.len() && a.iter().zip(b).all(|(x, y)| x.effect == y.effect && x.start.abs_diff(y.start) <= ALIKE)
}

pub(super) async fn plan(State(state): State<AppState>, user: AuthUser) -> ApiResult<Json<PlanView>> {
    let access = Access::of(&state.db, &user).await?;
    let ctx = Context::load(&state).await?;
    let outlook = Outlook::load(&state, 7).await?;
    let rules = seen(&state, &access, &ctx).await?;
    let comfort_only = |r: &Automation| {
        r.steps().any(|s| match s {
            Step::Comfort(_) => true,
            Step::Scene { routine_id } => outlook.scenes.get(routine_id).is_some_and(|a| a.iter().any(|a| matches!(a, RoutineAction::Comfort(_)))),
            _ => false,
        })
    };
    let mut days: Vec<(u32, Vec<DaySegment>)> = vec![];
    // The whole home: for whom sees its climate.
    let whole = access.can_view_module(&super::automations::group_scope(("climate", None)));
    if whole {
        let subject = outlook.home();
        let (from, until) = (outlook.midnight(outlook.today), outlook.midnight(outlook.today + Duration::days(7)));
        let segments = outlook.segments(&subject, from, until);
        days = (0..7)
            .map(|i| {
                let day = outlook.today + Duration::days(i);
                (day.weekday().number_from_monday(), day_segments(&segments, outlook.midnight(day), outlook.midnight(day + Duration::days(1))))
            })
            .collect();
        days.sort_by_key(|(d, _)| *d);
    }
    let mut week: Vec<WeekView> = vec![];
    for (day, segments) in days.into_iter().filter(|(_, s)| s.iter().any(|s| s.effect.is_some())) {
        match week.iter_mut().find(|w| alike(&w.segments, &segments)) {
            Some(w) => w.days.push(day),
            None => week.push(WeekView { days: vec![day], segments }),
        }
    }
    let automations = rules
        .iter()
        .filter(|(_, r)| comfort_only(r))
        .map(|(row, r)| RuleView { id: row.id, name: row.name.clone(), enabled: row.enabled, summary: summary(&ctx, r), placed: r.triggers.iter().any(plan::placed) })
        .collect();
    Ok(Json(PlanView { week, automations }))
}

#[derive(Serialize)]
pub(super) struct DayView {
    /// "YYYY-MM-DD".
    pub day: String,
    /// Its Tempo colour, when it is known.
    pub color: Option<DayColor>,
    pub segments: Vec<Segment>,
}

#[derive(Serialize)]
pub(super) struct NextView {
    pub at: i64,
    pub effect: Effect,
    pub automation: Option<RuleRef>,
}

#[derive(Serialize)]
pub(super) struct ProfileRef {
    pub id: i64,
    pub name: String,
    pub color: Option<String>,
}

/// What the automations plan for a zone, an air conditioner or a heater.
#[derive(Serialize)]
pub(super) struct DeviceComfortView {
    /// The profiles, for the friezes.
    pub profiles: Vec<ProfileRef>,
    /// A heater on its own schedule: the profiles leave it to it.
    pub own_schedule: bool,
    /// Over the next days, from today (none: no automation drives it).
    pub days: Vec<DayView>,
    pub next: Option<NextView>,
    pub automations: Vec<RuleRef>,
}

pub(super) async fn device(State(state): State<AppState>, user: AuthUser, Path(id): Path<i64>) -> ApiResult<Json<DeviceComfortView>> {
    let access = Access::of(&state.db, &user).await?;
    let ctx = Context::load(&state).await?;
    let not_there = || ApiError::not_found("device not found");
    let d = ctx.device(id).filter(|d| access.can_view_module(&devices::module_device(d))).ok_or_else(not_there)?;
    if d.trait_version(comfort::ZONE).is_none() && d.trait_version(comfort::HEATER).is_none() {
        return Err(not_there());
    }
    let mut view = DeviceComfortView { profiles: vec![], own_schedule: false, days: vec![], next: None, automations: vec![] };
    // The automations of another Breezone server are there.
    if !ctx.at_home(d) {
        return Ok(Json(view));
    }
    view.profiles = comfort::profiles(&state.db).await?.into_iter().map(|p| ProfileRef { id: p.id, name: p.name, color: p.color }).collect();
    let mode = ctx.comfort.chosen.get(&id).map(String::as_str).or_else(|| d.state.get("mode").and_then(serde_json::Value::as_str));
    view.own_schedule = d.trait_version(comfort::HEATER).is_some() && mode == Some("schedule");
    let outlook = Outlook::load(&state, DAYS).await?;
    let subject: Subject<'_> = outlook.subject(d);
    let known: Vec<(i64, String)> = seen(&state, &access, &ctx).await?.into_iter().map(|(row, _)| (row.id, row.name)).collect();
    let rule = |id: i64| known.iter().find(|(k, _)| *k == id).map(|(_, name)| RuleRef { id, name: name.clone() });
    view.automations = outlook.rules.iter().filter(|(_, r)| plan::drives(r, &subject)).filter_map(|(row, _)| rule(row.id)).collect();
    if outlook.rules.iter().any(|(row, r)| row.enabled && plan::drives(r, &subject)) {
        let (from, until) = (outlook.midnight(outlook.today), outlook.midnight(outlook.today + Duration::days(DAYS)));
        let segments = outlook.segments(&subject, from, until);
        view.next = segments.iter().find(|s| s.start > ctx.now).and_then(|s| Some(NextView { at: s.start, effect: s.effect?, automation: s.automation_id.and_then(rule) }));
        view.days = (0..DAYS)
            .map(|i| {
                let day = outlook.today + Duration::days(i);
                let (a, b) = (outlook.midnight(day), outlook.midnight(day + Duration::days(1)));
                let segments = segments.iter().filter(|s| s.end > a && s.start < b).map(|s| Segment { start: s.start.max(a), end: s.end.min(b), ..s.clone() }).collect();
                DayView { day: day.format("%Y-%m-%d").to_string(), color: outlook.colors.get(&day).copied(), segments }
            })
            .collect();
    }
    Ok(Json(view))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn days_that_differ_by_a_few_minutes_are_alike() {
        let e = |profile_id| Some(Effect::Comfort { profile_id });
        let day = |at: u32| vec![DaySegment { start: 0, end: at, effect: e(1) }, DaySegment { start: at, end: 1440, effect: e(2) }];
        assert!(alike(&day(480), &day(485)));
        assert!(!alike(&day(480), &day(540)));
        assert!(!alike(&day(480), &day(480)[..1]));
    }

    #[test]
    fn a_day_joins_what_two_rules_tell_alike() {
        let e = Some(Effect::Comfort { profile_id: 1 });
        let s = |start: i64, end: i64, rule: i64| Segment { start, end, effect: e, automation_id: Some(rule) };
        assert_eq!(day_segments(&[s(-3600, 3600, 1), s(3600, 90_000, 2)], 0, 86_400), vec![DaySegment { start: 0, end: 1440, effect: e }]);
    }
}

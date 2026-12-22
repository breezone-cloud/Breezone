//! What the automations plan for a charger, or for the heating and the air conditioning (the whole
//! home, a device), as friezes.
//!
//! The rules are played over a stretch of time: their triggers at a time (a time of day, the sun,
//! a stretch of the tariff that starts or ends), their conditions that can be told ahead (hours,
//! the tariff, day or night; and, on real days, the days of the week and the months), and what
//! their steps tell the charger ("profile", "no charge", "the surplus", "its own app", "charge
//! now") or the climate (a comfort profile, a setpoint, a mode). A condition that cannot be told ahead (a measure, a device, presence…) is taken as true,
//! and said so. The last rule started wins.

use super::{on_day, time_of, Automation, Condition, Match, Step, SunEvent, TempoDay, Trigger};
use crate::charging::Mode;
use crate::comfort::ComfortCommand;
use crate::routines::RoutineAction;
use chrono::{DateTime, Datelike, Duration, NaiveDate, TimeZone, Timelike, Utc};
use chrono_tz::Tz;
use serde::Serialize;
use serde_json::{Map, Value};
use std::collections::HashMap;

/// How far back what a charger was told still holds (seconds).
pub const DAY: i64 = 24 * 3600;

/// What a rule tells a charger, or the climate (`Comfort`, `Set`).
#[derive(Debug, Clone, Copy, PartialEq, Serialize)]
#[serde(tag = "mode", rename_all = "lowercase")]
pub enum Effect {
    Profile {
        profile_id: Option<i64>,
    },
    Off,
    Solar,
    Free,
    /// "Charge now" (until it is unplugged, a time or some energy: shown until the next change).
    Now {
        kw: Option<f64>,
    },
    Comfort {
        profile_id: i64,
    },
    /// A zone or a heater set without a profile.
    Set {
        on: Option<bool>,
        setpoint: Option<f64>,
        /// The mode of the zone or of the heater.
        to: Option<&'static str>,
    },
}

/// What a plan is about.
pub enum Subject<'a> {
    Charger(i64),
    Climate(Climate<'a>),
}

/// A zone, an air conditioner or a heater; without a device: the whole home.
pub struct Climate<'a> {
    pub device_id: i64,
    pub room_id: Option<i64>,
    /// An Airzone zone (installation, system, zone): the scenes name it so.
    pub zone: Option<(i64, i64, i64)>,
    /// The climate traits it has.
    pub traits: Vec<&'static str>,
    pub scenes: &'a HashMap<i64, Vec<RoutineAction>>,
}

/// The modes of a zone and of a heater.
const MODES: [&str; 13] = ["stop", "cooling", "heating", "fan", "dry", "aux_heating", "auto", "schedule", "comfort", "comfort_1", "comfort_2", "eco", "frost"];

/// What an action sets, for a zone or a heater.
fn set_of(params: &Map<String, Value>) -> Option<Effect> {
    let mode = params.get("mode").and_then(Value::as_str);
    let number = |k: &str| params.get(k).and_then(Value::as_f64);
    let (on, to) = if mode == Some("off") { (Some(false), None) } else { (params.get("on").and_then(Value::as_bool), mode.and_then(|m| MODES.into_iter().find(|x| *x == m))) };
    let setpoint = number("setpoint").or_else(|| number("heat_setpoint")).or_else(|| number("cool_setpoint")).filter(|_| on != Some(false));
    (on.is_some() || setpoint.is_some() || to.is_some()).then_some(Effect::Set { on, setpoint, to })
}

impl Climate<'_> {
    fn comfort(&self, c: &ComfortCommand) -> Option<Effect> {
        // "The one planned at this hour" is what the other rules say.
        c.profile_id.filter(|_| c.room_id.is_none() || c.room_id == self.room_id).map(|profile_id| Effect::Comfort { profile_id })
    }

    /// What a step tells it, with its delay.
    fn told(&self, s: &Step, out: &mut Vec<(i64, Effect)>) {
        let known = |t: &str| self.traits.contains(&t);
        match s {
            Step::Comfort(c) => out.extend(self.comfort(c).map(|e| (0, e))),
            Step::Device { device_id, trait_name, params, .. } if *device_id == self.device_id && known(trait_name) => out.extend(set_of(params).map(|e| (0, e))),
            Step::Group(g) if self.zone.is_none() && g.device_type == "climate" && known(&g.trait_name) && (g.room_id.is_none() || g.room_id == self.room_id) => {
                out.extend(set_of(&g.params).map(|e| (0, e)));
            }
            Step::Scene { routine_id } => {
                for a in self.scenes.get(routine_id).into_iter().flatten() {
                    let effect = match a {
                        RoutineAction::Comfort(c) => self.comfort(&c.comfort),
                        RoutineAction::Zone(z) if self.zone == Some((z.installation_id, z.system_id, z.zone_id)) => {
                            serde_json::to_value(&z.command).ok().and_then(|v| set_of(v.as_object()?))
                        }
                        RoutineAction::Device(d) if d.command.device_id == self.device_id && known(&d.command.trait_name) => set_of(&d.command.params),
                        _ => None,
                    };
                    out.extend(effect.map(|e| (a.delay_minutes().unwrap_or(0) * 60, e)));
                }
            }
            _ => {}
        }
    }
}

/// A stretch with one thing told (`effect` `None`: nothing told yet).
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Segment {
    pub start: i64,
    pub end: i64,
    pub effect: Option<Effect>,
    /// The rule that told it.
    pub automation_id: Option<i64>,
}

/// The tariff as the plan sees it.
pub trait TariffAt {
    /// Its kind of day and its slot at `ts`.
    fn at(&self, ts: i64) -> Option<(String, String)>;
    /// The kind of day of the day after the day of `ts` (`None`: not known).
    fn tomorrow(&self, ts: i64) -> Option<String>;
    /// The moments of `from..until` where the kind or the slot may change.
    fn cuts(&self, from: i64, until: i64) -> Vec<i64>;
}

/// The place, the clock and the tariff.
pub struct World<'a> {
    pub tz: Tz,
    pub coords: Option<(f64, f64)>,
    pub tariff: &'a dyn TariffAt,
    /// Real days: the days of the week and the months count. Else a day of a kind, any day.
    pub real: bool,
    /// How far back a rule may have told what still holds (seconds).
    pub back: i64,
}

impl World<'_> {
    fn local(&self, ts: i64) -> DateTime<Tz> {
        DateTime::<Utc>::from_timestamp(ts, 0).unwrap_or_default().with_timezone(&self.tz)
    }

    fn at_time(&self, day: NaiveDate, t: chrono::NaiveTime) -> Option<i64> {
        let at = day.and_time(t);
        self.tz.from_local_datetime(&at).earliest().or_else(|| self.tz.from_local_datetime(&(at + Duration::hours(1))).earliest()).map(|d| d.timestamp())
    }

    fn sun(&self, day: NaiveDate) -> Option<crate::weather::SunTimes> {
        self.coords.map(|(lat, lon)| crate::weather::sun(day, lat, lon))
    }
}

/// A trigger can be placed on the clock.
pub fn placed(t: &Trigger) -> bool {
    matches!(t, Trigger::Time { .. } | Trigger::Sun { .. } | Trigger::Tariff { .. })
}

/// The rule tells it something.
pub fn drives(rule: &Automation, subject: &Subject<'_>) -> bool {
    rule.steps().any(|s| match subject {
        Subject::Charger(id) => matches!(s, Step::ChargerProfile { device_id: d, .. } | Step::ChargerNow { device_id: d, .. } if d == id),
        Subject::Climate(c) => {
            let mut told = vec![];
            c.told(s, &mut told);
            !told.is_empty()
        }
    })
}

/// What the steps tell it, each with its delay (the waits before it).
fn effects(steps: &[Step], subject: &Subject<'_>) -> Vec<(i64, Effect)> {
    let mut delay = 0;
    let mut out = vec![];
    for s in steps {
        match (s, subject) {
            (Step::Wait { seconds }, _) => delay += seconds,
            // How long it waits is not known ahead.
            (Step::WaitUntil { .. }, _) => break,
            (Step::ChargerProfile { device_id: d, profile_id, mode, .. }, Subject::Charger(id)) if d == id => out.push((
                delay,
                match Mode::of_step(*mode, *profile_id) {
                    Mode::Profile => Effect::Profile { profile_id: *profile_id },
                    Mode::Off => Effect::Off,
                    Mode::Solar => Effect::Solar,
                    Mode::Free => Effect::Free,
                },
            )),
            (Step::ChargerNow { device_id: d, kw, .. }, Subject::Charger(id)) if d == id => out.push((delay, Effect::Now { kw: *kw })),
            (s, Subject::Climate(c)) => {
                let mut told = vec![];
                c.told(s, &mut told);
                out.extend(told.into_iter().map(|(later, e)| (delay + later, e)));
            }
            _ => {}
        }
    }
    out
}

/// Whether the conditions hold at `ts`, and whether one of them had to be taken as true.
fn met(world: &World<'_>, joined: Match, conditions: &[Condition], ts: i64, assumed: &mut bool) -> bool {
    // Every condition is looked at (not only up to the first false one), to know if one was guessed.
    let each: Vec<bool> = conditions.iter().map(|c| one(world, c, ts, assumed)).collect();
    match joined {
        Match::All => each.iter().all(|b| *b),
        Match::Any => each.is_empty() || each.iter().any(|b| *b),
    }
}

fn one(world: &World<'_>, c: &Condition, ts: i64, assumed: &mut bool) -> bool {
    let at = world.local(ts);
    let mut guess = || {
        *assumed = true;
        true
    };
    match c {
        Condition::Hours { from, to } => match (time_of(from), time_of(to), at.time().with_second(0)) {
            (Some(from), Some(to), Some(t)) => {
                if from < to {
                    t >= from && t < to
                } else {
                    from == to || t >= from || t < to
                }
            }
            _ => guess(),
        },
        Condition::Days { days } if world.real => on_day(days, at),
        Condition::Months { from, to } if world.real => {
            let m = at.month();
            if from <= to {
                (*from..=*to).contains(&m)
            } else {
                m >= *from || m <= *to
            }
        }
        Condition::Daylight { day } => match world.sun(at.date_naive()) {
            Some(crate::weather::SunTimes { sunrise: Some(up), sunset: Some(down) }) => (ts >= up && ts < down) == *day,
            _ => guess(),
        },
        Condition::Tariff { day: TempoDay::Today, profile, slot } => match world.tariff.at(ts) {
            Some((p, s)) => profile.as_deref().is_none_or(|x| x == p) && slot.as_deref().is_none_or(|x| x == s),
            None => guess(),
        },
        Condition::Tariff { day: TempoDay::Tomorrow, profile, .. } => match world.tariff.tomorrow(ts) {
            Some(p) => profile.as_deref().is_none_or(|x| x == p),
            None => guess(),
        },
        Condition::Group { joined, conditions } => met(world, *joined, conditions, ts, assumed),
        _ => guess(),
    }
}

/// When a time or sun trigger happens on a day.
fn occurrence(world: &World<'_>, t: &Trigger, day: NaiveDate) -> Option<i64> {
    let (ts, days) = match t {
        Trigger::Time { time, days } => (world.at_time(day, time_of(time)?)?, days),
        Trigger::Sun { event, offset_minutes, days } => {
            let (lat, lon) = world.coords?;
            let at = match event {
                SunEvent::Sunrise => crate::weather::sun(day, lat, lon).sunrise,
                SunEvent::Sunset => crate::weather::sun(day, lat, lon).sunset,
                SunEvent::Dawn => crate::weather::twilight(day, lat, lon).sunrise,
                SunEvent::Dusk => crate::weather::twilight(day, lat, lon).sunset,
            }?;
            (at + offset_minutes * 60, days)
        }
        _ => return None,
    };
    (!world.real || on_day(days, world.local(ts))).then_some(ts)
}

/// One rule played: what it tells and when (sorted), and whether a condition was
/// taken as true.
pub fn events(world: &World<'_>, rule: &Automation, subject: &Subject<'_>, from: i64, until: i64) -> (Vec<(i64, Effect)>, bool) {
    let mut assumed = false;
    let mut out: Vec<(i64, Effect)> = vec![];
    let fire = |ts: i64, steps: &[Step], out: &mut Vec<(i64, Effect)>| out.extend(effects(steps, subject).into_iter().map(|(d, e)| (ts + d, e)));
    let first = world.local(from).date_naive() - Duration::days(1);
    let last = world.local(until).date_naive();
    for t in &rule.triggers {
        match t {
            Trigger::Time { .. } | Trigger::Sun { .. } => {
                let mut day = first;
                while day <= last {
                    if let Some(ts) = occurrence(world, t, day).filter(|ts| *ts >= from && *ts < until) {
                        let steps = if met(world, rule.joined, &rule.conditions, ts, &mut assumed) { &rule.actions } else { &rule.otherwise };
                        fire(ts, steps, &mut out);
                    }
                    day += Duration::days(1);
                }
            }
            Trigger::Tariff { profile, slot } => {
                let holds = |ts: i64| world.tariff.at(ts).is_some_and(|(p, s)| profile.as_deref().is_none_or(|x| x == p) && slot.as_deref().is_none_or(|x| x == s));
                let mut before = holds(from - 60);
                for c in world.tariff.cuts(from, until) {
                    let now = holds(c);
                    if now && !before {
                        let steps = if met(world, rule.joined, &rule.conditions, c, &mut assumed) { &rule.actions } else { &rule.otherwise };
                        fire(c, steps, &mut out);
                    } else if before && !now {
                        fire(c, &rule.over, &mut out);
                    }
                    before = now;
                }
            }
            _ => {}
        }
    }
    out.sort_by_key(|(ts, _)| *ts);
    (out, assumed)
}

/// The rules played together over `from..until`, the last started winning; what they told before
/// `from` (up to `World::back` before) holds at `from`.
pub fn segments(world: &World<'_>, rules: &[(i64, &Automation)], subject: &Subject<'_>, from: i64, until: i64) -> (Vec<Segment>, bool) {
    let warm = from - world.back;
    let mut all: Vec<(i64, Effect, i64)> = vec![];
    let mut assumed = false;
    for (id, rule) in rules {
        let (list, guessed) = events(world, rule, subject, warm, until);
        assumed |= guessed;
        all.extend(list.into_iter().map(|(ts, e)| (ts, e, *id)));
    }
    all.sort_by_key(|(ts, _, _)| *ts);
    let mut current: (Option<Effect>, Option<i64>) = (None, None);
    let mut out: Vec<Segment> = vec![];
    let mut start = from;
    for (ts, e, id) in all {
        if ts < from {
            current = (Some(e), Some(id));
            continue;
        }
        if ts >= until {
            break;
        }
        if (Some(e), Some(id)) == current {
            continue;
        }
        if ts > start {
            out.push(Segment { start, end: ts, effect: current.0, automation_id: current.1 });
        }
        current = (Some(e), Some(id));
        start = ts;
    }
    out.push(Segment { start, end: until, effect: current.0, automation_id: current.1 });
    // Side by side the same thing told by the same rule: one stretch.
    out.dedup_by(|b, a| {
        let same = a.effect == b.effect && a.automation_id == b.automation_id && a.end == b.start;
        if same {
            a.end = b.end;
        }
        same
    });
    (out, assumed)
}

/// The tariff of a real home, from its prices and the colours known.
pub struct RealTariff<'a> {
    pub tariffs: &'a crate::price::Tariffs,
    pub colors: &'a dyn Fn(NaiveDate) -> Option<crate::price::DayColor>,
    pub tz: Tz,
}

impl TariffAt for RealTariff<'_> {
    fn at(&self, ts: i64) -> Option<(String, String)> {
        crate::price::price_at(self.tariffs, self.colors, self.tz, ts).map(|p| (p.profile, p.slot))
    }

    fn tomorrow(&self, ts: i64) -> Option<String> {
        let p = crate::price::price_at(self.tariffs, self.colors, self.tz, ts)?;
        let day = NaiveDate::parse_from_str(&p.day, "%Y-%m-%d").ok()?;
        crate::price::profile_on(self.tariffs, self.colors, day + Duration::days(1)).map(|(id, _)| id)
    }

    fn cuts(&self, from: i64, until: i64) -> Vec<i64> {
        let Some(t) = crate::price::current(self.tariffs) else { return vec![] };
        let times: Vec<&str> = t.profiles.iter().flat_map(|p| p.slots.iter().map(|s| s.start.as_str())).chain([t.calendar.day_start.as_str()]).collect();
        crate::price::cuts(&times, self.tz, from, until)
    }
}

/// A day of one kind of the tariff, every day ("a blue day"): its slots, from midnight.
pub struct KindTariff<'a> {
    pub kind: Option<&'a crate::price::DayProfile>,
    pub tz: Tz,
}

impl TariffAt for KindTariff<'_> {
    fn at(&self, ts: i64) -> Option<(String, String)> {
        let k = self.kind?;
        let t = crate::price::local(ts, self.tz).time();
        let slot = crate::price::slot_at(&k.slots, |s| s.start.as_str(), t)?;
        Some((k.id.clone(), slot.name.clone()))
    }

    fn tomorrow(&self, _ts: i64) -> Option<String> {
        self.kind.map(|k| k.id.clone())
    }

    fn cuts(&self, from: i64, until: i64) -> Vec<i64> {
        let Some(k) = self.kind else { return vec![] };
        let times: Vec<&str> = k.slots.iter().map(|s| s.start.as_str()).collect();
        crate::price::cuts(&times, self.tz, from, until)
    }
}

/// The kinds of day of the tariff a rule names (in its triggers and conditions).
pub fn kinds_named(rule: &Automation) -> Vec<String> {
    fn walk(c: &Condition, out: &mut Vec<String>) {
        match c {
            Condition::Tariff { profile: Some(p), .. } => out.push(p.clone()),
            Condition::Group { conditions, .. } => conditions.iter().for_each(|c| walk(c, out)),
            _ => {}
        }
    }
    let mut out = vec![];
    for t in &rule.triggers {
        if let Trigger::Tariff { profile: Some(p), .. } = t {
            out.push(p.clone());
        }
    }
    rule.conditions.iter().for_each(|c| walk(c, &mut out));
    out.dedup();
    let mut seen = vec![];
    out.retain(|p| {
        let new = !seen.contains(p);
        seen.push(p.clone());
        new
    });
    out
}

/// A stretch of a day of a frieze, in minutes from midnight.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct DaySegment {
    pub start: u32,
    pub end: u32,
    pub effect: Option<Effect>,
}

/// A frieze of a rule: a day of a kind of the tariff, or any day.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Bar {
    /// The kind of day of the tariff (`None`: every day, or the other days with `others`).
    pub kind: Option<String>,
    pub label: String,
    pub color: Option<String>,
    /// The days of the kinds it does not name.
    pub others: bool,
    pub segments: Vec<DaySegment>,
}

/// The friezes of one rule for a charger: a bar per kind of day of the tariff it names, and the
/// other days; else one bar, every day. Its waits and conditions that cannot be told ahead are
/// said by `assumed`.
pub fn bars(
    rule: &Automation,
    subject: &Subject<'_>,
    tariff: Option<&crate::price::Tariff>,
    today_kind: Option<&str>,
    coords: Option<(f64, f64)>,
    tz: Tz,
    day: NaiveDate,
) -> (Vec<Bar>, bool) {
    let named = kinds_named(rule);
    let kinds: Vec<&crate::price::DayProfile> = tariff.map(|t| t.profiles.iter().collect()).unwrap_or_default();
    let mut wanted: Vec<(Option<&crate::price::DayProfile>, bool)> = named.iter().filter_map(|id| kinds.iter().find(|k| &k.id == id).map(|k| (Some(*k), false))).collect();
    if wanted.is_empty() {
        let k = today_kind.and_then(|id| kinds.iter().find(|k| k.id == id)).or(kinds.first()).copied();
        wanted.push((k, false));
    } else if let Some(other) = kinds.iter().find(|k| !named.contains(&k.id)) {
        wanted.push((Some(*other), true));
    }
    let mid = |d: NaiveDate| tz.from_local_datetime(&d.and_time(chrono::NaiveTime::MIN)).earliest().map_or(0, |t| t.timestamp());
    let (from, until) = (mid(day), mid(day + Duration::days(1)));
    let mut assumed = false;
    let mut out = vec![];
    for (kind, others) in wanted {
        let tariff = KindTariff { kind, tz };
        let world = World { tz, coords, tariff: &tariff, real: false, back: DAY };
        let (segs, guessed) = segments(&world, &[(0, rule)], subject, from, until);
        assumed |= guessed;
        let minutes = |ts: i64| (((ts - from).max(0) / 60) as u32).min(24 * 60);
        let label = match (kind, others) {
            (_, true) => "".to_string(),
            (Some(k), false) if !named.is_empty() => k.name.clone(),
            _ => "".to_string(),
        };
        out.push(Bar {
            kind: kind.filter(|_| !others && !named.is_empty()).map(|k| k.id.clone()),
            label,
            color: kind.filter(|_| !others && !named.is_empty()).and_then(|k| k.color.clone()),
            others,
            segments: segs.into_iter().map(|s| DaySegment { start: minutes(s.start), end: minutes(s.end), effect: s.effect }).collect(),
        });
    }
    (out, assumed)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::price::{Calendar, ColorProfiles, DayProfile, PriceSlot, Tariff};
    use chrono_tz::Europe::Paris;

    fn slot(start: &str, name: &str) -> PriceSlot {
        PriceSlot { start: start.into(), name: name.into(), price: 0.1 }
    }

    /// Tempo: off-peak 22:00 to 06:00, three kinds.
    fn tempo() -> Tariff {
        let kind = |id: &str, name: &str| DayProfile { id: id.into(), name: name.into(), color: None, slots: vec![slot("00:00", "HC"), slot("06:00", "HP"), slot("22:00", "HC")] };
        Tariff {
            subscription: 0.0,
            export_price: None,
            profiles: vec![kind("blue", "Jour bleu"), kind("white", "Jour blanc"), kind("red", "Jour rouge")],
            calendar: Calendar {
                day_start: "06:00".into(),
                weekdays: vec!["blue".into(); 7],
                colors: ColorProfiles { blue: Some("blue".into()), white: Some("white".into()), red: Some("red".into()) },
            },
        }
    }

    fn charger(mode: Mode, profile_id: Option<i64>) -> Step {
        Step::ChargerProfile { device_id: 9, profile_id, mode: Some(mode), solar: None }
    }

    fn rule(triggers: Vec<Trigger>, conditions: Vec<Condition>, actions: Vec<Step>, otherwise: Vec<Step>, over: Vec<Step>) -> Automation {
        Automation { triggers, joined: Match::All, conditions, actions, otherwise, mode: Default::default(), over }
    }

    /// While the off-peak hours last, a blue day: the 7 kW profile, else no charge; then no charge.
    fn blue_night() -> Automation {
        rule(
            vec![Trigger::Tariff { profile: None, slot: Some("HC".into()) }],
            vec![Condition::Tariff { day: TempoDay::Today, profile: Some("blue".into()), slot: None }],
            vec![charger(Mode::Profile, Some(1))],
            vec![charger(Mode::Off, None)],
            vec![charger(Mode::Off, None)],
        )
    }

    fn day(s: &str) -> NaiveDate {
        NaiveDate::parse_from_str(s, "%Y-%m-%d").unwrap()
    }

    fn shape(b: &Bar) -> Vec<(u32, u32, Option<Effect>)> {
        b.segments.iter().map(|s| (s.start / 60, s.end / 60, s.effect)).collect()
    }

    #[test]
    fn the_blue_night_as_friezes_of_a_blue_day_and_the_others() {
        let t = tempo();
        let (bars, assumed) = bars(&blue_night(), &Subject::Charger(9), Some(&t), Some("blue"), None, Paris, day("2026-11-16"));
        assert!(!assumed);
        assert_eq!(bars.len(), 2);
        assert_eq!(bars[0].label, "Jour bleu");
        let seven = Some(Effect::Profile { profile_id: Some(1) });
        assert_eq!(shape(&bars[0]), vec![(0, 6, seven), (6, 22, Some(Effect::Off)), (22, 24, seven)]);
        assert!(bars[1].others);
        assert_eq!(shape(&bars[1]), vec![(0, 24, Some(Effect::Off))]);
    }

    #[test]
    fn the_sun_and_a_time_of_day() {
        let solar = rule(
            vec![Trigger::Time { time: "08:00".into(), days: vec![] }, Trigger::Time { time: "17:00".into(), days: vec![] }],
            vec![Condition::Hours { from: "07:00".into(), to: "12:00".into() }],
            vec![charger(Mode::Solar, None)],
            vec![charger(Mode::Off, None)],
            vec![],
        );
        let (bars, assumed) = bars(&solar, &Subject::Charger(9), None, None, None, Paris, day("2026-11-16"));
        assert!(!assumed);
        assert_eq!(bars.len(), 1);
        assert_eq!(shape(&bars[0]), vec![(0, 8, Some(Effect::Off)), (8, 17, Some(Effect::Solar)), (17, 24, Some(Effect::Off))], "17:00 is out of the hours: else");
        // Another charger: nothing told.
        let (bars, _) = super::bars(&solar, &Subject::Charger(3), None, None, None, Paris, day("2026-11-16"));
        assert_eq!(shape(&bars[0]), vec![(0, 24, None)]);
    }

    #[test]
    fn a_condition_that_cannot_be_told_is_taken_as_true() {
        let plugged = rule(
            vec![Trigger::Time { time: "04:00".into(), days: vec![1, 2, 3, 4, 5] }],
            vec![Condition::Presence { home: true, user: None }],
            vec![charger(Mode::Profile, Some(2)), Step::Wait { seconds: 3 * 3600 }, charger(Mode::Off, None)],
            vec![],
            vec![],
        );
        let (bars, assumed) = bars(&plugged, &Subject::Charger(9), None, None, None, Paris, day("2026-11-21"));
        assert!(assumed);
        // A Saturday, but a frieze is a day of a kind: the days of the week do not count.
        assert_eq!(shape(&bars[0]), vec![(0, 4, Some(Effect::Off)), (4, 7, Some(Effect::Profile { profile_id: Some(2) })), (7, 24, Some(Effect::Off))]);
    }

    #[test]
    fn real_days_follow_the_colours_and_the_last_rule_wins() {
        let t = crate::price::Tariffs::new(vec![(day("2026-01-01"), tempo())]);
        // Monday blue, Tuesday red.
        let colors = |d: NaiveDate| match d.day() {
            16 => Some(crate::price::DayColor::Blue),
            17 => Some(crate::price::DayColor::Red),
            _ => None,
        };
        let real = RealTariff { tariffs: &t, colors: &colors, tz: Paris };
        let world = World { tz: Paris, coords: None, tariff: &real, real: true, back: DAY };
        let at = |d: &str, h: u32| Paris.from_local_datetime(&day(d).and_hms_opt(h, 0, 0).unwrap()).earliest().unwrap().timestamp();
        let solar = rule(vec![Trigger::Time { time: "10:00".into(), days: vec![] }], vec![], vec![charger(Mode::Solar, None)], vec![], vec![]);
        let night = blue_night();
        let rules = [(1, &night), (2, &solar)];
        let (segs, _) = segments(&world, &rules, &Subject::Charger(9), at("2026-11-16", 0), at("2026-11-18", 0));
        let got: Vec<(i64, Option<Effect>, Option<i64>)> = segs.iter().map(|s| ((s.start - at("2026-11-16", 0)) / 3600, s.effect, s.automation_id)).collect();
        let seven = Some(Effect::Profile { profile_id: Some(1) });
        assert_eq!(
            got,
            vec![
                // Sunday night (no colour: its day of the week, blue) still charges.
                (0, seven, Some(1)),
                (6, Some(Effect::Off), Some(1)),
                (10, Some(Effect::Solar), Some(2)),
                (22, seven, Some(1)),
                (30, Some(Effect::Off), Some(1)),
                (34, Some(Effect::Solar), Some(2)),
                // Tuesday is red: the night does not charge.
                (46, Some(Effect::Off), Some(1)),
            ]
        );
    }

    #[test]
    fn a_week_of_comfort_follows_the_rules_and_the_scenes_they_start() {
        let comfort = |id: Option<i64>, room_id: Option<i64>| Step::Comfort(ComfortCommand { profile_id: id, room_id });
        let time = |t: &str, days: Vec<u32>| Trigger::Time { time: t.into(), days };
        let home = Condition::Presence { home: true, user: None };
        let morning = rule(vec![time("06:30", vec![1, 2, 3, 4, 5]), time("08:00", vec![6, 7])], vec![home.clone()], vec![comfort(Some(1), None)], vec![], vec![]);
        let night = rule(vec![time("22:30", vec![])], vec![home], vec![Step::Scene { routine_id: 5 }], vec![], vec![]);
        let bath = rule(vec![time("19:00", vec![])], vec![], vec![comfort(Some(3), Some(7))], vec![], vec![]);
        let back = rule(vec![time("12:00", vec![])], vec![], vec![comfort(None, None)], vec![], vec![]);
        let scenes = HashMap::from([(5, serde_json::from_value(serde_json::json!([{"comfort": {"profile_id": 2}}])).unwrap())]);
        let none = KindTariff { kind: None, tz: Paris };
        let world = World { tz: Paris, coords: None, tariff: &none, real: true, back: 7 * DAY };
        let rules = [(1, &morning), (2, &night), (3, &bath), (4, &back)];
        let from = Paris.from_local_datetime(&day("2026-12-19").and_hms_opt(0, 0, 0).unwrap()).earliest().unwrap().timestamp();
        let shape = |room_id| {
            let subject = Subject::Climate(Climate { device_id: 0, room_id, zone: None, traits: vec![], scenes: &scenes });
            let (segs, assumed) = segments(&world, &rules, &subject, from, from + DAY);
            assert!(assumed);
            segs.iter().map(|s| ((s.start - from) / 60, s.effect)).collect::<Vec<_>>()
        };
        let p = |profile_id| Some(Effect::Comfort { profile_id });
        // A Saturday; "the one planned at this hour" tells nothing by itself.
        assert_eq!(shape(None), vec![(0, p(2)), (480, p(1)), (1350, p(2))]);
        assert_eq!(shape(Some(7)), vec![(0, p(2)), (480, p(1)), (1140, p(3)), (1350, p(2))]);
    }

    #[test]
    fn a_zone_set_without_a_profile_shows_its_setpoint() {
        let set = |params: serde_json::Value| Step::Device { device_id: 4, trait_name: "climate.zone".into(), action: "set".into(), params: params.as_object().unwrap().clone() };
        let r = rule(
            vec![Trigger::Time { time: "07:00".into(), days: vec![] }],
            vec![],
            vec![set(serde_json::json!({"on": true, "setpoint": 21, "mode": "heating"})), Step::Wait { seconds: 3600 }, set(serde_json::json!({"on": false}))],
            vec![],
            vec![],
        );
        let scenes = HashMap::new();
        let zone = |device_id| Subject::Climate(Climate { device_id, room_id: None, zone: Some((1, 1, 4)), traits: vec!["climate.zone"], scenes: &scenes });
        let (list, _) = bars(&r, &zone(4), None, None, None, Paris, day("2026-12-21"));
        let off = Some(Effect::Set { on: Some(false), setpoint: None, to: None });
        assert_eq!(shape(&list[0]), vec![(0, 7, off), (7, 8, Some(Effect::Set { on: Some(true), setpoint: Some(21.0), to: Some("heating") })), (8, 24, off)]);
        assert!(!drives(&r, &zone(5)), "another zone");
    }
}

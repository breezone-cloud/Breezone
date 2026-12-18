//! Load shedding and open windows of the electric heaters.
//!
//! * **Load shedding** (off until an administrator switches it on): when the home draws more than
//!   its threshold (a share of the subscribed power of the contract of this server's home) for
//!   [`OVER_FOR`], the first device of the list that still draws gives way (a heater goes to Éco,
//!   Hors-gel or Arrêt, a relay is switched off), then the next one if that is not enough. Once the
//!   home draws less than [`restore_share`] of its subscription for [`UNDER_FOR`], they are put
//!   back one by one, the last first. The charger is not in the list: its own clamp sheds it.
//! * **Open window**: a room whose contact sensor stays open for its delay puts its heaters in
//!   Hors-gel; closed, they take back their mode. A window comes first: a heater held by a window
//!   is not shed.
//! * The mode chosen while a device is held is kept, and set when it is let go (the mode set from
//!   the page, or from the heater's own app: what the heater shows once it has settled).
//! * Only the devices of this server count: the meter and the subscription are those of this site.

use crate::db;
use crate::devices::{self, DeviceView};
use crate::AppState;
use serde::{Deserialize, Serialize};
use serde_json::{json, Map, Value};
use std::collections::{HashMap, HashSet};
use std::time::Duration;
use tokio::sync::Mutex;

/// The setting holding the [`Config`].
pub const SETTING: &str = "load_shedding";
/// The setting holding the [`WindowRule`] of each room.
pub const WINDOWS_SETTING: &str = "open_windows";
/// What is held, kept over a restart.
const HOLDS_SETTING: &str = "load_shedding_holds";
/// Over the threshold this long before a device gives way (seconds), and between two.
pub const OVER_FOR: i64 = 30;
/// Under the restore share this long before a device is put back, and between two.
pub const UNDER_FOR: i64 = 120;
/// Time a device takes to show what it was told: until then, what it shows is not taken as a
/// change by hand.
const SETTLE: i64 = 60;
/// The journal keeps this many events.
const JOURNAL: usize = 100;
const EVERY: Duration = Duration::from_secs(10);

/// What a device does while shed.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Action {
    Eco,
    Frost,
    Off,
}

impl Action {
    fn mode(self) -> &'static str {
        match self {
            Action::Eco => "eco",
            Action::Frost => "frost",
            Action::Off => "off",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct Entry {
    pub device_id: i64,
    pub action: Action,
}

/// Load shedding as an administrator set it.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Config {
    #[serde(default)]
    pub enabled: bool,
    /// Share of the subscribed power not to go over (%).
    #[serde(default = "default_threshold")]
    pub threshold: u8,
    /// In the order they give way; empty: every heater, in Éco.
    #[serde(default)]
    pub devices: Vec<Entry>,
}

fn default_threshold() -> u8 {
    90
}

impl Default for Config {
    fn default() -> Self {
        Self { enabled: false, threshold: default_threshold(), devices: vec![] }
    }
}

pub const MIN_THRESHOLD: u8 = 70;
pub const MAX_THRESHOLD: u8 = 100;

/// Devices are put back under this share of the subscription (%): 80 %, and always some way under
/// the threshold.
pub fn restore_share(threshold: u8) -> u8 {
    80.min(threshold.saturating_sub(10))
}

/// What a room does when one of its windows opens.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct WindowRule {
    pub enabled: bool,
    pub delay_minutes: i64,
}

impl Default for WindowRule {
    fn default() -> Self {
        Self { enabled: true, delay_minutes: 1 }
    }
}

pub const WINDOW_DELAYS: [i64; 4] = [0, 1, 2, 5];

/// A device that can be held, as it is now.
#[derive(Debug, Clone, PartialEq)]
pub struct Unit {
    pub device_id: i64,
    pub name: String,
    pub room_id: Option<i64>,
    pub online: bool,
    pub kind: UnitKind,
}

#[derive(Debug, Clone, PartialEq)]
pub enum UnitKind {
    /// Its mode and the modes it knows (empty: all).
    Heater {
        mode: Option<String>,
        modes: Vec<String>,
    },
    Relay {
        on: bool,
    },
}

impl Unit {
    /// What it shows, as a hold remembers it: a mode, or "on"/"off".
    fn shows(&self) -> Option<String> {
        match &self.kind {
            UnitKind::Heater { mode, .. } => mode.clone(),
            UnitKind::Relay { on } => Some(if *on { "on" } else { "off" }.into()),
        }
    }

    /// What it does when told `wanted` ("off" on a heater without it: Hors-gel, then Éco).
    fn target(&self, wanted: &str) -> String {
        match &self.kind {
            UnitKind::Heater { modes, .. } => {
                let knows = |m: &str| modes.is_empty() || modes.iter().any(|x| x == m);
                [wanted, "frost", "eco"].into_iter().find(|m| knows(m)).unwrap_or(wanted).to_string()
            }
            UnitKind::Relay { .. } => "off".into(),
        }
    }

    /// It still draws more than it would once shed this way.
    pub fn draws_over(&self, action: Action) -> bool {
        match &self.kind {
            UnitKind::Relay { on } => *on,
            UnitKind::Heater { mode, .. } => rank(mode.as_deref()) > rank(Some(self.target(action.mode()).as_str())),
        }
    }
}

/// How much a heater mode heats (more: higher).
fn rank(mode: Option<&str>) -> u8 {
    match mode {
        Some("off") => 0,
        Some("frost") => 1,
        Some("eco") => 2,
        Some("comfort_2") => 3,
        Some("comfort_1") => 4,
        // A schedule may ask for Confort at any time.
        _ => 5,
    }
}

/// Why a device is held.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Reason {
    Shed,
    Window,
}

/// A device Breezone holds.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Hold {
    /// What it showed before, or what was chosen since: set back when let go.
    pub chosen: String,
    /// Shed, and how.
    pub shed: Option<Action>,
    /// Held in Hors-gel by an open window.
    pub window: bool,
    pub since: i64,
    /// What it was told, and when.
    pub target: String,
    pub sent_at: i64,
}

impl Hold {
    pub fn reason(&self) -> Reason {
        if self.window {
            Reason::Window
        } else {
            Reason::Shed
        }
    }
}

/// Something that happened, for the journal of the day.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Event {
    pub at: i64,
    /// "shed", "restored", "window_open", "window_closed".
    pub kind: String,
    pub device_id: Option<i64>,
    pub room_id: Option<i64>,
    pub name: String,
    /// The mode it was put in.
    pub mode: Option<String>,
}

/// What a device must do: a heater mode, or a relay "on"/"off".
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Command {
    pub device_id: i64,
    pub set: String,
}

/// What a step reads.
pub struct Input<'a> {
    pub now: i64,
    /// Load shedding switched on, with the power not to go over and the one to come back under (W).
    pub shedding: Option<(&'a [Entry], f64, f64)>,
    /// Drawn from the grid now (W); none: no meter.
    pub grid: Option<f64>,
    pub units: &'a [Unit],
    /// Rooms with a window open now.
    pub open: &'a HashSet<i64>,
    pub windows: &'a HashMap<i64, WindowRule>,
}

/// The state of load shedding and of the open windows.
#[derive(Debug, Default, Clone, PartialEq, Serialize, Deserialize)]
pub struct Engine {
    pub holds: HashMap<i64, Hold>,
    /// The devices shed, in the order they gave way.
    pub order: Vec<i64>,
    #[serde(skip)]
    over_since: Option<i64>,
    #[serde(skip)]
    under_since: Option<i64>,
    /// Since when a window of each room is open.
    #[serde(skip)]
    open_since: HashMap<i64, i64>,
    /// Rooms whose heaters an open window holds.
    #[serde(skip)]
    pub windowed: HashSet<i64>,
    #[serde(skip)]
    pub journal: Vec<Event>,
}

impl Engine {
    fn note(&mut self, at: i64, kind: &str, unit: Option<&Unit>, room_id: Option<i64>, name: &str, mode: Option<String>) {
        self.journal.push(Event { at, kind: kind.into(), device_id: unit.map(|u| u.device_id), room_id, name: name.into(), mode });
        if self.journal.len() > JOURNAL {
            self.journal.remove(0);
        }
    }

    /// A mode chosen for a held device: kept, set when it is let go. `false`: not held.
    pub fn choose(&mut self, device_id: i64, mode: &str) -> bool {
        match self.holds.get_mut(&device_id) {
            Some(h) => {
                h.chosen = mode.to_string();
                true
            }
            None => false,
        }
    }

    /// Takes a device: told what its hold says now, or let go (its chosen mode set back).
    fn settle(&mut self, unit: &Unit, now: i64, out: &mut Vec<Command>) {
        let Some(h) = self.holds.get_mut(&unit.device_id) else { return };
        let wanted = if h.window { Some("frost".to_string()) } else { h.shed.map(|a| unit.target(a.mode())) };
        match wanted {
            Some(t) => {
                if h.target != t {
                    h.target = t.clone();
                    h.sent_at = now;
                    out.push(Command { device_id: unit.device_id, set: t });
                }
            }
            None => {
                let chosen = h.chosen.clone();
                self.holds.remove(&unit.device_id);
                self.order.retain(|id| *id != unit.device_id);
                if unit.shows().as_deref() != Some(chosen.as_str()) {
                    out.push(Command { device_id: unit.device_id, set: chosen });
                }
            }
        }
    }

    fn hold(&mut self, unit: &Unit, now: i64) -> &mut Hold {
        self.holds.entry(unit.device_id).or_insert_with(|| Hold {
            chosen: unit.shows().unwrap_or_else(|| "on".into()),
            shed: None,
            window: false,
            since: now,
            target: String::new(),
            sent_at: now,
        })
    }

    /// One look: what the devices must do.
    pub fn step(&mut self, i: &Input<'_>) -> Vec<Command> {
        let now = i.now;
        let mut out = vec![];
        let by_id: HashMap<i64, &Unit> = i.units.iter().map(|u| (u.device_id, u)).collect();

        // Gone devices are forgotten; one that shows something else than it was told, once it has
        // settled, was changed by hand: that is its choice now, and it is told again.
        self.holds.retain(|id, _| by_id.contains_key(id));
        self.order.retain(|id| by_id.contains_key(id));
        for (id, h) in self.holds.iter_mut() {
            let u = by_id[id];
            if !u.online || now - h.sent_at < SETTLE {
                continue;
            }
            if let Some(shows) = u.shows().filter(|s| *s != h.target) {
                h.chosen = shows;
                h.sent_at = now;
                out.push(Command { device_id: *id, set: h.target.clone() });
            }
        }

        // Open windows: the heaters of the room in Hors-gel once its delay is over.
        let rooms: HashSet<i64> = i.units.iter().filter(|u| matches!(u.kind, UnitKind::Heater { .. })).filter_map(|u| u.room_id).collect();
        for room in rooms {
            let rule = i.windows.get(&room).copied().unwrap_or_default();
            let open = rule.enabled && i.open.contains(&room);
            let since = if open { Some(*self.open_since.entry(room).or_insert(now)) } else { self.open_since.remove(&room) };
            let hold = open && since.is_some_and(|s| now - s >= rule.delay_minutes * 60);
            let heaters: Vec<&Unit> = i.units.iter().filter(|u| u.room_id == Some(room) && matches!(u.kind, UnitKind::Heater { .. })).collect();
            if hold && self.windowed.insert(room) {
                self.note(now, "window_open", None, Some(room), "", Some("frost".into()));
                for u in &heaters {
                    self.hold(u, now).window = true;
                    self.settle(u, now, &mut out);
                }
            } else if !hold && self.windowed.remove(&room) {
                self.note(now, "window_closed", None, Some(room), "", None);
                for u in &heaters {
                    if let Some(h) = self.holds.get_mut(&u.device_id) {
                        h.window = false;
                    }
                    self.settle(u, now, &mut out);
                }
            }
        }

        // Load shedding.
        let Some((entries, limit, restore)) = i.shedding else {
            // Switched off: everything shed is put back at once.
            self.over_since = None;
            self.under_since = None;
            for id in std::mem::take(&mut self.order).into_iter().rev() {
                if let Some(h) = self.holds.get_mut(&id) {
                    h.shed = None;
                }
                self.settle(by_id[&id], now, &mut out);
            }
            return out;
        };
        // No figure from the meter: things stay as they are.
        let Some(grid) = i.grid else { return out };
        if grid > limit {
            self.under_since = None;
            let since = *self.over_since.get_or_insert(now);
            if now - since >= OVER_FOR {
                let next = entries.iter().find_map(|e| {
                    let u = by_id.get(&e.device_id)?;
                    let held = self.holds.get(&e.device_id);
                    let free = held.is_none_or(|h| h.shed.is_none() && !h.window);
                    (free && u.online && u.draws_over(e.action)).then_some((*u, e.action))
                });
                if let Some((u, action)) = next {
                    self.hold(u, now).shed = Some(action);
                    self.order.push(u.device_id);
                    self.settle(u, now, &mut out);
                    self.note(now, "shed", Some(u), u.room_id, &u.name.clone(), Some(u.target(action.mode())));
                }
                self.over_since = Some(now);
            }
        } else if grid < restore {
            self.over_since = None;
            let since = *self.under_since.get_or_insert(now);
            if now - since >= UNDER_FOR {
                if let Some(id) = self.order.pop() {
                    let u = by_id[&id];
                    if let Some(h) = self.holds.get_mut(&id) {
                        h.shed = None;
                    }
                    let back = self.holds.get(&id).map(|h| h.chosen.clone());
                    self.settle(u, now, &mut out);
                    self.note(now, "restored", Some(u), u.room_id, &u.name.clone(), back);
                }
                self.under_since = Some(now);
            }
        } else {
            self.over_since = None;
            self.under_since = None;
        }
        out
    }
}

/// The devices of this server that can be held: its heaters and relays (not those of another
/// server, nor a charger).
pub fn units_of(devices: &[DeviceView]) -> Vec<Unit> {
    let has = |d: &DeviceView, t: &str| d.traits.iter().any(|x| x.starts_with(t));
    devices
        .iter()
        .filter(|d| d.node_id.is_none() && d.installation_id.is_none() && !has(d, "ev.charger@"))
        .filter_map(|d| {
            let kind = if has(d, "climate.heater@") {
                let modes = d.state.get("modes").and_then(Value::as_array).map(|m| m.iter().filter_map(|v| v.as_str().map(String::from)).collect()).unwrap_or_default();
                UnitKind::Heater { mode: d.state.get("mode").and_then(Value::as_str).map(String::from), modes }
            } else if has(d, "switch.relay@") && d.source_id.is_some() {
                UnitKind::Relay { on: d.state.get("on").and_then(Value::as_bool).unwrap_or(false) }
            } else {
                return None;
            };
            Some(Unit { device_id: d.id, name: d.name.clone(), room_id: d.room_id, online: d.available, kind })
        })
        .collect()
}

/// The rooms with a contact sensor of this server, and those with one open now.
pub fn contacts_of(devices: &[DeviceView]) -> (HashSet<i64>, HashSet<i64>) {
    let mut rooms = HashSet::new();
    let mut open = HashSet::new();
    for d in devices.iter().filter(|d| d.node_id.is_none() && d.installation_id.is_none() && d.traits.iter().any(|t| t.starts_with("sensor.contact@"))) {
        let Some(room) = d.room_id else { continue };
        rooms.insert(room);
        if d.available && d.state.get("open").and_then(Value::as_bool) == Some(true) {
            open.insert(room);
        }
    }
    (rooms, open)
}

/// The entries load shedding follows: those set, or every heater in Éco.
pub fn entries(config: &Config, units: &[Unit]) -> Vec<Entry> {
    if !config.devices.is_empty() {
        return config.devices.clone();
    }
    units.iter().filter(|u| matches!(u.kind, UnitKind::Heater { .. })).map(|u| Entry { device_id: u.device_id, action: Action::Eco }).collect()
}

// ---------------------------------------------------------------------------------------
// Running it
// ---------------------------------------------------------------------------------------

/// What the pages read of the last look.
#[derive(Debug, Clone, Default, Serialize)]
pub struct Snapshot {
    /// Drawn from the grid (W).
    pub grid: Option<f64>,
}

#[derive(Default)]
pub struct Shedding {
    engine: Mutex<Engine>,
    snapshot: tokio::sync::RwLock<Snapshot>,
    loaded: std::sync::atomic::AtomicBool,
}

impl Shedding {
    pub async fn engine(&self) -> Engine {
        self.engine.lock().await.clone()
    }

    pub async fn snapshot(&self) -> Snapshot {
        self.snapshot.read().await.clone()
    }

    /// See [`Engine::choose`]; kept over a restart.
    pub async fn choose(&self, state: &AppState, device_id: i64, mode: &str) -> bool {
        let mut e = self.engine.lock().await;
        let held = e.choose(device_id, mode);
        if held {
            save(state, &e).await;
        }
        held
    }
}

pub async fn config(state: &AppState) -> Config {
    db::get_setting(&state.db, SETTING).await.ok().flatten().and_then(|v| serde_json::from_str(&v).ok()).unwrap_or_default()
}

pub async fn windows(state: &AppState) -> HashMap<i64, WindowRule> {
    db::get_setting(&state.db, WINDOWS_SETTING).await.ok().flatten().and_then(|v| serde_json::from_str(&v).ok()).unwrap_or_default()
}

/// The subscribed power of this server's home (kVA).
pub async fn power_kva(state: &AppState) -> Option<f64> {
    let home = db::home_installation(&state.db).await.ok().flatten()?;
    db::contract(&state.db, home).await.ok().flatten()?.power_kva.filter(|p| *p > 0.0)
}

async fn save(state: &AppState, e: &Engine) {
    let value = serde_json::to_string(e).unwrap_or_default();
    if let Err(err) = db::set_setting(&state.db, HOLDS_SETTING, &value).await {
        tracing::error!("load shedding: {err}");
    }
}

async fn send(state: &AppState, d: &DeviceView, set: &str) -> Result<(), String> {
    let heater = d.traits.iter().any(|t| t.starts_with("climate.heater@"));
    let (trait_name, params) = if heater { ("climate.heater", json!({ "mode": set })) } else { ("switch.relay", json!({ "on": set == "on" })) };
    let input = devices::ActionInput { trait_name: trait_name.into(), action: "set".into(), params: params.as_object().cloned().unwrap_or_else(Map::new) };
    devices::apply(state, d, &input, "Breezone").await.map_err(|e| e.message.en)
}

/// Looks once (at `now`): sends what the devices must do.
pub async fn tick(state: &AppState, now: i64) {
    let devices = match devices::list(state).await {
        Ok(d) => d,
        Err(e) => return tracing::error!("load shedding: {}", e.message.en),
    };
    let units = units_of(&devices);
    let (_, open) = contacts_of(&devices);
    let config = config(state).await;
    let kva = power_kva(state).await;
    let grid = if config.enabled { crate::energy::live_of(&state.db, &devices).await.ok().and_then(|l| l.live.flows.grid) } else { None };
    let entries = entries(&config, &units);
    let shedding = match (config.enabled, kva) {
        (true, Some(kva)) => Some((entries.as_slice(), kva * 1000.0 * f64::from(config.threshold) / 100.0, kva * 1000.0 * f64::from(restore_share(config.threshold)) / 100.0)),
        _ => None,
    };
    let windows = windows(state).await;
    let mut engine = state.shedding.engine.lock().await;
    if !state.shedding.loaded.swap(true, std::sync::atomic::Ordering::Relaxed) {
        if let Some(saved) = db::get_setting(&state.db, HOLDS_SETTING).await.ok().flatten().and_then(|v| serde_json::from_str::<Engine>(&v).ok()) {
            engine.holds = saved.holds;
            engine.order = saved.order;
        }
    }
    let before = (engine.holds.clone(), engine.order.clone());
    let journal = engine.journal.len();
    let commands = engine.step(&Input { now, shedding, grid, units: &units, open: &open, windows: &windows });
    if (engine.holds.clone(), engine.order.clone()) != before {
        save(state, &engine).await;
    }
    let events: Vec<Event> = engine.journal[journal.min(engine.journal.len())..].to_vec();
    drop(engine);
    *state.shedding.snapshot.write().await = Snapshot { grid };
    for c in commands {
        let Some(d) = devices.iter().find(|d| d.id == c.device_id) else { continue };
        if let Err(e) = send(state, d, &c.set).await {
            tracing::warn!("load shedding: {}: {e}", d.name);
        }
    }
    for e in events.iter().filter(|e| e.kind == "shed" || e.kind == "restored") {
        let text = if e.kind == "shed" {
            crate::text!("Délestage : {} cède", "Load shedding: {} gives way", "Deslastre: {} cede", e.name.clone())
        } else {
            crate::text!("Délestage : {} reprend", "Load shedding: {} is back", "Deslastre: {} vuelve", e.name.clone())
        };
        state.hub.log("automation", "info", None, Some("Breezone"), text, None).await;
    }
}

pub async fn run_loop(state: AppState) {
    let mut ticker = tokio::time::interval(EVERY);
    ticker.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Skip);
    loop {
        ticker.tick().await;
        tick(&state, db::now()).await;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn heater(id: i64, room: i64, mode: &str) -> Unit {
        Unit { device_id: id, name: format!("R{id}"), room_id: Some(room), online: true, kind: UnitKind::Heater { mode: Some(mode.into()), modes: vec![] } }
    }

    fn set(id: i64, s: &str) -> Command {
        Command { device_id: id, set: s.into() }
    }

    struct World {
        engine: Engine,
        units: Vec<Unit>,
        open: HashSet<i64>,
        windows: HashMap<i64, WindowRule>,
        entries: Vec<Entry>,
        on: bool,
    }

    impl World {
        fn new(units: Vec<Unit>) -> Self {
            let entries = entries(&Config::default(), &units);
            Self { engine: Engine::default(), units, open: HashSet::new(), windows: HashMap::new(), entries, on: true }
        }

        /// One look at `now` with `grid` W drawn (limit 8 100 W, back under 7 200 W): the commands,
        /// applied to the devices as a heater would.
        fn step(&mut self, now: i64, grid: f64) -> Vec<Command> {
            let shedding = self.on.then_some((self.entries.as_slice(), 8100.0, 7200.0));
            let c = self.engine.step(&Input { now, shedding, grid: Some(grid), units: &self.units, open: &self.open, windows: &self.windows });
            for cmd in &c {
                self.show(cmd.device_id, &cmd.set);
            }
            c
        }

        fn show(&mut self, id: i64, s: &str) {
            let u = self.units.iter_mut().find(|u| u.device_id == id).unwrap();
            match &mut u.kind {
                UnitKind::Heater { mode, .. } => *mode = Some(s.into()),
                UnitKind::Relay { on } => *on = s == "on",
            }
        }
    }

    #[test]
    fn over_the_threshold_heaters_give_way_one_by_one_then_come_back_the_last_first() {
        let mut w = World::new(vec![heater(1, 10, "comfort"), heater(2, 20, "schedule"), heater(3, 30, "eco")]);
        assert!(w.step(0, 8500.0).is_empty(), "30 s first");
        assert_eq!(w.step(30, 8500.0), vec![set(1, "eco")]);
        assert!(w.step(40, 8500.0).is_empty(), "30 s between two");
        assert_eq!(w.step(60, 8500.0), vec![set(2, "eco")]);
        // The third is in Éco already: nothing more to shed.
        assert!(w.step(90, 8500.0).is_empty());
        assert_eq!(w.engine.journal.iter().filter(|e| e.kind == "shed").count(), 2);
        // Between the two lines: nothing moves.
        assert!(w.step(100, 7800.0).is_empty());
        assert!(w.step(300, 7800.0).is_empty());
        // Under 80 % for 2 minutes: the last one first, back to its schedule.
        assert!(w.step(310, 5000.0).is_empty());
        assert_eq!(w.step(430, 5000.0), vec![set(2, "schedule")]);
        assert_eq!(w.step(550, 5000.0), vec![set(1, "comfort")]);
        assert!(w.engine.holds.is_empty());
    }

    #[test]
    fn a_mode_chosen_while_shed_is_set_when_let_go() {
        let mut w = World::new(vec![heater(1, 10, "comfort")]);
        w.step(0, 9000.0);
        assert_eq!(w.step(30, 9000.0), vec![set(1, "eco")]);
        // From the page: kept, nothing sent.
        assert!(w.engine.choose(1, "comfort_1"));
        assert!(w.step(40, 9000.0).is_empty());
        // From the heater's own app, once it has settled: kept, and shed again.
        w.show(1, "comfort_2");
        assert_eq!(w.step(120, 9000.0), vec![set(1, "eco")]);
        w.step(200, 1000.0);
        assert_eq!(w.step(320, 1000.0), vec![set(1, "comfort_2")]);
    }

    #[test]
    fn an_open_window_puts_the_room_in_frost_after_its_delay_and_comes_first() {
        let mut w = World::new(vec![heater(1, 10, "comfort"), heater(2, 20, "comfort")]);
        w.open.insert(10);
        assert!(w.step(0, 1000.0).is_empty(), "a minute first");
        assert_eq!(w.step(60, 1000.0), vec![set(1, "frost")]);
        assert_eq!(w.engine.holds[&1].reason(), Reason::Window);
        // Over the threshold: the window's heater is not taken, the next one is.
        w.step(70, 9000.0);
        assert_eq!(w.step(100, 9000.0), vec![set(2, "eco")]);
        // Closed: back to Confort at once, the other stays shed.
        w.open.clear();
        assert_eq!(w.step(110, 7800.0), vec![set(1, "comfort")]);
        assert_eq!(w.engine.journal.last().unwrap().kind, "window_closed");
        assert!(w.engine.holds.contains_key(&2));
    }

    #[test]
    fn a_window_rule_switched_off_or_a_short_opening_does_nothing() {
        let mut w = World::new(vec![heater(1, 10, "comfort")]);
        w.windows.insert(10, WindowRule { enabled: true, delay_minutes: 2 });
        w.open.insert(10);
        w.step(0, 0.0);
        assert!(w.step(60, 0.0).is_empty());
        w.open.clear();
        assert!(w.step(90, 0.0).is_empty());
        w.windows.insert(10, WindowRule { enabled: false, delay_minutes: 0 });
        w.open.insert(10);
        assert!(w.step(100, 0.0).is_empty());
        assert!(w.step(500, 0.0).is_empty());
    }

    #[test]
    fn a_shed_room_whose_window_opens_then_closes_stays_shed() {
        let mut w = World::new(vec![heater(1, 10, "comfort")]);
        w.windows.insert(10, WindowRule { enabled: true, delay_minutes: 0 });
        w.step(0, 9000.0);
        assert_eq!(w.step(30, 9000.0), vec![set(1, "eco")]);
        w.open.insert(10);
        assert_eq!(w.step(40, 7800.0), vec![set(1, "frost")]);
        w.open.clear();
        assert_eq!(w.step(50, 7800.0), vec![set(1, "eco")], "still shed");
        w.step(60, 1000.0);
        assert_eq!(w.step(180, 1000.0), vec![set(1, "comfort")]);
    }

    #[test]
    fn switched_off_everything_comes_back_at_once() {
        let mut w = World::new(vec![heater(1, 10, "comfort"), heater(2, 20, "comfort")]);
        w.step(0, 9000.0);
        w.step(30, 9000.0);
        w.step(60, 9000.0);
        w.on = false;
        assert_eq!(w.step(70, 9000.0), vec![set(2, "comfort"), set(1, "comfort")]);
        assert!(w.engine.holds.is_empty());
    }

    #[test]
    fn a_relay_is_switched_off_and_on_again_and_off_falls_back_on_a_known_mode() {
        let relay = Unit { device_id: 5, name: "Chauffe-eau".into(), room_id: None, online: true, kind: UnitKind::Relay { on: true } };
        let pilot = Unit { kind: UnitKind::Heater { mode: Some("comfort".into()), modes: vec!["comfort".into(), "eco".into(), "frost".into()] }, ..heater(1, 10, "comfort") };
        let mut w = World::new(vec![relay, pilot]);
        w.entries = vec![Entry { device_id: 5, action: Action::Off }, Entry { device_id: 1, action: Action::Off }];
        w.step(0, 9000.0);
        assert_eq!(w.step(30, 9000.0), vec![set(5, "off")]);
        assert_eq!(w.step(60, 9000.0), vec![set(1, "frost")], "no Arrêt on this one");
        w.step(70, 0.0);
        assert_eq!(w.step(190, 0.0), vec![set(1, "comfort")]);
        assert_eq!(w.step(310, 0.0), vec![set(5, "on")]);
    }

    #[test]
    fn the_restore_line_stays_under_the_threshold() {
        assert_eq!(restore_share(90), 80);
        assert_eq!(restore_share(85), 75);
        assert_eq!(restore_share(70), 60);
    }

    /// Only this server's devices: nothing of another server's home, nor a zone of an installation.
    #[test]
    fn nothing_of_another_installation_is_held() {
        let device = |id: i64, node: Option<i64>, inst: Option<i64>, t: &str| DeviceView {
            id,
            kind: t.into(),
            traits: vec![format!("{t}@1")],
            source: "m".into(),
            source_id: Some(1),
            installation_id: inst,
            node_id: node,
            reference: Value::Null,
            name: format!("D{id}"),
            room_id: Some(10),
            state: json!({"mode": "comfort", "open": true, "on": true}),
            available: true,
            role: None,
            measures: Default::default(),
            position: 0,
            can_control: true,
            usage: None,
            keep_on: false,
            auto_off: None,
            favorite: false,
            apart: false,
        };
        let devices = vec![
            device(1, None, None, "climate.heater"),
            device(2, Some(7), None, "climate.heater"),
            device(3, None, Some(4), "climate.heater"),
            device(4, None, None, "sensor.contact"),
            device(5, Some(7), None, "sensor.contact"),
            device(6, None, None, "ev.charger"),
        ];
        assert_eq!(units_of(&devices).iter().map(|u| u.device_id).collect::<Vec<_>>(), vec![1]);
        let (rooms, open) = contacts_of(&devices[4..]);
        assert!(rooms.is_empty() && open.is_empty(), "another server's window");
    }
}

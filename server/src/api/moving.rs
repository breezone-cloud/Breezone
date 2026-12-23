//! The import itself, once the report of another box was read and what to take was chosen: the
//! rooms, the modules, a source or an account for each integration with the access it had, then each
//! device in its room as it answers. It only adds: nothing of this home is changed or replaced, and
//! the other box is never contacted.
//!
//! It runs in the background. What it did and what is left to do is kept (`KEY`), never a secret:
//! those are encrypted with their source or account, or wiped with the session at the end.

use std::collections::{BTreeSet, HashMap, HashSet};
use std::time::Duration;

use axum::extract::{Path, State};
use axum::http::StatusCode;
use axum::Json;
use futures_util::StreamExt;
use serde::{Deserialize, Serialize};
use serde_json::Value;

use super::radio_state::{self, Containers};
use super::sources::SourceInput;
use crate::accounts;
use crate::auth::AdminUser;
use crate::db;
use crate::error::{ApiError, ApiResult};
use crate::import::access::{self, Access, Need};
use crate::import::mapping::{self, Fate, Radio};
use crate::import::model::{Home, Integration, Source};
use crate::import::place::{self, Given, Wanted};
use crate::import::{self as imp, Session};
use crate::modules::manifest::Role;
use crate::traits::Label;
use crate::AppState;

const KEY: &str = "import_last";
/// How long a device that does not answer is waited for, to be put in its room.
const WAIT_S: i64 = 7 * 24 * 3600;
/// How many sources are read at once at the end.
const AT_ONCE: usize = 6;
/// A source that takes longer is read by the usual rounds.
const READ: Duration = Duration::from_secs(30);
/// Names listed in a task.
const MAX_NAMES: usize = 200;

/// What is kept of an import is read, changed and written by one at a time.
static STORE: tokio::sync::Mutex<()> = tokio::sync::Mutex::const_new(());

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
struct Moved {
    source: Option<Source>,
    /// The name the box gave the home.
    home: Option<String>,
    started_at: i64,
    finished_at: Option<i64>,
    /// Breezone stopped before the end: what was added stays, the rest is to be imported again.
    #[serde(default)]
    interrupted: bool,
    rooms: Rooms,
    /// The modules installed from the library.
    modules: Vec<String>,
    integrations: Progress,
    /// Those this home already had.
    already: usize,
    /// Devices of the integrations added.
    expected: usize,
    placed: usize,
    sources: Vec<i64>,
    tasks: Vec<Task>,
    waiting: Vec<Waiting>,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
struct Rooms {
    created: usize,
    merged: usize,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
struct Progress {
    total: usize,
    done: usize,
}

/// A source whose devices are to be put in their rooms.
#[derive(Debug, Clone, Serialize, Deserialize)]
struct Waiting {
    source_id: i64,
    wanted: Vec<Wanted>,
    /// The devices already looked at: moved since by hand, they are left alone.
    seen: Vec<i64>,
    since: i64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
enum Kind {
    /// See `Need`.
    Account,
    Pair,
    Address,
    /// Its module could not be installed.
    Module,
    /// Its module refused what the box had.
    Refused,
    Zigbee2mqtt,
    Zha,
    ZwaveJs,
    Matter,
    /// To be made again by hand.
    Scenes,
    Automations,
}

/// Something left to do by the user.
#[derive(Debug, Clone, Serialize, Deserialize)]
struct Task {
    key: String,
    kind: Kind,
    /// The integration, as the box named it.
    title: Option<String>,
    module: Option<String>,
    devices: usize,
    names: Vec<String>,
    error: Option<Label>,
    done: bool,
}

impl Task {
    fn new(key: impl Into<String>, kind: Kind) -> Self {
        Task { key: key.into(), kind, title: None, module: None, devices: 0, names: vec![], error: None, done: false }
    }
}

fn label(e: &ApiError) -> Label {
    Label { fr: e.message.fr.clone(), en: e.message.en.clone(), es: e.message.es.clone() }
}

async fn stored(state: &AppState) -> ApiResult<Option<Moved>> {
    Ok(db::get_setting(&state.db, KEY).await?.and_then(|s| serde_json::from_str(&s).ok()))
}

async fn store(state: &AppState, m: &Moved) -> ApiResult<()> {
    Ok(db::set_setting(&state.db, KEY, &serde_json::to_string(m).map_err(|e| ApiError::internal(e.to_string()))?).await?)
}

/// Changes what is kept of the import; nothing when there is none.
async fn change(state: &AppState, f: impl FnOnce(&mut Moved)) -> ApiResult<()> {
    let _one = STORE.lock().await;
    if let Some(mut m) = stored(state).await? {
        f(&mut m);
        store(state, &m).await?;
    }
    Ok(())
}

#[derive(Serialize)]
pub(super) struct View {
    source: Option<Source>,
    home: Option<String>,
    started_at: i64,
    finished_at: Option<i64>,
    running: bool,
    interrupted: bool,
    rooms: Rooms,
    modules: Vec<String>,
    integrations: Progress,
    already: usize,
    devices: Devices,
    /// The sources added that have not answered yet, by name: their devices are put in their rooms
    /// as soon as they do.
    silent: Vec<String>,
    tasks: Vec<Task>,
    /// Whether the radio containers the tasks left call for are there.
    containers: Containers,
}

#[derive(Serialize)]
struct Devices {
    /// Those the box had, of the integrations added.
    expected: usize,
    /// Those Breezone has now.
    found: usize,
    placed: usize,
}

async fn view(state: &AppState, m: Moved) -> ApiResult<View> {
    let mine: HashSet<i64> = m.sources.iter().copied().collect();
    let found = db::list_devices(&state.db).await?.iter().filter(|d| d.source_id.is_some_and(|s| mine.contains(&s))).count();
    let mut silent = vec![];
    for s in db::list_sources(&state.db).await?.into_iter().filter(|s| mine.contains(&s.id) && s.enabled) {
        if state.drivers.status(s.id).await.is_none_or(|st| st.state != "online") {
            silent.push(s.name);
        }
    }
    let mut tasks = m.tasks;
    if tasks.iter().any(|t| t.kind == Kind::Account && !t.done) {
        // Connected since: done by itself.
        let connected: HashSet<&str> = accounts::list(state).await?.into_iter().filter(|a| a.connected && !a.service).map(|a| a.kind).collect();
        for t in tasks.iter_mut().filter(|t| t.kind == Kind::Account) {
            t.done |= t.module.as_deref().is_some_and(|id| connected.contains(id));
        }
    }
    let left = |kinds: &[Kind]| tasks.iter().any(|t| !t.done && kinds.contains(&t.kind));
    let wanted = radio_state::Wanted { zigbee: left(&[Kind::Zigbee2mqtt, Kind::Zha]), zwave: left(&[Kind::ZwaveJs]), matter: left(&[Kind::Matter]) };
    let containers = radio_state::of(state, wanted).await?;
    Ok(View {
        source: m.source,
        home: m.home,
        started_at: m.started_at,
        running: m.finished_at.is_none(),
        finished_at: m.finished_at,
        interrupted: m.interrupted,
        rooms: m.rooms,
        modules: m.modules,
        integrations: m.integrations,
        already: m.already,
        devices: Devices { expected: m.expected, found, placed: m.placed },
        silent,
        tasks,
        containers,
    })
}

/// `GET /api/import/last`: the import running, or the last one with what is left to do; `null` when
/// there never was one.
pub(super) async fn last(State(state): State<AppState>, _admin: AdminUser) -> ApiResult<Json<Option<View>>> {
    Ok(Json(match stored(&state).await? {
        Some(m) => Some(view(&state, m).await?),
        None => None,
    }))
}

#[derive(Deserialize)]
pub(super) struct TaskInput {
    done: bool,
}

/// `PUT /api/import/last/tasks/{key}`: ticks a task off, or back.
pub(super) async fn set_task(State(state): State<AppState>, _admin: AdminUser, Path(key): Path<String>, Json(input): Json<TaskInput>) -> ApiResult<Json<View>> {
    let mut known = false;
    change(&state, |m| {
        if let Some(t) = m.tasks.iter_mut().find(|t| t.key == key) {
            t.done = input.done;
            known = true;
        }
    })
    .await?;
    if !known {
        return Err(ApiError::not_found("unknown task"));
    }
    let m = stored(&state).await?.ok_or_else(|| ApiError::not_found("no import"))?;
    Ok(Json(view(&state, m).await?))
}

#[derive(Deserialize)]
pub(super) struct RunInput {
    #[serde(default)]
    rooms: Vec<RoomChoice>,
    /// The integrations to take, by id.
    #[serde(default)]
    integrations: Vec<String>,
}

#[derive(Deserialize)]
struct RoomChoice {
    id: String,
    /// Its name in Breezone: a room of that name, if there is one, is the same.
    name: String,
}

/// `POST /api/import/{id}/run`: takes what was chosen of the home read, in the background.
pub(super) async fn run(State(state): State<AppState>, AdminUser(admin): AdminUser, Path(id): Path<String>, Json(input): Json<RunInput>) -> ApiResult<(StatusCode, Json<View>)> {
    let known = imp::with(admin.id, &id, |s| {
        input.rooms.iter().all(|r| s.home.rooms.iter().any(|h| h.id == r.id)) && input.integrations.iter().all(|i| s.home.integrations.iter().any(|h| h.id == *i))
    })
    .ok_or_else(super::import::gone)?;
    if !known {
        return Err(ApiError::bad_request("a room or an integration is not in this home"));
    }
    if input.rooms.iter().any(|r| r.name.trim().is_empty()) {
        return Err(ApiError::bad_request(crate::text!("le nom de la pièce est vide", "the room name is empty", "el nombre de la habitación está vacío")));
    }
    let (session, begun) = {
        let _one = STORE.lock().await;
        if stored(&state).await?.is_some_and(|m| m.finished_at.is_none()) {
            return Err(ApiError::new(StatusCode::CONFLICT, crate::text!("Un import est déjà en cours", "An import is already running", "Ya hay una importación en curso")));
        }
        let session = imp::take(admin.id, &id).ok_or_else(super::import::gone)?;
        let begun = Moved {
            source: Some(session.source),
            home: session.home.name.clone(),
            started_at: chrono::Utc::now().timestamp(),
            integrations: Progress { total: input.integrations.len(), done: 0 },
            ..Default::default()
        };
        store(&state, &begun).await?;
        (session, begun)
    };
    let answer = view(&state, begun).await?;
    let who = admin.username;
    tokio::spawn(async move {
        let running = tokio::spawn({
            let state = state.clone();
            async move { import(&state, &who, session, input).await }
        });
        let whole = match running.await {
            Ok(Ok(())) => true,
            Ok(Err(e)) => {
                tracing::error!("import stopped: {}", e.message.en);
                false
            }
            Err(e) => {
                tracing::error!("import stopped: {e}");
                false
            }
        };
        let _ = change(&state, |m| {
            m.finished_at = Some(chrono::Utc::now().timestamp());
            m.interrupted = !whole;
        })
        .await;
    });
    Ok((StatusCode::ACCEPTED, Json(answer)))
}

async fn import(state: &AppState, who: &str, session: Session, input: RunInput) -> ApiResult<()> {
    let home = &session.home;
    let rooms = take_rooms(state, &input.rooms).await?;
    let wanted: HashSet<&str> = input.integrations.iter().map(String::as_str).collect();
    let chosen: Vec<(&Integration, &'static str)> = home
        .integrations
        .iter()
        .filter(|i| wanted.contains(i.id.as_str()))
        .filter_map(|i| match mapping::fate(&i.kind) {
            Some(Fate::Module(m)) => Some((i, m)),
            _ => None,
        })
        .collect();

    let mut tasks: Vec<Task> = vec![];
    // Those not chosen whose access does not carry over are still told, without their module.
    let refused = install(state, who, chosen.iter().map(|(_, m)| *m).collect()).await?;
    let mut added = vec![];
    for (i, module) in &chosen {
        if let Some(e) = refused.get(module) {
            tasks.push(Task {
                title: title(i),
                module: Some((*module).into()),
                devices: count(home, i),
                error: Some(e.clone()),
                ..Task::new(format!("integration:{}", i.id), Kind::Module)
            });
        } else {
            let taken = take(state, who, home, i, module, &rooms).await?;
            tasks.extend(taken.task);
            added.extend(taken.sources.iter().map(|w| w.source_id));
            change(state, |m| {
                m.already += usize::from(taken.already);
                m.expected += taken.sources.iter().map(|w| w.wanted.len()).sum::<usize>();
                m.sources.extend(taken.sources.iter().map(|w| w.source_id));
                m.waiting.extend(taken.sources);
            })
            .await?;
        }
        change(state, |m| m.integrations.done += 1).await?;
    }
    for i in home.integrations.iter().filter(|i| !wanted.contains(i.id.as_str())) {
        if let Some(Fate::Module(module)) = mapping::fate(&i.kind) {
            if access::of(home, i).is_empty() && !has(state, module).await? {
                tasks.push(reconnect(home, i, module));
            }
        }
    }
    tasks.extend(left(state, home).await?);
    change(state, |m| m.tasks = tasks).await?;

    state.drivers.reload().await?;
    futures_util::stream::iter(added)
        .for_each_concurrent(AT_ONCE, |id| async move {
            let _ = tokio::time::timeout(READ, state.drivers.poll(id)).await;
        })
        .await;
    put_in_rooms(state).await?;
    let text = crate::text!(
        "Import depuis une autre box : {0} intégrations ajoutées",
        "Import from another box: {0} integrations added",
        "Importación desde otro sistema: {0} integraciones añadidas",
        chosen.len()
    );
    state.hub.log("system", "info", None, Some(who), text, None).await;
    Ok(())
}

/// The rooms this server can give to its own devices: not those holding only what another Breezone
/// server shares with it.
async fn own_rooms(state: &AppState) -> ApiResult<Vec<db::Room>> {
    let shared: HashSet<i64> = db::list_sources(&state.db).await?.into_iter().filter(|s| s.driver == crate::node_devices::NODE_DRIVER).map(|s| s.id).collect();
    let (theirs, ours): (Vec<_>, Vec<_>) = db::list_devices(&state.db).await?.into_iter().partition(|d| d.source_id.is_some_and(|s| shared.contains(&s)));
    let ours: HashSet<i64> = ours.iter().filter_map(|d| d.room_id).collect();
    let theirs: HashSet<i64> = theirs.iter().filter_map(|d| d.room_id).filter(|r| !ours.contains(r)).collect();
    Ok(db::list_rooms(&state.db).await?.into_iter().filter(|r| !theirs.contains(&r.id)).collect())
}

/// The rooms chosen: by their id there, their id here. One of the same name is the same room.
async fn take_rooms(state: &AppState, chosen: &[RoomChoice]) -> ApiResult<HashMap<String, i64>> {
    let mut here = own_rooms(state).await?;
    let before = here.len();
    let mut merged = HashSet::new();
    let mut out = HashMap::new();
    for r in chosen {
        let name: String = r.name.trim().chars().take(60).collect();
        let id = match here.iter().position(|h| h.name.trim().to_lowercase() == name.to_lowercase()) {
            Some(n) => {
                if n < before {
                    merged.insert(here[n].id);
                }
                here[n].id
            }
            None => {
                let room = db::insert_room(&state.db, &name, here.len() as i64).await?;
                here.push(room);
                here[here.len() - 1].id
            }
        };
        out.insert(r.id.clone(), id);
    }
    let created = here.len() - before;
    change(state, |m| m.rooms = Rooms { created, merged: merged.len() }).await?;
    Ok(out)
}

/// Installs the modules missing. Gives those that could not be, and why.
async fn install(state: &AppState, who: &str, modules: BTreeSet<&'static str>) -> ApiResult<HashMap<&'static str, Label>> {
    let mut refused = HashMap::new();
    for id in modules {
        if crate::modules::installed_dir(id).is_some() {
            continue;
        }
        let input = super::modules::InstallInput { id: id.into(), repository: None, version: None };
        match super::modules::from_library(state, who, &input).await {
            Ok(()) => change(state, |m| m.modules.push(id.into())).await?,
            Err(e) => {
                refused.insert(id, label(&e));
            }
        }
    }
    Ok(refused)
}

#[derive(Default)]
struct Taken {
    sources: Vec<Waiting>,
    already: bool,
    task: Option<Task>,
}

fn title(i: &Integration) -> Option<String> {
    Some(i.title.trim().to_string()).filter(|t| !t.is_empty())
}

fn count(home: &Home, i: &Integration) -> usize {
    access::devices_of(home, &i.id).count()
}

fn reconnect(home: &Home, i: &Integration, module: &str) -> Task {
    let kind = match access::need(module) {
        Need::Account => Kind::Account,
        Need::Pair => Kind::Pair,
        Need::Address => Kind::Address,
    };
    Task { title: title(i), module: Some(module.into()), devices: count(home, i), ..Task::new(format!("integration:{}", i.id), kind) }
}

/// This home already uses the module: one of its sources, or its account.
async fn has(state: &AppState, module: &str) -> ApiResult<bool> {
    Ok(db::list_sources(&state.db).await?.iter().any(|s| s.driver == module) || accounts::list(state).await?.iter().any(|a| a.kind == module && a.connected && !a.service))
}

/// A source or an account for an integration, with the access it had.
async fn take(state: &AppState, who: &str, home: &Home, i: &Integration, module: &'static str, rooms: &HashMap<String, i64>) -> ApiResult<Taken> {
    let Some(m) = crate::modules::manifest(module) else { return Ok(Taken::default()) };
    let mut all = access::of(home, i);
    if all.is_empty() {
        let already = has(state, module).await?;
        return Ok(Taken { already, task: (!already).then(|| reconnect(home, i, module)), ..Default::default() });
    }
    let wanted = |device: Option<&str>| -> Vec<Wanted> {
        access::devices_of(home, &i.id).filter(|d| device.is_none_or(|id| d.id == id)).map(|d| Wanted::new(d, d.room.as_ref().and_then(|r| rooms.get(r)).copied())).collect()
    };
    let waiting = |source_id: i64, device: Option<&str>| Waiting { source_id, wanted: wanted(device), seen: vec![], since: chrono::Utc::now().timestamp() };
    let refused = |e: &ApiError| Task {
        title: title(i),
        module: Some(module.into()),
        devices: count(home, i),
        error: Some(label(e)),
        ..Task::new(format!("integration:{}", i.id), Kind::Refused)
    };
    let mut taken = Taken::default();
    if m.has(Role::Account) {
        if has(state, module).await? {
            return Ok(Taken { already: true, ..Default::default() });
        }
        let fields = Value::Object(std::mem::take(&mut all[0].fields.0));
        match super::linked::connect_as(state, who, module, &fields).await {
            Ok(()) => taken.sources.extend(db::list_sources(&state.db).await?.iter().filter(|s| s.driver == module).map(|s| waiting(s.id, None))),
            Err(e) => taken.task = Some(refused(&e)),
        }
        return Ok(taken);
    }
    if !m.has(Role::Driver) {
        // A service that asks nothing: it is there once its module is.
        return Ok(taken);
    }
    for mut a in all {
        let device = a.device.as_deref().and_then(|id| home.devices.iter().find(|d| d.id == id));
        let name = device.map(|d| d.name.clone()).or_else(|| title(i)).unwrap_or_else(|| m.name.fr.clone());
        if m.config.iter().any(|f| f.name == "name") {
            a.fields.0.insert("name".into(), Value::from(name.clone()));
        }
        if known(state, module, &a).await? {
            taken.already = true;
            continue;
        }
        let config = Value::Object(a.fields.0.clone());
        let input = SourceInput { driver: module.into(), name, config, enabled: true };
        match super::sources::add(state, input, a.paired.as_ref().map(|s| s.expose())).await {
            Ok(id) => taken.sources.push(waiting(id, a.device.as_deref())),
            Err(e) => taken.task = Some(refused(&e)),
        }
    }
    Ok(taken)
}

/// This home already has a source of the module at the same address, or, without an address, with
/// the same settings.
async fn known(state: &AppState, module: &str, a: &Access) -> ApiResult<bool> {
    let host = |v: &Value| v.as_str().map(access::bare_host).filter(|h| !h.is_empty());
    let new = &a.fields.0;
    let at = new.get("host").and_then(host);
    Ok(db::list_sources(&state.db).await?.iter().filter(|s| s.driver == module).any(|s| {
        let config: Value = serde_json::from_str(&s.config).unwrap_or(Value::Null);
        if at.is_some() {
            return host(&config["host"]) == at;
        }
        let secret: Value = s.secret.as_deref().and_then(|s| crate::crypto::decrypt(&state.data_key, s)).and_then(|s| serde_json::from_str(&s).ok()).unwrap_or(Value::Null);
        new.iter().filter(|(k, _)| *k != "name").all(|(k, v)| config[k] == *v || secret[k] == *v)
    }))
}

/// What the import does not do by itself: the radio networks, the scenes and the automations.
async fn left(state: &AppState, home: &Home) -> ApiResult<Vec<Task>> {
    let kinds: HashMap<&str, Option<Fate>> = home.integrations.iter().map(|i| (i.id.as_str(), mapping::fate(&i.kind))).collect();
    let mut radios: Vec<(Kind, &str, Vec<String>)> =
        vec![(Kind::Zigbee2mqtt, "radio:zigbee2mqtt", vec![]), (Kind::Zha, "radio:zha", vec![]), (Kind::ZwaveJs, "radio:zwave_js", vec![]), (Kind::Matter, "radio:matter", vec![])];
    let mut airzone = 0;
    for d in &home.devices {
        let fate =
            if mapping::is_zigbee2mqtt(&d.identifiers) { Some(Fate::Radio(Radio::Zigbee2mqtt)) } else { d.integration.as_deref().and_then(|i| kinds.get(i).copied().flatten()) };
        let n = match fate {
            Some(Fate::Radio(Radio::Zigbee2mqtt)) => 0,
            Some(Fate::Radio(Radio::Zha)) => 1,
            Some(Fate::Radio(Radio::ZwaveJs)) => 2,
            Some(Fate::Radio(Radio::Matter)) => 3,
            Some(Fate::Builtin) => {
                airzone += 1;
                continue;
            }
            _ => continue,
        };
        radios[n].2.push(d.name.clone());
    }
    let list = |mut names: Vec<String>| {
        names.sort_by_key(|n| n.to_lowercase());
        names.truncate(MAX_NAMES);
        names
    };
    let mut out: Vec<Task> =
        radios.into_iter().filter(|(.., names)| !names.is_empty()).map(|(kind, key, names)| Task { devices: names.len(), names: list(names), ..Task::new(key, kind) }).collect();
    if airzone > 0 && db::list_installations(&state.db).await?.is_empty() {
        out.push(Task { title: Some("Airzone".into()), module: Some("airzone".into()), devices: airzone, ..Task::new("airzone", Kind::Account) });
    }
    if !home.scenes.is_empty() {
        out.push(Task { names: list(home.scenes.iter().map(|s| s.name.clone()).collect()), ..Task::new("scenes", Kind::Scenes) });
    }
    if !home.automations.is_empty() {
        out.push(Task { names: list(home.automations.iter().map(|a| a.name.clone()).collect()), ..Task::new("automations", Kind::Automations) });
    }
    Ok(out)
}

/// Puts the devices that answered since in their rooms: only those of the sources the import added,
/// once each, and never one already in a room.
pub async fn put_in_rooms(state: &AppState) -> ApiResult<()> {
    let _one = STORE.lock().await;
    let Some(mut m) = stored(state).await? else { return Ok(()) };
    if m.waiting.is_empty() {
        return Ok(());
    }
    let sources: HashSet<i64> = db::list_sources(&state.db).await?.iter().map(|s| s.id).collect();
    let devices = db::list_devices(&state.db).await?;
    let now = chrono::Utc::now().timestamp();
    let mut changed = false;
    for w in std::mem::take(&mut m.waiting) {
        let mut w = w;
        if !sources.contains(&w.source_id) || w.wanted.is_empty() || now - w.since > WAIT_S {
            changed = true;
            continue;
        }
        let prefix = format!("{}/", w.source_id);
        let online = state.drivers.status(w.source_id).await.is_some_and(|s| s.state == "online");
        let new: Vec<_> = devices.iter().filter(|d| online && d.source_id == Some(w.source_id) && !w.seen.contains(&d.id)).collect();
        if !new.is_empty() {
            let given: Vec<Given> = new
                .iter()
                .map(|d| Given { reference: d.source_ref.strip_prefix(&prefix).unwrap_or(&d.source_ref).to_string(), name: d.name.clone().or_else(|| d.source_name.clone()) })
                .collect();
            for (d, p) in new.iter().zip(place::places(&given, &w.wanted)) {
                w.seen.push(d.id);
                if d.room_id.is_some() || p == place::Place::default() {
                    continue;
                }
                db::update_device(&state.db, d.id, d.name.as_deref().or(p.name.as_deref()), p.room, d.position).await?;
                m.placed += usize::from(p.room.is_some());
            }
            changed = true;
        }
        if w.seen.len() < w.wanted.len() {
            m.waiting.push(w);
        }
    }
    if changed {
        store(state, &m).await?;
    }
    Ok(())
}

/// An import cut by a restart is over (its secrets were in memory only); then the devices that
/// answer late are put in their rooms.
pub async fn run_loop(state: AppState) {
    let cut = change(&state, |m| {
        if m.finished_at.is_none() {
            m.finished_at = Some(chrono::Utc::now().timestamp());
            m.interrupted = true;
        }
    })
    .await;
    if let Err(e) = cut {
        tracing::warn!("last import not read: {}", e.message.en);
    }
    loop {
        tokio::time::sleep(Duration::from_secs(15)).await;
        if let Err(e) = put_in_rooms(&state).await {
            tracing::warn!("devices of the import not put in their rooms: {}", e.message.en);
        }
    }
}

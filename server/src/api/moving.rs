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

use super::hvac::InstallationInput;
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
use crate::import::report::{self, Missing};
use crate::import::rules::{self, Do, Here, Mine, Miss, Note, Rule};
use crate::import::{self as imp, Session};
use crate::modules::manifest::Role;
use crate::traits::Label;
use crate::{automations, devices, routines, AppState};

const KEY: &str = "import_last";
/// How long a device that does not answer is waited for, to be put in its room.
const WAIT_S: i64 = 7 * 24 * 3600;
/// How long a scene or an automation waits for its devices: a radio network may be moved last.
const RULE_WAIT_S: i64 = 30 * 24 * 3600;
/// How long a device that is there may take to tell all it does.
const SETTLE_S: i64 = 5 * 60;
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
    /// The installations whose Airzone WebServer was added.
    #[serde(default)]
    webservers: Vec<i64>,
    tasks: Vec<Task>,
    waiting: Vec<Waiting>,
    /// The scenes and the automations whose devices are not all there yet.
    #[serde(default)]
    drafts: Vec<Draft>,
    /// The devices of the box they speak of.
    #[serde(default)]
    known: Vec<Wanted>,
    /// The devices here of each device of the box.
    #[serde(default)]
    links: HashMap<String, Vec<i64>>,
    /// The routine of each scene taken, by its id in the box.
    #[serde(default)]
    scenes: HashMap<String, i64>,
    /// Those made by this import.
    #[serde(default)]
    made: Made,
    /// What no module takes over yet.
    #[serde(default)]
    missing: Missing,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
struct Made {
    routines: usize,
    automations: usize,
}

/// A scene or an automation of the box, understood.
#[derive(Debug, Clone, Serialize, Deserialize)]
struct Draft {
    name: String,
    what: What,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
enum What {
    Scene { id: String, steps: Vec<Do>, left: Vec<Note> },
    Automation(Rule),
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
    /// A source this home already had: its devices are recognised, never moved nor renamed.
    #[serde(default)]
    ours: bool,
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
    /// To look at: what was taken over, and what is to be made again by hand.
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
    /// Scenes and automations: those not taken over, or not whole, and why.
    #[serde(default)]
    notes: Vec<Note>,
    error: Option<Label>,
    done: bool,
}

impl Task {
    fn new(key: impl Into<String>, kind: Kind) -> Self {
        Task { key: key.into(), kind, title: None, module: None, devices: 0, names: vec![], notes: vec![], error: None, done: false }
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
    /// The sources and the WebServers added that have not answered yet, by name: the devices of the
    /// sources are put in their rooms as soon as they do.
    silent: Vec<String>,
    missing: Missing,
    routines: usize,
    /// Added disabled.
    automations: usize,
    /// The scenes and the automations that wait for their devices, by name: made as soon as they come.
    pending: Vec<String>,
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
    for id in &m.webservers {
        if let Some(i) = state.hub.installation(*id).await.filter(|i| i.airzone && i.enabled && i.connection.state != "online") {
            silent.push(format!("Airzone ({})", i.name));
        }
    }
    let mut missing = m.missing;
    missing.refresh();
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
        missing,
        routines: m.made.routines,
        automations: m.made.automations,
        pending: m.drafts.into_iter().map(|d| d.name).collect(),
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
    /// The scenes, which become routines, by id.
    #[serde(default)]
    scenes: Vec<String>,
    /// The automations, added disabled, by id.
    #[serde(default)]
    automations: Vec<String>,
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
        input.rooms.iter().all(|r| s.home.rooms.iter().any(|h| h.id == r.id))
            && input.integrations.iter().all(|i| s.home.integrations.iter().any(|h| h.id == *i))
            && input.scenes.iter().all(|i| s.home.scenes.iter().any(|h| h.id == *i))
            && input.automations.iter().all(|i| s.home.automations.iter().any(|h| h.id == *i))
    })
    .ok_or_else(super::import::gone)?;
    if !known {
        return Err(ApiError::bad_request("a room, an integration, a scene or an automation is not in this home"));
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
            missing: report::missing(session.source, &session.home),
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
    for i in home.integrations.iter().filter(|i| wanted.contains(i.id.as_str())) {
        let mut added = None;
        let mut already = false;
        match mapping::fate(&i.kind) {
            Some(Fate::Webserver) => match webserver(state, who, home, i).await {
                Ok(Webserver::Added(id)) => added = Some(id),
                Ok(Webserver::Here) => already = true,
                // Told with what is left.
                Ok(Webserver::Unknown) => {}
                Err(e) => tasks.push(refused(home, i, crate::cloud::ACCOUNT, &e)),
            },
            Some(Fate::AirzoneAccount) => {}
            _ => continue,
        }
        change(state, |m| {
            m.webservers.extend(added);
            m.already += usize::from(already);
            m.integrations.done += 1;
        })
        .await?;
    }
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
                m.waiting.extend(taken.here);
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
    let drafts = drafts(home, &input);
    let known = known_devices(home, &drafts, &rooms);
    let notes = untaken(home);
    change(state, |m| {
        m.tasks = tasks;
        for (kind, note) in notes {
            m.note(kind, note);
        }
        (m.drafts, m.known) = (drafts, known);
    })
    .await?;

    state.drivers.reload().await?;
    futures_util::stream::iter(added)
        .for_each_concurrent(AT_ONCE, |id| async move {
            let _ = tokio::time::timeout(READ, state.drivers.poll(id)).await;
        })
        .await;
    put_in_rooms(state).await?;
    make_rules(state).await?;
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
    /// Those this home already had.
    here: Vec<Waiting>,
    already: bool,
    task: Option<Task>,
}

fn title(i: &Integration) -> Option<String> {
    Some(i.title.trim().to_string()).filter(|t| !t.is_empty())
}

fn count(home: &Home, i: &Integration) -> usize {
    access::devices_of(home, &i.id).count()
}

fn refused(home: &Home, i: &Integration, module: &str, e: &ApiError) -> Task {
    Task { title: title(i), module: Some(module.into()), devices: count(home, i), error: Some(label(e)), ..Task::new(format!("integration:{}", i.id), Kind::Refused) }
}

enum Webserver {
    Added(i64),
    /// This server already drives it.
    Here,
    /// The box did not keep its address.
    Unknown,
}

/// The Airzone WebServer of an integration: in the home of this server that has none, which keeps
/// its name, else as another installation, named as the box named its home.
async fn webserver(state: &AppState, who: &str, home: &Home, i: &Integration) -> ApiResult<Webserver> {
    let Some((host, port)) = access::webserver(i) else { return Ok(Webserver::Unknown) };
    let ours: Vec<_> = db::list_installations(&state.db).await?.into_iter().filter(db::Installation::is_local).collect();
    if ours.iter().any(|o| o.port == port && access::bare_host(&o.host) == access::bare_host(&host)) {
        return Ok(Webserver::Here);
    }
    let named = home.name.as_deref().map(short).filter(|n| !n.is_empty() && ours.iter().all(db::Installation::has_airzone));
    let name = named.unwrap_or_else(|| db::HOME_NAME.into());
    let input = InstallationInput { name, host, port, enabled: true, record_demand: None, location: None, country: None };
    Ok(Webserver::Added(super::hvac::add_webserver(state, &input, who).await?))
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
    let waiting = |source_id: i64, device: Option<&str>| Waiting { source_id, wanted: wanted(device), seen: vec![], since: chrono::Utc::now().timestamp(), ours: false };
    let ours = |source_id: i64, device: Option<&str>| Waiting { ours: true, ..waiting(source_id, device) };
    let refused = |e: &ApiError| refused(home, i, module, e);
    let mut taken = Taken::default();
    if m.has(Role::Account) {
        if has(state, module).await? {
            let here = db::list_sources(&state.db).await?.iter().filter(|s| s.driver == module).map(|s| ours(s.id, None)).collect();
            return Ok(Taken { already: true, here, ..Default::default() });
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
        if let Some(id) = known(state, module, &a).await? {
            taken.already = true;
            taken.here.push(ours(id, a.device.as_deref()));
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
async fn known(state: &AppState, module: &str, a: &Access) -> ApiResult<Option<i64>> {
    let host = |v: &Value| v.as_str().map(access::bare_host).filter(|h| !h.is_empty());
    let new = &a.fields.0;
    let at = new.get("host").and_then(host);
    Ok(db::list_sources(&state.db)
        .await?
        .into_iter()
        .filter(|s| s.driver == module)
        .find(|s| {
            let config: Value = serde_json::from_str(&s.config).unwrap_or(Value::Null);
            if at.is_some() {
                return host(&config["host"]) == at;
            }
            let secret: Value = s.secret.as_deref().and_then(|s| crate::crypto::decrypt(&state.data_key, s)).and_then(|s| serde_json::from_str(&s).ok()).unwrap_or(Value::Null);
            new.iter().filter(|(k, _)| *k != "name").all(|(k, v)| config[k] == *v || secret[k] == *v)
        })
        .map(|s| s.id))
}

/// What the import does not do by itself: the radio networks, the account of Airzone, a WebServer
/// whose address is unknown.
async fn left(state: &AppState, home: &Home) -> ApiResult<Vec<Task>> {
    let kinds: HashMap<&str, Option<Fate>> = home.integrations.iter().map(|i| (i.id.as_str(), mapping::fate(&i.kind))).collect();
    let mut radios: Vec<(Kind, &str, Vec<String>)> =
        vec![(Kind::Zigbee2mqtt, "radio:zigbee2mqtt", vec![]), (Kind::Zha, "radio:zha", vec![]), (Kind::ZwaveJs, "radio:zwave_js", vec![]), (Kind::Matter, "radio:matter", vec![])];
    for d in &home.devices {
        let fate =
            if mapping::is_zigbee2mqtt(&d.identifiers) { Some(Fate::Radio(Radio::Zigbee2mqtt)) } else { d.integration.as_deref().and_then(|i| kinds.get(i).copied().flatten()) };
        let n = match fate {
            Some(Fate::Radio(Radio::Zigbee2mqtt)) => 0,
            Some(Fate::Radio(Radio::Zha)) => 1,
            Some(Fate::Radio(Radio::ZwaveJs)) => 2,
            Some(Fate::Radio(Radio::Matter)) => 3,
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
    let airzone = |i: &Integration, title: &str, kind| Task {
        title: Some(title.into()),
        module: Some(crate::cloud::ACCOUNT.into()),
        devices: count(home, i),
        ..Task::new(format!("integration:{}", i.id), kind)
    };
    let of = |fate| home.integrations.iter().find(move |i| mapping::fate(&i.kind) == Some(fate));
    if let Some(i) = of(Fate::Webserver).filter(|i| access::webserver(i).is_none()) {
        if !db::list_installations(&state.db).await?.iter().any(|o| o.is_local() && o.has_airzone()) {
            out.push(airzone(i, "Airzone", Kind::Address));
        }
    }
    if let Some(i) = of(Fate::AirzoneAccount) {
        if !accounts::list(state).await?.iter().any(|a| a.kind == crate::cloud::ACCOUNT && a.connected && !a.service) {
            // Never the title the box gave it: it is most often the e-mail of the account.
            out.push(airzone(i, "Airzone Cloud", Kind::Account));
        }
    }
    Ok(out)
}

/// The scenes and the automations chosen, as they were understood.
fn drafts(home: &Home, input: &RunInput) -> Vec<Draft> {
    let scenes = home.scenes.iter().filter(|s| input.scenes.contains(&s.id) && !s.steps.is_empty());
    let scenes = scenes.map(|s| Draft { name: s.name.clone(), what: What::Scene { id: s.id.clone(), steps: s.steps.clone(), left: s.left.clone() } });
    let automations = home.automations.iter().filter(|a| input.automations.contains(&a.id));
    // The scenes first: an automation may start one.
    scenes.chain(automations.filter_map(|a| Some(Draft { name: a.name.clone(), what: What::Automation(a.rule.clone().ok()?) }))).collect()
}

/// The devices of the box these speak of, to know them when they come.
fn known_devices(home: &Home, drafts: &[Draft], rooms: &HashMap<String, i64>) -> Vec<Wanted> {
    let ids: HashSet<&str> = drafts
        .iter()
        .flat_map(|d| match &d.what {
            What::Scene { steps, .. } => rules::drives(steps),
            What::Automation(r) => r.devices(),
        })
        .collect();
    // Those of the same name too: with two of them, the name tells nothing.
    let names: HashSet<String> = home.devices.iter().filter(|d| ids.contains(d.id.as_str())).map(|d| d.name.trim().to_lowercase()).collect();
    home.devices.iter().filter(|d| names.contains(&d.name.trim().to_lowercase())).map(|d| Wanted::new(d, d.room.as_ref().and_then(|r| rooms.get(r)).copied())).collect()
}

/// Those that could not be understood, chosen or not.
fn untaken(home: &Home) -> Vec<(Kind, Note)> {
    let scenes = home.scenes.iter().filter(|s| s.steps.is_empty()).filter_map(|s| Some((Kind::Scenes, Note { name: s.name.clone(), reason: s.left.first()?.reason.clone() })));
    let automations = home.automations.iter().filter_map(|a| Some((Kind::Automations, Note { name: a.name.clone(), reason: a.rule.as_ref().err()?.clone() })));
    scenes.chain(automations).collect()
}

impl Moved {
    /// The task of the scenes or that of the automations, to be looked at again.
    fn task(&mut self, kind: Kind) -> &mut Task {
        let key = if kind == Kind::Scenes { "scenes" } else { "automations" };
        let n = self.tasks.iter().position(|t| t.key == key).unwrap_or_else(|| {
            self.tasks.push(Task::new(key, kind));
            self.tasks.len() - 1
        });
        self.tasks[n].done = false;
        &mut self.tasks[n]
    }

    fn note(&mut self, kind: Kind, note: Note) {
        let t = self.task(kind);
        if t.notes.len() < MAX_NAMES {
            t.notes.push(note);
        }
    }
}

fn same(a: &str, b: &str) -> bool {
    a.trim().to_lowercase() == b.trim().to_lowercase()
}

/// A name as Breezone takes it.
fn short(name: &str) -> String {
    name.trim().chars().take(80).collect::<String>().trim().to_string()
}

fn taken_name() -> Label {
    rules::label(&crate::text!("Breezone en a déjà une autre de ce nom", "Breezone already has another one with this name", "Breezone ya tiene otra con este nombre"))
}

fn why(misses: &[Miss]) -> Label {
    let texts: Vec<_> = misses
        .iter()
        .map(|m| match m {
            Miss::Absent(name) => crate::text!("« {0} » n'est pas dans Breezone", "“{0}” is not in Breezone", "«{0}» no está en Breezone", name),
            Miss::Unfit(t) | Miss::Never(t) => t.clone(),
        })
        .collect();
    let join = |of: fn(&crate::i18n::Text) -> &str| texts.iter().map(of).collect::<Vec<_>>().join(" ; ");
    Label { fr: join(|t| &t.fr), en: join(|t| &t.en), es: join(|t| &t.es) }
}

/// Makes the routines and the automations whose devices are all there; those whose devices never
/// came are told in the tasks. Never one of a name this home already has.
async fn make_rules(state: &AppState) -> ApiResult<()> {
    let _one = STORE.lock().await;
    let Some(mut m) = stored(state).await? else { return Ok(()) };
    if m.drafts.is_empty() {
        return Ok(());
    }
    let age = chrono::Utc::now().timestamp() - m.started_at;
    let hopeless = |miss: &Miss| match miss {
        Miss::Absent(_) => age > RULE_WAIT_S,
        Miss::Unfit(_) => age > SETTLE_S,
        Miss::Never(_) => true,
    };
    let mut ctx = automations::Context::load(state).await?;
    let mut rows: HashMap<i64, db::Device> = db::list_devices(&state.db).await?.into_iter().map(|d| (d.id, d)).collect();
    // Only what this server drives: another one's devices are not those of the box.
    let views: Vec<&devices::DeviceView> = ctx.devices.iter().filter(|d| d.node_id.is_none() && d.source != crate::node_devices::NODE_DRIVER).collect();
    let mut mine: Vec<Mine<'_>> = vec![];
    for view in views {
        if let Some(row) = rows.remove(&view.id) {
            let reference = row.source_id.and_then(|s| row.source_ref.strip_prefix(&format!("{s}/")).map(str::to_string)).unwrap_or(row.source_ref);
            mine.push(Mine { view, reference, given: row.source_name });
        }
    }
    let mut here = db::list_routines(&state.db).await?;
    let mut automatic = db::list_automations(&state.db).await?;
    let drafts = std::mem::take(&mut m.drafts);
    let before = drafts.len();
    let mut coming: HashSet<String> = drafts.iter().filter_map(|d| if let What::Scene { id, .. } = &d.what { Some(id.clone()) } else { None }).collect();
    let (links, known, mut scenes) = (std::mem::take(&mut m.links), std::mem::take(&mut m.known), std::mem::take(&mut m.scenes));
    let mut left = vec![];
    for d in drafts {
        let home = Here { devices: &mine, links: &links, known: &known, routines: &scenes, coming: &coming };
        match d.what {
            What::Scene { ref id, ref steps, left: ref partial } => {
                let (actions, misses) = home.routine(steps);
                if misses.iter().any(|x| !hopeless(x)) {
                    left.push(d);
                    continue;
                }
                coming.remove(id);
                let mut reasons: Vec<Label> = partial.iter().map(|n| n.reason.clone()).collect();
                if !misses.is_empty() {
                    reasons.push(why(&misses));
                }
                let name = short(&d.name);
                let input = routines::RoutineInput { name: name.clone(), enabled: true, time: None, actions };
                let json = match routines::validate(&input) {
                    Ok((_, json)) => json,
                    Err(e) => {
                        let reason = reasons.into_iter().next().unwrap_or_else(|| label(&e));
                        m.note(Kind::Scenes, Note { name: d.name, reason });
                        continue;
                    }
                };
                match here.iter().find(|r| same(&r.name, &name)) {
                    Some(r) if r.actions == json => {
                        scenes.insert(id.clone(), r.id);
                    }
                    Some(_) => {
                        m.note(Kind::Scenes, Note { name: d.name, reason: taken_name() });
                        continue;
                    }
                    None => {
                        let row = db::insert_routine(&state.db, &name, true, 0, None, &json).await?;
                        scenes.insert(id.clone(), row.id);
                        m.made.routines += 1;
                        ctx.scenes.insert(row.id, name);
                        here.push(row);
                    }
                }
                for reason in reasons {
                    m.note(Kind::Scenes, Note { name: d.name.clone(), reason });
                }
            }
            What::Automation(ref rule) => {
                let made = home.rule(rule);
                let rule = match made {
                    Ok(rule) => rule,
                    Err(mut misses) if misses.iter().any(hopeless) => {
                        misses.retain(hopeless);
                        m.note(Kind::Automations, Note { name: d.name, reason: why(&misses) });
                        continue;
                    }
                    Err(_) => {
                        left.push(d);
                        continue;
                    }
                };
                let name = short(&d.name);
                let input = automations::AutomationInput {
                    name: name.clone(),
                    enabled: false,
                    when: None,
                    triggers: rule.triggers,
                    joined: rule.joined,
                    conditions: rule.conditions,
                    actions: rule.actions,
                    otherwise: rule.otherwise,
                    mode: rule.mode,
                    over: vec![],
                };
                let (name, rule) = match automations::validate(input, &ctx) {
                    Ok(ok) => ok,
                    Err(e) => {
                        m.note(Kind::Automations, Note { name: d.name, reason: label(&e) });
                        continue;
                    }
                };
                if let Some(a) = automatic.iter().find(|a| same(&a.name, &name)) {
                    if automations::Automation::of(a).as_ref() != Some(&rule) {
                        m.note(Kind::Automations, Note { name: d.name, reason: taken_name() });
                    }
                    continue;
                }
                automatic.push(super::automations::store(state, &name, false, &rule).await?);
                m.made.automations += 1;
                let t = m.task(Kind::Automations);
                if t.names.len() < MAX_NAMES {
                    t.names.push(name);
                }
            }
        }
    }
    (m.drafts, m.links, m.known, m.scenes) = (left, links, known, scenes);
    if m.drafts.len() != before {
        store(state, &m).await?;
        state.hub.routines_changed();
    }
    Ok(())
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
                if let Some(device) = p.device.as_ref().filter(|d| !d.is_empty()) {
                    m.links.entry(device.clone()).or_default().push(d.id);
                }
                if w.ours || d.room_id.is_some() || (p.room.is_none() && p.name.is_none()) {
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
/// answer late are put in their rooms, and what waited for them is made.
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
    let mut round = 0u32;
    loop {
        round = (round + 1) % 4;
        tokio::time::sleep(Duration::from_secs(15)).await;
        if let Err(e) = put_in_rooms(&state).await {
            tracing::warn!("devices of the import not put in their rooms: {}", e.message.en);
        }
        // Some may wait for weeks (a radio network moved last), and the whole home is read for them.
        if round == 0 {
            if let Err(e) = make_rules(&state).await {
                tracing::warn!("scenes and automations of the import not made: {}", e.message.en);
            }
        }
    }
}

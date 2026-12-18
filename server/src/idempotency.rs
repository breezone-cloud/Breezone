//! Actions sent again over a shaky network: a client gives each action an `Idempotency-Key`
//! and sends it again, with the same key, when the answer did not come. The server runs the
//! action once and answers the copies with the first answer: a "next track" retried does not
//! skip two songs.
//!
//! The action runs in its own task, so that it ends (and its answer is kept) even when the
//! client gave up waiting. An action still running is not forgotten for ten minutes (then it is
//! taken as done: its copies are told so, and its place is free); its answer is kept two minutes
//! from its end, for the same token (the key is mixed with the `Authorization`
//! header) and the same route. Every answer of Breezone is kept, its errors too: a device that
//! did not answer is asked again by the server, when the action may be sent twice
//! (`drivers::repeatable`), never by a copy. Only a refused token, a missing route or right and a
//! limit are forgotten (nothing ran), and the copy runs. An answer too big to keep leaves a mark:
//! its copies are told the action is done.
//!
//! The answers kept are counted per token, so that one client cannot push out the answers of the
//! others: when a token has no room left, its oldest answer goes; when the store is full, the
//! oldest answer of the token that holds the most goes. A token runs more actions at once than it
//! keeps answers; beyond that, or when every place holds an action still running, the new one is
//! refused (503, the client sends it again later with the same key) rather than run without
//! protection.
//!
//! Between nodes the key follows the action: a node calling another one sends a key drawn from
//! the action under way (`key_for`), the same each time this action runs, and sends the call again
//! when its answer did not come (`federation::NodeClient`). The node called keeps the answers per
//! calling node (`x-breezone-node`, its signature checked by the route): no token there, the key
//! itself, drawn from a digest, cannot be guessed.

use axum::body::{Body, Bytes};
use axum::extract::{Request, State};
use axum::http::{header, HeaderMap, Method, StatusCode};
use axum::middleware::Next;
use axum::response::{IntoResponse, Response};
use sha2::{Digest, Sha256};
use std::collections::HashMap;
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::time::{Duration, Instant};
use tokio::sync::watch;
use tracing::Instrument;

use crate::error::ApiError;
use crate::text;

/// The header carrying the key of an action.
pub const HEADER: &str = "idempotency-key";
/// The biggest answer kept: 2 MiB at worst for the whole store.
const MAX_BODY: u64 = 8 * 1024;

/// A digest: of a token (the owner of an action), or of an action within the store.
type Digest32 = [u8; 32];

/// The digest of `parts`, each prefixed by its length so that they cannot run into each other.
fn digest_of(parts: &[&[u8]]) -> Digest32 {
    let mut h = Sha256::new();
    for part in parts {
        h.update((part.len() as u64).to_le_bytes());
        h.update(part);
    }
    h.finalize().into()
}

tokio::task_local! {
    /// The action under way, for the keys of the calls it makes to other nodes.
    static UNDER_WAY: UnderWay;
}

struct UnderWay {
    action: Digest32,
    /// How many times each call (method, path, body) was made already.
    calls: Mutex<HashMap<Digest32, u32>>,
}

/// The key of a call to another node: drawn from the action under way, so that the same call
/// made when this action runs again carries the same key; random outside an action with a key.
/// The same call made twice by one action (a routine) gets two keys.
pub fn key_for(method: &str, path: &str, body: &[u8]) -> String {
    let call = digest_of(&[method.as_bytes(), path.as_bytes(), body]);
    let drawn = UNDER_WAY.try_with(|u| {
        let mut calls = u.calls.lock().unwrap_or_else(PoisonError::into_inner);
        let made = calls.entry(call).or_default();
        let nth = *made;
        *made += 1;
        digest_of(&[b"node call", &u.action, &call, &nth.to_le_bytes()])
    });
    hex::encode(drawn.unwrap_or_else(|_| crate::auth::random_bytes::<32>()))
}

/// What the store holds at most, and for how long.
#[derive(Debug, Clone, Copy)]
struct Limits {
    /// How long an answer is kept for its copies, from the end of its action.
    keep: Duration,
    /// How long a copy waits for the first, still running: then it is told so, and the action
    /// is not run twice.
    wait: Duration,
    /// Actions remembered at most.
    entries: usize,
    /// Answers kept at most for one token.
    per_owner: usize,
    /// Actions running at once at most for one token.
    running: usize,
    /// How long an action may run: then it is taken as done, its place freed.
    stuck: Duration,
}

impl Default for Limits {
    fn default() -> Self {
        Self { keep: Duration::from_secs(120), wait: Duration::from_secs(60), entries: 256, per_owner: 64, running: 128, stuck: Duration::from_secs(600) }
    }
}

/// The answer of an action, for its copies.
enum Answer {
    Kept {
        status: StatusCode,
        headers: HeaderMap,
        body: Bytes,
    },
    /// Done, its answer too big to keep.
    Done,
}

impl Answer {
    fn response(&self) -> Response {
        match self {
            Self::Kept { status, headers, body } => {
                let mut r = Response::new(Body::from(body.clone()));
                *r.status_mut() = *status;
                *r.headers_mut() = headers.clone();
                r
            }
            Self::Done => ApiError::conflict(text!(
                "cette action a déjà été faite : rechargez pour voir le résultat",
                "this action was already done: reload to see its result",
                "esta acción ya se hizo: recargue para ver el resultado",
            ))
            .into_response(),
        }
    }
}

fn still_running() -> Response {
    ApiError::conflict(text!("cette action est encore en cours", "this action is still running", "esta acción todavía está en curso")).into_response()
}

fn no_room() -> Response {
    ApiError::new(
        StatusCode::SERVICE_UNAVAILABLE,
        text!(
            "trop d'actions en cours : réessayez dans un instant",
            "too many actions under way: try again in a moment",
            "demasiadas acciones en curso: vuelva a intentarlo en un momento",
        ),
    )
    .into_response()
}

/// `None` until the action ends; dropped without a value when it is forgotten.
type Outcome = Option<Arc<Answer>>;

enum Slot {
    /// Still running: its copies subscribe to its answer.
    Running {
        tx: watch::Sender<Outcome>,
        since: Instant,
    },
    Done {
        answer: Arc<Answer>,
        until: Instant,
    },
}

struct Entry {
    owner: Digest32,
    /// Which run holds the entry: only that one settles it.
    run: u64,
    slot: Slot,
}

impl Entry {
    /// When a kept answer goes; `None` while the action runs.
    fn until(&self) -> Option<Instant> {
        match self.slot {
            Slot::Running { .. } => None,
            Slot::Done { until, .. } => Some(until),
        }
    }
}

#[derive(Default)]
struct Entries {
    map: HashMap<Digest32, Entry>,
    next_run: u64,
}

impl Entries {
    /// The kept answer of `owner` (any owner when `None`) that goes first.
    fn oldest_done(&self, owner: Option<&Digest32>) -> Option<Digest32> {
        self.map.iter().filter(|(_, e)| owner.is_none_or(|o| e.owner == *o)).filter_map(|(id, e)| Some((e.until()?, *id))).min().map(|(_, id)| id)
    }

    /// Makes room for one more action of `owner`; false when it runs too many already, or when
    /// every place holds one running.
    fn make_room(&mut self, owner: &Digest32, limits: &Limits) -> bool {
        let (mut running, mut kept) = (0, 0);
        for e in self.map.values().filter(|e| e.owner == *owner) {
            match e.slot {
                Slot::Running { .. } => running += 1,
                Slot::Done { .. } => kept += 1,
            }
        }
        if running >= limits.running {
            return false;
        }
        // Its answers are trimmed to their share; its new action will leave one more.
        for _ in limits.per_owner.saturating_sub(1)..kept {
            let Some(id) = self.oldest_done(Some(owner)) else { break };
            self.map.remove(&id);
        }
        if self.map.len() >= limits.entries {
            let Some(id) = self.greediest_owner().and_then(|o| self.oldest_done(Some(&o))) else { return false };
            self.map.remove(&id);
        }
        true
    }

    /// The owner keeping the most answers.
    fn greediest_owner(&self) -> Option<Digest32> {
        let mut kept: HashMap<Digest32, usize> = HashMap::new();
        for e in self.map.values().filter(|e| e.until().is_some()) {
            *kept.entry(e.owner).or_default() += 1;
        }
        kept.into_iter().max_by_key(|(_, n)| *n).map(|(o, _)| o)
    }

    /// Takes the actions running for longer than `limits.stuck` as done: their copies are told
    /// so, never run them again, and their places are free.
    fn give_up_stuck(&mut self, now: Instant, limits: &Limits) {
        for e in self.map.values_mut() {
            if matches!(e.slot, Slot::Running { since, .. } if now.duration_since(since) >= limits.stuck) {
                let answer = Arc::new(Answer::Done);
                let done = Slot::Done { answer: Arc::clone(&answer), until: now + limits.keep };
                if let Slot::Running { tx, .. } = std::mem::replace(&mut e.slot, done) {
                    tx.send_replace(Some(answer));
                }
            }
        }
    }

    /// Forgets the action, if `run` still holds it. Dropping its sender wakes the copies waiting:
    /// one of them runs.
    fn forget(&mut self, id: &Digest32, run: u64) {
        if self.map.get(id).is_some_and(|e| e.run == run) {
            self.map.remove(id);
        }
    }
}

/// The answers kept for the copies of the actions, shared by the requests of the server.
pub struct Store {
    entries: Mutex<Entries>,
    limits: Limits,
}

/// What a request finds in the store.
enum Found {
    Answer(Arc<Answer>),
    Wait(watch::Receiver<Outcome>),
    /// Not seen yet: this one runs, and tells its answer through the claim.
    Run(Claim),
    Full,
}

impl Store {
    pub fn new() -> Arc<Self> {
        Self::with_limits(Limits::default())
    }

    fn with_limits(limits: Limits) -> Arc<Self> {
        Arc::new(Self { entries: Mutex::default(), limits })
    }

    fn lock(&self) -> MutexGuard<'_, Entries> {
        // Nothing is left half written under the lock: a panic elsewhere does not spoil it.
        self.entries.lock().unwrap_or_else(|e| e.into_inner())
    }

    fn find(self: &Arc<Self>, id: Digest32, owner: Digest32) -> Found {
        let mut entries = self.lock();
        let now = Instant::now();
        entries.give_up_stuck(now, &self.limits);
        entries.map.retain(|_, e| e.until().is_none_or(|until| now < until));
        match entries.map.get(&id).map(|e| &e.slot) {
            Some(Slot::Done { answer, .. }) => return Found::Answer(Arc::clone(answer)),
            Some(Slot::Running { tx, .. }) => return Found::Wait(tx.subscribe()),
            None => {}
        }
        if !entries.make_room(&owner, &self.limits) {
            return Found::Full;
        }
        let run = entries.next_run;
        entries.next_run += 1;
        entries.map.insert(id, Entry { owner, run, slot: Slot::Running { tx: watch::Sender::new(None), since: now } });
        Found::Run(Claim { store: Arc::clone(self), id, run, settled: false })
    }
}

/// The right of one run to settle its entry. Dropped unsettled (the action panicked), the entry
/// is forgotten and a copy runs.
struct Claim {
    store: Arc<Store>,
    id: Digest32,
    run: u64,
    settled: bool,
}

impl Claim {
    /// Keeps the answer for the copies (`None`: forgets the action) and hands it to those
    /// waiting.
    fn settle(mut self, answer: Option<Answer>) {
        self.settled = true;
        let mut entries = self.store.lock();
        let Some(answer) = answer.map(Arc::new) else { return entries.forget(&self.id, self.run) };
        let Some(entry) = entries.map.get_mut(&self.id).filter(|e| e.run == self.run) else { return };
        let done = Slot::Done { answer: Arc::clone(&answer), until: Instant::now() + self.store.limits.keep };
        if let Slot::Running { tx, .. } = std::mem::replace(&mut entry.slot, done) {
            tx.send_replace(Some(answer));
        }
    }
}

impl Drop for Claim {
    fn drop(&mut self) {
        if !self.settled {
            self.store.lock().forget(&self.id, self.run);
        }
    }
}

/// The owner and the key of an action within the store: the client's key, for this token (or
/// the calling node) and this route. Without a token nothing is kept: a stranger cannot fill the
/// store.
fn scope(req: &Request) -> Option<(Digest32, Digest32)> {
    if !matches!(*req.method(), Method::POST | Method::PUT | Method::PATCH | Method::DELETE) {
        return None;
    }
    let path = req.uri().path();
    // A login answers tokens.
    if !path.starts_with("/api/") || path.starts_with("/api/auth/") {
        return None;
    }
    let key = req.headers().get(HEADER)?.to_str().ok()?.trim();
    if !(8..=128).contains(&key.len()) {
        return None;
    }
    let owner: Digest32 = match req.headers().get(header::AUTHORIZATION).map(|v| v.as_bytes()).filter(|a| a.len() > "Bearer ".len()) {
        Some(auth) => Sha256::digest(auth).into(),
        // A forged node gets refused (forgotten) unless it holds the key of a real call.
        None if path.starts_with("/api/federation/") => digest_of(&[b"node", req.headers().get(crate::federation::HEADER_NODE)?.as_bytes()]),
        None => return None,
    };
    let id = digest_of(&[&owner, req.method().as_str().as_bytes(), path.as_bytes(), req.uri().query().unwrap_or("").as_bytes(), key.as_bytes()]);
    Some((id, owner))
}

/// What becomes of an answer for its copies.
#[derive(Debug, PartialEq, Eq)]
enum Keep {
    /// Nothing ran (a refused token, a route or a right missing, a limit): forgotten.
    Forget,
    /// Done, too big to keep (or a stream): a mark.
    Mark,
    Answer,
}

fn keep(r: &Response) -> Keep {
    if matches!(r.status(), StatusCode::UNAUTHORIZED | StatusCode::FORBIDDEN | StatusCode::NOT_FOUND | StatusCode::TOO_MANY_REQUESTS) {
        return Keep::Forget;
    }
    let stream = r.headers().get(header::CONTENT_TYPE).and_then(|v| v.to_str().ok()).is_some_and(|t| t.starts_with("text/event-stream"));
    if stream || !axum::body::HttpBody::size_hint(r.body()).upper().is_some_and(|n| n <= MAX_BODY) {
        return Keep::Mark;
    }
    Keep::Answer
}

/// Runs the action and keeps its answer for the copies.
async fn run_and_keep(claim: Claim, req: Request, next: Next) -> Response {
    let resp = next.run(req).await;
    match keep(&resp) {
        Keep::Forget => {
            claim.settle(None);
            resp
        }
        Keep::Mark => {
            claim.settle(Some(Answer::Done));
            resp
        }
        Keep::Answer => {
            let (parts, body) = resp.into_parts();
            let read = axum::body::to_bytes(body, MAX_BODY as usize).await;
            keep_read(claim, parts, read)
        }
    }
}

/// Keeps the answer read for the copies, and gives it to the client.
fn keep_read(claim: Claim, parts: axum::http::response::Parts, read: Result<Bytes, axum::Error>) -> Response {
    match read {
        Ok(body) => {
            claim.settle(Some(Answer::Kept { status: parts.status, headers: parts.headers.clone(), body: body.clone() }));
            Response::from_parts(parts, Body::from(body))
        }
        // The action ran, its answer broke on the way: the copies are told it is done, and the
        // client keeps its status (it did not fail).
        Err(e) => {
            tracing::warn!("the answer of an action could not be read: {e}");
            claim.settle(Some(Answer::Done));
            Response::from_parts(parts, Body::empty())
        }
    }
}

/// Runs the action in its own task: it ends, and its answer is kept, even when the client is
/// gone.
async fn run(claim: Claim, req: Request, next: Next) -> Response {
    let lang = crate::i18n::current();
    let under_way = UnderWay { action: claim.id, calls: Mutex::default() };
    let task = tokio::spawn(UNDER_WAY.scope(under_way, crate::i18n::scope(lang, run_and_keep(claim, req, next))).instrument(tracing::Span::current()));
    // A panic of the action dropped its claim: the copies run it again.
    task.await.unwrap_or_else(|_| StatusCode::INTERNAL_SERVER_ERROR.into_response())
}

/// The layer: an action with a key already seen gets the first answer.
pub async fn middleware(State(store): State<Arc<Store>>, req: Request, next: Next) -> Response {
    let Some((id, owner)) = scope(&req) else { return next.run(req).await };
    loop {
        let mut rx = match store.find(id, owner) {
            Found::Answer(a) => return a.response(),
            Found::Run(claim) => return run(claim, req, next).await,
            Found::Full => return no_room(),
            Found::Wait(rx) => rx,
        };
        // The answer is taken out of the channel's guard before anything else waits.
        let answered = tokio::time::timeout(store.limits.wait, rx.wait_for(Option::is_some)).await.map(|r| r.ok().and_then(|a| a.clone()));
        match answered {
            Ok(Some(a)) => return a.response(),
            // The first was forgotten (nothing ran): this one runs, once found again.
            Ok(None) => tokio::task::yield_now().await,
            Err(_) => return still_running(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use axum::routing::post;
    use axum::Router;
    use std::sync::atomic::{AtomicU32, Ordering};
    use tokio::sync::Semaphore;
    use tower::ServiceExt;

    /// `/api/next` answers its run number, after `delay`, with `status`.
    fn app_with(store: Arc<Store>, count: Arc<AtomicU32>, status: StatusCode, delay: Duration) -> Router {
        Router::new()
            .route(
                "/api/next",
                post(move || {
                    let count = Arc::clone(&count);
                    async move {
                        tokio::time::sleep(delay).await;
                        (status, format!("run {}", count.fetch_add(1, Ordering::SeqCst) + 1))
                    }
                }),
            )
            .layer(axum::middleware::from_fn_with_state(store, middleware))
    }

    fn app(count: Arc<AtomicU32>, status: StatusCode) -> Router {
        app_with(Store::new(), count, status, Duration::ZERO)
    }

    fn call(key: Option<&str>, token: &str) -> Request {
        let mut b = Request::builder().method(Method::POST).uri("/api/next").header(header::AUTHORIZATION, token);
        if let Some(k) = key {
            b = b.header(HEADER, k);
        }
        b.body(Body::empty()).unwrap()
    }

    async fn text(r: Response) -> String {
        String::from_utf8(axum::body::to_bytes(r.into_body(), 1024).await.unwrap().to_vec()).unwrap()
    }

    async fn send(app: &Router, key: &str, token: &str) -> String {
        text(app.clone().oneshot(call(Some(key), token)).await.unwrap()).await
    }

    #[tokio::test]
    async fn an_action_sent_again_runs_once() {
        let count = Arc::new(AtomicU32::new(0));
        let app = app(Arc::clone(&count), StatusCode::OK);
        let key = "a1b2c3d4-once";
        assert_eq!(send(&app, key, "Bearer t").await, "run 1");
        assert_eq!(send(&app, key, "Bearer t").await, "run 1", "the first answer");
        assert_eq!(count.load(Ordering::SeqCst), 1);
        assert_eq!(send(&app, "a1b2c3d4-other", "Bearer t").await, "run 2", "another key");
        assert_eq!(text(app.clone().oneshot(call(None, "Bearer t")).await.unwrap()).await, "run 3", "no key");
    }

    #[tokio::test]
    async fn an_answer_is_not_given_to_another_account() {
        let app = app(Arc::new(AtomicU32::new(0)), StatusCode::OK);
        let key = "a1b2c3d4-account";
        assert_eq!(send(&app, key, "Bearer alice").await, "run 1");
        assert_eq!(send(&app, key, "Bearer bob").await, "run 2");
    }

    #[tokio::test]
    async fn an_error_of_the_action_is_given_again_without_running_it() {
        let app = app(Arc::new(AtomicU32::new(0)), StatusCode::BAD_GATEWAY);
        let key = "a1b2c3d4-error";
        assert_eq!(send(&app, key, "Bearer t").await, "run 1");
        assert_eq!(send(&app, key, "Bearer t").await, "run 1", "a device that missed a step is not sent it again");
    }

    #[tokio::test]
    async fn what_did_not_run_is_forgotten() {
        let app = app(Arc::new(AtomicU32::new(0)), StatusCode::UNAUTHORIZED);
        let key = "a1b2c3d4-refused";
        assert_eq!(send(&app, key, "Bearer t").await, "run 1");
        assert_eq!(send(&app, key, "Bearer t").await, "run 2", "the token refreshed, it runs");
    }

    #[tokio::test]
    async fn nothing_is_kept_without_a_token() {
        let app = app(Arc::new(AtomicU32::new(0)), StatusCode::OK);
        let key = "a1b2c3d4-anonymous";
        let anonymous = || Request::builder().method(Method::POST).uri("/api/next").header(HEADER, key).body(Body::empty()).unwrap();
        assert_eq!(text(app.clone().oneshot(anonymous()).await.unwrap()).await, "run 1");
        assert_eq!(text(app.clone().oneshot(anonymous()).await.unwrap()).await, "run 2");
    }

    #[tokio::test]
    async fn the_answers_to_a_node_are_kept_for_that_node() {
        let count = Arc::new(AtomicU32::new(0));
        let c = Arc::clone(&count);
        let app = Router::new()
            .route("/api/federation/act", post(move || async move { format!("run {}", c.fetch_add(1, Ordering::SeqCst) + 1) }))
            .layer(axum::middleware::from_fn_with_state(Store::new(), middleware));
        let from = |node: &str, path: &str| {
            Request::builder().method(Method::POST).uri(path).header(HEADER, "a1b2c3d4-node").header(crate::federation::HEADER_NODE, node).body(Body::empty()).unwrap()
        };
        assert_eq!(text(app.clone().oneshot(from("office", "/api/federation/act")).await.unwrap()).await, "run 1");
        assert_eq!(text(app.clone().oneshot(from("office", "/api/federation/act")).await.unwrap()).await, "run 1", "the copy of the node");
        assert_eq!(text(app.clone().oneshot(from("home", "/api/federation/act")).await.unwrap()).await, "run 2", "another node");
        assert_eq!(count.load(Ordering::SeqCst), 2);
    }

    #[tokio::test]
    async fn a_node_is_an_owner_on_the_federation_routes_only() {
        let app = app(Arc::new(AtomicU32::new(0)), StatusCode::OK);
        let from_node = || {
            Request::builder()
                .method(Method::POST)
                .uri("/api/next")
                .header(HEADER, "a1b2c3d4-elsewhere")
                .header(crate::federation::HEADER_NODE, "office")
                .body(Body::empty())
                .unwrap()
        };
        assert_eq!(text(app.clone().oneshot(from_node()).await.unwrap()).await, "run 1");
        assert_eq!(text(app.clone().oneshot(from_node()).await.unwrap()).await, "run 2");
    }

    /// `/api/keys` answers the keys of two identical calls to another node.
    fn keys_app() -> Router {
        Router::new()
            .route(
                "/api/keys",
                post(|| async { format!("{} {}", key_for("POST", "/api/federation/devices/1/actions", b"{}"), key_for("POST", "/api/federation/devices/1/actions", b"{}")) }),
            )
            .layer(axum::middleware::from_fn_with_state(Store::new(), middleware))
    }

    #[tokio::test]
    async fn the_keys_handed_on_follow_the_action() {
        let call = |key: &str| Request::builder().method(Method::POST).uri("/api/keys").header(header::AUTHORIZATION, "Bearer t").header(HEADER, key).body(Body::empty()).unwrap();
        let first = text(keys_app().oneshot(call("a1b2c3d4-keys")).await.unwrap()).await;
        let (a, b) = first.split_once(' ').unwrap();
        assert_ne!(a, b, "two calls of one action, two keys");
        assert!((8..=128).contains(&a.len()));
        // The same action run again (on a server that forgot it) hands on the same keys.
        assert_eq!(text(keys_app().oneshot(call("a1b2c3d4-keys")).await.unwrap()).await, first);
        assert_ne!(text(keys_app().oneshot(call("a1b2c3d4-other")).await.unwrap()).await, first, "another action");
        // Outside an action with a key: random.
        assert_ne!(key_for("POST", "/x", b""), key_for("POST", "/x", b""));
    }

    #[tokio::test]
    async fn a_big_answer_leaves_a_mark() {
        let count = Arc::new(AtomicU32::new(0));
        let c = Arc::clone(&count);
        let app = Router::new()
            .route(
                "/api/next",
                post(move || {
                    c.fetch_add(1, Ordering::SeqCst);
                    async move { "x".repeat(MAX_BODY as usize + 1) }
                }),
            )
            .layer(axum::middleware::from_fn_with_state(Store::new(), middleware));
        let key = "a1b2c3d4-big";
        assert_eq!(app.clone().oneshot(call(Some(key), "Bearer t")).await.unwrap().status(), StatusCode::OK);
        assert_eq!(app.clone().oneshot(call(Some(key), "Bearer t")).await.unwrap().status(), StatusCode::CONFLICT, "done, not run again");
        assert_eq!(count.load(Ordering::SeqCst), 1);
    }

    #[tokio::test]
    async fn a_copy_waits_for_the_first_still_running() {
        let count = Arc::new(AtomicU32::new(0));
        let app = app_with(Store::new(), Arc::clone(&count), StatusCode::OK, Duration::from_millis(100));
        let key = "a1b2c3d4-wait";
        let (a, b) = tokio::join!(send(&app, key, "Bearer t"), async {
            tokio::time::sleep(Duration::from_millis(20)).await;
            send(&app, key, "Bearer t").await
        });
        assert_eq!((a.as_str(), b.as_str()), ("run 1", "run 1"));
        assert_eq!(count.load(Ordering::SeqCst), 1);
    }

    #[tokio::test]
    async fn an_action_longer_than_the_keep_time_still_runs_once() {
        let count = Arc::new(AtomicU32::new(0));
        let store = Store::with_limits(Limits { keep: Duration::from_millis(50), ..Limits::default() });
        let app = app_with(store, Arc::clone(&count), StatusCode::OK, Duration::from_millis(300));
        let key = "a1b2c3d4-long";
        let (a, b) = tokio::join!(send(&app, key, "Bearer t"), async {
            // Past the keep time since the action started, while it still runs.
            tokio::time::sleep(Duration::from_millis(150)).await;
            send(&app, key, "Bearer t").await
        });
        assert_eq!((a.as_str(), b.as_str()), ("run 1", "run 1"));
        assert_eq!(count.load(Ordering::SeqCst), 1);
    }

    #[tokio::test]
    async fn an_answer_is_kept_from_the_end_of_its_action() {
        let count = Arc::new(AtomicU32::new(0));
        let store = Store::with_limits(Limits { keep: Duration::from_millis(300), ..Limits::default() });
        let app = app_with(store, Arc::clone(&count), StatusCode::OK, Duration::from_millis(250));
        let key = "a1b2c3d4-ended";
        assert_eq!(send(&app, key, "Bearer t").await, "run 1");
        // 400 ms after the start, past the keep time from the start, within it from the end.
        tokio::time::sleep(Duration::from_millis(150)).await;
        assert_eq!(send(&app, key, "Bearer t").await, "run 1");
        assert_eq!(count.load(Ordering::SeqCst), 1);
    }

    /// `/api/next` answers its run number once `gate` lets it; `started` counts the runs begun.
    fn gated(store: Arc<Store>, started: &Arc<AtomicU32>, gate: &Arc<Semaphore>) -> Router {
        let (s, g) = (Arc::clone(started), Arc::clone(gate));
        Router::new()
            .route(
                "/api/next",
                post(move || {
                    let (s, g) = (Arc::clone(&s), Arc::clone(&g));
                    async move {
                        let n = s.fetch_add(1, Ordering::SeqCst) + 1;
                        g.acquire().await.unwrap().forget();
                        format!("run {n}")
                    }
                }),
            )
            .layer(axum::middleware::from_fn_with_state(store, middleware))
    }

    fn spawn_send(app: &Router, key: &'static str) -> tokio::task::JoinHandle<String> {
        let app = app.clone();
        tokio::spawn(async move { send(&app, key, "Bearer t").await })
    }

    async fn until_started(started: &AtomicU32, n: u32) {
        tokio::time::timeout(Duration::from_secs(5), async {
            while started.load(Ordering::SeqCst) < n {
                tokio::task::yield_now().await;
            }
        })
        .await
        .expect("the actions started");
    }

    #[tokio::test]
    async fn a_stuck_action_frees_its_place_without_running_twice() {
        let started = Arc::new(AtomicU32::new(0));
        let gate = Arc::new(Semaphore::new(0));
        let store = Store::with_limits(Limits { running: 1, stuck: Duration::from_millis(100), ..Limits::default() });
        let app = gated(store, &started, &gate);
        let stuck = spawn_send(&app, "a1b2c3d4-stuck");
        until_started(&started, 1).await;
        tokio::time::sleep(Duration::from_millis(150)).await;
        // Answered at once, not after the wait of a copy for an action still running.
        let copy = tokio::time::timeout(Duration::from_secs(2), app.clone().oneshot(call(Some("a1b2c3d4-stuck"), "Bearer t"))).await.expect("answered at once").unwrap();
        assert_eq!(copy.status(), StatusCode::CONFLICT, "taken as done, not run again");
        let next = spawn_send(&app, "a1b2c3d4-next");
        until_started(&started, 2).await;
        gate.add_permits(2);
        assert_eq!(next.await.unwrap(), "run 2", "its place was free");
        stuck.await.unwrap();
        assert_eq!(started.load(Ordering::SeqCst), 2);
    }

    #[tokio::test]
    async fn a_new_action_is_refused_when_every_place_holds_one_running() {
        let started = Arc::new(AtomicU32::new(0));
        let gate = Arc::new(Semaphore::new(0));
        // More running at once than answers kept: those run.
        let store = Store::with_limits(Limits { per_owner: 1, running: 2, ..Limits::default() });
        let app = gated(store, &started, &gate);
        let running = [spawn_send(&app, "a1b2c3d4-one"), spawn_send(&app, "a1b2c3d4-two")];
        until_started(&started, 2).await;
        let third = app.clone().oneshot(call(Some("a1b2c3d4-three"), "Bearer t")).await.unwrap();
        assert_eq!(third.status(), StatusCode::SERVICE_UNAVAILABLE, "refused, not run without protection");
        assert_eq!(started.load(Ordering::SeqCst), 2);
        gate.add_permits(3);
        for task in running {
            task.await.unwrap();
        }
        assert_eq!(send(&app, "a1b2c3d4-three", "Bearer t").await, "run 3", "sent again later, it runs");
    }

    #[tokio::test]
    async fn one_account_cannot_push_out_the_answers_of_another() {
        let count = Arc::new(AtomicU32::new(0));
        let store = Store::with_limits(Limits { per_owner: 2, entries: 3, ..Limits::default() });
        let app = app_with(store, Arc::clone(&count), StatusCode::OK, Duration::ZERO);
        assert_eq!(send(&app, "a1b2c3d4-bob", "Bearer bob").await, "run 1");
        for i in 0..10 {
            send(&app, &format!("a1b2c3d4-alice-{i}"), "Bearer alice").await;
        }
        assert_eq!(send(&app, "a1b2c3d4-bob", "Bearer bob").await, "run 1", "bob's answer is still kept");
        assert_eq!(count.load(Ordering::SeqCst), 11);
    }

    #[tokio::test]
    async fn a_full_store_pushes_out_an_answer_of_the_token_keeping_the_most() {
        let count = Arc::new(AtomicU32::new(0));
        let store = Store::with_limits(Limits { per_owner: 2, entries: 3, ..Limits::default() });
        let app = app_with(store, Arc::clone(&count), StatusCode::OK, Duration::ZERO);
        assert_eq!(send(&app, "a1b2c3d4-bob", "Bearer bob").await, "run 1");
        assert_eq!(send(&app, "a1b2c3d4-alice-1", "Bearer alice").await, "run 2");
        assert_eq!(send(&app, "a1b2c3d4-alice-2", "Bearer alice").await, "run 3");
        // Full: bob's answer is the oldest, but alice keeps the most.
        assert_eq!(send(&app, "a1b2c3d4-carol", "Bearer carol").await, "run 4");
        assert_eq!(send(&app, "a1b2c3d4-bob", "Bearer bob").await, "run 1", "bob's answer is still kept");
        assert_eq!(send(&app, "a1b2c3d4-alice-2", "Bearer alice").await, "run 3");
        assert_eq!(count.load(Ordering::SeqCst), 4);
    }

    #[tokio::test]
    async fn an_answer_broken_on_the_way_keeps_its_status_and_is_not_run_again() {
        let store = Store::new();
        let Found::Run(claim) = store.find([1; 32], [2; 32]) else { panic!("a new action runs") };
        let (parts, _) = Response::new(Body::empty()).into_parts();
        let broken = Err(axum::Error::new(std::io::Error::other("connection reset")));
        assert_eq!(keep_read(claim, parts, broken).status(), StatusCode::OK, "the action did not fail");
        let Found::Answer(answer) = store.find([1; 32], [2; 32]) else { panic!("its answer is kept") };
        assert_eq!(answer.response().status(), StatusCode::CONFLICT, "its copies are told it is done");
    }

    #[tokio::test]
    async fn the_oldest_answer_goes_when_there_is_no_room() {
        let count = Arc::new(AtomicU32::new(0));
        let store = Store::with_limits(Limits { per_owner: 2, ..Limits::default() });
        let app = app_with(store, Arc::clone(&count), StatusCode::OK, Duration::ZERO);
        assert_eq!(send(&app, "a1b2c3d4-first", "Bearer t").await, "run 1");
        assert_eq!(send(&app, "a1b2c3d4-second", "Bearer t").await, "run 2");
        assert_eq!(send(&app, "a1b2c3d4-third", "Bearer t").await, "run 3");
        assert_eq!(send(&app, "a1b2c3d4-second", "Bearer t").await, "run 2", "still kept");
        assert_eq!(send(&app, "a1b2c3d4-first", "Bearer t").await, "run 4", "the oldest went");
    }

    #[tokio::test]
    async fn a_panicking_action_is_forgotten() {
        let count = Arc::new(AtomicU32::new(0));
        let c = Arc::clone(&count);
        let app = Router::new()
            .route(
                "/api/next",
                post(move || {
                    let c = Arc::clone(&c);
                    async move {
                        if c.fetch_add(1, Ordering::SeqCst) == 0 {
                            panic!("the first run fails");
                        }
                        "done"
                    }
                }),
            )
            .layer(axum::middleware::from_fn_with_state(Store::new(), middleware));
        let key = "a1b2c3d4-panic";
        assert_eq!(app.clone().oneshot(call(Some(key), "Bearer t")).await.unwrap().status(), StatusCode::INTERNAL_SERVER_ERROR);
        assert_eq!(send(&app, key, "Bearer t").await, "done", "the copy runs");
    }
}

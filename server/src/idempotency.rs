//! Actions sent again over a shaky network: a client gives each action an `Idempotency-Key`
//! and sends it again, with the same key, when the answer did not come. The server runs the
//! action once and answers the copies with the first answer: a "next track" retried does not
//! skip two songs.
//!
//! The action runs in its own task, so that it ends (and its answer is kept) even when the
//! client gave up waiting. Answers are kept two minutes, for the same token (the key is mixed
//! with the `Authorization` header) and the same route. Every answer of Breezone is kept, its
//! errors too: a device that did not answer is asked again by the server, when the action may be
//! sent twice (`drivers::repeatable`), never by a copy. Only a refused token, a missing route or
//! right and a limit are forgotten (nothing ran), and the copy runs. An answer too big to keep
//! leaves a mark: its copies are told the action is done.

use axum::body::{Body, Bytes};
use axum::extract::Request;
use axum::http::{header, HeaderMap, Method, StatusCode};
use axum::middleware::Next;
use axum::response::{IntoResponse, Response};
use sha2::{Digest, Sha256};
use std::collections::HashMap;
use std::sync::{Arc, LazyLock, Mutex};
use std::time::{Duration, Instant};
use tokio::sync::watch;
use tracing::Instrument;

use crate::error::ApiError;
use crate::i18n::{Lang, Text};

/// The header carrying the key of an action.
pub const HEADER: &str = "idempotency-key";
/// How long an answer is kept for its copies.
const KEEP: Duration = Duration::from_secs(120);
/// How long a copy waits for the first, still running: then it is told so, and the action is
/// not run twice.
const WAIT: Duration = Duration::from_secs(60);
/// Actions remembered at most, and the biggest answer kept: 2 MiB at worst.
const MAX_ENTRIES: usize = 256;
const MAX_BODY: u64 = 8 * 1024;

#[derive(Clone)]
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
            Answer::Kept { status, headers, body } => {
                let mut r = Response::new(Body::from(body.clone()));
                *r.status_mut() = *status;
                *r.headers_mut() = headers.clone();
                r
            }
            Answer::Done => ApiError::conflict(Text::build(|l| {
                match l {
                    Lang::Fr => "cette action a déjà été faite : rechargez pour voir le résultat",
                    Lang::En => "this action was already done: reload to see its result",
                    Lang::Es => "esta acción ya se hizo: recargue para ver el resultado",
                }
                .to_string()
            }))
            .into_response(),
        }
    }
}

fn still_running() -> Response {
    ApiError::conflict(Text::build(|l| {
        match l {
            Lang::Fr => "cette action est encore en cours",
            Lang::En => "this action is still running",
            Lang::Es => "esta acción todavía está en curso",
        }
        .to_string()
    }))
    .into_response()
}

enum Slot {
    /// Still running: the copies wait for its answer (`None` while running, and when it ends
    /// forgotten).
    Running(watch::Receiver<Option<Arc<Answer>>>),
    Done(Arc<Answer>),
}

struct Entry {
    at: Instant,
    slot: Slot,
}

static STORE: LazyLock<Mutex<HashMap<[u8; 32], Entry>>> = LazyLock::new(|| Mutex::new(HashMap::new()));

fn store() -> std::sync::MutexGuard<'static, HashMap<[u8; 32], Entry>> {
    STORE.lock().unwrap_or_else(|e| e.into_inner())
}

/// The key of an action within the store: the client's key, for this token and this route.
/// Without a token nothing is kept: a stranger cannot fill the store.
fn scope(req: &Request) -> Option<[u8; 32]> {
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
    let auth = req.headers().get(header::AUTHORIZATION).map(|v| v.as_bytes()).filter(|a| a.len() > "Bearer ".len())?;
    let mut h = Sha256::new();
    for part in [auth, req.method().as_str().as_bytes(), path.as_bytes(), req.uri().query().unwrap_or("").as_bytes(), key.as_bytes()] {
        h.update((part.len() as u64).to_le_bytes());
        h.update(part);
    }
    Some(h.finalize().into())
}

/// What a copy finds: the answer to give, a first still running to wait for, or nothing.
enum Found {
    Answer(Arc<Answer>),
    Wait(watch::Receiver<Option<Arc<Answer>>>),
    /// Not seen yet (or no room to remember it): this one runs, and tells its answer here.
    Run(Option<watch::Sender<Option<Arc<Answer>>>>),
}

fn find(id: [u8; 32]) -> Found {
    let mut store = store();
    let now = Instant::now();
    store.retain(|_, e| now.duration_since(e.at) < KEEP);
    match store.get(&id).map(|e| &e.slot) {
        Some(Slot::Done(a)) => return Found::Answer(a.clone()),
        Some(Slot::Running(rx)) => return Found::Wait(rx.clone()),
        None => {}
    }
    if store.len() >= MAX_ENTRIES {
        return Found::Run(None);
    }
    let (tx, rx) = watch::channel(None);
    store.insert(id, Entry { at: now, slot: Slot::Running(rx) });
    Found::Run(Some(tx))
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

fn settle(id: [u8; 32], tx: &watch::Sender<Option<Arc<Answer>>>, answer: Option<Answer>) {
    let mut store = store();
    match answer {
        None => {
            store.remove(&id);
        }
        Some(a) => {
            let a = Arc::new(a);
            if let Some(e) = store.get_mut(&id) {
                e.slot = Slot::Done(a.clone());
            }
            let _ = tx.send(Some(a));
        }
    }
}

/// Runs the action in its own task (it ends even when the client is gone), and keeps its answer.
async fn run(id: [u8; 32], tx: Option<watch::Sender<Option<Arc<Answer>>>>, req: Request, next: Next) -> Response {
    let lang = crate::i18n::current();
    let task = tokio::spawn(
        crate::i18n::scope(lang, async move {
            let resp = next.run(req).await;
            let Some(tx) = tx else { return resp };
            match keep(&resp) {
                Keep::Forget => {
                    settle(id, &tx, None);
                    resp
                }
                Keep::Mark => {
                    settle(id, &tx, Some(Answer::Done));
                    resp
                }
                Keep::Answer => {
                    let (parts, body) = resp.into_parts();
                    let Ok(bytes) = axum::body::to_bytes(body, MAX_BODY as usize).await else {
                        settle(id, &tx, Some(Answer::Done));
                        return Response::from_parts(parts, Body::empty());
                    };
                    settle(id, &tx, Some(Answer::Kept { status: parts.status, headers: parts.headers.clone(), body: bytes.clone() }));
                    Response::from_parts(parts, Body::from(bytes))
                }
            }
        })
        .instrument(tracing::Span::current()),
    );
    match task.await {
        Ok(r) => r,
        Err(_) => {
            store().remove(&id);
            Response::builder().status(StatusCode::INTERNAL_SERVER_ERROR).body(Body::empty()).unwrap_or_default()
        }
    }
}

/// The layer: an action with a key already seen gets the first answer.
pub async fn middleware(req: Request, next: Next) -> Response {
    let Some(id) = scope(&req) else { return next.run(req).await };
    loop {
        match find(id) {
            Found::Answer(a) => return a.response(),
            Found::Run(tx) => return run(id, tx, req, next).await,
            Found::Wait(mut rx) => {
                let answered = match tokio::time::timeout(WAIT, rx.wait_for(Option::is_some)).await {
                    Ok(Ok(a)) => Ok(a.clone()),
                    Ok(Err(_)) => Ok(None),
                    Err(_) => Err(()),
                };
                match answered {
                    Ok(Some(a)) => return a.response(),
                    // The first was forgotten (nothing ran): this one runs (found again).
                    Ok(None) => tokio::task::yield_now().await,
                    Err(()) => return still_running(),
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use axum::routing::post;
    use axum::Router;
    use std::sync::atomic::{AtomicU32, Ordering};
    use tower::ServiceExt;

    fn app(count: Arc<AtomicU32>, status: StatusCode) -> Router {
        Router::new()
            .route(
                "/api/next",
                post(move || {
                    let count = count.clone();
                    async move { (status, format!("run {}", count.fetch_add(1, Ordering::SeqCst) + 1)) }
                }),
            )
            .layer(axum::middleware::from_fn(middleware))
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

    #[tokio::test]
    async fn an_action_sent_again_runs_once() {
        let count = Arc::new(AtomicU32::new(0));
        let app = app(count.clone(), StatusCode::OK);
        let key = "a1b2c3d4-once";
        assert_eq!(text(app.clone().oneshot(call(Some(key), "Bearer t")).await.unwrap()).await, "run 1");
        assert_eq!(text(app.clone().oneshot(call(Some(key), "Bearer t")).await.unwrap()).await, "run 1", "the first answer");
        assert_eq!(count.load(Ordering::SeqCst), 1);
        assert_eq!(text(app.clone().oneshot(call(Some("a1b2c3d4-other"), "Bearer t")).await.unwrap()).await, "run 2", "another key");
        assert_eq!(text(app.clone().oneshot(call(None, "Bearer t")).await.unwrap()).await, "run 3", "no key");
    }

    #[tokio::test]
    async fn an_answer_is_not_given_to_another_account() {
        let count = Arc::new(AtomicU32::new(0));
        let app = app(count.clone(), StatusCode::OK);
        let key = "a1b2c3d4-account";
        assert_eq!(text(app.clone().oneshot(call(Some(key), "Bearer alice")).await.unwrap()).await, "run 1");
        assert_eq!(text(app.clone().oneshot(call(Some(key), "Bearer bob")).await.unwrap()).await, "run 2");
    }

    #[tokio::test]
    async fn an_error_of_the_action_is_given_again_without_running_it() {
        let count = Arc::new(AtomicU32::new(0));
        let app = app(count.clone(), StatusCode::BAD_GATEWAY);
        let key = "a1b2c3d4-error";
        assert_eq!(text(app.clone().oneshot(call(Some(key), "Bearer t")).await.unwrap()).await, "run 1");
        assert_eq!(text(app.clone().oneshot(call(Some(key), "Bearer t")).await.unwrap()).await, "run 1", "a device that missed a step is not sent it again");
    }

    #[tokio::test]
    async fn what_did_not_run_is_forgotten() {
        let count = Arc::new(AtomicU32::new(0));
        let app = app(count.clone(), StatusCode::UNAUTHORIZED);
        let key = "a1b2c3d4-refused";
        assert_eq!(text(app.clone().oneshot(call(Some(key), "Bearer t")).await.unwrap()).await, "run 1");
        assert_eq!(text(app.clone().oneshot(call(Some(key), "Bearer t")).await.unwrap()).await, "run 2", "the token refreshed, it runs");
    }

    #[tokio::test]
    async fn nothing_is_kept_without_a_token() {
        let count = Arc::new(AtomicU32::new(0));
        let app = app(count.clone(), StatusCode::OK);
        let key = "a1b2c3d4-anonymous";
        let anonymous = || Request::builder().method(Method::POST).uri("/api/next").header(HEADER, key).body(Body::empty()).unwrap();
        assert_eq!(text(app.clone().oneshot(anonymous()).await.unwrap()).await, "run 1");
        assert_eq!(text(app.clone().oneshot(anonymous()).await.unwrap()).await, "run 2");
    }

    #[tokio::test]
    async fn a_big_answer_leaves_a_mark() {
        let count = Arc::new(AtomicU32::new(0));
        let c = count.clone();
        let app = Router::new()
            .route(
                "/api/next",
                post(move || {
                    c.fetch_add(1, Ordering::SeqCst);
                    async move { "x".repeat(MAX_BODY as usize + 1) }
                }),
            )
            .layer(axum::middleware::from_fn(middleware));
        let key = "a1b2c3d4-big";
        assert_eq!(app.clone().oneshot(call(Some(key), "Bearer t")).await.unwrap().status(), StatusCode::OK);
        assert_eq!(app.clone().oneshot(call(Some(key), "Bearer t")).await.unwrap().status(), StatusCode::CONFLICT, "done, not run again");
        assert_eq!(count.load(Ordering::SeqCst), 1);
    }

    #[tokio::test]
    async fn a_copy_waits_for_the_first_still_running() {
        let count = Arc::new(AtomicU32::new(0));
        let c = count.clone();
        let app = Router::new()
            .route(
                "/api/next",
                post(move || {
                    let c = c.clone();
                    async move {
                        tokio::time::sleep(Duration::from_millis(100)).await;
                        format!("run {}", c.fetch_add(1, Ordering::SeqCst) + 1)
                    }
                }),
            )
            .layer(axum::middleware::from_fn(middleware));
        let key = "a1b2c3d4-wait";
        let (a, b) = tokio::join!(app.clone().oneshot(call(Some(key), "Bearer t")), async {
            tokio::time::sleep(Duration::from_millis(20)).await;
            app.clone().oneshot(call(Some(key), "Bearer t")).await
        });
        assert_eq!((text(a.unwrap()).await, text(b.unwrap()).await), ("run 1".to_string(), "run 1".to_string()));
        assert_eq!(count.load(Ordering::SeqCst), 1);
    }
}

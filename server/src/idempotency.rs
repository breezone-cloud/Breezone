//! Actions sent again over a shaky network: a client gives each action an `Idempotency-Key`
//! and sends it again, with the same key, when the answer did not come. The server runs the
//! action once and answers the copies with the first answer: a "next track" retried does not
//! skip two songs.
//!
//! The action runs in its own task, so that it ends (and its answer is kept) even when the
//! client gave up waiting. Answers are kept two minutes, for the same account (the key is mixed
//! with the `Authorization` header) and the same route. What is not worth keeping is not kept,
//! and a copy then runs again: a server error or a refused token (the client is meant to try
//! again), an answer too big, a stream.

use axum::body::{Body, Bytes};
use axum::extract::Request;
use axum::http::{header, HeaderMap, Method, StatusCode};
use axum::middleware::Next;
use axum::response::Response;
use sha2::{Digest, Sha256};
use std::collections::HashMap;
use std::sync::{Arc, LazyLock, Mutex};
use std::time::{Duration, Instant};
use tokio::sync::watch;

/// The header carrying the key of an action.
pub const HEADER: &str = "idempotency-key";
/// How long an answer is kept for its copies.
const KEEP: Duration = Duration::from_secs(120);
/// How long a copy waits for the first, still running, before running itself.
const WAIT: Duration = Duration::from_secs(60);
/// Actions remembered at most, and the biggest answer kept: 2 MiB at worst.
const MAX_ENTRIES: usize = 256;
const MAX_BODY: u64 = 8 * 1024;

#[derive(Clone)]
struct Answer {
    status: StatusCode,
    headers: HeaderMap,
    body: Bytes,
}

impl Answer {
    fn response(&self) -> Response {
        let mut r = Response::new(Body::from(self.body.clone()));
        *r.status_mut() = self.status;
        *r.headers_mut() = self.headers.clone();
        r
    }
}

enum Slot {
    /// Still running: the copies wait for its answer (`None` while running, and when it ends
    /// without an answer worth keeping).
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

/// The key of an action within the store: the client's key, for this account and this route.
fn scope(req: &Request) -> Option<[u8; 32]> {
    if !matches!(*req.method(), Method::POST | Method::PUT | Method::PATCH | Method::DELETE) {
        return None;
    }
    let path = req.uri().path();
    // A login answers tokens, an upload is too big to send twice anyway.
    if !path.starts_with("/api/") || path.starts_with("/api/auth/") {
        return None;
    }
    let key = req.headers().get(HEADER)?.to_str().ok()?.trim();
    if !(8..=128).contains(&key.len()) {
        return None;
    }
    let auth = req.headers().get(header::AUTHORIZATION).map(|v| v.as_bytes()).unwrap_or_default();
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

/// Whether an answer is kept for the copies: not a server error nor a refused token or a
/// limit (the client tries again for these), not a stream nor a big body.
fn keeps(r: &Response) -> bool {
    let s = r.status();
    let refused = s.is_server_error() || s == StatusCode::UNAUTHORIZED || s == StatusCode::TOO_MANY_REQUESTS;
    !refused
        && r.headers().get(header::CONTENT_TYPE).and_then(|v| v.to_str().ok()).is_none_or(|t| !t.starts_with("text/event-stream"))
        && axum::body::HttpBody::size_hint(r.body()).upper().is_some_and(|n| n <= MAX_BODY)
}

/// Runs the action in its own task (it ends even when the client is gone), and keeps its answer.
async fn run(id: [u8; 32], tx: Option<watch::Sender<Option<Arc<Answer>>>>, req: Request, next: Next) -> Response {
    let lang = crate::i18n::current();
    let task = tokio::spawn(crate::i18n::scope(lang, async move {
        let resp = next.run(req).await;
        let Some(tx) = tx else { return resp };
        if !keeps(&resp) {
            store().remove(&id);
            return resp;
        }
        let (parts, body) = resp.into_parts();
        let Ok(bytes) = axum::body::to_bytes(body, MAX_BODY as usize).await else {
            store().remove(&id);
            return Response::from_parts(parts, Body::empty());
        };
        let answer = Arc::new(Answer { status: parts.status, headers: parts.headers.clone(), body: bytes.clone() });
        if let Some(e) = store().get_mut(&id) {
            e.slot = Slot::Done(answer.clone());
        }
        let _ = tx.send(Some(answer));
        Response::from_parts(parts, Body::from(bytes))
    }));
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
                    // The first ended without an answer to share: this one runs (found again).
                    Ok(None) => tokio::task::yield_now().await,
                    // The first takes too long: this one runs, without waiting more.
                    Err(()) => return next.run(req).await,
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
    async fn a_server_error_runs_again() {
        let count = Arc::new(AtomicU32::new(0));
        let app = app(count.clone(), StatusCode::BAD_GATEWAY);
        let key = "a1b2c3d4-error";
        assert_eq!(text(app.clone().oneshot(call(Some(key), "Bearer t")).await.unwrap()).await, "run 1");
        assert_eq!(text(app.clone().oneshot(call(Some(key), "Bearer t")).await.unwrap()).await, "run 2");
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

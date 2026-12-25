#![allow(clippy::unwrap_used, reason = "tests")]
use super::*;
use breezone_module_sdk::{serde_json, testing};
use std::cell::RefCell;
use std::rc::Rc;

type Sent = Rc<RefCell<Vec<(Value, bool)>>>;

/// A server, and what it was sent: each body, and whether the token came with it.
fn server(url: &str) -> Sent {
    let sent: Sent = Rc::default();
    let kept = Rc::clone(&sent);
    testing::respond("POST", url, move |headers, body| {
        let v: Value = serde_json::from_slice(body).unwrap();
        let allowed = headers.contains(&("Authorization", "Bearer tk_1"));
        let status = if v["topic"] == "secret" && !allowed { 403 } else { 200 };
        kept.borrow_mut().push((v, allowed));
        host::Answer { status, headers: vec![], body: br#"{"id":"x1"}"#.to_vec() }
    });
    sent
}

fn notify(title: &str, message: &str) -> Result<Value> {
    Ntfy::query("notify@1", "send", json!({"title": title, "message": message}))
}

#[test]
fn sends_on_the_topic() {
    testing::reset();
    let sent = server("https://ntfy.sh");
    testing::account("ntfy", &json!({"topic": "maison-x7", "server": "", "token": ""}));
    Ntfy::check().unwrap();
    assert_eq!(host::account("ntfy").unwrap()["shown"]["name"], "ntfy.sh/maison-x7");
    notify("", "Fenêtre ouverte").unwrap();
    assert_eq!(sent.borrow()[1], (json!({"topic": "maison-x7", "message": "Fenêtre ouverte"}), false));
    notify("t", &"é".repeat(4000)).unwrap();
    assert_eq!(sent.borrow()[2].0["message"].as_str().unwrap().len(), MAX_BYTES);
}

#[test]
fn what_is_refused() {
    testing::reset();
    let sent = server("http://10.0.8.60:8080");
    let mut account = json!({"topic": "secret", "server": "http://10.0.8.60:8080/", "token": ""});
    testing::account("ntfy", &account);
    assert!(matches!(notify("", "x"), Err(Error::Invalid(m)) if m.contains("jeton")));
    account["token"] = json!("tk_1");
    testing::account("ntfy", &account);
    notify("", "x").unwrap();
    account["topic"] = json!("la maison");
    testing::account("ntfy", &account);
    assert!(notify("", "x").is_err());
    assert_eq!(sent.borrow().len(), 2);
    testing::answer("POST", "https://example.org", 200, "<html>");
    testing::account("ntfy", &json!({"topic": "a", "server": "example.org"}));
    assert!(matches!(notify("", "x"), Err(Error::Invalid(m)) if m.contains("serveur ntfy")));
}

/// Each installation has its own account: nothing goes on the topic of another.
#[test]
fn each_installation_writes_on_its_topic() {
    testing::reset();
    let (first, second) = (server("https://ntfy.sh"), server("https://ntfy.example.org"));
    testing::account("ntfy", &json!({"topic": "one"}));
    notify("", "a").unwrap();
    testing::account("ntfy", &json!({"topic": "two", "server": "ntfy.example.org"}));
    notify("", "b").unwrap();
    assert_eq!(first.borrow().iter().map(|(v, _)| v["topic"].clone()).collect::<Vec<_>>(), ["one"]);
    assert_eq!(second.borrow().iter().map(|(v, _)| v["topic"].clone()).collect::<Vec<_>>(), ["two"]);
}

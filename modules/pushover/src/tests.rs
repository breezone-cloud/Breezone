#![allow(clippy::unwrap_used, reason = "tests")]
use super::*;
use breezone_module_sdk::{serde_json, testing};
use std::cell::RefCell;
use std::rc::Rc;

const TOKEN: &str = "azGDORePK8gMaC0QOYAMyEEuzJnyUi";
const ONE: &str = "uQiRzpo4DXghDmr9QzzfQu27cmVRsG";
const TWO: &str = "gznej3rKEVAvPUxu9vvNnqpmZpokzF";

fn service() -> Rc<RefCell<Vec<Value>>> {
    testing::reset();
    let sent = Rc::new(RefCell::new(vec![]));
    let kept = Rc::clone(&sent);
    testing::respond("POST", API, move |_, body| {
        let v: Value = serde_json::from_slice(body).unwrap();
        let (status, answer) = if v["token"] != TOKEN {
            (400, json!({"status": 0, "token": "invalid", "errors": ["application token is invalid"]}))
        } else if v["user"] == ONE || v["user"] == TWO {
            (200, json!({"status": 1}))
        } else {
            (400, json!({"status": 0, "user": "invalid", "errors": ["user identifier is invalid"]}))
        };
        kept.borrow_mut().push(v);
        host::Answer { status, headers: vec![], body: answer.to_string().into_bytes() }
    });
    sent
}

fn account(user: &str, token: &str) {
    testing::account("pushover", &json!({"user": user, "token": token}));
}

fn notify(message: &str) -> Result<Value> {
    Pushover::query("notify@1", "send", json!({"title": "Alarme", "message": message}))
}

#[test]
fn sends_and_says_what_is_refused() {
    let sent = service();
    account(ONE, TOKEN);
    Pushover::check().unwrap();
    notify(&"é".repeat(2000)).unwrap();
    assert_eq!((sent.borrow()[1]["title"].clone(), sent.borrow()[1]["message"].as_str().unwrap().chars().count()), (json!("Alarme"), MAX_TEXT));
    account(ONE, ONE);
    assert!(matches!(notify("x"), Err(Error::Invalid(m)) if m.contains("jeton")));
    account(TOKEN, TOKEN);
    assert!(matches!(notify("x"), Err(Error::Invalid(m)) if m.contains("cette clé")));
    account("short", TOKEN);
    assert!(notify("x").is_err());
    assert_eq!(sent.borrow().len(), 4, "a key that cannot be one is not sent");
}

/// Each installation has its own account: a message goes to its user only.
#[test]
fn each_installation_writes_to_its_user() {
    let sent = service();
    account(ONE, TOKEN);
    notify("a").unwrap();
    account(TWO, TOKEN);
    notify("b").unwrap();
    assert_eq!(sent.borrow().iter().map(|v| (v["user"].clone(), v["message"].clone())).collect::<Vec<_>>(), [(json!(ONE), json!("a")), (json!(TWO), json!("b"))]);
}

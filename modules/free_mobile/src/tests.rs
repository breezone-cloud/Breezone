#![allow(clippy::unwrap_used, reason = "tests")]
use super::*;
use breezone_module_sdk::{serde_json, testing};
use std::cell::RefCell;
use std::rc::Rc;

fn line(user: &Value, status: u16) -> Rc<RefCell<Vec<Value>>> {
    testing::reset();
    testing::account("free_mobile", &json!({"user": user, "key": "k3y"}));
    let sent = Rc::new(RefCell::new(vec![]));
    let kept = Rc::clone(&sent);
    testing::respond("POST", API, move |_, body| {
        kept.borrow_mut().push(serde_json::from_slice(body).unwrap());
        host::Answer { status, headers: vec![], body: vec![] }
    });
    sent
}

fn notify(message: &str) -> Result<Value> {
    FreeMobile::query("notify@1", "send", json!({"title": "Alarme", "message": message}))
}

#[test]
fn sends_to_the_line() {
    let sent = line(&json!("12 34 56 78"), 200);
    FreeMobile::check().unwrap();
    assert_eq!(host::account("free_mobile").unwrap()["shown"]["name"], "•••• 5678");
    assert_eq!(notify("Fuite à la cave").unwrap(), json!({"sent": 1}));
    assert_eq!(sent.borrow()[1], json!({"user": "12345678", "pass": "k3y", "msg": "Alarme\nFuite à la cave"}));
    notify(&"é".repeat(2000)).unwrap();
    assert_eq!(sent.borrow()[2]["msg"].as_str().unwrap().chars().count(), MAX_TEXT);
}

#[test]
fn what_free_refuses() {
    line(&json!(1_234_567), 403);
    assert!(matches!(notify("x"), Err(Error::Invalid(m)) if m.contains("Notifications par SMS")));
    line(&json!("12345678"), 402);
    assert!(matches!(notify("x"), Err(Error::Unreachable(m)) if m.contains("trop de SMS")));
    let sent = line(&json!("camille"), 200);
    assert!(matches!(notify("x"), Err(Error::Invalid(_))));
    assert!(sent.borrow().is_empty());
}

/// Each installation has its own account: the SMS goes to its line only.
#[test]
fn each_installation_writes_to_its_line() {
    let first = line(&json!("11111111"), 200);
    notify("a").unwrap();
    let second = line(&json!("22222222"), 200);
    notify("b").unwrap();
    assert_eq!((first.borrow().len(), first.borrow()[0]["user"].clone()), (1, json!("11111111")));
    assert_eq!((second.borrow().len(), second.borrow()[0]["user"].clone()), (1, json!("22222222")));
}

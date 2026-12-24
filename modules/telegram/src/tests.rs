#![allow(clippy::unwrap_used, reason = "tests")]
use super::*;
use breezone_module_sdk::testing;
use std::cell::RefCell;
use std::rc::Rc;

const TOKEN: &str = "123456:AAbbCCddEEffGGhhIIjjKK-ll_mm";

/// A bot, who wrote to it, and what it sent (each body).
fn bot(typed: &str, updates: &Value) -> Rc<RefCell<Vec<Value>>> {
    testing::reset();
    testing::account("telegram", &json!({"token": TOKEN, "chats": typed}));
    testing::answer_json("POST", &format!("/bot{TOKEN}/getMe"), &json!({"ok": true, "result": {"id": 1, "username": "maison_bot"}}));
    testing::answer_json("POST", "/getUpdates", &json!({"ok": true, "result": updates}));
    let sent = Rc::new(RefCell::new(vec![]));
    let seen = Rc::clone(&sent);
    testing::respond("POST", "/sendMessage", move |_, body| {
        let v: Value = serde_json::from_slice(body).unwrap();
        let answer = match v["chat_id"].to_string().trim_matches('"') {
            "13" => json!({"ok": false, "error_code": 403, "description": "Forbidden: bot was blocked by the user"}),
            "-5" => json!({"ok": false, "error_code": 400, "description": "group chat was upgraded", "parameters": {"migrate_to_chat_id": -1005}}),
            _ => json!({"ok": true, "result": {}}),
        };
        seen.borrow_mut().push(v);
        host::Answer { status: if answer["ok"] == true { 200 } else { 400 }, headers: vec![], body: answer.to_string().into_bytes() }
    });
    sent
}

fn from(id: i64, name: &str) -> Value {
    json!({"update_id": id, "message": {"text": "bonjour", "chat": {"id": id, "type": "private", "first_name": name}}})
}

fn invalid(r: Result<()>) -> String {
    match r {
        Err(Error::Invalid(m)) => m,
        other => panic!("{other:?}"),
    }
}

#[test]
fn the_only_conversation_is_taken() {
    let sent = bot("", &json!([from(42, "Camille"), from(42, "Camille")]));
    Telegram::check().unwrap();
    assert_eq!(host::account("telegram").unwrap()["chats"], "42");
    assert_eq!(sent.borrow().len(), 1);
    assert_eq!(sent.borrow()[0]["chat_id"], "42");
}

#[test]
fn nobody_or_several_wrote() {
    bot("", &json!([]));
    assert!(invalid(Telegram::check()).contains("@maison_bot"));
    // A stranger may write to the bot: never taken by itself.
    let sent = bot("", &json!([from(42, "Camille"), from(77, "Inconnu")]));
    let said = invalid(Telegram::check());
    assert!(said.contains("Camille : 42") && said.contains("Inconnu : 77"), "{said}");
    assert!(sent.borrow().is_empty());
}

#[test]
fn a_notification_goes_to_each_conversation() {
    let sent = bot("42, -5 @maison", &json!([]));
    let answer = Telegram::query("notify@1", "send", json!({"title": "Été 🌞", "message": "Fenêtre *ouverte* <salon>"})).unwrap();
    assert_eq!(answer, json!({"sent": 3}));
    let sent = sent.borrow();
    assert_eq!(sent.iter().map(|m| m["chat_id"].to_string()).collect::<Vec<_>>(), ["\"42\"", "\"-5\"", "-1005", "\"@maison\""]);
    assert_eq!((&sent[0]["text"], &sent[0]["parse_mode"]), (&json!("Été 🌞\nFenêtre *ouverte* <salon>"), &Value::Null));
    assert_eq!(sent[0]["entities"][0]["length"], 6, "in UTF-16, as Telegram counts");
}

#[test]
fn a_conversation_that_refuses_does_not_stop_the_others() {
    let sent = bot("13, 42", &json!([]));
    let said = invalid(Telegram::query("notify@1", "send", json!({"title": "", "message": "x"})).map(|_| ()));
    assert!(said.contains("13"), "{said}");
    assert_eq!(sent.borrow().len(), 2);
}

#[test]
fn the_token_is_checked_and_never_told() {
    bot("42", &json!([]));
    testing::answer("POST", "/getMe", 401, br#"{"ok": false, "error_code": 401, "description": "Unauthorized"}"#.to_vec());
    assert!(!invalid(Telegram::check()).contains("AAbb"));
    for wrong in ["", "123456", "123456:abc", "123456:AAbbCCddEEffGGhhIIjjKK/../x"] {
        testing::account("telegram", &json!({"token": wrong}));
        assert!(invalid(Telegram::check()).contains("jeton"), "{wrong}");
    }
    assert!(chats("42, Camille").is_err());
}

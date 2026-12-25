#![allow(clippy::unwrap_used, reason = "tests")]
use super::*;
use breezone_module_sdk::{serde_json, testing};
use std::cell::RefCell;
use std::rc::Rc;

fn channel(id: &str, name: &'static str) -> Rc<RefCell<Vec<Value>>> {
    let url = format!("{API}{id}");
    testing::answer_json("GET", &url, &json!({"name": name, "channel_id": "1"}));
    let sent = Rc::new(RefCell::new(vec![]));
    let kept = Rc::clone(&sent);
    testing::respond("POST", &url, move |_, body| {
        kept.borrow_mut().push(serde_json::from_slice(body).unwrap());
        host::Answer { status: 204, headers: vec![], body: vec![] }
    });
    sent
}

fn account(url: &str) {
    testing::account("discord", &json!({"webhook": url}));
}

fn notify(title: &str, message: &str) -> Result<Value> {
    Discord::query("notify@1", "send", json!({"title": title, "message": message}))
}

#[test]
fn writes_in_the_channel() {
    testing::reset();
    let sent = channel("11/a-B_c", "Maison");
    account("https://discordapp.com/api/webhooks/11/a-B_c?wait=true");
    Discord::check().unwrap();
    assert_eq!(host::account("discord").unwrap()["shown"]["name"], "Maison");
    notify("Porte *", "@everyone ouverte").unwrap();
    assert_eq!(sent.borrow()[1], json!({"content": "**Porte \\***\n@everyone ouverte", "allowed_mentions": {"parse": []}}));
    notify("", &"é".repeat(3000)).unwrap();
    assert_eq!(sent.borrow()[2]["content"].as_str().unwrap().chars().count(), MAX_TEXT);
}

#[test]
fn only_a_webhook_of_discord() {
    testing::reset();
    for url in [
        "",
        "https://example.org/api/webhooks/11/abc",
        "https://discord.com/api/webhooks/11",
        "https://discord.com/api/webhooks/11/a/../../users",
        "https://discord.com.example.org/api/webhooks/11/abc",
    ] {
        account(url);
        assert!(matches!(notify("", "x"), Err(Error::Invalid(_))), "{url}");
    }
    assert!(testing::requests().is_empty());
    account("https://discord.com/api/webhooks/12/gone");
    testing::answer("POST", &format!("{API}12/gone"), 404, r#"{"message":"Unknown Webhook","code":10015}"#);
    assert!(matches!(notify("", "x"), Err(Error::Invalid(m)) if m.contains("n'existe plus") && !m.contains("gone")));
}

/// Each installation has its own account: nothing is written in the channel of another.
#[test]
fn each_installation_writes_in_its_channel() {
    testing::reset();
    let (first, second) = (channel("11/aaa", "A"), channel("22/bbb", "B"));
    account("https://discord.com/api/webhooks/11/aaa");
    notify("", "a").unwrap();
    account("https://discord.com/api/webhooks/22/bbb");
    notify("", "b").unwrap();
    assert_eq!((first.borrow().len(), first.borrow()[0]["content"].clone()), (1, json!("a")));
    assert_eq!((second.borrow().len(), second.borrow()[0]["content"].clone()), (1, json!("b")));
}

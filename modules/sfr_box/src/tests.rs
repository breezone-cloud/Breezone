#![allow(clippy::unwrap_used, reason = "tests")]
use super::*;
use breezone_module_sdk::testing;

const MANIFEST: &str = include_str!("../manifest.json");

fn ok(xml: &str) -> String {
    format!("<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n<rsp stat=\"ok\" version=\"1.0\">{xml}</rsp>")
}

/// A box that wants a token for its list, whose first one has expired when `stale`.
fn sfr(ip: &str, password: &str, phone: &str) {
    let at = |m: &str| format!("http://{ip}/api/1.0/?method={m}");
    let fail = |code: u32| format!("<rsp stat=\"fail\" version=\"1.0\"><err code=\"{code}\" msg=\"x\" /></rsp>");
    testing::answer(
        "GET",
        &at("system.getInfo"),
        200,
        ok("<system product_id=\"NB6VAC-FXC-r0\" serial_number=\"XU1\" mac_addr=\"02:00:5E:10:00:01\" version_mainfirmware=\"NB6VAC-MAIN-R4.0.44k\" />"),
    );
    testing::answer("GET", &at("wan.getInfo"), 200, ok("<wan status=\"up\" />"));
    testing::answer("GET", &at("auth.getToken"), 200, ok(&format!("<auth token=\"tok{ip}\" method=\"all\" />")));
    testing::answer("GET", &at("auth.checkToken"), 200, fail(204));
    let proof = hash(&format!("tok{ip}"), "admin", password).unwrap();
    testing::answer("GET", &at(&format!("auth.checkToken&token=tok{ip}&hash={proof}")), 200, ok(&format!("<auth token=\"tok{ip}\" />")));
    testing::answer("GET", &at("lan.getHostsList"), 200, fail(115));
    let list = format!(
        "<host name=\"{phone}\" ip=\"192.168.1.20\" mac=\"02:00:5e:00:00:a1\" status=\"online\" /><host name=\"laptop\" ip=\"192.168.1.21\" mac=\"02:00:5E:00:00:B2\" status=\"offline\" /><host name=\"broken\" mac=\"no\" />"
    );
    testing::answer("GET", &at(&format!("lan.getHostsList&token=tok{ip}")), 200, ok(&list));
}

fn open(ip: Option<&str>, password: Option<&str>) -> SfrBox {
    testing::open(json!({"host": ip}), password.map(|p| json!({"password": p})))
}

#[test]
fn the_phones_and_the_connection() {
    testing::reset();
    sfr("192.168.1.1", "secret", "iPhone-Emma");
    let b = open(None, Some("secret"));
    let d = b.describe().unwrap();
    assert_eq!((d.model.as_str(), d.identity.as_deref()), ("SFR Box (NB6VAC)", Some("02:00:5e:10:00:01")));
    let s = testing::check(&b, MANIFEST);
    assert_eq!((s.len(), &s["online"]["code"], &s["who:02:00:5e:00:00:a1"]["presence"]), (2, &json!("yes"), &json!(true)));
    let logins = testing::requests().iter().filter(|r| r.contains("checkToken")).count();
    assert_eq!(logins, 1, "the token is kept");
}

#[test]
fn a_wrong_password_is_tried_once() {
    testing::reset();
    sfr("192.168.1.1", "secret", "x");
    let b = open(None, Some("nope"));
    assert!(matches!(b.describe(), Err(Error::Invalid(m)) if m.contains("password")) && b.read().is_err());
    assert_eq!(testing::requests().iter().filter(|r| r.contains("checkToken")).count(), 1);
    assert!(matches!(open(None, None).describe(), Err(Error::Invalid(_))));
}

#[test]
fn the_proof_of_the_password() {
    let h = hash("afd1baa4cb261bfc08ec2dc0ade3b4", "admin", "password").unwrap();
    assert_eq!(h, "3e89f9170f9e64e5132aa6f72a520ffd45f952f259872a60e9acde5dba45ff6488cc72099f52b8414e5b182b8e1c2b4b87863bd67b0134904adfe00ae6c6499e");
}

#[test]
fn nothing_of_another_installation() {
    testing::reset();
    sfr("192.168.1.1", "one", "iPhone-Emma");
    sfr("192.168.7.1", "two", "Pixel-Paul");
    let names = |b: &SfrBox| b.describe().unwrap().devices.into_iter().map(|d| d.name).collect::<Vec<_>>();
    assert_eq!(names(&open(None, Some("one"))), ["Internet accessible", "iPhone-Emma"]);
    testing::swap_store(Default::default());
    assert_eq!(names(&open(Some("192.168.7.1"), Some("two"))), ["Internet accessible", "Pixel-Paul"]);
    assert!(open(Some("192.168.7.1"), Some("one")).describe().is_err());
}

use super::*;
use breezone_module_sdk::testing;
use std::rc::Rc;

const MANIFEST: &str = include_str!("../manifest.json");
const N: &str = "a8da41d5d0b78e6d4be8e3f982e349df5cf6a0ee1b9052f7b9cc278230e1e04907d37063d181082924bb9eaa008eb1f5a6725783ce60bd5d10587b41ca8aec2f";
const D: &str = "2c6ef2f02f327e7a68856aa89836f393a1c50ce85bbc88f8c39de3afb0e95fb9aab65eb918309e2f62d9ea5dc4a4832469d80d1a36f55d0c3e22e2059caca461";

fn hex(s: &str) -> Vec<u8> {
    (0..s.len()).step_by(2).map(|i| u8::from_str_radix(&s[i..i + 2], 16).unwrap()).collect()
}

fn account() -> Value {
    json!({"email": "me@example.com", "email_used": "me@example.com", "devices": {
        "7C4E01": {"name": "Kitchen", "password": ":1:pass-one"},
        "7C4E02": {"name": "Upstairs", "password": ":1:pass-two"},
    }})
}

fn reported() -> Value {
    json!({"batPct": 87, "sku": "i755840", "cleanMissionStatus": {"cycle": "clean", "phase": "run", "error": 0, "mssnM": 12, "sqft": 108}})
}

/// A robot: its password, what it says once connected, the commands it took.
struct Fake {
    blid: &'static str,
    password: &'static str,
    said: Value,
    code: u8,
    commands: RefCell<Vec<String>>,
    tls: RefCell<Option<tls::fake::Server>>,
    buf: RefCell<Vec<u8>>,
}

impl Fake {
    fn new(blid: &'static str, password: &'static str) -> Rc<Fake> {
        Rc::new(Fake { blid, password, said: reported(), code: 0, commands: RefCell::default(), tls: RefCell::default(), buf: RefCell::default() })
    }

    fn message(v: &Value) -> Vec<u8> {
        mqtt::publish("$aws/things/X/shadow/update", json!({"state": {"reported": v}}).to_string().as_bytes())
    }

    fn feed(&self, bytes: &[u8]) -> Vec<Vec<u8>> {
        let mut out = vec![];
        let plain = match self.tls.borrow_mut().as_mut() {
            Some(t) => {
                let (answer, data) = t.feed(bytes);
                if !answer.is_empty() {
                    out.push(answer);
                }
                data
            }
            None => bytes.to_vec(),
        };
        self.buf.borrow_mut().extend(plain);
        let mut said = vec![];
        loop {
            let first = self.buf.borrow().first().copied();
            if first == Some(0x10) {
                // The connection: who, and with which password.
                let all = std::mem::take(&mut *self.buf.borrow_mut());
                let good = all == mqtt::connect(self.blid, self.password, KEEP_ALIVE_S);
                said.push(vec![0x20, 2, 0, if good { self.code } else { 5 }]);
                if good && self.code == 0 {
                    // Its state in two pieces, as a robot does.
                    said.push(Self::message(&json!({"batPct": self.said["batPct"], "sku": self.said["sku"]})));
                    said.push(Self::message(&json!({"cleanMissionStatus": self.said["cleanMissionStatus"]})));
                }
                continue;
            }
            match mqtt::next(&mut self.buf.borrow_mut()).unwrap() {
                Some(mqtt::Packet::Message { topic, payload, .. }) => {
                    assert_eq!(topic, "cmd");
                    let v: Value = serde_json::from_slice(&payload).unwrap();
                    assert_eq!(v["initiator"], "localApp");
                    let c = v["command"].as_str().unwrap().to_string();
                    if c == "pause" {
                        said.push(Self::message(&json!({"cleanMissionStatus": {"phase": "stop"}})));
                    }
                    self.commands.borrow_mut().push(c);
                }
                Some(_) => {}
                None => break,
            }
        }
        for s in said {
            out.push(match self.tls.borrow_mut().as_mut() {
                Some(t) => t.seal(&s),
                None => s,
            });
        }
        out
    }
}

/// Puts robots on the bench, each at its address; the broadcast question finds them.
fn network(robots: Vec<(&'static str, Rc<Fake>)>) {
    testing::answer_sent(move |s, data| {
        let url = testing::subscribed()[s as usize - 1].clone();
        if url == "udp://255.255.255.255:5678" {
            assert_eq!(data, FIND);
            let mut all: Vec<Vec<u8>> = robots.iter().map(|(ip, r)| json!({"hostname": format!("iRobot-{}", r.blid), "ip": ip}).to_string().into_bytes()).collect();
            // The question itself comes back, and a robot of somebody else answers.
            all.insert(0, FIND.to_vec());
            all.push(json!({"hostname": "Roomba-FFFF99", "ip": "192.0.2.99"}).to_string().into_bytes());
            return all;
        }
        robots.iter().find(|(ip, _)| url.ends_with(&format!("//{ip}:8883"))).map(|(_, r)| r.feed(data)).unwrap_or_default()
    });
}

fn read(d: &Roomba) -> BTreeMap<String, State> {
    d.read().unwrap().into_iter().collect()
}

#[test]
fn the_manifest_is_valid() {
    let m: Value = serde_json::from_str(MANIFEST).unwrap();
    assert_eq!((&m["id"], &m["provides"]["traits"]), (&json!("roomba"), &json!(["vacuum@1.0"])));
    assert_eq!(m["permissions"]["network"]["mdns"], json!([MDNS]));
}

#[test]
fn the_account_gives_the_robots_once_and_its_password_is_not_kept() {
    testing::reset();
    testing::account("roomba", &json!({"email": "me@example.com", "password": "p&ss word", "country": "be"}));
    testing::answer_json(
        "GET",
        "endpoints?country_code=BE",
        &json!({"gigya": {"api_key": "K", "datacenter_domain": "eu1.gigya.com"}, "deployments": {"v007": {"httpBase": "https://old.prod.iot.irobotapi.com"}, "v011": {"httpBase": "https://new.prod.iot.irobotapi.com"}}}),
    );
    testing::respond("POST", "https://accounts.eu1.gigya.com/accounts.login", |_, b| {
        let good = String::from_utf8_lossy(b).contains("loginID=me%40example.com&password=p%26ss%20word");
        let v = if good { json!({"errorCode": 0, "UID": "U", "UIDSignature": "S", "signatureTimestamp": "1"}) } else { json!({"errorCode": 403042, "statusCode": 403}) };
        host::Answer { status: 200, headers: vec![], body: v.to_string().into_bytes() }
    });
    testing::answer_json(
        "POST",
        "https://new.prod.iot.irobotapi.com/v2/login",
        &json!({"robots": {"7C4E01": {"name": "Kitchen", "sku": "i7", "password": ":1:pass-one"}, "7C4E09": {"name": "No password"}}}),
    );
    Account::check().unwrap();
    let kept = host::account("roomba").unwrap();
    assert_eq!(kept["devices"], json!({"7C4E01": {"name": "Kitchen", "password": ":1:pass-one", "model": "i7"}}));
    assert_eq!(kept["shown"], json!({"devices": ["Kitchen"]}));
    assert!(!kept.to_string().contains("p&ss"));
    // Checked again without the password: nothing is asked of iRobot.
    let asked = testing::requests().len();
    Account::check().unwrap();
    assert_eq!(testing::requests().len(), asked);

    testing::account("roomba", &json!({"email": "me@example.com", "password": "wrong", "country": "be"}));
    assert!(matches!(Account::check(), Err(Error::Invalid(m)) if m.contains("refuse")));
}

#[test]
fn a_recent_robot_is_found_read_and_driven() {
    testing::reset();
    testing::set_now(1_000);
    testing::account("roomba", &json!({"email": "a", "devices": {"7C4E01": {"name": "Kitchen", "password": ":1:pass-one"}}}));
    let robot = Fake::new("7C4E01", ":1:pass-one");
    network(vec![("192.0.2.21", Rc::clone(&robot))]);
    let d: Roomba = testing::open(json!({}), None);
    let states = testing::check(&d, MANIFEST);
    let s = &states["7C4E01"];
    assert_eq!((&s["status"], &s["battery"], &s["area"], &s["duration"]), (&json!("cleaning"), &json!(87), &json!(10.0), &json!(12)));
    assert!(testing::subscribed().contains(&"tls://192.0.2.21:8883".to_string()));

    // Sent home while it cleans: stopped first.
    d.act("7C4E01", TRAIT, "dock", &Map::new()).unwrap();
    assert_eq!(*robot.commands.borrow(), ["pause", "dock"]);
    // Stopped in its mission: it is paused, and starts where it was.
    assert_eq!(read(&d)["7C4E01"]["status"], "paused");
    d.act("7C4E01", TRAIT, "start", &Map::new()).unwrap();
    d.act("7C4E01", TRAIT, "locate", &Map::new()).unwrap();
    assert_eq!(robot.commands.borrow()[2..], ["resume", "find"]);

    // What it pushes is known at once.
    let s = testing::subscribed().iter().position(|u| u.starts_with("tls://")).unwrap() as u32 + 1;
    let changed = testing::changed_count();
    d.on_message(s, &Fake::message(&json!({"cleanMissionStatus": {"phase": "stuck", "error": 17}}))).unwrap();
    assert_eq!(testing::changed_count(), changed + 1);
    let now = &read(&d)["7C4E01"];
    assert_eq!((&now["status"], &now["error"], &now["error_code"]), (&json!("error"), &json!("trapped"), &json!(17)));

    // Silent: a ping, then a new connection.
    let count = || testing::subscribed().iter().filter(|u| u.starts_with("tls://")).count();
    testing::set_now(1_030);
    read(&d);
    assert!(testing::sent().iter().any(|(_, b)| *b == mqtt::PING));
    assert_eq!(count(), 1);
    testing::set_now(1_200);
    read(&d);
    assert_eq!(count(), 2);
}

#[test]
fn an_older_robot_is_spoken_to_with_its_own_tls() {
    testing::reset();
    testing::set_rsa_keys((vec![], vec![]), (hex(N), vec![1, 0, 1]));
    testing::account("roomba", &json!({"devices": {"7C4E01": {"name": "Kitchen", "password": ":1:pass-one"}}}));
    host::store_set("old:7C4E01", Some(b"1"));
    let robot = Fake::new("7C4E01", ":1:pass-one");
    *robot.tls.borrow_mut() = Some(tls::fake::Server::new(hex(N), hex(D)));
    network(vec![("192.0.2.21", Rc::clone(&robot))]);
    let d: Roomba = testing::open(json!({}), None);
    assert_eq!(read(&d)["7C4E01"]["status"], "cleaning");
    d.act("7C4E01", TRAIT, "stop", &Map::new()).unwrap();
    assert_eq!(*robot.commands.borrow(), ["stop"]);
    // Neither the password nor the commands go in clear.
    for (_, b) in testing::sent() {
        let t = String::from_utf8_lossy(&b);
        assert!(!t.contains("pass-one") && !t.contains("localApp"));
    }
}

#[test]
fn a_robot_that_refuses_is_left_alone_and_does_not_hide_the_others() {
    testing::reset();
    testing::set_now(1_000);
    testing::account("roomba", &account());
    network(vec![("192.0.2.21", Fake::new("7C4E01", "changed since")), ("192.0.2.22", Fake::new("7C4E02", ":1:pass-two"))]);
    let d: Roomba = testing::open(json!({}), None);
    assert_eq!(read(&d).keys().collect::<Vec<_>>(), ["7C4E02"]);
    let tried = || testing::subscribed().iter().filter(|u| u.contains("192.0.2.21:8883")).count();
    assert_eq!(tried(), 1);
    testing::set_now(1_000 + RETRY_S);
    read(&d);
    assert_eq!(tried(), 1);
    assert!(matches!(d.act("7C4E01", TRAIT, "start", &Map::new()), Err(Error::Invalid(m)) if m.contains("refuse son mot de passe")));
}

/// Two homes, each with its account: neither sees, drives nor names the robots of the other.
#[test]
fn nothing_leaks_between_installations() {
    testing::reset();
    testing::set_now(1_000);
    let (one, two) = (Fake::new("7C4E01", ":1:pass-one"), Fake::new("7C4E02", ":1:pass-two"));
    network(vec![("192.0.2.21", Rc::clone(&one)), ("192.0.2.22", Rc::clone(&two))]);
    let of = |b: &str, n: &str, p: &str| json!({"devices": {b: {"name": n, "password": p}}});

    testing::account("roomba", &of("7C4E01", "Kitchen", ":1:pass-one"));
    let a: Roomba = testing::open(json!({}), None);
    assert_eq!(read(&a).keys().collect::<Vec<_>>(), ["7C4E01"]);
    assert!(matches!(a.act("7C4E02", TRAIT, "start", &Map::new()), Err(Error::Invalid(_))));
    let store = testing::swap_store(Default::default());
    assert!(store.keys().all(|k| k.contains("7C4E01")), "{store:?}");

    testing::account("roomba", &of("7C4E02", "Upstairs", ":1:pass-two"));
    let b: Roomba = testing::open(json!({}), None);
    assert_eq!(read(&b).keys().collect::<Vec<_>>(), ["7C4E02"]);
    let told = format!("{} {:?}", b.diagnostic().unwrap(), b.describe().unwrap().devices.iter().map(|d| (&d.reference, &d.name)).collect::<Vec<_>>());
    assert!(!told.contains("7C4E01") && !told.contains("Kitchen") && !told.contains("pass-"));
    assert!(one.commands.borrow().is_empty() && two.commands.borrow().is_empty());
}

#[test]
fn what_the_robot_does() {
    let s = |phase: &str, cycle: &str, error: i64| status_of(&json!({"phase": phase, "cycle": cycle, "error": error}));
    assert_eq!(s("charge", "none", 0), "docked");
    assert_eq!(s("hmMidMsn", "clean", 0), "returning");
    assert_eq!(s("stop", "none", 0), "idle");
    assert_eq!(s("stop", "clean", 0), "paused");
    assert_eq!(s("stop", "clean", 2), "error");
    assert!(state_of(&json!({"batPct": 3})).is_none());
}

#[test]
fn unreadable_bytes_are_refused() {
    let quiet: tls::Random = |b| {
        b.fill(9);
        Ok(())
    };
    let none: tls::KeyOf = |_| Err(Error::Invalid("no key".into()));
    for bad in [&b"HTTP/1.1 400 Bad"[..], &[21, 3, 3, 0, 2, 2, 40], &[22, 3, 3, 0, 4, 14, 0, 0, 0], &[20, 3, 3, 0, 1, 1], &[23, 3, 3, 0, 1, 1], &[22, 3, 3, 0, 6, 2, 0, 0, 2, 3, 3]]
    {
        let (mut t, _) = Tls::start(quiet, none).unwrap();
        assert!(t.feed(bad).is_err(), "{bad:?}");
    }
    assert!(mqtt::next(&mut vec![0x30, 0xff, 0xff, 0xff, 0xff, 1]).is_err());
    assert!(mqtt::next(&mut vec![0x30, 2, 0, 9]).is_err());
    assert_eq!(mqtt::next(&mut vec![0x30, 9, 0]), Ok(None));
    assert!(found(b"{}").is_none() && found(FIND).is_none());
}

/// Against a real TLS library: `openssl s_server -tls1_2 -cipher AES128-SHA256 -rev`, with
/// `ROOMBA_TLS=host:port` and the modulus of its certificate in `ROOMBA_N`.
#[test]
#[ignore = "needs a TLS server"]
fn a_real_tls_server_understands() {
    use std::io::{Read, Write};
    let mut tcp = std::net::TcpStream::connect(std::env::var("ROOMBA_TLS").unwrap()).unwrap();
    tcp.set_read_timeout(Some(std::time::Duration::from_secs(5))).unwrap();
    let (mut t, hello) = Tls::start(random, |_| Ok((hex(&std::env::var("ROOMBA_N").unwrap()), vec![1, 0, 1]))).unwrap();
    tcp.write_all(&hello).unwrap();
    let mut buf = [0u8; 4096];
    let mut said = vec![];
    let mut asked = false;
    while !said.ends_with(b"\n") {
        let n = tcp.read(&mut buf).unwrap();
        assert!(n > 0, "closed");
        let step = t.feed(&buf[..n]).unwrap();
        tcp.write_all(&step.send).unwrap();
        said.extend(step.data);
        if t.ready && !asked {
            asked = true;
            tcp.write_all(&t.seal(b"abcdef\n").unwrap()).unwrap();
        }
    }
    assert_eq!(said, b"fedcba\n");
}

use super::*;
use breezone_module_sdk::testing;
use std::rc::Rc;

const MANIFEST: &str = include_str!("../manifest.json");

fn shade(id: i64, more: Value) -> Value {
    let mut v = json!({"shadeId": id, "name": format!("Volet {id}"), "shadeType": 0, "tiltType": 0, "position": 0, "target": 0, "direction": 0, "flipPosition": false});
    v.as_object_mut().unwrap().extend(more.as_object().unwrap().clone());
    v
}

fn controller(host_: &str, id: &str, shades: Value, groups: Value) {
    testing::answer_json("GET", &format!("http://{host_}:8081/discovery"), &json!({"serverId": id, "hostname": "somfy", "version": "v2.4.7", "shades": shades, "groups": groups}));
}

fn orders(host_: &str) -> Rc<RefCell<Vec<(String, Value)>>> {
    let kept = Rc::new(RefCell::new(vec![]));
    for path in ["shadeCommand", "tiltCommand", "groupCommand"] {
        let k = Rc::clone(&kept);
        testing::respond("PUT", &format!("http://{host_}:8081/{path}"), move |_, body| {
            k.borrow_mut().push((path.to_string(), serde_json::from_slice(body).unwrap()));
            host::Answer { status: 200, headers: vec![], body: br#"{"status":"SUCCESS"}"#.to_vec() }
        });
    }
    kept
}

fn set(d: &EspSomfy, reference: &str, open: i64) {
    d.act(reference, "cover.position", "set", &State::from_iter([("position".to_string(), json!(open))])).unwrap();
}

#[test]
fn how_open_each_cover_is() {
    testing::reset();
    let shades = json!([
        shade(1, json!({"position": 70, "target": 100, "direction": 1})),
        shade(2, json!({"position": 70, "flipPosition": true})),
        shade(3, json!({"shadeType": 3, "position": 30, "direction": 1})),
        shade(4, json!({"tiltType": 1, "tiltPosition": 25})),
        shade(5, json!({"tiltType": 3, "tiltPosition": 25})),
        shade(6, json!({"shadeType": 9, "position": 100}))
    ]);
    controller(
        "10.0.8.1",
        "A1",
        shades,
        json!([{"groupId": 1, "name": "Tous", "linkedShades": [{"shadeId": 1}, {"shadeId": 2}]}, {"groupId": 2, "name": "Vide", "linkedShades": []}]),
    );
    let s = testing::check(&testing::open::<EspSomfy>(json!({"host": "10.0.8.1"}), None), MANIFEST);
    assert_eq!(s["shade-1"], json!({"position": 30, "target": 0, "moving": "closing", "stoppable": true}).as_object().unwrap().clone());
    assert_eq!(s["shade-2"]["position"], 70);
    assert_eq!((s["shade-3"]["position"].clone(), s["shade-3"]["moving"].clone()), (json!(30), json!("opening")), "an awning opens going out");
    assert_eq!(s["tilt-4"]["value"], 75);
    assert_eq!(s["shade-5"]["position"], 75, "slats only");
    assert_eq!(s["shade-6"]["on"], true);
    assert_eq!((s["group-1"]["position"].clone(), s["group-1"]["moving"].clone()), (json!(50), json!("closing")));
    assert!(!s.contains_key("group-2"));
}

#[test]
fn orders_are_for_the_right_way() {
    testing::reset();
    let shades = json!([
        shade(1, json!({"position": 50, "direction": -1})),
        shade(3, json!({"shadeType": 3})),
        shade(5, json!({"shadeType": 5, "position": 0})),
        shade(6, json!({"shadeType": 9, "position": 100})),
        shade(7, json!({"tiltType": 1}))
    ]);
    controller("10.0.8.2", "A1", shades, json!([{"groupId": 4, "name": "Tous", "linkedShades": [1, 7]}]));
    let sent = orders("10.0.8.2");
    let d: EspSomfy = testing::open(json!({"host": "10.0.8.2"}), None);
    set(&d, "shade-1", 100);
    set(&d, "shade-1", 30);
    d.act("shade-1", "cover.position", "stop", &State::new()).unwrap();
    d.act("shade-7", "cover.position", "stop", &State::new()).unwrap();
    set(&d, "shade-3", 100);
    set(&d, "shade-3", 20);
    set(&d, "shade-5", 100);
    set(&d, "shade-5", 0);
    d.act("shade-6", "generic.switch", "set", &State::from_iter([("on".to_string(), json!(true))])).unwrap();
    d.act("tilt-7", "generic.number", "set", &State::from_iter([("value".to_string(), json!(40))])).unwrap();
    set(&d, "group-4", 0);
    let expected = [
        ("shadeCommand", json!({"shadeId": 1, "command": "up"})),
        ("shadeCommand", json!({"shadeId": 1, "target": 70})),
        ("shadeCommand", json!({"shadeId": 1, "command": "my"})),
        ("shadeCommand", json!({"shadeId": 3, "command": "down"})),
        ("shadeCommand", json!({"shadeId": 3, "target": 20})),
        // Already open: not pressed. Then pressed once, to close.
        ("shadeCommand", json!({"shadeId": 5, "command": "toggle"})),
        ("tiltCommand", json!({"shadeId": 7, "target": 60})),
        ("groupCommand", json!({"groupId": 4, "command": "down"})),
    ];
    assert_eq!(*sent.borrow(), expected.map(|(p, v)| (p.to_string(), v)));
}

#[test]
fn each_installation_has_its_own_controller() {
    testing::reset();
    controller("10.0.8.3", "A1", json!([shade(1, json!({"name": "Salon", "position": 0}))]), json!([]));
    controller("10.0.8.4", "B2", json!([shade(1, json!({"name": "Bureau", "position": 100}))]), json!([]));
    let (a, b): (EspSomfy, EspSomfy) = (testing::open(json!({"host": "10.0.8.3"}), None), testing::open(json!({"host": "10.0.8.4"}), None));
    assert_eq!((a.describe().unwrap().devices[0].name.clone(), b.describe().unwrap().devices[0].name.clone()), ("Salon".into(), "Bureau".into()));
    assert_eq!((a.read().unwrap()[0].1["position"].clone(), b.read().unwrap()[0].1["position"].clone()), (json!(100), json!(0)));
    // The address went to the controller of another home.
    let moved: EspSomfy = testing::open(json!({"host": "10.0.8.4", "device_id": "A1"}), None);
    assert!(matches!(moved.read(), Err(Error::Unreachable(_))));
    assert_eq!(EspSomfy::identify("10.0.8.4", Some(&json!({}))).unwrap().device_id.as_deref(), Some("B2"));
}

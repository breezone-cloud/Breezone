use super::*;
use breezone_module_sdk::testing;
use std::rc::Rc;

const MANIFEST: &str = include_str!("../manifest.json");
const API: &str = "http://192.168.1.20:8095/api";
const INFO: &str = "http://192.168.1.20:8095/info";

thread_local! {
    /// The library answers an error, the players still answer.
    static LIBRARY_DOWN: Cell<bool> = const { Cell::new(false) };
}

type Calls = Rc<RefCell<Vec<(String, Value)>>>;

fn player(id: &str, name: &str, more: Value) -> Value {
    let mut p = json!({
        "player_id": id, "provider": "airplay", "type": "player", "name": name, "available": true, "enabled": true, "hide_in_ui": false,
        "device_info": {"manufacturer": "Acme", "model": "One"}, "playback_state": "idle", "volume_level": 20, "volume_muted": false,
        "group_members": [], "can_group_with": ["airplay"], "synced_to": null, "active_group": null, "active_source": null, "current_media": null
    });
    p.as_object_mut().unwrap().extend(more.as_object().unwrap().clone());
    p
}

fn queue(id: &str, more: Value) -> Value {
    let mut q = json!({"queue_id": id, "items": 0, "shuffle_enabled": false, "repeat_mode": "off", "state": "idle", "current_index": null, "elapsed_time": 0.0, "current_item": null, "next_item": null});
    q.as_object_mut().unwrap().extend(more.as_object().unwrap().clone());
    q
}

fn track(n: i64) -> Value {
    json!({
        "queue_item_id": format!("i{n}"), "name": format!("Artist - Song {n}"), "duration": 200,
        "media_item": {
            "media_type": "track", "name": format!("Song {n}"), "uri": format!("library://track/{n}"), "artists": [{"name": "Artist"}],
            "album": {"name": "Album", "image": {"type": "thumb", "path": "/music/a b.jpg", "provider": "files", "remotely_accessible": false, "proxy_id": null}}
        }
    })
}

/// A server with a playing speaker, one that follows it, a radio, a group and what is not shown.
fn serve() -> Calls {
    testing::reset();
    testing::set_now(1_000);
    LIBRARY_DOWN.set(false);
    testing::answer_json(
        "GET",
        INFO,
        &json!({"server_id": "abc", "server_version": "2.10.9", "schema_version": 32, "name": "Music Assistant", "internal_url": "http://172.17.0.2:8095"}),
    );
    let calls: Calls = Rc::default();
    let seen = Rc::clone(&calls);
    testing::respond("POST", API, move |headers, body| {
        let status = |status, v: Value| host::Answer { status, headers: vec![], body: v.to_string().into_bytes() };
        if !headers.iter().any(|(k, v)| *k == "Authorization" && *v == "Bearer secret") {
            return status(401, json!({"details": "Authentication required"}));
        }
        let m: Value = breezone_module_sdk::serde_json::from_slice(body).unwrap();
        let (command, args) = (m["command"].as_str().unwrap().to_string(), m["args"].clone());
        seen.borrow_mut().push((command.clone(), args.clone()));
        if LIBRARY_DOWN.get() && command.ends_with("/library_items") {
            return status(500, json!({"details": "scanning"}));
        }
        status(
            200,
            match command.as_str() {
                "players/all" => json!([
                    player("a", "Kitchen", json!({"playback_state": "playing", "active_source": "a", "volume_level": 35,
                        "current_media": {"uri": "x", "title": "Song 2", "artist": "Artist", "album": "Album", "image_url": "http://172.17.0.2:8095/imageproxy/77?size=512"}})),
                    player("b", "Bedroom", json!({"playback_state": "playing", "synced_to": "a", "active_source": "a"})),
                    player("c", "Office", json!({"playback_state": "playing", "active_source": "c", "current_media": {"title": "News at noon", "media_type": "radio"}})),
                    player("d", "Everywhere", json!({"type": "group", "group_volume": 50, "volume_level": null, "can_group_with": []})),
                    player("e", "Garage", json!({"available": false})),
                    player("f", "Television", json!({"playback_state": "playing", "active_source": "hdmi", "can_group_with": []})),
                    player("g", "Behind", json!({"type": "protocol"})),
                    player("h", "Hidden", json!({"hide_in_ui": true})),
                ]),
                "player_queues/all" => json!([
                    queue("a", json!({"items": 3, "state": "playing", "current_index": 1, "elapsed_time": 30.0, "elapsed_time_last_updated": 990.0,
                        "current_item": track(2), "next_item": track(3), "repeat_mode": "all", "sources": [{"uri": "library://playlist/9"}]})),
                    queue("b", json!({})),
                    queue("c", json!({"items": 1, "state": "playing", "current_index": 0, "elapsed_time": 5000.0,
                        "current_item": {"queue_item_id": "r", "name": "FIP", "media_item": {"media_type": "radio", "name": "FIP", "uri": "library://radio/1"}}})),
                    queue("d", json!({})),
                    queue("f", json!({"items": 4})),
                ]),
                "player_queues/items" if args["queue_id"] == "a" => json!([track(1), track(2), track(3)]),
                "player_queues/items" => json!([{"queue_item_id": "r", "name": "FIP"}]),
                "music/playlists/library_items" => json!([{"media_type": "playlist", "provider": "library", "item_id": "9", "name": "Evening", "uri": "library://playlist/9", "owner": "me",
                    "metadata": {"images": [{"type": "thumb", "path": "https://img.example.com/9.jpg", "provider": "web", "remotely_accessible": true}]}}]),
                "music/radios/library_items" => json!([{"media_type": "radio", "provider": "library", "item_id": "1", "name": "FIP", "uri": "library://radio/1"}]),
                "music/albums/library_items" => json!((0..args["limit"].as_i64().unwrap())
                    .map(|n| json!({"media_type": "album", "provider": "library", "item_id": n.to_string(), "name": format!("Album {n}"), "uri": format!("library://album/{n}"), "artists": [{"name": "Artist"}]}))
                    .collect::<Vec<_>>()),
                "music/playlists/playlist_tracks" => json!([{"media_type": "track", "provider": "files", "item_id": "a/b", "name": "Song", "uri": "files://track/a/b", "duration": 120, "artists": [{"name": "Artist"}]}]),
                "music/search" => json!({"artists": [{"media_type": "artist", "provider": "library", "item_id": "3", "name": "Artist", "uri": "library://artist/3"}], "albums": [], "tracks": [],
                    "playlists": [], "radio": [{"media_type": "radio", "provider": "tunein", "item_id": "s1", "name": "Artist FM", "uri": "tunein://radio/s1"}], "podcasts": [{"name": "Not shown"}]}),
                _ => Value::Null,
            },
        )
    });
    calls
}

fn open() -> MusicAssistant {
    testing::open(json!({"host": "192.168.1.20"}), Some(json!({"token": "secret"})))
}

fn params(v: Value) -> State {
    v.as_object().unwrap().clone()
}

/// The commands sent, the readings left out.
fn commands(calls: &Calls) -> Vec<(String, Value)> {
    calls.borrow_mut().drain(..).filter(|(c, _)| !c.ends_with("/all") && !c.ends_with("/items") && !c.starts_with("music/")).collect()
}

#[test]
fn addresses() {
    for (typed, base) in [
        ("192.168.1.20", Some("http://192.168.1.20:8095")),
        (" mass.local:8096 ", Some("http://mass.local:8096")),
        ("http://192.168.1.20:8095/#/home", Some("http://192.168.1.20:8095")),
        ("https://music.example.org", Some("https://music.example.org")),
        ("[fe80::1]", Some("http://[fe80::1]:8095")),
        ("ftp://x", None),
        ("a b", None),
        ("", None),
    ] {
        assert_eq!(base_of(typed).as_deref(), base, "{typed}");
    }
}

#[test]
fn what_each_speaker_plays() {
    serve();
    let me = open();
    let s = testing::check(&me, MANIFEST);
    let refs: Vec<String> = me.describe().unwrap().devices.into_iter().map(|d| d.reference).collect();
    assert_eq!(refs, ["library", "a", "b", "c", "d", "e", "f"], "a player behind another, or hidden, is not shown");
    assert!(!s.contains_key("e"), "out of reach");

    let a = &s["a"];
    assert_eq!((&a["playing"], &a["volume"], &a["title"], &a["artist"], &a["album"]), (&json!(true), &json!(35), &json!("Song 2"), &json!("Artist"), &json!("Album")));
    assert_eq!(a["art"], json!("http://192.168.1.20:8095/imageproxy/77?size=512"), "by the address Breezone uses, not that of the container");
    assert_eq!((&a["track_position"], &a["track_duration"]), (&json!(40), &json!(200)));
    assert_eq!((&a["track"], a["queue"].as_array().unwrap().len(), &a["repeat"]), (&json!(2), 3, &json!("all")));
    assert_eq!((&a["favorite"], &a["group"], &a["grouped"]), (&json!("Evening"), &json!("Bedroom"), &json!(true)));
    assert_eq!(a["speakers"], json!(["Office"]), "neither its group, nor those it cannot play with");
    assert_eq!(a["favorite_arts"][0], json!("https://img.example.com/9.jpg"));

    let b = &s["b"];
    assert_eq!((&b["group"], b["queue"].as_array().unwrap().len(), &b["volume"]), (&json!("Kitchen"), 3, &json!(20)), "the queue of the one it follows");
    let c = &s["c"];
    assert_eq!((&c["title"], &c["station"], &c["source"]), (&json!("News at noon"), &json!("FIP"), &json!("radio")));
    assert!(!c.contains_key("track_duration"), "a radio has no end");
    assert_eq!(s["d"]["volume"], json!(50), "a group has the volume of the group");
    assert!(!s["f"].contains_key("queue"), "its HDMI input plays, not its queue");
    assert_eq!(s["library"]["speakers"], json!(["Kitchen", "Bedroom", "Office", "Everywhere", "Television"]));
}

#[test]
fn covers_of_an_older_server() {
    serve();
    let me = open();
    assert_eq!(
        me.server.cover(&track(1)["media_item"]).as_deref(),
        Some("http://192.168.1.20:8095/imageproxy?path=%252Fmusic%252Fa%2520b.jpg&provider=files&size=512"),
        "the one of its album, encoded twice"
    );
}

#[test]
fn the_queue_is_read_when_it_changes() {
    let calls = serve();
    let me = open();
    let count = |calls: &Calls| calls.borrow().iter().filter(|(c, a)| c == "player_queues/items" && a["queue_id"] == "a").count();
    me.read().unwrap();
    me.read().unwrap();
    assert_eq!(count(&calls), 1);
    me.on_message(1, json!({"event": "queue_items_updated", "object_id": "a"}).to_string().as_bytes()).unwrap();
    me.read().unwrap();
    assert_eq!(count(&calls), 2);
}

#[test]
fn favorites_outlive_a_library_that_does_not_answer() {
    let calls = serve();
    let m = open();
    let favorites = || m.read().unwrap().into_iter().find(|(r, _)| r == "a").unwrap().1.get("favorites").cloned();
    let asked = || calls.borrow_mut().drain(..).filter(|(c, _)| c.ends_with("/library_items")).count();
    let before = favorites();
    assert!(before.is_some());
    LIBRARY_DOWN.set(true);
    testing::set_now(1_000 + FAVORITES_S);
    asked();
    assert_eq!(favorites(), before);
    assert_eq!(asked(), 3);
    // Asked again soon, not at each reading.
    assert_eq!(favorites(), before);
    assert_eq!(asked(), 0);
    // A favourite that is not known does not lose the others.
    assert!(m.act("a", "media.player", "play_favorite", &params(json!({"favorite": "Nope"}))).is_err());
    assert_eq!(favorites(), before);
    asked();
    LIBRARY_DOWN.set(false);
    testing::set_now(1_000 + FAVORITES_S + FAVORITES_RETRY_S);
    assert_eq!(favorites(), before);
    assert_eq!(asked(), 3);
}

#[test]
fn commands_of_a_speaker() {
    let calls = serve();
    let me = open();
    let run = |reference: &str, action: &str, p: Value| {
        me.act(reference, "media.player", action, &params(p)).unwrap();
        commands(&calls)
    };
    let one = |c: &str, a: Value| vec![(c.to_string(), a)];
    assert_eq!(run("a", "set", json!({"playing": false})), one("players/cmd/pause", json!({"player_id": "a"})));
    assert_eq!(run("a", "set", json!({"volume": 42})), one("players/cmd/volume_set", json!({"player_id": "a", "volume_level": 42})));
    assert_eq!(run("d", "set", json!({"volume": 42})), one("players/cmd/group_volume", json!({"player_id": "d", "volume_level": 42})));
    assert_eq!(run("c", "join", json!({"speaker": "Bedroom"})), one("players/cmd/group", json!({"player_id": "c", "target_player": "a"})), "the one that leads it");
    assert_eq!(run("b", "leave", json!({})), one("players/cmd/ungroup", json!({"player_id": "b"})));
    assert_eq!(run("b", "play_track", json!({"track": 3})), one("player_queues/play_index", json!({"queue_id": "a", "index": 2})), "in the queue it follows");
    assert_eq!(run("a", "remove_track", json!({"track": 1})), one("player_queues/delete_item", json!({"queue_id": "a", "item_id_or_index": "i1"})));
    assert_eq!(run("a", "move_track", json!({"track": 3, "to": 1})), one("player_queues/move_item", json!({"queue_id": "a", "queue_item_id": "i3", "pos_shift": -2})));
    assert_eq!(run("a", "move_track", json!({"track": 3, "to": 3})), vec![]);
    assert_eq!(run("a", "play_favorite", json!({"favorite": "FIP"})), one("player_queues/play_media", json!({"queue_id": "a", "media": "library://radio/1", "option": "replace"})));
    assert_eq!(run("a", "queue_url", json!({"url": "http://h/x.mp3"}))[0].1["option"], json!("add"));
    assert_eq!(run("d", "queue_url", json!({"url": "http://h/x.mp3"}))[0].1["option"], json!("play"));
    assert_eq!(run("f", "play_url", json!({"url": "http://h/x.mp3"}))[0].1["queue_id"], json!("f"));
    assert_eq!(run("a", "play_mode", json!({"shuffle": true, "repeat": "one"})).len(), 2);

    let refused = |reference: &str, action: &str, p: Value| me.act(reference, "media.player", action, &params(p)).is_err();
    assert!(refused("a", "play_favorite", json!({"favorite": "Nope"})));
    assert!(refused("a", "remove_track", json!({"track": 12})));
    assert!(refused("gone", "play_track", json!({"track": 1})));
    assert!(refused("a", "separate", json!({"member": "x"})));
}

#[test]
fn the_library() {
    let calls = serve();
    let me = open();
    let page = |path: &str, query: &str| MusicAssistant::browse(json!({"host": "192.168.1.20"}), Some(json!({"token": "secret"})), path, query).unwrap();
    assert_eq!(page("", "")["items"].as_array().unwrap().len(), 5);
    let albums = page("albums:0", "");
    assert_eq!((&albums["more"], &albums["items"][1]["path"], &albums["items"][1]["subtitle"]), (&json!("albums:60"), &json!("album/library/1"), &json!("Artist")));
    let playlists = page("playlists:0", "");
    assert!(playlists.get("more").is_none());
    let tracks = page(playlists["items"][0]["path"].as_str().unwrap(), "");
    assert_eq!((&tracks["items"][0]["kind"], &tracks["items"][0]["uri"], &tracks["items"][0]["duration"]), (&json!("track"), &json!("files://track/a/b"), &json!(120)));
    let found = page("", "artist");
    assert_eq!(found["items"].as_array().unwrap().iter().map(|i| i["kind"].as_str().unwrap()).collect::<Vec<_>>(), ["artist", "track"], "a radio plays as a title");
    assert!(MusicAssistant::browse(json!({"host": "192.168.1.20"}), Some(json!({"token": "secret"})), "nope", "").is_err());

    commands(&calls);
    me.act("library", "media.catalog", "play", &params(json!({"uri": "library://album/1", "speaker": "Bedroom"}))).unwrap();
    assert_eq!(commands(&calls), [("player_queues/play_media".to_string(), json!({"queue_id": "a", "media": "library://album/1", "option": "replace"}))]);
    assert!(me.act("library", "media.catalog", "play", &params(json!({"uri": "library://album/1", "speaker": "Attic"}))).is_err());
}

#[test]
fn what_changes_is_read_at_once() {
    serve();
    let me = open();
    me.read().unwrap();
    assert_eq!(testing::subscribed(), ["ws://192.168.1.20:8095/ws"]);
    assert!(String::from_utf8_lossy(&testing::sent()[0].1).contains("\"token\":\"secret\""));
    let before = testing::changed_count();
    let tell = |v: Value| me.on_message(1, v.to_string().as_bytes()).unwrap();
    tell(json!({"event": "player_updated", "object_id": "a", "data": {"volume_level": 10, "elapsed_time": 1}}));
    tell(json!({"event": "player_updated", "object_id": "a", "data": {"volume_level": 10, "elapsed_time": 2}}));
    tell(json!({"event": "queue_time_updated", "object_id": "a", "data": 3}));
    assert_eq!(testing::changed_count(), before + 1, "a position that goes forward is not a change");
    tell(json!({"event": "player_updated", "object_id": "a", "data": {"volume_level": 11}}));
    assert_eq!(testing::changed_count(), before + 2);

    // Restarted: the lost connection is opened again.
    testing::fail_sends(true);
    me.read().unwrap();
    testing::fail_sends(false);
    me.read().unwrap();
    assert_eq!(testing::subscribed().len(), 3);
}

#[test]
fn found_on_the_network_and_refusals() {
    serve();
    let f = MusicAssistant::identify("192.168.1.20", Some(&json!({"port": 8095}))).unwrap();
    assert_eq!((f.device_id.as_deref(), f.host, f.note), (Some("music-assistant-abc"), None, None));
    assert_eq!(open().describe().unwrap().identity.as_deref(), Some("music-assistant-abc"));
    let wrong: MusicAssistant = testing::open(json!({"host": "192.168.1.20"}), Some(json!({"token": "old"})));
    assert!(matches!(wrong.read(), Err(Error::Invalid(m)) if m.contains("refuses the token")));
    testing::reset();
    testing::answer_json("GET", INFO, &json!({"name": "something else"}));
    assert!(MusicAssistant::identify("192.168.1.20", None).is_none());
}

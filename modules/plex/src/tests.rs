use super::*;
use breezone_module_sdk::testing;

const MANIFEST: &str = include_str!("../manifest.json");
const SRV: &str = "http://192.168.1.5:32400";

/// An account whose server is on the local network, with one music library.
fn home() {
    testing::reset();
    // First: the paths below it are answered by their own.
    testing::answer_json("GET", &format!("{SRV}/"), &json!({"MediaContainer": {"machineIdentifier": "m", "friendlyName": "NAS", "version": "1.41.3"}}));
    testing::answer_json("GET", "https://plex.tv/api/v2/user", &json!({"uuid": "u-1", "username": "marie", "title": "Marie"}));
    testing::answer_json(
        "GET",
        "https://plex.tv/api/v2/resources?includeHttps=1",
        &json!([
            {"name": "Lecteur", "provides": "player", "connections": []},
            {"name": "NAS", "provides": "server", "accessToken": "srv-token", "connections": [
                {"protocol": "https", "address": "203.0.113.7", "port": 32400, "uri": "https://203-0-113-7.abc.plex.direct:32400", "local": false, "relay": false},
                {"protocol": "https", "address": "192.168.1.5", "port": 32400, "uri": "https://192-168-1-5.abc.plex.direct:32400", "local": true, "relay": false}
            ]}
        ]),
    );
    testing::answer_json("GET", &format!("{SRV}/security/token?type=delegation&scope=all"), &json!({"MediaContainer": {"token": "transient-1"}}));
    testing::answer_json(
        "GET",
        &format!("{SRV}/library/sections"),
        &json!({"MediaContainer": {"Directory": [{"key": "1", "type": "movie", "title": "Films"}, {"key": "3", "type": "artist", "title": "Musique"}]}}),
    );
}

fn secret() -> Option<Value> {
    Some(json!({"token": "account-token"}))
}

#[test]
fn the_library_of_an_account() {
    home();
    let plex: Plex = testing::open(json!({}), secret());
    let d = plex.describe().unwrap();
    assert_eq!((d.devices[0].name.as_str(), d.identity.as_deref()), ("Plex · Marie", Some("plex-u-1")));
    let state = testing::check(&plex, MANIFEST);
    assert_eq!(state["library"]["account"], "Marie");
    assert_eq!(d.firmware.as_deref(), Some("1.41.3"));
    assert!(Plex::open(json!({}), None).is_err(), "a token is required");
}

#[test]
fn a_server_given_answers_for_itself() {
    testing::reset();
    testing::answer("GET", "https://plex.tv/api/v2/user", 401, "{}");
    testing::answer_json("GET", "http://nas.local:32400/", &json!({"MediaContainer": {"machineIdentifier": "m-2", "friendlyName": "Musique du NAS"}}));
    let plex: Plex = testing::open(json!({"server": "nas.local"}), secret());
    let d = plex.describe().unwrap();
    assert_eq!((d.devices[0].name.as_str(), d.identity.as_deref()), ("Plex · Musique du NAS", Some("plex-server-m-2")));
}

#[test]
fn the_server_is_found_on_the_local_network() {
    let r = json!([{"provides": "client,server", "accessToken": "t", "connections": [
        {"address": "10.0.0.1", "port": 1, "uri": "https://relay", "local": true, "relay": true},
        {"address": "8.8.8.8", "port": 32400, "uri": "https://far.plex.direct:32400/", "local": false},
    ]}]);
    assert_eq!(pick_server(&r), Some(Server { base: "https://far.plex.direct:32400".into(), token: "t".into() }), "never the relay");
    assert_eq!(pick_server(&json!([])), None);
    assert_eq!(base_of("192.168.1.5"), "http://192.168.1.5:32400");
    assert_eq!(base_of("nas.local:32401/"), "http://nas.local:32401");
    assert_eq!(base_of("https://plex.example.org"), "https://plex.example.org:32400");
}

#[test]
fn its_pages_and_the_addresses_of_its_tracks() {
    home();
    let first = Plex::browse(json!({}), secret(), "", "").unwrap();
    let paths: Vec<&str> = first["items"].as_array().unwrap().iter().map(|i| i["path"].as_str().unwrap()).collect();
    assert_eq!(paths, ["playlists:0", "albums:3:0", "artists:3:0"], "one music library: its albums and artists at once");
    testing::answer_json(
        "GET",
        &format!("{SRV}/library/sections/3/all?type=9&sort=titleSort&X-Plex-Container-Start=0&X-Plex-Container-Size=100"),
        &json!({"MediaContainer": {"totalSize": 150, "Metadata": [
            {"type": "album", "ratingKey": "42", "title": "Nuits claires", "parentTitle": "Lumen", "year": 2024, "leafCount": 11, "thumb": "/library/metadata/42/thumb/1"}
        ]}}),
    );
    let albums = Plex::browse(json!({}), secret(), "albums:3:0", "").unwrap();
    let a = &albums["items"][0];
    assert_eq!((a["kind"].as_str(), a["subtitle"].as_str(), a["path"].as_str(), a["count"].as_i64()), (Some("album"), Some("Lumen · 2024"), Some("album:42"), Some(11)));
    let art = a["art"].as_str().unwrap();
    assert!(art.starts_with(&format!("{SRV}/photo/:/transcode")) && art.contains("url=%2Flibrary%2Fmetadata%2F42%2Fthumb%2F1"), "{art}");
    assert!(art.ends_with("X-Plex-Token=transient-1") && !art.contains("account-token") && !art.contains("srv-token"), "{art}");
    assert_eq!(albums["more"], "albums:3:100", "150 albums: a next page");
    testing::answer_json(
        "GET",
        &format!("{SRV}/library/metadata/42/children"),
        &json!({"MediaContainer": {"title2": "Nuits claires", "Metadata": [
            {"type": "track", "ratingKey": 7, "title": "Lueurs du soir", "grandparentTitle": "Lumen", "parentTitle": "Nuits claires", "duration": 212000,
             "Media": [{"Part": [{"key": "/library/parts/9/1700000000/file.flac"}]}]},
            {"type": "track", "ratingKey": 8, "title": "Sans fichier"}
        ]}}),
    );
    let tracks = Plex::browse(json!({}), secret(), "album:42", "").unwrap();
    assert_eq!(tracks["title"], "Nuits claires");
    assert_eq!(tracks["items"].as_array().unwrap().len(), 1, "a track without a file is left out");
    let t = &tracks["items"][0];
    assert_eq!(t["url"], format!("{SRV}/library/parts/9/1700000000/file.flac?X-Plex-Token=transient-1"));
    assert_eq!((t["duration"].as_i64(), t["subtitle"].as_str()), (Some(212), Some("Lumen · Nuits claires")));
    // The transient token is kept: not asked again.
    let asked = testing::requests().iter().filter(|r| r.contains("/security/token")).count();
    assert_eq!(asked, 1, "{:?}", testing::requests());
    assert!(Plex::browse(json!({}), secret(), "nowhere:1", "").is_err());
}

#[test]
fn a_search_and_a_server_given() {
    home();
    let base = "http://nas.local:32400";
    testing::answer_json("GET", &format!("{base}/security/token?type=delegation&scope=all"), &json!({"MediaContainer": {"token": "transient-2"}}));
    testing::answer_json(
        "GET",
        &format!("{base}/hubs/search?query=lueurs%20du%20soir&limit=20"),
        &json!({"MediaContainer": {"Hub": [
            {"type": "movie", "Metadata": [{"type": "movie", "ratingKey": "1", "title": "Film"}]},
            {"type": "track", "Metadata": [{"type": "track", "ratingKey": "7", "title": "Lueurs du soir", "Media": [{"Part": [{"key": "/library/parts/9/f.mp3"}]}]}]},
            {"type": "artist", "Metadata": [{"type": "artist", "ratingKey": "5", "title": "Lumen"}]}
        ]}}),
    );
    let found = Plex::browse(json!({"server": "nas.local"}), secret(), "", "lueurs du soir").unwrap();
    let kinds: Vec<&str> = found["items"].as_array().unwrap().iter().map(|i| i["kind"].as_str().unwrap()).collect();
    assert_eq!(kinds, ["artist", "track"], "the artists first, no film");
    assert_eq!(found["items"][1]["url"], format!("{base}/library/parts/9/f.mp3?X-Plex-Token=transient-2"));
    assert!(!testing::requests().iter().any(|r| r.contains("resources")), "the server given is not looked for");
}

#[test]
fn a_token_refused_says_so() {
    testing::reset();
    testing::answer("GET", "https://plex.tv/api/v2/user", 401, "{}");
    let plex: Plex = testing::open(json!({}), secret());
    assert!(matches!(plex.describe(), Err(Error::Invalid(m)) if m.contains("token")));
}

#[test]
fn the_account_is_linked_with_a_code_typed_at_plex_tv() {
    testing::reset();
    testing::account("plex", &json!({}));
    testing::answer_json("POST", "https://plex.tv/api/v2/pins", &json!({"id": 42, "code": "AB12", "authToken": null}));
    Account::check().unwrap();
    let a = host::account("plex").unwrap();
    assert_eq!((a["pending"].clone(), a["pin_id"].clone()), (json!(true), json!(42)));
    assert_eq!(a["shown"]["link"], json!({"url": LINK, "code": "AB12"}));
    let client = a["client_id"].as_str().unwrap().to_string();

    // Not typed yet: still waiting, with the same code.
    testing::account("plex", &json!({"client_id": client, "pin_id": 42}));
    testing::answer_json("GET", "https://plex.tv/api/v2/pins/42", &json!({"id": 42, "code": "AB12", "authToken": null}));
    Account::check().unwrap();
    assert_eq!(host::account("plex").unwrap()["pending"], json!(true));

    // Typed: the token is kept, the code no longer shown.
    testing::account("plex", &json!({"client_id": client, "pin_id": 42}));
    testing::answer_json("GET", "https://plex.tv/api/v2/pins/42", &json!({"id": 42, "authToken": "account-token"}));
    testing::answer_json("GET", "https://plex.tv/api/v2/user", &json!({"uuid": "u-1", "username": "marie", "title": "Marie"}));
    Account::check().unwrap();
    let a = host::account("plex").unwrap();
    assert_eq!((a["token"].clone(), a.get("pin_id"), a.get("pending")), (json!("account-token"), None, None));
    assert_eq!((a["shown"]["link"].clone(), a["shown"]["name"].clone()), (Value::Null, json!("Marie")));
    assert_eq!(a["client_id"], json!(client), "plex.tv knows Breezone by one identifier");
}

#[test]
fn a_code_not_typed_in_time_is_asked_again() {
    testing::reset();
    testing::account("plex", &json!({"client_id": "breezone-1", "pin_id": 7}));
    testing::answer("GET", "https://plex.tv/api/v2/pins/7", 404, "{}");
    testing::answer_json("POST", "https://plex.tv/api/v2/pins", &json!({"id": 8, "code": "CD34"}));
    Account::check().unwrap();
    let a = host::account("plex").unwrap();
    assert_eq!((a["pin_id"].clone(), a["shown"]["link"]["code"].clone(), a["client_id"].clone()), (json!(8), json!("CD34"), json!("breezone-1")));
}

#[test]
fn the_source_reads_with_the_linked_account() {
    home();
    testing::account("plex", &json!({"token": "account-token", "client_id": "breezone-1"}));
    let plex: Plex = testing::open(json!({}), None);
    assert_eq!(plex.describe().unwrap().identity.as_deref(), Some("plex-u-1"));
    testing::account("plex", &json!({"client_id": "breezone-1", "pin_id": 7}));
    assert!(Plex::open(json!({}), None).is_err(), "not linked yet");
}

use super::*;
use breezone_module_sdk::testing;

const MANIFEST: &str = include_str!("../manifest.json");

fn p(v: Value) -> State {
    v.as_object().unwrap().clone()
}

/// A profile with a playlist, the charts, an album, and a Sonos speaker beside a browser.
fn cloud() {
    testing::reset();
    testing::answer_json("GET", "/user/42", &json!({"id": 42, "name": "Camille"}));
    testing::answer_json(
        "GET",
        "/user/42/playlists",
        &json!({"data": [
            {"type": "playlist", "id": 908, "title": "Dimanche", "nb_tracks": 12, "picture_xl": "https://cdn-images.dzcdn.net/pl.jpg", "creator": {"name": "Camille"}},
            {"type": "playlist", "id": 909, "title": ""}
        ], "next": "https://api.deezer.com/user/42/playlists?index=50"}),
    );
    testing::answer_json(
        "GET",
        "/chart/0",
        &json!({"tracks": {"data": [{"type": "track", "id": 3135556, "title": "Harder", "duration": 224, "artist": {"name": "Daft"}, "album": {"cover_xl": "https://cdn/t.jpg"}}]},
                "albums": {"data": [{"type": "album", "id": 302127, "title": "Discovery", "artist": {"name": "Daft"}, "cover_xl": "https://cdn/a.jpg"}]},
                "playlists": {"data": []}}),
    );
    testing::answer_json(
        "GET",
        "/album/302127",
        &json!({"title": "Discovery", "cover_xl": "https://cdn/a.jpg", "tracks": {"data": [{"type": "track", "id": 1, "title": "One More Time", "duration": 320, "artist": {"name": "Daft"}}]}}),
    );
    testing::answer_json("GET", "/search/album", &json!({"data": [{"type": "album", "id": 7, "title": "Homework", "artist": {"name": "Daft"}}]}));
    testing::answer_json("GET", "/search/playlist", &json!({"data": []}));
    testing::answer_json("GET", "/search/track", &json!({"error": {"type": "DataException", "message": "no data", "code": 800}}));
    testing::devices(vec![
        json!({"id": 10, "type": "speaker", "name": "Salon", "available": true, "state": {"model": "Sonos One"}}),
        json!({"id": 11, "type": "speaker", "name": "Navigateur · Mac", "available": true, "state": {"model": "Navigateur"}}),
    ]);
}

#[test]
fn a_profile_by_its_link_or_number() {
    assert_eq!(user_of("https://www.deezer.com/fr/profile/42").as_deref(), Some("42"));
    assert_eq!(user_of(" 42 ").as_deref(), Some("42"));
    assert_eq!(user_of("https://www.deezer.com/fr/profile/42?utm=x").as_deref(), Some("42"));
    assert!(user_of("camille").is_none());
    assert!(Deezer::open(json!({"user": "camille"}), None).is_err());
}

#[test]
fn the_catalogue_reads_and_plays_on_sonos() {
    cloud();
    let deezer: Deezer = testing::open(json!({"user": "https://www.deezer.com/fr/profile/42"}), None);
    let state = testing::check(&deezer, MANIFEST);
    assert_eq!(state["library"]["speakers"], json!(["Salon"]), "Sonos only");

    let root = page(Some("42"), "", "").unwrap();
    assert_eq!(root["items"].as_array().unwrap().len(), 4);
    assert_eq!(page(None, "", "").unwrap()["items"].as_array().unwrap().len(), 1, "the charts without a profile");

    let lists = page(Some("42"), "playlists:0", "").unwrap();
    assert_eq!(lists["items"].as_array().unwrap().len(), 1, "a playlist without a title is left out");
    assert_eq!(lists["items"][0]["uri"], "deezer:playlist:908");
    assert_eq!(lists["items"][0]["path"], "playlist:908:0");
    assert_eq!(lists["more"], "playlists:50");
    assert!(page(None, "playlists:0", "").is_err());

    let chart = page(None, "chart", "").unwrap();
    assert_eq!(chart["items"][0]["uri"], "deezer:album:302127");
    assert_eq!(chart["items"][1]["art"], "https://cdn/t.jpg");

    let album = page(None, "album:302127", "").unwrap();
    assert_eq!(album["items"][0]["art"], "https://cdn/a.jpg", "the cover of the album");

    assert!(page(None, "", "daft").is_err(), "Deezer said it found nothing");

    deezer.act("library", "media.catalog", "play", &p(json!({"uri": "deezer:album:302127", "speaker": "Salon"}))).unwrap();
    assert_eq!(testing::acted().last().map(|a| (a.0, a.2.clone(), a.3.clone())), Some((10, "play_service".into(), json!({"uri": "deezer:album:302127"}))));
    assert!(deezer.act("library", "media.catalog", "play", &p(json!({"uri": "deezer:album:1", "speaker": "Navigateur · Mac"}))).is_err());
    assert!(deezer.act("library", "media.catalog", "play", &p(json!({"uri": "spotify:album:1", "speaker": "Salon"}))).is_err());
}

#[test]
fn the_account_checks_its_profile_and_shows_its_name() {
    cloud();
    testing::account("deezer", &json!({"user": "https://www.deezer.com/fr/profile/42"}));
    Account::check().unwrap();
    let a = host::account("deezer").unwrap();
    assert_eq!(a["user"], json!("42"), "kept as its number");
    assert_eq!(a["shown"]["name"], json!("Camille"));

    let deezer: Deezer = testing::open(json!({}), None);
    assert_eq!(deezer.user.as_deref(), Some("42"), "the source added with the account reads its profile");
}

#[test]
fn an_account_without_a_profile_reads_the_charts() {
    cloud();
    testing::account("deezer", &json!({}));
    Account::check().unwrap();
    testing::account("deezer", &json!({"user": "camille"}));
    assert!(Account::check().is_err(), "neither a link nor a number");
}

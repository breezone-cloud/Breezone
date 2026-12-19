use super::*;
use breezone_module_sdk::host::Answer;
use breezone_module_sdk::testing;
use std::cell::RefCell;
use std::rc::Rc;

const MANIFEST: &str = include_str!("../manifest.json");

/// An account with two playlists, a saved album and two Connect devices.
fn cloud() {
    testing::reset();
    testing::access_token("tok");
    testing::answer_json("GET", "/v1/me", &json!({"id": "camille", "display_name": "Camille", "product": "premium"}));
    testing::answer_json(
        "GET",
        "/me/player/devices",
        &json!({"devices": [
            {"id": "dev-salon", "name": "Salon", "is_active": false, "type": "Speaker"},
            {"id": "dev-tv", "name": "Télé du séjour", "is_active": true, "type": "TV"}
        ]}),
    );
    testing::answer_json(
        "GET",
        "/me/playlists",
        &json!({"items": [
            {"type": "playlist", "id": "pl1", "uri": "spotify:playlist:pl1", "name": "Dimanche", "owner": {"display_name": "Camille"},
             "items": {"total": 12}, "images": [{"url": "https://i.scdn.co/image/pl1"}]},
            {"type": "playlist", "id": "pl2", "uri": "spotify:playlist:pl2", "name": "", "images": []}
        ], "next": "https://api.spotify.com/v1/me/playlists?offset=50"}),
    );
    testing::answer_json(
        "GET",
        "/me/albums",
        &json!({"items": [{"album": {"type": "album", "id": "al1", "uri": "spotify:album:al1", "name": "Marées", "release_date": "2023-05-02",
            "artists": [{"name": "Les Vagues"}], "total_tracks": 9, "images": [{"url": "https://i.scdn.co/image/al1"}]}}], "next": null}),
    );
    testing::answer_json(
        "GET",
        "/albums/al1",
        &json!({"name": "Marées", "images": [{"url": "https://i.scdn.co/image/al1"}], "tracks": {"items": [
            {"type": "track", "id": "t1", "uri": "spotify:track:t1", "name": "Écume", "duration_ms": 201000, "artists": [{"name": "Les Vagues"}]}
        ], "next": null}}),
    );
    testing::answer_json(
        "GET",
        "/playlists/pl1/items",
        &json!({"items": [
            {"item": {"type": "track", "id": "t2", "uri": "spotify:track:t2", "name": "Brise", "duration_ms": 180500, "artists": [{"name": "Aube"}],
                      "album": {"images": [{"url": "https://i.scdn.co/image/t2"}]}}},
            {"track": {"type": "track", "id": "t3", "uri": "spotify:track:t3", "name": "Grain", "artists": []}}
        ], "next": null}),
    );
}

#[test]
fn the_library_is_one_catalog_named_after_the_account() {
    cloud();
    let states = testing::check(&Spotify, MANIFEST);
    let d = Spotify.describe().unwrap();
    assert_eq!(d.identity.as_deref(), Some("spotify-camille"));
    assert_eq!(d.devices[0].name, "Spotify · Camille");
    let s = &states["library"];
    assert_eq!(s["account"], json!("Camille"));
    assert_eq!(s["plays_on"], json!("speaker"));
    assert_eq!(s["speakers"], json!(["Salon", "Télé du séjour"]));
}

#[test]
fn the_playlists_come_by_pages_with_their_covers() {
    cloud();
    let p = page("playlists:0", "").unwrap();
    let items = p["items"].as_array().unwrap();
    // A playlist without a name is left out.
    assert_eq!(items.len(), 1);
    assert_eq!(items[0]["title"], json!("Dimanche"));
    assert_eq!(items[0]["path"], json!("playlist:pl1:0"));
    assert_eq!(items[0]["uri"], json!("spotify:playlist:pl1"));
    assert_eq!(items[0]["count"], json!(12));
    assert_eq!(items[0]["art"], json!("https://i.scdn.co/image/pl1"));
    assert_eq!(p["more"], json!("playlists:50"));
    let tracks = page("playlist:pl1:0", "").unwrap();
    let t = tracks["items"].as_array().unwrap();
    assert_eq!(t.len(), 2, "the tracks under `item` and under `track`");
    assert_eq!(t[0]["duration"], json!(180));
    assert_eq!(t[0]["art"], json!("https://i.scdn.co/image/t2"));
    assert!(t[0].get("url").is_none(), "Spotify streams only to its own players");
    assert!(tracks.get("more").is_none());
}

#[test]
fn the_tracks_of_an_album_take_its_cover() {
    cloud();
    let albums = page("albums:0", "").unwrap();
    assert_eq!(albums["items"][0]["subtitle"], json!("Les Vagues · 2023"));
    assert_eq!(albums["items"][0]["path"], json!("album:al1"));
    let tracks = page("album:al1", "").unwrap();
    assert_eq!(tracks["items"][0]["title"], json!("Écume"));
    assert_eq!(tracks["items"][0]["art"], json!("https://i.scdn.co/image/al1"));
}

#[test]
fn a_search_asks_albums_playlists_and_tracks() {
    cloud();
    testing::answer_json(
        "GET",
        "/search?q=",
        &json!({"albums": {"items": [{"type": "album", "id": "al1", "uri": "spotify:album:al1", "name": "Marées", "artists": []}]},
                "tracks": {"items": [{"type": "track", "id": "t9", "uri": "spotify:track:t9", "name": "Marée haute", "artists": []}]}}),
    );
    let p = page("", "marée haute").unwrap();
    let titles: Vec<&str> = p["items"].as_array().unwrap().iter().filter_map(|i| i["title"].as_str()).collect();
    assert_eq!(titles, ["Marées", "Marée haute"]);
    assert!(testing::requests().iter().any(|r| r.contains("q=mar%C3%A9e%20haute&type=album,playlist,track&limit=10")));
}

/// The bodies of the plays asked of Spotify.
fn plays() -> Rc<RefCell<Vec<Value>>> {
    let seen = Rc::new(RefCell::new(Vec::new()));
    let s = Rc::clone(&seen);
    testing::respond("PUT", "/me/player/play", move |_, body| {
        s.borrow_mut().push(std::str::from_utf8(body).ok().and_then(|t| t.parse::<Value>().ok()).unwrap_or(Value::Null));
        Answer { status: 204, headers: vec![], body: vec![] }
    });
    seen
}

#[test]
fn an_album_plays_on_the_connect_device_of_the_speaker() {
    cloud();
    let seen = plays();
    let mut p = State::new();
    p.insert("uri".into(), json!("spotify:album:al1"));
    p.insert("speaker".into(), json!("salon"));
    Spotify.act("library", "media.catalog", "play", &p).unwrap();
    assert_eq!(seen.borrow()[0], json!({"context_uri": "spotify:album:al1"}));
    assert!(testing::requests().iter().any(|r| r.contains("/me/player/play?device_id=dev-salon")));
    // A track plays alone; a speaker named otherwise is found by a part of its name.
    p.insert("uri".into(), json!("spotify:track:t1"));
    p.insert("speaker".into(), json!("Télé"));
    Spotify.act("library", "media.catalog", "play", &p).unwrap();
    assert_eq!(seen.borrow()[1], json!({"uris": ["spotify:track:t1"]}));
    assert!(testing::requests().iter().any(|r| r.contains("device_id=dev-tv")));
}

#[test]
fn a_speaker_spotify_does_not_see_is_told() {
    cloud();
    let mut p = State::new();
    p.insert("uri".into(), json!("spotify:album:al1"));
    p.insert("speaker".into(), json!("Cuisine"));
    let e = Spotify.act("library", "media.catalog", "play", &p).unwrap_err();
    assert!(matches!(e, Error::Invalid(ref m) if m.contains("Cuisine")), "{e:?}");
    p.insert("uri".into(), json!("https://example.org/a.mp3"));
    assert!(Spotify.act("library", "media.catalog", "play", &p).is_err());
}

#[test]
fn the_code_of_the_authorisation_is_traded_for_a_refresh_token() {
    cloud();
    testing::account("spotify", &json!({"client_id": "cid", "client_secret": "sec", "code": format!("{REDIRECT}?code=AQB-xyz&state=1")}));
    testing::answer_json("POST", "accounts.spotify.com/api/token", &json!({"access_token": "acc", "refresh_token": "ref", "expires_in": 3600}));
    Account::check().unwrap();
    let a = host::account("spotify").unwrap();
    assert_eq!(a["refresh_token"], json!("ref"));
    assert!(a.get("code").is_none(), "the code is used once");
    assert_eq!(a["shown"]["devices"], json!(["Camille"]));
}

#[test]
fn without_a_code_the_check_gives_the_address_to_open() {
    cloud();
    testing::account("spotify", &json!({"client_id": "cid", "client_secret": "sec"}));
    let e = Account::check().unwrap_err();
    let Error::Invalid(m) = e else { panic!("{e:?}") };
    assert!(m.contains("https://accounts.spotify.com/authorize?response_type=code&client_id=cid&redirect_uri=http%3A%2F%2F127.0.0.1%3A8888%2Fbreezone"), "{m}");
    assert_eq!(code_of("http://127.0.0.1:8888/breezone?code=abc&state=x").as_deref(), Some("abc"));
    assert_eq!(code_of("  abc ").as_deref(), Some("abc"));
}

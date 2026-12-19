//! Spotify: the music of an account (its playlists, saved albums and liked tracks, a search),
//! played through Spotify Connect on a speaker of the home that Spotify sees (a Sonos, a TV…).
//!
//! Spotify streams to nothing but its own players: the tracks have no address the browser or a
//! speaker could read, a deck asks Spotify to play them (`media.catalog` `play`) on the Connect
//! device named as the speaker leading the deck.
//!
//! The account is an app of the user on developer.spotify.com (its owner must be Premium): its
//! client id and secret, and the code of one authorisation in the browser, traded here for a
//! refresh token; Breezone then renews the access itself (`host::access_token`).
//!
//!   GET /me                                  → {id, display_name, product}
//!   GET /me/playlists?limit&offset           → {items: [playlist], next}
//!   GET /playlists/{id}/items?limit&offset   → {items: [{item | track}], next}
//!   GET /me/albums, /me/tracks               → {items: [{album} | {track}], next}
//!   GET /albums/{id}                         → {name, images, artists, tracks: {items, next}}
//!   GET /search?q&type=album,playlist,track  → {albums: {items}, playlists: {items}, tracks: {items}}
//!   GET /me/player/devices                   → {devices: [{id, name, is_active}]}
//!   PUT /me/player/play?device_id            {context_uri} | {uris}

#[cfg(test)]
mod tests;

use breezone_module_sdk::{device, host, json, module, Described, Driver, Error, Result, Service, State, Value};

pub const API: &str = "https://api.spotify.com/v1";
pub const TOKEN_URL: &str = "https://accounts.spotify.com/api/token";
const SCOPES: &str = "user-read-private playlist-read-private playlist-read-collaborative user-library-read user-read-playback-state user-modify-playback-state";
/// Where the authorisation goes back: Spotify takes only https or the loopback address, the page
/// does not need to exist, its address gives the code.
pub const REDIRECT: &str = "http://127.0.0.1:8888/breezone";
/// A page of a list (the largest Spotify gives).
const PAGE: i64 = 50;
/// Spotify gives at most 10 results of each kind to a search.
const SEARCH: i64 = 10;

pub fn url_encode(text: &str) -> String {
    text.bytes()
        .map(|b| match b {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' => (b as char).to_string(),
            _ => format!("%{b:02X}"),
        })
        .collect()
}

/// The address to open in a browser to authorise the app.
pub fn authorize_url(client_id: &str) -> String {
    format!("https://accounts.spotify.com/authorize?response_type=code&client_id={}&redirect_uri={}&scope={}", url_encode(client_id), url_encode(REDIRECT), url_encode(SCOPES))
}

/// The code of an authorisation: itself, or taken from the address the browser was sent to.
pub fn code_of(text: &str) -> Option<String> {
    let t = text.trim();
    let code = match t.split_once("code=") {
        Some((_, rest)) => rest.split('&').next().unwrap_or_default(),
        None => t,
    };
    (!code.is_empty() && !code.contains(' ')).then(|| code.to_string())
}

fn unreachable(e: impl std::fmt::Display) -> Error {
    Error::Unreachable(format!("Spotify : {e}"))
}

/// A call of the Web API with the account's access: its answer, `Null` for one without body.
pub fn call(method: &str, path: &str, body: Option<&Value>) -> Result<Value> {
    let token = host::access_token()?;
    let auth = format!("Bearer {token}");
    let text = body.map(Value::to_string);
    let headers = [("Authorization", auth.as_str()), ("Accept", "application/json"), ("Content-Type", "application/json")];
    let a = host::request(method, &format!("{API}{path}"), &headers, text.as_deref().map(str::as_bytes), 20_000)?;
    let v: Value = a.json().unwrap_or(Value::Null);
    let said = || v["error"]["message"].as_str().map(str::to_string).unwrap_or_else(|| format!("HTTP {}", a.status));
    match a.status {
        200..=299 => Ok(v),
        401 => Err(Error::Invalid("Spotify refuse l'accès : connectez à nouveau le compte".into())),
        403 => Err(Error::Unsupported(format!("Spotify refuse ({}) : la lecture demande un compte Premium", said()))),
        404 => Err(Error::Invalid(format!("Spotify ne trouve pas ce qui est demandé ({})", said()))),
        429 => Err(unreachable("trop d'appels, réessayez dans un moment")),
        _ => Err(unreachable(said())),
    }
}

/// The largest picture of a list of `images` (Spotify gives the largest first).
fn art(images: &Value) -> Option<String> {
    images.as_array()?.first()?["url"].as_str().map(str::to_string)
}

fn names(artists: &Value) -> String {
    artists.as_array().into_iter().flatten().filter_map(|a| a["name"].as_str()).collect::<Vec<_>>().join(", ")
}

fn folder(title: &str, path: &str) -> Value {
    json!({"title": title, "kind": "folder", "path": path})
}

/// A playlist, an album or a track of the API as an item of the catalogue; `cover` stands for the
/// tracks of an album, which come without pictures.
pub fn item(m: &Value, cover: Option<&str>) -> Option<Value> {
    let title = m["name"].as_str().filter(|t| !t.is_empty())?;
    let id = m["id"].as_str()?;
    let uri = m["uri"].as_str()?;
    let mut v = match m["type"].as_str()? {
        "playlist" => json!({
            "kind": "playlist",
            "path": format!("playlist:{id}:0"),
            "subtitle": m["owner"]["display_name"],
            "count": m["items"]["total"].as_i64().or(m["tracks"]["total"].as_i64()),
            "art": art(&m["images"]),
        }),
        "album" => {
            let year = m["release_date"].as_str().and_then(|d| d.get(..4));
            let subtitle = [Some(names(&m["artists"])).filter(|s| !s.is_empty()), year.map(str::to_string)].into_iter().flatten().collect::<Vec<_>>().join(" · ");
            json!({"kind": "album", "path": format!("album:{id}"), "subtitle": subtitle, "count": m["total_tracks"], "art": art(&m["images"])})
        }
        "track" => json!({
            "kind": "track",
            "subtitle": names(&m["artists"]),
            "artist": names(&m["artists"]),
            "duration": m["duration_ms"].as_i64().map(|ms| ms / 1000),
            "art": art(&m["album"]["images"]).or(cover.map(str::to_string)),
        }),
        _ => return None,
    };
    v["title"] = json!(title);
    v["uri"] = json!(uri);
    // Nulls out: the catalogue keeps only what is given.
    if let Some(o) = v.as_object_mut() {
        o.retain(|_, x| !x.is_null() && x.as_str() != Some(""));
    }
    Some(v)
}

/// The next page of a list, as a path of the catalogue.
fn more(list: &Value, prefix: &str, offset: i64) -> Option<String> {
    list["next"].as_str().map(|_| format!("{prefix}:{}", offset + PAGE))
}

fn offset_of(rest: &str) -> i64 {
    rest.parse().unwrap_or(0).max(0)
}

/// A page of the catalogue: `path` as the items before gave it, or a search.
pub fn page(path: &str, query: &str) -> Result<Value> {
    if !query.is_empty() {
        let v = call("GET", &format!("/search?q={}&type=album,playlist,track&limit={SEARCH}", url_encode(query)), None)?;
        let items: Vec<Value> =
            ["albums", "playlists", "tracks"].iter().flat_map(|k| v[k]["items"].as_array().cloned().unwrap_or_default()).filter_map(|m| item(&m, None)).collect();
        return Ok(json!({"items": items}));
    }
    let (kind, rest) = path.split_once(':').unwrap_or((path, ""));
    let listed = |list: &Value, field: Option<&str>, prefix: &str, offset: i64| {
        let items: Vec<Value> = list["items"]
            .as_array()
            .into_iter()
            .flatten()
            .filter_map(|it| match field {
                // A playlist gives its tracks under `item` (`track` before 2026).
                Some("item") => item(if it["item"].is_object() { &it["item"] } else { &it["track"] }, None),
                Some(f) => item(&it[f], None),
                None => item(it, None),
            })
            .collect();
        let mut page = json!({"items": items});
        if let Some(m) = more(list, prefix, offset) {
            page["more"] = json!(m);
        }
        page
    };
    Ok(match kind {
        "" => json!({"items": [folder("Playlists", "playlists:0"), folder("Albums", "albums:0"), folder("Titres likés", "liked:0")]}),
        "playlists" => {
            let o = offset_of(rest);
            listed(&call("GET", &format!("/me/playlists?limit={PAGE}&offset={o}"), None)?, None, "playlists", o)
        }
        "albums" => {
            let o = offset_of(rest);
            listed(&call("GET", &format!("/me/albums?limit={PAGE}&offset={o}"), None)?, Some("album"), "albums", o)
        }
        "liked" => {
            let o = offset_of(rest);
            listed(&call("GET", &format!("/me/tracks?limit={PAGE}&offset={o}"), None)?, Some("track"), "liked", o)
        }
        "playlist" => {
            let (id, o) = rest.split_once(':').unwrap_or((rest, "0"));
            let o = offset_of(o);
            listed(&call("GET", &format!("/playlists/{}/items?limit={PAGE}&offset={o}", url_encode(id)), None)?, Some("item"), &format!("playlist:{id}"), o)
        }
        "album" => {
            let a = call("GET", &format!("/albums/{}", url_encode(rest)), None)?;
            let cover = art(&a["images"]);
            let items: Vec<Value> = a["tracks"]["items"].as_array().into_iter().flatten().filter_map(|t| item(t, cover.as_deref())).collect();
            let mut page = json!({"items": items});
            if a["tracks"]["next"].is_string() {
                page["more"] = json!(format!("album_tracks:{rest}:{PAGE}"));
            }
            page
        }
        "album_tracks" => {
            let (id, o) = rest.split_once(':').unwrap_or((rest, "0"));
            let o = offset_of(o);
            listed(&call("GET", &format!("/albums/{}/tracks?limit={PAGE}&offset={o}", url_encode(id)), None)?, None, &format!("album_tracks:{id}"), o)
        }
        _ => return Err(Error::Invalid(format!("unknown path {path}"))),
    })
}

/// The Connect devices Spotify sees: (id, name, active).
pub fn devices() -> Result<Vec<(String, String, bool)>> {
    let v = call("GET", "/me/player/devices", None)?;
    Ok(v["devices"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(|d| Some((d["id"].as_str()?.to_string(), d["name"].as_str()?.to_string(), d["is_active"].as_bool().unwrap_or(false))))
        .collect())
}

/// The Connect device of a speaker of the home: the one of its name (in any case), else one whose
/// name holds it or is held in it (« Salon » and « Sonos Salon »); without a speaker, the device
/// playing.
pub fn pick<'a>(devices: &'a [(String, String, bool)], speaker: &str) -> Option<&'a (String, String, bool)> {
    let s = speaker.trim().to_lowercase();
    if s.is_empty() {
        return devices.iter().find(|d| d.2).or(devices.first());
    }
    devices.iter().find(|d| d.1.to_lowercase() == s).or_else(|| {
        devices.iter().find(|d| {
            let n = d.1.to_lowercase();
            n.contains(&s) || s.contains(&n)
        })
    })
}

/// What a `spotify:` address plays: an album or a playlist as such, a track alone.
pub fn play_body(uri: &str) -> Result<Value> {
    let kind = uri.strip_prefix("spotify:").and_then(|r| r.split(':').next()).unwrap_or_default();
    match kind {
        "track" | "episode" => Ok(json!({"uris": [uri]})),
        "album" | "playlist" | "artist" | "show" => Ok(json!({"context_uri": uri})),
        _ => Err(Error::Invalid(format!("not a Spotify address: {uri}"))),
    }
}

pub struct Spotify;

impl Spotify {
    /// The account: its id and its name.
    fn me() -> Result<(String, String, String)> {
        let me = call("GET", "/me", None)?;
        let id = me["id"].as_str().ok_or_else(|| unreachable("no account id"))?.to_string();
        let name = me["display_name"].as_str().filter(|n| !n.is_empty()).unwrap_or(&id).to_string();
        Ok((id, name, me["product"].as_str().unwrap_or_default().to_string()))
    }
}

impl Driver for Spotify {
    fn open(_config: Value, _secret: Option<Value>) -> Result<Self> {
        Ok(Spotify)
    }

    fn describe(&self) -> Result<Described> {
        let (id, name, _) = Spotify::me()?;
        Ok(Described {
            model: "Spotify".into(),
            firmware: None,
            identity: Some(format!("spotify-{id}")),
            devices: vec![device("library", "media.catalog", &["media.catalog@1"], format!("Spotify · {name}"))],
        })
    }

    fn read(&self) -> Result<Vec<(String, State)>> {
        let (_, name, _) = Spotify::me()?;
        let mut s = State::new();
        s.insert("account".into(), json!(name));
        s.insert("plays_on".into(), json!("speaker"));
        // The speakers asleep are not listed: a missing list does not stop the reading.
        match devices() {
            Ok(list) => {
                s.insert("speakers".into(), json!(list.into_iter().map(|d| d.1).collect::<Vec<_>>()));
            }
            Err(e) => host::log("info", &format!("devices: {e:?}")),
        }
        Ok(vec![("library".into(), s)])
    }

    fn act(&self, reference: &str, trait_name: &str, action: &str, params: &State) -> Result<()> {
        if (trait_name, action) != ("media.catalog", "play") {
            return Err(Error::Unsupported(format!("{reference}: {trait_name}.{action}")));
        }
        let uri = params.get("uri").and_then(Value::as_str).unwrap_or_default();
        let body = play_body(uri)?;
        let speaker = params.get("speaker").and_then(Value::as_str).unwrap_or_default();
        let list = devices()?;
        let Some((id, _, _)) = pick(&list, speaker) else {
            return Err(Error::Invalid(if speaker.is_empty() {
                "Spotify ne voit aucune enceinte : lancez Spotify une fois sur l'une d'elles".into()
            } else {
                format!("Spotify ne voit pas « {speaker} » : choisissez-la une fois comme appareil dans l'appli Spotify")
            }));
        };
        call("PUT", &format!("/me/player/play?device_id={}", url_encode(id)), Some(&body)).map(|_| ())
    }

    fn browse(_config: Value, _secret: Option<Value>, path: &str, query: &str) -> Result<Value> {
        page(path, query)
    }

    fn diagnostic(&self) -> Result<Value> {
        let (id, name, product) = Spotify::me()?;
        let list: Vec<Value> = devices()?.into_iter().map(|d| json!({"name": d.1, "active": d.2})).collect();
        Ok(json!({"account": id, "name": name, "product": product, "devices": list}))
    }
}

pub struct Account;

impl Service for Account {
    /// The code of the authorisation is traded once for the refresh token; then the account must
    /// answer, and its name is shown with it.
    fn check() -> Result<()> {
        let a = host::account("spotify")?;
        let client_id = a["client_id"].as_str().map(str::trim).filter(|c| !c.is_empty()).ok_or_else(|| Error::Invalid("l'ID client de l'application Spotify est requis".into()))?;
        let secret = a["client_secret"].as_str().map(str::trim).filter(|c| !c.is_empty()).ok_or_else(|| Error::Invalid("le secret client est requis".into()))?;
        let code = a["code"].as_str().and_then(code_of);
        if a["refresh_token"].as_str().is_none_or(str::is_empty) || code.is_some() {
            let Some(code) = code else {
                return Err(Error::Invalid(format!(
                    "autorisez Breezone : ajoutez {REDIRECT} aux adresses de redirection de l'application Spotify, ouvrez {}, acceptez, puis copiez l'adresse obtenue (même si la page ne s'affiche pas) dans « Code »",
                    authorize_url(client_id)
                )));
            };
            let form = format!(
                "grant_type=authorization_code&client_id={}&client_secret={}&code={}&redirect_uri={}",
                url_encode(client_id),
                url_encode(secret),
                url_encode(&code),
                url_encode(REDIRECT)
            );
            let r = host::request("POST", TOKEN_URL, &[("Content-Type", "application/x-www-form-urlencoded")], Some(form.as_bytes()), 20_000)?;
            let v: Value = r.json().unwrap_or(Value::Null);
            if r.status != 200 || v["refresh_token"].as_str().is_none() {
                let said = v["error_description"].as_str().or(v["error"].as_str()).unwrap_or("refusé").to_string();
                return Err(Error::Invalid(format!("Spotify refuse le code ({said}) : ouvrez à nouveau l'adresse d'autorisation, le code ne sert qu'une fois")));
            }
            host::account_update(&json!({
                "code": null,
                "refresh_token": v["refresh_token"],
                "access_token": v["access_token"],
                "expires_at": host::now() + v["expires_in"].as_i64().unwrap_or(3600),
            }))?;
        }
        let (_, name, product) = Spotify::me()?;
        if product != "premium" {
            host::log("info", &format!("the account is {product}: Spotify plays only for Premium accounts"));
        }
        host::account_update(&json!({"shown": {"devices": [name]}}))
    }

    fn query(contract: &str, query: &str, _params: Value) -> Result<Value> {
        Err(Error::Unsupported(format!("{contract} {query}")))
    }
}

module!(driver: Spotify, service: Account);

//! Deezer: its charts, a search, and the public playlists, albums and favourite tracks of a
//! profile, through the open API (no account needed to read). The module is an account (Settings ›
//! Accounts and services) whose only field, optional, is that profile: connecting it adds the
//! source.
//!
//! Deezer streams to nothing but its own players and the speakers where it is linked: a deck asks a
//! Sonos speaker of the home to play an item (`media.player` `play_service`, `deezer:album:123`), the
//! Deezer account linked in the Sonos app plays it.
//!
//!   GET /user/{id}                          → {id, name}
//!   GET /user/{id}/playlists|albums|tracks  → {data, next}
//!   GET /chart/0                            → {tracks, albums, playlists: {data}}
//!   GET /playlist/{id}/tracks?index&limit   → {data, next}
//!   GET /album/{id}                         → {title, cover_xl, artist, tracks: {data}}
//!   GET /search/album|playlist|track?q      → {data}

#[cfg(test)]
mod tests;

use breezone_module_sdk::{device, host, json, module, Described, Driver, Error, Result, Service, State, Value};

pub const API: &str = "https://api.deezer.com";
const PAGE: i64 = 50;
const SEARCH: i64 = 10;

pub fn url_encode(text: &str) -> String {
    text.bytes()
        .map(|b| match b {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' => (b as char).to_string(),
            _ => format!("%{b:02X}"),
        })
        .collect()
}

/// The number of a profile: itself, or taken from its link (`deezer.com/fr/profile/123`).
pub fn user_of(text: &str) -> Option<String> {
    let t = text.trim().trim_end_matches('/');
    let id = t.rsplit('/').next().unwrap_or(t).split('?').next().unwrap_or_default();
    (!id.is_empty() && id.chars().all(|c| c.is_ascii_digit())).then(|| id.to_string())
}

fn unreachable(e: impl std::fmt::Display) -> Error {
    Error::Unreachable(format!("Deezer : {e}"))
}

/// A call of the open API. Deezer answers its errors with 200 and `{error}`.
pub fn call(path: &str) -> Result<Value> {
    let a = host::request("GET", &format!("{API}{path}"), &[("Accept", "application/json")], None, 20_000)?;
    if a.status != 200 {
        return Err(unreachable(format!("HTTP {}", a.status)));
    }
    let v: Value = a.json().unwrap_or(Value::Null);
    match v["error"]["code"].as_i64() {
        None => Ok(v),
        Some(4) => Err(unreachable("trop d'appels, réessayez dans un moment")),
        Some(800) => Err(Error::Invalid("Deezer ne trouve pas ce qui est demandé".into())),
        Some(_) => Err(unreachable(v["error"]["message"].as_str().unwrap_or("erreur"))),
    }
}

fn folder(title: &str, path: &str) -> Value {
    json!({"title": title, "kind": "folder", "path": path})
}

/// A playlist, an album or a track of the API as an item of the catalogue; `cover` stands for the
/// tracks of an album, which come without pictures.
pub fn item(m: &Value, cover: Option<&str>) -> Option<Value> {
    let title = m["title"].as_str().filter(|t| !t.is_empty())?;
    let id = m["id"].as_i64()?;
    let kind = m["type"].as_str()?;
    let mut v = match kind {
        "playlist" => json!({
            "kind": "playlist",
            "path": format!("playlist:{id}:0"),
            "subtitle": m["user"]["name"].as_str().or(m["creator"]["name"].as_str()),
            "count": m["nb_tracks"],
            "art": m["picture_xl"].as_str().or(m["picture_big"].as_str()),
        }),
        "album" => json!({
            "kind": "album",
            "path": format!("album:{id}"),
            "subtitle": m["artist"]["name"],
            "count": m["nb_tracks"],
            "art": m["cover_xl"].as_str().or(m["cover_big"].as_str()),
        }),
        "track" => json!({
            "kind": "track",
            "subtitle": m["artist"]["name"],
            "artist": m["artist"]["name"],
            "duration": m["duration"],
            "art": m["album"]["cover_xl"].as_str().or(m["album"]["cover_big"].as_str()).or(cover),
        }),
        _ => return None,
    };
    v["title"] = json!(title);
    v["uri"] = json!(format!("deezer:{kind}:{id}"));
    if let Some(o) = v.as_object_mut() {
        o.retain(|_, x| !x.is_null() && x.as_str() != Some(""));
    }
    Some(v)
}

fn offset_of(rest: &str) -> i64 {
    rest.parse().unwrap_or(0).max(0)
}

fn listed(list: &Value, prefix: &str, offset: i64, cover: Option<&str>) -> Value {
    let items: Vec<Value> = list["data"].as_array().into_iter().flatten().filter_map(|m| item(m, cover)).collect();
    let mut page = json!({"items": items});
    if list["next"].is_string() {
        page["more"] = json!(format!("{prefix}:{}", offset + PAGE));
    }
    page
}

/// A page of the catalogue: `path` as the items before gave it, or a search.
pub fn page(user: Option<&str>, path: &str, query: &str) -> Result<Value> {
    if !query.is_empty() {
        let mut items = vec![];
        for kind in ["album", "playlist", "track"] {
            let v = call(&format!("/search/{kind}?q={}&limit={SEARCH}", url_encode(query)))?;
            items.extend(v["data"].as_array().into_iter().flatten().filter_map(|m| item(m, None)));
        }
        return Ok(json!({"items": items}));
    }
    let (kind, rest) = path.split_once(':').unwrap_or((path, ""));
    let mine = |what: &str| -> Result<Value> {
        let user = user.ok_or_else(|| Error::Invalid("aucun profil Deezer : ajoutez son lien dans les réglages".into()))?;
        let o = offset_of(rest);
        Ok(listed(&call(&format!("/user/{user}/{what}?index={o}&limit={PAGE}"))?, what, o, None))
    };
    Ok(match kind {
        "" => {
            let mut items = vec![folder("Top", "chart")];
            if user.is_some() {
                items.extend([folder("Playlists", "playlists:0"), folder("Albums", "albums:0"), folder("Coups de cœur", "tracks:0")]);
            }
            json!({"items": items})
        }
        "chart" => {
            let v = call("/chart/0")?;
            let items: Vec<Value> =
                ["playlists", "albums", "tracks"].iter().flat_map(|k| v[k]["data"].as_array().cloned().unwrap_or_default()).filter_map(|m| item(&m, None)).collect();
            json!({"items": items})
        }
        "playlists" | "albums" | "tracks" => mine(kind)?,
        "playlist" => {
            let (id, o) = rest.split_once(':').unwrap_or((rest, "0"));
            let o = offset_of(o);
            listed(&call(&format!("/playlist/{}/tracks?index={o}&limit={PAGE}", url_encode(id)))?, &format!("playlist:{id}"), o, None)
        }
        "album" => {
            let a = call(&format!("/album/{}", url_encode(rest)))?;
            let cover = a["cover_xl"].as_str().or(a["cover_big"].as_str());
            listed(&a["tracks"], "album_tracks", 0, cover)
        }
        _ => return Err(Error::Invalid(format!("unknown path {path}"))),
    })
}

/// The speakers that can play Deezer: those of Sonos, by name.
pub fn speakers() -> Result<Vec<(i64, String)>> {
    Ok(host::devices()?
        .iter()
        .filter(|d| d["state"]["model"].as_str().is_some_and(|m| m.starts_with("Sonos")))
        .filter_map(|d| Some((d["id"].as_i64()?, d["name"].as_str()?.to_string())))
        .collect())
}

pub struct Deezer {
    user: Option<String>,
}

impl Driver for Deezer {
    fn open(config: Value, _secret: Option<Value>) -> Result<Self> {
        Ok(Self { user: profile(&config)? })
    }

    fn describe(&self) -> Result<Described> {
        let name = match &self.user {
            Some(u) => {
                let me = call(&format!("/user/{u}"))?;
                format!("Deezer · {}", me["name"].as_str().unwrap_or(u))
            }
            None => "Deezer".into(),
        };
        Ok(Described {
            model: "Deezer".into(),
            firmware: None,
            identity: Some(format!("deezer-{}", self.user.as_deref().unwrap_or("public"))),
            devices: vec![device("library", "media.catalog", &["media.catalog@1"], name)],
        })
    }

    fn read(&self) -> Result<Vec<(String, State)>> {
        let mut s = State::new();
        s.insert("plays_on".into(), json!("speaker"));
        s.insert("speakers".into(), json!(speakers()?.into_iter().map(|s| s.1).collect::<Vec<_>>()));
        Ok(vec![("library".into(), s)])
    }

    fn act(&self, reference: &str, trait_name: &str, action: &str, params: &State) -> Result<()> {
        if (trait_name, action) != ("media.catalog", "play") {
            return Err(Error::Unsupported(format!("{reference}: {trait_name}.{action}")));
        }
        let uri = params.get("uri").and_then(Value::as_str).unwrap_or_default();
        if !uri.starts_with("deezer:") {
            return Err(Error::Invalid(format!("not a Deezer address: {uri}")));
        }
        let speaker = params.get("speaker").and_then(Value::as_str).unwrap_or_default();
        let list = speakers()?;
        let Some((id, _)) = list.iter().find(|s| s.1 == speaker) else {
            return Err(Error::Invalid(if speaker.is_empty() {
                "choisissez une enceinte Sonos".into()
            } else {
                format!("« {speaker} » n'est pas une enceinte Sonos : Deezer ne joue que sur elles")
            }));
        };
        host::act(*id, "media.player", "play_service", &json!({"uri": uri}))
    }

    fn browse(config: Value, _secret: Option<Value>, path: &str, query: &str) -> Result<Value> {
        page(profile(&config).ok().flatten().as_deref(), path, query)
    }
}

/// The profile to read: the one typed in the account, or in the source (added by hand before the
/// module was an account).
pub fn profile(config: &Value) -> Result<Option<String>> {
    let account = host::account("deezer").unwrap_or(Value::Null);
    let typed = [&account["user"], &config["user"]].into_iter().filter_map(Value::as_str).map(str::trim).find(|u| !u.is_empty());
    match typed {
        Some(u) => Ok(Some(user_of(u).ok_or_else(|| Error::Invalid("profil Deezer : son lien (deezer.com/…/profile/123) ou son numéro".into()))?)),
        None => Ok(None),
    }
}

pub struct Account;

impl Service for Account {
    /// The profile, when one is typed, must exist; its name is shown with the account.
    fn check() -> Result<()> {
        match profile(&Value::Null)? {
            Some(u) => {
                let me = call(&format!("/user/{u}"))?;
                host::account_update(&json!({"user": u, "shown": {"name": me["name"].as_str().unwrap_or(&u)}}))
            }
            None => {
                call("/chart/0")?;
                Ok(())
            }
        }
    }

    fn query(contract: &str, query: &str, _params: Value) -> Result<Value> {
        Err(Error::Unsupported(format!("{contract} {query}")))
    }
}

module!(driver: Deezer, service: Account);

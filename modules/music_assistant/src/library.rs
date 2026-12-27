//! The library, page by page (`browse`). A path is `kind:start` for a list, `kind/provider/id` for
//! what is inside an item; every item plays by its `uri`, on the speakers of Music Assistant.

use crate::{artists, list, text, Server};
use breezone_module_sdk::{json, Error, Result, Value};

const PAGE: usize = 60;
const FOUND_MAX: usize = 15;

/// The lists of the first page: what they are named here, and in the interface.
const LISTS: [(&str, &str); 5] = [("playlists", "Playlists"), ("albums", "Albums"), ("artists", "Artistes"), ("tracks", "Titres"), ("radios", "Radios")];

fn item(server: &Server, i: &Value) -> Option<Value> {
    let (title, uri, kind) = (text(i, "name"), text(i, "uri"), text(i, "media_type"));
    if title.is_empty() || uri.is_empty() {
        return None;
    }
    let shown = match kind {
        "album" | "artist" | "playlist" | "track" => kind,
        // A radio plays as one title.
        "radio" => "track",
        _ => return None,
    };
    let mut out = json!({"kind": shown, "title": title, "uri": uri});
    let by = if kind == "playlist" { text(i, "owner").to_string() } else { artists(i) };
    if !by.is_empty() {
        out["subtitle"] = json!(by);
    }
    if let Some(a) = server.cover(i) {
        out["art"] = json!(a);
    }
    if let Some(d) = i["duration"].as_f64().filter(|d| *d >= 1.0 && kind == "track") {
        out["duration"] = json!(d as i64);
    }
    if shown != "track" {
        out["path"] = json!(format!("{kind}/{}/{}", text(i, "provider"), text(i, "item_id")));
    }
    Some(out)
}

fn items(server: &Server, v: &Value) -> Vec<Value> {
    list(v).filter_map(|i| item(server, i)).collect()
}

pub fn page(server: &Server, path: &str, query: &str) -> Result<Value> {
    let query = query.trim();
    if !query.is_empty() {
        let v = server.call("music/search", &json!({"search_query": query, "media_types": ["artist", "album", "track", "playlist", "radio"], "limit": FOUND_MAX}))?;
        let found: Vec<Value> = ["artists", "albums", "tracks", "playlists", "radio"].iter().flat_map(|k| items(server, &v[*k])).collect();
        return Ok(json!({"title": format!("« {query} »"), "items": found}));
    }
    if path.is_empty() {
        let folders: Vec<Value> = LISTS.iter().map(|(k, title)| json!({"kind": "folder", "title": title, "path": format!("{k}:0")})).collect();
        return Ok(json!({"title": "Music Assistant", "items": folders}));
    }
    let unknown = || Error::Invalid(format!("no such page: {path}"));
    if let Some((kind, start)) = path.split_once(':').filter(|(k, _)| !k.contains('/')) {
        let (_, title) = LISTS.iter().find(|(k, _)| *k == kind).ok_or_else(unknown)?;
        let start: usize = start.parse().map_err(|_| unknown())?;
        let v = server.call(&format!("music/{kind}/library_items"), &json!({"limit": PAGE, "offset": start, "order_by": "sort_name"}))?;
        let mut out = json!({"title": title, "items": items(server, &v)});
        if v.as_array().is_some_and(|a| a.len() >= PAGE) {
            out["more"] = json!(format!("{kind}:{}", start + PAGE));
        }
        return Ok(out);
    }
    // The id goes last: it may hold any sign.
    let mut parts = path.splitn(3, '/');
    let (Some(kind), Some(provider), Some(id)) = (parts.next(), parts.next(), parts.next()) else { return Err(unknown()) };
    let args = json!({"item_id": id, "provider_instance_id_or_domain": provider});
    let command = match kind {
        "album" => "music/albums/album_tracks",
        "playlist" => "music/playlists/playlist_tracks",
        "artist" => "music/artists/artist_albums",
        _ => return Err(unknown()),
    };
    let v = server.call(command, &args)?;
    Ok(json!({"title": "Music Assistant", "items": items(server, &v)}))
}

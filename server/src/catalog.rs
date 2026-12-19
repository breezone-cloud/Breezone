//! The music of a service a module browses (`extras.browse`): its pages are checked here before
//! they reach the interfaces, the module being trusted with nothing it says.

use serde_json::{json, Map, Value};

/// The kinds of an item of a page.
pub const KINDS: &[&str] = &["folder", "playlist", "album", "artist", "track"];
/// The most items of a page (the module gives `more` for the rest).
const MAX_ITEMS: usize = 500;
/// The longest text kept of a title or a path.
const MAX_TEXT: usize = 300;
/// The longest address kept.
const MAX_URL: usize = 2000;

fn text(v: &Value, max: usize) -> Option<String> {
    let s = v.as_str()?.trim();
    (!s.is_empty()).then(|| s.chars().take(max).collect())
}

/// An address an interface or a speaker may fetch: `http` or `https`, without spaces.
fn address(v: &Value) -> Option<String> {
    let s = v.as_str()?.trim();
    let url = reqwest::Url::parse(s).ok()?;
    (matches!(url.scheme(), "http" | "https") && s.len() <= MAX_URL && !s.contains(char::is_whitespace)).then(|| s.to_string())
}

/// A page as the interfaces get it: the fields known only, each of the right kind; an item without
/// a title or of an unknown kind is left out.
pub fn checked(page: Value) -> Value {
    let items: Vec<Value> = page["items"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(|it| {
            let title = text(&it["title"], MAX_TEXT)?;
            let kind = it["kind"].as_str().filter(|k| KINDS.contains(k))?;
            let mut out = Map::new();
            out.insert("title".into(), json!(title));
            out.insert("kind".into(), json!(kind));
            for k in ["path", "subtitle", "artist", "uri"] {
                if let Some(v) = text(&it[k], MAX_TEXT) {
                    out.insert(k.into(), json!(v));
                }
            }
            for k in ["art", "url"] {
                if let Some(v) = address(&it[k]) {
                    out.insert(k.into(), json!(v));
                }
            }
            for k in ["count", "duration"] {
                if let Some(v) = it[k].as_i64().filter(|n| *n >= 0) {
                    out.insert(k.into(), json!(v));
                }
            }
            Some(Value::Object(out))
        })
        .take(MAX_ITEMS)
        .collect();
    let mut out = json!({"title": text(&page["title"], MAX_TEXT).unwrap_or_default(), "items": items});
    if let Some(more) = text(&page["more"], MAX_TEXT) {
        out["more"] = json!(more);
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_page_keeps_what_is_known_and_well_formed() {
        let page = checked(json!({
            "title": "Playlists",
            "items": [
                {"title": "Soirée", "kind": "playlist", "path": "playlist/1", "count": 42, "art": "http://192.168.1.5:32400/thumb?X-Plex-Token=t", "secret": "x"},
                {"title": "Lumen", "kind": "track", "url": "http://192.168.1.5:32400/library/parts/9/file.flac", "duration": 212},
                {"title": "", "kind": "album"},
                {"title": "Truc", "kind": "video"},
                {"title": "Mal formé", "kind": "track", "url": "file:///etc/passwd", "art": "javascript:alert(1)", "count": -3},
            ],
            "more": "playlists?start=50",
        }));
        assert_eq!(page["title"], "Playlists");
        assert_eq!(page["more"], "playlists?start=50");
        let items = page["items"].as_array().unwrap();
        assert_eq!(items.len(), 3, "no title, an unknown kind: left out");
        assert_eq!(items[0].get("secret"), None);
        assert_eq!(items[0]["count"], 42);
        assert_eq!(items[1]["url"], "http://192.168.1.5:32400/library/parts/9/file.flac");
        assert_eq!((items[2].get("url"), items[2].get("art"), items[2].get("count")), (None, None, None));
        assert_eq!(checked(json!("nothing")), json!({"title": "", "items": []}));
    }
}

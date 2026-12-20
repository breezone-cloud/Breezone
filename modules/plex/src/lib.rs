//! The music of a Plex Media Server, browsed (`extras.browse`) and played by any speaker of the
//! local network: the albums, artists and playlists of its music libraries, a search, and for each
//! track the address of its file on the server.
//!
//! The module is an account (Settings › Accounts), linked as a TV is: Breezone asks plex.tv for a
//! code, the user types it at plex.tv/link, and the check that follows gets the account's token
//! (`X-Plex-Token`). Its source comes with it. The server is the one given, or else the first the
//! account reaches (`plex.tv`), by its address on the local network. A source added by hand with
//! a token (1.0.0-beta.1) still reads with it.
//!
//!   POST /api/v2/pins        → {id, code}             a code for plex.tv/link (15 minutes)
//!   GET  /api/v2/pins/{id}   → {authToken | null}     once typed, the account's token; 404 expired The addresses handed to the speakers and the browsers carry a
//! transient token of the server (`/security/token`, valid about a day), never the account's.

#[cfg(test)]
mod tests;

use breezone_module_sdk::{device, host, module, serde_json, Described, Driver, Error, Result, Service, State, Value};
use serde_json::json;

const TIMEOUT_MS: u32 = 8000;
const PLEX_TV: &str = "https://plex.tv/api/v2";
/// Items asked of the server per page.
const PAGE: i64 = 100;
/// A transient token is kept that long (the server keeps it longer).
const TRANSIENT_S: i64 = 12 * 3600;
const PRODUCT: &str = "Breezone";

/// What a source of the module knows: the account's token and, given or found, its server.
pub struct Plex {
    token: String,
    server: Option<String>,
}

/// A server, as reached: its address and the token it takes.
#[derive(Debug, Clone, PartialEq)]
pub struct Server {
    pub base: String,
    pub token: String,
}

/// The identifier Breezone shows Plex as, kept by the source (Plex lists it among the devices of
/// the account).
fn client_id() -> String {
    if let Some(id) = host::store_get("client_id").and_then(|v| String::from_utf8(v).ok()) {
        return id;
    }
    let id = format!("breezone-{:x}", host::now());
    host::store_set("client_id", Some(id.as_bytes()));
    id
}

fn get(url: &str, token: &str) -> Result<Value> {
    let id = client_id();
    let headers = [("Accept", "application/json"), ("X-Plex-Token", token), ("X-Plex-Client-Identifier", id.as_str()), ("X-Plex-Product", PRODUCT)];
    let a = host::request("GET", url, &headers, None, TIMEOUT_MS)?;
    match a.status {
        200 => a.json(),
        401 => Err(Error::Invalid("Plex refuses the token: link the account again (Settings › Accounts › Plex)".into())),
        s => Err(Error::Unreachable(format!("Plex: HTTP {s} for {}", url.split('?').next().unwrap_or(url)))),
    }
}

/// `http://host:32400`, from what was typed (a name, an address, an address and its port, an URL).
pub fn base_of(given: &str) -> String {
    let g = given.trim().trim_end_matches('/');
    let g = if g.starts_with("http://") || g.starts_with("https://") { g.to_string() } else { format!("http://{g}") };
    let after = g.split("://").nth(1).unwrap_or_default();
    if after.contains(':') {
        g
    } else {
        format!("{g}:32400")
    }
}

/// The server of a source among the resources of its account: the first that gives a server,
/// reached by an address of the local network (over HTTP: the speakers fetch the files from it),
/// else by any direct one; never through the relay.
pub fn pick_server(resources: &Value) -> Option<Server> {
    let servers = resources.as_array()?.iter().filter(|r| r["provides"].as_str().is_some_and(|p| p.split(',').any(|x| x == "server")));
    let mut fallback = None;
    for r in servers {
        let token = r["accessToken"].as_str().unwrap_or_default().to_string();
        let connections = r["connections"].as_array().cloned().unwrap_or_default();
        let direct = connections.iter().filter(|c| c["relay"].as_bool() != Some(true));
        for c in direct {
            if c["local"].as_bool() == Some(true) {
                if let (Some(a), Some(p)) = (c["address"].as_str(), c["port"].as_i64()) {
                    return Some(Server { base: format!("http://{a}:{p}"), token });
                }
            }
            if fallback.is_none() {
                if let Some(uri) = c["uri"].as_str() {
                    fallback = Some(Server { base: uri.trim_end_matches('/').to_string(), token: token.clone() });
                }
            }
        }
    }
    fallback
}

impl Plex {
    /// From the source's own token (added by hand), else from the linked account.
    fn from(config: &Value, secret: Option<&Value>) -> Result<Plex> {
        let given = |v: &Value, k: &str| v[k].as_str().map(str::trim).filter(|t| !t.is_empty()).map(str::to_string);
        let own = secret.and_then(|s| given(s, "token")).or_else(|| given(config, "token"));
        let account = if own.is_none() { host::account("plex").ok() } else { None };
        let token =
            own.or_else(|| account.as_ref().and_then(|a| given(a, "token"))).ok_or_else(|| Error::Invalid("the Plex account is not linked: Settings › Accounts › Plex".into()))?;
        let server = given(config, "server").or_else(|| account.as_ref().and_then(|a| given(a, "server"))).map(|s| base_of(&s));
        Ok(Plex { token, server })
    }

    fn account(&self) -> Result<Value> {
        get(&format!("{PLEX_TV}/user"), &self.token)
    }

    /// Who the source is: the name of its account and its identity, from plex.tv; with a server
    /// given, from the server when plex.tv does not say (the token of a server alone). The server
    /// answering with the token is checked too, and gives its version.
    fn who(&self) -> Result<(String, String, Option<String>)> {
        let account = match (self.account(), &self.server) {
            (Ok(a), _) => Some(a),
            (Err(e), None) => return Err(e),
            (Err(_), Some(_)) => None,
        };
        let server = self.server()?;
        let root = get(&format!("{}/", server.base), &server.token)?;
        let c = &root["MediaContainer"];
        let version = c["version"].as_str().map(str::to_string);
        Ok(match account {
            Some(a) => (account_name(&a), format!("plex-{}", a["uuid"].as_str().unwrap_or_default()), version),
            None => (c["friendlyName"].as_str().unwrap_or("Plex").to_string(), format!("plex-server-{}", c["machineIdentifier"].as_str().unwrap_or_default()), version),
        })
    }

    fn server(&self) -> Result<Server> {
        if let Some(base) = &self.server {
            return Ok(Server { base: base.clone(), token: self.token.clone() });
        }
        let resources = get(&format!("{PLEX_TV}/resources?includeHttps=1"), &self.token)?;
        pick_server(&resources).ok_or_else(|| Error::Unreachable("this Plex account reaches no server: give its address".into()))
    }

    /// The token the addresses of the files carry: transient, kept a while by the source.
    fn transient(server: &Server) -> String {
        let key = format!("transient:{}", server.base);
        let now = host::now();
        if let Some(kept) = host::store_get(&key).and_then(|v| serde_json::from_slice::<Value>(&v).ok()) {
            if kept["until"].as_i64().is_some_and(|u| u > now) {
                if let Some(t) = kept["token"].as_str() {
                    return t.to_string();
                }
            }
        }
        match get(&format!("{}/security/token?type=delegation&scope=all", server.base), &server.token) {
            Ok(v) => match v["MediaContainer"]["token"].as_str() {
                Some(t) => {
                    host::store_set(&key, Some(json!({"token": t, "until": now + TRANSIENT_S}).to_string().as_bytes()));
                    t.to_string()
                }
                None => server.token.clone(),
            },
            // A server of another account (shared): its own token, which only reaches it.
            Err(e) => {
                host::log("info", &format!("Plex: no transient token ({e}): the token of the server goes in the addresses"));
                server.token.clone()
            }
        }
    }
}

/// What the server lists: the `Metadata` (or `Directory`) of its `MediaContainer`, and how many
/// there are in all.
fn listed(v: &Value, field: &str) -> (Vec<Value>, Option<i64>) {
    let c = &v["MediaContainer"];
    (c[field].as_array().cloned().unwrap_or_default(), c["totalSize"].as_i64().or_else(|| c["size"].as_i64()))
}

/// An item of a page, from what the server says of an album, an artist, a playlist or a track.
pub fn item(m: &Value, server: &Server, transient: &str) -> Option<Value> {
    let title = m["title"].as_str()?;
    let key = m["ratingKey"].as_str().map(str::to_string).or_else(|| m["ratingKey"].as_i64().map(|k| k.to_string()))?;
    let art = m["thumb"]
        .as_str()
        .or(m["composite"].as_str())
        .map(|t| format!("{}/photo/:/transcode?width=300&height=300&minSize=1&upscale=1&url={}&X-Plex-Token={transient}", server.base, encode(t)));
    let mut out = match m["type"].as_str()? {
        "album" => {
            let sub = [m["parentTitle"].as_str().map(str::to_string), m["year"].as_i64().map(|y| y.to_string())].into_iter().flatten().collect::<Vec<_>>().join(" · ");
            json!({"kind": "album", "title": title, "subtitle": sub, "path": format!("album:{key}"), "count": m["leafCount"]})
        }
        "artist" => json!({"kind": "artist", "title": title, "path": format!("artist:{key}")}),
        "playlist" => json!({"kind": "playlist", "title": title, "path": format!("playlist:{key}:0"), "count": m["leafCount"]}),
        "track" => {
            let part = m["Media"][0]["Part"][0]["key"].as_str()?;
            let sub = [m["grandparentTitle"].as_str(), m["parentTitle"].as_str()].into_iter().flatten().collect::<Vec<_>>().join(" · ");
            json!({"kind": "track", "title": title, "subtitle": sub,
                "artist": m["originalTitle"].as_str().or(m["grandparentTitle"].as_str()), "url": format!("{}{part}?X-Plex-Token={transient}", server.base),
                "duration": m["duration"].as_i64().map(|ms| ms / 1000)})
        }
        _ => return None,
    };
    if let Some(a) = art {
        out["art"] = json!(a);
    }
    // No null fields: the server keeps what is given only.
    if let Some(o) = out.as_object_mut() {
        o.retain(|_, v| !v.is_null() && v.as_str() != Some(""));
    }
    Some(out)
}

/// Percent-encoding of what goes in a query (the path of a picture, a search).
pub fn encode(s: &str) -> String {
    s.bytes()
        .map(|b| match b {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' => (b as char).to_string(),
            _ => format!("%{b:02X}"),
        })
        .collect()
}

fn folder(title: &str, path: String) -> Value {
    json!({"kind": "folder", "title": title, "path": path})
}

/// A page of the server: `path` as the items give it (see `item`, `folder`).
pub fn page(server: &Server, transient: &str, path: &str, query: &str) -> Result<Value> {
    let base = &server.base;
    let ask = |p: &str| get(&format!("{base}{p}"), &server.token);
    let items_of = |v: &Value| listed(v, "Metadata").0.iter().filter_map(|m| item(m, server, transient)).collect::<Vec<_>>();
    if !query.is_empty() {
        let v = ask(&format!("/hubs/search?query={}&limit=20", encode(query)))?;
        let hubs = v["MediaContainer"]["Hub"].as_array().cloned().unwrap_or_default();
        let items: Vec<Value> = ["artist", "album", "track", "playlist"]
            .iter()
            .flat_map(|kind| hubs.iter().filter(move |h| h["type"].as_str() == Some(kind)))
            .flat_map(|h| h["Metadata"].as_array().cloned().unwrap_or_default())
            .filter_map(|m| item(&m, server, transient))
            .collect();
        return Ok(json!({"title": format!("« {query} »"), "items": items}));
    }
    let parts: Vec<&str> = path.split(':').collect();
    let start = |i: usize| parts.get(i).and_then(|s| s.parse::<i64>().ok()).unwrap_or(0).max(0);
    let window = |s: i64| format!("X-Plex-Container-Start={s}&X-Plex-Container-Size={PAGE}");
    let more = |total: Option<i64>, s: i64, next: String| total.filter(|t| s + PAGE < *t).map(|_| next);
    match parts.as_slice() {
        [""] => {
            let sections = listed(&ask("/library/sections")?, "Directory").0;
            let music: Vec<&Value> = sections.iter().filter(|d| d["type"].as_str() == Some("artist")).collect();
            let mut items = vec![folder("Playlists", "playlists:0".into())];
            match music.as_slice() {
                [one] => {
                    let k = one["key"].as_str().unwrap_or_default();
                    items.push(folder("Albums", format!("albums:{k}:0")));
                    items.push(folder("Artistes", format!("artists:{k}:0")));
                }
                many => items.extend(many.iter().map(|d| folder(d["title"].as_str().unwrap_or("Musique"), format!("section:{}", d["key"].as_str().unwrap_or_default())))),
            }
            Ok(json!({"title": "Plex", "items": items}))
        }
        ["section", k] => Ok(json!({"title": "Plex", "items": [folder("Albums", format!("albums:{k}:0")), folder("Artistes", format!("artists:{k}:0"))]})),
        ["albums", k, ..] | ["artists", k, ..] => {
            let (kind, title) = if parts[0] == "albums" { (9, "Albums") } else { (8, "Artistes") };
            let s = start(2);
            let v = ask(&format!("/library/sections/{k}/all?type={kind}&sort=titleSort&{}", window(s)))?;
            let mut out = json!({"title": title, "items": items_of(&v)});
            if let Some(m) = more(listed(&v, "Metadata").1, s, format!("{}:{k}:{}", parts[0], s + PAGE)) {
                out["more"] = json!(m);
            }
            Ok(out)
        }
        ["artist", k] | ["album", k] => {
            let v = ask(&format!("/library/metadata/{k}/children"))?;
            let title = v["MediaContainer"]["title2"].as_str().or(v["MediaContainer"]["title1"].as_str()).unwrap_or_default().to_string();
            Ok(json!({"title": title, "items": items_of(&v)}))
        }
        ["playlists", ..] => {
            let s = start(1);
            let v = ask(&format!("/playlists?playlistType=audio&{}", window(s)))?;
            let mut out = json!({"title": "Playlists", "items": items_of(&v)});
            if let Some(m) = more(listed(&v, "Metadata").1, s, format!("playlists:{}", s + PAGE)) {
                out["more"] = json!(m);
            }
            Ok(out)
        }
        ["playlist", k, ..] => {
            let s = start(2);
            let v = ask(&format!("/playlists/{k}/items?{}", window(s)))?;
            let title = v["MediaContainer"]["title"].as_str().unwrap_or_default().to_string();
            let mut out = json!({"title": title, "items": items_of(&v)});
            if let Some(m) = more(listed(&v, "Metadata").1, s, format!("playlist:{k}:{}", s + PAGE)) {
                out["more"] = json!(m);
            }
            Ok(out)
        }
        _ => Err(Error::Invalid(format!("no such page: {path}"))),
    }
}

/// The name of the account, as Plex shows it.
fn account_name(a: &Value) -> String {
    a["friendlyName"].as_str().or(a["title"].as_str()).or(a["username"].as_str()).map(str::trim).filter(|n| !n.is_empty()).unwrap_or("Plex").to_string()
}

impl Driver for Plex {
    fn open(config: Value, secret: Option<Value>) -> Result<Self> {
        Plex::from(&config, secret.as_ref())
    }

    fn describe(&self) -> Result<Described> {
        let (name, identity, version) = self.who()?;
        Ok(Described {
            model: "Plex Media Server".into(),
            firmware: version,
            identity: Some(identity),
            devices: vec![device("library", "media.catalog", &["media.catalog@1"], format!("Plex · {name}"))],
        })
    }

    fn read(&self) -> Result<Vec<(String, State)>> {
        let (name, _, _) = self.who()?;
        let mut s = State::new();
        s.insert("account".into(), json!(name));
        s.insert("plays_on".into(), json!("url"));
        Ok(vec![("library".into(), s)])
    }

    fn act(&self, reference: &str, trait_name: &str, action: &str, _params: &State) -> Result<()> {
        Err(Error::Unsupported(format!("{reference}: {trait_name}.{action} (its tracks play on the speakers by their address)")))
    }

    fn browse(config: Value, secret: Option<Value>, path: &str, query: &str) -> Result<Value> {
        let plex = Plex::from(&config, secret.as_ref())?;
        let server = plex.server()?;
        let transient = Plex::transient(&server);
        page(&server, &transient, path, query)
    }

    fn diagnostic(&self) -> Result<Value> {
        let server = self.server()?;
        Ok(json!({"server": server.base, "sections": get(&format!("{}/library/sections", server.base), &server.token)?}))
    }
}

/// Where the code is typed.
pub const LINK: &str = "https://plex.tv/link";

/// A request to plex.tv as the device being linked (no token yet).
fn pin_request(method: &str, url: &str, client: &str) -> Result<(u16, Value)> {
    let headers = [("Accept", "application/json"), ("X-Plex-Client-Identifier", client), ("X-Plex-Product", PRODUCT)];
    let a = host::request(method, url, &headers, None, TIMEOUT_MS)?;
    Ok((a.status, a.json().unwrap_or(Value::Null)))
}

/// A new code to type at plex.tv/link: kept with the account, which waits for it.
fn ask_code(client: &str) -> Result<()> {
    let (status, pin) = pin_request("POST", &format!("{PLEX_TV}/pins"), client)?;
    let (Some(id), Some(code)) = (pin["id"].as_i64(), pin["code"].as_str()) else {
        return Err(Error::Unreachable(format!("plex.tv gives no code (HTTP {status})")));
    };
    host::account_update(&json!({
        "pending": true,
        "client_id": client,
        "pin_id": id,
        "shown": {"link": {"url": LINK, "code": code}},
    }))
}

pub struct Account;

impl Service for Account {
    /// Linking: a code is asked of plex.tv, then each check looks whether it was typed, and keeps
    /// the token it gives. Linked: the token must still open the account.
    fn check() -> Result<()> {
        let a = host::account("plex")?;
        let client = a["client_id"].as_str().filter(|c| !c.is_empty()).map(str::to_string).unwrap_or_else(|| format!("breezone-{:x}", host::now()));
        if a["token"].as_str().is_none_or(str::is_empty) {
            let Some(pin) = a["pin_id"].as_i64() else { return ask_code(&client) };
            let (status, answer) = pin_request("GET", &format!("{PLEX_TV}/pins/{pin}"), &client)?;
            if status == 404 {
                // Not typed in time: a new code.
                return ask_code(&client);
            }
            let Some(token) = answer["authToken"].as_str().filter(|t| !t.is_empty()) else {
                return host::account_update(&json!({"pending": true}));
            };
            host::account_update(&json!({"token": token, "client_id": client, "pin_id": null}))?;
            return Account::linked(token);
        }
        Account::linked(a["token"].as_str().unwrap_or_default())
    }

    fn query(contract: &str, query: &str, _params: Value) -> Result<Value> {
        Err(Error::Unsupported(format!("{contract} {query}")))
    }
}

impl Account {
    /// The account answers with its token: its name is shown, the code no longer.
    fn linked(token: &str) -> Result<()> {
        let user = get(&format!("{PLEX_TV}/user"), token)?;
        host::account_update(&json!({"shown": {"link": null, "name": account_name(&user)}}))
    }
}

module!(driver: Plex, service: Account);

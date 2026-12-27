//! Music Assistant, a server the user runs on their own: its players, their queue and groups, and
//! its library. Commands go over HTTP (`POST /api`, a long-lived token, port 8095), as its own
//! client sends them; its WebSocket only tells when something changed, so that Breezone reads then.

mod library;
#[cfg(test)]
mod tests;

use breezone_module_sdk::{device, host, json, module, Described, Driver, Error, Found, Result, State, Value};
use std::cell::{Cell, RefCell};
use std::collections::HashMap;

const PORT: u16 = 8095;
const TIMEOUT_MS: u32 = 10_000;
const LIBRARY: &str = "library";
/// The titles of a queue that are shown.
const QUEUE_MAX: i64 = 100;
/// The favourites are read again after this, in seconds.
const FAVORITES_S: i64 = 600;
/// After this when the library did not answer.
const FAVORITES_RETRY_S: i64 = 60;
/// Those of each kind.
const FAVORITES_MAX: i64 = 30;

/// How to reach the server.
pub struct Server {
    /// `http://192.168.1.20:8095`.
    base: String,
    token: Option<String>,
}

struct Favorite {
    /// "playlists", "radios" or "albums".
    kind: &'static str,
    title: String,
    uri: String,
    art: String,
}

/// The titles of a queue, with the ids that move and remove them.
#[derive(Clone, Default)]
struct Titles {
    names: Vec<String>,
    ids: Vec<String>,
}

pub struct MusicAssistant {
    server: Server,
    /// The favourites, and when to read them again.
    favorites: RefCell<Option<(i64, Vec<Favorite>)>>,
    /// The titles of each queue, and what it was made of then: they are heavy to read.
    titles: RefCell<HashMap<String, (String, Titles)>>,
    socket: Cell<Option<u32>>,
    /// What each player and queue last told, to leave out the events of a position going forward.
    heard: RefCell<HashMap<String, String>>,
}

fn text<'a>(v: &'a Value, key: &str) -> &'a str {
    v[key].as_str().map(str::trim).unwrap_or_default()
}

fn list(v: &Value) -> impl Iterator<Item = &Value> {
    v.as_array().into_iter().flatten()
}

/// "192.168.1.20", "mass.local:8096" or "https://music.example.org" → its base address.
fn base_of(typed: &str) -> Option<String> {
    let typed = typed.trim();
    let (scheme, rest) = match typed.split_once("://") {
        Some((s @ ("http" | "https"), r)) => (Some(s), r),
        Some(_) => return None,
        None => (None, typed),
    };
    let host = rest.split('/').next().unwrap_or_default();
    if host.is_empty() || !host.chars().all(|c| c.is_ascii_alphanumeric() || matches!(c, '.' | '-' | '_' | ':' | '[' | ']')) {
        return None;
    }
    let has_port = host.rsplit(']').next().unwrap_or_default().contains(':');
    Some(match scheme {
        // Behind a reverse proxy: the port of the scheme.
        Some("https") => format!("https://{host}"),
        _ if has_port => format!("http://{host}"),
        _ => format!("http://{host}:{PORT}"),
    })
}

impl Server {
    fn of(config: &Value, secret: Option<&Value>) -> Result<Self> {
        let base = base_of(config["host"].as_str().unwrap_or_default()).ok_or_else(|| Error::Invalid("invalid Music Assistant address".into()))?;
        let token = secret.and_then(|s| s["token"].as_str()).map(str::trim).filter(|t| !t.is_empty()).map(str::to_string);
        Ok(Self { base, token })
    }

    fn call(&self, command: &str, args: &Value) -> Result<Value> {
        let authorization = self.token.as_ref().map(|t| format!("Bearer {t}"));
        let mut headers = vec![("Content-Type", "application/json")];
        if let Some(a) = &authorization {
            headers.push(("Authorization", a));
        }
        let body = json!({"message_id": "breezone", "command": command, "args": args}).to_string();
        let a = host::request("POST", &format!("{}/api", self.base), &headers, Some(body.as_bytes()), TIMEOUT_MS)?;
        match a.status {
            200 => a.json(),
            204 => Ok(Value::Null),
            401 => Err(Error::Invalid("Music Assistant refuses the token: create another one in your profile there".into())),
            403 => Err(Error::Invalid("the user of this token may not do it in Music Assistant".into())),
            503 => Err(Error::Unreachable("Music Assistant is not set up yet: open its page once".into())),
            s => {
                let why = a.json().ok().map(|v| text(&v, "details").to_string()).filter(|d| !d.is_empty());
                Err(Error::Invalid(why.map_or_else(|| format!("Music Assistant answered {s}"), |w| format!("Music Assistant: {w}"))))
            }
        }
    }

    /// A picture the server hands over, asked where Breezone reaches it: it names itself by an
    /// address that may be that of its container.
    fn picture(&self, url: &str) -> Option<String> {
        if let Some(at) = url.find("/imageproxy") {
            return Some(format!("{}{}", self.base, &url[at..]));
        }
        (url.starts_with("http://") || url.starts_with("https://")).then(|| url.to_string())
    }

    /// The cover of an item: its own, that of its album, then that of its artist.
    fn cover(&self, item: &Value) -> Option<String> {
        let own = [&item["image"]].into_iter().chain(list(&item["metadata"]["images"])).find(|i| i["type"] == "thumb" && i["path"].is_string());
        if let Some(i) = own {
            let path = text(i, "path");
            if i["remotely_accessible"] == true && path.starts_with("http") {
                return Some(path.to_string());
            }
            return Some(match i["proxy_id"].as_str() {
                Some(id) => format!("{}/imageproxy/{id}?size=512", self.base),
                // The older form wants the path encoded twice.
                None => format!("{}/imageproxy?path={}&provider={}&size=512", self.base, encode(&encode(path)), encode(text(i, "provider"))),
            });
        }
        [&item["album"], &item["artists"][0]].into_iter().filter(|v| v.is_object()).find_map(|v| self.cover(v))
    }
}

fn encode(s: &str) -> String {
    s.bytes().map(|b| if b.is_ascii_alphanumeric() || b"-_.~".contains(&b) { (b as char).to_string() } else { format!("%{b:02X}") }).collect()
}

fn artists(item: &Value) -> String {
    list(&item["artists"]).map(|a| text(a, "name")).filter(|n| !n.is_empty()).collect::<Vec<_>>().join(", ")
}

/// A speaker to show: those another player drives (AirPlay, DLNA behind it), and those hidden or
/// turned off in Music Assistant, are left out.
fn shown(p: &Value) -> bool {
    !matches!(text(p, "type"), "protocol" | "display")
        && p["enabled"] != false
        && p["hide_in_ui"] != true
        && p["hidden"] != true
        && p["private"] != true
        && !text(p, "player_id").is_empty()
}

fn name(p: &Value) -> String {
    [text(p, "name"), text(p, "display_name"), text(p, "player_id")].into_iter().find(|n| !n.is_empty()).unwrap_or_default().to_string()
}

fn playing(v: &Value) -> bool {
    v["playback_state"].as_str().or(v["state"].as_str()) == Some("playing")
}

/// The player `p` plays with, when another one leads it.
fn leader(p: &Value) -> Option<&str> {
    [text(p, "synced_to"), text(p, "active_group")].into_iter().find(|l| !l.is_empty() && *l != text(p, "player_id"))
}

/// The queue a player plays: its own or that of its leader. None when it plays something else (its
/// line-in, an application that reaches it without Music Assistant).
fn queue_of<'a>(p: &'a Value, queues: &'a [Value]) -> Option<&'a Value> {
    let find = |id: &str| queues.iter().find(|q| !id.is_empty() && text(q, "queue_id") == id);
    let source = text(p, "active_source");
    match find(source) {
        Some(q) => Some(q),
        None if source.is_empty() || leader(p).is_some() => leader(p).and_then(find).or_else(|| find(text(p, "player_id"))),
        None => None,
    }
}

fn needed<'a>(params: &'a State, key: &str) -> Result<&'a str> {
    params.get(key).and_then(Value::as_str).filter(|v| !v.is_empty()).ok_or_else(|| Error::Invalid(format!("`{key}` is required")))
}

impl MusicAssistant {
    fn call(&self, command: &str, args: Value) -> Result<Value> {
        self.server.call(command, &args)
    }

    fn players(&self) -> Result<Vec<Value>> {
        match self.call("players/all", json!({}))? {
            Value::Array(all) => Ok(all.into_iter().filter(shown).collect()),
            _ => Err(Error::Invalid("not a Music Assistant server".into())),
        }
    }

    fn queues(&self) -> Result<Vec<Value>> {
        Ok(self.call("player_queues/all", json!({}))?.as_array().cloned().unwrap_or_default())
    }

    fn titles(&self, queue: &Value) -> Titles {
        let id = text(queue, "queue_id");
        // What changes when its titles do, or their order.
        let made_of = format!("{} {} {}", queue["items"], queue["shuffle_enabled"], text(&queue["next_item"], "queue_item_id"));
        if let Some((_, titles)) = self.titles.borrow().get(id).filter(|(m, _)| *m == made_of) {
            return titles.clone();
        }
        let titles = if queue["items"].as_i64().unwrap_or(0) == 0 {
            Titles::default()
        } else {
            match self.call("player_queues/items", json!({"queue_id": id, "limit": QUEUE_MAX, "offset": 0})) {
                Ok(v) => Titles { names: list(&v).map(|i| text(i, "name").to_string()).collect(), ids: list(&v).map(|i| text(i, "queue_item_id").to_string()).collect() },
                Err(e) => {
                    host::log("info", &format!("the queue {id} is not given: {e:?}"));
                    return Titles::default();
                }
            }
        };
        self.titles.borrow_mut().insert(id.to_string(), (made_of, titles.clone()));
        titles
    }

    /// The favourite playlists, radios and albums. Read again now and then.
    /// The kinds the server does not give keep those they had.
    fn load_favorites(&self) {
        let now = host::now();
        if self.favorites.borrow().as_ref().is_some_and(|(again, _)| now < *again) {
            return;
        }
        let mut known = self.favorites.take().map(|(_, f)| f).unwrap_or_default();
        let mut all: Vec<Favorite> = vec![];
        let (mut again, mut answers) = (now + FAVORITES_S, true);
        for kind in ["playlists", "radios", "albums"] {
            // A server that does not answer is not waited for three times.
            let found = if answers {
                self.call(&format!("music/{kind}/library_items"), json!({"favorite": true, "limit": FAVORITES_MAX, "offset": 0}))
            } else {
                Err(Error::Unreachable(String::new()))
            };
            let given: Vec<Favorite> = match found {
                Ok(v) => list(&v)
                    .map(|i| Favorite { kind, title: text(i, "name").to_string(), uri: text(i, "uri").to_string(), art: self.server.cover(i).unwrap_or_default() })
                    .collect(),
                Err(e) => {
                    if answers {
                        host::log("info", &format!("the favourite {kind} are not given: {e:?}"));
                    }
                    answers &= !matches!(e, Error::Unreachable(_));
                    again = now + FAVORITES_RETRY_S;
                    known.extract_if(.., |f| f.kind == kind).collect()
                }
            };
            for f in given {
                if !f.title.is_empty() && !f.uri.is_empty() && !all.iter().any(|o| o.title == f.title) {
                    all.push(f);
                }
            }
        }
        *self.favorites.borrow_mut() = Some((again, all));
    }

    fn state(&self, p: &Value, players: &[Value], queues: &[Value]) -> State {
        let mut s = State::new();
        let mut put = |k: &str, v: Value| {
            s.insert(k.into(), v);
        };
        let id = text(p, "player_id");
        let group = text(p, "type") == "group";
        let level = |k: &str| p[k].as_f64().map(|v| v.round().clamp(0.0, 100.0) as i64);
        put("playing", json!(playing(p)));
        put("volume", json!(level(if group { "group_volume" } else { "volume_level" }).or_else(|| level("volume_level")).unwrap_or(0)));
        if let Some(m) = p["volume_muted"].as_bool() {
            put("muted", json!(m));
        }
        let model = [text(&p["device_info"], "manufacturer"), text(&p["device_info"], "model")]
            .into_iter()
            .filter(|m| !m.is_empty() && !m.starts_with("Unknown"))
            .collect::<Vec<_>>()
            .join(" ");
        if !model.is_empty() {
            put("model", json!(model));
        }

        // What plays, as the player tells it (the title of a radio follows), then as its queue does.
        let queue = queue_of(p, queues);
        let current = &p["current_media"];
        let item = queue.map_or(&Value::Null, |q| &q["current_item"]);
        let media = &item["media_item"];
        let radio = text(media, "media_type") == "radio" || text(current, "media_type") == "radio";
        let first = |a: &str, b: String| if a.is_empty() { b } else { a.to_string() };
        let mut title = first(text(current, "title"), first(text(media, "name"), text(item, "name").to_string()));
        if radio {
            let station = first(text(media, "name"), text(item, "name").to_string());
            let on_air = text(&item["streamdetails"], "stream_title");
            if (title.is_empty() || title == station) && !on_air.is_empty() {
                title = on_air.to_string();
            }
            if !station.is_empty() {
                put("station", json!(station));
            }
        }
        if !title.is_empty() {
            put("title", json!(title));
            put("source", json!(if radio { "radio" } else { "music" }));
        }
        for (k, v) in [("artist", first(text(current, "artist"), artists(media))), ("album", first(text(current, "album"), text(&media["album"], "name").to_string()))] {
            if !v.is_empty() {
                put(k, json!(v));
            }
        }
        if let Some(a) = self.server.picture(text(current, "image_url")).or_else(|| self.server.cover(media)).or_else(|| self.server.cover(item)) {
            put("art", json!(a));
        }

        if let Some(q) = queue {
            put("shuffle", json!(q["shuffle_enabled"] == true));
            put("repeat", json!(q["repeat_mode"].as_str().filter(|m| matches!(*m, "all" | "one")).unwrap_or("off")));
            let duration = item["duration"].as_f64().or(current["duration"].as_f64()).filter(|d| *d >= 1.0 && !radio);
            if let (Some(of), Some(mut at)) = (duration, q["elapsed_time"].as_f64()) {
                // Told when it changes: since then, it went forward.
                if let Some(told) = q["elapsed_time_last_updated"].as_f64().filter(|_| playing(q)) {
                    at += (host::now() as f64 - told).clamp(0.0, of);
                }
                put("track_position", json!(at.clamp(0.0, of) as i64));
                put("track_duration", json!(of as i64));
            }
            let titles = self.titles(q);
            if !titles.names.is_empty() {
                if let Some(n) = q["current_index"].as_i64().filter(|n| (0..titles.names.len() as i64).contains(n)) {
                    put("track", json!(n + 1));
                }
                put("queue", json!(titles.names));
            }
        }

        if let Some((_, favorites)) = self.favorites.borrow().as_ref().filter(|(_, f)| !f.is_empty()) {
            put("favorites", json!(favorites.iter().map(|f| &f.title).collect::<Vec<_>>()));
            put("favorite_arts", json!(favorites.iter().map(|f| &f.art).collect::<Vec<_>>()));
            let from = |uri: &str| !uri.is_empty() && (text(media, "uri") == uri || queue.is_some_and(|q| list(&q["sources"]).any(|s| text(s, "uri") == uri)));
            if let Some(f) = favorites.iter().find(|f| from(&f.uri)) {
                put("favorite", json!(f.title));
            }
        }

        let head = |p: &Value| leader(p).unwrap_or(text(p, "player_id")).to_string();
        let with: Vec<String> =
            if group { vec![] } else { players.iter().filter(|o| text(o, "player_id") != id && text(o, "type") != "group" && head(o) == head(p)).map(name).collect() };
        put("grouped", json!(!with.is_empty()));
        if !with.is_empty() {
            put("group", json!(with.join(" + ")));
        }
        let can: Vec<&str> = list(&p["can_group_with"]).filter_map(Value::as_str).collect();
        // Given by their id, or by the instance that brings them: those of it that can be grouped.
        let fits = |o: &Value| can.contains(&text(o, "player_id")) || (can.contains(&text(o, "provider")) && list(&o["can_group_with"]).next().is_some());
        let others: Vec<String> = players.iter().filter(|o| text(o, "player_id") != id && o["available"] != false && head(o) != head(p) && fits(o)).map(name).collect();
        put("speakers", json!(others));
        s
    }

    /// The connection the events come on. Without it, the readings go on.
    fn listen(&self) {
        if let Some(s) = self.socket.get() {
            // A connection that ended refuses what is sent.
            if host::send(s, json!({"message_id": "alive", "command": "info"}).to_string().as_bytes()).is_ok() {
                return;
            }
            host::unsubscribe(s);
            self.socket.set(None);
        }
        let url = format!("{}/ws", self.server.base.replacen("http", "ws", 1));
        let opened = host::subscribe(&url).and_then(|s| {
            let hello = json!({"message_id": "auth", "command": "auth", "args": {"token": self.server.token.as_deref().unwrap_or_default()}}).to_string();
            host::send(s, hello.as_bytes()).inspect_err(|_| host::unsubscribe(s)).map(|()| s)
        });
        match opened {
            Ok(s) => self.socket.set(Some(s)),
            Err(e) => host::log("info", &format!("no WebSocket ({e:?}): readings only")),
        }
    }

    /// Plays `media` on a player: in the place of its queue, or at its end.
    fn play(&self, queue: &str, media: &str, option: &str) -> Result<()> {
        self.call("player_queues/play_media", json!({"queue_id": queue, "media": media, "option": option})).map(drop)
    }

    fn one(&self, reference: &str) -> Result<(Value, Vec<Value>)> {
        let players = self.players()?;
        let p = players.iter().find(|p| text(p, "player_id") == reference).cloned().ok_or_else(|| Error::Invalid("Music Assistant no longer has this speaker".into()))?;
        Ok((p, players))
    }

    fn act_player(&self, reference: &str, action: &str, params: &State) -> Result<()> {
        let id = json!(reference);
        let to_player = |command: &str| self.call(&format!("players/cmd/{command}"), json!({"player_id": id})).map(drop);
        match action {
            "set" => {
                let (volume, muted, play) =
                    (params.get("volume").and_then(Value::as_f64), params.get("muted").and_then(Value::as_bool), params.get("playing").and_then(Value::as_bool));
                if volume.is_none() && muted.is_none() && play.is_none() {
                    return Err(Error::Invalid("nothing to set".into()));
                }
                if let Some(v) = volume {
                    // A group sets each of its speakers.
                    let command = if text(&self.one(reference)?.0, "type") == "group" { "group_volume" } else { "volume_set" };
                    self.call(&format!("players/cmd/{command}"), json!({"player_id": id, "volume_level": v.clamp(0.0, 100.0).round() as i64}))?;
                }
                if let Some(m) = muted {
                    self.call("players/cmd/volume_mute", json!({"player_id": id, "muted": m}))?;
                }
                play.map_or(Ok(()), |on| to_player(if on { "play" } else { "pause" }))
            }
            "next" | "previous" => to_player(action),
            "leave" => to_player("ungroup"),
            "seek" => {
                let at = params.get("position").and_then(Value::as_i64).ok_or_else(|| Error::Invalid("`position` is required".into()))?;
                self.call("players/cmd/seek", json!({"player_id": id, "position": at.max(0)})).map(drop)
            }
            "join" => {
                let wanted = needed(params, "speaker")?;
                let (_, players) = self.one(reference)?;
                let target =
                    players.iter().find(|p| name(p) == wanted && text(p, "player_id") != reference).ok_or_else(|| Error::Invalid(format!("no other speaker « {wanted} »")))?;
                self.call("players/cmd/group", json!({"player_id": id, "target_player": leader(target).unwrap_or(text(target, "player_id"))})).map(drop)
            }
            _ => self.act_queue(reference, action, params),
        }
    }

    fn act_queue(&self, reference: &str, action: &str, params: &State) -> Result<()> {
        let (player, _) = self.one(reference)?;
        let queues = self.queues()?;
        let current = queue_of(&player, &queues);
        // One that plays something else takes its own queue back.
        let id = current.map_or(leader(&player).unwrap_or(reference), |q| text(q, "queue_id")).to_string();
        let send = |command: &str, more: Value| {
            let mut args = json!({"queue_id": id});
            if let (Some(a), Value::Object(m)) = (args.as_object_mut(), more) {
                a.extend(m);
            }
            self.call(&format!("player_queues/{command}"), args).map(drop)
        };
        // A title by its number, from 1: its id, as the queue is now.
        let number = |key: &str| params.get(key).and_then(Value::as_i64).filter(|n| *n >= 1).ok_or_else(|| Error::Invalid(format!("`{key}`: 1, 2…")));
        let item = |n: i64| -> Result<String> {
            self.titles.borrow_mut().remove(&id);
            let titles = current.map(|q| self.titles(q)).unwrap_or_default();
            titles.ids.get(n as usize - 1).cloned().ok_or_else(|| Error::Invalid(format!("no title {n} in the queue")))
        };
        match action {
            "play_favorite" => {
                let title = needed(params, "favorite")?;
                self.load_favorites();
                let find = || self.favorites.borrow().as_ref().and_then(|(_, f)| f.iter().find(|f| f.title == title).map(|f| f.uri.clone()));
                let uri = find().or_else(|| {
                    // Added since the last reading.
                    if let Some((again, _)) = self.favorites.borrow_mut().as_mut() {
                        *again = 0;
                    }
                    self.load_favorites();
                    find()
                });
                self.play(&id, &uri.ok_or_else(|| Error::Invalid(format!("no favourite « {title} »")))?, "replace")
            }
            "play_service" => self.play(&id, needed(params, "uri")?, "replace"),
            "play_url" => self.play(&id, needed(params, "url")?, "replace"),
            // At the end of the queue; played at once when nothing plays.
            "queue_url" => self.play(&id, needed(params, "url")?, if current.is_some_and(playing) { "add" } else { "play" }),
            "play_mode" => {
                let (shuffle, repeat) = (params.get("shuffle").and_then(Value::as_bool), params.get("repeat").and_then(Value::as_str));
                if shuffle.is_none() && repeat.is_none() {
                    return Err(Error::Invalid("nothing to set".into()));
                }
                if let Some(on) = shuffle {
                    send("shuffle", json!({"shuffle_enabled": on}))?;
                }
                repeat.map_or(Ok(()), |m| send("repeat", json!({"repeat_mode": m})))
            }
            "play_track" => send("play_index", json!({"index": number("track")? - 1})),
            "remove_track" => send("delete_item", json!({"item_id_or_index": item(number("track")?)?})),
            "move_track" => {
                let (from, to) = (number("track")?, number("to")?);
                // No shift means « next » there.
                if from == to {
                    return Ok(());
                }
                send("move_item", json!({"queue_item_id": item(from)?, "pos_shift": to - from}))
            }
            "clear_queue" => send("clear", json!({})),
            _ => Err(Error::Unsupported(format!("{reference}: media.player.{action}"))),
        }
    }
}

impl Driver for MusicAssistant {
    fn open(config: Value, secret: Option<Value>) -> Result<Self> {
        Ok(Self { server: Server::of(&config, secret.as_ref())?, favorites: RefCell::default(), titles: RefCell::default(), socket: Cell::default(), heard: RefCell::default() })
    }

    fn describe(&self) -> Result<Described> {
        let info = info(&self.server.base, TIMEOUT_MS).ok_or_else(|| Error::Unreachable("no Music Assistant at this address".into()))?;
        let mut devices = vec![device(LIBRARY, "media.catalog", &["media.catalog@1"], "Music Assistant")];
        devices.extend(self.players()?.iter().map(|p| device(text(p, "player_id"), "media.player", &["media.player@1"], name(p))));
        Ok(Described { model: "Music Assistant".into(), firmware: info["server_version"].as_str().map(str::to_string), identity: Some(identity(&info)), devices })
    }

    fn read(&self) -> Result<Vec<(String, State)>> {
        let players = self.players()?;
        let queues = self.queues()?;
        self.load_favorites();
        self.listen();
        let mut library = State::new();
        library.insert("plays_on".into(), json!("speaker"));
        library.insert("speakers".into(), json!(players.iter().filter(|p| p["available"] != false).map(name).collect::<Vec<_>>()));
        let mut out = vec![(LIBRARY.to_string(), library)];
        out.extend(players.iter().filter(|p| p["available"] != false).map(|p| (text(p, "player_id").to_string(), self.state(p, &players, &queues))));
        Ok(out)
    }

    fn act(&self, reference: &str, trait_name: &str, action: &str, params: &State) -> Result<()> {
        match (reference, trait_name, action) {
            (LIBRARY, "media.catalog", "play") => {
                let (uri, speaker) = (needed(params, "uri")?, needed(params, "speaker")?);
                let players = self.players()?;
                let player = players
                    .iter()
                    .find(|p| name(p) == speaker)
                    .ok_or_else(|| Error::Invalid(format!("« {speaker} » is not a speaker of Music Assistant: give it the same name here and there")))?;
                self.act_queue(text(player, "player_id"), "play_service", &State::from_iter([("uri".to_string(), json!(uri))]))?;
            }
            (_, "media.player", _) => self.act_player(reference, action, params)?,
            _ => return Err(Error::Unsupported(format!("{reference}: {trait_name}.{action}"))),
        }
        // Its order may have changed, which nothing else tells.
        self.titles.borrow_mut().clear();
        host::changed();
        Ok(())
    }

    fn on_message(&self, _subscription: u32, data: &[u8]) -> Result<()> {
        let Ok(m) = breezone_module_sdk::serde_json::from_slice::<Value>(data) else { return Ok(()) };
        let (event, d) = (text(&m, "event"), &m["data"]);
        let (keys, playing): (&[&str], &str) = match event {
            "player_added" | "player_removed" | "queue_added" | "queue_items_updated" => {
                self.titles.borrow_mut().remove(text(&m, "object_id"));
                host::changed();
                return Ok(());
            }
            "player_updated" => (
                &["playback_state", "state", "volume_level", "group_volume", "volume_muted", "available", "name", "synced_to", "active_group", "active_source"],
                text(&d["current_media"], "title"),
            ),
            "queue_updated" => (&["state", "current_index", "items", "shuffle_enabled", "repeat_mode"], text(&d["current_item"], "queue_item_id")),
            _ => return Ok(()),
        };
        let told = format!("{playing} {:?}", keys.iter().map(|k| &d[*k]).collect::<Vec<_>>());
        // The queue of a player has its id.
        let last = self.heard.borrow_mut().insert(format!("{event} {}", text(&m, "object_id")), told.clone());
        if last != Some(told) {
            host::changed();
        }
        Ok(())
    }

    fn browse(config: Value, secret: Option<Value>, path: &str, query: &str) -> Result<Value> {
        library::page(&Server::of(&config, secret.as_ref())?, path, query)
    }

    fn diagnostic(&self) -> Result<Value> {
        Ok(json!({"info": info(&self.server.base, TIMEOUT_MS), "players": self.call("players/all", json!({}))?, "queues": self.queues()?}))
    }

    fn close(&self) {
        if let Some(s) = self.socket.take() {
            host::unsubscribe(s);
        }
    }

    fn identify(host_: &str, announced: Option<&Value>) -> Option<Found> {
        let port = announced.and_then(|a| a["port"].as_u64()).and_then(|p| u16::try_from(p).ok()).filter(|p| *p > 0).unwrap_or(PORT);
        let info = info(&format!("http://{host_}:{port}"), 2500)?;
        let named = info["name"].as_str().map(str::trim).filter(|n| !n.is_empty() && *n != "Music Assistant");
        Some(Found {
            model: "Music Assistant".into(),
            note: named.map(|n| format!("« {n} »")),
            device_id: Some(identity(&info)),
            firmware: info["server_version"].as_str().map(str::to_string),
            // Its port is part of its address when it is not the usual one.
            host: (port != PORT).then(|| format!("{host_}:{port}")),
            ..Found::default()
        })
    }
}

/// What the server tells of itself, without a token.
fn info(base: &str, timeout_ms: u32) -> Option<Value> {
    let (status, v) = host::get_json(&format!("{base}/info"), timeout_ms).ok()?;
    (status == 200 && v["server_id"].is_string() && v["schema_version"].is_number()).then_some(v)
}

fn identity(info: &Value) -> String {
    format!("music-assistant-{}", text(info, "server_id"))
}

module!(MusicAssistant);

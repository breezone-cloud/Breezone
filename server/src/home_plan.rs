//! The plan of the home, for its 3D view: a land with its buildings, each with its floors, their
//! rooms, doors, windows and furniture; and the devices, placed with a height.
//!
//! The server keeps it and checks its shape; what it looks like is the clients' (a piece of
//! furniture or a look a client does not know is skipped by it).
//!
//! Lengths are in metres, angles in degrees, clockwise. On the land, `x` goes from the left and `y`
//! from the back; the points of a building are in its own frame, whose origin is at (`x`, `y`) on
//! the land, turned by `rot`.

use crate::error::{ApiError, ApiResult};
use serde::{Deserialize, Serialize};
use std::collections::HashSet;

pub const VERSION: u32 = 1;

const MAX_BUILDINGS: usize = 20;
const MAX_LEVELS: usize = 12;
const MAX_ROOMS: usize = 80;
const MAX_POINTS: usize = 80;
const MAX_OPENINGS: usize = 200;
const MAX_ITEMS: usize = 400;
const MAX_DEVICES: usize = 1000;
/// Further than any point of a home.
const FAR: f64 = 500.0;

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct Plan {
    pub version: u32,
    pub site: Site,
    #[serde(default)]
    pub buildings: Vec<Building>,
    #[serde(default)]
    pub devices: Vec<Placed>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct Site {
    /// From left to right.
    pub w: f64,
    /// From back to front.
    pub d: f64,
    /// Where the north is, from the back of the land.
    #[serde(default)]
    pub north: f64,
    #[serde(default)]
    pub items: Vec<Item>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct Building {
    pub id: String,
    pub name: String,
    pub x: f64,
    pub y: f64,
    #[serde(default)]
    pub rot: f64,
    #[serde(default)]
    pub roof: Roof,
    /// The floor on the ground, in `levels`.
    #[serde(default)]
    pub ground: usize,
    /// From the lowest to the highest.
    pub levels: Vec<Level>,
}

#[derive(Debug, Clone, Copy, Default, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum Roof {
    #[default]
    Flat,
    /// Two slopes.
    Gable,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct Level {
    pub id: String,
    pub name: String,
    /// From the floor to the ceiling.
    pub h: f64,
    /// How thick its floor is.
    pub slab: f64,
    #[serde(default)]
    pub rooms: Vec<Room>,
    #[serde(default)]
    pub openings: Vec<Opening>,
    #[serde(default)]
    pub items: Vec<Item>,
    /// The 3D model of this floor, in its frame (`api::home_models`): shown instead of the walls
    /// the rooms draw.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub model: Option<String>,
    /// The drawing its rooms are traced over, shown while they are.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub image: Option<Image>,
}

/// A picture of the plan of a floor (`api::home_models`), laid in the frame of its building.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct Image {
    pub id: String,
    /// Its middle.
    pub x: f64,
    pub y: f64,
    /// Its size, before it is turned.
    pub w: f64,
    pub d: f64,
    #[serde(default)]
    pub rot: f64,
    /// Mirrored, left to right, before it is turned.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub flip: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct Room {
    pub id: String,
    pub name: String,
    /// The room of Breezone it is.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub room_id: Option<i64>,
    pub poly: Vec<[f64; 2]>,
    /// Without walls nor ceiling: a terrace, a garden.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub out: bool,
    /// What its floor is made of ("wood", "tile"…), as the clients define them.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub floor: Option<String>,
    /// What is over its part the floor above does not cover.
    #[serde(default)]
    pub cover: Cover,
}

#[derive(Debug, Clone, Copy, Default, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum Cover {
    #[default]
    Roof,
    Terrace,
    Open,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct Opening {
    pub id: String,
    pub kind: OpeningKind,
    /// Of the wall it is in: "x" goes from left to right, "y" from back to front.
    pub axis: Axis,
    /// Where that wall is, on the other axis.
    pub at: f64,
    /// Where it starts along the wall, and how wide it is.
    pub from: f64,
    pub w: f64,
    /// A window down to the floor.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub full: bool,
    /// Its hinges are at the other end.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub hinge: bool,
    /// It opens to the other side.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub flip: bool,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum OpeningKind {
    Door,
    Window,
    Gate,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum Axis {
    X,
    Y,
}

/// A piece of furniture, a tree.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct Item {
    pub id: String,
    /// The model, as the clients name them.
    pub kind: String,
    pub x: f64,
    pub y: f64,
    #[serde(default)]
    pub rot: f64,
    /// Its width, height and depth over those of the model.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub scale: Option<[f64; 3]>,
}

/// Where a device is: on a floor of a building, or on the land.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct Placed {
    pub device_id: i64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub level: Option<String>,
    pub x: f64,
    pub y: f64,
    /// Over the floor.
    pub h: f64,
    #[serde(default)]
    pub rot: f64,
    /// What it looks like ("ceiling", "tv"…); none: guessed from the device.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub look: Option<String>,
}

fn refuse(what: &str) -> ApiError {
    ApiError::bad_request(format!("plan: {what}"))
}

/// An id, a model, a look: what the clients name themselves.
fn word(s: &str) -> bool {
    !s.is_empty() && s.len() <= 40 && s.chars().all(|c| c.is_ascii_alphanumeric() || c == '_' || c == '-')
}

fn within(v: f64, min: f64, max: f64) -> bool {
    // False for a NaN.
    v >= min && v <= max
}

/// The name of a 3D model or of an image: the SHA-256 of its file.
pub fn file_id(s: &str) -> bool {
    s.len() == 64 && s.bytes().all(|c| c.is_ascii_digit() || (b'a'..=b'f').contains(&c))
}

impl Plan {
    /// The 3D models its floors show.
    pub fn models(&self) -> HashSet<String> {
        self.buildings.iter().flat_map(|b| &b.levels).filter_map(|l| l.model.clone()).collect()
    }

    /// The images its rooms are traced over.
    pub fn images(&self) -> HashSet<String> {
        self.buildings.iter().flat_map(|b| &b.levels).filter_map(|l| l.image.as_ref()).map(|i| i.id.clone()).collect()
    }
}

struct Ids(HashSet<String>);

impl Ids {
    fn add(&mut self, id: &str) -> ApiResult<()> {
        if !word(id) {
            return Err(refuse("a wrong id"));
        }
        if !self.0.insert(id.to_string()) {
            return Err(refuse("an id used twice"));
        }
        Ok(())
    }
}

fn name(name: &mut String) -> ApiResult<()> {
    let kept: String = name.trim().chars().filter(|c| !c.is_control()).take(60).collect();
    if kept.is_empty() {
        return Err(refuse("a name is empty"));
    }
    *name = kept;
    Ok(())
}

fn place(x: f64, y: f64, rot: f64) -> ApiResult<()> {
    if within(x, -FAR, FAR) && within(y, -FAR, FAR) && within(rot, -360.0, 360.0) {
        Ok(())
    } else {
        Err(refuse("a position out of bounds"))
    }
}

fn items(list: &[Item], ids: &mut Ids) -> ApiResult<()> {
    if list.len() > MAX_ITEMS {
        return Err(refuse("too much furniture"));
    }
    for i in list {
        ids.add(&i.id)?;
        place(i.x, i.y, i.rot)?;
        if !word(&i.kind) {
            return Err(refuse("a wrong piece of furniture"));
        }
        if i.scale.is_some_and(|s| s.iter().any(|v| !within(*v, 0.01, 100.0))) {
            return Err(refuse("a wrong size of furniture"));
        }
    }
    Ok(())
}

fn level(l: &mut Level, ids: &mut Ids) -> ApiResult<()> {
    ids.add(&l.id)?;
    name(&mut l.name)?;
    if !within(l.h, 1.0, 20.0) || !within(l.slab, 0.0, 3.0) {
        return Err(refuse("a wrong height of a floor"));
    }
    if l.rooms.len() > MAX_ROOMS || l.openings.len() > MAX_OPENINGS {
        return Err(refuse("too many rooms or openings"));
    }
    if l.model.as_deref().is_some_and(|m| !file_id(m)) {
        return Err(refuse("a wrong 3D model"));
    }
    if let Some(i) = &l.image {
        place(i.x, i.y, i.rot)?;
        if !file_id(&i.id) || !within(i.w, 0.1, FAR) || !within(i.d, 0.1, FAR) {
            return Err(refuse("a wrong image of a floor"));
        }
    }
    for r in &mut l.rooms {
        ids.add(&r.id)?;
        name(&mut r.name)?;
        if !(3..=MAX_POINTS).contains(&r.poly.len()) || r.poly.iter().flatten().any(|v| !within(*v, -FAR, FAR)) {
            return Err(refuse("a wrong outline of a room"));
        }
        if r.floor.as_deref().is_some_and(|f| !word(f)) {
            return Err(refuse("a wrong floor covering"));
        }
    }
    for o in &l.openings {
        ids.add(&o.id)?;
        if !within(o.at, -FAR, FAR) || !within(o.from, -FAR, FAR) || !within(o.w, 0.1, 30.0) {
            return Err(refuse("a wrong opening"));
        }
    }
    items(&l.items, ids)
}

/// The plan as it is kept: its names tidied, or why it is refused.
pub fn validate(mut plan: Plan) -> ApiResult<Plan> {
    if plan.version != VERSION {
        return Err(refuse("unknown version"));
    }
    let (w, d) = (plan.site.w, plan.site.d);
    if !within(w, 1.0, FAR) || !within(d, 1.0, FAR) || !within(plan.site.north, -360.0, 360.0) {
        return Err(refuse("a wrong size of the land"));
    }
    if plan.buildings.len() > MAX_BUILDINGS || plan.devices.len() > MAX_DEVICES {
        return Err(refuse("too many buildings or devices"));
    }
    let mut ids = Ids(HashSet::new());
    items(&plan.site.items, &mut ids)?;
    let mut levels = HashSet::new();
    for b in &mut plan.buildings {
        ids.add(&b.id)?;
        name(&mut b.name)?;
        place(b.x, b.y, b.rot)?;
        if b.levels.is_empty() || b.levels.len() > MAX_LEVELS || b.ground >= b.levels.len() {
            return Err(refuse("wrong floors of a building"));
        }
        for l in &mut b.levels {
            level(l, &mut ids)?;
            levels.insert(l.id.clone());
        }
    }
    let mut placed = HashSet::new();
    for p in &plan.devices {
        place(p.x, p.y, p.rot)?;
        if !within(p.h, 0.0, 50.0) {
            return Err(refuse("a wrong height of a device"));
        }
        if !placed.insert(p.device_id) {
            return Err(refuse("a device placed twice"));
        }
        if p.level.as_ref().is_some_and(|l| !levels.contains(l)) {
            return Err(refuse("a device on an unknown floor"));
        }
        if p.look.as_deref().is_some_and(|l| !word(l)) {
            return Err(refuse("a wrong look of a device"));
        }
    }
    Ok(plan)
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::{json, Value};

    fn house() -> Value {
        json!({
            "version": 1,
            "site": {"w": 30, "d": 20, "north": 25, "items": [{"id": "t1", "kind": "tree", "x": 3, "y": 3}]},
            "buildings": [{"id": "b1", "name": " Maison ", "x": 8, "y": 6, "rot": -10, "ground": 0, "levels": [{
                "id": "l1", "name": "Rez-de-chaussée", "h": 2.5, "slab": 0.2,
                "rooms": [{"id": "r1", "name": "Salon", "poly": [[0, 0], [6, 0], [6, 5], [0, 5]]}],
                "openings": [{"id": "o1", "kind": "door", "axis": "x", "at": 5, "from": 1, "w": 0.9}],
                "items": [{"id": "i1", "kind": "sofa", "x": 2, "y": 2, "rot": 90, "scale": [1, 1, 1.2]}],
                "model": "ab".repeat(32),
                "image": {"id": "cd".repeat(32), "x": 3, "y": 2.5, "w": 8, "d": 6, "rot": 90, "flip": true}
            }]}],
            "devices": [{"device_id": 7, "level": "l1", "x": 3, "y": 2, "h": 2.4}, {"device_id": 8, "x": 1, "y": 1, "h": 0}]
        })
    }

    fn check(plan: Value) -> bool {
        serde_json::from_value::<Plan>(plan).is_ok_and(|p| validate(p).is_ok())
    }

    #[test]
    fn a_plan_is_kept_with_its_names_tidied() {
        let plan = validate(serde_json::from_value(house()).unwrap()).unwrap();
        assert_eq!(plan.buildings[0].name, "Maison");
        assert_eq!(plan.buildings[0].levels[0].rooms[0].cover, Cover::Roof);
        // Read again as written.
        assert_eq!(serde_json::from_str::<Plan>(&serde_json::to_string(&plan).unwrap()).unwrap(), plan);
    }

    #[test]
    fn a_wrong_plan_is_refused() {
        assert!(check(house()));
        let wrong: &[(&str, Value)] = &[
            ("/version", json!(2)),
            ("/site/w", json!(0)),
            ("/site/items/0/kind", json!("<svg>")),
            ("/site/items/0/id", json!("r1")),
            ("/buildings/0/name", json!("  ")),
            ("/buildings/0/ground", json!(1)),
            ("/buildings/0/levels", json!([])),
            ("/buildings/0/levels/0/h", json!(0.2)),
            ("/buildings/0/levels/0/rooms/0/poly", json!([[0, 0], [1, 1]])),
            ("/buildings/0/levels/0/rooms/0/poly/0/0", json!(1e9)),
            ("/buildings/0/levels/0/openings/0/kind", json!("hole")),
            ("/buildings/0/levels/0/openings/0/w", json!(0)),
            ("/buildings/0/levels/0/items/0/scale", json!([1, 0, 1])),
            ("/buildings/0/levels/0/model", json!("../../breezone.db")),
            ("/buildings/0/levels/0/image/id", json!("../../breezone.db")),
            ("/buildings/0/levels/0/image/w", json!(0)),
            ("/buildings/0/levels/0/image/x", json!(1e9)),
            ("/devices/0/level", json!("elsewhere")),
            ("/devices/0/h", json!(-1)),
            ("/devices/1/device_id", json!(7)),
        ];
        for (path, value) in wrong {
            let mut plan = house();
            *plan.pointer_mut(path).unwrap() = value.clone();
            assert!(!check(plan), "{path} = {value}");
        }
    }
}

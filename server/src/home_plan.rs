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
    /// What that model was made with, once its walls are changed: the clients draw it again where
    /// the rooms and the openings differ.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub built: Option<Built>,
    /// The drawing its rooms are traced over, shown while they are.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub image: Option<Image>,
}

/// The outlines and the openings of an imported floor, as its file has them.
#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq)]
pub struct Built {
    #[serde(default)]
    pub rooms: Vec<Vec<[f64; 2]>>,
    #[serde(default)]
    pub openings: Vec<Opening>,
    /// What was rubbed out of the model, down to its floor: `x0`, `y0`, `x1`, `y1`.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub erased: Vec<[f64; 4]>,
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
    /// A door that slides into its wall.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub slide: bool,
    /// Measured in a 3D model: from which height to which one it goes.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub sill: Option<f64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub top: Option<f64>,
    /// How far it is from the line of its wall, on the other axis.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub off: Option<f64>,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum OpeningKind {
    Door,
    Window,
    Gate,
    /// No wall at all there, from the floor to the ceiling.
    Gap,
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
    /// The device whose state it shows: a car and its charger, a lamp of an imported floor.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub device_id: Option<i64>,
    /// Where the light of this lamp goes ("down", "up"); none: all around.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub aim: Option<String>,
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
    /// Where its air or its light goes ("down", "left"…); none: as its look does by itself.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub aim: Option<String>,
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

    pub fn rooms(&self) -> impl Iterator<Item = &Room> {
        self.buildings.iter().flat_map(|b| &b.levels).flat_map(|l| &l.rooms)
    }

    /// The furniture and the trees, of the land and of every floor.
    pub fn items(&self) -> impl Iterator<Item = &Item> {
        self.site.items.iter().chain(self.buildings.iter().flat_map(|b| &b.levels).flat_map(|l| &l.items))
    }

    pub fn items_mut(&mut self) -> impl Iterator<Item = &mut Item> {
        self.site.items.iter_mut().chain(self.buildings.iter_mut().flat_map(|b| &mut b.levels).flat_map(|l| &mut l.items))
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
        if i.aim.as_deref().is_some_and(|a| !word(a)) {
            return Err(refuse("a wrong aim of a lamp"));
        }
    }
    Ok(())
}

fn outline(poly: &[[f64; 2]]) -> ApiResult<()> {
    if !(3..=MAX_POINTS).contains(&poly.len()) || poly.iter().flatten().any(|v| !within(*v, -FAR, FAR)) {
        return Err(refuse("a wrong outline of a room"));
    }
    Ok(())
}

fn opening(o: &Opening) -> ApiResult<()> {
    let wrong = |v: Option<f64>, min: f64, max: f64| v.is_some_and(|v| !within(v, min, max));
    if !within(o.at, -FAR, FAR)
        || !within(o.from, -FAR, FAR)
        || !within(o.w, 0.1, if o.kind == OpeningKind::Gap { FAR } else { 30.0 })
        || wrong(o.sill, 0.0, 20.0)
        || wrong(o.top, o.sill.unwrap_or(0.0), 20.0)
        || wrong(o.off, -5.0, 5.0)
    {
        return Err(refuse("a wrong opening"));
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
        outline(&r.poly)?;
        if r.floor.as_deref().is_some_and(|f| !word(f)) {
            return Err(refuse("a wrong floor covering"));
        }
    }
    for o in &l.openings {
        ids.add(&o.id)?;
        opening(o)?;
    }
    if let Some(b) = &l.built {
        if b.rooms.len() > MAX_ROOMS || b.openings.len() > MAX_OPENINGS || b.erased.len() > MAX_OPENINGS {
            return Err(refuse("too many rooms or openings"));
        }
        if b.erased.iter().any(|[x0, y0, x1, y1]| !within(*x0, -FAR, *x1) || !within(*y0, -FAR, *y1) || !within(*x1, -FAR, FAR) || !within(*y1, -FAR, FAR)) {
            return Err(refuse("a wrong part of a 3D model"));
        }
        b.rooms.iter().try_for_each(|r| outline(r))?;
        // The same ones as those of the floor: their ids are not their own.
        for o in &b.openings {
            if !word(&o.id) {
                return Err(refuse("a wrong id"));
            }
            opening(o)?;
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
        if p.aim.as_deref().is_some_and(|a| !word(a)) {
            return Err(refuse("a wrong aim of a device"));
        }
    }
    Ok(plan)
}

/// Something the sender of a proposed plan is not sure of.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct Note {
    pub text: String,
    /// The placed device it is about.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub device_id: Option<i64>,
    /// The room of the plan it is about.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub room: Option<String>,
}

const MAX_NOTES: usize = 50;

/// The notes as they are kept, or why they are refused.
pub fn validate_notes(notes: Vec<Note>, plan: &Plan) -> ApiResult<Vec<Note>> {
    if notes.len() > MAX_NOTES {
        return Err(refuse("too many notes"));
    }
    let rooms: HashSet<&str> = plan.rooms().map(|r| r.id.as_str()).collect();
    notes
        .into_iter()
        .map(|mut n| {
            n.text = n.text.trim().chars().filter(|c| !c.is_control()).take(300).collect();
            if n.text.is_empty() {
                return Err(refuse("a note is empty"));
            }
            if n.device_id.is_some_and(|d| !plan.devices.iter().any(|p| p.device_id == d)) {
                return Err(refuse("a note about a device that is not placed"));
            }
            if n.room.as_deref().is_some_and(|r| !rooms.contains(r)) {
                return Err(refuse("a note about an unknown room of the plan"));
            }
            Ok(n)
        })
        .collect()
}

fn centimetres(v: &mut f64) {
    *v = (*v * 100.0).round() / 100.0;
}

/// The rooms and the openings to the centimetre: the clients look for an opening on the very line
/// of its wall.
pub fn rounded(mut plan: Plan) -> Plan {
    for l in plan.buildings.iter_mut().flat_map(|b| &mut b.levels) {
        l.rooms.iter_mut().flat_map(|r| &mut r.poly).flatten().for_each(centimetres);
        l.openings.iter_mut().flat_map(|o| [&mut o.at, &mut o.from, &mut o.w]).for_each(centimetres);
    }
    plan
}

fn edges(poly: &[[f64; 2]]) -> impl Iterator<Item = ([f64; 2], [f64; 2])> + '_ {
    poly.iter().enumerate().map(|(i, p)| (*p, poly[(i + 1) % poly.len()]))
}

fn inside(poly: &[[f64; 2]], x: f64, y: f64) -> bool {
    edges(poly).filter(|(a, b)| (a[1] > y) != (b[1] > y) && x < (b[0] - a[0]) * (y - a[1]) / (b[1] - a[1]) + a[0]).count() % 2 == 1
}

/// The square metres two rooms share, roughly.
fn shared(a: &Room, b: &Room) -> f64 {
    const STEPS: u32 = 16;
    let span = |r: &Room, k: usize| r.poly.iter().fold((f64::MAX, f64::MIN), |(lo, hi), p| (lo.min(p[k]), hi.max(p[k])));
    let common = |k: usize| (span(a, k).0.max(span(b, k).0), span(a, k).1.min(span(b, k).1));
    let ((x0, x1), (y0, y1)) = (common(0), common(1));
    if x1 <= x0 || y1 <= y0 {
        return 0.0;
    }
    let at = |from: f64, to: f64, i: u32| from + (to - from) * (f64::from(i) + 0.5) / f64::from(STEPS);
    let hits = (0..STEPS * STEPS)
        .filter(|i| {
            let (x, y) = (at(x0, x1, i % STEPS), at(y0, y1, i / STEPS));
            inside(&a.poly, x, y) && inside(&b.poly, x, y)
        })
        .count();
    (x1 - x0) * (y1 - y0) * hits as f64 / f64::from(STEPS * STEPS)
}

/// The opening is in a wall, all along.
fn in_a_wall(rooms: &[Room], o: &Opening) -> bool {
    const NEAR: f64 = 0.006;
    let (along, across) = if o.axis == Axis::X { (0, 1) } else { (1, 0) };
    let mut runs: Vec<(f64, f64)> = rooms
        .iter()
        .filter(|r| !r.out)
        .flat_map(|r| edges(&r.poly))
        .filter(|(a, b)| (a[across] - o.at).abs() < NEAR && (b[across] - o.at).abs() < NEAR)
        .map(|(a, b)| (a[along].min(b[along]), a[along].max(b[along])))
        .collect();
    runs.sort_by(|a, b| a.0.total_cmp(&b.0));
    let end = runs.into_iter().fold(o.from, |end, (a, b)| if a <= end + NEAR { end.max(b) } else { end });
    end >= o.from + o.w - NEAR
}

/// What is likely wrong in a plan that is accepted all the same, told to who sends it.
pub fn doubtful(plan: &Plan) -> Vec<String> {
    let mut out = vec![];
    for l in plan.buildings.iter().flat_map(|b| &b.levels) {
        let indoors: Vec<&Room> = l.rooms.iter().filter(|r| !r.out).collect();
        for (i, a) in indoors.iter().enumerate() {
            for b in &indoors[i + 1..] {
                let area = shared(a, b);
                if area > 0.1 {
                    out.push(format!("floor {}: the rooms {} and {} overlap by about {area:.1} m²", l.id, a.id, b.id));
                }
            }
        }
        for o in l.openings.iter().filter(|o| !in_a_wall(&l.rooms, o)) {
            out.push(format!("floor {}: the opening {} is not in a wall all along, it will not be shown", l.id, o.id));
        }
    }
    out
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
                "openings": [{"id": "o1", "kind": "window", "axis": "x", "at": 5, "from": 1, "w": 0.9, "sill": 0.9, "top": 2.1, "off": 0.15}, {"id": "o2", "kind": "door", "axis": "y", "at": 6, "from": 1, "w": 0.9, "slide": true}],
                "items": [{"id": "i1", "kind": "sofa", "x": 2, "y": 2, "rot": 90, "scale": [1, 1, 1.2], "device_id": 9, "aim": "down"}],
                "model": "ab".repeat(32),
                "built": {"rooms": [[[0, 0], [6, 0], [6, 4], [0, 4]]], "openings": [{"id": "o1", "kind": "window", "axis": "x", "at": 4, "from": 1, "w": 0.9}], "erased": [[1, 1, 2, 1.5]]},
                "image": {"id": "cd".repeat(32), "x": 3, "y": 2.5, "w": 8, "d": 6, "rot": 90, "flip": true}
            }]}],
            "devices": [{"device_id": 7, "level": "l1", "x": 3, "y": 2, "h": 2.4, "look": "ac", "aim": "down"}, {"device_id": 8, "x": 1, "y": 1, "h": 0}]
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
    fn a_wall_may_not_be_built() {
        let mut plan = house();
        let gap = |w: f64| json!([{"id": "g", "kind": "gap", "axis": "x", "at": 0, "from": 0, "w": w}]);
        plan["buildings"][0]["levels"][0]["openings"] = gap(45.0);
        assert!(check(plan.clone()));
        plan["buildings"][0]["levels"][0]["openings"] = gap(0.0);
        assert!(!check(plan));
    }

    #[test]
    fn what_is_likely_wrong_is_told() {
        let with = |rooms: Value, openings: Value| {
            let mut plan = house();
            plan["buildings"][0]["levels"][0]["rooms"] = rooms;
            plan["buildings"][0]["levels"][0]["openings"] = openings;
            doubtful(&rounded(serde_json::from_value(plan).unwrap()))
        };
        let side = |to: f64| json!([{"id": "a", "name": "A", "poly": [[0, 0], [4, 0], [4, 3.333], [0, 3.333]]}, {"id": "b", "name": "B", "poly": [[to, 0], [8, 0], [8, 3.3333], [to, 3.3333]]}]);
        // Along the walls of two rooms, given to the millimetre.
        let across = json!([{"id": "o", "kind": "window", "axis": "x", "at": 3.331, "from": 3, "w": 2}]);
        assert_eq!(with(side(4.0), across.clone()), Vec::<String>::new());
        let told = with(side(3.8), across);
        assert!(told.len() == 1 && told[0].contains("a and b overlap by about 0.7"), "{told:?}");
        for (axis, at, from) in [("x", 2.0, 1.0), ("x", 0.0, 7.0), ("y", 4.0, -1.0)] {
            let told = with(side(4.0), json!([{"id": "o", "kind": "door", "axis": axis, "at": at, "from": from, "w": 1.5}]));
            assert!(told.len() == 1 && told[0].contains("opening o"), "{axis} {at}: {told:?}");
        }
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
            ("/buildings/0/levels/0/built/rooms/0", json!([[0, 0], [1, 1]])),
            ("/buildings/0/levels/0/built/openings/0/w", json!(0)),
            ("/buildings/0/levels/0/built/erased/0/0", json!(3)),
            ("/buildings/0/levels/0/openings/0/kind", json!("hole")),
            ("/buildings/0/levels/0/openings/0/w", json!(0)),
            ("/buildings/0/levels/0/openings/0/sill", json!(-1)),
            ("/buildings/0/levels/0/openings/0/top", json!(0.5)),
            ("/buildings/0/levels/0/items/0/scale", json!([1, 0, 1])),
            ("/buildings/0/levels/0/model", json!("../../breezone.db")),
            ("/buildings/0/levels/0/image/id", json!("../../breezone.db")),
            ("/buildings/0/levels/0/image/w", json!(0)),
            ("/buildings/0/levels/0/image/x", json!(1e9)),
            ("/devices/0/level", json!("elsewhere")),
            ("/devices/0/h", json!(-1)),
            ("/devices/0/aim", json!("to the left")),
            ("/buildings/0/levels/0/items/0/aim", json!("to the floor")),
            ("/devices/1/device_id", json!(7)),
        ];
        for (path, value) in wrong {
            let mut plan = house();
            *plan.pointer_mut(path).unwrap() = value.clone();
            assert!(!check(plan), "{path} = {value}");
        }
    }
}

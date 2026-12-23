//! Which device of the other box a device just added is, to put it in its room under the name its
//! user gave it. A module only tells its devices once its hardware answers: what is known of them
//! waits until then (see `api::moving`). No secret is in it.

use serde::{Deserialize, Serialize};

use super::model::Device;

/// A device of the other box, as an import waits for it.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Wanted {
    /// Its id in the box.
    #[serde(default)]
    pub device: String,
    pub name: String,
    /// Its user chose this name.
    pub named: bool,
    /// Its room in Breezone.
    pub room: Option<i64>,
    /// What identifies it: MAC addresses, serial numbers.
    pub ids: Vec<String>,
}

impl Wanted {
    pub fn new(d: &Device, room: Option<i64>) -> Self {
        let mut ids: Vec<String> = d.identifiers.iter().chain(&d.connections).map(|(_, id)| normal(id)).filter(|id| id.len() >= MIN_ID).collect();
        ids.sort_unstable();
        ids.dedup();
        Wanted { device: d.id.clone(), name: d.name.clone(), named: d.named, room, ids }
    }

    /// Whether this reference of a device is one of its ids.
    pub fn is_reference(&self, reference: &str) -> bool {
        let reference = normal(reference);
        self.ids.iter().any(|id| reference.contains(id.as_str()) || (reference.len() >= MIN_ID && id.contains(&reference)))
    }
}

/// A device a source of Breezone gives.
#[derive(Debug, Clone, PartialEq)]
pub struct Given {
    pub reference: String,
    pub name: Option<String>,
}

/// Where to put a device, and its name when its user had chosen one.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Place {
    /// The device of the box it is, by its id there.
    pub device: Option<String>,
    pub room: Option<i64>,
    pub name: Option<String>,
}

/// Shorter, an id could be found by chance in another (a channel, a number).
const MIN_ID: usize = 6;

pub fn normal(id: &str) -> String {
    id.chars().filter(char::is_ascii_alphanumeric).map(|c| c.to_ascii_lowercase()).collect()
}

pub fn same_name(a: &str, b: &str) -> bool {
    a.trim().to_lowercase() == b.trim().to_lowercase()
}

/// The place of each device given, in their order. A device is the wanted one whose id is in its
/// reference, else the only one of its name, else the only one there is (all its channels are then that one); those of a source whose
/// devices were all in a single room go there too. A device not recognised stays without a room:
/// never a guess.
pub fn places(given: &[Given], wanted: &[Wanted]) -> Vec<Place> {
    let only_room = match wanted {
        [first, rest @ ..] if rest.iter().all(|w| w.room == first.room) => first.room,
        _ => None,
    };
    let found: Vec<Option<usize>> = given
        .iter()
        .map(|g| {
            let by_id = |w: &Wanted| w.is_reference(&g.reference);
            let by_name = |w: &Wanted| g.name.as_deref().is_some_and(|n| same_name(n, &w.name));
            sole(wanted, by_id).or_else(|| sole(wanted, by_name)).or((wanted.len() == 1).then_some(0))
        })
        .collect();
    given
        .iter()
        .zip(&found)
        .map(|(g, i)| match i.map(|i| &wanted[i]) {
            Some(w) => {
                // Several devices here for one there (the two channels of a relay): its name would
                // be on both.
                let alone = found.iter().filter(|f| *f == i).count() == 1;
                let name = (w.named && alone && !g.name.as_deref().is_some_and(|n| same_name(n, &w.name))).then(|| w.name.clone());
                Place { device: Some(w.device.clone()), room: w.room, name }
            }
            None => Place { device: None, room: only_room, name: None },
        })
        .collect()
}

/// The only one that fits.
fn sole(wanted: &[Wanted], fits: impl Fn(&Wanted) -> bool) -> Option<usize> {
    let mut all = wanted.iter().enumerate().filter(|(_, w)| fits(w)).map(|(i, _)| i);
    all.next().filter(|_| all.next().is_none())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn wanted(name: &str, named: bool, room: Option<i64>, ids: &[&str]) -> Wanted {
        Wanted { device: name.into(), name: name.into(), named, room, ids: ids.iter().map(|i| normal(i)).collect() }
    }

    fn given(reference: &str, name: &str) -> Given {
        Given { reference: reference.into(), name: Some(name.into()) }
    }

    fn place(device: &str, room: Option<i64>, name: Option<&str>) -> Place {
        Place { device: Some(device.into()).filter(|d: &String| !d.is_empty()), room, name: name.map(str::to_string) }
    }

    #[test]
    fn a_device_is_found_by_its_id_then_its_name() {
        let w = [wanted("Lampe", true, Some(1), &["00:17:88:01:02:03"]), wanted("Bureau", false, Some(2), &[]), wanted("Autre", false, Some(3), &[])];
        let g = [given("light/001788010203-0b", "Hue 1"), given("x1", "bureau "), given("x2", "Inconnue")];
        assert_eq!(places(&g, &w), [place("Lampe", Some(1), Some("Lampe")), place("Bureau", Some(2), None), Place::default()]);
    }

    #[test]
    fn two_of_the_same_name_are_not_guessed() {
        let w = [wanted("Lampe", false, Some(1), &[]), wanted("Lampe", false, Some(2), &[])];
        assert_eq!(places(&[given("a", "Lampe")], &w), [Place::default()]);
    }

    #[test]
    fn a_single_device_is_the_single_one() {
        let w = [wanted("Prise du garage", true, Some(4), &[])];
        assert_eq!(places(&[given("0", "Shelly Plug")], &w), [place("Prise du garage", Some(4), Some("Prise du garage"))]);
        // Its two channels go to its room, each with its own name.
        assert_eq!(places(&[given("0", "Voie 1"), given("1", "Voie 2")], &w), [place("Prise du garage", Some(4), None), place("Prise du garage", Some(4), None)]);
    }

    #[test]
    fn a_shared_room_needs_every_device_in_it() {
        let w = [wanted("Pont", false, Some(5), &[]), wanted("Lampe", false, None, &[])];
        assert_eq!(places(&[given("a", "X"), given("b", "Y")], &w), [Place::default(), Place::default()]);
        assert_eq!(places(&[given("a", "X")], &[]), [Place::default()]);
    }
}

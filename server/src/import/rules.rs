//! The scenes and the automations of another box, once understood: what they do, without yet knowing
//! which device here each one drives. A module only tells its devices once its hardware answers, so
//! they wait in this form (see `api::moving`), then become a routine or an automation of Breezone.
//! Nothing is guessed: a device that cannot be told from another is a reason, never a choice. Only
//! what was understood is kept: neither the text of the box nor a secret.

use std::collections::{HashMap, HashSet};

use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};

use super::place::{self, Wanted};
use crate::automations::{Condition, Match, Measure, Op, RunMode, Step, Trigger};
use crate::commands::DeviceCommand;
use crate::devices::DeviceView;
use crate::i18n::Text;
use crate::routines::{DeviceAction, RoutineAction};
use crate::traits::Label;

pub fn label(t: &Text) -> Label {
    Label { fr: t.fr.clone(), en: t.en.clone(), es: t.es.clone() }
}

/// What could not be taken over, and why.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Note {
    pub name: String,
    pub reason: Label,
}

/// Something of a device of the box: its switch, its temperature.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Thing {
    /// The id of the device in the box.
    pub device: String,
    /// What it is called there.
    pub name: String,
    /// The device has nothing else of the same kind: no need to tell which one.
    pub alone: bool,
    /// Otherwise, what tells it from the others: its names…
    pub names: Vec<String>,
    /// …and its id for its integration.
    pub id: String,
}

/// An action of a trait: the first of a list the device has is the one done.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Way {
    #[serde(rename = "trait")]
    pub trait_name: String,
    pub action: String,
    #[serde(default)]
    pub params: Map<String, Value>,
}

/// What is read of a device; again the first its device has.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Sign {
    #[serde(rename = "trait")]
    pub trait_name: String,
    pub field: String,
    pub is: Is,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Is {
    Value(Value),
    Above(f64),
    Below(f64),
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum When {
    /// Nothing of a device: as it will be stored.
    Fixed(Trigger),
    Holds {
        thing: Thing,
        signs: Vec<Sign>,
        for_minutes: i64,
    },
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum If {
    Fixed(Condition),
    Holds { thing: Thing, signs: Vec<Sign> },
    All(Vec<If>),
    Any(Vec<If>),
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Do {
    Fixed(Step),
    Drive {
        thing: Thing,
        ways: Vec<Way>,
    },
    /// A scene of the box, by its id there.
    Scene {
        id: String,
        name: String,
    },
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Rule {
    pub when: Vec<When>,
    pub joined: Match,
    pub conditions: Vec<If>,
    pub steps: Vec<Do>,
    /// What is done instead when the conditions are not met.
    #[serde(default)]
    pub otherwise: Vec<Do>,
    pub mode: RunMode,
}

impl Rule {
    /// The devices of the box it speaks of.
    pub fn devices(&self) -> HashSet<&str> {
        fn of<'a>(i: &'a If, out: &mut HashSet<&'a str>) {
            match i {
                If::Fixed(_) => {}
                If::Holds { thing, .. } => {
                    out.insert(&thing.device);
                }
                If::All(l) | If::Any(l) => l.iter().for_each(|i| of(i, out)),
            }
        }
        let mut out = drives(&self.steps);
        out.extend(drives(&self.otherwise));
        out.extend(self.when.iter().filter_map(|w| if let When::Holds { thing, .. } = w { Some(thing.device.as_str()) } else { None }));
        self.conditions.iter().for_each(|i| of(i, &mut out));
        out
    }
}

pub fn drives(steps: &[Do]) -> HashSet<&str> {
    steps.iter().filter_map(|s| if let Do::Drive { thing, .. } = s { Some(thing.device.as_str()) } else { None }).collect()
}

/// Joins conditions as Breezone holds them, a group within none: `None` when they are deeper.
pub fn shape(tree: If) -> Option<(Match, Vec<If>)> {
    fn flat(i: If) -> If {
        let (all, list) = match i {
            If::All(l) => (true, l),
            If::Any(l) => (false, l),
            other => return other,
        };
        let mut out = vec![];
        for i in list.into_iter().map(flat) {
            match i {
                If::All(l) if all => out.extend(l),
                If::Any(l) if !all => out.extend(l),
                other => out.push(other),
            }
        }
        if out.len() == 1 {
            return out.remove(0);
        }
        if all {
            If::All(out)
        } else {
            If::Any(out)
        }
    }
    let leaf = |i: &If| !matches!(i, If::All(_) | If::Any(_));
    let (joined, list) = match flat(tree) {
        If::All(l) => (Match::All, l),
        If::Any(l) => (Match::Any, l),
        one => (Match::All, vec![one]),
    };
    let shallow = list.iter().all(|i| match i {
        If::All(l) | If::Any(l) => l.iter().all(leaf),
        _ => true,
    });
    shallow.then_some((joined, list))
}

/// Why something is not there yet, or never will be.
#[derive(Debug, Clone, PartialEq)]
pub enum Miss {
    /// Its device has not come.
    Absent(String),
    /// Its device is there, and does not do that (or two do it, and nothing tells which).
    Unfit(Text),
    Never(Text),
}

/// A device of Breezone, for what is looked for here.
pub struct Mine<'a> {
    pub view: &'a DeviceView,
    /// Its reference, that of its source left out.
    pub reference: String,
    /// The name its source gives it.
    pub given: Option<String>,
}

/// What this home has: only the devices of this server, never those another one shares.
pub struct Here<'a> {
    pub devices: &'a [Mine<'a>],
    /// The devices here of each device of the box, as they were put in their rooms.
    pub links: &'a HashMap<String, Vec<i64>>,
    pub known: &'a [Wanted],
    /// The routine of each scene of the box already taken.
    pub routines: &'a HashMap<String, i64>,
    /// The scenes still waiting.
    pub coming: &'a HashSet<String>,
}

fn tail(reference: &str) -> String {
    reference.rsplit(['/', ':', '-', '_', '.', '#']).next().map(place::normal).unwrap_or_default()
}

impl Here<'_> {
    /// Those a device of the box is here. One added by hand, or paired again since, is found by its
    /// id, else by its name when it is the only one to have it.
    fn of(&self, device: &str) -> Vec<&Mine<'_>> {
        if let Some(ids) = self.links.get(device) {
            let found: Vec<_> = self.devices.iter().filter(|m| ids.contains(&m.view.id)).collect();
            if !found.is_empty() {
                return found;
            }
        }
        let Some(w) = self.known.iter().find(|w| w.device == device) else { return vec![] };
        let free = || self.devices.iter().filter(|m| !self.links.values().any(|ids| ids.contains(&m.view.id)));
        let by_id: Vec<_> = free().filter(|m| w.is_reference(&m.reference)).collect();
        if !by_id.is_empty() {
            let source = by_id[0].view.source_id;
            return if by_id.iter().all(|m| m.view.source_id == source) { by_id } else { vec![] };
        }
        let namesakes = self.known.iter().filter(|o| place::same_name(&o.name, &w.name)).count();
        let by_name: Vec<_> = free().filter(|m| place::same_name(&m.view.name, &w.name)).collect();
        if by_name.len() == 1 && namesakes == 1 {
            by_name
        } else {
            vec![]
        }
    }

    /// The device here for `thing`, and which of `traits` it is used by.
    fn find(&self, thing: &Thing, traits: &[&str]) -> Result<(&DeviceView, usize), Miss> {
        let all = self.of(&thing.device);
        if all.is_empty() {
            return Err(Miss::Absent(thing.name.clone()));
        }
        let fit: Vec<(&Mine<'_>, usize)> = all.iter().filter_map(|m| traits.iter().position(|t| m.view.trait_version(t).is_some()).map(|n| (*m, n))).collect();
        if fit.is_empty() {
            return Err(Miss::Unfit(crate::text!(
                "« {0} » ne sait pas faire cela dans Breezone",
                "“{0}” cannot do this in Breezone",
                "«{0}» no puede hacer esto en Breezone",
                thing.name
            )));
        }
        if let ([(m, n)], true) = (&fit[..], thing.alone) {
            return Ok((m.view, *n));
        }
        fn only<'v>(mut found: impl Iterator<Item = (&'v DeviceView, usize)>) -> Option<(&'v DeviceView, usize)> {
            found.next().filter(|_| found.next().is_none())
        }
        let named = |m: &Mine<'_>| thing.names.iter().any(|n| place::same_name(n, &m.view.name) || m.given.as_deref().is_some_and(|g| place::same_name(n, g)));
        let id = place::normal(&thing.id);
        let ends = |m: &Mine<'_>| {
            let t = tail(&m.reference);
            !t.is_empty() && id.ends_with(&t)
        };
        only(fit.iter().filter(|(m, _)| named(m)).map(|(m, n)| (m.view, *n))).or_else(|| only(fit.iter().filter(|(m, _)| ends(m)).map(|(m, n)| (m.view, *n)))).ok_or_else(|| {
            Miss::Unfit(crate::text!(
                "rien ne dit lequel des appareils de Breezone est « {0} »",
                "nothing tells which device of Breezone “{0}” is",
                "nada indica qué dispositivo de Breezone es «{0}»",
                thing.name
            ))
        })
    }

    fn sign<'s>(&self, thing: &Thing, signs: &'s [Sign]) -> Result<(i64, &'s Sign), Miss> {
        let traits: Vec<&str> = signs.iter().map(|s| s.trait_name.as_str()).collect();
        self.find(thing, &traits).map(|(d, n)| (d.id, &signs[n]))
    }

    fn when(&self, w: &When) -> Result<Trigger, Miss> {
        match w {
            When::Fixed(t) => Ok(t.clone()),
            When::Holds { thing, signs, for_minutes } => {
                let (device_id, s) = self.sign(thing, signs)?;
                let (field, for_minutes) = (s.field.clone(), *for_minutes);
                Ok(match &s.is {
                    Is::Value(v) => Trigger::State { device_id, field, value: v.clone(), for_minutes },
                    Is::Above(v) => Trigger::Measure { measure: Measure::Device { device_id, field }, op: Op::Above, value: *v, for_minutes },
                    Is::Below(v) => Trigger::Measure { measure: Measure::Device { device_id, field }, op: Op::Below, value: *v, for_minutes },
                })
            }
        }
    }

    fn condition(&self, i: &If) -> Result<Condition, Miss> {
        let group = |joined, l: &[If]| Ok(Condition::Group { joined, conditions: l.iter().map(|i| self.condition(i)).collect::<Result<_, _>>()? });
        match i {
            If::Fixed(c) => Ok(c.clone()),
            If::All(l) => group(Match::All, l),
            If::Any(l) => group(Match::Any, l),
            If::Holds { thing, signs } => {
                let (device_id, s) = self.sign(thing, signs)?;
                let field = s.field.clone();
                Ok(match &s.is {
                    Is::Value(v) => Condition::State { device_id, field, value: v.clone() },
                    Is::Above(v) => Condition::Measure { measure: Measure::Device { device_id, field }, op: Op::Above, value: *v },
                    Is::Below(v) => Condition::Measure { measure: Measure::Device { device_id, field }, op: Op::Below, value: *v },
                })
            }
        }
    }

    fn drive(&self, thing: &Thing, ways: &[Way]) -> Result<DeviceCommand, Miss> {
        let traits: Vec<&str> = ways.iter().map(|w| w.trait_name.as_str()).collect();
        let (d, n) = self.find(thing, &traits)?;
        let w = &ways[n];
        let command = DeviceCommand { device_id: d.id, trait_name: w.trait_name.clone(), action: w.action.clone(), params: w.params.clone(), for_ms: None, then: None };
        command.check(std::slice::from_ref(d)).map_err(|e| Miss::Unfit(crate::text!("« {0} » : {1}", "“{0}”: {1}", "«{0}»: {1}", thing.name, e.message.arg())))?;
        Ok(command)
    }

    fn step(&self, s: &Do) -> Result<Step, Miss> {
        match s {
            Do::Fixed(s) => Ok(s.clone()),
            Do::Drive { thing, ways } => self.drive(thing, ways).map(|c| Step::Device { device_id: c.device_id, trait_name: c.trait_name, action: c.action, params: c.params }),
            Do::Scene { id, name } => match self.routines.get(id) {
                Some(routine_id) => Ok(Step::Scene { routine_id: *routine_id }),
                None if self.coming.contains(id) => Err(Miss::Absent(name.clone())),
                None => Err(Miss::Never(crate::text!("la scène « {0} » n'a pas été reprise", "the scene “{0}” was not taken over", "la escena «{0}» no se ha recuperado", name))),
            },
        }
    }

    /// The automation of Breezone, whole or not at all: everything that is missing otherwise.
    pub fn rule(&self, r: &Rule) -> Result<crate::automations::Automation, Vec<Miss>> {
        let mut missing = vec![];
        let mut keep = |m: Miss| {
            if !missing.contains(&m) {
                missing.push(m);
            }
        };
        let triggers: Vec<_> = r.when.iter().filter_map(|w| self.when(w).map_err(&mut keep).ok()).collect();
        let conditions: Vec<_> = r.conditions.iter().filter_map(|i| self.condition(i).map_err(&mut keep).ok()).collect();
        let actions: Vec<_> = r.steps.iter().filter_map(|s| self.step(s).map_err(&mut keep).ok()).collect();
        let otherwise: Vec<_> = r.otherwise.iter().filter_map(|s| self.step(s).map_err(&mut keep).ok()).collect();
        if missing.is_empty() {
            Ok(crate::automations::Automation { triggers, joined: r.joined, conditions, actions, otherwise, mode: r.mode, over: vec![] })
        } else {
            Err(missing)
        }
    }

    /// The actions of a routine, and what is missing. It waits in whole minutes only: what comes
    /// after a wait is done that much later.
    pub fn routine(&self, steps: &[Do]) -> (Vec<RoutineAction>, Vec<Miss>) {
        let mut missing = vec![];
        let mut waited = 0;
        let actions = steps
            .iter()
            .filter_map(|s| match s {
                Do::Drive { thing, ways } => match self.drive(thing, ways) {
                    Ok(command) => Some(RoutineAction::Device(DeviceAction { command, delay_minutes: (waited > 0).then_some(waited) })),
                    Err(m) => {
                        missing.push(m);
                        None
                    }
                },
                Do::Fixed(Step::Wait { seconds }) => {
                    waited += seconds / 60;
                    None
                }
                Do::Fixed(_) | Do::Scene { .. } => None,
            })
            .collect();
        (actions, missing)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn leaf(h: &str) -> If {
        If::Fixed(Condition::Hours { from: h.into(), to: "00:00".into() })
    }

    #[test]
    fn conditions_are_joined_one_level_deep_or_not_at_all() {
        let (a, b, c) = (leaf("01:00"), leaf("02:00"), leaf("03:00"));
        assert_eq!(shape(If::All(vec![])), Some((Match::All, vec![])));
        assert_eq!(shape(If::All(vec![a.clone(), If::All(vec![b.clone()])])), Some((Match::All, vec![a.clone(), b.clone()])));
        assert_eq!(shape(If::All(vec![If::Any(vec![a.clone(), b.clone()])])), Some((Match::Any, vec![a.clone(), b.clone()])));
        let mixed = vec![a.clone(), If::Any(vec![b.clone(), c.clone()])];
        assert_eq!(shape(If::All(mixed.clone())), Some((Match::All, mixed)));
        // (a and (b or (c and a))): deeper than Breezone holds.
        assert_eq!(shape(If::All(vec![a.clone(), If::Any(vec![b, If::All(vec![c, a])])])), None);
    }

    fn mine(id: i64, name: &str, reference: &str, trait_name: &str) -> (DeviceView, String) {
        let mut d = crate::automations::test_device(id);
        d.name = name.into();
        d.traits = vec![format!("{trait_name}@1")];
        d.installation_id = None;
        d.source_id = Some(1);
        d.state = serde_json::json!({"on": false});
        (d, reference.into())
    }

    fn thing(device: &str, name: &str, alone: bool, id: &str) -> Thing {
        Thing { device: device.into(), name: name.into(), alone, names: vec![name.into()], id: id.into() }
    }

    fn on() -> Vec<Way> {
        vec![Way { trait_name: "switch.relay".into(), action: "set".into(), params: Map::from_iter([("on".to_string(), Value::Bool(true))]) }]
    }

    #[test]
    fn a_device_is_never_guessed_among_several() {
        let here = [mine(1, "Voie 1", "abc/0", "switch.relay"), mine(2, "Voie 2", "abc/1", "switch.relay"), mine(3, "Lampe", "zz", "light")];
        let links = HashMap::from([("d1".to_string(), vec![1, 2]), ("d2".to_string(), vec![3])]);
        let routines = HashMap::new();
        let h = Here {
            devices: &here.iter().map(|(view, r)| Mine { view, reference: r.clone(), given: None }).collect::<Vec<_>>(),
            links: &links,
            known: &[],
            routines: &routines,
            coming: &HashSet::new(),
        };
        let to = |t: &Thing| h.drive(t, &on()).map(|c| c.device_id);
        assert_eq!(to(&thing("d1", "voie 2", false, "x")), Ok(2), "by its name");
        assert_eq!(to(&thing("d1", "Pompe", false, "0200000000C1-switch:0")), Ok(1), "by its channel");
        assert!(matches!(to(&thing("d1", "Pompe", true, "x")), Err(Miss::Unfit(_))), "two of them, nothing tells which");
        assert!(matches!(to(&thing("d2", "Lampe", true, "x")), Err(Miss::Unfit(_))), "a lamp without a relay");
        assert_eq!(to(&thing("d9", "Ailleurs", true, "x")), Err(Miss::Absent("Ailleurs".into())));
    }

    #[test]
    fn a_device_paired_again_is_found_by_its_id_or_its_only_name() {
        let here = [
            mine(1, "0x00158d0000000b01", "00158d0000000b01", "switch.relay"),
            mine(2, "Prise", "p", "switch.relay"),
            mine(3, "Lampe", "l", "switch.relay"),
            mine(4, "Lampe", "m", "switch.relay"),
        ];
        let wanted = |device: &str, name: &str, ids: &[&str]| Wanted {
            device: device.into(),
            name: name.into(),
            named: false,
            room: None,
            ids: ids.iter().map(|i| i.to_string()).collect(),
        };
        let known = [wanted("d1", "Porte", &["00158d0000000b01"]), wanted("d2", "Prise", &[]), wanted("d3", "Lampe", &[])];
        let (links, routines) = (HashMap::new(), HashMap::new());
        let h = Here {
            devices: &here.iter().map(|(view, r)| Mine { view, reference: r.clone(), given: None }).collect::<Vec<_>>(),
            links: &links,
            known: &known,
            routines: &routines,
            coming: &HashSet::new(),
        };
        let to = |d: &str| h.drive(&thing(d, d, true, "x"), &on()).map(|c| c.device_id);
        assert_eq!((to("d1"), to("d2")), (Ok(1), Ok(2)));
        assert_eq!(to("d3"), Err(Miss::Absent("d3".into())), "two lamps of this name");
    }
}

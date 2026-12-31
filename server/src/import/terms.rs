//! What the readers of the boxes other than Home Assistant share: what a value says of an entity,
//! and what a list of steps becomes, a routine or an automation. They describe their devices as the
//! entities of Home Assistant (`ha_rules`), which knows what each can do here.

use std::collections::HashSet;

use super::ha_rules::{assemble, unknown_action, Known, Reader, Understood};
use super::model::{Automation, Scene};
use super::rules::{label, Do, If, Note, Rule, Sign, Thing, When};
use crate::automations::{RunMode, Step};
use crate::i18n::Text;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Op {
    Eq,
    Ne,
    Above,
    AtLeast,
    Below,
    AtMost,
}

impl Op {
    pub fn read(op: &str) -> Option<Self> {
        Some(match op {
            "=" | "==" | "===" => Op::Eq,
            "!=" | "!==" | "<>" => Op::Ne,
            ">" => Op::Above,
            ">=" => Op::AtLeast,
            "<" => Op::Below,
            "<=" => Op::AtMost,
            _ => return None,
        })
    }

    pub fn met(self, a: f64, b: f64) -> bool {
        match self {
            Op::Eq => a == b,
            Op::Ne => a != b,
            Op::Above => a > b,
            Op::AtLeast => a >= b,
            Op::Below => a < b,
            Op::AtMost => a <= b,
        }
    }
}

/// What the number a box keeps says.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Says {
    /// One of these states, by its number.
    States(&'static [(f64, &'static str)]),
    /// How much there is of a light: none, it is off.
    Light,
    /// How far open a shutter is, in percent.
    Opening,
    /// A measure; `whole`: told in whole numbers.
    Measure { whole: bool },
}

pub const ON_OFF: Says = Says::States(&[(0.0, "off"), (1.0, "on")]);
/// A door whose contact is 1 when it is closed.
pub const CONTACT: Says = Says::States(&[(0.0, "on"), (1.0, "off")]);
pub const LOCKED: Says = Says::States(&[(0.0, "unlocked"), (1.0, "locked")]);

fn never(thing: &Known) -> Text {
    let name = thing.name.as_ref().or(thing.original_name.as_ref()).unwrap_or(&thing.entity);
    crate::text!("valeur attendue de « {0} » non gérée", "value expected of “{0}” not supported", "valor esperado de «{0}» no compatible", name)
}

/// What « its value is `op` `value` » tells of an entity.
pub(super) fn compared(r: &Reader<'_>, k: &Known, says: Says, op: Op, value: f64) -> Understood<(Thing, Vec<Sign>)> {
    // There is no « at least » here: of a measure told in whole numbers, it is « above the one before ».
    let bound = |whole: bool| match op {
        Op::Above => Some((true, value)),
        Op::Below => Some((false, value)),
        Op::AtLeast => Some((true, if whole { value - 1.0 } else { value })),
        Op::AtMost => Some((false, if whole { value + 1.0 } else { value })),
        Op::Eq | Op::Ne => None,
    };
    match says {
        Says::States(all) => {
            let mut met = all.iter().filter(|(n, _)| op.met(*n, value));
            match (met.next(), met.next()) {
                (Some((_, state)), None) => r.state(k, state),
                _ => Err(never(k)),
            }
        }
        Says::Light | Says::Opening => {
            let some = [1.0, 50.0, 100.0].map(|n| op.met(n, value));
            let states = if says == Says::Light { ("off", "on") } else { ("closed", "open") };
            match (op.met(0.0, value), some) {
                (true, [false, false, false]) => r.state(k, states.0),
                (false, [true, true, true]) => r.state(k, states.1),
                _ if says == Says::Opening => r.opening(k, bound(true).ok_or_else(|| never(k))?),
                _ => Err(never(k)),
            }
        }
        Says::Measure { whole } => r.level(k, bound(whole).ok_or_else(|| never(k))?),
    }
}

/// A step of a scenario.
#[derive(Debug, Clone, PartialEq)]
pub enum Act {
    Do(Do),
    /// It only goes on when this is met.
    Only(If),
    Branch {
        test: If,
        then: Vec<Do>,
        otherwise: Vec<Do>,
    },
}

/// A rule out of steps: the tests before the first action are its conditions, a branch must be the
/// last thing it does.
pub fn rule(when: Vec<When>, acts: Vec<Act>) -> Understood<Rule> {
    let midway = || crate::text!("vérifie une condition en cours de route", "checks a condition along the way", "comprueba una condición a mitad de camino");
    let (mut tests, mut steps, mut otherwise) = (vec![], vec![], vec![]);
    let mut branched = false;
    for act in acts {
        if branched {
            return Err(crate::text!("fait plusieurs choses après un test", "does several things after a test", "hace varias cosas después de una comprobación"));
        }
        match act {
            Act::Do(d) => steps.push(d),
            Act::Only(_) | Act::Branch { .. } if !steps.is_empty() => return Err(midway()),
            Act::Only(i) => tests.push(i),
            // Otherwise: when one of them all is not met, not only the last.
            Act::Branch { otherwise, .. } if !tests.is_empty() && !otherwise.is_empty() => return Err(midway()),
            Act::Branch { test, then, otherwise: other } => {
                tests.push(test);
                (steps, otherwise) = (then, other);
                branched = true;
            }
        }
    }
    if steps.is_empty() && !otherwise.is_empty() {
        return Err(crate::text!("n'agit que si son test échoue", "only acts when its test fails", "solo actúa si su comprobación falla"));
    }
    assemble(when, If::All(tests), steps, otherwise, RunMode::Single)
}

pub fn automation(id: impl ToString, name: &str, enabled: bool, rule: Understood<Rule>) -> Automation {
    Automation { id: id.to_string(), name: name.into(), enabled, rule: rule.map_err(|t| label(&t)) }
}

/// A scenario only started by hand, as a routine: what it does to devices, one after a wait of whole
/// minutes included. Something it checks, or a lost wait between two actions on a device, would change what it
/// does: it is then not taken over.
pub fn scene(id: impl ToString, name: &str, acts: Vec<(String, Understood<Act>)>) -> Scene {
    let mut scene = Scene { id: id.to_string(), name: name.into(), entities: 0, steps: vec![], left: vec![] };
    // What keeps the whole of it out.
    let mut out = None;
    // The devices driven just before a wait that is dropped, and since the last one kept.
    let (mut hurried, mut driven) = (HashSet::new(), HashSet::new());
    for (what, act) in acts {
        let reason = match act {
            Ok(Act::Do(Do::Drive { thing, ways })) => {
                // A gate opened for 30 seconds would be closed at once.
                if hurried.contains(&thing.device) {
                    let reason = crate::text!(
                        "commande deux fois le même appareil, avec une attente qui n'est pas en minutes entières",
                        "drives the same device twice, with a wait that is not in whole minutes",
                        "controla dos veces el mismo dispositivo, con una espera que no es en minutos enteros"
                    );
                    out.get_or_insert(Note { name: what, reason: label(&reason) });
                }
                driven.insert(thing.device.clone());
                scene.entities += 1;
                scene.steps.push(Do::Drive { thing, ways });
                continue;
            }
            Ok(Act::Do(Do::Fixed(Step::Wait { seconds }))) if seconds % 60 == 0 => {
                hurried.clear();
                driven.clear();
                scene.steps.push(Do::Fixed(Step::Wait { seconds }));
                continue;
            }
            Ok(Act::Do(Do::Fixed(Step::Wait { .. }))) => {
                hurried.extend(driven.drain());
                crate::text!(
                    "une attente qui n'est pas en minutes entières n'est pas reprise",
                    "a wait that is not in whole minutes is not taken over",
                    "una espera que no es en minutos enteros no se recupera"
                )
            }
            Ok(Act::Do(Do::Fixed(Step::Notify { .. }))) => {
                crate::text!("une routine n'envoie pas de message", "a routine sends no message", "una rutina no envía mensajes")
            }
            Ok(Act::Do(Do::Scene { name, .. })) => {
                crate::text!("une routine n'en lance pas une autre : « {0} »", "a routine does not start another: “{0}”", "una rutina no inicia otra: «{0}»", name)
            }
            Ok(Act::Do(Do::Fixed(_))) => unknown_action(&what),
            Ok(Act::Only(_) | Act::Branch { .. }) => {
                let reason = crate::text!("une routine ne vérifie pas de condition", "a routine checks no condition", "una rutina no comprueba condiciones");
                out.get_or_insert(Note { name: what, reason: label(&reason) });
                continue;
            }
            Err(t) => {
                scene.entities += 1;
                t
            }
        };
        scene.left.push(Note { name: what, reason: label(&reason) });
    }
    if out.is_some() || !scene.steps.iter().any(|s| matches!(s, Do::Drive { .. })) {
        scene.steps.clear();
        if scene.left.is_empty() && out.is_none() {
            scene.left.push(Note { name: name.into(), reason: label(&crate::text!("ne règle rien", "sets nothing", "no ajusta nada")) });
        }
    }
    if let Some(out) = out {
        scene.left.insert(0, out);
    }
    scene
}

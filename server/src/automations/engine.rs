//! Which rules start: the triggers looked at, and what is remembered of those that hold.

use super::{Automation, AutomationRow, Context, HashMap, HashSet, Look, Text, Trigger, MIN_GAP};

/// What is remembered of a trigger that holds, between two looks.
#[derive(Debug, Clone, Copy)]
pub(super) struct Watch {
    /// The rule it was for (an edited rule starts again).
    updated_at: i64,
    /// Since when it holds.
    since: Option<i64>,
    /// The rule started for this episode.
    fired: bool,
    /// Seen at least once (a state or a façade must be seen changing).
    seen: bool,
    /// The history already tells why the rule did not start in this episode.
    skipped: bool,
}

/// Which actions run.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Branch {
    Then,
    Else,
    /// A trigger started the rule, but its conditions were false and it has no "else".
    Skipped,
    /// The devices that no longer answered answer again.
    Over,
}

impl Branch {
    pub(super) fn as_str(self) -> &'static str {
        match self {
            Self::Then => "then",
            Self::Else => "else",
            Self::Skipped => "skipped",
            Self::Over => "over",
        }
    }
}

/// A rule a trigger started.
#[derive(Debug, Clone)]
pub struct Due {
    pub id: i64,
    pub branch: Branch,
    pub reason: Text,
    /// The trigger that holds and started it (its end runs the "over" steps).
    pub lasting: Option<usize>,
    /// The devices it is about (those that no longer answer, or answer again), for the messages.
    pub about: Option<String>,
}

/// A device that no longer answers.
#[derive(Debug, Clone, Copy)]
struct Outage {
    since: i64,
    /// The rule started for it; `Some(false)`: its other steps, or without any: its return is not told.
    told: Option<bool>,
    /// It answers again since then.
    back: Option<i64>,
}

/// What is remembered of the devices a trigger "no longer answers" watches. Each has its own
/// episode, so that one that goes while another is still out is told too.
#[derive(Debug, Default)]
pub(super) struct Outages {
    updated_at: i64,
    /// Seen answering: one already out when first seen (the server has just started) is not news.
    seen: HashSet<i64>,
    out: HashMap<i64, Outage>,
}

/// Those that go (or come back) within this time of each other are told together (seconds)…
const TOGETHER: i64 = 60;
/// …without waiting longer than this for the first one (seconds).
const TOGETHER_MAX: i64 = 180;

impl Outages {
    /// The devices out for long enough and not told yet, and those told that answer again.
    fn look(&mut self, devices: &[(i64, bool)], for_minutes: i64, now: i64) -> (Vec<i64>, Vec<i64>) {
        self.seen.retain(|id| devices.iter().any(|(d, _)| d == id));
        self.out.retain(|id, _| devices.iter().any(|(d, _)| d == id));
        for (id, answers) in devices {
            if *answers {
                self.seen.insert(*id);
                match self.out.get_mut(id) {
                    Some(o) if o.told == Some(true) => {
                        o.back.get_or_insert(now);
                    }
                    Some(_) => {
                        self.out.remove(id);
                    }
                    None => {}
                }
            } else if self.seen.contains(id) {
                self.out.entry(*id).or_insert(Outage { since: now, told: None, back: None }).back = None;
            }
        }
        let grouped = |ages: Vec<(i64, i64)>, wait: i64| -> Vec<i64> {
            let ripe: Vec<(i64, i64)> = ages.iter().copied().filter(|(_, age)| *age >= wait).collect();
            let oldest = ripe.iter().map(|(_, age)| age - wait).max();
            let more = ages.iter().any(|(_, age)| *age < wait && *age >= wait - TOGETHER);
            if oldest.is_none_or(|late| more && late < TOGETHER_MAX) {
                return vec![];
            }
            ripe.into_iter().map(|(id, _)| id).collect()
        };
        let gone = grouped(self.out.iter().filter(|(_, o)| o.told.is_none()).map(|(id, o)| (*id, now - o.since)).collect(), for_minutes * 60);
        let back = grouped(self.out.iter().filter_map(|(id, o)| Some((*id, now - o.back?))).collect(), TOGETHER);
        (gone, back)
    }

    fn tell(&mut self, ids: &[i64], followed: bool) {
        for id in ids {
            if let Some(o) = self.out.get_mut(id) {
                o.told = Some(followed);
            }
        }
    }
}

/// Decides which rules start. Kept in memory: after a restart, a measure already past its
/// threshold counts as a new episode.
#[derive(Debug)]
pub struct Engine {
    pub(super) watches: HashMap<(i64, usize), Watch>,
    outages: HashMap<(i64, usize), Outages>,
    /// When the rules were last looked at (time and sun triggers start once between two looks).
    pub(super) checked: i64,
}

impl Engine {
    pub fn new(checked: i64) -> Self {
        Self { watches: HashMap::new(), outages: HashMap::new(), checked }
    }

    /// The rules to start now, each with its branch and what started it.
    pub fn due(&mut self, rules: &[(AutomationRow, Automation)], ctx: &Context) -> Vec<Due> {
        let mut out = vec![];
        self.watches.retain(|(id, _), _| rules.iter().any(|(row, _)| row.id == *id && row.enabled));
        self.outages.retain(|(id, _), _| rules.iter().any(|(row, _)| row.id == *id && row.enabled));
        for (row, rule) in rules.iter().filter(|(row, _)| row.enabled) {
            // Its sun and its weather are those of the installation it is about.
            let here = ctx.at(rule.place(ctx));
            let ctx = &here;
            // The triggers that start the rule now: (index, holds for a while).
            let mut started: Vec<(usize, bool)> = vec![];
            // The devices that no longer answer, by trigger.
            let mut gone: Vec<(usize, Vec<i64>)> = vec![];
            for (i, t) in rule.triggers.iter().enumerate() {
                let fresh = Watch { updated_at: row.updated_at, since: None, fired: false, seen: false, skipped: false };
                let w = self.watches.entry((row.id, i)).or_insert(fresh);
                if w.updated_at != row.updated_at {
                    *w = fresh;
                }
                if let Trigger::Unreachable { device_id, for_minutes } = t {
                    let o = self.outages.entry((row.id, i)).or_default();
                    if o.updated_at != row.updated_at {
                        *o = Outages { updated_at: row.updated_at, ..Default::default() };
                    }
                    let devices: Vec<(i64, bool)> = ctx.watched(*device_id).into_iter().map(|d| (d.id, ctx.answers(d))).collect();
                    let (out_now, back) = o.look(&devices, *for_minutes, ctx.now);
                    if !back.is_empty() {
                        for id in &back {
                            o.out.remove(id);
                        }
                        if !rule.over.is_empty() {
                            let names = ctx.names(&back);
                            let reason = crate::text!("répond de nouveau : {0}", "answers again: {0}", "vuelve a responder: {0}", names.clone());
                            out.push(Due { id: row.id, branch: Branch::Over, reason, lasting: None, about: Some(names) });
                        }
                    }
                    if out_now.is_empty() {
                        w.skipped = false;
                    } else {
                        started.push((i, true));
                        gone.push((i, out_now));
                    }
                    continue;
                }
                // What cannot be read changes nothing.
                match t.look(ctx, self.checked) {
                    None => {}
                    Some(Look::Event(happened)) => {
                        if happened {
                            started.push((i, false));
                        }
                    }
                    Some(Look::Holds { holds, released, edge, for_minutes }) => {
                        if !w.seen {
                            w.seen = true;
                            // Already so when first seen: not a change.
                            w.fired = edge && holds;
                        }
                        if w.fired {
                            if released {
                                *w = Watch { seen: true, ..fresh };
                            }
                            continue;
                        }
                        if !holds {
                            w.since = None;
                            w.skipped = false;
                            continue;
                        }
                        let since = *w.since.get_or_insert(ctx.now);
                        if ctx.now - since >= for_minutes * 60 {
                            started.push((i, true));
                        }
                    }
                }
            }
            let Some(&(first, _)) = started.first() else { continue };
            if row.last_run_at.is_some_and(|t| ctx.now - t < MIN_GAP) {
                continue;
            }
            let about = gone.iter().find(|(i, _)| *i == first).map(|(_, ids)| ctx.names(ids));
            let reason = match &about {
                Some(names) => crate::text!("ne répond plus : {0}", "no longer answers: {0}", "ya no responde: {0}", names.clone()),
                None => ctx.reason(&rule.triggers[first]),
            };
            let branch = match rule.met(ctx) {
                Some(true) => Branch::Then,
                Some(false) if !rule.otherwise.is_empty() => Branch::Else,
                // A trigger that holds tries the conditions again while it holds: the history
                // tells once why the rule did not start.
                met => {
                    let holding: Vec<usize> = started.iter().filter(|(_, h)| *h).map(|(i, _)| *i).collect();
                    let told = !holding.is_empty() && holding.iter().all(|i| self.watches.get(&(row.id, *i)).is_some_and(|w| w.skipped));
                    for i in &holding {
                        if let Some(w) = self.watches.get_mut(&(row.id, *i)) {
                            w.skipped = true;
                        }
                    }
                    let waits = met.is_none() && !holding.is_empty();
                    if !told && !waits {
                        let why = ctx.why_not(rule);
                        out.push(Due {
                            id: row.id,
                            branch: Branch::Skipped,
                            reason: crate::text!("{0} — {1}", "{0} — {1}", "{0} — {1}", reason.arg(), why.arg()),
                            lasting: None,
                            about: None,
                        });
                    }
                    continue;
                }
            };
            for (i, holding) in &started {
                if *holding {
                    if let Some(w) = self.watches.get_mut(&(row.id, *i)) {
                        w.fired = true;
                    }
                }
            }
            for (i, ids) in &gone {
                if let Some(o) = self.outages.get_mut(&(row.id, *i)) {
                    o.tell(ids, branch == Branch::Then);
                }
            }
            // The return of the devices is followed here, not by the run.
            let lasting = started.iter().find(|(i, holding)| *holding && !gone.iter().any(|(g, _)| g == i)).map(|(i, _)| *i);
            out.push(Due { id: row.id, branch, reason, lasting, about });
        }
        self.checked = ctx.now;
        out
    }
}

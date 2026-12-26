//! What the user drives: a line for each device, or the group addresses as ETS exports them.
//!
//!   Lampe salon, lumière, 1/1/1, 1/1/2          the command, then the state
//!   Variateur séjour, lumière, 1/1/3, 1/1/4, 1/1/5, 1/1/6      … the level, and its state
//!   Prise bureau, prise, 1/2/1, 1/2/2
//!   Volet cuisine, volet, 2/1/1, 2/1/2, 2/1/3, 2/1/4    up and down, stop, position, its state
//!   Séjour, thermostat, 3/1/1, 3/1/2, 3/1/3     the setpoint, its state, the temperature
//!   Jardin, température, 3/2/1
//!   Soirée, scène, 5/0/1, 3                     the address, the number of the scene
//!   Entrée, bouton, 0/0/1
//!
//! `-` leaves an address out.

use crate::value::Dpt;

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Kind {
    Light,
    Relay,
    Cover(&'static str),
    Thermostat,
    Number,
    Measure(Quantity),
    /// Contact, motion, smoke, leak, or another yes or no.
    Detector(&'static str),
    Scene(u8),
    Button,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Quantity {
    Temperature,
    Humidity,
    Illuminance,
    Co2,
    Pressure,
    Power,
    Energy,
    Other,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Point {
    pub address: u16,
    pub dpt: Option<Dpt>,
}

/// A device, its addresses in the order of its kind.
#[derive(Debug, Clone, PartialEq)]
pub struct Thing {
    pub name: String,
    pub kind: Kind,
    pub points: Vec<Option<Point>>,
}

impl Thing {
    pub fn point(&self, at: usize) -> Option<Point> {
        self.points.get(at).copied().flatten()
    }

    pub fn reference(&self) -> String {
        let first = self.points.iter().flatten().next().map(|p| written(p.address, '-')).unwrap_or_default();
        match self.kind {
            Kind::Scene(n) => format!("{first}-{n}"),
            _ => first,
        }
    }
}

pub fn written(address: u16, separator: char) -> String {
    format!("{}{separator}{}{separator}{}", address >> 11, address >> 8 & 7, address & 0xff)
}

/// `1/2/3`, or `1/515` on two levels.
pub fn address(s: &str) -> Option<u16> {
    let parts: Vec<u16> = s.trim().split('/').map(str::parse).collect::<Result<_, _>>().ok()?;
    let a = match parts[..] {
        [a @ 0..=31, b @ 0..=7, c @ 0..=255] => a << 11 | b << 8 | c,
        [a @ 0..=31, b @ 0..=2047] => a << 11 | b,
        _ => return None,
    };
    (a != 0).then_some(a)
}

/// The word of a kind, in the languages of Breezone.
fn kind(word: &str) -> Option<Kind> {
    Some(match word.to_lowercase().as_str() {
        "lumière" | "lumiere" | "variateur" | "light" | "dimmer" | "luz" => Kind::Light,
        "prise" | "interrupteur" | "relais" | "switch" | "plug" | "enchufe" | "interruptor" => Kind::Relay,
        "volet" | "shutter" | "cover" | "persiana" => Kind::Cover("shutter"),
        "store" | "blind" | "estor" => Kind::Cover("blind"),
        "rideau" | "curtain" | "cortina" => Kind::Cover("curtain"),
        "thermostat" | "chauffage" | "heating" | "termostato" => Kind::Thermostat,
        "réglage" | "reglage" | "number" | "ajuste" => Kind::Number,
        "température" | "temperature" | "temperatura" => Kind::Measure(Quantity::Temperature),
        "humidité" | "humidite" | "humidity" | "humedad" => Kind::Measure(Quantity::Humidity),
        "luminosité" | "luminosite" | "illuminance" | "luminosidad" => Kind::Measure(Quantity::Illuminance),
        "co2" => Kind::Measure(Quantity::Co2),
        "pression" | "pressure" | "presión" | "presion" => Kind::Measure(Quantity::Pressure),
        "puissance" | "power" | "potencia" => Kind::Measure(Quantity::Power),
        "énergie" | "energie" | "energy" | "energía" | "energia" => Kind::Measure(Quantity::Energy),
        "mesure" | "sensor" | "value" | "medida" => Kind::Measure(Quantity::Other),
        "ouverture" | "contact" | "contacto" => Kind::Detector("contact"),
        "mouvement" | "motion" | "movimiento" => Kind::Detector("motion"),
        "fumée" | "fumee" | "smoke" | "humo" => Kind::Detector("smoke"),
        "fuite" | "leak" | "fuga" => Kind::Detector("leak"),
        "état" | "etat" | "state" | "estado" => Kind::Detector("other"),
        "scène" | "scene" | "escena" => Kind::Scene(0),
        "bouton" | "button" | "botón" | "boton" => Kind::Button,
        _ => return None,
    })
}

fn line(l: &str) -> Result<Thing, String> {
    let wrong = || format!("line « {l} »: write a name, a kind, then its group addresses");
    let mut parts = l.split(',').map(str::trim);
    let name = parts.next().filter(|n| !n.is_empty()).ok_or_else(wrong)?.to_string();
    let mut kind = parts.next().and_then(kind).ok_or_else(wrong)?;
    let mut points: Vec<Option<Point>> = vec![];
    for p in parts.filter(|p| !p.is_empty()) {
        if p == "-" {
            points.push(None);
        } else if let Some(address) = address(p) {
            points.push(Some(Point { address, dpt: None }));
        } else if let (Kind::Scene(_), Some(n)) = (kind, p.parse::<u8>().ok().filter(|n| (1..=64).contains(n))) {
            kind = Kind::Scene(n);
        } else if let (Some(dpt), Some(Some(last))) = (Dpt::parse(p), points.last_mut()) {
            last.dpt = Some(dpt);
        } else {
            return Err(wrong());
        }
    }
    let usable = points.first().is_some_and(Option::is_some) || matches!(kind, Kind::Cover(_)) && points.iter().any(Option::is_some);
    if !usable || kind == Kind::Scene(0) {
        return Err(wrong());
    }
    Ok(Thing { name, kind, points })
}

/// An address as ETS exports it.
#[derive(Clone)]
struct Exported {
    name: String,
    point: Point,
    dpt: Dpt,
    state: bool,
}

/// What an installer adds to the name of a device, to tell its addresses apart.
const STATE: &[&str] = &["état", "etat", "status", "statut", "state", "retour", "feedback", "rm", "rückmeldung", "estado", "info", "ind"];
const ROLE: &[&str] = &[
    "commande",
    "cmd",
    "on/off",
    "on",
    "off",
    "marche/arrêt",
    "marche",
    "arrêt",
    "arret",
    "montée/descente",
    "montée",
    "descente",
    "monter/descendre",
    "up/down",
    "up",
    "down",
    "stop",
    "pas",
    "step",
    "position",
    "pos",
    "valeur",
    "value",
    "variation",
    "dim",
    "dimming",
    "niveau",
    "level",
    "switch",
    "ein/aus",
    "auf/ab",
    "wert",
    "de",
    "du",
    "/",
];

/// The name without what tells the addresses apart.
fn base(name: &str) -> String {
    let words = name.split([' ', '-', '_', '–', ':', '(', ')', '.']).filter(|w| {
        let w = w.to_lowercase();
        !w.is_empty() && !STATE.contains(&w.as_str()) && !ROLE.contains(&w.as_str())
    });
    words.collect::<Vec<_>>().join(" ")
}

/// A row of the CSV: the names of its levels, its address, its type among the rest.
fn exported(row: &str) -> Option<Exported> {
    let separator = ['\t', ';', ','].into_iter().max_by_key(|s| row.matches(*s).count())?;
    let cells: Vec<&str> = row.split(separator).map(|c| c.trim().trim_matches('"').trim()).collect();
    let at = cells.iter().position(|c| c.contains('/') && address(c).is_some())?;
    let dpt = cells.iter().find(|c| c.starts_with("DPST-") || c.starts_with("DPT-")).and_then(|c| Dpt::parse(c))?;
    let named = |c: &&&str| !c.is_empty() && !c.starts_with("DP") && **c != "Auto";
    let name = cells[..at].iter().rev().find(named).or_else(|| cells[at + 1..].iter().find(named))?.to_string();
    let state = name.to_lowercase().split([' ', '-', '_', '(', ')', ':', '.']).any(|w| STATE.contains(&w));
    Some(Exported { point: Point { address: address(cells[at])?, dpt: Some(dpt) }, name, dpt, state })
}

fn quantity(d: Dpt) -> Quantity {
    match (d.0, d.1) {
        (9, 1) | (14, 68) => Quantity::Temperature,
        (9, 7) => Quantity::Humidity,
        (9, 4) => Quantity::Illuminance,
        (9, 8) => Quantity::Co2,
        (9, 6) | (14, 58) => Quantity::Pressure,
        (9, 24) | (14, 56) => Quantity::Power,
        (13, 10 | 13) => Quantity::Energy,
        _ => Quantity::Other,
    }
}

/// The devices of the addresses that share a name.
fn gather(name: &str, all: &[Exported]) -> Vec<Thing> {
    let lower = name.to_lowercase();
    let says = |words: &[&str]| words.iter().any(|w| lower.contains(w));
    let find = |f: &dyn Fn(&Exported) -> bool| all.iter().find(|e| f(e)).map(|e| e.point);
    let bit = |e: &Exported| e.dpt.0 == 1;
    let level = |e: &Exported| e.dpt == Dpt(5, 1);
    let mut out = vec![];
    let mut add = |kind, points: Vec<Option<Point>>| out.push(Thing { name: name.to_string(), kind, points });
    let up_down = find(&|e| e.dpt == Dpt(1, 8) && !e.state);
    if up_down.is_some() {
        let stop = find(&|e| bit(e) && matches!(e.dpt.1, 7 | 10 | 17));
        add(Kind::Cover(if says(&["store", "blind"]) { "blind" } else { "shutter" }), vec![up_down, stop, find(&|e| level(e) && !e.state), find(&|e| level(e) && e.state)]);
    } else if let Some(on) = find(&|e| bit(e) && !e.state && matches!(e.dpt.1, 0 | 1)) {
        let set = find(&|e| level(e) && !e.state);
        let points = vec![Some(on), find(&|e| bit(e) && e.state), set, find(&|e| level(e) && e.state)];
        let light = set.is_some() || says(&["lumi", "lamp", "light", "éclair", "eclair", "spot", "plafonnier", "applique", "licht", "luz"]);
        add(if light { Kind::Light } else { Kind::Relay }, points);
    } else {
        for e in all.iter().filter(|e| bit(e)) {
            let kind = match e.dpt.1 {
                19 | 9 => "contact",
                18 => "motion",
                5 if says(&["fum", "smoke"]) => "smoke",
                _ => "other",
            };
            add(Kind::Detector(kind), vec![Some(e.point)]);
        }
        for e in all.iter().filter(|e| level(e)) {
            add(Kind::Measure(Quantity::Other), vec![Some(e.point)]);
        }
    }
    let setpoint = |e: &&Exported| ["consigne", "setpoint", "sollwert"].iter().any(|w| e.name.to_lowercase().contains(w));
    if let Some(set) = all.iter().filter(setpoint).find(|e| e.dpt == Dpt(9, 1) && !e.state) {
        let state = all.iter().filter(setpoint).find(|e| e.dpt == Dpt(9, 1) && e.state).map(|e| e.point);
        add(Kind::Number, vec![Some(set.point), state]);
    } else {
        for e in all.iter().filter(|e| matches!(e.dpt.0, 7 | 8 | 9 | 12 | 13 | 14)) {
            add(Kind::Measure(quantity(e.dpt)), vec![Some(e.point)]);
        }
    }
    out
}

/// The devices of what the user gave; a line that says nothing is told.
pub fn read(text: &str) -> Result<Vec<Thing>, String> {
    let mut things: Vec<Thing> = vec![];
    let mut groups: Vec<(String, Vec<Exported>)> = vec![];
    for l in text.lines().map(str::trim).filter(|l| !l.is_empty()) {
        if l.contains('"') || l.contains('\t') || l.contains("DPST-") || l.contains("DPT-") {
            // The headings, the levels and the addresses without a type are left out.
            let Some(e) = exported(l) else { continue };
            let name = Some(base(&e.name)).filter(|b| !b.is_empty()).unwrap_or_else(|| e.name.clone());
            match groups.iter_mut().find(|(n, _)| n.eq_ignore_ascii_case(&name)) {
                Some((_, all)) => all.push(e),
                None => groups.push((name, vec![e])),
            }
        } else {
            for l in l.split(';').map(str::trim).filter(|l| !l.is_empty()) {
                things.push(line(l)?);
            }
        }
    }
    things.extend(groups.iter().flat_map(|(name, all)| gather(name, all)));
    let mut seen: Vec<String> = vec![];
    things.retain(|t| {
        let r = t.reference();
        let fresh = !seen.contains(&r);
        seen.push(r);
        fresh
    });
    if things.is_empty() {
        return Err("no group address is read in the list: write a line for each device, or paste the CSV export of ETS with its types".into());
    }
    Ok(things)
}

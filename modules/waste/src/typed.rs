//! Days as people write them, in the form of the module or in the open data of a town: « lundi,
//! jeudi », « mercredi semaines paires », « 1er et 3e mardi du mois », « vendredi d'avril à
//! novembre », « 05/11/2026 ». A word not known refuses the text: a wrong day is worse than none.

use chrono::{Datelike, NaiveDate};

#[derive(Debug, Clone, Default, PartialEq)]
pub struct Rule {
    /// From Monday; none for every day.
    days: Vec<u32>,
    /// Weeks of the year: even, or odd.
    even: Option<bool>,
    /// Which ones of the month; -1 for the last.
    nth: Vec<i32>,
    months: Vec<u32>,
    dates: Vec<NaiveDate>,
}

const DAYS: [&[&str]; 7] = [
    &["lundi", "monday", "mon", "lunes"],
    &["mardi", "tuesday", "tue", "martes"],
    &["mercredi", "wednesday", "wed", "miercoles"],
    &["jeudi", "thursday", "thu", "jueves"],
    &["vendredi", "friday", "fri", "viernes"],
    &["samedi", "saturday", "sat", "sabado"],
    &["dimanche", "sunday", "sun", "domingo"],
];
const MONTHS: [&[&str]; 12] = [
    &["janvier", "january", "enero"],
    &["fevrier", "february", "febrero"],
    &["mars", "march", "marzo"],
    &["avril", "april", "abril"],
    &["mai", "may", "mayo"],
    &["juin", "june", "junio"],
    &["juillet", "july", "julio"],
    &["aout", "august", "agosto"],
    &["septembre", "september", "septiembre"],
    &["octobre", "october", "octubre"],
    &["novembre", "november", "noviembre"],
    &["decembre", "december", "diciembre"],
];
const NTH: [&[&str]; 5] = [
    &["1er", "1st", "1ero", "premier", "first", "primer", "primero"],
    &["2e", "2eme", "2nd", "deuxieme", "second", "segundo"],
    &["3e", "3eme", "3rd", "troisieme", "third", "tercer", "tercero"],
    &["4e", "4eme", "4th", "quatrieme", "fourth", "cuarto"],
    &["5e", "5eme", "5th", "cinquieme", "fifth", "quinto"],
];
/// Words that change nothing.
const PLAIN: &[&str] = &[
    "le", "la", "les", "l", "et", "de", "du", "des", "d", "en", "chaque", "tous", "toutes", "semaine", "semaines", "mois", "matin", "and", "the", "of", "on", "in", "every",
    "each", "week", "weeks", "month", "from", "y", "el", "los", "las", "cada", "todos", "todas", "del", "semana", "semanas", "mes",
];
const TO: &[&str] = &["a", "au", "to", "al", "hasta"];

fn place(list: &[&[&str]], word: &str) -> Option<u32> {
    let is = |w: &str| list.iter().position(|names| names.contains(&w));
    is(word).or_else(|| word.strip_suffix('s').and_then(is)).map(|i| i as u32)
}

fn date(word: &str) -> Option<NaiveDate> {
    if let Ok(d) = word.parse() {
        return Some(d);
    }
    let parts: Vec<u32> = word.split('/').map(str::parse).collect::<Result<_, _>>().ok()?;
    match parts[..] {
        [d, m, y] => NaiveDate::from_ymd_opt(if y < 100 { 2000 + y } else { y } as i32, m, d),
        _ => None,
    }
}

impl Rule {
    fn parse(text: &str) -> Option<Self> {
        let mut rule = Self::default();
        let text = crate::plain(text);
        let every_day = ["tous les jours", "7 jours / 7", "7 jours sur 7", "7j/7", "every day", "todos los dias"];
        if every_day.contains(&text.trim()) {
            return Some(rule);
        }
        // A hyphen between two words is a list; within a date, it stays.
        let words = text.split(|c: char| c.is_whitespace() || matches!(c, ',' | '\'' | '.' | ':' | '(' | ')' | '+' | '&')).flat_map(|w| {
            let whole = date(w).is_some();
            w.split(move |c| c == '-' && !whole).collect::<Vec<_>>()
        });
        let (mut to, mut last_day, mut last_month) = (false, None, None);
        for w in words.filter(|w| !w.is_empty()) {
            let was_to = std::mem::take(&mut to);
            if let Some(d) = place(&DAYS, w) {
                let from = last_day.filter(|_| was_to).unwrap_or(d);
                rule.days.extend((0..=(d + 7 - from) % 7).map(|i| (from + i) % 7));
                last_day = Some(d);
            } else if let Some(m) = place(&MONTHS, w) {
                let from = last_month.filter(|_| was_to).unwrap_or(m);
                rule.months.extend((0..=(m + 12 - from) % 12).map(|i| (from + i) % 12 + 1));
                last_month = Some(m);
            } else if was_to {
                // « du 1er avril au 15 novembre »: not told by the months alone.
                return None;
            } else if let Some(n) = place(&NTH, w) {
                rule.nth.push(n as i32 + 1);
            } else if let Some(d) = date(w) {
                rule.dates.push(d);
            } else {
                match w {
                    "paire" | "paires" | "even" | "par" | "pares" => rule.even = Some(true),
                    "impaire" | "impaires" | "odd" | "impar" | "impares" => rule.even = Some(false),
                    "dernier" | "last" | "ultimo" => rule.nth.push(-1),
                    w if TO.contains(&w) => to = true,
                    w if PLAIN.contains(&w) => {}
                    _ => return None,
                }
            }
        }
        // « du mercredi au … » cut short, or only a month: nothing to go by.
        let told = if rule.dates.is_empty() { !rule.days.is_empty() } else { rule.days.is_empty() && rule.even.is_none() && rule.nth.is_empty() && rule.months.is_empty() };
        (told && !to).then_some(rule)
    }

    pub fn holds(&self, day: NaiveDate) -> bool {
        if !self.dates.is_empty() {
            return self.dates.contains(&day);
        }
        let last = (day + chrono::Days::new(7)).month() != day.month();
        (self.days.is_empty() || self.days.contains(&day.weekday().num_days_from_monday()))
            && self.even.is_none_or(|e| (day.iso_week().week() % 2 == 0) == e)
            && (self.nth.is_empty() || self.nth.contains(&(day.day0() as i32 / 7 + 1)) || (last && self.nth.contains(&-1)))
            && (self.months.is_empty() || self.months.contains(&day.month()))
    }
}

/// The rules of a text, parted by semicolons; None when a part of it is not understood.
pub fn parse(text: &str) -> Option<Vec<Rule>> {
    let rules: Option<Vec<Rule>> = text.split([';', '\n']).map(str::trim).filter(|p| !p.is_empty()).map(Rule::parse).collect();
    rules.filter(|r| !r.is_empty())
}

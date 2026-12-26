//! The days of a collection as Publidata writes them, in the format of the opening hours of
//! OpenStreetMap: `week 2-52/2 Mo 12:00-17:00`, `Apr-Dec We[2,4]`, `2026 Dec 26 05:00-13:00`,
//! `2024 Jan 01-2024 May 12 week 01-53/2 Mo`, `Jan 01-Mar 14 off "Closed"`. Only what tells the
//! days and the first hour is kept; what is not understood gives nothing, rather than a wrong day.

use chrono::{Datelike, NaiveDate};

const MONTHS: [&str; 12] = ["jan", "feb", "mar", "apr", "may", "jun", "jul", "aug", "sep", "oct", "nov", "dec"];
const DAYS: [&str; 7] = ["mo", "tu", "we", "th", "fr", "sa", "su"];

#[derive(Debug, Clone, PartialEq)]
enum Token {
    Number(i32),
    /// Minutes since midnight.
    Time(u16),
    Word(String),
    Sign(char),
}

fn tokens(text: &str) -> Option<Vec<Token>> {
    let mut out = vec![];
    let chars: Vec<char> = text.chars().collect();
    let mut i = 0;
    while i < chars.len() {
        let c = chars[i];
        let run = |from: usize, of: fn(&char) -> bool| chars[from..].iter().take_while(|c| of(c)).count();
        if c.is_whitespace() || c == ':' {
            i += 1;
        } else if c == '"' {
            // A comment.
            i += 2 + run(i + 1, |c| *c != '"');
        } else if c.is_ascii_digit() {
            let n = run(i, char::is_ascii_digit);
            let number = |from: usize, n: usize| chars[from..from + n].iter().collect::<String>().parse::<i32>().ok();
            let value = number(i, n)?;
            i += n;
            let minutes = if chars.get(i) == Some(&':') { run(i + 1, char::is_ascii_digit) } else { 0 };
            if minutes == 2 {
                out.push(Token::Time(u16::try_from(value * 60 + number(i + 1, 2)?).ok().filter(|t| *t <= 48 * 60)?));
                i += 3;
            } else {
                out.push(Token::Number(value));
            }
        } else if c.is_ascii_alphabetic() {
            let n = run(i, char::is_ascii_alphabetic);
            out.push(Token::Word(chars[i..i + n].iter().collect::<String>().to_ascii_lowercase()));
            i += n;
        } else if matches!(c, ',' | '-' | '/' | '[' | ']') {
            out.push(Token::Sign(c));
            i += 1;
        } else {
            return None;
        }
    }
    Some(out)
}

/// One end of a stretch of dates; without a year, it comes back each year.
#[derive(Debug, Clone, Copy, PartialEq)]
struct End {
    year: Option<i32>,
    month: u32,
    day: u32,
}

/// The days of one rule, and its first hour.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Rule {
    years: Vec<(i32, i32)>,
    dates: Vec<(End, End)>,
    /// From, to, every.
    weeks: Vec<(u32, u32, u32)>,
    /// The day of the week, and which ones of the month (negative from its end); none for all.
    days: Vec<(u32, Vec<i32>)>,
    pub start: Option<u16>,
    /// The rule takes days away.
    pub off: bool,
}

struct Reader {
    tokens: Vec<Token>,
    at: usize,
}

impl Reader {
    fn peek(&self, ahead: usize) -> Option<&Token> {
        self.tokens.get(self.at + ahead)
    }

    fn sign(&mut self, c: char) -> bool {
        let is = self.peek(0) == Some(&Token::Sign(c));
        self.at += usize::from(is);
        is
    }

    fn number(&mut self) -> Option<i32> {
        let Some(Token::Number(n)) = self.peek(0) else { return None };
        let n = *n;
        self.at += 1;
        Some(n)
    }

    /// The place of the word ahead in a list, without taking it.
    fn word_of(&self, ahead: usize, list: &[&str]) -> Option<u32> {
        let Some(Token::Word(w)) = self.peek(ahead) else { return None };
        list.iter().position(|x| x == w).map(|i| i as u32)
    }

    fn is_year(&self, ahead: usize) -> bool {
        matches!(self.peek(ahead), Some(Token::Number(n)) if (1900..2200).contains(n))
    }

    /// `[year] month [day]`, or a day alone after `before`: the end of a stretch, or one more date.
    fn end(&mut self, before: Option<End>) -> Option<(End, bool)> {
        let year = if self.is_year(0) && self.word_of(1, &MONTHS).is_some() { self.number() } else { None }.or(before.and_then(|b| b.year));
        let month = match self.word_of(0, &MONTHS) {
            Some(m) => {
                self.at += 1;
                m + 1
            }
            None => {
                let day = self.number().filter(|d| (1..=31).contains(d))?;
                return Some((End { year, month: before?.month, day: day as u32 }, true));
            }
        };
        let day = if matches!(self.peek(0), Some(Token::Number(d)) if (1..=31).contains(d)) { self.number() } else { None };
        Some((End { year, month, day: day.unwrap_or(1) as u32 }, day.is_some()))
    }

    fn dates(&mut self, out: &mut Vec<(End, End)>) -> Option<()> {
        let mut before = None;
        loop {
            let (from, exact) = self.end(before)?;
            let (to, exact) = if self.sign('-') { self.end(Some(from))? } else { (from, exact) };
            out.push((from, if exact { to } else { End { day: 31, ..to } }));
            before = Some(to);
            let more = self.word_of(1, &MONTHS).is_some() || matches!(self.peek(1), Some(Token::Number(_)));
            if !(more && self.sign(',')) {
                return Some(());
            }
        }
    }

    fn years(&mut self, out: &mut Vec<(i32, i32)>) -> Option<()> {
        loop {
            let from = self.number()?;
            let to = if self.is_year(1) && self.sign('-') { self.number()? } else { from };
            out.push((from, to));
            if !(self.is_year(1) && self.sign(',')) {
                return Some(());
            }
        }
    }

    fn weeks(&mut self, out: &mut Vec<(u32, u32, u32)>) -> Option<()> {
        loop {
            let week = |n: i32| u32::try_from(n).ok().filter(|n| (1..=53).contains(n));
            let from = week(self.number()?)?;
            let to = if self.sign('-') { week(self.number()?)? } else { from };
            let every = if self.sign('/') { week(self.number()?)? } else { 1 };
            out.push((from, to, every));
            if !(matches!(self.peek(1), Some(Token::Number(_))) && self.sign(',')) {
                return Some(());
            }
        }
    }

    fn days(&mut self, out: &mut Vec<(u32, Vec<i32>)>) -> Option<()> {
        loop {
            let from = self.word_of(0, &DAYS)?;
            self.at += 1;
            let mut nth = vec![];
            if self.sign('-') {
                let to = self.word_of(0, &DAYS)?;
                self.at += 1;
                out.extend((0..7).map(|i| (from + i) % 7).take(((to + 7 - from) % 7 + 1) as usize).map(|d| (d, vec![])));
            } else {
                if self.sign('[') {
                    loop {
                        let last = self.sign('-');
                        let a = self.number().filter(|n| (1..=5).contains(n))?;
                        let b = if !last && self.sign('-') { self.number().filter(|n| (1..=5).contains(n))? } else { a };
                        nth.extend((a..=b).map(|n| if last { -n } else { n }));
                        if self.sign(']') {
                            break;
                        }
                        self.sign(',').then_some(())?;
                    }
                }
                out.push((from, nth));
            }
            if !(self.word_of(1, &DAYS).is_some() && self.sign(',')) {
                return Some(());
            }
        }
    }
}

impl Rule {
    fn parse(text: &str) -> Option<Self> {
        let mut r = Reader { tokens: tokens(text)?, at: 0 };
        let mut rule = Self::default();
        while let Some(token) = r.peek(0).cloned() {
            match token {
                Token::Number(_) if r.is_year(0) && r.word_of(1, &MONTHS).is_none() => r.years(&mut rule.years)?,
                Token::Number(_) if r.is_year(0) => r.dates(&mut rule.dates)?,
                Token::Word(w) if MONTHS.contains(&w.as_str()) => r.dates(&mut rule.dates)?,
                Token::Word(w) if DAYS.contains(&w.as_str()) => r.days(&mut rule.days)?,
                Token::Word(w) if w == "week" => {
                    r.at += 1;
                    r.weeks(&mut rule.weeks)?;
                }
                Token::Word(w) if w == "off" || w == "closed" => {
                    r.at += 1;
                    rule.off = true;
                }
                Token::Time(t) => {
                    rule.start = Some(rule.start.map_or(t, |s| s.min(t)));
                    r.at += 1;
                    if r.sign('-') {
                        matches!(r.peek(0), Some(Token::Time(_))).then_some(())?;
                        r.at += 1;
                    }
                    if matches!(r.peek(1), Some(Token::Time(_))) {
                        r.sign(',');
                    }
                }
                _ => return None,
            }
        }
        (rule != Self::default()).then_some(rule)
    }

    pub fn holds(&self, day: NaiveDate) -> bool {
        let within = |(from, to): &(End, End)| {
            let (a, b, d) = ((from.month, from.day), (to.month, to.day), (day.month(), day.day()));
            match (from.year, to.year) {
                (Some(x), Some(y)) => (x, a) <= (day.year(), d) && (day.year(), d) <= (y, b),
                // Over the new year.
                _ if a > b => d >= a || d <= b,
                _ => a <= d && d <= b,
            }
        };
        let week = day.iso_week().week();
        let nth = |list: &[i32]| {
            let last = (day + chrono::Days::new(7)).month() != day.month();
            let from_end = if last { -1 } else { -1 - (1..5).take_while(|n| (day + chrono::Days::new(7 * n)).month() == day.month()).count() as i32 };
            list.is_empty() || list.contains(&(day.day0() as i32 / 7 + 1)) || list.contains(&from_end)
        };
        (self.years.is_empty() || self.years.iter().any(|(a, b)| (*a..=*b).contains(&day.year())))
            && (self.dates.is_empty() || self.dates.iter().any(within))
            && (self.weeks.is_empty() || self.weeks.iter().any(|(a, b, every)| (*a..=*b).contains(&week) && (week - a).is_multiple_of(*every)))
            && (self.days.is_empty() || self.days.iter().any(|(d, n)| *d == day.weekday().num_days_from_monday() && nth(n)))
    }
}

/// The rules of a text; None when a part of it is not understood.
pub fn parse(text: &str) -> Option<Vec<Rule>> {
    let rules: Option<Vec<Rule>> = text.split(';').map(str::trim).filter(|p| !p.is_empty()).map(Rule::parse).collect();
    rules.filter(|r| !r.is_empty())
}

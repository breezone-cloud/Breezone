//! The tables of a dump of MariaDB (`mysqldump`), read as it goes by: those wanted are kept, the
//! others (the history, by far the largest) go by. Not a parser of SQL: only what a dump is made of,
//! its tables and their rows.

use std::collections::HashMap;
use std::io::{self, BufRead};

use super::table::{Row, MAX_ROWS, MAX_VALUE};

/// The start of a statement, up to its first parenthesis.
const MAX_HEAD: usize = 64 * 1024;

struct Bytes<R> {
    inner: R,
}

impl<R: BufRead> Bytes<R> {
    fn next(&mut self) -> io::Result<Option<u8>> {
        let b = self.inner.fill_buf()?.first().copied();
        if b.is_some() {
            self.inner.consume(1);
        }
        Ok(b)
    }

    /// The start of a statement and what ended it: `(`, `;` or the end of the line.
    fn head(&mut self) -> io::Result<Option<(String, u8)>> {
        let mut out = vec![];
        while let Some(b) = self.next()? {
            if matches!(b, b'(' | b';' | b'\n') {
                return Ok(Some((String::from_utf8_lossy(&out).trim().to_string(), b)));
            }
            if out.len() < MAX_HEAD {
                out.push(b);
            }
        }
        Ok((!out.is_empty()).then(|| (String::from_utf8_lossy(&out).trim().to_string(), b'\n')))
    }

    /// The end of the line, let go by.
    fn line(&mut self) -> io::Result<()> {
        loop {
            let buf = self.inner.fill_buf()?;
            if buf.is_empty() {
                return Ok(());
            }
            let (n, done) = buf.iter().position(|b| *b == b'\n').map_or((buf.len(), false), |n| (n + 1, true));
            self.inner.consume(n);
            if done {
                return Ok(());
            }
        }
    }

    /// The text of a string, its quote already read, `keep` or not.
    fn string(&mut self, keep: bool) -> io::Result<Option<String>> {
        let mut out = vec![];
        let mut whole = true;
        while let Some(b) = self.next()? {
            let b = match b {
                b'\'' if self.inner.fill_buf()?.first() == Some(&b'\'') => {
                    self.inner.consume(1);
                    b'\''
                }
                b'\'' => return Ok((keep && whole).then(|| String::from_utf8_lossy(&out).into_owned())),
                b'\\' => match self.next()?.ok_or(io::ErrorKind::UnexpectedEof)? {
                    b'n' => b'\n',
                    b'r' => b'\r',
                    b't' => b'\t',
                    b'0' => 0,
                    b'Z' => 0x1a,
                    b => b,
                },
                b => b,
            };
            if keep && whole {
                out.push(b);
                whole = out.len() <= MAX_VALUE;
            }
        }
        Err(io::ErrorKind::UnexpectedEof.into())
    }

    /// The rows after `VALUES`; `inside`: the parenthesis of the first one is already read.
    fn rows(&mut self, mut inside: bool, mut take: Option<&mut dyn FnMut(Vec<Option<String>>)>) -> io::Result<()> {
        let mut values = vec![];
        let mut bare = String::new();
        let mut value: Option<String> = None;
        while let Some(b) = self.next()? {
            match b {
                b';' if !inside => return Ok(()),
                b'(' if !inside => inside = true,
                _ if !inside => {}
                b'\'' => {
                    value = self.string(take.is_some())?;
                    // What came before says how it is written (`_binary`).
                    bare.clear();
                    bare.push('\'');
                }
                b',' | b')' => {
                    let word = std::mem::take(&mut bare);
                    let word = word.trim();
                    values.push(if word.starts_with('\'') { value.take() } else { Some(word.to_string()).filter(|w| !w.is_empty() && !w.eq_ignore_ascii_case("NULL")) });
                    if b == b')' {
                        inside = false;
                        let row = std::mem::take(&mut values);
                        if let Some(take) = take.as_mut() {
                            take(row);
                        }
                    }
                }
                b if !bare.starts_with('\'') && bare.len() < 64 => bare.push(char::from(b)),
                _ => {}
            }
        }
        Err(io::ErrorKind::UnexpectedEof.into())
    }
}

/// The name between the first backquotes after `start`.
fn named<'a>(head: &'a str, start: &str) -> Option<&'a str> {
    let rest = head.strip_prefix(start)?.trim_start();
    rest.strip_prefix("IF NOT EXISTS").unwrap_or(rest).trim_start().strip_prefix('`')?.split('`').next()
}

/// The rows of the tables `wanted`, by table.
pub fn read(input: impl BufRead, wanted: &[&str]) -> io::Result<HashMap<String, Vec<Row>>> {
    let mut b = Bytes { inner: input };
    let mut columns: HashMap<String, Vec<String>> = HashMap::new();
    let mut out: HashMap<String, Vec<Row>> = HashMap::new();
    while let Some((head, end)) = b.head()? {
        if let (Some(table), b'(') = (named(&head, "CREATE TABLE"), end) {
            b.line()?;
            let mut list = vec![];
            // A column a line, then its keys, then the parenthesis.
            while let Some((line, end)) = b.head()? {
                if end != b'\n' {
                    b.line()?;
                }
                if line.starts_with(')') {
                    break;
                }
                if let Some(c) = line.strip_prefix('`').and_then(|l| l.split('`').next()) {
                    list.push(c.to_string());
                }
            }
            columns.insert(table.to_string(), list);
        } else if let Some(table) = named(&head, "INSERT INTO") {
            let table = table.to_string();
            let mut inside = end == b'(';
            if inside && !head.to_ascii_uppercase().ends_with("VALUES") {
                // Its columns, then its rows.
                let mut names = String::new();
                while let Some(c) = b.next()?.filter(|c| *c != b')') {
                    names.push(char::from(c));
                }
                columns.insert(table.clone(), names.split(',').map(|n| n.trim().trim_matches('`').to_string()).collect());
                inside = false;
            }
            if wanted.contains(&table.as_str()) {
                let names = columns.get(&table).cloned().unwrap_or_default();
                let rows = out.entry(table).or_default();
                let mut take = |values: Vec<Option<String>>| {
                    if rows.len() < MAX_ROWS {
                        rows.push(Row::new(names.iter().cloned().zip(values).filter_map(|(n, v)| Some((n, v?)))));
                    }
                };
                b.rows(inside, Some(&mut take))?;
            } else {
                b.rows(inside, None)?;
            }
        } else if end == b'(' {
            b.line()?;
        }
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    const DUMP: &str = r#"/*M!999999\- enable the sandbox mode */
-- MariaDB dump (made up); not a table
DROP TABLE IF EXISTS `history`;
CREATE TABLE `history` (
  `cmd_id` int(11) NOT NULL,
  `value` varchar(127) DEFAULT NULL,
  PRIMARY KEY (`cmd_id`)
) ENGINE=InnoDB;
INSERT INTO `history` VALUES
(1,'); INSERT INTO `object` VALUES (9,\'no\');'),
(2,NULL);
CREATE TABLE `object` (
  `id` int(11) NOT NULL AUTO_INCREMENT,
  `name` varchar(45) NOT NULL DEFAULT '(none);',
  `father_id` int(11) DEFAULT NULL,
  PRIMARY KEY (`id`),
  CONSTRAINT `fk` FOREIGN KEY (`father_id`) REFERENCES `object` (`id`)
) ENGINE=InnoDB;
LOCK TABLES `object` WRITE;
INSERT INTO `object` VALUES (1,'L\'étage (nord), \"haut\"',NULL),(2,'a\\b''c
d',1);
INSERT INTO `object` VALUES
(3,'',-2.5);
INSERT INTO `other` (`id`, `text`) VALUES (4,_binary 'x\ny');
UNLOCK TABLES;
"#;

    #[test]
    fn the_rows_wanted_are_read_whatever_their_text() {
        let t = read(DUMP.as_bytes(), &["object", "other"]).unwrap();
        let rows: Vec<_> = t["object"].iter().map(|r| (r.int("id"), r.text("name"), r.some("father_id"))).collect();
        assert_eq!(rows, [(1, "L'étage (nord), \"haut\"", None), (2, "a\\b'c\nd", Some("1".into())), (3, "", Some("-2.5".into()))]);
        assert_eq!((t["other"][0].int("id"), t["other"][0].text("text")), (4, "x\ny"));
        assert!(!t.contains_key("history"));
        assert!(read(&DUMP.as_bytes()[..DUMP.find("haut").unwrap()], &["object"]).is_err(), "cut short");
    }
}

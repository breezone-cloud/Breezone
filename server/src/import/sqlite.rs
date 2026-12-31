//! The SQLite database of another box. It cannot be read as it comes: it is put aside in a folder of
//! its own, that only this server reads, and removed as soon as it is read (or at the next start, if
//! this one was cut short).
//!
//! The file is not trusted: its tables are only read, whatever its views and triggers, and the names
//! inside an archive are only compared, never used as paths.

use std::fs::{self, File};
use std::io::{self, Read, Write};
use std::path::{Path, PathBuf};

use sqlx::sqlite::{SqliteConnectOptions, SqliteConnection};
use sqlx::{AssertSqlSafe, ConnectOptions, Connection, Row as _};

use super::table::{Row, MAX_ROWS, MAX_VALUE};
use super::{broken, clean, ReadError};

/// The largest database put aside.
const MAX_DATABASE: u64 = 8 * 1024 * 1024 * 1024;
/// Entries gone through of an archive, and databases kept of it.
const MAX_ENTRIES: usize = 100_000;
const MAX_DATABASES: usize = 8;
const MAGIC: &[u8] = b"SQLite format 3\0";

/// Where databases are put aside.
pub fn aside(data_dir: &Path) -> PathBuf {
    data_dir.join("import")
}

/// Removes what a server stopped in the middle of a reading left.
pub fn sweep(data_dir: &Path) {
    let _ = fs::remove_dir_all(aside(data_dir));
}

/// A folder of its own, removed with what it holds.
struct Folder(PathBuf);

impl Folder {
    fn new(parent: &Path) -> io::Result<Self> {
        let mut id = [0u8; 16];
        rand::fill(&mut id[..]);
        let path = parent.join(hex::encode(id));
        fs::create_dir_all(parent)?;
        let mut make = fs::DirBuilder::new();
        #[cfg(unix)]
        std::os::unix::fs::DirBuilderExt::mode(&mut make, 0o700);
        make.create(&path)?;
        Ok(Folder(path))
    }
}

impl Drop for Folder {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

/// The database of a box, open for reading.
pub struct Database {
    runtime: tokio::runtime::Runtime,
    connection: Option<SqliteConnection>,
    _folder: Folder,
}

impl Drop for Database {
    fn drop(&mut self) {
        if let Some(c) = self.connection.take() {
            let _ = self.runtime.block_on(c.close());
        }
    }
}

/// Reads up to so much, then says it is too big.
struct Capped<R> {
    inner: R,
    left: u64,
}

const TOO_BIG: &str = "database too big";

impl<R: Read> Read for Capped<R> {
    fn read(&mut self, buf: &mut [u8]) -> io::Result<usize> {
        let n = self.inner.read(buf)?;
        self.left = self.left.checked_sub(n as u64).ok_or_else(|| io::Error::other(TOO_BIG))?;
        Ok(n)
    }
}

fn copy(from: &mut impl Read, to: &Path) -> Result<(), ReadError> {
    let mut file = File::create_new(to).map_err(broken)?;
    io::copy(from, &mut file).and_then(|_| file.flush()).map_err(|e| if e.to_string() == TOO_BIG { ReadError::TooBig("SQLite".into()) } else { broken(e) })
}

/// The first bytes of `input`, given back in front of it.
fn peek<R: Read>(mut input: R) -> io::Result<(Vec<u8>, impl Read)> {
    let mut head = Vec::with_capacity(MAGIC.len());
    input.by_ref().take(MAGIC.len() as u64).read_to_end(&mut head)?;
    Ok((head.clone(), io::Cursor::new(head).chain(input)))
}

/// Puts aside the database `input` is (as it is, zipped, or in an archive of the folder of the box)
/// and opens it. `table`: one it must have, which tells it from another.
pub fn open<R: Read>(input: R, aside: &Path, table: &str) -> Result<Database, ReadError> {
    let folder = Folder::new(aside).map_err(broken)?;
    let mut input = Capped { inner: input, left: MAX_DATABASE };
    let (head, input) = peek(&mut input).map_err(broken)?;
    let found = if head.starts_with(&[0x1f, 0x8b]) {
        let (head, plain) = peek(flate2::read::GzDecoder::new(input)).map_err(|_| ReadError::NotABackup)?;
        take(&head, Capped { inner: plain, left: MAX_DATABASE }, &folder.0)?
    } else {
        take(&head, input, &folder.0)?
    };
    if found.is_empty() {
        return Err(ReadError::NotABackup);
    }
    let runtime = tokio::runtime::Builder::new_current_thread().enable_all().build().map_err(broken)?;
    let mut db = Database { runtime, connection: None, _folder: folder };
    let mut why = None;
    for path in found {
        let options = SqliteConnectOptions::new().filename(&path).pragma("trusted_schema", "OFF").pragma("cell_size_check", "ON").disable_statement_logging();
        match db.runtime.block_on(options.connect()) {
            Ok(c) => db.connection = Some(c),
            Err(e) => {
                why = Some(broken(e));
                continue;
            }
        }
        match db.columns(table) {
            Ok(c) if !c.is_empty() => return Ok(db),
            Ok(_) => {}
            Err(e) => why = Some(e),
        }
    }
    Err(why.unwrap_or(ReadError::NoConfiguration))
}

/// Writes the databases of `input`, which starts with `head`, in `folder`.
fn take(head: &[u8], mut input: impl Read, folder: &Path) -> Result<Vec<PathBuf>, ReadError> {
    if head.starts_with(MAGIC) {
        let path = folder.join("0.db");
        copy(&mut input, &path)?;
        return Ok(vec![path]);
    }
    // Under numbers of our own: the names of the archive only tell which journal goes with which.
    let (mut names, mut found): (Vec<String>, Vec<PathBuf>) = (vec![], vec![]);
    for (n, entry) in tar::Archive::new(input).entries().map_err(|_| ReadError::NotABackup)?.enumerate() {
        if n >= MAX_ENTRIES {
            return Err(broken("too many files"));
        }
        let mut entry = entry.map_err(|e| match e.to_string() == TOO_BIG {
            true => ReadError::TooBig("SQLite".into()),
            false if n == 0 => ReadError::NotABackup,
            false => broken(e),
        })?;
        let name = clean(&entry.path_bytes());
        let (base, journal) = name.strip_suffix("-wal").map_or((name.as_str(), false), |b| (b, true));
        if !entry.header().entry_type().is_file() || !base.ends_with(".db") {
            continue;
        }
        let i = names.iter().position(|b| b == base).unwrap_or_else(|| {
            names.push(base.to_string());
            names.len() - 1
        });
        if i >= MAX_DATABASES {
            continue;
        }
        let path = folder.join(format!("{i}.db"));
        if journal {
            copy(&mut entry, &folder.join(format!("{i}.db-wal")))?;
        } else {
            let (head, mut entry) = peek(entry).map_err(broken)?;
            if head.starts_with(MAGIC) && !found.contains(&path) {
                copy(&mut entry, &path)?;
                found.push(path);
            }
        }
    }
    Ok(found)
}

impl Database {
    fn rows(&mut self, sql: String) -> Result<Vec<sqlx::sqlite::SqliteRow>, ReadError> {
        let Some(c) = &mut self.connection else { return Ok(vec![]) };
        self.runtime.block_on(sqlx::query(AssertSqlSafe(sql)).fetch_all(c)).map_err(broken)
    }

    /// The columns of a table; none when it is not there (a view is not one).
    fn columns(&mut self, table: &str) -> Result<Vec<String>, ReadError> {
        let sql = format!("SELECT c.name FROM sqlite_master t, pragma_table_info(t.name) c WHERE t.type = 'table' AND t.name = '{table}'");
        Ok(self.rows(sql)?.iter().filter_map(|r| r.try_get::<String, _>(0).ok()).collect())
    }

    /// The rows of a table, in order: only these columns, those it has not left out.
    pub fn table(&mut self, table: &str, columns: &[&str]) -> Result<Vec<Row>, ReadError> {
        let there = self.columns(table)?;
        let columns: Vec<&str> = columns.iter().filter(|c| there.iter().any(|t| t == *c)).copied().collect();
        if columns.is_empty() {
            return Ok(vec![]);
        }
        let list = columns.iter().map(|c| format!("CASE WHEN length(\"{c}\") <= {MAX_VALUE} THEN CAST(\"{c}\" AS TEXT) END")).collect::<Vec<_>>().join(", ");
        let rows = self.rows(format!("SELECT {list} FROM \"{table}\" ORDER BY rowid LIMIT {MAX_ROWS}"))?;
        Ok(rows.iter().map(|r| Row::new(columns.iter().enumerate().filter_map(|(n, c)| Some((c.to_string(), r.try_get::<Option<String>, _>(n).ok().flatten()?))))).collect())
    }
}

#[cfg(test)]
pub(super) mod tests {
    use super::*;

    /// A database made of these statements, as a file would hold it.
    pub fn made(sql: &str) -> Vec<u8> {
        let folder = Folder::new(&crate::scratch::dir()).unwrap();
        let path = folder.0.join("made.db");
        let runtime = tokio::runtime::Builder::new_current_thread().enable_all().build().unwrap();
        runtime.block_on(async {
            let mut c = SqliteConnectOptions::new().filename(&path).create_if_missing(true).connect().await.unwrap();
            sqlx::raw_sql(AssertSqlSafe(sql.to_string())).execute(&mut c).await.unwrap();
            c.close().await.unwrap();
        });
        fs::read(&path).unwrap()
    }

    fn zipped(data: &[u8]) -> Vec<u8> {
        let mut gz = flate2::write::GzEncoder::new(vec![], flate2::Compression::fast());
        gz.write_all(data).unwrap();
        gz.finish().unwrap()
    }

    fn archive(files: &[(&str, &[u8])]) -> Vec<u8> {
        let mut out = tar::Builder::new(vec![]);
        for (name, data) in files {
            let mut h = tar::Header::new_gnu();
            h.set_size(data.len() as u64);
            h.set_mode(0o600);
            out.append_data(&mut h, name, *data).unwrap();
        }
        out.into_inner().unwrap()
    }

    #[test]
    fn a_database_is_read_however_it_comes_then_removed() {
        let aside = crate::scratch::dir().join("aside-1");
        let db = made("CREATE TABLE home (id INTEGER, name TEXT); INSERT INTO home VALUES (1, ' Salon '), (2, NULL);");
        let other = made("CREATE TABLE other (id INTEGER);");
        for file in [db.clone(), zipped(&db), archive(&[("./old.db", &other), ("./box/home.db", &db)]), zipped(&archive(&[("home.db", &db)]))] {
            let mut d = open(&file[..], &aside, "home").unwrap_or_else(|e| panic!("{e:?}"));
            assert_eq!(fs::read_dir(&aside).unwrap().count(), 1);
            let rows = d.table("home", &["id", "name", "absent"]).unwrap();
            assert_eq!((rows.len(), rows[0].int("id"), rows[0].text("name"), rows[1].some("name"), rows[0].text("absent")), (2, 1, "Salon", None, ""));
            assert!(d.table("nothing", &["id"]).unwrap().is_empty());
            drop(d);
            assert_eq!(fs::read_dir(&aside).unwrap().count(), 0, "nothing stays");
        }
        assert!(matches!(open(&other[..], &aside, "home"), Err(ReadError::NoConfiguration)));
        assert!(matches!(open(&b"hello, neither a database nor an archive"[..], &aside, "home"), Err(ReadError::NotABackup | ReadError::Broken(_))));
        let mut cut = db.clone();
        cut.truncate(db.len() / 2);
        assert!(open(&cut[..], &aside, "home").and_then(|mut d| d.table("home", &["id"])).is_err());
        assert_eq!(fs::read_dir(&aside).unwrap().count(), 0, "nor what could not be read");
    }

    #[test]
    fn what_is_only_in_the_journal_is_read_too() {
        // Copied while its box runs: the last changes are in the journal beside it.
        let folder = Folder::new(&crate::scratch::dir()).unwrap();
        let path = folder.0.join("live.db");
        let runtime = tokio::runtime::Builder::new_current_thread().enable_all().build().unwrap();
        let (db, wal) = runtime.block_on(async {
            let mut c = SqliteConnectOptions::new().filename(&path).create_if_missing(true).pragma("journal_mode", "WAL").connect().await.unwrap();
            sqlx::raw_sql("CREATE TABLE home (id INTEGER); PRAGMA wal_checkpoint; INSERT INTO home VALUES (7);").execute(&mut c).await.unwrap();
            (fs::read(&path).unwrap(), fs::read(folder.0.join("live.db-wal")).unwrap())
        });
        let aside = crate::scratch::dir().join("aside-2");
        for files in [vec![("a/live.db", &db[..]), ("a/live.db-wal", &wal)], vec![("a/live.db-wal", &wal[..]), ("a/live.db", &db)]] {
            let mut d = open(&archive(&files)[..], &aside, "home").unwrap_or_else(|e| panic!("{e:?}"));
            assert_eq!(d.table("home", &["id"]).unwrap().first().map(|r| r.int("id")), Some(7));
        }
    }
}

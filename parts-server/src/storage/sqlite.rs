//! SQLite storage: one database file with indexed parts (models stored apart from
//! the part data, so searches do not load them), history, accounts and files. Part
//! data, models, history entries and files are stored compressed ([`packed`]).

mod packed;

use super::{join_models, model_flags, model_flags_of_json, search_text, split_models, Backend, Change, HistoryLimit, Snapshot, StoredFile, Trimmed};
use crate::auth::Account;
use openecraft_parts::portal::{Catalog, HistoryEntry, Submission};
use openecraft_parts::Part;
use packed::{pack, pack_file, unpack, unpack_file, unpack_optional};
use rusqlite::types::{Value, ValueRef};
use rusqlite::{params, params_from_iter, Connection, OptionalExtension};
use serde::de::DeserializeOwned;
use std::collections::{HashMap, HashSet};
use std::io;
use std::path::{Path, PathBuf};

const SCHEMA: &str = "
CREATE TABLE IF NOT EXISTS meta (key TEXT PRIMARY KEY, value TEXT NOT NULL);
CREATE TABLE IF NOT EXISTS parts (
    number TEXT PRIMARY KEY,
    search TEXT NOT NULL,
    catalog TEXT NOT NULL,
    data TEXT NOT NULL,
    models TEXT
);
CREATE INDEX IF NOT EXISTS parts_catalog ON parts(catalog);
CREATE INDEX IF NOT EXISTS parts_number_lower ON parts(lower(number));
CREATE TABLE IF NOT EXISTS history (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    number TEXT NOT NULL,
    entry TEXT NOT NULL,
    part TEXT
);
CREATE INDEX IF NOT EXISTS history_number ON history(number, id);
CREATE TABLE IF NOT EXISTS catalogs (id TEXT PRIMARY KEY COLLATE NOCASE, data TEXT NOT NULL);
CREATE TABLE IF NOT EXISTS accounts (name TEXT PRIMARY KEY, data TEXT NOT NULL);
CREATE TABLE IF NOT EXISTS favorites (user TEXT PRIMARY KEY, data TEXT NOT NULL);
CREATE TABLE IF NOT EXISTS libraries (name TEXT PRIMARY KEY, data TEXT NOT NULL);
CREATE TABLE IF NOT EXISTS submissions (id TEXT PRIMARY KEY, data TEXT NOT NULL);
CREATE TABLE IF NOT EXISTS files (id TEXT PRIMARY KEY, name TEXT NOT NULL, data BLOB NOT NULL, packed INTEGER NOT NULL DEFAULT 0);
CREATE TABLE IF NOT EXISTS part_models (number TEXT PRIMARY KEY, flags INTEGER NOT NULL);
";

/// Removes the entries of one part (`?1`) the limit (`?2` kept, `?3` time) removes;
/// the newest entry stays.
const TRIM_PART: &str = "DELETE FROM history WHERE id IN (SELECT id FROM (
    SELECT id, ROW_NUMBER() OVER (ORDER BY id DESC) AS n, json_extract(entry, '$.time') AS time FROM history WHERE number = ?1
) WHERE n > ?2 OR (n > 1 AND time < ?3))";

/// The entries of all parts the limit (`?1` kept, `?2` time) removes.
const TRIM_ALL: &str = "INSERT INTO trimmed SELECT id FROM (
    SELECT id, ROW_NUMBER() OVER (PARTITION BY number ORDER BY id DESC) AS n, json_extract(entry, '$.time') AS time FROM history
) WHERE n > ?1 OR (n > 1 AND time < ?2)";

/// The ids of the files a stored part (JSON) refers to; the rest of it is skipped.
fn attachment_ids(text: &str) -> io::Result<impl Iterator<Item = String>> {
    #[derive(serde::Deserialize)]
    struct FileRef {
        #[serde(default)]
        id: String,
    }
    #[derive(serde::Deserialize)]
    struct Files {
        #[serde(default)]
        attachments: Vec<FileRef>,
    }
    Ok(parse::<Files>(text)?.attachments.into_iter().map(|a| a.id))
}

pub struct SqliteBackend {
    conn: Connection,
    revision: u64,
    /// The database file (`None`: in memory).
    path: Option<PathBuf>,
    /// Counts the changes, so that a compaction sees whether there were any meanwhile.
    generation: u64,
}

/// A copy of the database without its free space (`VACUUM INTO`), made on a
/// connection of its own so that requests go on meanwhile; the backend then takes it
/// in place of the database ([`Backend::finish_compaction`]).
pub struct Compaction {
    source: PathBuf,
    target: PathBuf,
    generation: u64,
}

impl Compaction {
    /// Copies the database, compresses the rows earlier versions stored plain in the
    /// copy and compacts it.
    pub fn copy(&self) -> io::Result<()> {
        // The copy holds the password hashes: created empty for this user only, before
        // `VACUUM INTO` fills it (it takes the permissions of the database when it is
        // put in place).
        let mut file = std::fs::OpenOptions::new();
        file.write(true).create_new(true);
        #[cfg(unix)]
        std::os::unix::fs::OpenOptionsExt::mode(&mut file, 0o600);
        file.open(&self.target)?;
        let conn = Connection::open(&self.source).map_err(err)?;
        conn.execute("VACUUM INTO ?1", [self.target.to_string_lossy()]).map_err(err)?;
        drop(conn);
        let copy = Connection::open(&self.target).map_err(err)?;
        migrate_files(&copy)?;
        if packed::repack(&copy)? > 0 {
            copy.execute_batch("VACUUM").map_err(err)?;
        }
        Ok(())
    }

    /// Removes the copy.
    pub fn discard(self) {
        remove_if_present(&self.target).ok();
    }
}

fn remove_if_present(path: &Path) -> io::Result<()> {
    match std::fs::remove_file(path) {
        Err(e) if e.kind() != io::ErrorKind::NotFound => Err(e),
        _ => Ok(()),
    }
}

/// Removes the compacted copies a server stopped while compacting left behind.
fn remove_copies(path: &Path) {
    let (Some(dir), Some(name)) = (path.parent(), path.file_name()) else { return };
    let prefix = format!("{}.compact-", name.to_string_lossy());
    let dir = if dir.as_os_str().is_empty() { Path::new(".") } else { dir };
    for entry in std::fs::read_dir(dir).into_iter().flatten().flatten() {
        if entry.file_name().to_string_lossy().starts_with(&prefix) {
            match std::fs::remove_file(entry.path()) {
                Ok(()) => log::info!("removed the unfinished compacted copy {}", entry.path().display()),
                Err(e) => log::warn!("unfinished compacted copy {} not removed: {e}", entry.path().display()),
            }
        }
    }
}

/// `path` with `suffix` added to its file name (`parts-db.sqlite-wal`).
fn with_suffix(path: &Path, suffix: &str) -> PathBuf {
    let mut name = path.as_os_str().to_owned();
    name.push(suffix);
    PathBuf::from(name)
}

/// Adds the column `packed` to the files of databases of earlier versions.
fn migrate_files(conn: &Connection) -> io::Result<()> {
    let has: bool = conn.query_row("SELECT EXISTS (SELECT 1 FROM pragma_table_info('files') WHERE name = 'packed')", [], |r| r.get(0)).map_err(err)?;
    if !has {
        conn.execute_batch("ALTER TABLE files ADD COLUMN packed INTEGER NOT NULL DEFAULT 0").map_err(err)?;
    }
    Ok(())
}

/// The limit as SQL parameters (kept, time).
fn limit_params(limit: HistoryLimit) -> (i64, Option<i64>) {
    (limit.keep.min(i64::MAX as usize) as i64, limit.before.map(|t| t.min(i64::MAX as u64) as i64))
}

fn err(e: impl std::fmt::Display) -> io::Error {
    io::Error::other(format!("database: {e}"))
}

fn json<T: serde::Serialize>(v: &T) -> io::Result<String> {
    serde_json::to_string(v).map_err(err)
}

fn parse<T: DeserializeOwned>(s: &str) -> io::Result<T> {
    serde_json::from_str(s).map_err(err)
}

/// `LIKE` pattern that matches the text literally.
fn like(word: &str) -> String {
    let escaped = word.replace('\\', "\\\\").replace('%', "\\%").replace('_', "\\_");
    format!("%{escaped}%")
}

impl SqliteBackend {
    pub fn open(path: &Path) -> io::Result<SqliteBackend> {
        if let Some(dir) = path.parent().filter(|d| !d.as_os_str().is_empty()) {
            std::fs::create_dir_all(dir)?;
        }
        remove_copies(path);
        SqliteBackend::init(SqliteBackend::connect(path)?, Some(path.to_path_buf()))
    }

    #[cfg(test)]
    pub fn in_memory() -> io::Result<SqliteBackend> {
        SqliteBackend::init(Connection::open_in_memory().map_err(err)?, None)
    }

    fn connect(path: &Path) -> io::Result<Connection> {
        let conn = Connection::open(path).map_err(err)?;
        conn.pragma_update_and_check(None, "journal_mode", "WAL", |_| Ok(())).map_err(err)?;
        Ok(conn)
    }

    fn init(conn: Connection, path: Option<PathBuf>) -> io::Result<SqliteBackend> {
        conn.execute_batch(SCHEMA).map_err(err)?;
        migrate_files(&conn)?;
        let revision: Option<String> = conn.query_row("SELECT value FROM meta WHERE key = 'revision'", [], |r| r.get(0)).optional().map_err(err)?;
        let revision = revision.and_then(|r| r.parse().ok()).unwrap_or(0);
        Ok(SqliteBackend { conn, revision, path, generation: 0 })
    }

    /// Closes the database, puts the copy in its place and opens it again. Nothing is
    /// replaced if the write-ahead log could not be written into the database first.
    fn replace_file(&mut self, path: &Path, copy: &Path) -> io::Result<()> {
        let busy: i64 = self.conn.query_row("PRAGMA wal_checkpoint(TRUNCATE)", [], |r| r.get(0)).map_err(err)?;
        if busy != 0 {
            return Err(err("the database is in use"));
        }
        if let Ok(meta) = std::fs::metadata(path) {
            // The database holds the password hashes: the copy keeps its permissions.
            std::fs::set_permissions(copy, meta.permissions())?;
        }
        let old = std::mem::replace(&mut self.conn, Connection::open_in_memory().map_err(err)?);
        if let Err((conn, e)) = old.close() {
            self.conn = conn;
            return Err(err(e));
        }
        let wal = with_suffix(path, "-wal");
        let moved = if std::fs::metadata(&wal).is_ok_and(|m| m.len() > 0) {
            Err(err("the write-ahead log is not empty"))
        } else {
            remove_if_present(&wal).and_then(|_| remove_if_present(&with_suffix(path, "-shm"))).and_then(|_| std::fs::rename(copy, path))
        };
        self.conn = match SqliteBackend::connect(path) {
            Ok(conn) => conn,
            Err(e) => {
                log::warn!("database {} could not be opened again after the compaction ({e}), trying once more", path.display());
                std::thread::sleep(std::time::Duration::from_secs(1));
                SqliteBackend::connect(path).inspect_err(|e| {
                    log::error!("database {} could not be opened again after the compaction ({e}): restart the server", path.display());
                })?
            }
        };
        moved
    }

    /// Sets a value of the `meta` table (e.g. the export information of a backup).
    pub fn set_meta(&mut self, key: &str, value: &str) -> io::Result<()> {
        self.conn.execute("INSERT OR REPLACE INTO meta (key, value) VALUES (?, ?)", [key, value]).map_err(err)?;
        Ok(())
    }

    /// A value of the `meta` table.
    #[cfg(test)]
    pub fn meta(&self, key: &str) -> io::Result<Option<String>> {
        self.conn.query_row("SELECT value FROM meta WHERE key = ?", [key], |r| r.get(0)).optional().map_err(err)
    }

    fn rows<T: DeserializeOwned>(&self, sql: &str, args: &[&dyn rusqlite::ToSql]) -> io::Result<Vec<T>> {
        let mut stmt = self.conn.prepare(sql).map_err(err)?;
        let texts: Vec<String> = stmt.query_map(args, |r| r.get(0)).map_err(err)?.collect::<Result<_, _>>().map_err(err)?;
        texts.iter().map(|t| parse(t)).collect()
    }
}

impl Backend for SqliteBackend {
    fn kind(&self) -> &'static str {
        "sqlite"
    }

    fn revision(&self) -> u64 {
        self.revision
    }

    fn count(&self) -> io::Result<usize> {
        self.conn.query_row("SELECT COUNT(*) FROM parts", [], |r| r.get::<_, i64>(0)).map(|n| n as usize).map_err(err)
    }

    fn candidates(&self, words: &[String], numbers: &[String], brief: bool) -> io::Result<Vec<Part>> {
        let mut sql = format!("SELECT data, {} FROM parts WHERE 1 = 1", if brief { "NULL" } else { "models" });
        let mut args: Vec<String> = Vec::new();
        for w in words {
            sql.push_str(" AND search LIKE ? ESCAPE '\\'");
            args.push(like(w));
        }
        if !numbers.is_empty() {
            sql.push_str(&format!(" AND number IN ({})", vec!["?"; numbers.len()].join(", ")));
            args.extend(numbers.iter().cloned());
        }
        let mut stmt = self.conn.prepare(&sql).map_err(err)?;
        let mut rows = stmt.query(params_from_iter(args.iter())).map_err(err)?;
        let mut parts = Vec::new();
        while let Some(r) = rows.next().map_err(err)? {
            parts.push(read_part(r)?);
        }
        Ok(parts)
    }

    fn part(&self, number: &str) -> io::Result<Option<Part>> {
        let mut stmt = self.conn.prepare_cached("SELECT data, models FROM parts WHERE number = ?").map_err(err)?;
        let mut rows = stmt.query([number]).map_err(err)?;
        rows.next().map_err(err)?.map(read_part).transpose()
    }

    fn each_brief(&self, f: &mut dyn FnMut(Part, u8)) -> io::Result<()> {
        let mut stmt = self.conn.prepare("SELECT p.data, NULL, m.flags FROM parts p LEFT JOIN part_models m ON m.number = p.number").map_err(err)?;
        let mut rows = stmt.query([]).map_err(err)?;
        while let Some(r) = rows.next().map_err(err)? {
            let flags: Option<u8> = r.get(2).map_err(err)?;
            f(read_part(r)?, flags.unwrap_or(0));
        }
        Ok(())
    }

    /// The models of a part are only read here, once per part stored by an earlier
    /// version; `commit` notes them from then on.
    fn fill_model_flags(&mut self) -> io::Result<usize> {
        let sql = "SELECT p.number, p.models FROM parts p WHERE NOT EXISTS (SELECT 1 FROM part_models m WHERE m.number = p.number)";
        let found: Vec<(String, u8)> = on_all_cores(&self.conn, sql, 2, Vec::new, |found, mut row| {
            let Value::Text(number) = std::mem::replace(&mut row[0], Value::Null) else { return Err(err("a part without a number")) };
            let models = unpack_optional(ValueRef::from(&row[1]))?;
            found.push((number, models.as_deref().map_or(0, model_flags_of_json)));
            Ok(())
        })?
        .into_iter()
        .flatten()
        .collect();
        if found.is_empty() {
            return Ok(0);
        }
        let tx = self.conn.transaction().map_err(err)?;
        {
            let mut insert = tx.prepare("INSERT OR REPLACE INTO part_models (number, flags) VALUES (?, ?)").map_err(err)?;
            for (number, flags) in &found {
                insert.execute(params![number, flags]).map_err(err)?;
            }
        }
        tx.commit().map_err(err)?;
        Ok(found.len())
    }

    fn same_number_any_case(&self, number: &str) -> io::Result<Vec<String>> {
        // SQLite's lower() folds ASCII letters only: other numbers keep the full search.
        // Accepted edge case: a stored non-ASCII number that Rust lowercases to this
        // ASCII one (e.g. "\u{212A}-1", KELVIN SIGN, to "k-1") is not found here.
        if !number.is_ascii() {
            return super::numbers_found_by_search(self, number);
        }
        let mut stmt = self.conn.prepare_cached("SELECT number FROM parts WHERE lower(number) = lower(?1)").map_err(err)?;
        let rows = stmt.query_map([number], |r| r.get::<_, String>(0)).map_err(err)?;
        rows.collect::<Result<Vec<_>, _>>().map_err(err)
    }

    fn catalog_counts(&self) -> io::Result<HashMap<String, usize>> {
        let mut stmt = self.conn.prepare("SELECT lower(catalog), COUNT(*) FROM parts WHERE catalog <> '' GROUP BY lower(catalog)").map_err(err)?;
        let rows = stmt.query_map([], |r| Ok((r.get::<_, String>(0)?, r.get::<_, i64>(1)? as usize))).map_err(err)?;
        rows.collect::<Result<HashMap<_, _>, _>>().map_err(err)
    }

    fn catalogs(&self) -> io::Result<Vec<Catalog>> {
        self.rows("SELECT data FROM catalogs", &[])
    }

    fn accounts(&self) -> io::Result<Vec<Account>> {
        self.rows("SELECT data FROM accounts ORDER BY name", &[])
    }

    fn history(&self, number: &str) -> io::Result<Vec<Snapshot>> {
        let mut stmt = self.conn.prepare("SELECT entry, part FROM history WHERE number = ? ORDER BY id DESC").map_err(err)?;
        let mut rows = stmt.query([number]).map_err(err)?;
        let mut out = Vec::new();
        while let Some(r) = rows.next().map_err(err)? {
            let entry: HistoryEntry = parse(&r.get::<_, String>(0).map_err(err)?)?;
            let part = unpack_optional(r.get_ref(1).map_err(err)?)?.map(|p| parse(&p)).transpose()?;
            out.push(Snapshot { number: number.into(), entry, part });
        }
        Ok(out)
    }

    fn file_refs(&self, number: &str) -> io::Result<Vec<String>> {
        // Only the files of the part data: its models and macros are not read.
        let mut stmt = self.conn.prepare("SELECT data FROM parts WHERE number = ?1 UNION ALL SELECT part FROM history WHERE number = ?1 AND part IS NOT NULL").map_err(err)?;
        let mut rows = stmt.query([number]).map_err(err)?;
        let mut ids = Vec::new();
        while let Some(row) = rows.next().map_err(err)? {
            ids.extend(attachment_ids(&unpack(row.get_ref(0).map_err(err)?)?)?);
        }
        Ok(ids)
    }

    fn favorites(&self, user: &str) -> io::Result<Vec<String>> {
        Ok(self.rows::<Vec<String>>("SELECT data FROM favorites WHERE user = ?", &[&user])?.pop().unwrap_or_default())
    }

    fn library(&self, name: &str) -> io::Result<Option<String>> {
        self.conn.query_row("SELECT data FROM libraries WHERE name = ?", [name], |r| r.get(0)).optional().map_err(err)
    }

    fn submissions(&self) -> io::Result<Vec<Submission>> {
        self.rows("SELECT data FROM submissions ORDER BY rowid", &[])
    }

    fn file(&self, id: &str) -> io::Result<Option<StoredFile>> {
        let row: Option<(String, Vec<u8>, bool)> =
            self.conn.query_row("SELECT name, data, packed FROM files WHERE id = ?", [id], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?))).optional().map_err(err)?;
        row.map(|(name, data, packed)| Ok(StoredFile { id: id.into(), name, data: unpack_file(data, packed)? })).transpose()
    }

    fn note(&self, key: &str) -> io::Result<Option<String>> {
        self.conn.query_row("SELECT value FROM meta WHERE key = ?", [key], |r| r.get(0)).optional().map_err(err)
    }

    fn set_note(&mut self, key: &str, value: &str) -> io::Result<()> {
        self.set_meta(key, value)
    }

    fn file_ids(&self) -> io::Result<Vec<String>> {
        let mut stmt = self.conn.prepare("SELECT id FROM files").map_err(err)?;
        let ids = stmt.query_map([], |r| r.get(0)).map_err(err)?.collect::<Result<Vec<String>, _>>();
        ids.map_err(err)
    }

    /// The attachments are part of the stored part data, so the (content hash) ids
    /// are looked up as text in the parts and the history (decompressed): one pass
    /// over both, not one per id, which made the start of a server with many files
    /// very slow. The text search is kept on purpose: a file whose id appears anywhere
    /// is kept, so a file still needed is never deleted, whatever field of the part
    /// names it.
    fn unused_files(&self, ids: &[String]) -> io::Result<Vec<String>> {
        let found = Found::new(ids);
        let mut used: HashSet<&str> = HashSet::new();
        for sql in ["SELECT data FROM parts", "SELECT part FROM history WHERE part IS NOT NULL"] {
            let parts = on_all_cores(&self.conn, sql, 1, HashSet::new, |used, row| {
                found.scan(&unpack(ValueRef::from(&row[0]))?, used);
                Ok(())
            })?;
            used.extend(parts.into_iter().flatten());
        }
        Ok(ids.iter().filter(|id| !used.contains(id.as_str())).cloned().collect())
    }

    fn commit(&mut self, change: Change) -> io::Result<()> {
        self.generation += 1;
        // Compressed before the transaction: it only writes.
        let mut parts = Vec::with_capacity(change.parts.len());
        for p in &change.parts {
            let (data, models) = split_models(p);
            parts.push((pack(json(&data)?)?, models.map(|m| json(&m).and_then(pack)).transpose()?));
        }
        let mut history = Vec::with_capacity(change.history.len());
        for s in &change.history {
            history.push(s.part.as_ref().map(|p| json(p).and_then(pack)).transpose()?);
        }
        let mut files = Vec::with_capacity(change.files.len());
        for f in &change.files {
            files.push(pack_file(&f.data)?);
        }
        let tx = self.conn.transaction().map_err(err)?;
        tx.execute("INSERT OR REPLACE INTO meta (key, value) VALUES ('revision', ?)", [change.revision.to_string()]).map_err(err)?;
        for (p, (data, models)) in change.parts.iter().zip(parts) {
            tx.execute("INSERT OR REPLACE INTO parts (number, search, catalog, data, models) VALUES (?, ?, ?, ?, ?)", params![p.number, search_text(p), p.catalog, data, models])
                .map_err(err)?;
            tx.execute("INSERT OR REPLACE INTO part_models (number, flags) VALUES (?, ?)", params![p.number, model_flags(p)]).map_err(err)?;
        }
        for n in &change.deleted {
            tx.execute("DELETE FROM parts WHERE number = ?", [n]).map_err(err)?;
            tx.execute("DELETE FROM part_models WHERE number = ?", [n]).map_err(err)?;
        }
        for n in &change.purged {
            tx.execute("DELETE FROM history WHERE number = ?", [n]).map_err(err)?;
        }
        for (s, part) in change.history.iter().zip(history) {
            tx.execute("INSERT INTO history (number, entry, part) VALUES (?, ?, ?)", params![s.number, json(&s.entry)?, part]).map_err(err)?;
        }
        if !change.history_limit.is_none() {
            let (keep, before) = limit_params(change.history_limit);
            let mut numbers: Vec<&str> = change.history.iter().map(|s| s.number.as_str()).collect();
            numbers.sort_unstable();
            numbers.dedup();
            let mut trim = tx.prepare(TRIM_PART).map_err(err)?;
            for n in numbers {
                trim.execute(params![n, keep, before]).map_err(err)?;
            }
        }
        for c in &change.catalogs {
            tx.execute("INSERT OR REPLACE INTO catalogs (id, data) VALUES (?, ?)", params![c.id, json(c)?]).map_err(err)?;
        }
        for id in &change.deleted_catalogs {
            tx.execute("DELETE FROM catalogs WHERE id = ?", [id]).map_err(err)?;
        }
        for a in &change.accounts {
            tx.execute("INSERT OR REPLACE INTO accounts (name, data) VALUES (?, ?)", params![a.user.name, json(a)?]).map_err(err)?;
        }
        for name in &change.deleted_accounts {
            tx.execute("DELETE FROM accounts WHERE name = ?", [name]).map_err(err)?;
            tx.execute("DELETE FROM favorites WHERE user = ?", [name]).map_err(err)?;
        }
        for (user, numbers) in &change.favorites {
            tx.execute("INSERT OR REPLACE INTO favorites (user, data) VALUES (?, ?)", params![user, json(numbers)?]).map_err(err)?;
        }
        for (name, data) in &change.libraries {
            tx.execute("INSERT OR REPLACE INTO libraries (name, data) VALUES (?, ?)", params![name, data]).map_err(err)?;
        }
        for s in &change.submissions {
            tx.execute("INSERT OR REPLACE INTO submissions (id, data) VALUES (?, ?)", params![s.id, json(s)?]).map_err(err)?;
        }
        for id in &change.deleted_submissions {
            tx.execute("DELETE FROM submissions WHERE id = ?", [id]).map_err(err)?;
        }
        for (f, packed) in change.files.iter().zip(files) {
            let (data, is_packed) = match &packed {
                Some(p) => (p.as_slice(), true),
                None => (f.data.as_slice(), false),
            };
            tx.execute("INSERT OR IGNORE INTO files (id, name, data, packed) VALUES (?, ?, ?, ?)", params![f.id, f.name, data, is_packed]).map_err(err)?;
        }
        for id in &change.deleted_files {
            tx.execute("DELETE FROM files WHERE id = ?", [id]).map_err(err)?;
        }
        tx.commit().map_err(err)?;
        self.revision = change.revision;
        Ok(())
    }

    fn trim_history(&mut self, limit: HistoryLimit) -> io::Result<Trimmed> {
        if limit.is_none() {
            return Ok(Trimmed::default());
        }
        let (keep, before) = limit_params(limit);
        let tx = self.conn.transaction().map_err(err)?;
        tx.execute_batch("CREATE TEMP TABLE IF NOT EXISTS trimmed (id INTEGER PRIMARY KEY); DELETE FROM trimmed;").map_err(err)?;
        tx.execute(TRIM_ALL, params![keep, before]).map_err(err)?;
        let mut files = HashSet::new();
        {
            let mut stmt = tx.prepare("SELECT h.part FROM trimmed t JOIN history h ON h.id = t.id WHERE h.part IS NOT NULL").map_err(err)?;
            let mut rows = stmt.query([]).map_err(err)?;
            while let Some(row) = rows.next().map_err(err)? {
                files.extend(attachment_ids(&unpack(row.get_ref(0).map_err(err)?)?)?);
            }
        }
        let files: Vec<String> = files.into_iter().collect();
        let entries = tx.execute("DELETE FROM history WHERE id IN (SELECT id FROM trimmed)", []).map_err(err)?;
        tx.execute("DELETE FROM trimmed", []).map_err(err)?;
        tx.commit().map_err(err)?;
        if entries > 0 {
            self.generation += 1;
        }
        Ok(Trimmed { entries, files })
    }

    fn size(&self) -> io::Result<u64> {
        let pages: i64 = self.conn.query_row("PRAGMA page_count", [], |r| r.get(0)).map_err(err)?;
        let size: i64 = self.conn.query_row("PRAGMA page_size", [], |r| r.get(0)).map_err(err)?;
        Ok((pages * size).max(0) as u64)
    }

    fn compaction(&self) -> Option<Compaction> {
        let source = self.path.clone()?;
        // A name of its own: a copy is never written by two compactions.
        static COUNT: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
        let n = COUNT.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
        let target = with_suffix(&source, &format!(".compact-{}-{}-{n}", std::process::id(), crate::storage::now_nanos()));
        Some(Compaction { target, source, generation: self.generation })
    }

    fn finish_compaction(&mut self, compaction: Compaction) -> io::Result<bool> {
        if self.path.as_ref() != Some(&compaction.source) || compaction.generation != self.generation {
            compaction.discard();
            return Ok(false);
        }
        let result = self.replace_file(&compaction.source, &compaction.target);
        compaction.discard();
        // Another copy made meanwhile is older than the database now.
        self.generation += 1;
        result.map(|_| true)
    }

    fn compact(&mut self) -> io::Result<()> {
        if packed::repack(&self.conn)? > 0 {
            self.generation += 1;
        }
        self.conn.execute_batch("VACUUM").map_err(err)
    }
}

/// A part of a row `data, models` (models may be NULL).
fn read_part(row: &rusqlite::Row<'_>) -> io::Result<Part> {
    let data = unpack(row.get_ref(0).map_err(err)?)?;
    let models = unpack_optional(row.get_ref(1).map_err(err)?)?;
    Ok(join_models(parse(&data)?, models.as_deref()))
}

/// Rows sent to a worker at once by [`on_all_cores`].
const BATCH: usize = 16;

/// Reads the rows of `sql` (their first `columns` values) on this thread, as SQLite
/// reads them one at a time, and lets one worker per core (at most 16) run `work` on
/// them, each with a state of its own made by `init`; returns the states, in no
/// particular order. For the passes that decompress and read every part (and its
/// history): on one core they took many minutes on a large database, while the disk
/// had time to spare. At most two batches per worker wait, so memory stays bounded.
fn on_all_cores<S: Send>(
    conn: &Connection,
    sql: &str,
    columns: usize,
    init: impl Fn() -> S + Sync,
    work: impl Fn(&mut S, Vec<Value>) -> io::Result<()> + Sync,
) -> io::Result<Vec<S>> {
    let workers = std::thread::available_parallelism().map_or(4, |n| n.get()).clamp(1, 16);
    let (send, receive) = std::sync::mpsc::sync_channel::<Vec<Vec<Value>>>(workers * 2);
    // The workers own the receiver: when the last one ends, even by a panic, the
    // channel closes and the reader's next send fails instead of waiting forever.
    let receive = std::sync::Arc::new(std::sync::Mutex::new(receive));
    // Set by the first worker whose work fails: the reader then stops reading.
    let failed = std::sync::atomic::AtomicBool::new(false);
    let (init, work, failed) = (&init, &work, &failed);
    std::thread::scope(|s| {
        let handles: Vec<_> = (0..workers)
            .map(|_| {
                let receive = std::sync::Arc::clone(&receive);
                s.spawn(move || -> io::Result<S> {
                    let mut state = init();
                    let mut error = None;
                    loop {
                        // The lock is held only while waiting for the next batch.
                        let next = receive.lock().unwrap_or_else(|e| e.into_inner()).recv();
                        let Ok(batch) = next else { break };
                        // A worker that failed keeps taking batches until the reader
                        // stops, so that the reader never waits for a full channel.
                        if error.is_some() {
                            continue;
                        }
                        for row in batch {
                            if let Err(e) = work(&mut state, row) {
                                failed.store(true, std::sync::atomic::Ordering::Relaxed);
                                error = Some(e);
                                break;
                            }
                        }
                    }
                    error.map_or(Ok(state), Err)
                })
            })
            .collect();
        drop(receive);
        let read = (|| -> io::Result<()> {
            let mut stmt = conn.prepare(sql).map_err(err)?;
            let mut rows = stmt.query([]).map_err(err)?;
            let mut batch = Vec::with_capacity(BATCH);
            while let Some(r) = rows.next().map_err(err)? {
                batch.push((0..columns).map(|i| r.get::<_, Value>(i)).collect::<Result<Vec<_>, _>>().map_err(err)?);
                if batch.len() == BATCH {
                    if failed.load(std::sync::atomic::Ordering::Relaxed) {
                        // A worker failed: its error is returned below.
                        return Ok(());
                    }
                    if send.send(std::mem::replace(&mut batch, Vec::with_capacity(BATCH))).is_err() {
                        // Every worker stopped unexpectedly (returned below).
                        return Ok(());
                    }
                }
            }
            if !batch.is_empty() {
                let _ = send.send(batch);
            }
            Ok(())
        })();
        drop(send);
        // Every worker is joined before an error is returned: the scope would panic for
        // a panicked worker left to it.
        let joined: Vec<io::Result<S>> = handles.into_iter().map(|h| h.join().unwrap_or_else(|_| Err(err("a worker stopped unexpectedly")))).collect();
        read?;
        joined.into_iter().collect::<io::Result<Vec<S>>>()
    })
}

/// File ids found in texts: content hashes (64 lowercase hex digits) are picked
/// from the hex runs of the text, other ids searched for as they are. The ids to look
/// for; what is found goes to a set of each worker's own (see [`on_all_cores`]).
struct Found<'a> {
    hashes: HashSet<&'a str>,
    others: Vec<&'a str>,
}

const HASH_LEN: usize = 64;

fn is_lower_hex(b: u8) -> bool {
    matches!(b, b'0'..=b'9' | b'a'..=b'f')
}

impl<'a> Found<'a> {
    fn new(ids: &'a [String]) -> Self {
        let is_hash = |id: &str| id.len() == HASH_LEN && id.bytes().all(is_lower_hex);
        let (hashes, others): (Vec<&str>, Vec<&str>) = ids.iter().map(String::as_str).partition(|id| is_hash(id));
        Found { hashes: hashes.into_iter().collect(), others }
    }

    fn scan(&self, text: &str, used: &mut HashSet<&'a str>) {
        let bytes = text.as_bytes();
        let mut start = 0;
        while start < bytes.len() {
            let Some(begin) = bytes[start..].iter().position(|&b| is_lower_hex(b)).map(|i| start + i) else { break };
            let end = bytes[begin..].iter().position(|&b| !is_lower_hex(b)).map_or(bytes.len(), |i| begin + i);
            if end - begin >= HASH_LEN {
                for at in begin..=end - HASH_LEN {
                    if let Some(id) = self.hashes.get(&text[at..at + HASH_LEN]) {
                        used.insert(id);
                    }
                }
            }
            start = end;
        }
        for id in &self.others {
            if text.contains(id) {
                used.insert(id);
            }
        }
    }
}

#[cfg(test)]
mod tests;

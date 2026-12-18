//! Revision lines of the library items (roadmap 3.13 PR 2, `docs/roadmap/plans/3-13-library-hashes.md`):
//! a save or commit of a project folder that adds, changes, renames or removes library item
//! files appends one line to the folder's `history/`, in the line form of the operation
//! journal's history (plan 3.26), each entry with the item's ID, key, new hash
//! (`storage::library::item_hash`, null for a removal) and the hash it replaced (`prev`).
//! The item files stay as they are.
//!
//! A line goes to the segment `history/<client>/<date>-<copy>-<session>.jsonl` (the date in
//! UTC): `copy` is a random name of the working copy, kept in the computer's record by
//! project ID and folder ([`working_copy::Computer::copies`]) with the sequence number of its
//! last line, so that no two working copies write the same file and git merges of `history/`
//! never conflict. The editor's session is a random name per open; the command line and MCP
//! use `cli-<branch>`, so that their runs of one day and branch share one segment. The branch
//! is read from the git `HEAD` at every write: a program that stays open across a `git switch`
//! writes the lines after it to the segment of the new branch (the editor to a new session
//! name), so that no segment file is written on two branches. A reftable repository keeps no
//! branch in its `HEAD` file: its lines go to `cli` as outside git. Before the first line of a
//! [`Writer`] the number is raised to the highest one of the working copy's newest segments: a
//! record lost or set back never gives a number twice.
//!
//! A line is appended under the lock file [`LOCK`] (not in git). A lock held longer than
//! [`Writer::wait`] is waited for no longer: the line stays in memory and goes with the next
//! save, which tries the lock once without waiting while lines are pending, or when the writer
//! is closed. A save that fails after writing item files keeps their line pending the same
//! way; a commit, whose files take their places as one step (`store::fold`), does so only when
//! its step began and the next one finishes it. A lock file older than [`STALE`] was left by a
//! killed program: it is taken over and reported once ([`Writer::take_notes`], shown by the
//! front ends with their other notes), as are the lines given up when the writer closes. A line
//! that cannot be written never fails the save. The author of a line is the login name unless
//! the front end names another: the identity the user set (`openecraft_session::session::default_author`),
//! or the command line's `--author` per run.
//!
//! Reading (3.13 PR 3): [`library`] reads the entries of every segment on demand, by item and
//! in the order of their chain ([`order`]); [`LibraryHistory::of`] gives an item's revisions,
//! its changed date and whether it was changed outside the history, [`LibraryHistory::check`]
//! what the check reports (lines skipped, such items), [`history_json`] the answer of the tool
//! `library_history`.
//! shortcut: a writer of its own until the operation journal writes the history (plan 3.26 PR 4 takes the entries over)

use crate::engine::journal::utc_time;
use crate::engine::{Kind, Log, Origin};
use crate::fsys::{self, FileSystem, Fs, Lock};
use crate::storage::library::{self, Item};
use crate::working_copy::{self, Computer, CopyRecord};
use openecraft_i18n::tr_fmt;
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};
use std::io::ErrorKind;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use std::time::{Duration, UNIX_EPOCH};

/// The folder of the history in a project folder.
pub const DIR: &str = "history";
/// The lock file held while a line is written, in the folder of the journal (not in git).
pub const LOCK: &str = "journal/history.lock";
/// The version of the line form (`v`).
pub const VERSION: u32 = 1;
/// The command of the entries of a library sync's take ([`Synced`]).
pub const SYNC_COMMAND: &str = "sync_library";
/// How long a lock held by another writer is waited for.
pub const WAIT: Duration = Duration::from_secs(2);
/// The age after which a lock file counts as left by a killed program.
pub const STALE: Duration = Duration::from_secs(30);
/// The pause between two tries of a held lock.
const STEP: Duration = Duration::from_millis(20);

/// One line of a segment: the library items one save or commit changed.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Line {
    pub v: u32,
    /// The working copy that wrote the line (8 hex digits).
    pub copy: String,
    /// The working copy's own number: (`copy`, `seq`) names the line across all copies.
    pub seq: u64,
    /// The client number of the working copy (`Project::client`).
    pub client: String,
    /// `<copy>-<session>`, the name of the segment after its date.
    pub session: String,
    /// UTC with milliseconds, `2026-12-07T14:05:09.120Z`.
    pub time: String,
    /// `editor`, `editor-agent` (the editor's assistant and MCP endpoint), `cli`, `mcp`.
    pub front_end: String,
    pub author: String,
    /// The command whose edit the save wrote (`save` when it has none).
    pub command: String,
    pub library: Vec<Entry>,
}

/// The revision of one item.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Entry {
    pub kind: String,
    pub id: String,
    pub key: String,
    /// The item's hash after the save; null when it was removed (a tombstone).
    pub hash: Option<String>,
    /// The hash of the item the save replaced or removed; empty for an item added.
    pub prev: Vec<String>,
}

/// The entries of the item files a save replaced (`old`) and wrote (`new`), matched by kind
/// and ID: an item added (`prev` empty), changed, renamed (the same ID under another key: one
/// entry) or removed (`hash` null). An item whose key and hash stayed makes none.
pub fn revisions(old: &[Item], new: &[Item]) -> Vec<Entry> {
    let by_id = |items: &[Item]| items.iter().map(|i| ((i.kind.clone(), i.id.clone()), i.clone())).collect::<BTreeMap<_, _>>();
    let (old, new) = (by_id(old), by_id(new));
    let ids: BTreeSet<&(String, String)> = old.keys().chain(new.keys()).collect();
    ids.into_iter()
        .filter_map(|id| match (old.get(id), new.get(id)) {
            (Some(o), Some(n)) if o.hash == n.hash && o.key == n.key => None,
            (o, Some(n)) => Some(Entry { kind: n.kind.clone(), id: n.id.clone(), key: n.key.clone(), hash: Some(n.hash.clone()), prev: o.map(|o| vec![o.hash.clone()]).unwrap_or_default() }),
            (Some(o), None) => Some(Entry { kind: o.kind.clone(), id: o.id.clone(), key: o.key.clone(), hash: None, prev: vec![o.hash.clone()] }),
            (None, None) => None,
        })
        .collect()
}

/// The library item files a save or commit wrote and removed, with what they held before.
#[derive(Debug, Default)]
pub(crate) struct Touched {
    /// Whether the files are looked at (a save with a writer).
    on: bool,
    old: Vec<Item>,
    new: Vec<Item>,
}

impl Touched {
    /// The files of a save; `on`: with a writer, else they are not looked at.
    pub(crate) fn new(on: bool) -> Touched {
        Touched { on, ..Touched::default() }
    }

    /// The file `rel` held `old` and holds `new` now (none: it was not there, it was removed).
    pub(crate) fn file(&mut self, rel: &str, old: Option<&[u8]>, new: Option<&[u8]>) {
        if !self.on {
            return;
        }
        self.old.extend(old.and_then(|o| library::item_of_file(rel, o)));
        self.new.extend(new.and_then(|n| library::item_of_file(rel, n)));
    }

    /// Whether the old content of the file `rel` is looked at: a library file of a save with a writer.
    pub(crate) fn wants(&self, rel: &str) -> bool {
        self.on && rel.strip_prefix(library::DIR).is_some_and(|rest| rest.starts_with('/'))
    }

    pub(crate) fn entries(&self) -> Vec<Entry> {
        revisions(&self.old, &self.new)
    }
}

/// What a writer has to tell the user once, translated where it is shown ([`Note::message`]).
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Note {
    /// The lock file was left by a program that stopped and was taken over.
    LockTakenOver(PathBuf),
    /// Lines that could not be written when the writer was closed, given up.
    Dropped(usize),
}

impl Note {
    pub fn message(&self) -> String {
        match self {
            Note::LockTakenOver(path) => tr_fmt!("The lock {} was left by a program that stopped and was taken over", path.display()),
            Note::Dropped(n) => tr_fmt!("{} revision lines of library items could not be written to the history of the project folder and were given up", n),
        }
    }
}

/// How a writer names its segments after the working copy.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Name {
    /// An editing session: a name of its own per open.
    Session(String),
    /// The command line and MCP: `cli-<branch>` of the git work tree the folder is in
    /// (`cli-detached` for a detached head, `cli` outside git).
    Branch,
}

/// Where a writer keeps the working copy's ID and number.
#[derive(Clone, Debug)]
pub enum Record {
    /// The computer's record the app put in place (`working_copy::install`); without one, a
    /// record of this writer alone.
    Installed(Arc<Mutex<Computer>>),
    /// A record of the caller's (the tests: two folders, one computer).
    Shared(Arc<Mutex<Computer>>),
}

impl Record {
    fn get(&self, project: &str, place: &str) -> Option<CopyRecord> {
        let own = |c: &Arc<Mutex<Computer>>| c.lock().ok().and_then(|c| c.copy(project, place).cloned());
        match self {
            Record::Installed(own_record) => working_copy::with_installed(|i| i.copy(project, place)).unwrap_or_else(|| own(own_record)),
            Record::Shared(c) => own(c),
        }
    }

    fn put(&self, project: &str, place: &str, copy: &CopyRecord) {
        let own = |c: &Arc<Mutex<Computer>>| {
            if let Ok(mut c) = c.lock() {
                c.keep_copy(project, place, copy);
            }
        };
        match self {
            // A record that cannot be written costs nothing: the number is raised from the segments.
            Record::Installed(own_record) => {
                if working_copy::with_installed(|i| i.keep_copy(project, place, copy)).is_none() {
                    own(own_record);
                }
            }
            Record::Shared(c) => own(c),
        }
    }
}

/// The folder a writer writes into, found at its first line.
#[derive(Clone, Debug)]
struct Bound {
    project: String,
    /// The canonical folder path the record keys the working copy by.
    place: String,
    copy: String,
    /// `<copy>-<name>`.
    session: String,
    /// The branch of the work tree when the session name was given ([`branch_name`]).
    head: String,
    seq: u64,
}

/// The writer of the revision lines of one open project, kept by the session of a front end
/// and passed to its saves and commits (`ProjectFolderStore::commit_with`, `save_to`).
/// Opening another project makes a new one. Dropping it writes the lines still pending.
#[derive(Debug)]
pub struct Writer {
    /// The front end of the session: `Editor` or `Cli`.
    host: Origin,
    /// The front end the next line names ([`Writer::set_origin`]).
    pub front_end: String,
    pub author: String,
    /// The command the next line names.
    pub command: String,
    /// The client number of the working copy, the folder of its segments.
    pub client: u16,
    /// The last entry of the log [`Writer::follow`] looked at.
    followed: u64,
    /// The front end and the command are those of a step no line was made for yet.
    named: bool,
    name: Name,
    record: Record,
    /// How long a lock held by another writer is waited for ([`WAIT`]).
    pub wait: Duration,
    /// The clock, milliseconds since 1970 (UTC): the time of a line and the age of a lock.
    pub now_ms: fn() -> u64,
    /// The folder of the pending lines: file system, folder, project ID.
    target: Option<(Fs, PathBuf, String)>,
    bound: Option<Bound>,
    /// The lines not written yet; with a line copied from another folder (a sync), the line
    /// only places it (segment, number) and the copied line is written inside it.
    pending: Vec<(Line, Option<Box<Line>>)>,
    /// What the take of a library sync leaves for the entries of the next save ([`Writer::note_sync`]).
    synced: Vec<Synced>,
    notes: Vec<Note>,
    dropped: usize,
}

/// What a library sync took of one item, for the line of the save that writes the take
/// (`store::library_sync`): the entry of the item is written as one of the command
/// `sync_library`, with the previous hashes `prev` added (the source's for a diverged take),
/// after the lines of the source's revisions of the item the project's history lacks (`copied`).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Synced {
    pub kind: String,
    /// The project's ID of the item.
    pub id: String,
    /// The hash the take gives the item; none: the take removes it.
    pub hash: Option<String>,
    pub prev: Vec<String>,
    /// The source's lines of the item, each with only its entry (under the project's ID).
    pub copied: Vec<Line>,
}

impl Writer {
    /// A writer of the front end `host` (`Editor`, `Cli`) naming its segments by `name`,
    /// keeping the working copy in the computer's record, the author the login name.
    pub fn new(host: Origin, name: Name) -> Writer {
        Writer {
            host,
            front_end: origin_name(host).into(),
            author: login_name(),
            command: String::new(),
            client: 0,
            followed: 0,
            named: false,
            name,
            record: Record::Installed(Arc::default()),
            wait: WAIT,
            now_ms: crate::uuid::now_ms,
            target: None,
            bound: None,
            pending: Vec::new(),
            synced: Vec::new(),
            notes: Vec::new(),
            dropped: 0,
        }
    }

    /// The writer of an editing session of the editor: a session name of its own.
    pub fn editor() -> Writer {
        Writer::new(Origin::Editor, Name::Session(random_name()))
    }

    /// The writer of the command line and MCP: the segment of the day and branch.
    pub fn cli() -> Writer {
        Writer::new(Origin::Cli, Name::Branch)
    }

    /// Keeps the working copy in `record` instead of the computer's record.
    pub fn with_record(mut self, record: Arc<Mutex<Computer>>) -> Writer {
        self.record = Record::Shared(record);
        self
    }

    /// The next line names the edits of `origin`: through the editor's host (its assistant and
    /// MCP endpoint, `Mcp`) `editor-agent`, else the origin's name.
    pub fn set_origin(&mut self, origin: Origin) {
        self.front_end = match (self.host, origin) {
            (Origin::Editor, Origin::Mcp) => "editor-agent".into(),
            (Origin::Editor, _) => "editor".into(),
            (_, origin) => origin_name(origin).into(),
        };
    }

    /// Names the next line after the steps of `log` since the last call: the front end and the
    /// command of the last one that changed library items (`undo`, `redo` as in the journal),
    /// since a fold holds several steps. Without one (a folder of an older layout, a restored
    /// project) the line is a `save` of `origin`.
    pub fn follow(&mut self, log: &Log, origin: Origin) {
        let last = log.entries().last().map_or(0, |e| e.seq);
        // A log with a lower number started anew.
        let followed = std::mem::replace(&mut self.followed, last);
        let followed = if last < followed { 0 } else { followed };
        let step = log.entries().iter().rev().take_while(|e| e.seq > followed).find(|e| e.txn.changes_library());
        if let Some(step) = step {
            self.set_origin(step.txn.origin);
            self.command = match step.kind {
                Kind::Do => step.txn.command.clone(),
                Kind::Undo => "undo".into(),
                Kind::Redo => "redo".into(),
            };
            self.named = true;
        } else if !self.named {
            self.set_origin(origin);
            self.command.clear();
        }
    }

    /// The log starts anew (the project was replaced under the same writer).
    pub fn log_restarted(&mut self) {
        self.followed = 0;
    }

    /// The lines not written yet.
    pub fn pending(&self) -> usize {
        self.pending.len()
    }

    /// Lines given up when the writer was closed.
    pub fn dropped(&self) -> usize {
        self.dropped
    }

    /// Leaves what a library sync takes for the save that writes it, in place of what an
    /// earlier sync left (none: a take that was not made). Set before the edit of the take:
    /// the editor writes its folder with the edit.
    pub fn note_sync(&mut self, synced: Vec<Synced>) {
        self.synced = synced;
    }

    /// The notes of a library sync not written yet.
    pub fn synced(&self) -> &[Synced] {
        &self.synced
    }

    /// What to tell the user once: a lock taken over, lines given up.
    pub fn take_notes(&mut self) -> Vec<Note> {
        std::mem::take(&mut self.notes)
    }

    /// Puts `next` in place of this writer (another project opened): the lines still pending
    /// are written first, and what is still to be told goes on with `next`.
    pub fn replace(&mut self, next: Writer) {
        let mut old = std::mem::replace(self, next);
        old.close();
        self.notes.append(&mut old.notes);
    }

    /// The working copy's ID once the first line of the folder was written.
    pub fn copy(&self) -> Option<&str> {
        self.bound.as_ref().map(|b| b.copy.as_str())
    }

    /// Records `entries` of a save of the folder `dir` of the project `project` (its ID) as one
    /// line, and writes it with the lines still pending. A line that cannot be written stays
    /// pending; nothing fails the save.
    pub(crate) fn record(&mut self, fs: &Fs, dir: &Path, project: &str, entries: Vec<Entry>) {
        if entries.is_empty() && self.pending.is_empty() {
            return;
        }
        // Lines pending from before: the lock is tried once without waiting, so that a lock left
        // held does not hold up every save (the editor saves on its thread).
        let wait = if self.pending.is_empty() { self.wait } else { Duration::ZERO };
        self.hold(fs, dir, project, entries);
        self.write(fs, dir, project, wait);
    }

    /// Keeps `entries` as a line for the folder without writing it: a save that failed after
    /// writing item files. The next save with this writer, or its close, writes it.
    pub(crate) fn hold(&mut self, fs: &Fs, dir: &Path, project: &str, entries: Vec<Entry>) {
        // Another folder: the lines of the one before go there first.
        if self.target.as_ref().is_some_and(|(f, d, p)| f.id() != fs.id() || d != dir || p != project) {
            self.close();
            self.bound = None;
        }
        self.target = Some((fs.clone(), dir.to_path_buf(), project.to_string()));
        // The entries of items a sync took: the source's lines first, then one line of the take.
        let (mut own, mut taken) = (Vec::new(), Vec::new());
        for mut e in entries {
            match self.synced.iter().position(|s| s.kind == e.kind && s.id == e.id) {
                Some(i) => {
                    let s = self.synced.remove(i);
                    for copied in s.copied {
                        let place = self.line(String::new(), Vec::new());
                        self.pending.push((place, Some(Box::new(copied))));
                    }
                    // Changed again before the save: an edit of its own.
                    if s.hash != e.hash {
                        own.push(e);
                        continue;
                    }
                    for p in s.prev {
                        if !e.prev.contains(&p) {
                            e.prev.push(p);
                        }
                    }
                    taken.push(e);
                }
                None => own.push(e),
            }
        }
        if !own.is_empty() {
            let command = if self.command.is_empty() { "save".to_string() } else { self.command.clone() };
            let line = self.line(command, own);
            self.pending.push((line, None));
            self.named = false;
        }
        if !taken.is_empty() {
            let line = self.line(SYNC_COMMAND.into(), taken);
            self.pending.push((line, None));
            self.named = false;
        }
    }

    /// A line of this writer not numbered yet.
    fn line(&self, command: String, library: Vec<Entry>) -> Line {
        Line { v: VERSION, copy: String::new(), seq: 0, client: self.client.to_string(), session: String::new(), time: utc_time((self.now_ms)()), front_end: self.front_end.clone(), author: self.author.clone(), command, library }
    }

    /// Writes the lines still pending into the folder of the last line; those that cannot be
    /// written are given up and counted ([`Writer::dropped`]).
    pub fn close(&mut self) {
        if self.pending.is_empty() {
            return;
        }
        if let Some((fs, dir, project)) = self.target.clone() {
            self.write(&fs, &dir, &project, self.wait);
        }
        if !self.pending.is_empty() {
            self.dropped += self.pending.len();
            self.notes.push(Note::Dropped(self.pending.len()));
            self.pending.clear();
        }
    }

    fn write(&mut self, fs: &Fs, dir: &Path, project: &str, wait: Duration) {
        if self.pending.is_empty() {
            return;
        }
        let Some(_lock) = self.lock(fs, dir, wait) else { return };
        // The branch as it is now: a program open across a `git switch` follows it.
        let head = branch_name(&**fs, dir);
        let mut b = match self.bound.take() {
            Some(b) => b,
            None => self.bind(fs, dir, project, &head),
        };
        if b.head != head {
            let name = match &mut self.name {
                Name::Branch => head.clone(),
                // The session's segment stays on the branch it was written on: a new name.
                Name::Session(name) => {
                    *name = random_name();
                    name.clone()
                }
            };
            b.session = format!("{}-{name}", b.copy);
            b.head = head;
        }
        while let Some((line, copied)) = self.pending.first_mut() {
            if line.seq == 0 {
                let kept = self.record.get(&b.project, &b.place).filter(|c| c.id == b.copy).map_or(0, |c| c.seq);
                line.seq = b.seq.max(kept) + 1;
                line.copy = b.copy.clone();
                line.session = b.session.clone();
            }
            let json = match copied {
                Some(copied) => serde_json::to_string(&serde_json::json!({ "v": VERSION, "copy": line.copy, "seq": line.seq, "copied": copied })),
                None => serde_json::to_string(&*line),
            };
            let Ok(json) = json else { break };
            let folder = dir.join(DIR).join(&line.client);
            let segment = folder.join(format!("{}-{}.jsonl", line.time.get(..10).unwrap_or_default(), line.session));
            // After a line a crash or a full disk cut off: not glued to it, or both are lost.
            let torn = fs.read(&segment).is_ok_and(|bytes| bytes.last().is_some_and(|b| *b != b'\n'));
            let text = format!("{}{json}\n", if torn { "\n" } else { "" });
            if fs.create_dir_all(&folder).and_then(|()| fs.append(&segment, text.as_bytes())).is_err() {
                // Not written: the next try draws number, copy and segment again, since another
                // writer of the copy may take this number meanwhile.
                (line.seq, line.copy, line.session) = (0, String::new(), String::new());
                break;
            }
            b.seq = b.seq.max(line.seq);
            self.record.put(&b.project, &b.place, &CopyRecord { id: b.copy.clone(), seq: b.seq });
            self.pending.remove(0);
        }
        self.bound = Some(b);
    }

    /// The working copy of the folder: its ID from the record (a new one drawn), its number
    /// raised to the highest of its segments; `head` the branch of its work tree now.
    fn bind(&self, fs: &Fs, dir: &Path, project: &str, head: &str) -> Bound {
        let place = fs.canonicalize(dir).unwrap_or_else(|_| dir.to_path_buf()).display().to_string();
        let kept = self.record.get(project, &place);
        let copy = kept.as_ref().map_or_else(random_name, |c| c.id.clone());
        let seq = kept.map_or(0, |c| c.seq).max(highest_seq(&**fs, dir, &copy));
        let name = match &self.name {
            Name::Session(name) => name.clone(),
            Name::Branch => head.to_string(),
        };
        let bound = Bound { project: project.into(), place, session: format!("{copy}-{name}"), head: head.to_string(), copy, seq };
        self.record.put(&bound.project, &bound.place, &CopyRecord { id: bound.copy.clone(), seq: bound.seq });
        bound
    }

    /// Takes the lock of the history, waiting up to `wait` for another writer (none: one try);
    /// a lock older than [`STALE`] is taken over and noted.
    fn lock(&mut self, fs: &Fs, dir: &Path, wait: Duration) -> Option<Lock> {
        let path = dir.join(LOCK);
        fs.create_dir_all(path.parent()?).ok()?;
        let tries = wait.as_millis() / STEP.as_millis();
        let (mut tried, mut taken_over) = (0, false);
        loop {
            match Lock::take(fs, &path, "history") {
                Ok(lock) => return Some(lock),
                Err(e) if e.kind() == ErrorKind::AlreadyExists => {
                    let modified = fs.stat(&path).ok().and_then(|s| s.modified).and_then(|m| m.duration_since(UNIX_EPOCH).ok());
                    let age = modified.map(|m| (self.now_ms)().saturating_sub(u64::try_from(m.as_millis()).unwrap_or(u64::MAX)));
                    if !taken_over && age.is_some_and(|age| age > STALE.as_millis() as u64) {
                        taken_over = true;
                        if fs.remove_file(&path).is_ok() {
                            self.notes.push(Note::LockTakenOver(fsys::display_path(&path).into()));
                        }
                        continue;
                    }
                    if tried >= tries {
                        return None;
                    }
                    tried += 1;
                    std::thread::sleep(STEP);
                }
                Err(_) => return None,
            }
        }
    }
}

impl Drop for Writer {
    fn drop(&mut self) {
        self.close();
    }
}

/// The name of a front end in a line.
fn origin_name(origin: Origin) -> &'static str {
    match origin {
        Origin::Editor => "editor",
        Origin::Cli => "cli",
        Origin::Mcp => "mcp",
        Origin::Plugin => "plugin",
        Origin::Import => "import",
    }
}

/// The login name of the user (none in the browser).
pub fn login_name() -> String {
    std::env::var("USERNAME").or_else(|_| std::env::var("USER")).unwrap_or_default()
}

/// 8 random hex digits.
fn random_name() -> String {
    format!("{:08x}", crate::uuid::random() as u32)
}

/// The highest sequence number of the lines of the working copy `copy` in the segments of
/// `dir` it wrote: the last lines of its segments of the newest day (a segment is appended
/// to in the order of the numbers, which grow with the time).
fn highest_seq(fs: &dyn FileSystem, dir: &Path, copy: &str) -> u64 {
    let mine = format!("-{copy}-");
    let mut segments = Vec::new();
    for client in fs.list(&dir.join(DIR)).unwrap_or_default().into_iter().filter(|e| e.stat.is_dir) {
        segments.extend(fs.list(&client.path).unwrap_or_default().into_iter().filter(|e| !e.stat.is_dir && e.name.contains(&mine) && e.name.ends_with(".jsonl")));
    }
    let day = |name: &str| name.get(..10).unwrap_or_default().to_string();
    let Some(newest) = segments.iter().map(|e| day(&e.name)).max() else { return 0 };
    let mut highest = 0;
    for segment in segments.iter().filter(|e| day(&e.name) == newest) {
        let Ok(bytes) = fs.read(&segment.path) else { continue };
        #[derive(Deserialize)]
        struct Head {
            copy: String,
            seq: u64,
        }
        // The last line that reads (one cut off by a crash does not).
        let last = bytes.split(|b| *b == b'\n').rev().filter_map(|text| serde_json::from_slice::<Head>(text).ok()).find(|head| head.copy == copy);
        highest = highest.max(last.map_or(0, |head| head.seq));
    }
    highest
}

/// `cli-<branch>` of the git work tree `dir` is in: the branch of its `HEAD` (a `.git` file's
/// `gitdir:` followed, as in a worktree or submodule, also relative to it), `cli-detached` for
/// a detached head, `cli` outside git and in a reftable repository, whose `HEAD` file names no
/// branch (`refs/heads/.invalid`). Characters a file name cannot hold become `_`, a `/` `+`.
fn branch_name(fs: &dyn FileSystem, dir: &Path) -> String {
    // Without the verbatim prefix of Windows, under which a relative `gitdir:` (`..`) does not resolve.
    let plain = |path: &Path| fs.canonicalize(path).map(|c| PathBuf::from(fsys::display_path(&c)));
    let mut at = plain(dir).unwrap_or_else(|_| dir.to_path_buf());
    loop {
        let git = at.join(".git");
        if let Ok(stat) = fs.stat(&git) {
            let gitdir = if stat.is_dir {
                Some(git)
            } else {
                let text = fs.read(&git).ok().map(|b| String::from_utf8_lossy(&b).into_owned()).unwrap_or_default();
                text.lines().next().and_then(|l| l.strip_prefix("gitdir:")).map(|p| at.join(p.trim())).map(|g| plain(&g).unwrap_or(g))
            };
            let head = gitdir.and_then(|g| fs.read(&g.join("HEAD")).ok()).map(|h| String::from_utf8_lossy(&h).trim().to_string()).unwrap_or_default();
            return match head.strip_prefix("ref:").map(str::trim) {
                Some(reference) => {
                    let branch = reference.strip_prefix("refs/heads/").unwrap_or(reference);
                    if branch == ".invalid" {
                        return "cli".into();
                    }
                    let safe: String = branch.chars().map(|c| if c == '/' { '+' } else if c.is_ascii_alphanumeric() || "._-".contains(c) { c } else { '_' }).collect();
                    format!("cli-{safe}")
                }
                None => "cli-detached".into(),
            };
        }
        if !at.pop() {
            return "cli".into();
        }
    }
}

/// One revision of an item as read from the history ([`library`]): the entry with what its
/// line says of it.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct Revision {
    pub copy: String,
    pub seq: u64,
    /// The client and session of its line (a sync copies the line with them).
    #[serde(skip)]
    pub client: String,
    #[serde(skip)]
    pub session: String,
    /// As the line has it ([`parse_time`] reads it).
    pub time: String,
    /// The instant of `time`, milliseconds since 1970 (UTC); none for a time that does not read.
    #[serde(skip)]
    pub at: Option<i64>,
    pub author: String,
    pub front_end: String,
    pub command: String,
    /// The key the item had after the revision.
    pub key: String,
    pub hash: Option<String>,
    pub prev: Vec<String>,
}

/// The library entries of a folder's history ([`library`]), by item.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct LibraryHistory {
    /// The revisions of every item the history names, by kind and ID, in their order ([`order`]).
    pub items: BTreeMap<(String, String), Vec<Revision>>,
    /// Lines that could not be read, skipped.
    pub damaged: usize,
    /// Lines of a newer version of the line form, skipped.
    pub newer: usize,
    /// Segments and folders that could not be read.
    pub unread: usize,
    /// The project has changes its folder does not hold yet (an edit before the next fold, a
    /// dry run), set by the reader: an item whose hash no revision has may be one of them, so
    /// none is called changed outside the history.
    pub unsaved: bool,
}

/// What the history says of one item of the project.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct ItemHistory {
    pub kind: String,
    pub key: String,
    pub id: String,
    /// The item's hash now.
    pub hash: String,
    /// The time of the latest revision, in their order, whose hash is the item's now; none for
    /// an item without revisions and for one changed outside the history.
    pub changed: Option<String>,
    /// The item has revisions and none of them has its hash now: it was changed outside the
    /// history (a build before this one, the merge driver, a hand edit).
    pub outside: bool,
    pub revisions: Vec<Revision>,
}

impl LibraryHistory {
    /// The revisions of the item `id` of `kind`, in their order.
    pub fn revisions(&self, kind: &str, id: &str) -> &[Revision] {
        self.items.get(&(kind.to_string(), id.to_string())).map_or(&[], Vec::as_slice)
    }

    /// The history of the item `item` of the project.
    pub fn of(&self, item: &Item) -> ItemHistory {
        let revisions = self.revisions(&item.kind, &item.id).to_vec();
        let changed = revisions.iter().rev().find(|r| r.hash.as_deref() == Some(item.hash.as_str())).map(|r| r.time.clone());
        let outside = !self.unsaved && !revisions.is_empty() && changed.is_none();
        ItemHistory { kind: item.kind.clone(), key: item.key.clone(), id: item.id.clone(), hash: item.hash.clone(), changed, outside, revisions }
    }

    /// Every hash the item `id` of `kind` had or replaced in the history.
    pub fn chain(&self, kind: &str, id: &str) -> BTreeSet<&str> {
        self.revisions(kind, id).iter().flat_map(|r| r.hash.iter().chain(&r.prev)).map(String::as_str).collect()
    }

    /// What the check of the history reports for the project's `items`, translated: lines
    /// skipped, files that could not be read, items changed outside the history.
    pub fn check(&self, items: &[Item]) -> Vec<String> {
        let mut notes = Vec::new();
        if self.damaged > 0 {
            notes.push(tr_fmt!("{} lines of the history of the project folder could not be read and were skipped", self.damaged));
        }
        if self.newer > 0 {
            notes.push(tr_fmt!("{} lines of the history of the project folder were written by a newer version and were skipped", self.newer));
        }
        if self.unread > 0 {
            notes.push(tr_fmt!("{} files or folders of the history of the project folder could not be read", self.unread));
        }
        let outside = items.iter().filter(|i| self.of(i).outside).count();
        if outside > 0 {
            notes.push(tr_fmt!("{} library items were changed outside the history (by an older version, a merge or by hand); their next change links them again", outside));
        }
        notes
    }
}

/// Reads the library entries of every segment of the history of the folder `dir`,
/// de-duplicated by (`copy`, `seq`) and item, the revisions of each item in their order ([`order`]).
/// A line that does not read is counted in [`LibraryHistory::damaged`], one of a newer
/// version in [`LibraryHistory::newer`]; both are skipped. A file or folder that cannot be
/// read is counted in [`LibraryHistory::unread`]. A line copied from another folder
/// (`{"v", "copy", "seq", "copied": <line>}`) counts as the line it copies with the entries
/// it holds: several partial copies of one line and the line itself add up. Read on demand
/// (the pane, the tools), never at open.
pub fn library(fs: &dyn FileSystem, dir: &Path) -> LibraryHistory {
    let mut out = LibraryHistory::default();
    let mut seen = BTreeSet::new();
    let mut found: BTreeMap<(String, String), Vec<Revision>> = BTreeMap::new();
    // What is not there is no error: a folder without history, a segment a merge took away.
    let failed = |e: &std::io::Error| usize::from(e.kind() != ErrorKind::NotFound);
    let listed = |path: &Path, unread: &mut usize| {
        let mut entries = fs.list(path).unwrap_or_else(|e| {
            *unread += failed(&e);
            Vec::new()
        });
        entries.sort_by(|a, b| a.name.cmp(&b.name));
        entries
    };
    for client in listed(&dir.join(DIR), &mut out.unread).into_iter().filter(|e| e.stat.is_dir) {
        for segment in listed(&client.path, &mut out.unread).into_iter().filter(|e| !e.stat.is_dir && e.name.ends_with(".jsonl")) {
            let bytes = match fs.read(&segment.path) {
                Ok(bytes) => bytes,
                Err(e) => {
                    out.unread += failed(&e);
                    continue;
                }
            };
            for text in bytes.split(|b| *b == b'\n').filter(|t| !t.iter().all(u8::is_ascii_whitespace)) {
                match read_line(text) {
                    Read::Line(line) => {
                        let at = parse_time(&line.time);
                        for e in line.library {
                            if !seen.insert((line.copy.clone(), line.seq, e.kind.clone(), e.id.clone())) {
                                continue;
                            }
                            let revision = Revision { copy: line.copy.clone(), seq: line.seq, client: line.client.clone(), session: line.session.clone(), time: line.time.clone(), at, author: line.author.clone(), front_end: line.front_end.clone(), command: line.command.clone(), key: e.key, hash: e.hash, prev: e.prev };
                            found.entry((e.kind, e.id)).or_default().push(revision);
                        }
                    }
                    Read::Newer => out.newer += 1,
                    Read::Damaged => out.damaged += 1,
                }
            }
        }
    }
    out.items = found.into_iter().map(|(id, revisions)| (id, order(revisions))).collect();
    out
}

enum Read {
    Line(Box<Line>),
    Newer,
    Damaged,
}

fn read_line(text: &[u8]) -> Read {
    let newer = |v: &serde_json::Value| v.get("v").and_then(serde_json::Value::as_u64).is_some_and(|v| v > u64::from(VERSION));
    let Ok(value) = serde_json::from_slice::<serde_json::Value>(text) else { return Read::Damaged };
    if newer(&value) {
        return Read::Newer;
    }
    let value = match value.get("copied") {
        Some(copied) if newer(copied) => return Read::Newer,
        Some(copied) => copied.clone(),
        None => value,
    };
    match serde_json::from_value::<Line>(value) {
        Ok(line) if !line.copy.is_empty() => Read::Line(Box::new(line)),
        _ => Read::Damaged,
    }
}

/// The revisions of one item in their order: by the chain first (a revision whose `prev`
/// names another's `hash` follows it), then by `seq` within one working copy, and by time
/// only between revisions that neither link nor share a working copy, so that a clock that
/// is wrong on one computer can only misplace unlinked revisions. Revisions linked both ways
/// (a revert on two working copies) are taken by time, those of one working copy still by
/// their number. The working copies are merged by their next revisions: the cost follows the
/// revisions, the links between working copies and the number of working copies.
pub fn order(revisions: Vec<Revision>) -> Vec<Revision> {
    let mut with_hash: BTreeMap<&str, Vec<usize>> = BTreeMap::new();
    // The revisions left of every working copy, the next one last.
    let mut copies: BTreeMap<&str, Vec<usize>> = BTreeMap::new();
    for (i, r) in revisions.iter().enumerate() {
        if let Some(hash) = &r.hash {
            with_hash.entry(hash).or_default().push(i);
        }
        copies.entry(&r.copy).or_default().push(i);
    }
    for copy in copies.values_mut() {
        copy.sort_by_key(|&i| std::cmp::Reverse(revisions[i].seq));
    }
    // How many revisions of other working copies come first, and which wait for each.
    let mut waits = vec![0_usize; revisions.len()];
    let mut followers: Vec<Vec<usize>> = vec![Vec::new(); revisions.len()];
    for (b, rb) in revisions.iter().enumerate() {
        for &a in rb.prev.iter().filter_map(|p| with_hash.get(p.as_str())).flatten() {
            if revisions[a].copy != rb.copy {
                waits[b] += 1;
                followers[a].push(b);
            }
        }
    }
    let key = |i: &usize| (revisions[*i].at.unwrap_or(i64::MAX), revisions[*i].copy.as_str());
    let mut sorted = Vec::with_capacity(revisions.len());
    loop {
        let next = || copies.values().filter_map(|c| c.last().copied());
        // Linked both ways: the earliest of the next ones.
        let Some(i) = next().filter(|&i| waits[i] == 0).min_by_key(key).or_else(|| next().min_by_key(key)) else { break };
        if let Some(copy) = copies.get_mut(revisions[i].copy.as_str()) {
            copy.pop();
        }
        for &b in &followers[i] {
            waits[b] -= 1;
        }
        sorted.push(i);
    }
    let mut slots: Vec<Option<Revision>> = revisions.into_iter().map(Some).collect();
    sorted.into_iter().filter_map(|i| slots[i].take()).collect()
}

/// Milliseconds since 1970 (UTC) of a time in RFC 3339 form: `2026-12-07T14:05:09.120Z`, with
/// any number of fraction digits or none, `Z` or an offset (`+01:00`, `-0500`). The writer
/// writes the first form; lines copied from elsewhere may hold the others. Times are compared
/// as instants, never as text.
pub fn parse_time(text: &str) -> Option<i64> {
    let t = text.trim();
    let b = t.as_bytes();
    if b.len() < 20 || !matches!(b[10], b'T' | b't' | b' ') || b[13] != b':' || b[16] != b':' {
        return None;
    }
    let secs = i64::try_from(openecraft_parts::unix_from_date(t)?).ok()?;
    let mut rest = t.get(19..)?;
    let mut ms = 0;
    if let Some(r) = rest.strip_prefix('.').or_else(|| rest.strip_prefix(',')) {
        let digits = r.len() - r.trim_start_matches(|c: char| c.is_ascii_digit()).len();
        if digits == 0 {
            return None;
        }
        let first: String = r[..digits].chars().chain("000".chars()).take(3).collect();
        ms = first.parse::<i64>().ok()?;
        rest = &r[digits..];
    }
    let offset = match rest {
        "Z" | "z" => 0,
        _ => {
            let sign = match rest.as_bytes().first()? {
                b'+' => 1,
                b'-' => -1,
                _ => return None,
            };
            let hm: String = rest[1..].chars().filter(|c| *c != ':').collect();
            if hm.len() != 4 || !hm.chars().all(|c| c.is_ascii_digit()) {
                return None;
            }
            sign * (hm[..2].parse::<i64>().ok()? * 60 + hm[2..].parse::<i64>().ok()?)
        }
    };
    Some(secs * 1000 + ms - offset * 60_000)
}

/// The tool `library_history` on the project `prj` and the history of its folder (none: not in
/// one): the items of `kind`, or of every kind; with `key` (which needs `kind`) the revisions of
/// that item ([`history_json`]). The same for the command line and the editor's host.
pub fn answer(history: Option<&LibraryHistory>, prj: &crate::model::Project, kind: Option<&str>, key: Option<&str>) -> Result<serde_json::Value, String> {
    let kind = kind.filter(|k| !k.is_empty());
    let key = key.filter(|k| !k.is_empty());
    let kinds = library::kinds();
    if let Some(kind) = kind.filter(|k| !kinds.contains(k)) {
        return Err(tr_fmt!("Unknown kind of library item: {} (kinds: {})", kind, kinds.join(", ")));
    }
    let items: Vec<Item> = library::items(prj)?.items.into_iter().filter(|i| kind.is_none_or(|k| i.kind == k)).collect();
    let select = match (kind, key) {
        (Some(kind), Some(key)) => Some((kind, key)),
        (None, Some(_)) => return Err(openecraft_i18n::tr("The key of a library item needs its kind").to_string()),
        _ => None,
    };
    history_json(history, &items, select)
}

/// The answer of the tool `library_history` for the project's `items` and the history of its
/// folder (none: the project is not in a folder, `history` false): with `select` (kind and
/// key) that item's revisions, else every item with its changed date and number of revisions;
/// `notes` what the check of the history reports ([`LibraryHistory::check`]).
pub fn history_json(history: Option<&LibraryHistory>, items: &[Item], select: Option<(&str, &str)>) -> Result<serde_json::Value, String> {
    use serde_json::json;
    let empty = LibraryHistory::default();
    let h = history.unwrap_or(&empty);
    let mut out = match select {
        Some((kind, key)) => {
            let item = items.iter().find(|i| i.kind == kind && i.key == key).ok_or_else(|| tr_fmt!("No library item {} of the kind {}", key, kind))?;
            let i = h.of(item);
            json!({ "kind": i.kind, "key": i.key, "id": i.id, "hash": i.hash, "changed": i.changed, "outside_history": i.outside, "revisions": i.revisions })
        }
        None => {
            let list: Vec<serde_json::Value> = items
                .iter()
                .map(|item| {
                    let i = h.of(item);
                    json!({ "kind": i.kind, "key": i.key, "id": i.id, "hash": i.hash, "changed": i.changed, "outside_history": i.outside, "revisions": i.revisions.len() })
                })
                .collect();
            json!({ "items": list })
        }
    };
    out["history"] = json!(history.is_some());
    out["skipped_lines"] = json!(h.damaged + h.newer);
    out["unread_files"] = json!(h.unread);
    out["notes"] = json!(h.check(items));
    Ok(out)
}

#[cfg(test)]
mod tests;

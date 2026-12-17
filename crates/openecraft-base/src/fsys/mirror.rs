//! The file system of the browser (roadmap 3.30, `docs/roadmap/plans/3-30-opfs.md`):
//! the stores call [`FileSystem`] synchronously, while the browser's private file system
//! (OPFS) answers asynchronously, and synchronously only in a worker. [`MirrorFs`] keeps
//! the files of the open folders in memory, answers every call at once and logs each
//! change in order; the page hands the log to the worker that owns the private file
//! system as a [`Batch`] (one buffer, [`Batch::encode`]), and the worker applies it
//! change by change as [`apply`] does and confirms it. The worker reads a folder back as
//! a [`snapshot`], which [`MirrorFs::load`] takes. Nothing here knows the browser: the
//! worker is `openecraft/opfs.js`, the glue of the page `openecraft_ui::io::OpfsWorker`.
//!
//! Changes are never merged or reordered: a page killed at any time leaves on the disk
//! the changes up to some point of the log, as a disk does after a crash, which the
//! journal and the atomic saves (a write and a rename) rely on. After a change the worker
//! could not make, the worker makes nothing more of that mirror (the rest of the batch and
//! every later batch are dropped) and the mirror hands nothing more out, so the disk keeps
//! a prefix of the log.
//!
//! The change times of the files are those of the disk: the snapshot carries the time
//! the worker read of each file (`File.lastModified`, wire version 3), and a write of the
//! mirror dates the file by the page's clock ([`MirrorFs::with_clock`]), never before a
//! time loaded or written before, so that the stamps of a folder hold without hashing and
//! a stamp never holds for a file changed since. A file the snapshot gives no time (a
//! worker of an earlier version) has none: every stamp of it is checked by its hash. An
//! append goes to the worker as the bytes it adds ([`Change::Append`], wire version 2).

use super::{Entry, FileSystem, MemoryFs, Stat};
use std::collections::{BTreeMap, HashSet};
use std::io::{self, ErrorKind};
use std::path::{Component, Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::Mutex;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

/// One change of a [`MirrorFs`], to be made on the disk in the order of the log.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Change {
    /// Creates the file or replaces its content (also `create_new`, `copy` and the
    /// temporary file of `write_atomic`).
    Write { path: PathBuf, bytes: Vec<u8> },
    /// Moves a file or folder, replacing a file at `to`.
    Rename { from: PathBuf, to: PathBuf },
    RemoveFile { path: PathBuf },
    RemoveDir { path: PathBuf },
    CreateDir { path: PathBuf },
    /// The changes before it are durable (flushed) before the worker confirms it; a
    /// change confirmed without a later barrier is made, not necessarily durable.
    Flush { path: PathBuf },
    /// Adds `bytes` to the end of the file, made if missing (the journal's lines): only
    /// the bytes added go to the worker, not the whole file again. Wire version 2.
    Append { path: PathBuf, bytes: Vec<u8> },
}

/// The changes logged since the last batch; `first` is the number of the first one
/// (the changes of a mirror are numbered from 1). `mirror` is the [`FileSystem::id`] of
/// the mirror that logged them: the worker answers with it, so that an answer for the
/// mirror of a project closed meanwhile is not taken by the next one.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Batch {
    pub mirror: u64,
    pub first: u64,
    pub changes: Vec<Change>,
}

/// The mark and version of an encoded [`Batch`]; another version is refused. Version 2
/// adds [`Change::Append`]; a batch without one is written as version 1, which a worker of
/// version 1 still takes, and version 1 is read as before.
const MAGIC: &[u8; 4] = b"OECM";
const VERSION: u8 = 2;
/// The version without [`Change::Append`].
const PLAIN: u8 = 1;
/// The version of a snapshot with the times of its files ([`encode_timed_snapshot`]): a
/// file with its time (tag 8). Never a batch.
const TIMED: u8 = 3;

/// The length of the head of an encoded batch: mark, version, mirror, first and count.
const HEADER: usize = 4 + 1 + 8 + 8 + 4;

impl Batch {
    /// The number of the last change, `first - 1` for an empty batch.
    pub fn last(&self) -> u64 {
        self.first.saturating_sub(1).saturating_add(self.changes.len() as u64)
    }

    /// The batch as one buffer for the worker: the mark, the version, `mirror`, `first`
    /// and the count, then per change a tag, its paths (length `u32`, UTF-8, as [`wire`]
    /// spells them) and its content (length `u64`), little endian.
    pub fn encode(&self) -> io::Result<Vec<u8>> {
        let content = |c: &Change| match c {
            Change::Write { bytes, .. } | Change::Append { bytes, .. } => bytes.len(),
            _ => 0,
        };
        let version = if self.changes.iter().any(|c| matches!(c, Change::Append { .. })) { VERSION } else { PLAIN };
        let mut out = head(version, self.mirror, self.first, self.changes.len(), self.changes.iter().map(|c| 32 + content(c)).sum())?;
        for change in &self.changes {
            let (tag, paths): (u8, [Option<&Path>; 2]) = match change {
                Change::Write { path, .. } => (1, [Some(path), None]),
                Change::Rename { from, to } => (2, [Some(from), Some(to)]),
                Change::RemoveFile { path } => (3, [Some(path), None]),
                Change::RemoveDir { path } => (4, [Some(path), None]),
                Change::CreateDir { path } => (5, [Some(path), None]),
                Change::Flush { path } => (6, [Some(path), None]),
                Change::Append { path, .. } => (7, [Some(path), None]),
            };
            out.push(tag);
            for path in paths.into_iter().flatten() {
                put_path(&mut out, path)?;
            }
            if let Change::Write { bytes, .. } | Change::Append { bytes, .. } = change {
                put_bytes(&mut out, bytes);
            }
        }
        Ok(out)
    }

    /// The batch of [`Batch::encode`]; a damaged or cut buffer fails with `InvalidData`,
    /// as do numbers no mirror gives (a first change 0, a last one past `u64::MAX`).
    pub fn decode(data: &[u8]) -> io::Result<Batch> {
        let mut at = Reader(data);
        if at.take(4)? != MAGIC {
            return Err(invalid("no batch of this version"));
        }
        let version = at.take(1)?[0];
        if !(PLAIN..=VERSION).contains(&version) {
            return Err(invalid("no batch of this version"));
        }
        let mirror = at.u64()?;
        let first = at.u64()?;
        let count = at.u32()?;
        if first == 0 || count > 0 && first.checked_add(u64::from(count) - 1).is_none() {
            return Err(invalid("no change has this number"));
        }
        let mut changes = Vec::with_capacity(count.min(1 << 16) as usize);
        for _ in 0..count {
            let change = match at.take(1)?[0] {
                1 => Change::Write { path: at.path()?, bytes: at.bytes()? },
                2 => Change::Rename { from: at.path()?, to: at.path()? },
                3 => Change::RemoveFile { path: at.path()? },
                4 => Change::RemoveDir { path: at.path()? },
                5 => Change::CreateDir { path: at.path()? },
                6 => Change::Flush { path: at.path()? },
                7 if version >= 2 => Change::Append { path: at.path()?, bytes: at.bytes()? },
                tag => return Err(invalid(&format!("unknown change {tag}"))),
            };
            changes.push(change);
        }
        if !at.0.is_empty() {
            return Err(invalid("data after the last change"));
        }
        Ok(Batch { mirror, first, changes })
    }
}

fn invalid(what: &str) -> io::Error {
    io::Error::new(ErrorKind::InvalidData, what.to_string())
}

/// The head of an encoded batch or snapshot of `count` changes, with room for `rest` bytes.
fn head(version: u8, mirror: u64, first: u64, count: usize, rest: usize) -> io::Result<Vec<u8>> {
    let mut out = Vec::with_capacity(HEADER + rest);
    out.extend_from_slice(MAGIC);
    out.push(version);
    out.extend_from_slice(&mirror.to_le_bytes());
    out.extend_from_slice(&first.to_le_bytes());
    out.extend_from_slice(&u32::try_from(count).map_err(|_| invalid("too many changes"))?.to_le_bytes());
    Ok(out)
}

fn put_path(out: &mut Vec<u8>, path: &Path) -> io::Result<()> {
    let text = wire(path)?;
    out.extend_from_slice(&u32::try_from(text.len()).map_err(|_| invalid("path too long"))?.to_le_bytes());
    out.extend_from_slice(text.as_bytes());
    Ok(())
}

fn put_bytes(out: &mut Vec<u8>, bytes: &[u8]) {
    out.extend_from_slice(&(bytes.len() as u64).to_le_bytes());
    out.extend_from_slice(bytes);
}

/// `time` in whole milliseconds since 1970, as `File.lastModified` gives it; none before 1970.
fn millis(time: SystemTime) -> Option<u64> {
    time.duration_since(UNIX_EPOCH).ok().and_then(|d| u64::try_from(d.as_millis()).ok())
}

/// `path` as the worker takes it: a `/` and its names joined by `/`, so that every
/// spelling of a path (`/a//b/`, `/a/./b`, `\` between names on Windows) is one text. The
/// private file system has one root and no current folder: a path that is not rooted,
/// with `..` or a drive, or with a name that is no UTF-8 or holds a `\` (a name the File
/// System standard refuses) is refused with `InvalidInput`: the worker could not make it.
pub fn wire(path: &Path) -> io::Result<String> {
    let mut parts = path.components();
    if parts.next() != Some(Component::RootDir) {
        return Err(refused(path, "no path of the private file system"));
    }
    let mut out = String::new();
    for part in parts {
        match part {
            Component::CurDir => {}
            Component::Normal(name) => {
                let name = name.to_str().ok_or_else(|| refused(path, "no UTF-8"))?;
                if name.contains('\\') {
                    return Err(refused(path, "a name with a \\"));
                }
                out.push('/');
                out.push_str(name);
            }
            _ => return Err(refused(path, "no path of the private file system")),
        }
    }
    Ok(if out.is_empty() { "/".to_string() } else { out })
}

fn refused(path: &Path, why: &str) -> io::Error {
    io::Error::new(ErrorKind::InvalidInput, format!("{}: {why}", path.display()))
}

struct Reader<'a>(&'a [u8]);

impl<'a> Reader<'a> {
    fn take(&mut self, n: usize) -> io::Result<&'a [u8]> {
        if self.0.len() < n {
            return Err(invalid("batch cut short"));
        }
        let (head, rest) = self.0.split_at(n);
        self.0 = rest;
        Ok(head)
    }

    fn u32(&mut self) -> io::Result<u32> {
        Ok(u32::from_le_bytes(self.take(4)?.try_into().expect("4 bytes")))
    }

    fn u64(&mut self) -> io::Result<u64> {
        Ok(u64::from_le_bytes(self.take(8)?.try_into().expect("8 bytes")))
    }

    fn path(&mut self) -> io::Result<PathBuf> {
        let len = self.u32()? as usize;
        let text = std::str::from_utf8(self.take(len)?).map_err(|_| invalid("path is no UTF-8"))?;
        Ok(PathBuf::from(text))
    }

    fn bytes(&mut self) -> io::Result<Vec<u8>> {
        let len = usize::try_from(self.u64()?).map_err(|_| invalid("file too long"))?;
        Ok(self.take(len)?.to_vec())
    }
}

/// A folder as the worker read it ([`snapshot`]): each path with its content, none for a folder.
pub type Snapshot = Vec<(PathBuf, Option<Vec<u8>>)>;

/// The change times of the files of a snapshot, by their paths ([`times`]; the worker's
/// `File.lastModified`).
pub type Times = BTreeMap<PathBuf, SystemTime>;

/// A [`snapshot`] as a worker of version 1 sends it to the page: a [`Batch`] of the
/// mirror `mirror` numbered from 1 that creates each folder and writes each file, in the
/// order of the snapshot, without their times.
pub fn encode_snapshot(mirror: u64, entries: &[(PathBuf, Option<Vec<u8>>)]) -> io::Result<Vec<u8>> {
    let changes = entries
        .iter()
        .map(|(path, bytes)| match bytes {
            None => Change::CreateDir { path: path.clone() },
            Some(bytes) => Change::Write { path: path.clone(), bytes: bytes.clone() },
        })
        .collect();
    Batch { mirror, first: 1, changes }.encode()
}

/// A [`snapshot`] with the change times of its files as the worker sends it (version 3):
/// as [`encode_snapshot`], but a file with a time in `times` (in whole milliseconds since
/// 1970) has the tag 8, its path, the time (`u64`) and its content.
pub fn encode_timed_snapshot(mirror: u64, entries: &[(PathBuf, Option<Vec<u8>>)], times: &Times) -> io::Result<Vec<u8>> {
    let mut out = head(TIMED, mirror, 1, entries.len(), entries.iter().map(|(_, bytes)| 40 + bytes.as_ref().map_or(0, Vec::len)).sum())?;
    for (path, bytes) in entries {
        let time = bytes.as_ref().and(times.get(path)).copied().and_then(millis);
        out.push(match (bytes, time) {
            (None, _) => 5,
            (Some(_), None) => 1,
            (Some(_), Some(_)) => 8,
        });
        put_path(&mut out, path)?;
        if let Some(ms) = time {
            out.extend_from_slice(&ms.to_le_bytes());
        }
        if let Some(bytes) = bytes {
            put_bytes(&mut out, bytes);
        }
    }
    Ok(out)
}

/// The mirror, the snapshot and the times of its files of [`encode_timed_snapshot`], or of
/// [`encode_snapshot`] (no times); anything else than folders and files fails with
/// `InvalidData`.
pub fn decode_snapshot(data: &[u8]) -> io::Result<(u64, Snapshot, Times)> {
    if data.get(4) != Some(&TIMED) {
        let batch = Batch::decode(data)?;
        let entries = batch
            .changes
            .into_iter()
            .map(|change| match change {
                Change::CreateDir { path } => Ok((path, None)),
                Change::Write { path, bytes } => Ok((path, Some(bytes))),
                _ => Err(invalid("a snapshot holds folders and files only")),
            })
            .collect::<io::Result<_>>()?;
        return Ok((batch.mirror, entries, Times::new()));
    }
    let mut at = Reader(data);
    if at.take(4)? != MAGIC {
        return Err(invalid("no snapshot of this version"));
    }
    at.take(1)?;
    let mirror = at.u64()?;
    if at.u64()? != 1 {
        return Err(invalid("a snapshot is numbered from 1"));
    }
    let count = at.u32()?;
    let (mut entries, mut times) = (Vec::with_capacity(count.min(1 << 16) as usize), Times::new());
    for _ in 0..count {
        match at.take(1)?[0] {
            1 => entries.push((at.path()?, Some(at.bytes()?))),
            5 => entries.push((at.path()?, None)),
            8 => {
                let path = at.path()?;
                let time = UNIX_EPOCH.checked_add(Duration::from_millis(at.u64()?)).ok_or_else(|| invalid("no time"))?;
                entries.push((path.clone(), Some(at.bytes()?)));
                times.insert(path, time);
            }
            _ => return Err(invalid("a snapshot holds folders and files only")),
        }
    }
    if !at.0.is_empty() {
        return Err(invalid("data after the last change"));
    }
    Ok((mirror, entries, times))
}

/// An answer of the worker, with the id of the mirror of the batch or load it answers.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Answer {
    /// The changes up to `last` are made.
    Done { mirror: u64, last: u64 },
    /// Change `number` could not be made, nor anything of the mirror after it.
    Failed { mirror: u64, number: u64, message: String },
    /// The folder `path` as the worker read it ([`encode_timed_snapshot`]) after the changes of
    /// the mirror up to `as_of`.
    Loaded { mirror: u64, path: PathBuf, as_of: u64, snapshot: Vec<u8> },
    /// The folder `path` could not be read.
    NotLoaded { mirror: u64, path: PathBuf, message: String },
}

/// Makes `change` on `fs`, as the worker makes it on the private file system.
pub fn apply(fs: &dyn FileSystem, change: &Change) -> io::Result<()> {
    match change {
        Change::Write { path, bytes } => fs.write(path, bytes),
        Change::Rename { from, to } => fs.rename(from, to),
        Change::RemoveFile { path } => fs.remove_file(path),
        Change::RemoveDir { path } => fs.remove_dir(path),
        Change::CreateDir { path } => fs.create_dir_all(path),
        Change::Flush { path } => fs.flush(path),
        Change::Append { path, bytes } => fs.append(path, bytes),
    }
}

/// The folder `root` and the folders and files below it, `root` first and each folder
/// before what is in it: a folder without content, a file with it. Links are left out
/// (the private file system has none).
pub fn snapshot(fs: &dyn FileSystem, root: &Path) -> io::Result<Vec<(PathBuf, Option<Vec<u8>>)>> {
    tree(fs, root)?.into_iter().map(|(path, is_dir)| Ok(if is_dir { (path, None) } else { (path.clone(), Some(fs.read(&path)?)) })).collect()
}

/// The change times of the files of [`snapshot`] `root` that have one, as the worker
/// sends them with it ([`encode_timed_snapshot`]).
pub fn times(fs: &dyn FileSystem, root: &Path) -> io::Result<Times> {
    let mut out = Times::new();
    for (path, is_dir) in tree(fs, root)? {
        if let Some(time) = (!is_dir).then(|| fs.stat(&path)).transpose()?.and_then(|stat| stat.modified) {
            out.insert(path, time);
        }
    }
    Ok(out)
}

/// The paths of [`snapshot`], each with whether it is a folder.
fn tree(fs: &dyn FileSystem, root: &Path) -> io::Result<Vec<(PathBuf, bool)>> {
    if !fs.is_dir(root) {
        return Err(io::Error::new(ErrorKind::NotFound, format!("{}: no folder", root.display())));
    }
    let mut out = vec![(root.to_path_buf(), true)];
    let mut dirs = vec![root.to_path_buf()];
    while let Some(dir) = dirs.pop() {
        let mut entries = fs.list(&dir)?;
        entries.sort_by(|a, b| a.name.cmp(&b.name));
        for entry in entries.into_iter().filter(|e| !e.stat.is_link) {
            if entry.stat.is_dir {
                dirs.push(entry.path.clone());
            }
            out.push((entry.path, entry.stat.is_dir));
        }
    }
    Ok(out)
}

#[derive(Debug, Default)]
struct Log {
    /// Changes not yet taken as a batch.
    pending: Vec<Change>,
    /// The number of the next change logged.
    next: u64,
    /// The number of the last change handed out by [`MirrorFs::take`].
    handed: u64,
    /// The last change the worker confirmed.
    confirmed: u64,
    /// Why the worker could not make a change: later changes are refused, none is handed
    /// out and no answer is taken any more.
    failed: Option<String>,
    /// No change is dated before this: the time of the last change, or just after the
    /// latest time a load gave a file.
    earliest: Option<SystemTime>,
}

/// Files in memory whose changes are logged for the disk (see the module). Reads never
/// wait; a change is refused once the worker reported a change it could not make
/// ([`MirrorFs::fail`]), so that the editor turns read-only instead of losing it.
#[derive(Debug)]
pub struct MirrorFs {
    mem: MemoryFs,
    log: Mutex<Log>,
    /// Milliseconds since 1970 by the clock of the page; none: the system's (native tests).
    clock: Option<fn() -> u64>,
    nonce: u64,
    /// The [`FileSystem::id`], new with every [`MirrorFs::load`].
    id: AtomicU64,
}

/// The ids of mirrors, apart from those of [`MemoryFs`] (which count from 1).
static MIRROR_IDS: AtomicU64 = AtomicU64::new(1 << 62);

impl MirrorFs {
    /// An empty mirror. `nonce` is drawn by the page (`crypto.getRandomValues`): the hash
    /// seeds of std are the same in every browser.
    pub fn new(nonce: u64) -> MirrorFs {
        MirrorFs { mem: MemoryFs::new(), log: Mutex::new(Log { next: 1, ..Log::default() }), nonce, clock: None, id: AtomicU64::new(MIRROR_IDS.fetch_add(1, Ordering::Relaxed)) }
    }

    /// The mirror tells the time of `clock` (milliseconds since 1970: `Date.now()` of the
    /// page) as [`FileSystem::now`] and dates its writes by it: std has no clock in the
    /// browser.
    pub fn with_clock(self, clock: fn() -> u64) -> MirrorFs {
        MirrorFs { clock: Some(clock), ..self }
    }

    /// [`MirrorFs::load_with_times`] of a snapshot without times (a worker of version 1):
    /// its files have none.
    pub fn load(&self, mirror: u64, as_of: u64, entries: impl IntoIterator<Item = (PathBuf, Option<Vec<u8>>)>) -> io::Result<()> {
        self.load_with_times(mirror, as_of, entries, &Times::new())
    }

    /// Takes a folder as the disk holds it (a [`snapshot`] of the worker for the mirror
    /// `mirror`, its folder first) without logging it: it is there already. `as_of` is the
    /// last change of the mirror the worker had made before it began to read; it counts
    /// as confirmed. What the mirror held below that folder is replaced, only once the
    /// whole snapshot was checked (a refused snapshot changes nothing), and the mirror
    /// takes a new [`FileSystem::id`], so that the caches of the process forget what they
    /// knew of its files. Refused with `ResourceBusy` when the snapshot is older than a
    /// change logged (`as_of < logged`), with `InvalidInput` for another mirror, and after
    /// [`MirrorFs::fail`] with its message for good: a new mirror (a load of the page) is
    /// needed. Each file takes its time of `times` (none when it has no time there), and
    /// later writes are dated after all of them.
    pub fn load_with_times(&self, mirror: u64, as_of: u64, entries: impl IntoIterator<Item = (PathBuf, Option<Vec<u8>>)>, times: &Times) -> io::Result<()> {
        let mut log = self.log();
        if let Some(message) = &log.failed {
            return Err(io::Error::other(message.clone()));
        }
        if mirror != self.id() {
            return Err(io::Error::new(ErrorKind::InvalidInput, "a snapshot for another mirror"));
        }
        if as_of > log.handed {
            return Err(invalid("a snapshot after a change not handed out"));
        }
        if as_of < log.next - 1 {
            return Err(io::Error::new(ErrorKind::ResourceBusy, "the snapshot is older than changes of the mirror"));
        }
        let mut entries = entries.into_iter();
        let Some((root, None)) = entries.next() else {
            return Err(invalid("a snapshot starts with its folder"));
        };
        // Checked before anything changes: each entry below the folder, once, after the
        // folder it is in (the order of `snapshot`).
        let entries: Vec<_> = entries.collect();
        let mut dirs = HashSet::from([root.clone()]);
        let mut seen = HashSet::new();
        for (path, bytes) in &entries {
            if !path.parent().is_some_and(|dir| dirs.contains(dir)) || !seen.insert(path.as_path()) {
                return Err(invalid("a snapshot holds what is below its folder, once and after the folder it is in"));
            }
            if bytes.is_none() {
                dirs.insert(path.clone());
            }
        }
        self.mem.create_dir_all(&root)?;
        for (path, is_dir) in tree(&self.mem, &root)?.into_iter().skip(1).rev() {
            if is_dir {
                self.mem.remove_dir(&path)?;
            } else {
                self.mem.remove_file(&path)?;
            }
        }
        for (path, bytes) in entries {
            match bytes {
                None => self.mem.create_dir_all(&path)?,
                Some(bytes) => {
                    self.mem.write(&path, &bytes)?;
                    let time = times.get(&path).copied();
                    self.mem.set_modified(&path, time)?;
                    if let Some(after) = time.and_then(|t| t.checked_add(Duration::from_millis(1))) {
                        log.earliest = log.earliest.max(Some(after));
                    }
                }
            }
        }
        log.confirmed = log.confirmed.max(as_of);
        self.id.store(MIRROR_IDS.fetch_add(1, Ordering::Relaxed), Ordering::Relaxed);
        Ok(())
    }

    fn log(&self) -> std::sync::MutexGuard<'_, Log> {
        self.log.lock().unwrap_or_else(|e| e.into_inner())
    }

    /// The changes logged since the last call, for the worker; an empty batch when there
    /// are none, and always after [`MirrorFs::fail`].
    pub fn take(&self) -> Batch {
        let mut log = self.log();
        let changes = std::mem::take(&mut log.pending);
        let first = log.next - changes.len() as u64;
        log.handed = log.next - 1;
        Batch { mirror: self.id(), first, changes }
    }

    /// The worker made the changes of the mirror `mirror` up to number `last`. An answer
    /// for another mirror, for a change not handed out yet or after [`MirrorFs::fail`] is
    /// ignored (false).
    pub fn confirm(&self, mirror: u64, last: u64) -> bool {
        let mut log = self.log();
        if mirror != self.id() || last > log.handed || log.failed.is_some() {
            return false;
        }
        log.confirmed = log.confirmed.max(last);
        true
    }

    /// The worker could not make the change `number` of the mirror `mirror` (the quota of
    /// the browser is used up, the private file system was cleared) and made nothing of
    /// the mirror after it: every later change fails with `message`, the changes not
    /// handed out yet never are and no later answer is taken, so the disk keeps the
    /// changes before `number`. An answer for another mirror, after a failure or for a
    /// change not handed out is ignored (false): the first failure counts.
    pub fn fail(&self, mirror: u64, number: u64, message: &str) -> bool {
        let mut log = self.log();
        if mirror != self.id() || log.failed.is_some() || !(1..=log.handed).contains(&number) {
            return false;
        }
        log.confirmed = log.confirmed.max(number - 1);
        log.pending.clear();
        log.failed = Some(message.to_string());
        true
    }

    /// Takes an answer of the worker: a confirmation or failure as [`MirrorFs::confirm`]
    /// and [`MirrorFs::fail`] do, a snapshot as [`MirrorFs::load`] does. A load answers with
    /// its folder and whether the mirror took it: a snapshot of another folder than the
    /// answer names, or a damaged one, fails with `InvalidData` and changes nothing. Like
    /// every answer, a load's answer for another mirror (the mirror of a project closed
    /// meanwhile, or this one before its last load) is ignored: none.
    pub fn answer(&self, answer: Answer) -> Option<(PathBuf, io::Result<()>)> {
        match answer {
            Answer::Loaded { mirror, .. } | Answer::NotLoaded { mirror, .. } if mirror != self.id() => None,
            Answer::Done { mirror, last } => {
                self.confirm(mirror, last);
                None
            }
            Answer::Failed { mirror, number, message } => {
                self.fail(mirror, number, &message);
                None
            }
            Answer::Loaded { mirror, path, as_of, snapshot } => {
                let loaded = decode_snapshot(&snapshot).and_then(|(of, entries, times)| {
                    let root = entries.first().map(|(root, _)| wire(root)).transpose()?;
                    if of != mirror || root.is_none() || root != Some(wire(&path)?) {
                        return Err(invalid("a snapshot of another folder or mirror than the answer names"));
                    }
                    self.load_with_times(mirror, as_of, entries, &times)
                });
                Some((path, loaded))
            }
            Answer::NotLoaded { path, message, .. } => Some((path, Err(io::Error::other(message)))),
        }
    }

    /// Why changes are refused, after [`MirrorFs::fail`].
    pub fn failure(&self) -> Option<String> {
        self.log().failed.clone()
    }

    /// The number of the last change logged.
    pub fn logged(&self) -> u64 {
        self.log().next - 1
    }

    /// The number of the last change handed out ([`MirrorFs::take`]): a load asked for
    /// after it reads the folder as of this change, since the worker makes the changes and
    /// the loads in the order they were sent (a failure arrives before the load's answer).
    pub fn handed(&self) -> u64 {
        self.log().handed
    }

    /// The number of the last change the worker confirmed: every change up to it is made
    /// on the disk (a snapshot sees it); it is durable up to the last confirmed barrier
    /// ([`FileSystem::flush`]).
    pub fn confirmed(&self) -> u64 {
        self.log().confirmed
    }

    /// Makes a change of `paths` in memory with `make` and logs `change` if it changed
    /// something (`make` gave true); the lock of the log is held throughout, so the log
    /// has the order of the memory. A path the worker could not make ([`wire`]) is
    /// refused before the memory changes.
    fn change(&self, paths: &[&Path], make: impl FnOnce(&MemoryFs) -> io::Result<bool>, change: impl FnOnce() -> Change) -> io::Result<()> {
        self.change_at(paths, |m, _| make(m), change)
    }

    /// [`MirrorFs::change`] whose `make` dates the files it writes by the time it is given:
    /// the page's clock, never before the time of the change before or of a file loaded.
    fn change_at(&self, paths: &[&Path], make: impl FnOnce(&MemoryFs, SystemTime) -> io::Result<bool>, change: impl FnOnce() -> Change) -> io::Result<()> {
        let mut log = self.log();
        if let Some(message) = &log.failed {
            return Err(io::Error::other(message.clone()));
        }
        for path in paths {
            wire(path)?;
        }
        let at = self.now().max(log.earliest.unwrap_or(UNIX_EPOCH));
        if make(&self.mem, at)? {
            log.earliest = Some(at);
            log.pending.push(change());
            log.next += 1;
        }
        Ok(())
    }
}

/// The file `path` `written` is dated `at` (see the module); a change: true.
fn dated(mem: &MemoryFs, path: &Path, at: SystemTime, written: io::Result<()>) -> io::Result<bool> {
    written?;
    mem.set_modified(path, Some(at))?;
    Ok(true)
}

impl FileSystem for MirrorFs {
    fn read(&self, path: &Path) -> io::Result<Vec<u8>> {
        self.mem.read(path)
    }

    fn write(&self, path: &Path, bytes: &[u8]) -> io::Result<()> {
        self.change_at(&[path], |m, at| dated(m, path, at, m.write(path, bytes)), || Change::Write { path: path.to_path_buf(), bytes: bytes.to_vec() })
    }

    fn create_new(&self, path: &Path, bytes: &[u8]) -> io::Result<()> {
        self.change_at(&[path], |m, at| dated(m, path, at, m.create_new(path, bytes)), || Change::Write { path: path.to_path_buf(), bytes: bytes.to_vec() })
    }

    fn rename(&self, from: &Path, to: &Path) -> io::Result<()> {
        // A rename onto itself changes nothing and is not logged: a worker without a move
        // makes a rename as a copy and a removal.
        self.change(&[from, to], |m| m.rename(from, to).map(|_| from != to), || Change::Rename { from: from.to_path_buf(), to: to.to_path_buf() })
    }

    fn remove_file(&self, path: &Path) -> io::Result<()> {
        self.change(&[path], |m| m.remove_file(path).map(|_| true), || Change::RemoveFile { path: path.to_path_buf() })
    }

    fn remove_dir(&self, path: &Path) -> io::Result<()> {
        self.change(&[path], |m| m.remove_dir(path).map(|_| true), || Change::RemoveDir { path: path.to_path_buf() })
    }

    /// Logs nothing for a folder that exists already.
    fn create_dir_all(&self, path: &Path) -> io::Result<()> {
        self.change(&[path], |m| if m.is_dir(path) { Ok(false) } else { m.create_dir_all(path).map(|_| true) }, || Change::CreateDir { path: path.to_path_buf() })
    }

    fn list(&self, dir: &Path) -> io::Result<Vec<Entry>> {
        self.mem.list(dir)
    }

    fn stat(&self, path: &Path) -> io::Result<Stat> {
        self.mem.stat(path)
    }

    /// Logs a barrier and returns at once: the page cannot wait for the worker. Once
    /// [`MirrorFs::confirmed`] reaches it, the changes before it are durable.
    fn flush(&self, path: &Path) -> io::Result<()> {
        self.change(&[path], |m| m.flush(path).map(|_| true), || Change::Flush { path: path.to_path_buf() })
    }

    fn canonicalize(&self, path: &Path) -> io::Result<PathBuf> {
        self.mem.canonicalize(path)
    }

    fn id(&self) -> u64 {
        self.id.load(Ordering::Relaxed)
    }

    fn nonce(&self) -> u64 {
        self.nonce
    }

    fn now(&self) -> SystemTime {
        match self.clock {
            Some(clock) => UNIX_EPOCH + Duration::from_millis(clock()),
            None => SystemTime::now(),
        }
    }

    /// The number of the last change logged.
    fn barrier(&self) -> u64 {
        self.logged()
    }

    /// The worker confirmed the changes up to `mark`: with a barrier among them, what came
    /// before it is durable. Refused for good once the worker could not make a change.
    fn durable(&self, mark: u64) -> io::Result<bool> {
        let log = self.log();
        if log.confirmed >= mark {
            return Ok(true);
        }
        match &log.failed {
            Some(message) => Err(io::Error::other(message.clone())),
            None => Ok(false),
        }
    }

    /// Logs the bytes added ([`Change::Append`]), not the whole file.
    fn append(&self, path: &Path, bytes: &[u8]) -> io::Result<()> {
        self.change_at(&[path], |m, at| dated(m, path, at, m.append(path, bytes)), || Change::Append { path: path.to_path_buf(), bytes: bytes.to_vec() })
    }
}

#[cfg(test)]
mod tests;

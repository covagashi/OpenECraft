//! The lease of the host of a project folder on a network share (ADR 0008, review
//! 2026-12-03 "file lease"; plan 3.26 PR 5): the share is trusted only to create a file that
//! does not exist yet and to rename, never for locks. A host holds the session of the
//! highest number in [`SESSION_DIR`] (`.session/<n>.json`): it made that file with an
//! exclusive create, so of two programs that take over at once exactly one wins
//! ([`claim`]), and it renews its heartbeat there ([`Lease::renew`]). Another program takes
//! over only once the heartbeat is older than the lease. Before it writes, the host checks
//! that no higher number exists and that its fence `.save/<n>/` is still there
//! ([`Lease::may_write`]): a new host moves the fences of the hosts before it to
//! `.save/stale/`, so an old host that wakes in the middle of a save stops.
//!
//! A save under the lease is staged in the fence ([`super::fold::apply_staged`]): its files
//! are written into `.save/<n>/` and renamed into place from there, so that the renames of a
//! host whose fence was moved aside find no source; the new host finishes a step stopped
//! that way from `.save/stale/<n>/` when it takes over, before anyone reads the files
//! ([`super::fold::recover_as`]). [`Held`] shares the lease
//! between the saves of the folder and the heartbeat of its host.
//!
//! The guests reach the host over the network ([`super::share`]), which also renews the
//! heartbeat of a host that does not edit. What is to come with the shared sessions (roadmap
//! 5.11): the tests on Windows Server, Samba and a NAS that a reader on another computer sees
//! the current listing. The takeover itself works
//! as on one computer ([`super::local`]): the new host replays the old host's journal and
//! numbers its lines after every number a guest saw ([`super::journal::Journal::go_on_after`]).

use super::local::SESSION_DIR;
use crate::fsys::{FileSystem, Fs};
use openecraft_i18n::{io_error, tr, tr_fmt};
use serde::{Deserialize, Serialize};
use std::io;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, MutexGuard};

/// The version of the session file.
pub const VERSION: u32 = 1;
/// The folder of the fences of the hosts, in the project folder (beside the save journal).
pub const SAVE_DIR: &str = ".save";
/// The folder the fences of the hosts before go to, in [`SAVE_DIR`].
pub const STALE_DIR: &str = "stale";

/// The times of a lease, in milliseconds (project settings).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Times {
    /// A host whose heartbeat is older is taken over.
    pub lease: u64,
    /// How often the host renews its heartbeat.
    pub heartbeat: u64,
}

impl Default for Times {
    fn default() -> Times {
        Times { lease: 120_000, heartbeat: 15_000 }
    }
}

/// The session file of a host on a share: who hosts, where guests reach it and how far it is.
#[derive(Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct SessionFile {
    pub v: u32,
    /// The session number: the name of the file.
    pub n: u64,
    pub computer: String,
    pub user: String,
    /// The client number and the editing session of the host's journal.
    pub client: u16,
    pub session: String,
    /// The last renewal, in milliseconds since 1970.
    pub heartbeat: u64,
    /// The number of the last transaction the files hold.
    pub folded: u64,
    /// Where guests reach the host (`address:port`).
    pub address: String,
    /// The version of the program.
    pub version: String,
    /// The host closed and handed the folder over: the next program takes over at once.
    #[serde(default)]
    pub released: bool,
    /// The key guests prove they know, and the host that it knows, when they connect
    /// (hexadecimal; [`super::share::wire`]): only who can read the share joins. Emptied when
    /// the host hands the folder over.
    #[serde(default)]
    pub key: String,
    /// The program (`editor`, `mcp`) and its process, for a guest of the same program on this computer.
    #[serde(default)]
    pub app: String,
    #[serde(default)]
    pub pid: u32,
    /// The lease the host renews within, in milliseconds (its settings): a program with a
    /// shorter one of its own waits this long all the same ([`claim`], [`holder`]).
    #[serde(default)]
    pub lease: u64,
}

impl std::fmt::Debug for SessionFile {
    /// Without the key: it lets whoever reads it into the host, and a log is read by more than the share.
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let key = if self.key.is_empty() { "" } else { "<hidden>" };
        f.debug_struct("SessionFile")
            .field("v", &self.v)
            .field("n", &self.n)
            .field("computer", &self.computer)
            .field("user", &self.user)
            .field("client", &self.client)
            .field("session", &self.session)
            .field("heartbeat", &self.heartbeat)
            .field("folded", &self.folded)
            .field("address", &self.address)
            .field("version", &self.version)
            .field("released", &self.released)
            .field("key", &key)
            .field("app", &self.app)
            .field("pid", &self.pid)
            .field("lease", &self.lease)
            .finish()
    }
}

/// What [`claim`] found.
#[derive(Debug)]
pub enum Claim {
    /// This program hosts the folder now.
    Host(Lease),
    /// Another program hosts it and renewed its heartbeat within the lease: this one joins it.
    Held(SessionFile),
    /// Another program took the next number first: this one joins it.
    Lost,
}

/// Why a host must not write.
#[derive(Clone, Debug, PartialEq)]
pub enum LeaseError {
    /// Another program took the folder over: the host writes nothing more and rejoins as a guest.
    Lost { by: u64 },
    /// The last renewal is older than half the lease: the host renews before it writes.
    Stale,
    /// The folder of the sessions cannot be read.
    Io(String),
}

impl std::fmt::Display for LeaseError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            LeaseError::Lost { by } => f.write_str(&tr_fmt!("Another program took over the project as session {}", by)),
            LeaseError::Stale => f.write_str(tr("The session was not renewed in time")),
            LeaseError::Io(why) => f.write_str(why),
        }
    }
}

/// The session numbers in the folder of the sessions of `project_dir`, lowest first.
pub fn numbers(fs: &dyn FileSystem, project_dir: &Path) -> io::Result<Vec<u64>> {
    let entries = match fs.list(&project_dir.join(SESSION_DIR)) {
        Ok(entries) => entries,
        Err(e) if e.kind() == io::ErrorKind::NotFound => return Ok(Vec::new()),
        Err(e) => return Err(e),
    };
    let mut numbers: Vec<u64> = entries.iter().filter(|e| !e.stat.is_dir).filter_map(|e| e.name.strip_suffix(".json")?.parse().ok()).collect();
    numbers.sort_unstable();
    Ok(numbers)
}

fn session_path(project_dir: &Path, n: u64) -> PathBuf {
    project_dir.join(SESSION_DIR).join(format!("{n}.json"))
}

/// The fence of the host of session `n`.
pub fn fence(project_dir: &Path, n: u64) -> PathBuf {
    project_dir.join(SAVE_DIR).join(n.to_string())
}

/// The host of `project_dir` now: the number of its session and its file; the file is none
/// while it cannot be read (just made, being renewed), which counts as a fresh heartbeat
/// within the lease of its last write ([`claim`]).
pub fn current(fs: &dyn FileSystem, project_dir: &Path) -> io::Result<Option<(u64, Option<SessionFile>)>> {
    let Some(&n) = numbers(fs, project_dir)?.last() else { return Ok(None) };
    let file = fs.read(&session_path(project_dir, n)).ok().and_then(|bytes| serde_json::from_slice(&bytes).ok());
    Ok(Some((n, file)))
}

/// Takes over the folder `project_dir` at the time `now` (milliseconds since 1970) for the
/// session `me` (its number and heartbeat are set here), unless a host renewed its lease
/// within `times.lease`. The next number is made with an exclusive create; the fences of the
/// hosts before go to `.save/stale/`, and the new host's is made.
pub fn claim(fs: Fs, project_dir: &Path, me: SessionFile, now: u64, times: Times) -> io::Result<Claim> {
    let mut current = current(&*fs, project_dir)?;
    if let Some((n, file)) = &mut current {
        match file {
            Some(file) if file.released || now.saturating_sub(file.heartbeat) >= lease_of(times, file) => {}
            Some(file) => return Ok(Claim::Held(file.clone())),
            // Just made or being renewed, unless it was last written before the lease: a
            // program that lost power between making the file and writing it.
            None if !unreadable_expired(&*fs, &session_path(project_dir, *n), now, times) => return Ok(Claim::Held(SessionFile { n: *n, ..Default::default() })),
            // Read again: a file the share does not give for a moment is no file lost, and
            // without it the new host would not know whose journal it takes over.
            None => *file = reread(&*fs, &session_path(project_dir, *n))?,
        }
    }
    // The host before is exactly the one read: had another program taken a number since, this
    // one would not get the next.
    let (n, previous) = current.map_or((1, None), |(n, file)| (n + 1, file));
    take(fs, project_dir, n, me, previous, now, times)
}

/// The session file of the program that holds the lease of `project_dir` at `now`, when one
/// does: renewed within `times.lease` and not handed over; a file that cannot be read counts
/// as just made unless it was last written before the lease ([`claim`]). A program that would
/// host the folder under the lock of the operating system joins that one instead.
pub fn holder(fs: &dyn FileSystem, project_dir: &Path, now: u64, times: Times) -> Option<SessionFile> {
    let (n, file) = current(fs, project_dir).ok()??;
    match file {
        Some(file) => (!file.released && now.saturating_sub(file.heartbeat) < lease_of(times, &file)).then_some(file),
        None => (!unreadable_expired(fs, &session_path(project_dir, n), now, times)).then(|| SessionFile { n, ..Default::default() }),
    }
}

/// The lease of the host of the session file `file` for a program whose own times are `times`: the longer of both.
fn lease_of(times: Times, file: &SessionFile) -> u64 {
    times.lease.max(file.lease)
}

/// The session file `path` read again: none when it is gone or does not parse (a write the
/// power cut off), an error when the share does not give it.
fn reread(fs: &dyn FileSystem, path: &Path) -> io::Result<Option<SessionFile>> {
    match fs.read(path) {
        Ok(bytes) => Ok(serde_json::from_slice(&bytes).ok()),
        Err(e) if e.kind() == io::ErrorKind::NotFound => Ok(None),
        Err(e) => Err(e),
    }
}

/// Whether the session file `path` that cannot be read was last written a lease or more
/// before `now`; never when the file system gives no time.
fn unreadable_expired(fs: &dyn FileSystem, path: &Path, now: u64, times: Times) -> bool {
    let Some(modified) = fs.stat(path).ok().and_then(|s| s.modified) else { return false };
    let at = modified.duration_since(std::time::UNIX_EPOCH).map_or(0, |d| u64::try_from(d.as_millis()).unwrap_or(u64::MAX));
    now.saturating_sub(at) >= times.lease
}

/// Makes the session file `n`: [`Claim::Lost`] when another program made it first.
fn take(fs: Fs, project_dir: &Path, n: u64, me: SessionFile, previous: Option<SessionFile>, now: u64, times: Times) -> io::Result<Claim> {
    let file = SessionFile { v: VERSION, n, heartbeat: now, released: false, lease: times.lease, ..me };
    fs.create_dir_all(&project_dir.join(SESSION_DIR))?;
    match fs.create_new(&session_path(project_dir, n), &serde_json::to_vec_pretty(&file).map_err(io::Error::other)?) {
        Ok(()) => {}
        Err(e) if e.kind() == io::ErrorKind::AlreadyExists => return Ok(Claim::Lost),
        Err(e) => return Err(e),
    }
    // The fences of the hosts before: their renames find no source after this.
    let saves = project_dir.join(SAVE_DIR);
    let stale = saves.join(STALE_DIR);
    if let Ok(entries) = fs.list(&saves) {
        for old in entries.iter().filter(|e| e.stat.is_dir && e.name.parse::<u64>().is_ok_and(|m| m < n)) {
            fs.create_dir_all(&stale)?;
            _ = fs.remove_dir(&stale.join(&old.name));
            // A file the old host still holds open in it (Windows, SMB) refuses the move for a moment.
            super::fold::Retry::default().run(|| fs.rename(&old.path, &stale.join(&old.name)))?;
        }
    }
    fs.create_dir_all(&fence(project_dir, n))?;
    // The step a host before left half done is finished before this host or anyone reads the
    // files; a failure leaves it to the first save.
    let damaged = super::fold::recover_as(&*fs, project_dir, Some(n), &super::fold::Retry::default()).ok().flatten().map_or(0, |done| done.damaged.len());
    Ok(Claim::Host(Lease { fs, dir: project_dir.to_path_buf(), file, previous: previous.map(Box::new), renewed: now, times, damaged }))
}

/// The lease of the host of a project folder on a share: see the module.
#[derive(Debug)]
pub struct Lease {
    fs: Fs,
    dir: PathBuf,
    file: SessionFile,
    /// The session file of the host before, which this one took over from (number `n - 1`).
    previous: Option<Box<SessionFile>>,
    /// The last renewal.
    renewed: u64,
    times: Times,
    /// The files whose staged bytes lost their hash in the step the takeover finished, not yet
    /// counted by a save ([`Held::take_damaged`]).
    damaged: usize,
}

impl Lease {
    pub fn file(&self) -> &SessionFile {
        &self.file
    }

    /// The session file of the host this one took over from: the number before its own, read
    /// by [`claim`] just before it made its own; none for the first host or a file that does not parse.
    pub fn previous(&self) -> Option<&SessionFile> {
        self.previous.as_deref()
    }

    /// Whether this program still hosts the folder: no higher number, and its fence is there.
    pub fn check(&self) -> Result<(), LeaseError> {
        let numbers = numbers(&*self.fs, &self.dir).map_err(|e| LeaseError::Io(io_error(&e)))?;
        if let Some(&by) = numbers.last().filter(|&&m| m > self.file.n) {
            return Err(LeaseError::Lost { by });
        }
        if !self.fs.is_dir(&fence(&self.dir, self.file.n)) {
            return Err(LeaseError::Lost { by: self.file.n + 1 });
        }
        Ok(())
    }

    /// Whether the host may start a save or confirm a guest's transaction at `now`: it holds
    /// the folder ([`Lease::check`]) and renewed within half the lease, so that no other
    /// program takes over before the save ends.
    pub fn may_write(&self, now: u64) -> Result<(), LeaseError> {
        if now.saturating_sub(self.renewed) >= self.times.lease / 2 {
            return Err(LeaseError::Stale);
        }
        self.check()
    }

    /// Whether the heartbeat is due at `now`.
    pub fn due(&self, now: u64) -> bool {
        now.saturating_sub(self.renewed) >= self.times.heartbeat
    }

    /// Renews the heartbeat at `now` with the number of the last folded transaction; an
    /// error, writing nothing, when another program took over.
    pub fn renew(&mut self, now: u64, folded: u64) -> Result<(), LeaseError> {
        self.check()?;
        let file = SessionFile { heartbeat: now, folded, ..self.file.clone() };
        self.write(&file)?;
        (self.file, self.renewed) = (file, now);
        Ok(())
    }

    /// Hands the folder over (the host closes): the next program takes over at once. The
    /// number stays taken, so that no later host gets the fence of this one.
    pub fn release(mut self, folded: u64) -> Result<(), LeaseError> {
        self.hand_over(folded)
    }

    fn hand_over(&mut self, folded: u64) -> Result<(), LeaseError> {
        self.check()?;
        self.file.released = true;
        // Nobody joins a host that went: the key leaves the share with it.
        self.file.key = String::new();
        self.file.folded = folded;
        let file = self.file.clone();
        self.write(&file)
    }

    /// Removes the session files and fences of the hosts before (after the next fold); nothing
    /// when this program no longer hosts the folder. The fences stay while a save journal
    /// waits to be finished from one of them ([`super::fold::recover_as`]), and a fence of this
    /// number or above (moved aside by a later host) is never this host's to remove.
    pub fn clean(&self) {
        if self.check().is_err() {
            return;
        }
        if let Ok(numbers) = numbers(&*self.fs, &self.dir) {
            for n in numbers.into_iter().filter(|&n| n < self.file.n) {
                _ = self.fs.remove_file(&session_path(&self.dir, n));
                remove_tree(&*self.fs, &super::share::guests_dir(&self.dir, n));
            }
        }
        if [super::fold::JOURNAL, super::fold::STAGED].iter().any(|journal| self.fs.exists(&self.dir.join(journal))) {
            return;
        }
        let stale = self.dir.join(SAVE_DIR).join(STALE_DIR);
        if let Ok(entries) = self.fs.list(&stale) {
            for e in entries.iter().filter(|e| e.stat.is_dir && e.name.parse::<u64>().is_ok_and(|m| m < self.file.n)) {
                remove_tree(&*self.fs, &e.path);
            }
            _ = self.fs.remove_dir(&stale);
        }
    }

    fn write(&self, file: &SessionFile) -> Result<(), LeaseError> {
        let bytes = serde_json::to_vec_pretty(file).map_err(|e| LeaseError::Io(e.to_string()))?;
        self.fs.write_atomic(&session_path(&self.dir, self.file.n), &bytes).map_err(|e| LeaseError::Io(io_error(&e)))
    }
}

/// The lease of a host shared by the saves of its folder and its heartbeat, with the clock
/// both take the time from ([`super::layout::ProjectFolderStore::stage_under`]).
#[derive(Clone)]
pub struct Held {
    lease: Arc<Mutex<Lease>>,
    /// The hosts before were cleaned up after ([`Held::clean_once`]).
    cleaned: Arc<std::sync::atomic::AtomicBool>,
    clock: Arc<dyn Fn() -> u64 + Send + Sync>,
}

impl std::fmt::Debug for Held {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Held").field("lease", &self.lease).finish_non_exhaustive()
    }
}

impl Held {
    /// The lease on the clock of the system (milliseconds since 1970).
    pub fn new(lease: Lease) -> Held {
        Held::with_clock(lease, crate::uuid::now_ms)
    }

    /// The lease on the clock `clock` (milliseconds; tests).
    pub fn with_clock(lease: Lease, clock: impl Fn() -> u64 + Send + Sync + 'static) -> Held {
        Held { lease: Arc::new(Mutex::new(lease)), cleaned: Arc::default(), clock: Arc::new(clock) }
    }

    fn lease(&self) -> MutexGuard<'_, Lease> {
        self.lease.lock().unwrap_or_else(std::sync::PoisonError::into_inner)
    }

    /// The session number: the name of the fence of the saves.
    pub fn n(&self) -> u64 {
        self.lease().file.n
    }

    /// Whether a save may start now ([`Lease::may_write`]): the session number when it may.
    pub fn may_save(&self) -> Result<u64, LeaseError> {
        let lease = self.lease();
        lease.may_write((self.clock)())?;
        Ok(lease.file.n)
    }

    /// Whether this program still hosts the folder ([`Lease::check`]).
    pub fn check(&self) -> Result<(), LeaseError> {
        self.lease().check()
    }

    /// The files the takeover left as they were because their staged bytes lost their hash
    /// ([`super::fold::recover_as`]), once: counted by the first save with the files another
    /// program changed.
    pub fn take_damaged(&self) -> usize {
        std::mem::take(&mut self.lease().damaged)
    }

    /// [`Lease::clean`] once for this lease: after its first save, which finished a step a host
    /// before left.
    pub fn clean_once(&self) {
        if !self.cleaned.swap(true, std::sync::atomic::Ordering::Relaxed) {
            self.lease().clean();
        }
    }

    /// Renews the heartbeat when it is due, with the number of the last folded transaction;
    /// whether it renewed.
    pub fn renew_if_due(&self, folded: u64) -> Result<bool, LeaseError> {
        let now = (self.clock)();
        let mut lease = self.lease();
        if !lease.due(now) {
            return Ok(false);
        }
        lease.renew(now, folded).map(|()| true)
    }

    /// Hands the folder over ([`Lease::release`]): the host closes, the next program takes over at once.
    pub fn release(&self, folded: u64) -> Result<(), LeaseError> {
        self.lease().hand_over(folded)
    }

    /// The time of the clock of the lease.
    pub fn now(&self) -> u64 {
        (self.clock)()
    }
}

/// Why the host of session `n` of `project_dir` cannot write: the session that took over.
pub fn lost(fs: &dyn FileSystem, project_dir: &Path, n: u64) -> LeaseError {
    let by = numbers(fs, project_dir).ok().and_then(|numbers| numbers.last().copied()).filter(|&m| m > n).unwrap_or(n + 1);
    LeaseError::Lost { by }
}

/// Removes the folder `dir` with what it holds; best effort.
pub(crate) fn remove_tree(fs: &dyn FileSystem, dir: &Path) {
    if let Ok(entries) = fs.list(dir) {
        for e in entries {
            if e.stat.is_dir {
                remove_tree(fs, &e.path);
            } else {
                _ = fs.remove_file(&e.path);
            }
        }
    }
    _ = fs.remove_dir(dir);
}

#[cfg(test)]
mod tests;

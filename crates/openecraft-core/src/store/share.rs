//! A project folder on a network share (ADR 0008, `docs/architecture/collaboration.md`,
//! "Collaboration on a network share"; plan 3.26 PR 5): the program that opens it first hosts
//! it under the lease of [`super::lease`] instead of the lock of the operating system, which a
//! share is not trusted to keep, and the next ones join it over the network ([`open`]).
//!
//! The host listens on every address of its computer and writes the one guests reach it at,
//! with a new key, into its session file `.session/<n>.json`; only who can read the share
//! reads the key. A guest connects to that address and both prove that they know the key
//! before a request passes ([`wire`]); then the requests and answers of one computer
//! ([`super::local`]) go sealed. A heartbeat renews the lease while the host runs, also when
//! nobody edits ([`Hosting`]). The host puts every transaction on the share before it
//! confirms it, and checks the lease before and after ([`record`]), so that a host that woke
//! after a takeover writes and confirms nothing the new host does not replay. When the
//! heartbeat is older than the lease, the next program that opens the folder takes it over
//! with the next number ([`lease::claim`]): it moves the old host's fence aside, replays the
//! old host's journal up to its last complete line ([`taken_over_lines`]) and numbers its
//! lines after it; a host that finds a higher number rejoins as a guest ([`Host::lost`]).
//! A host that closes hands the folder over at once.

pub mod wire;

use super::lease::{self, Claim, Held, LeaseError, SessionFile, Times};
use super::local::{Client, Guard, Host, Listening, Wake, ANSWER_TIMEOUT};
use super::journal::{self, Journal};
use super::replay;
use crate::engine::Txn;
use crate::fsys::{FileSystem, Fs};
use openecraft_i18n::{io_error, tr};
use std::io;
use std::net::{IpAddr, Ipv4Addr, TcpListener, UdpSocket};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::mpsc::{self, RecvTimeoutError, Sender};
use std::sync::Arc;
use std::thread::JoinHandle;
use std::time::Duration;

/// The clock of a program in milliseconds since 1970 (`uuid::now_ms`; tests give their own).
pub type Clock = Arc<dyn Fn() -> u64 + Send + Sync>;

/// How a program hosts a folder on a share.
#[derive(Clone, Debug)]
pub struct Options {
    /// The lease and the heartbeat (project settings).
    pub times: Times,
    /// Where the host listens: every address of the computer (127.0.0.1 in tests).
    pub bind: IpAddr,
    /// How often the heartbeat looks whether a renewal is due.
    pub tick: Duration,
}

impl Default for Options {
    fn default() -> Options {
        Options { times: Times::default(), bind: IpAddr::V4(Ipv4Addr::UNSPECIFIED), tick: Duration::from_secs(1) }
    }
}

impl Options {
    /// Listening on 127.0.0.1 only, with a quick heartbeat: several programs of one computer (tests).
    pub fn loopback() -> Options {
        Options { bind: IpAddr::V4(Ipv4Addr::LOCALHOST), tick: Duration::from_millis(10), ..Options::default() }
    }
}

/// The program that opens a folder: the client number and the editing session of its
/// journal, the number of its last line, the program's name (`editor`).
#[derive(Clone, Copy, Debug)]
pub struct Me<'a> {
    pub client: u16,
    pub session: &'a str,
    pub seq: u64,
    pub app: &'a str,
}

/// What a program finds that opens a folder on a share.
pub enum Opened {
    /// It hosts the folder under the lease.
    Host(Box<Host>),
    /// Another program hosts it: the requests go to it over the network.
    Guest(Client),
}

/// Opens the project folder `project_dir` on a share at the time of `clock`: hosts it when no
/// program renewed its lease within the lease (taking it over from the host before), or joins
/// the program that hosts it. An error when the folder cannot be read or its host has not
/// written where it is reached yet (asked again a moment later).
pub fn open(fs: Fs, project_dir: &Path, me: &Me, options: &Options, clock: Clock, wake: Wake) -> Result<Opened, String> {
    let fail = |e: io::Error| io_error(&e);
    if !fs.stat(project_dir).map_err(fail)?.is_dir {
        return Err(fail(io::Error::new(io::ErrorKind::NotADirectory, project_dir.display().to_string())));
    }
    let listener = TcpListener::bind((options.bind, 0)).map_err(fail)?;
    let port = listener.local_addr().map_err(fail)?.port();
    let secret = wire::Secret::random();
    let before = lease::current(&*fs, project_dir).ok().flatten().and_then(|(_, file)| file);
    let folded = journal::folded_seq(&*fs, project_dir).unwrap_or(0);
    let file = SessionFile {
        computer: computer(),
        user: std::env::var("USERNAME").or_else(|_| std::env::var("USER")).unwrap_or_default(),
        client: me.client,
        session: me.session.to_string(),
        folded,
        address: format!("{}:{port}", advertised(options.bind)),
        version: env!("CARGO_PKG_VERSION").to_string(),
        key: secret.to_hex(),
        app: me.app.to_string(),
        pid: std::process::id(),
        ..Default::default()
    };
    let now = clock();
    match lease::claim(fs.clone(), project_dir, file, now, options.times).map_err(fail)? {
        Claim::Host(lease) => {
            let n = lease.file().n;
            let previous = before.filter(|b| b.n < n);
            let held = Held::with_clock(lease, move || clock());
            let hosting = Hosting::start(held, folded, previous, options.tick, Arc::clone(&wake)).map_err(fail)?;
            let key = secret.to_hex();
            Host::listening(listener, Listening::Sealed(secret), Guard::Lease(Box::new(hosting)), key, me.seq, wake, ANSWER_TIMEOUT).map(|host| Opened::Host(Box::new(host))).map_err(fail)
        }
        Claim::Held(file) => join(&file),
        // Another program took the next number first: it hosts now.
        Claim::Lost => match lease::current(&*fs, project_dir).map_err(fail)? {
            Some((_, Some(file))) => join(&file),
            _ => Err(not_announced()),
        },
    }
}

fn not_announced() -> String {
    tr("Another program hosts the project on the share but has not written yet where it is reached").to_string()
}

/// The host of the session file `file`.
fn join(file: &SessionFile) -> Result<Opened, String> {
    Client::on_share(file).map(Opened::Guest).ok_or_else(not_announced)
}

/// The address guests reach a host at that listens on `bind`: the address of the computer on
/// its network (the one its traffic leaves from), else its name.
fn advertised(bind: IpAddr) -> String {
    if !bind.is_unspecified() {
        return bind.to_string();
    }
    // Connecting a socket without a connection sends nothing; it only picks the way out.
    let ip = UdpSocket::bind((Ipv4Addr::UNSPECIFIED, 0)).and_then(|socket| socket.connect((Ipv4Addr::new(192, 0, 2, 1), 9)).and_then(|()| socket.local_addr()));
    match ip {
        Ok(at) if !at.ip().is_unspecified() && !at.ip().is_loopback() => at.ip().to_string(),
        _ => computer(),
    }
}

/// The lines of the journal the host before `host` left that the files lack, its own too
/// while its program still holds them (asleep on another computer): what a new host replays.
pub fn taken_over_lines(fs: &dyn FileSystem, project_dir: &Path, host: &Host) -> io::Result<replay::Pending> {
    replay::pending_taken_over(fs, project_dir, host.taken_over().map(|f| (f.client, f.session.as_str())))
}

/// Writes `txn` as the next line of the journal of `host` and confirms it: the lease is
/// checked before the line is written, the line is on the share before the answer, and the
/// lease is checked again then. Its number; why not, when another program took the folder
/// over (nothing written, or nothing confirmed) or the journal cannot write.
pub fn record(host: &Host, journal: &mut Journal, txn: &Txn) -> Result<u64, String> {
    host.confirm().map_err(|e| e.to_string())?;
    let seq = journal.record(txn).map_err(|e| e.message())?;
    journal.flush().map_err(|e| e.message())?;
    host.confirm().map_err(|e| e.to_string())?;
    Ok(seq)
}

/// The lease of a host on a share and its heartbeat: a thread renews the lease when it is due
/// while the host runs and notices when another program took over. Handed over when it goes,
/// unless it was lost.
pub struct Hosting {
    held: Held,
    folded: Arc<AtomicU64>,
    lost: Arc<AtomicBool>,
    stop: Option<Sender<()>>,
    beat: Option<JoinHandle<()>>,
    previous: Option<SessionFile>,
}

impl Hosting {
    /// Starts the heartbeat of `held`, looking every `tick` whether a renewal is due; `wake`
    /// is called when it finds that another program took over.
    fn start(held: Held, folded: u64, previous: Option<SessionFile>, tick: Duration, wake: Wake) -> io::Result<Hosting> {
        let folded = Arc::new(AtomicU64::new(folded));
        let lost = Arc::new(AtomicBool::new(false));
        let (stop, stopped) = mpsc::channel::<()>();
        let (beating, beat_folded, beat_lost) = (held.clone(), Arc::clone(&folded), Arc::clone(&lost));
        let beat = std::thread::Builder::new().name("share-heartbeat".into()).spawn(move || {
            while let Err(RecvTimeoutError::Timeout) = stopped.recv_timeout(tick) {
                if let Err(LeaseError::Lost { .. }) = beating.renew_if_due(beat_folded.load(Ordering::SeqCst)) {
                    beat_lost.store(true, Ordering::SeqCst);
                    wake();
                    return;
                }
            }
        })?;
        Ok(Hosting { held, folded, lost, stop: Some(stop), beat: Some(beat), previous })
    }

    pub fn held(&self) -> &Held {
        &self.held
    }

    /// The session file of the host before, when this one took over from it.
    pub fn previous(&self) -> Option<&SessionFile> {
        self.previous.as_ref()
    }

    pub fn lost(&self) -> bool {
        self.lost.load(Ordering::SeqCst)
    }

    pub fn set_folded(&self, seq: u64) {
        self.folded.store(seq, Ordering::SeqCst);
    }

    /// Whether the host may confirm a transaction now: it renews when due and holds the lease.
    pub fn confirm(&self) -> Result<(), LeaseError> {
        let checked = self.held.renew_if_due(self.folded.load(Ordering::SeqCst)).and_then(|_| self.held.may_save().map(drop));
        if let Err(LeaseError::Lost { .. }) = checked {
            self.lost.store(true, Ordering::SeqCst);
        }
        checked
    }
}

impl Drop for Hosting {
    /// Ends the heartbeat and hands the folder over, unless another program took it.
    fn drop(&mut self) {
        drop(self.stop.take());
        if let Some(beat) = self.beat.take() {
            _ = beat.join();
        }
        if !self.lost() {
            _ = self.held.release(self.folded.load(Ordering::SeqCst));
        }
    }
}

/// The name of this computer.
pub fn computer() -> String {
    std::env::var("COMPUTERNAME").or_else(|_| std::env::var("HOSTNAME")).unwrap_or_default()
}

/// Whether the folder `project_dir` lies on a network share: a path of a server (`\\server\share`,
/// also a mapped drive, which the canonical path names so), or a mount of a network file system.
/// shortcut: macOS mounts are not read (no mount table in a file); a front end can say so itself.
pub fn on_share(fs: &dyn FileSystem, project_dir: &Path) -> bool {
    let path = fs.canonicalize(project_dir).unwrap_or_else(|_| project_dir.to_path_buf());
    is_unc(&path) || fs.read(Path::new(MOUNTS)).is_ok_and(|table| remote_mount(&String::from_utf8_lossy(&table), &path))
}

/// The mount table of Linux.
const MOUNTS: &str = "/proc/self/mounts";
/// The file systems of a network.
const REMOTE: &[&str] = &["cifs", "smb3", "smbfs", "nfs", "nfs4", "afs", "9p", "ncpfs", "davfs", "fuse.sshfs", "ceph", "glusterfs"];

/// Whether `path` names a folder of a server (`\\server\share\…`, `\\?\UNC\server\share\…`).
fn is_unc(path: &Path) -> bool {
    let text = path.to_string_lossy();
    match text.strip_prefix(r"\\?\") {
        Some(rest) => rest.get(..4).is_some_and(|unc| unc.eq_ignore_ascii_case(r"UNC\")),
        None => text.starts_with(r"\\") && !text.starts_with(r"\\.\"),
    }
}

/// Whether `path` lies in a mount of a network file system of the mount table `table`
/// (device, mount point, type per line; spaces in a mount point as `\040`).
fn remote_mount(table: &str, path: &Path) -> bool {
    let unescape = |field: &str| field.replace(r"\040", " ").replace(r"\011", "\t").replace(r"\134", r"\");
    let mount = table
        .lines()
        .filter_map(|line| {
            let mut fields = line.split_whitespace();
            let (_, at, kind) = (fields.next()?, fields.next()?, fields.next()?);
            let at = PathBuf::from(unescape(at));
            path.starts_with(&at).then(|| (at.components().count(), kind.to_string()))
        })
        .max_by_key(|(depth, _)| *depth);
    mount.is_some_and(|(_, kind)| REMOTE.contains(&kind.as_str()))
}

#[cfg(test)]
mod tests;

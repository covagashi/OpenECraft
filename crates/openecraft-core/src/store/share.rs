//! A project folder on a network share (ADR 0008, `docs/architecture/collaboration.md`,
//! "Collaboration on a network share"; plan 3.26 PR 5): the program that opens it first hosts
//! it under the lease of [`super::lease`] instead of the lock of the operating system, which a
//! share is not trusted to keep, and the next ones join it over the network ([`open`]).
//!
//! The host listens on the address of its computer guests reach it at ([`reached`]) and writes
//! it, with a new key of the operating system's random numbers, into its session file
//! `.session/<n>.json`; only who can read the share reads the key. A guest connects to that
//! address and both prove that they know the key before a request passes ([`wire`]); then the
//! requests and answers of one computer ([`super::local`]) go sealed. A guest that changes the
//! project also shows that it could write to the folder ([`Admission`]): reading the key is
//! not enough (`docs/architecture/collaboration.md`, "Security of the connections"). A heartbeat renews the lease while the host runs, also when
//! nobody edits ([`Hosting`]). The host puts every transaction on the share before it
//! confirms it, and checks the lease before and after ([`confirmed`]), so that a host that woke
//! after a takeover writes and confirms nothing the new host does not replay. When the
//! heartbeat is older than the lease, the next program that opens the folder takes it over
//! with the next number ([`lease::claim`]): it moves the old host's fence aside, replays the
//! old host's journal up to its last complete line ([`taken_over_lines`]) and numbers its
//! lines after it; a host that finds a higher number rejoins as a guest ([`Host::lost`]).
//! A host that closes hands the folder over at once.

pub mod wire;

use super::lease::{self, Claim, Held, LeaseError, SessionFile, Times};
use super::local::{self, Client, Guard, Host, Join, Listening, Wake, ANSWER_TIMEOUT};
use super::journal;
use super::replay;
use crate::fsys::{FileSystem, Fs};
use openecraft_i18n::{io_error, tr};
use std::io;
use std::net::{IpAddr, Ipv4Addr, TcpListener, UdpSocket};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::mpsc::{self, RecvTimeoutError, Sender};
use std::collections::BTreeMap;
use std::sync::{Arc, Mutex};
use std::thread::JoinHandle;
use std::time::{Duration, Instant};

/// The clock of a program in milliseconds since 1970 (`uuid::now_ms`; tests give their own).
pub type Clock = Arc<dyn Fn() -> u64 + Send + Sync>;

/// How a program hosts a folder on a share.
#[derive(Clone, Debug)]
pub struct Options {
    /// The lease and the heartbeat (project settings).
    pub times: Times,
    /// Where the host listens: unspecified for the one address guests reach it at ([`reached`];
    /// 127.0.0.1 in tests).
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

/// Why a program could not open a folder on a share ([`open`]).
#[derive(Clone, Debug, PartialEq)]
pub enum Unopened {
    /// Another program hosts it but has not written yet where it is reached (or has just
    /// handed it over): asked again a moment later.
    NotAnnounced(String),
    /// The folder or its sessions cannot be read, or the program cannot listen: asking again
    /// at once would only wait for the share again.
    Failed(String),
}

impl std::fmt::Display for Unopened {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Unopened::NotAnnounced(why) | Unopened::Failed(why) => f.write_str(why),
        }
    }
}

/// Opens the project folder `project_dir` on a share at the time of `clock`: hosts it when no
/// program renewed its lease within the lease (taking it over from the host before), or joins
/// the program that hosts it, also one of this computer that holds the lock of the operating
/// system on it ([`super::local`]). An error when the folder cannot be read ([`Unopened::Failed`])
/// or its host has not written where it is reached yet ([`Unopened::NotAnnounced`]).
pub fn open(fs: Fs, project_dir: &Path, me: &Me, options: &Options, clock: Clock, wake: Wake) -> Result<Opened, Unopened> {
    let fail = |e: io::Error| Unopened::Failed(io_error(&e));
    if !fs.stat(project_dir).map_err(fail)?.is_dir {
        return Err(fail(io::Error::new(io::ErrorKind::NotADirectory, project_dir.display().to_string())));
    }
    // A program that took the folder under the lock (it did not tell it lies on a share) hosts it.
    if local::is_hosted(&*fs, project_dir) {
        return join_locked(&*fs, project_dir);
    }
    let (bind, address) = reached(options.bind);
    let listener = TcpListener::bind((bind, 0)).map_err(fail)?;
    let port = listener.local_addr().map_err(fail)?.port();
    let secret = wire::Secret::random().map_err(fail)?;
    let folded = journal::folded_seq(&*fs, project_dir).unwrap_or(0);
    let file = SessionFile {
        computer: computer(),
        user: std::env::var("USERNAME").or_else(|_| std::env::var("USER")).unwrap_or_default(),
        client: me.client,
        session: me.session.to_string(),
        folded,
        address: format!("{address}:{port}"),
        version: env!("CARGO_PKG_VERSION").to_string(),
        key: secret.to_hex(),
        app: me.app.to_string(),
        pid: std::process::id(),
        ..Default::default()
    };
    let now = clock();
    match lease::claim(fs.clone(), project_dir, file, now, options.times).map_err(fail)? {
        // A program that took the lock meanwhile looks for the lease after it, as this one for
        // the lock: of two that start at once, one sees the other.
        Claim::Host(lease) if local::is_hosted(&*fs, project_dir) => {
            _ = lease.release(folded);
            join_locked(&*fs, project_dir)
        }
        Claim::Host(lease) => {
            let admit = Admit::new(fs.clone(), project_dir, lease.file().n);
            let previous = lease.previous().cloned();
            let held = Held::with_clock(lease, move || clock());
            let hosting = Hosting::start(held, folded, previous, options.tick, Arc::clone(&wake)).map_err(fail)?;
            Host::listening(listener, Listening { secret, admit, network: true }, Guard::Lease(Box::new(hosting)), me.seq, wake, ANSWER_TIMEOUT).map(|host| Opened::Host(Box::new(host))).map_err(fail)
        }
        Claim::Held(file) => join(&*fs, project_dir, &file),
        // Another program took the next number first: it hosts now.
        Claim::Lost => match lease::current(&*fs, project_dir).map_err(fail)? {
            Some((_, Some(file))) => join(&*fs, project_dir, &file),
            _ => Err(not_announced()),
        },
    }
}

fn not_announced() -> Unopened {
    Unopened::NotAnnounced(tr("Another program hosts the project on the share but has not written yet where it is reached").to_string())
}

/// The host of the session file `file` of `project_dir`.
fn join(fs: &dyn FileSystem, project_dir: &Path, file: &SessionFile) -> Result<Opened, Unopened> {
    Client::on_share(fs, project_dir, file).map(Opened::Guest).ok_or_else(not_announced)
}

/// The program of this computer that holds the lock of the operating system on `project_dir`.
fn join_locked(fs: &dyn FileSystem, project_dir: &Path) -> Result<Opened, Unopened> {
    match Client::join(fs, project_dir) {
        Ok(Join::Joined(client)) => Ok(Opened::Guest(client)),
        // It closed meanwhile, or has not written its session file yet.
        Ok(Join::Alone) => Err(not_announced()),
        Err(why) => Err(Unopened::NotAnnounced(why)),
    }
}

/// The folder of the admissions of the guests of session `n` ([`Admission`]).
pub(crate) fn guests_dir(project_dir: &Path, n: u64) -> PathBuf {
    project_dir.join(local::SESSION_DIR).join(format!("{GUESTS}{n}"))
}

/// The start of the name of a folder of admissions ([`guests_dir`]).
pub(crate) const GUESTS: &str = "guests-";
const ADMISSION: &str = "OpenECraft share 2026-12-13 admission";
/// How long a host believes an admission it read before it reads its file again: one removed
/// from the folder admits nothing more after that, not only from the next host on.
const ADMIT_CACHE: Duration = Duration::from_secs(5);
/// How often a program tries to write its admission (a share that fails for a moment).
const ADMISSION_TRIES: usize = 3;

/// The admissions this program wrote, by their folder: a program that joins the hosts of one
/// session again (after a host that did not answer, in a second window) shows the same one
/// instead of leaving a new file each time.
static WRITTEN: Mutex<BTreeMap<PathBuf, Admission>> = Mutex::new(BTreeMap::new());

/// What a guest of a share shows that it may change the project: who reads the share reads
/// the key of the session file, also who may only read the folder. So a guest writes a file
/// into the folder of the session's admissions ([`guests_dir`]), named by a random id and
/// holding the hash of a secret of its own, and sends the id and the secret with each request
/// that changes the project; the host checks them against the file ([`Admit`]). Who cannot
/// write to the folder writes no admission: it follows the host but changes nothing. A fold
/// needs none: it writes only what the host journaled. A program on the same computer as the
/// host does the same in the folder of that host ([`local::LOCAL_GUESTS`]).
#[derive(Clone)]
pub struct Admission {
    id: String,
    secret: wire::Secret,
}

impl std::fmt::Debug for Admission {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Admission").field("id", &self.id).finish_non_exhaustive()
    }
}

impl Admission {
    /// Writes the admission of a new guest into the folder of admissions `dir`; none when this
    /// program cannot write there (or the operating system gives no random numbers).
    fn write_in(fs: &dyn FileSystem, dir: &Path) -> Option<Admission> {
        let id = wire::Secret::random().ok()?.name();
        let secret = wire::Secret::random().ok()?;
        fs.create_dir_all(dir).ok()?;
        fs.create_new(&dir.join(&id), commitment(&secret).as_bytes()).ok()?;
        Some(Admission { id, secret })
    }

    /// The admission of this program in the folder of admissions `dir`: the one it wrote there
    /// before while its file is still there, else a new one, tried a few times; none when the
    /// program cannot write there.
    pub(crate) fn of(fs: &dyn FileSystem, dir: &Path) -> Option<Admission> {
        let kept = WRITTEN.lock().ok().and_then(|written| written.get(dir).cloned());
        if let Some(kept) = kept.filter(|kept| fs.read(&dir.join(&kept.id)).is_ok_and(|held| String::from_utf8_lossy(&held).trim() == commitment(&kept.secret))) {
            return Some(kept);
        }
        let written = (0..ADMISSION_TRIES).find_map(|_| Admission::write_in(fs, dir))?;
        if let Ok(mut all) = WRITTEN.lock() {
            all.insert(dir.to_path_buf(), written.clone());
        }
        Some(written)
    }

    /// What a request carries: the id and the secret.
    pub(crate) fn token(&self) -> String {
        format!("{}:{}", self.id, self.secret.to_hex())
    }
}

/// The hash of the secret of an admission that its file holds (hexadecimal).
fn commitment(secret: &wire::Secret) -> String {
    blake3::derive_key(ADMISSION, secret.to_hex().as_bytes()).iter().map(|b| format!("{b:02x}")).collect()
}

/// The host's check of the admissions of its guests ([`Admission`]): the files of the folder
/// of its session, each read again after [`ADMIT_CACHE`].
#[derive(Clone)]
pub struct Admit {
    fs: Fs,
    dir: PathBuf,
    known: Arc<Mutex<BTreeMap<String, (String, Instant)>>>,
    ttl: Duration,
}

impl Admit {
    /// The admissions of session `n` of `project_dir`.
    pub(crate) fn new(fs: Fs, project_dir: &Path, n: u64) -> Admit {
        Admit::at(fs, guests_dir(project_dir, n))
    }

    /// The admissions of the folder `dir`.
    pub(crate) fn at(fs: Fs, dir: PathBuf) -> Admit {
        Admit { fs, dir, known: Arc::default(), ttl: ADMIT_CACHE }
    }

    /// Whether `token` ([`Admission::token`]) is the admission of a guest of the session; none
    /// when its file cannot be read now other than because it is not there (the share fails for
    /// a moment) and was not read before: neither, the host answers nothing and the guest asks
    /// again. One read before holds while its file cannot be read: only one that is gone, or
    /// holds another hash, admits no more.
    pub(crate) fn admits(&self, token: &str) -> Option<bool> {
        let Some((id, secret)) = token.split_once(':') else { return Some(false) };
        // The id names a file: 16 hexadecimal digits, nothing else.
        if id.len() != 16 || !id.bytes().all(|b| b.is_ascii_hexdigit()) {
            return Some(false);
        }
        let Some(secret) = wire::Secret::from_hex(secret) else { return Some(false) };
        let shown = commitment(&secret);
        let mut known = self.known.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
        if let Some((held, _)) = known.get(id).filter(|(_, read)| read.elapsed() < self.ttl) {
            return Some(*held == shown);
        }
        let held = match self.fs.read(&self.dir.join(id)) {
            Ok(bytes) => String::from_utf8_lossy(&bytes).trim().to_string(),
            Err(e) if e.kind() == io::ErrorKind::NotFound => {
                known.remove(id);
                return Some(false);
            }
            Err(_) => return known.get(id).map(|(held, _)| *held == shown),
        };
        let admitted = held == shown;
        if admitted {
            known.insert(id.to_string(), (held, Instant::now()));
        } else {
            known.remove(id);
        }
        Some(admitted)
    }
}

/// Where a host of the option `bind` listens, and the address guests reach it at: `bind` when
/// it names one; else the address of the computer on its network (the one its traffic leaves
/// from), and the host listens on it alone, not on every network of the computer (a VPN, a
/// virtual switch, the Wi-Fi of a hotel). Without one it listens on every address and is
/// reached by its name.
fn reached(bind: IpAddr) -> (IpAddr, String) {
    if !bind.is_unspecified() {
        return (bind, bind.to_string());
    }
    // Connecting a socket without a connection sends nothing; it only picks the way out.
    let ip = UdpSocket::bind((Ipv4Addr::UNSPECIFIED, 0)).and_then(|socket| socket.connect((Ipv4Addr::new(192, 0, 2, 1), 9)).and_then(|()| socket.local_addr()));
    match ip {
        Ok(at) if !at.ip().is_unspecified() && !at.ip().is_loopback() => (at.ip(), at.ip().to_string()),
        _ => (bind, computer()),
    }
}

/// The lines of the journal the host before `host` left that the files lack, its own too
/// while its program still holds them (asleep on another computer): what a new host replays.
/// How far it read that host's lines is recorded ([`journal::write_cut`]): what that host
/// writes later, before it notices that it lost the folder, is never read; it sends that to
/// the new host instead; a host that handed the folder over writes nothing more and gets none.
/// An error when the journal cannot be read or the cut cannot be written: a new host must not
/// host then (`Session::host_or_follow_after`): without the cut the old host sends all its lines not folded.
pub fn taken_over_lines(fs: &dyn FileSystem, project_dir: &Path, host: &Host) -> io::Result<replay::Pending> {
    let before = host.taken_over();
    let pending = replay::pending_taken_over(fs, project_dir, before.map(|f| (f.client, f.session.as_str())))?;
    if let Some(before) = before.filter(|f| !f.released) {
        journal::write_cut(fs, project_dir, before.client, &before.session, pending.taken_over_seq())?;
    }
    Ok(pending)
}

/// What a host answers the transaction of a guest ([`confirmed`]).
#[derive(Clone, Debug, PartialEq)]
pub enum Confirmed {
    /// Applied and on the share under this number, the lease held before and after.
    Applied(u64),
    /// Not applied (a value the host changed meanwhile), and why: the guest takes its step back.
    Refused(String),
    /// No answer ([`local::Failed::Unanswered`]): the lease was lost, or could not be checked
    /// (the share), before the line was written or after it (whether a new host read the line
    /// is not known then). The guest sends the transaction again, to this host or the next; one
    /// that is in the project already is refused as stale, after which the guest reads the files.
    Unanswered,
}

/// Applies the transaction of a guest with `apply` (the step and the line of the journal on
/// the share; its number, or why it is refused) between two checks of the lease of the host
/// (`lease` on `state`): what the guest is answered. A check that fails, also for a moment, is
/// no refusal: a refused step is gone for the guest, while the share may come back with the
/// lease still held.
pub fn confirmed<S>(state: &mut S, lease: impl Fn(&S) -> Result<(), LeaseError>, apply: impl FnOnce(&mut S) -> Result<u64, String>) -> Confirmed {
    if lease(state).is_err() {
        return Confirmed::Unanswered;
    }
    let seq = match apply(state) {
        Ok(seq) => seq,
        Err(why) => return Confirmed::Refused(why),
    };
    match lease(state) {
        Ok(()) => Confirmed::Applied(seq),
        Err(_) => Confirmed::Unanswered,
    }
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
    computer_of(|name| std::env::var(name).ok(), &crate::fsys::Native)
}

/// The name of the computer: from the environment `env` (Windows; a shell), else from the
/// files of Linux (`HOSTNAME` is seldom handed to a program started from the desktop).
/// shortcut: macOS names none of them for a program of the desktop (empty: no guest takes it for its own computer)
fn computer_of(env: impl Fn(&str) -> Option<String>, fs: &dyn FileSystem) -> String {
    let named = ["COMPUTERNAME", "HOSTNAME"].into_iter().filter_map(env).map(|name| name.trim().to_string()).find(|name| !name.is_empty());
    let file = || HOSTNAME_FILES.iter().filter_map(|path| fs.read(Path::new(path)).ok()).map(|bytes| String::from_utf8_lossy(&bytes).trim().to_string()).find(|name| !name.is_empty());
    named.or_else(file).unwrap_or_default()
}

/// Where Linux names the computer.
const HOSTNAME_FILES: &[&str] = &["/proc/sys/kernel/hostname", "/etc/hostname"];

/// Whether the session file of a host that names the computer `theirs` was written on this
/// computer, named `ours`: never when either name is unknown.
pub(crate) fn same_computer(theirs: &str, ours: &str) -> bool {
    !theirs.is_empty() && theirs.eq_ignore_ascii_case(ours)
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

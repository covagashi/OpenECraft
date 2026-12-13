//! Programs on one computer that open the same project folder (plan 3.26 PR 5,
//! `docs/architecture/collaboration.md`, "Several programs on one computer"): the first
//! holds [`LOCK_FILE`] with the lock of the operating system and is the host ([`Host`]): it
//! listens on 127.0.0.1 and names its port and a key in [`SESSION_DIR`]`/`[`LOCAL_FILE`].
//! A program that opens the folder next joins it as a client ([`Client::join`]): it asks
//! the host to fold its journal before it reads the files ([`Request::Fold`]), and sends
//! its transactions to the host ([`Request::Apply`]), which puts them in order, applies
//! them to its project and writes them to its journal: one journal per folder. The
//! pre-commit hook of git asks the same fold ([`fold_before_commit`]).
//!
//! A request is one message of JSON, its answer one message back, both sealed on a connection
//! on which client and host proved the key of the session file to each other ([`wire`]): the
//! key never crosses the connection, and a program that listens at the port without it gets
//! nothing (another user of the computer, a host of another computer whose lock a share shows).
//! A transaction also carries the admission the client wrote into the folder ([`LOCAL_GUESTS`],
//! [`share::Admission`]): who may only read the folder reads the key too, and only follows.
//! The listener only passes the requests on ([`Host::poll`]): the program that owns the
//! project answers them on its own thread, so a request waits while the program is busy; one
//! the program does not take in time ([`Reply::take`]) is withdrawn and never done.
//! Not in the browser: it has no sockets (its tabs meet through a channel of the browser).
//!
//! A program that stays (a second editor) follows the host ([`guest::Guest`]): the host
//! publishes every transaction it journaled ([`Host::publish`]), on the disk before a guest
//! sees it, and the listener answers [`Request::Since`] itself, waiting a moment for the
//! next one. When the host goes, a guest takes over: it hosts the folder, replays what the
//! old host's journal holds and journals the transactions the old host never confirmed.
//!
//! A folder on a network share is hosted the same way under the lease of [`super::share`]
//! instead of the lock: the host listens on the network, and the requests and answers go
//! sealed with the key of its session file ([`super::share::wire`]).

use super::lease::{self, Held, LeaseError, SessionFile, Times};
use super::share::{self, wire};
use super::{journal, replay};
use crate::engine::{Op, Txn};
use crate::fsys::{FileSystem, Fs};
use crate::uuid;
use share::Admit;
use openecraft_i18n::{io_error, tr, tr_fmt};
use serde::{Deserialize, Serialize};
use std::io;
use std::net::{IpAddr, Ipv4Addr, Ipv6Addr, Shutdown, SocketAddr, TcpListener, TcpStream, ToSocketAddrs};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicU8, AtomicUsize, Ordering};
use std::sync::mpsc::{self, Receiver, RecvTimeoutError, Sender};
use std::collections::{BTreeMap, VecDeque};
use std::sync::{Arc, Condvar, Mutex};
use std::thread::JoinHandle;
use std::time::{Duration, Instant};

pub mod guest;

/// The file the host holds locked, in the project folder.
pub const LOCK_FILE: &str = ".lock";
/// The folder of the session files in the project folder.
pub const SESSION_DIR: &str = ".session";
/// The session file of a host on this computer, in [`SESSION_DIR`].
pub const LOCAL_FILE: &str = "local.json";
/// The version of the requests and answers.
pub const VERSION: u32 = 1;

/// How long a client waits for the host to connect.
const CONNECT_TIMEOUT: Duration = Duration::from_secs(2);
/// How long a request waits for the host to take it ([`Reply::take`]): the host answers on
/// its own thread and may be busy. Not taken by then, it is withdrawn and never done.
pub(crate) const ANSWER_TIMEOUT: Duration = Duration::from_secs(60);
/// How long a client waits for an answer: a request the host took is answered after its
/// work (a fold of its journal), however long the wait for it was.
const CLIENT_TIMEOUT: Duration = Duration::from_secs(600);
/// How long the listener waits for a transaction to publish before it answers [`Request::Since`] with none.
const SINCE_WAIT: Duration = Duration::from_secs(1);
/// How long after its last [`Request::Since`] a guest counts as following ([`Host::has_guests`]).
const GUEST_SEEN: Duration = Duration::from_secs(5);
/// The transactions the host keeps for its guests; a guest further behind reads the files again.
const KEPT: usize = 4096;
/// The connections the listener serves at once (two per guest: its sends and its follower);
/// one more is closed at once, before its handshake, so that a flood of them on the network
/// does not start a thread each.
pub(crate) const MAX_CONNECTIONS: usize = 64;
/// The connections of one address of the network (an IPv6 network of 64 bits counts as one)
/// that have not proved the key of a share yet ([`Listening::network`]): a new one of an
/// address that has as many cuts off its oldest past [`HANDSHAKE_GRACE`], else it is closed at
/// once. With those cut off whose thread has not ended yet, an address holds at most twice as
/// many places of [`MAX_CONNECTIONS`], however fast it reconnects.
pub(crate) const HANDSHAKES_PER_ADDRESS: usize = 2;
/// The connections of all addresses that have not proved the key of a share yet: well below
/// [`MAX_CONNECTIONS`], so that the guests that proved it always find room (twice as many with
/// those cut off whose thread has not ended yet). A new one when there are as many cuts off the
/// oldest past [`HANDSHAKE_GRACE`] instead of being refused: slow handshakes of machines without
/// the key ([`wire::HANDSHAKE`]) do not keep a guest out, whose handshake takes a moment.
pub(crate) const MAX_HANDSHAKES: usize = 16;
/// How long a handshake of a share is never cut off for a newer one: far longer than the two
/// round trips of a guest on a network, so that peers that reconnect fast cut no guest off once
/// its handshake began. A new one when all are younger is closed at once.
pub(crate) const HANDSHAKE_GRACE: Duration = Duration::from_millis(500);
/// How often a client tries a connection again that the host cut off in the handshake (it made
/// room for other handshakes), and how long it waits before the first new try (doubled each).
const HANDSHAKE_TRIES: u32 = 5;
const HANDSHAKE_BACKOFF: Duration = Duration::from_millis(50);
/// The folder of the admissions of the programs that join a host of this computer
/// ([`share::Admission`]), in [`SESSION_DIR`]; emptied by every host that starts.
pub const LOCAL_GUESTS: &str = "guests-local";

/// Called by the listener for every request: the owner of the host answers it on its thread (a repaint).
pub type Wake = Arc<dyn Fn() + Send + Sync>;

/// The content of the session file of a host ([`LOCAL_FILE`]).
#[derive(Clone, PartialEq, Serialize, Deserialize)]
pub struct Announcement {
    pub v: u32,
    pub port: u16,
    /// The key client and host prove to each other ([`wire`]): only who can read the folder joins.
    pub key: String,
    /// The client number and the editing session of the host's journal.
    pub client: u16,
    pub session: String,
    /// The program (`editor`).
    pub app: String,
    pub pid: u32,
    /// The computer of the host ([`share::computer`]): its port is on that computer only. A
    /// share shows the lock of a program of another computer too.
    #[serde(default)]
    pub computer: String,
}

impl std::fmt::Debug for Announcement {
    /// Without the key: it lets whoever reads it into the host, and a log is read by more than the folder.
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let key = if self.key.is_empty() { "" } else { "<hidden>" };
        f.debug_struct("Announcement")
            .field("v", &self.v)
            .field("port", &self.port)
            .field("key", &key)
            .field("client", &self.client)
            .field("session", &self.session)
            .field("app", &self.app)
            .field("pid", &self.pid)
            .field("computer", &self.computer)
            .finish()
    }
}

/// What a client asks the host.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Request {
    /// Fold the journal into the files now (before a client reads them, before a commit of git).
    Fold,
    /// Apply this transaction of the client as the next one of the project and journal it.
    Apply(Txn),
    /// The transactions the host journaled after the number `after` in its `epoch`
    /// ([`Host::publish`]); answered by the listener, which waits a moment for one.
    Since { after: u64, epoch: u64 },
}

/// The host's answer.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Answer {
    /// The files hold every transaction up to this number.
    Folded { seq: u64 },
    /// The transaction is applied and in the journal (on the disk) under this number.
    Applied { seq: u64 },
    /// Not done, and why (a value changed by the host meanwhile, a fold that failed), in the host's language.
    Refused(String),
    /// The transactions after the number asked, in order, each on the disk already.
    Since { epoch: u64, txns: Vec<(u64, Txn)> },
    /// The host cannot give the transactions asked (another epoch, kept no longer, a change of
    /// whole fields): the guest reads the files after a fold, and goes on after `floor` in `epoch`.
    Gap { epoch: u64, floor: u64 },
    /// Not done: the request changes the project and does not carry the admission of a program
    /// that could write to the folder ([`share::Admission`]); the program may follow the host.
    NotAdmitted,
}

/// The transactions a host published for its guests ([`Host::publish`]).
struct Published {
    /// Raised when the host cannot give a transaction as ops: guests of an older epoch read the files again.
    epoch: u64,
    /// The guests read the files for the transactions up to this number.
    floor: u64,
    txns: VecDeque<(u64, Txn)>,
    /// The last [`Request::Since`] of a guest.
    seen: Option<Instant>,
}

type Shared = Arc<(Mutex<Published>, Condvar)>;

/// Answers [`Request::Since`] from what the host published, waiting up to `wait` for a transaction after `after`.
fn since(shared: &Shared, after: u64, epoch: u64, wait: Duration) -> Answer {
    let (lock, published) = &**shared;
    let Ok(mut p) = lock.lock() else { return Answer::Refused(String::new()) };
    p.seen = Some(Instant::now());
    let deadline = Instant::now() + wait;
    loop {
        if p.epoch != epoch || after < p.floor {
            return Answer::Gap { epoch: p.epoch, floor: p.floor };
        }
        let txns: Vec<(u64, Txn)> = p.txns.iter().filter(|(seq, _)| *seq > after).cloned().collect();
        let left = deadline.saturating_duration_since(Instant::now());
        if !txns.is_empty() || left.is_zero() {
            return Answer::Since { epoch, txns };
        }
        p = match published.wait_timeout(p, left) {
            Ok((p, _)) => p,
            Err(_) => return Answer::Refused(String::new()),
        };
    }
}

#[derive(Serialize, Deserialize)]
struct Envelope {
    v: u32,
    key: String,
    request: Request,
}

/// A request of a client, waiting for its answer.
pub struct Incoming {
    pub request: Request,
    pub reply: Reply,
}

impl Incoming {
    pub fn answer(self, answer: Answer) {
        self.reply.answer(answer);
    }
}

/// Where the answer to a request goes; dropped without one, the client hears that the host does not answer.
pub struct Reply {
    tx: Sender<Answer>,
    state: Arc<AtomicU8>,
}

/// The states of a request: waiting for the host, taken by it, withdrawn by the listener.
const WAITING: u8 = 0;
const TAKEN: u8 = 1;
const WITHDRAWN: u8 = 2;

impl Reply {
    /// Takes the request before it is done; false when it waited too long and was withdrawn
    /// (the client heard that the host does not answer): it must not be done then.
    pub fn take(&self) -> bool {
        match self.state.compare_exchange(WAITING, TAKEN, Ordering::SeqCst, Ordering::SeqCst) {
            Ok(_) => true,
            Err(state) => state == TAKEN,
        }
    }

    /// Whether the request was withdrawn ([`Reply::take`]).
    pub fn withdrawn(&self) -> bool {
        self.state.load(Ordering::SeqCst) == WITHDRAWN
    }

    pub fn answer(self, answer: Answer) {
        _ = self.tx.send(answer);
    }
}

/// The requests guests of this program sent to a host of this program that it has not
/// answered yet, by the name of the key of the host ([`wire::Secret::name`]; [`Awaited`]).
static AWAITED: Mutex<BTreeMap<String, usize>> = Mutex::new(BTreeMap::new());

/// A request of a guest to a host of the same program (a folder open in two of its
/// windows), from when it is sent until it is answered or dropped: the guest no longer
/// waits for it when it closes, so the host answers it before it closes ([`Host::awaited`]).
pub struct Awaited {
    key: String,
}

impl Awaited {
    pub fn new(key: &str) -> Awaited {
        if let Ok(mut awaited) = AWAITED.lock() {
            *awaited.entry(key.to_string()).or_default() += 1;
        }
        Awaited { key: key.to_string() }
    }
}

impl Drop for Awaited {
    fn drop(&mut self) {
        let Ok(mut awaited) = AWAITED.lock() else { return };
        if let Some(n) = awaited.get_mut(&self.key) {
            *n = n.saturating_sub(1);
            if *n == 0 {
                awaited.remove(&self.key);
            }
        }
    }
}

/// The host of a project folder on this computer: holds [`LOCK_FILE`], listens on
/// 127.0.0.1 and has its session file; all go with it. On a share it holds the lease instead
/// ([`share::open`]).
pub struct Host {
    incoming: Receiver<Incoming>,
    port: u16,
    /// Where the listener is woken when the host goes: its address, 127.0.0.1 for every address.
    wake_at: SocketAddr,
    stop: Arc<AtomicBool>,
    thread: Option<JoinHandle<()>>,
    guard: Guard,
    published: Shared,
    key: String,
    /// The connections the listener serves now ([`MAX_CONNECTIONS`]).
    connections: Arc<AtomicUsize>,
}

/// What makes a program the host of its folder.
pub(crate) enum Guard {
    /// The lock of the operating system on [`LOCK_FILE`], the session file of this computer and
    /// the folder of the admissions of its guests ([`LOCAL_GUESTS`]).
    Lock { fs: Fs, file: PathBuf, guests: PathBuf, lock: Option<Box<dyn Send>> },
    /// The lease of a share and its heartbeat.
    Lease(Box<share::Hosting>),
}

/// How the listener takes a connection: sealed after the handshake of `secret`, the key of the
/// session file ([`wire`]).
#[derive(Clone)]
pub(crate) struct Listening {
    pub secret: wire::Secret,
    /// Where the guests that may change the project wrote their admission ([`Admit`]): on this
    /// computer too, where a user who may only read the folder reads the key as well.
    pub admit: Admit,
    /// On the network (a share): the listener counts the connections of each address that have
    /// not proved the key ([`HANDSHAKES_PER_ADDRESS`], [`MAX_HANDSHAKES`]).
    pub network: bool,
}

impl Host {
    /// Hosts the project folder `project_dir` for the journal of `client` and `session`,
    /// whose last line has the number `seq`; none when another program hosts it (holds
    /// [`LOCK_FILE`]). `wake` is called for every request but [`Request::Since`].
    pub fn start(fs: Fs, project_dir: &Path, client: u16, session: &str, seq: u64, app: &str, wake: Wake) -> io::Result<Option<Host>> {
        Host::start_waiting(fs, project_dir, client, session, seq, app, wake, ANSWER_TIMEOUT)
    }

    /// [`Host::start`] where a request not taken within `wait` is withdrawn.
    #[allow(clippy::too_many_arguments)]
    fn start_waiting(fs: Fs, project_dir: &Path, client: u16, session: &str, seq: u64, app: &str, wake: Wake, wait: Duration) -> io::Result<Option<Host>> {
        if !fs.stat(project_dir)?.is_dir {
            return Err(io::Error::new(io::ErrorKind::NotADirectory, project_dir.display().to_string()));
        }
        // A program that hosts the folder under the lease of a share hosts it for this one too
        // ([`Client::join`]); it looks for the lock after it took the lease, as this one for
        // the lease after it took the lock: of two that start at once, one sees the other.
        if leased(&*fs, project_dir) {
            return Ok(None);
        }
        let Some(lock) = fs.try_hold(&project_dir.join(LOCK_FILE))? else { return Ok(None) };
        if leased(&*fs, project_dir) {
            return Ok(None);
        }
        let listener = TcpListener::bind((Ipv4Addr::LOCALHOST, 0))?;
        let port = listener.local_addr()?.port();
        let secret = wire::Secret::random()?;
        let announced = Announcement { v: VERSION, port, key: secret.to_hex(), client, session: session.to_string(), app: app.to_string(), pid: std::process::id(), computer: share::computer() };
        let dir = project_dir.join(SESSION_DIR);
        fs.create_dir_all(&dir)?;
        // The admissions of the guests of a host before are not this one's.
        let guests = dir.join(LOCAL_GUESTS);
        lease::remove_tree(&*fs, &guests);
        let file = dir.join(LOCAL_FILE);
        fs.write_atomic(&file, &serde_json::to_vec_pretty(&announced).map_err(io::Error::other)?)?;
        let admit = Admit::at(fs.clone(), guests.clone());
        let guard = Guard::Lock { fs, file, guests, lock: Some(lock) };
        Host::listening(listener, Listening { secret, admit, network: false }, guard, seq, wake, wait).map(Some)
    }

    /// The host that answers the connections of `listener` taken as `mode`, made the host by
    /// `guard`; the name of its key names it for the guests of this program ([`Awaited`]).
    pub(crate) fn listening(listener: TcpListener, mode: Listening, guard: Guard, seq: u64, wake: Wake, wait: Duration) -> io::Result<Host> {
        let key = mode.secret.name();
        let mut wake_at = listener.local_addr()?;
        if wake_at.ip().is_unspecified() {
            wake_at.set_ip(Ipv4Addr::LOCALHOST.into());
        }
        let port = wake_at.port();
        let (tx, incoming) = mpsc::channel();
        let stop = Arc::new(AtomicBool::new(false));
        let stopped = Arc::clone(&stop);
        let published: Shared = Arc::new((Mutex::new(Published { epoch: 1, floor: seq, txns: VecDeque::new(), seen: None }), Condvar::new()));
        let shared = Arc::clone(&published);
        let connections = Arc::new(AtomicUsize::new(0));
        let serving = Arc::clone(&connections);
        let thread = std::thread::Builder::new().name("local-host".into()).spawn(move || listen(&listener, &mode, &tx, &wake, &stopped, &shared, wait, &serving))?;
        Ok(Host { incoming, port, wake_at, stop, thread: Some(thread), guard, published, key, connections })
    }

    /// The connections the listener serves now (at most [`MAX_CONNECTIONS`]).
    pub fn connections(&self) -> usize {
        self.connections.load(Ordering::SeqCst)
    }

    /// The requests that arrived, oldest first.
    pub fn poll(&self) -> Vec<Incoming> {
        self.incoming.try_iter().collect()
    }

    /// Gives the guests the transaction `txn` the journal holds under `seq`, on the disk
    /// already. One that sets whole fields, whose values the journal does not hold, makes
    /// them read the files again ([`Host::reset`]).
    pub fn publish(&self, seq: u64, txn: &Txn) {
        if txn.ops.iter().any(|op| !matches!(op, Op::Typed(t) if !t.is_whole_objects())) {
            return self.reset(seq);
        }
        self.change(|p| {
            p.txns.push_back((seq, txn.clone()));
            while p.txns.len() > KEPT {
                if let Some((dropped, _)) = p.txns.pop_front() {
                    p.floor = dropped;
                }
            }
        });
    }

    /// The guests read the files again for what the host has up to `seq` (a change the
    /// journal holds no values of, a line it could not take, a replay).
    pub fn reset(&self, seq: u64) {
        self.change(|p| {
            p.epoch += 1;
            p.floor = seq;
            p.txns.clear();
        });
    }

    fn change(&self, f: impl FnOnce(&mut Published)) {
        let (lock, published) = &*self.published;
        if let Ok(mut p) = lock.lock() {
            f(&mut p);
        }
        published.notify_all();
    }

    /// Whether a guest follows the host now: its transactions then reach the disk before it
    /// publishes them, since the guests act on them.
    pub fn has_guests(&self) -> bool {
        self.published.0.lock().is_ok_and(|p| p.seen.is_some_and(|at| at.elapsed() < GUEST_SEEN))
    }

    pub fn port(&self) -> u16 {
        self.port
    }

    /// The requests guests of this program sent that the host has not answered yet ([`Awaited`]).
    pub fn awaited(&self) -> usize {
        AWAITED.lock().map_or(0, |awaited| awaited.get(&self.key).copied().unwrap_or(0))
    }

    /// Whether the host holds a folder on a share under its lease ([`share::open`]): it
    /// checks it before it confirms or publishes a transaction ([`Host::confirm`]).
    pub fn on_share(&self) -> bool {
        matches!(self.guard, Guard::Lease(_))
    }

    /// The lease of a host on a share, shared with the saves of its folder.
    pub fn lease(&self) -> Option<&Held> {
        match &self.guard {
            Guard::Lease(hosting) => Some(hosting.held()),
            Guard::Lock { .. } => None,
        }
    }

    /// The session file of the host this one took over from, when it took over ([`share::open`]).
    pub fn taken_over(&self) -> Option<&SessionFile> {
        match &self.guard {
            Guard::Lease(hosting) => hosting.previous(),
            Guard::Lock { .. } => None,
        }
    }

    /// Whether the host may confirm a transaction now, on the disk already: always on this
    /// computer; on a share while it holds the lease ([`share::Hosting::confirm`]), so that a
    /// host that woke after a takeover confirms nothing the new host does not replay.
    pub fn confirm(&self) -> Result<(), LeaseError> {
        match &self.guard {
            Guard::Lease(hosting) => hosting.confirm(),
            Guard::Lock { .. } => Ok(()),
        }
    }

    /// Whether another program took over the folder of this host on a share: it writes and
    /// confirms nothing more and rejoins as a guest.
    pub fn lost(&self) -> bool {
        match &self.guard {
            Guard::Lease(hosting) => hosting.lost(),
            Guard::Lock { .. } => false,
        }
    }

    /// The number of the last transaction the files hold, for the heartbeat of a share.
    pub fn set_folded(&self, seq: u64) {
        if let Guard::Lease(hosting) = &self.guard {
            hosting.set_folded(seq);
        }
    }
}

impl Drop for Host {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::SeqCst);
        // Wakes the listener from its wait for a connection.
        _ = TcpStream::connect_timeout(&self.wake_at, CONNECT_TIMEOUT);
        if let Some(thread) = self.thread.take() {
            _ = thread.join();
        }
        // The lease of a share is handed over when the guard goes, after the listener.
        if let Guard::Lock { fs, file, guests, lock } = &mut self.guard {
            _ = fs.remove_file(&*file);
            lease::remove_tree(&**fs, guests);
            drop(lock.take());
        }
    }
}

/// The listener: one thread per connection, each passing its requests on, at most
/// [`MAX_CONNECTIONS`] at once (`serving` counts them), of which on a share at most
/// [`MAX_HANDSHAKES`] in all and [`HANDSHAKES_PER_ADDRESS`] of one address before they proved
/// the key ([`Shaking`], counted before a place of `serving` is taken); a connection idle for
/// [`wire::IDLE`], also in the middle of a message, is closed.
#[allow(clippy::too_many_arguments)]
fn listen(listener: &TcpListener, mode: &Listening, tx: &Sender<Incoming>, wake: &Wake, stop: &AtomicBool, published: &Shared, wait: Duration, serving: &Arc<AtomicUsize>) {
    let handshakes: Handshakes = Arc::default();
    for stream in listener.incoming() {
        if stop.load(Ordering::SeqCst) {
            return;
        }
        let Ok(stream) = stream else { continue };
        let cut = Arc::new(AtomicBool::new(false));
        let shaking = if mode.network {
            let (Ok(from), Ok(peer)) = (stream.peer_addr(), stream.try_clone()) else { continue };
            let cutting = Arc::clone(&cut);
            let started = Shaking::start(&handshakes, from.ip(), Instant::now(), move || {
                cutting.store(true, Ordering::SeqCst);
                _ = peer.shutdown(Shutdown::Both);
            });
            let Some(started) = started else { continue };
            Some(started)
        } else {
            None
        };
        if serving.try_update(Ordering::SeqCst, Ordering::SeqCst, |n| (n < MAX_CONNECTIONS).then_some(n + 1)).is_err() {
            continue;
        }
        let counted = Counted(Arc::clone(serving));
        let (mode, tx, wake, published) = (mode.clone(), tx.clone(), Arc::clone(wake), Arc::clone(published));
        _ = std::thread::Builder::new().name("local-client".into()).spawn(move || {
            let _counted = counted;
            // A client that does not prove the key gets nothing passed on.
            let accepted = wire::accept_unless(stream, &mode.secret, &cut);
            drop(shaking);
            if let Ok(mut sealed) = accepted {
                serve(&mut sealed, &mode.admit, &tx, &wake, &published, wait);
            }
        });
    }
}

/// What cuts a connection in the handshake off.
type Cut = Box<dyn Fn() + Send>;

/// A connection in the handshake of a share: its address ([`address_of`]), when it began, and
/// what cuts it off (none once cut off: it counts until its thread ends).
struct Entry {
    id: u64,
    address: IpAddr,
    since: Instant,
    cut: Option<Cut>,
}

/// The connections in the handshake of a share, oldest first, and the number of the next.
#[derive(Default)]
struct Pending {
    next: u64,
    shaking: VecDeque<Entry>,
}

type Handshakes = Arc<Mutex<Pending>>;

/// The address the handshakes of `ip` are counted by: an IPv6 address by its network of 64 bits
/// (a machine has as many addresses of it as it wants), an IPv4 address written as IPv6 as IPv4.
fn address_of(ip: IpAddr) -> IpAddr {
    match ip {
        IpAddr::V6(v6) => match v6.to_ipv4_mapped() {
            Some(v4) => IpAddr::V4(v4),
            None => {
                let s = v6.segments();
                IpAddr::V6(Ipv6Addr::new(s[0], s[1], s[2], s[3], 0, 0, 0, 0))
            }
        },
        v4 => v4,
    }
}

/// A connection in the handshake of a share ([`HANDSHAKES_PER_ADDRESS`], [`MAX_HANDSHAKES`]):
/// counted for its address until its thread ends, also after a newer one cut it off.
struct Shaking {
    handshakes: Handshakes,
    id: u64,
}

impl Shaking {
    /// Counts a connection from `from` that begins `now`, which `cut` cuts off; none when it is
    /// to be closed at once. An address that has [`HANDSHAKES_PER_ADDRESS`] going cuts off its
    /// oldest past [`HANDSHAKE_GRACE`]; else when all have [`MAX_HANDSHAKES`] going, the oldest
    /// of all past it goes: a connection that has not proved the key by then is a slow one, and
    /// a guest tries again ([`Client`]). None when there is no such one, or when the address or
    /// all of them have twice as many counted with those cut off whose thread has not ended yet.
    fn start(handshakes: &Handshakes, from: IpAddr, now: Instant, cut: impl Fn() + Send + 'static) -> Option<Shaking> {
        let mut pending = handshakes.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
        let address = address_of(from);
        let of_address = |e: &Entry| e.address == address;
        if pending.shaking.len() >= 2 * MAX_HANDSHAKES || pending.shaking.iter().filter(|e| of_address(e)).count() >= 2 * HANDSHAKES_PER_ADDRESS {
            return None;
        }
        let going = |e: &Entry| e.cut.is_some();
        let past_grace = |e: &Entry| going(e) && now.saturating_duration_since(e.since) >= HANDSHAKE_GRACE;
        let oldest = if pending.shaking.iter().filter(|e| going(e) && of_address(e)).count() >= HANDSHAKES_PER_ADDRESS {
            Some(pending.shaking.iter().position(|e| of_address(e) && past_grace(e))?)
        } else if pending.shaking.iter().filter(|e| going(e)).count() >= MAX_HANDSHAKES {
            Some(pending.shaking.iter().position(past_grace)?)
        } else {
            None
        };
        if let Some(cut) = oldest.and_then(|i| pending.shaking[i].cut.take()) {
            cut();
        }
        let id = pending.next;
        pending.next += 1;
        pending.shaking.push_back(Entry { id, address, since: now, cut: Some(Box::new(cut)) });
        Some(Shaking { handshakes: Arc::clone(handshakes), id })
    }
}

impl Drop for Shaking {
    fn drop(&mut self) {
        let Ok(mut pending) = self.handshakes.lock() else { return };
        pending.shaking.retain(|e| e.id != self.id);
    }
}

/// A connection the listener serves ([`MAX_CONNECTIONS`]): counted until its thread ends, or
/// at once when no thread starts.
struct Counted(Arc<AtomicUsize>);

impl Drop for Counted {
    fn drop(&mut self) {
        self.0.fetch_sub(1, Ordering::SeqCst);
    }
}

/// Answers the requests of one connection, a message each, until it closes. A transaction
/// carries the admission of a program that could write to the folder ([`Admit`]); following
/// the host and a fold (which writes only what the host journaled) need none.
fn serve(wire: &mut wire::Sealed, admit: &Admit, tx: &Sender<Incoming>, wake: &Wake, published: &Shared, wait: Duration) {
    loop {
        let line = match wire.receive() {
            Ok(Some(line)) => line,
            Ok(None) | Err(_) => return,
        };
        let envelope = serde_json::from_slice::<Envelope>(&line);
        // An admission the share does not give now is neither: no answer, the guest asks again.
        let admitted = match &envelope {
            Ok(Envelope { v, request: Request::Apply(_), key }) if *v <= VERSION => admit.admits(key),
            _ => Some(true),
        };
        let Some(admitted) = admitted else { return };
        let answer = match envelope {
            Ok(e) if e.v > VERSION => Answer::Refused(tr_fmt!("The request is of version {}, newer than this program reads ({})", e.v, VERSION)),
            Ok(Envelope { request: Request::Since { after, epoch }, .. }) => since(published, after, epoch, SINCE_WAIT),
            Ok(Envelope { request: Request::Apply(_), .. }) if !admitted => Answer::NotAdmitted,
            Ok(e) => {
                let (reply, answered) = mpsc::channel();
                let state = Arc::new(AtomicU8::new(WAITING));
                if tx.send(Incoming { request: e.request, reply: Reply { tx: reply, state: Arc::clone(&state) } }).is_err() {
                    return;
                }
                wake();
                match answered.recv_timeout(wait) {
                    Ok(answer) => answer,
                    // Not taken in time: withdrawn, so that the host never does what the client heard it did not.
                    Err(RecvTimeoutError::Timeout) if state.compare_exchange(WAITING, WITHDRAWN, Ordering::SeqCst, Ordering::SeqCst).is_ok() => return,
                    // Taken: answered after its work.
                    Err(RecvTimeoutError::Timeout) => match answered.recv() {
                        Ok(answer) => answer,
                        Err(_) => return,
                    },
                    // The host went without an answer.
                    Err(RecvTimeoutError::Disconnected) => return,
                }
            }
            Err(e) => Answer::Refused(e.to_string()),
        };
        let Ok(bytes) = serde_json::to_vec(&answer) else { return };
        if wire.send(&bytes).is_err() {
            return;
        }
    }
}

/// Whether a program on this computer hosts the project folder `project_dir` now.
pub fn is_hosted(fs: &dyn FileSystem, project_dir: &Path) -> bool {
    fs.is_held(&project_dir.join(LOCK_FILE))
}

/// Whether a program hosts the project folder `project_dir` under the lease of a share now ([`lease::holder`]).
fn leased(fs: &dyn FileSystem, project_dir: &Path) -> bool {
    lease::holder(fs, project_dir, uuid::now_ms(), Times::default()).is_some()
}

/// What a program finds that opens a project folder.
pub enum Join {
    /// No program hosts it: this one works alone.
    Alone,
    /// A program hosts it: the requests go to it.
    Joined(Client),
}

/// A program that joined the host of a project folder.
#[derive(Clone)]
pub struct Client {
    pub host: Announcement,
    via: Via,
    /// The folder its admission is written to ([`Client::admit`]).
    admissions: Option<Box<PathBuf>>,
}

/// How a client reaches its host, sealed with the key of its session file ([`wire`]).
#[derive(Clone, Debug)]
enum Via {
    /// On 127.0.0.1, at the port of the session file.
    Local { secret: wire::Secret, admission: Option<Box<share::Admission>> },
    /// Over the network at `address` (`host:port`), with the admission of a guest that could
    /// write to the folder ([`share::Admission`]; none: it follows the host but changes nothing).
    Share { address: String, secret: wire::Secret, admission: Option<Box<share::Admission>> },
}

impl Client {
    /// Joins the host of the project folder `project_dir`, if a program hosts it: one of this
    /// computer under the lock of the operating system, or one that holds the lease of a share
    /// ([`share::open`]; the program did not tell that the folder lies on a share). An error
    /// when one does but its session file cannot be read, or names another computer (a share
    /// shows its lock too): the program cannot join then. It writes its admission into the
    /// folder ([`Client::admit`]).
    pub fn join(fs: &dyn FileSystem, project_dir: &Path) -> Result<Join, String> {
        let joined = Client::join_to_read(fs, project_dir)?;
        Ok(match joined {
            Join::Joined(mut client) => {
                client.admit(fs);
                Join::Joined(client)
            }
            Join::Alone => Join::Alone,
        })
    }

    /// [`Client::join`] without an admission yet: for a program that only folds or follows the
    /// host, or writes its admission before its first change ([`Client::admit`]), so that a run
    /// that changes nothing (a commit of git, a command that reads) leaves no file in the folder.
    pub fn join_to_read(fs: &dyn FileSystem, project_dir: &Path) -> Result<Join, String> {
        if !is_hosted(fs, project_dir) {
            return match lease::holder(fs, project_dir, uuid::now_ms(), Times::default()) {
                Some(file) => Client::on_share_to_read(project_dir, &file).map(Join::Joined).ok_or_else(|| tr("Another program hosts the project on the share but has not written yet where it is reached").to_string()),
                None => Ok(Join::Alone),
            };
        }
        let file = project_dir.join(SESSION_DIR).join(LOCAL_FILE);
        let host = fs.read(&file).map_err(|e| io_error(&e)).and_then(|bytes| serde_json::from_slice::<Announcement>(&bytes).map_err(|e| e.to_string()));
        match host {
            Ok(host) => Client::local(host, &share::computer()).map(|client| Join::Joined(Client { admissions: Some(Box::new(project_dir.join(SESSION_DIR).join(LOCAL_GUESTS))), ..client })),
            Err(e) => Err(tr_fmt!("Another program has the project open, but its session file cannot be read: {}", e)),
        }
    }

    /// The host of the session file `host` of this computer, named `here`, without an admission
    /// ([`Client::admit`]): an error when it was written on another computer, whose port is
    /// not reached here, or names no key of this version (an older program).
    fn local(host: Announcement, here: &str) -> Result<Client, String> {
        if !host.computer.eq_ignore_ascii_case(here) {
            return Err(tr("A program on another computer has the project open, and this program cannot reach it: close the project there").to_string());
        }
        let secret = wire::Secret::from_hex(&host.key).ok_or_else(|| tr("The program that has the project open is of another version: close it, then open the project again").to_string())?;
        Ok(Client { host, via: Via::Local { secret, admission: None }, admissions: None })
    }

    /// Writes the admission of this program into the folder of the host's admissions, unless it
    /// has one ([`share::Admission::of`]: the same for every join of one session). A program
    /// that cannot write there gets none: it follows the host but changes nothing.
    pub fn admit(&mut self, fs: &dyn FileSystem) {
        let Some(dir) = &self.admissions else { return };
        let (Via::Local { admission, .. } | Via::Share { admission, .. }) = &mut self.via;
        if admission.is_none() {
            *admission = share::Admission::of(fs, dir).map(Box::new);
        }
    }

    /// Asks the host to fold its journal into the files; the last folded number.
    pub fn fold(&self) -> Result<u64, Failed> {
        match self.ask(Request::Fold)? {
            Answer::Folded { seq } => Ok(seq),
            other => Err(self.failed(other)),
        }
    }

    /// Sends `txn` to the host, which applies and journals it; its number there.
    pub fn apply(&self, txn: &Txn) -> Result<u64, Failed> {
        match self.ask(Request::Apply(txn.clone()))? {
            Answer::Applied { seq } => Ok(seq),
            other => Err(self.failed(other)),
        }
    }

    /// The transactions the host journaled after `after` in `epoch`: [`Answer::Since`] or [`Answer::Gap`].
    pub fn since(&self, after: u64, epoch: u64) -> Result<Answer, Failed> {
        match self.ask(Request::Since { after, epoch })? {
            answer @ (Answer::Since { .. } | Answer::Gap { .. }) => Ok(answer),
            other => Err(self.failed(other)),
        }
    }

    /// Why the host's answer `answer` is not what was asked.
    fn failed(&self, answer: Answer) -> Failed {
        match answer {
            Answer::NotAdmitted if self.is_on_share() => Failed::NotAdmitted(tr("The program cannot write to the project folder on the share: it may follow the project but not change it").to_string()),
            Answer::NotAdmitted => Failed::NotAdmitted(tr("The program cannot write to the project folder: it may follow the project but not change it").to_string()),
            other => refused(other),
        }
    }

    /// The host of the session file `file` of a share in `project_dir`, reached at its address
    /// over the network with its key, with the admission this program wrote into the folder
    /// ([`share::Admission::of`]: the same for every join of one session); none when the file
    /// names no address or key (not written yet) or its host handed the folder over.
    pub(crate) fn on_share(fs: &dyn FileSystem, project_dir: &Path, file: &SessionFile) -> Option<Client> {
        let mut client = Client::on_share_to_read(project_dir, file)?;
        client.admit(fs);
        Some(client)
    }

    /// [`Client::on_share`] without an admission yet ([`Client::admit`]).
    fn on_share_to_read(project_dir: &Path, file: &SessionFile) -> Option<Client> {
        let client = Client::on_share_at(file, &share::computer(), None)?;
        Some(Client { admissions: Some(Box::new(share::guests_dir(project_dir, file.n))), ..client })
    }

    /// [`Client::on_share`] on the computer named `here`, with `admission`.
    pub(crate) fn on_share_at(file: &SessionFile, here: &str, admission: Option<share::Admission>) -> Option<Client> {
        if file.released {
            return None;
        }
        let secret = wire::Secret::from_hex(&file.key)?;
        let port = file.address.rsplit_once(':').and_then(|(_, port)| port.parse().ok())?;
        // Of this program only on this computer (two windows): the host answers on its thread then.
        let pid = if share::same_computer(&file.computer, here) { file.pid } else { 0 };
        let host = Announcement { v: VERSION, port, key: String::new(), client: file.client, session: file.session.clone(), app: file.app.clone(), pid, computer: file.computer.clone() };
        Some(Client { host, via: Via::Share { address: file.address.clone(), secret, admission: admission.map(Box::new) }, admissions: None })
    }

    /// Whether the host is reached over the network ([`Client::on_share`]).
    pub fn is_on_share(&self) -> bool {
        matches!(self.via, Via::Share { .. })
    }

    /// The name of the host's key, which tells nothing of it ([`Awaited`]).
    pub fn awaited_name(&self) -> String {
        match &self.via {
            Via::Local { secret, .. } | Via::Share { secret, .. } => secret.name(),
        }
    }

    fn ask(&self, request: Request) -> Result<Answer, Failed> {
        let no_answer = |e: io::Error| Failed::Unanswered(tr_fmt!("The program that has the project open does not answer ({}): {}", self.host.app, io_error(&e)));
        let (secret, admission, wait) = match &self.via {
            Via::Local { secret, admission } => (secret, admission, CLIENT_TIMEOUT),
            // A host whose computer went (asleep, unplugged, cut off) sends no reset over a
            // network: every wait is bounded by what the host may take.
            Via::Share { secret, admission, .. } => (secret, admission, share_wait(&request)),
        };
        let mut sealed = self.handshake(secret).map_err(|e| match e.kind() {
            io::ErrorKind::PermissionDenied if self.is_on_share() => Failed::OtherKey(tr("The program that has the project open on the share does not hold the key of its session file that this one read: the connection is refused").to_string()),
            io::ErrorKind::PermissionDenied => Failed::OtherKey(tr("The request does not carry the key of the session file").to_string()),
            _ => no_answer(e),
        })?;
        sealed.stream().set_read_timeout(Some(wait)).map_err(no_answer)?;
        // The connection proved the key: it is not sent.
        let admission = admission.as_deref().map(share::Admission::token).unwrap_or_default();
        let bytes = serde_json::to_vec(&Envelope { v: VERSION, key: admission, request }).map_err(|e| Failed::Refused(e.to_string()))?;
        sealed.send(&bytes).map_err(no_answer)?;
        let Some(line) = sealed.receive().map_err(no_answer)? else {
            return Err(no_answer(io::Error::from(io::ErrorKind::UnexpectedEof)));
        };
        serde_json::from_slice(&line).map_err(|e| no_answer(io::Error::new(io::ErrorKind::InvalidData, e)))
    }

    /// A connection to the host that proved the key `secret` both ways. One the host cut off in
    /// the handshake (it made room for others, [`MAX_HANDSHAKES`]) is tried again a few times,
    /// waiting longer each time: nothing was sent yet. One the host does not take (it went),
    /// does not answer in time, or whose key does not hold is not.
    fn handshake(&self, secret: &wire::Secret) -> io::Result<wire::Sealed> {
        let mut backoff = HANDSHAKE_BACKOFF;
        let mut tries = 1;
        loop {
            let stream = match &self.via {
                Via::Local { .. } => TcpStream::connect_timeout(&SocketAddr::from((Ipv4Addr::LOCALHOST, self.host.port)), CONNECT_TIMEOUT)?,
                Via::Share { address, .. } => connect_any(address)?,
            };
            match wire::connect(stream, secret) {
                Err(e) if tries < HANDSHAKE_TRIES && cut_off(&e) => {
                    std::thread::sleep(backoff);
                    backoff *= 2;
                    tries += 1;
                }
                done => return done,
            }
        }
    }
}

/// Whether the handshake ended in `e` because the host closed or cut off the connection.
fn cut_off(e: &io::Error) -> bool {
    matches!(e.kind(), io::ErrorKind::UnexpectedEof | io::ErrorKind::ConnectionReset | io::ErrorKind::ConnectionAborted | io::ErrorKind::BrokenPipe)
}

/// How long a guest of a share waits for the answer to `request`: what its host may take for
/// it, and a margin for the network and the share. A fold may take as long as on one computer.
fn share_wait(request: &Request) -> Duration {
    match request {
        Request::Since { .. } => SINCE_WAIT + Duration::from_secs(5),
        Request::Apply(_) => ANSWER_TIMEOUT + Duration::from_secs(20),
        Request::Fold => CLIENT_TIMEOUT,
    }
}

/// A connection to `address` (`host:port`), trying each of its addresses.
fn connect_any(address: &str) -> io::Result<TcpStream> {
    let mut last = io::Error::new(io::ErrorKind::NotFound, address.to_string());
    for at in address.to_socket_addrs()? {
        match TcpStream::connect_timeout(&at, CONNECT_TIMEOUT) {
            Ok(stream) => return Ok(stream),
            Err(e) => last = e,
        }
    }
    Err(last)
}

/// Why a request of a [`Client`] failed, in the language of the moment.
#[derive(Clone, Debug, PartialEq)]
pub enum Failed {
    /// The host did not answer: it did not take the request in time (withdrawn, not done), or it
    /// cannot be reached; only when it took the request and went before the answer may it have done it.
    Unanswered(String),
    /// The host answered that it did not do it.
    Refused(String),
    /// The host does not take changes of this program, which wrote no admission into the folder
    /// ([`Answer::NotAdmitted`]): it may follow the host, and asking again changes nothing.
    NotAdmitted(String),
    /// The program at the host's address does not hold the key of the session file this one
    /// read (a host that came after it, at its port): nothing was sent, and the host this one
    /// joined is not there; it reads the session file again to find the one that is.
    OtherKey(String),
}

impl std::fmt::Display for Failed {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Failed::Unanswered(why) | Failed::Refused(why) | Failed::NotAdmitted(why) | Failed::OtherKey(why) => f.write_str(why),
        }
    }
}

fn refused(answer: Answer) -> Failed {
    Failed::Refused(match answer {
        Answer::Refused(why) => tr_fmt!("The program that has the project open refused: {}", why),
        _ => tr("The program that has the project open gave an answer that does not fit the request").to_string(),
    })
}

/// Before a commit of git (the pre-commit hook): asks the program that hosts the project
/// folder `project_dir` to fold its journal, then checks that no transaction of the
/// journal waits for a fold. The number of the last folded transaction; an error, which
/// refuses the commit, when transactions wait (no program answered, or one that has the
/// folder open without hosting it has some).
pub fn fold_before_commit(fs: &dyn FileSystem, project_dir: &Path) -> Result<u64, String> {
    let asked = match Client::join_to_read(fs, project_dir) {
        Ok(Join::Joined(host)) => host.fold().map(Some).map_err(|e| e.to_string()),
        Ok(Join::Alone) => Ok(None),
        Err(e) => Err(e),
    };
    let pending = replay::pending(fs, project_dir).map_err(|e| tr_fmt!("The operation journal cannot be read: {}", io_error(&e)))?;
    if pending.is_empty() && !pending.has_live() {
        return match asked {
            Ok(Some(seq)) => Ok(seq),
            _ => journal::folded_seq(fs, project_dir).map_err(|e| io_error(&e)),
        };
    }
    let why = match asked {
        Err(e) => e,
        Ok(_) if pending.has_live() => tr("Another program that has the project open has changes that are not in the files yet").to_string(),
        Ok(_) => tr("The operation journal holds changes of a program that ended before they reached the files").to_string(),
    };
    Err(tr_fmt!("The commit is refused: {}. Close the program or open the project once in the editor or the command line, then commit again", why))
}

#[cfg(test)]
mod tests;

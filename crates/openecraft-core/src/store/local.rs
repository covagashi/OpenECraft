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
//! A request is one line of JSON with the key of the host, its answer one line back.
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
use openecraft_i18n::{io_error, tr, tr_fmt};
use serde::{Deserialize, Serialize};
use std::io::{self, BufRead, BufReader, Read, Write};
use std::net::{IpAddr, Ipv4Addr, SocketAddr, TcpListener, TcpStream, ToSocketAddrs};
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
/// The longest request (a transaction that sets whole fields).
const MAX_REQUEST: u64 = 512 << 20;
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
/// The connections of one address of the network that have not proved the key of a share yet
/// ([`Listening::Sealed`]): a machine that does not hold it takes no more of [`MAX_CONNECTIONS`],
/// so that the guests of the other computers are still served.
pub(crate) const HANDSHAKES_PER_ADDRESS: usize = 8;

/// Called by the listener for every request: the owner of the host answers it on its thread (a repaint).
pub type Wake = Arc<dyn Fn() + Send + Sync>;

/// The content of the session file of a host ([`LOCAL_FILE`]).
#[derive(Clone, PartialEq, Serialize, Deserialize)]
pub struct Announcement {
    pub v: u32,
    pub port: u16,
    /// A request without it is refused: only who can read the folder joins.
    pub key: String,
    /// The client number and the editing session of the host's journal.
    pub client: u16,
    pub session: String,
    /// The program (`editor`).
    pub app: String,
    pub pid: u32,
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
/// answered yet, by the key of the host ([`Awaited`]).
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
    /// The lock of the operating system on [`LOCK_FILE`] and the session file of this computer.
    Lock { fs: Fs, file: PathBuf, lock: Option<Box<dyn Send>> },
    /// The lease of a share and its heartbeat.
    Lease(Box<share::Hosting>),
}

/// How the listener takes a connection.
#[derive(Clone)]
pub(crate) enum Listening {
    /// Lines of JSON on 127.0.0.1, each request with the key of the session file.
    Plain(String),
    /// Sealed messages after the handshake of the key of the share's session file.
    Sealed(wire::Secret),
}

/// One message after another on a connection to a host.
pub(crate) trait Wire {
    /// The next message; none when the other side closed.
    fn receive(&mut self) -> io::Result<Option<Vec<u8>>>;
    fn send(&mut self, message: &[u8]) -> io::Result<()>;
}

/// Lines of JSON on a connection of this computer.
struct Lines {
    read: BufReader<io::Take<TcpStream>>,
    write: TcpStream,
}

impl Lines {
    fn new(stream: TcpStream) -> io::Result<Lines> {
        Ok(Lines { write: stream.try_clone()?, read: BufReader::new(stream.take(MAX_REQUEST)) })
    }
}

impl Wire for Lines {
    fn receive(&mut self) -> io::Result<Option<Vec<u8>>> {
        let mut line = Vec::new();
        Ok((self.read.read_until(b'\n', &mut line)? > 0).then_some(line))
    }

    fn send(&mut self, message: &[u8]) -> io::Result<()> {
        self.write.write_all(&[message, b"\n"].concat())?;
        self.write.flush()
    }
}

impl Wire for wire::Sealed {
    fn receive(&mut self) -> io::Result<Option<Vec<u8>>> {
        wire::Sealed::receive(self)
    }

    fn send(&mut self, message: &[u8]) -> io::Result<()> {
        wire::Sealed::send(self, message)
    }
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
        let key = format!("{:016x}{:016x}", uuid::random(), uuid::random());
        let announced = Announcement { v: VERSION, port, key: key.clone(), client, session: session.to_string(), app: app.to_string(), pid: std::process::id() };
        let dir = project_dir.join(SESSION_DIR);
        fs.create_dir_all(&dir)?;
        let file = dir.join(LOCAL_FILE);
        fs.write_atomic(&file, &serde_json::to_vec_pretty(&announced).map_err(io::Error::other)?)?;
        let guard = Guard::Lock { fs, file, lock: Some(lock) };
        Host::listening(listener, Listening::Plain(key.clone()), guard, key, seq, wake, wait).map(Some)
    }

    /// The host that answers the connections of `listener` taken as `mode`, made the host by
    /// `guard`; `key` names it for the guests of this program ([`Awaited`]).
    pub(crate) fn listening(listener: TcpListener, mode: Listening, guard: Guard, key: String, seq: u64, wake: Wake, wait: Duration) -> io::Result<Host> {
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
        if let Guard::Lock { fs, file, lock } = &mut self.guard {
            _ = fs.remove_file(&*file);
            drop(lock.take());
        }
    }
}

/// The listener: one thread per connection, each passing its requests on, at most
/// [`MAX_CONNECTIONS`] at once (`serving` counts them), of which at most
/// [`HANDSHAKES_PER_ADDRESS`] of one address before they proved the key of a share; a
/// connection idle for [`wire::IDLE`], also in the middle of a message, is closed.
#[allow(clippy::too_many_arguments)]
fn listen(listener: &TcpListener, mode: &Listening, tx: &Sender<Incoming>, wake: &Wake, stop: &AtomicBool, published: &Shared, wait: Duration, serving: &Arc<AtomicUsize>) {
    let handshakes: Handshakes = Arc::default();
    for stream in listener.incoming() {
        if stop.load(Ordering::SeqCst) {
            return;
        }
        let Ok(stream) = stream else { continue };
        let shaking = match mode {
            Listening::Sealed(_) => match Shaking::start(&handshakes, &stream) {
                Some(shaking) => Some(shaking),
                None => continue,
            },
            Listening::Plain(_) => None,
        };
        if serving.try_update(Ordering::SeqCst, Ordering::SeqCst, |n| (n < MAX_CONNECTIONS).then_some(n + 1)).is_err() {
            continue;
        }
        let counted = Counted(Arc::clone(serving));
        let (mode, tx, wake, published) = (mode.clone(), tx.clone(), Arc::clone(wake), Arc::clone(published));
        _ = std::thread::Builder::new().name("local-client".into()).spawn(move || {
            let _counted = counted;
            match mode {
                Listening::Plain(key) => {
                    if let Ok(mut lines) = stream.set_read_timeout(Some(wire::IDLE)).and_then(|()| Lines::new(stream)) {
                        serve(&mut lines, Some(&key), &tx, &wake, &published, wait);
                    }
                }
                // A guest that does not prove the key gets nothing passed on.
                Listening::Sealed(secret) => {
                    let accepted = wire::accept(stream, &secret);
                    drop(shaking);
                    if let Ok(mut sealed) = accepted {
                        serve(&mut sealed, None, &tx, &wake, &published, wait);
                    }
                }
            }
        });
    }
}

/// The connections in the handshake of a share, by the address they come from.
type Handshakes = Arc<Mutex<BTreeMap<IpAddr, usize>>>;

/// A connection in the handshake of a share ([`HANDSHAKES_PER_ADDRESS`]): counted for its
/// address until the handshake ends.
struct Shaking {
    handshakes: Handshakes,
    from: IpAddr,
}

impl Shaking {
    /// Counts `stream` for its address; none when that address has [`HANDSHAKES_PER_ADDRESS`] already.
    fn start(handshakes: &Handshakes, stream: &TcpStream) -> Option<Shaking> {
        let from = stream.peer_addr().ok()?.ip();
        let mut counts = handshakes.lock().ok()?;
        let n = counts.entry(from).or_default();
        if *n >= HANDSHAKES_PER_ADDRESS {
            return None;
        }
        *n += 1;
        Some(Shaking { handshakes: Arc::clone(handshakes), from })
    }
}

impl Drop for Shaking {
    fn drop(&mut self) {
        let Ok(mut counts) = self.handshakes.lock() else { return };
        if let Some(n) = counts.get_mut(&self.from) {
            *n = n.saturating_sub(1);
            if *n == 0 {
                counts.remove(&self.from);
            }
        }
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

/// Answers the requests of one connection, a message each, until it closes; each carries
/// `key` unless the connection proved it ([`Listening::Sealed`]).
fn serve(wire: &mut dyn Wire, key: Option<&str>, tx: &Sender<Incoming>, wake: &Wake, published: &Shared, wait: Duration) {
    loop {
        let line = match wire.receive() {
            Ok(Some(line)) => line,
            Ok(None) | Err(_) => return,
        };
        let answer = match serde_json::from_slice::<Envelope>(&line) {
            Ok(e) if key.is_some_and(|key| e.key != key) => Answer::Refused(tr("The request does not carry the key of the session file").to_string()),
            Ok(e) if e.v > VERSION => Answer::Refused(tr_fmt!("The request is of version {}, newer than this program reads ({})", e.v, VERSION)),
            Ok(Envelope { request: Request::Since { after, epoch }, .. }) => since(published, after, epoch, SINCE_WAIT),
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
}

/// How a client reaches its host.
#[derive(Clone, Debug)]
enum Via {
    /// On 127.0.0.1, at the port of the session file.
    Local,
    /// Over the network at `address` (`host:port`), sealed with the key of the share's session file.
    Share { address: String, secret: wire::Secret },
}

impl Client {
    /// Joins the host of the project folder `project_dir`, if a program hosts it: one of this
    /// computer under the lock of the operating system, or one that holds the lease of a share
    /// ([`share::open`]; the program did not tell that the folder lies on a share). An error
    /// when one does but its session file cannot be read (the program cannot join then).
    pub fn join(fs: &dyn FileSystem, project_dir: &Path) -> Result<Join, String> {
        if !is_hosted(fs, project_dir) {
            return match lease::holder(fs, project_dir, uuid::now_ms(), Times::default()) {
                Some(file) => Client::on_share(&file).map(Join::Joined).ok_or_else(|| tr("Another program hosts the project on the share but has not written yet where it is reached").to_string()),
                None => Ok(Join::Alone),
            };
        }
        let file = project_dir.join(SESSION_DIR).join(LOCAL_FILE);
        let host = fs.read(&file).map_err(|e| io_error(&e)).and_then(|bytes| serde_json::from_slice::<Announcement>(&bytes).map_err(|e| e.to_string()));
        match host {
            Ok(host) => Ok(Join::Joined(Client { host, via: Via::Local })),
            Err(e) => Err(tr_fmt!("Another program has the project open, but its session file cannot be read: {}", e)),
        }
    }

    /// Asks the host to fold its journal into the files; the last folded number.
    pub fn fold(&self) -> Result<u64, Failed> {
        match self.ask(Request::Fold)? {
            Answer::Folded { seq } => Ok(seq),
            other => Err(refused(other)),
        }
    }

    /// Sends `txn` to the host, which applies and journals it; its number there.
    pub fn apply(&self, txn: &Txn) -> Result<u64, Failed> {
        match self.ask(Request::Apply(txn.clone()))? {
            Answer::Applied { seq } => Ok(seq),
            other => Err(refused(other)),
        }
    }

    /// The transactions the host journaled after `after` in `epoch`: [`Answer::Since`] or [`Answer::Gap`].
    pub fn since(&self, after: u64, epoch: u64) -> Result<Answer, Failed> {
        match self.ask(Request::Since { after, epoch })? {
            Answer::Refused(why) => Err(refused(Answer::Refused(why))),
            answer @ (Answer::Since { .. } | Answer::Gap { .. }) => Ok(answer),
            other => Err(refused(other)),
        }
    }

    /// The host of the session file `file` of a share, reached at its address over the
    /// network with its key; none when the file names no address or key (not written yet).
    pub(crate) fn on_share(file: &SessionFile) -> Option<Client> {
        Client::on_share_at(file, &share::computer())
    }

    /// [`Client::on_share`] on the computer named `here`.
    fn on_share_at(file: &SessionFile, here: &str) -> Option<Client> {
        let secret = wire::Secret::from_hex(&file.key)?;
        let port = file.address.rsplit_once(':').and_then(|(_, port)| port.parse().ok())?;
        // Of this program only on this computer (two windows): the host answers on its thread then.
        let pid = if share::same_computer(&file.computer, here) { file.pid } else { 0 };
        let host = Announcement { v: VERSION, port, key: secret.to_hex(), client: file.client, session: file.session.clone(), app: file.app.clone(), pid };
        Some(Client { host, via: Via::Share { address: file.address.clone(), secret } })
    }

    /// Whether the host is reached over the network ([`Client::on_share`]).
    pub fn is_on_share(&self) -> bool {
        matches!(self.via, Via::Share { .. })
    }

    fn ask(&self, request: Request) -> Result<Answer, Failed> {
        let no_answer = |e: io::Error| Failed::Unanswered(tr_fmt!("The program that has the project open does not answer ({}): {}", self.host.app, io_error(&e)));
        let (mut wire, key): (Box<dyn Wire>, String) = match &self.via {
            Via::Local => {
                let stream = TcpStream::connect_timeout(&SocketAddr::from((Ipv4Addr::LOCALHOST, self.host.port)), CONNECT_TIMEOUT).map_err(no_answer)?;
                stream.set_read_timeout(Some(CLIENT_TIMEOUT)).map_err(no_answer)?;
                (Box::new(Lines::new(stream).map_err(no_answer)?), self.host.key.clone())
            }
            Via::Share { address, secret } => {
                let stream = connect_any(address).map_err(no_answer)?;
                // A host whose computer went (asleep, unplugged, cut off) sends no reset over a
                // network: every wait is bounded by what the host may take.
                stream.set_read_timeout(Some(wire::HANDSHAKE)).map_err(no_answer)?;
                stream.set_write_timeout(Some(wire::HANDSHAKE)).map_err(no_answer)?;
                let sealed = wire::connect(stream, secret).map_err(|e| match e.kind() {
                    io::ErrorKind::PermissionDenied => Failed::Refused(tr("The program that has the project open on the share does not hold the key of its session file that this one read: the connection is refused").to_string()),
                    _ => no_answer(e),
                })?;
                sealed.stream().set_read_timeout(Some(share_wait(&request))).map_err(no_answer)?;
                // The connection proved the key: it is not sent.
                (Box::new(sealed), String::new())
            }
        };
        let bytes = serde_json::to_vec(&Envelope { v: VERSION, key, request }).map_err(|e| Failed::Refused(e.to_string()))?;
        wire.send(&bytes).map_err(no_answer)?;
        let Some(line) = wire.receive().map_err(no_answer)? else {
            return Err(no_answer(io::Error::from(io::ErrorKind::UnexpectedEof)));
        };
        serde_json::from_slice(&line).map_err(|e| no_answer(io::Error::new(io::ErrorKind::InvalidData, e)))
    }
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
}

impl std::fmt::Display for Failed {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Failed::Unanswered(why) | Failed::Refused(why) => f.write_str(why),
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
    let asked = match Client::join(fs, project_dir) {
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

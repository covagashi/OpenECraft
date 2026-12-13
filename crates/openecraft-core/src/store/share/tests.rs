use super::*;
use crate::engine::{ClientId, Origin, Txn};
use crate::fsys::MemoryFs;
use crate::store::journal::{self, Journal};
use crate::store::lease::{self, numbers, SAVE_DIR, STALE_DIR};
use crate::store::local::{Answer, Failed, Request, LOCK_FILE};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::thread::JoinHandle;
use std::time::Instant;

const MINUTE: u64 = 60_000;

fn plant(fs: &Fs) -> PathBuf {
    let dir = PathBuf::from("/share/plant");
    fs.create_dir_all(&dir).unwrap();
    dir
}

/// The clock of one program (each computer has its own; a sleeping one stops).
fn clock(at: u64) -> (Arc<AtomicU64>, Clock) {
    let time = Arc::new(AtomicU64::new(at));
    let read = Arc::clone(&time);
    (time, Arc::new(move || read.load(Ordering::SeqCst)))
}

fn me(client: u16, session: &str) -> Me<'_> {
    Me { client, session, seq: 0, app: "editor" }
}

fn open_at(fs: &Fs, dir: &Path, client: u16, session: &str, clock: &Clock) -> Opened {
    open(fs.clone(), dir, &me(client, session), &Options::loopback(), Arc::clone(clock), Arc::new(|| {})).unwrap()
}

fn txn(command: &str) -> Txn {
    Txn::new(ClientId(3), Origin::Editor, command, 7, Vec::new())
}

/// A guest's transaction written to the journal of `host` and confirmed as the session does it ([`confirmed`]).
fn record(host: &Host, journal: &mut Journal, txn: &Txn) -> Confirmed {
    confirmed(journal, |_| host.confirm(), |journal| {
        let seq = journal.record(txn).map_err(|e| e.message())?;
        journal.flush().map_err(|e| e.message())?;
        Ok(seq)
    })
}

#[test]
fn a_guests_transaction_is_answered_only_while_the_lease_holds_before_and_after_it_is_written() {
    let fs: Fs = MemoryFs::shared();
    let dir = plant(&fs);
    let (_, a_clock) = clock(0);
    let a = host_of(open_at(&fs, &dir, 3, "a1b2", &a_clock));
    let mut journal = Journal::open(fs.clone(), &dir, 3).unwrap();
    assert_eq!(record(&a, &mut journal, &txn("held")), Confirmed::Applied(1));
    // A check that fails for a moment (the share) is no refusal: the guest sends it again.
    let mut checks = 0;
    let hiccup = confirmed(&mut checks, |_| Err(LeaseError::Io("the share does not answer".into())), |_| Ok(2));
    assert_eq!(hiccup, Confirmed::Unanswered);
    assert_eq!(confirmed(&mut checks, |_| Err(LeaseError::Stale), |_| Ok(2)), Confirmed::Unanswered);
    assert_eq!(confirmed(&mut checks, |_| Ok(()), |_| Err("changed meanwhile".to_string())), Confirmed::Refused("changed meanwhile".into()));
    // Taken over while the line was written: written, but not confirmed.
    let (_, later) = clock(3 * MINUTE);
    let taken = confirmed(&mut journal, |_| a.confirm(), |journal| {
        let seq = journal.record(&txn("during the takeover")).map_err(|e| e.message())?;
        journal.flush().map_err(|e| e.message())?;
        drop(host_of(open_at(&fs, &dir, 4, "c3d4", &later)));
        Ok(seq)
    });
    assert_eq!(taken, Confirmed::Unanswered);
    assert!(a.lost());
}

/// A program that hosts on the share: answers the requests of its guests on a thread of its
/// own with its journal, as the session does, until it is stopped.
struct Program {
    stop: Arc<AtomicBool>,
    thread: JoinHandle<(Host, Journal)>,
}

impl Program {
    fn serve(host: Host, mut journal: Journal) -> Program {
        let stop = Arc::new(AtomicBool::new(false));
        let stopped = Arc::clone(&stop);
        let thread = std::thread::spawn(move || {
            while !stopped.load(Ordering::SeqCst) {
                for incoming in host.poll() {
                    if !incoming.reply.take() {
                        continue;
                    }
                    let answer = match &incoming.request {
                        Request::Apply(txn) => match record(&host, &mut journal, txn) {
                            Confirmed::Applied(seq) => {
                                host.publish(seq, txn);
                                Some(Answer::Applied { seq })
                            }
                            Confirmed::Refused(why) => Some(Answer::Refused(why)),
                            Confirmed::Unanswered => None,
                        },
                        Request::Fold => Some(Answer::Folded { seq: journal.seq() }),
                        Request::Since { .. } => Some(Answer::Refused(String::new())),
                    };
                    if let Some(answer) = answer {
                        incoming.answer(answer);
                    }
                }
                std::thread::sleep(Duration::from_millis(2));
            }
            (host, journal)
        });
        Program { stop, thread }
    }

    fn end(self) -> (Host, Journal) {
        self.stop.store(true, Ordering::SeqCst);
        self.thread.join().unwrap()
    }
}

fn host_of(opened: Opened) -> Host {
    match opened {
        Opened::Host(host) => *host,
        Opened::Guest(_) => panic!("hosts"),
    }
}

fn guest_of(opened: Opened) -> Client {
    match opened {
        Opened::Guest(client) => client,
        Opened::Host(_) => panic!("joins"),
    }
}

/// The lines of the journal of `dir`: number and command.
fn lines(fs: &Fs, dir: &Path) -> Vec<(u64, String)> {
    let mut lines: Vec<_> = journal::segments(&**fs, dir).unwrap().segments.iter().flat_map(|s| &s.lines).map(|l| (l.seq, l.command.clone())).collect();
    lines.sort();
    lines
}

/// What the guest `client` gets of the host's journal after `after`, waiting up to 10 s for it.
fn since(client: &Client, after: u64) -> Vec<(u64, Txn)> {
    let start = Instant::now();
    loop {
        match client.since(after, 1).unwrap() {
            Answer::Since { txns, .. } if !txns.is_empty() => return txns,
            _ => assert!(start.elapsed() < Duration::from_secs(10), "nothing published"),
        }
    }
}

#[test]
fn a_guest_on_a_share_follows_the_host_over_the_network() {
    let fs: Fs = MemoryFs::shared();
    let dir = plant(&fs);
    let (_, time) = clock(0);
    let host = host_of(open_at(&fs, &dir, 3, "a1b2", &time));
    assert!(host.on_share() && host.lease().is_some());
    // The session file says where the host is reached, with the key guests prove.
    let (n, file) = lease::current(&*fs, &dir).unwrap().unwrap();
    let file = file.unwrap();
    assert_eq!((n, file.client, file.session.as_str(), file.app.as_str()), (1, 3, "a1b2", "editor"));
    assert_eq!(file.address, format!("127.0.0.1:{}", host.port()));
    assert!(wire::Secret::from_hex(&file.key).is_some(), "a key of 32 bytes: {}", file.key);
    assert!(!fs.exists(&dir.join(LOCK_FILE)), "no lock of the operating system on a share");
    let program = Program::serve(host, Journal::open(fs.clone(), &dir, 3).unwrap());
    // The next program finds the host in its session file and joins it over the network.
    let (_, later) = clock(MINUTE);
    let guest = guest_of(open_at(&fs, &dir, 4, "c3d4", &later));
    assert!(guest.is_on_share());
    assert_eq!(guest.apply(&txn("rename_page")), Ok(1));
    assert_eq!(lines(&fs, &dir), [(1, "rename_page".to_string())], "on the share before the answer");
    let published = since(&guest, 0);
    assert_eq!(published, [(1, txn("rename_page"))], "the guest follows the host's journal");
    assert_eq!(guest.fold(), Ok(1));
    // The host closes: it hands the folder over, and the next program hosts at once.
    let (host, _journal) = program.end();
    drop(host);
    assert!(lease::current(&*fs, &dir).unwrap().unwrap().1.unwrap().released);
    let next = host_of(open_at(&fs, &dir, 4, "c3d4", &later));
    assert_eq!(next.lease().map(Held::n), Some(2));
}

#[test]
fn a_guest_that_does_not_hold_the_key_is_refused_and_nothing_reaches_the_host() {
    let fs: Fs = MemoryFs::shared();
    let dir = plant(&fs);
    let (_, time) = clock(0);
    let host = host_of(open_at(&fs, &dir, 3, "a1b2", &time));
    let mut file = lease::current(&*fs, &dir).unwrap().unwrap().1.unwrap();
    // An old copy of the session file, or a guess.
    file.key = wire::Secret::random().unwrap().to_hex();
    let stranger = Client::on_share(&*fs, &dir, &file).unwrap();
    let Err(Failed::OtherKey(why)) = stranger.apply(&txn("rename_page")) else { panic!("refused") };
    assert!(!why.is_empty());
    std::thread::sleep(Duration::from_millis(50));
    assert!(host.poll().is_empty(), "the host passes nothing on");
    // A program that speaks the protocol of one computer to it gets nothing either.
    let mut plain = std::net::TcpStream::connect(("127.0.0.1", host.port())).unwrap();
    std::io::Write::write_all(&mut plain, format!("{{\"v\":1,\"key\":\"{}\",\"request\":\"fold\"}}\n", file.key).as_bytes()).unwrap();
    drop(plain);
    std::thread::sleep(Duration::from_millis(50));
    assert!(host.poll().is_empty());
}

#[test]
fn a_guest_takes_over_after_the_heartbeat_stopped_and_the_old_host_rejoins_it() {
    let fs: Fs = MemoryFs::shared();
    let dir = plant(&fs);
    // The first host's computer goes to sleep at 0: its clock and heartbeat stop.
    let (a_time, a_clock) = clock(0);
    let a = host_of(open_at(&fs, &dir, 3, "a1b2", &a_clock));
    let mut a_journal = Journal::open(fs.clone(), &dir, 3).unwrap();
    assert_eq!(record(&a, &mut a_journal, &txn("first")), Confirmed::Applied(1));
    assert_eq!(record(&a, &mut a_journal, &txn("second")), Confirmed::Applied(2));
    // Within the lease another program joins.
    let (b_time, b_clock) = clock(MINUTE);
    assert!(matches!(open_at(&fs, &dir, 4, "c3d4", &b_clock), Opened::Guest(_)));
    // After it, the next program takes over with the next number and moves the old fence aside.
    b_time.store(3 * MINUTE, Ordering::SeqCst);
    let b = host_of(open_at(&fs, &dir, 4, "c3d4", &b_clock));
    assert_eq!(b.lease().map(Held::n), Some(2));
    assert_eq!(b.taken_over().map(|f| (f.n, f.client, f.session.clone())), Some((1, 3, "a1b2".to_string())));
    assert!(fs.is_dir(&dir.join(SAVE_DIR).join(STALE_DIR).join("1")));
    // It replays the old host's journal up to its last complete line and numbers after it.
    let pending = taken_over_lines(&*fs, &dir, &b).unwrap();
    assert_eq!(pending.max_seq(), 2);
    let mut b_journal = Journal::open(fs.clone(), &dir, 4).unwrap();
    b_journal.go_on_after(pending.max_seq());
    let program = Program::serve(b, b_journal);
    // A third program joins the new host.
    let (_, c_clock) = clock(3 * MINUTE);
    let c = guest_of(open_at(&fs, &dir, 5, "e5f6", &c_clock));
    assert_eq!(c.apply(&txn("third")), Ok(3));
    // The old host wakes: it has lost the lease, writes nothing more and confirms nothing.
    a_time.store(3 * MINUTE + 1_000, Ordering::SeqCst);
    assert!(matches!(a.confirm(), Err(LeaseError::Lost { by: 2 })));
    assert!(a.lost());
    assert_eq!(record(&a, &mut a_journal, &txn("late")), Confirmed::Unanswered);
    assert!(lines(&fs, &dir).iter().all(|(_, command)| command != "late"), "nothing written after the takeover");
    // It rejoins as a guest and sends its unconfirmed transaction again.
    drop(a);
    drop(a_journal);
    let a = guest_of(open_at(&fs, &dir, 3, "a1b2", &a_clock));
    assert_eq!(a.apply(&txn("late")), Ok(4));
    let (b, _) = program.end();
    assert_eq!(numbers(&*fs, &dir).unwrap(), [1, 2], "the old number stays taken until the new host cleans up");
    drop(b);
}

#[test]
fn the_heartbeat_renews_while_the_host_runs_and_a_lost_host_notices_it() {
    let fs: Fs = MemoryFs::shared();
    let dir = plant(&fs);
    let (a_time, a_clock) = clock(0);
    let a = host_of(open_at(&fs, &dir, 3, "a1b2", &a_clock));
    a.set_folded(9);
    // A host that does not edit: its heartbeat renews the lease all the same.
    a_time.store(MINUTE, Ordering::SeqCst);
    wait_for(|| lease::current(&*fs, &dir).unwrap().unwrap().1.is_some_and(|f| f.heartbeat == MINUTE && f.folded == 9));
    let (_, b_clock) = clock(2 * MINUTE + 1);
    assert!(matches!(open_at(&fs, &dir, 4, "c3d4", &b_clock), Opened::Guest(_)), "renewed: not taken over");
    // A takeover after the lease; the heartbeat of the old host finds the higher number.
    let (_, late) = clock(4 * MINUTE);
    let b = host_of(open_at(&fs, &dir, 4, "c3d4", &late));
    a_time.store(4 * MINUTE, Ordering::SeqCst);
    wait_for(|| a.lost());
    drop(a);
    assert!(!lease::current(&*fs, &dir).unwrap().unwrap().1.unwrap().released, "a lost host hands nothing over");
    drop(b);
}

#[test]
fn of_two_guests_that_take_over_at_once_one_hosts_and_the_other_joins_it() {
    for _ in 0..10 {
        let fs: Fs = MemoryFs::shared();
        let dir = plant(&fs);
        let (_, a_clock) = clock(0);
        let a = host_of(open_at(&fs, &dir, 3, "a1b2", &a_clock));
        let start = Arc::new(std::sync::Barrier::new(2));
        let racing: Vec<_> = [4u16, 5]
            .into_iter()
            .map(|client| {
                let (fs, dir, start) = (fs.clone(), dir.clone(), Arc::clone(&start));
                std::thread::spawn(move || {
                    let (_, late) = clock(3 * MINUTE);
                    start.wait();
                    open(fs, &dir, &me(client, "race"), &Options::loopback(), late, Arc::new(|| {})).unwrap()
                })
            })
            .collect();
        let opened: Vec<Opened> = racing.into_iter().map(|t| t.join().unwrap()).collect();
        let hosts: Vec<&Host> = opened.iter().filter_map(|o| if let Opened::Host(h) = o { Some(&**h) } else { None }).collect();
        assert_eq!(hosts.len(), 1, "one winner");
        assert_eq!(hosts[0].lease().map(Held::n), Some(2));
        let Some(Opened::Guest(loser)) = opened.iter().find(|o| matches!(o, Opened::Guest(_))) else { panic!("the other joins") };
        assert_eq!(loser.host.port, hosts[0].port(), "it joins the winner");
        drop(a);
    }
}

#[test]
fn a_folder_on_a_share_is_told_by_its_path_or_its_mount() {
    assert!(is_unc(Path::new(r"\\server\projects\plant")));
    assert!(is_unc(Path::new(r"\\?\UNC\server\projects\plant")));
    assert!(!is_unc(Path::new(r"\\?\C:\projects\plant")) && !is_unc(Path::new(r"C:\projects\plant")) && !is_unc(Path::new("/home/ann/plant")));
    let table = "/dev/sda1 / ext4 rw 0 0\n//nas/projects /mnt/projects cifs rw 0 0\nserver:/export /mnt/my\\040nfs nfs4 rw 0 0\n";
    assert!(remote_mount(table, Path::new("/mnt/projects/plant")));
    assert!(remote_mount(table, Path::new("/mnt/my nfs/plant")));
    assert!(!remote_mount(table, Path::new("/home/ann/plant")) && !remote_mount(table, Path::new("/mnt/projects2")));
    assert!(!on_share(&MemoryFs::new(), Path::new("/share/plant")), "nothing says so in memory");
}

#[test]
fn the_new_host_replays_the_lines_of_a_host_whose_program_still_holds_them() {
    let dir = std::env::temp_dir().join(format!("openecraft-share-live-{}", std::process::id()));
    let fs = crate::fsys::native();
    _ = fs.create_dir_all(&dir);
    // The old host still runs (asleep on another computer): its journal holds the lock of a live session.
    let mut old = Journal::open(fs.clone(), &dir, 3).unwrap();
    old.record(&txn("before the takeover")).unwrap();
    old.flush().unwrap();
    let session = old.session().to_string();
    assert!(replay::pending(&*fs, &dir).unwrap().is_empty(), "left to its program on one computer");
    let pending = replay::pending_taken_over(&*fs, &dir, Some((3, &session))).unwrap();
    assert_eq!(pending.max_seq(), 1, "the lease says who writes, not the lock");
    drop(old);
    _ = std::fs::remove_dir_all(&dir);
}

fn wait_for(done: impl Fn() -> bool) {
    let start = Instant::now();
    while !done() {
        assert!(start.elapsed() < Duration::from_secs(10), "waited in vain");
        std::thread::sleep(Duration::from_millis(5));
    }
}

#[test]
fn lines_the_old_host_writes_after_the_takeover_are_never_replayed() {
    let fs: Fs = MemoryFs::shared();
    let dir = plant(&fs);
    let mut a_journal = Journal::open(fs.clone(), &dir, 3).unwrap();
    let session = a_journal.session().to_string();
    let (_, a_clock) = clock(0);
    let a = host_of(open_at(&fs, &dir, 3, &session, &a_clock));
    assert_eq!(record(&a, &mut a_journal, &txn("before the sleep")), Confirmed::Applied(1));
    // Another program takes over after the lease and reads the old host's lines.
    let (_, b_clock) = clock(3 * MINUTE);
    let b = host_of(open_at(&fs, &dir, 4, "c3d4", &b_clock));
    assert_eq!(taken_over_lines(&*fs, &dir, &b).unwrap().max_seq(), 1);
    assert_eq!(journal::cut(&*fs, &dir, 3, &session), Some(1), "it records how far it read them");
    // The old host wakes and journals before it notices; then its program ends.
    a_journal.record(&txn("after the wake")).unwrap();
    a_journal.flush().unwrap();
    drop(a);
    drop(a_journal);
    let pending = replay::pending(&*fs, &dir).unwrap();
    assert_eq!(pending.max_seq(), 1, "the line after the takeover is not read");
    assert!(lines(&fs, &dir).iter().all(|(_, command)| command != "after the wake"));
    // Once a fold holds what was read, the segment goes; its cut stays.
    let segment = journal::segments(&*fs, &dir).unwrap().segments.into_iter().map(|s| s.name).find(|name| journal::segment_key(name).3 == session).unwrap();
    let written = fs.read(&dir.join(journal::DIR).join(&segment)).unwrap();
    journal::write_seq(&*fs, &dir, 1).unwrap();
    assert_eq!(replay::drop_replayed(&*fs, &dir, pending.segments(), 1), 1);
    assert_eq!(journal::cut(&*fs, &dir, 3, &session), Some(1));
    // The old host's program still runs (its lock is not seen across the share) and writes its segment again.
    fs.write(&dir.join(journal::DIR).join(&segment), &written).unwrap();
    assert_eq!(replay::pending(&*fs, &dir).unwrap().max_seq(), 0, "its lines after the cut are never read");
    drop(b);
}

#[test]
fn a_program_that_finds_the_folder_held_under_the_lock_joins_it_instead_of_leasing_it() {
    let dir = std::env::temp_dir().join(format!("openecraft-share-locked-{}", std::process::id()));
    _ = std::fs::remove_dir_all(&dir);
    let fs = crate::fsys::native();
    fs.create_dir_all(&dir).unwrap();
    // A program that took the folder as one of its computer (it did not tell it lies on a share).
    let locked = Host::start(fs.clone(), &dir, 3, "a1b2", 0, "editor", Arc::new(|| {})).unwrap().expect("hosts under the lock");
    let (_, now) = clock(crate::uuid::now_ms());
    let opened = open(fs.clone(), &dir, &me(4, "c3d4"), &Options::loopback(), now, Arc::new(|| {})).unwrap();
    let client = guest_of(opened);
    assert!(!client.is_on_share() && client.host.port == locked.port(), "it joins the program that holds the lock");
    assert!(lease::numbers(&*fs, &dir).unwrap().is_empty(), "no lease is taken beside the lock");
    drop(locked);
    _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn a_program_that_would_take_the_lock_joins_the_host_under_the_lease_instead() {
    let dir = std::env::temp_dir().join(format!("openecraft-share-leased-{}", std::process::id()));
    _ = std::fs::remove_dir_all(&dir);
    let fs = crate::fsys::native();
    fs.create_dir_all(&dir).unwrap();
    let (_, now) = clock(crate::uuid::now_ms());
    let leased = host_of(open(fs.clone(), &dir, &me(3, "a1b2"), &Options::loopback(), now, Arc::new(|| {})).unwrap());
    // A program that opens the folder as one of its computer (WSL, a mount it does not know).
    assert!(Host::start(fs.clone(), &dir, 4, "c3d4", 0, "editor", Arc::new(|| {})).unwrap().is_none(), "it does not host under the lock");
    assert!(!local::is_hosted(&*fs, &dir));
    let Ok(Join::Joined(client)) = Client::join(&*fs, &dir) else { panic!("joins the host under the lease") };
    assert!(client.is_on_share() && client.host.port == leased.port());
    drop(leased);
    _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn the_name_of_the_computer_comes_from_the_files_of_linux_when_the_environment_has_none() {
    let fs = MemoryFs::new();
    fs.create_dir_all(Path::new("/etc")).unwrap();
    fs.write(Path::new("/etc/hostname"), b"plant-pc\n").unwrap();
    assert_eq!(computer_of(|_| None, &fs), "plant-pc");
    assert_eq!(computer_of(|name| (name == "HOSTNAME").then(String::new), &fs), "plant-pc", "an empty name names nothing");
    assert_eq!(computer_of(|name| (name == "COMPUTERNAME").then(|| "PC-1".to_string()), &fs), "PC-1");
    assert_eq!(computer_of(|_| None, &MemoryFs::new()), "");
}

#[test]
fn the_new_host_folds_past_the_lines_it_took_over_while_the_old_hosts_program_still_holds_them() {
    let dir = std::env::temp_dir().join(format!("openecraft-share-cut-live-{}", std::process::id()));
    _ = std::fs::remove_dir_all(&dir);
    let fs = crate::fsys::native();
    fs.create_dir_all(&dir).unwrap();
    let mut old = Journal::open(fs.clone(), &dir, 3).unwrap();
    let session = old.session().to_string();
    let (_, asleep) = clock(crate::uuid::now_ms());
    let a = host_of(open(fs.clone(), &dir, &me(3, &session), &Options::loopback(), asleep, Arc::new(|| {})).unwrap());
    assert_eq!(record(&a, &mut old, &txn("before the sleep")), Confirmed::Applied(1));
    let (_, later) = clock(crate::uuid::now_ms() + 10 * MINUTE);
    let b = host_of(open(fs.clone(), &dir, &me(4, "c3d4"), &Options::loopback(), later, Arc::new(|| {})).unwrap());
    assert_eq!(journal::live_floor(&*fs, &dir, Some((4, "c3d4"))), Some(1), "before the takeover the line is the old host's to fold");
    assert_eq!(taken_over_lines(&*fs, &dir, &b).unwrap().max_seq(), 1);
    assert_eq!(journal::live_floor(&*fs, &dir, Some((4, "c3d4"))), None, "the new host folds what it read");
    drop(b);
    drop(a);
    drop(old);
    _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn a_machine_without_the_key_holds_only_a_few_connections_of_the_host() {
    let fs: Fs = MemoryFs::shared();
    let dir = plant(&fs);
    let (_, a_clock) = clock(0);
    let host = host_of(open_at(&fs, &dir, 3, "a1b2", &a_clock));
    // Connections that never prove the key, opened again as each is closed.
    let flood: Vec<std::net::TcpStream> = (0..40).filter_map(|_| std::net::TcpStream::connect(("127.0.0.1", host.port())).ok()).collect();
    let start = Instant::now();
    while host.connections() < local::HANDSHAKES_PER_ADDRESS && start.elapsed() < Duration::from_secs(10) {
        std::thread::sleep(Duration::from_millis(5));
    }
    std::thread::sleep(Duration::from_millis(200));
    assert_eq!(host.connections(), local::HANDSHAKES_PER_ADDRESS, "the rest stays for the guests of other computers");
    drop(flood);
    wait_for(|| host.connections() == 0);
    let file = lease::current(&*fs, &dir).unwrap().unwrap().1.unwrap();
    let guest = Client::on_share(&*fs, &dir, &file).unwrap();
    assert!(matches!(guest.since(0, 0), Ok(Answer::Gap { .. })), "a guest with the key is served again");
}

#[test]
fn a_guest_that_cannot_write_to_the_folder_follows_the_host_but_changes_nothing() {
    let fs: Fs = MemoryFs::shared();
    let dir = plant(&fs);
    let (_, time) = clock(0);
    let program = Program::serve(host_of(open_at(&fs, &dir, 3, "a1b2", &time)), Journal::open(fs.clone(), &dir, 3).unwrap());
    let file = lease::current(&*fs, &dir).unwrap().unwrap().1.unwrap();
    // Who may only read the share reads the key too, but writes no admission into the folder.
    let reader = Client::on_share_at(&file, "", None).unwrap();
    assert!(matches!(reader.since(0, 0), Ok(Answer::Gap { .. })), "it follows the host");
    assert!(matches!(reader.apply(&txn("delete_page")), Err(Failed::NotAdmitted(_))));
    assert_eq!(reader.fold(), Ok(0), "a fold writes only what the host journaled: it needs no admission");
    // A guest that can write leaves the hash of its secret in the folder, never the secret.
    let writer = Client::on_share(&*fs, &dir, &file).unwrap();
    let admissions = fs.list(&guests_dir(&dir, 1)).unwrap();
    assert_eq!(admissions.len(), 1);
    let held = String::from_utf8(fs.read(&admissions[0].path).unwrap()).unwrap();
    assert_eq!(writer.apply(&txn("rename_page")), Ok(1));
    assert_eq!(writer.fold(), Ok(1));
    // What the reader finds in the folder lets it in no more: the hash is no secret.
    let copied = Admission { id: admissions[0].name.clone(), secret: wire::Secret::from_hex(&held).unwrap() };
    let forged = Client::on_share_at(&file, "", Some(copied)).unwrap();
    assert!(matches!(forged.apply(&txn("delete_page")), Err(Failed::NotAdmitted(_))));
    let named = Admission { id: "../../plant".into(), secret: wire::Secret::random().unwrap() };
    assert!(matches!(Client::on_share_at(&file, "", Some(named)).unwrap().apply(&txn("delete_page")), Err(Failed::NotAdmitted(_))));
    let (host, _journal) = program.end();
    assert_eq!(lines(&fs, &dir), [(1, "rename_page".to_string())], "only the guest that could write changed the project");
    drop(host);
    // A host that handed the folder over leaves no key behind, and nobody joins it.
    let released = lease::current(&*fs, &dir).unwrap().unwrap().1.unwrap();
    assert!(released.released && released.key.is_empty());
    assert!(Client::on_share(&*fs, &dir, &released).is_none());
    assert!(Client::on_share_at(&SessionFile { key: file.key.clone(), ..released }, "", None).is_none());
}

#[test]
fn slow_handshakes_of_a_machine_without_the_key_do_not_keep_a_guest_out() {
    use std::io::Write;
    let fs: Fs = MemoryFs::shared();
    let dir = plant(&fs);
    let (_, time) = clock(0);
    let program = Program::serve(host_of(open_at(&fs, &dir, 3, "a1b2", &time)), Journal::open(fs.clone(), &dir, 3).unwrap());
    let file = lease::current(&*fs, &dir).unwrap().unwrap().1.unwrap();
    let writer = Client::on_share(&*fs, &dir, &file).unwrap();
    let port: u16 = file.address.rsplit_once(':').unwrap().1.parse().unwrap();
    // Peers that open the handshake and then wait, as many as the host ever counts (of one
    // address: it closes those beyond its share at once).
    let slow: Vec<std::net::TcpStream> = (0..local::MAX_HANDSHAKES)
        .filter_map(|_| {
            let mut peer = std::net::TcpStream::connect(("127.0.0.1", port)).ok()?;
            _ = peer.write_all(wire::MAGIC);
            Some(peer)
        })
        .collect();
    assert_eq!(slow.len(), local::MAX_HANDSHAKES);
    std::thread::sleep(Duration::from_millis(100));
    assert_eq!(writer.apply(&txn("rename_page")), Ok(1), "the guest's handshake is served, not refused");
    assert!(matches!(writer.since(0, 1), Ok(Answer::Since { .. })), "and it follows the host");
    drop(slow);
    let (host, _journal) = program.end();
    drop(host);
}

#[test]
fn a_program_keeps_its_admission_for_the_joins_of_one_session_and_a_removed_one_admits_no_more() {
    let fs: Fs = MemoryFs::shared();
    let dir = plant(&fs);
    let (_, time) = clock(0);
    let host = host_of(open_at(&fs, &dir, 3, "a1b2", &time));
    let file = lease::current(&*fs, &dir).unwrap().unwrap().1.unwrap();
    for _ in 0..3 {
        assert!(Client::on_share(&*fs, &dir, &file).is_some());
    }
    let admissions = fs.list(&guests_dir(&dir, 1)).unwrap();
    assert_eq!(admissions.len(), 1, "one admission for the joins of one session");
    // The host reads an admission again after a moment: one removed from the folder admits no more.
    let admission = Admission::write_in(&*fs, &guests_dir(&dir, 1)).unwrap();
    let admit = Admit { ttl: Duration::ZERO, ..Admit::new(fs.clone(), &dir, 1) };
    assert_eq!(admit.admits(&admission.token()), Some(true));
    fs.remove_file(&guests_dir(&dir, 1).join(&admission.id)).unwrap();
    assert_eq!(admit.admits(&admission.token()), Some(false), "revoked at once, not at the next host");
    drop(host);
}

/// A share whose reads fail while `failing` is set, other than with `NotFound` (a reconnect of SMB).
#[derive(Debug)]
struct Hiccup {
    fs: Arc<MemoryFs>,
    failing: AtomicBool,
}

impl FileSystem for Hiccup {
    fn read(&self, path: &Path) -> io::Result<Vec<u8>> {
        if self.failing.load(Ordering::SeqCst) {
            return Err(io::Error::new(io::ErrorKind::TimedOut, "the share does not answer"));
        }
        self.fs.read(path)
    }
    fn write(&self, path: &Path, bytes: &[u8]) -> io::Result<()> {
        self.fs.write(path, bytes)
    }
    fn create_new(&self, path: &Path, bytes: &[u8]) -> io::Result<()> {
        self.fs.create_new(path, bytes)
    }
    fn rename(&self, from: &Path, to: &Path) -> io::Result<()> {
        self.fs.rename(from, to)
    }
    fn remove_file(&self, path: &Path) -> io::Result<()> {
        self.fs.remove_file(path)
    }
    fn remove_dir(&self, path: &Path) -> io::Result<()> {
        self.fs.remove_dir(path)
    }
    fn create_dir_all(&self, path: &Path) -> io::Result<()> {
        self.fs.create_dir_all(path)
    }
    fn list(&self, dir: &Path) -> io::Result<Vec<crate::fsys::Entry>> {
        self.fs.list(dir)
    }
    fn stat(&self, path: &Path) -> io::Result<crate::fsys::Stat> {
        self.fs.stat(path)
    }
    fn flush(&self, path: &Path) -> io::Result<()> {
        self.fs.flush(path)
    }
    fn canonicalize(&self, path: &Path) -> io::Result<PathBuf> {
        self.fs.canonicalize(path)
    }
}

#[test]
fn an_admission_the_share_cannot_read_for_a_moment_is_not_taken_for_a_removed_one() {
    let memory = MemoryFs::shared();
    let hiccup = Arc::new(Hiccup { fs: Arc::clone(&memory), failing: AtomicBool::new(false) });
    let fs: Fs = hiccup.clone();
    let dir = plant(&fs);
    let admission = Admission::write_in(&*fs, &guests_dir(&dir, 1)).unwrap();
    let admit = Admit { ttl: Duration::ZERO, ..Admit::new(fs.clone(), &dir, 1) };
    assert_eq!(admit.admits(&admission.token()), Some(true));
    hiccup.failing.store(true, Ordering::SeqCst);
    assert_eq!(admit.admits(&admission.token()), Some(true), "what the host read before holds while the share does not answer");
    hiccup.failing.store(false, Ordering::SeqCst);
    memory.remove_file(&guests_dir(&dir, 1).join(&admission.id)).unwrap();
    assert_eq!(admit.admits(&admission.token()), Some(false), "one removed admits no more");
}

#[test]
fn connections_of_one_address_that_reconnect_fast_take_few_places_of_the_listener() {
    use std::io::Write;
    let fs: Fs = MemoryFs::shared();
    let dir = plant(&fs);
    let (_, time) = clock(0);
    let host = host_of(open_at(&fs, &dir, 3, "a1b2", &time));
    let file = lease::current(&*fs, &dir).unwrap().unwrap().1.unwrap();
    let port: u16 = file.address.rsplit_once(':').unwrap().1.parse().unwrap();
    let stop = Arc::new(AtomicBool::new(false));
    // A machine without the key opens connections as fast as it can and keeps them open.
    let flooding: Vec<JoinHandle<()>> = (0..4)
        .map(|_| {
            let stop = Arc::clone(&stop);
            std::thread::spawn(move || {
                let mut open = Vec::new();
                while !stop.load(Ordering::SeqCst) && open.len() < 1500 {
                    if let Ok(mut peer) = std::net::TcpStream::connect(("127.0.0.1", port)) {
                        _ = peer.write_all(wire::MAGIC);
                        open.push(peer);
                    }
                }
                while !stop.load(Ordering::SeqCst) {
                    std::thread::sleep(Duration::from_millis(5));
                }
            })
        })
        .collect();
    let start = Instant::now();
    let mut most = 0;
    while start.elapsed() < Duration::from_millis(1500) {
        most = most.max(host.connections());
        std::thread::sleep(Duration::from_millis(1));
    }
    stop.store(true, Ordering::SeqCst);
    flooding.into_iter().for_each(|t| t.join().unwrap());
    assert!(most <= 2 * local::HANDSHAKES_PER_ADDRESS, "one address held {most} places of the listener");
    drop(host);
}

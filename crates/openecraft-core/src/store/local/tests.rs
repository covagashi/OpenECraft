use super::*;
use crate::engine::journal::Line;
use crate::engine::{ClientId, Origin};
use crate::fsys::Native;

fn folder(tag: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("openecraft-local-{tag}-{}", std::process::id()));
    _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

fn host(dir: &Path) -> Host {
    Host::start(crate::fsys::native(), dir, 3, "a1b2", 0, "editor", Arc::new(|| {})).unwrap().expect("nobody hosts it")
}

/// Answers the requests of `host` on another thread by `answer`, until `n` are answered.
fn answering(host: Host, n: usize, answer: impl Fn(&Request) -> Answer + Send + 'static) -> JoinHandle<(Host, Vec<Request>)> {
    std::thread::spawn(move || {
        let mut seen = Vec::new();
        while seen.len() < n {
            for incoming in host.poll() {
                let a = answer(&incoming.request);
                seen.push(incoming.request.clone());
                incoming.answer(a);
            }
            std::thread::sleep(Duration::from_millis(5));
        }
        (host, seen)
    })
}

#[test]
fn the_first_program_hosts_and_the_next_joins_it() {
    let dir = folder("join");
    assert!(matches!(Client::join(&Native, &dir), Ok(Join::Alone)), "nobody hosts it yet");
    let first = host(&dir);
    assert!(is_hosted(&Native, &dir));
    assert!(Host::start(crate::fsys::native(), &dir, 4, "c3d4", 0, "editor", Arc::new(|| {})).unwrap().is_none(), "a second program does not host");
    let Ok(Join::Joined(client)) = Client::join(&Native, &dir) else { panic!("joins the host") };
    assert_eq!((client.host.port, client.host.client, client.host.session.as_str()), (first.port(), 3, "a1b2"));
    let txn = Txn::new(ClientId(3), Origin::Cli, "rename_page", 7, Vec::new());
    let serving = answering(first, 3, |r| match r {
        Request::Fold => Answer::Folded { seq: 41 },
        Request::Apply(t) if t.command == "rename_page" => Answer::Applied { seq: 42 },
        Request::Apply(_) => Answer::Refused("stale".into()),
        Request::Since { .. } => unreachable!("answered by the listener"),
    });
    assert_eq!(client.fold(), Ok(41));
    assert_eq!(client.apply(&txn), Ok(42));
    let other = Txn { command: "other".into(), ..txn.clone() };
    assert!(client.apply(&other).unwrap_err().to_string().contains("stale"));
    let (first, seen) = serving.join().unwrap();
    assert_eq!(seen, [Request::Fold, Request::Apply(txn), Request::Apply(other)], "the transaction arrives as it was sent");
    drop(first);
    assert!(!is_hosted(&Native, &dir) && !dir.join(SESSION_DIR).join(LOCAL_FILE).exists(), "the lock and the session file go with the host");
    assert!(matches!(Client::join(&Native, &dir), Ok(Join::Alone)));
    _ = std::fs::remove_dir_all(dir);
}

#[test]
fn a_request_without_the_key_is_refused() {
    let dir = folder("key");
    let first = host(&dir);
    let Ok(Join::Joined(mut client)) = Client::join(&Native, &dir) else { panic!("joins the host") };
    client.via = Via::Local { secret: share::wire::Secret::random().unwrap(), admission: None };
    assert!(matches!(client.fold(), Err(Failed::Refused(why)) if why.contains("key")));
    assert!(first.poll().is_empty(), "the host never sees it");
    // A program that speaks lines of JSON with the key (the protocol before) gets nothing either.
    let announced: Announcement = serde_json::from_slice(&std::fs::read(dir.join(SESSION_DIR).join(LOCAL_FILE)).unwrap()).unwrap();
    let mut plain = TcpStream::connect(("127.0.0.1", first.port())).unwrap();
    std::io::Write::write_all(&mut plain, format!("{{\"v\":1,\"key\":\"{}\",\"request\":\"fold\"}}\n", announced.key).as_bytes()).unwrap();
    drop(plain);
    std::thread::sleep(Duration::from_millis(50));
    assert!(first.poll().is_empty());
    drop(first);
    // A host that is gone does not answer.
    assert!(matches!(client.fold(), Err(Failed::Unanswered(_))));
    _ = std::fs::remove_dir_all(dir);
}

#[test]
fn a_commit_waits_for_the_fold_of_the_host_and_is_refused_while_transactions_wait() {
    let dir = folder("commit");
    assert_eq!(fold_before_commit(&Native, &dir), Ok(0), "no journal: nothing waits");
    // A program killed before its fold left a line.
    let txn = Txn::new(ClientId(1), Origin::Editor, "rename_page", 0, Vec::new());
    std::fs::create_dir_all(dir.join(journal::DIR)).unwrap();
    std::fs::write(dir.join(journal::DIR).join("1-2026-12-03-dead.jsonl"), Line::at(5, 1, "dead", &txn, 0).to_json()).unwrap();
    let refused = fold_before_commit(&Native, &dir).unwrap_err();
    assert!(refused.contains("ended before"), "{refused}");
    // A host folds on request: the journal holds nothing after its fold.
    let first = host(&dir);
    let folder = dir.clone();
    let serving = answering(first, 1, move |_| {
        journal::write_seq(&Native, &folder, 5).unwrap();
        std::fs::remove_file(folder.join(journal::DIR).join("1-2026-12-03-dead.jsonl")).unwrap();
        Answer::Folded { seq: 5 }
    });
    assert_eq!(fold_before_commit(&Native, &dir), Ok(5));
    let (first, _) = serving.join().unwrap();
    // A host that does not answer while a line waits: refused with why.
    std::fs::write(dir.join(journal::DIR).join("1-2026-12-03-dead.jsonl"), Line::at(6, 1, "dead", &txn, 0).to_json()).unwrap();
    let serving = answering(first, 1, |_| Answer::Refused("disk full".into()));
    let refused = fold_before_commit(&Native, &dir).unwrap_err();
    assert!(refused.contains("disk full"), "{refused}");
    drop(serving.join().unwrap());
    _ = std::fs::remove_dir_all(dir);
}

#[test]
fn a_request_not_taken_in_time_is_withdrawn_and_one_taken_is_answered_however_long_it_takes() {
    let dir = folder("withdrawn");
    let wait = Duration::from_millis(200);
    let first = Host::start_waiting(crate::fsys::native(), &dir, 3, "a1b2", 0, "editor", Arc::new(|| {}), wait).unwrap().unwrap();
    let Ok(Join::Joined(client)) = Client::join(&Native, &dir) else { panic!("joins the host") };
    // Nobody takes it: the client hears that the host does not answer, and the host must not do it.
    assert!(matches!(client.fold(), Err(Failed::Unanswered(_))));
    let late = first.poll();
    assert_eq!(late.len(), 1);
    assert!(late[0].reply.withdrawn() && !late[0].reply.take(), "withdrawn: never done");
    drop(late);
    // Taken in time and answered after the wait: the client gets the answer.
    let txn = Txn::new(ClientId(3), Origin::Cli, "rename_page", 7, Vec::new());
    let serving = std::thread::spawn(move || loop {
        if let Some(incoming) = first.poll().pop() {
            assert!(incoming.reply.take());
            std::thread::sleep(wait * 3);
            assert!(!incoming.reply.withdrawn());
            incoming.answer(Answer::Applied { seq: 9 });
            return first;
        }
        std::thread::sleep(Duration::from_millis(5));
    });
    assert_eq!(client.apply(&txn), Ok(9));
    drop(serving.join().unwrap());
    _ = std::fs::remove_dir_all(dir);
}

#[test]
fn a_host_counts_the_requests_of_guests_of_this_program_it_has_not_answered() {
    let dir = folder("awaited");
    let first = host(&dir);
    let Ok(Join::Joined(client)) = Client::join(&Native, &dir) else { panic!("joins the host") };
    assert_eq!(client.host.pid, std::process::id());
    assert_eq!(first.awaited(), 0);
    let (a, b) = (Awaited::new(&client.awaited_name()), Awaited::new(&client.awaited_name()));
    let elsewhere = Awaited::new("another host");
    assert_eq!(first.awaited(), 2);
    drop(a);
    assert_eq!(first.awaited(), 1);
    drop((b, elsewhere));
    assert_eq!(first.awaited(), 0);
    drop(first);
    _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn a_host_of_a_computer_with_no_name_is_never_taken_for_one_of_this_program() {
    let secret = share::wire::Secret::random().unwrap();
    let file = SessionFile { key: secret.to_hex(), address: "10.0.0.7:40123".into(), pid: std::process::id(), ..SessionFile::default() };
    // Neither computer knows its name: the same process number says nothing.
    assert_eq!(Client::on_share_at(&file, "", None).unwrap().host.pid, 0);
    let named = SessionFile { computer: "PC-1".into(), ..file };
    assert_eq!(Client::on_share_at(&named, "pc-1", None).unwrap().host.pid, std::process::id());
    assert_eq!(Client::on_share_at(&named, "pc-2", None).unwrap().host.pid, 0);
}

#[test]
fn the_listener_serves_a_bounded_number_of_connections_at_once() {
    let dir = folder("flood");
    let first = host(&dir);
    // Connections that never send anything (a port scanner, a stuck program).
    let flood: Vec<TcpStream> = (0..MAX_CONNECTIONS + 40).filter_map(|_| TcpStream::connect(("127.0.0.1", first.port())).ok()).collect();
    let start = Instant::now();
    while first.connections() < MAX_CONNECTIONS && start.elapsed() < Duration::from_secs(10) {
        std::thread::sleep(Duration::from_millis(5));
    }
    std::thread::sleep(Duration::from_millis(100));
    assert_eq!(first.connections(), MAX_CONNECTIONS, "one thread each, up to the bound");
    drop(flood);
    let start = Instant::now();
    while first.connections() > 0 {
        assert!(start.elapsed() < Duration::from_secs(10), "the threads end with their connections");
        std::thread::sleep(Duration::from_millis(5));
    }
    drop(first);
    _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn the_debug_form_of_a_client_on_a_share_hides_the_key_of_its_host() {
    let secret = share::wire::Secret::random().unwrap();
    let file = SessionFile { key: secret.to_hex(), address: "10.0.0.7:40123".into(), computer: "PC-1".into(), ..SessionFile::default() };
    let client = Client::on_share_at(&file, "pc-2", None).unwrap();
    let shown = format!("{:?}", client.host);
    assert!(!shown.contains(&secret.to_hex()) && shown.contains("40123"), "{shown}");
}

#[test]
fn a_program_that_listens_at_the_port_of_the_host_without_its_key_gets_nothing_and_is_not_believed() {
    let dir = folder("impostor");
    let first = host(&dir);
    let Ok(Join::Joined(client)) = Client::join(&Native, &dir) else { panic!("joins the host") };
    let key = serde_json::from_slice::<Announcement>(&std::fs::read(dir.join(SESSION_DIR).join(LOCAL_FILE)).unwrap()).unwrap().key;
    // Another user of the computer takes the port (the host is gone, or of another computer
    // whose lock a share shows): it reads what comes and answers as the host would.
    drop(first);
    let Ok(listener) = TcpListener::bind((Ipv4Addr::LOCALHOST, client.host.port)) else { return };
    let impostor = std::thread::spawn(move || {
        let (mut stream, _) = listener.accept().unwrap();
        stream.set_read_timeout(Some(Duration::from_secs(2))).unwrap();
        let mut seen = vec![0u8; 4096];
        let n = std::io::Read::read(&mut stream, &mut seen).unwrap_or(0);
        _ = std::io::Write::write_all(&mut stream, b"{\"folded\":{\"seq\":99}}\n");
        _ = std::io::Write::write_all(&mut stream, &[0u8; 64]);
        seen.truncate(n);
        seen
    });
    assert!(client.fold().is_err(), "an answer that does not prove the key is not believed");
    let seen = impostor.join().unwrap();
    assert!(!seen.is_empty() && !seen.windows(key.len()).any(|w| w == key.as_bytes()), "the key never crosses the connection");
    _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn the_session_file_of_another_computer_is_not_joined_on_this_one() {
    let secret = share::wire::Secret::random().unwrap();
    let file = |computer: &str| Announcement { v: VERSION, port: 40123, key: secret.to_hex(), client: 3, session: "a1b2".into(), app: "editor".into(), pid: 7, computer: computer.into() };
    assert!(Client::local(file("PC-1"), "pc-1").is_ok());
    assert!(Client::local(file("PC-2"), "pc-1").is_err(), "its port is on that computer: this one would ask whoever listens at it here");
    assert!(Client::local(file(""), "pc-1").is_err());
    assert!(Client::local(file(""), "").is_ok(), "a computer without a name (macOS) joins its own hosts");
    // The session file of an older program: its key is not one of this version.
    assert!(Client::local(Announcement { key: "0123456789abcdef0123456789abcdef".into(), ..file("PC-1") }, "pc-1").is_err());
}

#[test]
fn connections_that_have_not_proved_the_key_take_a_bounded_share_of_the_listener() {
    let handshakes: Handshakes = Arc::default();
    let address = |n: u8| IpAddr::V4(Ipv4Addr::new(10, 0, 0, n));
    let cut: Arc<Mutex<Vec<(u8, usize)>>> = Arc::default();
    let start = |n: u8, i: usize| {
        let cut = Arc::clone(&cut);
        Shaking::start(&handshakes, address(n), move || cut.lock().unwrap().push((n, i)))
    };
    let first: Vec<Shaking> = (0..HANDSHAKES_PER_ADDRESS).map(|i| start(1, i)).collect();
    assert!(cut.lock().unwrap().is_empty());
    // A new one of an address that holds its share cuts off that address's oldest.
    let newest = start(1, 99);
    assert_eq!(*cut.lock().unwrap(), [(1, 0)], "one address holds no more, and the newest stays");
    // When all of them hold the rest, a new one cuts off the oldest of all.
    let others: Vec<Shaking> = (2..).take(MAX_HANDSHAKES / HANDSHAKES_PER_ADDRESS - 1).flat_map(|n| (0..HANDSHAKES_PER_ADDRESS).map(move |i| (n, i))).map(|(n, i)| start(n, i)).collect();
    assert_eq!(cut.lock().unwrap().len(), 1);
    assert_eq!(handshakes.lock().unwrap().shaking.len(), MAX_HANDSHAKES);
    let guest = start(200, 0);
    assert_eq!(cut.lock().unwrap()[1], (1, 1), "the slowest gives way to a guest, which is not refused");
    assert_eq!(handshakes.lock().unwrap().shaking.len(), MAX_HANDSHAKES);
    const { assert!(MAX_HANDSHAKES < MAX_CONNECTIONS) };
    drop((first, newest, others, guest));
    assert!(handshakes.lock().unwrap().shaking.is_empty(), "a handshake that ended counts no more");
}

#[test]
fn a_program_of_this_computer_that_wrote_no_admission_cannot_change_the_project() {
    let dir = folder("admission");
    let first = host(&dir);
    let serving = answering(first, 2, |request| match request {
        Request::Apply(_) => Answer::Applied { seq: 1 },
        _ => Answer::Folded { seq: 0 },
    });
    let Ok(Join::Joined(admitted)) = Client::join(&Native, &dir) else { panic!("joins the host") };
    let txn = Txn::new(ClientId(3), Origin::Cli, "rename", 7, Vec::new());
    // A user who may only read the folder reads the key of its session file too.
    let reader = Client::local(admitted.host.clone(), &share::computer()).unwrap();
    assert!(matches!(reader.apply(&txn), Err(Failed::NotAdmitted(_))));
    assert_eq!(reader.fold(), Ok(0), "a fold writes only what the host journaled");
    assert_eq!(admitted.apply(&txn), Ok(1));
    let (first, seen) = serving.join().unwrap();
    assert_eq!(seen.iter().filter(|r| matches!(r, Request::Apply(_))).count(), 1, "the reader's transaction never reaches the host: {seen:?}");
    drop(first);
    _ = std::fs::remove_dir_all(dir);
}

use super::*;
use crate::engine::{ClientId, Origin};
use crate::store::layout;
use crate::store::local::{Host, Join, Request};
use std::sync::atomic::AtomicUsize;
use std::time::Instant;

fn project_folder(tag: &str) -> (PathBuf, PathBuf) {
    let dir = std::env::temp_dir().join(format!("openecraft-guest-{tag}-{}", std::process::id()));
    _ = std::fs::remove_dir_all(&dir);
    ProjectFolder::create(&dir.join("plant"), &crate::sample::demo_project()).unwrap();
    let manifest = std::fs::read_dir(dir.join("plant")).unwrap().flatten().map(|e| e.path()).find(|p| layout::is_manifest(p)).unwrap();
    (dir, manifest)
}

fn txn(command: &str) -> Txn {
    Txn::new(ClientId(3), Origin::Editor, command, 7, Vec::new())
}

/// The events of `guest` until `done` holds of them, at most 20 s.
fn events_until(guest: &Guest, done: impl Fn(&[Event]) -> bool) -> Vec<Event> {
    let start = Instant::now();
    let mut seen = Vec::new();
    while !done(&seen) {
        assert!(start.elapsed() < Duration::from_secs(20), "waited in vain, saw {seen:?}");
        seen.extend(guest.events());
        std::thread::sleep(Duration::from_millis(5));
    }
    seen
}

#[test]
fn a_guest_reads_the_files_sends_its_transactions_and_follows_those_the_host_publishes() {
    let (dir, manifest) = project_folder("follow");
    let folder = manifest.parent().unwrap().to_path_buf();
    let host = Host::start(crate::fsys::native(), &folder, 3, "a1b2", 10, "editor", Arc::new(|| {})).unwrap().unwrap();
    let Ok(Join::Joined(client)) = Client::join(&crate::fsys::Native, &folder) else { panic!("joins the host") };
    let woken = Arc::new(AtomicUsize::new(0));
    let counted = Arc::clone(&woken);
    let guest = Guest::start(client, &manifest, vec![(1, txn("resent"))], Arc::new(move || _ = counted.fetch_add(1, Ordering::SeqCst))).unwrap();
    // The host answers on its thread: the resent transaction, a fold, then refuses "stale" ones.
    let stop = Arc::new(AtomicBool::new(false));
    let ended = Arc::clone(&stop);
    let answering = std::thread::spawn(move || {
        let (mut applied, mut own) = (10, false);
        while !ended.load(Ordering::SeqCst) {
            for incoming in host.poll() {
                let answer = match &incoming.request {
                    Request::Fold => {
                        let folded = Answer::Folded { seq: applied };
                        // A change of the host after the fold: the guest follows it.
                        if !std::mem::replace(&mut own, true) {
                            applied += 1;
                            host.publish(applied, &txn("own"));
                        }
                        folded
                    }
                    Request::Apply(t) if t.command == "stale" => Answer::Refused("changed meanwhile".into()),
                    Request::Apply(t) => {
                        applied += 1;
                        host.publish(applied, t);
                        Answer::Applied { seq: applied }
                    }
                    Request::Since { .. } => unreachable!("answered by the listener"),
                };
                incoming.answer(answer);
            }
            std::thread::sleep(Duration::from_millis(5));
        }
        host
    });
    let seen = events_until(&guest, |e| e.iter().any(|e| matches!(e, Event::Reload { .. })) && e.iter().any(|e| matches!(e, Event::Txn { txn, .. } if txn.command == "own")) && e.iter().any(|e| matches!(e, Event::Applied { .. })));
    assert!(seen.iter().any(|e| matches!(e, Event::Applied { id: 1, seq } if *seq > 10)), "the resent transaction first: {seen:?}");
    assert!(seen.iter().any(|e| matches!(e, Event::Reload { seq, project } if *seq >= 10 && !project.pages.is_empty())), "{seen:?}");
    assert!(seen.iter().any(|e| matches!(e, Event::Txn { txn, .. } if txn.command == "own")), "the guest follows what the host journaled after the files it read: {seen:?}");
    // A refused transaction drops those sent after it, and the files are read again.
    guest.send(2, txn("stale"));
    guest.send(3, txn("after it"));
    let seen = events_until(&guest, |e| e.iter().any(|e| matches!(e, Event::Reload { .. })));
    let refused: Vec<&Vec<u64>> = seen.iter().filter_map(|e| if let Event::Refused { ids, why } = e { assert!(why.contains("changed meanwhile")); Some(ids) } else { None }).collect();
    assert!(refused == [&vec![2, 3]] || refused == [&vec![2]], "{seen:?}");
    assert!(woken.load(Ordering::SeqCst) > 0, "the program is woken for the events");
    // The host goes: the guest hears it.
    stop.store(true, Ordering::SeqCst);
    drop(answering.join().unwrap());
    let seen = events_until(&guest, |e| e.iter().any(|e| matches!(e, Event::Gone(_))));
    assert!(!seen.is_empty());
    drop(guest);
    _ = std::fs::remove_dir_all(dir);
}

#[test]
fn a_change_of_whole_fields_or_a_guest_too_far_behind_reads_the_files() {
    let (dir, manifest) = project_folder("gap");
    let folder = manifest.parent().unwrap().to_path_buf();
    let host = Host::start(crate::fsys::native(), &folder, 3, "a1b2", 4, "editor", Arc::new(|| {})).unwrap().unwrap();
    let Ok(Join::Joined(client)) = Client::join(&crate::fsys::Native, &folder) else { panic!("joins the host") };
    // Another epoch, or a number before what the host keeps: the files.
    assert!(matches!(client.since(4, 0), Ok(Answer::Gap { epoch: 1, floor: 4 })));
    assert!(matches!(client.since(3, 1), Ok(Answer::Gap { epoch: 1, floor: 4 })));
    host.publish(5, &txn("typed"));
    assert!(matches!(client.since(4, 1), Ok(Answer::Since { epoch: 1, txns }) if txns.len() == 1 && txns[0].0 == 5));
    assert!(host.has_guests());
    // Nothing new: answered after a moment, empty.
    assert!(matches!(client.since(5, 1), Ok(Answer::Since { txns, .. }) if txns.is_empty()));
    let whole = Txn::new(ClientId(3), Origin::Editor, "rebase", 7, vec![crate::engine::Op::ReplaceProject]);
    host.publish(6, &whole);
    assert!(matches!(client.since(5, 1), Ok(Answer::Gap { epoch: 2, floor: 6 })), "a change without its values in the journal");
    drop(host);
    _ = std::fs::remove_dir_all(dir);
}

#[test]
fn a_guest_whose_host_on_a_share_went_without_a_word_hears_it_soon_and_closes_at_once() {
    use crate::store::lease::SessionFile;
    use crate::store::local::Client;
    use crate::store::share::wire;
    let (dir, manifest) = project_folder("silent");
    // A host that proves the key and then says nothing more: its computer went to sleep, and
    // over a network no reset comes.
    let secret = wire::Secret::random().unwrap();
    let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    let port = listener.local_addr().unwrap().port();
    let key = secret.clone();
    std::thread::spawn(move || {
        let mut held = Vec::new();
        for stream in listener.incoming().flatten() {
            held.extend(wire::accept(stream, &key).ok());
        }
    });
    let file = SessionFile { key: secret.to_hex(), address: format!("127.0.0.1:{port}"), ..SessionFile::default() };
    let client = Client::on_share_at(&file, "", None).unwrap();
    let start = Instant::now();
    let guest = Guest::start(client, &manifest, vec![(1, txn("sent before the sleep"))], Arc::new(|| {})).unwrap();
    events_until(&guest, |seen| seen.iter().any(|e| matches!(e, Event::Gone(_))));
    assert!(start.elapsed() < Duration::from_secs(15), "the follower waited {:?}", start.elapsed());
    // The sender still waits for the answer to its transaction: the window that closes does not.
    let (closed, done) = mpsc::channel();
    std::thread::spawn(move || {
        drop(guest);
        _ = closed.send(());
    });
    assert!(done.recv_timeout(Duration::from_secs(10)).is_ok(), "the close waited for the host");
    _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn a_guest_that_cannot_write_to_the_folder_reads_the_files_follows_the_host_and_is_told_once_its_changes_are_not_taken() {
    use crate::store::{lease, share};
    let (dir, manifest) = project_folder("reader");
    let folder = manifest.parent().unwrap().to_path_buf();
    let me = share::Me { client: 3, session: "a1b2", seq: 0, app: "editor" };
    let Ok(share::Opened::Host(host)) = share::open(crate::fsys::native(), &folder, &me, &share::Options::loopback(), Arc::new(crate::uuid::now_ms), Arc::new(|| {})) else { panic!("hosts") };
    let stop = Arc::new(AtomicBool::new(false));
    let ended = Arc::clone(&stop);
    let answering = std::thread::spawn(move || {
        let mut published = false;
        while !ended.load(Ordering::SeqCst) {
            for incoming in host.poll() {
                let answer = match &incoming.request {
                    Request::Fold => Answer::Folded { seq: 0 },
                    Request::Apply(_) => Answer::Applied { seq: 1 },
                    Request::Since { .. } => unreachable!("answered by the listener"),
                };
                incoming.answer(answer);
                if !std::mem::replace(&mut published, true) {
                    host.publish(1, &txn("of the host"));
                }
            }
            std::thread::sleep(Duration::from_millis(5));
        }
        host
    });
    // Who may only read the share joins without an admission.
    let file = lease::current(&crate::fsys::Native, &folder).unwrap().unwrap().1.unwrap();
    let client = Client::on_share_at(&file, "", None).unwrap();
    let guest = Guest::start(client, &manifest, Vec::new(), Arc::new(|| {})).unwrap();
    let seen = events_until(&guest, |e| e.iter().any(|e| matches!(e, Event::Reload { .. })) && e.iter().any(|e| matches!(e, Event::Txn { .. })));
    assert!(seen.iter().any(|e| matches!(e, Event::Txn { seq: 1, txn } if txn.command == "of the host")), "{seen:?}");
    // Its change is not taken: it hears so and reads the files again, instead of waiting for ever.
    guest.send(1, txn("rename_page"));
    guest.send(2, txn("delete_page"));
    let seen = events_until(&guest, |e| e.iter().any(|e| matches!(e, Event::Reload { .. })));
    assert!(seen.iter().any(|e| matches!(e, Event::NotAdmitted { ids, .. } if ids.first() == Some(&1))), "{seen:?}");
    assert!(!seen.iter().any(|e| matches!(e, Event::Refused { .. } | Event::Gone(_))), "{seen:?}");
    stop.store(true, Ordering::SeqCst);
    drop(answering.join().unwrap());
    drop(guest);
    _ = std::fs::remove_dir_all(dir);
}

#[test]
fn a_guest_whose_hosts_address_answers_with_another_key_hears_that_the_host_is_gone() {
    use crate::store::{lease, share};
    let (dir, manifest) = project_folder("other-key");
    let folder = manifest.parent().unwrap().to_path_buf();
    let me = share::Me { client: 3, session: "a1b2", seq: 0, app: "editor" };
    let Ok(share::Opened::Host(host)) = share::open(crate::fsys::native(), &folder, &me, &share::Options::loopback(), Arc::new(crate::uuid::now_ms), Arc::new(|| {})) else { panic!("hosts") };
    // The session file the guest read names a key the program at its address does not hold
    // (a new host at the port of the one before): no try ever gets through.
    let file = lease::current(&crate::fsys::Native, &folder).unwrap().unwrap().1.unwrap();
    let stale = lease::SessionFile { key: share::wire::Secret::random().unwrap().to_hex(), ..file };
    let client = Client::on_share_at(&stale, "", None).unwrap();
    let guest = Guest::start(client, &manifest, Vec::new(), Arc::new(|| {})).unwrap();
    guest.send(1, txn("rename_page"));
    let seen = events_until(&guest, |e| e.iter().filter(|e| matches!(e, Event::Gone(_))).count() >= 2);
    assert!(!seen.iter().any(|e| matches!(e, Event::Refused { .. } | Event::NotAdmitted { .. })), "the transaction is kept for the host it rejoins: {seen:?}");
    drop(guest);
    drop(host);
    _ = std::fs::remove_dir_all(dir);
}

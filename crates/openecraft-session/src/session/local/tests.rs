use super::*;
use crate::session::FoldTimes;
use openecraft_core::engine::object::{PropRef, Value};
use openecraft_core::engine::{ClientId, Op, Origin, Txn, TypedOp, PROJECT};
use openecraft_core::model::Project;
use openecraft_core::fsys::FileSystem;
use openecraft_core::sample::demo_project;
use openecraft_core::store::local::{Answer, Client, Join, Request};
use openecraft_core::store::{layout, ProjectFolder};
use std::path::PathBuf;

fn project_folder(tag: &str) -> (PathBuf, PathBuf) {
    let dir = std::env::temp_dir().join(format!("openecraft-session-local-{tag}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    ProjectFolder::create(&dir.join("plant"), &demo_project()).unwrap();
    let manifest = std::fs::read_dir(dir.join("plant")).unwrap().flatten().map(|e| e.path()).find(|p| layout::is_manifest(p)).unwrap();
    (dir, manifest)
}

/// The project of a folder with the fold times of the editor (the files wait for a fold).
fn open_folder(manifest: &Path) -> Session {
    let mut s = Session::new(Project::default(), None);
    let loaded = ProjectFolder::open(manifest).unwrap().load().unwrap();
    s.replace(loaded.project, Some(manifest.display().to_string()), None);
    s.set_fold_times(FoldTimes { idle: std::time::Duration::from_secs(3600), longest: std::time::Duration::from_secs(3600) });
    s
}

fn stored_page_name(manifest: &Path) -> String {
    ProjectFolder::open(manifest).unwrap().load().unwrap().project.pages[0].name.clone()
}

fn rename_page(prj: &Project, before: &str, after: &str) -> Txn {
    let op = TypedOp::SetProp { object: prj.pages[0].id, page: PROJECT, prop: PropRef::PageName, before: Value::Text(before.into()), after: Value::Text(after.into()) };
    Txn::new(ClientId(u64::from(prj.client)), Origin::Cli, "rename_page", 0, vec![Op::Typed(op)])
}

/// Sends `request` from another thread, as another program would, and answers it in this one.
fn ask(s: &mut Session, request: Request) -> Answer {
    let dir = PathBuf::from(s.stored_at.as_deref().unwrap().parent().unwrap());
    let asking = std::thread::spawn(move || {
        let Ok(Join::Joined(client)) = Client::join(&openecraft_core::fsys::Native, &dir) else { panic!("joins the host") };
        match request {
            Request::Fold => client.fold().map(|seq| Answer::Folded { seq }),
            Request::Apply(txn) => client.apply(&txn).map(|seq| Answer::Applied { seq }),
            Request::Since { after, epoch } => client.since(after, epoch),
        }
        .unwrap_or_else(|e| Answer::Refused(e.to_string()))
    });
    while !asking.is_finished() {
        s.serve_clients(true);
        std::thread::sleep(std::time::Duration::from_millis(5));
    }
    asking.join().unwrap()
}

#[test]
fn a_transaction_of_another_program_is_a_step_and_a_line_of_the_hosts_journal() {
    let (_dir, manifest) = project_folder("apply");
    let mut s = open_folder(&manifest);
    assert!(s.is_host());
    let name = s.prj.pages[0].name.clone();
    let txn = rename_page(&s.prj, &name, "From the command line");
    let Answer::Applied { seq } = ask(&mut s, Request::Apply(txn.clone())) else { panic!("applied") };
    assert_eq!(s.prj.pages[0].name, "From the command line", "the editor shows it at once");
    let segments = openecraft_core::store::journal::segments(&openecraft_core::fsys::Native, manifest.parent().unwrap()).unwrap();
    let lines: Vec<_> = segments.segments.iter().flat_map(|s| &s.lines).collect();
    assert!(lines.len() == 1 && lines[0].seq == seq && lines[0].command == "rename_page", "one journal, on the disk before the answer: {lines:?}");
    assert_eq!(stored_page_name(&manifest), name, "the files wait for the fold");
    // The same transaction again: its old value is gone, refused whole.
    let Answer::Refused(why) = ask(&mut s, Request::Apply(txn)) else { panic!("refused") };
    assert!(!why.is_empty());
    // It is a step of the editor's history like its own.
    s.undo();
    assert_eq!(s.prj.pages[0].name, name);
}

#[test]
fn another_program_reads_the_files_after_the_fold_it_asked_for() {
    let (_dir, manifest) = project_folder("fold");
    let mut s = open_folder(&manifest);
    let name = s.prj.pages[0].name.clone();
    s.edit(Origin::Editor, "rename", |p| p.pages[0].name = "Edited".into());
    assert_eq!(stored_page_name(&manifest), name);
    let Answer::Folded { seq } = ask(&mut s, Request::Fold) else { panic!("folded") };
    assert!(seq >= 1);
    assert_eq!(stored_page_name(&manifest), "Edited");
}

#[test]
fn requests_wait_while_an_edit_is_open() {
    let (_dir, manifest) = project_folder("busy");
    let mut s = open_folder(&manifest);
    let dir = manifest.parent().unwrap().to_path_buf();
    let asking = std::thread::spawn(move || {
        let Ok(Join::Joined(client)) = Client::join(&openecraft_core::fsys::Native, &dir) else { panic!("joins the host") };
        client.fold()
    });
    let start = std::time::Instant::now();
    while s.requests.is_empty() && start.elapsed() < std::time::Duration::from_secs(10) {
        s.serve_clients(false);
        std::thread::sleep(std::time::Duration::from_millis(5));
    }
    assert_eq!(s.requests.len(), 1, "kept for the end of the edit");
    while !asking.is_finished() {
        s.serve_clients(true);
        std::thread::sleep(std::time::Duration::from_millis(5));
    }
    assert!(asking.join().unwrap().is_ok());
}

#[test]
fn a_second_session_on_the_folder_does_not_host_and_the_first_hosts_until_it_closes() {
    let (_dir, manifest) = project_folder("second");
    let first = open_folder(&manifest);
    let second = open_folder(&manifest);
    assert!(first.is_host() && !second.is_host());
    let dir = manifest.parent().unwrap();
    drop(first);
    assert!(!openecraft_core::store::local::is_hosted(&openecraft_core::fsys::Native, dir));
    drop(second);
}

#[test]
fn the_window_going_to_the_background_folds() {
    let (_dir, manifest) = project_folder("suspend");
    let mut s = open_folder(&manifest);
    s.window_focused(true);
    s.edit(Origin::Editor, "rename", |p| p.pages[0].name = "Before the switch".into());
    s.window_focused(true);
    assert_ne!(stored_page_name(&manifest), "Before the switch");
    s.window_focused(false);
    assert_eq!(stored_page_name(&manifest), "Before the switch", "folded when the focus went");
    assert!(!s.dirty());
}

#[test]
fn an_edit_still_open_makes_the_transaction_of_another_program_wait_then_it_is_a_step_of_its_own() {
    let (_dir, manifest) = project_folder("before");
    let mut s = open_folder(&manifest);
    let name = s.prj.pages[0].name.clone();
    // Served from `logic` before the frame committed the user's edit: its ops are open, so the request waits.
    s.prj.test_edit().info.name = "Typed here".into();
    let txn = rename_page(&s.prj, &name, "From the command line");
    let dir = PathBuf::from(s.stored_at.as_deref().unwrap().parent().unwrap());
    let asking = std::thread::spawn(move || {
        let Ok(Join::Joined(client)) = Client::join(&openecraft_core::fsys::Native, &dir) else { panic!("joins the host") };
        client.apply(&txn).map(|seq| Answer::Applied { seq }).unwrap_or_else(|e| Answer::Refused(e.to_string()))
    });
    while !s.has_requests() {
        s.serve_clients(true);
        std::thread::sleep(std::time::Duration::from_millis(5));
    }
    assert!(!s.serve_clients(true), "waits while the edit is open");
    assert_eq!(s.prj.pages[0].name, name);
    // The frame commits the edit; then the transaction is a step of its own.
    s.commit(true);
    while !asking.is_finished() {
        s.serve_clients(true);
        std::thread::sleep(std::time::Duration::from_millis(5));
    }
    let Answer::Applied { .. } = asking.join().unwrap() else { panic!("applied") };
    s.undo();
    assert_eq!((s.prj.pages[0].name.as_str(), s.prj.info.name.as_str()), (name.as_str(), "Typed here"), "the step of the other program alone is taken back");
}

/// Serves `sessions` in turn, as the programs that have them open would, until `done` holds (at most 30 s).
fn serve_until(sessions: &mut [&mut Session], done: impl Fn(&[&mut Session]) -> bool) {
    let start = std::time::Instant::now();
    while !done(sessions) {
        assert!(start.elapsed() < std::time::Duration::from_secs(30), "waited in vain: {:?}", sessions.iter().map(|s| (s.prj.pages[0].name.clone(), s.dirty(), s.guest.as_ref().map(|j| (j.unconfirmed.len(), j.received)))).collect::<Vec<_>>());
        for s in sessions.iter_mut() {
            s.serve_clients(true);
        }
        std::thread::sleep(std::time::Duration::from_millis(5));
    }
}

/// The sessions of the lines journaled in the folder of `manifest`, by number: those of the
/// journal and those a fold moved to the history (the guest's first reload asks the host to
/// fold, which may come after the guest's first edit).
fn journal_sessions(manifest: &Path) -> Vec<String> {
    let (fs, dir) = (&openecraft_core::fsys::Native, manifest.parent().unwrap());
    let segments = openecraft_core::store::journal::segments(fs, dir).unwrap();
    let history = openecraft_core::store::history::read(fs, dir);
    let journaled = segments.segments.iter().flat_map(|s| &s.lines).chain(history.iter().flat_map(|s| &s.lines));
    let lines: std::collections::BTreeSet<(u64, String)> = journaled.map(|l| (l.seq, l.session.clone())).collect();
    lines.into_iter().map(|(_, session)| session).collect()
}

/// Ends `s` as a lost power would: no fold, the lock of its journal let go.
fn kill(mut s: Session) {
    if let Some(journal) = &mut s.journal {
        journal.release_live();
    }
    s.host = None;
    s.stored = None;
}

#[test]
fn a_second_editor_follows_the_host_instead_of_journaling_beside_it() {
    let (_dir, manifest) = project_folder("guest");
    let mut first = open_folder(&manifest);
    let mut second = open_folder(&manifest);
    assert!(first.is_host() && second.follows_host() && !second.is_host());
    assert!(second.journal.is_none(), "one journal per folder");
    // The guest's edit goes to the host, which shows it, makes it a step and journals it.
    second.edit(Origin::Editor, "rename", |p| p.pages[0].name = "From the second".into());
    serve_until(&mut [&mut first, &mut second], |s| s[0].prj.pages[0].name == "From the second" && !s[1].dirty());
    // The host's edit reaches the guest as a change no undo takes back.
    first.edit(Origin::Editor, "rename", |p| p.pages[0].name = "From the first".into());
    serve_until(&mut [&mut first, &mut second], |s| s[1].prj.pages[0].name == "From the first");
    let host_session = first.journal.as_ref().unwrap().session().to_string();
    // The host flushes its own lines before it publishes them only while it saw the guest ask lately.
    first.journal.as_mut().unwrap().flush().unwrap();
    let sessions = journal_sessions(&manifest);
    assert!(sessions.len() == 2 && sessions.iter().all(|s| *s == host_session), "only the host journals: {sessions:?}");
    second.undo();
    assert_eq!(second.prj.pages[0].name, "From the first", "the guest's undo does not take back the host's change");
}

#[test]
fn the_guest_takes_over_when_the_host_closes() {
    let (_dir, manifest) = project_folder("takeover");
    let mut first = open_folder(&manifest);
    let mut second = open_folder(&manifest);
    second.edit(Origin::Editor, "rename", |p| p.pages[0].name = "Before the close".into());
    serve_until(&mut [&mut first, &mut second], |s| s[0].prj.pages[0].name == "Before the close" && !s[1].dirty());
    drop(first);
    assert_eq!(stored_page_name(&manifest), "Before the close", "the host folds on close");
    serve_until(&mut [&mut second], |s| s[0].is_host());
    assert!(!second.follows_host() && second.journal.is_some());
    second.edit(Origin::Editor, "rename", |p| p.pages[0].name = "After the close".into());
    second.fold_now();
    assert_eq!(stored_page_name(&manifest), "After the close", "the new host writes the folder");
    // A program that opens the folder now follows the new host.
    let third = open_folder(&manifest);
    assert!(third.follows_host());
}

#[test]
fn a_takeover_after_the_host_lost_power_keeps_the_guests_transactions() {
    let (_dir, manifest) = project_folder("power");
    let mut first = open_folder(&manifest);
    let mut second = open_folder(&manifest);
    let dir = manifest.parent().unwrap().to_path_buf();
    // A change of the host the guest received: on the disk before the guest saw it.
    first.edit(Origin::Editor, "rename", |p| p.pages[0].name = "Seen by the guest".into());
    serve_until(&mut [&mut first, &mut second], |s| s[1].prj.pages[0].name == "Seen by the guest");
    let seen = first.journal.as_ref().unwrap().seq();
    // The guest's change the host never confirmed: it loses power first.
    second.edit(Origin::Editor, "rename", |p| p.pages[1].name = "Never confirmed".into());
    std::thread::sleep(std::time::Duration::from_millis(100));
    let host_session = first.journal.as_ref().unwrap().session().to_string();
    kill(first);
    // The share lost the lines the old host wrote last.
    for entry in std::fs::read_dir(dir.join(openecraft_core::store::journal::DIR)).unwrap().flatten() {
        if entry.file_name().to_string_lossy().contains(&host_session) {
            std::fs::remove_file(entry.path()).unwrap();
        }
    }
    serve_until(&mut [&mut second], |s| s[0].is_host());
    assert_eq!((second.prj.pages[0].name.as_str(), second.prj.pages[1].name.as_str()), ("Seen by the guest", "Never confirmed"));
    let journal = second.journal.as_ref().unwrap();
    assert!(journal.seq() > seen, "the new host numbers its lines after every number the guest saw: {} after {seen}", journal.seq());
    second.fold_now();
    let stored = ProjectFolder::open(&manifest).unwrap().load().unwrap().project;
    assert_eq!((stored.pages[0].name.as_str(), stored.pages[1].name.as_str()), ("Seen by the guest", "Never confirmed"));
}

/// Serves the host `first` until it shows `name` on the first page, leaving the guest alone.
fn serve_host_until(first: &mut Session, name: &str) {
    let start = std::time::Instant::now();
    while first.prj.pages[0].name != name {
        assert!(start.elapsed() < std::time::Duration::from_secs(30), "the host never applied {name}");
        first.serve_clients(true);
        std::thread::sleep(std::time::Duration::from_millis(5));
    }
}

#[test]
fn the_guests_own_transaction_published_with_a_change_of_the_host_stays_its_undo_step() {
    let (_dir, manifest) = project_folder("echo");
    let mut first = open_folder(&manifest);
    let mut second = open_folder(&manifest);
    follow_first(&mut first, &mut second);
    let name = second.prj.pages[0].name.clone();
    second.edit(Origin::Editor, "rename", |p| p.pages[0].name = "From the second".into());
    second.serve_clients(true);
    serve_host_until(&mut first, "From the second");
    // The host renames another page at about the same time: both come back to the guest together.
    first.edit(Origin::Editor, "rename", |p| p.pages[1].name = "From the first".into());
    std::thread::sleep(std::time::Duration::from_millis(300));
    serve_until(&mut [&mut second], |s| s[0].prj.pages[1].name == "From the first" && !s[0].dirty());
    assert_eq!(second.prj.pages[0].name, "From the second");
    second.undo();
    assert_eq!((second.prj.pages[0].name.as_str(), second.prj.pages[1].name.as_str()), (name.as_str(), "From the first"), "the guest's undo takes back its own rename, not the host's");
    // The frame commits the undo: it goes to the host.
    second.commit(true);
    serve_until(&mut [&mut first, &mut second], |s| s[0].prj.pages[0].name == name && !s[1].dirty());
}

#[test]
fn the_echo_of_a_step_the_guest_took_back_meanwhile_does_not_come_back() {
    let (_dir, manifest) = project_folder("undone");
    let mut first = open_folder(&manifest);
    let mut second = open_folder(&manifest);
    follow_first(&mut first, &mut second);
    let name = second.prj.pages[0].name.clone();
    second.edit(Origin::Editor, "rename", |p| p.pages[0].name = "From the second".into());
    second.serve_clients(true);
    serve_host_until(&mut first, "From the second");
    // The confirmation and the echo wait for the guest, which takes its step back first.
    std::thread::sleep(std::time::Duration::from_millis(300));
    second.undo();
    second.serve_clients(true);
    assert_eq!(second.prj.pages[0].name, name, "the echo of the step taken back is not applied again");
    serve_until(&mut [&mut first, &mut second], |s| s[0].prj.pages[0].name == name && !s[1].dirty());
    assert_eq!(second.prj.pages[0].name, name);
}

#[test]
fn a_guest_follows_a_new_host_that_has_not_written_its_session_file_yet() {
    let (_dir, manifest) = project_folder("announce");
    let first = open_folder(&manifest);
    let mut second = open_folder(&manifest);
    assert!(second.follows_host());
    let dir = manifest.parent().unwrap().to_path_buf();
    drop(first);
    // Another program took the lock and has not written its session file yet.
    let lock = openecraft_core::fsys::Native.try_hold(&dir.join(openecraft_core::store::local::LOCK_FILE)).unwrap().expect("the lock is free");
    assert!(!dir.join(openecraft_core::store::local::SESSION_DIR).join(openecraft_core::store::local::LOCAL_FILE).exists());
    let releasing = std::thread::spawn(move || {
        std::thread::sleep(std::time::Duration::from_millis(500));
        drop(lock);
    });
    serve_until(&mut [&mut second], |s| !s[0].follows_host() && s[0].journal.is_some());
    releasing.join().unwrap();
    assert!(second.is_host(), "it waits for the other program instead of writing the folder beside it");
}

/// Lets the guest `second` read the files and follow the host's transactions before the test begins.
fn follow_first(first: &mut Session, second: &mut Session) {
    first.edit(Origin::Editor, "rename", |p| p.pages[2].name = "Followed".into());
    serve_until(&mut [first, second], |s| s[1].prj.pages[2].name == "Followed");
}

#[test]
fn closing_a_guest_whose_host_is_in_the_same_program_neither_waits_for_it_nor_loses_its_edit() {
    let (_dir, manifest) = project_folder("inprocess");
    let mut first = open_folder(&manifest);
    let mut second = open_folder(&manifest);
    follow_first(&mut first, &mut second);
    assert!(second.follows_host());
    // Sent to the host, which answers on this thread: the window is closed before it does.
    second.edit(Origin::Editor, "rename", |p| p.pages[0].name = "Closed at once".into());
    let start = std::time::Instant::now();
    drop(second);
    assert!(start.elapsed() < std::time::Duration::from_secs(5), "the close waited {:?} for the thread that closes", start.elapsed());
    serve_until(&mut [&mut first], |s| s[0].prj.pages[0].name == "Closed at once");
    first.fold_now();
    assert_eq!(stored_page_name(&manifest), "Closed at once");
}

#[test]
fn a_session_file_a_crash_left_is_replaced_by_the_next_program_which_hosts_and_replays() {
    let (_dir, manifest) = project_folder("stale");
    let dir = manifest.parent().unwrap().to_path_buf();
    let file = dir.join(local::SESSION_DIR).join(local::LOCAL_FILE);
    let mut first = open_folder(&manifest);
    first.edit(Origin::Editor, "rename", |p| p.pages[0].name = "Before the crash".into());
    first.journal.as_mut().unwrap().flush().unwrap();
    let stale = std::fs::read(&file).unwrap();
    kill(first);
    // The crash left the session file: its port and key lead nowhere, and the lock is free.
    std::fs::write(&file, &stale).unwrap();
    assert!(matches!(Client::join(&openecraft_core::fsys::Native, &dir), Ok(Join::Alone)), "nobody to join");
    assert_ne!(stored_page_name(&manifest), "Before the crash");
    let second = open_folder(&manifest);
    assert!(second.is_host() && !second.follows_host());
    assert_eq!(second.prj.pages[0].name, "Before the crash", "the journal of the crashed program is replayed");
    assert_ne!(std::fs::read(&file).unwrap(), stale, "the session file is the new host's");
    let Ok(Join::Joined(client)) = Client::join(&openecraft_core::fsys::Native, &dir) else { panic!("joins the new host") };
    assert_eq!(client.host.port, second.host.as_ref().unwrap().port());
    let third = open_folder(&manifest);
    assert!(third.follows_host());
}

#[test]
fn a_session_knows_the_folder_it_writes() {
    let (dir, manifest) = project_folder("knows");
    let s = open_folder(&manifest);
    assert!(s.has_folder_of(&manifest));
    // The same folder by another path.
    let other = manifest.parent().unwrap().join("..").join("plant").join(manifest.file_name().unwrap());
    assert!(s.has_folder_of(&other));
    let (_elsewhere, foreign) = project_folder("knows-other");
    assert!(!s.has_folder_of(&foreign));
    assert!(!Session::new(Project::default(), None).has_folder_of(&manifest));
    drop(s);
    let _ = std::fs::remove_dir_all(dir);
}

#[test]
fn a_host_that_closes_right_after_a_guest_of_the_same_program_takes_its_last_edit() {
    let (_dir, manifest) = project_folder("bothclose");
    let mut first = open_folder(&manifest);
    let mut second = open_folder(&manifest);
    follow_first(&mut first, &mut second);
    // Both windows close in one frame (the program quits): the guest first, the host with no frame between.
    second.edit(Origin::Editor, "rename", |p| p.pages[0].name = "Quit at once".into());
    drop(second);
    drop(first);
    assert_eq!(stored_page_name(&manifest), "Quit at once");
}

/// The guest `second` of `first` renames the first page and closes; `first` takes the request
/// and holds it (an edit is open), as a window does while the user types in a field.
fn guest_closes_with_a_held_rename(first: &mut Session, second: Session, name: &str) {
    let mut second = second;
    second.edit(Origin::Editor, "rename", |p| p.pages[0].name = name.into());
    drop(second);
    let start = std::time::Instant::now();
    while first.requests.is_empty() && start.elapsed() < std::time::Duration::from_secs(10) {
        first.serve_clients(false);
        std::thread::sleep(std::time::Duration::from_millis(2));
    }
    assert_eq!(first.requests.len(), 1, "held for the end of the edit");
}

#[test]
fn a_host_that_opens_another_project_takes_the_last_edit_of_a_closed_guest_first() {
    let (_dir, manifest) = project_folder("replaced");
    let mut first = open_folder(&manifest);
    let mut second = open_folder(&manifest);
    follow_first(&mut first, &mut second);
    guest_closes_with_a_held_rename(&mut first, second, "Before the next project");
    // File > Open, Close project, a recent project: the session holds another project.
    first.replace(Project::default(), None, None);
    assert!(!first.is_host());
    assert_eq!(stored_page_name(&manifest), "Before the next project");
}

#[test]
fn a_host_saved_as_another_folder_takes_the_last_edit_of_a_closed_guest_first() {
    let (dir, manifest) = project_folder("savedas");
    let mut first = open_folder(&manifest);
    let mut second = open_folder(&manifest);
    follow_first(&mut first, &mut second);
    guest_closes_with_a_held_rename(&mut first, second, "Before Save as");
    // Save as: the files of the new folder are written, then the session takes it.
    ProjectFolder::create(&dir.join("copy"), &first.prj).unwrap();
    let copy = std::fs::read_dir(dir.join("copy")).unwrap().flatten().map(|e| e.path()).find(|p| layout::is_manifest(p)).unwrap();
    first.file_name = Some(copy.display().to_string());
    first.attach_store();
    assert_eq!(stored_page_name(&manifest), "Before Save as", "the folder the guest edited has it");
    assert_eq!(first.prj.pages[0].name, "Before Save as");
    first.fold_now();
    assert_eq!(stored_page_name(&copy), "Before Save as", "the new folder gets what the session shows");
}

#[test]
fn an_edit_of_the_guest_before_its_first_read_of_the_files_stays_its_undo_step() {
    let (_dir, manifest) = project_folder("early");
    let mut first = open_folder(&manifest);
    // A change of the host the files do not hold yet.
    first.edit(Origin::Editor, "rename", |p| p.pages[1].name = "From the first".into());
    let mut second = open_folder(&manifest);
    assert!(second.follows_host());
    let name = second.prj.pages[0].name.clone();
    // The user edits at once, before the guest read the files after the host's fold.
    second.edit(Origin::Editor, "rename", |p| p.pages[0].name = "From the second".into());
    serve_until(&mut [&mut first, &mut second], |s| s[0].prj.pages[0].name == "From the second" && s[1].prj.pages[1].name == "From the first" && !s[1].dirty());
    assert_eq!(second.prj.pages[0].name, "From the second");
    assert!(second.can_undo(), "the guest's own step is still in its history");
    second.undo();
    assert_eq!((second.prj.pages[0].name.as_str(), second.prj.pages[1].name.as_str()), (name.as_str(), "From the first"), "the guest's undo takes back its own rename, not the host's");
    second.commit(true);
    serve_until(&mut [&mut first, &mut second], |s| s[0].prj.pages[0].name == name && !s[1].dirty());
}

#[test]
fn a_step_of_the_guest_the_host_refused_is_gone_after_the_files_are_read_again() {
    let (_dir, manifest) = project_folder("refused");
    let mut first = open_folder(&manifest);
    let mut second = open_folder(&manifest);
    follow_first(&mut first, &mut second);
    let name = second.prj.pages[1].name.clone();
    second.edit(Origin::Editor, "rename", |p| p.pages[1].name = "Kept".into());
    second.serve_clients(true);
    serve_until(&mut [&mut first, &mut second], |s| s[0].prj.pages[1].name == "Kept" && !s[1].dirty());
    // Both rename the first page: the host first, so it refuses the guest's.
    refused_and_read_again(&mut first, &mut second, "From the first");
    assert!(!second.refused.is_empty(), "the refusal is told");
    assert_eq!(first.prj.pages[0].name, "From the first");
    second.undo();
    assert_eq!((second.prj.pages[0].name.as_str(), second.prj.pages[1].name.as_str()), ("From the first", name.as_str()), "the undo takes back the guest's step before the refused one");
}

#[test]
fn a_takeover_leaves_the_guests_earlier_step_on_a_property_undoable() {
    let (_dir, manifest) = project_folder("takeover-undo");
    let mut first = open_folder(&manifest);
    let mut second = open_folder(&manifest);
    follow_first(&mut first, &mut second);
    let name = second.prj.pages[0].name.clone();
    second.edit(Origin::Editor, "rename", |p| p.pages[0].name = "Confirmed".into());
    serve_until(&mut [&mut first, &mut second], |s| s[0].prj.pages[0].name == "Confirmed" && !s[1].dirty());
    // A step on the same page and its undo, both sent: the host loses power before it answers.
    second.edit(Origin::Editor, "rename", |p| p.pages[0].name = "Never confirmed".into());
    second.undo();
    second.commit(true);
    std::thread::sleep(std::time::Duration::from_millis(100));
    kill(first);
    serve_until(&mut [&mut second], |s| s[0].is_host());
    assert_eq!(second.prj.pages[0].name, "Confirmed");
    assert!(second.can_undo(), "the guest's own replayed steps leave its step before them");
    second.undo();
    assert_eq!(second.prj.pages[0].name, name);
}

#[test]
fn a_change_of_the_host_before_the_guests_first_read_on_the_property_the_guest_edits_stays() {
    let (_dir, manifest) = project_folder("early-same");
    let mut first = open_folder(&manifest);
    first.edit(Origin::Editor, "rename", |p| p.pages[0].name = "From the first".into());
    let mut second = open_folder(&manifest);
    assert!(second.follows_host());
    // Made on the files the host did not fold yet: refused.
    second.edit(Origin::Editor, "rename", |p| p.pages[0].name = "From the second".into());
    serve_until(&mut [&mut first, &mut second], |s| s[1].prj.pages[0].name == "From the first" && !s[1].dirty() && !s[1].refused.is_empty());
    second.undo();
    assert_eq!(second.prj.pages[0].name, "From the first", "no undo of the guest takes back the host's change");
    assert_eq!(first.prj.pages[0].name, "From the first");
}

#[test]
fn a_step_the_guest_took_back_before_its_first_read_can_be_redone_after_it() {
    let (_dir, manifest) = project_folder("early-redo");
    let mut first = open_folder(&manifest);
    first.edit(Origin::Editor, "rename", |p| p.pages[1].name = "From the first".into());
    let mut second = open_folder(&manifest);
    let name = second.prj.pages[0].name.clone();
    second.edit(Origin::Editor, "rename", |p| p.pages[0].name = "From the second".into());
    second.undo();
    second.commit(true);
    serve_until(&mut [&mut first, &mut second], |s| s[1].prj.pages[1].name == "From the first" && !s[1].dirty() && s[0].prj.pages[0].name == name);
    assert!(second.history.can_redo(), "the step taken back is still to redo");
    second.redo();
    assert_eq!((second.prj.pages[0].name.as_str(), second.prj.pages[1].name.as_str()), ("From the second", "From the first"));
    second.commit(true);
    serve_until(&mut [&mut first, &mut second], |s| s[0].prj.pages[0].name == "From the second" && !s[1].dirty());
}

/// The host renames the first page and the guest after it (refused, the files are read
/// again), then the third page (sent after the refused step: dropped). Waits until the guest
/// read the files: its third page is back.
fn refused_and_read_again(first: &mut Session, second: &mut Session, host: &str) {
    let third = second.prj.pages[2].name.clone();
    first.edit(Origin::Editor, "rename", |p| p.pages[0].name = host.into());
    second.edit(Origin::Editor, "rename", |p| p.pages[0].name = "From the second".into());
    second.edit(Origin::Editor, "rename", |p| p.pages[2].name = "Dropped".into());
    serve_until(&mut [first, second], |s| s[1].prj.pages[0].name == host && s[1].prj.pages[2].name == third && !s[1].dirty());
}

#[test]
fn a_step_of_the_guest_between_two_reads_of_the_files_stays_its_undo_step() {
    let (_dir, manifest) = project_folder("tworeads");
    let mut first = open_folder(&manifest);
    let mut second = open_folder(&manifest);
    follow_first(&mut first, &mut second);
    let name = second.prj.pages[1].name.clone();
    refused_and_read_again(&mut first, &mut second, "First read");
    // Confirmed, then a second read of the files that may come before its echo or after it.
    second.edit(Origin::Editor, "rename", |p| p.pages[1].name = "Between".into());
    refused_and_read_again(&mut first, &mut second, "Second read");
    serve_until(&mut [&mut first, &mut second], |s| s[0].prj.pages[1].name == "Between");
    for _ in 0..20 {
        first.serve_clients(true);
        second.serve_clients(true);
        std::thread::sleep(std::time::Duration::from_millis(5));
    }
    assert_eq!((second.prj.pages[0].name.as_str(), second.prj.pages[1].name.as_str()), ("Second read", "Between"));
    second.undo();
    assert_eq!((second.prj.pages[0].name.as_str(), second.prj.pages[1].name.as_str()), ("Second read", name.as_str()), "the undo takes back the step between, once");
    second.commit(true);
    serve_until(&mut [&mut first, &mut second], |s| s[0].prj.pages[1].name == name && !s[1].dirty());
}

#[test]
fn a_reorder_of_others_is_not_taken_back_by_the_undo_of_the_sessions_reorder() {
    let mut s = Session::new(demo_project(), None);
    let at = s.prj.pages.iter().position(|p| p.symbols.len() >= 3).unwrap();
    let page = s.prj.pages[at].id;
    let ids = |s: &Session| s.prj.pages[at].symbols.iter().take(3).map(|x| x.id).collect::<Vec<_>>();
    let [a, b, c] = ids(&s)[..] else { panic!("three symbols") };
    s.edit_ops(Origin::Editor, "reorder", vec![Op::Typed(TypedOp::Reorder { object: c, parent: page, from: 2, to: 0 })]).unwrap();
    // Another program puts it second.
    let txn = Txn::new(ClientId(9), Origin::Cli, "reorder", 0, vec![Op::Typed(TypedOp::Reorder { object: c, parent: page, from: 0, to: 1 })]);
    s.replay_lines(&[Line::at(1, 0, "", &txn, 0)]);
    assert_eq!(ids(&s), [a, c, b]);
    s.undo();
    assert_eq!(ids(&s), [a, c, b], "the undo does not take the other program's place back");
}

#[test]
fn a_takeover_leaves_the_guests_unconfirmed_steps_on_other_objects_to_undo_and_redo() {
    let (_dir, manifest) = project_folder("takeover-redo");
    let mut first = open_folder(&manifest);
    let mut second = open_folder(&manifest);
    follow_first(&mut first, &mut second);
    let names = |s: &Session| (s.prj.pages[0].name.clone(), s.prj.pages[1].name.clone());
    let before = names(&second);
    // Two steps on two pages and the undo of the second, all sent: the host loses power before it answers.
    second.edit(Origin::Editor, "rename", |p| p.pages[0].name = "First".into());
    second.edit(Origin::Editor, "rename", |p| p.pages[1].name = "Second".into());
    second.undo();
    second.commit(true);
    std::thread::sleep(std::time::Duration::from_millis(100));
    kill(first);
    serve_until(&mut [&mut second], |s| s[0].is_host());
    assert_eq!(names(&second), ("First".to_string(), before.1.clone()));
    second.redo();
    assert_eq!(names(&second), ("First".to_string(), "Second".to_string()), "the step taken back is still to redo");
    second.undo();
    second.undo();
    assert_eq!(names(&second), before, "the first step is still to undo");
}

#[test]
fn a_page_another_program_created_past_the_end_of_an_undo_state_is_not_taken_back_by_the_undo() {
    let mut s = Session::new(demo_project(), None);
    s.edit(Origin::Editor, "add page", |p| {
        let id = p.new_id();
        p.pages.push(openecraft_core::model::Page { id, name: "Mine".into(), ..Default::default() });
    });
    // Another program appends a page after it.
    let n = s.prj.pages.len();
    let page = openecraft_core::model::Page { id: 9_000_001, name: "Theirs".into(), ..Default::default() };
    let txn = Txn::new(ClientId(9), Origin::Cli, "add page", 0, vec![Op::Typed(TypedOp::Create { at: openecraft_core::engine::object::Place { parent: PROJECT, index: n }, object: openecraft_core::engine::object::Object::Page(Box::new(page)) })]);
    s.replay_lines(&[Line::at(1, 0, "", &txn, 0)]);
    assert!(s.prj.pages.iter().any(|p| p.name == "Theirs"));
    s.undo();
    assert!(!s.prj.pages.iter().any(|p| p.name == "Mine"), "the undo takes back the session's page");
    assert!(s.prj.pages.iter().any(|p| p.name == "Theirs"), "the undo does not take back the other program's page");
}

#[test]
fn a_change_of_others_that_meets_another_place_puts_it_before_the_next_op_of_its_line() {
    let mut s = Session::new(demo_project(), None);
    let at = s.prj.pages.iter().position(|p| p.symbols.len() >= 3).unwrap();
    let page = s.prj.pages[at].id;
    let ids = |s: &Session| s.prj.pages[at].symbols.iter().take(3).map(|x| x.id).collect::<Vec<_>>();
    let [a, b, c] = ids(&s)[..] else { panic!("three symbols") };
    s.edit_ops(Origin::Editor, "reorder", vec![Op::Typed(TypedOp::Reorder { object: c, parent: page, from: 2, to: 1 })]).unwrap();
    // Another program made c, b, a of a, b, c.
    let ops = vec![Op::Typed(TypedOp::Reorder { object: c, parent: page, from: 2, to: 0 }), Op::Typed(TypedOp::Reorder { object: b, parent: page, from: 2, to: 1 })];
    let txn = Txn::new(ClientId(9), Origin::Cli, "reorder", 0, ops);
    s.replay_lines(&[Line::at(1, 0, "", &txn, 0)]);
    assert_eq!(ids(&s), [c, b, a]);
}

/// The project of a folder opened as on a network share, with the guests on 127.0.0.1.
fn open_on_share(manifest: &Path) -> Session {
    let mut s = Session::new(Project::default(), None);
    s.set_share(Some(share::Options::loopback()));
    let loaded = ProjectFolder::open(manifest).unwrap().load().unwrap();
    s.replace(loaded.project, Some(manifest.display().to_string()), None);
    s.set_fold_times(FoldTimes { idle: std::time::Duration::from_secs(3600), longest: std::time::Duration::from_secs(3600) });
    s
}

#[test]
fn a_second_editor_on_a_share_follows_the_host_over_the_network_and_takes_over_when_it_closes() {
    use openecraft_core::store::lease;
    let (_dir, manifest) = project_folder("share");
    let dir = manifest.parent().unwrap().to_path_buf();
    let mut first = open_on_share(&manifest);
    let mut second = open_on_share(&manifest);
    assert!(first.is_host() && first.host.as_ref().is_some_and(local::Host::on_share) && first.lease.is_some());
    assert!(second.follows_host() && second.journal.is_none(), "one journal per folder");
    assert!(!local::is_hosted(&openecraft_core::fsys::Native, &dir), "the lease, not the lock of the operating system");
    assert_eq!(lease::numbers(&openecraft_core::fsys::Native, &dir).unwrap(), [1]);
    // The guest's edit goes to the host over the network; the host's comes back.
    second.edit(Origin::Editor, "rename", |p| p.pages[0].name = "From the second".into());
    serve_until(&mut [&mut first, &mut second], |s| s[0].prj.pages[0].name == "From the second" && !s[1].dirty());
    first.edit(Origin::Editor, "rename", |p| p.pages[0].name = "From the first".into());
    serve_until(&mut [&mut first, &mut second], |s| s[1].prj.pages[0].name == "From the first");
    let host_session = first.journal.as_ref().unwrap().session().to_string();
    // The host flushes its own lines before it publishes them while it saw a guest ask lately.
    first.journal.as_mut().unwrap().flush().unwrap();
    let sessions = journal_sessions(&manifest);
    assert!(sessions.len() == 2 && sessions.iter().all(|s| *s == host_session), "only the host journals: {sessions:?}");
    // The host closes: it folds and hands the lease over, and the guest takes over at once.
    drop(first);
    assert_eq!(stored_page_name(&manifest), "From the first");
    serve_until(&mut [&mut second], |s| s[0].is_host());
    assert_eq!(lease::numbers(&openecraft_core::fsys::Native, &dir).unwrap().last(), Some(&2));
    second.edit(Origin::Editor, "rename", |p| p.pages[0].name = "After the close".into());
    second.fold_now();
    assert_eq!(stored_page_name(&manifest), "After the close", "the new host writes the folder, staged in its fence");
    assert!(dir.join(lease::SAVE_DIR).join("2").is_dir());
}

#[test]
fn a_host_on_a_share_that_another_program_took_over_confirms_nothing() {
    use openecraft_core::store::lease::{self, Claim, SessionFile, Times};
    let (_dir, manifest) = project_folder("share-lost");
    let dir = manifest.parent().unwrap().to_path_buf();
    let mut first = open_on_share(&manifest);
    let name = first.prj.pages[0].name.clone();
    // Another computer took over after the lease (its clock says the heartbeat is old).
    let later = openecraft_core::uuid::now_ms() + 10 * 60_000;
    let Claim::Host(_taken) = lease::claim(openecraft_core::fsys::native(), &dir, SessionFile::default(), later, Times::default()).unwrap() else { panic!("takes over") };
    // No answer: the guest hears none and takes its transaction to the new host.
    assert_eq!(first.apply_for_client(rename_page(&first.prj, &name, "Too late")), None);
    assert_eq!(first.prj.pages[0].name, name, "nothing applied");
    assert!(first.lease_lost() && first.host.as_ref().is_some_and(local::Host::lost));
}

/// [`open_on_share`] with the clock `clock` (milliseconds): another computer, or one that sleeps.
fn open_on_share_with(manifest: &Path, clock: impl Fn() -> u64 + Send + Sync + 'static) -> Session {
    let mut s = Session::new(Project::default(), None);
    s.set_share(Some(share::Options::loopback()));
    s.set_clock(clock);
    let loaded = ProjectFolder::open(manifest).unwrap().load().unwrap();
    s.replace(loaded.project, Some(manifest.display().to_string()), None);
    s.set_fold_times(FoldTimes { idle: std::time::Duration::from_secs(3600), longest: std::time::Duration::from_secs(3600) });
    s
}

/// Ten minutes ahead of the system's clock: a computer that takes the folder over after the lease.
fn after_the_lease() -> u64 {
    openecraft_core::uuid::now_ms() + 10 * 60_000
}

#[test]
fn a_host_on_a_share_that_lost_the_lease_sends_its_guest_on_to_the_new_host() {
    let (_dir, manifest) = project_folder("share-moved");
    let mut first = open_on_share(&manifest);
    let mut guest = open_on_share(&manifest);
    assert!(guest.follows_host());
    // The first computer slept past the lease, and another one took the folder over.
    let mut third = open_on_share_with(&manifest, after_the_lease);
    assert!(third.is_host());
    // The first has not noticed yet: it gets the guest's edit, answers nothing and closes its
    // listener; the guest takes the edit to the new host instead of throwing it away.
    guest.edit(Origin::Editor, "rename", |p| p.pages[0].name = "Sent on".into());
    serve_until(&mut [&mut first, &mut guest, &mut third], |s| s[2].prj.pages[0].name == "Sent on" && !s[1].dirty() && s[1].follows_host());
    assert_eq!(guest.prj.pages[0].name, "Sent on", "not refused and taken back");
    assert!(!first.is_host() && first.follows_host(), "the old host follows the new one");
    serve_until(&mut [&mut first, &mut guest, &mut third], |s| s[0].prj.pages[0].name == "Sent on");
}

#[test]
fn a_host_on_a_share_whose_lease_check_fails_for_a_moment_makes_its_guests_read_the_files_again() {
    let (_dir, manifest) = project_folder("share-hiccup");
    let dir = manifest.parent().unwrap().to_path_buf();
    let mut first = open_on_share(&manifest);
    let mut second = open_on_share(&manifest);
    first.edit(Origin::Editor, "rename", |p| p.pages[0].name = "Seen".into());
    serve_until(&mut [&mut first, &mut second], |s| s[1].prj.pages[0].name == "Seen");
    // The share fails for a moment: the folder of the sessions cannot be listed.
    let sessions = dir.join(openecraft_core::store::local::SESSION_DIR);
    let away = dir.join("sessions-away");
    std::fs::rename(&sessions, &away).unwrap();
    std::fs::write(&sessions, b"").unwrap();
    first.edit(Origin::Editor, "rename", |p| p.pages[1].name = "During the hiccup".into());
    std::fs::remove_file(&sessions).unwrap();
    std::fs::rename(&away, &sessions).unwrap();
    first.edit(Origin::Editor, "rename", |p| p.pages[0].name = "After it".into());
    // The guest gets the step in the middle too: it reads the files again.
    serve_until(&mut [&mut first, &mut second], |s| s[1].prj.pages[0].name == "After it" && s[1].prj.pages[1].name == "During the hiccup");
}

#[test]
fn a_host_on_a_share_that_lost_the_lease_sends_its_later_steps_to_the_new_host_and_leaves_none_to_replay() {
    use std::sync::atomic::{AtomicU64, Ordering};
    let (_dir, manifest) = project_folder("share-late");
    let dir = manifest.parent().unwrap().to_path_buf();
    let time = std::sync::Arc::new(AtomicU64::new(openecraft_core::uuid::now_ms()));
    let clock = std::sync::Arc::clone(&time);
    let mut first = open_on_share_with(&manifest, move || clock.load(Ordering::SeqCst));
    first.edit(Origin::Editor, "rename", |p| p.pages[0].name = "Before the sleep".into());
    first.journal.as_mut().unwrap().flush().unwrap();
    // While the first sleeps another computer takes the folder over and replays its lines.
    let mut third = open_on_share_with(&manifest, after_the_lease);
    assert!(third.is_host());
    assert_eq!(third.prj.pages[0].name, "Before the sleep", "the lines of the host asleep are replayed");
    // The first wakes and edits before its heartbeat notices.
    first.edit(Origin::Editor, "rename", |p| p.pages[1].name = "After the wake".into());
    first.journal.as_mut().unwrap().flush().unwrap();
    time.store(openecraft_core::uuid::now_ms() + 60_000, Ordering::SeqCst);
    serve_until(&mut [&mut first, &mut third], |s| s[0].follows_host() && s[1].prj.pages[1].name == "After the wake");
    assert!(first.journal.is_none(), "it journals no more");
    third.fold_now();
    drop(first);
    drop(third);
    let pending = replay::pending(&openecraft_core::fsys::Native, &dir).unwrap();
    assert!(pending.is_empty() && !pending.has_live(), "the line written after the takeover is never replayed");
    assert_eq!(ProjectFolder::open(&manifest).unwrap().load().unwrap().project.pages[1].name, "After the wake");
}

#[test]
fn a_folder_on_a_share_that_cannot_be_read_is_not_asked_for_again_and_again() {
    let (dir, manifest) = project_folder("share-unreadable");
    let mut s = open_on_share(&manifest);
    assert!(s.is_host());
    let missing = dir.join("gone").join(manifest.file_name().unwrap());
    let start = std::time::Instant::now();
    assert!(s.host_or_join(&missing, Vec::new()).is_none());
    assert!(start.elapsed() < std::time::Duration::from_secs(2), "asked again: {:?}", start.elapsed());
}

#[test]
fn a_folder_on_a_share_that_can_be_neither_hosted_nor_joined_is_not_written_until_it_can() {
    use std::sync::atomic::{AtomicU64, Ordering};
    let (_dir, manifest) = project_folder("share-unhosted");
    let dir = manifest.parent().unwrap().to_path_buf();
    let before = stored_page_name(&manifest);
    // The share fails for a moment: the folder of the sessions cannot be listed.
    let sessions = dir.join(openecraft_core::store::local::SESSION_DIR);
    _ = std::fs::remove_dir_all(&sessions);
    std::fs::write(&sessions, b"").unwrap();
    let time = std::sync::Arc::new(AtomicU64::new(openecraft_core::uuid::now_ms()));
    let clock = std::sync::Arc::clone(&time);
    let mut s = open_on_share_with(&manifest, move || clock.load(Ordering::SeqCst));
    assert!(!s.is_host() && !s.follows_host());
    s.edit(Origin::Editor, "rename", |p| p.pages[0].name = "Held back".into());
    s.fold_now();
    assert_eq!(stored_page_name(&manifest), before, "no lease fences a write: nothing is written");
    assert!(s.journal.is_none() && s.take_save_error().is_some());
    // The share is back: it hosts and writes what it held back.
    std::fs::remove_file(&sessions).unwrap();
    time.fetch_add(60_000, Ordering::SeqCst);
    s.serve_clients(true);
    assert!(s.is_host() && s.lease.is_some());
    s.fold_now();
    assert_eq!(stored_page_name(&manifest), "Held back");
}

#[test]
fn a_new_host_on_a_share_that_cannot_record_how_far_it_read_does_not_host_and_the_old_host_sends_its_steps() {
    use std::sync::atomic::{AtomicU64, Ordering};
    let (_dir, manifest) = project_folder("share-uncut");
    let dir = manifest.parent().unwrap().to_path_buf();
    let time = std::sync::Arc::new(AtomicU64::new(openecraft_core::uuid::now_ms()));
    let clock = std::sync::Arc::clone(&time);
    let mut first = open_on_share_with(&manifest, move || clock.load(Ordering::SeqCst));
    first.edit(Origin::Editor, "rename", |p| p.pages[0].name = "Before the sleep".into());
    first.journal.as_mut().unwrap().flush().unwrap();
    let journal = first.journal.as_ref().unwrap();
    // While the first sleeps another computer takes the folder over but cannot record how far
    // it read the first one's journal.
    let cut = dir.join(openecraft_core::store::journal::DIR).join(openecraft_core::store::journal::cut_name(journal.client(), journal.session()));
    std::fs::create_dir_all(&cut).unwrap();
    let mut third = open_on_share_with(&manifest, after_the_lease);
    assert!(!third.is_host() && !third.follows_host(), "it does not host what it could not take over");
    std::fs::remove_dir(&cut).unwrap();
    // The first wakes and edits before its heartbeat notices.
    first.edit(Origin::Editor, "rename", |p| p.pages[1].name = "After the wake".into());
    first.journal.as_mut().unwrap().flush().unwrap();
    // It wakes as late as the other computer.
    time.store(after_the_lease(), Ordering::SeqCst);
    serve_until(&mut [&mut first, &mut third], |s| {
        s.iter().all(|s| s.prj.pages[0].name == "Before the sleep" && s.prj.pages[1].name == "After the wake") && s.iter().any(|s| s.is_host()) && s.iter().any(|s| s.follows_host())
    });
}

#[test]
fn a_host_on_a_share_that_cannot_check_its_lease_for_a_moment_does_not_refuse_the_guests_transaction() {
    let (_dir, manifest) = project_folder("share-io");
    let dir = manifest.parent().unwrap().to_path_buf();
    let mut first = open_on_share(&manifest);
    let name = first.prj.pages[0].name.clone();
    let sessions = dir.join(openecraft_core::store::local::SESSION_DIR);
    let away = dir.join("sessions-away");
    std::fs::rename(&sessions, &away).unwrap();
    std::fs::write(&sessions, b"").unwrap();
    // No answer: the guest sends it again instead of taking its step back.
    assert_eq!(first.apply_for_client(rename_page(&first.prj, &name, "Sent again")), None);
    assert_eq!(first.prj.pages[0].name, name, "nothing applied");
    std::fs::remove_file(&sessions).unwrap();
    std::fs::rename(&away, &sessions).unwrap();
    assert!(matches!(first.apply_for_client(rename_page(&first.prj, &name, "Sent again")), Some(Answer::Applied { .. })));
}

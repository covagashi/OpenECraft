use super::*;
use crate::session::FoldTimes;
use openecraft_core::engine::object::{PropRef, Value};
use openecraft_core::engine::{ClientId, Op, Origin, Txn, TypedOp, PROJECT};
use openecraft_core::model::Project;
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

//! A session on a project folder as a working copy (`openecraft_core::working_copy`). A
//! test binary of its own: the record of the computer is put in place for the process.

use openecraft_core::model::{Page, PageKind, Project};
use openecraft_core::objectid::{client_of, counter_of};
use openecraft_core::sample::demo_project;
use openecraft_core::store::{layout, ProjectFolder};
use openecraft_core::working_copy::{self, Computer, Store};
use openecraft_session::session::Session;
use std::path::PathBuf;
use std::sync::{Mutex, Once};

/// Each write of the record: the record and the client files the watched folder held then.
static WRITES: Mutex<Vec<(Computer, Vec<String>)>> = Mutex::new(Vec::new());
/// The `data/clients` folder whose files a write of the record notes.
static WATCHED: Mutex<Option<PathBuf>> = Mutex::new(None);

/// The record of the computer, put in place once for every test of the binary.
fn install() {
    static ONCE: Once = Once::new();
    ONCE.call_once(|| {
        let write = |c: &Computer| {
            let seen = WATCHED.lock().unwrap().as_ref().and_then(|d| std::fs::read_dir(d).ok()).map(|d| d.flatten().map(|e| e.file_name().to_string_lossy().to_string()).collect()).unwrap_or_default();
            WRITES.lock().unwrap().push((c.clone(), seen));
            Ok(())
        };
        working_copy::install(Computer::new(|| 7), Some(Store { read: Box::new(|| None), write: Box::new(write) }));
    });
}

fn open(manifest: &std::path::Path) -> Session {
    let mut s = Session::new(Project::default(), None);
    let loaded = ProjectFolder::open(manifest).unwrap().load().unwrap();
    s.replace(loaded.project, Some(manifest.display().to_string()), None);
    s
}

#[test]
fn a_session_registers_its_client_number_with_the_first_write_and_keeps_its_counter_before() {
    install();
    let dir = std::env::temp_dir().join(format!("openecraft-session-working-copy-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    ProjectFolder::create(&dir.join("plant"), &demo_project()).unwrap();
    let manifest = std::fs::read_dir(dir.join("plant")).unwrap().flatten().map(|e| e.path()).find(|p| layout::is_manifest(p)).unwrap();
    *WATCHED.lock().unwrap() = Some(dir.join("plant/data/clients"));

    let mut s = open(&manifest);
    let client = s.prj.client;
    let file = dir.join("plant/data/clients").join(format!("{client}.json"));
    assert_ne!(client, 0);
    let written = || WRITES.lock().unwrap().last().cloned();
    // Opening records the place of the folder (`layout::recognise`), no counter.
    assert!(!file.exists() && written().is_none_or(|(c, _)| c.counters.is_empty()), "opening writes no counter");
    assert!(!s.dirty(), "opening changes nothing");
    // The first change takes the client file along when it is folded, and the record is written before.
    let id = add_page(&mut s);
    s.fold_now();
    assert!(!s.dirty());
    assert_eq!(client_of(id), client);
    assert!(std::fs::read_to_string(&file).unwrap().contains(&format!("\"number\": {client}")));
    let key = layout::project_key(&manifest).unwrap();
    let (record, seen) = written().unwrap();
    assert_eq!(record.next(&key, client), counter_of(id) + 1);
    assert_eq!(seen, ["0.json"], "the record was written before the client file");
    // The next session on the folder is the same client and goes on after that id.
    let again = open(&manifest);
    assert_eq!(again.prj.client, client);
    assert_eq!(Project::clone(&again.prj).new_id(), id + 1);
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn a_project_saved_as_a_split_project_takes_its_number_without_an_undo_step() {
    install();
    let mut s = Session::new(demo_project(), None);
    let steps = s.history.undo_steps();
    // Save as: the file is written, then the project becomes a working copy of it.
    s.file_name = Some("clone/plant.oecp".into());
    s.work_on_copy();
    s.mark_saved();
    assert_ne!(s.prj.client, 0);
    assert!(!s.commit(true), "the number taken is no change");
    assert!(!s.dirty());
    assert_eq!(s.history.undo_steps(), steps);
}

/// Adds a schematic page as one step of typed ops (the ops of what a copy changed); gives its id.
fn add_page(s: &mut Session) -> u64 {
    let mut id = 0;
    s.edit_typed(openecraft_core::engine::Origin::Editor, "add_page", |p| {
        let mut next = p.clone();
        id = next.new_id();
        next.pages.push(Page::new(id, "9", "New", PageKind::Schematic));
        Ok(openecraft_core::engine::diff(p, &next))
    })
    .unwrap();
    id
}

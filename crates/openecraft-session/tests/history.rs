//! Revision lines of the library items written by an editing session (roadmap 3.13 PR 2): the
//! session keeps one writer per open project and gives it to every write of the folder. A test
//! binary of its own: a record of the computer kept in memory is put in place.

use openecraft_core::engine::Origin;
use openecraft_core::model::symlib::UserSymbol;
use openecraft_core::model::Project;
use openecraft_core::sample::demo_project;
use openecraft_core::store::history::Line;
use openecraft_core::store::{layout, ProjectFolder};
use openecraft_core::working_copy::{self, Computer, Store};
use openecraft_session::session::Session;
use std::path::{Path, PathBuf};

fn install() {
    static ONCE: std::sync::Once = std::sync::Once::new();
    ONCE.call_once(|| working_copy::install(Computer::new(|| 13), Some(Store { read: Box::new(|| None), write: Box::new(|_| Ok(())) })));
}

fn temp_dir(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("openecraft-session-history-{}-{name}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    dir
}

fn open(manifest: &Path) -> Session {
    let mut s = Session::new(Project::default(), None);
    let loaded = ProjectFolder::open(manifest).unwrap().load().unwrap();
    s.replace(loaded.project, Some(manifest.display().to_string()), None);
    s
}

/// The lines of the folder's history with their segment file names.
fn lines(dir: &Path) -> Vec<(String, Line)> {
    let mut found = Vec::new();
    for client in std::fs::read_dir(dir.join("history")).into_iter().flatten().flatten() {
        for segment in std::fs::read_dir(client.path()).unwrap().flatten() {
            for text in std::fs::read_to_string(segment.path()).unwrap().lines() {
                found.push((segment.file_name().to_string_lossy().into_owned(), serde_json::from_str::<Line>(text).unwrap()));
            }
        }
    }
    found.sort_by_key(|(_, l)| l.seq);
    found
}

/// A step, folded into the files at once (a fold writes the line).
fn rename_symbol(s: &mut Session, origin: Origin, name: &str) {
    s.edit(origin, "rename_symbol", |p| p.symbols.iter_mut().find(|u| u.key == "user:x").unwrap().name = name.into());
    s.fold_now();
}

#[test]
fn the_edits_of_a_session_write_lines_of_their_front_end_and_another_open_a_segment_of_its_own() {
    install();
    let dir = temp_dir("lines");
    let mut prj = demo_project();
    prj.symbols.push(UserSymbol { key: "user:x".into(), name: "X".into(), ..Default::default() });
    ProjectFolder::create(&dir, &prj).unwrap();
    let manifest = std::fs::read_dir(&dir).unwrap().flatten().map(|e| e.path()).find(|p| layout::is_manifest(p)).unwrap();
    let mut s = open(&manifest);
    assert!(s.saves_per_operation());
    rename_symbol(&mut s, Origin::Editor, "X 1");
    // The editor's assistant and MCP endpoint run their tools as `Mcp`.
    rename_symbol(&mut s, Origin::Mcp, "X 2");
    // A step that touches no library item writes none.
    s.edit(Origin::Editor, "rename_page", |p| p.pages[0].name.push_str(" (edited)"));
    s.fold_now();
    let found = lines(&dir);
    assert_eq!(found.iter().map(|(_, l)| (l.front_end.as_str(), l.command.as_str())).collect::<Vec<_>>(), [("editor", "rename_symbol"), ("editor-agent", "rename_symbol")]);
    assert_eq!(found[0].1.library[0].hash.as_deref(), found[1].1.library[0].prev.first().map(String::as_str), "the chain links");
    assert_eq!(found[0].0, found[1].0, "one segment per session");
    // An undo is written as a change back to the hash before.
    s.undo();
    s.undo();
    s.commit(true);
    s.fold_now();
    let found = lines(&dir);
    assert_eq!(found.len(), 3);
    assert_eq!((found[2].1.front_end.as_str(), found[2].1.command.as_str()), ("editor-agent", "undo"));
    assert_eq!(found[2].1.library[0].hash, found[1].1.library[0].prev.first().cloned());
    // A fold of several steps: the line names the one that changed the symbol, not the last.
    s.edit(Origin::Mcp, "describe_symbol", |p| p.symbols.iter_mut().find(|u| u.key == "user:x").unwrap().name = "X 4".into());
    s.edit(Origin::Editor, "rename_page", |p| p.pages[0].name.push_str(" (again)"));
    assert_eq!(lines(&dir).len(), 3, "the journal holds the steps, the line follows with the fold");
    s.fold_now();
    let found = lines(&dir);
    assert_eq!(found.len(), 4);
    assert_eq!((found[3].1.front_end.as_str(), found[3].1.command.as_str()), ("editor-agent", "describe_symbol"));
    // The project opened again: a writer of its own, a segment of its own.
    let mut again = open(&manifest);
    rename_symbol(&mut again, Origin::Editor, "X 3");
    let found = lines(&dir);
    assert_eq!(found.len(), 5);
    assert_ne!(found[4].0, found[0].0);
    assert_eq!(found[4].1.copy, found[0].1.copy, "the same working copy");
    let _ = std::fs::remove_dir_all(&dir);
}

/// A lock of the history left by a program that was killed a minute ago.
fn leave_stale_lock(dir: &Path) {
    let lock = dir.join(openecraft_core::store::history::LOCK);
    std::fs::create_dir_all(lock.parent().unwrap()).unwrap();
    std::fs::write(&lock, b"killed").unwrap();
    let file = std::fs::File::options().write(true).open(&lock).unwrap();
    file.set_modified(std::time::SystemTime::now() - std::time::Duration::from_secs(60)).unwrap();
}

#[test]
fn a_lock_taken_over_is_told_with_the_notes_of_the_session() {
    install();
    let dir = temp_dir("stale");
    let mut prj = demo_project();
    prj.symbols.push(UserSymbol { key: "user:x".into(), name: "X".into(), ..Default::default() });
    ProjectFolder::create(&dir, &prj).unwrap();
    let manifest = std::fs::read_dir(&dir).unwrap().flatten().map(|e| e.path()).find(|p| layout::is_manifest(p)).unwrap();
    let mut s = open(&manifest);
    leave_stale_lock(&dir);
    rename_symbol(&mut s, Origin::Editor, "X 1");
    assert_eq!(lines(&dir).len(), 1);
    let notes = s.take_notes();
    assert!(notes.iter().any(|n| n.contains("history.lock")), "{notes:?}");
    assert!(s.take_notes().is_empty(), "told once");
    let _ = std::fs::remove_dir_all(&dir);
}

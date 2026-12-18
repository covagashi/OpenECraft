use super::*;
use crate::engine::object::{PropRef, Value};
use crate::engine::{ClientId, Op, Origin, Txn, TypedOp, PROJECT};
use crate::fsys::{Fs, MemoryFs};
use crate::sample::demo_project;
use crate::store::{ProjectFolderStore, ProjectStore};
use std::path::PathBuf;
use std::sync::Arc;

/// A project folder of the demo project on a memory file system.
fn folder() -> (Arc<MemoryFs>, PathBuf, Project) {
    let fs = MemoryFs::shared();
    let mem: Fs = fs.clone();
    let manifest = PathBuf::from("/plant/Plant.oecproj");
    ProjectFolderStore::create_in(&mem, &manifest, &demo_project()).unwrap();
    let prj = ProjectFolderStore::open_in(&mem, &manifest).unwrap().load().unwrap().project;
    (fs, manifest, prj)
}

/// The line `seq` that renames the page `page` from `before` to `after`.
fn rename(seq: u64, page: u64, before: &str, after: &str) -> String {
    let op = TypedOp::SetProp { object: page, page: PROJECT, prop: PropRef::PageName, before: Value::Text(before.into()), after: Value::Text(after.into()) };
    let txn = Txn::new(ClientId(1), Origin::Editor, "rename_page", 0, vec![Op::Typed(op)]);
    Line::at(seq, 1, "a1b2", &txn, 0).to_json()
}

fn write_segment(fs: &MemoryFs, dir: &Path, name: &str, content: &str) {
    fs.create_dir_all(&dir.join(journal::DIR)).unwrap();
    fs.write(&dir.join(journal::DIR).join(name), content.as_bytes()).unwrap();
}

#[test]
fn the_lines_after_the_folded_number_are_replayed_in_their_order() {
    let (fs, manifest, prj) = folder();
    let dir = manifest.parent().unwrap();
    let (page, name) = (prj.pages[0].id, prj.pages[0].name.clone());
    journal::write_seq(&*fs, dir, 4).unwrap();
    // Line 4 is folded; 6 comes after 5 though its segment's name comes first.
    write_segment(&fs, dir, "1-2026-12-03-a1b2.jsonl", &(rename(4, page, "folded", "x") + &rename(6, page, "B", "C")));
    write_segment(&fs, dir, "1-2026-12-03-a1b2-1.jsonl", &rename(5, page, &name, "B"));
    let pending = pending(&*fs, dir).unwrap();
    assert!(!pending.is_empty());
    let mut replayed_prj = prj.clone();
    let replayed = pending.replay(&mut replayed_prj, false);
    assert_eq!(replayed_prj.pages[0].name, "C");
    assert_eq!((replayed.seq, replayed.report.applied, replayed.report.lines), (6, 2, 2));
    assert_eq!(replayed.segments.len(), 2);
    assert!(replayed.notes().len() == 1 && replayed.errors.is_empty(), "{:?}", replayed.notes());
    // Replayed again, as after a crash before the fold: the same project.
    let mut again = replayed_prj.clone();
    let twice = super::pending(&*fs, dir).unwrap().replay(&mut again, false);
    assert!(again == replayed_prj && !twice.report.changed());
    // The fold records the number: the segments go.
    assert_eq!(drop_replayed(&*fs, dir, &replayed.segments, 5), 1, "a segment with a later line stays");
    assert_eq!(drop_replayed(&*fs, dir, &replayed.segments, 6), 1);
    assert!(super::pending(&*fs, dir).unwrap().is_empty());
}

#[test]
fn a_folder_without_a_journal_has_nothing_to_replay() {
    let (fs, manifest, _) = folder();
    let pending = pending(&*fs, manifest.parent().unwrap()).unwrap();
    assert!(pending.is_empty() && pending.segments().is_empty());
}

#[test]
fn a_segment_that_cannot_be_read_stays_and_is_named() {
    let (fs, manifest, prj) = folder();
    let dir = manifest.parent().unwrap();
    let page = prj.pages[0].id;
    // A damaged line before the end, and a torn last line (from a crash: no error).
    write_segment(&fs, dir, "1-2026-12-03-a1b2.jsonl", &("not json\n".to_string() + &rename(1, page, &prj.pages[0].name, "B")));
    write_segment(&fs, dir, "1-2026-12-03-c3d4.jsonl", &(rename(2, page, "B", "C") + "{\"v\":1,\"se"));
    let replayed = pending(&*fs, dir).unwrap().replay(&mut prj.clone(), false);
    assert_eq!(replayed.segments, ["1-2026-12-03-c3d4.jsonl"]);
    assert_eq!(replayed.errors.len(), 1);
    assert!(replayed.notes().iter().any(|n| n.contains("1-2026-12-03-a1b2.jsonl")));
}

#[test]
fn the_hash_check_finds_files_changed_since_the_last_fold() {
    let (fs, manifest, prj) = folder();
    let mem: Fs = fs.clone();
    let store = ProjectFolderStore::open_in(&mem, &manifest).unwrap();
    assert_eq!(store.changed_since_fold(), Some(Vec::new()));
    // Another program (a git pull) writes a page.
    let page = manifest.parent().unwrap().join(format!("pages/{}.json", prj.pages[0].id));
    let mut content = fs.read(&page).unwrap();
    content.extend_from_slice(b"\n");
    fs.write(&page, &content).unwrap();
    // The files as read are those of the process; a new read sees the change.
    let store = ProjectFolderStore::open_in(&mem, &manifest).unwrap();
    let _ = store.load().unwrap();
    assert_eq!(store.changed_since_fold().map(|c| c.len()), Some(1));
}

#[test]
fn the_lines_of_a_running_session_are_left_to_it() {
    let (_, _, mut prj) = folder();
    let (page, name) = (prj.pages[0].id, prj.pages[0].name.clone());
    let fs = crate::fsys::Native;
    let dir = std::env::temp_dir().join(format!("openecraft-replay-{}-live", std::process::id()));
    _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(dir.join(journal::DIR)).unwrap();
    // A program killed before its fold wrote 5 and 7; one that runs now wrote 6 between them.
    std::fs::write(dir.join(journal::DIR).join("1-2026-12-03-dead.jsonl"), rename(5, page, &name, "B") + &rename(7, page, "Live", "C")).unwrap();
    std::fs::write(dir.join(journal::DIR).join("2-2026-12-03-live.jsonl"), rename(6, page, "B", "Live")).unwrap();
    std::fs::write(dir.join(journal::DIR).join(journal::live_name(1, "dead")), "").unwrap();
    let held = fs.hold(&dir.join(journal::DIR).join(journal::live_name(2, "live"))).unwrap();
    assert!(journal::is_live(&fs, &dir, "2-2026-12-03-live.jsonl") && !journal::is_live(&fs, &dir, "1-2026-12-03-dead.jsonl"));
    let pending = pending(&fs, &dir).unwrap();
    assert!(pending.has_live());
    assert_eq!(pending.segments(), ["1-2026-12-03-dead.jsonl"], "the running session's segment is not dropped");
    let replayed = pending.replay(&mut prj, false);
    assert_eq!(replayed.seq, 5, "below the running session's first line: a fold recording it leaves that line pending");
    assert_eq!(replayed.notes().len(), 3, "replayed, a conflict (7 expects the running session's value) and the running session");
    assert_eq!(drop_replayed(&fs, &dir, &replayed.segments, replayed.seq), 0, "line 7 is above the number: replayed again next time");
    assert_eq!(journal::live_floor(&fs, &dir, None), Some(6), "a fold records no number from 6 on");
    assert_eq!(journal::live_floor(&fs, &dir, Some((2, "live"))), None, "but that of the running session itself");
    drop(held);
    assert!(!journal::is_live(&fs, &dir, "2-2026-12-03-live.jsonl"), "a lock no program holds");
    assert_eq!(drop_replayed(&fs, &dir, &replayed.segments, 7), 1);
    assert!(!dir.join(journal::DIR).join(journal::live_name(1, "dead")).exists(), "the lock file of the killed program goes with its segment");
    _ = std::fs::remove_dir_all(&dir);
}

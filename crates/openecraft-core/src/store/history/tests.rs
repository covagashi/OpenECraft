use super::*;
use crate::fsys::{self, MemoryFs};
use crate::model::forms::Form;
use crate::model::symlib::UserSymbol;
use crate::model::Project;
use crate::sample::demo_project;
use crate::store::layout::{ProjectFolder, ProjectFolderStore};
use crate::store::{Changeset, ProjectStore};

fn record() -> Arc<Mutex<Computer>> {
    Arc::default()
}

/// A writer of an editing session `name` keeping its working copy in `rec`, with a clock at
/// the time of the memory file system (no lock it meets is stale).
fn editor(rec: &Arc<Mutex<Computer>>, name: &str) -> Writer {
    let mut w = Writer::new(Origin::Editor, Name::Session(name.into())).with_record(rec.clone());
    w.now_ms = || 0;
    w.author = "ann".into();
    w
}

fn cli(rec: &Arc<Mutex<Computer>>) -> Writer {
    let mut w = Writer::new(Origin::Cli, Name::Branch).with_record(rec.clone());
    w.now_ms = || 0;
    w
}

fn with_items() -> Project {
    let mut prj = demo_project();
    prj.symbols.push(UserSymbol { key: "user:x".into(), name: "X".into(), ..Default::default() });
    prj.forms.title_blocks.push(Form { name: "TB".into(), ..Default::default() });
    prj
}

fn create(fs: &Fs, manifest: &Path, prj: &Project) {
    ProjectFolderStore::create_in(fs, manifest, prj).unwrap();
}

/// Writes what changed from `before` to `after` into the folder as one commit.
fn commit(fs: &Fs, manifest: &Path, before: &Project, after: &Project, writer: &mut Writer) -> crate::store::Saved {
    let mut store = ProjectFolderStore::open_in(fs, manifest).unwrap();
    store.load().unwrap();
    store.commit_with(&Changeset::between(Some(before), after).unwrap(), Some(writer)).unwrap()
}

/// The lines of the folder's history by segment (path below the folder).
fn lines(fs: &dyn FileSystem, dir: &Path) -> Vec<(String, Line)> {
    let mut found = Vec::new();
    for client in fs.list(&dir.join(DIR)).unwrap_or_default() {
        for segment in fs.list(&client.path).unwrap_or_default() {
            let text = String::from_utf8(fs.read(&segment.path).unwrap()).unwrap();
            for line in text.lines() {
                found.push((format!("{DIR}/{}/{}", client.name, segment.name), serde_json::from_str::<Line>(line).unwrap()));
            }
        }
    }
    found.sort_by(|a, b| (&a.0, a.1.seq).cmp(&(&b.0, b.1.seq)));
    found
}

fn hash_of(prj: &Project, kind: &str, key: &str) -> Item {
    library::items(prj).unwrap().items.into_iter().find(|i| i.kind == kind && i.key == key).unwrap()
}

/// The files of a memory file system below `dir`, by path below it.
fn files_below(memory: &MemoryFs, dir: &Path) -> BTreeMap<String, Vec<u8>> {
    memory.files().into_iter().filter_map(|p| p.strip_prefix(dir).ok().map(|r| (r.to_string_lossy().replace('\\', "/"), p.clone()))).map(|(rel, p)| (rel, memory.read(&p).unwrap())).collect()
}

/// Copies the files below `from` to `to` (a clone, a copy by hand).
fn copy_tree(fs: &Fs, memory: &MemoryFs, from: &Path, to: &Path) {
    for (rel, bytes) in files_below(memory, from) {
        let path = to.join(&rel);
        fs.create_dir_all(path.parent().unwrap()).unwrap();
        fs.write(&path, &bytes).unwrap();
    }
}

fn remove_tree(fs: &Fs, memory: &MemoryFs, dir: &Path) {
    for (rel, _) in files_below(memory, dir) {
        fs.remove_file(&dir.join(rel)).unwrap();
    }
}

fn git(fs: &Fs, repo: &Path, branch: &str) {
    fs.create_dir_all(&repo.join(".git")).unwrap();
    fs.write(&repo.join(".git/HEAD"), format!("ref: refs/heads/{branch}\n").as_bytes()).unwrap();
}

fn rename_symbol(prj: &Project) -> Project {
    let mut next = prj.clone();
    next.symbols.iter_mut().find(|s| s.key == "user:x").unwrap().name = "X changed".into();
    next
}

#[test]
fn an_edit_a_rename_and_a_removal_write_one_entry_each_and_an_unchanged_save_none() {
    let memory = MemoryFs::shared();
    let fs: Fs = memory.clone();
    let manifest = PathBuf::from("/mem/edit/plant/Plant.oecproj");
    let dir = manifest.parent().unwrap();
    let rec = record();
    let mut w = editor(&rec, "s1");
    let prj = with_items();
    create(&fs, &manifest, &prj);
    assert!(lines(&*fs, dir).is_empty(), "a new folder starts without history");

    // An edit: one line, one entry with the old and the new hash.
    let edited = rename_symbol(&prj);
    w.set_origin(Origin::Editor);
    w.command = "edit_symbol".into();
    commit(&fs, &manifest, &prj, &edited, &mut w);
    let (old, new) = (hash_of(&prj, "symbol", "user:x"), hash_of(&edited, "symbol", "user:x"));
    let found = lines(&*fs, dir);
    assert_eq!(found.len(), 1);
    let (segment, line) = &found[0];
    assert_eq!(line.library, [Entry { kind: "symbol".into(), id: new.id.clone(), key: "user:x".into(), hash: Some(new.hash.clone()), prev: vec![old.hash.clone()] }]);
    assert_ne!(old.hash, new.hash);
    assert_eq!((line.v, line.seq, line.client.as_str(), line.front_end.as_str(), line.author.as_str(), line.command.as_str()), (1, 1, "0", "editor", "ann", "edit_symbol"));
    assert_eq!(line.time, "1970-01-01T00:00:00.000Z");
    let copy = w.copy().unwrap().to_string();
    assert_eq!((copy.len(), line.copy.as_str(), line.session.clone()), (8, copy.as_str(), format!("{copy}-s1")));
    assert_eq!(*segment, format!("history/0/1970-01-01-{copy}-s1.jsonl"));
    assert!(!fs.exists(&dir.join(LOCK)), "the lock is given back");

    // A rename of a title block: one entry, the same ID under a new key and a new hash.
    let mut renamed = edited.clone();
    renamed.forms.title_blocks.iter_mut().find(|f| f.name == "TB").unwrap().name = "TB new".into();
    renamed.follow_library_ids(&edited);
    commit(&fs, &manifest, &edited, &renamed, &mut w);
    let (before, after) = (hash_of(&edited, "title_block", "TB"), hash_of(&renamed, "title_block", "TB new"));
    assert_eq!(before.id, after.id);
    let found = lines(&*fs, dir);
    assert_eq!(found.len(), 2);
    assert_eq!(found[1].1.library, [Entry { kind: "title_block".into(), id: after.id.clone(), key: "TB new".into(), hash: Some(after.hash.clone()), prev: vec![before.hash.clone()] }]);
    assert_eq!(found[1].1.seq, 2);

    // A removal: a tombstone.
    let mut removed = renamed.clone();
    removed.symbols.retain(|s| s.key != "user:x");
    commit(&fs, &manifest, &renamed, &removed, &mut w);
    let found = lines(&*fs, dir);
    assert_eq!(found.len(), 3);
    assert_eq!(found[2].1.library, [Entry { kind: "symbol".into(), id: new.id.clone(), key: "user:x".into(), hash: None, prev: vec![new.hash.clone()] }]);

    // A save of what the folder holds: no line; an edit of no library item: none either.
    ProjectFolderStore::open_in(&fs, &manifest).unwrap().save_with(&removed, Some(&mut w)).unwrap();
    let mut page_only = removed.clone();
    page_only.pages[0].name.push_str(" (edited)");
    commit(&fs, &manifest, &removed, &page_only, &mut w);
    assert_eq!(lines(&*fs, dir).len(), 3);
    // An added item: an entry without a previous hash.
    let mut added = page_only.clone();
    added.symbols.push(UserSymbol { key: "user:y".into(), name: "Y".into(), ..Default::default() });
    ProjectFolderStore::open_in(&fs, &manifest).unwrap().save_with(&added, Some(&mut w)).unwrap();
    let found = lines(&*fs, dir);
    assert_eq!(found.len(), 4);
    assert_eq!((found[3].1.library[0].key.as_str(), found[3].1.library[0].prev.len(), found[3].1.command.as_str()), ("user:y", 0, "edit_symbol"));
}

#[test]
fn a_file_another_program_changed_makes_no_entry() {
    let memory = MemoryFs::shared();
    let fs: Fs = memory.clone();
    let manifest = PathBuf::from("/mem/foreign/plant/Plant.oecproj");
    let dir = manifest.parent().unwrap();
    let rec = record();
    let mut w = editor(&rec, "s1");
    let prj = with_items();
    create(&fs, &manifest, &prj);
    let mut store = ProjectFolderStore::open_in(&fs, &manifest).unwrap();
    store.load().unwrap();
    // Another program (a pull) changes the file of the symbol.
    let file = memory.files().into_iter().find(|p| p.to_string_lossy().replace('\\', "/").contains("library/general/symbol/")).unwrap();
    let theirs = String::from_utf8(fs.read(&file).unwrap()).unwrap().replace("\"X\"", "\"X theirs\"");
    fs.write(&file, theirs.as_bytes()).unwrap();
    let saved = store.commit_with(&Changeset::between(Some(&prj), &rename_symbol(&prj)).unwrap(), Some(&mut w)).unwrap();
    assert_eq!(saved.foreign, 1);
    assert!(lines(&*fs, dir).is_empty());
    assert_eq!(fs.read(&file).unwrap(), theirs.as_bytes(), "kept as the other program left it");
}

#[test]
fn two_editor_opens_write_two_segments_and_command_line_runs_of_a_day_and_branch_one() {
    let memory = MemoryFs::shared();
    let fs: Fs = memory.clone();
    let repo = PathBuf::from("/mem/segments");
    let manifest = repo.join("plant/Plant.oecproj");
    let dir = manifest.parent().unwrap();
    git(&fs, &repo, "feature/x");
    let rec = record();
    let mut prj = with_items();
    create(&fs, &manifest, &prj);
    for open in ["a", "b"] {
        let mut changed = prj.clone();
        changed.symbols.iter_mut().find(|s| s.key == "user:x").unwrap().name = format!("X {open}");
        commit(&fs, &manifest, &prj, &changed, &mut editor(&rec, open));
        prj = changed;
    }
    for run in 0..2 {
        let mut changed = prj.clone();
        changed.symbols.iter_mut().find(|s| s.key == "user:x").unwrap().name = format!("X run {run}");
        commit(&fs, &manifest, &prj, &changed, &mut cli(&rec));
        prj = changed;
    }
    let found = lines(&*fs, dir);
    let segments: BTreeSet<&str> = found.iter().map(|(s, _)| s.as_str()).collect();
    assert_eq!(segments.len(), 3, "{segments:?}");
    let copy = found[0].1.copy.clone();
    assert!(found.iter().all(|(_, l)| l.copy == copy), "one working copy");
    let cli_lines: Vec<&Line> = found.iter().filter(|(s, _)| s.ends_with(&format!("{copy}-cli-feature+x.jsonl"))).map(|(_, l)| l).collect();
    assert_eq!(cli_lines.len(), 2, "both runs append to the segment of the day and branch");
    assert!(cli_lines.iter().all(|l| l.front_end == "cli"));
    let seqs: Vec<u64> = found.iter().map(|(_, l)| l.seq).collect::<BTreeSet<_>>().into_iter().collect();
    assert_eq!(seqs, [1, 2, 3, 4], "the working copy counts on across writers");
}

#[test]
fn two_clones_on_one_computer_write_segments_of_their_own_that_merge_without_a_common_file() {
    let memory = MemoryFs::shared();
    let fs: Fs = memory.clone();
    let (a, b) = (PathBuf::from("/mem/clones/a"), PathBuf::from("/mem/clones/b"));
    let prj = with_items();
    create(&fs, &a.join("plant/Plant.oecproj"), &prj);
    copy_tree(&fs, &memory, &a, &b);
    git(&fs, &a, "main");
    git(&fs, &b, "main");
    // One computer record, the same client number (a shortcut of 3.28), the same branch and day.
    let rec = record();
    for (clone, n) in [(&a, 1), (&b, 2), (&a, 3)] {
        let manifest = clone.join("plant/Plant.oecproj");
        let before = ProjectFolderStore::open_in(&fs, &manifest).unwrap().load().unwrap().project;
        let mut changed = before.clone();
        changed.symbols.iter_mut().find(|s| s.key == "user:x").unwrap().name = format!("X {n}");
        commit(&fs, &manifest, &before, &changed, &mut cli(&rec));
    }
    let (in_a, in_b) = (lines(&*fs, &a.join("plant")), lines(&*fs, &b.join("plant")));
    let files = |found: &[(String, Line)]| found.iter().map(|(s, _)| s.clone()).collect::<BTreeSet<_>>();
    assert!(files(&in_a).is_disjoint(&files(&in_b)), "{:?} {:?}", files(&in_a), files(&in_b));
    let pairs: Vec<(String, u64)> = in_a.iter().chain(&in_b).map(|(_, l)| (l.copy.clone(), l.seq)).collect();
    assert_eq!(pairs.iter().collect::<BTreeSet<_>>().len(), pairs.len(), "no (copy, seq) twice: {pairs:?}");
    assert_ne!(in_a[0].1.copy, in_b[0].1.copy);
}

#[test]
fn a_reclone_counts_on_above_its_segments_and_a_copy_by_hand_gets_a_new_copy() {
    let memory = MemoryFs::shared();
    let fs: Fs = memory.clone();
    let (here, remote, copied) = (PathBuf::from("/mem/reclone/here"), PathBuf::from("/mem/reclone/remote"), PathBuf::from("/mem/reclone/copied"));
    let manifest = here.join("Plant.oecproj");
    let mut prj = with_items();
    create(&fs, &manifest, &prj);
    let rec = record();
    let record_before = rec.lock().unwrap().clone();
    let edit = |prj: &mut Project, rec: &Arc<Mutex<Computer>>, n: u32| {
        let mut changed = prj.clone();
        changed.symbols.iter_mut().find(|s| s.key == "user:x").unwrap().name = format!("X {n}");
        commit(&fs, &manifest, prj, &changed, &mut editor(rec, &format!("s{n}")));
        *prj = changed;
    };
    edit(&mut prj, &rec, 1);
    edit(&mut prj, &rec, 2);
    let copy = lines(&*fs, &here)[0].1.copy.clone();
    // Pushed, the folder deleted and cloned again at the same place.
    copy_tree(&fs, &memory, &here, &remote);
    remove_tree(&fs, &memory, &here);
    copy_tree(&fs, &memory, &remote, &here);
    edit(&mut prj, &rec, 3);
    let last = lines(&*fs, &here).into_iter().map(|(_, l)| l).max_by_key(|l| l.seq).unwrap();
    assert_eq!((last.copy.as_str(), last.seq), (copy.as_str(), 3));
    // A record set back to before the lines (restored from a backup): still above them.
    let mut old = record_before.clone();
    old.keep_copy(&prj_key(&fs, &manifest), &fs.canonicalize(&here).unwrap().display().to_string(), &CopyRecord { id: copy.clone(), seq: 0 });
    let set_back = Arc::new(Mutex::new(old));
    edit(&mut prj, &set_back, 4);
    let last = lines(&*fs, &here).into_iter().map(|(_, l)| l).max_by_key(|l| l.seq).unwrap();
    assert_eq!((last.copy.as_str(), last.seq), (copy.as_str(), 4));
    // The record deleted: a new working copy, whose numbers never meet the old ones.
    edit(&mut prj, &record(), 5);
    let all: Vec<Line> = lines(&*fs, &here).into_iter().map(|(_, l)| l).collect();
    let pairs: BTreeSet<(String, u64)> = all.iter().map(|l| (l.copy.clone(), l.seq)).collect();
    assert_eq!(pairs.len(), all.len());
    assert!(all.iter().any(|l| l.copy != copy));
    // A folder copied by hand to another place gets a new copy.
    copy_tree(&fs, &memory, &here, &copied);
    let copied_manifest = copied.join("Plant.oecproj");
    let before = ProjectFolderStore::open_in(&fs, &copied_manifest).unwrap().load().unwrap().project;
    let mut changed = before.clone();
    changed.symbols.iter_mut().find(|s| s.key == "user:x").unwrap().name = "X copied".into();
    commit(&fs, &copied_manifest, &before, &changed, &mut editor(&rec, "c"));
    let mine: Vec<Line> = lines(&*fs, &copied).into_iter().map(|(_, l)| l).filter(|l| l.session.ends_with("-c")).collect();
    assert_eq!(mine.len(), 1);
    assert_ne!(mine[0].copy, copy);
}

fn prj_key(fs: &Fs, manifest: &Path) -> String {
    ProjectFolder::open_in(fs, manifest).unwrap().manifest.id
}

fn entry(n: usize) -> Vec<Entry> {
    vec![Entry { kind: "symbol".into(), id: format!("id{n}"), key: format!("k{n}"), hash: Some(format!("{n:064x}")), prev: Vec::new() }]
}

#[test]
fn two_writers_that_interleave_keep_every_line() {
    let memory = MemoryFs::shared();
    let fs: Fs = memory.clone();
    let dir = PathBuf::from("/mem/interleave/plant");
    fs.create_dir_all(&dir).unwrap();
    let rec = record();
    let threads: Vec<_> = (0..2)
        .map(|t| {
            let (fs, dir, rec) = (fs.clone(), dir.clone(), rec.clone());
            std::thread::spawn(move || {
                let mut w = cli(&rec);
                w.wait = Duration::from_secs(10);
                for n in 0..20 {
                    w.record(&fs, &dir, "p", entry(t * 100 + n));
                }
                assert_eq!(w.pending(), 0);
            })
        })
        .collect();
    threads.into_iter().for_each(|t| t.join().unwrap());
    let found = lines(&*fs, &dir);
    assert_eq!(found.len(), 40, "both writers' lines are kept");
    assert_eq!(found.iter().map(|(_, l)| l.seq).collect::<BTreeSet<_>>().len(), 40);
}

#[test]
fn a_held_lock_is_waited_for_and_a_stale_one_is_taken_over_and_reported() {
    let memory = MemoryFs::shared();
    let fs: Fs = memory.clone();
    let dir = PathBuf::from("/mem/lock/plant");
    fs.create_dir_all(&dir.join("journal")).unwrap();
    let rec = record();
    // Held by another writer, given back after a moment: waited for.
    let held = fsys::Lock::take(&fs, &dir.join(LOCK), "other").unwrap();
    let release = std::thread::spawn(move || {
        std::thread::sleep(Duration::from_millis(100));
        drop(held);
    });
    let mut w = cli(&rec);
    w.wait = Duration::from_secs(5);
    w.record(&fs, &dir, "p", entry(1));
    release.join().unwrap();
    assert_eq!((w.pending(), lines(&*fs, &dir).len()), (0, 1));
    assert!(w.take_notes().is_empty());
    // Held longer than the writer waits: the line stays pending for the next save.
    let held = fsys::Lock::take(&fs, &dir.join(LOCK), "other").unwrap();
    w.wait = Duration::ZERO;
    w.record(&fs, &dir, "p", entry(2));
    assert_eq!((w.pending(), lines(&*fs, &dir).len()), (1, 1));
    // Older than 30 s: left by a killed program, taken over and reported once.
    w.now_ms = || 31_000;
    w.record(&fs, &dir, "p", entry(3));
    assert_eq!((w.pending(), lines(&*fs, &dir).len()), (0, 3));
    let notes = w.take_notes();
    assert_eq!(notes.len(), 1, "{notes:?}");
    assert!(w.take_notes().is_empty());
    drop(held);
}

#[test]
fn a_line_that_cannot_be_written_goes_with_the_next_save_or_when_the_writer_closes() {
    let memory = MemoryFs::shared();
    let fs: Fs = memory.clone();
    let dir = PathBuf::from("/mem/retry/plant");
    fs.create_dir_all(&dir).unwrap();
    let rec = record();
    let mut w = cli(&rec);
    // `history` is a file: no segment can be made.
    fs.write(&dir.join(DIR), b"in the way").unwrap();
    w.record(&fs, &dir, "p", entry(1));
    assert_eq!(w.pending(), 1);
    fs.remove_file(&dir.join(DIR)).unwrap();
    w.record(&fs, &dir, "p", entry(2));
    assert_eq!((w.pending(), lines(&*fs, &dir).len()), (0, 2));
    // Pending when the session closes: written then.
    let held = fsys::Lock::take(&fs, &dir.join(LOCK), "other").unwrap();
    w.wait = Duration::ZERO;
    w.record(&fs, &dir, "p", entry(3));
    assert_eq!(w.pending(), 1);
    drop(held);
    drop(w);
    assert_eq!(lines(&*fs, &dir).len(), 3);
    // One that still cannot be written is given up and counted.
    let mut w = cli(&rec);
    w.wait = Duration::ZERO;
    let held = fsys::Lock::take(&fs, &dir.join(LOCK), "other").unwrap();
    w.record(&fs, &dir, "p", entry(4));
    w.close();
    assert_eq!((w.pending(), w.dropped()), (0, 1));
    drop(held);
}

#[test]
fn a_line_that_failed_draws_its_number_again_after_another_writer_of_the_copy() {
    let memory = MemoryFs::shared();
    let fs: Fs = memory.clone();
    let dir = PathBuf::from("/mem/redraw/plant");
    fs.create_dir_all(&dir).unwrap();
    let rec = record();
    let mut ed = editor(&rec, "s1");
    fs.write(&dir.join(DIR), b"in the way").unwrap();
    ed.record(&fs, &dir, "p", entry(1));
    assert_eq!(ed.pending(), 1);
    fs.remove_file(&dir.join(DIR)).unwrap();
    // The command line writes to the same copy while the editor's line waits.
    let mut c = cli(&rec);
    c.record(&fs, &dir, "p", entry(2));
    ed.record(&fs, &dir, "p", Vec::new());
    let found = lines(&*fs, &dir);
    assert_eq!(found.len(), 2);
    assert_eq!(found.iter().map(|(_, l)| l.copy.clone()).collect::<BTreeSet<_>>().len(), 1, "one working copy");
    assert_eq!(found.iter().map(|(_, l)| l.seq).collect::<BTreeSet<_>>(), BTreeSet::from([1, 2]), "{found:?}");
}

#[test]
fn save_as_and_an_import_start_without_history_and_the_first_change_names_the_hash_it_came_with() {
    let memory = MemoryFs::shared();
    let fs: Fs = memory.clone();
    let prj = with_items();
    let came_with = hash_of(&prj, "symbol", "user:x");
    // Save as into a new folder, and an import of a project file.
    let save_as = PathBuf::from("/mem/new/save-as/Plant.oecproj");
    ProjectFolderStore::create_in(&fs, &save_as, &prj).unwrap();
    let source = PathBuf::from("/mem/new/plant.oec");
    fs.create_dir_all(source.parent().unwrap()).unwrap();
    fs.write(&source, prj.to_json().as_bytes()).unwrap();
    ProjectFolder::import_in(&fs, &source, Path::new("/mem/new/imported")).unwrap();
    let imported = memory.files().into_iter().find(|p| p.starts_with("/mem/new/imported") && p.extension().is_some_and(|e| e == "oecproj")).unwrap();
    let rec = record();
    for manifest in [save_as, imported] {
        let dir = manifest.parent().unwrap();
        assert!(!fs.exists(&dir.join(DIR)), "{}", dir.display());
        let before = ProjectFolderStore::open_in(&fs, &manifest).unwrap().load().unwrap().project;
        commit(&fs, &manifest, &before, &rename_symbol(&before), &mut editor(&rec, "s"));
        let found = lines(&*fs, dir);
        assert_eq!(found.len(), 1);
        assert_eq!(found[0].1.library[0].prev, vec![came_with.hash.clone()]);
    }
}

#[test]
fn a_save_with_a_writer_leaves_every_file_outside_the_history_as_a_save_without_one() {
    let rec = record();
    for example in crate::sample::EXAMPLES {
        let prj = (example.build)();
        let manifest = PathBuf::from(format!("/mem/examples/{}/Plant.oecproj", example.key));
        let dir = manifest.parent().unwrap();
        let (with, without) = (MemoryFs::shared(), MemoryFs::shared());
        let (with_fs, without_fs): (Fs, Fs) = (with.clone(), without.clone());
        create(&with_fs, &manifest, &prj);
        copy_tree(&without_fs, &with, dir, dir);
        let created = files_below(&with, dir);
        // An edit of library items: one added, one changed.
        let mut edited = prj.clone();
        edited.symbols.push(UserSymbol { key: "user:new".into(), name: "New".into(), ..Default::default() });
        if let Some(form) = edited.forms.title_blocks.first_mut() {
            form.name.push_str(" changed");
        }
        edited.follow_library_ids(&prj);
        let mut w = editor(&rec, example.key);
        ProjectFolderStore::open_in(&with_fs, &manifest).unwrap().save_with(&edited, Some(&mut w)).unwrap();
        ProjectFolderStore::open_in(&without_fs, &manifest).unwrap().save_with(&edited, None).unwrap();
        let outside = |files: BTreeMap<String, Vec<u8>>| files.into_iter().filter(|(rel, _)| !rel.starts_with("history/")).collect::<BTreeMap<_, _>>();
        let (a, b) = (outside(files_below(&with, dir)), outside(files_below(&without, dir)));
        assert_eq!(a.keys().collect::<Vec<_>>(), b.keys().collect::<Vec<_>>(), "{}", example.key);
        for (rel, bytes) in &a {
            assert!(bytes == &b[rel], "{}: {rel} differs with a writer", example.key);
        }
        assert!(!lines(&*with_fs, dir).is_empty(), "{}", example.key);
        assert!(!a.contains_key(LOCK));
        // The item files of the example that were not edited are those written when it was created.
        for (rel, bytes) in created.iter().filter(|(rel, _)| rel.starts_with("library/") && !rel.contains("title_block") && !rel.ends_with(".order.json")) {
            assert!(a.get(rel) == Some(bytes), "{}: {rel}", example.key);
        }
    }
}

#[test]
fn the_branch_of_a_folder_is_read_from_the_head_of_its_work_tree() {
    let memory = MemoryFs::shared();
    let fs: Fs = memory.clone();
    let dir = PathBuf::from("/mem/branch/repo/plant");
    fs.create_dir_all(&dir).unwrap();
    assert_eq!(branch_name(&*fs, &dir), "cli");
    git(&fs, Path::new("/mem/branch/repo"), "main");
    assert_eq!(branch_name(&*fs, &dir), "cli-main");
    fs.write(Path::new("/mem/branch/repo/.git/HEAD"), b"0123456789abcdef0123456789abcdef01234567\n").unwrap();
    assert_eq!(branch_name(&*fs, &dir), "cli-detached");
    // A worktree: `.git` is a file naming the git folder.
    let worktree = PathBuf::from("/mem/branch/wt/plant");
    fs.create_dir_all(&worktree).unwrap();
    fs.create_dir_all(Path::new("/mem/branch/repo/.git/worktrees/wt")).unwrap();
    fs.write(Path::new("/mem/branch/repo/.git/worktrees/wt/HEAD"), b"ref: refs/heads/feat/a b\n").unwrap();
    fs.write(Path::new("/mem/branch/wt/.git"), b"gitdir: /mem/branch/repo/.git/worktrees/wt\n").unwrap();
    assert_eq!(branch_name(&*fs, &worktree), "cli-feat+a_b");
}

#[test]
fn the_front_end_of_a_line_is_the_origin_of_its_edits() {
    let mut w = Writer::editor();
    w.set_origin(Origin::Mcp);
    assert_eq!(w.front_end, "editor-agent");
    w.set_origin(Origin::Editor);
    assert_eq!(w.front_end, "editor");
    let mut w = Writer::cli();
    assert_eq!(w.front_end, "cli");
    w.set_origin(Origin::Mcp);
    assert_eq!(w.front_end, "mcp");
}

#[test]
fn a_writer_open_across_a_branch_switch_writes_the_lines_after_it_to_a_segment_of_the_new_branch() {
    let memory = MemoryFs::shared();
    let fs: Fs = memory.clone();
    let repo = PathBuf::from("/mem/switch");
    let dir = repo.join("plant");
    fs.create_dir_all(&dir).unwrap();
    let rec = record();
    for (n, mut w) in [cli(&rec), editor(&rec, "s")].into_iter().enumerate() {
        git(&fs, &repo, "feat/a");
        w.record(&fs, &dir, "p", entry(n * 10 + 1));
        git(&fs, &repo, "feat/b");
        w.record(&fs, &dir, "p", entry(n * 10 + 2));
        w.record(&fs, &dir, "p", entry(n * 10 + 3));
    }
    let found = lines(&*fs, &dir);
    let segment_of = |n: usize| found.iter().find(|(_, l)| l.library[0].id == format!("id{n}")).map(|(s, _)| s.clone()).unwrap();
    // The command line: the segment of each branch.
    assert!(segment_of(1).ends_with("-cli-feat+a.jsonl"), "{}", segment_of(1));
    assert!(segment_of(2).ends_with("-cli-feat+b.jsonl"), "{}", segment_of(2));
    assert_eq!(segment_of(2), segment_of(3));
    // The editor: a new session name after the switch, kept while the branch stays.
    assert!(segment_of(11).ends_with("-s.jsonl"), "{}", segment_of(11));
    assert_ne!(segment_of(12), segment_of(11));
    assert_eq!(segment_of(12), segment_of(13));
    let seqs: BTreeSet<u64> = found.iter().map(|(_, l)| l.seq).collect();
    assert_eq!(seqs.len(), 6, "the working copy counts on across the switch");
}

#[test]
fn a_reftable_head_and_a_relative_gitdir_give_the_branch_or_plain_cli() {
    let memory = MemoryFs::shared();
    let fs: Fs = memory.clone();
    // A reftable repository: the `HEAD` file names no branch.
    let dir = PathBuf::from("/mem/reftable/plant");
    fs.create_dir_all(&dir).unwrap();
    fs.create_dir_all(Path::new("/mem/reftable/.git/reftable")).unwrap();
    fs.write(Path::new("/mem/reftable/.git/HEAD"), b"ref: refs/heads/.invalid\n").unwrap();
    assert_eq!(branch_name(&*fs, &dir), "cli");
    // A submodule: `.git` names its git folder relative to the work tree.
    let sub = PathBuf::from("/mem/super/sub/plant");
    fs.create_dir_all(&sub).unwrap();
    fs.create_dir_all(Path::new("/mem/super/.git/modules/sub")).unwrap();
    fs.write(Path::new("/mem/super/.git/modules/sub/HEAD"), b"ref: refs/heads/main\n").unwrap();
    fs.write(Path::new("/mem/super/sub/.git"), b"gitdir: ../.git/modules/sub\n").unwrap();
    assert_eq!(branch_name(&*fs, &sub), "cli-main");
}

#[test]
fn a_relative_gitdir_on_the_disk_gives_the_branch() {
    // On Windows the canonical path has the verbatim prefix, under which `..` does not resolve.
    let root = std::env::temp_dir().join(format!("openecraft-history-gitdir-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    let sub = root.join("super/sub/plant");
    std::fs::create_dir_all(&sub).unwrap();
    std::fs::create_dir_all(root.join("super/.git/modules/sub")).unwrap();
    std::fs::write(root.join("super/.git/modules/sub/HEAD"), b"ref: refs/heads/feat/x\n").unwrap();
    std::fs::write(root.join("super/sub/.git"), b"gitdir: ../.git/modules/sub\n").unwrap();
    assert_eq!(branch_name(&crate::fsys::Native, &sub), "cli-feat+x");
    let _ = std::fs::remove_dir_all(&root);
}

/// A file system that refuses page files while `fail` is set: their new content beside them with
/// `at_once` (a full disk), else only the rename into their place (a page held open).
#[derive(Debug)]
struct PagesFail {
    inner: Arc<MemoryFs>,
    fail: std::sync::atomic::AtomicBool,
    at_once: bool,
    /// Reads of the files whose path ends so are refused too (empty: none).
    unreadable: &'static str,
}

impl PagesFail {
    fn refuses(&self, path: &Path) -> bool {
        self.fail.load(std::sync::atomic::Ordering::SeqCst) && path.to_string_lossy().replace('\\', "/").contains("/pages/")
    }
}

impl FileSystem for PagesFail {
    fn read(&self, path: &Path) -> std::io::Result<Vec<u8>> {
        if !self.unreadable.is_empty() && path.to_string_lossy().ends_with(self.unreadable) {
            return Err(ErrorKind::PermissionDenied.into());
        }
        self.inner.read(path)
    }
    fn write(&self, path: &Path, bytes: &[u8]) -> std::io::Result<()> {
        if self.at_once && self.refuses(path) {
            return Err(ErrorKind::PermissionDenied.into());
        }
        self.inner.write(path, bytes)
    }
    fn create_new(&self, path: &Path, bytes: &[u8]) -> std::io::Result<()> {
        self.inner.create_new(path, bytes)
    }
    fn rename(&self, from: &Path, to: &Path) -> std::io::Result<()> {
        if self.refuses(to) {
            return Err(ErrorKind::PermissionDenied.into());
        }
        self.inner.rename(from, to)
    }
    fn remove_file(&self, path: &Path) -> std::io::Result<()> {
        self.inner.remove_file(path)
    }
    fn remove_dir(&self, path: &Path) -> std::io::Result<()> {
        self.inner.remove_dir(path)
    }
    fn create_dir_all(&self, path: &Path) -> std::io::Result<()> {
        self.inner.create_dir_all(path)
    }
    fn list(&self, dir: &Path) -> std::io::Result<Vec<fsys::Entry>> {
        self.inner.list(dir)
    }
    fn stat(&self, path: &Path) -> std::io::Result<fsys::Stat> {
        self.inner.stat(path)
    }
    fn flush(&self, path: &Path) -> std::io::Result<()> {
        self.inner.flush(path)
    }
    fn canonicalize(&self, path: &Path) -> std::io::Result<PathBuf> {
        self.inner.canonicalize(path)
    }
    fn id(&self) -> u64 {
        self.inner.id()
    }
}

#[test]
fn a_commit_that_stops_in_its_step_keeps_its_line_and_one_that_did_not_begin_has_none() {
    for at_once in [true, false] {
        let memory = MemoryFs::shared();
        let failing = Arc::new(PagesFail { inner: memory.clone(), fail: false.into(), at_once, unreadable: "" });
        let fs: Fs = failing.clone();
        let manifest = PathBuf::from(format!("/mem/failing-{at_once}/plant/Plant.oecproj"));
        let dir = manifest.parent().unwrap();
        let rec = record();
        let mut w = editor(&rec, "s");
        let prj = with_items();
        create(&fs, &manifest, &prj);
        // The symbol and a page in one step.
        let mut edited = rename_symbol(&prj);
        edited.pages[0].name.push_str(" (edited)");
        w.command = "edit_both".into();
        failing.fail.store(true, std::sync::atomic::Ordering::SeqCst);
        let mut store = ProjectFolderStore::open_in(&fs, &manifest).unwrap();
        store.load().unwrap();
        let changes = Changeset::between(Some(&prj), &edited).unwrap();
        let quick = crate::store::fold::Retry { tries: 2, first: Duration::from_millis(1) };
        let stopped = store.commit_folded(&changes, None, &quick, Some(&mut w)).unwrap_err();
        assert_eq!(stopped.journaled, !at_once);
        // The step that began is finished by the next commit; the other left every file as it was.
        assert_eq!((w.pending(), lines(&*fs, dir).len()), (usize::from(!at_once), 0), "a failed commit writes no line");
        failing.fail.store(false, std::sync::atomic::Ordering::SeqCst);
        w.command = "retry".into();
        store.commit_with(&changes, Some(&mut w)).unwrap();
        let found = lines(&*fs, dir);
        assert_eq!(found.len(), 1, "one line for the change, not one per try");
        let (old, new) = (hash_of(&prj, "symbol", "user:x"), hash_of(&edited, "symbol", "user:x"));
        let command = if at_once { "retry" } else { "edit_both" };
        assert_eq!((found[0].1.command.as_str(), found[0].1.library[0].hash.as_deref(), found[0].1.library[0].prev.clone()), (command, Some(new.hash.as_str()), vec![old.hash]));
        assert_eq!(w.pending(), 0);
    }
}

#[test]
fn a_line_after_one_cut_off_stays_a_line_of_its_own() {
    let memory = MemoryFs::shared();
    let fs: Fs = memory.clone();
    let dir = PathBuf::from("/mem/torn/plant");
    fs.create_dir_all(&dir).unwrap();
    let rec = record();
    let mut w = cli(&rec);
    w.record(&fs, &dir, "p", entry(1));
    let segment = dir.join(&lines(&*fs, &dir)[0].0);
    // A crash or a full disk in the middle of a line.
    fs.append(&segment, b"{\"v\":1,\"copy\":\"ab").unwrap();
    w.record(&fs, &dir, "p", entry(2));
    cli(&rec).record(&fs, &dir, "p", entry(3));
    let text = String::from_utf8(fs.read(&segment).unwrap()).unwrap();
    let read: Vec<Option<u64>> = text.lines().map(|l| serde_json::from_str::<Line>(l).ok().map(|l| l.seq)).collect();
    assert_eq!(read, [Some(1), None, Some(2), Some(3)], "{text}");
}

#[test]
fn a_line_is_named_after_the_last_step_that_changed_library_items() {
    use crate::history::History;
    let mut prj = with_items();
    let mut history = History::new(&prj);
    let mut step = |history: &mut History, origin: Origin, command: &str, edit: fn(&mut Project)| {
        let before = prj.clone();
        edit(&mut prj);
        let ops = crate::engine::diff(&before, &prj).into_iter().map(crate::engine::Op::Typed).collect();
        history.origin = origin;
        assert!(history.track_ops(&prj, ops, command));
    };
    let named = |w: &Writer| (w.front_end.clone(), w.command.clone());
    let pair = |front_end: &str, command: &str| (front_end.to_string(), command.to_string());
    let mut w = Writer::editor();
    // A fold of two steps: the assistant renamed the symbol, then the user renamed a page.
    step(&mut history, Origin::Mcp, "rename_symbol", |p| p.symbols.iter_mut().find(|s| s.key == "user:x").unwrap().name = "X 1".into());
    step(&mut history, Origin::Editor, "rename_page", |p| p.pages[0].name.push('!'));
    w.follow(history.log(), Origin::Editor);
    assert_eq!(named(&w), pair("editor-agent", "rename_symbol"));
    // The fold failed: the next try has no new step and keeps the name.
    w.follow(history.log(), Origin::Editor);
    assert_eq!(named(&w), pair("editor-agent", "rename_symbol"));
    let fs: Fs = MemoryFs::shared();
    w.hold(&fs, Path::new("/mem/named/plant"), "p", entry(1));
    // The line is made: what is written without a step of its own is a save.
    step(&mut history, Origin::Mcp, "rename_page", |p| p.pages[0].name.push('!'));
    w.follow(history.log(), Origin::Editor);
    assert_eq!(named(&w), pair("editor", ""));
}

#[test]
fn lines_pending_from_a_held_lock_are_tried_without_waiting_at_the_next_saves() {
    let memory = MemoryFs::shared();
    let fs: Fs = memory.clone();
    let dir = PathBuf::from("/mem/nowait/plant");
    fs.create_dir_all(&dir.join("journal")).unwrap();
    let rec = record();
    let mut w = cli(&rec);
    w.wait = Duration::from_millis(400);
    let held = fsys::Lock::take(&fs, &dir.join(LOCK), "other").unwrap();
    let started = std::time::Instant::now();
    w.record(&fs, &dir, "p", entry(1));
    assert!(started.elapsed() >= Duration::from_millis(400));
    assert_eq!(w.pending(), 1);
    // A save with or without items of its own does not wait again while lines are pending.
    for entries in [entry(2), Vec::new()] {
        let started = std::time::Instant::now();
        w.record(&fs, &dir, "p", entries);
        assert!(started.elapsed() < Duration::from_millis(300), "{:?}", started.elapsed());
    }
    assert_eq!(w.pending(), 2);
    drop(held);
    w.record(&fs, &dir, "p", Vec::new());
    assert_eq!((w.pending(), lines(&*fs, &dir).len()), (0, 2));
}

#[test]
fn notes_are_kept_as_templates_and_go_on_with_the_next_writer() {
    let memory = MemoryFs::shared();
    let fs: Fs = memory.clone();
    let dir = PathBuf::from("/mem/notes/plant");
    fs.create_dir_all(&dir.join("journal")).unwrap();
    let rec = record();
    let mut w = cli(&rec);
    w.wait = Duration::ZERO;
    let held = fsys::Lock::take(&fs, &dir.join(LOCK), "other").unwrap();
    w.record(&fs, &dir, "p", entry(1));
    // Another project opened while the lock is still held: the line is given up and told.
    w.replace(cli(&rec));
    let notes = w.take_notes();
    assert_eq!(notes, [Note::Dropped(1)]);
    assert!(notes[0].message().contains('1'));
    // A lock left by a killed program: named by its path.
    w.now_ms = || 31_000;
    w.record(&fs, &dir, "p", entry(2));
    let notes = w.take_notes();
    assert!(matches!(&notes[..], [Note::LockTakenOver(path)] if path.ends_with("history.lock")), "{notes:?}");
    assert!(notes[0].message().contains("history.lock"));
    drop(held);
}

#[test]
fn the_number_is_raised_from_the_last_lines_of_the_newest_day() {
    let memory = MemoryFs::shared();
    let fs: Fs = memory.clone();
    let dir = PathBuf::from("/mem/newest/plant");
    let folder = dir.join(DIR).join("0");
    fs.create_dir_all(&folder).unwrap();
    let line = |seq: u64| format!("{{\"copy\":\"abcd1234\",\"seq\":{seq}}}\n");
    fs.write(&folder.join("2026-12-01-abcd1234-s1.jsonl"), (line(1) + &line(2)).as_bytes()).unwrap();
    fs.write(&folder.join("2026-12-02-abcd1234-s2.jsonl"), (line(3) + &line(4)).as_bytes()).unwrap();
    // Another session of the same day, and a line cut off by a crash.
    fs.write(&folder.join("2026-12-02-abcd1234-cli.jsonl"), (line(5) + "{\"copy\":\"abcd").as_bytes()).unwrap();
    fs.write(&folder.join("2026-12-03-ffff0000-cli.jsonl"), line(9).as_bytes()).unwrap();
    assert_eq!(highest_seq(&*fs, &dir, "abcd1234"), 5);
    assert_eq!(highest_seq(&*fs, &dir, "00000000"), 0);
}

#[test]
fn only_library_files_are_read_for_a_writer() {
    assert!(Touched::new(true).wants("library/general/symbol/x.json"));
    assert!(!Touched::new(true).wants("pages/1.json"));
    assert!(!Touched::new(true).wants("library2/x.json"));
    assert!(!Touched::new(false).wants("library/general/symbol/x.json"));
}

// ---------------------------------------------------------------- reading (3.13 PR 3)

/// A line of the history as another program or computer may have written it.
fn hand_line(copy: &str, seq: u64, time: &str, author: &str, id: &str, hash: &str, prev: &[&str]) -> String {
    let line = Line {
        v: VERSION,
        copy: copy.into(),
        seq,
        client: "0".into(),
        session: format!("{copy}-cli-main"),
        time: time.into(),
        front_end: "cli".into(),
        author: author.into(),
        command: "edit".into(),
        library: vec![Entry { kind: "symbol".into(), id: id.into(), key: "user:x".into(), hash: Some(hash.into()), prev: prev.iter().map(|p| p.to_string()).collect() }],
    };
    serde_json::to_string(&line).unwrap()
}

fn put_segment(fs: &Fs, dir: &Path, name: &str, lines: &[String]) {
    let folder = dir.join(DIR).join("0");
    fs.create_dir_all(&folder).unwrap();
    fs.write(&folder.join(name), lines.iter().map(|l| format!("{l}\n")).collect::<String>().as_bytes()).unwrap();
}

fn item(id: &str, hash: &str) -> Item {
    Item { kind: "symbol".into(), key: "user:x".into(), id: id.into(), hash: hash.into() }
}

fn hashes(revisions: &[Revision]) -> Vec<&str> {
    revisions.iter().map(|r| r.hash.as_deref().unwrap_or("-")).collect()
}

#[test]
fn an_item_edited_three_times_shows_three_revisions_with_their_dates_and_authors() {
    let memory = MemoryFs::shared();
    let fs: Fs = memory.clone();
    let manifest = PathBuf::from("/mem/read/plant/Plant.oecproj");
    let dir = manifest.parent().unwrap();
    let rec = record();
    let mut prj = with_items();
    create(&fs, &manifest, &prj);
    type Clock = (fn() -> u64, &'static str);
    let clocks: [Clock; 3] = [(|| 86_400_000, "ann"), (|| 2 * 86_400_000, "bob"), (|| 3 * 86_400_000 + 1, "cy")];
    for (n, (clock, author)) in clocks.into_iter().enumerate() {
        let mut w = editor(&rec, "s1");
        (w.now_ms, w.author) = (clock, author.into());
        let mut next = prj.clone();
        next.symbols.iter_mut().find(|s| s.key == "user:x").unwrap().name = format!("X {n}");
        commit(&fs, &manifest, &prj, &next, &mut w);
        prj = next;
    }
    let now = hash_of(&prj, "symbol", "user:x");
    let h = library(&*fs, dir);
    let i = h.of(&now);
    assert_eq!(i.revisions.len(), 3);
    assert_eq!(i.revisions.iter().map(|r| r.author.as_str()).collect::<Vec<_>>(), ["ann", "bob", "cy"]);
    assert_eq!(i.revisions.iter().map(|r| r.time.as_str()).collect::<Vec<_>>(), ["1970-01-02T00:00:00.000Z", "1970-01-03T00:00:00.000Z", "1970-01-04T00:00:00.001Z"]);
    assert_eq!(i.changed.as_deref(), Some("1970-01-04T00:00:00.001Z"), "the latest revision's date");
    assert!(!i.outside);
    assert_eq!(i.revisions[2].hash.as_deref(), Some(now.hash.as_str()));
    assert_eq!(i.revisions[1].prev, [i.revisions[0].hash.clone().unwrap()], "linked");
    assert!(h.check(std::slice::from_ref(&now)).is_empty());
    let chain = h.chain("symbol", &now.id);
    assert_eq!(chain.len(), 4, "the hash before the first edit and the three after");
    // The tool's answer: one item with its revisions, or every item with their number.
    let one = history_json(Some(&h), std::slice::from_ref(&now), Some(("symbol", "user:x"))).unwrap();
    assert_eq!((one["changed"].as_str(), one["revisions"].as_array().map(Vec::len), one["history"].as_bool()), (Some("1970-01-04T00:00:00.001Z"), Some(3), Some(true)));
    assert_eq!(one["revisions"][0]["author"], "ann");
    let all = history_json(Some(&h), &library::items(&prj).unwrap().items, None).unwrap();
    let listed = all["items"].as_array().unwrap();
    assert_eq!(listed.iter().find(|i| i["key"] == "user:x").unwrap()["revisions"], 3);
    assert!(listed.iter().filter(|i| i["key"] != "user:x").all(|i| i["revisions"] == 0 && i["changed"].is_null() && i["outside_history"] == false));
    assert!(history_json(Some(&h), &[now], Some(("symbol", "nothing"))).is_err());
}

#[test]
fn a_merge_that_kept_the_older_revision_shows_its_date_and_no_gap() {
    let memory = MemoryFs::shared();
    let fs: Fs = memory.clone();
    let (a, b) = (PathBuf::from("/mem/merge/a/plant/Plant.oecproj"), PathBuf::from("/mem/merge/b/plant/Plant.oecproj"));
    let (dir_a, dir_b) = (a.parent().unwrap(), b.parent().unwrap());
    let rec = record();
    let prj = with_items();
    create(&fs, &a, &prj);
    let edit = |p: &Project, name: &str| {
        let mut next = p.clone();
        next.symbols.iter_mut().find(|s| s.key == "user:x").unwrap().name = name.into();
        next
    };
    let first = edit(&prj, "X 1");
    let mut w = editor(&rec, "s1");
    w.now_ms = || 1_000;
    commit(&fs, &a, &prj, &first, &mut w);
    // A clone at another place: another working copy.
    copy_tree(&fs, &memory, dir_a, dir_b);
    let (ours, theirs) = (edit(&first, "X ours"), edit(&first, "X theirs"));
    let mut wa = editor(&rec, "s2");
    wa.now_ms = || 2_000;
    commit(&fs, &a, &first, &ours, &mut wa);
    let mut wb = editor(&rec, "s3");
    wb.now_ms = || 3_000;
    commit(&fs, &b, &first, &theirs, &mut wb);
    assert_ne!(wa.copy(), wb.copy());
    // The merge takes both histories (file by file: the segment before the clone is the same in both) and keeps
    // the first edit's item.
    for (rel, bytes) in files_below(&memory, &dir_b.join(DIR)) {
        let to = dir_a.join(DIR).join(&rel);
        if fs.exists(&to) {
            assert_eq!(fs.read(&to).unwrap(), bytes);
        }
        fs.write(&to, &bytes).unwrap();
    }
    let h = library(&*fs, dir_a);
    let kept = hash_of(&first, "symbol", "user:x");
    let i = h.of(&kept);
    assert_eq!(i.revisions.len(), 3);
    assert_eq!(i.changed.as_deref(), Some("1970-01-01T00:00:01.000Z"), "the date of the revision whose hash it has");
    assert!(!i.outside, "no gap");
    assert_eq!(hashes(&i.revisions)[0], kept.hash, "the first edit first: both others follow it");
    assert!(h.check(&[kept]).is_empty());
}

#[test]
fn a_working_copy_whose_clock_is_a_day_behind_keeps_linked_revisions_in_chain_order() {
    let memory = MemoryFs::shared();
    let fs: Fs = memory.clone();
    let dir = PathBuf::from("/mem/clock/plant");
    // Copy aaaa (right clock) writes h1 after h0; bbbb, whose clock is a day behind, then h2 after h1.
    put_segment(&fs, &dir, "2026-12-08-aaaa0000-cli-main.jsonl", &[hand_line("aaaa0000", 1, "2026-12-08T10:00:00.000Z", "ann", "id1", "h1", &["h0"]), hand_line("aaaa0000", 2, "2026-12-08T11:00:00.000Z", "ann", "id1", "h3", &["h2"])]);
    put_segment(&fs, &dir, "2026-12-07-bbbb0000-cli-main.jsonl", &[hand_line("bbbb0000", 1, "2026-12-07T12:00:00.000Z", "bob", "id1", "h2", &["h1"])]);
    let h = library(&*fs, &dir);
    assert_eq!(hashes(h.revisions("symbol", "id1")), ["h1", "h2", "h3"]);
    assert_eq!(h.of(&item("id1", "h2")).changed.as_deref(), Some("2026-12-07T12:00:00.000Z"));
    // Unlinked revisions of two copies go by their time; those of one copy by their number.
    let dir = PathBuf::from("/mem/clock2/plant");
    put_segment(&fs, &dir, "2026-12-08-aaaa0000-cli-main.jsonl", &[hand_line("aaaa0000", 7, "2026-12-08T10:00:00.000Z", "ann", "id1", "a1", &["x"]), hand_line("aaaa0000", 8, "2026-12-01T10:00:00.000Z", "ann", "id1", "a2", &["y"])]);
    put_segment(&fs, &dir, "2026-12-07-bbbb0000-cli-main.jsonl", &[hand_line("bbbb0000", 1, "2026-12-07T12:00:00.000Z", "bob", "id1", "b1", &["z"])]);
    assert_eq!(hashes(library(&*fs, &dir).revisions("symbol", "id1")), ["b1", "a1", "a2"]);
}

#[test]
fn times_with_an_offset_and_without_fractions_are_read_as_instants() {
    assert_eq!(parse_time("1970-01-01T00:00:00.000Z"), Some(0));
    assert_eq!(parse_time("2026-12-07T14:05:09.120Z"), parse_time("2026-12-07T15:05:09.12+01:00"));
    assert_eq!(parse_time("2026-12-07T14:05:09Z").map(|t| t % 1000), Some(0));
    assert_eq!(parse_time("2026-12-07T09:05:09-0500"), parse_time("2026-12-07T14:05:09Z"));
    assert_eq!(parse_time("2026-12-07T14:05:09.123456Z"), parse_time("2026-12-07T14:05:09.123Z"));
    for bad in ["2026-12-07", "2026-12-07T14:05:09", "2026-12-07T14:05:09.Z", "2026-12-07T14:05:09+1", "yesterday"] {
        assert_eq!(parse_time(bad), None, "{bad}");
    }
    // Compared as instants: the line with the offset is the earlier one.
    let fs: Fs = MemoryFs::shared();
    let dir = PathBuf::from("/mem/times/plant");
    put_segment(&fs, &dir, "a.jsonl", &[hand_line("aaaa0000", 1, "2026-12-07T14:00:00Z", "ann", "id1", "a", &["x"])]);
    put_segment(&fs, &dir, "b.jsonl", &[hand_line("bbbb0000", 1, "2026-12-07T15:30:00+02:00", "bob", "id1", "b", &["y"])]);
    assert_eq!(hashes(library(&*fs, &dir).revisions("symbol", "id1")), ["b", "a"]);
}

#[test]
fn an_item_changed_by_an_older_build_is_outside_the_history_until_its_next_save() {
    let memory = MemoryFs::shared();
    let fs: Fs = memory.clone();
    let manifest = PathBuf::from("/mem/gap/plant/Plant.oecproj");
    let dir = manifest.parent().unwrap();
    let rec = record();
    let prj = with_items();
    create(&fs, &manifest, &prj);
    let first = rename_symbol(&prj);
    commit(&fs, &manifest, &prj, &first, &mut editor(&rec, "s1"));
    // An older build saves without a writer.
    let mut older = first.clone();
    older.symbols.iter_mut().find(|s| s.key == "user:x").unwrap().name = "X old build".into();
    let mut store = ProjectFolderStore::open_in(&fs, &manifest).unwrap();
    store.load().unwrap();
    store.commit_with(&Changeset::between(Some(&first), &older).unwrap(), None).unwrap();
    let gap = hash_of(&older, "symbol", "user:x");
    let h = library(&*fs, dir);
    let i = h.of(&gap);
    assert!(i.outside && i.changed.is_none() && i.revisions.len() == 1);
    assert_eq!(h.check(std::slice::from_ref(&gap)).len(), 1);
    assert_eq!(history_json(Some(&h), std::slice::from_ref(&gap), None).unwrap()["items"][0]["outside_history"], true);
    // The next save names that hash as the previous one: linked again.
    let mut next = older.clone();
    next.symbols.iter_mut().find(|s| s.key == "user:x").unwrap().name = "X again".into();
    commit(&fs, &manifest, &older, &next, &mut editor(&rec, "s2"));
    let h = library(&*fs, dir);
    let i = h.of(&hash_of(&next, "symbol", "user:x"));
    assert!(!i.outside && i.changed.is_some());
    assert_eq!(i.revisions[1].prev, [gap.hash]);
}

#[test]
fn damaged_lines_and_lines_of_a_newer_version_are_skipped_and_counted() {
    let fs: Fs = MemoryFs::shared();
    let dir = PathBuf::from("/mem/damaged/plant");
    let newer = hand_line("aaaa0000", 3, "2026-12-07T14:00:00Z", "ann", "id1", "n", &["b"]).replace("\"v\":1", "\"v\":2");
    let copied = format!("{{\"v\":1,\"copy\":\"cccc0000\",\"seq\":1,\"copied\":{}}}", hand_line("bbbb0000", 1, "2026-12-06T14:00:00Z", "bob", "id1", "c", &["x"]));
    put_segment(&fs, &dir, "2026-12-07-aaaa0000-cli-main.jsonl", &[hand_line("aaaa0000", 1, "2026-12-07T12:00:00Z", "ann", "id1", "a", &["c"]), "{\"v\":1,\"copy\":\"aaaa\"".into(), newer, "not json".into()]);
    // The same line twice (a segment copied under another name) and a copied line.
    put_segment(&fs, &dir, "copy.jsonl", &[hand_line("aaaa0000", 1, "2026-12-07T12:00:00Z", "ann", "id1", "a", &["c"]), copied]);
    let h = library(&*fs, &dir);
    assert_eq!((h.damaged, h.newer), (2, 1));
    assert_eq!(hashes(h.revisions("symbol", "id1")), ["c", "a"], "de-duplicated by copy and number; the copied line as the line it copies");
    assert_eq!(h.check(&[]).len(), 2);
    assert_eq!(history_json(Some(&h), &[], None).unwrap()["skipped_lines"], 3);
    // No folder: no history, nothing skipped.
    let none = history_json(None, &[item("id1", "a")], None).unwrap();
    assert_eq!((none["history"].as_bool(), none["items"][0]["revisions"].as_u64()), (Some(false), Some(0)));
}

#[test]
fn a_new_writer_names_the_login_name_until_its_front_end_names_another() {
    assert_eq!(Writer::cli().author, login_name());
    assert_eq!(Writer::editor().author, login_name());
}

#[test]
fn partial_copies_of_a_line_and_the_line_itself_add_up() {
    let fs: Fs = MemoryFs::shared();
    let dir = PathBuf::from("/mem/partial/plant");
    // The line S/7 of the source changed the items X and Y.
    let mut full: Line = serde_json::from_str(&hand_line("5555aaaa", 7, "2026-12-07T12:00:00Z", "ann", "X", "x1", &["x0"])).unwrap();
    full.library.push(Entry { kind: "symbol".into(), id: "Y".into(), key: "user:y".into(), hash: Some("y1".into()), prev: vec!["y0".into()] });
    let only = |id: &str| {
        let mut part = full.clone();
        part.library.retain(|e| e.id == id);
        format!("{{\"v\":1,\"copy\":\"cccc0000\",\"seq\":{},\"copied\":{}}}", if id == "X" { 1 } else { 2 }, serde_json::to_string(&part).unwrap())
    };
    // A sync took both items: one copied line for each.
    put_segment(&fs, &dir, "2026-12-07-cccc0000-cli-main.jsonl", &[only("X"), only("Y")]);
    let h = library(&*fs, &dir);
    assert_eq!((hashes(h.revisions("symbol", "X")), hashes(h.revisions("symbol", "Y"))), (vec!["x1"], vec!["y1"]));
    // The partial copy in client folder "12" is read before the full line in "3".
    let fs: Fs = MemoryFs::shared();
    for (client, line) in [("12", only("X")), ("3", serde_json::to_string(&full).unwrap())] {
        let folder = dir.join(DIR).join(client);
        fs.create_dir_all(&folder).unwrap();
        fs.write(&folder.join("2026-12-07-x-cli-main.jsonl"), format!("{line}\n").as_bytes()).unwrap();
    }
    let h = library(&*fs, &dir);
    assert_eq!((hashes(h.revisions("symbol", "X")), hashes(h.revisions("symbol", "Y"))), (vec!["x1"], vec!["y1"]), "Y keeps the revision of the full line, X has it once");
}

#[test]
fn a_segment_that_cannot_be_read_is_named() {
    let memory = MemoryFs::shared();
    let dir = PathBuf::from("/mem/unread/plant");
    let fs: Fs = memory.clone();
    put_segment(&fs, &dir, "a.jsonl", &[hand_line("aaaa0000", 1, "2026-12-07T12:00:00Z", "ann", "id1", "a", &["x"])]);
    put_segment(&fs, &dir, "b.jsonl", &[hand_line("bbbb0000", 1, "2026-12-07T13:00:00Z", "bob", "id1", "b", &["a"])]);
    let locked = PagesFail { inner: memory, fail: false.into(), at_once: false, unreadable: "b.jsonl" };
    let h = library(&locked, &dir);
    assert_eq!((h.unread, h.damaged, hashes(h.revisions("symbol", "id1"))), (1, 0, vec!["a"]));
    assert_eq!(h.check(&[]).len(), 1);
    assert_eq!(history_json(Some(&h), &[], None).unwrap()["unread_files"], 1);
    // A folder that never had a history is no error.
    assert_eq!(library(&*fs, Path::new("/mem/unread/none")), LibraryHistory::default());
}

#[test]
fn an_item_is_not_called_changed_outside_the_history_while_changes_are_unsaved() {
    let fs: Fs = MemoryFs::shared();
    let dir = PathBuf::from("/mem/unsaved/plant");
    put_segment(&fs, &dir, "a.jsonl", &[hand_line("aaaa0000", 1, "2026-12-07T12:00:00Z", "ann", "id1", "a", &["x"])]);
    let edited = item("id1", "edited");
    let mut h = library(&*fs, &dir);
    assert!(h.of(&edited).outside);
    h.unsaved = true;
    assert!(!h.of(&edited).outside && h.check(std::slice::from_ref(&edited)).is_empty());
    assert!(h.of(&item("id1", "a")).changed.is_some(), "a saved item keeps its date");
}

#[test]
fn revisions_linked_both_ways_keep_the_numbers_of_their_working_copy() {
    let fs: Fs = MemoryFs::shared();
    let dir = PathBuf::from("/mem/cycle/plant");
    // Both copies go from a to b and back; the clock of bbbb was set back between its two lines.
    put_segment(&fs, &dir, "a.jsonl", &[hand_line("aaaa0000", 1, "2026-12-01T00:00:00Z", "ann", "id1", "a", &["0"]), hand_line("aaaa0000", 2, "2026-12-05T00:00:00Z", "ann", "id1", "a", &["b"])]);
    put_segment(&fs, &dir, "b.jsonl", &[hand_line("bbbb0000", 1, "2026-12-09T00:00:00Z", "bob", "id1", "b", &["a"]), hand_line("bbbb0000", 2, "2026-12-02T00:00:00Z", "bob", "id1", "b", &["a"])]);
    let h = library(&*fs, &dir);
    let order: Vec<(&str, u64)> = h.revisions("symbol", "id1").iter().map(|r| (&r.copy[..1], r.seq)).collect();
    assert_eq!(order, [("a", 1), ("a", 2), ("b", 1), ("b", 2)]);
}

#[test]
fn a_long_history_of_one_item_is_ordered_in_no_time() {
    // Two working copies that take turns, the clock of one a year behind.
    let revisions: Vec<Revision> = (0..6_000_u64)
        .map(|n| Revision {
            copy: if n % 2 == 0 { "aaaa0000" } else { "bbbb0000" }.into(),
            seq: n,
            client: String::new(),
            session: String::new(),
            time: String::new(),
            at: Some(n as i64 - if n % 2 == 0 { 0 } else { 1_000_000 }),
            author: String::new(),
            front_end: String::new(),
            command: String::new(),
            key: String::new(),
            hash: Some(format!("h{}", n + 1)),
            prev: vec![format!("h{n}")],
        })
        .collect();
    let mut mixed = revisions.clone();
    mixed.reverse();
    let start = std::time::Instant::now();
    assert!(order(mixed) == revisions);
    assert!(start.elapsed().as_secs() < 10, "{:?}", start.elapsed());
}

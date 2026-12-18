use super::*;
use crate::engine::Origin;
use crate::fsys::{Fs, MemoryFs};
use crate::model::symlib::UserSymbol;
use crate::sample::demo_project;
use crate::store::history::{Name, Revision, Writer};
use crate::store::layout::ProjectFolderStore;
use crate::store::{Changeset, ProjectStore};
use crate::working_copy::Computer;
use std::path::PathBuf;
use std::sync::{Arc, Mutex};

// The rule alone, on sides made by hand.

fn item(kind: &str, key: &str, id: &str, hash: &str) -> Item {
    Item { kind: kind.into(), key: key.into(), id: id.into(), hash: hash.into() }
}

fn rev(copy: &str, seq: u64, time: &str, hash: Option<&str>, prev: &[&str]) -> Revision {
    Revision { copy: copy.into(), seq, client: "0".into(), session: format!("{copy}-s"), time: time.into(), at: history::parse_time(time), author: "ann".into(), front_end: "editor".into(), command: "edit".into(), key: "K".into(), hash: hash.map(str::to_string), prev: prev.iter().map(|p| p.to_string()).collect() }
}

fn side(items: Vec<Item>, revisions: Vec<(&str, Vec<Revision>)>) -> Side {
    let mut s = Side { items, ..Side::default() };
    for (id, list) in revisions {
        s.history.items.insert(("symbol".into(), id.into()), history::order(list));
    }
    s
}

fn case(ours: &Side, theirs: &Side) -> Case {
    let p = plan(ours, theirs);
    assert_eq!(p.rows.len(), 1, "{p:?}");
    p.rows[0].case
}

const T1: &str = "2026-12-01T10:00:00.000Z";
const T2: &str = "2026-12-02T10:00:00.000Z";
const T3: &str = "2026-12-03T10:00:00.000Z";

#[test]
fn every_row_of_the_table_of_the_rule() {
    let a = || vec![rev("aaaa0000", 1, T1, Some("h1"), &["h0"])];
    // Same hash.
    assert_eq!(case(&side(vec![item("symbol", "K", "i", "h1")], vec![]), &side(vec![item("symbol", "K", "i", "h1")], vec![])), Case::Same);
    // The project's hash in the source's chain: the source is newer, taken by default.
    let c = case(&side(vec![item("symbol", "K", "i", "h0")], vec![]), &side(vec![item("symbol", "K", "i", "h1")], vec![("i", a())]));
    assert!(c == Case::SourceNewer && c.taken_by_default());
    // The source's hash in the project's chain: the project is newer, kept.
    let c = case(&side(vec![item("symbol", "K", "i", "h1")], vec![("i", a())]), &side(vec![item("symbol", "K", "i", "h0")], vec![]));
    assert!(c == Case::OlderInSource && !c.taken_by_default());
    // Neither in the other's chain: both changed, the newer date proposed.
    let ours = side(vec![item("symbol", "K", "i", "h2")], vec![("i", vec![rev("bbbb0000", 1, T3, Some("h2"), &["h0"])])]);
    let theirs = side(vec![item("symbol", "K", "i", "h1")], vec![("i", a())]);
    let p = plan(&ours, &theirs);
    assert_eq!((p.rows[0].case, p.rows[0].proposed), (Case::BothChanged, Some("project")));
    assert_eq!((p.rows[0].project_changed.as_deref(), p.rows[0].source_changed.as_deref()), (Some(T3), Some(T1)));
    // Each in the other's chain (a revert on one side): both changed.
    let reverted = side(vec![item("symbol", "K", "i", "h0")], vec![("i", vec![rev("bbbb0000", 1, T2, Some("h1"), &["h0"]), rev("bbbb0000", 2, T3, Some("h0"), &["h1"])])]);
    assert_eq!(case(&reverted, &side(vec![item("symbol", "K", "i", "h1")], vec![("i", a())])), Case::BothChanged);
    // No entries on either side: the dates of the files, the newer proposed.
    let mut ours = side(vec![item("symbol", "K", "i", "h2")], vec![]);
    let mut theirs = side(vec![item("symbol", "K", "i", "h1")], vec![]);
    ours.times.insert(("symbol".into(), "K".into()), T1.into());
    theirs.times.insert(("symbol".into(), "K".into()), T2.into());
    let p = plan(&ours, &theirs);
    assert_eq!((p.rows[0].case, p.rows[0].proposed), (Case::NoHistory, Some("source")));
    assert!(!p.rows[0].case.taken_by_default());
    // Only in the source and removed in the project (by its ID, or by its hash under another ID).
    let removed = || vec![rev("bbbb0000", 1, T1, Some("h1"), &[]), rev("bbbb0000", 2, T2, None, &["h1"])];
    let c = case(&side(vec![], vec![("i", removed())]), &side(vec![item("symbol", "K", "i", "h1")], vec![]));
    assert!(c == Case::RemovedInProject && !c.taken_by_default());
    assert_eq!(case(&side(vec![], vec![("other", removed())]), &side(vec![item("symbol", "K", "i", "h1")], vec![])), Case::RemovedInProject);
    // Only in the source otherwise: new, taken.
    let c = case(&side(vec![], vec![]), &side(vec![item("symbol", "K", "i", "h1")], vec![]));
    assert!(c == Case::New && c.taken_by_default());
    // In the project, ended by the source with a tombstone whose previous hash is in the project's chain.
    let c = case(&side(vec![item("symbol", "K", "i", "h1")], vec![]), &side(vec![], vec![("i", removed())]));
    assert!(c == Case::RemovedInSource && !c.taken_by_default());
    // A tombstone of another revision (the project changed the item since): no row, kept.
    assert!(plan(&side(vec![item("symbol", "K", "i", "h9")], vec![]), &side(vec![], vec![("i", removed())])).rows.is_empty());
}

// Syncs of folders, on a memory file system.

fn writer(rec: &Arc<Mutex<Computer>>, now: fn() -> u64) -> Writer {
    let mut w = Writer::new(Origin::Cli, Name::Session("s".into())).with_record(rec.clone());
    w.now_ms = now;
    w.author = "ann".into();
    w
}

fn with_symbol() -> Project {
    let mut prj = demo_project();
    prj.symbols.push(UserSymbol { key: "user:x".into(), name: "X".into(), ..Default::default() });
    prj
}

fn named(prj: &Project, name: &str) -> Project {
    let mut next = prj.clone();
    next.symbols.iter_mut().find(|s| s.key == "user:x").unwrap().name = name.into();
    next
}

fn commit(fs: &Fs, manifest: &Path, before: &Project, after: &Project, w: &mut Writer) {
    let mut store = ProjectFolderStore::open_in(fs, manifest).unwrap();
    store.load().unwrap();
    store.commit_with(&Changeset::between(Some(before), after).unwrap(), Some(w)).unwrap();
}

fn load(fs: &Fs, manifest: &Path) -> Project {
    ProjectFolderStore::open_in(fs, manifest).unwrap().load().unwrap().project
}

fn copy_tree(fs: &Fs, memory: &MemoryFs, from: &Path, to: &Path) {
    for p in memory.files() {
        if let Ok(rel) = p.strip_prefix(from) {
            let target = to.join(rel);
            fs.create_dir_all(target.parent().unwrap()).unwrap();
            fs.write(&target, &memory.read(&p).unwrap()).unwrap();
        }
    }
}

fn row<'a>(answer: &'a Value, key: &str) -> Option<&'a Value> {
    answer["items"].as_array().unwrap().iter().find(|r| r["key"] == key)
}

fn hash(prj: &Project, key: &str) -> Item {
    library::items(prj).unwrap().items.into_iter().find(|i| i.kind == "symbol" && i.key == key).unwrap()
}

/// Syncs `prj` in the folder of `manifest` from `source` and writes the take with `w` as the
/// front ends do; gives the answer and the project.
fn sync_and_save(fs: &Fs, manifest: &Path, prj: &Project, source: &Path, take: &[&str], w: &mut Writer) -> (Value, Project) {
    let take: Vec<String> = take.iter().map(|t| t.to_string()).collect();
    let out = sync(&**fs, prj, manifest.parent(), source, false, &take).unwrap();
    let next = match out.taken {
        Some((next, notes)) => {
            let mut next = next;
            // The fix-up of the IDs both front ends run after an edit.
            next.follow_library_ids(prj);
            w.note_sync(notes);
            w.command = "sync_library".into();
            commit(fs, manifest, prj, &next, w);
            next
        }
        None => prj.clone(),
    };
    (out.answer, next)
}

struct Pair {
    memory: Arc<MemoryFs>,
    fs: Fs,
    rec: Arc<Mutex<Computer>>,
    original: PathBuf,
    copy: PathBuf,
}

/// A project folder `original` with the symbol `user:x` and a copy of it made by hand.
fn pair(name: &str) -> (Pair, Project) {
    let memory = MemoryFs::shared();
    let fs: Fs = memory.clone();
    let original = PathBuf::from(format!("/mem/{name}/original/Plant.oecproj"));
    let copy = PathBuf::from(format!("/mem/{name}/copy/Plant.oecproj"));
    let prj = with_symbol();
    ProjectFolderStore::create_in(&fs, &original, &prj).unwrap();
    copy_tree(&fs, &memory, original.parent().unwrap(), copy.parent().unwrap());
    let prj = load(&fs, &original);
    (Pair { memory, fs, rec: Arc::default(), original, copy }, prj)
}

#[test]
fn an_older_copy_is_kept_and_reported_and_the_newer_one_taken_with_one_entry_of_the_sync() {
    let (p, prj) = pair("older");
    let (o_dir, c_dir) = (p.original.parent().unwrap().to_path_buf(), p.copy.parent().unwrap().to_path_buf());
    // The copy edits the symbol twice.
    let mut wc = writer(&p.rec, || 1_000);
    let (c1, c2) = (named(&prj, "X 1"), named(&prj, "X 2"));
    commit(&p.fs, &p.copy, &prj, &c1, &mut wc);
    commit(&p.fs, &p.copy, &c1, &c2, &mut wc);
    drop(wc);

    // The copy synchronized from the original, which holds the older revision: kept, reported.
    let mut wc = writer(&p.rec, || 2_000);
    let (answer, after) = sync_and_save(&p.fs, &p.copy, &c2, &o_dir, &[], &mut wc);
    let r = row(&answer, "user:x").unwrap();
    assert_eq!((r["case"].as_str(), r["taken"].as_bool()), (Some("older_in_source"), Some(false)), "{answer}");
    assert_eq!(after, c2);
    assert_eq!(answer["taken"], 0);

    // The original synchronized from the copy: taken.
    let mut wo = writer(&p.rec, || 3_000);
    let (answer, taken) = sync_and_save(&p.fs, &p.original, &prj, &c_dir, &[], &mut wo);
    let r = row(&answer, "user:x").unwrap();
    assert_eq!((r["case"].as_str(), r["taken"].as_bool()), (Some("source_newer"), Some(true)), "{answer}");
    assert_eq!(taken.symbols.iter().find(|s| s.key == "user:x").unwrap().name, "X 2");
    assert_eq!(load(&p.fs, &p.original), taken, "the take is in the folder");
    assert_eq!(hash(&taken, "user:x").hash, hash(&c2, "user:x").hash);
    // Exactly one entry of the take, after the copied revisions of the copy.
    let h = history::library(&*p.fs, &o_dir);
    let revisions = h.revisions("symbol", &hash(&prj, "user:x").id);
    let own: Vec<&Revision> = revisions.iter().filter(|r| Some(r.copy.as_str()) == wo.copy()).collect();
    assert_eq!(own.len(), 1, "{revisions:?}");
    assert_eq!((own[0].command.as_str(), own[0].hash.as_ref(), own[0].prev.clone()), ("sync_library", Some(&hash(&c2, "user:x").hash), vec![hash(&prj, "user:x").hash]));
    assert_eq!(revisions.len(), 3, "the copy's two revisions are copied: {revisions:?}");
    assert_eq!(revisions.last().unwrap().command, "sync_library", "the take follows the copied revisions");
    assert!(wo.synced().is_empty());

    // A second sync with the same source finds nothing to do.
    let (again, same) = sync_and_save(&p.fs, &p.original, &taken, &c_dir, &[], &mut wo);
    assert!(row(&again, "user:x").is_none() && again["taken"] == 0, "{again}");
    assert_eq!(same, taken);

    // An undo of the take writes one entry back; the next sync reports the source as older.
    let before = history::library(&*p.fs, &o_dir).revisions("symbol", &hash(&prj, "user:x").id).len();
    wo.command = "undo".into();
    commit(&p.fs, &p.original, &taken, &prj, &mut wo);
    let revisions = history::library(&*p.fs, &o_dir).revisions("symbol", &hash(&prj, "user:x").id).to_vec();
    assert_eq!(revisions.len(), before + 1);
    assert_eq!(revisions.last().unwrap().prev, vec![hash(&c2, "user:x").hash]);
    let (answer, _) = sync_and_save(&p.fs, &p.original, &prj, &c_dir, &[], &mut wo);
    assert_eq!(row(&answer, "user:x").unwrap()["case"], "older_in_source", "{answer}");
    // `take` brings it again.
    let (answer, again) = sync_and_save(&p.fs, &p.original, &prj, &c_dir, &["symbol:user:x"], &mut wo);
    assert_eq!(row(&answer, "user:x").unwrap()["taken"], true);
    assert_eq!(hash(&again, "user:x").hash, hash(&c2, "user:x").hash);
    drop(p.memory);
}

#[test]
fn a_diverged_take_names_both_previous_hashes() {
    let (p, prj) = pair("diverged");
    let c_dir = p.copy.parent().unwrap().to_path_buf();
    let (mut wc, mut wo) = (writer(&p.rec, || 1_000), writer(&p.rec, || 2_000));
    let ours = named(&prj, "Ours");
    let theirs = named(&prj, "Theirs");
    commit(&p.fs, &p.copy, &prj, &theirs, &mut wc);
    commit(&p.fs, &p.original, &prj, &ours, &mut wo);
    // A dry run takes nothing; without a decision it stays.
    let dry = sync(&*p.fs, &ours, p.original.parent(), &c_dir, true, &[]).unwrap();
    let r = row(&dry.answer, "user:x").unwrap();
    assert_eq!((r["case"].as_str(), r["taken"].as_bool(), r["proposed"].as_str()), (Some("both_changed"), Some(false), Some("project")), "{}", dry.answer);
    assert!(dry.taken.is_none());
    let (_, kept) = sync_and_save(&p.fs, &p.original, &ours, &c_dir, &[], &mut wo);
    assert_eq!(kept, ours);
    // Taken by `take`: one entry naming the project's hash and the source's head.
    let (_, taken) = sync_and_save(&p.fs, &p.original, &ours, &c_dir, &["symbol:user:x"], &mut wo);
    assert_eq!(hash(&taken, "user:x").hash, hash(&theirs, "user:x").hash);
    let h = history::library(&*p.fs, p.original.parent().unwrap());
    let last = h.revisions("symbol", &hash(&prj, "user:x").id).last().unwrap().clone();
    assert_eq!(last.command, "sync_library");
    assert_eq!(last.prev, vec![hash(&ours, "user:x").hash, hash(&theirs, "user:x").hash]);
    assert!(sync(&*p.fs, &ours, p.original.parent(), &c_dir, true, &["symbol:nothing".into()]).is_err(), "an unknown name is refused");
}

#[test]
fn removals_are_not_undone_by_a_sync() {
    let (p, prj) = pair("removed");
    let (o_dir, c_dir) = (p.original.parent().unwrap().to_path_buf(), p.copy.parent().unwrap().to_path_buf());
    let mut wo = writer(&p.rec, || 1_000);
    // The project removed the symbol; the copy still has it: it is not brought back.
    let mut gone = prj.clone();
    gone.symbols.retain(|s| s.key != "user:x");
    commit(&p.fs, &p.original, &prj, &gone, &mut wo);
    let (answer, after) = sync_and_save(&p.fs, &p.original, &gone, &c_dir, &[], &mut wo);
    assert_eq!(row(&answer, "user:x").unwrap()["case"], "removed_in_project", "{answer}");
    assert_eq!(after, gone);
    // Seen from the copy, the original removed it: reported and kept, removed only when chosen.
    let mut wc = writer(&p.rec, || 2_000);
    let (answer, kept) = sync_and_save(&p.fs, &p.copy, &prj, &o_dir, &[], &mut wc);
    let r = row(&answer, "user:x").unwrap();
    assert_eq!((r["case"].as_str(), r["taken"].as_bool()), (Some("removed_in_source"), Some(false)), "{answer}");
    assert_eq!(kept, prj);
    let (_, removed) = sync_and_save(&p.fs, &p.copy, &prj, &o_dir, &["symbol:user:x"], &mut wc);
    assert!(!removed.symbols.iter().any(|s| s.key == "user:x"));
    let h = history::library(&*p.fs, &c_dir);
    let last = h.revisions("symbol", &hash(&prj, "user:x").id).last().unwrap().clone();
    assert_eq!((last.command.as_str(), last.hash.as_ref()), ("sync_library", None));
}

#[test]
fn an_item_matched_by_key_keeps_the_projects_id_and_a_new_item_comes_with_its_own() {
    let memory = MemoryFs::shared();
    let fs: Fs = memory.clone();
    let (ours_m, lib_m) = (PathBuf::from("/mem/key/plant/Plant.oecproj"), PathBuf::from("/mem/key/company/Company.oecproj"));
    let prj = with_symbol();
    ProjectFolderStore::create_in(&fs, &ours_m, &prj).unwrap();
    let mut company = named(&prj, "Company X");
    company.library_ids.entry("symbol".into()).or_default().insert("user:x".into(), "0193a4c2-0000-7000-8000-000000000001".into());
    company.symbols.push(UserSymbol { key: "user:new".into(), name: "New".into(), ..Default::default() });
    ProjectFolderStore::create_in(&fs, &lib_m, &company).unwrap();
    let prj = load(&fs, &ours_m);
    let company = load(&fs, &lib_m);
    let out = sync(&*fs, &prj, ours_m.parent(), &lib_m, false, &["symbol:user:x".into()]).unwrap();
    let r = row(&out.answer, "user:x").unwrap();
    assert_eq!(r["case"], "no_history", "{}", out.answer);
    assert_ne!(r["project_id"], r["source_id"]);
    assert_eq!(row(&out.answer, "user:new").unwrap()["case"], "new");
    let (next, notes) = out.taken.unwrap();
    assert_eq!(notes.len(), 2);
    assert_eq!(hash(&next, "user:x").id, hash(&prj, "user:x").id, "matched by key: the project's ID");
    assert_eq!(hash(&next, "user:x").hash, hash(&company, "user:x").hash);
    assert_eq!(hash(&next, "user:new").id, hash(&company, "user:new").id, "a new item keeps its ID");
    // A library folder without a manifest is a source too; a folder without one is refused.
    let lib_only = PathBuf::from("/mem/key/library-only");
    for f in memory.files() {
        if let Ok(rel) = f.strip_prefix(lib_m.parent().unwrap()) {
            if rel.starts_with(library::DIR) {
                fs.create_dir_all(lib_only.join(rel).parent().unwrap()).unwrap();
                fs.write(&lib_only.join(rel), &memory.read(&f).unwrap()).unwrap();
            }
        }
    }
    let out = sync(&*fs, &prj, ours_m.parent(), &lib_only, true, &[]).unwrap();
    assert_eq!(row(&out.answer, "user:new").unwrap()["case"], "new");
    assert!(sync(&*fs, &prj, ours_m.parent(), Path::new("/mem/key"), true, &[]).is_err());
}

#[test]
fn a_take_never_overwrites_a_kept_item_that_holds_its_key() {
    let memory = MemoryFs::shared();
    let fs: Fs = memory.clone();
    let (original, copy) = (PathBuf::from("/mem/held/original/Plant.oecproj"), PathBuf::from("/mem/held/copy/Plant.oecproj"));
    let (id_a, id_b) = ("0193a4c2-0000-7000-8000-00000000000a", "0193a4c2-0000-7000-8000-00000000000b");
    let mut prj = demo_project();
    for key in ["user:a", "user:b"] {
        prj.symbols.push(UserSymbol { key: key.into(), name: key.into(), ..Default::default() });
    }
    let ids = prj.library_ids.entry("symbol".into()).or_default();
    ids.insert("user:a".into(), id_a.into());
    ids.insert("user:b".into(), id_b.into());
    ProjectFolderStore::create_in(&fs, &original, &prj).unwrap();
    copy_tree(&fs, &memory, original.parent().unwrap(), copy.parent().unwrap());
    let prj = load(&fs, &original);
    // The copy removes user:b and renames user:a to user:b.
    let mut renamed = prj.clone();
    renamed.symbols.retain(|s| s.key != "user:b");
    renamed.symbols.iter_mut().find(|s| s.key == "user:a").unwrap().key = "user:b".into();
    let ids = renamed.library_ids.get_mut("symbol").unwrap();
    ids.remove("user:a");
    ids.insert("user:b".into(), id_a.into());
    let rec = Arc::default();
    let mut wc = writer(&rec, || 1_000);
    commit(&fs, &copy, &prj, &renamed, &mut wc);
    let c_dir = copy.parent().unwrap().to_path_buf();

    let mut wo = writer(&rec, || 2_000);
    let out = sync(&*fs, &prj, original.parent(), &c_dir, true, &[]).unwrap();
    let rows = out.answer["items"].as_array().unwrap();
    let a = rows.iter().find(|r| r["project_id"] == id_a).unwrap();
    assert_eq!((a["case"].as_str(), a["held_by"].as_str(), a["taken"].as_bool()), (Some("source_newer"), Some(id_b), Some(false)), "{}", out.answer);
    let b = rows.iter().find(|r| r["project_id"] == id_b).unwrap();
    assert_eq!((b["case"].as_str(), b["taken"].as_bool()), (Some("removed_in_source"), Some(false)), "{}", out.answer);
    // A plain sync keeps both: the item removed in the source is not lost through the rename.
    let (_, kept) = sync_and_save(&fs, &original, &prj, &c_dir, &[], &mut wo);
    assert_eq!(kept, prj);
    // Both rows taken: the rename and the removal.
    let (_, taken) = sync_and_save(&fs, &original, &prj, &c_dir, &["symbol:user:b"], &mut wo);
    let keys: Vec<(&str, &str)> = taken.symbols.iter().filter(|s| s.key.starts_with("user:")).map(|s| (s.key.as_str(), s.name.as_str())).collect();
    assert_eq!(keys, vec![("user:b", "user:a")]);
    assert_eq!(hash(&taken, "user:b").id, id_a);

    // The project added its own user:b (no row of the source's): the rename is refused, not taken.
    let mut own = prj.clone();
    own.symbols.retain(|s| s.key != "user:b");
    own.symbols.push(UserSymbol { key: "user:b".into(), name: "Own".into(), ..Default::default() });
    own.library_ids.get_mut("symbol").unwrap().insert("user:b".into(), "0193a4c2-0000-7000-8000-0000000000ff".into());
    let out = sync(&*fs, &own, None, &c_dir, false, &[]).unwrap();
    assert!(out.taken.is_none(), "{}", out.answer);
    assert!(sync(&*fs, &own, None, &c_dir, false, &["symbol:user:b".into()]).is_err());
}

#[test]
fn a_new_item_with_the_id_derived_from_its_key_keeps_it_through_the_fix_up_of_the_ids() {
    let memory = MemoryFs::shared();
    let fs: Fs = memory.clone();
    let (ours_m, lib_m) = (PathBuf::from("/mem/derived/plant/Plant.oecproj"), PathBuf::from("/mem/derived/company/Company.oecproj"));
    let prj = with_symbol();
    ProjectFolderStore::create_in(&fs, &ours_m, &prj).unwrap();
    let mut company = prj.clone();
    company.symbols.push(UserSymbol { key: "user:new".into(), name: "New".into(), ..Default::default() });
    ProjectFolderStore::create_in(&fs, &lib_m, &company).unwrap();
    let prj = load(&fs, &ours_m);
    let company = load(&fs, &lib_m);
    assert_eq!(hash(&company, "user:new").id, Project::derived_library_id("symbol", "user:new"));
    let (mut next, _) = sync(&*fs, &prj, ours_m.parent(), &lib_m, false, &[]).unwrap().taken.unwrap();
    // What both front ends run after an edit.
    next.follow_library_ids(&prj);
    assert_eq!(hash(&next, "user:new").id, hash(&company, "user:new").id);
}

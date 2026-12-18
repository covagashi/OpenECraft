#![allow(unused_imports)]
use std::sync::Mutex;
use openecraft_core::working_copy::*;
// uses of the module
use openecraft_core::fsys::{FileSystem, Native};
use openecraft_core::model::Project;
use openecraft_core::objectid::{Client, Clients};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::path::Path;
use openecraft_core::history::History;
use openecraft_core::model::{ConnDef, Page, PageKind, SymbolInst, TextItem};
use openecraft_core::objectid::{counter_of, make};
use openecraft_core::sample::demo_project;
use openecraft_core::storage::{join, split, Files};
use openecraft_core::storage::merge::merge_files;
use std::collections::BTreeSet;
use std::sync::Arc;

/// The ID of the project folder the tests work on.
const KEY: &str = "0f4c2a9e";

fn computer(n: u64) -> Computer {
    Computer::new(|| n)
}

/// The project of `files` as a working copy on `computer`, which picks its client
/// number with `random` if it has none yet.
fn checkout(files: &Files, computer: &Computer, random: u64) -> Project {
    let mut prj = join(files).unwrap().0;
    prj.work_as(computer, KEY, random);
    prj
}

/// Adds a page with `texts` texts; returns the ids of the page and the texts.
fn add(prj: &mut Project, name: &str, texts: usize) -> Vec<u64> {
    let id = prj.new_id();
    let mut page = Page::new(id, name, name, PageKind::Schematic);
    let mut ids = vec![id];
    for _ in 0..texts {
        let text = prj.new_id();
        page.texts.push(TextItem { id: text, ..Default::default() });
        ids.push(text);
    }
    prj.pages.push(page);
    ids
}

fn json(prj: &Project) -> serde_json::Value {
    serde_json::from_str(&prj.to_json()).unwrap()
}

/// [`Project::resolve_clash`] of `prj` on `computer` with its counters of the project.
fn resolve(prj: &mut Project, theirs: &Project, base: Option<&Project>, computer: &Computer) -> Result<Option<Renumbered>, String> {
    let counters = computer.counters.get(KEY).cloned().unwrap_or_default();
    prj.resolve_clash(&json(theirs), base.map(json).as_ref(), &computer.id_in(KEY), &counters, &BTreeSet::new())
}

/// The numbers of `ours` that `theirs` clashes with.
fn clash(ours: &Project, theirs: &Project, own: &str) -> Vec<u16> {
    ours.clone().resolve_clash(&json(theirs), None, own, &BTreeMap::new(), &BTreeSet::new()).unwrap().map(|r| r.from).unwrap_or_default()
}

fn unique(prj: &Project) -> bool {
    let ids = prj.object_ids();
    ids.iter().collect::<BTreeSet<_>>().len() == ids.len()
}

#[test]
fn a_working_copy_takes_a_number_of_its_own_and_counts_from_zero() {
    let mut prj = demo_project();
    let c = computer(1);
    assert!(prj.work_as(&c, KEY, 41), "registered");
    assert_eq!(prj.client, 42);
    assert_eq!(prj.clients.of_computer(&c.id_in(KEY)).map(|c| c.number), Some(42));
    assert_eq!((prj.new_id(), prj.new_id()), (make(42, 0), make(42, 1)));
    // Opened again on the same computer: the same number, registered once.
    assert!(!prj.work_as(&c, KEY, 999));
    assert_eq!((prj.client, prj.clients.0.len()), (42, 2));
    // Client 0, the project from before, is registered like any other.
    let files = split(&prj).unwrap();
    assert_eq!(files.keys().filter(|f| f.starts_with("data/clients/")).collect::<Vec<_>>(), ["data/clients/0.json", "data/clients/42.json"]);
    // The file names the computer by an ID of this project alone, and always has a name
    // (versions before 3.28 need it to read the table).
    let record = String::from_utf8_lossy(&files["data/clients/42.json"]).to_string();
    assert!(record.contains(&c.id_in(KEY)) && !record.contains(&c.id), "{record}");
    assert_ne!(c.id_in(KEY), c.id_in("another project"));
    assert!(record.contains(&format!("\"name\": \"{NAME}\"")), "{record}");
}

#[test]
fn a_number_is_picked_at_random_among_the_unused_ones_and_never_0() {
    let mut clients = Clients::default();
    assert_eq!(choose(&clients, "a", 0), Some(1));
    assert_eq!(choose(&clients, "a", u64::from(MAX_NUMBER) - 1), Some(MAX_NUMBER));
    assert_eq!(choose(&clients, "a", u64::from(MAX_NUMBER)), Some(1));
    clients.add(Client { number: 5, computer: "b".into(), ..Default::default() });
    assert_eq!(choose(&clients, "a", 4), Some(6), "a number in use is skipped");
    assert_eq!(choose(&clients, "b", 3), Some(5), "a computer finds its own number");
    let full = Clients((0..=MAX_NUMBER).map(|number| Client { number, ..Default::default() }).collect());
    assert_eq!(choose(&full, "a", 7), None);
    // Computers with different IDs start at different numbers.
    let (a, b) = (computer(1), computer(2));
    assert_ne!(choose(&Clients::default(), &a.id, a.seed(KEY)), choose(&Clients::default(), &b.id, b.seed(KEY)));
    // One computer starts at another number in each project, so that two computers
    // that meet in one project do not meet in every other one.
    let starts: BTreeSet<Option<u16>> = (0..8).map(|n| choose(&Clients::default(), &a.id, a.seed(&format!("project {n}")))).collect();
    assert!(starts.len() > 1, "{starts:?}");
    // Without a number the project stays as it is.
    let mut prj = Project { clients: full, ..Default::default() };
    assert!(!prj.work_as(&computer(1), KEY, 7));
    assert_eq!(prj.client, 0);
}

#[test]
fn two_clones_that_add_objects_apart_merge_without_an_id_used_twice() {
    let base = split(&demo_project()).unwrap();
    let mut a = checkout(&base, &computer(1), 100);
    let mut b = checkout(&base, &computer(2), 200);
    let (ids_a, ids_b) = (add(&mut a, "A", 5), add(&mut b, "B", 5));
    let (merged, conflicts) = merge_files(&base, &split(&a).unwrap(), &split(&b).unwrap());
    assert!(conflicts.is_empty(), "{conflicts:?}");
    let merged = join(&merged).unwrap().0;
    assert!(unique(&merged));
    let all = merged.object_ids();
    assert!(ids_a.iter().chain(&ids_b).all(|id| all.contains(id)));
    assert_eq!(merged.clients.0.iter().map(|c| c.number).collect::<Vec<_>>(), [0, 12, 38]);
}

#[test]
fn a_reclone_reuses_its_number() {
    let base = split(&demo_project()).unwrap();
    let mut record = computer(1);
    let mut first = checkout(&base, &record, 100);
    add(&mut first, "A", 3);
    assert!(first.keep_counter(&mut record, KEY));
    let pushed = split(&first).unwrap();
    // A new clone on the same computer finds its number in the client files.
    let mut again = checkout(&pushed, &record, 4321);
    assert_eq!(again.client, first.client);
    assert_eq!(again.clients, first.clients);
    let next = again.new_id();
    assert_eq!(counter_of(next), 4, "the page and the three texts were 0 to 3");
    // Another settings folder of the same computer ID: the files hold the counter too.
    assert_eq!(checkout(&pushed, &computer(1), 4321).new_id(), next);
}

#[test]
fn no_id_is_reused_after_a_branch_switch_or_an_undo() {
    let base = split(&demo_project()).unwrap();
    let mut record = computer(1);
    let mut on_a = checkout(&base, &record, 100);
    let used = add(&mut on_a, "A", 4);
    // The record is written before the files that hold the ids.
    on_a.keep_counter(&mut record, KEY);
    // Back on the branch without those objects: none of their ids comes again.
    let mut on_b = checkout(&base, &record, 100);
    let new = add(&mut on_b, "B", 4);
    assert!(new.iter().all(|id| !used.contains(id)));
    assert_eq!(counter_of(new[0]), counter_of(used[4]) + 1);
    // Undo takes an object away, not its id.
    let mut history = History::new(&on_b);
    let undone = add(&mut on_b, "C", 0)[0];
    super::commit(&mut history, &on_b);
    history.undo(&mut on_b);
    assert!(!on_b.object_ids().contains(&undone));
    assert_eq!(on_b.new_id(), undone + 1);
}

#[test]
fn a_second_session_goes_on_where_the_first_stopped() {
    let mut record = computer(1);
    let mut first = checkout(&split(&demo_project()).unwrap(), &record, 100);
    add(&mut first, "A", 2);
    let written = split(&first).unwrap();
    // Objects the files never got (the copy was reset, the session ended before a save).
    let lost = add(&mut first, "B", 2);
    first.keep_counter(&mut record, KEY);
    // The record as the next run reads it from the settings folder.
    let record = Computer::parse(Some(&record.to_json())).unwrap();
    let mut second = checkout(&written, &record, 7);
    assert_eq!(second.new_id(), lost[2] + 1, "the counter comes from the record");
    // The files alone would give the ids of the lost objects again.
    assert_eq!(checkout(&written, &computer(1), 7).new_id(), lost[0]);
}

#[test]
fn ids_of_working_copies_stay_exact_json_numbers() {
    let mut clients = Clients::default();
    for random in 0..1000 {
        let Some(number) = choose(&clients, "", random) else { break };
        assert!((1..64).contains(&number), "{number}");
        // The largest id of the number comes back from a double, as JavaScript reads it.
        let id = make(number, openecraft_core::objectid::counter_of(u64::MAX));
        assert!(id < 1 << 53 && id as f64 as u64 == id);
        clients.add(Client { number, ..Default::default() });
    }
    assert_eq!(clients.0.len(), 64, "0 and the 63 numbers of working copies");
}

/// A store in memory: the file of the record as two programs of a computer share it.
fn shared(file: &Arc<Mutex<Option<Vec<u8>>>>, fail: &Arc<Mutex<bool>>) -> Store {
    let (read, write, fail) = (file.clone(), file.clone(), fail.clone());
    Store {
        read: Box::new(move || read.lock().unwrap().clone()),
        write: Box::new(move |c| {
            if *fail.lock().unwrap() {
                return Err("refused".into());
            }
            let mut file = write.lock().unwrap();
            *file = Some(c.merged(file.as_deref()));
            Ok(())
        }),
    }
}

#[test]
fn the_record_is_read_again_before_a_copy_takes_its_counter() {
    let (file, fail) = (Arc::default(), Arc::default());
    let me = computer(1);
    let mut editor = Installed::new(me.clone(), Some(shared(&file, &fail)));
    let mut cli = Installed::new(me, Some(shared(&file, &fail)));
    let base = split(&demo_project()).unwrap();
    let mut a = join(&base).unwrap().0;
    a.work_with(&mut editor, KEY);
    // The command line goes on in another copy of the project, on another branch.
    let mut b = join(&base).unwrap().0;
    b.work_with(&mut cli, KEY);
    let used = add(&mut b, "B", 3);
    cli.keep(&b, KEY).unwrap();
    // The editor opens its copy again: it goes on after the ids of the command line.
    let mut again = join(&base).unwrap().0;
    again.work_with(&mut editor, KEY);
    assert_eq!(again.client, b.client);
    assert_eq!(again.new_id(), used[3] + 1);
}

#[test]
fn a_record_that_cannot_be_written_stops_the_write_and_is_written_again() {
    let (file, fail) = (Arc::default(), Arc::<Mutex<bool>>::default());
    let mut this = Installed::new(computer(1), Some(shared(&file, &fail)));
    let mut prj = join(&split(&demo_project()).unwrap()).unwrap().0;
    prj.work_with(&mut this, KEY);
    let id = prj.new_id();
    *fail.lock().unwrap() = true;
    assert!(this.keep(&prj, KEY).is_err());
    // The next write tries again although the counter did not grow.
    *fail.lock().unwrap() = false;
    this.keep(&prj, KEY).unwrap();
    let stored = Computer::parse(file.lock().unwrap().as_deref()).unwrap();
    assert_eq!(stored.next(KEY, prj.client), counter_of(id) + 1);
}

#[test]
fn a_run_without_a_record_takes_a_number_of_its_own_and_registers_none() {
    let mut this = Installed::new(computer(1), None);
    let mut prj = demo_project();
    let clients = prj.clients.clone();
    assert!(!prj.work_with(&mut this, KEY));
    assert!(prj.client != 0 && prj.client <= MAX_NUMBER);
    assert_eq!(prj.clients, clients, "nothing registered");
    assert_eq!(openecraft_core::objectid::client_of(prj.new_id()), prj.client);
    this.keep(&prj, KEY).unwrap();
}

#[test]
fn a_project_that_replaces_a_working_copy_goes_on_as_it() {
    let mut copy = demo_project();
    copy.work_as(&computer(1), KEY, 41);
    let given = copy.new_id();
    // A command answered with the project as a plugin reads it: client 0 again.
    let mut answered = Project::from_json(&copy.to_json()).unwrap();
    assert_eq!(answered.client, 0);
    answered.go_on_as(&copy.working_copy());
    assert_eq!((answered.client, &answered.clients), (copy.client, &copy.clients));
    assert_eq!(answered.new_id(), given + 1);
    // A new project in its place keeps the client table and the number.
    let mut new = Project::default();
    new.go_on_as(&copy.working_copy());
    assert!(new.clients.get(copy.client).is_some());
    assert_eq!(new.new_id(), given + 1);
}

/// Adds an enclosure and a mounting page that shows it (a reference by id); returns
/// their ids.
fn add_mounting(prj: &mut Project, name: &str) -> (u64, u64) {
    let enclosure = prj.new_id();
    prj.layout.enclosures.push(openecraft_core::model::panel::Enclosure { id: enclosure, name: name.into(), ..Default::default() });
    let page = prj.new_id();
    prj.pages.push(Page::new(page, name, name, PageKind::Mounting(enclosure)));
    (enclosure, page)
}

#[test]
fn a_clash_on_pull_renumbers_the_local_copy_and_the_merge_succeeds() {
    // Two clones on two computers take the same number before either pushed.
    let (one, two) = (computer(1), computer(2));
    let base = split(&demo_project()).unwrap();
    let mut a = checkout(&base, &one, 100);
    let mut b = checkout(&base, &two, 100);
    assert_eq!(a.client, b.client);
    let number = a.client;
    let theirs_ids = add(&mut b, "B", 2);
    add_mounting(&mut b, "+B");
    add(&mut a, "A", 3);
    let (enclosure, page) = add_mounting(&mut a, "+A");
    // Without the renumbering the merge conflicts on the client file and on the ids.
    let (_, conflicts) = merge_files(&base, &split(&a).unwrap(), &split(&b).unwrap());
    assert!(conflicts.iter().any(|c| c.starts_with(&format!("data/clients/{number}.json"))), "{conflicts:?}");
    // B pushed first; A pulls: the clash is found before the merge.
    let theirs = join(&split(&b).unwrap()).unwrap().0;
    let pushed = join(&base).unwrap().0;
    assert_eq!(clash(&a, &theirs, &one.id_in(KEY)), vec![number]);
    assert_eq!(clash(&b, &theirs, &two.id_in(KEY)), Vec::<u16>::new(), "their own number");
    let done = resolve(&mut a, &theirs, Some(&pushed), &one).unwrap().unwrap();
    assert_eq!(done.from, [number]);
    assert_ne!(done.to, number);
    assert!(theirs.clients.get(done.to).is_none());
    assert_eq!(done.ids.len(), 6, "the page, its three texts, the enclosure and its page");
    assert_eq!(a.client, done.to);
    assert!(a.object_ids().iter().all(|id| openecraft_core::objectid::client_of(*id) != number), "no id of the number left");
    // Every reference follows its object.
    let (enclosure, page) = (done.ids[&enclosure], done.ids[&page]);
    let mounting = a.pages.iter().find(|p| p.id == page).unwrap();
    assert_eq!(mounting.kind.enclosure(), Some(enclosure));
    assert!(a.layout.enclosures.iter().any(|e| e.id == enclosure && e.name == "+A"));
    // The computer is registered under the new number; the old one is left to the other side.
    assert_eq!(a.clients.of_computer(&one.id_in(KEY)).map(|c| c.number), Some(done.to));
    assert!(a.clients.get(number).is_none());
    assert_eq!(openecraft_core::objectid::client_of(a.new_id()), done.to);
    assert_eq!(counter_of(a.new_id()), 7, "goes on after the renumbered ids");
    // The merge succeeds: no conflict, no id twice, both sides' objects kept.
    let (merged, conflicts) = merge_files(&base, &split(&a).unwrap(), &split(&b).unwrap());
    assert!(conflicts.is_empty(), "{conflicts:?}");
    let merged = join(&merged).unwrap().0;
    assert!(unique(&merged));
    assert!(theirs_ids.iter().all(|id| merged.object_ids().contains(id)), "nothing pushed renumbered");
    assert_eq!(merged.clients.get(number).map(|c| c.computer.clone()), Some(two.id_in(KEY)));
    assert_eq!(merged.clients.get(done.to).map(|c| c.computer.clone()), Some(one.id_in(KEY)));
    assert_eq!(merged.pages.iter().find(|p| p.id == page).and_then(|p| p.kind.enclosure()), Some(enclosure));
    // After the merge the clash is gone, and a reclone finds the new number.
    assert_eq!(clash(&a, &merged, &one.id_in(KEY)), Vec::<u16>::new());
    assert_eq!(checkout(&split(&merged).unwrap(), &one, 5).client, done.to);
}

#[test]
fn objects_that_were_pushed_keep_their_ids_and_no_clash_is_no_change() {
    let one = computer(1);
    let base_prj = checkout(&split(&demo_project()).unwrap(), &one, 100);
    let mut shared = base_prj.clone();
    let pushed = add(&mut shared, "P", 1);
    // Their side has our client file: nothing clashes, nothing changes.
    let mut a = shared.clone();
    add(&mut a, "A", 1);
    let before = a.clone();
    assert_eq!(resolve(&mut a, &shared, Some(&shared), &one), Ok(None));
    assert_eq!(a, before);
    // Their side lost our client file but holds objects of the number we do not have (a
    // copy that ran without a record): a clash; what the base holds keeps its id.
    let mut theirs = shared.clone();
    theirs.clients.0.retain(|c| c.number != a.client);
    theirs.pages.push(Page::new(make(a.client, 50), "T", "T", PageKind::Schematic));
    assert_eq!(clash(&a, &theirs, &one.id_in(KEY)), vec![a.client]);
    let done = resolve(&mut a, &theirs, Some(&shared), &one).unwrap().unwrap();
    assert!(pushed.iter().all(|id| a.object_ids().contains(id) && !done.ids.contains_key(id)));
    assert_eq!(done.ids.len(), 2, "the page and the text made after the push");
    // Client 0, a project from before client numbers, never clashes.
    assert_eq!(clash(&demo_project(), &theirs, &one.id_in(KEY)), Vec::<u16>::new());
}

#[test]
fn the_record_keeps_the_larger_counters_of_the_apps_that_share_it() {
    let dir = std::env::temp_dir().join(format!("openecraft-core-{}-computer", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    let path = dir.join(FILE);
    let made = Computer::load(&path).unwrap();
    assert_eq!(made.id.len(), 32);
    assert_eq!(Computer::load(&path).unwrap(), made, "made once");
    // The editor and the command line each keep counters.
    let (mut editor, mut cli) = (made.clone(), made.clone());
    assert!(editor.keep("p", 5, 10) && editor.keep("q", 5, 3));
    assert!(cli.keep("p", 5, 20) && !cli.keep("p", 5, 20) && !cli.keep("", 5, 1));
    cli.save(&path).unwrap();
    editor.save(&path).unwrap();
    let both = Computer::load(&path).unwrap();
    assert_eq!((both.next("p", 5), both.next("q", 5), both.next("p", 6)), (20, 3, 0));
    // A damaged record gets a new ID; the damaged one is kept beside.
    std::fs::write(&path, b"{ nope").unwrap();
    assert_ne!(Computer::load(&path).unwrap().id, made.id);
    assert_eq!(std::fs::read(path.with_extension("json.damaged")).unwrap(), b"{ nope");
    // A record that cannot be read is an error and stays as it is.
    let unreadable = dir.join("folder.json");
    std::fs::create_dir_all(&unreadable).unwrap();
    assert!(Computer::load(&unreadable).is_err());
    assert!(unreadable.is_dir());
    let _ = std::fs::remove_dir_all(&dir);
}

#[cfg(unix)]
#[test]
fn the_record_is_readable_by_the_user_alone() {
    use std::os::unix::fs::PermissionsExt;
    let dir = std::env::temp_dir().join(format!("openecraft-core-{}-private", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let path = dir.join(FILE);
    let mode = |path: &std::path::Path| std::fs::metadata(path).unwrap().permissions().mode() & 0o777;
    Computer::load(&path).unwrap();
    assert_eq!(mode(&path), 0o600);
    // A record an older version wrote readable by others is made private when it is read
    // (`Computer::load`, which `install_file` calls), before it is next written.
    std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o644)).unwrap();
    Computer::load(&path).unwrap();
    assert_eq!(mode(&path), 0o600);
    std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o644)).unwrap();
    Computer::load(&path).unwrap().save(&path).unwrap();
    assert_eq!(mode(&path), 0o600);
    let _ = std::fs::remove_dir_all(&dir);
}

/// What the places in `there` hold: the project, anything else is gone.
fn there(places: &'static [&'static str]) -> impl Fn(&str) -> Held {
    move |p: &str| if places.contains(&p) { Held::Project } else { Held::Gone }
}

/// No two places are one folder.
fn apart(_: &str) -> bool {
    false
}

#[test]
fn a_folder_with_the_id_of_one_still_there_is_a_copy_and_a_moved_one_is_not() {
    let mut c = computer(1);
    assert_eq!(c.place("p", "a/P.oecproj", false, there(&["a/P.oecproj"]), apart), Place::Known, "the first place");
    assert_eq!(c.place("p", "a/P.oecproj", false, there(&["a/P.oecproj"]), apart), Place::Known, "the same place");
    // Copied by hand: the first place still holds the project. The copy is not recorded,
    // so it is told every time until it gets an ID of its own or is kept.
    let both = there(&["a/P.oecproj", "b/P.oecproj"]);
    assert_eq!(c.place("p", "b/P.oecproj", false, &both, apart), Place::Copy { of: "a/P.oecproj".into() });
    assert_eq!(c.place("p", "b/P.oecproj", false, &both, apart), Place::Copy { of: "a/P.oecproj".into() });
    c.accept("p", "b/P.oecproj");
    assert_eq!(c.place("p", "b/P.oecproj", false, &both, apart), Place::Known, "kept");
    // The original moves beside the kept copy: a move, not a copy of the kept one.
    assert_eq!(c.place("p", "c/P.oecproj", false, there(&["b/P.oecproj", "c/P.oecproj"]), apart), Place::Moved);
    assert_eq!(c.folders["p"], ["b/P.oecproj", "c/P.oecproj"]);
    // A folder in a git work tree is never told: it cannot be told from a clone.
    assert_eq!(c.place("p", "d/P.oecproj", true, there(&["b/P.oecproj", "c/P.oecproj", "d/P.oecproj"]), apart), Place::Known);
    // No ID: nothing to tell, nothing recorded.
    assert_eq!(c.place("", "e/P.oecproj", false, |_| Held::Project, apart), Place::Known);
    assert!(!c.folders.contains_key(""));
}

#[test]
fn a_place_that_cannot_be_reached_is_kept_and_one_folder_under_two_names_is_no_copy() {
    let mut c = computer(1);
    c.place("p", "n/P.oecproj", false, there(&["n/P.oecproj"]), apart);
    // The share of the original is offline: the place is kept, the folder opened now is
    // not recorded, and it is told once the share is back.
    let offline = |p: &str| if p == "n/P.oecproj" { Held::Unknown } else { Held::Project };
    assert_eq!(c.place("p", "c/P.oecproj", false, offline, apart), Place::Known);
    assert_eq!(c.folders["p"], ["n/P.oecproj"]);
    assert_eq!(c.place("p", "c/P.oecproj", false, there(&["n/P.oecproj", "c/P.oecproj"]), apart), Place::Copy { of: "n/P.oecproj".into() });
    // The same folder reached by another name (a share under its full name): recorded beside.
    let alias = |p: &str| p == "n/P.oecproj";
    assert_eq!(c.place("p", "N/P.oecproj", false, there(&["n/P.oecproj", "N/P.oecproj"]), alias), Place::Known);
    assert_eq!(c.folders["p"], ["n/P.oecproj", "N/P.oecproj"]);
}

#[test]
fn a_record_without_places_still_reads_and_the_places_are_shared() {
    // The record of a version before the places.
    let old = Computer::parse(Some(br#"{ "id": "abc", "counters": { "p": { "5": 7 } } }"#)).unwrap();
    assert!(old.folders.is_empty());
    assert_eq!(old.next("p", 5), 7);
    assert!(!String::from_utf8(old.to_json()).unwrap().contains("folders"), "no places written while there are none");
    // A place the editor recorded is known to the command line that shares the record.
    let (file, fail) = (Arc::default(), Arc::default());
    let me = computer(1);
    let mut editor = Installed::new(me.clone(), Some(shared(&file, &fail)));
    let mut cli = Installed::new(me, Some(shared(&file, &fail)));
    let both = there(&["a/P.oecproj", "b/P.oecproj"]);
    assert_eq!(editor.place("p", "a/P.oecproj", false, &both, apart), Place::Known);
    assert_eq!(cli.place("p", "b/P.oecproj", false, &both, apart), Place::Copy { of: "a/P.oecproj".into() });
    cli.accept("p", "b/P.oecproj");
    assert_eq!(editor.place("p", "b/P.oecproj", false, &both, apart), Place::Known, "kept by the command line");
}

#[test]
fn a_counter_kept_later_does_not_take_back_a_place_another_program_kept() {
    let (file, fail) = (Arc::default(), Arc::default());
    let me = computer(1);
    let mut editor = Installed::new(me.clone(), Some(shared(&file, &fail)));
    let mut cli = Installed::new(me, Some(shared(&file, &fail)));
    let both = there(&["a/P.oecproj", "b/P.oecproj"]);
    editor.place("p", "a/P.oecproj", false, &both, apart);
    // The command line keeps the copy; then the editor, which read the places before,
    // keeps a counter of its project.
    cli.accept("p", "b/P.oecproj");
    let mut prj = join(&split(&demo_project()).unwrap()).unwrap().0;
    prj.work_with(&mut editor, KEY);
    add(&mut prj, "A", 1);
    editor.keep(&prj, KEY).unwrap();
    let stored = Computer::parse(file.lock().unwrap().as_deref()).unwrap();
    assert_eq!(stored.folders["p"], ["a/P.oecproj", "b/P.oecproj"]);
    // A place one program forgot (the folder moved) stays out after the write.
    assert_eq!(cli.place("p", "c/P.oecproj", false, there(&["b/P.oecproj", "c/P.oecproj"]), apart), Place::Moved);
    editor.keep(&prj, KEY).unwrap();
    add(&mut prj, "B", 1);
    editor.keep(&prj, KEY).unwrap();
    let stored = Computer::parse(file.lock().unwrap().as_deref()).unwrap();
    assert_eq!(stored.folders["p"], ["b/P.oecproj", "c/P.oecproj"]);
}

#[test]
fn a_project_saved_as_a_new_project_is_client_0_again() {
    let mut copy = demo_project();
    copy.work_as(&computer(1), KEY, 41);
    let given = add(&mut copy, "N", 0)[0];
    let new = copy.as_new_project();
    assert_eq!(new.client, 0);
    assert_eq!(new.clients, copy.clients, "the numbers taken stay taken");
    assert!(new.object_ids().contains(&given), "the objects stay as they are");
    assert!(!split(&copy).unwrap().contains_key("data/next_id.json"));
    assert!(split(&new).unwrap().contains_key("data/next_id.json"), "the counter is in the files, not in the record");
    assert!(matches!(demo_project().as_new_project(), std::borrow::Cow::Borrowed(_)));
}

/// The projects of two computers that took the same number (`random` picks it), and the
/// common ancestor.
fn same_number(random: u64) -> (Project, Project, Project) {
    let base = split(&demo_project()).unwrap();
    let (a, b) = (checkout(&base, &computer(1), random), checkout(&base, &computer(2), random));
    assert_eq!(a.client, b.client);
    (join(&base).unwrap().0, a, b)
}

#[test]
fn texts_and_property_values_that_look_like_ids_stay_and_make_no_clash() {
    use openecraft_core::model::{prop_value::PropValue, properties::PropId};
    // An IMEI: as a number it would be an id of client 2.
    const IMEI: u64 = 356_938_035_643_809;
    assert_eq!(openecraft_core::objectid::client_of(IMEI), 2);
    let (base, mut a, mut b) = same_number(1);
    assert_eq!(a.client, 2);
    let page = add(&mut a, "A", 1)[0];
    a.pages.last_mut().unwrap().texts[0].text = IMEI.to_string();
    a.property_rows.set(page, PropId(7), 0, Some(PropValue::Int(IMEI as i64)));
    a.property_rows.set(page, PropId(8), 0, Some(PropValue::Text(IMEI.to_string())));
    // Their side registers no number 2 but holds the same text and value: no clash.
    let mut theirs = base.clone();
    let id = theirs.new_id();
    let mut t = Page::new(id, "T", "T", PageKind::Schematic);
    t.texts.push(TextItem { id: theirs.new_id(), text: IMEI.to_string(), ..Default::default() });
    theirs.pages.push(t);
    theirs.property_rows.set(id, PropId(7), 0, Some(PropValue::Int(IMEI as i64)));
    assert!(clash(&a, &theirs, &computer(1).id_in(KEY)).is_empty());
    // A real clash: the page is renumbered, its text and values stay as they were.
    add(&mut b, "B", 0);
    let done = resolve(&mut a, &b, Some(&base), &computer(1)).unwrap().unwrap();
    assert!(!done.ids.contains_key(&IMEI));
    assert_eq!(done.ids.len(), 2, "the page and its text");
    let page = done.ids[&page];
    let renumbered = a.pages.iter().find(|p| p.id == page).unwrap();
    assert_eq!(renumbered.texts[0].text, IMEI.to_string());
    assert_eq!(a.property_rows.get(page, PropId(7), 0), Some(&PropValue::Int(IMEI as i64)));
    assert_eq!(a.property_rows.get(page, PropId(8), 0), Some(&PropValue::Text(IMEI.to_string())));
}

#[test]
fn a_resolve_undone_is_found_and_resolved_again_under_the_same_number() {
    let (base, mut a, mut b) = same_number(100);
    let number = a.client;
    add(&mut a, "A", 1);
    add(&mut b, "B", 1);
    let mut history = History::new(&a);
    let first = resolve(&mut a, &b, Some(&base), &computer(1)).unwrap().unwrap();
    super::commit(&mut history, &a);
    history.undo(&mut a);
    // The old ids and the registration of the number given up are back.
    assert!(a.object_ids().iter().any(|id| openecraft_core::objectid::client_of(*id) == number));
    assert_eq!(clash(&a, &b, &computer(1).id_in(KEY)), vec![number]);
    let again = resolve(&mut a, &b, Some(&base), &computer(1)).unwrap().unwrap();
    assert_eq!(again.to, first.to, "the number the computer took before");
    assert!(a.clients.get(number).is_none());
    assert!(a.object_ids().iter().all(|id| openecraft_core::objectid::client_of(*id) != number));
    assert!(unique(&a));
}

#[test]
fn a_number_the_other_side_registers_to_this_computer_is_taken_again() {
    let (base, mut a, mut b) = same_number(100);
    add(&mut a, "A", 1);
    // Another clone on this computer resolved first and pushed: its number is in their files.
    b.clients.add(Client { number: 40, name: NAME.into(), computer: computer(1).id_in(KEY) });
    let done = resolve(&mut a, &b, Some(&base), &computer(1)).unwrap().unwrap();
    assert_eq!(done.to, 40);
    assert_eq!(a.clients.0.iter().filter(|c| c.computer == computer(1).id_in(KEY)).count(), 1);
}

#[test]
fn a_clash_that_cannot_be_resolved_is_an_error() {
    let (base, mut a, b) = same_number(100);
    // Every number taken: none is left.
    let mut full = b.clone();
    for number in 1..=MAX_NUMBER {
        if full.clients.get(number).is_none() {
            full.clients.add(Client { number, name: "x".into(), computer: "other".into() });
        }
    }
    let err = resolve(&mut a.clone(), &full, Some(&base), &computer(1)).unwrap_err();
    assert!(err.contains("No client number is left"), "{err}");
    // An ID of no computer of the project, or none.
    assert!(a.resolve_clash(&json(&b), Some(&json(&base)), "", &BTreeMap::new(), &BTreeSet::new()).is_err());
    assert!(a.resolve_clash(&json(&b), Some(&json(&base)), "not registered", &BTreeMap::new(), &BTreeSet::new()).is_err());
}

#[test]
fn a_program_that_goes_on_as_a_number_given_up_stops_writing() {
    let (file, fail) = (Arc::default(), Arc::default());
    let me = computer(1);
    let mut editor = Installed::new(me.clone(), Some(shared(&file, &fail)));
    let mut cli = Installed::new(me, Some(shared(&file, &fail)));
    let base = split(&demo_project()).unwrap();
    let mut open = join(&base).unwrap().0;
    open.work_with(&mut editor, KEY);
    let number = open.client;
    // The command line resolves a clash and gives the number up.
    cli.retire(KEY, &[number]).unwrap();
    // The next save stops, also one without a new id (a symbol moved).
    assert!(editor.keep(&open, KEY).is_err(), "without a new id");
    add(&mut open, "E", 0);
    let err = editor.keep(&open, KEY).unwrap_err();
    assert!(err.contains(&number.to_string()), "{err}");
    // A later save without a new id is refused too: the refused counter was not kept.
    assert!(editor.keep(&open, KEY).is_err(), "refused again");
    assert_eq!(editor.computer().next(KEY, number), 0);
    // Opened again, the copy does not take the number again.
    let mut again = join(&base).unwrap().0;
    again.work_with(&mut editor, KEY);
    assert_ne!(again.client, number);
    // The record of a version before keeps nothing given up.
    assert!(Computer::parse(Some(br#"{ "id": "abc" }"#)).unwrap().retired.is_empty());
}

#[test]
fn a_number_given_up_in_one_split_project_stops_no_other() {
    let (file, fail) = (Arc::default(), Arc::default());
    let me = computer(1);
    let mut editor = Installed::new(me.clone(), Some(shared(&file, &fail)));
    let mut cli = Installed::new(me, Some(shared(&file, &fail)));
    // Split projects share one key: two of them work as the same number.
    let mut other = demo_project();
    other.work_with(&mut editor, SHARED);
    cli.retire(SHARED, &[other.client]).unwrap();
    add(&mut other, "B", 0);
    editor.keep(&other, SHARED).unwrap();
    assert!(!cli.computer().is_retired(SHARED, other.client));
}

#[test]
fn installed_counters_are_read_again_and_the_new_ids_start_above_them() {
    let (file, fail) = (Arc::default(), Arc::default());
    let me = computer(1);
    let mut stale = Installed::new(me.clone(), Some(shared(&file, &fail)));
    let mut editor = Installed::new(me.clone(), Some(shared(&file, &fail)));
    // Another worktree on this computer gave ids of 40 since this program read the record.
    let mut w1 = demo_project();
    w1.work_as(&me, KEY, 39);
    assert_eq!(w1.client, 40);
    for _ in 0..20 {
        w1.new_id();
    }
    editor.keep(&w1, KEY).unwrap();
    assert_eq!(stale.computer().next(KEY, 40), 0, "not read yet");
    assert_eq!(stale.project_of(&me.id_in(KEY)), None, "the stale record knows no project yet");
    let counters = stale.counters(KEY);
    assert_eq!(counters.get(&40), Some(&20));
    assert_eq!(stale.project_of(&me.id_in(KEY)).as_deref(), Some(KEY));
    // A clash resolved to 40 starts above what was given.
    let (base, mut a, mut b) = same_number(100);
    a.clients.add(Client { number: 40, name: NAME.into(), computer: me.id_in(KEY) });
    b.clients.add(Client { number: 40, name: NAME.into(), computer: me.id_in(KEY) });
    let ids = add(&mut a, "A", 1);
    add(&mut b, "B", 0);
    let done = a.resolve_clash(&json(&b), Some(&json(&base)), &me.id_in(KEY), &counters, &BTreeSet::new()).unwrap().unwrap();
    assert_eq!(done.to, 40);
    assert_eq!(ids.iter().map(|id| counter_of(done.ids[id])).collect::<Vec<_>>(), [20, 21]);
    assert_eq!(counter_of(a.new_id()), 22);
}

#[test]
fn custom_properties_defined_under_the_clashing_number_are_renumbered() {
    use openecraft_core::model::{prop_value::PropValue, properties::{PropDef, PropId}};
    let (base, mut a, mut b) = same_number(100);
    let number = a.client;
    let define = |prj: &mut Project, key: &str| {
        prj.property_db.properties.push(PropDef { key: key.into(), ..Default::default() });
        prj.normalize();
        prj.property_db.properties.iter().find(|d| d.key == key).unwrap().id
    };
    let (mine, theirs) = (define(&mut a, "Mine"), define(&mut b, "Theirs"));
    assert_eq!(mine, theirs, "the same id on both sides");
    assert_eq!(mine.0 >> 16, u32::from(number) + 1);
    let page = add(&mut a, "A", 0)[0];
    a.property_rows.set(page, mine, 0, Some(PropValue::Text("x".into())));
    add(&mut b, "B", 0);
    let done = resolve(&mut a, &b, Some(&base), &computer(1)).unwrap().unwrap();
    let moved = PropId(done.props[&mine.0]);
    assert_eq!(moved.0 >> 16, u32::from(done.to) + 1);
    let def = a.property_db.properties.iter().find(|d| d.key == "Mine").unwrap();
    assert_eq!(def.id, moved);
    assert_eq!(a.property_rows.get(done.ids[&page], moved, 0), Some(&PropValue::Text("x".into())));
    assert!(a.property_rows.props().iter().all(|p| *p != mine));
    // A property that was pushed keeps its id.
    let mut pushed = checkout(&split(&a).unwrap(), &computer(1), 100);
    assert_eq!(pushed.client, done.to);
    let shared = define(&mut pushed, "Shared");
    let mut theirs_now = pushed.clone();
    theirs_now.clients.0.retain(|c| c.number != pushed.client);
    theirs_now.clients.add(Client { number: pushed.client, name: NAME.into(), computer: "other".into() });
    let again = resolve(&mut pushed.clone(), &theirs_now, Some(&pushed), &computer(1)).unwrap().unwrap();
    assert!(!again.props.contains_key(&shared.0));
}

#[test]
fn ids_kept_as_text_follow_their_objects() {
    use openecraft_core::model::checks::Accepted;
    let (base, mut a, mut b) = same_number(100);
    let ids = add(&mut a, "A", 1);
    let (page, text) = (ids[0], ids[1]);
    a.integration.baseline.entry("connector".into()).or_default().insert("Document|A|page_id".into(), page.to_string());
    a.integration.baseline.entry("connector".into()).or_default().insert("Document|A|name".into(), page.to_string());
    a.check_settings.accepted.push(Accepted { id: format!("E001:0000abcd:{text}"), message: "m".into(), ..Default::default() });
    add(&mut b, "B", 0);
    let done = resolve(&mut a, &b, Some(&base), &computer(1)).unwrap().unwrap();
    let baseline = &a.integration.baseline["connector"];
    assert_eq!(baseline["Document|A|page_id"], done.ids[&page].to_string());
    assert_eq!(baseline["Document|A|name"], page.to_string(), "a value that is no id field stays");
    assert_eq!(a.check_settings.accepted[0].id, format!("E001:0000abcd:{}", done.ids[&text]));
}

#[test]
fn a_subproject_taken_out_with_ids_to_renumber_is_inserted_first() {
    use openecraft_core::model::subproject::Child;
    let (base, mut a, mut b) = same_number(100);
    let page = add(&mut a, "A", 0)[0];
    a.subprojects.children.push(Child { name: "S".into(), pages: vec![page], out: true, ..Default::default() });
    add(&mut b, "B", 0);
    let before = a.clone();
    let err = resolve(&mut a, &b, Some(&base), &computer(1)).unwrap_err();
    assert!(err.contains("Subproject S"), "{err}");
    assert_eq!(a, before, "nothing changed");
    // Inserted again (no longer out): resolved.
    a.subprojects.children[0].out = false;
    assert!(resolve(&mut a, &b, Some(&base), &computer(1)).unwrap().is_some());
}

#[test]
fn the_clash_of_two_other_computers_is_an_error_naming_both() {
    let mut ours = demo_project();
    let mut theirs = demo_project();
    ours.clients.add(Client { number: 12, name: NAME.into(), computer: "aaaa".into() });
    theirs.clients.add(Client { number: 12, name: NAME.into(), computer: "bbbb".into() });
    let err = ours.resolve_clash(&json(&theirs), None, &computer(3).id_in(KEY), &BTreeMap::new(), &BTreeSet::new()).unwrap_err();
    assert!(err.contains("12") && err.contains("aaaa") && err.contains("bbbb") && err.contains("resolve_client_clash"), "{err}");
}

#[test]
fn a_number_this_computer_gave_up_is_never_taken_again() {
    let (base, mut a, mut b) = same_number(100);
    let own = computer(1).id_in(KEY);
    // 12 was given up by another clone of this computer and is still registered here and there.
    a.clients.add(Client { number: 12, name: NAME.into(), computer: own.clone() });
    b.clients.add(Client { number: 12, name: NAME.into(), computer: own.clone() });
    add(&mut a, "A", 0);
    let retired: BTreeSet<u16> = [12].into();
    let done = a.resolve_clash(&json(&b), Some(&json(&base)), &own, &BTreeMap::new(), &retired).unwrap().unwrap();
    assert_ne!(done.to, 12);
    assert!(a.clients.get(12).is_none(), "the registration of the number given up is dropped");
}

#[test]
fn the_record_keeps_the_first_copy_of_a_place_and_its_larger_number() {
    let mut c = Computer::new(|| 7);
    assert!(c.keep_copy("p", "/a", &CopyRecord { id: "0000000a".into(), seq: 0 }));
    // Another program drew another ID for the place meanwhile: the first stays.
    assert!(!c.keep_copy("p", "/a", &CopyRecord { id: "0000000b".into(), seq: 9 }));
    assert!(c.keep_copy("p", "/a", &CopyRecord { id: "0000000a".into(), seq: 3 }));
    assert!(!c.keep_copy("p", "/a", &CopyRecord { id: "0000000a".into(), seq: 2 }), "a number never goes back");
    assert_eq!(c.copy("p", "/a"), Some(&CopyRecord { id: "0000000a".into(), seq: 3 }));
    assert!(c.copy("p", "/b").is_none() && c.copy("q", "/a").is_none());
    // The apps that share the record keep the larger number; a record without copies is written as before.
    let mut other = c.clone();
    other.keep_copy("p", "/a", &CopyRecord { id: "0000000a".into(), seq: 8 });
    other.keep_copy("p", "/b", &CopyRecord { id: "0000000c".into(), seq: 1 });
    let merged = Computer::parse(Some(&c.merged(Some(&other.to_json())))).unwrap();
    assert_eq!((merged.copy("p", "/a").map(|r| r.seq), merged.copy("p", "/b").map(|r| r.id.as_str())), (Some(8), Some("0000000c")));
    let plain = Computer::new(|| 7);
    assert!(!String::from_utf8(plain.to_json()).unwrap().contains("copies"));
}

/// Regression: the ends of a planned connection are kept as text and follow their symbols, or the
/// plan would name those of the other computer.
#[test]
fn a_planned_connection_follows_its_symbols_when_a_clash_is_resolved() {
    use openecraft_core::model::connection::PinKey;
    let (base, mut a, mut b) = same_number(100);
    add(&mut b, "B", 4);
    let page = add(&mut a, "A", 0)[0];
    let ends = [a.new_id(), a.new_id()];
    let id = a.new_id();
    let pg = a.pages.iter_mut().find(|p| p.id == page).unwrap();
    pg.symbols.extend(ends.map(|id| SymbolInst { id, sym: "lamp".into(), ..Default::default() }));
    pg.conn_defs.push(ConnDef { id, from: Some(PinKey(ends[0], 0)), to: Some(PinKey(ends[1], 1)), ..Default::default() });
    let done = resolve(&mut a, &b, Some(&base), &computer(1)).unwrap().unwrap();
    let pg = a.pages.iter().find(|p| p.id == done.ids[&page]).unwrap();
    assert_eq!(pg.conn_defs[0].planned(), Some((PinKey(done.ids[&ends[0]], 0), PinKey(done.ids[&ends[1]], 1))));
}

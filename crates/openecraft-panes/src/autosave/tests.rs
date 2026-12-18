use super::*;
use eframe::Storage as _;
use openecraft_core::model::Project;

impl Autosave {
    pub fn set_pending_for_test(&mut self, writing: std::thread::JoinHandle<()>) { self.writing = Some(writing); }
}

fn store(name: &str) -> Store {
    let dir = std::env::temp_dir().join(format!("openecraft-autosave-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    Store::at(dir.display().to_string())
}

fn named(name: &str) -> Project {
    let mut prj = Project::default();
    prj.info.name = name.into();
    prj
}

#[test]
fn the_stored_project_and_parts_replace_the_start_up_ones() {
    let store = store("replace");
    let ctx = egui::Context::default();
    let mut parts = PartsDb::default();
    parts.parts.push(openecraft_parts::Part { number: "P1".into(), ..Default::default() });
    // A first run saves.
    let mut first = Autosave::start(store.clone(), &ctx, &PartsDb::default());
    let mut session = Session::new(named("stored"), None);
    let mut start_parts = PartsDb::default();
    assert!(!first.save(&session, &parts), "nothing is written before the stored values arrived");
    first.poll(&mut session, &mut start_parts);
    assert!(first.save(&session, &parts));

    // The next run starts with another project and gets the stored one.
    let mut next = Autosave::start(store, &ctx, &PartsDb::default());
    let mut session = Session::new(named("start"), None);
    let mut db = PartsDb::default();
    assert!(next.poll(&mut session, &mut db));
    assert_eq!(session.prj.info.name, "stored");
    assert!(db.parts.iter().any(|p| p.number == "P1"));
}

#[test]
fn values_arriving_after_a_change_do_not_replace_it() {
    let store = store("late");
    let ctx = egui::Context::default();
    let saved = Session::new(named("stored"), None);
    store.store(PROJECT, openecraft_core::archive::pack(&saved.prj).into_bytes());
    store.store(PARTS, b"{}".to_vec());
    let mut autosave = Autosave::start(store, &ctx, &PartsDb::default());
    let mut session = Session::new(named("start"), None);
    session.prj.test_edit().info.name = "edited".into();
    session.commit(true);
    let mut parts = PartsDb::default();
    parts.parts.push(openecraft_parts::Part { number: "new".into(), ..Default::default() });
    assert!(!autosave.poll(&mut session, &mut parts));
    assert_eq!(session.prj.info.name, "edited");
    assert!(parts.parts.iter().any(|p| p.number == "new"));
}

#[test]
fn unsaved_changes_of_the_last_session_stay_unsaved() {
    let store = store("unsaved");
    let ctx = egui::Context::default();
    store.store(PROJECT, openecraft_core::archive::pack(&named("stored")).into_bytes());
    let mut autosave = Autosave::start(store, &ctx, &PartsDb::default());
    let mut session = Session::new(named("start"), Some("plant.oec".into()));
    // The shell restores the flag stored at the last close.
    session.mark_unsaved();
    assert!(autosave.poll(&mut session, &mut PartsDb::default()));
    assert_eq!(session.prj.info.name, "stored");
    assert!(session.dirty(), "the file on disk does not hold the restored changes");
}

#[test]
fn values_arriving_after_a_replacement_do_not_replace_it() {
    let store = store("replaced");
    let ctx = egui::Context::default();
    store.store(PROJECT, openecraft_core::archive::pack(&named("stored")).into_bytes());
    let mut autosave = Autosave::start(store, &ctx, &PartsDb::default());
    let mut session = Session::new(named("start"), None);
    session.replace(named("opened"), Some("opened.oec".into()), None);
    assert!(!autosave.poll(&mut session, &mut PartsDb::default()));
    assert_eq!(session.prj.info.name, "opened");
}

#[test]
fn later_saves_are_written_on_another_thread() {
    let store = store("thread");
    let ctx = egui::Context::default();
    let mut autosave = Autosave::start(store.clone(), &ctx, &PartsDb::default());
    let mut session = Session::new(named("first"), None);
    autosave.poll(&mut session, &mut PartsDb::default());
    assert!(autosave.save(&session, &PartsDb::default()), "the first write is made at once");
    session.prj.test_edit().info.name = "second".into();
    assert!(autosave.save(&session, &PartsDb::default()));
    session.prj.test_edit().info.name = "third".into();
    autosave.save(&session, &PartsDb::default());
    autosave.finish();
    // The next run gets the last state saved.
    let mut next = Autosave::start(store, &ctx, &PartsDb::default());
    let mut restored = Session::new(named("start"), None);
    assert!(next.poll(&mut restored, &mut PartsDb::default()));
    assert_eq!(restored.prj.info.name, "third");
}

#[test]
fn a_recovery_copy_is_claimed_only_once_it_is_written() {
    let ctx = egui::Context::default();
    let mut autosave = Autosave::start(store("backup"), &ctx, &PartsDb::default());
    let mut session = Session::new(named("work"), None);
    let mut parts = PartsDb::default();
    assert!(autosave.backup().is_none());
    // Before the stored values arrived nothing is written.
    autosave.save(&session, &parts);
    autosave.finish();
    assert!(autosave.backup().is_none());
    autosave.poll(&mut session, &mut parts);
    autosave.save(&session, &parts);
    autosave.finish();
    let state = session.history.state();
    assert_eq!(autosave.backup().map(|(s, _)| *s), Some(state));
    // A later change is not in it until the next write.
    session.prj.test_edit().info.name = "more".into();
    session.commit(true);
    assert_ne!(autosave.backup().map(|(s, _)| *s), Some(session.history.state()));
}

#[test]
fn a_failed_write_is_no_recovery_copy() {
    // A file where the folder of the store should be: nothing can be written.
    let file = std::env::temp_dir().join(format!("openecraft-autosave-blocked-{}", std::process::id()));
    std::fs::write(&file, b"x").unwrap();
    let ctx = egui::Context::default();
    let mut autosave = Autosave::start(Store::at(file.display().to_string()), &ctx, &PartsDb::default());
    let mut session = Session::new(named("work"), None);
    let mut parts = PartsDb::default();
    autosave.poll(&mut session, &mut parts);
    assert!(!autosave.save(&session, &parts));
    autosave.finish();
    assert!(autosave.backup().is_none());
    let _ = std::fs::remove_file(file);
}

#[test]
fn a_recovery_copy_that_cannot_be_read_is_not_restored_and_drops_the_file() {
    // As a copy of a newer format: `archive::unpack` refuses it (tested in core).
    let store = store("unreadable");
    let ctx = egui::Context::default();
    store.store(PROJECT, b"oec-deflate-base64:not a project".to_vec());
    let mut autosave = Autosave::start(store, &ctx, &PartsDb::default());
    let mut session = Session::new(named("start"), Some("plant.oec".into()));
    autosave.poll(&mut session, &mut PartsDb::default());
    assert_eq!(session.prj.info.name, "start");
    // Saving the start-up project must not replace the file the copy belonged to.
    assert_eq!(session.file_name, None);
    assert!(autosave.refused.is_some());
}

#[test]
fn a_project_the_start_up_replaced_keeps_a_recovery_copy_that_cannot_be_read() {
    let store = store("unreadable-start");
    let ctx = egui::Context::default();
    store.store(PROJECT, b"oec-deflate-base64:a copy of a newer version".to_vec());
    let mut autosave = Autosave::start(store, &ctx, &PartsDb::default());
    let mut session = Session::new(named("start"), None);
    // the welcome page closes the project of the start: no change of the user.
    session.replace(named("none"), None, None);
    autosave.started(&session);
    autosave.poll(&mut session, &mut PartsDb::default());
    assert!(autosave.keeps_stored(&session));
    session.prj.test_edit().info.name = "edited".into();
    session.commit(true);
    assert!(!autosave.keeps_stored(&session));
}

#[test]
fn a_recovery_copy_that_cannot_be_read_stays_in_the_store_until_the_project_changes() {
    let store = store("foreign");
    let ctx = egui::Context::default();
    let foreign = b"oec-deflate-base64:a copy of a newer version".to_vec();
    store.store(PROJECT, foreign.clone());
    let stored = |store: &Store| {
        store.load(&ctx, PROJECT);
        std::iter::from_fn(|| store.poll()).find(|(key, _)| key == PROJECT).and_then(|(_, value)| value)
    };
    let mut autosave = Autosave::start(store.clone(), &ctx, &PartsDb::default());
    let mut session = Session::new(named("start"), None);
    autosave.poll(&mut session, &mut PartsDb::default());
    assert!(autosave.keeps_stored(&session));
    autosave.save(&session, &PartsDb::default());
    autosave.finish();
    assert_eq!(stored(&store), Some(foreign.clone()));
    let mut closing = crate::shutdown::Shutdown::start(&mut autosave, &session, &[], &PartsDb::default(), &Default::default(), &ctx);
    while !closing.poll() {
        assert!(closing.error.is_none(), "{:?}", closing.error);
        std::thread::yield_now();
    }
    assert_eq!(closing.prepared.as_ref().unwrap().get_string("project_packed"), None);
    assert_eq!(stored(&store), Some(foreign));
    // An edit makes the project the user's: it is saved again.
    let mut autosave = Autosave::start(store.clone(), &ctx, &PartsDb::default());
    let mut session = Session::new(named("start"), None);
    autosave.poll(&mut session, &mut PartsDb::default());
    session.prj.test_edit().info.name = "edited".into();
    session.commit(true);
    assert!(!autosave.keeps_stored(&session));
    autosave.save(&session, &PartsDb::default());
    autosave.finish();
    let saved = stored(&store).unwrap();
    assert_eq!(openecraft_core::archive::unpack(&String::from_utf8_lossy(&saved)).unwrap().info.name, "edited");
}

/// A project with a PLC card whose four channels are placed bare as `-A3`, and a parts database whose card fits them.
fn bare_channels() -> (Project, PartsDb) {
    use openecraft_core::model::SymbolInst;
    use openecraft_core::symbols::{Func, PlcChannel};
    use openecraft_core::symlib::UserSymbol;
    let mut prj = Project::new_default();
    let mut card = openecraft_parts::Part { number: "BEC.EL3174".into(), width: 12., height: 100., depth: 68., ..Default::default() };
    for i in 0..4 {
        let key = format!("user:ema:test:1:{i}");
        let channel = PlcChannel {
            family: "test".into(),
            input: true,
            index: i,
            designation: format!("U{}", i + 1),
            address: String::new(),
            function_text: String::new(),
            analog: None,
            digital_terminal: None,
        };
        prj.symbols.push(UserSymbol { key: key.clone(), func: Func::Plc, plc_channel: Some(channel), ..Default::default() });
        card.eplan_variants.push(serde_json::json!({"symbol":{"key":key}}).into());
        prj.pages[0].symbols.push(SymbolInst { id: u64::from(i) + 2, sym: key, tag: "-A3".into(), ..Default::default() });
    }
    (prj, PartsDb { parts: vec![card] })
}

fn last_command(session: &Session) -> String {
    session.history.log().entries().last().unwrap().txn.command.clone()
}

fn arrived(name: &str) -> Autosave {
    // Nothing stored: both values arrive empty at once.
    Autosave::start(store(name), &egui::Context::default(), &PartsDb::default())
}

#[test]
fn a_part_linked_when_the_stored_values_arrived_is_one_named_step() {
    let (prj, mut parts) = bare_channels();
    let mut session = Session::new(prj, None);
    let (before, rev) = (Project::clone(&session.prj), session.history.rev);
    assert!(session.prj.devices.get("-A3").is_none_or(|d| d.parts.is_empty()));
    let mut autosave = arrived("link");
    assert!(!autosave.poll(&mut session, &mut parts));
    assert_eq!(session.history.rev, rev + 1, "one undo step");
    assert_eq!(last_command(&session), "link_unassigned_plc_parts");
    assert_eq!(session.prj.devices["-A3"].parts.len(), 1);
    let after = Project::clone(&session.prj);
    session.undo();
    assert_eq!(*session.prj, before);
    session.redo();
    assert_eq!(*session.prj, after);
    // Later polls link nothing more and write nothing.
    let (rev, writes) = (session.history.rev, session.prj.writes());
    autosave.poll(&mut session, &mut parts);
    assert_eq!((session.history.rev, session.prj.writes()), (rev, writes));
}

#[test]
fn nothing_to_link_writes_nothing_and_leaves_an_open_edit_open() {
    use openecraft_core::engine::{FieldValue, Op, TypedOp};
    let mut session = Session::new(named("plain"), None);
    let (rev, writes) = (session.history.rev, session.prj.writes());
    assert!(!arrived("nothing").poll(&mut session, &mut PartsDb::default()));
    assert_eq!((session.history.rev, session.prj.writes(), session.has_open_ops()), (rev, writes, false));
    // A user's edit that is still open is not committed early by the start-up.
    session.apply_ops(vec![Op::Typed(TypedOp::set_field(FieldValue::wire_colors(session.prj.wire_colors), FieldValue::wire_colors(!session.prj.wire_colors)))]).unwrap();
    assert!(!arrived("nothing-open").poll(&mut session, &mut PartsDb::default()));
    assert!(session.has_open_ops());
    assert_eq!(session.history.rev, rev);
}

#[test]
fn a_cable_length_that_is_not_a_number_does_not_count_as_a_change_of_the_link() {
    use openecraft_core::engine::{FieldValue, Op, TypedOp};
    let mut prj = named("nan");
    prj.cables.push(openecraft_core::model::Cable { tag: "-W1".into(), length: f32::NAN, ..Default::default() });
    let mut session = Session::new(prj, None);
    let rev = session.history.rev;
    session.apply_ops(vec![Op::Typed(TypedOp::set_field(FieldValue::wire_colors(session.prj.wire_colors), FieldValue::wire_colors(!session.prj.wire_colors)))]).unwrap();
    assert!(!arrived("nan-open").poll(&mut session, &mut PartsDb::default()));
    assert!(session.has_open_ops(), "the typing is not cut into two steps");
    assert_eq!(session.history.rev, rev);
}

/// The autosave of `store` with the folder of the private file system on `disk`.
fn with_folder(store: &Store, disk: &std::sync::Arc<openecraft_core::fsys::MemoryFs>, held: bool) -> Autosave {
    let worker = folder::disk::Disk { held, ..folder::disk::Disk::new(disk) };
    let folder = folder::Folder::with_worker(std::sync::Arc::new(openecraft_core::fsys::mirror::MirrorFs::new(3)), Box::new(worker));
    Autosave::start(store.clone(), &egui::Context::default(), &PartsDb::default()).with_folder(Some(folder))
}

/// Polls until the stored values and the folder arrived.
fn arrive(autosave: &mut Autosave, session: &mut Session) -> bool {
    let mut replaced = false;
    for _ in 0..4 {
        replaced |= autosave.poll(session, &mut PartsDb::default());
    }
    replaced
}

#[test]
fn the_project_autosaved_in_the_store_moves_into_the_folder() {
    let store = store("to-folder");
    store.store(PROJECT, openecraft_core::archive::pack(&named("stored")).into_bytes());
    let disk = std::sync::Arc::new(openecraft_core::fsys::MemoryFs::new());
    let mut autosave = with_folder(&store, &disk, true);
    let mut session = Session::new(named("start"), None);
    assert!(arrive(&mut autosave, &mut session));
    assert_eq!(session.prj.info.name, "stored", "the copy of IndexedDB, the folder holds none yet");
    assert!(!autosave.take_moved(), "told once it is in the folder");
    autosave.save(&session, &PartsDb::default());
    autosave.poll(&mut session, &mut PartsDb::default());
    assert!(openecraft_core::fsys::FileSystem::is_file(&*disk, std::path::Path::new(folder::MANIFEST)), "{:?}", disk.files());
    assert!(autosave.take_moved() && !autosave.take_moved(), "told once");
    // The store lets its copy go once the folder holds the project.
    autosave.finish();
    let reread = Autosave::start(store.clone(), &egui::Context::default(), &PartsDb::default());
    let mut probe = Session::new(named("probe"), None);
    let mut reread = reread;
    assert!(!reread.poll(&mut probe, &mut PartsDb::default()), "the store holds no project any more");
    // The next run reads the folder.
    let mut next = with_folder(&store, &disk, true);
    let mut restored = Session::new(named("start"), None);
    assert!(arrive(&mut next, &mut restored));
    assert_eq!(restored.prj.info.name, "stored");
    assert!(!next.take_moved(), "nothing moved this time");
}

#[test]
fn later_saves_go_to_the_folder_and_not_to_the_store() {
    let store = store("folder-saves");
    let disk = std::sync::Arc::new(openecraft_core::fsys::MemoryFs::new());
    let mut autosave = with_folder(&store, &disk, true);
    let mut session = Session::new(named("first"), None);
    arrive(&mut autosave, &mut session);
    autosave.save(&session, &PartsDb::default());
    session.prj.test_edit().info.name = "second".into();
    session.commit(true);
    autosave.save(&session, &PartsDb::default());
    autosave.poll(&mut session, &mut PartsDb::default());
    assert_eq!(autosave.backup().map(|(s, _)| *s), Some(session.history.state()), "claimed once the worker made it");
    autosave.finish();
    assert!(!store.stored(PROJECT), "no project written to IndexedDB");
    let mut next = with_folder(&store, &disk, true);
    let mut restored = Session::new(named("start"), None);
    assert!(arrive(&mut next, &mut restored));
    assert_eq!(restored.prj.info.name, "second");
}

#[test]
fn a_tab_without_the_lock_of_the_folder_keeps_the_store() {
    let store = store("other-tab");
    store.store(PROJECT, openecraft_core::archive::pack(&named("stored")).into_bytes());
    let disk = std::sync::Arc::new(openecraft_core::fsys::MemoryFs::new());
    let mut autosave = with_folder(&store, &disk, false);
    let mut session = Session::new(named("start"), None);
    assert!(arrive(&mut autosave, &mut session));
    assert_eq!(session.prj.info.name, "stored");
    session.prj.test_edit().info.name = "edited".into();
    session.commit(true);
    autosave.save(&session, &PartsDb::default());
    autosave.finish();
    assert!(disk.files().is_empty(), "the folder of the other tab is left alone");
    assert!(store.stored(PROJECT), "the project goes to IndexedDB as before");
}

/// The autosave of `store` with the folder of the private file system on the worker `disk`.
fn with_disk(store: &Store, disk: folder::disk::Disk) -> Autosave {
    let folder = folder::Folder::with_worker(std::sync::Arc::new(openecraft_core::fsys::mirror::MirrorFs::new(3)), Box::new(disk));
    Autosave::start(store.clone(), &egui::Context::default(), &PartsDb::default()).with_folder(Some(folder))
}

fn edit(session: &mut Session, name: &str) {
    session.prj.test_edit().info.name = name.into();
    session.commit(true);
}

/// The project the next start of the page restores, with the lock of the folder.
fn restored(store: &Store, disk: &std::sync::Arc<openecraft_core::fsys::MemoryFs>) -> (Autosave, Session) {
    let mut next = with_folder(store, disk, true);
    let mut session = Session::new(named("start"), None);
    arrive(&mut next, &mut session);
    (next, session)
}

#[test]
fn the_edits_kept_in_the_store_after_the_folder_failed_win_over_the_folder_at_the_next_start() {
    let store = store("folder-failed");
    let disk = std::sync::Arc::new(openecraft_core::fsys::MemoryFs::new());
    let worker = folder::disk::Disk::new(&disk);
    let control = worker.control.clone();
    let mut autosave = with_disk(&store, worker);
    let mut session = Session::new(named("first"), None);
    arrive(&mut autosave, &mut session);
    autosave.save(&session, &PartsDb::default());
    autosave.poll(&mut session, &mut PartsDb::default());
    // A batch fails (the quota): the edits of the hour after it go to IndexedDB.
    *control.failing.borrow_mut() = Some("the quota is used up".into());
    edit(&mut session, "second");
    assert!(autosave.save(&session, &PartsDb::default()));
    autosave.finish();
    assert!(store.stored(PROJECT), "the edits are kept in IndexedDB");
    let (mut next, mut session) = restored(&store, &disk);
    assert_eq!(session.prj.info.name, "second", "the newer copy");
    // It moves into the folder; the store lets it go once the folder holds it.
    next.save(&session, &PartsDb::default());
    next.poll(&mut session, &mut PartsDb::default());
    next.finish();
    let (_, again) = restored(&store, &disk);
    assert_eq!(again.prj.info.name, "second");
}

#[test]
fn a_save_lost_with_the_folder_goes_to_the_store_at_once_and_is_told() {
    let store = store("folder-lost");
    let disk = std::sync::Arc::new(openecraft_core::fsys::MemoryFs::new());
    let worker = folder::disk::Disk::new(&disk);
    let control = worker.control.clone();
    let mut autosave = with_disk(&store, worker);
    let mut session = Session::new(named("first"), None);
    arrive(&mut autosave, &mut session);
    autosave.save(&session, &PartsDb::default());
    autosave.poll(&mut session, &mut PartsDb::default());
    assert_eq!(autosave.take_trouble(), None);
    let first = autosave.backup().map(|(state, _)| *state);
    // The batch is on its way when the worker ends.
    control.silent.set(true);
    edit(&mut session, "second");
    autosave.save(&session, &PartsDb::default());
    *control.stopped.borrow_mut() = Some("the worker ended".into());
    autosave.poll(&mut session, &mut PartsDb::default());
    assert_eq!(autosave.backup().map(|(state, _)| *state), first, "no copy of the lost save is claimed");
    assert_eq!(autosave.take_trouble(), Some(Trouble::Unsaved("the worker ended".into())));
    // What the app does then.
    autosave.save(&session, &PartsDb::default());
    autosave.finish();
    assert_eq!(autosave.backup().map(|(state, _)| *state), Some(session.history.state()));
    let (_, next) = restored(&store, &disk);
    assert_eq!(next.prj.info.name, "second");
}

#[test]
fn the_folder_wins_over_an_older_copy_of_the_store_which_is_let_go() {
    let store = store("folder-newer");
    let disk = std::sync::Arc::new(openecraft_core::fsys::MemoryFs::new());
    let mut owner = with_folder(&store, &disk, true);
    let mut session = Session::new(named("first"), None);
    arrive(&mut owner, &mut session);
    // A second tab keeps its edits in IndexedDB, then the first tab saves later ones.
    let mut other = with_folder(&store, &disk, false);
    let mut theirs = Session::new(named("start"), None);
    arrive(&mut other, &mut theirs);
    edit(&mut theirs, "other tab");
    other.save(&theirs, &PartsDb::default());
    other.finish();
    edit(&mut session, "later");
    owner.save(&session, &PartsDb::default());
    owner.poll(&mut session, &mut PartsDb::default());
    owner.finish();
    let (mut next, mut session) = restored(&store, &disk);
    assert_eq!(session.prj.info.name, "later");
    assert!(!next.take_moved());
    next.save(&session, &PartsDb::default());
    next.poll(&mut session, &mut PartsDb::default());
    next.finish();
    assert!(!next.take_moved(), "nothing moved, an older copy is let go");
    let reread = Autosave::start(store.clone(), &egui::Context::default(), &PartsDb::default());
    let (mut reread, mut probe) = (reread, Session::new(named("probe"), None));
    assert!(!reread.poll(&mut probe, &mut PartsDb::default()), "the store holds no project any more");
}

#[test]
fn a_tab_without_the_lock_starts_with_the_folders_project_and_its_edits_win_next_time() {
    let store = store("other-tab-reads");
    let disk = std::sync::Arc::new(openecraft_core::fsys::MemoryFs::new());
    let mut owner = with_folder(&store, &disk, true);
    let mut session = Session::new(named("kept"), None);
    arrive(&mut owner, &mut session);
    owner.save(&session, &PartsDb::default());
    owner.poll(&mut session, &mut PartsDb::default());
    owner.finish();
    // A reload while the page before still holds the lock.
    let mut reloaded = with_folder(&store, &disk, false);
    let mut session = Session::new(named("start"), None);
    assert!(arrive(&mut reloaded, &mut session));
    assert_eq!(session.prj.info.name, "kept", "the folder is read without its lock");
    edit(&mut session, "kept and edited");
    reloaded.save(&session, &PartsDb::default());
    reloaded.finish();
    let (_, next) = restored(&store, &disk);
    assert_eq!(next.prj.info.name, "kept and edited");
}

#[test]
fn a_copy_of_the_store_that_was_not_taken_is_neither_emptied_nor_told_as_moved() {
    let store = store("not-taken");
    store.store(PROJECT, openecraft_core::archive::pack(&named("stored")).into_bytes());
    let disk = std::sync::Arc::new(openecraft_core::fsys::MemoryFs::new());
    let mut autosave = with_folder(&store, &disk, true);
    // The user edits before IndexedDB answered: the copy is not restored.
    let mut session = Session::new(named("start"), None);
    edit(&mut session, "edited");
    arrive(&mut autosave, &mut session);
    assert_eq!(session.prj.info.name, "edited");
    autosave.save(&session, &PartsDb::default());
    autosave.poll(&mut session, &mut PartsDb::default());
    autosave.finish();
    assert!(!autosave.take_moved(), "the project of the last session did not move");
    store.load(&egui::Context::default(), PROJECT);
    let kept = std::iter::from_fn(|| store.poll()).find(|(key, _)| key == PROJECT).and_then(|(_, value)| value);
    assert!(kept.is_some_and(|v| !v.is_empty()), "the copy of the store stays");
}

#[test]
fn the_project_written_on_closing_wins_over_the_folder_at_the_next_start() {
    let store = store("folder-close");
    let disk = std::sync::Arc::new(openecraft_core::fsys::MemoryFs::new());
    let ctx = egui::Context::default();
    let mut autosave = with_folder(&store, &disk, true);
    let mut session = Session::new(named("first"), None);
    arrive(&mut autosave, &mut session);
    autosave.save(&session, &PartsDb::default());
    autosave.poll(&mut session, &mut PartsDb::default());
    edit(&mut session, "closed");
    let mut closing = crate::shutdown::Shutdown::start(&mut autosave, &session, &[], &PartsDb::default(), &Default::default(), &ctx);
    while !closing.poll() {
        assert!(closing.error.is_none(), "{:?}", closing.error);
        std::thread::yield_now();
    }
    let (_, next) = restored(&store, &disk);
    assert_eq!(next.prj.info.name, "closed");
}

#[test]
fn a_tab_whose_folder_failed_before_it_was_read_never_outranks_the_folder() {
    let store = store("unread-folder");
    let disk = std::sync::Arc::new(openecraft_core::fsys::MemoryFs::new());
    let (mut owner, mut session) = restored(&store, &disk);
    edit(&mut session, "real");
    owner.save(&session, &PartsDb::default());
    owner.poll(&mut session, &mut PartsDb::default());
    owner.finish();
    // The next start cannot read the folder: it shows the start-up project and saves it
    // every 30 seconds, then the user edits it, and closes.
    let worker = folder::disk::Disk { unreadable: Some("the access handles are still open".into()), ..folder::disk::Disk::new(&disk) };
    let mut failed = with_disk(&store, worker);
    let mut start = Session::new(named("start"), None);
    arrive(&mut failed, &mut start);
    assert_eq!(start.prj.info.name, "start");
    assert_eq!(failed.take_trouble(), Some(Trouble::Unread("the access handles are still open".into())));
    failed.save(&start, &PartsDb::default());
    failed.poll(&mut start, &mut PartsDb::default());
    edit(&mut start, "scratch");
    failed.save(&start, &PartsDb::default());
    failed.finish();
    let mut closing = crate::shutdown::Shutdown::start(&mut failed, &start, &[], &PartsDb::default(), &Default::default(), &egui::Context::default());
    while !closing.poll() {
        std::thread::yield_now();
    }
    // The folder's project stays and is not written over.
    let (mut next, mut session) = restored(&store, &disk);
    assert_eq!(session.prj.info.name, "real");
    next.save(&session, &PartsDb::default());
    next.poll(&mut session, &mut PartsDb::default());
    next.finish();
    let (_, again) = restored(&store, &disk);
    assert_eq!(again.prj.info.name, "real");
}

#[test]
fn a_save_that_changed_nothing_does_not_outrank_the_edits_of_another_tab() {
    let store = store("idle-owner");
    let disk = std::sync::Arc::new(openecraft_core::fsys::MemoryFs::new());
    let ctx = egui::Context::default();
    let (mut owner, mut session) = restored(&store, &disk);
    edit(&mut session, "kept");
    owner.save(&session, &PartsDb::default());
    owner.poll(&mut session, &mut PartsDb::default());
    // A second tab reads the folder's project and edits it; the first tab sits idle but
    // saves every 30 seconds, and both close.
    let mut other = with_folder(&store, &disk, false);
    let mut theirs = Session::new(named("start"), None);
    arrive(&mut other, &mut theirs);
    edit(&mut theirs, "an hour of edits");
    other.save(&theirs, &PartsDb::default());
    other.finish();
    owner.save(&session, &PartsDb::default());
    owner.poll(&mut session, &mut PartsDb::default());
    owner.finish();
    // The second tab's idle saves do not write its copy again either.
    other.save(&theirs, &PartsDb::default());
    other.finish();
    let mut closing = crate::shutdown::Shutdown::start(&mut owner, &session, &[], &PartsDb::default(), &Default::default(), &ctx);
    while !closing.poll() {
        std::thread::yield_now();
    }
    let (mut next, mut session) = restored(&store, &disk);
    assert_eq!(session.prj.info.name, "an hour of edits");
    next.save(&session, &PartsDb::default());
    next.poll(&mut session, &mut PartsDb::default());
    next.finish();
    let (_, again) = restored(&store, &disk);
    assert_eq!(again.prj.info.name, "an hour of edits");
}

#[test]
fn an_idle_tab_without_the_lock_does_not_outrank_the_later_edits_of_the_folder() {
    let store = store("idle-other");
    let disk = std::sync::Arc::new(openecraft_core::fsys::MemoryFs::new());
    let (mut owner, mut session) = restored(&store, &disk);
    edit(&mut session, "first");
    owner.save(&session, &PartsDb::default());
    owner.poll(&mut session, &mut PartsDb::default());
    let mut other = with_folder(&store, &disk, false);
    let mut theirs = Session::new(named("start"), None);
    arrive(&mut other, &mut theirs);
    other.save(&theirs, &PartsDb::default());
    other.finish();
    edit(&mut session, "later");
    owner.save(&session, &PartsDb::default());
    owner.poll(&mut session, &mut PartsDb::default());
    owner.finish();
    // The idle tab saves again and closes.
    other.save(&theirs, &PartsDb::default());
    other.finish();
    let mut closing = crate::shutdown::Shutdown::start(&mut other, &theirs, &[], &PartsDb::default(), &Default::default(), &egui::Context::default());
    while !closing.poll() {
        std::thread::yield_now();
    }
    let (_, next) = restored(&store, &disk);
    assert_eq!(next.prj.info.name, "later");
}

/// A folder whose graphics files cannot be read.
struct Damaged;

impl openecraft_core::model::page_graphics::GraphicsSource for Damaged {
    fn load(&self, _page: u64, _hash: &str) -> Result<(openecraft_core::model::page_graphics::Drawing, String), String> {
        Err("damaged".into())
    }
}

#[test]
fn a_project_with_a_drawing_that_cannot_be_read_leaves_no_copy_without_it() {
    let mut prj = Project::new_default();
    prj.pages[0].put_on_disk(Arc::new(Damaged), "h".into(), Default::default());
    assert_eq!(packed(&prj, true), "", "the start reads the folder again");
    assert!(openecraft_core::archive::unpack(&packed(&prj, false)).is_err_and(|e| e.contains("damaged")));
    let mut autosave = arrived("damaged");
    let mut session = Session::new(named("start"), None);
    autosave.poll(&mut session, &mut PartsDb::default());
    session.replace(prj, None, None);
    autosave.save(&session, &PartsDb::default());
    autosave.finish();
    assert!(autosave.backup().is_none(), "no recovery copy is claimed");
}

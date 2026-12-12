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
    store.store(PROJECT, openecraft_core::archive::pack(&saved.prj).unwrap().into_bytes());
    store.store(PARTS, b"{}".to_vec());
    let mut autosave = Autosave::start(store, &ctx, &PartsDb::default());
    let mut session = Session::new(named("start"), None);
    session.prj.legacy_mut().info.name = "edited".into();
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
    store.store(PROJECT, openecraft_core::archive::pack(&named("stored")).unwrap().into_bytes());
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
    store.store(PROJECT, openecraft_core::archive::pack(&named("stored")).unwrap().into_bytes());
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
    session.prj.legacy_mut().info.name = "second".into();
    assert!(autosave.save(&session, &PartsDb::default()));
    session.prj.legacy_mut().info.name = "third".into();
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
    session.prj.legacy_mut().info.name = "more".into();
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
    // File › Start closes the project of the start: no change of the user.
    session.replace(named("none"), None, None);
    autosave.started(&session);
    autosave.poll(&mut session, &mut PartsDb::default());
    assert!(autosave.keeps_stored(&session));
    session.prj.legacy_mut().info.name = "edited".into();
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
    let mut closing = crate::shutdown::Shutdown::start(&mut autosave, &session, &PartsDb::default(), &Default::default(), &ctx);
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
    session.prj.legacy_mut().info.name = "edited".into();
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

use super::*;
// uses of the module
use crate::session::Session;
use openecraft_api::Plugins;
use openecraft_core::parts::PartsDb;

#[test]
fn the_pane_lists_the_cables_without_writing() {
    let mut session = Session::new(openecraft_core::sample::demo_project(), None);
    let rev = session.history.rev;
    let mut out = CablesOut::default();
    let ctx = egui::Context::default();
    ctx.run_ui(egui::RawInput { screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(900., 700.))), ..Default::default() }, |ui| {
        out = cables_pane(&mut session, &PartsDb::default(), ui);
    })
    .drop_without_applying_deltas();
    assert!(out.errors.is_empty() && !out.overview);
    assert_eq!(session.history.rev, rev);
}

fn project(session: &Session) -> Project {
    Project::clone(&session.prj)
}

fn cable<'a>(session: &'a Session, tag: &str) -> &'a Cable {
    session.prj.cables.iter().find(|c| c.tag == tag).expect("cable")
}

/// Runs `f`, checks that it wrote one undo step that takes the project back exactly, and redoes it.
fn one_step<R>(session: &mut Session, f: impl FnOnce(&mut Session) -> R) -> R {
    let before = project(session);
    let rev = session.history.rev;
    let r = f(session);
    let after = project(session);
    assert_ne!(after, before, "the step changed the project");
    assert_eq!(session.history.rev, rev + 1, "one undo step");
    session.undo();
    assert_eq!(project(session), before);
    session.redo();
    assert_eq!(project(session), after);
    r
}

#[test]
fn new_cables_are_one_step_each_with_ids_of_their_own() {
    let mut session = Session::new(openecraft_core::sample::demo_project(), None);
    let n = session.prj.cables.len();
    one_step(&mut session, |s| cables_step(s, &PartsDb::default(), Step::Add(String::new()))).unwrap();
    one_step(&mut session, |s| cables_step(s, &PartsDb::default(), Step::Add(String::new()))).unwrap();
    let cables = &session.prj.cables;
    assert_eq!(cables.len(), n + 2);
    assert_ne!(cables[n].id, cables[n + 1].id);
    assert_ne!(cables[n].tag, cables[n + 1].tag);
    assert!(cables.iter().all(|c| c.id != 0));
}

#[test]
fn removing_a_cable_frees_its_wires_in_one_step() {
    let mut session = Session::new(openecraft_core::sample::demo_project(), None);
    let i = session.prj.cables.iter().position(|c| c.tag == "-W1").unwrap();
    let id = session.prj.cables[i].id;
    assert!(session.prj.pages.iter().flat_map(|p| &p.wires).any(|w| w.cable == "-W1"));
    one_step(&mut session, |s| cables_step(s, &PartsDb::default(), Step::Remove(i, id))).unwrap();
    assert!(session.prj.cables.iter().all(|c| c.tag != "-W1"));
    assert!(session.prj.pages.iter().flat_map(|p| &p.wires).all(|w| w.cable != "-W1"));
}

#[test]
fn a_rename_takes_the_wires_along_and_a_refused_one_changes_nothing() {
    let mut session = Session::new(openecraft_core::sample::demo_project(), None);
    let id = cable(&session, "-W1").id;
    one_step(&mut session, |s| cables_step(s, &PartsDb::default(), Step::Rename(id, "-W7".into()))).unwrap();
    assert_eq!(cable(&session, "-W7").id, id);
    assert!(session.prj.pages.iter().flat_map(|p| &p.wires).any(|w| w.cable == "-W7"));
    assert!(session.prj.pages.iter().flat_map(|p| &p.wires).all(|w| w.cable != "-W1"));
    cables_step(&mut session, &PartsDb::default(), Step::Add(String::new())).unwrap();
    let other = session.prj.cables.last().unwrap().id;
    let (before, rev) = (project(&session), session.history.rev);
    assert!(cables_step(&mut session, &PartsDb::default(), Step::Rename(other, "-W7".into())).is_err());
    assert_eq!(project(&session), before);
    assert_eq!(session.history.rev, rev);
}

#[test]
fn a_part_picked_from_the_database_comes_into_the_project_in_the_same_step() {
    let mut session = Session::new(openecraft_core::sample::demo_project(), None);
    let mut part = PartsDb::default().get("GEN.CBL-4G1.5").expect("cable part").clone();
    part.number = "TEST.CBL".into();
    part.type_number = "TEST 4G1.5".into();
    let db = PartsDb { parts: vec![part.clone()] };
    let i = session.prj.cables.iter().position(|c| c.tag == "-W1").unwrap();
    let id = session.prj.cables[i].id;
    assert!(session.prj.parts.iter().all(|p| p.number != "TEST.CBL"));
    one_step(&mut session, |s| cables_step(s, &db, Step::Pick(i, id, Box::new(part)))).unwrap();
    let c = cable(&session, "-W1");
    assert_eq!((c.part.as_str(), c.cable_type.as_str()), ("TEST.CBL", "TEST 4G1.5"));
    assert!(session.prj.parts.iter().any(|p| p.number == "TEST.CBL"));
    // The new library item has its ID, given in the step (Session::commit follows the library ids).
    assert!(session.prj.library_ids.get("part").is_some_and(|ids| ids.contains_key("TEST.CBL")));
    session.undo();
    assert!(session.prj.library_ids.get("part").is_none_or(|ids| !ids.contains_key("TEST.CBL")));
}

#[test]
fn typing_in_the_table_is_one_step_when_it_ends_and_moves_the_part_references() {
    let mut prj = openecraft_core::sample::demo_project();
    let old = prj.cables.iter().find(|c| c.tag == "-W1").unwrap().part.clone();
    let page = prj.pages.iter().position(|p| !p.symbols.is_empty()).unwrap();
    let sym = &mut prj.pages[page].symbols[0];
    sym.values.insert("function.cable".into(), "-W1".into());
    sym.values.insert("function.part_number".into(), old.clone());
    let mut session = Session::new(prj, None);
    let before = project(&session);
    let rev = session.history.rev;
    for text in ["Mo", "Motor feed"] {
        let mut cables = session.prj.cables.clone();
        let c = cables.iter_mut().find(|c| c.tag == "-W1").unwrap();
        c.description = text.into();
        c.part = format!("{old}{}", text.len());
        open_cables(&mut session, cables).unwrap();
    }
    assert_eq!(session.history.rev, rev, "still open");
    session.commit(true);
    assert_eq!(session.history.rev, rev + 1, "one undo step");
    let part = format!("{old}10");
    assert_eq!(cable(&session, "-W1").description, "Motor feed");
    assert_eq!(session.prj.pages[page].symbols[0].values.get("function.part_number"), Some(&part));
    session.undo();
    assert_eq!(project(&session), before);
}

#[test]
fn the_numbering_settings_are_one_step_when_the_typing_ends() {
    let mut session = Session::new(openecraft_core::sample::demo_project(), None);
    let before = project(&session);
    let rev = session.history.rev;
    for prefix in ["W", "WN"] {
        let mut s = session.prj.wire_numbering.clone();
        s.prefix = prefix.into();
        open_numbering(&mut session, s).unwrap();
    }
    session.commit(true);
    assert_eq!(session.history.rev, rev + 1);
    assert_eq!(session.prj.wire_numbering.prefix, "WN");
    session.undo();
    assert_eq!(project(&session), before);
}

#[test]
fn removing_and_numbering_the_wires_are_one_step_each() {
    let plugins = Plugins::new(Vec::<String>::new());
    let mut session = Session::new(openecraft_core::sample::demo_project(), None);
    let removed = one_step(&mut session, |s| remove_numbers(s, false)).unwrap();
    assert!(removed > 0);
    assert!(session.prj.pages.iter().flat_map(|p| &p.conn_defs).all(|c| c.number.is_empty() || c.fixes_number()));
    // Settings still being typed become a step of their own before the numbering.
    let mut s = session.prj.wire_numbering.clone();
    s.prefix = "N".into();
    open_numbering(&mut session, s).unwrap();
    let rev = session.history.rev;
    let numbered = number_wires(&mut session, &plugins, false).unwrap();
    assert_eq!(session.history.rev, rev + 2);
    assert!(numbered > 0);
    let numbers = |s: &Session| openecraft_core::wirenum::wire_numbers(&s.prj, &openecraft_core::netlist::Netlist::build(&s.prj, false), None);
    assert!(numbers(&session).values().any(|n| n.starts_with('N')));
    session.undo();
    assert_eq!(session.prj.wire_numbering.prefix, "N");
    assert!(numbers(&session).values().all(|n| !n.starts_with('N')));
}

#[test]
fn number_wires_with_the_wiring_plugin_switched_off_is_refused_and_changes_nothing() {
    let mut plugins = Plugins::new(Vec::<String>::new());
    plugins.set_enabled("wiring", false);
    assert!(plugins.command("renumber_wires").is_none());
    let mut session = Session::new(openecraft_core::sample::demo_project(), None);
    remove_numbers(&mut session, false).unwrap();
    let (before, rev) = (project(&session), session.history.rev);
    assert!(number_wires(&mut session, &plugins, false).is_err());
    assert_eq!(project(&session), before);
    assert_eq!(session.history.rev, rev);
}

/// The demo with a second cable -W2 that shares the id 0 with -W1, as old or hand-written files may have it; -W2 has
/// a part of its own and a function bound to it with that part.
fn shared_ids() -> (Session, usize) {
    let mut prj = openecraft_core::sample::demo_project();
    let mut second = prj.cables.iter().find(|c| c.tag == "-W1").unwrap().clone();
    second.tag = "-W2".into();
    second.part = "OTHER.CBL".into();
    prj.cables.push(second);
    prj.cables.iter_mut().for_each(|c| c.id = 0);
    let page = prj.pages.iter().position(|p| !p.symbols.is_empty()).unwrap();
    let sym = &mut prj.pages[page].symbols[0];
    sym.values.insert("function.cable".into(), "-W2".into());
    sym.values.insert("function.part_number".into(), "OTHER.CBL".into());
    (Session::new(prj, None), page)
}

#[test]
fn cables_sharing_an_id_are_told_apart_by_their_row() {
    let (mut session, page) = shared_ids();
    let w2 = session.prj.cables.iter().position(|c| c.tag == "-W2").unwrap();
    // Typing into -W1 leaves the part references of -W2 alone.
    let mut cables = session.prj.cables.clone();
    cables.iter_mut().find(|c| c.tag == "-W1").unwrap().description = "Feed".into();
    open_cables(&mut session, cables).unwrap();
    session.commit(true);
    assert_eq!(session.prj.pages[page].symbols[0].values.get("function.part_number").map(String::as_str), Some("OTHER.CBL"));
    // A part picked in the row of -W2 goes to -W2.
    let part = PartsDb::default().get("GEN.CBL-4G1.5").unwrap().clone();
    one_step(&mut session, |s| cables_step(s, &PartsDb::default(), Step::Pick(w2, 0, Box::new(part)))).unwrap();
    assert_eq!(cable(&session, "-W2").part, "GEN.CBL-4G1.5");
    assert_eq!(cable(&session, "-W1").description, "Feed");
    // Deleting the row of -W2 deletes -W2.
    one_step(&mut session, |s| cables_step(s, &PartsDb::default(), Step::Remove(w2, 0))).unwrap();
    assert_eq!(session.prj.cables.iter().map(|c| c.tag.as_str()).collect::<Vec<_>>(), ["-W1"]);
}

#[test]
fn a_cable_length_that_is_not_a_number_does_not_stop_the_edits() {
    let mut prj = openecraft_core::sample::demo_project();
    prj.cables.iter_mut().find(|c| c.tag == "-W1").unwrap().length = f32::NAN;
    let mut session = Session::new(prj, None);
    let rev = session.history.rev;
    let mut out = CablesOut::default();
    let ctx = egui::Context::default();
    ctx.run_ui(egui::RawInput { screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(900., 700.))), ..Default::default() }, |ui| {
        out = cables_pane(&mut session, &PartsDb::default(), ui);
    })
    .drop_without_applying_deltas();
    session.commit(true);
    assert!(out.errors.is_empty());
    assert_eq!(session.history.rev, rev, "drawing the pane writes nothing");
    let mut cables = session.prj.cables.clone();
    cables.iter_mut().find(|c| c.tag == "-W1").unwrap().description = "Feed".into();
    open_cables(&mut session, cables).unwrap();
    session.commit(true);
    assert_eq!(session.history.rev, rev + 1);
    assert_eq!(cable(&session, "-W1").description, "Feed");
    cables_step(&mut session, &PartsDb::default(), Step::Add(String::new())).unwrap();
    assert_eq!(session.history.rev, rev + 2);
    remove_numbers(&mut session, false).unwrap();
    assert_eq!(session.history.rev, rev + 3);
    // Nothing left to remove: no step, the length that is not a number is no change.
    assert_eq!(remove_numbers(&mut session, false).unwrap(), 0);
    assert_eq!(session.history.rev, rev + 3);
    session.undo();
    session.undo();
    session.undo();
    assert_eq!(cable(&session, "-W1").description, "Conveyor motor");
    assert!(cable(&session, "-W1").length.is_nan());
}

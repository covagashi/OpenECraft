use super::*;
use openecraft_core::model::{Page, PageKind, Project, Wire};

fn project(session: &Session) -> Project {
    Project::clone(&session.prj)
}

/// A project with the class `Safety` and two wires of it.
fn session() -> Session {
    let mut prj = Project::new_default();
    prj.connection_classes.push(ConnectionClass { name: "Safety".into(), color: "RD".into(), ..Default::default() });
    let mut page = Page::new(prj.new_id(), "1", "", PageKind::Schematic);
    for _ in 0..2 {
        page.wires.push(Wire { id: prj.new_id(), class: "Safety".into(), ..Default::default() });
    }
    prj.pages.push(page);
    Session::new(prj, None)
}

/// Runs `step`, checks that it is one undo step that takes the project back exactly, and redoes it.
fn one_step(session: &mut Session, step: Step) {
    let (before, rev) = (project(session), session.history.rev);
    classes_step(session, step).unwrap();
    let after = project(session);
    assert_ne!(after, before);
    assert_eq!(session.history.rev, rev + 1, "one undo step");
    session.undo();
    assert_eq!(project(session), before);
    session.redo();
    assert_eq!(project(session), after);
}

fn classes_of_wires(session: &Session) -> Vec<String> {
    session.prj.pages.iter().flat_map(|pg| &pg.wires).map(|w| w.class.clone()).collect()
}

#[test]
fn a_renamed_class_keeps_its_wires_and_undoes_in_one_step() {
    let mut s = session();
    one_step(&mut s, Step::Rename(0, "Safety".into(), "Safety SIL2".into()));
    assert_eq!(classes_of_wires(&s), ["Safety SIL2", "Safety SIL2"]);
    one_step(&mut s, Step::Add);
    let taken = s.prj.connection_classes[1].name.clone();
    let (before, rev) = (project(&s), s.history.rev);
    assert!(classes_step(&mut s, Step::Rename(1, taken.clone(), "Safety SIL2".into())).unwrap_err().contains("already exists"));
    assert!(classes_step(&mut s, Step::Rename(1, taken, String::new())).is_err());
    assert!(classes_step(&mut s, Step::Remove(1, "Safety".into())).is_err(), "the row holds another class now");
    assert_eq!((project(&s), s.history.rev), (before, rev));
}

#[test]
fn a_removed_class_releases_its_wires_and_undo_gives_them_back() {
    let mut s = session();
    one_step(&mut s, Step::Remove(0, "Safety".into()));
    assert!(s.prj.connection_classes.is_empty());
    assert_eq!(classes_of_wires(&s), ["", ""]);
    s.undo();
    assert_eq!(classes_of_wires(&s), ["Safety", "Safety"]);
}

#[test]
fn a_class_edit_is_one_undo_step_and_keeps_the_names() {
    let mut s = session();
    let before = project(&s);
    let mut after = s.prj.connection_classes.clone();
    after[0].color = "OG".into();
    after[0].name = "typed, not taken".into();
    open_classes(&mut s, after).unwrap();
    s.commit(true);
    assert_eq!(s.prj.connection_classes[0].color, "OG");
    assert_eq!(s.prj.connection_classes[0].name, "Safety");
    s.undo();
    assert_eq!(project(&s), before);
}

#[test]
fn a_name_field_renames_its_own_class_when_left_and_escape_keeps_the_name() {
    assert_eq!(rename_step(1, "Safety", " Safety SIL2 ", true, false), Some(Step::Rename(1, "Safety".into(), "Safety SIL2".into())));
    assert_eq!(rename_step(1, "Safety", "Safety SIL2", true, true), None, "Escape");
    assert_eq!(rename_step(1, "Safety", "Safety SIL2", false, false), None, "still typing");
    assert_eq!(rename_step(1, "Safety", "Safety", true, false), None, "unchanged");
    // The rows changed while the name was typed: the row holds another class now.
    let mut s = session();
    one_step(&mut s, Step::Add);
    s.prj.test_edit().connection_classes.swap(0, 1);
    s.commit(true);
    let step = rename_step(0, "Safety", "Renamed", true, false).unwrap();
    assert_eq!(classes_step(&mut s, step).unwrap_err(), stale_list());
    assert!(s.prj.connection_class("Safety").is_some());
}

#[test]
fn renaming_or_removing_a_class_of_a_released_page_asks_for_the_next_revision() {
    let mut s = session();
    s.prj.test_edit().pages.iter_mut().for_each(|pg| pg.locked = true);
    s.commit(true);
    let (before, rev) = (project(&s), s.history.rev);
    for step in [Step::Rename(0, "Safety".into(), "Safety SIL2".into()), Step::Remove(0, "Safety".into())] {
        let e = classes_step(&mut s, step.clone()).unwrap_err();
        let refusal = released::take(&e).unwrap_or_else(|| panic!("{step:?}: {e}"));
        assert!(!refusal.pages.is_empty());
        assert_eq!((project(&s), s.history.rev), (before.clone(), rev));
        // What the next revision runs once the pages are unlocked.
        let mut unlocked = project(&s);
        unlocked.pages.iter_mut().for_each(|pg| pg.locked = false);
        apply_step(&mut unlocked, &step).unwrap();
    }
}

use super::*;
use openecraft_core::geom::p;

const CABINET: &str = "SJ.2CPX052032R9999";

/// The editor with the demo project open and `db` holding a catalog part that has a symbol.
fn app() -> (App, String) {
    let mut app = App::new(&eframe::CreationContext::_new_kittest(egui::Context::default()));
    app.replace_project(openecraft_core::sample::demo_project(), None);
    app.session.commit(true);
    let part = parts::catalog().iter().find(|p| openecraft_core::unplaced::part_symbol(p).is_some()).expect("a part with a symbol").clone();
    let number = part.number.clone();
    app.parts_db.upsert(part);
    (app, number)
}

fn project(app: &App) -> Project {
    Project::clone(&app.session.prj)
}

fn page(app: &App) -> (usize, u64) {
    (0, app.session.prj.pages[0].id)
}

/// Runs `f`, checks that it wrote one undo step that takes the project back exactly, and redoes it.
fn one_step<T>(app: &mut App, f: impl FnOnce(&mut App) -> T) -> T {
    let before = project(app);
    let rev = app.session.history.rev;
    let out = f(app);
    let after = project(app);
    assert_ne!(after, before, "the step changed the project");
    assert_eq!(app.session.history.rev, rev + 1, "one undo step");
    app.session.undo();
    assert_eq!(project(app), before, "undone");
    app.session.redo();
    assert_eq!(project(app), after, "redone");
    out
}

/// Runs `f`, checks that it changed nothing and recorded no step.
fn no_step<T>(app: &mut App, f: impl FnOnce(&mut App) -> T) -> T {
    let before = project(app);
    let rev = app.session.history.rev;
    let out = f(app);
    assert_eq!(project(app), before, "nothing changed");
    assert_eq!(app.session.history.rev, rev, "no step");
    out
}

fn place(app: &mut App, page: (usize, u64), number: &str) -> Result<u64, PlaceError> {
    place_part_step(&mut app.session, &mut app.editor, &app.parts_db, page, number, p(120.0, 80.0))
}

#[test]
fn placing_a_part_is_one_named_undo_step_with_the_symbol_it_brings() {
    let (mut app, number) = app();
    let at = page(&app);
    let id = one_step(&mut app, |app| place(app, at, &number).unwrap());
    assert!(app.session.prj.pages[0].symbols.iter().any(|s| s.id == id), "the symbol is on the page");
    assert_eq!(app.session.history.log().entries().last().unwrap().txn.command, "place_dropped_part");
    assert!(!openecraft_api::builtin::TYPED.contains(&"place_dropped_part"));
    assert!(!openecraft_api::builtin::TYPED.contains(&"drop_enclosure"));
}

#[test]
fn a_dropped_part_is_one_undo_step_with_its_symbol_and_its_part_row() {
    let (mut app, number) = app();
    let pi = app.session.prj.pages.iter().position(|p| p.is_editable()).expect("a page to draw on");
    let ids: Vec<u64> = app.session.prj.pages[pi].symbols.iter().map(|s| s.id).collect();
    let ctx = egui::Context::default();
    let (before, rev) = (project(&app), app.session.history.rev);
    app.place_dropped(&ctx, pi, &number, p(120.0, 80.0), false);
    assert_eq!(app.session.history.rev, rev + 1, "one undo step");
    let s = app.session.prj.pages[pi].symbols.iter().find(|s| !ids.contains(&s.id)).expect("the symbol is on the page");
    assert_eq!(s.values.get("function.part_number"), Some(&number));
    assert!(app.session.prj.devices[&s.tag].parts.iter().any(|r| r.number == number), "the device has the part row");
    app.session.undo();
    assert_eq!(project(&app), before, "one undo takes the symbol and the part row");
}

#[test]
fn a_refused_placing_leaves_the_selection() {
    let (mut app, number) = app();
    let at = page(&app);
    app.editor.selection.insert(7);
    assert!(matches!(place(&mut app, (0, at.1 + 1_000), &number), Err(PlaceError::Refused(_))));
    app.parts_db.upsert(parts::Part { number: "X.EMPTY".into(), ..Default::default() });
    assert_eq!(place(&mut app, at, "X.EMPTY"), Err(PlaceError::NoSymbol));
    assert_eq!(app.editor.selection, std::collections::BTreeSet::from([7]));
}

#[test]
fn a_part_with_a_not_a_number_weight_does_not_stop_later_drops() {
    let (mut app, number) = app();
    let at = page(&app);
    let csv = "Part number;Weight
X.NAN;NaN
";
    let mut nan = parts::from_csv(csv).unwrap().remove(0);
    nan.functions = parts::catalog().iter().find(|p| p.number == number).unwrap().functions.clone();
    assert_eq!(nan.weight, 0.0);
    app.parts_db.upsert(nan);
    assert!(place(&mut app, at, "X.NAN").is_ok());
    assert!(place(&mut app, at, &number).is_ok());
}

#[test]
fn a_part_without_a_symbol_or_a_stale_page_changes_nothing() {
    let (mut app, number) = app();
    let at = page(&app);
    // A part without functions has no symbol.
    app.parts_db.upsert(parts::Part { number: "X.EMPTY".into(), ..Default::default() });
    assert_eq!(no_step(&mut app, |app| place(app, at, "X.EMPTY")), Err(PlaceError::NoSymbol));
    assert_eq!(no_step(&mut app, |app| place(app, at, "NO.SUCH.PART")), Err(PlaceError::Unknown));
    // The id at the row changed.
    assert!(matches!(no_step(&mut app, |app| place(app, (0, at.1 + 1_000), &number)), Err(PlaceError::Refused(_))));
    assert!(matches!(no_step(&mut app, |app| place(app, (99, at.1), &number)), Err(PlaceError::Refused(_))));
    // After the refusals the part still places.
    assert!(place(&mut app, at, &number).is_ok());
}

#[test]
fn dropping_an_enclosure_is_one_named_undo_step() {
    let (mut app, _) = app();
    app.panel_ui.new_room(&mut app.session.prj.test_edit());
    app.session.commit(true);
    let ei = one_step(&mut app, |app| drop_enclosure_step(&mut app.session, &mut app.panel_ui, &PartsDb::default(), CABINET, Some(0)).unwrap());
    assert_eq!(app.session.prj.layout.enclosures[ei].part, CABINET);
    assert_eq!(app.session.history.log().entries().last().unwrap().txn.command, "drop_enclosure");
}

#[test]
fn dropping_what_is_no_enclosure_changes_nothing() {
    let (mut app, number) = app();
    let err = no_step(&mut app, |app| drop_enclosure_step(&mut app.session, &mut app.panel_ui, &PartsDb::default(), &number, None).unwrap_err());
    assert!(!err.is_empty());
    let err = no_step(&mut app, |app| drop_enclosure_step(&mut app.session, &mut app.panel_ui, &PartsDb::default(), "NO.SUCH.PART", None).unwrap_err());
    assert!(!err.is_empty());
}

#[test]
fn an_enclosure_dropped_into_the_navigator_is_made_as_one_step() {
    let (mut app, _) = app();
    app.panel_ui.new_room(&mut app.session.prj.test_edit());
    app.session.commit(true);
    let drop = crate::panel_ui::PartDrop { number: CABINET.into(), room: Some(0) };
    let ctx = egui::Context::default();
    one_step(&mut app, |app| app.drop_enclosure(&ctx, drop));
    assert_eq!(app.session.history.log().entries().last().unwrap().txn.command, "drop_enclosure");
    assert!(app.panel_ui.status.contains("added"));
}

#[test]
fn a_refused_enclosure_drop_leaves_the_panel_as_it_was() {
    let (mut app, number) = app();
    let (enclosure, status) = (app.panel_ui.enclosure, app.panel_ui.status.clone());
    no_step(&mut app, |app| drop_enclosure_step(&mut app.session, &mut app.panel_ui, &PartsDb::default(), &number, None).unwrap_err());
    assert_eq!((app.panel_ui.enclosure, app.panel_ui.status.clone()), (enclosure, status));
}

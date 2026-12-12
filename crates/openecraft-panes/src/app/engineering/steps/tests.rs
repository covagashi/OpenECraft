use super::*;
// uses of the module
use openecraft_core::macros::{self, MacroKind};
use openecraft_core::marking::Column;
use openecraft_core::model::macro_box::MacroBox;

fn session() -> Session {
    Session::new(openecraft_core::sample::demo_project(), None)
}

fn plugins() -> Plugins {
    Plugins::new(Vec::<String>::new())
}

fn project(session: &Session) -> Project {
    Project::clone(&session.prj)
}

fn step(session: &mut Session, step: Step) -> Result<Option<String>, String> {
    step_with(session, &plugins(), step)
}

fn step_with(session: &mut Session, plugins: &Plugins, step: Step) -> Result<Option<String>, String> {
    engineering_step(session, plugins, &PartsDb::default(), &mut MacroLibrary::default(), step)
}

/// Runs `f`, checks that it wrote one undo step named `command` that takes the project back exactly, and redoes it.
fn one_step<R>(session: &mut Session, command: &str, f: impl FnOnce(&mut Session) -> R) -> R {
    let before = project(session);
    let rev = session.history.rev;
    let r = f(session);
    let after = project(session);
    assert_ne!(after, before, "the step changed the project");
    assert_eq!(session.history.rev, rev + 1, "one undo step");
    assert_eq!(session.history.log().entries().last().unwrap().txn.command, command);
    session.undo();
    assert_eq!(project(session), before);
    session.redo();
    assert_eq!(project(session), after);
    r
}

/// Runs `f`, which is refused: nothing changed and no step was made.
fn refused<R: std::fmt::Debug>(session: &mut Session, f: impl FnOnce(&mut Session) -> Result<R, String>) -> String {
    let (before, rev) = (project(session), session.history.rev);
    let e = f(session).unwrap_err();
    assert_eq!(project(session), before);
    assert_eq!(session.history.rev, rev);
    assert!(!session.has_open_ops());
    e
}

/// Makes the frames of a gesture open edits, then ends it: one undo step that takes the project back exactly.
fn one_open_step(session: &mut Session, opens: Vec<Open>) {
    let before = project(session);
    let rev = session.history.rev;
    for open in opens {
        open_edit(session, open).unwrap();
    }
    assert!(session.has_open_ops(), "the edit stays open");
    assert_eq!(session.history.rev, rev, "no step while the gesture goes on");
    assert!(session.commit(true));
    let after = project(session);
    assert_ne!(after, before);
    assert_eq!(session.history.rev, rev + 1, "one undo step");
    session.undo();
    assert_eq!(project(session), before);
    session.redo();
    assert_eq!(project(session), after);
}

fn terminal(session: &Session, strip: &str, label: &str) -> strips::Terminal {
    strips::terminals(&session.prj, strip).into_iter().find(|t| t.label == label).unwrap()
}

#[test]
fn the_strip_clicks_run_the_commands_of_the_terminal_strips() {
    let mut session = session();
    let manual = session.prj.strips.get("-X1").is_some_and(|d| d.manual_accessories);
    one_step(&mut session, "set_strip", |s| step(s, Step::Accessories { strip: "-X1".into(), automatic: manual })).unwrap();
    assert_eq!(session.prj.strips["-X1"].manual_accessories, !manual);
    let rail = session.prj.strips.get("-X1").is_some_and(|d| d.pe_rail);
    one_step(&mut session, "set_strip", |s| step(s, Step::PeRail { strip: "-X1".into(), on: !rail })).unwrap();
    assert_eq!(session.prj.strips["-X1"].pe_rail, !rail);
    one_step(&mut session, "set_jumper_kind", |s| step(s, Step::JumperKind { strip: "-X1".into(), jumper: 3, kind: JumperKind::Saddle })).unwrap();
    assert_eq!(session.prj.strips["-X1"].jumper_kinds.get(&3), Some(&JumperKind::Saddle));
    let order: Vec<String> = strips::terminals(&session.prj, "-X1").into_iter().map(|t| t.label).collect();
    one_step(&mut session, "move_terminal", |s| step(s, Step::Move { strip: "-X1".into(), terminal: order[0].clone(), before: None })).unwrap();
    let moved: Vec<String> = strips::terminals(&session.prj, "-X1").into_iter().map(|t| t.label).collect();
    assert_eq!(moved.last(), order.first());
    one_step(&mut session, "set_strip", |s| step(s, Step::Sort("-X1".into()))).unwrap();
    // Renumbering after a designation changed.
    let t = terminal(&session, "-X1", &order[0]);
    one_step(&mut session, "set_terminal_number", |s| step(s, Step::Number { id: t.id, text: "77".into() })).unwrap();
    let message = one_step(&mut session, "renumber_strip", |s| step(s, Step::Renumber("-X1".into()))).unwrap();
    assert!(message.unwrap().starts_with("-X1: "));
    assert!(strips::terminals(&session.prj, "-X1").iter().all(|t| t.label != "77"));
}

#[test]
fn jumpers_are_renumbered_by_their_command() {
    let mut session = session();
    let keys: Vec<String> = strips::terminals(&session.prj, "-X1").into_iter().map(|t| t.key).take(2).collect();
    for key in &keys {
        strips::set_jumper(&mut session.prj.test_edit(), "-X1", key, 7);
    }
    session.commit(true);
    let message = one_step(&mut session, "renumber_jumpers", |s| step(s, Step::RenumberJumpers("-X1".into()))).unwrap();
    assert_eq!(message.as_deref(), Some("-X1: 1 jumper renumbered"));
    assert!(keys.iter().all(|k| session.prj.strips["-X1"].jumpers.get(k) == Some(&1)));
}

#[test]
fn a_level_and_a_key_are_steps_of_the_pane_and_a_stale_terminal_is_refused() {
    let mut session = session();
    let t = terminal(&session, "-X1", "1");
    one_step(&mut session, "set_terminal_level", |s| step(s, Step::Level { strip: "-X1".into(), terminal: t.clone(), level: 2 })).unwrap();
    assert_eq!(terminal(&session, "-X1", "1").level, 2);
    let t = terminal(&session, "-X1", "2");
    one_step(&mut session, "set_terminal_key", |s| step(s, Step::Key { strip: "-X1".into(), id: t.id, key: "2@3".into() })).unwrap();
    assert!(strips::terminals(&session.prj, "-X1").iter().any(|x| x.id == t.id && x.key == "2@3"));
    let gone = strips::Terminal { id: 999_999, ..t };
    refused(&mut session, |s| step(s, Step::Level { strip: "-X1".into(), terminal: gone, level: 2 }));
}

#[test]
fn the_strip_commands_are_refused_with_the_plugin_switched_off() {
    let mut session = session();
    let mut plugins = plugins();
    plugins.set_enabled("terminals", false);
    assert!(!terminals_on(&plugins));
    for click in [Step::Renumber("-X1".into()), Step::Sort("-X1".into()), Step::RenumberJumpers("-X1".into()), Step::PeRail { strip: "-X1".into(), on: true }] {
        assert_eq!(refused(&mut session, |s| step_with(s, &plugins, click)), terminals_off());
    }
    plugins.set_enabled("plc", false);
    assert_eq!(refused(&mut session, |s| step_with(s, &plugins, Step::Readdress("-A1".into()))), plc_off());
    plugins.set_enabled("wiring", false);
    assert_eq!(refused(&mut session, |s| step_with(s, &plugins, Step::Scheme(SchemeClick::Remove("x".into())))), wiring_off());
}

#[test]
fn spares_jumpers_and_designations_are_open_edits_made_one_step() {
    let mut session = session();
    let spares = session.prj.strips.get("-X1").map_or(0, |d| d.spares);
    one_open_step(&mut session, (1..=3).map(|n| Open::Spares { strip: "-X1".into(), spares: spares + n }).collect());
    assert_eq!(session.prj.strips["-X1"].spares, spares + 3);
    let key = terminal(&session, "-X1", "1").key;
    one_open_step(&mut session, (1..=4).map(|j| Open::Jumper { strip: "-X1".into(), key: key.clone(), jumper: j }).collect());
    assert_eq!(session.prj.strips["-X1"].jumpers.get(&key), Some(&4));
    let t = terminal(&session, "-X1", "1");
    let typed = ["8", "88"].map(|label| Open::Relabel { strip: "-X1".into(), page: t.page, sym: t.sym, id: t.id, label: label.into() });
    one_open_step(&mut session, typed.to_vec());
    assert_eq!(session.prj.pages[t.page].symbols[t.sym].label, "88");
    // A symbol that is no longer there.
    refused(&mut session, |s| open_edit(s, Open::Relabel { strip: "-X1".into(), page: t.page, sym: t.sym, id: 999_999, label: "9".into() }));
}

#[test]
fn the_marking_settings_are_typed_and_clicked() {
    let mut session = session();
    let mut typed = session.prj.marking.clone();
    let mut frames = Vec::new();
    for c in ["M", "MK", "MK-1"] {
        typed.device_material = c.into();
        frames.push(Open::Marking(typed.clone()));
    }
    one_open_step(&mut session, frames);
    assert_eq!(session.prj.marking.device_material, "MK-1");
    let other = if session.prj.marking.wire_text == WireText::Number { WireText::Destination } else { WireText::Number };
    one_step(&mut session, "set_wire_marker_text", |s| step(s, Step::WireText(other))).unwrap();
    assert_eq!(session.prj.marking.wire_text, other);
    // A picked part comes into the project in the same step.
    let part = parts::catalog().iter().find(|p| !session.prj.parts.iter().any(|x| x.number == p.number)).unwrap().number.clone();
    one_step(&mut session, "set_marker_material", |s| step(s, Step::Material { of: Material::Cable, number: part.clone() })).unwrap();
    assert_eq!(session.prj.marking.cable_material, part);
    assert!(session.prj.parts.iter().any(|p| p.number == part));
}

#[test]
fn the_scheme_clicks_run_the_commands_of_wiring() {
    let mut session = session();
    let current = openecraft_core::marking::scheme(&session.prj.marking, None).unwrap_or_default();
    let copy = Scheme { name: "Mine".into(), bom: true, ..current };
    one_step(&mut session, "copy_marking_scheme", |s| step(s, Step::Scheme(SchemeClick::Copy(copy.clone())))).unwrap();
    assert_eq!(session.prj.marking.scheme, "Mine");
    refused(&mut session, |s| step(s, Step::Scheme(SchemeClick::Copy(copy.clone()))));
    let mut after = copy.clone();
    after.separator = "\t".into();
    after.header = !after.header;
    after.columns.retain(|c| *c != Column::Count);
    one_step(&mut session, "set_marking_scheme", |s| step(s, Step::Scheme(SchemeClick::Set(copy.clone(), after.clone())))).unwrap();
    assert_eq!(session.prj.marking.schemes.iter().find(|x| x.name == "Mine"), Some(&after), "the byte order mark stays");
    // The byte order mark has no parameter of the command.
    let bom = Scheme { bom: false, ..after.clone() };
    one_step(&mut session, "edit_marking_scheme", |s| step(s, Step::Scheme(SchemeClick::Set(after.clone(), bom.clone())))).unwrap();
    // A scheme drawn as it no longer is.
    refused(&mut session, |s| step(s, Step::Scheme(SchemeClick::Set(after.clone(), copy.clone()))));
    let codes: Vec<&str> = bom.columns.iter().map(|c| c.code()).collect();
    one_step(&mut session, "move_marking_column", |s| step(s, Step::Scheme(SchemeClick::Move { scheme: "Mine".into(), column: codes[0].into(), before: None }))).unwrap();
    assert_eq!(session.prj.marking.schemes.iter().find(|x| x.name == "Mine").unwrap().columns.last().map(|c| c.code()), Some(codes[0]));
    let builtin = openecraft_core::marking::schemes(&session.prj.marking).into_iter().find(|x| x.name != "Mine").unwrap().name;
    one_step(&mut session, "set_marking_scheme", |s| step(s, Step::Scheme(SchemeClick::Select(builtin.clone())))).unwrap();
    assert_eq!(session.prj.marking.scheme, builtin);
    one_step(&mut session, "set_marking_scheme", |s| step(s, Step::Scheme(SchemeClick::Remove("Mine".into())))).unwrap();
    assert!(session.prj.marking.schemes.iter().all(|x| x.name != "Mine"));
}

#[test]
fn plc_points_are_typed_and_the_card_readdressed_by_its_command() {
    let mut session = session();
    let point = plc::points(&session.prj, &openecraft_core::analysis::Analysis::build(&session.prj).netlist).into_iter().next().expect("a PLC point");
    let typed = ["M", "Mo", "Motor"].map(|t| Open::PlcPoint { point: point.clone(), address: point.address.clone(), symbolic: point.symbolic.clone(), comment: t.into() });
    one_open_step(&mut session, typed.to_vec());
    let card = point.card.clone();
    let mut data = session.prj.plc_cards.get(&card).cloned().unwrap_or_default();
    data.start_byte += 10;
    // The start byte without readdressing: the step readdresses the card.
    session.prj.test_edit().plc_cards.insert(card.clone(), data);
    session.commit(true);
    let message = one_step(&mut session, "set_plc_card", |s| step(s, Step::Readdress(card.clone()))).unwrap().unwrap();
    assert!(message.starts_with(&format!("{card}: ")), "{message}");
}

/// A project with a macro box around the symbols of the first schematic page and a library whose macro differs.
fn boxed() -> (Session, MacroLibrary, BoxAt) {
    let mut prj = openecraft_core::sample::demo_project();
    let pi = prj.pages.iter().position(|pg| pg.kind == PageKind::Schematic && !pg.symbols.is_empty()).unwrap();
    let items: Vec<u64> = prj.pages[pi].symbols.iter().take(2).map(|s| s.id).collect();
    let id = prj.new_id();
    prj.pages[pi].macro_boxes.push(MacroBox { id, name: "Box".into(), items: items.clone(), source: 1, ..Default::default() });
    let mut m = macros::from_selection(&prj.pages[pi], &items.iter().copied().collect(), "Box");
    m.kind = MacroKind::Window;
    let mut lib = MacroLibrary::default();
    lib.upsert(m);
    let at = BoxAt { page: pi, page_id: prj.pages[pi].id, id };
    (Session::new(prj, None), lib, at)
}

#[test]
fn macro_boxes_are_saved_and_removed_in_one_step_each() {
    let (mut session, mut lib, at) = boxed();
    let plugins = plugins();
    let db = PartsDb::default();
    let message = one_step(&mut session, "save_macro_box", |s| engineering_step(s, &plugins, &db, &mut lib, Step::SaveBox(at))).unwrap();
    assert_eq!(message.as_deref(), Some("Macro saved to the library"));
    one_step(&mut session, "remove_macro_box", |s| engineering_step(s, &plugins, &db, &mut lib, Step::RemoveBox(at))).unwrap();
    assert!(session.prj.pages[at.page].macro_boxes.is_empty());
    refused(&mut session, |s| engineering_step(s, &plugins, &db, &mut lib, Step::RemoveBox(at)));
}

#[test]
fn a_box_on_a_page_that_changed_is_refused_and_the_library_stays() {
    let (mut session, mut lib, at) = boxed();
    let before = lib.clone();
    let stale = BoxAt { page_id: at.page_id + 1_000, ..at };
    refused(&mut session, |s| engineering_step(s, &plugins(), &PartsDb::default(), &mut lib, Step::SaveBox(stale)));
    assert_eq!(lib, before);
    refused(&mut session, |s| engineering_step(s, &plugins(), &PartsDb::default(), &mut lib, Step::RemoveBox(BoxAt { page: 9_999, ..at })));
}

#[test]
fn a_box_on_a_protected_page_goes_to_the_library_and_the_page_stays() {
    let (session, _, at) = boxed();
    let mut prj = project(&session);
    prj.protection.objects.insert(at.page_id, openecraft_core::model::protection::Source::Manual);
    let mut session = Session::new(prj, None);
    let before = project(&session);
    let mut lib = MacroLibrary::default();
    let message = engineering_step(&mut session, &plugins(), &PartsDb::default(), &mut lib, Step::SaveBox(at)).unwrap().unwrap();
    assert!(message.starts_with("Macro saved to the library\n"), "{message}");
    assert!(lib.get("Box").is_some());
    assert_eq!(project(&session), before);
    assert!(!session.history.can_undo(), "no step was made");
    assert!(!session.has_open_ops());
}

#[test]
fn outdated_macro_boxes_are_updated_in_one_step() {
    let (mut session, lib, _) = boxed();
    let mut lib = lib;
    let message = one_step(&mut session, "update_macro_boxes", |s| engineering_step(s, &plugins(), &PartsDb::default(), &mut lib, Step::UpdateBoxes)).unwrap();
    assert_eq!(message.as_deref(), Some("1 macro boxes updated"));
}

/// The demo project with its strip `-X1` tagged `-X1 `, as an old file or an import may keep a tag.
fn blank_strip() -> Session {
    let mut prj = openecraft_core::sample::demo_project();
    for pg in &mut prj.pages {
        for s in pg.symbols.iter_mut().filter(|s| s.tag == "-X1") {
            s.tag = "-X1 ".into();
        }
    }
    if let Some(data) = prj.strips.remove("-X1") {
        prj.strips.insert("-X1 ".into(), data);
    }
    Session::new(prj, None)
}

#[test]
fn a_strip_whose_tag_has_blanks_around_it_takes_the_clicks() {
    let mut session = blank_strip();
    assert!(strips::strip_tags(&session.prj).iter().any(|t| t == "-X1 "));
    let strip = || "-X1 ".to_string();
    let manual = session.prj.strips.get("-X1 ").is_some_and(|d| d.manual_accessories);
    one_step(&mut session, "set_strip", |s| step(s, Step::Accessories { strip: strip(), automatic: manual })).unwrap();
    assert_eq!(session.prj.strips["-X1 "].manual_accessories, !manual);
    one_step(&mut session, "set_strip", |s| step(s, Step::PeRail { strip: strip(), on: true })).unwrap();
    one_step(&mut session, "set_jumper_kind", |s| step(s, Step::JumperKind { strip: strip(), jumper: 2, kind: JumperKind::Wire })).unwrap();
    assert_eq!(session.prj.strips["-X1 "].jumper_kinds.get(&2), Some(&JumperKind::Wire));
    let first = strips::terminals(&session.prj, "-X1 ")[0].label.clone();
    one_step(&mut session, "move_terminal", |s| step(s, Step::Move { strip: strip(), terminal: first.clone(), before: None })).unwrap();
    one_step(&mut session, "set_strip", |s| step(s, Step::Sort(strip()))).unwrap();
    let t = strips::terminals(&session.prj, "-X1 ").into_iter().next().unwrap();
    step(&mut session, Step::Number { id: t.id, text: "77".into() }).unwrap();
    one_step(&mut session, "renumber_strip", |s| step(s, Step::Renumber(strip()))).unwrap();
    assert!(!session.prj.strips.contains_key("-X1"), "no second strip without the blank");
}

#[test]
fn a_scheme_whose_name_has_blanks_around_it_is_selected_moved_and_removed() {
    let mut prj = openecraft_core::sample::demo_project();
    let base = openecraft_core::marking::scheme(&prj.marking, None).unwrap_or_default();
    prj.marking.schemes.push(Scheme { name: "Mine ".into(), ..base });
    let mut session = Session::new(prj, None);
    let n = session.prj.marking.schemes.len();
    one_step(&mut session, "set_marking_scheme", |s| step(s, Step::Scheme(SchemeClick::Select("Mine ".into())))).unwrap();
    assert_eq!(session.prj.marking.scheme, "Mine ");
    assert_eq!(session.prj.marking.schemes.len(), n, "no new scheme without the blank");
    let first = session.prj.marking.schemes.iter().find(|x| x.name == "Mine ").unwrap().columns[0];
    one_step(&mut session, "move_marking_column", |s| step(s, Step::Scheme(SchemeClick::Move { scheme: "Mine ".into(), column: first.code().into(), before: None }))).unwrap();
    assert_eq!(session.prj.marking.schemes.iter().find(|x| x.name == "Mine ").unwrap().columns.last(), Some(&first));
    one_step(&mut session, "set_marking_scheme", |s| step(s, Step::Scheme(SchemeClick::Remove("Mine ".into())))).unwrap();
    assert!(session.prj.marking.schemes.iter().all(|x| x.name.trim() != "Mine"));
}

#[test]
fn a_scheme_with_a_column_listed_twice_takes_its_settings_as_a_step_of_the_pane() {
    let mut prj = openecraft_core::sample::demo_project();
    let base = openecraft_core::marking::scheme(&prj.marking, None).unwrap_or_default();
    let before = Scheme { name: "Old".into(), columns: vec![Column::Text, Column::Text], ..base };
    prj.marking.schemes.push(before.clone());
    let mut session = Session::new(prj, None);
    let after = Scheme { header: !before.header, ..before.clone() };
    one_step(&mut session, "edit_marking_scheme", |s| step(s, Step::Scheme(SchemeClick::Set(before.clone(), after.clone())))).unwrap();
    assert!(session.prj.marking.schemes.contains(&after));
}

#[test]
fn copying_a_scheme_is_refused_with_the_wiring_plugin_off() {
    let mut session = session();
    let mut plugins = plugins();
    plugins.set_enabled("wiring", false);
    let copy = Scheme { name: "Mine".into(), ..openecraft_core::marking::scheme(&session.prj.marking, None).unwrap_or_default() };
    assert_eq!(refused(&mut session, |s| step_with(s, &plugins, Step::Scheme(SchemeClick::Copy(copy)))), wiring_off());
}

#[test]
fn renumbering_and_readdressing_work_in_an_old_project_whose_page_ids_repeat() {
    let mut prj = openecraft_core::sample::demo_project();
    for pg in &mut prj.pages {
        pg.id = 0;
    }
    assert!(prj.pages.len() >= 2);
    let mut session = Session::new(prj, None);
    let t = terminal(&session, "-X1", "1");
    step(&mut session, Step::Number { id: t.id, text: "77".into() }).unwrap();
    let message = one_step(&mut session, "renumber_terminals", |s| step(s, Step::Renumber("-X1".into()))).unwrap().unwrap();
    assert!(message.starts_with("-X1: "), "{message}");
    assert!(strips::terminals(&session.prj, "-X1").iter().all(|t| t.label != "77"));
    let point = plc::points(&session.prj, &openecraft_core::analysis::Analysis::build(&session.prj).netlist).into_iter().next().expect("a PLC point");
    let mut data = session.prj.plc_cards.get(&point.card).cloned().unwrap_or_default();
    data.start_byte += 10;
    session.prj.test_edit().plc_cards.insert(point.card.clone(), data);
    session.commit(true);
    let message = one_step(&mut session, "readdress_plc_card", |s| step(s, Step::Readdress(point.card.clone()))).unwrap().unwrap();
    assert!(message.starts_with(&format!("{}: ", point.card)), "{message}");
}

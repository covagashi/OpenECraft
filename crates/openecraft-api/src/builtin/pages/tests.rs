use super::*;
use crate::builtin::step_testing::{changes, ids, setup, step};
use crate::builtin::TYPED;
use openecraft_core::changes::{ChangeSet, Input};
use openecraft_core::engine::Origin as EngineOrigin;
use openecraft_core::history::History;
use serde_json::Map;

#[test]
fn the_typed_table_names_commands_with_a_context_body() {
    let (p, _) = setup();
    for name in TYPED {
        assert!(p.command(name).unwrap().ctx.is_some(), "{name}");
    }
    assert!(["delete_page", "sort_pages", "renumber_pages", "add_section", "set_section", "delete_section", "set_cross_references"].iter().all(|n| TYPED.contains(n)));
    assert!(TYPED.contains(&"set_page"));
}

/// The functional assignment (`==`) and the other aspect (`#`) have no property of their own
/// (`PropRef::PAGE`): the page is updated whole (`TypedOp::Update`), which is typed, and its undo
/// and redo are exact.
#[test]
fn set_page_gives_the_functional_assignment_and_the_other_aspect_in_a_typed_undoable_step() {
    let (p, prj) = setup();
    let page = prj.pages[0].id;
    let name = prj.pages[0].name.clone();
    let after = step(&p, &prj, "set_page", json!({ "page": name, "assignment": "PRD.L1" }), true, &[page]);
    assert_eq!(after.pages[0].assignment, "PRD.L1");
    let after = step(&p, &after, "set_page", json!({ "page": name, "other": "S1.2" }), true, &[page]);
    assert_eq!((after.pages[0].assignment.as_str(), after.pages[0].other.as_str()), ("PRD.L1", "S1.2"));
}

#[test]
fn set_page_changes_its_fields_as_property_ops() {
    let (p, prj) = setup();
    let page = prj.pages[0].id;
    let name = prj.pages[0].name.clone();
    let after = step(&p, &prj, "set_page", json!({ "page": name, "name": "Renamed", "description": "d", "scale": 2.0, "document": "EFS" }), true, &[page]);
    let pg = after.pages.iter().find(|x| x.id == page).unwrap();
    assert_eq!((pg.name.as_str(), pg.description.as_str(), pg.scale), ("Renamed", "d", 2.0));
    assert_eq!(pg.designation.get("document").map(String::as_str), Some("EFS"));
}

/// F02.6: the grid size a page keeps is a property op of its own, undone exactly; 0 takes it
/// away again, and a size the editor does not offer is refused.
#[test]
fn set_page_stores_and_clears_the_grid_size_of_the_page() {
    let (p, prj) = setup();
    let i = prj.pages.iter().position(|pg| pg.kind.is_drawing()).unwrap();
    let page = prj.pages[i].id;
    let name = prj.pages[i].name.clone();
    assert_eq!(prj.pages[i].own_grid(), None);
    let after = step(&p, &prj, "set_page", json!({ "page": name, "grid": 8.0 }), true, &[page]);
    assert_eq!(after.pages[i].own_grid(), Some(8.0));
    assert_eq!(page_json(&after.pages[i])["grid"], json!(8.0));
    let cleared = step(&p, &after, "set_page", json!({ "page": name, "grid": 0 }), true, &[page]);
    assert_eq!(cleared.pages[i].own_grid(), None);
    assert!(page_json(&cleared.pages[i]).get("grid").is_none());
    for bad in [0.1, 0.25, 3.7, 100.0, 200.0, -4.0] {
        let mut work = prj.clone();
        let mut h = History::new(&work);
        let args = json!({ "page": name, "grid": bad });
        assert!(p.run_txn(p.command("set_page").unwrap(), &mut h, &mut work, EngineOrigin::Cli, false, args.as_object().unwrap()).is_err(), "{bad}");
        assert_eq!(work, prj);
    }
}

/// A page that is no drawing keeps no grid size, which the editor could neither
/// show nor clear there; 0 is taken.
#[test]
fn set_page_refuses_a_grid_size_on_a_page_that_is_no_drawing() {
    let (p, mut prj) = setup();
    prj.pages[0].kind = PageKind::Cover;
    let name = prj.pages[0].name.clone();
    let mut work = prj.clone();
    let mut h = History::new(&work);
    let args = json!({ "page": name, "grid": 8.0 });
    let err = p.run_txn(p.command("set_page").unwrap(), &mut h, &mut work, EngineOrigin::Cli, false, args.as_object().unwrap()).unwrap_err();
    assert!(err.contains("grid size"), "{err}");
    assert_eq!(work, prj);
    prj.pages[0].grid = 8.0;
    let after = step(&p, &prj, "set_page", json!({ "page": name, "grid": 0 }), true, &[prj.pages[0].id]);
    assert_eq!(after.pages[0].grid, 0.0);
}

#[test]
fn set_page_moves_the_page_into_a_section_and_before_another() {
    let (p, mut prj) = setup();
    let section = sections::add(&mut prj, 0, "Power");
    let number = sections::full_number(&prj, section);
    let (a, b) = (prj.pages[0].name.clone(), prj.pages[1].name.clone());
    let after = step(&p, &prj, "set_page", json!({ "page": b, "section": number }), true, &[prj.pages[1].id]);
    assert_eq!(after.pages.iter().find(|x| x.id == prj.pages[1].id).unwrap().section, section);
    let last = prj.pages.last().unwrap().name.clone();
    let after = step(&p, &prj, "set_page", json!({ "page": last, "before": a }), true, &[prj.pages.last().unwrap().id]);
    assert_eq!(after.pages[0].id, prj.pages.last().unwrap().id);
}

#[test]
fn set_page_reports_a_failure_and_changes_nothing() {
    let (p, prj) = setup();
    let mut work = prj.clone();
    let mut h = History::new(&work);
    let name = prj.pages[0].name.clone();
    let args = json!({ "page": name, "name": "Fine", "frame": "No such frame" });
    assert!(p.run_txn(p.command("set_page").unwrap(), &mut h, &mut work, EngineOrigin::Cli, false, args.as_object().unwrap()).is_err());
    assert_eq!(work, prj);
    assert_eq!(h.undo_steps(), 0);
}

#[test]
fn moving_the_devices_along_with_a_structure_change_is_undone_too() {
    let (p, prj) = setup();
    let name = prj.pages[0].name.clone();
    // Renaming the devices reaches beyond the pages.
    step(&p, &prj, "set_page", json!({ "page": name, "function": "ZZ" }), true, &[prj.pages[0].id]);
}

#[test]
fn delete_page_is_a_typed_delete_that_undo_brings_back_with_its_ids() {
    let (p, prj) = setup();
    let victim = prj.pages.last().unwrap();
    let (id, name) = (victim.id, victim.name.clone());
    let after = step(&p, &prj, "delete_page", json!({ "page": name }), true, &[id]);
    assert_eq!(after.pages.len(), prj.pages.len() - 1);
    let mut work = prj.clone();
    let mut h = History::new(&work);
    p.run_txn(p.command("delete_page").unwrap(), &mut h, &mut work, EngineOrigin::Cli, true, json!({ "page": name }).as_object().unwrap()).unwrap();
    let entry = h.log().entries().last().unwrap();
    assert!(ChangeSet::of_ops(&entry.txn.ops).contains(Input::Pages));
}

#[test]
fn renumbering_the_sections_too_is_a_typed_field_op() {
    let (p, mut prj) = setup();
    let s = sections::add(&mut prj, 0, "Power");
    sections::add(&mut prj, 0, "Control");
    sections::set_number(&mut prj, s, "5").unwrap();
    let args = json!({ "sections": true, "start": 7 });
    let after = step(&p, &prj, "renumber_pages", args.clone(), true, &[]);
    assert_ne!(after.sections, prj.sections);
    assert!(changes(&p, &prj, "renumber_pages", args).contains(Input::Area("sections")));
}

#[test]
fn the_section_commands_are_typed_and_keep_ids_through_undo() {
    let (p, mut prj) = setup();
    let added = step(&p, &prj, "add_section", json!({ "description": "Power" }), true, &[]);
    assert_eq!(added.sections.len(), prj.sections.len() + 1);
    assert!(changes(&p, &prj, "add_section", json!({ "description": "Power" })).contains(Input::Area("sections")));
    prj = added;
    let power = sections::full_number(&prj, prj.sections.last().unwrap().id);
    let two = step(&p, &prj, "add_section", json!({ "description": "Control" }), true, &[]);
    let control = sections::full_number(&two, two.sections.last().unwrap().id);
    // The pages of a section follow its number: their names are page ops, the table a field op.
    let page = two.pages[0].name.clone();
    let moved = step(&p, &two, "set_page", json!({ "page": page, "section": control }), true, &[two.pages[0].id]);
    let id = moved.pages.iter().find(|pg| pg.section != 0).unwrap().id;
    let changed = step(&p, &moved, "set_section", json!({ "section": control, "number": "9", "description": "Changed" }), true, &[id]);
    assert_eq!(sections::get(&changed, changed.sections.last().unwrap().id).unwrap().description, "Changed");
    step(&p, &two, "set_section", json!({ "section": control, "move": "up" }), true, &[]);
    step(&p, &two, "set_section", json!({ "section": control, "before": power }), true, &[]);
    let gone = step(&p, &moved, "delete_section", json!({ "section": control }), true, &[id]);
    assert_eq!(gone.sections.len(), moved.sections.len() - 1);
    assert!(changes(&p, &moved, "delete_section", json!({ "section": control })).contains(Input::Area("sections")));
}

#[test]
fn set_cross_references_is_a_typed_field_op() {
    let (p, prj) = setup();
    let args = json!({ "prefix": "#", "row": true, "row_separator": "", "structure": "always", "interruptions": "star", "contact_image": false });
    let after = step(&p, &prj, "set_cross_references", args, true, &[]);
    assert_eq!((after.xref.prefix.as_str(), after.xref.row, after.xref.row_separator.as_deref(), after.xref.hide_contact_image), ("#", true, Some(""), true));
    let reset = step(&p, &after, "set_cross_references", json!({ "row_separator": "." }), true, &[]);
    assert_eq!(reset.xref.row_separator, None);
    assert!(changes(&p, &prj, "set_cross_references", json!({ "prefix": "#" })).contains(Input::Area("xref")));
}

#[test]
fn a_failing_section_command_changes_nothing() {
    let (p, prj) = setup();
    let mut work = prj.clone();
    let mut h = History::new(&work);
    assert!(p.run_txn(p.command("delete_section").unwrap(), &mut h, &mut work, EngineOrigin::Cli, false, json!({ "section": "99" }).as_object().unwrap()).is_err());
    assert_eq!(work, prj);
    assert_eq!(h.undo_steps(), 0);
}

#[test]
fn renumber_pages_sets_the_names_by_property_ops() {
    let (p, prj) = setup();
    let after = step(&p, &prj, "renumber_pages", json!({ "start": 100, "step": 10 }), true, &[prj.pages[0].id, prj.pages[1].id]);
    assert!(after.pages[0].name.starts_with("100") || after.pages[0].name.contains("100"), "{}", after.pages[0].name);
}

#[test]
fn set_section_separator_renames_the_pages_of_the_sections_in_one_step() {
    let (p, mut prj) = setup();
    let c = sections::add(&mut prj, 0, "");
    sections::set_number(&mut prj, c, "C").unwrap();
    sections::move_page(&mut prj, 0, c).unwrap();
    let page = prj.pages.iter().position(|pg| pg.section == c).unwrap();
    assert_eq!(prj.pages[page].name, "C.1");
    let after = step(&p, &prj, "set_section_separator", json!({ "separator": "" }), true, &[prj.pages[page].id]);
    assert_eq!((after.pages[page].name.as_str(), sections::page_separator(&after)), ("C1", ""));
    let mut work = prj.clone();
    let out = p.run(p.command("set_section_separator").unwrap(), &mut work, &Map::from_iter([("separator".to_string(), json!("ab"))]));
    assert!(out.is_err(), "{out:?}");
}

#[test]
fn sort_pages_reorders_the_pages_keeping_their_ids() {
    let (p, mut prj) = setup();
    let last = prj.pages.len() - 1;
    prj.pages.swap(0, last);
    let after = step(&p, &prj, "sort_pages", json!({}), true, &[]);
    assert_ne!(ids(&after), ids(&prj));
    let mut h = History::new(&prj);
    let mut work = prj.clone();
    p.run_txn(p.command("sort_pages").unwrap(), &mut h, &mut work, EngineOrigin::Cli, true, &Map::new()).unwrap();
    assert!(ChangeSet::of_ops(&h.log().entries().last().unwrap().txn.ops).contains(Input::Pages));
    let mut a = ids(&after);
    let mut b = ids(&prj);
    a.sort_unstable();
    b.sort_unstable();
    assert_eq!(a, b);
}

#[test]
fn a_plain_run_still_works_for_a_context_command() {
    let (p, mut prj) = setup();
    let page = prj.pages.last().unwrap().name.clone();
    let out = p.run(p.command("delete_page").unwrap(), &mut prj, json!({ "page": page }).as_object().unwrap()).unwrap();
    assert_eq!(out["deleted"], page);
    assert!(p.run(p.command("delete_page").unwrap(), &mut prj, &Map::new()).is_err());
}

#[test]
fn a_typed_command_after_a_pending_edit_is_still_one_undo_step() {
    let (p, prj) = setup();
    let mut work = prj.clone();
    let mut h = History::new(&work);
    // An edit not committed yet: the working copy differs from the committed project.
    work.pages[0].description = "typing".into();
    let name = work.pages.last().unwrap().name.clone();
    p.run_txn(p.command("delete_page").unwrap(), &mut h, &mut work, EngineOrigin::Cli, false, json!({ "page": name }).as_object().unwrap()).unwrap();
    assert_eq!(h.undo_steps(), 1);
    assert_eq!(h.committed(), &work);
    h.undo(&mut work);
    assert_eq!(work, prj);
}

#[test]
fn a_page_type_of_the_project_changes_how_its_pages_are_analysed() {
    let (p, prj) = setup();
    let page = prj.pages.iter().find(|pg| pg.kind == PageKind::Schematic && pg.symbols.iter().any(|s| s.device.id().is_some())).unwrap();
    let (name, id) = (page.name.clone(), page.id);
    let nets = |prj: &Project| Netlist::build(prj, false).nets.iter().filter(|n| n.pins.iter().any(|pt| prj.pages[pt.page].id == id)).count();
    assert!(nets(&prj) > 0);
    let defined = step(&p, &prj, "define_page_type", json!({ "key": "draft", "name": "Draft", "base": "schematic", "flags": "" }), true, &[]);
    assert!(defined.page_types.iter().any(|t| t.key == "draft" && !t.analysed));
    let typed = step(&p, &defined, "set_page_type", json!({ "page": name, "type": "draft" }), true, &[id]);
    assert_eq!(nets(&typed), 0, "a page of a type that is not analysed has no nets");
    let analysed = step(&p, &typed, "define_page_type", json!({ "key": "draft", "flags": "analysed" }), true, &[]);
    assert!(nets(&analysed) > 0);
    // A type of another base, an unknown flag and a graphic type for a page with functions are refused.
    assert!(changes_err(&p, &defined, "set_page_type", json!({ "page": name, "type": "graphic" })).contains("not based"));
    assert!(changes_err(&p, &defined, "define_page_type", json!({ "key": "x", "base": "schematic", "flags": "fast" })).contains("fast"));
    let sketch = step(&p, &defined, "define_page_type", json!({ "key": "sketch", "base": "schematic", "flags": "graphic" }), true, &[]);
    assert!(changes_err(&p, &sketch, "set_page_type", json!({ "page": name, "type": "sketch" })).contains("functions"));
    let list = changes_ok(&p, &sketch, "list_page_types");
    assert!(list.as_array().unwrap().iter().any(|t| t["key"] == "sketch" && t["base"] == "schematic" && t["flags"][0] == "graphic"));
    let removed = step(&p, &typed, "define_page_type", json!({ "key": "draft", "remove": true }), true, &[]);
    assert!(removed.pages.iter().all(|pg| pg.type_key.is_empty()) && nets(&removed) > 0);
}

/// A change of a type refuses what `set_page_type` refuses on the pages that have the type.
#[test]
fn a_page_type_in_use_keeps_its_base_and_turns_graphic_only_without_functions() {
    let (p, prj) = setup();
    let page = prj.pages.iter().find(|pg| pg.kind == PageKind::Schematic && pg.symbols.iter().any(|s| s.device.id().is_some())).unwrap();
    let (name, id) = (page.name.clone(), page.id);
    let defined = step(&p, &prj, "define_page_type", json!({ "key": "draft", "base": "schematic", "flags": "" }), true, &[]);
    // Not in use: free to change.
    let moved = step(&p, &defined, "define_page_type", json!({ "key": "draft", "base": "overview" }), true, &[]);
    assert_eq!(moved.page_types[0].base, "overview");
    let typed = step(&p, &defined, "set_page_type", json!({ "page": name, "type": "draft" }), true, &[id]);
    assert!(changes_err(&p, &typed, "define_page_type", json!({ "key": "draft", "base": "overview" })).contains("not based"));
    assert!(changes_err(&p, &typed, "define_page_type", json!({ "key": "draft", "flags": "graphic" })).contains("functions"));
    // Nor a type in place of the built-in one of the page.
    assert!(changes_err(&p, &prj, "define_page_type", json!({ "key": "schematic", "flags": "graphic" })).contains("functions"));
}

#[test]
fn a_page_type_shows_the_name_the_project_gives_it() {
    let (p, prj) = setup();
    let named = step(&p, &prj, "define_page_type", json!({ "key": "schematic", "name": "Plant schematic" }), true, &[]);
    let both = step(&p, &named, "define_page_type", json!({ "key": "draft", "base": "schematic" }), true, &[]);
    let list = changes_ok(&p, &both, "list_page_types");
    let shown = |key: &str| list.as_array().unwrap().iter().find(|t| t["key"] == key).unwrap()["name"].clone();
    assert_eq!((shown("schematic"), shown("draft")), (json!("Plant schematic"), json!("draft")));
}

fn changes_err(p: &crate::Plugins, prj: &Project, name: &str, args: Value) -> String {
    let mut work = prj.clone();
    let mut h = History::new(&work);
    p.run_txn(p.command(name).unwrap(), &mut h, &mut work, EngineOrigin::Cli, true, args.as_object().unwrap()).unwrap_err()
}

fn changes_ok(p: &crate::Plugins, prj: &Project, name: &str) -> Value {
    let mut work = prj.clone();
    let mut h = History::new(&work);
    p.run_txn(p.command(name).unwrap(), &mut h, &mut work, EngineOrigin::Cli, true, &Map::new()).unwrap().0
}

/// Issue #851: pages copied within the project in one typed step, after the page named;
/// the copies' devices get new tags of their own.
#[test]
fn duplicate_pages_copies_pages_with_new_names_and_tags_in_one_step() {
    let (p, prj) = setup();
    let i = prj.pages.iter().position(|pg| pg.kind == PageKind::Schematic && pg.symbols.iter().any(|s| !s.tag.is_empty())).unwrap();
    let name = structure::page_full_name(&prj.pages[i]);
    let after = step(&p, &prj, "duplicate_pages", json!({ "pages": name, "after": name }), true, &[]);
    assert_eq!(after.pages.len(), prj.pages.len() + 1);
    let copy = &after.pages[i + 1];
    assert_ne!(copy.name, prj.pages[i].name);
    let tags = |pg: &Page| pg.symbols.iter().filter(|s| !s.tag.is_empty()).map(|s| s.tag.clone()).collect::<std::collections::BTreeSet<_>>();
    assert!(tags(copy).is_disjoint(&tags(&prj.pages[i])), "{:?}", tags(copy));
    // Without `after` the copies go after the last of the pages.
    let mut work = prj.clone();
    let out = p.run(p.command("duplicate_pages").unwrap(), &mut work, json!({ "pages": name }).as_object().unwrap()).unwrap();
    assert_eq!(out["pages"].as_array().unwrap().len(), 1);
    assert_eq!(work.pages.len(), prj.pages.len() + 1);
    assert_eq!(work.pages[i + 1].description, prj.pages[i].description);
    assert!(!out["renamed"].as_array().unwrap().is_empty());
    assert!(p.run(p.command("duplicate_pages").unwrap(), &mut work, json!({ "pages": "no such page" }).as_object().unwrap()).is_err());
    assert!(p.run(p.command("duplicate_pages").unwrap(), &mut work, json!({ "pages": "" }).as_object().unwrap()).is_err());
}

/// #830: sections A, B, C, F, E (added out of order) with one page each.
fn sections_added_out_of_order() -> crate::builtin::step_testing::Chain {
    let mut c = crate::builtin::step_testing::Chain::new(Project::default());
    for n in ["A", "B", "C", "F", "E"] {
        c.prepare("add_section", json!({ "number": n, "description": format!("Section {n}") }));
        let id = c.prj.sections.last().unwrap().id;
        let at = c.prj.pages.len();
        openecraft_core::ops::add_page(&mut c.prj, openecraft_core::model::PageKind::Schematic, at);
        sections::place_new_page(&mut c.prj, at, id);
    }
    c
}

/// Number, description and page names of the top-level sections in their order.
fn section_rows(prj: &Project) -> Vec<(String, String, Vec<String>)> {
    sections::children(prj, 0).into_iter().map(|id| {
        let s = sections::get(prj, id).unwrap();
        (s.number.clone(), s.description.clone(), prj.pages.iter().filter(|p| p.section == id).map(|p| p.name.clone()).collect())
    }).collect()
}

fn rows(order: &str) -> Vec<(String, String, Vec<String>)> {
    order.chars().map(|n| (n.to_string(), format!("Section {n}"), vec![format!("{n}.1")])).collect()
}

/// The pages of the project after the first one, in order.
fn section_pages(prj: &Project) -> Vec<&str> {
    prj.pages.iter().filter(|p| p.section != 0).map(|p| p.name.as_str()).collect()
}

#[test]
fn set_section_before_moves_the_section_with_its_number() {
    let mut c = sections_added_out_of_order();
    assert_eq!(section_rows(&c.prj), rows("ABCFE"));
    // `step` checks undo and redo too.
    c.step("set_section", json!({ "section": "E", "before": "F" }));
    assert_eq!(section_rows(&c.prj), rows("ABCEF"));
    assert_eq!(section_pages(&c.prj), ["A.1", "B.1", "C.1", "E.1", "F.1"]);
}

#[test]
fn set_section_before_moves_to_the_front_and_back_keeping_the_numbers() {
    let mut c = sections_added_out_of_order();
    c.step("set_section", json!({ "section": "E", "before": "A" }));
    assert_eq!(section_rows(&c.prj), rows("EABCF"));
    assert_eq!(section_pages(&c.prj), ["E.1", "A.1", "B.1", "C.1", "F.1"]);
    c.step("set_section", json!({ "section": "A", "before": "E" }));
    assert_eq!(section_rows(&c.prj), rows("AEBCF"));
    // Before itself changes nothing.
    let out = c.prepare("set_section", json!({ "section": "B", "before": "B" }));
    assert_eq!((out["number"].as_str(), section_rows(&c.prj)), (Some("B"), rows("AEBCF")));
    // Renumbering stays with `move`, which swaps place and number.
    c.step("set_section", json!({ "section": "E", "move": "down" }));
    assert_eq!(section_rows(&c.prj).iter().map(|r| (r.0.as_str(), r.1.as_str())).collect::<Vec<_>>(), [("A", "Section A"), ("E", "Section B"), ("B", "Section E"), ("C", "Section C"), ("F", "Section F")]);
}

#[test]
fn the_reference_rules_are_set_by_commands() {
    use crate::builtin::testing::{new_session, run};
    use openecraft_core::model::SymbolInst;
    use openecraft_core::references::{self, Display};
    let mut s = new_session();
    let prj = s.project_mut().unwrap();
    prj.pages[0].symbols.push(SymbolInst { id: 11, sym: "coil".into(), tag: "-K1".into(), ..Default::default() });
    prj.devices.entry("-K1".into()).or_default();
    let shown = run(&mut s, "set_cross_references", json!({ "first_only": true })).unwrap();
    assert_eq!(shown["first_only"], true);
    assert!(s.project().unwrap().xref.first_only);
    run(&mut s, "set_properties", json!({ "object": "device:-K1", "values": { (references::DEVICE_DISPLAY_PROPERTY): "Never" } })).unwrap();
    let prj = s.project().unwrap();
    assert_eq!(references::display(prj, &prj.pages[0].symbols[0]), Display::Never);
    run(&mut s, "set_properties", json!({ "object": "function:11", "values": { (references::DISPLAY_PROPERTY): "Always" } })).unwrap();
    let prj = s.project().unwrap();
    assert_eq!(references::display(prj, &prj.pages[0].symbols[0]), Display::Always);
    // The listed references follow the switch as the drawing does.
    let prj = s.project_mut().unwrap();
    prj.pages[0].symbols.push(SymbolInst { id: 12, sym: "no".into(), tag: "-K1".into(), pins: vec!["13".into(), "14".into()], ..Default::default() });
    run(&mut s, "set_properties", json!({ "object": "device:-K1", "values": { (references::DEVICE_DISPLAY_PROPERTY): "" } })).unwrap();
    let listed = |s: &mut crate::builtin::testing::Session| run(s, "list_cross_references", json!({ "id": 12 })).unwrap()[0]["references"].as_array().unwrap().len();
    assert_eq!(listed(&mut s), 1);
    run(&mut s, "set_properties", json!({ "object": "function:12", "values": { (references::DISPLAY_PROPERTY): "Never" } })).unwrap();
    assert_eq!(listed(&mut s), 0);
}

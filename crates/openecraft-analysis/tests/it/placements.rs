//! Further placements of a function (roadmap 2.19 PR 2): one function, drawn twice.

use openecraft_analysis::{builtin_analysis, checked_analysis, page_svg};
use openecraft_core::geom::p;
use openecraft_core::index::query::IndexDb;
use openecraft_core::index::Index;
use openecraft_core::model::*;
use openecraft_core::netlist::queries::NetQueries;
use openecraft_core::netlist::Netlist;
use openecraft_core::{compare, ops, placements, subproject, transfer, verify};
use openecraft_core::properties::{self, Object, ObjectClass, PropDef};
use std::collections::BTreeSet;

const FUNCTION: u64 = 100;
const PLACEMENT: u64 = 200;

fn symbol(id: u64, sym: &str, tag: &str) -> SymbolInst {
    let def = openecraft_core::symbols::builtin(sym).unwrap();
    let mut s = SymbolInst { id, sym: sym.into(), pos: p(100.0, 100.0), pins: def.pins.iter().map(|x| x.label.to_string()).collect(), ..Default::default() };
    s.set_tag(tag);
    s
}

/// The breaker -Q1 on a schematic page and its placement `sym` on a page of `kind`.
fn project(sym: &str, kind: PageKind) -> Project {
    let mut prj = Project { pages: vec![Page::new(1, "1", "Schematic", PageKind::Schematic), Page::new(2, "2", "Feeder", kind)], next_id: 1000, ..Default::default() };
    prj.pages[0].symbols.push(SymbolInst { function_text: "Feed pump".into(), ..symbol(FUNCTION, "cb3", "-Q1") });
    prj.pages[1].symbols.push(SymbolInst { function: FUNCTION, ..symbol(PLACEMENT, sym, "-Q1") });
    prj
}

fn set(prj: &mut Project, id: u64, key: &str, value: &str) -> Result<(), String> {
    properties::set(prj, &Object::Function(id), key, value)
}

#[test]
fn a_single_line_placement_shows_the_text_of_its_function_and_follows_it() {
    let mut prj = project("sl_cb", PageKind::Schematic);
    let shown = |prj: &Project, text: &str| [0, 1].map(|page| page_svg(prj, page).contains(text));
    assert_eq!(shown(&prj, "Feed pump"), [true, true]);
    for (id, text) in [(FUNCTION, "Cooling pump"), (PLACEMENT, "Fire pump")] {
        set(&mut prj, id, "function.function_text", text).unwrap();
        assert_eq!(shown(&prj, text), [true, true], "{text}: both drawings change");
        assert_eq!(prj.pages[1].symbols[0].function_text, "", "the placement stores no text");
    }
}

#[test]
fn values_of_a_placement_are_those_of_its_function() {
    let mut prj = project("sl_cb", PageKind::Schematic);
    properties::define(&mut prj, PropDef { key: "user.note".into(), name: "Note".into(), class: ObjectClass::Function, ..PropDef::default() }).unwrap();
    let get = |prj: &Project, id: u64, key: &str| properties::get(prj, &Object::Function(id), key);
    set(&mut prj, PLACEMENT, "user.note", "checked").unwrap();
    assert_eq!((get(&prj, FUNCTION, "user.note"), get(&prj, PLACEMENT, "user.note")), ("checked".into(), "checked".into()));
    // Where and how it is drawn is its own.
    assert_eq!((get(&prj, PLACEMENT, "function.symbol_key"), get(&prj, PLACEMENT, "function.page")), ("sl_cb".into(), "2".into()));
    assert_eq!(get(&prj, PLACEMENT, "function.definition"), get(&prj, FUNCTION, "function.definition"));
    openecraft_core::functions::assign(&mut prj, PLACEMENT, "fn.generic").unwrap();
    assert_eq!((prj.pages[0].symbols[0].function_def.as_str(), prj.pages[1].symbols[0].function_def.as_str()), ("fn.generic", ""));
}

#[test]
fn an_edit_through_a_placement_of_a_released_function_is_refused() {
    let mut prj = project("sl_cb", PageKind::Schematic);
    prj.pages[0].locked = true;
    assert!(set(&mut prj, PLACEMENT, "function.function_text", "Other").is_err());
    assert!(openecraft_core::functions::assign(&mut prj, PLACEMENT, "fn.generic").is_err());
    assert_eq!(prj.pages[0].symbols[0].function_text, "Feed pump");
    prj.pages[1].symbols[0].function = 999;
    assert!(set(&mut prj, PLACEMENT, "function.function_text", "Other").is_err(), "a missing function takes no text");
    assert_eq!(prj.pages[1].symbols[0].function_text, "");
}

/// A placement drawn with a multi-line symbol still is one: the symbol does not decide.
#[test]
fn both_indexes_file_a_placement_as_overview() {
    for kind in [PageKind::Schematic, PageKind::Overview] {
        for sym in ["sl_cb", "cb3"] {
            let prj = project(sym, kind);
            let idx = Index::build(&prj);
            let ids = |l: &[openecraft_core::index::Loc]| l.iter().map(|l| l.sym_id).collect::<Vec<_>>();
            let dev = &idx.devices["-Q1"];
            assert_eq!((ids(&dev.mains), ids(&dev.overviews)), (vec![FUNCTION], vec![PLACEMENT]), "{sym}");
            assert_eq!(idx, IndexDb::default().build(&prj), "{sym}");
        }
    }
}

#[test]
fn a_placement_joins_no_nets() {
    let mut prj = project("cb3", PageKind::Schematic);
    let def = openecraft_core::symbols::builtin("cb3").unwrap();
    for (id, page) in (300..).zip(prj.pages.iter_mut().take(2)) {
        let s = page.symbols[0].clone();
        let a = def.pin_world(0, s.pos, s.rot, s.mirror);
        page.wires.push(Wire { id, a, b: a + p(0.0, -20.0), ..Default::default() });
    }
    let mut q = NetQueries::default();
    q.sync(&prj);
    for (what, nl) in [("build", Netlist::build(&prj, true)), ("queries", q.netlists(&prj).0)] {
        let on = |id: u64| nl.pin_net.keys().any(|(s, _)| *s == id);
        assert_eq!((on(FUNCTION), on(PLACEMENT)), (true, false), "{what}");
        assert!(!nl.unconnected.iter().any(|(_, s, _)| *s == PLACEMENT), "{what}: no open connection points");
    }
}

#[test]
fn lists_name_a_function_once() {
    let prj = project("cb3", PageKind::Schematic);
    assert_eq!(openecraft_core::parts::placed_kinds(&prj)["-Q1"].len(), 1);
    assert_eq!(openecraft_core::functions::usage(&prj).values().sum::<usize>(), 1);
    let query = openecraft_core::search::Query { text: "Feed pump".into(), ..Default::default() };
    assert_eq!(openecraft_core::search::find(&prj, &query).len(), 1);
    // A second drawing adds no finding the function alone does not have.
    let mut alone = prj.clone();
    alone.pages[1].symbols.clear();
    let issues = |prj: &Project| checked_analysis(prj).issues.iter().map(|i| i.message()).collect::<Vec<_>>();
    assert_eq!(issues(&prj), issues(&alone));
}

#[test]
fn synchronize_leaves_placements_alone() {
    let mut prj = project("sl_cb", PageKind::Schematic);
    assert_eq!(openecraft_core::singleline::synchronize(&mut prj), 0);
    assert_eq!(prj.pages[1].symbols[0].function_text, "");
}

#[test]
fn a_link_takes_the_function_of_the_same_device_only() {
    let project = || {
        let mut prj = project("sl_cb", PageKind::Schematic);
        prj.pages[1].symbols[0].function = 0;
        prj
    };
    let mut prj = project();
    assert_eq!(placements::link(&mut prj, PLACEMENT, FUNCTION), Ok(()));
    assert_eq!(prj.function_id(PLACEMENT), Ok(FUNCTION));
    // Detached, it keeps what it showed.
    assert_eq!(placements::link(&mut prj, PLACEMENT, 0), Ok(()));
    assert_eq!((prj.pages[1].symbols[0].function, prj.pages[1].symbols[0].function_text.as_str()), (0, "Feed pump"));
    // The text of the symbol goes to a function without one.
    let mut prj = project();
    prj.pages[0].symbols[0].function_text.clear();
    prj.pages[1].symbols[0].function_text = "Own".into();
    assert_eq!(placements::link(&mut prj, PLACEMENT, FUNCTION), Ok(()));
    assert_eq!((prj.pages[0].symbols[0].function_text.as_str(), prj.pages[1].symbols[0].function_text.as_str()), ("Own", ""));

    type Change = fn(&mut Project);
    let refused: [(&str, Change); 8] = [
        ("two labels", |p| p.pages[1].symbols[0].label = "7".into()),
        ("a P&ID symbol, whose label names its loop", |p| p.pages[1].symbols[0].sym = "pid_instrument".into()),
        ("another device", |p| p.pages[0].symbols[0].set_tag("-Q2")),
        ("a multi-line symbol", |p| p.pages[1].symbols[0].sym = "cb3".into()),
        ("two texts", |p| p.pages[1].symbols[0].function_text = "Own".into()),
        ("a released page that would take the text", |p| {
            p.pages[0].symbols[0].function_text.clear();
            p.pages[1].symbols[0].function_text = "Own".into();
            p.pages[0].locked = true;
        }),
        ("a second single-line placement", |p| p.pages[1].symbols.push(SymbolInst { function: FUNCTION, ..symbol(201, "sl_cb", "-Q1") })),
        ("a placement as function", |p| p.pages[0].symbols[0].function = 50),
    ];
    for (name, change) in refused {
        let mut prj = project();
        change(&mut prj);
        let before = prj.clone();
        assert!(placements::link(&mut prj, PLACEMENT, FUNCTION).is_err(), "{name}");
        assert_eq!(prj, before, "{name}: nothing changed");
    }
}

/// The function and its placement on one page, the placement first.
fn one_page() -> Project {
    let mut prj = project("sl_cb", PageKind::Schematic);
    let mut s = prj.pages[1].symbols.remove(0);
    s.pos = p(200.0, 100.0);
    prj.pages[0].symbols.insert(0, s);
    prj
}

#[test]
fn paste_links_a_placement_that_comes_before_its_function() {
    let mut prj = one_page();
    let clip = ops::copy_with_data(&prj, 0, &BTreeSet::from([FUNCTION, PLACEMENT]));
    ops::paste(&mut prj, 1, &clip, p(100.0, 100.0));
    let (s, f) = (&prj.pages[1].symbols[0], &prj.pages[1].symbols[1]);
    assert_eq!((s.function, s.tag.as_str(), s.label.as_str()), (f.id, f.tag.as_str(), ""));
    assert_ne!(f.tag, "-Q1", "the copy is a device of its own");
    assert_eq!(prj.function_of(s).function_text, "Feed pump");
}

#[test]
fn a_placement_copied_alone_takes_the_data_along() {
    let mut prj = one_page();
    let clip = ops::copy_with_data(&prj, 0, &BTreeSet::from([PLACEMENT]));
    ops::paste(&mut prj, 1, &clip, p(100.0, 100.0));
    let s = &prj.pages[1].symbols[0];
    assert_eq!((s.function, s.function_text.as_str()), (0, "Feed pump"));
    let copied = transfer::duplicate_pages(&mut prj, &[0], None).unwrap();
    assert_eq!(copied.pages.len(), 1);
}

#[test]
fn links_follow_the_new_ids_of_copied_pages() {
    for (chosen, linked) in [(vec![1, 0], true), (vec![1], false)] {
        let mut prj = project("sl_cb", PageKind::Schematic);
        let copied = transfer::duplicate_pages(&mut prj, &chosen, None).unwrap();
        let on = |i: usize| &prj.pages.iter().find(|pg| pg.id == copied.pages[i]).unwrap().symbols[0];
        let s = on(0);
        assert_eq!(prj.function_of(s).function_text, "Feed pump");
        assert_eq!(s.function, if linked { on(1).id } else { 0 });
        assert!(placements::faults(&prj).is_empty());
    }
    // A subproject whose ids are in use, and a page taken from another project.
    let mut prj = project("sl_cb", PageKind::Schematic);
    let mut sub = subproject::extract(&mut prj, "Feeder", "", &[1, 2], "").unwrap();
    prj.pages.push(page_with_text("9", "taken"));
    sub.pages[0].texts.clear();
    subproject::insert(&mut prj, &sub, "").unwrap();
    let find = |prj: &Project, id: u64| prj.pages.iter().flat_map(|pg| pg.symbols.clone()).find(|s| s.id == id);
    let s = find(&prj, PLACEMENT).unwrap();
    assert_ne!(s.function, FUNCTION);
    assert_eq!(find(&prj, s.function).unwrap().function_text, "Feed pump");

    let mut to = Project { pages: vec![page_with_text("9", "")], next_id: 60, ..Default::default() };
    compare::take(&mut to, &one_page(), &compare::Item::Page(1));
    let s = to.pages.iter().flat_map(|pg| &pg.symbols).find(|s| s.is_placement()).unwrap();
    assert_ne!(s.function, FUNCTION);
    assert_eq!(to.function_of(s).function_text, "Feed pump");
}

#[test]
fn verify_finds_and_repairs_broken_links() {
    type Change = fn(&mut Project);
    let cases: [(&str, Change, &str, Option<u64>); 5] = [
        ("missing", |p| p.pages[1].symbols[0].function = 999, "not in the project", Some(0)),
        ("chain", |p| p.pages[1].symbols.push(SymbolInst { function: PLACEMENT, ..symbol(201, "sl_cb", "-Q1") }), "placement of a placement", Some(FUNCTION)),
        ("circle", |p| p.pages[0].symbols[0].function = PLACEMENT, "placement of a placement", Some(0)),
        ("data", |p| p.pages[1].symbols[0].function_text = "Old text".into(), "data of its own", Some(FUNCTION)),
        ("tag", |p| p.pages[1].symbols[0].set_tag("-Q2"), "another device tag", None),
    ];
    let found = |prj: &Project| {
        let an = builtin_analysis(prj);
        verify::verify_with(prj, &an).findings.into_iter().filter(|f| f.message.contains("placement") || f.message.contains("function shown")).collect::<Vec<_>>()
    };
    assert!(found(&project("sl_cb", PageKind::Schematic)).is_empty());
    for (name, change, message, repaired) in cases {
        let mut prj = project("sl_cb", PageKind::Schematic);
        change(&mut prj);
        let findings = found(&prj);
        assert!(!findings.is_empty() && findings.iter().all(|f| f.message.contains(message) && f.repairable == repaired.is_some()), "{name}: {findings:?}");
        let done = verify::repair(&mut prj);
        let Some(function) = repaired else {
            assert_eq!(found(&prj), findings, "{name}: left for the user");
            continue;
        };
        assert!(found(&prj).is_empty(), "{name}");
        assert_eq!(prj.pages[1].symbols.last().unwrap().function, function, "{name}");
        if name == "data" {
            assert!(done.iter().any(|d| d.contains("Old text")), "the dropped text is named: {done:?}");
            assert_eq!(prj.pages[0].symbols[0].function_text, "Feed pump");
        }
    }
}

/// The step from `before` to `prj` with what the placements follow.
fn follow(prj: &mut Project, before: &Project) {
    placements::changes(prj, before).apply(prj, before);
}

/// [`project`] with `id` in an option that is switched off.
fn parked(id: u64) -> Project {
    let mut prj = project("sl_cb", PageKind::Schematic);
    prj.model_options.options.push(openecraft_core::options::ModelOption { name: "A".into(), active: true, ..Default::default() });
    openecraft_core::options::assign(&mut prj, "A", &[id]).unwrap();
    openecraft_core::options::set_active(&mut prj, "A", false).unwrap();
    prj
}

#[test]
fn a_parked_placement_follows_its_function() {
    for deleted in [false, true] {
        let before = parked(PLACEMENT);
        let mut prj = before.clone();
        if deleted {
            prj.pages[0].symbols.clear();
        } else {
            prj.pages[0].symbols[0].set_tag("-Q7");
        }
        follow(&mut prj, &before);
        openecraft_core::options::set_active(&mut prj, "A", true).unwrap();
        let s = &prj.pages[1].symbols[0];
        assert_eq!((s.function, s.tag.as_str()), if deleted { (0, "-Q1") } else { (FUNCTION, "-Q7") });
        assert_eq!(prj.function_of(s).function_text, "Feed pump");
    }
}

#[test]
fn a_placement_of_a_parked_function_keeps_its_tag() {
    let before = parked(FUNCTION);
    let mut prj = before.clone();
    prj.pages[1].symbols[0].set_tag("-Q8");
    assert!(placements::refused(&before, &prj).is_some(), "or the option could not be switched on again");
    assert_eq!(placements::faults(&before).into_iter().map(|f| f.2).collect::<Vec<_>>(), [placements::Fault::Away]);
}

#[test]
fn the_heir_has_the_keys_and_properties_of_the_function_only() {
    let mut before = project("sl_cb", PageKind::Schematic);
    for (key, object) in [("a", FUNCTION), ("b", PLACEMENT)] {
        before.foreign_keys.put("ERP", key, Some(object));
    }
    for key in ["user.note", "user.old"] {
        properties::define(&mut before, PropDef { key: key.into(), name: key.into(), class: ObjectClass::Function, ..PropDef::default() }).unwrap();
    }
    set(&mut before, FUNCTION, "user.note", "checked").unwrap();
    // A value from before it became a placement.
    before.pages[1].symbols[0].function = 0;
    set(&mut before, PLACEMENT, "user.old", "old").unwrap();
    let mut linked = before.clone();
    before.pages[1].symbols[0].function = FUNCTION;
    let mut prj = before.clone();
    prj.pages[0].symbols.clear();
    follow(&mut prj, &before);
    let get = |prj: &Project, key: &str| properties::get(prj, &Object::Function(PLACEMENT), key);
    assert_eq!((get(&prj, "user.note"), get(&prj, "user.old")), ("checked".into(), String::new()));
    assert_eq!((prj.foreign_keys.foreign("ERP", PLACEMENT), prj.foreign_keys.object("ERP", "b")), (Some("a"), None));
    // A link made by the program leaves none behind.
    placements::link(&mut linked, PLACEMENT, FUNCTION).unwrap();
    placements::link(&mut linked, PLACEMENT, 0).unwrap();
    assert_eq!((get(&linked, "user.note"), get(&linked, "user.old")), ("checked".into(), String::new()));
}

#[test]
fn a_placement_copied_out_of_a_structure_box_takes_the_data_along() {
    use openecraft_core::structure::Dt;
    let mut prj = project("sl_cb", PageKind::Schematic);
    prj.pages[0].location = "A2".into();
    prj.pages[1].location = "A1".into();
    let b = openecraft_core::structure_boxes::new_box(&mut prj, p(200.0, 200.0), p(50.0, 50.0), Dt::parse_structure("+A2"), "");
    prj.pages[1].structure_boxes.push(b);
    for page in [0, 1] {
        prj.pages[page].symbols[0].set_tag("+A2-Q1");
    }
    assert_eq!(prj.function_id(PLACEMENT), Ok(FUNCTION));
    let clip = ops::copy_with_data(&prj, 1, &BTreeSet::from([PLACEMENT]));
    assert_eq!((clip.symbols[0].function, clip.symbols[0].function_text.as_str()), (0, "Feed pump"));
}

#[test]
fn a_placement_offers_the_definitions_of_its_function() {
    let mut prj = project("sl_cb", PageKind::Schematic);
    prj.pages[0].symbols[0].sym = "cb1".into();
    let keys = |page: usize| openecraft_core::functions::fitting(&prj, &prj.pages[page].symbols[0]).iter().map(|d| d.key.to_string()).collect::<Vec<_>>();
    assert_eq!(keys(1), keys(0));
    assert!(keys(1).contains(&"fn.cb1".to_string()));
}

#[test]
fn a_terminal_number_set_at_a_placement_is_a_step_of_the_terminal() {
    let set_at = |id: u64| {
        let mut prj = project("sl_cb", PageKind::Schematic);
        prj.pages[0].symbols[0] = SymbolInst { label: "3".into(), ..symbol(FUNCTION, "term", "-X1") };
        prj.pages[1].symbols[0].set_tag("-X1");
        for number in ["3@2", "5"] {
            openecraft_core::tables::set_property(&mut prj, &Object::Function(id), "terminal.number", number).unwrap();
        }
        prj
    };
    assert_eq!(set_at(PLACEMENT), set_at(FUNCTION));
}

#[test]
fn renumbered_functions_keep_their_placements() {
    let mut prj = project("sl_cb", PageKind::Schematic);
    prj.pages.insert(0, page_with_text("0", "same id"));
    verify::repair(&mut prj);
    let s = &prj.pages[2].symbols[0];
    assert_eq!((s.function, prj.function_of(s).function_text.as_str()), (prj.pages[1].symbols[0].id, "Feed pump"));
    assert_ne!(s.function, FUNCTION);
}

#[test]
fn pages_taken_over_keep_links_between_them_and_data_without_them() {
    let from = project("sl_cb", PageKind::Schematic);
    for (items, linked) in [(vec![1, 2], true), (vec![2, 1], true), (vec![2], false)] {
        // The number of the function is a text here.
        let mut to = Project { pages: vec![page_with_text("9", "")], next_id: 60, ..Default::default() };
        compare::take_all(&mut to, &from, &items.iter().map(|id| compare::Item::Page(*id)).collect::<Vec<_>>());
        let s = to.pages.iter().flat_map(|pg| &pg.symbols).find(|s| s.sym == "sl_cb").unwrap();
        assert_eq!((s.is_placement(), to.function_of(s).function_text.as_str()), (linked, "Feed pump"), "{items:?}");
        assert!(placements::faults(&to).is_empty(), "{items:?}");
    }
}

#[test]
fn a_macro_update_keeps_the_links_of_the_replaced_function() {
    use openecraft_core::macro_boxes;
    use openecraft_core::macros::{from_selection, MacroLibrary};
    let mut prj = project("sl_cb", PageKind::Schematic);
    prj.pages[0].symbols[0].set_tag("-Q5");
    prj.pages[1].symbols[0].set_tag("-Q5");
    let m = from_selection(&prj.pages[0], &BTreeSet::from([FUNCTION]), "Unit");
    macro_boxes::record(&mut prj, 0, &m, &Default::default(), &BTreeSet::from([FUNCTION]));
    // The library macro gets a single-line placement of the breaker.
    let mut newer = m.clone();
    newer.clip.symbols.push(SymbolInst { function: FUNCTION, pos: p(200.0, 100.0), ..symbol(7, "sl_cb", "-Q5") });
    assert_eq!(macro_boxes::update(&mut prj, &MacroLibrary { macros: vec![newer] }).updated, 1);
    let f = prj.pages[0].symbols.iter().find(|s| s.sym == "cb3").unwrap();
    assert_ne!(f.id, FUNCTION);
    for s in [prj.pages[0].symbols.iter().find(|s| s.sym == "sl_cb").unwrap(), &prj.pages[1].symbols[0]] {
        assert_eq!((prj.function_of(s).id, s.tag.as_str()), (f.id, f.tag.as_str()));
    }
}

#[test]
fn a_placement_saved_with_a_macro_box_takes_the_data_along() {
    use openecraft_core::macro_boxes;
    use openecraft_core::macros::{from_selection, MacroLibrary};
    let mut prj = project("sl_cb", PageKind::Schematic);
    let m = from_selection(&prj.pages[1], &BTreeSet::from([PLACEMENT]), "Unit");
    let id = macro_boxes::record(&mut prj, 1, &m, &Default::default(), &BTreeSet::from([PLACEMENT]));
    let mut lib = MacroLibrary::default();
    macro_boxes::save_to_library(&mut prj, 1, id, &mut lib).unwrap();
    let s = &lib.get("Unit").unwrap().clip.symbols[0];
    assert_eq!((s.function, s.function_text.as_str()), (0, "Feed pump"));
}

#[test]
fn a_function_and_its_placement_go_back_together_in_a_shared_project() {
    use openecraft_core::collab::{merge, with_tied, Owned, Target};
    let base = project("sl_cb", PageKind::Schematic);
    let (schematic, feeder) = (Target::Page(1), Target::Page(2));
    let mut deleted = base.clone();
    deleted.pages[0].symbols.clear();
    let mut retagged = base.clone();
    retagged.pages[0].symbols[0].set_tag("-Q7");
    for mut mine in [deleted, retagged] {
        follow(&mut mine, &base);
        for held in [schematic, feeder] {
            let mut targets = with_tied(&base, &mine, &[held]);
            let back = merge(&base, &mine, &Owned::all_but(&mine, &targets));
            assert_eq!(back.pages, base.pages);
            targets.sort();
            assert_eq!(targets, [schematic, feeder]);
        }
    }
    // Its page deleted: a change of the project itself.
    let mut mine = base.clone();
    mine.pages.remove(0);
    follow(&mut mine, &base);
    assert!(with_tied(&base, &mine, &[feeder]).contains(&Target::Project));
    // Other edits stay apart.
    let mut mine = base.clone();
    mine.pages[0].symbols[0].function_text = "Other".into();
    mine.pages[1].description = "Other".into();
    assert_eq!(with_tied(&base, &mine, &[feeder]), [feeder]);
}

#[test]
fn a_function_on_a_released_page_is_placed_elsewhere() {
    let mut prj = project("sl_cb", PageKind::Schematic);
    prj.pages[1].symbols[0].function = 0;
    prj.pages[0].locked = true;
    assert_eq!(placements::link(&mut prj, PLACEMENT, FUNCTION), Ok(()));
}

/// -K1 with two coils and a contact on page 1, their connection points wired to each other.
fn two_coils() -> Project {
    let mut prj = project("sl_cb", PageKind::Schematic);
    let at = |id: u64, sym: &str, x: f32| SymbolInst { pos: p(x, 200.0), ..symbol(id, sym, "-K1") };
    prj.pages[0].symbols.extend([at(400, "coil", 100.0), at(401, "coil", 140.0), at(402, "no", 180.0)]);
    let coil = openecraft_core::symbols::builtin("coil").unwrap();
    let pin = |x: f32| coil.pin_world(0, p(x, 200.0), 0, false);
    prj.pages[0].wires.push(Wire { id: 500, a: pin(100.0), b: pin(140.0), ..Default::default() });
    prj
}

#[test]
fn a_device_with_a_chosen_main_function_has_no_finding_of_two() {
    let mut prj = two_coils();
    let twice = |prj: &Project| checked_analysis(prj).issues.iter().filter(|i| i.message().contains("-K1") && i.message().contains("main function placed")).count();
    assert_eq!(twice(&prj), 1);
    assert_eq!(openecraft_core::placement_ops::set_main(&mut prj, 401), Ok((401, vec![400])));
    assert_eq!(twice(&prj), 0);
}

#[test]
fn both_indexes_file_an_auxiliary_function_alike() {
    let mut prj = two_coils();
    openecraft_core::placement_ops::set_main(&mut prj, 401).unwrap();
    let idx = Index::build(&prj);
    let ids = |l: &[openecraft_core::index::Loc]| l.iter().map(|l| l.sym_id).collect::<Vec<_>>();
    assert_eq!((ids(&idx.devices["-K1"].mains), ids(&idx.devices["-K1"].auxs)), (vec![401], vec![400, 402]));
    assert_eq!(idx, IndexDb::default().build(&prj));
}

#[test]
fn nets_stay_the_same_after_the_main_role_moved() {
    let mut prj = two_coils();
    let before = Netlist::build(&prj, true);
    openecraft_core::placement_ops::set_main(&mut prj, 401).unwrap();
    let after = Netlist::build(&prj, true);
    assert!(after.pin_net == before.pin_net && after.wire_net == before.wire_net && after.unconnected == before.unconnected);
}

#[test]
fn an_auxiliary_coil_is_no_contact_in_the_contact_image() {
    let mut prj = two_coils();
    openecraft_core::placement_ops::set_main(&mut prj, 401).unwrap();
    let idx = Index::build(&prj);
    let rows = |id: u64| {
        let s = prj.pages[0].symbols.iter().find(|s| s.id == id).unwrap();
        let def = prj.symbol(&s.sym).unwrap();
        openecraft_core::render::contact_image(&prj, &idx, 0, &def, s).map(|image| image.rows.len())
    };
    assert_eq!((rows(401), rows(400)), (Some(1), None), "the contact alone, at the main function alone");
}

#[test]
fn placements_of_inactive_types_are_reported() {
    let mut prj = project("sl_cb", PageKind::Schematic);
    let found = |prj: &Project| checked_analysis(prj).issues.iter().filter(|i| i.message().contains("representation type")).map(|i| i.target).collect::<Vec<_>>();
    assert_eq!(found(&prj), []);
    properties::set(&mut prj, &Object::Project, openecraft_core::representation::ACTIVE_TYPES, "multi_line").unwrap();
    assert_eq!(found(&prj), [Some((1, PLACEMENT))]);
    // A cable symbol is no device.
    properties::set(&mut prj, &Object::Project, openecraft_core::representation::ACTIVE_TYPES, "single_line").unwrap();
    let s = &mut prj.pages[0].symbols[0];
    s.set_tag("-W1");
    s.values.insert("function.cable".into(), "-W1".into());
    assert_eq!(found(&prj), []);
}

#[test]
fn the_main_role_goes_back_whole_in_a_shared_project() {
    use openecraft_core::collab::{merge, with_tied, Owned, Target};
    let mut base = two_coils();
    let coil = base.pages[0].symbols.iter().position(|s| s.id == 401).unwrap();
    let coil = base.pages[0].symbols.remove(coil);
    base.pages[1].symbols.push(coil);
    let mut chosen = base.clone();
    openecraft_core::placement_ops::set_main(&mut chosen, 401).unwrap();
    // The main function deleted: the auxiliary one takes the role.
    let mut deleted = chosen.clone();
    deleted.pages[1].symbols.retain(|s| s.id != 401);
    follow(&mut deleted, &chosen);
    // The role given back: both flags change.
    let mut back = chosen.clone();
    openecraft_core::placement_ops::set_main(&mut back, 400).unwrap();
    for (from, to) in [(&chosen, &back), (&chosen, &deleted)] {
        for held in [Target::Page(1), Target::Page(2)] {
            let targets = with_tied(from, to, &[held]);
            assert_eq!(merge(from, to, &Owned::all_but(to, &targets)).pages, from.pages, "{held:?}");
        }
    }
    let mut other = chosen.clone();
    other.pages[0].symbols[0].function_text = "Other".into();
    assert_eq!(with_tied(&chosen, &other, &[Target::Page(2)]), [Target::Page(2)]);
}

#[test]
fn a_macro_update_keeps_an_auxiliary_function() {
    use openecraft_core::macro_boxes;
    use openecraft_core::macros::{from_selection, MacroLibrary};
    let mut prj = two_coils();
    openecraft_core::placement_ops::set_main(&mut prj, 401).unwrap();
    let m = from_selection(&prj.pages[0], &BTreeSet::from([400]), "Unit");
    macro_boxes::record(&mut prj, 0, &m, &Default::default(), &BTreeSet::from([400]));
    let mut newer = m.clone();
    newer.clip.symbols[0].function_text = "New".into();
    assert_eq!(macro_boxes::update(&mut prj, &MacroLibrary { macros: vec![newer] }).updated, 1);
    let coils: Vec<bool> = prj.pages[0].symbols.iter().filter(|s| s.sym == "coil").map(|s| s.auxiliary).collect();
    assert_eq!(coils.iter().filter(|a| !**a).count(), 1, "{coils:?}");
}

#[test]
fn a_symbol_moved_to_another_page_goes_back_whole_in_a_shared_project() {
    use openecraft_core::collab::{merge, with_tied, Owned, Target};
    let mut base = project("sl_cb", PageKind::Schematic);
    base.pages[1].symbols.clear();
    let mut mine = base.clone();
    openecraft_core::placement_ops::move_to(&mut mine, FUNCTION, 1, p(60.0, 60.0)).unwrap();
    for held in [Target::Page(1), Target::Page(2)] {
        let targets = with_tied(&base, &mine, &[held]);
        assert_eq!(merge(&base, &mine, &Owned::all_but(&mine, &targets)).pages, base.pages, "{held:?}");
    }
    // An id that an old file repeats ties no pages.
    let again = SymbolInst { pos: p(80.0, 80.0), ..base.pages[0].symbols[0].clone() };
    base.pages[1].symbols.push(again);
    let mut mine = base.clone();
    mine.pages[1].symbols.clear();
    assert_eq!(with_tied(&base, &mine, &[Target::Page(1)]), [Target::Page(1)]);
}

/// Page 50 named `name` with the text `text` of id FUNCTION.
fn page_with_text(name: &str, text: &str) -> Page {
    let mut page = Page::new(50, name, "", PageKind::Schematic);
    page.texts.push(TextItem { id: FUNCTION, text: text.into(), ..Default::default() });
    page
}

#[test]
fn the_kept_symbols_of_a_device_begin_with_the_chosen_main_function() {
    let mut prj = two_coils();
    openecraft_core::placement_ops::set_main(&mut prj, 401).unwrap();
    let values = || ["device.main_position", "device.main_reference", "device.main_function"].map(|key| properties::get(&prj, &Object::Device("-K1".into()), key));
    let plain = values();
    let kept = properties::keep_device_symbols(&prj);
    assert_eq!(values(), plain);
    drop(kept);
    prj.pages[0].symbols.retain(|s| s.id != 400);
    assert_eq!(properties::get(&prj, &Object::Device("-K1".into()), "device.main_position"), plain[0], "the place of the chosen one");
}

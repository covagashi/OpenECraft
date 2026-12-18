use super::*;
use crate::model::{Page, PageKind};
use crate::symbols;

/// A project with the function -Q1 (id 100, "Pump") on page 0 and its placement (id 200) on page 1.
fn project() -> Project {
    let mut prj = Project { pages: vec![Page::new(1, "1", "Schematic", PageKind::Schematic), Page::new(2, "2", "Single line", PageKind::Schematic)], ..Project::default() };
    prj.pages[0].symbols.push(symbol(100, "-Q1", 0, "Pump"));
    prj.pages[1].symbols.push(symbol(200, "-Q1", 100, ""));
    prj
}

fn symbol(id: u64, tag: &str, function: u64, text: &str) -> SymbolInst {
    let mut s = SymbolInst { id, sym: "coil".into(), function, function_text: text.into(), ..SymbolInst::default() };
    s.set_tag(tag);
    s
}

#[test]
fn a_placement_reads_its_function_and_a_function_itself() {
    let prj = project();
    let (f, s) = (&prj.pages[0].symbols[0], &prj.pages[1].symbols[0]);
    assert_eq!(prj.function_of(s).function_text, "Pump");
    assert_eq!(prj.function_place(s).map(|(page, f)| (page, f.id)), Some((0, 100)));
    assert_eq!((prj.function_of(f).id, prj.function_place(f)), (100, None));
    assert_eq!((prj.function_id(200), prj.function_id(100)), (Ok(100), Ok(100)));
}

#[test]
fn a_dangling_chained_or_retagged_link_resolves_to_the_symbol_itself() {
    for (name, function, tag) in [("missing", 999, "-Q1"), ("itself", 200, "-Q1"), ("a chain", 300, "-Q1"), ("another device", 100, "-Q2")] {
        let mut prj = project();
        prj.pages[0].symbols.push(symbol(300, "-Q1", 100, ""));
        prj.pages[1].symbols[0] = symbol(200, tag, function, "");
        let s = &prj.pages[1].symbols[0];
        assert_eq!(prj.function_of(s).id, 200, "{name}");
        assert!(prj.function_id(200).is_err(), "{name}: an edit has nowhere to go");
    }
}

#[test]
fn a_link_that_does_not_hold_says_why() {
    let fault = |prj: &Project| link_fault(prj, &prj.pages[1].symbols[0]);
    assert_eq!(fault(&project()), None);
    assert_eq!(link_fault(&project(), &project().pages[0].symbols[0]), None, "a function has no link");
    for (function, tag, expected) in [(999, "-Q1", Fault::Missing), (300, "-Q1", Fault::Chain), (100, "-Q2", Fault::Tag)] {
        let mut prj = project();
        prj.pages[0].symbols.push(symbol(300, "-Q1", 100, ""));
        prj.pages[1].symbols[0] = symbol(200, tag, function, "");
        assert_eq!(fault(&prj), Some(expected));
        assert_eq!(faults(&prj).into_iter().find(|f| f.1 == 200), Some((1, 200, expected)), "as the verification has it");
    }
}

#[test]
fn lookups_stay_right_after_symbols_and_pages_move() {
    let mut prj = project();
    let text = |prj: &Project| {
        let s = prj.pages.iter().flat_map(|p| &p.symbols).find(|s| s.id == 200).unwrap();
        prj.function_of(s).function_text.clone()
    };
    assert_eq!(text(&prj), "Pump");
    let before = prj.clone();
    prj.pages[0].symbols.insert(0, symbol(400, "-Q1", 0, "Other"));
    assert_eq!(text(&prj), "Pump", "another symbol took its place in the list");
    prj.pages.swap(0, 1);
    assert_eq!(text(&prj), "Pump", "its page moved");
    assert_eq!(text(&before), "Pump", "a clone with the old order shares the lookups");
    prj.pages[1].symbols.retain(|s| s.id != 100);
    assert_eq!(text(&prj), "", "the function is gone");
}

#[test]
fn a_placement_counts_as_an_overview() {
    let def = symbols::builtin("coil").unwrap();
    assert_eq!(symbol(1, "-Q1", 0, "").func(def), def.func);
    assert_ne!(def.func, Func::Overview);
    assert_eq!(symbol(1, "-Q1", 100, "").func(def), Func::Overview);
}

#[test]
fn a_project_without_placements_writes_no_function_key() {
    let json = |s: &SymbolInst| serde_json::to_value(s).unwrap();
    let prj = project();
    assert_eq!(json(&prj.pages[0].symbols[0]).get("function"), None);
    assert_eq!(json(&prj.pages[1].symbols[0])["function"], 100);
}

#[test]
fn the_link_survives_save_and_open_and_its_number_is_not_given_again() {
    let mut prj = project();
    prj.pages[1].symbols[0].function = 5_000;
    prj.next_id = 1;
    let mut back = Project::from_json(&prj.to_json()).unwrap();
    assert_eq!(back.pages[1].symbols[0].function, 5_000);
    assert!(back.new_id() > 5_000, "a new symbol must not become the function of a dangling link");
}

/// [`project`] with a breaker and its drawings: 200 on an overview page (2), 300 in single-line on page 3.
fn three_drawings() -> Project {
    let mut prj = project();
    prj.pages[1].kind = PageKind::Overview;
    prj.pages.push(Page::new(3, "3", "Feeder", PageKind::Schematic));
    prj.pages[2].symbols.push(symbol(300, "-Q1", 100, ""));
    for (page, sym) in [(0, "cb3"), (1, "cb3"), (2, "sl_cb")] {
        prj.pages[page].symbols[0].sym = sym.into();
    }
    prj
}

#[test]
fn the_heir_is_a_placement_that_may_be_the_main_function() {
    let before = three_drawings();
    assert_eq!(heir(&before, 100, "-Q1"), Some(300), "before the overview, which comes first");
    let mut prj = before.clone();
    prj.pages[0].symbols.clear();
    changes(&prj, &before).apply(&mut prj, &before);
    assert_eq!((prj.pages[1].symbols[0].function, prj.pages[2].symbols[0].function), (300, 0));
    assert_eq!(prj.pages[2].symbols[0].function_text, "Pump");
    prj.pages.remove(2);
    assert_eq!(heir(&prj, 300, "-Q1"), Some(200), "the overview where nothing else is left");
}

#[test]
fn an_exchange_moves_data_rows_and_keys_and_leaves_none_behind() {
    use crate::model::prop_value::PropValue;
    let mut prj = three_drawings();
    prj.pages[0].symbols[0].auxiliary = true;
    prj.property_rows.set(100, crate::model::properties::PropId(7), 0, Some(PropValue::Text("x".into())));
    prj.foreign_keys.put("erp", "4711", Some(100));
    exchange(&mut prj, 100, 300);
    let s = |page: usize| &prj.pages[page].symbols[0];
    assert_eq!((s(0).function, s(1).function, s(2).function), (300, 300, 0));
    assert_eq!((s(0).function_text.as_str(), s(2).function_text.as_str()), ("", "Pump"));
    assert!(!s(0).auxiliary && s(2).auxiliary);
    assert!(!prj.property_rows.has_object(100) && prj.property_rows.has_object(300));
    assert_eq!((prj.foreign_keys.foreign("erp", 100), prj.foreign_keys.foreign("erp", 300)), (None, Some("4711")));
    assert_eq!(faults(&prj), []);
}

#[test]
fn auxiliary_changes_main_functions_only() {
    let mut s = symbol(1, "-K1", 0, "");
    for (sym, main) in [("coil", true), ("no", false)] {
        let def = symbols::builtin(sym).unwrap();
        s.auxiliary = false;
        let before = s.func(def);
        assert_eq!(matches!(before, Func::Main { .. }), main, "{sym}");
        s.auxiliary = true;
        assert_eq!(s.func(def), if main { Func::Auxiliary } else { before }, "{sym}");
    }
    assert!(serde_json::to_string(&s).unwrap().contains("auxiliary"));
    s.auxiliary = false;
    assert!(!serde_json::to_string(&s).unwrap().contains("auxiliary"));
}

#[test]
fn a_property_of_a_function_is_read_without_a_search_for_its_placements() {
    use crate::properties::{get, keep_device_symbols, Object};
    let mut prj = Project { pages: vec![Page::new(1, "1", "", crate::model::PageKind::Schematic)], ..Default::default() };
    for id in 10..13 {
        prj.pages[0].symbols.push(SymbolInst { id, tag: "-K1".into(), function_text: format!("Text {id}"), ..Default::default() });
    }
    let _kept = keep_device_symbols(&prj);
    for id in 10..13 {
        assert_eq!(get(&prj, &Object::Function(id), "function.function_text"), format!("Text {id}"));
    }
    assert!(prj.places().is_empty(), "every entry is a search through the pages");
}

#[test]
fn the_main_function_of_a_device_is_on_a_page_of_an_analysed_type() {
    use crate::model::page_types::PageType;
    let mut prj = project();
    prj.pages[1].symbols[0] = symbol(200, "-Q1", 0, "");
    prj.page_types.push(PageType { key: "draft".into(), base: "schematic".into(), ..Default::default() });
    prj.page_types.push(PageType { key: "wired".into(), base: "overview".into(), analysed: true, ..Default::default() });
    assert_eq!(main_candidates(&prj, "-Q1"), [100, 200]);
    prj.pages[0].type_key = "draft".into();
    (prj.pages[1].kind, prj.pages[1].type_key) = (PageKind::Overview, "wired".into());
    assert_eq!(main_candidates(&prj, "-Q1"), [200]);
    assert!(may_be_main(&prj, 1, &prj.pages[1].symbols[0]));
    assert!(!can_be_placement(&prj, 1, "coil"), "a multi-line symbol there is a function");
    prj.pages[1].type_key.clear();
    assert!(!may_be_main(&prj, 1, &prj.pages[1].symbols[0]) && can_be_placement(&prj, 1, "coil"));
}

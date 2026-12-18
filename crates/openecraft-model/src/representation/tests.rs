use super::*;
use crate::model::{Page, SymbolInst};
use crate::properties::{self, Object};

/// The breaker -Q1 (id 100) on schematic page 1, its single-line placement (id 200) on page 2 and an empty page of each other kind.
fn project() -> Project {
    let page = |id: u64, kind: PageKind| Page::new(id, &id.to_string(), "", kind);
    let mut prj = Project { pages: vec![page(1, PageKind::Schematic), page(2, PageKind::Schematic), page(3, PageKind::Overview), page(4, PageKind::Graphic)], ..Project::default() };
    let symbol = |id: u64, sym: &str, function: u64| {
        let mut s = SymbolInst { id, sym: sym.into(), function, ..SymbolInst::default() };
        s.set_tag("-Q1");
        s
    };
    prj.pages[0].symbols.push(symbol(100, "cb3", 0));
    prj.pages[1].symbols.push(symbol(200, "sl_cb", 100));
    prj
}

#[test]
fn an_empty_setting_activates_every_type_and_an_unknown_key_is_refused() {
    let mut prj = project();
    assert!(TYPES.iter().all(|ty| is_active(&prj, ty)));
    let set = |prj: &mut Project, value: &str| properties::set(prj, &Object::Project, ACTIVE_TYPES, value);
    set(&mut prj, "multi_line, overview").unwrap();
    let active: Vec<&str> = TYPES.iter().filter(|ty| is_active(&prj, ty)).map(|ty| ty.key).collect();
    assert_eq!(active, ["multi_line", "overview"]);
    assert!(set(&mut prj, "multi_line, nothing").unwrap_err().contains("nothing"));
    for none in ["", " , "] {
        assert!(set(&mut prj, none).is_ok() && TYPES.iter().all(|ty| is_active(&prj, ty)));
    }
    // The levels of this computer too.
    let mut values = Default::default();
    assert!(crate::settings::set_in(&mut values, ACTIVE_TYPES, "multiline").unwrap_err().contains("multiline"));
    assert!(crate::settings::set_in(&mut values, ACTIVE_TYPES, "multi_line").is_ok());
}

#[test]
fn an_overview_symbol_on_a_schematic_page_is_an_overview() {
    let mut prj = project();
    // No built-in symbol is one; imported ones are.
    let mut own = crate::symlib::from_def(crate::symbols::builtin("sl_cb").unwrap(), &[]);
    let key = own.key.clone();
    own.single_line = false;
    prj.symbols.push(own);
    for (page, sym, key) in [(0, "cb3", "multi_line"), (0, "sl_cb", "single_line"), (2, "cb3", "overview"), (3, "cb3", "graphics")] {
        assert_eq!(symbol_type(&prj, page, sym).key, key, "{sym} on page {page}");
    }
    assert_eq!(symbol_type(&prj, 0, &key).key, "overview");
}

#[test]
fn a_place_is_refused_by_its_type() {
    let mut prj = project();
    let key = |r: Result<&RepresentationType, String>| r.map(|ty| ty.key);
    assert_eq!(key(check_place(&prj, 100, 2, "cb3", 0)), Ok("overview"));
    assert!(check_place(&prj, 100, 3, "cb3", 0).unwrap_err().contains("graphics"));
    assert!(check_place(&prj, 100, 0, "sl_cb", 0).unwrap_err().contains("single_line"), "a second one");
    assert_eq!(key(check_place(&prj, 100, 0, "sl_cb", 200)), Ok("single_line"), "the one that moves");
    assert!(check_place(&prj, 100, 2, "cb3", 100).unwrap_err().contains("place_function"), "the function itself would be lost");
    properties::set(&mut prj, &Object::Project, ACTIVE_TYPES, "multi_line").unwrap();
    assert!(check_place(&prj, 100, 2, "cb3", 0).unwrap_err().contains("not active"));
}

#[test]
fn a_function_may_stand_on_an_overview_page_of_an_analysed_type() {
    let mut prj = project();
    prj.page_types.push(crate::model::page_types::PageType { key: "wired".into(), base: "overview".into(), analysed: true, ..Default::default() });
    prj.pages[2].type_key = "wired".into();
    assert_eq!(symbol_type(&prj, 2, "cb3").key, "multi_line");
    assert_eq!(symbol_type(&prj, 2, "sl_cb").key, "single_line");
    assert_eq!(check_place(&prj, 100, 2, "cb3", 100).map(|ty| ty.key), Ok("multi_line"));
}

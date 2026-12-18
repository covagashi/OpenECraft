use super::*;
use crate::model::page_types::PageType;
use crate::model::{Page, PageKind};
use crate::panel::{Enclosure, PanelItem};
use crate::sample::demo_project;

#[test]
fn the_types_have_unique_keys_and_the_rules_of_domain_model() {
    let keys: std::collections::BTreeSet<_> = TYPES.iter().map(|t| t.key).collect();
    assert_eq!(keys.len(), TYPES.len());
    let overview = representation_type("overview").unwrap();
    assert!(!overview.main_allowed && overview.repeatable);
    assert!(!representation_type("graphics").unwrap().has_function);
    assert!(representation_type("multi_line").unwrap().analysed);
    assert_eq!(representation_type("panel_2d").unwrap().surface, Surface::LayoutSpace);
    assert!(representation_type("nothing").is_none());
}

#[test]
fn a_device_is_placed_on_a_schematic_page_as_a_single_line_symbol_on_an_overview_and_in_the_panel_layout() {
    let mut prj = demo_project();
    let multi = placements(&prj, "-M1");
    assert!(!multi.is_empty() && multi.iter().all(|p| p.ty.key == "multi_line"), "{multi:?}");
    let sym = |id: u64, key: &str| SymbolInst { id, sym: key.into(), tag: "-M1".into(), ..SymbolInst::default() };
    let mut page = Page::new(0, "SL", "", PageKind::Schematic);
    page.symbols.push(sym(9001, "sl_motor"));
    prj.pages.push(page);
    let mut page = Page::new(0, "OV", "", PageKind::Overview);
    page.symbols.push(sym(9002, "motor3"));
    prj.pages.push(page);
    prj.layout.enclosures.push(Enclosure { items: vec![PanelItem { id: 9003, tag: "-M1".into(), x: 10.0, y: 20.0, ..PanelItem::default() }, PanelItem { id: 9004, kind: ItemKind::Rail, tag: "-M1".into(), ..PanelItem::default() }], ..Enclosure::default() });
    let all = placements(&prj, "-M1");
    let n = prj.pages.len();
    let found: Vec<(&str, Container, u64)> = all[multi.len()..].iter().map(|p| (p.ty.key, p.container, p.id)).collect();
    assert_eq!(found, vec![("single_line", Container::Page(n - 2), 9001), ("overview", Container::Page(n - 1), 9002), ("panel_2d", Container::Enclosure(prj.layout.enclosures.len() - 1), 9003)]);
    assert_eq!((all.last().unwrap().x, all.last().unwrap().y), (10.0, 20.0));
    assert!(placements(&prj, "-NOPE").is_empty());
}

#[test]
fn an_overview_symbol_on_a_schematic_page_is_an_overview() {
    let mut prj = demo_project();
    // No built-in symbol outside the single-line and P&ID sets is one; those of imported libraries are.
    let mut own = crate::symlib::from_def(&prj.symbol("sl_cb").unwrap(), &prj.symbols);
    let key = own.key.clone();
    own.single_line = false;
    prj.symbols.push(own);
    prj.pages.push(Page::default());
    let page = prj.pages.len() - 1;
    for (sym, ty) in [("cb3", "multi_line"), ("sl_cb", "single_line"), (key.as_str(), "overview")] {
        assert_eq!(symbol_type(&prj, page, sym).key, ty, "{sym}");
    }
}

#[test]
fn a_placement_is_analysed_as_the_netlist_reads_it() {
    let mut prj = Project { pages: Vec::new(), ..Project::default() };
    prj.page_types.push(PageType { key: "draft".into(), base: "schematic".into(), ..PageType::default() });
    prj.page_types.push(PageType { key: "wired".into(), base: "overview".into(), analysed: true, ..PageType::default() });
    for (id, kind, page_type, sym, analysed) in [
        (1, PageKind::Schematic, "", "motor3", true),
        (2, PageKind::Schematic, "", "sl_motor", false),
        (3, PageKind::Schematic, "draft", "motor3", false),
        (4, PageKind::Overview, "", "motor3", false),
        (5, PageKind::Overview, "wired", "motor3", true),
    ] {
        let symbol = SymbolInst { id, sym: sym.into(), tag: "-M7".into(), ..SymbolInst::default() };
        let mut page = Page::new(id, &id.to_string(), "", kind);
        (page.type_key, page.symbols) = (page_type.into(), vec![symbol]);
        prj.pages.push(page);
        assert_eq!(placements(&prj, "-M7").last().map(|p| (p.id, p.analysed)), Some((id, analysed)));
    }
    // A further placement of the first one, on a page the netlist reads.
    let symbol = SymbolInst { id: 6, sym: "motor3".into(), tag: "-M7".into(), function: 1, ..SymbolInst::default() };
    let mut page = Page::new(6, "6", "", PageKind::Schematic);
    page.symbols = vec![symbol];
    prj.pages.push(page);
    assert_eq!(placements(&prj, "-M7").last().map(|p| (p.id, p.analysed)), Some((6, false)));
}

#[test]
fn what_has_no_tag_or_is_no_device_is_not_listed() {
    let mut prj = demo_project();
    prj.pages[0].symbols.push(SymbolInst { id: 9001, sym: "motor3".into(), ..SymbolInst::default() });
    prj.layout.enclosures.push(Enclosure { items: vec![PanelItem { id: 9002, kind: ItemKind::Rail, tag: "-M1".into(), ..PanelItem::default() }], ..Enclosure::default() });
    assert!(placements(&prj, "").is_empty());
    assert!(placements(&prj, "-M1").iter().all(|p| p.id != 9002));
}

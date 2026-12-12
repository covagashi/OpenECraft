use super::*;
use crate::model::{Page, SymbolInst};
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
    prj.pages.push(Page { name: "SL".into(), symbols: vec![sym(9001, "sl_motor")], ..Page::default() });
    prj.pages.push(Page { name: "OV".into(), kind: PageKind::Overview, symbols: vec![sym(9002, "motor3")], ..Page::default() });
    prj.layout.enclosures.push(Enclosure { items: vec![PanelItem { id: 9003, tag: "-M1".into(), x: 10.0, y: 20.0, ..PanelItem::default() }], ..Enclosure::default() });
    let all = placements(&prj, "-M1");
    let n = prj.pages.len();
    let found: Vec<(&str, Container, u64)> = all[multi.len()..].iter().map(|p| (p.ty.key, p.container, p.id)).collect();
    assert_eq!(found, vec![("single_line", Container::Page(n - 2), 9001), ("overview", Container::Page(n - 1), 9002), ("panel_2d", Container::Enclosure(prj.layout.enclosures.len() - 1), 9003)]);
    assert_eq!((all.last().unwrap().x, all.last().unwrap().y), (10.0, 20.0));
    assert!(placements(&prj, "-NOPE").is_empty());
}

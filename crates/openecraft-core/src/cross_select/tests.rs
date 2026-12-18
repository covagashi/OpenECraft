use super::*;
use crate::sample;

fn one(id: u64) -> BTreeSet<u64> {
    [id].into_iter().collect()
}

/// A placed device of the demo with a main function: its page and symbol, the item.
fn placed_main(prj: &Project, an: &Analysis) -> (usize, u64, (usize, u64)) {
    an.index
        .devices
        .values()
        .flat_map(|d| d.mains.iter())
        .find_map(|l| {
            let s = prj.pages[l.page].symbols.iter().find(|s| s.id == l.sym_id)?;
            let (ei, it) = panel::locate_symbol(prj, s)?;
            Some((l.page, s.id, (ei, it.id)))
        })
        .expect("the demo has a placed device")
}

#[test]
fn a_device_is_its_item_in_the_layout_and_back() {
    let prj = sample::demo_project();
    let an = Analysis::build(&prj);
    let (page, sym, item) = placed_main(&prj, &an);
    let pick = in_layout(&prj, &an, page, &one(sym));
    assert_eq!(pick.items, vec![item]);
    let found = in_schematic(&prj, &an, &LayoutPick { items: vec![item], ..Default::default() }, 0);
    assert_eq!(found.first(), Some(&(page, sym)), "the main function comes first");
    let tag = &prj.pages[page].symbols.iter().find(|s| s.id == sym).unwrap().tag;
    assert!(found.iter().all(|(pi, id)| prj.pages[*pi].symbols.iter().any(|s| s.id == *id && &s.tag == tag)));
}

#[test]
fn a_wire_is_the_wire_of_the_virtual_wiring_and_back() {
    let prj = sample::demo_project();
    let an = Analysis::build(&prj);
    let (c, key) = an
        .connections
        .iter()
        .find_map(|c| Some((c, routed_wire(&an, &ends(&prj, c)).filter(|_| !c.wires.is_empty())?)))
        .expect("the demo has a wired connection");
    let (page, wire) = c.wires[0];
    let pick = in_layout(&prj, &an, page, &one(wire));
    assert!(pick.wires.contains(&key));
    assert!(pick.items.is_empty());
    let found = in_schematic(&prj, &an, &LayoutPick { wires: vec![key], ..Default::default() }, 0);
    assert!(found.contains(&(page, wire)));
}

#[test]
fn a_cable_is_its_route_and_its_cores() {
    let mut prj = sample::demo_project();
    crate::testkit::with_cable(&mut prj);
    let an = Analysis::build(&prj);
    let cores: Vec<(usize, u64)> = prj.pages.iter().enumerate().flat_map(|(pi, p)| p.wires.iter().filter(|w| w.cable == "-W77").map(move |w| (pi, w.id))).collect();
    assert!(!cores.is_empty());
    let found = in_schematic(&prj, &an, &LayoutPick { cables: vec!["-W77".into()], ..Default::default() }, 0);
    assert!(cores.iter().all(|c| found.contains(c)));
    // A cable definition on a page names the cable.
    let id = prj.new_id();
    prj.pages[cores[0].0].cable_defs.push(crate::model::CableDef { id, cable: "-W77".into(), ..Default::default() });
    let an = Analysis::build(&prj);
    assert_eq!(in_layout(&prj, &an, cores[0].0, &one(id)).cables, vec!["-W77".to_string()]);
    assert_eq!(in_schematic(&prj, &an, &LayoutPick { cables: vec!["-W77".into()], ..Default::default() }, 0).first(), Some(&(cores[0].0, id)));
}

#[test]
fn a_deleted_device_has_no_counterpart() {
    let mut prj = sample::demo_project();
    let an = Analysis::build(&prj);
    let (page, sym, item) = placed_main(&prj, &an);
    // Gone from the layout: the symbol has nothing to select there.
    let e = &mut prj.layout.enclosures[item.0];
    panel::remove_items(e, &[item.1]);
    let an = Analysis::build(&prj);
    assert!(in_layout(&prj, &an, page, &one(sym)).items.is_empty());
    assert!(in_schematic(&prj, &an, &LayoutPick { items: vec![item], ..Default::default() }, 0).is_empty());
}

#[test]
fn the_current_page_is_kept_when_it_has_counterparts() {
    let found = [(3, 30), (1, 10), (3, 31), (1, 11)];
    assert_eq!(on_one_page(&found, 1), Some((1, vec![10, 11])));
    assert_eq!(on_one_page(&found, 5), Some((3, vec![30, 31])));
    assert_eq!(on_one_page(&[], 0), None);
}

/// The symbols with the tag `tag` on all pages.
fn with_tag(prj: &Project, tag: &str) -> usize {
    prj.pages.iter().flat_map(|p| &p.symbols).filter(|s| s.tag == tag).count()
}

fn items_with_tag(prj: &Project, tag: &str) -> usize {
    prj.layout.enclosures.iter().flat_map(|e| &e.items).filter(|it| it.tag == tag).count()
}

#[test]
fn a_device_deleted_completely_leaves_the_pages_the_layout_and_the_device_data() {
    let mut prj = sample::demo_project();
    let an = Analysis::build(&prj);
    let (page, sym, item) = placed_main(&prj, &an);
    let tag = prj.pages[page].symbols.iter().find(|s| s.id == sym).unwrap().tag.clone();
    let symbols = with_tag(&prj, &tag);
    assert!(prj.devices.contains_key(&tag));
    let done = delete_completely(&mut prj, &[item], &[]);
    assert_eq!(done, Deleted { items: 1, symbols, kept: 0 });
    assert_eq!(with_tag(&prj, &tag), 0);
    assert_eq!(items_with_tag(&prj, &tag), 0);
    assert!(!prj.devices.contains_key(&tag));
}

#[test]
fn a_function_on_a_page_deletes_its_whole_device() {
    let mut prj = sample::demo_project();
    let an = Analysis::build(&prj);
    let (page, sym, _) = placed_main(&prj, &an);
    let tag = prj.pages[page].symbols.iter().find(|s| s.id == sym).unwrap().tag.clone();
    let done = delete_completely(&mut prj, &[], &[(page, sym)]);
    assert!(done.items >= 1 && done.symbols >= 1);
    assert_eq!(with_tag(&prj, &tag) + items_with_tag(&prj, &tag), 0);
    // Gone already: nothing more to delete.
    assert_eq!(delete_device(&mut prj, &tag), Deleted::default());
}

#[test]
fn a_terminal_goes_alone() {
    let mut prj = sample::demo_project();
    let terminals: Vec<(usize, u64, String, String)> = prj
        .pages
        .iter()
        .enumerate()
        .flat_map(|(pi, p)| p.symbols.iter().map(move |s| (pi, s)))
        .filter(|(_, s)| prj.symbol(&s.sym).is_some_and(|d| d.func == Func::Terminal) && !s.tag.is_empty() && !s.label.is_empty())
        .map(|(pi, s)| (pi, s.id, s.tag.clone(), s.label.clone()))
        .collect();
    let (pi, sid, tag, label) = terminals.first().cloned().expect("the demo has terminals");
    let others = terminals.iter().filter(|t| t.2 == tag && t.3 != label).count();
    assert!(others > 0, "the strip has more terminals");
    // Its place in the layout.
    let id = prj.new_id();
    prj.layout.enclosures[0].items.push(panel::PanelItem { id, kind: ItemKind::Device, tag: tag.clone(), terminal: label.clone(), ..Default::default() });
    let done = delete_completely(&mut prj, &[], &[(pi, sid)]);
    assert_eq!(done.items, 1);
    assert!(prj.layout.enclosures[0].item(id).is_none());
    assert!(!prj.pages.iter().flat_map(|p| &p.symbols).any(|s| s.tag == tag && s.label == label));
    assert_eq!(prj.pages.iter().flat_map(|p| &p.symbols).filter(|s| s.tag == tag).count(), others, "the other terminals of the strip stay");
}

/// Two terminals of the strip -X1 placed one by one in the layout, the first drawn once
/// more on an overview page: (project, first terminal, its placement, its item, the item
/// of the second one).
fn terminal_drawn_twice() -> (Project, u64, u64, u64, u64) {
    let mut prj = sample::demo_project();
    for e in &mut prj.layout.enclosures {
        e.items.retain(|it| it.tag != "-X1");
    }
    let terminals: Vec<(u64, String)> = prj.pages.iter().flat_map(|p| &p.symbols).filter(|s| s.tag == "-X1" && s.sym == "term").map(|s| (s.id, s.label.clone())).collect();
    let items = [0, 1].map(|i| {
        let id = prj.new_id();
        prj.layout.enclosures[0].items.push(panel::PanelItem { id, kind: ItemKind::Device, tag: "-X1".into(), terminal: terminals[i].1.clone(), ..Default::default() });
        id
    });
    let page = overview_page(&mut prj);
    let placed = crate::placement_ops::place(&mut prj, terminals[0].0, page, "term", crate::geom::p(50.0, 50.0), 0, false).unwrap().id;
    (prj, terminals[0].0, placed, items[0], items[1])
}

/// A new overview page, the last one.
fn overview_page(prj: &mut Project) -> usize {
    let id = prj.new_id();
    prj.pages.push(crate::model::Page::new(id, "OV", "", crate::model::PageKind::Overview));
    prj.pages.len() - 1
}

#[test]
fn a_placement_of_a_terminal_is_where_its_terminal_is() {
    let (prj, terminal, placed, item, _) = terminal_drawn_twice();
    let an = Analysis::build(&prj);
    let overview = prj.pages.len() - 1;
    assert_eq!(in_layout(&prj, &an, overview, &one(placed)).items, vec![(0, item)]);
    let found = in_schematic(&prj, &an, &LayoutPick { items: vec![(0, item)], ..Default::default() }, overview);
    assert_eq!(found.iter().map(|f| f.1).collect::<Vec<_>>(), vec![terminal, placed]);
}

#[test]
fn a_placement_of_a_terminal_deletes_its_terminal_not_the_strip() {
    for in_layout in [true, false] {
        let (mut prj, terminal, placed, item, other) = terminal_drawn_twice();
        if !in_layout {
            prj.layout.enclosures[0].items.retain(|it| it.id != item && it.id != other);
        }
        let before = with_tag(&prj, "-X1");
        let page = prj.pages.len() - 1;
        let done = delete_completely(&mut prj, &[], &[(page, placed)]);
        assert_eq!(done, Deleted { items: in_layout.into(), symbols: 2, kept: 0 });
        assert_eq!(with_tag(&prj, "-X1"), before - 2, "the rest of the strip stays");
        assert!(prj.pages.iter().flat_map(|p| &p.symbols).all(|s| s.id != terminal && s.function != terminal), "no placement is left to take the terminal over");
        assert_eq!(prj.layout.enclosures[0].item(other).is_some(), in_layout);
        assert!(prj.devices.contains_key("-X1"));
    }
}

#[test]
fn a_placement_without_its_function_on_the_pages_is_deleted_alone() {
    for parked in [true, false] {
        let (mut prj, terminal, placed, item, _) = terminal_drawn_twice();
        let page = prj.pages.len() - 1;
        if parked {
            prj.model_options.options.push(crate::options::ModelOption { name: "A".into(), active: true, ..Default::default() });
            crate::options::assign(&mut prj, "A", &[terminal]).unwrap();
            crate::options::set_active(&mut prj, "A", false).unwrap();
        } else {
            prj.pages[page].symbols[0].function = u64::MAX;
        }
        let before = with_tag(&prj, "-X1");
        assert_eq!(delete_completely(&mut prj, &[], &[(page, placed)]), Deleted { items: 0, symbols: 1, kept: 0 });
        assert_eq!(with_tag(&prj, "-X1"), before - 1);
        assert!(prj.layout.enclosures[0].item(item).is_some());
    }
}

#[test]
fn pages_that_cannot_be_edited_keep_their_functions() {
    let mut prj = sample::demo_project();
    let an = Analysis::build(&prj);
    let (page, sym, item) = placed_main(&prj, &an);
    let tag = prj.pages[page].symbols.iter().find(|s| s.id == sym).unwrap().tag.clone();
    let on_page = prj.pages[page].symbols.iter().filter(|s| s.tag == tag).count();
    prj.pages[page].locked = true;
    let done = delete_completely(&mut prj, &[item], &[]);
    assert_eq!(done.kept, on_page);
    assert_eq!(with_tag(&prj, &tag), on_page);
    assert!(prj.devices.contains_key(&tag), "still used on the locked page");
}

#[test]
fn an_item_without_a_device_is_deleted_alone() {
    let mut prj = sample::demo_project();
    let (ei, id) = prj
        .layout
        .enclosures
        .iter()
        .enumerate()
        .find_map(|(ei, e)| e.items.iter().find(|it| it.kind != ItemKind::Device).map(|it| (ei, it.id)))
        .expect("the demo has a rail or a duct");
    let symbols: usize = prj.pages.iter().map(|p| p.symbols.len()).sum();
    assert_eq!(delete_completely(&mut prj, &[(ei, id)], &[]), Deleted { items: 1, symbols: 0, kept: 0 });
    assert_eq!(prj.pages.iter().map(|p| p.symbols.len()).sum::<usize>(), symbols);
}

#[test]
fn a_coil_selected_on_one_page_marks_its_contacts_on_another() {
    let prj = sample::demo_project();
    // A device with symbols on two pages (a contactor: its coil and its contacts).
    let (page, sym, other) = prj
        .pages
        .iter()
        .enumerate()
        .flat_map(|(pi, p)| p.symbols.iter().filter(|s| !s.tag.is_empty()).map(move |s| (pi, s)))
        .find_map(|(pi, s)| {
            let other = prj.pages.iter().position(|q| !std::ptr::eq(q, &prj.pages[pi]) && q.symbols.iter().any(|t| t.tag == s.tag))?;
            Some((pi, s.id, other))
        })
        .expect("the demo has a device on two pages");
    let tag = &prj.pages[page].symbols.iter().find(|s| s.id == sym).unwrap().tag;
    let marked = same_devices(&prj, page, &one(sym), other);
    let expected: BTreeSet<u64> = prj.pages[other].symbols.iter().filter(|s| &s.tag == tag).map(|s| s.id).collect();
    assert!(!marked.is_empty());
    assert_eq!(marked, expected);
    // Nothing selected, a page that is not there: nothing marked.
    assert!(same_devices(&prj, page, &BTreeSet::new(), other).is_empty());
    assert!(same_devices(&prj, page, &one(sym), prj.pages.len()).is_empty());
}

use openecraft_core::cross_select::probe::*;
use openecraft_integration::integration;
use openecraft_core::sample;

use openecraft_core::analysis::Analysis;
use openecraft_integration::integration::BomLine;
use openecraft_core::geom::p as at;
use openecraft_core::model::{Page, PageKind, Project};
use openecraft_core::placement_ops;
use openecraft_core::plc;
use std::collections::BTreeSet;

struct Views {
    prj: Project,
    an: Analysis,
    bom: Vec<BomLine>,
    points: Vec<plc::Point>,
}

fn views() -> Views {
    let prj = sample::demo_project();
    let an = openecraft_analysis::checked_analysis(&prj);
    let bom = integration::bom(&prj, &an);
    let points = plc::points(&prj, &an.netlist);
    Views { prj, an, bom, points }
}

impl Views {
    fn shown(&self, p: &Probe) -> Shown {
        self.shown_at(p, usize::MAX)
    }

    /// What the probe is with page `page` shown.
    fn shown_at(&self, p: &Probe, page: usize) -> Shown {
        p.shown(&self.prj, &self.an, page, &self.bom, &self.points)
    }

    /// A device that is in every view, with exact links: the first device of one line of
    /// the bill of materials, and the card of a PLC point.
    fn everywhere(&self) -> String {
        let mut tags: Vec<&String> = self.bom.iter().flat_map(|l| &l.devices).collect();
        tags.dedup();
        tags.into_iter()
            .find(|t| {
                let s = self.shown(&Probe { tag: Some((*t).clone()), ..Default::default() });
                !s.layout.items.is_empty()
                    && !s.schematic.is_empty()
                    && s.bom.iter().any(|&i| self.bom[i].devices.first() == Some(*t))
                    && self.points.iter().any(|p| &p.card == *t)
            })
            .expect("the demo has a device in every view")
            .clone()
    }

    /// The line of the bill of materials that starts with `tag`.
    fn bom_row(&self, tag: &str) -> usize {
        self.bom.iter().position(|l| l.devices.first().is_some_and(|d| d == tag)).unwrap()
    }

    /// A point on the card `tag`.
    fn plc_point(&self, tag: &str) -> &plc::Point {
        self.points.iter().find(|p| p.card == tag).unwrap()
    }

    /// The selection of the schematic of `tag`: its first symbol.
    fn on_page(&self, tag: &str) -> (usize, BTreeSet<u64>) {
        let s = self.shown(&Probe { tag: Some(tag.into()), ..Default::default() });
        (s.schematic[0].0, s.schematic.iter().take(1).map(|f| f.1).collect())
    }
}

fn probed(tag: &str) -> Probe {
    Probe { tag: Some(tag.into()), ..Default::default() }
}

/// Every view that is not `from` shows the device.
fn in_all(v: &Views, p: &Probe, tag: &str, skip: &str) {
    assert_eq!(p.tag.as_deref(), Some(tag), "probed from {skip}");
    let s = v.shown(p);
    if skip != "schematic" {
        assert!(s.schematic.iter().any(|&(pi, id)| v.prj.pages[pi].symbols.iter().any(|x| x.id == id && x.tag == tag)), "schematic from {skip}");
    }
    if skip != "3d" {
        assert!(!s.layout.items.is_empty(), "3D view from {skip}");
    }
    if skip != "bom" {
        assert!(s.bom.iter().all(|&i| v.bom[i].devices.iter().any(|d| d == tag)) && !s.bom.is_empty(), "bill of materials from {skip}");
    }
    if skip != "plc" {
        assert!(!s.plc.is_empty(), "PLC overview from {skip}");
    }
}

/// Every view as the source selects the device in all the others.
#[test]
fn a_device_selected_in_any_view_is_selected_in_the_others() {
    let v = views();
    let tag = v.everywhere();
    let shown = v.shown(&probed(&tag));

    let mut p = Probe::default();
    let (page, sel) = v.on_page(&tag);
    p.from_schematic(&v.prj, page, &sel);
    in_all(&v, &p, &tag, "schematic");

    let mut p = Probe::default();
    p.from_layout(&v.prj, &shown.layout);
    in_all(&v, &p, &tag, "3d");

    let mut p = Probe::default();
    p.from_bom(&v.prj, &v.bom, v.bom_row(&tag));
    in_all(&v, &p, &tag, "bom");
    assert!(v.shown(&p).bom.contains(&v.bom_row(&tag)));

    let mut p = Probe::default();
    let point = v.plc_point(&tag);
    p.from_plc(point);
    in_all(&v, &p, &tag, "plc");
    assert!(v.shown(&p).plc.contains(&(point.page, point.id, point.channel_index)));
}

#[test]
fn bom_and_plc() {
    let v = views();
    let tag = v.everywhere();
    let row = v.bom_row(&tag);
    let point = v.plc_point(&tag);
    let mut p = Probe::default();
    p.from_bom(&v.prj, &v.bom, row);
    assert!(v.shown(&p).plc.contains(&(point.page, point.id, point.channel_index)));
    let mut back = Probe::default();
    back.from_plc(point);
    assert_eq!(back.tag, Some(tag));
    assert!(v.shown(&back).bom.contains(&row));
}

#[test]
fn schematic_and_3d() {
    let v = views();
    let tag = v.everywhere();
    let (page, sel) = v.on_page(&tag);
    let mut p = Probe::default();
    p.from_schematic(&v.prj, page, &sel);
    let layout = v.shown(&p).layout;
    let mut back = Probe::default();
    back.from_layout(&v.prj, &layout);
    assert_eq!(back.tag, Some(tag));
    assert!(v.shown(&back).schematic.contains(&(page, *sel.iter().next().unwrap())));
}

#[test]
fn schematic_and_bom() {
    let v = views();
    let tag = v.everywhere();
    let (page, sel) = v.on_page(&tag);
    let mut p = Probe::default();
    p.from_schematic(&v.prj, page, &sel);
    let row = v.bom_row(&tag);
    assert!(v.shown(&p).bom.contains(&row));
    let mut back = Probe::default();
    back.from_bom(&v.prj, &v.bom, row);
    assert_eq!(back.tag, Some(tag));
    assert!(v.shown(&back).schematic.contains(&(page, *sel.iter().next().unwrap())));
}

#[test]
fn schematic_and_plc() {
    let v = views();
    let tag = v.everywhere();
    let point = v.plc_point(&tag);
    let (page, sel) = (point.page, BTreeSet::from([point.id]));
    let mut p = Probe::default();
    p.from_schematic(&v.prj, page, &sel);
    assert!(v.shown(&p).plc.contains(&(point.page, point.id, point.channel_index)));
    let mut back = Probe::default();
    back.from_plc(point);
    assert_eq!(back.tag, Some(tag));
    assert!(v.shown(&back).schematic.contains(&(page, *sel.iter().next().unwrap())));
}

#[test]
fn three_d_and_bom() {
    let v = views();
    let tag = v.everywhere();
    let layout = v.shown(&probed(&tag)).layout;
    let mut p = Probe::default();
    p.from_layout(&v.prj, &layout);
    let row = v.bom_row(&tag);
    assert!(v.shown(&p).bom.contains(&row));
    let mut back = Probe::default();
    back.from_bom(&v.prj, &v.bom, row);
    assert_eq!(back.tag, Some(tag));
    assert_eq!(v.shown(&back).layout, layout);
}

#[test]
fn three_d_and_plc() {
    let v = views();
    let tag = v.everywhere();
    let layout = v.shown(&probed(&tag)).layout;
    let mut p = Probe::default();
    p.from_layout(&v.prj, &layout);
    let point = v.plc_point(&tag);
    assert!(v.shown(&p).plc.contains(&(point.page, point.id, point.channel_index)));
    let mut back = Probe::default();
    back.from_plc(point);
    assert_eq!(back.tag, Some(tag));
    assert_eq!(v.shown(&back).layout, layout);
}

/// The demo with the function `function` drawn once more as `sym` on a new page of `kind`,
/// the last one: the views and the new symbol.
fn drawn_twice(function: u64, sym: &str, kind: PageKind) -> (Views, u64) {
    let mut prj = sample::demo_project();
    let id = prj.new_id();
    prj.pages.push(Page::new(id, "SL", "", kind));
    let page = prj.pages.len() - 1;
    let placed = placement_ops::place(&mut prj, function, page, sym, at(60.0, 60.0), 0, false).unwrap().id;
    (Views { bom: Vec::new(), points: Vec::new(), an: openecraft_analysis::checked_analysis(&prj), prj }.listed(), placed)
}

impl Views {
    /// With the bill of materials and the PLC points of its project.
    fn listed(mut self) -> Self {
        self.bom = integration::bom(&self.prj, &self.an);
        self.points = plc::points(&self.prj, &self.an.netlist);
        self
    }

    fn page_of(&self, id: u64) -> usize {
        self.prj.pages.iter().position(|p| p.symbols.iter().any(|s| s.id == id)).unwrap()
    }

    /// The probe of the symbol `id` selected on its page.
    fn select(&self, id: u64) -> Probe {
        let mut p = Probe::default();
        p.from_schematic(&self.prj, self.page_of(id), &BTreeSet::from([id]));
        p
    }

    /// The symbols marked on all pages.
    fn marked(&self, p: &Probe, device: bool) -> BTreeSet<u64> {
        (0..self.prj.pages.len()).flat_map(|i| p.on_page(&self.prj, i, device)).collect()
    }

    fn ids(&self, tag: &str) -> BTreeSet<u64> {
        self.prj.pages.iter().flat_map(|p| &p.symbols).filter(|s| s.tag == tag).map(|s| s.id).collect()
    }
}

/// The contactor -K1 with its coil drawn once more in single-line: the views, the coil and
/// the placement.
fn contactor() -> (Views, u64, u64) {
    let coil = views().an.index.devices["-K1"].mains[0].sym_id;
    let (v, placed) = drawn_twice(coil, "sl_contactor", PageKind::Schematic);
    (v, coil, placed)
}

#[test]
fn multi_line_and_single_line() {
    let (v, coil, placed) = contactor();
    let both = BTreeSet::from([coil, placed]);
    for id in [placed, coil] {
        let p = v.select(id);
        assert_eq!(p.function, Some(coil));
        assert_eq!(v.marked(&p, false), both, "no contact");
        assert_eq!(v.marked(&p, true), v.ids("-K1"), "the whole device");
    }
    // A contact is a function of its own.
    let contact = *v.ids("-K1").iter().find(|id| !both.contains(id)).unwrap();
    assert_eq!(v.marked(&v.select(contact), false), BTreeSet::from([contact]));
}

#[test]
fn single_line_and_layout() {
    let (v, coil, placed) = contactor();
    let p = v.select(placed);
    let items = v.shown(&p).layout.items;
    assert_eq!(items.len(), 1);
    assert_eq!(p.on_layout(&v.prj, false), BTreeSet::from([items[0].1]));
    let pick = openecraft_core::cross_select::LayoutPick { items, ..Default::default() };
    let mut back = Probe::default();
    back.from_layout(&v.prj, &pick);
    assert_eq!(back, p);
    let both = vec![(v.page_of(coil), coil), (v.page_of(placed), placed)];
    for page in [usize::MAX, v.page_of(coil), v.page_of(placed)] {
        assert_eq!(v.shown_at(&back, page).schematic, both, "the function first, no contact");
        assert_eq!(openecraft_core::cross_select::in_schematic(&v.prj, &v.an, &pick, page), both);
    }
}

#[test]
fn a_page_with_the_rest_of_the_device_alone_is_kept() {
    let (v, coil, placed) = contactor();
    let contacts = (0..v.prj.pages.len()).filter(|i| ![v.page_of(coil), v.page_of(placed)].contains(i)).find(|i| !v.select(coil).on_page(&v.prj, *i, true).is_empty()).expect("a page with contacts alone");
    let found = v.shown_at(&v.select(placed), contacts).schematic;
    let (page, ids) = openecraft_core::cross_select::on_one_page(&found, contacts).unwrap();
    assert_eq!((page, ids.into_iter().collect()), (contacts, v.select(coil).on_page(&v.prj, contacts, true)));
}

#[test]
fn single_line_and_bom() {
    let (v, coil, placed) = contactor();
    let row = v.bom_row("-K1");
    assert!(v.shown(&v.select(placed)).bom.contains(&row));
    let mut back = Probe::default();
    back.from_bom(&v.prj, &v.bom, row);
    assert_eq!(back.function, Some(coil));
    assert_eq!(v.shown(&back).schematic.iter().map(|f| f.1).collect::<Vec<_>>(), vec![coil, placed]);
}

#[test]
fn overview_and_plc() {
    let first = views();
    let point = first.plc_point(&first.everywhere()).clone();
    let sym = first.prj.pages[point.page].symbols[point.sym].sym.clone();
    let (v, placed) = drawn_twice(point.id, &sym, PageKind::Overview);
    let p = v.select(placed);
    let rows = v.shown(&p).plc;
    assert!(!rows.is_empty() && rows.iter().all(|r| r.1 == point.id), "{rows:?}");
    assert!(v.points.iter().any(|x| x.card == point.card && x.id != point.id), "the card has more points");
    let mut back = Probe::default();
    back.from_plc(&point);
    assert_eq!(back, p);
    assert_eq!(v.shown(&back).schematic.iter().map(|f| f.1).collect::<Vec<_>>(), vec![point.id, placed]);
}

#[test]
fn a_channel_drawn_by_two_symbols_marks_its_row_from_both() {
    let mut v = views();
    let card = v.everywhere();
    let ids: Vec<(usize, u64)> = v.points.iter().filter(|p| p.card == card && p.channel_index.is_some()).map(|p| (p.page, p.id)).collect();
    // The demo has cards of single points; a module with channels is drawn twice here.
    assert!(ids.is_empty());
    let def = openecraft_core::symlib::UserSymbol {
        key: "user:io2".into(),
        func: openecraft_core::symbols::Func::Plc,
        plc_channels: (0..2).map(|i| openecraft_core::symbols::PlcChannelDef { key: format!("c{i}"), index: i as u16, input: Some(true), data_type: "Bool".into(), designation: i.to_string(), pins: vec![i], signal_pin: Some(i), ..Default::default() }).collect(),
        pins: (0..2).map(|i| openecraft_core::symlib::UserPin { pos: at(0.0, i as f32 * 5.0), label: format!("{}", i + 1), internal: false }).collect(),
        ..Default::default()
    };
    v.prj.symbols.push(def);
    let page = v.prj.pages.iter().position(|pg| v.prj.analysed(pg)).unwrap();
    let binding = |group: &str, primary| openecraft_core::model::plc_hw::ChannelBinding { group: group.into(), primary, ..Default::default() };
    let mut symbol = |groups: [&str; 2], primary| {
        let id = v.prj.new_id();
        let mut s = openecraft_core::model::SymbolInst { id, sym: "user:io2".into(), pos: at(30.0, 30.0), pins: vec!["1".into(), "2".into()], ..Default::default() };
        s.set_tag("-A77");
        s.plc_bindings = groups.iter().enumerate().map(|(i, g)| (i, binding(g, primary))).collect();
        v.prj.pages[page].symbols.push(s);
        id
    };
    // One channel in common.
    let (primary, second) = (symbol(["a", "b"], true), symbol(["b", "c"], false));
    v.an = openecraft_analysis::checked_analysis(&v.prj);
    let v = v.listed();
    assert_eq!(v.points.iter().filter(|p| p.card == "-A77").count(), 3);
    let rows = |id: u64| v.shown(&v.select(id)).plc.into_iter().map(|r| (r.1, r.2)).collect::<BTreeSet<_>>();
    assert_eq!(rows(primary), BTreeSet::from([(primary, Some(0)), (primary, Some(1))]));
    assert_eq!(rows(second), BTreeSet::from([(primary, Some(1)), (second, Some(1))]));
}

#[test]
fn the_probe_follows_a_function_taken_over() {
    let mut prj = sample::demo_project();
    for name in ["SL", "ML"] {
        let id = prj.new_id();
        prj.pages.push(Page::new(id, name, "", PageKind::Schematic));
    }
    let (sl, ml, id) = (prj.pages.len() - 2, prj.pages.len() - 1, prj.new_id());
    let mut s = openecraft_core::model::SymbolInst { id, sym: "sl_cb".into(), pos: at(60.0, 60.0), pins: vec!["1".into(), "2".into()], ..Default::default() };
    s.set_tag("-Q77");
    prj.pages[sl].symbols.push(s);
    let mut p = Probe::default();
    p.from_schematic(&prj, sl, &BTreeSet::from([id]));
    assert_eq!(p.function, Some(id));
    let placed = placement_ops::place(&mut prj, id, ml, "cb3", at(60.0, 60.0), 0, false).unwrap();
    assert_eq!(placed.moved_from, Some(id));
    assert_eq!([sl, ml].map(|page| p.on_page(&prj, page, false)), [BTreeSet::from([id]), BTreeSet::from([placed.id])]);
}

#[test]
fn a_placement_whose_link_does_not_hold_marks_itself() {
    let (mut v, _, placed) = contactor();
    let page = v.page_of(placed);
    v.prj.pages[page].symbols.iter_mut().find(|s| s.id == placed).unwrap().function = u64::MAX;
    assert_eq!(v.marked(&v.select(placed), false), BTreeSet::from([placed]));
}

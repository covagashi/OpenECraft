#![allow(unused_imports)]
use openecraft_core::wirenum::*;
// uses of the module
use openecraft_core::model::*;

use openecraft_core::netlist::{Net, Netlist, PinRef};

use std::borrow::Cow;

use std::collections::{HashMap, HashSet};
use openecraft_core::sample::demo_project;
use openecraft_core::symbols::{Func};

fn nets(prj: &Project) -> (Netlist, Netlist) {
    (Netlist::build(prj, false), Netlist::build(prj, true))
}

fn numbered(open: &Netlist) -> Vec<&Net> {
    open.nets.iter().filter(|n| !n.wires.is_empty() && !n.pins.is_empty()).collect()
}

/// Number of the connection at a pin of the first symbol matching `pred`.
fn number_at(prj: &Project, pred: impl Fn(&SymbolInst) -> bool, pin: usize) -> String {
    let open = Netlist::build(prj, false);
    let s = prj.pages.iter().flat_map(|p| p.symbols.iter()).find(|s| pred(s)).expect("symbol");
    number_of(prj, &open.nets[open.pin_net[&(s.id, pin)]])
}

fn is_terminal(s: &SymbolInst, label: &str) -> bool {
    openecraft_core::symbols::builtin(&s.sym).map(|d| d.func) == Some(Func::Terminal) && s.label == label
}

#[test]
fn sequential_numbers_are_unique_per_connection() {
    let mut prj = demo_project();
    let (open, bridged) = nets(&prj);
    let n = renumber(&mut prj, &open, &bridged, false);
    assert_eq!(n, numbered(&open).len());
    let mut seen = HashSet::new();
    for net in numbered(&open) {
        let numbers = numbers_of(&prj, net);
        assert_eq!(numbers.len(), 1, "one number for all wires of a connection");
        assert!(seen.insert(numbers[0].clone()), "{} used twice", numbers[0]);
    }
    assert!(seen.contains("1"));
    // Both sides of a terminal are separate connections.
    let top = number_at(&prj, |s| is_terminal(s, "1"), 0);
    let bottom = number_at(&prj, |s| is_terminal(s, "1"), 1);
    assert!(!top.is_empty() && top != bottom);
}

#[test]
fn page_column_and_potential_schemes() {
    let mut prj = demo_project();
    let (open, bridged) = nets(&prj);
    prj.wire_numbering.scheme = NumberScheme::PageColumn;
    renumber(&mut prj, &open, &bridged, false);
    let first = number_at(&prj, |s| s.tag == "-Q1", 0);
    assert!(first.starts_with("2.") && first.ends_with(".1"), "{first}");

    prj.wire_numbering = WireNumbering { scheme: NumberScheme::Potential, prefix: "W".into(), start: 100, ..Default::default() };
    renumber(&mut prj, &open, &bridged, false);
    // -Q1 is fed from the L1 rail; the motor side of the terminal is not a named potential.
    assert_eq!(number_at(&prj, |s| s.tag == "-Q1", 0), "L1");
    assert!(number_at(&prj, |s| is_terminal(s, "1"), 1).starts_with('W'));
}

#[test]
fn manual_numbers_are_kept_unless_overwritten() {
    let mut prj = demo_project();
    let (open, bridged) = nets(&prj);
    let target = &open.nets[open.pin_net[&(prj.pages[1].symbols.iter().find(|s| s.tag == "-M1").unwrap().id, 0)]];
    set(&mut prj, target, "MOTOR-U", true);
    renumber(&mut prj, &open, &bridged, false);
    assert_eq!(number_of(&prj, target), "MOTOR-U");
    let points = |prj: &Project| prj.pages.iter().flat_map(|p| &p.conn_defs).cloned().collect::<Vec<_>>();
    let automatic = points(&prj).iter().filter(|c| !c.number.is_empty() && !c.fixes_number()).count();
    assert!(points(&prj).iter().all(|c| c.hidden), "numbers on points placed for them");
    assert_eq!(clear(&mut prj, false), automatic);
    assert_eq!(number_of(&prj, target), "MOTOR-U");
    renumber(&mut prj, &open, &bridged, true);
    assert_ne!(number_of(&prj, target), "MOTOR-U");
    assert!(clear(&mut prj, true) > 0);
    assert!(points(&prj).is_empty(), "they go with their numbers");
}

/// Regression (plan 2.20 PR 4): a number set by hand that an older file kept on every wire of a
/// connection is kept on one point after numbering; on a released page nothing changes.
#[test]
fn a_fixed_number_of_an_older_file_collapses_onto_one_point() {
    let mut prj = demo_project();
    let (open, bridged) = nets(&prj);
    let net = units(&prj, &open).into_iter().find(|n| n.wires.len() > 1 && !n.pins.is_empty() && n.wires.iter().all(|w| w.0 == n.wires[0].0)).expect("a connection of several wires").into_owned();
    let pi = net.wires[0].0;
    // As an older file: no points of its own, a number on every wire.
    prj.pages[pi].conn_defs.retain(|c| !net.wires.iter().any(|w| w.1 == c.line));
    for &(_, line) in &net.wires {
        let (id, w) = (prj.new_id(), prj.pages[pi].wires.iter().find(|w| w.id == line).unwrap().clone());
        prj.pages[pi].conn_defs.push(ConnDef { id, pos: w.point_at(0.5), line, t: 0.5, hidden: true, fixed: true, number: "X9".into(), ..Default::default() });
    }
    let on_net = |prj: &Project| prj.pages[pi].conn_defs.iter().filter(|c| net.wires.iter().any(|w| w.1 == c.line)).map(|c| (c.number.clone(), c.fixed)).collect::<Vec<_>>();
    prj.pages[pi].locked = true;
    renumber(&mut prj, &open, &bridged, false);
    assert_eq!(on_net(&prj).len(), net.wires.len(), "a released page keeps them");
    prj.pages[pi].locked = false;
    renumber(&mut prj, &open, &bridged, false);
    assert_eq!(on_net(&prj), [("X9".to_string(), true)]);
    assert_eq!(number_of(&prj, &net), "X9");
}

#[test]
fn numbers_are_labelled_on_the_longest_wire() {
    let prj = demo_project();
    let open = Netlist::build(&prj, false);
    let net = numbered(&open).into_iter().find(|n| n.wires.len() > 1).unwrap();
    let pi = net.wires[0].0;
    let w = label_wire(&prj.pages[pi], pi, net).unwrap();
    let len = |w: &Wire| (w.b - w.a).len();
    assert!(net.wires.iter().filter(|x| x.0 == pi).all(|(_, id)| len(prj.pages[pi].wires.iter().find(|x| x.id == *id).unwrap()) <= len(w)));
}

#[test]
fn format_digits_step_and_skipped_kinds() {
    use openecraft_core::model::potentials::PotentialKind;
    let mut prj = demo_project();
    let (open, bridged) = nets(&prj);
    prj.wire_numbering = WireNumbering { scheme: NumberScheme::Format, format: "{page}-{n}".into(), digits: 3, step: 10, start: 10, ..Default::default() };
    renumber(&mut prj, &open, &bridged, false);
    let page2: Vec<String> = numbered(&open).iter().map(|n| number_of(&prj, n)).filter(|n| n.starts_with("2-")).collect();
    assert!(page2.contains(&"2-010".to_string()) && page2.contains(&"2-020".to_string()), "{page2:?}");
    assert!(page2.iter().all(|n| n.len() == 5), "{page2:?}");

    // Without {n} the connections with the same text share the number.
    prj.wire_numbering.format = "{potential}".into();
    prj.wire_numbering.prefix = "P".into();
    renumber(&mut prj, &open, &bridged, false);
    assert_eq!(number_at(&prj, |s| s.tag == "-Q1", 0), "PL1");

    // Connections of PE potentials get no number.
    prj.potentials.push(openecraft_core::model::potentials::PotentialDef { name: "PE".into(), kind: PotentialKind::Pe, ..Default::default() });
    prj.wire_numbering = WireNumbering { skip_kinds: vec![PotentialKind::Pe], ..Default::default() };
    renumber(&mut prj, &open, &bridged, false);
    let mut pe = 0;
    for net in numbered(&open) {
        if potential_of(&prj, net, &bridged).is_some_and(|p| p.named && p.name == "PE") {
            pe += 1;
            assert_eq!(number_of(&prj, net), "", "PE connection numbered");
        }
    }
    assert!(pe > 0, "the demo project has PE connections");
    assert_eq!(kind_code(PotentialKind::Pe), "PE");
}

/// -K1:A1 looped over -K2:A1 to -K3:A1, with -K4:A1 on a T-junction of the first
/// wire.
fn looped() -> Project {
    use openecraft_core::geom::p;
    let mut prj = Project::default();
    let page = &mut prj.pages[0];
    for (id, x, tag) in [(1, 100.0, "-K1"), (2, 200.0, "-K2"), (3, 300.0, "-K3"), (4, 150.0, "-K4")] {
        let def = openecraft_core::symbols::builtin("coil").unwrap();
        let pins = def.pins.iter().map(|x| x.label.to_string()).collect();
        page.symbols.push(SymbolInst { id, sym: "coil".into(), pos: p(x, 100.0), tag: tag.into(), pins, ..Default::default() });
    }
    for (id, a, b) in [(20, (100.0, 96.0), (100.0, 80.0)), (21, (100.0, 80.0), (200.0, 80.0)), (22, (200.0, 80.0), (200.0, 96.0)), (23, (200.0, 96.0), (300.0, 96.0)), (24, (150.0, 80.0), (150.0, 96.0))] {
        page.wires.push(Wire { id, a: p(a.0, a.1), b: p(b.0, b.1), ..Default::default() });
    }
    prj
}

fn wire_number(prj: &Project, id: u64) -> String {
    wire_numbers(prj, &Netlist::build(prj, false), None).get(&id).cloned().unwrap_or_default()
}

#[test]
fn numbered_per_wire_a_looped_connection_gets_a_number_per_wire() {
    let mut prj = looped();
    let (open, bridged) = nets(&prj);
    assert_eq!(numbered(&open).len(), 1);
    assert_eq!(renumber(&mut prj, &open, &bridged, false), 1);
    assert!((20..=24).all(|id| wire_number(&prj, id) == "1"));

    prj.wire_numbering.per = NumberPer::Wire;
    let parts = split(&prj, &open.nets[0]);
    assert_eq!(parts.len(), 2, "split at -K2, not at the corners or the T-junction");
    let tags = |n: &Net| {
        let mut v: Vec<String> = n.pins.iter().map(|p| prj.pages[0].symbols[p.sym].tag.clone()).collect();
        v.sort();
        v
    };
    assert_eq!(tags(&parts[0]), ["-K1", "-K2", "-K4"]);
    assert_eq!(tags(&parts[1]), ["-K2", "-K3"]);
    assert_eq!(units(&prj, &open).iter().filter(|u| !u.wires.is_empty()).count(), 2);
    assert_eq!(unit_of_wire(&prj, &open, 23).unwrap().wires, vec![(0, 23)]);

    assert_eq!(renumber(&mut prj, &open, &bridged, false), 2);
    assert!([20, 21, 22, 24].iter().all(|&id| wire_number(&prj, id) == "1"));
    assert_eq!(wire_number(&prj, 23), "2");
    // The wire list takes the number of the wire between its connection points.
    for c in openecraft_core::netlist::connections(&prj, &bridged, &open) {
        let ends = (prj.pages[0].symbols[c.a.sym].tag.as_str(), prj.pages[0].symbols[c.b.sym].tag.as_str());
        assert_eq!(c.number, if ends == ("-K2", "-K3") { "2" } else { "1" }, "{ends:?}");
    }
}

#[test]
fn numbered_per_wire_a_wire_over_an_interruption_point_keeps_one_number() {
    use openecraft_core::geom::p;
    let mut prj = looped();
    prj.wire_numbering.per = NumberPer::Wire;
    let mut second = prj.pages[0].clone();
    second.id = 2;
    second.name = "2".into();
    prj.pages.push(second);
    // -K3 is reached over interruption points: the end of the wire from -K2 on page 1
    // and the start of the wire to -K3 on page 2.
    for (page, sym, x) in [(0, 30, 250.0), (1, 31, 250.0)] {
        let def = openecraft_core::symbols::builtin("intr").unwrap();
        let pins = def.pins.iter().map(|x| x.label.to_string()).collect();
        let at = p(x, 96.0) - def.pins[0].pos;
        prj.pages[page].symbols.push(SymbolInst { id: sym, sym: "intr".into(), pos: at, label: "X".into(), pins, ..Default::default() });
    }
    prj.pages[0].wires.iter_mut().find(|w| w.id == 23).unwrap().b = p(250.0, 96.0);
    prj.pages[0].symbols.retain(|s| s.tag != "-K3");
    let page2 = &mut prj.pages[1];
    page2.symbols.retain(|s| s.tag == "-K3" || s.id == 31);
    page2.symbols.iter_mut().find(|s| s.tag == "-K3").unwrap().id = 33;
    page2.wires = vec![Wire { id: 40, a: p(250.0, 96.0), b: p(300.0, 96.0), ..Default::default() }];
    let (open, bridged) = nets(&prj);
    let net = open.net_of_wire(40).unwrap();
    assert_eq!(open.net_of_wire(23).map(|n| n.wires.len()), Some(net.wires.len()));
    let parts = units_of(&prj, net);
    assert_eq!(parts.len(), 2, "{parts:?}");
    renumber(&mut prj, &open, &bridged, false);
    assert_eq!(wire_number(&prj, 23), wire_number(&prj, 40));
    assert_ne!(wire_number(&prj, 23), wire_number(&prj, 20));
}

#[test]
fn wire_numbers_by_column_follow_the_column_numbering_of_the_frame() {
    use openecraft_core::frame::{self, ColumnNumbering};
    let mut prj = demo_project();
    // A schematic page in front whose columns the later pages count on from.
    let id = prj.new_id();
    prj.pages.insert(0, Page::new(id, "0", "", PageKind::Schematic));
    let (open, bridged) = nets(&prj);
    let page = prj.pages.iter().position(|p| p.symbols.iter().any(|s| s.tag == "-Q1")).unwrap();
    let numbers = |prj: &mut Project, scheme: NumberScheme, format: &str| {
        prj.wire_numbering = WireNumbering { scheme, format: format.into(), ..Default::default() };
        renumber(prj, &open, &bridged, false);
        number_at(prj, |s| s.tag == "-Q1", 0)
    };
    let per_page = numbers(&mut prj, NumberScheme::PageColumn, "");
    let column: usize = per_page.split('.').nth(1).unwrap().parse().unwrap();
    let mut continued = frame::project_default(&prj);
    continued.name = "Paths".into();
    continued.column_numbering = ColumnNumbering::Project;
    frame::set(&mut prj, continued).unwrap();
    prj.forms.default_frame = "Paths".into();
    let offset = frame::column_offset(&prj, page, ColumnNumbering::Project);
    assert!(offset > 0, "earlier pages have columns");
    let name = prj.pages[page].name.clone();
    assert_eq!(numbers(&mut prj, NumberScheme::PageColumn, ""), format!("{name}.{}.1", column + offset));
    assert_eq!(numbers(&mut prj, NumberScheme::Format, "{page}.{column}"), format!("{name}.{}", column + offset));
}

#[test]
fn per_wire_split_skips_pins_of_symbols_removed_since_the_netlist_was_built() {
    let mut prj = Project::new_default();
    let mut page = Page::default();
    page.kind = PageKind::Schematic;
    prj.pages.push(page);
    let mut add = |key: &str, x: f32, y: f32, tag: &str| {
        let def = prj.symbol(key).unwrap();
        let id = prj.new_id();
        prj.pages[0].symbols.push(SymbolInst {
            id, sym: key.into(), pos: openecraft_core::geom::p(x, y), tag: tag.into(),
            pins: def.pins.iter().map(|pin| pin.label.to_string()).collect(),
            ..Default::default()
        });
        id
    };
    let first = add("pot_pe", 40.0, 40.0, "");
    add("cb3", 80.0, 80.0, "-Q1");
    add("pot_pe", 80.0, 40.0, "");
    let pin4 = prj.symbol("cb3").unwrap().pin_world(4, openecraft_core::geom::p(80.0, 80.0), 0, false);
    let wid = prj.new_id();
    prj.pages[0].wires.push(Wire {
        id: wid, a: pin4, b: openecraft_core::geom::p(pin4.x, pin4.y + 20.0), ..Default::default()
    });
    prj.wire_numbering.per = NumberPer::Wire;
    let open = Netlist::build(&prj, false);

    prj.pages[0].symbols.retain(|s| s.id != first);
    let parts = units(&prj, &open);
    assert!(parts.iter().any(|n| n.wires.contains(&(0, wid))));
}

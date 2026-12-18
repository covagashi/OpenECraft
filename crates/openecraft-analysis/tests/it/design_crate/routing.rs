#![allow(unused_imports)]
use openecraft_core::routing::*;
// uses of the module
use openecraft_core::cabledef;
use openecraft_core::conndef;
use openecraft_core::geom::{dist_to_segment, on_segment_interior, p, P, R, GRID};
use openecraft_core::ops;
use openecraft_core::symlib::Symbols;
use openecraft_core::symbols::Func;
use openecraft_core::model::*;
use std::cmp::Reverse;
use std::collections::{BTreeSet, BinaryHeap, HashMap};

/// A three pole main contact with a wire up from each upper and down from each lower
/// connection point.
fn contact_with_wires() -> (Project, u64) {
    let mut prj = Project::default();
    let id = sym(&mut prj, "main3", p(100.0, 100.0));
    let symbols = prj.symbol_table();
    for q in symbol_pins(&prj, &symbols, id) {
        let wid = prj.new_id();
        let far = p(q.x, if q.y < 100.0 { q.y - 16.0 } else { q.y + 16.0 });
        prj.pages[0].wires.push(Wire { id: wid, a: far, b: q, ..Default::default() });
    }
    (prj, id)
}

fn symbol_pins(prj: &Project, symbols: &Symbols, id: u64) -> Vec<P> {
    let s = prj.pages[0].symbols.iter().find(|s| s.id == id).unwrap();
    let def = symbols.get(&s.sym).unwrap();
    (0..def.pins.len()).map(|i| def.pin_world(i, s.pos, s.rot, s.mirror)).collect()
}

fn all_attached(prj: &Project, id: u64) -> bool {
    symbol_pins(prj, &prj.symbol_table(), id).iter().all(|q| prj.pages[0].wires.iter().any(|w| w.a.same(*q) || w.b.same(*q)))
}

#[test]
fn mirroring_a_symbol_takes_its_wires_along() {
    let (mut prj, id) = contact_with_wires();
    let before = symbol_pins(&prj, &prj.symbol_table(), id);
    mirror(&mut prj, 0, &BTreeSet::from([id]));
    assert_ne!(symbol_pins(&prj, &prj.symbol_table(), id), before, "the connection points moved");
    assert!(all_attached(&prj, id), "{:?}", prj.pages[0].wires);
    assert!(square(&prj), "{:?}", prj.pages[0].wires);
    mirror(&mut prj, 0, &BTreeSet::from([id]));
    assert!(all_attached(&prj, id), "{:?}", prj.pages[0].wires);
}

#[test]
fn wires_stay_where_a_mirrored_symbol_keeps_its_connection_points() {
    use openecraft_core::symlib::{UserPin, UserSymbol};
    let mut prj = Project::default();
    let pin = |x: f32, y: f32| UserPin { pos: p(x, y), ..Default::default() };
    prj.symbols.push(UserSymbol { key: "user:three".into(), pins: vec![pin(-8.0, 0.0), pin(8.0, 0.0), pin(-8.0, 8.0)], ..Default::default() });
    let id = sym(&mut prj, "user:three", p(100.0, 100.0));
    prj.pages[0].wires = vec![
        Wire { id: 10, a: p(92.0, 100.0), b: p(92.0, 80.0), ..Default::default() },
        Wire { id: 11, a: p(108.0, 100.0), b: p(108.0, 80.0), ..Default::default() },
        Wire { id: 12, a: p(92.0, 108.0), b: p(92.0, 128.0), ..Default::default() },
    ];
    mirror(&mut prj, 0, &BTreeSet::from([id]));
    assert_eq!(the_wire(&prj, 10).a, p(92.0, 100.0), "the point is still there");
    assert_eq!(the_wire(&prj, 11).a, p(108.0, 100.0));
    assert!(all_attached(&prj, id) && square(&prj), "{:?}", prj.pages[0].wires);
}

#[test]
fn turning_a_symbol_to_an_orientation_takes_its_wires_along() {
    let (mut prj, id) = contact_with_wires();
    for (rot, mirror) in [(1, false), (3, true), (2, true), (0, false)] {
        orient(&mut prj, 0, id, rot, mirror);
        let s = prj.pages[0].symbols.iter().find(|s| s.id == id).unwrap();
        assert_eq!((s.rot, s.mirror), (rot, mirror));
        assert!(all_attached(&prj, id), "{rot} {mirror}: {:?}", prj.pages[0].wires);
    }
}

#[test]
fn joining_reversed_wires_preserves_all_live_label_positions() {
    use openecraft_core::model::wiring::WireLabel;
    let mut prj=Project::default();
    prj.pages[0].wires=vec![
        Wire {id:1,a:p(40.,40.),b:p(60.,40.),core:"BN".into(),labels:vec![WireLabel::default()],..Default::default()},
        Wire {id:2,a:p(80.,40.),b:p(60.,40.),core:"BN".into(),labels:vec![WireLabel::default()],..Default::default()},
    ];
    let expected:Vec<_>=prj.pages[0].wires.iter().flat_map(|w|w.labels.iter().map(|label|label.position(w))).collect();
    assert_eq!(merge_collinear(&prj.symbol_table(),&mut prj.pages[0]),1);
    let wire=&prj.pages[0].wires[0];
    assert_eq!(wire.labels.iter().map(|label|label.position(wire)).collect::<Vec<_>>(),expected);
}

#[test]
fn jogged_wires_keep_each_label_once_on_the_correct_leg() {
    use openecraft_core::model::wiring::WireLabel;
    let old=Wire {id:1,a:p(40.,40.),b:p(80.,40.),core:"BN".into(),
        labels:vec![WireLabel {along:0.25,..Default::default()},WireLabel {along:0.75,..Default::default()}],..Default::default()};
    let mut page=Project::default().pages.remove(0);
    page.wires=vec![Wire {a:p(40.,60.),b:p(60.,60.),..old.clone()},
        Wire {id:2,a:p(60.,60.),b:p(60.,40.),..old.clone()},Wire {id:3,a:p(60.,40.),b:p(80.,40.),..old.clone()}];
    place_wire_labels(&mut page,&old,&[p(40.,60.),p(60.,60.),p(60.,40.),p(80.,40.)],&[2,3]);
    assert_eq!(page.wires.iter().map(|w|w.labels.len()).sum::<usize>(),2);
    assert_eq!(page.wires[0].labels[0].attachment(&page.wires[0]),p(55.,60.));
    assert_eq!(page.wires[2].labels[0].attachment(&page.wires[2]),p(70.,40.));
    assert!(page.wires[1].labels.is_empty());
}

#[test]
fn automatic_connections_do_not_duplicate_a_wire_running_through_the_ports() {
    use openecraft_core::symlib::{UserSymbol,UserPin};
    let mut prj=Project::default();
    prj.pages[0].values.insert("page.explicit_wire_junctions".into(),"true".into());
    prj.symbols.push(UserSymbol {key:"user:right".into(),pins:vec![UserPin::default()],pin_directions:[(0,2)].into(),..Default::default()});
    prj.pages[0].symbols=vec![
        SymbolInst {id:1,sym:"user:right".into(),tag:"-A1".into(),pos:p(80.,80.),..Default::default()},
        SymbolInst {id:2,sym:"user:right".into(),tag:"-A2".into(),pos:p(120.,80.),mirror:true,..Default::default()},
    ];
    prj.pages[0].wires.push(Wire {id:10,a:p(60.,80.),b:p(140.,80.),..Default::default()});
    assert_eq!(apply_autoconnect(&mut prj,0,&BTreeSet::from([1])),0);
}

#[test]
fn explicit_imported_port_directions_drive_new_automatic_wires_after_reopen() {
    use openecraft_core::symlib::{UserSymbol,UserPin};
    for crossing in [false,true] {
        let mut prj=Project::default();
        prj.pages[0].values.insert("page.explicit_wire_junctions".into(),"true".into());
        prj.symbols.push(UserSymbol {key:"user:right".into(),pins:vec![UserPin::default()],pin_directions:[(0,2)].into(),..Default::default()});
        prj.pages[0].symbols=vec![
            SymbolInst {id:1,sym:"user:right".into(),tag:"-A1".into(),pos:p(80.,80.),..Default::default()},
            SymbolInst {id:2,sym:"user:right".into(),tag:"-A2".into(),pos:p(120.,80.),mirror:true,..Default::default()},
        ];
        if crossing {prj.pages[0].wires.push(Wire {id:10,a:p(80.,60.),b:p(80.,100.),..Default::default()});}
        prj.next_id=20;
        let mut prj=Project::from_json(&prj.to_json()).unwrap();
        assert_eq!(apply_autoconnect(&mut prj,0,&BTreeSet::from([1])),1);
        let nl=openecraft_core::netlist::Netlist::build(&prj,true);
        assert_eq!(nl.pin_net[&(1,0)],nl.pin_net[&(2,0)]);
        if crossing {assert_ne!(nl.pin_net[&(1,0)],nl.wire_net[&10]);}
    }
}

fn sym(prj: &mut Project, key: &str, pos: P) -> u64 {
    let id = prj.new_id();
    prj.pages[0].symbols.push(SymbolInst { id, sym: key.into(), pos, ..Default::default() });
    id
}

fn area() -> R {
    R::from_points(p(0.0, 0.0), p(400.0, 280.0))
}

#[test]
fn imported_plot_frame_does_not_block_connections_or_routes() {
    let mut prj = Project::default();
    prj.symbols.push(openecraft_core::symlib::UserSymbol {
        key: "user:frame".into(),
        func: openecraft_core::symbols::Func::Graphic,
        prims: vec![openecraft_core::symbols::Prim::Poly { pts: vec![p(0., 0.), p(400., 0.), p(400., 280.), p(0., 280.)], closed: true, fill: false }],
        ..Default::default()
    });
    sym(&mut prj, "user:frame", p(0., 0.));
    let top = sym(&mut prj, "no", p(40., 40.));
    sym(&mut prj, "coil", p(40., 80.));
    assert_eq!(autoconnect(&prj.symbol_table(), &prj.pages[0], &BTreeSet::from([top]), 400.), vec![(p(40., 44.), p(40., 76.))]);
    assert!(search(&prj.symbol_table(), &prj.pages[0], area(), p(20., 160.), p(100., 160.), SQUARE).is_some());
}

#[test]
fn autoconnect_joins_facing_pins() {
    let mut prj = Project::default();
    let top = sym(&mut prj, "no", p(40.0, 40.0));
    sym(&mut prj, "coil", p(40.0, 80.0));
    // Not aligned: no connection.
    sym(&mut prj, "coil", p(80.0, 80.0));
    let segs = autoconnect(&prj.symbol_table(), &prj.pages[0], &BTreeSet::from([top]), 400.0);
    assert_eq!(segs, vec![(p(40.0, 44.0), p(40.0, 76.0))]);
    assert_eq!(apply_autoconnect(&mut prj, 0, &BTreeSet::from([top])), 1);
    // The pins are connected now.
    assert!(autoconnect(&prj.symbol_table(), &prj.pages[0], &BTreeSet::from([top]), 400.0).is_empty());
}

/// Issue #338: the outer poles of a multi-pole contact face up and down like the
/// middle one, so every pole is connected to the contact below.
#[test]
fn autoconnect_joins_every_pole_of_multi_pole_symbols() {
    for (key, poles) in [("main3", 3), ("main4", 4), ("nfpa_main3", 3)] {
        let mut prj = Project::default();
        let top = sym(&mut prj, key, p(40.0, 40.0));
        let below = sym(&mut prj, key, p(40.0, 80.0));
        let symbols = prj.symbol_table();
        let (upper, lower) = (symbol_pins(&prj, &symbols, top), symbol_pins(&prj, &symbols, below));
        let mut segs = autoconnect(&symbols, &prj.pages[0], &BTreeSet::from([below]), 400.0);
        segs.sort_by(|a, b| a.0.x.total_cmp(&b.0.x));
        let mut want: Vec<(P, P)> = lower.iter().filter(|q| q.y < 80.0).map(|q| (*q, *upper.iter().find(|u| u.x == q.x && u.y > 40.0).unwrap())).collect();
        want.sort_by(|a, b| a.0.x.total_cmp(&b.0.x));
        assert_eq!(want.len(), poles, "{key}");
        assert_eq!(segs, want, "{key}");
    }
}

#[test]
fn autoconnect_finds_the_wires_of_a_symbol_not_placed_yet() {
    let mut prj = Project::default();
    sym(&mut prj, "coil", p(101.5, 80.0));
    let before = prj.pages[0].clone();
    let inst = SymbolInst { id: u64::MAX, sym: "no".into(), pos: p(101.5, 40.0), ..Default::default() };
    let segs = autoconnect_placed(&prj.symbol_table(), &prj.pages[0], inst);
    assert_eq!(segs, vec![(p(101.5, 44.0), p(101.5, 76.0))], "off the grid too");
    assert_eq!(prj.pages[0], before, "the page stays as it is");
}

#[test]
fn autoconnect_stops_at_symbols_in_between() {
    let mut prj = Project::default();
    let top = sym(&mut prj, "no", p(40.0, 40.0));
    sym(&mut prj, "coil", p(40.0, 120.0));
    // A symbol beside the line but overlapping it.
    sym(&mut prj, "no", p(41.0, 80.0));
    assert!(autoconnect(&prj.symbol_table(), &prj.pages[0], &BTreeSet::from([top]), 400.0).is_empty());
}

#[test]
fn route_goes_around_symbols() {
    let mut prj = Project::default();
    sym(&mut prj, "coil", p(40.0, 40.0));
    let path = route(&prj.symbol_table(), &prj.pages[0], area(), p(20.0, 40.0), p(60.0, 40.0));
    assert_eq!(path.first(), Some(&p(20.0, 40.0)));
    assert_eq!(path.last(), Some(&p(60.0, 40.0)));
    assert!(path.len() > 2, "{path:?}");
    // Orthogonal and outside the coil.
    for w in path.windows(2) {
        assert!(w[0].x == w[1].x || w[0].y == w[1].y);
    }
    let coil = prj.symbol("coil").unwrap().world_bounds(p(40.0, 40.0), 0, false);
    for q in &path[1..path.len() - 1] {
        assert!(!coil.contains(*q));
    }
}

#[test]
fn route_does_not_run_along_wires() {
    let mut prj = Project::default();
    prj.pages[0].wires.push(Wire { id: 99, a: p(0.0, 60.0), b: p(200.0, 60.0), ..Default::default() });
    let path = route(&prj.symbol_table(), &prj.pages[0], area(), p(40.0, 40.0), p(80.0, 80.0));
    for w in path.windows(2) {
        let horizontal_on_wire = w[0].y == 60.0 && w[1].y == 60.0;
        assert!(!horizontal_on_wire, "{path:?}");
    }
    // No corner on the wire.
    assert!(path.iter().all(|q| q.y != 60.0));
}

#[test]
fn straight_route_is_one_segment() {
    let prj = Project::default();
    assert_eq!(route(&prj.symbol_table(), &prj.pages[0], area(), p(20.0, 40.0), p(60.0, 40.0)), vec![p(20.0, 40.0), p(60.0, 40.0)]);
}

#[test]
fn collinear_wires_are_merged() {
    let mut page = Page::default();
    page.wires.push(Wire { id: 1, a: p(0.0, 0.0), b: p(8.0, 0.0), ..Default::default() });
    page.wires.push(Wire { id: 2, a: p(8.0, 0.0), b: p(16.0, 0.0), ..Default::default() });
    page.wires.push(Wire { id: 3, a: p(16.0, 0.0), b: p(16.0, 8.0), ..Default::default() });
    assert_eq!(merge_collinear(&Symbols::default(), &mut page), 1);
    assert_eq!(page.wires.len(), 2);
    assert_eq!((page.wires[0].a, page.wires[0].b), (p(0.0, 0.0), p(16.0, 0.0)));
}

#[test]
fn junctions_are_not_merged() {
    let mut page = Page::default();
    page.wires.push(Wire { id: 1, a: p(0.0, 0.0), b: p(8.0, 0.0), ..Default::default() });
    page.wires.push(Wire { id: 2, a: p(8.0, 0.0), b: p(16.0, 0.0), ..Default::default() });
    page.wires.push(Wire { id: 3, a: p(8.0, 0.0), b: p(8.0, 8.0), ..Default::default() });
    assert_eq!(merge_collinear(&Symbols::default(), &mut page), 0);
}

fn wire(prj: &mut Project, a: P, b: P) -> u64 {
    let id = prj.new_id();
    prj.pages[0].wires.push(Wire { id, a, b, ..Default::default() });
    id
}

fn square(prj: &Project) -> bool {
    prj.pages[0].wires.iter().all(|w| w.a.x == w.b.x || w.a.y == w.b.y)
}

fn the_wire(prj: &Project, id: u64) -> &Wire {
    prj.pages[0].wires.iter().find(|w| w.id == id).unwrap()
}

/// Which symbols share a net: sorted pin groups, each as sorted (symbol, pin).
fn connections(prj: &Project) -> Vec<Vec<(u64, usize)>> {
    let net = openecraft_core::netlist::Netlist::build(prj, false);
    let mut groups: HashMap<usize, Vec<(u64, usize)>> = HashMap::new();
    for (pin, n) in &net.pin_net {
        groups.entry(*n).or_default().push(*pin);
    }
    let mut out: Vec<Vec<(u64, usize)>> = groups.into_values().map(|mut g| { g.sort(); g }).filter(|g| g.len() > 1).collect();
    out.sort();
    out
}

/// Two mains rails with a device stack hanging from them, as in a motor circuit.
struct Stack {
    prj: Project,
    rails: [u64; 2],
    drops: [u64; 2],
    sel: BTreeSet<u64>,
}

fn stack() -> Stack {
    let mut prj = Project::default();
    let rails = [wire(&mut prj, p(20.0, 20.0), p(300.0, 20.0)), wire(&mut prj, p(20.0, 32.0), p(300.0, 32.0))];
    let (l1, l2) = (sym(&mut prj, "no", p(160.0, 80.0)), sym(&mut prj, "no", p(200.0, 80.0)));
    // Feeds of other devices keep the rails connected to something.
    sym(&mut prj, "no", p(260.0, 80.0));
    wire(&mut prj, p(260.0, 20.0), p(260.0, 76.0));
    let drops = [wire(&mut prj, p(160.0, 20.0), p(160.0, 76.0)), wire(&mut prj, p(200.0, 32.0), p(200.0, 76.0))];
    Stack { prj, rails, drops, sel: BTreeSet::from([l1, l2]) }
}

#[test]
fn wires_to_a_rail_stay_vertical_when_their_stack_moves() {
    let Stack { mut prj, rails, drops, sel } = stack();
    let (nets, wires) = (connections(&prj), prj.pages[0].wires.len());
    let (rail_a, rail_b) = (the_wire(&prj, rails[0]).a, the_wire(&prj, rails[0]).b);
    move_selection(&mut prj, 0, &sel, p(-80.0, 8.0));
    assert!(square(&prj), "{:?}", prj.pages[0].wires);
    assert_eq!(prj.pages[0].wires.len(), wires, "no bends needed");
    assert_eq!((the_wire(&prj, drops[0]).a, the_wire(&prj, drops[0]).b), (p(80.0, 20.0), p(80.0, 84.0)));
    assert_eq!((the_wire(&prj, drops[1]).a, the_wire(&prj, drops[1]).b), (p(120.0, 32.0), p(120.0, 84.0)));
    assert_eq!((the_wire(&prj, rails[0]).a, the_wire(&prj, rails[0]).b), (rail_a, rail_b), "the rail stays");
    assert_eq!(connections(&prj), nets);
}

/// The motor feeder of the demo project, as selected with a window around it.
fn demo_feeder(prj: &Project) -> BTreeSet<u64> {
    let symbols = prj.symbol_table();
    let window = R::from_points(p(30.0, 70.0), p(100.0, 200.0));
    let page = &prj.pages[1];
    openecraft_core::ops::all_ids(page).into_iter().filter(|id| openecraft_core::ops::item_bounds(&symbols, page, *id).is_some_and(|b| window.contains_rect(&b))).collect()
}

#[test]
fn the_motor_feeder_of_the_demo_moves_with_square_wires() {
    for d in [p(-24.0, 12.0), p(80.0, 12.0), p(240.0, -4.0), p(0.0, 40.0)] {
        let mut prj = openecraft_core::sample::demo_project();
        let sel = demo_feeder(&prj);
        assert!(sel.len() > 10);
        let nets = connections(&prj);
        let wires = prj.pages[1].wires.len();
        move_selection(&mut prj, 1, &sel, d);
        let diagonal: Vec<&Wire> = prj.pages[1].wires.iter().filter(|w| w.a.x != w.b.x && w.a.y != w.b.y).collect();
        assert!(diagonal.is_empty(), "{d:?}: {diagonal:?}");
        assert_eq!(prj.pages[1].wires.len(), wires, "{d:?}: the junctions slide along the rails");
        assert_eq!(connections(&prj), nets, "{d:?}");
    }
}

#[test]
fn a_junction_slides_along_a_rail_drawn_in_pieces() {
    let mut prj = Project::default();
    let left = wire(&mut prj, p(20.0, 20.0), p(100.0, 20.0));
    wire(&mut prj, p(100.0, 20.0), p(200.0, 20.0));
    wire(&mut prj, p(200.0, 20.0), p(300.0, 20.0));
    let s = sym(&mut prj, "no", p(240.0, 80.0));
    let drop = wire(&mut prj, p(200.0, 20.0), p(200.0, 76.0));
    sym(&mut prj, "no", p(240.0, 120.0));
    let moved = sym(&mut prj, "no", p(200.0, 80.0));
    move_selection(&mut prj, 0, &BTreeSet::from([moved]), p(-160.0, 0.0));
    assert!(square(&prj));
    assert_eq!((the_wire(&prj, drop).a, the_wire(&prj, drop).b), (p(40.0, 20.0), p(40.0, 76.0)));
    let net = openecraft_core::netlist::Netlist::build(&prj, false);
    assert_eq!(net.wire_net[&drop], net.wire_net[&left], "still on the rail");
    assert!(prj.pages[0].symbols.iter().any(|x| x.id == s));
}

#[test]
fn a_move_past_the_end_of_the_rail_keeps_the_connection() {
    let Stack { mut prj, sel, .. } = stack();
    let nets = connections(&prj);
    let wires = prj.pages[0].wires.len();
    move_selection(&mut prj, 0, &sel, p(-152.0, 8.0));
    assert!(square(&prj), "{:?}", prj.pages[0].wires);
    assert!(prj.pages[0].wires.len() > wires, "the drop past the rail end bends");
    assert_eq!(connections(&prj), nets);
}

#[test]
fn a_corner_slides_with_the_moved_item() {
    let mut prj = Project::default();
    let fixed = sym(&mut prj, "no", p(40.0, 80.0));
    let moved = sym(&mut prj, "no", p(120.0, 80.0));
    let across = wire(&mut prj, p(40.0, 40.0), p(120.0, 40.0));
    let down = wire(&mut prj, p(120.0, 40.0), p(120.0, 76.0));
    wire(&mut prj, p(40.0, 40.0), p(40.0, 76.0));
    let nets = connections(&prj);
    move_selection(&mut prj, 0, &BTreeSet::from([moved]), p(40.0, 16.0));
    assert!(square(&prj));
    assert_eq!((the_wire(&prj, across).a, the_wire(&prj, across).b), (p(40.0, 40.0), p(160.0, 40.0)));
    assert_eq!((the_wire(&prj, down).a, the_wire(&prj, down).b), (p(160.0, 40.0), p(160.0, 92.0)));
    assert_eq!(prj.pages[0].wires.len(), 3);
    assert_eq!(connections(&prj), nets);
    assert!(prj.pages[0].symbols.iter().any(|s| s.id == fixed));
}

#[test]
fn a_bent_wire_between_moved_items_keeps_its_shape() {
    let mut prj = Project::default();
    let a = sym(&mut prj, "no", p(40.0, 80.0));
    let b = sym(&mut prj, "coil", p(80.0, 120.0));
    let pa = p(40.0, 84.0);
    let pb = prj.symbol_table().get("coil").unwrap().pin_world(0, p(80.0, 120.0), 0, false);
    let down = wire(&mut prj, pa, p(40.0, pb.y));
    let across = wire(&mut prj, p(40.0, pb.y), pb);
    let nets = connections(&prj);
    move_selection(&mut prj, 0, &BTreeSet::from([a, b]), p(24.0, 16.0));
    assert!(square(&prj));
    assert_eq!(the_wire(&prj, down).b, the_wire(&prj, across).a);
    assert_eq!(the_wire(&prj, down).a, pa + p(24.0, 16.0));
    assert_eq!(the_wire(&prj, across).b, pb + p(24.0, 16.0));
    assert_eq!(prj.pages[0].wires.len(), 2);
    assert_eq!(connections(&prj), nets);
}

#[test]
fn a_wire_between_connection_points_gets_a_jog_with_its_properties() {
    let mut prj = Project::default();
    sym(&mut prj, "no", p(40.0, 40.0));
    let moved = sym(&mut prj, "no", p(40.0, 120.0));
    let id = wire(&mut prj, p(40.0, 44.0), p(40.0, 116.0));
    prj.pages[0].wires[0].color = "BU".into();
    prj.fix_next_id();
    conndef::set_number(&mut prj, &[(0, id)], "7", true);
    let nets = connections(&prj);
    move_selection(&mut prj, 0, &BTreeSet::from([moved]), p(40.0, 0.0));
    let wires = &prj.pages[0].wires;
    assert_eq!(wires.len(), 3, "{wires:?}");
    assert!(square(&prj));
    let numbers = openecraft_core::wirenum::wire_numbers(&prj, &openecraft_core::netlist::Netlist::build(&prj, false), None);
    assert!(wires.iter().all(|w| w.color == "BU" && numbers[&w.id] == "7"), "{numbers:?}");
    assert!(wires.iter().any(|w| w.id == id));
    let ids: BTreeSet<u64> = wires.iter().map(|w| w.id).collect();
    assert_eq!(ids.len(), 3, "new ids");
    assert_eq!(connections(&prj), nets);
}

#[test]
fn parallel_jogs_do_not_connect_their_wires() {
    let mut prj = Project::default();
    let mut sel = BTreeSet::new();
    for x in [40.0, 56.0, 72.0] {
        sym(&mut prj, "no", p(x, 40.0));
        sel.insert(sym(&mut prj, "no", p(x, 160.0)));
        wire(&mut prj, p(x, 44.0), p(x, 156.0));
    }
    let nets = connections(&prj);
    assert_eq!(nets.len(), 3);
    for d in [16.0, 32.0, 40.0, 120.0] {
        let mut moved = prj.clone();
        move_selection(&mut moved, 0, &sel, p(d, 0.0));
        assert!(square(&moved), "{d}: {:?}", moved.pages[0].wires);
        assert_eq!(connections(&moved), nets, "{d}: {:?}", moved.pages[0].wires);
    }
}

#[test]
fn a_slide_does_not_connect_foreign_wires() {
    let mut prj = Project::default();
    let rail = wire(&mut prj, p(20.0, 20.0), p(300.0, 20.0));
    let moved = sym(&mut prj, "no", p(160.0, 80.0));
    wire(&mut prj, p(160.0, 20.0), p(160.0, 76.0));
    // A foreign wire ending on the way of the moved drop.
    let foreign = wire(&mut prj, p(60.0, 50.0), p(100.0, 50.0));
    let net = openecraft_core::netlist::Netlist::build(&prj, false);
    assert_ne!(net.wire_net[&rail], net.wire_net[&foreign]);
    move_selection(&mut prj, 0, &BTreeSet::from([moved]), p(-60.0, 0.0));
    let net = openecraft_core::netlist::Netlist::build(&prj, false);
    assert_ne!(net.wire_net[&rail], net.wire_net[&foreign], "{:?}", prj.pages[0].wires);
    assert!(square(&prj), "{:?}", prj.pages[0].wires);
}

#[test]
fn diagonal_wires_stretch_as_before() {
    let mut prj = Project::default();
    let moved = sym(&mut prj, "no", p(100.0, 100.0));
    sym(&mut prj, "no", p(40.0, 40.0));
    let id = wire(&mut prj, p(40.0, 44.0), p(100.0, 96.0));
    move_selection(&mut prj, 0, &BTreeSet::from([moved]), p(8.0, 8.0));
    assert_eq!((the_wire(&prj, id).a, the_wire(&prj, id).b), (p(40.0, 44.0), p(108.0, 104.0)));
    assert_eq!(prj.pages[0].wires.len(), 1);
}

#[test]
fn an_open_wire_end_follows_without_a_bend() {
    let mut prj = Project::default();
    let moved = sym(&mut prj, "no", p(100.0, 100.0));
    let id = wire(&mut prj, p(100.0, 40.0), p(100.0, 96.0));
    move_selection(&mut prj, 0, &BTreeSet::from([moved]), p(20.0, 0.0));
    assert_eq!((the_wire(&prj, id).a, the_wire(&prj, id).b), (p(120.0, 40.0), p(120.0, 96.0)));
}

#[test]
fn a_drag_depends_only_on_where_it_ends() {
    let mut prj = Project::default();
    sym(&mut prj, "no", p(40.0, 40.0));
    let moved = sym(&mut prj, "no", p(40.0, 120.0));
    wire(&mut prj, p(40.0, 44.0), p(40.0, 116.0));
    let sel = BTreeSet::from([moved]);
    let (start, next_id) = (prj.pages[0].wires.clone(), prj.next_id);

    let mut direct = prj.clone();
    move_selection(&mut direct, 0, &sel, p(40.0, -40.0));

    let mut moving = Moving::new(&prj, 0, &sel);
    for d in [p(8.0, 0.0), p(32.0, 80.0), p(0.0, -120.0)] {
        moving.step(&mut prj, 0, &sel, d);
    }
    assert_eq!(prj.pages[0].wires, direct.pages[0].wires);
    assert_eq!(prj.pages[0].symbols[1].pos, direct.pages[0].symbols[1].pos);

    moving.step(&mut prj, 0, &sel, p(-40.0, 40.0));
    assert_eq!(prj.pages[0].wires, start, "back at the start: the wire as it was");
    assert_eq!(prj.next_id, next_id);
}

#[test]
fn repeated_moves_extend_the_jog() {
    let mut prj = Project::default();
    sym(&mut prj, "no", p(40.0, 40.0));
    let moved = sym(&mut prj, "no", p(40.0, 120.0));
    wire(&mut prj, p(40.0, 44.0), p(40.0, 116.0));
    let sel = BTreeSet::from([moved]);
    move_selection(&mut prj, 0, &sel, p(4.0, 0.0));
    move_selection(&mut prj, 0, &sel, p(4.0, 0.0));
    assert_eq!(prj.pages[0].wires.len(), 3, "{:?}", prj.pages[0].wires);
    assert!(square(&prj));
}

#[test]
fn rotating_keeps_attached_wires_square() {
    let Stack { mut prj, sel, .. } = stack();
    let nets = connections(&prj);
    let one = BTreeSet::from([*sel.iter().next().unwrap()]);
    rotate(&mut prj, 0, &one);
    assert!(square(&prj), "{:?}", prj.pages[0].wires);
    assert_eq!(connections(&prj), nets);
}

/// A definition point at `pos`, bound to the wire there.
fn point(prj: &mut Project, pos: P) -> u64 {
    let id = prj.new_id();
    let mut c = ConnDef { id, pos, number: "42".into(), ..Default::default() };
    c.bind(&prj.pages[0].wires);
    prj.pages[0].conn_defs.push(c);
    id
}

/// The point `id` is bound to the wire under it, at its share of the wire's length.
fn assert_bound(prj: &Project, id: u64) {
    let c = prj.pages[0].conn_defs.iter().find(|c| c.id == id).unwrap();
    let w = the_wire(prj, wire_under(prj, id).expect("on a wire"));
    assert_eq!(c.line, w.id, "{c:?}");
    assert!((c.t - w.a.dist(c.pos) / w.a.dist(w.b)).abs() < 1e-4, "{c:?} on {w:?}");
}

fn line_of(prj: &Project, id: u64) -> (u64, f32) {
    let c = prj.pages[0].conn_defs.iter().find(|c| c.id == id).unwrap();
    (c.line, c.t)
}

fn point_pos(prj: &Project, id: u64) -> P {
    prj.pages[0].conn_defs.iter().find(|c| c.id == id).unwrap().pos
}

fn wire_under(prj: &Project, id: u64) -> Option<u64> {
    openecraft_core::conndef::wire_at(&prj.pages[0], point_pos(prj, id)).map(|w| w.id)
}

#[test]
fn a_connection_point_stays_on_its_sliding_wire() {
    let Stack { mut prj, drops, sel, .. } = stack();
    let cd = point(&mut prj, p(160.0, 50.0));
    move_selection(&mut prj, 0, &sel, p(-80.0, 8.0));
    assert_eq!(wire_under(&prj, cd), Some(drops[0]), "{:?}", point_pos(&prj, cd));
    assert_bound(&prj, cd);
}

#[test]
fn a_connection_point_is_not_left_on_the_wire_that_takes_the_place_of_its_own() {
    let Stack { mut prj, drops, sel, .. } = stack();
    let cd = point(&mut prj, p(160.0, 50.0));
    // The second drop lands where the first one was.
    move_selection(&mut prj, 0, &sel, p(-40.0, 0.0));
    assert_eq!(the_wire(&prj, drops[1]).a.x, 160.0);
    assert_eq!(wire_under(&prj, cd), Some(drops[0]), "{:?}", point_pos(&prj, cd));
}

#[test]
fn a_connection_point_stays_on_its_connection_with_a_jog() {
    let mut prj = Project::default();
    sym(&mut prj, "no", p(40.0, 40.0));
    let moved = sym(&mut prj, "no", p(40.0, 120.0));
    let id = wire(&mut prj, p(40.0, 44.0), p(40.0, 116.0));
    let cd = point(&mut prj, p(40.0, 104.0));
    move_selection(&mut prj, 0, &BTreeSet::from([moved]), p(40.0, 0.0));
    let on = wire_under(&prj, cd).expect("on a wire");
    let net = openecraft_core::netlist::Netlist::build(&prj, false);
    assert_eq!(net.wire_net[&on], net.wire_net[&id]);
    assert_bound(&prj, cd);
}

#[test]
fn a_connection_point_stays_on_a_wire_that_gets_shorter() {
    let mut prj = Project::default();
    sym(&mut prj, "no", p(40.0, 40.0));
    let moved = sym(&mut prj, "no", p(40.0, 120.0));
    let id = wire(&mut prj, p(40.0, 44.0), p(40.0, 116.0));
    let cd = point(&mut prj, p(40.0, 100.0));
    move_selection(&mut prj, 0, &BTreeSet::from([moved]), p(0.0, -40.0));
    assert_eq!(wire_under(&prj, cd), Some(id), "{:?}", point_pos(&prj, cd));
    assert_bound(&prj, cd);
}

#[test]
fn a_connection_point_on_a_stretched_wire_stays_where_it_is() {
    let Stack { mut prj, sel, .. } = stack();
    let cd = point(&mut prj, p(160.0, 50.0));
    let line = line_of(&prj, cd).0;
    move_selection(&mut prj, 0, &sel, p(0.0, 40.0));
    assert_eq!(point_pos(&prj, cd), p(160.0, 50.0));
    assert_eq!(line_of(&prj, cd).0, line, "the stretched wire stays its line");
    assert_bound(&prj, cd);
}

#[test]
fn a_connection_point_goes_along_with_a_moved_wire() {
    let mut prj = Project::default();
    let id = wire(&mut prj, p(40.0, 40.0), p(120.0, 40.0));
    let cd = point(&mut prj, p(80.0, 40.0));
    move_selection(&mut prj, 0, &BTreeSet::from([id]), p(0.0, 24.0));
    assert_eq!(point_pos(&prj, cd), p(80.0, 64.0));
    assert_eq!(line_of(&prj, cd), (id, 0.5), "line and share stay");
}

/// A wire stretched by an edit that does not rebind its points (a symbol scaled or
/// replaced) leaves the stored share behind: the next move takes the share from the wire.
#[test]
fn a_connection_point_on_a_wire_stretched_before_keeps_its_place_on_a_move() {
    let mut prj = Project::default();
    let id = wire(&mut prj, p(0.0, 40.0), p(100.0, 40.0));
    let cd = point(&mut prj, p(50.0, 40.0));
    prj.pages[0].wires.iter_mut().find(|w| w.id == id).unwrap().b = p(200.0, 40.0);
    assert_eq!(line_of(&prj, cd), (id, 0.5), "the share is stale");
    move_selection(&mut prj, 0, &BTreeSet::from([id]), p(0.0, 24.0));
    assert_eq!(point_pos(&prj, cd), p(50.0, 64.0));
    assert_eq!(line_of(&prj, cd), (id, 0.25));
}

/// A point is held on its line, not on the wire found at its place: here a wire lying
/// over the point's line.
#[test]
fn a_connection_point_follows_its_line_not_a_wire_over_it() {
    let mut prj = Project::default();
    let id = wire(&mut prj, p(40.0, 40.0), p(120.0, 40.0));
    let cd = point(&mut prj, p(80.0, 40.0));
    let over = prj.new_id();
    prj.pages[0].wires.insert(0, Wire { id: over, a: p(60.0, 40.0), b: p(100.0, 40.0), ..Default::default() });
    assert_eq!(wire_under(&prj, cd), Some(over));
    move_selection(&mut prj, 0, &BTreeSet::from([id]), p(0.0, 24.0));
    assert_eq!(point_pos(&prj, cd), p(80.0, 64.0));
    assert_eq!(line_of(&prj, cd), (id, 0.5));
}

/// A selected point moved onto another wire is bound to it.
#[test]
fn a_connection_point_moved_onto_another_wire_takes_it_as_its_line() {
    let mut prj = Project::default();
    wire(&mut prj, p(40.0, 40.0), p(120.0, 40.0));
    let other = wire(&mut prj, p(40.0, 80.0), p(120.0, 80.0));
    let cd = point(&mut prj, p(80.0, 40.0));
    move_selection(&mut prj, 0, &BTreeSet::from([cd]), p(20.0, 40.0));
    assert_eq!(line_of(&prj, cd), (other, 0.75));
}

#[test]
fn a_selected_connection_point_moves_as_told() {
    let Stack { mut prj, sel, .. } = stack();
    let cd = point(&mut prj, p(160.0, 50.0));
    let mut sel = sel;
    sel.insert(cd);
    move_selection(&mut prj, 0, &sel, p(-80.0, 8.0));
    assert_eq!(point_pos(&prj, cd), p(80.0, 58.0));
    let mut alone = BTreeSet::new();
    alone.insert(cd);
    move_selection(&mut prj, 0, &alone, p(-12.0, 0.0));
    assert_eq!(point_pos(&prj, cd), p(68.0, 58.0), "a point moved on its own may leave the wire");
}

#[test]
fn a_connection_point_returns_with_the_drag() {
    let Stack { mut prj, drops, sel, .. } = stack();
    let cd = point(&mut prj, p(160.0, 50.0));
    let mut moving = Moving::new(&prj, 0, &sel);
    moving.step(&mut prj, 0, &sel, p(-80.0, 8.0));
    assert_eq!(wire_under(&prj, cd), Some(drops[0]));
    moving.step(&mut prj, 0, &sel, p(40.0, 40.0));
    assert_eq!(wire_under(&prj, cd), Some(drops[0]));
    moving.step(&mut prj, 0, &sel, p(40.0, -48.0));
    assert_eq!(point_pos(&prj, cd), p(160.0, 50.0));
}

#[test]
fn a_connection_point_keeps_off_a_rail_its_wire_crosses() {
    let Stack { mut prj, drops, rails, sel } = stack();
    // The first drop crosses the second rail: halfway it would land on it.
    let cd = point(&mut prj, p(160.0, 48.0));
    move_selection(&mut prj, 0, &sel, p(-80.0, -32.0));
    assert_eq!(the_wire(&prj, rails[1]).a.y, 32.0);
    assert_eq!(wire_under(&prj, cd), Some(drops[0]), "{:?}", point_pos(&prj, cd));
}

fn line(prj: &mut Project, a: P, b: P) -> u64 {
    openecraft_core::cabledef::add(prj, 0, a, b, "")
}

fn line_ends(prj: &Project, id: u64) -> (P, P) {
    let c = prj.pages[0].cable_defs.iter().find(|c| c.id == id).unwrap();
    (c.a, c.b)
}

fn crossed(prj: &Project, id: u64) -> Vec<u64> {
    let (a, b) = line_ends(prj, id);
    openecraft_core::cabledef::crossed_wires(&prj.pages[0], a, b)
}

fn cores(prj: &Project) -> Vec<(u64, String, String)> {
    let mut v: Vec<_> = prj.pages[0].wires.iter().map(|w| (w.id, w.cable.clone(), w.core.clone())).collect();
    v.sort();
    v
}

#[test]
fn a_cable_line_stays_across_its_sliding_wires() {
    let Stack { mut prj, drops, sel, .. } = stack();
    let cd = line(&mut prj, p(150.0, 50.0), p(210.0, 50.0));
    let before = cores(&prj);
    move_selection(&mut prj, 0, &sel, p(-80.0, 8.0));
    assert_eq!(crossed(&prj, cd), drops);
    assert_eq!(line_ends(&prj, cd), (p(70.0, 50.0), p(130.0, 50.0)));
    assert!(openecraft_core::cabledef::problems(&prj).is_empty());
    assert_eq!(openecraft_core::cabledef::apply(&mut prj, 0, cd), 2);
    assert_eq!(cores(&prj), before, "applying the line again changes nothing");
}

#[test]
fn a_cable_line_on_stretched_wires_stays_where_it_is() {
    let Stack { mut prj, sel, .. } = stack();
    let cd = line(&mut prj, p(150.0, 50.0), p(210.0, 50.0));
    move_selection(&mut prj, 0, &sel, p(0.0, 40.0));
    assert_eq!(line_ends(&prj, cd), (p(150.0, 50.0), p(210.0, 50.0)));
}

#[test]
fn a_cable_line_stays_on_wires_that_get_shorter() {
    let Stack { mut prj, drops, sel, .. } = stack();
    let cd = line(&mut prj, p(150.0, 50.0), p(210.0, 50.0));
    move_selection(&mut prj, 0, &sel, p(0.0, -40.0));
    assert_eq!(crossed(&prj, cd), drops);
    assert_eq!(line_ends(&prj, cd), (p(150.0, 34.0), p(210.0, 34.0)));
}

#[test]
fn a_cable_line_grows_with_a_wire_that_moves_away() {
    let mut prj = stack();
    let cd = line(&mut prj.prj, p(150.0, 50.0), p(210.0, 50.0));
    let one = BTreeSet::from([*prj.sel.iter().nth(1).unwrap()]);
    move_selection(&mut prj.prj, 0, &one, p(20.0, 0.0));
    assert_eq!(crossed(&prj.prj, cd), prj.drops);
    assert_eq!(line_ends(&prj.prj, cd), (p(150.0, 50.0), p(230.0, 50.0)));
}

#[test]
fn a_cable_line_goes_past_a_foreign_wire() {
    let Stack { mut prj, drops, sel, .. } = stack();
    let cd = line(&mut prj, p(150.0, 50.0), p(210.0, 50.0));
    // The drops land on both sides of the feed at 260, which ends at 76.
    move_selection(&mut prj, 0, &sel, p(80.0, 20.0));
    assert_eq!(crossed(&prj, cd), drops, "{:?}", line_ends(&prj, cd));
}

#[test]
fn a_cable_line_gets_shorter_for_a_wire_landing_beside_it() {
    let mut prj = Project::default();
    let ids = [wire(&mut prj, p(40.0, 20.0), p(40.0, 80.0)), wire(&mut prj, p(60.0, 20.0), p(60.0, 80.0))];
    let foreign = wire(&mut prj, p(100.0, 20.0), p(100.0, 80.0));
    let cd = line(&mut prj, p(30.0, 50.0), p(70.0, 50.0));
    move_selection(&mut prj, 0, &BTreeSet::from([foreign]), p(-36.0, 0.0));
    assert_eq!(crossed(&prj, cd), ids, "{:?}", line_ends(&prj, cd));
}

#[test]
fn a_cable_line_stays_on_its_connection_with_a_jog() {
    let mut prj = Project::default();
    sym(&mut prj, "no", p(40.0, 40.0));
    let moved = sym(&mut prj, "no", p(40.0, 120.0));
    let id = wire(&mut prj, p(40.0, 44.0), p(40.0, 116.0));
    let cd = line(&mut prj, p(30.0, 104.0), p(50.0, 104.0));
    move_selection(&mut prj, 0, &BTreeSet::from([moved]), p(40.0, 0.0));
    assert_eq!(prj.pages[0].wires.len(), 3, "a jog");
    let on = crossed(&prj, cd);
    assert_eq!(on.len(), 1, "{:?}", line_ends(&prj, cd));
    let net = openecraft_core::netlist::Netlist::build(&prj, false);
    assert_eq!(net.wire_net[&on[0]], net.wire_net[&id]);
    assert_eq!(line_ends(&prj, cd), (p(70.0, 104.0), p(90.0, 104.0)));
}

#[test]
fn a_cable_line_goes_along_with_moved_wires() {
    let mut prj = Project::default();
    let id = wire(&mut prj, p(40.0, 20.0), p(40.0, 80.0));
    let cd = line(&mut prj, p(30.0, 50.0), p(50.0, 50.0));
    move_selection(&mut prj, 0, &BTreeSet::from([id]), p(24.0, 0.0));
    assert_eq!(line_ends(&prj, cd), (p(54.0, 50.0), p(74.0, 50.0)));
}

#[test]
fn a_selected_cable_line_moves_as_told() {
    let Stack { mut prj, sel, .. } = stack();
    let cd = line(&mut prj, p(150.0, 50.0), p(210.0, 50.0));
    let mut sel = sel;
    sel.insert(cd);
    move_selection(&mut prj, 0, &sel, p(-80.0, 8.0));
    assert_eq!(line_ends(&prj, cd), (p(70.0, 58.0), p(130.0, 58.0)));
    move_selection(&mut prj, 0, &BTreeSet::from([cd]), p(-40.0, 0.0));
    assert_eq!(line_ends(&prj, cd), (p(30.0, 58.0), p(90.0, 58.0)), "a line moved on its own may leave its wires");
}

#[test]
fn a_cable_line_returns_with_the_drag() {
    let Stack { mut prj, drops, sel, .. } = stack();
    let cd = line(&mut prj, p(150.0, 50.0), p(210.0, 50.0));
    let mut moving = Moving::new(&prj, 0, &sel);
    moving.step(&mut prj, 0, &sel, p(-80.0, 8.0));
    assert_eq!(crossed(&prj, cd), drops);
    moving.step(&mut prj, 0, &sel, p(40.0, 40.0));
    assert_eq!(crossed(&prj, cd), drops);
    moving.step(&mut prj, 0, &sel, p(40.0, -48.0));
    assert_eq!(line_ends(&prj, cd), (p(150.0, 50.0), p(210.0, 50.0)));
}

#[test]
fn a_cable_line_that_crosses_nothing_stays() {
    let Stack { mut prj, sel, .. } = stack();
    let tag = openecraft_core::ops::add_cable(&mut prj, "");
    let cd = prj.new_id();
    prj.pages[0].cable_defs.push(CableDef { id: cd, a: p(80.0, 200.0), b: p(120.0, 200.0), cable: tag, shield: false, ..Default::default() });
    move_selection(&mut prj, 0, &sel, p(-80.0, 8.0));
    assert_eq!(line_ends(&prj, cd), (p(80.0, 200.0), p(120.0, 200.0)));
}

#[test]
fn autoconnect_branches_from_a_tee_on_a_continuous_wire() {
    // Regression (#96): a T-junction placed on one wire running through it.
    let mut prj = Project::default();
    wire(&mut prj, p(20.0, 80.0), p(120.0, 80.0));
    let contact = sym(&mut prj, "no", p(60.0, 120.0));
    let tee = prj.new_id();
    prj.pages[0].junctions.push(Junction { id: tee, pos: p(60.0, 80.0), dir: TeeDir::Down, variant: 3, ..Default::default() });
    let st = prj.symbol_table();
    assert_eq!(autoconnect(&st, &prj.pages[0], &BTreeSet::from([tee]), 400.0), vec![(p(60.0, 80.0), p(60.0, 116.0))]);
    assert_eq!(autoconnect(&st, &prj.pages[0], &BTreeSet::from([contact]), 400.0), vec![(p(60.0, 116.0), p(60.0, 80.0))]);
    assert_eq!(apply_autoconnect(&mut prj, 0, &BTreeSet::from([tee])), 1);
    assert!(openecraft_core::netlist::junctions::fits(&prj, &prj.pages[0], &prj.pages[0].junctions[0]));
    // The arms along the wire are used: no second branch.
    assert!(autoconnect(&prj.symbol_table(), &prj.pages[0], &BTreeSet::from([tee, contact]), 400.0).is_empty());
}

/// A rail with a T-junction at x 100 and a drop from it to a contact below.
fn tee_on_rail(split: bool) -> (Project, u64, u64, u64, u64) {
    let mut prj = Project::default();
    let rail = if split {
        let r = wire(&mut prj, p(20.0, 20.0), p(100.0, 20.0));
        wire(&mut prj, p(100.0, 20.0), p(200.0, 20.0));
        r
    } else {
        wire(&mut prj, p(20.0, 20.0), p(200.0, 20.0))
    };
    let drop = wire(&mut prj, p(100.0, 20.0), p(100.0, 76.0));
    let contact = sym(&mut prj, "no", p(100.0, 80.0));
    let tee = prj.new_id();
    prj.pages[0].junctions.push(Junction { id: tee, pos: p(100.0, 20.0), dir: TeeDir::Down, variant: 3, ..Default::default() });
    (prj, rail, drop, contact, tee)
}

fn tee_pos(prj: &Project, id: u64) -> P {
    prj.pages[0].junctions.iter().find(|j| j.id == id).unwrap().pos
}

#[test]
fn a_tee_follows_its_drop_along_the_rail() {
    // Regression (#96): moving the wires left the junction behind.
    for split in [false, true] {
        // The device below moves: the drop slides along the rail, the T with it.
        let (mut prj, _, drop, contact, tee) = tee_on_rail(split);
        move_selection(&mut prj, 0, &BTreeSet::from([contact]), p(40.0, 0.0));
        assert_eq!(the_wire(&prj, drop).a, p(140.0, 20.0), "split {split}");
        assert_eq!(tee_pos(&prj, tee), p(140.0, 20.0), "split {split}: the T moves with the device");
        assert!(openecraft_core::netlist::junctions::fits(&prj, &prj.pages[0], &prj.pages[0].junctions[0]), "split {split}");
        // The drop itself moves along the rail.
        let (mut prj, _, drop, _, tee) = tee_on_rail(split);
        move_selection(&mut prj, 0, &BTreeSet::from([drop]), p(-40.0, 0.0));
        assert_eq!(tee_pos(&prj, tee), p(60.0, 20.0), "split {split}: the T moves with the drop");
        assert!(openecraft_core::netlist::junctions::fits(&prj, &prj.pages[0], &prj.pages[0].junctions[0]), "split {split}");
        // The rail moves down: the drop gets shorter, the T stays on the rail.
        let (mut prj, rail, _, _, tee) = tee_on_rail(split);
        let sel: BTreeSet<u64> = if split { prj.pages[0].wires.iter().filter(|w| w.a.y == 20.0 && w.b.y == 20.0).map(|w| w.id).collect() } else { BTreeSet::from([rail]) };
        move_selection(&mut prj, 0, &sel, p(0.0, 16.0));
        assert_eq!(tee_pos(&prj, tee), p(100.0, 36.0), "split {split}: the T moves with the rail");
        assert!(openecraft_core::netlist::junctions::fits(&prj, &prj.pages[0], &prj.pages[0].junctions[0]), "split {split}");
    }
}

#[test]
fn a_fast_drag_ends_like_a_single_move() {
    // Regression (#96): a drag that went far and came back lost the T-junction.
    // Steps that slide the drop along the rail, then take it past the rail's end
    // (where it bends instead), and back.
    let drags: [&[P]; 3] = [&[p(40.0, 0.0), p(160.0, 0.0)], &[p(40.0, 0.0), p(200.0, 0.0), p(-40.0, 0.0)], &[p(160.0, 0.0), p(80.0, 40.0), p(-120.0, -20.0), p(-80.0, -20.0)]];
    for (split, steps) in [false, true].into_iter().flat_map(|s| drags.into_iter().map(move |d| (s, d))) {
        let total = steps.iter().fold(p(0.0, 0.0), |a, d| a + *d);
        let (mut one, _, _, contact, tee) = tee_on_rail(split);
        move_selection(&mut one, 0, &BTreeSet::from([contact]), total);
        let (mut prj, _, _, _, _) = tee_on_rail(split);
        let sel = BTreeSet::from([contact]);
        let mut drag = Moving::new(&prj, 0, &sel);
        for d in steps {
            drag.step(&mut prj, 0, &sel, *d);
        }
        assert_eq!(tee_pos(&prj, tee), tee_pos(&one, tee), "split {split}, {steps:?}");
        assert!(openecraft_core::netlist::junctions::fits(&prj, &prj.pages[0], &prj.pages[0].junctions[0]), "split {split}, {steps:?}");
        assert_eq!(connections(&prj), connections(&one), "split {split}, {steps:?}");
    }
}

#[test]
fn autoconnect_wires_into_the_free_arms_of_connection_symbols() {
    let mut prj = Project::default();
    // A contact above the corner, its lower pin at (60, 44) facing down; a coil to
    // the right turned by 90°, its A2 at (116, 80) facing left.
    let contact = sym(&mut prj, "no", p(60.0, 40.0));
    let coil = sym(&mut prj, "coil", p(120.0, 80.0));
    prj.pages[0].symbols.iter_mut().find(|s| s.id == coil).unwrap().rot = 1;
    let corner = prj.new_id();
    prj.pages[0].junctions.push(Junction { id: corner, ..Junction::corner(p(60.0, 80.0), TeeDir::Up, TeeDir::Right) });
    // Placing the corner wires both pins in.
    let segs = autoconnect(&prj.symbol_table(), &prj.pages[0], &BTreeSet::from([corner]), 400.0);
    assert_eq!(segs, vec![(p(60.0, 80.0), p(60.0, 44.0)), (p(60.0, 80.0), p(116.0, 80.0))]);
    // A symbol placed facing a free arm connects to it; a used arm takes no second wire.
    let wid = prj.new_id();
    prj.pages[0].wires.push(Wire { id: wid, a: p(60.0, 80.0), b: p(60.0, 44.0), ..Default::default() });
    assert_eq!(autoconnect(&prj.symbol_table(), &prj.pages[0], &BTreeSet::from([contact]), 400.0), vec![]);
    assert_eq!(autoconnect(&prj.symbol_table(), &prj.pages[0], &BTreeSet::from([coil]), 400.0), vec![(p(116.0, 80.0), p(60.0, 80.0))]);
    assert_eq!(apply_autoconnect(&mut prj, 0, &BTreeSet::from([corner])), 1);
    assert!(autoconnect(&prj.symbol_table(), &prj.pages[0], &BTreeSet::from([corner, coil, contact]), 400.0).is_empty());
    assert!(openecraft_core::netlist::junctions::fits(&prj, &prj.pages[0], &prj.pages[0].junctions[0]));
    // A T-junction's three arms are wired the same way; its arm away from any pin stays open.
    let mut prj = Project::default();
    sym(&mut prj, "no", p(60.0, 40.0));
    let tee = prj.new_id();
    prj.pages[0].junctions.push(Junction { id: tee, pos: p(60.0, 80.0), dir: TeeDir::Down, variant: 3, ..Default::default() });
    assert_eq!(autoconnect(&prj.symbol_table(), &prj.pages[0], &BTreeSet::from([tee]), 400.0), vec![]);
    prj.pages[0].junctions[0].dir = TeeDir::Up;
    assert_eq!(autoconnect(&prj.symbol_table(), &prj.pages[0], &BTreeSet::from([tee]), 400.0), vec![(p(60.0, 80.0), p(60.0, 44.0))]);
}

#[test]
fn a_placed_connection_symbol_turns_to_its_wires_and_the_pins_facing_it() {
    // Regression (#395): a T-junction placed on a straight wire kept the direction of
    // the tool, so it took no wire or did not fit the wire through it.
    use openecraft_core::netlist::junctions::fits;
    let place = |prj: &mut Project, j: Junction, connect: bool| {
        let j = orient_junction(&prj.symbol_table(), &prj.pages[0], j, connect);
        let id = prj.new_id();
        prj.pages[0].junctions.push(Junction { id, ..j });
        let n = apply_autoconnect(prj, 0, &BTreeSet::from([id]));
        let j = prj.pages[0].junctions.last().cloned().unwrap();
        (n, j.clone(), fits(prj, &prj.pages[0], &j))
    };
    let tee = |q: P| Junction::new(JunctionKind::Tee, q);
    // A rail with a contact above: the stem turns up, source and order stay.
    let mut prj = Project::default();
    wire(&mut prj, p(20.0, 80.0), p(120.0, 80.0));
    sym(&mut prj, "no", p(60.0, 40.0));
    let (n, j, fit) = place(&mut prj, tee(p(60.0, 80.0)), true);
    assert_eq!((n, j.dir, j.variant, fit), (1, TeeDir::Up, 3, true));
    // A vertical wire with a coil to the right facing it: the stem turns right.
    let mut prj = Project::default();
    wire(&mut prj, p(60.0, 20.0), p(60.0, 140.0));
    let coil = sym(&mut prj, "coil", p(120.0, 80.0));
    prj.pages[0].symbols.iter_mut().find(|s| s.id == coil).unwrap().rot = 1;
    let (n, j, fit) = place(&mut prj, tee(p(60.0, 80.0)), true);
    assert_eq!((n, j.dir, fit), (1, TeeDir::Right, true));
    // Without Auto-connect, or with nothing facing it, it takes the first turn that
    // fits the wire; at an empty point it stays as it is.
    let mut prj = Project::default();
    wire(&mut prj, p(60.0, 20.0), p(60.0, 140.0));
    assert_eq!(orient_junction(&prj.symbol_table(), &prj.pages[0], tee(p(60.0, 80.0)), false).dir, TeeDir::Left);
    assert_eq!(orient_junction(&prj.symbol_table(), &prj.pages[0], tee(p(60.0, 80.0)), true).dir, TeeDir::Left);
    assert_eq!(orient_junction(&prj.symbol_table(), &prj.pages[0], tee(p(200.0, 80.0)), true), tee(p(200.0, 80.0)));
    // A corner at the end of a wire from above turns to the coil on the right.
    let mut prj = Project::default();
    wire(&mut prj, p(60.0, 20.0), p(60.0, 80.0));
    let coil = sym(&mut prj, "coil", p(120.0, 80.0));
    prj.pages[0].symbols.iter_mut().find(|s| s.id == coil).unwrap().rot = 1;
    let (n, j, fit) = place(&mut prj, Junction::new(JunctionKind::Corner, p(60.0, 80.0)), true);
    assert_eq!((n, j.arms(), fit), (1, vec![TeeDir::Up, TeeDir::Right], true));
    // Crossings and bridges stay as they are.
    let crossing = Junction { dir: TeeDir::Left, ..Junction::new(JunctionKind::Crossing, p(60.0, 50.0)) };
    assert_eq!(orient_junction(&prj.symbol_table(), &prj.pages[0], crossing.clone(), true), crossing);
}

/// A connection from the symbol below up to the one above in a staircase of four
/// corners, with a label and a connection definition point on its middle wires.
fn staircase() -> (Project, u64, u64, u64) {
    use openecraft_core::model::wiring::WireLabel;
    let mut prj = Project::default();
    sym(&mut prj, "no", p(40.0, 40.0));
    let moved = sym(&mut prj, "no", p(120.0, 120.0));
    wire(&mut prj, p(120.0, 116.0), p(120.0, 100.0));
    wire(&mut prj, p(120.0, 100.0), p(60.0, 100.0));
    let labelled = wire(&mut prj, p(60.0, 100.0), p(60.0, 72.0));
    prj.pages[0].wires.last_mut().unwrap().labels.push(WireLabel::default());
    wire(&mut prj, p(60.0, 72.0), p(40.0, 72.0));
    wire(&mut prj, p(40.0, 72.0), p(40.0, 44.0));
    let cd = point(&mut prj, p(60.0, 88.0));
    (prj, moved, labelled, cd)
}

#[test]
fn moving_keeps_the_corners_of_a_connection_unless_rerouting_is_on() {
    let (mut kept, moved, _, _) = staircase();
    let nets = connections(&kept);
    move_selection(&mut kept, 0, &BTreeSet::from([moved]), p(-80.0, 0.0));
    assert!(square(&kept));
    assert!(kept.pages[0].wires.len() >= 4, "the corners stay: {:?}", kept.pages[0].wires);
    assert_eq!(connections(&kept), nets);

    let (mut prj, moved, _, cd) = staircase();
    prj.wire_settings.reroute = true;
    move_selection(&mut prj, 0, &BTreeSet::from([moved]), p(-80.0, 0.0));
    assert!(square(&prj));
    let wires = &prj.pages[0].wires;
    assert_eq!(wires.len(), 1, "straight up: {wires:?}");
    assert_eq!(R::from_points(wires[0].a, wires[0].b), R::from_points(p(40.0, 44.0), p(40.0, 116.0)));
    assert_eq!(connections(&prj), nets);
    assert_eq!(wires[0].labels.len(), 1, "the label comes along");
    assert_eq!(wire_under(&prj, cd), Some(wires[0].id), "the point stays on the connection");
    assert_bound(&prj, cd);
}

#[test]
fn a_rerouted_connection_takes_the_way_of_the_least_weight() {
    let (mut prj, moved, _, _) = staircase();
    prj.wire_settings.reroute = true;
    // Down and to the right: the connection needs bends again.
    move_selection(&mut prj, 0, &BTreeSet::from([moved]), p(40.0, 40.0));
    assert!(square(&prj), "{:?}", prj.pages[0].wires);
    assert!(prj.pages[0].wires.len() <= 3, "{:?}", prj.pages[0].wires);
}

#[test]
fn the_weighted_search_avoids_crossing_wires() {
    let mut prj = Project::default();
    // Crosses the way along the top, not the one along the left.
    wire(&mut prj, p(80.0, 20.0), p(80.0, 60.0));
    let (a, b) = (p(40.0, 40.0), p(120.0, 120.0));
    let path = search(&prj.symbol_table(), &prj.pages[0], area(), a, b, REROUTE).unwrap();
    assert_eq!(path, vec![a, p(40.0, 120.0), b]);
    prj.pages[0].wires[0] = Wire { id: 9, a: p(20.0, 80.0), b: p(60.0, 80.0), ..Default::default() };
    let path = search(&prj.symbol_table(), &prj.pages[0], area(), a, b, REROUTE).unwrap();
    assert_eq!(path, vec![a, p(120.0, 40.0), b]);
}

/// A wire from the upper connection point of a device to a T-junction on a rail
/// running through, as the PE wire of a converter to the PE rail (issue 133).
struct PeWire {
    prj: Project,
    pin: P,
    rail: u64,
    pe: u64,
}

fn pe_wire() -> PeWire {
    let mut prj = Project::default();
    sym(&mut prj, "no", p(40.0, 40.0));
    let rail = wire(&mut prj, p(120.0, 0.0), p(120.0, 200.0));
    sym(&mut prj, "no", p(200.0, 120.0));
    wire(&mut prj, p(120.0, 116.0), p(200.0, 116.0));
    let pe = wire(&mut prj, p(40.0, 36.0), p(120.0, 36.0));
    let id = prj.new_id();
    prj.pages[0].junctions.push(Junction { id, dir: TeeDir::Left, ..Junction::new(JunctionKind::Tee, p(120.0, 36.0)) });
    PeWire { prj, pin: p(40.0, 36.0), rail, pe }
}

fn ends_at(prj: &Project, q: P) -> usize {
    prj.pages[0].wires.iter().filter(|w| w.a.same(q) || w.b.same(q)).count()
}

#[test]
fn a_moved_wire_stays_on_the_connection_point_with_a_new_leg() {
    for d in [p(0.0, -16.0), p(8.0, -16.0), p(-8.0, -16.0)] {
        let PeWire { mut prj, pin, rail, pe } = pe_wire();
        let nets = connections(&prj);
        move_selection(&mut prj, 0, &BTreeSet::from([pe]), d);
        assert!(square(&prj), "{d:?}: {:?}", prj.pages[0].wires);
        assert_eq!(connections(&prj), nets, "{d:?}");
        let y = 36.0 + d.y;
        assert_eq!((the_wire(&prj, pe).a, the_wire(&prj, pe).b), (p(40.0, y), p(120.0, y)), "{d:?}: the wire is where it was moved to, its ends on the leg and the rail");
        assert_eq!(prj.pages[0].wires.len(), 4, "{d:?}: one leg");
        assert!(prj.pages[0].wires.iter().any(|w| (w.a, w.b) == (pin, p(40.0, y))), "{d:?}: {:?}", prj.pages[0].wires);
        assert_eq!((the_wire(&prj, rail).a, the_wire(&prj, rail).b), (p(120.0, 0.0), p(120.0, 200.0)), "the rail stays");
        assert_eq!(prj.pages[0].junctions[0].pos, p(120.0, y), "the T-junction slides with the wire");
    }
    // A leg down would run through the device to its other connection point.
    let PeWire { mut prj, pin, pe, .. } = pe_wire();
    let nets = connections(&prj);
    move_selection(&mut prj, 0, &BTreeSet::from([pe]), p(0.0, 16.0));
    assert!(square(&prj));
    assert_eq!(connections(&prj), nets);
    assert_eq!(ends_at(&prj, pin), 1);
    assert_eq!(ends_at(&prj, pin + p(0.0, 8.0)), 0, "{:?}", prj.pages[0].wires);
}

#[test]
fn a_dragged_wire_keeps_its_connections_wherever_the_drag_went() {
    let PeWire { mut prj, pe, .. } = pe_wire();
    let sel = BTreeSet::from([pe]);
    let (start, next_id) = (prj.pages[0].wires.clone(), prj.next_id);
    let mut direct = prj.clone();
    move_selection(&mut direct, 0, &sel, p(0.0, -16.0));
    let mut moving = Moving::new(&prj, 0, &sel);
    for d in [p(-4.0, 0.0), p(0.0, -8.0), p(4.0, -8.0)] {
        moving.step(&mut prj, 0, &sel, d);
    }
    assert_eq!(prj.pages[0].wires, direct.pages[0].wires);
    moving.step(&mut prj, 0, &sel, p(0.0, 16.0));
    assert_eq!(prj.pages[0].wires, start, "back at the start: no leg");
    assert_eq!(prj.next_id, next_id);
}

#[test]
fn a_wire_between_two_connection_points_moves_across_with_two_legs() {
    let mut prj = Project::default();
    let (top, bottom) = (p(40.0, 44.0), p(40.0, 116.0));
    sym(&mut prj, "no", p(40.0, 40.0));
    sym(&mut prj, "no", p(40.0, 120.0));
    let id = wire(&mut prj, top, bottom);
    let nets = connections(&prj);
    move_selection(&mut prj, 0, &BTreeSet::from([id]), p(24.0, 0.0));
    assert!(square(&prj));
    assert_eq!((the_wire(&prj, id).a, the_wire(&prj, id).b), (p(64.0, 44.0), p(64.0, 116.0)));
    assert_eq!(prj.pages[0].wires.len(), 3);
    assert_eq!(connections(&prj), nets);

    let mut prj = Project::default();
    sym(&mut prj, "no", p(40.0, 40.0));
    sym(&mut prj, "no", p(40.0, 120.0));
    let id = wire(&mut prj, top, bottom);
    move_selection(&mut prj, 0, &BTreeSet::from([id]), p(0.0, 8.0));
    assert_eq!((the_wire(&prj, id).a, the_wire(&prj, id).b), (top, bottom), "held at both ends: not along itself");
    assert_eq!(prj.pages[0].wires.len(), 1);
}

#[test]
fn other_wires_at_the_connection_point_stay_there() {
    let PeWire { mut prj, pin, pe, .. } = pe_wire();
    let other = wire(&mut prj, pin, p(0.0, 36.0));
    move_selection(&mut prj, 0, &BTreeSet::from([pe]), p(0.0, -16.0));
    assert_eq!((the_wire(&prj, other).a, the_wire(&prj, other).b), (pin, p(0.0, 36.0)));
    assert_eq!(ends_at(&prj, pin), 2, "the other wire and the leg");
}

#[test]
fn without_keeping_connections_the_selection_leaves_them() {
    let PeWire { mut prj, pin, pe, .. } = pe_wire();
    let wires = prj.pages[0].wires.len();
    assert!(!Moving::keeping(&prj, 0, &BTreeSet::from([pe]), false).keeps());
    move_selection_keeping(&mut prj, 0, &BTreeSet::from([pe]), p(0.0, -16.0), false);
    assert_eq!((the_wire(&prj, pe).a, the_wire(&prj, pe).b), (p(40.0, 20.0), p(120.0, 20.0)));
    assert_eq!(ends_at(&prj, pin), 0, "off the connection point");
    assert_eq!(prj.pages[0].wires.len(), wires, "no leg");

    let mut prj = Project::default();
    let moved = sym(&mut prj, "no", p(40.0, 120.0));
    let id = wire(&mut prj, p(40.0, 44.0), p(40.0, 116.0));
    move_selection_keeping(&mut prj, 0, &BTreeSet::from([moved]), p(40.0, 0.0), false);
    assert_eq!((the_wire(&prj, id).a, the_wire(&prj, id).b), (p(40.0, 44.0), p(40.0, 116.0)), "the wire stays where it is");
}

#[test]
fn a_dragged_wire_end_leaves_its_connection_point() {
    let PeWire { mut prj, pin, pe, .. } = pe_wire();
    let other = wire(&mut prj, pin, p(0.0, 36.0));
    assert!(move_wire_end(&mut prj, 0, pe, true, p(60.0, 36.0)));
    assert_eq!((the_wire(&prj, pe).a, the_wire(&prj, pe).b), (p(60.0, 36.0), p(120.0, 36.0)));
    assert_eq!((the_wire(&prj, other).a, the_wire(&prj, other).b), (pin, p(0.0, 36.0)), "the other wire stays");
    let net = openecraft_core::netlist::Netlist::build(&prj, false);
    assert_ne!(net.wire_net[&pe], net.wire_net[&other], "disconnected");

    // Off the line: the wire bends to stay square and connects where the end is put.
    assert!(move_wire_end(&mut prj, 0, pe, true, pin + p(0.0, -16.0)));
    assert!(square(&prj), "{:?}", prj.pages[0].wires);
    assert!(prj.pages[0].wires.iter().any(|w| w.a.same(pin + p(0.0, -16.0)) || w.b.same(pin + p(0.0, -16.0))));
    assert!(!move_wire_end(&mut prj, 0, 999, true, pin), "no such wire");
}

#[test]
fn drops_slide_along_a_rail_moved_along_itself() {
    let mut prj = Project::default();
    sym(&mut prj, "no", p(40.0, 40.0));
    let rail = wire(&mut prj, p(40.0, 36.0), p(200.0, 36.0));
    sym(&mut prj, "no", p(120.0, 80.0));
    let drop = wire(&mut prj, p(120.0, 36.0), p(120.0, 76.0));
    let nets = connections(&prj);
    let start = prj.clone();
    move_selection(&mut prj, 0, &BTreeSet::from([rail]), p(-16.0, 0.0));
    assert!(square(&prj), "{:?}", prj.pages[0].wires);
    assert_eq!((the_wire(&prj, rail).a, the_wire(&prj, rail).b), (p(40.0, 36.0), p(184.0, 36.0)), "held at the connection point");
    assert_eq!((the_wire(&prj, drop).a, the_wire(&prj, drop).b), (p(120.0, 36.0), p(120.0, 76.0)), "the drop stays");
    assert_eq!(connections(&prj), nets);

    let mut prj = start;
    move_selection(&mut prj, 0, &BTreeSet::from([rail]), p(-16.0, -8.0));
    assert!(square(&prj), "{:?}", prj.pages[0].wires);
    assert_eq!((the_wire(&prj, drop).a, the_wire(&prj, drop).b), (p(120.0, 28.0), p(120.0, 76.0)), "longer, still straight");
    assert_eq!(connections(&prj), nets);
}

#[test]
fn a_leg_that_would_touch_a_neighbouring_connection_point_becomes_a_jog() {
    let mut prj = Project::default();
    sym(&mut prj, "no", p(40.0, 80.0));
    sym(&mut prj, "no", p(48.0, 80.0));
    wire(&mut prj, p(0.0, 8.0), p(200.0, 8.0));
    let id = wire(&mut prj, p(48.0, 8.0), p(48.0, 76.0));
    let nets = connections(&prj);
    move_selection(&mut prj, 0, &BTreeSet::from([id]), p(-8.0, 0.0));
    assert!(square(&prj), "{:?}", prj.pages[0].wires);
    assert_eq!(connections(&prj), nets, "{:?}", prj.pages[0].wires);
    assert_eq!(ends_at(&prj, p(40.0, 76.0)), 0, "the neighbour stays free");
    assert_eq!(ends_at(&prj, p(48.0, 76.0)), 1, "still on its connection point");
}

#[test]
fn a_straightened_step_is_one_wire() {
    let mut prj = Project::default();
    wire(&mut prj, p(40.0, 40.0), p(60.0, 40.0));
    wire(&mut prj, p(60.0, 40.0), p(60.0, 48.0));
    let end = wire(&mut prj, p(60.0, 48.0), p(80.0, 48.0));
    move_selection(&mut prj, 0, &BTreeSet::from([end]), p(0.0, -8.0));
    let wires = &prj.pages[0].wires;
    assert_eq!(wires.len(), 1, "{wires:?}");
    let (a, b) = (wires[0].a, wires[0].b);
    assert!((a.same(p(40.0, 40.0)) && b.same(p(80.0, 40.0))) || (a.same(p(80.0, 40.0)) && b.same(p(40.0, 40.0))), "{wires:?}");
}

#[test]
fn a_move_joins_only_the_wires_it_changed() {
    let mut prj = Project::default();
    wire(&mut prj, p(40.0, 80.0), p(60.0, 80.0));
    wire(&mut prj, p(60.0, 80.0), p(80.0, 80.0));
    let moved = wire(&mut prj, p(40.0, 120.0), p(60.0, 120.0));
    move_selection(&mut prj, 0, &BTreeSet::from([moved]), p(8.0, 0.0));
    assert_eq!(prj.pages[0].wires.len(), 3);
}

#[test]
fn a_wire_drawn_in_line_joins_the_wire_it_continues() {
    let mut prj = Project::default();
    let old = wire(&mut prj, p(40.0, 40.0), p(60.0, 40.0));
    wire(&mut prj, p(80.0, 40.0), p(100.0, 40.0));
    let before = shapes(&prj.pages[0]);
    let new = wire(&mut prj, p(60.0, 40.0), p(80.0, 40.0));
    let joins = join_changed(&prj.symbol_table(), &mut prj.pages[0], &before);
    assert_eq!(prj.pages[0].wires.len(), 1);
    assert_eq!(joined_into(&joins, new), old);
    let w = the_wire(&prj, old);
    assert_eq!((w.a.x.min(w.b.x), w.a.x.max(w.b.x)), (40.0, 100.0));
}

/// A sensor put onto a wire stayed unconnected, the wire running across it (Discord):
/// the wire is cut at its connection points and the piece across the symbol goes.
#[test]
fn a_symbol_put_onto_a_wire_is_inserted_into_it() {
    let mut prj = Project::default();
    let top = sym(&mut prj, "no", p(40.0, 20.0));
    let bottom = sym(&mut prj, "lamp", p(40.0, 100.0));
    let run = wire(&mut prj, p(40.0, 24.0), p(40.0, 96.0));
    prj.pages[0].wires[0].color = "BU".into();
    prj.fix_next_id();
    openecraft_core::conndef::set_number(&mut prj, &[(0, run)], "28", false);
    let number = |prj: &Project, id: u64| openecraft_core::wirenum::wire_numbers(prj, &openecraft_core::netlist::Netlist::build(prj, false), None).get(&id).cloned().unwrap_or_default();
    let sensor = sym(&mut prj, "prox", p(40.0, 60.0));
    assert_eq!(insert_into_wires(&mut prj, 0, &BTreeSet::from([sensor])), 1);
    let pins = symbol_pins(&prj, &prj.symbol_table(), sensor);
    assert_eq!((the_wire(&prj, run).a, the_wire(&prj, run).b), (p(40.0, 24.0), pins[0]));
    assert_eq!(number(&prj, run), "", "an automatic number goes with the old connection");
    let added = prj.pages[0].wires.iter().find(|w| w.id != run).unwrap();
    assert_eq!((added.a, added.b), (pins[1], p(40.0, 96.0)));
    assert_eq!((added.color.as_str(), number(&prj, added.id).as_str()), ("BU", ""), "a new connection with the properties of the wire");
    assert!(prj.pages[0].conn_defs.is_empty());
    let mut want = vec![vec![(top, 1), (sensor, 0)], vec![(bottom, 0), (sensor, 1)]];
    want.iter_mut().for_each(|g| g.sort());
    want.sort();
    assert_eq!(connections(&prj), want);
    assert_eq!(insert_into_wires(&mut prj, 0, &BTreeSet::from([sensor])), 0, "inserted already");
    // A number set by hand stays on the wire.
    let lower = wire(&mut prj, p(40.0, 104.0), p(40.0, 180.0));
    prj.fix_next_id();
    openecraft_core::conndef::set_number(&mut prj, &[(0, lower)], "W7", true);
    // Inserted where the point is: it goes onto the kept piece.
    let lamp = sym(&mut prj, "lamp", p(40.0, 142.0));
    assert_eq!(insert_into_wires(&mut prj, 0, &BTreeSet::from([lamp])), 1);
    assert_eq!(number(&prj, lower), "W7");
    assert_eq!(prj.pages[0].conn_defs.iter().map(|c| (c.line, c.t)).collect::<Vec<_>>(), [(lower, 0.5)]);
    // Regression: also where the symbol is nearer to the start and the point was on the new piece.
    let next = wire(&mut prj, p(80.0, 104.0), p(80.0, 300.0));
    openecraft_core::conndef::set_number(&mut prj, &[(0, next)], "W8", true);
    let lamp = sym(&mut prj, "lamp", p(80.0, 124.0));
    assert_eq!(insert_into_wires(&mut prj, 0, &BTreeSet::from([lamp])), 1);
    assert_eq!(number(&prj, next), "W8");
}

/// Points on a wire cut by an inserted symbol: one before the cut stays on the kept
/// piece, one after it goes to the new piece, both with the share of their piece; one
/// under the symbol keeps its line and is reported.
#[test]
fn points_stay_on_their_piece_of_a_wire_split_by_a_symbol() {
    let mut prj = Project::default();
    sym(&mut prj, "no", p(40.0, 20.0));
    sym(&mut prj, "lamp", p(40.0, 100.0));
    let run = wire(&mut prj, p(40.0, 24.0), p(40.0, 96.0));
    let (before, after, under) = (point(&mut prj, p(40.0, 32.0)), point(&mut prj, p(40.0, 88.0)), point(&mut prj, p(40.0, 60.0)));
    let sensor = sym(&mut prj, "prox", p(40.0, 60.0));
    assert_eq!(insert_into_wires(&mut prj, 0, &BTreeSet::from([sensor])), 1);
    let added = prj.pages[0].wires.iter().find(|w| w.id != run).unwrap().id;
    assert_eq!(line_of(&prj, before).0, run);
    assert_eq!(line_of(&prj, after).0, added);
    assert_bound(&prj, before);
    assert_bound(&prj, after);
    assert_eq!(line_of(&prj, under).0, run);
    let orphans = conndef::orphans(&prj);
    assert_eq!(orphans.iter().map(|i| i.target).collect::<Vec<_>>(), [Some((0, under))]);
}

/// A point behind the cut goes to the added piece, also where another wire crosses it.
#[test]
fn a_point_on_a_crossing_goes_to_its_piece_of_a_split_wire() {
    let mut prj = Project::default();
    sym(&mut prj, "no", p(40.0, 20.0));
    sym(&mut prj, "lamp", p(40.0, 100.0));
    let cross = wire(&mut prj, p(20.0, 88.0), p(60.0, 88.0));
    let run = wire(&mut prj, p(40.0, 24.0), p(40.0, 96.0));
    let cd = point(&mut prj, p(40.0, 88.0));
    let c = prj.pages[0].conn_defs.iter_mut().find(|c| c.id == cd).unwrap();
    c.line = run;
    let sensor = sym(&mut prj, "prox", p(40.0, 60.0));
    assert_eq!(insert_into_wires(&mut prj, 0, &BTreeSet::from([sensor])), 1);
    let added = prj.pages[0].wires.iter().find(|w| w.id != run && w.id != cross).unwrap().id;
    assert_eq!(line_of(&prj, cd).0, added);
}

/// A point where another wire crosses its line stays there when something else moves.
#[test]
fn a_connection_point_on_a_crossing_stays_where_it_is() {
    let mut prj = Project::default();
    wire(&mut prj, p(80.0, 0.0), p(80.0, 80.0));
    let id = wire(&mut prj, p(40.0, 40.0), p(120.0, 40.0));
    let other = wire(&mut prj, p(40.0, 160.0), p(120.0, 160.0));
    let cd = point(&mut prj, p(80.0, 40.0));
    let c = prj.pages[0].conn_defs.iter_mut().find(|c| c.id == cd).unwrap();
    c.line = id;
    move_selection(&mut prj, 0, &BTreeSet::from([other]), p(0.0, 8.0));
    assert_eq!((point_pos(&prj, cd), line_of(&prj, cd)), (p(80.0, 40.0), (id, 0.5)));
}

#[test]
fn a_connection_point_goes_along_with_a_bent_wire() {
    let mut prj = Project::default();
    let id = wire(&mut prj, p(40.0, 40.0), p(120.0, 40.0));
    let w = prj.pages[0].wires.iter_mut().find(|w| w.id == id).unwrap();
    w.bend = Some([p(0.0, 20.0), p(0.0, 20.0)]);
    let at = w.at_share(0.25);
    let cd = point(&mut prj, at);
    move_selection(&mut prj, 0, &BTreeSet::from([id]), p(0.0, 24.0));
    assert!(point_pos(&prj, cd).dist(at + p(0.0, 24.0)) < 0.01, "{:?}", point_pos(&prj, cd));
    let (line, t) = line_of(&prj, cd);
    assert!(line == id && (t - 0.25).abs() < 1e-3, "{t}");
}

/// Joined wires: the points of both go to the wire they form, at their share of it.
#[test]
fn points_of_joined_wires_go_to_the_joined_wire() {
    let mut prj = Project::default();
    let first = wire(&mut prj, p(0.0, 40.0), p(40.0, 40.0));
    let second = wire(&mut prj, p(40.0, 40.0), p(80.0, 40.0));
    let (a, b) = (point(&mut prj, p(20.0, 40.0)), point(&mut prj, p(60.0, 40.0)));
    assert_eq!((line_of(&prj, a), line_of(&prj, b)), ((first, 0.5), (second, 0.5)));
    assert_eq!(merge_collinear(&Symbols::default(), &mut prj.pages[0]), 1);
    assert_eq!((line_of(&prj, a), line_of(&prj, b)), ((first, 0.25), (first, 0.75)));
}

#[test]
fn a_symbol_moved_onto_a_wire_is_inserted_into_it() {
    let mut prj = Project::default();
    wire(&mut prj, p(40.0, 20.0), p(40.0, 100.0));
    let sensor = sym(&mut prj, "prox", p(80.0, 60.0));
    move_selection(&mut prj, 0, &BTreeSet::from([sensor]), p(-40.0, 0.0));
    let mut ends: Vec<(P, P)> = prj.pages[0].wires.iter().map(|w| (w.a, w.b)).collect();
    ends.sort_by(|x, y| x.0.y.total_cmp(&y.0.y));
    assert_eq!(ends, vec![(p(40.0, 20.0), p(40.0, 56.0)), (p(40.0, 64.0), p(40.0, 100.0))]);
}

#[test]
fn a_wire_stays_where_a_symbol_on_it_is_not_in_its_course() {
    let mut prj = Project::default();
    // The upper poles of a three pole contact on a rail face up, not along it.
    let contact = sym(&mut prj, "main3", p(100.0, 100.0));
    let upper: Vec<P> = symbol_pins(&prj, &prj.symbol_table(), contact).into_iter().filter(|q| q.y < 100.0).collect();
    let (lo, hi) = (upper.iter().map(|q| q.x).fold(f32::MAX, f32::min), upper.iter().map(|q| q.x).fold(f32::MIN, f32::max));
    wire(&mut prj, p(lo - 20.0, upper[0].y), p(hi + 20.0, upper[0].y));
    // A branch leaves the wire between the connection points of the sensor.
    wire(&mut prj, p(40.0, 20.0), p(40.0, 100.0));
    wire(&mut prj, p(40.0, 60.0), p(20.0, 60.0));
    let sensor = sym(&mut prj, "prox", p(40.0, 60.0));
    let before = prj.pages[0].wires.clone();
    assert_eq!(insert_into_wires(&mut prj, 0, &BTreeSet::from([contact, sensor])), 0);
    assert_eq!(prj.pages[0].wires, before);
}

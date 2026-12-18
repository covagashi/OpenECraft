use openecraft_core::conndef::{self, Index};
use openecraft_core::geom::{p, P};
use openecraft_core::model::*;
use openecraft_core::netlist::{connections, Connection, NetQueries, Netlist};
use openecraft_core::routing;
use std::collections::BTreeSet;
use openecraft_core::sample::{demo_project, EXAMPLES};
use openecraft_core::wirenum;

/// The demo and every example project, with an adopted point on the label wire of each
/// numbered connection that gives its number, applied.
fn with_points() -> Vec<(&'static str, Project)> {
    let mut v: Vec<(&str, Project)> = vec![("demo", demo_project())];
    v.extend(EXAMPLES.iter().map(|e| (e.key, (e.build)())));
    for (_, prj) in &mut v {
        let open = Netlist::build(prj, false);
        let mut placed = Vec::new();
        for unit in wirenum::units(prj, &open).iter().filter(|u| !u.pins.is_empty()) {
            let Some(&(pi, _)) = unit.wires.first() else { continue };
            let Some(w) = wirenum::label_wire(&prj.pages[pi], pi, unit) else { continue };
            let mut cd = conndef::adopt(prj, &open, pi, w.point_at(0.5));
            cd.number = wirenum::number_of(prj, unit);
            placed.push((pi, cd));
        }
        for (pi, mut cd) in placed {
            cd.id = prj.new_id();
            prj.pages[pi].conn_defs.push(cd);
        }
        conndef::apply_all(prj);
    }
    v
}

/// Decision 8 of plan 2.20, after PR 4: the numbers of the samples are on points placed
/// for them, one per numbered connection; points placed by hand that give the same values
/// change nothing.
#[test]
fn reading_the_points_equals_reading_the_wires_in_every_sample() {
    let mut placed = 0;
    let mut numbered = 0;
    for (key, prj) in with_points() {
        let mut bare = prj.clone();
        bare.pages.iter_mut().for_each(|pg| pg.conn_defs.retain(|c| c.hidden));
        let (nl, open) = (Netlist::build(&prj, true), Netlist::build(&prj, false));
        placed += prj.pages.iter().map(|pg| pg.conn_defs.iter().filter(|c| !c.hidden).count()).sum::<usize>();
        assert_eq!(connections(&prj, &nl, &open), connections(&bare, &nl, &open), "{key}: connections");
        let (index, bare_index) = (Index::all(&prj), Index::all(&bare));
        for unit in wirenum::units(&prj, &open) {
            let number = wirenum::number_of(&bare, &unit);
            assert_eq!(wirenum::number_of(&prj, &unit), number, "{key}: number of {:?}", unit.wires);
            let given = conndef::values_of(&conndef::definition_points_of(&index, &unit.wires)).number;
            assert!(given.text.is_empty() || given.text == number, "{key}: point {given:?} on {number}");
            let carriers = conndef::definition_points_of(&bare_index, &unit.wires).len();
            assert_eq!(carriers, usize::from(!number.is_empty()), "{key}: points of {number}");
            numbered += carriers;
        }
    }
    assert!(placed > 100, "{placed} points");
    assert!(numbered > 100, "{numbered} numbers on points");
}

fn sym(prj: &mut Project, key: &str, pos: P) -> u64 {
    let id = prj.new_id();
    prj.pages[0].symbols.push(SymbolInst { id, sym: key.into(), pos, ..Default::default() });
    id
}

fn pins(prj: &Project, id: u64) -> Vec<P> {
    let s = prj.pages[0].symbols.iter().find(|s| s.id == id).unwrap();
    let def = prj.symbol(&s.sym).unwrap();
    (0..def.pins.len()).map(|i| def.pin_world(i, s.pos, s.rot, s.mirror)).collect()
}

fn wire(prj: &mut Project, a: P, b: P) -> u64 {
    let id = prj.new_id();
    prj.pages[0].wires.push(Wire { id, a, b, ..Default::default() });
    id
}

/// A point with `number` only, bound to the wire under `pos`.
fn point(prj: &mut Project, pos: P, number: &str) -> u64 {
    let id = prj.new_id();
    let mut c = ConnDef { id, pos, number: number.into(), ..Default::default() };
    c.bind(&prj.pages[0].wires);
    assert_ne!(c.line, 0, "no wire at {pos:?}");
    prj.pages[0].conn_defs.push(c);
    id
}

fn the_point(prj: &Project, id: u64) -> &ConnDef {
    prj.pages[0].conn_defs.iter().find(|c| c.id == id).unwrap()
}

/// The connections through the incremental queries and through a full build, equal; the
/// connection that carries the point `id` has `number`, read from the point alone.
#[allow(deprecated)]
fn read(prj: &Project, q: &mut NetQueries, id: u64, number: &str, step: &str) -> Vec<Connection> {
    let c = the_point(prj, id);
    assert!(prj.pages[0].wires.iter().any(|w| w.id == c.line && c.lies_on(w)), "{step}: {c:?}");
    let (nl, open) = (Netlist::build(prj, true), Netlist::build(prj, false));
    let full = connections(prj, &nl, &open);
    q.sync(prj);
    let (qnl, qopen) = q.netlists(prj);
    assert_eq!(*q.connections(prj, &qnl, &qopen), full, "{step}: incremental and full build");
    let carrying: Vec<&Connection> = full.iter().filter(|x| x.wires.contains(&(0, c.line))).collect();
    assert!(!carrying.is_empty(), "{step}: no connection on line {}", c.line);
    assert!(carrying.iter().all(|x| x.number == number), "{step}: {carrying:?}");
    assert!(prj.pages[0].wires.iter().all(|w| w.number.is_empty()), "{step}: a number on a wire");
    full
}

/// The done-when test of plan 2.20: a number set on a definition point holds through
/// edits to the line, with no `conndef::apply` between them.
#[test]
fn a_number_on_a_point_survives_edits_to_the_line() {
    let mut prj = Project::default();
    let top = sym(&mut prj, "no", p(40.0, 20.0));
    let lamp = sym(&mut prj, "lamp", p(40.0, 100.0));
    let (a, b) = (pins(&prj, top)[1], pins(&prj, lamp)[0]);
    let line = wire(&mut prj, a, b);
    let id = point(&mut prj, p(40.0, 40.0), "W7");
    let mut q = NetQueries::default();
    let first = read(&prj, &mut q, id, "W7", "placed");
    assert_eq!(first.len(), 1);

    routing::move_selection(&mut prj, 0, &BTreeSet::from([top, lamp, line]), p(40.0, 0.0));
    read(&prj, &mut q, id, "W7", "moved");
    routing::move_selection(&mut prj, 0, &BTreeSet::from([lamp]), p(0.0, 40.0));
    read(&prj, &mut q, id, "W7", "stretched");
    prj.wire_settings.reroute = true;
    routing::move_selection(&mut prj, 0, &BTreeSet::from([lamp]), p(40.0, 0.0));
    assert!(prj.pages[0].wires.len() > 1, "a course with corners: {:?}", prj.pages[0].wires);
    read(&prj, &mut q, id, "W7", "rerouted");
    routing::move_selection(&mut prj, 0, &BTreeSet::from([lamp]), p(-40.0, 0.0));
    prj.wire_settings.reroute = false;
    assert_eq!(prj.pages[0].wires.len(), 1, "straight again: {:?}", prj.pages[0].wires);
    read(&prj, &mut q, id, "W7", "rerouted back");

    // A symbol put onto the line below the point splits it: the other piece is a new
    // connection without a number.
    let (from, to) = (pins(&prj, top)[1], pins(&prj, lamp)[0]);
    let at = p(from.x, (the_point(&prj, id).pos.y + to.y) / 2.0);
    let sensor = sym(&mut prj, "prox", at);
    assert_eq!(routing::insert_into_wires(&mut prj, 0, &BTreeSet::from([sensor])), 1);
    let split = read(&prj, &mut q, id, "W7", "split");
    assert_eq!(split.len(), 2);
    let line = the_point(&prj, id).line;
    assert!(split.iter().filter(|c| !c.wires.contains(&(0, line))).all(|c| c.number.is_empty()), "{split:?}");

    // Deleted again, the gap closed and the pieces joined in line.
    let gap = pins(&prj, sensor);
    prj.pages[0].symbols.retain(|s| s.id != sensor);
    wire(&mut prj, gap[0], gap[1]);
    assert_eq!(routing::merge_collinear(&prj.symbol_table(), &mut prj.pages[0]), 2);
    let joined = read(&prj, &mut q, id, "W7", "joined");
    assert_eq!(joined.len(), 1);

    // The far end reconnected to another lamp: another connection, the same number.
    let other = sym(&mut prj, "lamp", p(120.0, 140.0));
    let (end, to) = (pins(&prj, lamp)[0], pins(&prj, other)[0]);
    let w = prj.pages[0].wires.iter().find(|w| w.a.same(end) || w.b.same(end)).unwrap();
    let (w, is_a) = (w.id, w.a.same(end));
    assert!(routing::move_wire_end(&mut prj, 0, w, is_a, to));
    let moved = read(&prj, &mut q, id, "W7", "reconnected");
    assert_eq!(moved.len(), 1);
    assert_ne!(moved[0].key, joined[0].key, "another connection");
}

/// Decision 6 of plan 2.20: on an untraced net of three connection points the point
/// numbers every connection of the net.
#[test]
fn a_point_numbers_every_connection_of_an_untraced_net() {
    let mut prj = Project::default();
    let devices: Vec<u64> = [40.0, 80.0, 120.0].into_iter().map(|x| sym(&mut prj, "no", p(x, 20.0))).collect();
    wire(&mut prj, p(40.0, 60.0), p(120.0, 60.0));
    for d in &devices {
        let q = pins(&prj, *d)[1];
        wire(&mut prj, q, p(q.x, 60.0));
    }
    point(&mut prj, p(80.0, 40.0), "W3");
    let (nl, open) = (Netlist::build(&prj, true), Netlist::build(&prj, false));
    let conns = connections(&prj, &nl, &open);
    assert_eq!(conns.len(), 2, "{conns:?}");
    assert!(conns.iter().all(|c| !c.route_traced && c.number == "W3"), "{conns:?}");
}

/// Regression: on a traced route the point numbers the part that carries one number, so
/// that every reader agrees (a route looped from A over B to C is one connection).
#[test]
fn a_point_numbers_the_whole_unit_of_a_traced_route() {
    let mut prj = Project::default();
    prj.pages[0].values.insert("page.use_drawn_wire_targets".into(), "true".into());
    let devices: Vec<u64> = [40.0, 80.0, 120.0].into_iter().map(|x| sym(&mut prj, "lamp", p(x, 100.0))).collect();
    let ends: Vec<P> = devices.iter().map(|d| pins(&prj, *d)[0]).collect();
    wire(&mut prj, ends[0], p(ends[0].x, 60.0));
    wire(&mut prj, p(ends[0].x, 60.0), p(ends[1].x, 60.0));
    wire(&mut prj, p(ends[1].x, 60.0), ends[1]);
    wire(&mut prj, ends[1], p(ends[1].x + 8.0, ends[1].y));
    wire(&mut prj, p(ends[1].x + 8.0, ends[1].y), p(ends[1].x + 8.0, 60.0));
    wire(&mut prj, p(ends[1].x + 8.0, 60.0), p(ends[2].x, 60.0));
    wire(&mut prj, p(ends[2].x, 60.0), ends[2]);
    point(&mut prj, p(60.0, 60.0), "W7");
    let (nl, open) = (Netlist::build(&prj, true), Netlist::build(&prj, false));
    let conns = connections(&prj, &nl, &open);
    assert_eq!(conns.len(), 2, "{conns:?}");
    assert!(conns.iter().all(|c| c.route_traced), "{conns:?}");
    for c in &conns {
        let unit = wirenum::unit_of_wire(&prj, &open, c.wires[0].1).unwrap();
        assert_eq!((c.number.as_str(), wirenum::number_of(&prj, &unit).as_str()), ("W7", "W7"), "{c:?}");
    }
}

/// A number on a point is set by hand: renumbering keeps it and gives it to no other
/// connection.
#[test]
fn renumbering_keeps_the_number_of_a_point_and_never_repeats_it() {
    let mut prj = Project::default();
    let mut lines = Vec::new();
    for x in [40.0, 120.0] {
        let top = sym(&mut prj, "no", p(x, 20.0));
        let lamp = sym(&mut prj, "lamp", p(x, 100.0));
        let (a, b) = (pins(&prj, top)[1], pins(&prj, lamp)[0]);
        lines.push(wire(&mut prj, a, b));
    }
    let number = |prj: &Project, line: u64| {
        let open = Netlist::build(prj, false);
        wirenum::number_of(prj, &wirenum::unit_of_wire(prj, &open, line).unwrap())
    };
    let renumber = |prj: &mut Project| {
        let (open, nl) = (Netlist::build(prj, false), Netlist::build(prj, true));
        wirenum::renumber(prj, &open, &nl, false)
    };
    let mut bare = prj.clone();
    assert_eq!(renumber(&mut bare), 2);
    let first = number(&bare, lines[0]);
    assert!(!first.is_empty());
    // The second connection carries the number the first one got.
    let id = point(&mut prj, p(120.0, 40.0), &first);
    assert_eq!(renumber(&mut prj), 1, "the connection of the point is fixed");
    assert_eq!(number(&prj, lines[1]), first);
    assert_ne!(number(&prj, lines[0]), first, "used by the point");
    assert!(!number(&prj, lines[0]).is_empty());
    assert_eq!(the_point(&prj, id).number, first);
}

/// A symbol put onto the line above the point: the point moves to the new piece and
/// its number with it; the kept piece is the new connection without a number.
#[test]
fn the_number_follows_a_point_after_the_cut() {
    let mut prj = Project::default();
    let top = sym(&mut prj, "no", p(40.0, 20.0));
    let lamp = sym(&mut prj, "lamp", p(40.0, 140.0));
    let (a, b) = (pins(&prj, top)[1], pins(&prj, lamp)[0]);
    let line = wire(&mut prj, a, b);
    let id = point(&mut prj, p(40.0, 120.0), "W7");
    let mut q = NetQueries::default();
    read(&prj, &mut q, id, "W7", "placed");
    let sensor = sym(&mut prj, "prox", p(40.0, 60.0));
    assert_eq!(routing::insert_into_wires(&mut prj, 0, &BTreeSet::from([sensor])), 1);
    let split = read(&prj, &mut q, id, "W7", "split");
    assert_ne!(the_point(&prj, id).line, line, "on the new piece");
    assert_eq!(split.len(), 2);
    assert!(split.iter().filter(|c| c.wires.contains(&(0, line))).all(|c| c.number.is_empty()), "{split:?}");
}

/// A point stays on its line, and so keeps its number, when a symbol at the end of the
/// line is rotated, mirrored or aligned and when the line itself is dragged across.
#[test]
fn a_point_holds_through_rotating_mirroring_and_dragging_the_line() {
    let mut prj = Project::default();
    let top = sym(&mut prj, "no", p(40.0, 20.0));
    let lamp = sym(&mut prj, "lamp", p(40.0, 100.0));
    let (a, b) = (pins(&prj, top)[1], pins(&prj, lamp)[0]);
    let line = wire(&mut prj, a, b);
    let id = point(&mut prj, p(40.0, 60.0), "W7");
    let mut q = NetQueries::default();
    read(&prj, &mut q, id, "W7", "placed");
    routing::rotate(&mut prj, 0, &BTreeSet::from([lamp]));
    read(&prj, &mut q, id, "W7", "rotated");
    routing::rotate_back(&mut prj, 0, &BTreeSet::from([lamp]));
    read(&prj, &mut q, id, "W7", "rotated back");
    routing::mirror(&mut prj, 0, &BTreeSet::from([top]));
    read(&prj, &mut q, id, "W7", "mirrored");
    let beside = sym(&mut prj, "no", p(64.0, 100.0));
    assert!(openecraft_core::arrange::align(&mut prj, 0, &BTreeSet::from([lamp, beside]), openecraft_core::arrange::Align::Right) > 0);
    read(&prj, &mut q, id, "W7", "aligned");
    let held = the_point(&prj, id).line;
    routing::move_selection(&mut prj, 0, &BTreeSet::from([held]), p(24.0, 0.0));
    read(&prj, &mut q, id, "W7", "dragged across");
    assert!(prj.pages[0].wires.iter().any(|w| w.id == line));
}

/// Decision 7 of plan 2.20 (PR 5): two points on a line joined from two give different
/// numbers; the one nearer the source of the connection wins in every reader, though its
/// ID is the higher one, and the check reports the connection once.
#[test]
fn two_points_on_a_joined_line_give_the_value_nearer_the_source_and_one_issue() {
    let mut prj = Project::default();
    let top = sym(&mut prj, "no", p(40.0, 20.0));
    let lamp = sym(&mut prj, "lamp", p(40.0, 100.0));
    prj.pages[0].symbols[0].tag = "-S1".into();
    prj.pages[0].symbols[1].tag = "-S2".into();
    let (a, b) = (pins(&prj, top)[1], pins(&prj, lamp)[0]);
    let mid = p(a.x, (a.y + b.y) / 2.0);
    wire(&mut prj, a, mid);
    wire(&mut prj, mid, b);
    let far = point(&mut prj, p(a.x, b.y - 5.0), "W2");
    let near = point(&mut prj, p(a.x, a.y + 5.0), "W1");
    assert!(near > far);
    assert_eq!(routing::merge_collinear(&prj.symbol_table(), &mut prj.pages[0]), 1);
    assert_eq!(prj.pages[0].wires.len(), 1);
    assert_eq!(the_point(&prj, near).line, the_point(&prj, far).line, "both on the joined line");

    let mut q = NetQueries::default();
    let conns = read(&prj, &mut q, near, "W1", "joined");
    assert_eq!(conns.len(), 1);
    assert_eq!(prj.pages[0].symbols[conns[0].a.sym].id, top, "the source");
    let open = Netlist::build(&prj, false);
    let unit = &open.nets[open.wire_net[&the_point(&prj, near).line]];
    assert_eq!(wirenum::number_of(&prj, unit), "W1");
    let nl = Netlist::build(&prj, true);
    let rows = openecraft_core::tables::rows(&prj, &nl, &open, openecraft_core::tables::TableKind::Connections);
    assert_eq!(rows.iter().map(|r| r.cells[3].as_str()).collect::<Vec<_>>(), ["W1"]);

    let issues = conndef::conflicts(&prj, &open);
    assert_eq!(issues.iter().map(|i| i.target).collect::<Vec<_>>(), [Some((0, far))], "one issue, on the point that loses");
    let check = openecraft_analysis::checks::builtin().into_iter().find(|c| c.name == "conflicting_definition_points").unwrap();
    assert_eq!((check.run)(&prj, &openecraft_core::analysis::Analysis::build(&prj)).unwrap().len(), 1);

    // The same values say nothing.
    prj.pages[0].conn_defs.iter_mut().for_each(|c| c.number = "W1".into());
    assert!(conndef::conflicts(&prj, &open).is_empty());

    // The colour nearer the source goes onto the wire, applied in any order.
    for (id, color) in [(far, "RD"), (near, "BU")] {
        prj.pages[0].conn_defs.iter_mut().find(|c| c.id == id).unwrap().color = color.into();
    }
    conndef::apply_all(&mut prj);
    assert_eq!(prj.pages[0].wires[0].color, "BU");
    assert_eq!(connections(&prj, &nl, &open)[0].color, "BU");
    assert_eq!(conndef::conflicts(&prj, &open).iter().map(|i| i.target).collect::<Vec<_>>(), [Some((0, far))]);
}

/// Numbered per wire, points on two wires of one connection still give it one colour.
#[test]
fn numbered_per_wire_the_colours_of_a_connection_still_conflict() {
    let mut prj = Project::default();
    prj.wire_numbering.per = NumberPer::Wire;
    let top = sym(&mut prj, "no", p(40.0, 20.0));
    let lamp = sym(&mut prj, "lamp", p(40.0, 100.0));
    let other = sym(&mut prj, "lamp", p(100.0, 100.0));
    let (a, b, c) = (pins(&prj, top)[1], pins(&prj, lamp)[0], pins(&prj, other)[0]);
    wire(&mut prj, a, b);
    wire(&mut prj, b, c);
    let blue = point(&mut prj, p(a.x, (a.y + b.y) / 2.0), "");
    let red = point(&mut prj, p((b.x + c.x) / 2.0, b.y + (c.y - b.y) / 2.0), "");
    for (id, color) in [(blue, "BU"), (red, "RD")] {
        prj.pages[0].conn_defs.iter_mut().find(|c| c.id == id).unwrap().color = color.into();
    }
    let open = Netlist::build(&prj, false);
    assert_eq!(wirenum::units_of(&prj, &open.nets[open.wire_net[&the_point(&prj, blue).line]]).len(), 2, "a number per wire");
    assert_eq!(conndef::conflicts(&prj, &open).iter().map(|i| i.target).collect::<Vec<_>>(), [Some((0, red))]);
    // Their numbers may differ.
    prj.pages[0].conn_defs.iter_mut().for_each(|c| (c.color, c.number) = (String::new(), c.id.to_string()));
    assert!(conndef::conflicts(&prj, &open).is_empty());
}

/// A point planned for a connection that is drawn since is reported: it is not read.
#[test]
fn a_planned_point_of_a_drawn_connection_is_reported() {
    let mut prj = Project::default();
    let top = sym(&mut prj, "no", p(40.0, 20.0));
    let lamp = sym(&mut prj, "lamp", p(40.0, 100.0));
    let id = prj.new_id();
    prj.pages[0].conn_defs.push(ConnDef { id, from: Some(conndef::PinKey(top, 1)), to: Some(conndef::PinKey(lamp, 0)), color: "VT".into(), ..Default::default() });
    let (nl, open) = (Netlist::build(&prj, true), Netlist::build(&prj, false));
    assert!(conndef::drawn_plans(&prj, &connections(&prj, &nl, &open)).is_empty(), "not drawn yet");
    let (a, b) = (pins(&prj, top)[1], pins(&prj, lamp)[0]);
    wire(&mut prj, a, b);
    let (nl, open) = (Netlist::build(&prj, true), Netlist::build(&prj, false));
    let conns = connections(&prj, &nl, &open);
    assert_eq!(conns.len(), 1, "listed once, as drawn");
    assert!(conndef::conflicts(&prj, &open).is_empty());
    assert_eq!(conndef::drawn_plans(&prj, &conns).iter().map(|i| i.target).collect::<Vec<_>>(), [Some((0, id))]);
}

/// F06.8: a point on no line names a connection not drawn yet by its two connection
/// points; it is listed with the values of the point and no wires, and every check and
/// report takes it.
#[test]
fn an_unplaced_connection_is_listed_with_the_values_of_its_point() {
    let mut prj = demo_project();
    let with_pins: Vec<u64> = prj.pages.iter().flat_map(|pg| &pg.symbols).filter(|s| !s.tag.is_empty() && prj.symbol(&s.sym).is_some_and(|d| !d.pins.is_empty())).map(|s| s.id).collect();
    let (s1, s2) = (with_pins[0], *with_pins.last().unwrap());
    let id = prj.new_id();
    let (from, to) = (conndef::PinKey(s1, 0), conndef::PinKey(s2, 0));
    prj.pages[0].conn_defs.push(ConnDef { id, from: Some(from), to: Some(to), number: "W99".into(), color: "VT".into(), ..Default::default() });
    let (nl, open) = (Netlist::build(&prj, true), Netlist::build(&prj, false));
    let all = connections(&prj, &nl, &open);
    let key = openecraft_core::model::connection::ConnectionKey::new(from.into(), to.into());
    let planned: Vec<&Connection> = all.iter().filter(|c| c.wires.is_empty() && c.key == key).collect();
    assert_eq!(planned.len(), 1, "{all:?}");
    assert_eq!((planned[0].number.as_str(), planned[0].color.as_str(), planned[0].route_traced), ("W99", "VT", false));
    assert_eq!(prj.pages[planned[0].a.page].symbols[planned[0].a.sym].id, s1, "from is the source");
    let mut q = NetQueries::default();
    q.sync(&prj);
    let (qnl, qopen) = q.netlists(&prj);
    assert_eq!(*q.connections(&prj, &qnl, &qopen), all, "incremental and full build");
    assert!(conndef::orphans(&prj).is_empty());

    let an = openecraft_analysis::checked_analysis(&prj);
    for r in an.reports() {
        let _ = an.report(&prj, ReportId::new(&r.name));
    }
    // The exports that write connections take one with no wires.
    let plugins = openecraft_api::Plugins::new(Vec::<String>::new());
    let none = serde_json::Map::new();
    for e in plugins.exporters().filter(|e| e.name.starts_with("wire_") || e.name.starts_with("harness_") || ["kbl", "kbl_zip", "nailboard", "pinouts", "kicad_netlist", "marking"].contains(&e.name.as_str())) {
        let _ = (e.run)(&prj, &an, &openecraft_core::params::Args(&none));
    }
    // Its symbol deleted, the point names no connection and is reported.
    prj.pages.iter_mut().for_each(|pg| pg.symbols.retain(|s| s.id != s2));
    let (nl, open) = (Netlist::build(&prj, true), Netlist::build(&prj, false));
    assert!(!connections(&prj, &nl, &open).iter().any(|c| c.wires.is_empty()));
    assert_eq!(conndef::orphans(&prj).iter().map(|i| i.target).collect::<Vec<_>>(), [Some((0, id))]);
}

/// Decision 7 of plan 2.20: the point nearer the source the connection names wins, traced
/// or not, whichever end was placed first and however the source is chosen.
#[test]
fn the_point_nearer_the_source_the_connection_names_wins() {
    for case in 0..8 {
        let (lamp_first, by_tag, traced) = (case & 1 != 0, case & 2 != 0, case & 4 != 0);
        let mut prj = Project::default();
        if by_tag {
            prj.wire_settings.source_by = SourceBy::TagOrder;
        }
        let (top, lamp) = if lamp_first {
            let lamp = sym(&mut prj, "lamp", p(40.0, 100.0));
            (sym(&mut prj, "no", p(40.0, 20.0)), lamp)
        } else {
            let top = sym(&mut prj, "no", p(40.0, 20.0));
            (top, sym(&mut prj, "lamp", p(40.0, 100.0)))
        };
        for (id, tag) in [(top, "-S2"), (lamp, "-S1")] {
            prj.pages[0].symbols.iter_mut().find(|s| s.id == id).unwrap().tag = tag.into();
        }
        let (a, b) = (pins(&prj, top)[1], pins(&prj, lamp)[0]);
        let line = wire(&mut prj, a, b);
        if traced {
            prj.pages[0].wires.iter_mut().for_each(|w| w.explicit_junctions = Some(true));
        }
        point(&mut prj, p(a.x, a.y + 5.0), "WA");
        point(&mut prj, p(a.x, b.y - 5.0), "WB");
        let (nl, open) = (Netlist::build(&prj, true), Netlist::build(&prj, false));
        let conns = connections(&prj, &nl, &open);
        assert_eq!((conns.len(), conns[0].route_traced), (1, traced));
        let near_source = if prj.pages[0].symbols[conns[0].a.sym].id == top { "WA" } else { "WB" };
        let case = format!("lamp first: {lamp_first}, by tag: {by_tag}, traced: {traced}");
        assert_eq!(conns[0].number, near_source, "{case}");
        let unit = &open.nets[open.wire_net[&line]];
        assert_eq!(wirenum::number_of(&prj, unit), near_source, "the label agrees, {case}");
    }
}

/// Two connections, each from a contact to a lamp, with the wires `(first, second)`.
fn two_connections() -> (Project, [u64; 2]) {
    let mut prj = Project::default();
    let lines = [40.0, 120.0].map(|x| {
        let top = sym(&mut prj, "no", p(x, 20.0));
        let lamp = sym(&mut prj, "lamp", p(x, 100.0));
        let (a, b) = (pins(&prj, top)[1], pins(&prj, lamp)[0]);
        wire(&mut prj, a, b)
    });
    (prj, lines)
}

fn renumber(prj: &mut Project, overwrite: bool) -> [String; 2] {
    let (open, nl) = (Netlist::build(prj, false), Netlist::build(prj, true));
    wirenum::renumber(prj, &open, &nl, overwrite);
    let mut v: Vec<_> = prj.pages[0].wires.iter().map(|w| (w.id, wirenum::number_of(prj, &wirenum::unit_of_wire(prj, &open, w.id).unwrap()))).collect();
    v.sort();
    [v[0].1.clone(), v[1].1.clone()]
}

/// Regression: the automatic number of a connection a point numbers goes to another one, so
/// it has to leave the wires under the point.
#[test]
fn the_number_a_point_overrides_is_free_again() {
    let (mut prj, [first, _]) = two_connections();
    let before = renumber(&mut prj, false);
    let id = point(&mut prj, p(40.0, 40.0), "W7");
    let after = renumber(&mut prj, false);
    assert_eq!((after[0].as_str(), &after[1]), ("W7", &before[0]), "the first number is given to the second connection");
    assert!(prj.pages[0].conn_defs.iter().all(|c| c.id == id || c.line != first), "not on two wires");
    prj.pages[0].conn_defs.retain(|c| c.id != id);
    let last = renumber(&mut prj, false);
    assert_ne!(last[0], last[1]);
}

/// Regression: overwriting the numbers set by hand gives automatic ones, which the next
/// numbering changes again; a point does not hold them.
#[test]
fn overwriting_leaves_no_automatic_number_on_a_point() {
    let (mut prj, _) = two_connections();
    let id = point(&mut prj, p(40.0, 40.0), "W7");
    let numbers = renumber(&mut prj, true);
    assert!(numbers.iter().all(|n| !n.is_empty() && n != "W7"), "{numbers:?}");
    assert_eq!(the_point(&prj, id).number, "");
    prj.wire_numbering.prefix = "N".into();
    assert!(renumber(&mut prj, false)[0].starts_with('N'), "still numbered automatically");
}

/// Regression: a point placed for it holds the number of the point too (placed by an older
/// version); a cut above the point leaves it on one connection only.
#[test]
fn a_cut_leaves_the_number_of_a_point_on_one_connection() {
    let mut prj = Project::default();
    let top = sym(&mut prj, "no", p(40.0, 20.0));
    let lamp = sym(&mut prj, "lamp", p(40.0, 140.0));
    let (a, b) = (pins(&prj, top)[1], pins(&prj, lamp)[0]);
    let line = wire(&mut prj, a, b);
    prj.fix_next_id();
    conndef::set_number(&mut prj, &[(0, line)], "W7", true);
    let id = point(&mut prj, p(40.0, 120.0), "W7");
    let sensor = sym(&mut prj, "prox", p(40.0, 60.0));
    assert_eq!(routing::insert_into_wires(&mut prj, 0, &BTreeSet::from([sensor])), 1);
    let (nl, open) = (Netlist::build(&prj, true), Netlist::build(&prj, false));
    let of = the_point(&prj, id).line;
    for c in connections(&prj, &nl, &open) {
        assert_eq!(c.number, if c.wires.contains(&(0, of)) { "W7" } else { "" }, "{line}: {c:?}");
    }
}

/// Regression: a plan between two connection points of one net that no drawn connection joins is
/// listed as not drawn, so the check does not call it drawn.
#[test]
fn a_plan_between_points_not_joined_directly_is_not_reported_as_drawn() {
    let mut prj = Project::default();
    let ends = [("no", p(40.0, 20.0), 1), ("lamp", p(40.0, 100.0), 0), ("lamp", p(100.0, 100.0), 0)].map(|(key, pos, pin)| conndef::PinKey(sym(&mut prj, key, pos), pin));
    let at = ends.map(|e| pins(&prj, e.0)[e.1]);
    wire(&mut prj, at[0], at[1]);
    wire(&mut prj, at[1], at[2]);
    let (nl, open) = (Netlist::build(&prj, true), Netlist::build(&prj, false));
    let drawn = connections(&prj, &nl, &open);
    assert_eq!(drawn.len(), 2);
    let key = |a: usize, b: usize| openecraft_core::model::connection::ConnectionKey::new(ends[a].into(), ends[b].into());
    let (a, b) = [(0, 1), (1, 2), (0, 2)].into_iter().find(|&(a, b)| drawn.iter().all(|c| c.key != key(a, b))).unwrap();
    let id = prj.new_id();
    prj.pages[0].conn_defs.push(ConnDef { id, from: Some(ends[a]), to: Some(ends[b]), color: "VT".into(), ..Default::default() });
    let all = connections(&prj, &nl, &open);
    assert!(all.iter().any(|c| c.key == key(a, b) && c.wires.is_empty()));
    assert!(conndef::drawn_plans(&prj, &all).is_empty());
}

/// Regression: the number of a planned connection is not given to a drawn one.
#[test]
fn numbering_leaves_out_the_number_of_a_planned_connection() {
    let (mut prj, _) = two_connections();
    let [first, _] = renumber(&mut prj, false);
    let (a, b) = (prj.pages[0].symbols[0].id, prj.pages[0].symbols[3].id);
    let id = prj.new_id();
    prj.pages[0].conn_defs.push(ConnDef { id, from: Some(conndef::PinKey(a, 0)), to: Some(conndef::PinKey(b, 1)), number: first.clone(), fixed: true, ..Default::default() });
    let numbers = renumber(&mut prj, false);
    assert!(numbers.iter().all(|n| !n.is_empty() && *n != first), "{numbers:?}");
}

/// Regression: points placed by hand with two numbers are reported by their check alone.
#[test]
fn two_numbers_placed_by_hand_are_reported_once() {
    let (mut prj, _) = two_connections();
    point(&mut prj, p(40.0, 40.0), "W1");
    point(&mut prj, p(40.0, 60.0), "W2");
    let (nl, open) = (Netlist::build(&prj, true), Netlist::build(&prj, false));
    assert_eq!(conndef::conflicts(&prj, &open).len(), 1);
    let issues = openecraft_analysis::checks::check_wires(&prj, &nl, &open);
    assert!(!issues.iter().any(|i| i.message().contains("Different wire numbers")));
}

/// Regression: a plan to a symbol of an inactive option is not lost, and select all leaves it out.
#[test]
fn a_plan_to_a_parked_symbol_is_no_orphan_and_is_not_selected_with_the_drawing() {
    let mut prj = Project::default();
    let top = sym(&mut prj, "no", p(40.0, 20.0));
    let lamp = sym(&mut prj, "lamp", p(40.0, 100.0));
    let id = prj.new_id();
    prj.pages[0].conn_defs.push(ConnDef { id, from: Some(conndef::PinKey(top, 1)), to: Some(conndef::PinKey(lamp, 0)), ..Default::default() });
    assert!(!openecraft_core::ops::all_ids(&prj.pages[0]).contains(&id));
    openecraft_core::options::define(&mut prj, "Lamp", "", "").unwrap();
    openecraft_core::options::assign(&mut prj, "Lamp", &[lamp]).unwrap();
    openecraft_core::options::set_active(&mut prj, "Lamp", false).unwrap();
    assert!(conndef::orphans(&prj).is_empty());
    openecraft_core::options::remove(&mut prj, "Lamp").unwrap();
    prj.pages[0].symbols.retain(|s| s.id != lamp);
    assert_eq!(conndef::orphans(&prj).len(), 1);
}

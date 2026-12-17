use super::*;
use crate::geom::p;

/// Two connections: wires 10+11 (with a corner) and wire 12.
fn project() -> Project {
    let mut prj = Project::default();
    let pg = &mut prj.pages[0];
    pg.wires.push(Wire { id: 10, a: p(20.0, 20.0), b: p(60.0, 20.0), ..Default::default() });
    pg.wires.push(Wire { id: 11, a: p(60.0, 20.0), b: p(60.0, 60.0), ..Default::default() });
    pg.wires.push(Wire { id: 12, a: p(100.0, 20.0), b: p(140.0, 20.0), ..Default::default() });
    prj.cables.push(Cable { id: 50, tag: "-W1".into(), cores: "1 2 3".into(), ..Default::default() });
    prj.fix_next_id();
    prj
}

#[test]
fn applies_to_the_whole_connection() {
    let mut prj = project();
    prj.pages[0].conn_defs.push(ConnDef { id: 1, pos: p(40.0, 20.0), number: "W7".into(), color: "BU".into(), cross_section: "1.5 mm²".into(), cable: "-W1".into(), core: "2".into(), ..Default::default() });
    let open = Netlist::build(&prj, false);
    assert_eq!(crate::wirenum::number_of(&prj, &open.nets[open.wire_net[&11]]), "", "a point on no line gives nothing");
    let pg = &mut prj.pages[0];
    pg.conn_defs[0].bind(&pg.wires);
    assert_eq!(crate::wirenum::number_of(&prj, &open.nets[open.wire_net[&11]]), "W7", "read from the point");
    assert_eq!(apply(&mut prj, &open, 0, 1), 2);
    let w = &prj.pages[0].wires;
    #[allow(deprecated)]
    let numbers = w.iter().all(|w| w.number.is_empty());
    assert!(numbers, "the number stays on the point");
    assert_eq!(w[1].color, "BU");
    // The cable core goes to the wire under the point only.
    assert_eq!((w[0].cable.as_str(), w[0].core.as_str()), ("-W1", "2"));
    assert!(w[1].cable.is_empty());
    // The other connection is untouched.
    assert!(w[2].color.is_empty());
    let open = Netlist::build(&prj, false);
    assert!(conflicts(&prj, &open).is_empty());
}

#[test]
fn a_conflict_is_found_whichever_point_sets_the_value_first() {
    let mut prj = project();
    // The first point gives the number only; the colours of the others contradict.
    prj.pages[0].conn_defs.push(ConnDef { id: 1, pos: p(30.0, 20.0), number: "7".into(), ..Default::default() });
    prj.pages[0].conn_defs.push(ConnDef { id: 2, pos: p(40.0, 20.0), color: "BU".into(), ..Default::default() });
    prj.pages[0].conn_defs.push(ConnDef { id: 3, pos: p(60.0, 40.0), color: "RD".into(), ..Default::default() });
    prj.pages[0].bind_points();
    let open = Netlist::build(&prj, false);
    assert_eq!(conflicts(&prj, &open).iter().map(|i| i.target).collect::<Vec<_>>(), [Some((0, 3))]);
    // Cable cores contradict only on one wire: each wire has its own.
    prj.pages[0].conn_defs[2].color = "BU".into();
    for (c, core) in prj.pages[0].conn_defs.iter_mut().zip(["2", "2", "3"]) {
        (c.cable, c.core) = ("-W1".into(), core.into());
    }
    assert!(conflicts(&prj, &open).is_empty(), "core 2 on wire 10, core 3 on wire 11");
    prj.pages[0].conn_defs[0].core = "1".into();
    assert_eq!(conflicts(&prj, &open).iter().map(|i| i.target).collect::<Vec<_>>(), [Some((0, 2))], "two cores on wire 10");
}

#[test]
fn applying_gives_the_wires_the_value_that_wins_in_any_order() {
    let mut prj = project();
    // Without connection points the lowest ID wins, whichever point was applied last.
    prj.pages[0].conn_defs.push(ConnDef { id: 1, pos: p(40.0, 20.0), color: "BU".into(), ..Default::default() });
    prj.pages[0].conn_defs.push(ConnDef { id: 2, pos: p(60.0, 40.0), color: "RD".into(), cross_section: "2.5 mm²".into(), ..Default::default() });
    prj.pages[0].bind_points();
    let open = Netlist::build(&prj, false);
    apply(&mut prj, &open, 0, 2);
    let w = &prj.pages[0].wires;
    assert_eq!((w[0].color.as_str(), w[1].color.as_str(), w[1].cross_section.as_str()), ("BU", "BU", "2.5 mm²"));
    apply_all(&mut prj);
    assert_eq!(prj.pages[0].wires[1].color, "BU");
    // A point placed for a number and a pre-planned one give the wires nothing.
    prj.pages[0].wires[0].set_cable("-W1");
    prj.pages[0].wires[0].core = "2".into();
    prj.pages[0].conn_defs.push(ConnDef { id: 3, pos: p(30.0, 20.0), line: 10, t: 0.25, hidden: true, number: "7".into(), ..Default::default() });
    prj.pages[0].conn_defs.push(ConnDef { id: 4, from: Some(PinKey(1, 0)), to: Some(PinKey(2, 0)), ..Default::default() });
    prj.pages[0].conn_defs.retain(|c| c.id > 2);
    let before = prj.clone();
    assert_eq!((apply(&mut prj, &open, 0, 3), apply(&mut prj, &open, 0, 4), apply_all(&mut prj)), (0, 0, 0));
    assert_eq!(prj, before);
}

#[test]
fn adopt_takes_the_current_values() {
    let mut prj = project();
    prj.pages[0].wires[1].color = "RD".into();
    let open = Netlist::build(&prj, false);
    crate::wirenum::set(&mut prj, &open.nets[open.wire_net[&10]], "5", true);
    let cd = adopt(&prj, &open, 0, p(60.0, 40.0));
    assert_eq!((cd.number.as_str(), cd.color.as_str()), ("5", "RD"));
}

#[test]
fn problems_beside_wire_and_contradicting() {
    let mut prj = project();
    prj.pages[0].conn_defs.push(ConnDef { id: 1, pos: p(40.0, 30.0), ..Default::default() });
    prj.pages[0].conn_defs.push(ConnDef { id: 2, pos: p(40.0, 20.0), color: "BU".into(), ..Default::default() });
    prj.pages[0].conn_defs.push(ConnDef { id: 3, pos: p(60.0, 40.0), color: "BK".into(), ..Default::default() });
    prj.pages[0].conn_defs.push(ConnDef { id: 4, pos: p(50.0, 20.0), color: "GY".into(), ..Default::default() });
    prj.pages[0].bind_points();
    assert_eq!(apply_all(&mut prj), 2);
    let open = Netlist::build(&prj, false);
    let issues = conflicts(&prj, &open);
    assert!(!issues.iter().any(|i| i.target == Some((0, 1))), "a point beside the wires is an orphan only");
    // With no connection points to name a source, the lowest ID wins: one issue for the connection.
    assert_eq!(issues.iter().map(|i| (i.target, i.severity)).collect::<Vec<_>>(), [(Some((0, 3)), Severity::Warning)]);
    let orphans = orphans(&prj);
    assert_eq!(orphans.iter().map(|i| (i.target, i.severity)).collect::<Vec<_>>(), [(Some((0, 1)), Severity::Warning)]);
}

#[test]
fn adopt_binds_the_point_to_its_line() {
    let prj = project();
    let open = Netlist::build(&prj, false);
    let cd = adopt(&prj, &open, 0, p(60.0, 50.0));
    assert_eq!((cd.line, cd.t), (11, 0.75));
}

#[test]
fn a_point_whose_line_is_deleted_is_an_orphan_and_keeps_its_line() {
    let mut prj = project();
    prj.pages[0].conn_defs.push(ConnDef { id: 1, pos: p(120.0, 20.0), ..Default::default() });
    prj.normalize();
    assert_eq!((prj.pages[0].conn_defs[0].line, prj.pages[0].conn_defs[0].t), (12, 0.5));
    assert!(orphans(&prj).is_empty());
    prj.pages[0].wires.retain(|w| w.id != 12);
    prj.normalize();
    assert_eq!(prj.pages[0].conn_defs[0].line, 12, "nothing there to bind to");
    assert_eq!(orphans(&prj).len(), 1);
    // A point of a pre-planned connection is on no line on purpose, but its ends must be there.
    let cd = &mut prj.pages[0].conn_defs[0];
    (cd.line, cd.from, cd.to) = (0, Some(PinKey(1, 0)), Some(PinKey(2, 0)));
    assert_eq!(orphans(&prj).len(), 1, "no symbols 1 and 2");
}

#[test]
#[allow(deprecated)]
fn the_number_of_a_point_beats_the_wires_and_follows_a_number_typed() {
    let mut prj = project();
    prj.pages[0].wires[0].number = "5".into();
    let mut cd = ConnDef { id: 1, pos: p(60.0, 40.0), number: "W7".into(), ..Default::default() };
    cd.bind(&prj.pages[0].wires);
    prj.pages[0].conn_defs.push(cd);
    // A point off its line gives nothing.
    prj.pages[0].conn_defs.push(ConnDef { id: 2, pos: p(0.0, 0.0), line: 12, number: "W9".into(), ..Default::default() });
    let open = Netlist::build(&prj, false);
    let (net, other) = (open.nets[open.wire_net[&10]].clone(), open.nets[open.wire_net[&12]].clone());
    let index = Index::all(&prj);
    let given = values_of(&definition_points_of(&index, &net.wires));
    assert_eq!(given.number, Value { text: "W7".into(), source: Source::Point(1) });
    assert_eq!(effective(&given.number, "5".into()).text, "W7");
    assert_eq!(effective(&Value::default(), "5".into()).source, Source::Wire);
    assert!(definition_points_of(&index, &other.wires).is_empty());
    crate::wirenum::set(&mut prj, &net, "W8", true);
    assert_eq!((prj.pages[0].conn_defs[0].number.as_str(), crate::wirenum::number_of(&prj, &net).as_str()), ("W8", "W8"));
    assert_eq!(prj.pages[0].conn_defs[1].number, "W9", "not on the connection");
    assert_eq!(crate::wirenum::clear(&mut prj, false), 0, "W8 is set by hand");
    crate::wirenum::clear(&mut prj, true);
    assert_eq!(crate::wirenum::number_of(&prj, &net), "", "the wire's own, of a project not normalized, went with W8");
}

/// Regression: clearing takes away a number a wire of a project not normalized carries.
#[test]
#[allow(deprecated)]
fn clearing_takes_a_number_left_on_a_wire() {
    let mut prj = project();
    let open = Netlist::build(&prj, false);
    let net = open.nets[open.wire_net[&10]].clone();
    prj.pages[0].conn_defs.clear();
    for w in &mut prj.pages[0].wires {
        (w.number, w.number_fixed) = ("7".into(), true);
    }
    assert_eq!(crate::wirenum::clear(&mut prj, false), 0, "set by hand");
    assert_eq!(crate::wirenum::number_of(&prj, &net), "7");
    assert!(crate::wirenum::clear(&mut prj, true) > 0);
    assert_eq!(crate::wirenum::number_of(&prj, &net), "");
}

/// Regression: a point placed for its colour does not fix the automatic number of its
/// connection; a number set by hand it shows.
#[test]
fn a_placed_point_takes_only_a_number_set_by_hand() {
    let mut prj = project();
    let open = Netlist::build(&prj, false);
    let net = open.nets[open.wire_net[&10]].clone();
    crate::wirenum::set(&mut prj, &net, "5", false);
    let cd = adopt(&prj, &open, 0, p(40.0, 20.0));
    assert_eq!((cd.line, cd.number.as_str()), (10, ""));
    crate::wirenum::set(&mut prj, &net, "5", true);
    assert_eq!(adopt(&prj, &open, 0, p(40.0, 20.0)).number, "5");
}

#[test]
fn label_lists_the_values() {
    let cd = ConnDef { number: "12".into(), cross_section: "2.5 mm²".into(), cable: "-W1".into(), core: "BN".into(), ..Default::default() };
    assert_eq!(label(&cd), "12  2.5 mm²  -W1:BN");
}

/// Where wires cross, the point reads and defines the connection of its line, not of the wire
/// that comes first in the page.
#[test]
fn a_point_on_a_crossing_belongs_to_its_line() {
    let mut prj = project();
    prj.pages[0].wires.insert(0, Wire { id: 13, a: p(120.0, 0.0), b: p(120.0, 40.0), color: "BK".into(), ..Default::default() });
    let open = Netlist::build(&prj, false);
    assert_eq!(wire_at(&prj.pages[0], p(120.0, 20.0)).unwrap().id, 13);
    let mut cd = adopt_on(&prj, &open, 0, 12, p(120.0, 20.0));
    assert_eq!((cd.line, cd.t, cd.color.as_str()), (12, 0.5, ""));
    (cd.id, cd.color) = (1, "RD".into());
    prj.pages[0].conn_defs.push(cd);
    assert_eq!(apply(&mut prj, &open, 0, 1), 1);
    let color = |id: u64| prj.pages[0].wires.iter().find(|w| w.id == id).unwrap().color.clone();
    assert_eq!((color(12).as_str(), color(13).as_str()), ("RD", "BK"));
}

#[test]
fn the_share_of_a_bent_wire_is_that_of_its_drawn_length() {
    let w = Wire { id: 1, a: p(40.0, 40.0), b: p(80.0, 40.0), bend: Some([p(0.0, 120.0), p(30.0, 90.0)]), ..Default::default() };
    for t in [0.0, 0.13, 0.37, 0.5, 0.91, 1.0] {
        let at = w.at_share(t);
        assert!(w.distance_to(at) < 1e-3, "{t}: {at:?}");
        assert!((w.share_at(at) - t).abs() < 1e-3, "{t}: {}", w.share_at(at));
    }
}

/// A wire bent or stretched by an edit that places no points takes them along; one that got
/// shorter leaves the point, which is an orphan.
#[test]
fn follow_keeps_points_on_a_bent_wire() {
    let mut prj = project();
    prj.pages[0].conn_defs.push(ConnDef { id: 1, pos: p(120.0, 20.0), ..Default::default() });
    prj.normalize();
    let before = prj.clone();
    assert!(loose_pages(&prj, &before, None).is_empty());
    prj.pages[0].wires[2].bend = Some([p(0.0, 20.0), p(0.0, 20.0)]);
    let page = prj.pages[0].id;
    assert!(loose_pages(&prj, &before, Some(&[page + 1])).is_empty(), "another page was changed");
    assert_eq!(loose_pages(&prj, &before, None), [page]);
    follow(&mut prj, &before, None);
    let c = &prj.pages[0].conn_defs[0];
    assert!(c.pos.dist(p(120.0, 35.0)) < 0.01 && c.line == 12 && (c.t - 0.5).abs() < 1e-3, "{c:?}");
    assert!(orphans(&prj).is_empty());
    let settled = prj.clone();
    follow(&mut prj, &before, None);
    assert_eq!(prj.pages[0].conn_defs, settled.pages[0].conn_defs, "nothing left to do");

    let mut prj = before.clone();
    prj.pages[0].wires[2].b = p(180.0, 20.0);
    follow(&mut prj, &before, None);
    assert_eq!((prj.pages[0].conn_defs[0].pos, prj.pages[0].conn_defs[0].t), (p(120.0, 20.0), 0.25), "the share follows");
    let mut prj = before.clone();
    prj.pages[0].wires[2].b = p(110.0, 20.0);
    follow(&mut prj, &before, None);
    assert_eq!(prj.pages[0].conn_defs[0].pos, p(120.0, 20.0));
    assert_eq!(orphans(&prj).len(), 1);
}

/// A point placed by hand that gives a number takes away the points placed for another number
/// of its connection.
#[test]
fn a_number_on_a_point_takes_away_the_points_placed_for_others() {
    let mut prj = project();
    for (id, line, number) in [(21, 10, "5"), (22, 11, "5"), (23, 12, "6")] {
        let pos = prj.pages[0].wires.iter().find(|w| w.id == line).unwrap().point_at(0.5);
        prj.pages[0].conn_defs.push(ConnDef { id, pos, line, t: 0.5, hidden: true, fixed: true, number: number.into(), ..Default::default() });
    }
    let mut cd = ConnDef { id: 1, pos: p(40.0, 20.0), number: "W7".into(), ..Default::default() };
    cd.bind(&prj.pages[0].wires);
    prj.pages[0].conn_defs.push(cd);
    let open = Netlist::build(&prj, false);
    assert_eq!(crate::wirenum::numbers_of(&prj, &open.nets[open.wire_net[&10]]), ["W7"]);
    assert_eq!(apply(&mut prj, &open, 0, 1), 0, "no wire changes");
    assert_eq!(prj.pages[0].conn_defs.iter().map(|c| c.id).collect::<Vec<_>>(), [23, 1]);
    let shown = crate::wirenum::wire_numbers(&prj, &open, Some(0));
    assert_eq!([10, 11, 12].map(|id| shown[&id].as_str()), ["W7", "W7", "6"]);
}

/// Regression: applying the points of the project leaves the cable and core of a wire alone whose
/// number is on a point placed for it.
#[test]
fn applying_all_points_keeps_the_cable_of_a_numbered_wire() {
    let mut prj = project();
    prj.pages[0].wires[2].set_cable("-W1");
    prj.pages[0].wires[2].core = "2".into();
    assert_eq!(set_number(&mut prj, &[(0, 12)], "7", false), 1);
    assert_eq!(apply_all(&mut prj), 0);
    let w = &prj.pages[0].wires[2];
    assert_eq!((w.cable.as_str(), w.core.as_str()), ("-W1", "2"));
}

/// Regression: a point placed for a number goes back onto its wire when that is moved by an edit
/// that places no points, and goes with it.
#[test]
fn a_point_placed_for_a_number_follows_its_wire_and_goes_with_it() {
    let mut prj = project();
    set_number(&mut prj, &[(0, 12)], "7", true);
    let before = prj.clone();
    (prj.pages[0].wires[2].a, prj.pages[0].wires[2].b) = (p(100.0, 80.0), p(140.0, 80.0));
    follow(&mut prj, &before, None);
    let c = &prj.pages[0].conn_defs[0];
    assert_eq!((c.line, c.pos, c.number.as_str()), (12, p(120.0, 80.0), "7"));
    let before = prj.clone();
    prj.pages[0].wires.retain(|w| w.id != 12);
    follow(&mut prj, &before, None);
    assert!(prj.pages[0].conn_defs.is_empty());
    assert!(orphans(&prj).is_empty());
}

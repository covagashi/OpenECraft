use super::*;
use crate::model::{PinPlacement, Wire};
use crate::testkit::Kit;

fn places(kit: &Kit, id: u64) -> Vec<PinLabelPlace> {
    let s = kit.prj.pages[0].symbols.iter().find(|s| s.id == id).unwrap();
    let def = kit.prj.symbol(&s.sym).unwrap();
    pin_label_places(&kit.prj, &Index::build(&kit.prj), 0, &def, s)
}

fn sym(kit: &mut Kit, id: u64) -> &mut SymbolInst {
    kit.prj.pages[0].symbols.iter_mut().find(|s| s.id == id).unwrap()
}

/// Do the lines of the symbol run through the text of a designation?
fn crosses_symbol(kit: &Kit, id: u64, r: &R) -> bool {
    let s = kit.prj.pages[0].symbols.iter().find(|s| s.id == id).unwrap();
    let def = kit.prj.symbol(&s.sym).unwrap();
    let mut o = Obstacles::default();
    let w = |q: P| s.pos + q.transform(s.rot, s.mirror);
    for prim in &def.prims {
        match prim {
            Prim::Line { a, b, .. } => o.segments.push((w(*a), w(*b))),
            Prim::Poly { pts, closed, .. } => {
                o.segments.extend(pts.windows(2).map(|ab| (w(ab[0]), w(ab[1]))));
                if *closed {
                    o.segments.push((w(pts[pts.len() - 1]), w(pts[0])));
                }
            }
            _ => {}
        }
    }
    o.hits(r) > 0
}

#[test]
fn surge_protective_device_designations_keep_clear_of_its_arrow() {
    let mut kit = Kit::new();
    let f = kit.sym("spd", 100.0, 100.0, "-F1", "");
    sym(&mut kit, f).pins = vec!["L1".into(), "PE".into()];
    let l = places(&kit, f);
    assert_eq!(l.len(), 2);
    for x in &l {
        assert!(!crosses_symbol(&kit, f, &x.bounds), "{:?} crosses the symbol", x);
    }
    // PE goes to the right of the lead, away from the arrow at the lower left.
    let pe = &l[1];
    assert_eq!(pe.side, LabelSide::Right);
    assert!(pe.bounds.min.x > 100.0);
}

#[test]
fn designations_with_room_keep_their_usual_place() {
    let mut kit = Kit::new();
    let k = kit.sym("coil", 100.0, 100.0, "-K1", "");
    let s = kit.prj.pages[0].symbols.iter().find(|s| s.id == k).unwrap().clone();
    let def = kit.prj.symbol("coil").unwrap();
    for l in places(&kit, k) {
        let q = def.pin_world(l.pin, s.pos, s.rot, s.mirror);
        assert_eq!((l.side, l.shift), (LabelSide::Left, P::default()));
        assert_eq!((l.anchor, l.v), (Anchor::Right, VAnchor::Middle));
        assert!(l.pos.dist(q + p(-0.6, if l.pin == 0 { 1.1 } else { -1.1 })) < 1e-4);
    }
}

#[test]
fn wires_and_other_designations_push_a_designation_aside() {
    let mut kit = Kit::new();
    let f = kit.sym("spd", 100.0, 100.0, "-F1", "");
    let before = places(&kit, f)[1].clone();
    assert_eq!(before.side, LabelSide::Right);
    // A wire passing there takes that place.
    let id = kit.prj.new_id();
    kit.prj.pages[0].wires.push(Wire { id, a: p(102.0, 103.0), b: p(102.0, 120.0), ..Default::default() });
    let moved = places(&kit, f)[1].clone();
    assert_ne!(moved.bounds, before.bounds);
    assert!(!moved.bounds.expand(CLEARANCE).crosses(p(102.0, 103.0), p(102.0, 120.0)));
    // Two designations never take the same place.
    let l = places(&kit, f);
    assert!(!l[0].bounds.overlaps(&l[1].bounds));
}

#[test]
fn hand_placed_designations_turn_with_the_symbol() {
    let mut kit = Kit::new();
    let k = kit.sym("no", 100.0, 100.0, "-K1", "");
    sym(&mut kit, k).set_pin_placement(0, PinPlacement { side: Some(LabelSide::Right), offset: p(1.0, 0.0) });
    let l = places(&kit, k)[0].clone();
    assert_eq!((l.side, l.anchor), (LabelSide::Right, Anchor::Left));
    let auto = places(&kit, k)[1].clone();
    assert_eq!(auto.side, LabelSide::Left);
    let def = kit.prj.symbol("no").unwrap();
    let q = def.pin_world(0, p(100.0, 100.0), 0, false);
    assert!((l.pos.x - (q.x + 1.6)).abs() < 1e-4);

    // A quarter turn clockwise: the right side of a vertical lead becomes below a
    // horizontal one, the offset turns downwards.
    sym(&mut kit, k).rot = 1;
    let turned = places(&kit, k)[0].clone();
    assert_eq!(turned.side, LabelSide::Right, "stored in the symbol's own orientation");
    assert_eq!(turned.v, VAnchor::Top);
    let q = def.pin_world(0, p(100.0, 100.0), 1, false);
    assert!(turned.pos.y > q.y + 1.0);

    // Mirrored, right becomes left.
    let s = sym(&mut kit, k);
    s.rot = 0;
    s.mirror = true;
    let mirrored = places(&kit, k)[0].clone();
    assert_eq!(mirrored.anchor, Anchor::Right);
    let q = def.pin_world(0, p(100.0, 100.0), 0, true);
    assert!((mirrored.pos.x - (q.x - 1.6)).abs() < 1e-4);
}

#[test]
fn sides_convert_between_page_and_symbol() {
    for side in LabelSide::ALL {
        for rot in 0..4 {
            for mirror in [false, true] {
                assert_eq!(side.on_page(rot, mirror).in_symbol(rot, mirror), side);
            }
        }
    }
    assert_eq!(LabelSide::Left.on_page(1, false), LabelSide::Above);
    assert_eq!(LabelSide::Left.on_page(0, true), LabelSide::Right);
}

#[test]
fn trailing_automatic_designations_are_not_stored() {
    let mut s = SymbolInst::default();
    s.set_pin_placement(2, PinPlacement { side: Some(LabelSide::Above), offset: P::default() });
    assert_eq!(s.pin_placements.len(), 3);
    s.set_pin_placement(2, PinPlacement::default());
    assert!(s.pin_placements.is_empty());
    let json = serde_json::to_string(&s).unwrap();
    assert!(!json.contains("pin_placements"), "older readers see nothing new");
}

#[test]
fn designations_of_built_in_symbols_keep_clear_of_their_graphics() {
    let kit = Kit::new();
    let idx = Index::build(&kit.prj);
    let mut crossing = Vec::new();
    for def in crate::symbols::library().iter().filter(|d| d.show_pin_labels) {
        let s = SymbolInst { id: 1, sym: def.key.into(), pos: p(100.0, 100.0), pins: (0..def.pins.len()).map(|i| (i + 11).to_string()).collect(), ..Default::default() };
        let o = Obstacles::around(&kit.prj, &idx, 0, def, &s);
        for l in pin_label_places(&kit.prj, &idx, 0, def, &s) {
            if o.hits(&l.bounds) > 0 {
                crossing.push(format!("{} {}", def.key, s.pins[l.pin]));
            }
        }
    }
    assert!(crossing.is_empty(), "{} designations cross their symbol:
{}", crossing.len(), crossing.join("
"));
}

#[test]
fn pins_on_one_point_are_written_as_one_designation() {
    use crate::symlib::{UserPin, UserSymbol};
    let mut kit = Kit::new();
    let (top, bottom) = (p(0.0, -4.0), p(0.0, 4.0));
    kit.prj.symbols.push(UserSymbol {
        key: "user:poles".into(),
        prims: vec![Prim::Line { a: top, b: bottom, dashed: false }],
        pins: [top, bottom, top, bottom, top, bottom].iter().enumerate().map(|(i, q)| UserPin { pos: *q, label: (i + 1).to_string(), internal: false }).collect(),
        ..Default::default()
    });
    let q = kit.sym("user:poles", 100.0, 100.0, "-Q1", "");
    let l = places(&kit, q);
    assert_eq!(l.iter().map(|l| (l.pin, l.text.as_str())).collect::<Vec<_>>(), [(0, "1/3/5"), (1, "2/4/6")]);
    // A pin further down a stack is placed with the first of it.
    let def = kit.prj.symbol("user:poles").unwrap();
    assert_eq!([2, 3, 5].map(|i| stack_head(&def, kit.prj.pages[0].symbols.iter().find(|s| s.id == q).unwrap(), i)), [0, 1, 1]);
    // The placement dialog shows one row per place, with the designations of the place.
    let stacks = pin_label_stacks(&def, kit.prj.pages[0].symbols.iter().find(|s| s.id == q).unwrap());
    assert_eq!(stacks, [(0, "1/3/5".to_string()), (1, "2/4/6".to_string())]);
    sym(&mut kit, q).pins[0].clear();
    assert_eq!(places(&kit, q).iter().map(|l| (l.pin, l.text.as_str())).collect::<Vec<_>>(), [(1, "2/4/6"), (2, "3/5")]);
    assert_eq!(pin_label_stacks(&def, kit.prj.pages[0].symbols.iter().find(|s| s.id == q).unwrap()), [(1, "2/4/6".to_string()), (2, "3/5".to_string())]);
}

#[test]
fn terminals_show_their_connection_point_designations() {
    let mut kit = Kit::new();
    let x = kit.sym("term", 100.0, 100.0, "-X1", "1");
    assert!(places(&kit, x).is_empty(), "a terminal without designations draws none");
    sym(&mut kit, x).pins = vec!["a".into(), "b".into()];
    let l = places(&kit, x);
    assert_eq!(l.iter().map(|l| (l.pin, l.text.as_str())).collect::<Vec<_>>(), [(0, "a"), (1, "b")]);
    // Each at the end of its own lead: "a" at the top, "b" at the bottom.
    assert!(l[0].bounds.center().y < 100.0 && l[1].bounds.center().y > 100.0, "{l:?}");
    let x4 = kit.sym("term_4", 140.0, 100.0, "-X1", "2");
    sym(&mut kit, x4).pins = ["a", "b", "c", "d"].map(String::from).to_vec();
    assert_eq!(places(&kit, x4).len(), 4);
}

/// A four-pole breaker drawn by a user: the poles 5 mm apart, 1/3/5/7 at the top,
/// 2/4/6/8 at the bottom, each lead 5 mm long (issue #744).
fn four_pole(kit: &mut Kit) -> u64 {
    use crate::symlib::{UserPin, UserSymbol};
    let x = [0.0, 5.0, 10.0, 15.0];
    let mut prims = Vec::new();
    let mut pins = Vec::new();
    for (k, x) in x.iter().enumerate() {
        prims.push(Prim::Line { a: p(*x, 0.0), b: p(*x, 5.0), dashed: false });
        prims.push(Prim::Line { a: p(*x, 10.0), b: p(*x, 15.0), dashed: false });
        pins.push(UserPin { pos: p(*x, 0.0), label: (2 * k + 1).to_string(), internal: false });
    }
    for (k, x) in x.iter().enumerate() {
        pins.push(UserPin { pos: p(*x, 15.0), label: (2 * k + 2).to_string(), internal: false });
    }
    kit.prj.symbols.push(UserSymbol { key: "user:four_pole".into(), prims, pins, ..Default::default() });
    kit.sym("user:four_pole", 100.0, 100.0, "-Q1", "")
}

fn prefer(kit: &mut Kit, pins: impl IntoIterator<Item = usize>, side: LabelSide) {
    let u = kit.prj.symbols.iter_mut().find(|u| u.key == "user:four_pole").unwrap();
    u.pin_label_sides.extend(pins.into_iter().map(|i| (i, side)));
}

/// Sides of the designations of the top poles (1, 3, 5, 7), in the symbol's orientation.
fn top_sides(kit: &Kit, id: u64) -> Vec<LabelSide> {
    places(kit, id).iter().filter(|l| l.pin < 4).map(|l| l.side).collect()
}

#[test]
fn a_preferred_side_keeps_the_designations_of_a_multipole_symbol_aligned() {
    let mut kit = Kit::new();
    let q = four_pole(&mut kit);
    // A wire passing left of pole 3 pushes its designation to the other side.
    let id = kit.prj.new_id();
    kit.prj.pages[0].wires.push(Wire { id, a: p(103.9, 95.0), b: p(103.9, 104.0), ..Default::default() });
    let scattered = top_sides(&kit, q);
    assert!(scattered.iter().any(|s| *s != scattered[0]), "{scattered:?}");

    prefer(&mut kit, 0..4, LabelSide::Right);
    assert_eq!(top_sides(&kit, q), [LabelSide::Right; 4]);
    let top: Vec<_> = places(&kit, q).into_iter().filter(|l| l.pin < 4).collect();
    assert!(top.iter().all(|l| (l.pos.y - top[0].pos.y).abs() < 1e-4 && l.shift == P::default()), "one row: {top:?}");
    assert!(top.iter().all(|l| l.anchor == Anchor::Left));
    // The bottom poles keep the usual order.
    assert!(places(&kit, q).iter().filter(|l| l.pin >= 4).all(|l| l.side == LabelSide::Left));
}

#[test]
fn a_preferred_side_turns_and_mirrors_with_the_symbol() {
    let mut kit = Kit::new();
    let q = four_pole(&mut kit);
    prefer(&mut kit, 0..4, LabelSide::Right);
    for (rot, mirror) in [(1, false), (2, false), (3, false), (0, true), (1, true)] {
        let s = sym(&mut kit, q);
        (s.rot, s.mirror) = (rot, mirror);
        assert_eq!(top_sides(&kit, q), [LabelSide::Right; 4], "rot {rot} mirror {mirror}");
        let on_page = LabelSide::Right.on_page(rot, mirror);
        let def = kit.prj.symbol("user:four_pole").unwrap();
        for l in places(&kit, q).iter().filter(|l| l.pin < 4) {
            let pin = def.pin_world(l.pin, p(100.0, 100.0), rot, mirror);
            let away = l.bounds.center() - pin;
            assert!(away.x * on_page.dir().x + away.y * on_page.dir().y > 0.0, "{l:?} not {on_page:?} of {pin:?}");
        }
    }
}

#[test]
fn a_blocked_preferred_side_still_gives_way_and_a_hand_placed_side_wins() {
    let mut kit = Kit::new();
    let q = four_pole(&mut kit);
    prefer(&mut kit, 0..4, LabelSide::Right);
    // A wire right of pole 7 takes its preferred place.
    let id = kit.prj.new_id();
    kit.prj.pages[0].wires.push(Wire { id, a: p(116.1, 95.0), b: p(116.1, 104.0), ..Default::default() });
    let l = places(&kit, q);
    assert_eq!(l[3].side, LabelSide::Left, "{:?}", l[3]);
    assert!(!l[3].bounds.expand(CLEARANCE).crosses(p(116.1, 95.0), p(116.1, 104.0)));
    assert_eq!(top_sides(&kit, q)[..3], [LabelSide::Right; 3]);
    // A side chosen on the placed symbol comes before the one of its definition.
    sym(&mut kit, q).set_pin_placement(0, PinPlacement { side: Some(LabelSide::Above), offset: P::default() });
    assert_eq!(places(&kit, q)[0].side, LabelSide::Above);
}

#[test]
fn hidden_designations_keep_their_connection_points() {
    let mut kit = Kit::new();
    let q = four_pole(&mut kit);
    prefer(&mut kit, 0..4, LabelSide::Right);
    kit.prj.symbols.iter_mut().find(|u| u.key == "user:four_pole").unwrap().show_pin_labels = false;
    assert!(places(&kit, q).is_empty());
    // The connection point stays: a wire to pole 3 joins -Q1:3 and -K1:13 in one net.
    let k = kit.sym("no", 140.0, 90.0, "-K1", "");
    let w = kit.wire((q, "3"), (k, "13"));
    let nl = crate::netlist::Netlist::build(&kit.prj, true);
    let net = nl.net_of_wire(w).unwrap();
    let mut names: Vec<_> = net.pins.iter().map(|x| crate::netlist::pin_designation(&kit.prj, *x)).collect();
    names.sort();
    assert_eq!(names, ["-K1:13", "-Q1:3"]);
}

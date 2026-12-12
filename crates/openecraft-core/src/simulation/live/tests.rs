use super::*;
use crate::model::VAnchor;
use crate::parts::FnKind;
use crate::simulation::Circuit;
use crate::symbols::Anchor;
use crate::testkit::Kit;

struct Lamp {
    k: Kit,
    s1: u64,
    s2: u64,
    p1: u64,
    /// The wires from +24V to -S1, between the buttons, to the lamp and back to 0V.
    wires: [u64; 4],
}

/// +24V, the push buttons -S1 and -S2 in series and a lamp -P1 to 0V.
fn lamp_circuit() -> Lamp {
    let mut k = Kit::new();
    let plus = k.sym("pot_24", 20.0, 20.0, "", "");
    let minus = k.sym("pot_0v", 20.0, 140.0, "", "");
    let s1 = k.sym("pb_no", 60.0, 40.0, "-S1", "");
    let s2 = k.sym("pb_no", 60.0, 70.0, "-S2", "");
    let p1 = k.sym("lamp", 60.0, 100.0, "-P1", "");
    let wires = [k.wire((plus, ""), (s1, "13")), k.wire((s1, "14"), (s2, "13")), k.wire((s2, "14"), (p1, "X1")), k.wire((p1, "X2"), (minus, ""))];
    k.part("-P1", FnKind::Signal, "X1 X2", |p| {
        p.voltage = "24 V DC".into();
        p.power = "2.4 W".into();
    });
    Lamp { k, s1, s2, p1, wires }
}

fn live_of(l: &Lamp, pressed: &[&str]) -> Live {
    let nl = Netlist::build(&l.k.prj, true);
    let mut run = Run::new(Circuit::build(&l.k.prj, &nl));
    for tag in pressed {
        let device = run.circuit().find_device(tag).unwrap();
        run.operate(device, true);
    }
    page(&run, &l.k.prj, &nl, 0)
}

#[test]
fn wires_show_whether_they_are_live_the_return_path_or_dead() {
    let l = lamp_circuit();
    let live = live_of(&l, &[]);
    let inks: Vec<Ink> = l.wires.iter().map(|w| live.wires[w]).collect();
    assert_eq!(inks, [Ink::Color(LIVE), Ink::Color(DEAD), Ink::Color(RETURN), Ink::Color(RETURN)]);
    assert!(live.symbols.is_empty() && live.paths.is_empty() && live.flows.is_empty());
}

#[test]
fn pressed_buttons_conduct_and_the_lamp_works() {
    let l = lamp_circuit();
    let live = live_of(&l, &["-S1"]);
    assert_eq!(live.wires[&l.wires[1]], Ink::Color(LIVE));
    assert_eq!(live.wires[&l.wires[2]], Ink::Color(RETURN));
    assert_eq!(live.symbols.get(&l.s1), Some(&Ink::Color(ACTUATED)));
    assert_eq!(live.symbols.get(&l.p1), None);
    assert_eq!(live.paths.len(), 1);
    let live = live_of(&l, &["-S1", "-S2"]);
    assert_eq!(live.wires[&l.wires[2]], Ink::Color(LIVE));
    assert_eq!(live.wires[&l.wires[3]], Ink::Color(RETURN));
    assert_eq!(live.symbols.get(&l.s2), Some(&Ink::Color(ACTUATED)));
    assert_eq!(live.symbols.get(&l.p1), Some(&Ink::Color(WORKING)));
    // The paths run from connection point to connection point of the buttons.
    assert_eq!(live.paths.len(), 2);
    let (a, b, ink) = live.paths[0];
    assert_eq!(ink, Ink::Color(LIVE));
    assert!((a.x - b.x).abs() < 0.01 && (a.y - b.y).abs() > 5.0, "{a:?} {b:?}");
}

#[test]
fn a_page_without_simulated_symbols_or_an_unknown_page_shows_nothing() {
    let l = lamp_circuit();
    let nl = Netlist::build(&l.k.prj, true);
    let run = Run::new(Circuit::build(&l.k.prj, &nl));
    assert_eq!(page(&run, &l.k.prj, &nl, 7), Live::default());
}

#[derive(Default)]
struct Lines {
    lines: Vec<(P, P, f32, Ink)>,
    arrows: Vec<Vec<P>>,
    beads: Vec<P>,
}

impl Draw for Lines {
    fn line(&mut self, a: P, b: P, width: f32, ink: Ink, _dashed: bool) {
        self.lines.push((a, b, width, ink));
    }
    fn poly(&mut self, pts: &[P], _closed: bool, _width: f32, _ink: Ink, _fill: bool) {
        self.arrows.push(pts.to_vec());
    }
    fn circle(&mut self, c: P, _r: f32, _width: f32, _ink: Ink, _fill: bool) {
        self.beads.push(c);
    }
    fn text(&mut self, _pos: P, _text: &str, _size: f32, _h: Anchor, _v: VAnchor, _ink: Ink) {}
}

#[test]
fn the_conducting_paths_are_drawn_wider_than_the_wires() {
    let l = lamp_circuit();
    let live = live_of(&l, &["-S1", "-S2"]);
    let mut d = Lines::default();
    draw(&mut d, &live, None);
    assert_eq!(d.lines.len(), 2);
    assert!(d.lines.iter().all(|l| l.2 > WIRE_W && l.3 == Ink::Color(LIVE)));
}

#[test]
fn currents_are_marked_by_arrowheads_on_a_still_picture_and_by_running_beads() {
    let l = lamp_circuit();
    assert!(live_of(&l, &["-S1"]).flows.is_empty(), "no current while a button is open");
    let live = live_of(&l, &["-S1", "-S2"]);
    assert_eq!(live.flows.len(), 4);
    let mut still = Lines::default();
    draw(&mut still, &live, None);
    assert!(still.beads.is_empty());
    assert!(!still.arrows.is_empty() && still.arrows.len() <= 4);
    // The current runs down the page from +24V: the tips point the way it flows.
    let between = live.flows.iter().find(|f| f.wire == l.wires[1]).unwrap();
    assert!(between.from.y < between.to.y);
    let (mut early, mut late) = (Lines::default(), Lines::default());
    draw(&mut early, &live, Some(0.1));
    draw(&mut late, &live, Some(0.4));
    assert!(early.arrows.is_empty() && !early.beads.is_empty());
    let on = |d: &Lines| d.beads.iter().copied().filter(|q| (q.x - between.from.x).abs() < 0.01 && q.y > between.from.y && q.y < between.to.y).map(|q| q.y).fold(f32::MAX, f32::min);
    assert!(on(&late) > on(&early), "the beads move the way the current flows");
    assert_eq!(live.opts().wire_inks, live.wires);
    assert_eq!(live.opts().symbol_inks, live.symbols);
}

#[test]
fn the_inputs_and_outputs_of_the_plc_that_are_on_are_shown_working() {
    let prj = crate::sample::demo_project();
    let nl = Netlist::build(&prj, true);
    let mut run = Run::new(Circuit::build(&prj, &nl));
    let point = |run: &Run, name: &str| run.circuit().points.iter().position(|p| p.name == name).unwrap();
    let (input, output) = (point(&run, "Part_present"), point(&run, "Fault"));
    let (card_in, card_out) = (run.circuit().points[input].symbol, run.circuit().points[output].symbol);
    let page_of = |id: u64| prj.pages.iter().position(|p| p.symbols.iter().any(|s| s.id == id)).unwrap();
    assert_eq!(page(&run, &prj, &nl, page_of(card_in)).symbols.get(&card_in), None);
    // Set by hand, without a voltage at the input.
    run.force(input, Some(crate::simulation::st::Value::Bool(true)));
    run.force(output, Some(crate::simulation::st::Value::Bool(true)));
    run.advance(0.05);
    assert_eq!(page(&run, &prj, &nl, page_of(card_in)).symbols.get(&card_in), Some(&Ink::Color(WORKING)));
    assert_eq!(page(&run, &prj, &nl, page_of(card_out)).symbols.get(&card_out), Some(&Ink::Color(WORKING)));
}

#[test]
fn a_cylinder_that_has_left_its_start_is_shown_actuated() {
    let prj = crate::sample::example("pneumatic_press").unwrap();
    let nl = Netlist::build(&prj, true);
    let mut run = Run::new(Circuit::build(&prj, &nl));
    let name = run.circuit().motions[0].name.clone();
    let (at, id) = prj.pages.iter().enumerate().find_map(|(i, pg)| pg.symbols.iter().find(|s| s.tag == name).map(|s| (i, s.id))).expect("the cylinder");
    assert!(!page(&run, &prj, &nl, at).symbols.contains_key(&id));
    let s2 = run.circuit().find_device("-S2").unwrap();
    run.operate(s2, true);
    run.advance(0.3);
    assert_eq!(page(&run, &prj, &nl, at).symbols.get(&id), Some(&Ink::Color(ACTUATED)));
    run.advance(2.0);
    assert_eq!(page(&run, &prj, &nl, at).symbols.get(&id), Some(&Ink::Color(ACTUATED)), "it stays out");
}

#[test]
fn hoses_show_their_pressure_and_valves_that_they_have_switched() {
    let prj = crate::sample::example("pneumatic_press").unwrap();
    let nl = Netlist::build(&prj, true);
    let mut run = Run::new(Circuit::build(&prj, &nl));
    let plan = run.circuit().fluid.clone();
    let name = run.circuit().motions[0].name.clone();
    let at = prj.pages.iter().position(|pg| pg.symbols.iter().any(|s| s.tag == name)).expect("the cylinder");
    let hoses: Vec<(u64, usize)> = prj.pages[at].wires.iter().filter_map(|w| plan.line(*nl.wire_net.get(&w.id)?).map(|l| (w.id, l))).collect();
    let inks = |run: &Run| {
        let live = page(run, &prj, &nl, at);
        hoses.iter().map(|(id, l)| (live.wires.get(id).cloned(), run.fluid().pressure[*l])).collect::<Vec<_>>()
    };
    let expected = |p: f64| Some(Ink::Color(if p.abs() < NO_PRESSURE { RETURN } else { LIVE }));
    let rest = inks(&run);
    assert!(!rest.is_empty() && rest.iter().all(|(ink, p)| *ink == expected(*p)), "{rest:?}");
    assert!(rest.iter().any(|(ink, _)| *ink == Some(Ink::Color(LIVE))) && rest.iter().any(|(ink, _)| *ink == Some(Ink::Color(RETURN))));
    let valves: Vec<u64> = plan.valves.iter().map(|v| v.symbol).collect();
    let live = page(&run, &prj, &nl, at);
    assert!(!valves.is_empty() && valves.iter().all(|v| !live.symbols.contains_key(v)));
    let s2 = run.circuit().find_device("-S2").unwrap();
    run.operate(s2, true);
    run.advance(0.3);
    let live = page(&run, &prj, &nl, at);
    let switched: Vec<usize> = (0..valves.len()).filter(|&i| run.valve(i)).collect();
    assert!(!switched.is_empty() && switched.iter().all(|&i| live.symbols.get(&valves[i]) == Some(&Ink::Color(ACTUATED))));
    // The side of the cylinder that was vented has the pressure now.
    let now = inks(&run);
    assert!(now.iter().all(|(ink, p)| *ink == expected(*p)));
    assert!(now.iter().zip(&rest).any(|(a, b)| a.0 != b.0));
}

/// A meter definition with more designations than its symbol has connection points and a
/// pair to one the symbol lacks: the page is drawn, the pair joins nothing (#644).
#[test]
fn a_pair_to_a_connection_point_the_symbol_lacks_joins_nothing() {
    let mut k = Kit::new();
    let plus = k.sym("pot_24", 20.0, 20.0, "", "");
    let minus = k.sym("pot_0v", 20.0, 140.0, "", "");
    let p0 = k.sym("wh_meter", 60.0, 40.0, "-P0", "");
    let p1 = k.sym("lamp", 60.0, 100.0, "-P1", "");
    k.wire((plus, ""), (p0, "1"));
    k.wire((p0, "2"), (p1, "X1"));
    k.wire((p1, "X2"), (minus, ""));
    k.part("-P1", FnKind::Signal, "X1 X2", |p| {
        p.voltage = "24 V DC".into();
        p.power = "2.4 W".into();
    });
    let d = crate::functions::FunctionDef { key: "user.wh".into(), name: "Meter".into(), kind: FnKind::Meter, symbol: "wh_meter".into(), pins: "1 2 3".into(), through: Some("1:3".into()), ..Default::default() };
    crate::functions::define(&mut k.prj, d).unwrap();
    k.prj.pages[0].symbols.iter_mut().find(|s| s.id == p0).unwrap().function_def = "user.wh".into();
    let nl = Netlist::build(&k.prj, true);
    let run = Run::new(Circuit::build(&k.prj, &nl));
    assert!(page(&run, &k.prj, &nl, 0).paths.is_empty());
    let s = k.prj.pages[0].symbols.iter().find(|s| s.id == p0).unwrap();
    assert!((0..2).all(|i| crate::sizing::declared_partner(&k.prj, s, i).is_none()));
}

/// A meter definition with four designations on a user symbol with two connection points:
/// the pair the symbol has passes the current, the other joins nothing (#644).
#[test]
fn a_meter_definition_on_a_user_symbol_with_fewer_connection_points() {
    let mut k = Kit::new();
    let mut meter = crate::symlib::from_def(&k.prj.symbol("wh_meter").unwrap(), &k.prj.symbols);
    meter.key = "user:my_meter".into();
    k.prj.symbols.push(meter);
    let plus = k.sym("pot_24", 20.0, 20.0, "", "");
    let minus = k.sym("pot_0v", 20.0, 140.0, "", "");
    let p0 = k.sym("user:my_meter", 60.0, 40.0, "-P0", "");
    let p1 = k.sym("lamp", 60.0, 100.0, "-P1", "");
    k.wire((plus, ""), (p0, "1"));
    k.wire((p0, "2"), (p1, "X1"));
    k.wire((p1, "X2"), (minus, ""));
    k.part("-P1", FnKind::Signal, "X1 X2", |p| {
        p.voltage = "24 V DC".into();
        p.power = "2.4 W".into();
    });
    let d = crate::functions::FunctionDef { key: "user.meter".into(), name: "Meter".into(), kind: FnKind::Meter, pins: "1 2 3 4".into(), through: Some("1:2 3:4".into()), ..Default::default() };
    crate::functions::define(&mut k.prj, d).unwrap();
    crate::functions::assign(&mut k.prj, p0, "user.meter").unwrap();
    let s = k.prj.pages[0].symbols.iter().find(|s| s.id == p0).unwrap();
    assert_eq!((crate::sizing::declared_partner(&k.prj, s, 0), crate::sizing::declared_partner(&k.prj, s, 1)), (Some(1), Some(0)));
    let nl = Netlist::build(&k.prj, true);
    let run = Run::new(Circuit::build(&k.prj, &nl));
    assert_eq!(page(&run, &k.prj, &nl, 0).paths.len(), 1);
}

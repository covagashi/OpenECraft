use super::*;
use crate::parts::FnKind;
use crate::simulation::Circuit;
use crate::testkit::Kit;

fn lamp(k: &mut Kit, tag: &str, x: f32) -> u64 {
    let id = k.sym("lamp", x, 80.0, tag, "");
    k.part(tag, FnKind::Signal, "X1 X2", |p| {
        p.voltage = "24 V DC".into();
        p.power = "2.4 W".into();
    });
    id
}

fn flows(k: &Kit, pressed: &[&str]) -> Vec<Flow> {
    let nl = Netlist::build(&k.prj, true);
    let mut run = Run::new(Circuit::build(&k.prj, &nl));
    for tag in pressed {
        let device = run.circuit().find_device(tag).unwrap();
        run.operate(device, true);
    }
    page(&run, &k.prj, &nl, 0)
}

fn of(flows: &[Flow], wire: u64) -> Flow {
    *flows.iter().find(|f| f.wire == wire).unwrap_or_else(|| panic!("no current through wire {wire}"))
}

#[test]
fn the_current_runs_from_plus_through_the_closed_button_and_the_lamp_to_minus() {
    let mut k = Kit::new();
    let plus = k.sym("pot_24", 20.0, 20.0, "", "");
    let minus = k.sym("pot_0v", 20.0, 140.0, "", "");
    let s1 = k.sym("pb_no", 60.0, 40.0, "-S1", "");
    let p1 = lamp(&mut k, "-P1", 60.0);
    let wires = [k.wire((plus, ""), (s1, "13")), k.wire((s1, "14"), (p1, "X1")), k.wire((p1, "X2"), (minus, ""))];
    assert!(flows(&k, &[]).is_empty(), "no current while the button is open");
    let found = flows(&k, &["-S1"]);
    assert_eq!(found.len(), 3);
    for w in wires {
        let f = of(&found, w);
        assert!((f.amps - 0.1).abs() < 0.002 && !f.alternating, "{f:?}");
    }
    // Downwards on the page: from the potential at the top to the one at the bottom.
    let (first, last) = (of(&found, wires[0]), of(&found, wires[2]));
    assert!(first.from.y < first.to.y, "{first:?}");
    assert!(last.from.y < last.to.y, "{last:?}");
    let middle = of(&found, wires[1]);
    assert!(middle.from.y < middle.to.y, "{middle:?}");
}

#[test]
fn the_currents_of_parallel_lamps_add_up_towards_the_source() {
    let mut k = Kit::new();
    let plus = k.sym("pot_24", 20.0, 20.0, "", "");
    let minus = k.sym("pot_0v", 20.0, 140.0, "", "");
    let (p1, p2) = (lamp(&mut k, "-P1", 60.0), lamp(&mut k, "-P2", 100.0));
    let feed = k.wire((plus, ""), (p1, "X1"));
    let on = k.wire((p1, "X1"), (p2, "X1"));
    let back = k.wire((p2, "X2"), (p1, "X2"));
    let home = k.wire((p1, "X2"), (minus, ""));
    let found = flows(&k, &[]);
    assert!((of(&found, feed).amps - 0.2).abs() < 0.004 && (of(&found, home).amps - 0.2).abs() < 0.004);
    assert!((of(&found, on).amps - 0.1).abs() < 0.002 && (of(&found, back).amps - 0.1).abs() < 0.002);
    // To the second lamp and back from it.
    assert!(of(&found, on).from.x < of(&found, on).to.x);
    assert!(of(&found, back).from.x > of(&found, back).to.x);
}

fn amps(re: f64) -> Option<Phasor> {
    Some(Phasor { re, im: 0.0 })
}

#[test]
fn a_tree_is_solved_from_its_leaves_and_one_unknown_takes_the_rest() {
    let mut feed = vec![amps(1.0), amps(-0.25), None];
    let found = solve(3, &[(0, 1), (2, 1)], &mut feed);
    assert_eq!(found, vec![amps(1.0), amps(-0.75)]);
}

#[test]
fn rings_and_parts_with_two_unknowns_are_left_out() {
    let mut feed = vec![amps(1.0), amps(0.0), amps(-1.0)];
    assert_eq!(solve(3, &[(0, 1), (1, 2), (2, 0)], &mut feed), vec![None, None, None]);
    let mut feed = vec![None, amps(1.0), None, amps(2.0), amps(-2.0)];
    assert_eq!(solve(5, &[(0, 1), (1, 2), (3, 4)], &mut feed), vec![None, None, amps(2.0)]);
}

/// A generic definition with pairs assigned to another symbol (a coil): the current passes
/// it by the pairs, as the calculations read them, instead of the coil's load (#644).
#[test]
fn the_current_passes_a_generic_definition_assigned_to_another_symbol() {
    let mut k = Kit::new();
    let plus = k.sym("pot_24", 20.0, 20.0, "", "");
    let minus = k.sym("pot_0v", 20.0, 140.0, "", "");
    let x = k.sym("coil", 60.0, 40.0, "-X1", "");
    let p1 = lamp(&mut k, "-P1", 60.0);
    let wires = [k.wire((plus, ""), (x, "A1")), k.wire((x, "A2"), (p1, "X1")), k.wire((p1, "X2"), (minus, ""))];
    let generic = crate::functions::FunctionDef { key: "user.link".into(), name: "Link".into(), kind: FnKind::Generic, symbol: "coil".into(), through: Some("A1:A2".into()), ..Default::default() };
    crate::functions::define(&mut k.prj, generic).unwrap();
    k.prj.pages[0].symbols.iter_mut().find(|s| s.id == x).unwrap().function_def = "user.link".into();
    let found = flows(&k, &[]);
    assert!(wires.iter().all(|&w| (of(&found, w).amps - 0.1).abs() < 0.002), "{found:?}");
}

/// +24V → direct energy meter -P0 (1 → 2) → lamp -P1 → 0V; the meter's definition `function`.
fn behind_a_meter(function: Option<&str>) -> (Kit, [u64; 3]) {
    let mut k = Kit::new();
    let plus = k.sym("pot_24", 20.0, 20.0, "", "");
    let minus = k.sym("pot_0v", 20.0, 140.0, "", "");
    let p0 = k.sym("kwh3", 60.0, 40.0, "-P0", "");
    let p1 = lamp(&mut k, "-P1", 60.0);
    let wires = [k.wire((plus, ""), (p0, "1")), k.wire((p0, "2"), (p1, "X1")), k.wire((p1, "X2"), (minus, ""))];
    if let Some(f) = function {
        k.prj.pages[0].symbols.iter_mut().find(|s| s.id == p0).unwrap().function_def = f.into();
    }
    (k, wires)
}

#[test]
fn the_current_passes_a_direct_energy_meter() {
    let (k, wires) = behind_a_meter(None);
    let found = flows(&k, &[]);
    assert!(wires.iter().all(|&w| (of(&found, w).amps - 0.1).abs() < 0.002), "{found:?}");
}

/// A definition derived from the meter before it declared its pairs (#644).
#[test]
fn the_current_passes_a_meter_of_an_older_derived_definition() {
    let (mut k, wires) = behind_a_meter(Some("user.meter"));
    let base = crate::functions::builtin_def("fn.energy_meter").unwrap().clone();
    crate::functions::define(&mut k.prj, crate::functions::FunctionDef { key: "user.meter".into(), through: None, builtin: false, ..base }).unwrap();
    let found = flows(&k, &[]);
    assert!(wires.iter().all(|&w| (of(&found, w).amps - 0.1).abs() < 0.002), "{found:?}");
}

/// A kwh3 given the built-in measuring instrument: the pairs of the kwh3 apply (#644).
#[test]
fn the_current_passes_a_kwh3_given_another_built_in_meter_definition() {
    let (k, wires) = behind_a_meter(Some("fn.meter"));
    let found = flows(&k, &[]);
    assert!(wires.iter().all(|&w| (of(&found, w).amps - 0.1).abs() < 0.002), "{found:?}");
}

/// A copy of the measuring instrument, edited, on a kwh3: it inherits the pairs of the kwh3
/// as the original does (#644).
#[test]
fn the_current_passes_a_kwh3_given_an_edited_copy_of_the_measuring_instrument() {
    let (mut k, wires) = behind_a_meter(Some("user.meter"));
    let copy = crate::functions::derive(&k.prj, crate::functions::builtin_def("fn.meter").unwrap());
    let mut edited = crate::functions::FunctionDef { key: "user.meter".into(), pins: "1 3 5 N 2 4 6 N'".into(), ..copy.clone() };
    crate::functions::follow_through(&copy, &mut edited);
    crate::functions::define(&mut k.prj, edited).unwrap();
    let found = flows(&k, &[]);
    assert!(wires.iter().all(|&w| (of(&found, w).amps - 0.1).abs() < 0.002), "{found:?}");
}

/// Pairs that name points the definition's designations lack join nothing, as the
/// definition reports them (#644).
#[test]
fn pairs_that_do_not_fit_the_designations_join_nothing() {
    let (mut k, _) = behind_a_meter(Some("user.meter"));
    let base = crate::functions::builtin_def("fn.energy_meter").unwrap().clone();
    let d = crate::functions::FunctionDef { key: "user.meter".into(), pins: "L1 L2 L3 PEN L1' L2' L3' PEN'".into(), builtin: false, ..base };
    crate::functions::define(&mut k.prj, d).unwrap();
    let s = k.prj.pages[0].symbols.iter().find(|s| s.sym == "kwh3").unwrap();
    assert!((0..8).all(|i| crate::sizing::declared_partner(&k.prj, s, i).is_none()));
}

/// Renamed designations of the meter: the pairs still name its connection points.
#[test]
fn the_current_passes_a_meter_with_renamed_designations() {
    let (mut k, wires) = behind_a_meter(None);
    let s = k.prj.pages[0].symbols.iter_mut().find(|s| s.sym == "kwh3").unwrap();
    s.pins = s.pins.iter().map(|d| format!("X{d}")).collect();
    let found = flows(&k, &[]);
    assert!(wires.iter().all(|&w| (of(&found, w).amps - 0.1).abs() < 0.002), "{found:?}");
}

/// Pairs a load carries anyway (an older library): it stays a load, no link (#644).
#[test]
fn a_load_with_declared_pairs_stays_a_load() {
    let (mut k, wires) = behind_a_meter(None);
    let lamp = k.prj.pages[0].symbols.iter().find(|s| s.tag == "-P1").unwrap().clone();
    let base = crate::functions::of_symbol(&k.prj, &lamp).unwrap().clone();
    let pins = k.prj.symbol(&lamp.sym).unwrap().pins.iter().map(|p| p.label.to_string()).collect::<Vec<_>>().join(":");
    k.prj.property_db.functions.push(crate::functions::FunctionDef { key: "user.lamp".into(), through: Some(pins), builtin: false, ..base });
    k.prj.pages[0].symbols.iter_mut().find(|s| s.tag == "-P1").unwrap().function_def = "user.lamp".into();
    let found = flows(&k, &[]);
    assert!(wires.iter().all(|&w| (of(&found, w).amps - 0.1).abs() < 0.002), "{found:?}");
}

/// A meter definition of an older file with designations of its own: the pairs it inherits
/// name the labels of the kwh3, so the current passes as before (#644).
#[test]
fn the_current_passes_a_meter_of_an_older_definition_with_its_own_designations() {
    let (mut k, wires) = behind_a_meter(Some("user.meter"));
    let base = crate::functions::builtin_def("fn.energy_meter").unwrap().clone();
    let d = crate::functions::FunctionDef { key: "user.meter".into(), pins: "L1 L2 L3 N L1' L2' L3' N'".into(), through: None, builtin: false, ..base };
    crate::functions::define(&mut k.prj, d).unwrap();
    let found = flows(&k, &[]);
    assert!(wires.iter().all(|&w| (of(&found, w).amps - 0.1).abs() < 0.002), "{found:?}");
}

/// A copy of the energy meter moved to a user symbol with the labels of a kwh3: the pairs
/// stay and the current passes (#644).
#[test]
fn the_current_passes_a_copy_of_the_energy_meter_moved_to_a_user_symbol() {
    let mut k = Kit::new();
    let mut meter = crate::symlib::from_def(&k.prj.symbol("kwh3").unwrap(), &k.prj.symbols);
    meter.key = "user:my_meter".into();
    k.prj.symbols.push(meter);
    let plus = k.sym("pot_24", 20.0, 20.0, "", "");
    let minus = k.sym("pot_0v", 20.0, 140.0, "", "");
    let p0 = k.sym("user:my_meter", 60.0, 40.0, "-P0", "");
    let p1 = lamp(&mut k, "-P1", 60.0);
    let wires = [k.wire((plus, ""), (p0, "1")), k.wire((p0, "2"), (p1, "X1")), k.wire((p1, "X2"), (minus, ""))];
    let base = crate::functions::derive(&k.prj, crate::functions::builtin_def("fn.energy_meter").unwrap());
    let mut d = crate::functions::FunctionDef { key: "user.meter".into(), symbol: "user:my_meter".into(), ..base.clone() };
    crate::functions::follow_through(&base, &mut d);
    assert_eq!(d.through.as_deref(), Some("1:2 3:4 5:6 N:N'"));
    crate::functions::define(&mut k.prj, d).unwrap();
    k.prj.pages[0].symbols.iter_mut().find(|s| s.id == p0).unwrap().function_def = "user.meter".into();
    let found = flows(&k, &[]);
    assert!(wires.iter().all(|&w| (of(&found, w).amps - 0.1).abs() < 0.002), "{found:?}");
}

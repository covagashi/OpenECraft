use super::*;
use crate::netlist::Netlist;
use crate::parts::FnKind;
use crate::simulation::{live, trip, Circuit};
use crate::testkit::Kit;
use crate::render::Ink;
use crate::simulation::Drive;

fn run_of(k: &Kit) -> Run {
    Run::new(Circuit::build(&k.prj, &Netlist::build(&k.prj, true)))
}

fn dev(run: &Run, tag: &str) -> usize {
    run.circuit().devices.iter().position(|d| d.tag.ends_with(tag)).unwrap_or_else(|| panic!("no device {tag}"))
}

fn names(run: &Run, s: &Short) -> (String, String) {
    let c = run.circuit();
    (c.nodes[s.nodes.0].name.clone(), c.nodes[s.nodes.1].name.clone())
}

/// L1, L2, L3, N and PE; a push button -S6 between L2 and L3, a lamp -P1 between L1
/// and N.
fn phases() -> (Kit, u64) {
    let mut k = Kit::new();
    let pots: Vec<u64> = ["pot_l1", "pot_l2", "pot_l3", "pot_n", "pot_pe"].iter().enumerate().map(|(i, key)| k.sym(key, 20.0, 20.0 + 8.0 * i as f32, "", "")).collect();
    let s6 = k.sym("pb_no", 100.0, 80.0, "-S6", "");
    let p1 = k.sym("lamp", 60.0, 100.0, "-P1", "");
    k.wire((pots[1], ""), (s6, "13"));
    k.wire((s6, "14"), (pots[2], ""));
    k.wire((pots[0], ""), (p1, "X1"));
    k.wire((p1, "X2"), (pots[3], ""));
    k.part("-P1", FnKind::Signal, "X1 X2", |p| {
        p.voltage = "230 V".into();
        p.power = "23 W".into();
    });
    (k, s6)
}

#[test]
fn a_push_button_between_two_phases_is_a_short_circuit_while_it_is_pressed() {
    let (k, s6_id) = phases();
    let mut run = run_of(&k);
    let s6 = dev(&run, "-S6");
    assert!(run.shorts().is_empty() && run.shorted().is_empty(), "{:?}", run.shorts());
    run.operate(s6, true);
    assert_eq!(run.shorted().len(), 1);
    let short = run.shorts()[0].clone();
    assert_eq!(names(&run, &short), ("L2".into(), "L3".into()));
    assert_eq!(short.devices, [s6]);
    assert_eq!(short.source, None);
    assert_eq!(short.message(run.circuit()), "Short circuit between L2 and L3 through -S6");
    // The page shows the push button that makes the short circuit.
    let live = live::page(&run, &k.prj, &Netlist::build(&k.prj, true), 0);
    assert_eq!(live.symbols.get(&s6_id), Some(&Ink::Color(live::FAULT)));
    // Told once while it lasts.
    run.advance(0.5);
    assert_eq!(run.shorts().len(), 1);
    run.operate(s6, false);
    assert!(run.shorted().is_empty());
    run.advance(0.5);
    run.operate(s6, true);
    assert_eq!(run.shorts().len(), 2);
    assert!(near(run.shorts()[1].time, 1.0), "{}", run.shorts()[1].time);
}

fn near(a: f64, b: f64) -> bool {
    (a - b).abs() < 1e-6
}

#[test]
fn an_earth_fault_of_a_phase_and_a_shorted_lamp_are_short_circuits() {
    let (k, _) = phases();
    let mut run = run_of(&k);
    let p1 = dev(&run, "-P1");
    run.set_fault(p1, Some(Fault::Earth));
    assert_eq!(run.shorted().len(), 1);
    let short = &run.shorted()[0];
    assert_eq!(names(&run, short), ("PE".into(), "L1".into()));
    assert_eq!(short.message(run.circuit()), "Short circuit between PE and L1 through -P1");
    run.set_fault(p1, None);
    assert!(run.shorted().is_empty());
    // The lamp shorted joins L1 and N.
    run.set_fault(p1, Some(Fault::Short));
    assert_eq!(names(&run, &run.shorted()[0]), ("L1".into(), "N".into()));
}

#[test]
fn a_switch_across_the_output_of_a_power_supply_shorts_it() {
    let mut k = Kit::new();
    let l1 = k.sym("pot_l1", 20.0, 20.0, "", "");
    let n = k.sym("pot_n", 20.0, 28.0, "", "");
    let t1 = k.sym("psu", 60.0, 80.0, "-T1", "");
    let s1 = k.sym("pb_no", 120.0, 140.0, "-S1", "");
    k.wire((l1, ""), (t1, "L"));
    k.wire((n, ""), (t1, "N"));
    k.wire((t1, "L+"), (s1, "13"));
    k.wire((s1, "14"), (t1, "M"));
    k.part("-T1", FnKind::PowerSupply, "L N PE L+ M", |p| {
        p.voltage = "230 V AC / 24 V DC".into();
        p.current = "5 A".into();
    });
    let mut run = run_of(&k);
    assert!(run.shorts().is_empty(), "{:?}", run.shorts());
    run.operate(dev(&run, "-S1"), true);
    assert_eq!(run.shorted().len(), 1);
    let short = &run.shorted()[0];
    assert_eq!(short.source, Some(run.circuit().devices[dev(&run, "-T1")].elements[0]));
    assert_eq!(short.message(run.circuit()), "-T1 is short-circuited through -S1");
}

#[test]
fn a_short_circuit_behind_a_circuit_breaker_ends_when_it_trips() {
    let mut k = Kit::new();
    let plus = k.sym("pot_24", 20.0, 20.0, "", "");
    let minus = k.sym("pot_0v", 20.0, 160.0, "", "");
    let f1 = k.sym("cb1", 60.0, 40.0, "-F1", "");
    let p1 = k.sym("lamp", 60.0, 110.0, "-P1", "");
    k.wire((plus, ""), (f1, "1"));
    k.wire((f1, "2"), (p1, "X1"));
    k.wire((p1, "X2"), (minus, ""));
    k.part("-F1", FnKind::Breaker1, "1 2", |p| {
        p.current = "6 A".into();
        p.tech_data = "Characteristic: C".into();
    });
    let mut run = run_of(&k);
    let (f1, p1) = (dev(&run, "-F1"), dev(&run, "-P1"));
    run.set_fault(p1, Some(Fault::Short));
    assert_eq!(run.shorted().len(), 1);
    assert_eq!(run.shorted()[0].devices, [f1, p1]);
    assert_eq!(run.shorted()[0].message(run.circuit()), "Short circuit between +24V and 0V through -F1, -P1");
    run.advance(2.0 * trip::MAGNETIC);
    assert!(!run.is_on(f1) && run.shorted().is_empty());
    assert_eq!(run.shorts().len(), 1);
}

#[test]
fn neutral_and_earth_joined_are_no_short_circuit() {
    let mut k = Kit::new();
    let n = k.sym("pot_n", 20.0, 20.0, "", "");
    let pe = k.sym("pot_pe", 20.0, 28.0, "", "");
    let s1 = k.sym("pb_no", 60.0, 60.0, "-S1", "");
    k.wire((n, ""), (s1, "13"));
    k.wire((s1, "14"), (pe, ""));
    let mut run = run_of(&k);
    run.operate(dev(&run, "-S1"), true);
    assert!(run.shorts().is_empty(), "{:?}", run.shorts());
}

#[test]
fn no_device_of_the_examples_makes_a_short_circuit() {
    let projects = std::iter::once(("demo", crate::sample::demo_project())).chain(crate::sample::EXAMPLES.iter().map(|e| (e.key, (e.build)())));
    for (key, prj) in projects {
        let mut run = Run::new(Circuit::build(&prj, &Netlist::build(&prj, true)));
        let operable: Vec<usize> = (0..run.circuit().devices.len()).filter(|&d| !matches!(run.circuit().devices[d].drive, Drive::Coil | Drive::None)).collect();
        for d in operable {
            let on = run.is_on(d);
            run.operate(d, !on);
            run.advance(0.5);
            run.operate(d, on);
            run.advance(0.5);
        }
        let shorts: Vec<String> = run.shorts().iter().map(|s| s.message(run.circuit())).collect();
        assert!(shorts.is_empty(), "{key}: {shorts:?}");
    }
}

#[test]
fn a_contact_that_bounces_makes_one_short_circuit() {
    let (mut k, _) = phases();
    k.prj.simulation.bounce = true;
    let mut run = run_of(&k);
    run.operate(dev(&run, "-S6"), true);
    run.advance(0.1);
    assert_eq!(run.shorts().len(), 1, "{:?}", run.shorts());
    assert_eq!(run.shorted().len(), 1);
}

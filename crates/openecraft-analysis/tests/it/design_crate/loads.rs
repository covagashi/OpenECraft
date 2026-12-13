#![allow(unused_imports)]
use openecraft_core::loads::*;
// uses of the module
use openecraft_core::electrical::{circuits, mains, value_with_unit};
use openecraft_core::model::*;
use openecraft_core::netlist::Netlist;
use openecraft_core::parts::{kind_of_symbol, FnKind, Part};
use openecraft_core::potentials::PotentialKind;
use openecraft_core::issue::{Issue, Severity};
use openecraft_core::sizing::{device_parts, is_protective, parse_current, parse_voltage, passes_current};
use openecraft_core::symbols::Func;
use std::collections::{BTreeMap, BTreeSet};
use openecraft_core::testkit::Kit;

#[test]
fn powers_and_diversity() {
    assert_eq!(parse_power("0.75 kW"), Some(750.0));
    assert_eq!(parse_power("60 W"), Some(60.0));
    assert_eq!(parse_power("100 VA"), None);
    assert_eq!(parse_apparent("1.6 kVA"), Some(1600.0));
    assert_eq!(output_voltage("230 V AC / 24 V DC"), Some(24.0));
    assert_eq!([1, 2, 4, 6, 12].map(rated_diversity), [1.0, 0.9, 0.8, 0.7, 0.6]);
}

/// L1 L2 L3 → -Q1 → motor -M1 (1.9 A); L1 → -F1 → heater -E1 (1 kW) → N.
fn machine(heater: &str) -> Kit {
    let mut k = Kit::new();
    let pots: Vec<u64> = ["L1", "L2", "L3"].iter().enumerate().map(|(i, l)| k.sym(&format!("pot_{}", l.to_lowercase()), 100.0 + 8.0 * i as f32, 20.0, "", l)).collect();
    let q1 = k.sym("mps3", 100.0, 40.0, "-Q1", "");
    let m1 = k.sym("motor3", 100.0, 70.0, "-M1", "");
    for (i, (a, b)) in [("1", "2"), ("3", "4"), ("5", "6")].iter().enumerate() {
        k.wire((pots[i], ""), (q1, a));
        k.wire((q1, b), (m1, ["U1", "V1", "W1"][i]));
    }
    k.part("-Q1", FnKind::MotorProtection, "1 2 3 4 5 6", |p| p.current = "2.5 - 4 A".into());
    k.part("-M1", FnKind::Motor3, "U1 V1 W1 PE", |p| {
        p.current = "1.9 A".into();
        p.power = "0.75 kW".into();
    });
    let f1 = k.sym("cb1", 200.0, 40.0, "-F1", "");
    let e1 = k.sym("heater", 200.0, 70.0, "-E1", "");
    let n = k.sym("pot_n", 200.0, 100.0, "", "N");
    k.wire((pots[0], ""), (f1, "1"));
    k.wire((f1, "2"), (e1, "1"));
    k.wire((e1, "2"), (n, ""));
    k.part("-F1", FnKind::Breaker1, "1 2", |p| p.current = "16 A".into());
    k.part("-E1", FnKind::Heater, "1 2", |p| p.power = heater.into());
    k
}

#[test]
fn loads_of_the_mains_and_their_feeders() {
    let k = machine("1 kW");
    let c = calculate(&k.prj, &Netlist::build(&k.prj, true));
    assert_eq!(c.loads.len(), 2);
    let m = &c.loads[0];
    assert_eq!((m.device.as_str(), m.feeder.as_str(), m.three_phase), ("-M1", "-Q1", true));
    assert!((m.current - 1.9).abs() < 1e-4);
    assert!((m.apparent - 3f32.sqrt() * 0.4 * 1.9).abs() < 1e-4);
    let e = &c.loads[1];
    let i = 1000.0 / (400.0 / 3f32.sqrt());
    assert_eq!((e.device.as_str(), e.feeder.as_str(), e.three_phase), ("-E1", "-F1", false));
    assert!((e.current - i).abs() < 1e-3 && (e.power - 1.0).abs() < 1e-6);
    assert_eq!(c.feeders.iter().map(|f| f.device.as_str()).collect::<Vec<_>>(), ["-Q1", "-F1"]);
    assert!((c.phases["L1"] - (1.9 + i)).abs() < 1e-3 && (c.phases["L2"] - 1.9).abs() < 1e-4);
    assert!(c.unbalance > 50.0);
    assert_eq!(c.diversity, 0.9);
    assert!((c.demand - 0.9 * c.installed.1).abs() < 1e-5);
}

/// An inverter / charger rated in VA draws its apparent power, not its DC charge current
/// at the AC voltage (#644).
#[test]
fn a_power_supply_rated_in_va_draws_its_apparent_power() {
    let p = Part { power: "5000 VA".into(), voltage: "48 V DC / 230 V AC".into(), current: "70 A charge, 50 A transfer".into(), tech_data: "Efficiency: 96 %".into(), ..Default::default() };
    let (w, va) = demand(&p, FnKind::PowerSupply, 230.0, false).unwrap();
    assert!((va - 5000.0 / 0.96).abs() < 1.0, "{va}");
    assert!((w - va * 0.95).abs() < 1.0, "{w}");
    // Rated in W it stays as it was.
    let p = Part { power: "240 W".into(), ..Default::default() };
    let (w, _) = demand(&p, FnKind::PowerSupply, 230.0, false).unwrap();
    assert!((w - 240.0 / 0.9).abs() < 0.1, "{w}");
}

/// L1 L2 L3 → -Q1 (3-pole) → three 1 kW heaters, on the phases `on`, each to N.
fn heaters(on: [usize; 3]) -> Kit {
    let mut k = Kit::new();
    let pots: Vec<u64> = ["L1", "L2", "L3"].iter().enumerate().map(|(i, l)| k.sym(&format!("pot_{}", l.to_lowercase()), 100.0 + 8.0 * i as f32, 20.0, "", l)).collect();
    let n = k.sym("pot_n", 300.0, 20.0, "", "N");
    let q1 = k.sym("cb3", 100.0, 40.0, "-Q1", "");
    for (i, (a, _)) in [("1", "2"), ("3", "4"), ("5", "6")].iter().enumerate() {
        k.wire((pots[i], ""), (q1, a));
    }
    for (j, &phase) in on.iter().enumerate() {
        let tag = format!("-E{}", j + 1);
        let e = k.sym("heater", 100.0 + 40.0 * j as f32, 80.0, &tag, "");
        k.wire((q1, ["2", "4", "6"][phase]), (e, "1"));
        k.wire((e, "2"), (n, ""));
        k.part(&tag, FnKind::Heater, "1 2", |p| p.power = "1 kW".into());
    }
    k.part("-Q1", FnKind::Breaker3, "1 2 3 4 5 6", |p| p.current = "16 A".into());
    k
}

/// Single-phase loads on different phases of a 3-pole device add up only on their own
/// phase (#644).
#[test]
fn a_feeder_carries_the_current_of_its_most_loaded_phase() {
    let current = |on| {
        let k = heaters(on);
        let c = calculate(&k.prj, &Netlist::build(&k.prj, true));
        let f = c.feeders.iter().find(|f| f.device == "-Q1").unwrap();
        assert_eq!(f.loads, 3);
        f.current
    };
    let (spread, together) = (current([0, 1, 2]), current([0, 0, 0]));
    let k = heaters([0, 0, 0]);
    assert!(spread > 0.0 && (together - 3.0 * spread * diversity(&k.prj.electrical, 3)).abs() < 1e-3, "{spread} {together}");
}

/// A load between L1 and L2 counts on both phases, one between L1 and N on L1 (#644).
#[test]
fn a_load_between_two_phases_counts_on_both() {
    let mut k = Kit::new();
    let pots: Vec<u64> = ["L1", "L2", "L3"].iter().enumerate().map(|(i, l)| k.sym(&format!("pot_{}", l.to_lowercase()), 100.0 + 8.0 * i as f32, 20.0, "", l)).collect();
    let n = k.sym("pot_n", 300.0, 20.0, "", "N");
    let q1 = k.sym("cb3", 100.0, 40.0, "-Q1", "");
    for (i, a) in ["1", "3", "5"].iter().enumerate() {
        k.wire((pots[i], ""), (q1, a));
    }
    let e1 = k.sym("heater", 100.0, 80.0, "-E1", "");
    k.wire((q1, "2"), (e1, "1"));
    k.wire((e1, "2"), (q1, "4"));
    let e2 = k.sym("heater", 140.0, 80.0, "-E2", "");
    k.wire((q1, "2"), (e2, "1"));
    k.wire((e2, "2"), (n, ""));
    for t in ["-E1", "-E2"] {
        k.part(t, FnKind::Heater, "1 2", |p| p.power = "1 kW".into());
    }
    k.part("-Q1", FnKind::Breaker3, "1 2 3 4 5 6", |p| p.current = "16 A".into());
    let c = calculate(&k.prj, &Netlist::build(&k.prj, true));
    let i = |t: &str| c.loads.iter().find(|l| l.device == t).unwrap().current;
    let (i1, i2) = (i("-E1"), i("-E2"));
    // Between L1 and L2 at the line-to-line voltage, between L1 and N at the phase voltage.
    assert!((i1 - 1000.0 / 400.0).abs() < 1e-3 && (i2 - 1000.0 / (400.0 / 3f32.sqrt())).abs() < 1e-3, "{i1} {i2}");
    assert!((c.phases["L1"] - (i1 + i2)).abs() < 1e-3 && (c.phases["L2"] - i1).abs() < 1e-3, "{:?}", c.phases);
    let q = c.feeders.iter().find(|f| f.device == "-Q1").unwrap();
    assert!((q.current - (i1 + i2) * diversity(&k.prj.electrical, 2)).abs() < 1e-3, "{}", q.current);
}

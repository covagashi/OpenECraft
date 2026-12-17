#![allow(unused_imports)]
use openecraft_core::electrical::*;
// uses of the module
use openecraft_core::model::*;
use openecraft_core::netlist::Netlist;
use openecraft_core::parts::{kind_of_symbol, FnKind};
use openecraft_core::potentials::PotentialKind;
use openecraft_core::protection::Protection;
use openecraft_core::sizing::{fed_at_even, is_protective, on_line_side, passes_current, primary_partner, protected_nets};
use std::collections::{BTreeMap, BTreeSet};
use openecraft_core::model::electrical::{Conditions, Coordination, Earthing, Electrical, Insulation, Material, Supply, Transformer};
use openecraft_core::sizing::partner_pin;
use openecraft_core::testkit::Kit;

#[test]
fn installation_conditions_correct_the_capacity() {
    let mut c = Conditions::default();
    assert!((c.factor() - 1.0).abs() < 1e-6);
    c.ambient = 50.0;
    assert!((c.factor() - (20f32 / 30.0).sqrt()).abs() < 1e-5);
    c.ambient = 40.0;
    c.grouped = 3;
    assert!((c.factor() - 0.7).abs() < 1e-6);
    c.grouped = 10;
    assert!((c.factor() - 0.5).abs() < 1e-6);
    c.grouped = 1;
    c.material = Material::Aluminium;
    assert!((c.factor() - 0.78).abs() < 1e-6);
    assert!((c.rho_hot() - 0.036).abs() < 1e-6);
    assert_eq!(c.k(), 76.0);
    assert!((Conditions::default().rho_hot() - 0.0225).abs() < 1e-6);
}

#[test]
fn values_with_units() {
    assert_eq!(value_with_unit("0.75 kW", "kW"), Some(0.75));
    assert_eq!(value_with_unit("60 W", "W"), Some(60.0));
    assert_eq!(value_with_unit("0.75 kW", "W"), None);
    assert_eq!(value_with_unit("1.5 kVA", "VA"), None);
    assert_eq!(value_with_unit("Breaking capacity 6,5 kA", "kA"), Some(6.5));
    assert_eq!(value_with_unit("30 mA, type A", "mA"), Some(30.0));
    assert_eq!(value_with_unit("4 kW / 400 V", "W"), None);
}

#[test]
fn potential_kinds_from_definitions_and_names() {
    let prj = Project::new_default();
    assert_eq!(net_kind(&prj, "L2"), PotentialKind::L);
    assert_eq!(net_kind(&prj, "+24V"), PotentialKind::DcPlus);
    let bare = Project::default();
    assert_eq!(net_kind(&bare, "L3"), PotentialKind::L);
    assert_eq!(net_kind(&bare, "PEN"), PotentialKind::Pe);
    assert_eq!(net_kind(&bare, "X"), PotentialKind::Other);
}

/// L1 → -F0 (C32) → -F1 (C16) → heater; a breaker on +24V is no circuit of the mains.
#[test]
fn circuits_of_the_mains_with_the_device_upstream() {
    let mut k = Kit::new();
    let l1 = k.sym("pot_l1", 100.0, 20.0, "", "L1");
    let f0 = k.sym("cb1", 100.0, 40.0, "-F0", "");
    let f1 = k.sym("cb1", 100.0, 60.0, "-F1", "");
    let e1 = k.sym("heater", 100.0, 80.0, "-E1", "");
    k.wire((l1, ""), (f0, "1"));
    k.wire((f0, "2"), (f1, "1"));
    k.wire((f1, "2"), (e1, "1"));
    let p24 = k.sym("pot_24", 200.0, 20.0, "", "+24V");
    let f9 = k.sym("cb1", 200.0, 40.0, "-F9", "");
    k.wire((p24, ""), (f9, "1"));
    k.part("-F0", FnKind::Breaker1, "1 2", |p| p.current = "32 A".into());
    k.part("-F1", FnKind::Breaker1, "1 2", |p| p.current = "16 A".into());
    k.part("-F9", FnKind::Breaker1, "1 2", |p| p.current = "2 A".into());
    let nl = Netlist::build(&k.prj, true);
    let m = mains(&k.prj, &nl);
    assert!(m.values().all(|p| p == "L1"));
    let cs = circuits(&k.prj, &nl);
    assert_eq!(cs.iter().map(|c| c.device.as_str()).collect::<Vec<_>>(), ["-F0", "-F1"]);
    assert_eq!((cs[0].parent, cs[1].parent), (None, Some(0)));
    assert_eq!(cs[1].phases.iter().collect::<Vec<_>>(), ["L1"]);
    assert!(cs[1].is_final() && cs[1].residual.is_none());
    assert_eq!(cs[0].protection.rated, 32.0);
}

/// A residual current device protects the breakers behind it, not those beside it.
#[test]
fn residual_current_devices_protect_the_circuits_behind_them() {
    let mut k = Kit::new();
    let l1 = k.sym("pot_l1", 100.0, 20.0, "", "L1");
    let q1 = k.sym("rcd4", 100.0, 40.0, "-Q1", "");
    let f1 = k.sym("cb1", 100.0, 60.0, "-F1", "");
    let f2 = k.sym("cb1", 60.0, 40.0, "-F2", "");
    k.wire((l1, ""), (q1, "1"));
    k.wire((q1, "2"), (f1, "1"));
    k.wire((l1, ""), (f2, "1"));
    k.part("-Q1", FnKind::ResidualCurrent, "1 3 5 N 2 4 6 N'", |p| {
        p.current = "40 A".into();
        p.tech_data = "Rated residual current: 100 mA".into();
    });
    k.part("-F1", FnKind::Breaker1, "1 2", |p| p.current = "16 A".into());
    k.part("-F2", FnKind::Breaker1, "1 2", |p| p.current = "16 A".into());
    let cs = circuits(&k.prj, &Netlist::build(&k.prj, true));
    let by = |t: &str| cs.iter().find(|c| c.device == t).unwrap();
    assert_eq!(by("-F1").residual, Some(100.0));
    assert_eq!(by("-F2").residual, None);
}

/// An RCBO (1P+N, its neutral switched, not protected) is the residual current device
/// of its own circuit and of the circuits behind it; the 4-pole breaker before it and
/// the breaker beside it are not protected by it.
#[test]
fn an_rcbo_protects_its_own_circuit() {
    let mut k = Kit::new();
    let l1 = k.sym("pot_l1", 100.0, 20.0, "", "L1");
    let q1 = k.sym("cb4_tm", 100.0, 40.0, "-Q1", "");
    let f1 = k.sym("rcbo1n", 100.0, 80.0, "-F1", "");
    let f2 = k.sym("cb1", 100.0, 120.0, "-F2", "");
    let f3 = k.sym("cb1", 160.0, 80.0, "-F3", "");
    k.wire((l1, ""), (q1, "1"));
    k.wire((q1, "2"), (f1, "1"));
    k.wire((f1, "2"), (f2, "1"));
    k.wire((q1, "2"), (f3, "1"));
    k.part("-Q1", FnKind::Breaker4, "1 3 5 7 2 4 6 8", |p| p.current = "63 A".into());
    k.part("-F1", FnKind::Breaker2, "1 N 2 N'", |p| {
        p.current = "16 A".into();
        p.tech_data = "Rated residual current: 100 mA".into();
    });
    for t in ["-F2", "-F3"] {
        k.part(t, FnKind::Breaker1, "1 2", |p| p.current = "10 A".into());
    }
    let cs = circuits(&k.prj, &Netlist::build(&k.prj, true));
    let by = |t: &str| cs.iter().find(|c| c.device == t).unwrap_or_else(|| panic!("{t}"));
    assert_eq!(by("-F1").residual, Some(100.0));
    assert_eq!(by("-F1").protection.rated, 16.0);
    assert_eq!(by("-F2").residual, Some(100.0));
    assert_eq!(by("-Q1").residual, None);
    assert_eq!(by("-F3").residual, None);
    assert!(openecraft_core::parts::residual_release("rcbo1n") && openecraft_core::parts::residual_release("rcd4"));
    assert!(!openecraft_core::parts::residual_release("cb4_tm"));
}

/// A fuse feeding a breaker directly and another through a residual current device:
/// only the one behind the residual current device is protected by it, not the fuse
/// nor the breaker beside it. An RCD right after a breaker that takes all its load
/// protects it.
#[test]
fn a_residual_current_device_behind_a_feeder_protects_only_what_is_behind_it() {
    let mut k = Kit::new();
    let l1 = k.sym("pot_l1", 40.0, 20.0, "", "L1");
    let f1 = k.sym("fuse", 40.0, 40.0, "-F1", "");
    let f2 = k.sym("cb1", 40.0, 80.0, "-F2", "");
    let f3 = k.sym("rcd4", 80.0, 80.0, "-F3", "");
    let f4 = k.sym("cb1", 80.0, 120.0, "-F4", "");
    let f5 = k.sym("cb1", 160.0, 40.0, "-F5", "");
    let f6 = k.sym("rcd4", 160.0, 80.0, "-F6", "");
    k.wire((l1, ""), (f1, "1"));
    k.wire((f1, "2"), (f2, "1"));
    k.wire((f1, "2"), (f3, "1"));
    k.wire((f3, "2"), (f4, "1"));
    k.wire((l1, ""), (f5, "1"));
    k.wire((f5, "2"), (f6, "1"));
    for t in ["-F3", "-F6"] {
        k.part(t, FnKind::ResidualCurrent, "1 3 5 N 2 4 6 N'", |p| p.current = "40 A".into());
    }
    k.part("-F1", FnKind::Fuse, "1 2", |p| p.current = "35 A".into());
    for t in ["-F2", "-F4", "-F5"] {
        k.part(t, FnKind::Breaker1, "1 2", |p| p.current = "16 A".into());
    }
    let cs = circuits(&k.prj, &Netlist::build(&k.prj, true));
    let by = |t: &str| cs.iter().find(|c| c.device == t).unwrap_or_else(|| panic!("{t}"));
    assert_eq!(by("-F1").residual, None);
    assert_eq!(by("-F2").residual, None);
    assert_eq!(by("-F4").residual, Some(30.0));
    assert_eq!(by("-F5").residual, Some(30.0));
}

/// L1 → -F0 (63 A) → energy meter -P1 (`meter`, wired at `into` and `out`) → -F1 (16 A)
/// → heater; N through the meter where it has N and N′. The symbol ids of -P1, the wires
/// into and out of it.
fn behind_a_meter(meter: &str, into: &str, out: &str) -> (Kit, u64, u64, u64) {
    let mut k = Kit::new();
    let l1 = k.sym("pot_l1", 100.0, 20.0, "", "L1");
    let n = k.sym("pot_n", 140.0, 20.0, "", "N");
    let f0 = k.sym("cb1", 100.0, 40.0, "-F0", "");
    let p1 = k.sym(meter, 100.0, 60.0, "-P1", "");
    let f1 = k.sym("cb1", 100.0, 90.0, "-F1", "");
    let e1 = k.sym("heater", 100.0, 110.0, "-E1", "");
    k.wire((l1, ""), (f0, "1"));
    let w_in = k.wire((f0, "2"), (p1, into));
    let w_out = k.wire((p1, out), (f1, "1"));
    k.wire((f1, "2"), (e1, "1"));
    if meter == "kwh3" {
        k.wire((n, ""), (p1, "N"));
    }
    k.part("-F0", FnKind::Breaker1, "1 2", |p| p.current = "63 A".into());
    k.part("-F1", FnKind::Breaker1, "1 2", |p| p.current = "16 A".into());
    (k, p1, w_in, w_out)
}

fn devices(prj: &Project) -> Vec<String> {
    circuits(prj, &Netlist::build(prj, true)).into_iter().map(|c| c.device).collect()
}

#[test]
fn a_direct_energy_meter_passes_the_current_on_without_joining_its_nets() {
    let (mut k, p1, w_in, w_out) = behind_a_meter("kwh3", "1", "2");
    let def = openecraft_core::functions::of_symbol(&k.prj, k.prj.pages[0].symbols.iter().find(|s| s.id == p1).unwrap()).unwrap();
    assert_eq!((def.key.as_str(), def.through_effective().0), ("fn.energy_meter", "1:2 3:4 5:6 N:N'"));
    assert_eq!(devices(&k.prj), ["-F0", "-F1"]);
    let nl = Netlist::build(&k.prj, true);
    let cs = circuits(&k.prj, &nl);
    assert_eq!(cs[1].parent, Some(0), "-F0 feeds -F1 through the meter");
    assert!(mains(&k.prj, &nl).values().all(|p| p == "L1"));
    // The nets on both sides stay apart: N and N′, 1 and 2, their wire numbers and connections.
    let pins = k.prj.pages[0].symbols.iter().find(|s| s.id == p1).unwrap().pins.clone();
    let pin = |d: &str| (p1, pins.iter().position(|x| x == d).unwrap());
    let net = |d: &str| nl.pin_net.get(&pin(d)).copied();
    assert!(net("1").is_some() && net("1") != net("2"));
    assert_ne!(net("N"), net("N'"));
    let open = Netlist::build(&k.prj, false);
    openecraft_core::wirenum::renumber(&mut k.prj, &open, &nl, true);
    let numbers = openecraft_core::wirenum::wire_numbers(&k.prj, &open, None);
    let number = |id: u64| numbers.get(&id).cloned().unwrap_or_default();
    assert!(!number(w_in).is_empty() && number(w_in) != number(w_out), "{} {}", number(w_in), number(w_out));
    let conns = openecraft_core::netlist::connections(&k.prj, &nl, &open);
    let at = |q: &openecraft_core::netlist::PinRef| (k.prj.pages[q.page].symbols[q.sym].id, q.pin);
    let tag = |q: &openecraft_core::netlist::PinRef| k.prj.pages[q.page].symbols[q.sym].tag.clone();
    let to = |d: &str| -> Vec<String> {
        conns.iter().filter_map(|c| if at(&c.a) == pin(d) { Some(tag(&c.b)) } else if at(&c.b) == pin(d) { Some(tag(&c.a)) } else { None }).collect()
    };
    assert_eq!((to("1"), to("2")), (vec!["-F0".to_string()], vec!["-F1".to_string()]));
}

#[test]
fn a_transformer_operated_meter_stops_the_trace_one_of_an_older_definition_does_not() {
    let (k, ..) = behind_a_meter("kwh3_ct", "V1", "1S1");
    assert_eq!(devices(&k.prj), ["-F0"]);
    // A project definition derived from the energy meter before it declared its pairs.
    let (mut k, p1, ..) = behind_a_meter("kwh3", "1", "2");
    let base = openecraft_core::functions::builtin_def("fn.energy_meter").unwrap().clone();
    let own = openecraft_core::model::functions::FunctionDef { key: "user.meter".into(), through: None, builtin: false, ..base.clone() };
    openecraft_core::functions::define(&mut k.prj, own).unwrap();
    k.prj.pages[0].symbols.iter_mut().find(|s| s.id == p1).unwrap().function_def = "user.meter".into();
    assert_eq!(devices(&k.prj), ["-F0", "-F1"]);
    // Its pairs cleared: none.
    let cleared = openecraft_core::model::functions::FunctionDef { key: "user.meter".into(), through: Some(String::new()), builtin: false, ..base };
    openecraft_core::functions::define(&mut k.prj, cleared).unwrap();
    assert_eq!(devices(&k.prj), ["-F0"]);
    // The built-in definition of a transformer-operated meter on a kwh3: none either.
    let s = k.prj.pages[0].symbols.iter_mut().find(|s| s.id == p1).unwrap();
    s.function_def = "fn.energy_meter_ct".into();
    let s = s.clone();
    assert!((0..s.pins.len()).all(|i| openecraft_core::sizing::declared_partner(&k.prj, &s, i).is_none()));
    assert_eq!(devices(&k.prj), ["-F0"]);
}

/// The pairs name the meter's connection points, not their designations on the page:
/// renamed ones still pass (#644).
#[test]
fn a_meter_with_renamed_designations_still_passes() {
    let (mut k, p1, ..) = behind_a_meter("kwh3", "1", "2");
    let s = k.prj.pages[0].symbols.iter_mut().find(|s| s.id == p1).unwrap();
    s.pins = s.pins.iter().map(|d| format!("X{d}")).collect();
    assert_eq!(devices(&k.prj), ["-F0", "-F1"]);
}

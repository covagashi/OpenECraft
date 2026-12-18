use openecraft_core::shortcircuit::*;
use openecraft_core::analysis::Analysis;
use openecraft_core::electrical::Transformer;
use openecraft_core::testkit::Kit;

use openecraft_core::electrical::{Coordination, Earthing, Supply};
use openecraft_core::model::*;
use openecraft_core::parts::FnKind;
use openecraft_core::issue::Severity;

/// L1 → -F1 → cable -W1 (one core) → heater -E1.
fn feeder(protection: (FnKind, &str, &str), cross_section: &str, length: f32) -> Kit {
    let mut k = Kit::new();
    let l1 = k.sym("pot_l1", 100.0, 20.0, "", "L1");
    let f1 = k.sym("cb1", 100.0, 40.0, "-F1", "");
    let e1 = k.sym("heater", 100.0, 80.0, "-E1", "");
    k.wire((l1, ""), (f1, "1"));
    k.core((f1, "2"), (e1, "1"), "-W1", "1");
    k.cable("-W1", "1 2 GNYE", cross_section, length);
    let (kind, current, tech) = protection;
    k.part("-F1", kind, "1 2", |p| {
        p.current = current.into();
        p.tech_data = tech.into();
    });
    k
}

fn faults_of(k: &Kit) -> Vec<Fault> {
    let an = openecraft_analysis::checked_analysis(&k.prj);
    faults(&k.prj, &an.netlist, &an.connections)
}

fn messages(k: &Kit) -> Vec<String> {
    openecraft_analysis::checked_analysis(&k.prj).issues.into_iter().map(|i| i.message()).collect()
}

/// L1 → -F0 → cable -W0 → -F1 → cable -W1 → heater -E1.
fn chain(w0: f32, w1: f32) -> Kit {
    let mut k = Kit::new();
    let l1 = k.sym("pot_l1", 100.0, 20.0, "", "L1");
    let f0 = k.sym("cb1", 100.0, 40.0, "-F0", "");
    let f1 = k.sym("cb1", 100.0, 70.0, "-F1", "");
    let e1 = k.sym("heater", 100.0, 100.0, "-E1", "");
    k.wire((l1, ""), (f0, "1"));
    k.core((f0, "2"), (f1, "1"), "-W0", "1");
    k.core((f1, "2"), (e1, "1"), "-W1", "1");
    k.cable("-W0", "1 2 GNYE", "10 mm²", w0);
    k.cable("-W1", "1 2 GNYE", "2.5 mm²", w1);
    k.part("-F0", FnKind::Breaker1, "1 2", |p| {
        p.current = "63 A".into();
        p.tech_data = "Characteristic: C\nBreaking capacity: 10 kA".into();
    });
    k.part("-F1", FnKind::Breaker1, "1 2", |p| {
        p.current = "16 A".into();
        p.tech_data = "Characteristic: C\nBreaking capacity: 6 kA".into();
    });
    k
}

#[test]
fn breaking_capacity_below_the_short_circuit_current() {
    let mut k = feeder((FnKind::Breaker1, "16 A", "Breaking capacity: 6 kA"), "2.5 mm²", 10.0);
    assert!(messages(&k).iter().any(|m| m == "-F1: breaking capacity 6 kA below the short-circuit current 10.00 kA"));
    k.prj.electrical.supply.ik_max = 6.0;
    assert!(!messages(&k).iter().any(|m| m.contains("breaking capacity")));
    k.prj.parts[0].tech_data.clear();
    assert!(messages(&k).iter().any(|m| m == "1 protective devices of the mains have no breaking capacity data"));
}

#[test]
fn cables_must_withstand_the_energy_let_through() {
    let k = feeder((FnKind::Fuse, "32 A", "Utilisation category: gG\nBreaking capacity: 100 kA"), "0.75 mm²", 18.0);
    let f = &faults_of(&k)[0];
    let (e, allowed) = f.energy.unwrap();
    assert_eq!(allowed, (115.0f32 * 0.75).powi(2));
    assert!(e > allowed && !f.withstands());
    assert!(messages(&k).iter().any(|m| m.starts_with("-F1: lets through") && m.ends_with(&format!("cable -W1 withstands {allowed:.0} A²s"))));
    let k = feeder((FnKind::Fuse, "32 A", "Utilisation category: gG\nBreaking capacity: 100 kA"), "6 mm²", 18.0);
    assert!(faults_of(&k)[0].withstands());
}

#[test]
fn coordination_tables_of_the_manufacturer() {
    let mut k = chain(0.0, 30.0);
    let (up, down) = (k.prj.parts[0].number.clone(), k.prj.parts[1].number.clone());
    k.prj.electrical.coordination.push(Coordination { upstream: up, downstream: down, selectivity: 3.0, backup: 10.0 });
    let fs = faults_of(&k);
    assert_eq!((fs[1].backup.as_deref(), fs[1].breaks()), (Some("-F0"), Some(true)));
    assert!(!messages(&k).iter().any(|m| m.contains("breaking capacity")));
    let an = openecraft_analysis::checked_analysis(&k.prj);
    let s = &selectivity(&k.prj, &an.netlist, &an.connections)[0];
    assert_eq!((s.limit, s.basis), (3000.0, Basis::Table));
    assert!(an.issues.iter().any(|i| i.message() == "-F1 is selective to -F0 only up to 3000 A (short-circuit current 10000 A)"));
    // Back-up only up to 8 kA does not cover 10 kA.
    k.prj.electrical.coordination[0].backup = 8.0;
    assert_eq!(faults_of(&k)[1].breaks(), Some(false));
}

#[test]
fn long_cables_do_not_disconnect_in_time() {
    let mut k = feeder((FnKind::Breaker1, "16 A", "Characteristic: C\nBreaking capacity: 10 kA"), "1.5 mm²", 300.0);
    let f = &faults_of(&k)[0];
    assert!(!f.disconnects() && f.ik_min_end < 160.0);
    assert!(messages(&k).iter().any(|m| m.starts_with("-F1: fault current") && m.contains("at -W1 does not disconnect within 0.4 s (needs 160 A)")));
    // A residual current device disconnects.
    let l1 = k.prj.pages[0].symbols[0].id;
    let q1 = k.sym("rcd4", 60.0, 40.0, "-Q1", "");
    k.wire((l1, ""), (q1, "1"));
    let f1 = k.prj.pages[0].symbols[1].id;
    k.prj.pages[0].wires.remove(0);
    k.wire((q1, "2"), (f1, "1"));
    k.part("-Q1", FnKind::ResidualCurrent, "1 3 5 N 2 4 6 N'", |p| p.current = "40 A".into());
    let f = &faults_of(&k)[0];
    assert_eq!(f.residual, Some(30.0));
    assert!(f.disconnects());
    // IT system: the second fault is checked like a TN system.
    k.prj.electrical.supply.earthing = Earthing::It;
    let f = &faults_of(&k)[0];
    assert!(f.second_fault && f.limit == Some(0.4));
}

#[test]
fn peak_current_against_the_making_capacity() {
    let mut k = feeder((FnKind::Breaker1, "16 A", "Characteristic: C\nBreaking capacity: 10 kA\nMaking capacity: 20 kA"), "2.5 mm²", 0.0);
    let f = &faults_of(&k)[0];
    // R/X 0.1: κ = 1.02 + 0.98 e^-0.3.
    let kappa = 1.02 + 0.98 * (-0.3f32).exp();
    assert!((f.ip - kappa * 2f32.sqrt() * 10000.0).abs() < 1.0, "{}", f.ip);
    assert_eq!(f.makes(), Some(false));
    assert!(messages(&k).iter().any(|m| m == "-F1: making capacity 20 kA below the peak short-circuit current 24.69 kA"));
    // A resistive supply has a smaller peak.
    k.prj.electrical.supply.rx = 1.0;
    assert_eq!(faults_of(&k)[0].makes(), Some(true));
}

#[test]
fn second_fault_in_it_systems() {
    let mut k = feeder((FnKind::Breaker1, "16 A", "Characteristic: C\nBreaking capacity: 10 kA"), "2.5 mm²", 50.0);
    k.prj.electrical.supply.earthing = Earthing::It;
    let f = &faults_of(&k)[0];
    // U / (2 Zs) without neutral: twice the cable loop and the source in series.
    let zs = 2.0 * 0.0225 * 50.0 / 2.5;
    assert!(f.ik_min_end < C_MIN * 400.0 / (2.0 * zs) && f.ik_min_end > 0.9 * C_MIN * 400.0 / (2.0 * zs), "{}", f.ik_min_end);
    assert!(f.disconnects());
    // With a distributed neutral at U0 the current falls below the trip current.
    k.prj.electrical.supply.neutral = true;
    let f = &faults_of(&k)[0];
    assert!(!f.disconnects() && f.ik_min_end < 160.0);
    assert!(messages(&k).iter().any(|m| m.starts_with("-F1: second fault current") && m.ends_with("within 0.4 s (needs 160 A)")));
}

#[test]
fn selectivity_with_the_device_upstream() {
    let mut k = Kit::new();
    let l1 = k.sym("pot_l1", 100.0, 20.0, "", "L1");
    let f0 = k.sym("cb1", 100.0, 40.0, "-F0", "");
    let f1 = k.sym("cb1", 100.0, 60.0, "-F1", "");
    k.wire((l1, ""), (f0, "1"));
    k.wire((f0, "2"), (f1, "1"));
    k.part("-F0", FnKind::Breaker1, "1 2", |p| {
        p.current = "32 A".into();
        p.tech_data = "Characteristic: C\nBreaking capacity: 10 kA".into();
    });
    k.part("-F1", FnKind::Breaker1, "1 2", |p| {
        p.current = "16 A".into();
        p.tech_data = "Characteristic: B\nBreaking capacity: 10 kA".into();
    });
    let an = openecraft_analysis::checked_analysis(&k.prj);
    let s = selectivity(&k.prj, &an.netlist, &an.connections);
    assert_eq!(s.len(), 1);
    assert_eq!((s[0].upstream.as_str(), s[0].downstream.as_str()), ("-F0", "-F1"));
    assert!(!s[0].is_total());
    let partial = |an: &Analysis| an.issues.iter().find(|i| i.message().starts_with("-F1 is selective to -F0 only up to")).map(|i| i.severity);
    assert_eq!(partial(&an), Some(Severity::Info));
    assert_eq!(an.report(&k.prj, ReportKind::Selectivity).unwrap().rows.len(), 1);
    // A customer rule set asks for total selectivity.
    k.prj.electrical.rule_sets.push(openecraft_core::rules::RuleSet {
        name: "Customer".into(),
        active: true,
        limits: openecraft_core::rules::LimitOverrides { total_selectivity: Some(true), ..Default::default() },
        ..Default::default()
    });
    assert_eq!(partial(&openecraft_analysis::checked_analysis(&k.prj)), Some(Severity::Warning));
}

#[test]
fn transformer_and_network_as_source() {
    let mut s = Supply::default();
    let src = Source::of(&s);
    assert_eq!(src.ik3, 10000.0);
    s.transformer = Some(Transformer { power: 630.0, uk: 6.0, losses: 6500.0, network: 500.0 });
    let src = Source::of(&s);
    // About In / uk = 909 A / 0.06 with c max and the network.
    assert!(src.ik3 > 15000.0 && src.ik3 < 17500.0, "{}", src.ik3);
    assert!(src.ik1 < src.ik3 && src.ik1 > 0.8 * src.ik3, "{}", src.ik1);
    // An infinite network gives more, a weak one less.
    let ik = |network: f32| {
        let mut s = s.clone();
        s.transformer.as_mut().unwrap().network = network;
        Source::of(&s).ik3
    };
    assert!(ik(0.0) > src.ik3 && ik(50.0) < src.ik3);
    let mut k = feeder((FnKind::Breaker1, "16 A", "Characteristic: C\nBreaking capacity: 10 kA"), "2.5 mm²", 10.0);
    k.prj.electrical.supply = s;
    assert!(messages(&k).iter().any(|m| m.starts_with("-F1: breaking capacity 10 kA below the short-circuit current 1")));
}

#[test]
fn tt_systems_need_a_residual_current_device() {
    let mut k = feeder((FnKind::Breaker1, "16 A", "Characteristic: C\nBreaking capacity: 10 kA"), "2.5 mm²", 10.0);
    k.prj.electrical.supply.earthing = Earthing::Tt;
    let f = &faults_of(&k)[0];
    assert!(f.needs_rcd && !f.disconnects());
    assert!((f.limit.unwrap() - 0.2).abs() < 1e-6);
    assert!(messages(&k).contains(&"-F1: a TT system needs a residual current device".to_string()));
}

#[test]
fn fuses_beyond_their_curve_disconnect_faster_than_its_shortest_time() {
    let k = feeder((FnKind::Fuse, "10 A", "Utilisation category: gG\nBreaking capacity: 100 kA"), "16 mm²", 2.0);
    let f = &faults_of(&k)[0];
    assert!(f.ik_min_end > 2000.0, "{}", f.ik_min_end);
    assert_eq!((f.time, f.beyond_curve), (openecraft_core::protection::FUSE_MIN_TIME, true));
    // The checks compare the shortest time: within the limit, the energy at 4 ms.
    assert!(f.disconnects() && f.withstands());
    let (e, _) = f.energy.unwrap();
    assert!((e - f.ik_max_end * f.ik_max_end * openecraft_core::protection::FUSE_MIN_TIME).abs() < 1e-3 * e);
    let an = openecraft_analysis::checked_analysis(&k.prj);
    let row = &an.report(&k.prj, ReportKind::ShortCircuit).unwrap().rows[0];
    assert!(row.contains(&"< 0.004".to_string()), "{row:?}");
    // A manufacturer's curve ending below 0.5 ms is rounded up, not shown as 0.
    let k = feeder((FnKind::Fuse, "10 A", "Breaking capacity: 100 kA\nTrip curve max: 2: 100; 10: 0.5; 100: 0.0003"), "16 mm²", 2.0);
    let f = &faults_of(&k)[0];
    assert_eq!((f.time, f.beyond_curve), (0.0003, true));
    let row = &openecraft_analysis::checked_analysis(&k.prj).report(&k.prj, ReportKind::ShortCircuit).unwrap().rows[0];
    assert!(row.contains(&"< 0.001".to_string()), "{row:?}");
    // Within the curve the time is shown as before.
    let k = feeder((FnKind::Fuse, "10 A", "Utilisation category: gG\nBreaking capacity: 100 kA"), "1.5 mm²", 60.0);
    let f = &faults_of(&k)[0];
    assert!(!f.beyond_curve && f.time > openecraft_core::protection::FUSE_MIN_TIME, "{}", f.time);
}

#[test]
fn the_short_circuit_report_lists_every_fault() {
    // The strips and breakers behind the fuse switch disconnectors and the transformers
    // of the metering are listed too.
    let prj = openecraft_core::sample::example("industrial_main_distribution").unwrap();
    let an = openecraft_analysis::checked_analysis(&prj);
    let all = faults(&prj, &an.netlist, &an.connections);
    let rows = an.report(&prj, ReportKind::ShortCircuit).unwrap().rows.len();
    assert_eq!(rows, all.len());
    assert!(rows > 10, "{rows}");
}

/// A copy of the energy meter whose connection points are retyped 1 … 8: its pairs no longer
/// fit, so no phases are linked inside the meter and the check says so (#644).
#[test]
fn pairs_that_no_longer_fit_link_nothing_and_are_reported() {
    let mut k = Kit::new();
    let l1 = k.sym("pot_l1", 100.0, 20.0, "", "L1");
    let p1 = k.sym("kwh3", 100.0, 40.0, "-P1", "");
    k.wire((l1, ""), (p1, "1"));
    let base = openecraft_core::functions::derive(&k.prj, openecraft_core::functions::builtin_def("fn.energy_meter").unwrap());
    let mut d = openecraft_core::functions::FunctionDef { key: "user.meter".into(), pins: "1 2 3 4 5 6 7 8".into(), ..base.clone() };
    openecraft_core::functions::follow_through(&base, &mut d);
    openecraft_core::functions::define(&mut k.prj, d).unwrap();
    k.prj.pages[0].symbols.iter_mut().find(|s| s.id == p1).unwrap().function_def = "user.meter".into();
    let s = k.prj.pages[0].symbols.iter().find(|s| s.id == p1).unwrap();
    assert!((0..8).all(|i| openecraft_core::sizing::declared_partner(&k.prj, s, i).is_none()));
    assert!(messages(&k).iter().any(|m| m == "-P1: the pairs the current passes through do not fit the connection points of its function definition, the calculations stop there"), "{:?}", messages(&k));
}

/// The pole pairs of a breaker carry its potential on; the calculations keep following the
/// breaker as a protective device, once (#1058).
#[test]
fn the_pole_pairs_of_a_breaker_change_no_fault() {
    let mut k = feeder((FnKind::Breaker1, "16 A", "Characteristic: C\nBreaking capacity: 6 kA"), "1.5 mm²", 60.0);
    let before = format!("{:?}", faults_of(&k));
    let base = openecraft_core::functions::derive(&k.prj, openecraft_core::functions::builtin_def("fn.cb1").unwrap());
    let key = base.key.clone();
    openecraft_core::functions::define(&mut k.prj, openecraft_core::functions::FunctionDef { through: Some("1:2".into()), ..base }).unwrap();
    k.prj.pages[0].symbols.iter_mut().find(|s| s.tag == "-F1").unwrap().function_def = key;
    let s = k.prj.pages[0].symbols.iter().find(|s| s.tag == "-F1").unwrap();
    assert_eq!(openecraft_core::potentials::potential_partner(&k.prj, s, 0), Some(1));
    assert_eq!(openecraft_core::sizing::conductor_partner(&k.prj, s, 0), None);
    assert_eq!(format!("{:?}", faults_of(&k)), before);
}

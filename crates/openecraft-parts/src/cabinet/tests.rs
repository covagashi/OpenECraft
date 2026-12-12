use super::*;
use crate::{bundled, default_catalog};

fn find<'a>(parts: &'a [Part], number: &str) -> &'a Part {
    parts.iter().find(|p| p.number == number).unwrap_or_else(|| panic!("{number} missing"))
}

#[test]
fn meter_mountings_are_read_from_the_part_data() {
    assert_eq!(MeterMounting::from_text("2 (eHZ, BKE-I)"), Some(MeterMounting::Ehz));
    assert_eq!(MeterMounting::from_text("1 (3-point mounting)"), Some(MeterMounting::ThreePoint));
    assert_eq!(MeterMounting::from_text("1"), None);
    for m in MeterMounting::ALL {
        assert_eq!(MeterMounting::from_key(m.key()), Some(m));
    }
}

#[test]
fn panels_of_striebel_and_john_are_typed() {
    let sj = bundled::load("striebel_john").unwrap().parts;
    let fb = panel(find(&sj, "SJ.2CPX054165R9999")).unwrap();
    assert_eq!((fb.role, fb.fields, fb.rows, fb.meter_places, fb.reserve_places), (PanelRole::Meter, 1, 6, 1, 1));
    assert_eq!(fb.mounting, Some(MeterMounting::Ehz));
    assert_eq!((fb.rfz, fb.meter_wiring, fb.rated_current), (150.0, 10.0, 63.0));
    assert!(fb.wired && !fb.apz);
    let apz = panel(find(&sj, "SJ.2CPX054007R9999")).unwrap();
    assert_eq!((apz.role, apz.device_rows, apz.module_spaces), (PanelRole::Distribution, 5, 60));
    assert!(apz.apz);
    let fd = panel(find(&sj, "SJ.2CPX054061R9999")).unwrap();
    assert_eq!(fd.mounting, Some(MeterMounting::ThreePoint));
    assert!(!fd.wired);
    let a37 = cabinet(find(&sj, "SJ.2CPX052032R9999")).unwrap();
    assert_eq!((a37.fields, a37.rows, a37.module_spaces), (3, 7, 252));
    assert!(a37.flush && a37.surface);
    // A cabinet is no panel, a panel no cabinet.
    assert!(panel(find(&sj, "SJ.2CPX052032R9999")).is_none());
    assert!(cabinet(find(&sj, "SJ.2CPX054007R9999")).is_none());
}

#[test]
fn generic_meter_cabinets_take_their_panels() {
    let parts = default_catalog();
    for rows in crate::catalog::meter::ROWS {
        for fields in 1..=4 {
            let c = find(&parts, &format!("GEN.MC-{fields}F-{rows}R"));
            let data = cabinet(c).unwrap();
            assert_eq!((data.fields, data.rows), (fields, rows));
            for a in &c.accessories {
                let d = panel(find(&parts, a)).unwrap_or_else(|| panic!("{a} is no panel"));
                assert_eq!(d.rows, rows, "{a}");
            }
        }
        let meter = panel(find(&parts, &format!("GEN.MP-EHZ2-{rows}"))).unwrap();
        assert_eq!((meter.meter_places, meter.mounting, meter.rfz), (2, Some(MeterMounting::Ehz), 150.0));
        assert!(panel_for_network(&meter, "TT") && panel_for_network(&meter, "TN-C-S"));
        let dist = panel(find(&parts, &format!("GEN.DP-APZ-{rows}"))).unwrap();
        assert!(dist.apz);
        assert_eq!(dist.device_rows, rows - 2);
        assert!(!panel(find(&parts, &format!("GEN.DP-{rows}"))).unwrap().apz);
    }
}

#[test]
fn modules_come_from_the_part_data_or_the_width() {
    let parts = default_catalog();
    assert_eq!(modules(find(&parts, "GEN.SLS-3P-E35")), Some(4.5));
    assert_eq!(modules(find(&parts, "GEN.MCB-1P-B16")), Some(1.0));
    assert_eq!(modules(find(&parts, "GEN.RCCB-4P-40A-30MA")), Some(4.0));
    assert_eq!(modules(find(&parts, "GEN.METER-EHZ")), None);
}

#[test]
fn breaking_capacities_are_read_as_the_smallest_ka_stated() {
    for (text, ka) in [("10 kA", 10.0), ("4.5 kA", 4.5), ("4,5 kA", 4.5), ("EN 60898-1: 6 kA", 6.0), ("230/400 V 10 kA", 10.0), ("10 kA (15 kA after IEC 60947-2)", 10.0), ("50 kA (230 V), 25 kA (400 V)", 25.0), ("50 kA (230 V),25 kA (400 V)", 25.0), ("6 kA,10 kA", 6.0), (".5 kA", 0.5), ("50 KA (230 V), 25 KA (400 V)", 25.0), ("Kabel 6 kA", 6.0), ("6", 6.0)] {
        assert_eq!(kilo_amps(text), Some(ka), "{text}");
    }
    assert_eq!(kilo_amps("none"), None);
}

#[test]
fn the_best_part_of_a_manufacturer_fills_a_role() {
    let mut parts = default_catalog();
    for id in ["hager", "abb", "siemens", "dehn"] {
        parts.extend(bundled::load(id).unwrap().parts);
    }
    let b16 = Need::new(Role::Breaker, 1, 16.0).characteristics("BC");
    assert_eq!(best(&parts, "Hager", &b16).unwrap().number, "HAG.MBN116");
    assert_eq!(best(&parts, "ABB", &b16).unwrap().number, "ABB.2CDS251001R0165");
    // At 10 kA only the parts stating a breaking capacity of 10 kA or more.
    let b16_10ka = Need { ik: 10.0, ..b16.clone() };
    assert_eq!(best(&parts, "Hager", &b16_10ka).unwrap().number, "HAG.NBN116");
    assert!(best(&parts, "ABB", &b16_10ka).is_none());
    // ABB has no B10: its C10 takes the place.
    let b10 = Need::new(Role::Breaker, 1, 10.0).characteristics("BC");
    assert_eq!(characteristic(best(&parts, "ABB", &b10).unwrap()), Some('C'));
    // Nobody but the generic catalog has a 3-pole C32.
    let c32 = Need::new(Role::Breaker, 3, 32.0).characteristics("CB");
    assert!(best(&parts, "Siemens", &c32).is_none());
    assert_eq!(best(&parts, "Generic", &c32).unwrap().number, "GEN.MCB-3P-C32");
    // A selective main circuit breaker is no miniature circuit breaker and back.
    let sls = Need::new(Role::MainBreaker, 3, 35.0);
    assert_eq!(best(&parts, "Generic", &sls).unwrap().number, "GEN.SLS-3P-E35");
    // Hager's for the busbar of the connection room before its rail version.
    assert_eq!(best(&parts, "Hager", &sls).unwrap().number, "HAG.HTS335E");
    assert_eq!(best(&parts, "Siemens", &Need::new(Role::MainBreaker, 3, 63.0)).unwrap().number, "SIE.5SP3863-2");
    assert!(best(&parts, "", &Need::new(Role::Breaker, 3, 35.0)).is_none());
    // The smallest residual current device that carries the current.
    let rcd = Need::new(Role::ResidualCurrent, 4, 40.0);
    assert_eq!(best(&parts, "Hager", &rcd).unwrap().number, "HAG.CDA440D");
    let mut rcd_b = rcd.clone();
    rcd_b.kind = 'B';
    assert_eq!(best(&parts, "Hager", &rcd_b).unwrap().number, "HAG.CDB640E");
    // A type 1 arrester for the main supply with four poles.
    let mut spd = Need::new(Role::Surge, 4, 0.0);
    spd.lightning = true;
    let dehn = best(&parts, "DEHN", &spd).unwrap();
    assert!(dehn.tech_value("Type").unwrap().contains('1'), "{}", dehn.number);
    let ms = best(&parts, "Hager", &Need::new(Role::MainSwitch, 3, 63.0)).unwrap();
    assert_eq!(ms.number, "HAG.SBN363");
    let makers = manufacturers_for(&parts, Role::Surge);
    assert!(makers.contains(&"DEHN".to_string()) && makers.contains(&"Hager".to_string()));
    let sls_makers = manufacturers_for(&parts, Role::MainBreaker);
    for m in ["ABB", "Generic", "Hager", "Siemens"] {
        assert!(sls_makers.contains(&m.to_string()), "{m}");
    }
}

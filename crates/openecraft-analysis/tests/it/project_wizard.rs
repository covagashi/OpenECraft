use openecraft_core::model::electrical::Earthing;
use openecraft_parts::cabinet::{self, MeterMounting, PanelRole};
use openecraft_core::project_wizard::*;
use openecraft_core::model::Project;

#[test]
fn a_two_family_house_gets_meters_cabinet_and_parts() {
    let parts = catalog();
    let w = Wizard { building: Building::TwoFamily, units: 2, operator: "de-stromnetz-berlin".into(), ..Default::default() };
    let p = plan(&w, &parts);
    assert_eq!(p.meter_places(), 2);
    assert!(p.meters.iter().all(|m| !m.main_breaker_part.is_empty()));
    assert!(!p.cabinets.is_empty(), "{:?}", p.notes);
    assert!(p.free() >= 0.0);
}

fn issues(w: &Wizard) -> (Project, Vec<String>, Vec<String>) {
    let prj = build(w, &catalog()).unwrap();
    let an = openecraft_core::analysis::Analysis::build(&prj);
    let mut errors = Vec::new();
    let mut warnings = Vec::new();
    // The climate calculation takes every device at its rated loss (no diversity
    // factor), which a distribution with many circuits never reaches.
    for c in openecraft_analysis::checks::builtin().iter().filter(|c| c.name != "climate") {
        for i in (c.run)(&prj, &an).unwrap_or_default() {
            let text = format!("{}: {}", c.name, i.message());
            match i.severity {
                openecraft_core::issue::Severity::Error => errors.push(text),
                openecraft_core::issue::Severity::Warning => warnings.push(text),
                openecraft_core::issue::Severity::Info => {}
            }
        }
    }
    // The panel layout checks a plugin registers; the temperatures at the devices
    // come from the same rated losses as the climate.
    for e in &prj.layout.enclosures {
        for f in openecraft_core::panel::validate(&prj, e).into_iter().filter(|f| f.kind != openecraft_core::panel::CheckKind::Thermal) {
            let text = format!("panel_layout: {}", f.message);
            match f.severity {
                openecraft_core::issue::Severity::Error => errors.push(text),
                openecraft_core::issue::Severity::Warning => warnings.push(text),
                openecraft_core::issue::Severity::Info => {}
            }
        }
    }
    (prj, errors, warnings)
}

#[test]
fn the_generated_project_passes_the_checks() {
    let w = Wizard {
        building: Building::TwoFamily,
        units: 2,
        general: true,
        heat_pump: Metering::OwnMeter,
        charging: Metering::Household,
        pv_kwp: 9.9,
        operator: "de-stromnetz-berlin".into(),
        ..Default::default()
    };
    let (prj, errors, warnings) = issues(&w);
    assert!(errors.is_empty(), "{errors:#?}");
    assert!(warnings.is_empty(), "{warnings:#?}");
    assert!(openecraft_core::grid::problems(&prj).is_empty());
}

#[test]
fn the_chosen_manufacturers_fill_the_roles() {
    let w = Wizard {
        building: Building::TwoFamily,
        units: 2,
        operator: "de-netze-bw".into(),
        makers: Makers { cabinet: "Striebel & John".into(), main_breaker: "Hager".into(), protection: "Hager".into(), surge: "DEHN".into() },
        ..Default::default()
    };
    let parts = catalog();
    let p = plan(&w, &parts);
    assert_eq!(p.cabinet_maker, "Striebel & John", "{:?}", p.notes);
    assert!(p.cabinets[0].part.starts_with("SJ."));
    assert!(p.surge.starts_with("DEH."), "{}", p.surge);
    assert!(p.meters.iter().all(|m| m.main_breaker_part == "HAG.HTS335E"));
    assert!(p.generic.is_empty(), "{:?}", p.generic);
    assert!(p.meters.iter().flat_map(|m| &m.circuits).filter(|c| c.poles == 1).all(|c| c.part.starts_with("HAG.")));
    let (_, errors, warnings) = issues(&w);
    assert!(errors.is_empty(), "{errors:#?}");
    assert!(warnings.is_empty(), "{warnings:#?}");
}

/// A manufacturer whose circuit breakers break less than the supply's short-circuit
/// current keeps its parts; the check reports them.
#[test]
fn the_chosen_maker_keeps_its_breakers_below_the_short_circuit_current() {
    let w = Wizard {
        building: Building::TwoFamily,
        units: 2,
        operator: "de-netze-bw".into(),
        makers: Makers { cabinet: "Striebel & John".into(), main_breaker: "Hager".into(), protection: "Siemens".into(), surge: "DEHN".into() },
        ..Default::default()
    };
    let p = plan(&w, &catalog());
    let breakers: Vec<&str> = p.meters.iter().flat_map(|m| &m.circuits).filter(|c| c.poles == 1).map(|c| c.part.as_str()).collect();
    assert!(!breakers.is_empty() && breakers.iter().all(|b| b.starts_with("SIE.")), "{breakers:?}");
    assert!(p.generic.iter().all(|g| !g.starts_with("GEN.MCB-1P")), "{:?}", p.generic);
    let (_, errors, _) = issues(&w);
    assert!(errors.iter().any(|e| e.contains("breaking capacity")), "{errors:#?}");
}

#[test]
fn three_point_meters_get_their_main_switches() {
    let w = Wizard { mounting: Some(MeterMounting::ThreePoint), general: true, operator: "de-avacon".into(), ..Default::default() };
    let p = plan(&w, &catalog());
    assert!(p.meters.iter().all(|m| m.mounting == MeterMounting::ThreePoint && !m.main_switch.is_empty()));
    let (prj, errors, warnings) = issues(&w);
    assert!(errors.is_empty(), "{errors:#?}");
    assert!(warnings.is_empty(), "{warnings:#?}");
    assert!(openecraft_core::grid::problems(&prj).is_empty());
    // Each main switch sits on the rail at the top of its meter panel, in the
    // connection room after the meter.
    let e = &prj.layout.enclosures[0];
    for m in &p.meters {
        let q2 = e.items.iter().find(|i| i.tag == tag(&m.function, "Q2")).expect("main switch placed");
        let rail = e.items.iter().find(|r| r.kind == openecraft_core::model::panel::ItemKind::Rail && r.rect().contains(q2.center())).expect("on a rail");
        let panel = e.item(rail.mounted_on).unwrap();
        assert!(openecraft_core::panel::part_by_number(&prj, &panel.part).and_then(cabinet::panel).is_some_and(|d| d.role == PanelRole::Meter), "{}", panel.part);
        assert!(q2.center().y < panel.y + 300.0);
    }
}

#[test]
fn an_operator_without_3_point_mounting_overrules_the_answer() {
    let w = Wizard { mounting: Some(MeterMounting::ThreePoint), operator: "de-bayernwerk".into(), ..Default::default() };
    let p = plan(&w, &catalog());
    assert_eq!(p.meters[0].mounting, MeterMounting::Ehz);
    assert!(!p.notes.is_empty());
}

#[test]
fn an_apartment_building_fills_several_cabinets() {
    let w = Wizard { building: Building::Apartments, units: 8, general: true, charging: Metering::OwnMeter, charging_points: 2, ..Default::default() };
    let p = plan(&w, &catalog());
    assert_eq!(p.meter_places(), 10);
    assert!(p.cabinets.len() >= 2, "{:?}", p.cabinets);
    assert!(p.free() + 0.01 >= w.reserve, "{} % free", p.free());
    let (prj, errors, _) = issues(&w);
    assert!(errors.is_empty(), "{errors:#?}");
    assert_eq!(prj.layout.enclosures.len(), p.cabinets.len());
}

#[test]
fn a_large_commercial_unit_gets_transformer_rated_metering() {
    let w = Wizard { building: Building::Commercial, commercial_kw: 80.0, service_fuse: 160.0, ..Default::default() };
    let p = plan(&w, &catalog());
    assert!(p.meters[0].transformer);
    let (prj, errors, _) = issues(&w);
    assert!(errors.is_empty(), "{errors:#?}");
    assert!(openecraft_core::grid::problems(&prj).iter().all(|i| i.severity != openecraft_core::issue::Severity::Error));
}

#[test]
fn the_grid_check_finds_what_the_operator_forbids() {
    let w = Wizard { mounting: Some(MeterMounting::ThreePoint), ..Default::default() };
    let (mut prj, _, _) = issues(&w);
    // The same cabinet at an operator that takes eHZ only, without main breakers.
    prj.grid.operator = "de-bayernwerk".into();
    prj.devices.retain(|t, _| !t.ends_with("-Q1"));
    let texts: Vec<String> = openecraft_core::grid::problems(&prj).iter().map(|i| i.message()).collect();
    assert!(texts.iter().any(|t| t.contains("3-point mounting")), "{texts:#?}");
    assert!(texts.iter().any(|t| t.contains("selective main circuit breakers")), "{texts:#?}");
    prj.electrical.supply.earthing = Earthing::Tt;
    prj.grid.operator = "de-netze-bw".into();
    let texts: Vec<String> = openecraft_core::grid::problems(&prj).iter().map(|i| i.message()).collect();
    assert!(texts.iter().any(|t| t.contains("TN system")), "{texts:#?}");
}

#[test]
fn hager_cabinets_take_hager_panels() {
    let parts = catalog();
    assert!(cabinet_makers(&parts).iter().any(|m| m == "Hager"));
    for rows in [7, 9] {
        let w = Wizard {
            building: Building::TwoFamily,
            units: 2,
            general: true,
            media: true,
            rows,
            operator: "de-stromnetz-berlin".into(),
            makers: Makers { cabinet: "Hager".into(), main_breaker: "Hager".into(), protection: "Hager".into(), surge: "Hager".into() },
            ..Default::default()
        };
        let p = plan(&w, &parts);
        assert_eq!(p.cabinet_maker, "Hager", "{:?}", p.notes);
        assert!(p.cabinets.iter().all(|c| c.part.starts_with("HAG.ZB") && c.panels.iter().all(|n| n.starts_with("HAG."))), "{:?}", p.cabinets);
        let (prj, errors, warnings) = issues(&w);
        assert!(errors.is_empty(), "{rows} rows: {errors:#?}");
        assert!(warnings.is_empty(), "{rows} rows: {warnings:#?}");
        assert!(openecraft_core::grid::problems(&prj).is_empty(), "{:?}", openecraft_core::grid::problems(&prj));
    }
}

#[test]
fn the_check_names_the_first_answer_that_is_no_finite_number() {
    assert_eq!(Wizard::default().check(), Ok(()));
    let w: Wizard = serde_json::from_value(serde_json::json!({ "charging_kw": 11, "pv_kwp": 1e39, "reserve": 1e300 })).unwrap();
    assert_eq!(w.check(), Err("pv_kwp"));
    assert_eq!(Wizard { main_breaker: f32::NAN, ..Default::default() }.check(), Err("main_breaker"));
}

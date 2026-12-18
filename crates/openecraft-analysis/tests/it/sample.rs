use openecraft_core::sample::*;
use openecraft_core::index::Index;
use openecraft_core::analysis::Analysis;
use openecraft_core::issue::Severity;

use openecraft_core::model::*;

fn checked(key: &str) -> (Project, Analysis) {
    let prj = example(key).unwrap_or_else(|| panic!("example {key}"));
    let an = openecraft_analysis::checked_analysis(&prj);
    (prj, an)
}

#[test]
fn cabinets_stand_in_a_line_up() {
    use openecraft_core::panel::{lineups, locate, ItemKind};
    let (prj, an) = checked("cabinet_lineup");
    let l = &prj.layout;
    assert_eq!(lineups(l), vec![vec![0, 1]]);
    // Every device of the cabinets is placed, the converter in +CAB2.
    let idx = Index::build(&prj);
    for tag in idx.devices.keys().filter(|t| t.contains("+CAB")) {
        assert!(locate(&prj, tag).is_some(), "{tag} not placed");
    }
    assert_eq!(locate(&prj, "=P2+CAB2-T1").map(|(e, _)| e), Some(1));
    let kinds = |e: usize, k: ItemKind| l.enclosures[e].items.iter().filter(|i| i.kind == k).count();
    assert_eq!(kinds(0, ItemKind::Busbar), 1);
    assert_eq!(kinds(0, ItemKind::Cutout) + kinds(1, ItemKind::Cutout), 2, "cable passage");
    assert!(openecraft_core::routing3d::accessories(&prj, 0, "Cable gland").len() == 1);
    assert!(!an.report(&prj, ReportKind::DuctFill).unwrap().rows.is_empty());
    assert_eq!(an.report(&prj, ReportKind::Climate).unwrap().rows.len(), 2);
    assert!(prj.pages.iter().filter(|p| matches!(p.kind, PageKind::Mounting(_))).count() == 2);
}

#[test]
fn connectors_show_their_pin_outs_and_the_ribbon_cable() {
    let (prj, an) = checked("connector_handling");
    assert_eq!(openecraft_core::plugs::plug_tags(&prj), ["-X11", "-X12", "-X13", "-X14", "-X15", "-X20", "-X21"]);
    let po = |plug: &str| openecraft_core::pinout::pinout(&prj, plug, &an.netlist, &an.open);
    // M12: the field cable's core colours on the socket side, pins 2 and 3 spare.
    let m12 = po("-X11");
    assert_eq!(m12.layout.as_ref().map(|l| l.text()), Some("circle 4".to_string()));
    let v: Vec<(&str, bool, &str)> = m12.pins.iter().map(|p| (p.label.as_str(), p.used(), p.socket.color.as_str())).collect();
    assert_eq!(v, [("1", true, "BN"), ("2", false, ""), ("3", false, ""), ("4", true, "BK")]);
    assert_eq!(m12.pins[0].socket.core, "-W11:BN");
    // M8 3-pin: designations 1, 3, 4 on a face of four places.
    assert_eq!(po("-X12").pins.iter().map(|p| p.slot).collect::<Vec<_>>(), [Some(0), Some(2), Some(3)]);
    for (plug, layout) in [("-X13", "circle 4"), ("-X14", "circle 3"), ("-X15", "dsub 9"), ("-X20", "zigzag 10")] {
        assert_eq!(po(plug).layout.as_ref().map(|l| l.text()).as_deref(), Some(layout), "{plug}");
    }
    // The ribbon cable: core n on pin n at both IDC sockets, core 1 red, the others grey.
    for plug in ["-X20", "-X21"] {
        let idc = po(plug);
        assert_eq!(idc.pins.len(), 10);
        for p in idc.pins.iter().take(5) {
            assert_eq!(p.socket.core, format!("-W20:{}", p.label), "{plug}");
            assert_eq!(p.socket.color, if p.label == "1" { "RD" } else { "GY" }, "{plug}");
        }
        assert!(idc.pins.iter().skip(5).all(|p| !p.used()));
    }
    let bom = an.report(&prj, ReportKind::BillOfMaterials).unwrap();
    for part in ["GEN.CBL-FLAT-10", "GEN.CON-IDC-10F", "GEN.CON-BOX-10M", "GEN.CON-GX16-4F", "GEN.CON-DSUB-9M", "GEN.CON-M8-3F"] {
        assert!(bom.rows.iter().any(|r| r[3] == part), "{part}");
    }
    let svg = openecraft_core::pinout::svg(&prj, &an.netlist, &an.open, &[]);
    assert!(svg.contains("-X21") && svg.contains("zigzag 10"));
}

#[test]
fn demo_is_consistent() {
    let prj = demo_project();
    let an = openecraft_analysis::checked_analysis(&prj);
    let errors: Vec<_> = an.issues.iter().filter(|i| i.severity == Severity::Error).collect();
    assert!(errors.is_empty(), "{errors:#?}");
    let idx = Index::build(&prj);
    assert_eq!(idx.devices["-K1"].mains.len(), 1);
    assert_eq!(idx.devices["-K1"].auxs.len(), 4);
    // Potentials propagate through the interruption points.
    let lamp = prj.pages[2].symbols.iter().find(|s| s.tag == "-P1").unwrap();
    let net = an.netlist.pin_net[&(lamp.id, 1)];
    assert_eq!(an.netlist.nets[net].name, "0V");
    let warnings: Vec<_> = an.issues.iter().filter(|i| i.severity == Severity::Warning).map(|i| i.message()).collect();
    assert!(warnings.is_empty(), "{warnings:#?}");
    // Unused contacts of contactor + auxiliary block are reserves (2 NC of the block).
    let reserve = openecraft_core::parts::reserve_functions(&prj, None, "-K1");
    let pins: Vec<_> = reserve.iter().map(|f| f.pins.as_str()).collect();
    assert_eq!(pins, vec!["61 62", "71 72"]);
    // BOM: -X1 has three feed-through terminals and one PE terminal.
    let bom = &an.report(&prj, openecraft_core::model::ReportKind::BillOfMaterials).unwrap();
    let qty = |part: &str| bom.rows.iter().find(|r| r[3] == part).map(|r| r[1].clone()).unwrap_or_default();
    assert_eq!((qty("GEN.TB-2.5").as_str(), qty("GEN.TB-PE-2.5").as_str()), ("3", "1"));
}

#[test]
fn industrial_main_distribution_measures_every_feeder() {
    let (prj, an) = checked("industrial_main_distribution");
    let (hv1, hv2) = (&prj.layout.enclosures[0], &prj.layout.enclosures[1]);
    assert_eq!((hv1.part.as_str(), hv2.part.as_str()), ("HAG.FR24H2", "HAG.FR24H2"));
    assert_eq!(hv2.bayed_to, hv1.id, "+HV2 stands right of +HV1");
    // Behind each measured strip a current transformer per pole, along the strip.
    for tag in ["=DIST+HV2-Q21", "=DIST+HV2-Q22", "=DIST+HV2-Q23", "=DIST+HV2-Q24"] {
        let a = openecraft_core::panel::assembly(&prj, tag).unwrap_or_else(|| panic!("{tag}"));
        assert_eq!(a.behind.iter().map(|b| b.part.number.as_str()).collect::<Vec<_>>(), ["HAG.LVZW150"; 3], "{tag}");
        assert!(a.behind.windows(2).all(|w| w[1].across > w[0].across), "{tag}");
    }
    // The isolation of the metering protects nothing: solid links instead of fuses.
    for tag in ["=MS+HV1-F10", "=MS+HV1-Q10"] {
        assert!(openecraft_core::sizing::isolates_only(&prj, tag), "{tag}");
    }
    // The large cables come in through the membrane of a cable entry flange.
    assert!(hv1.items.iter().any(|i| i.part == "HAG.FZ402" && i.face == openecraft_core::panel::Face::Bottom));
    let bom = an.report(&prj, ReportKind::BillOfMaterials).unwrap();
    let qty = |part: &str| bom.rows.iter().find(|r| r[3] == part).map(|r| r[1].clone()).unwrap_or_default();
    // Busbar terminals: three per supply cable, two for their PEN, two for N and PE of
    // the charging station, three per coupling switch.
    assert_eq!((qty("HAG.LVZW150").as_str(), qty("LOX.100652").as_str(), qty("HAG.KS30C").as_str()), ("12", "4", "16"));
    for part in ["HAG.LVSG1CPX", "HAG.LVSG3CPX", "HAG.LVSG00RPX", "HAG.HNT161GR", "HAG.HXT041H", "HAG.CDB640E", "JAN.52.16.202", "HAG.LVZVA-V"] {
        assert!(!qty(part).is_empty(), "{part} in the bill of materials");
    }
    // The distribution busbar runs through both cabinets: one system, the strip that
    // isolates it in +HV1 and the feeders in +HV2 are connected by its bars.
    let pos = openecraft_core::panel::positions(&prj.layout);
    let system = |tag: &str| openecraft_core::panel::locate(&prj, tag).and_then(|(ei, it)| openecraft_core::panel::busbar_system(&prj.layout, &pos, ei, it));
    assert!(system("=MS+HV1-Q10").is_some() && system("=MS+HV1-Q10") == system("=DIST+HV2-Q21"));
    assert_ne!(system("=MS+HV1-F10"), system("=MS+HV1-Q10"));
    // The only conductors as thick as that that are no bars: between the two strips.
    let thick: Vec<&openecraft_core::panel::RoutedWire> = an.wiring.iter().filter(|w| openecraft_core::harness::outer_diameter(&w.cross_section) > 15.0).collect();
    assert_eq!(thick.len(), 3, "{:?}", thick.iter().map(|w| (&w.from, &w.to)).collect::<Vec<_>>());
    assert!(thick.iter().all(|w| w.from.starts_with("=MS+HV1-F10") && w.to.starts_with("=MS+HV1-Q10")));
}

#[test]
fn lamp_circuit_takes_the_potential_colours() {
    let (prj, an) = checked("lamp_circuit");
    assert!(prj.wire_colors);
    let lamp = prj.pages[1].symbols.iter().find(|s| s.tag == "-P1").unwrap();
    assert_eq!(an.netlist.nets[an.netlist.pin_net[&(lamp.id, 1)]].name, "0V");
    let bom = an.report(&prj, ReportKind::BillOfMaterials).unwrap();
    for part in ["GEN.MCB-1P-C6", "GEN.PB-GN-1NO", "GEN.SEL-2POS-1NO", "GEN.LMP-GN-24", "GEN.LMP-RD-24"] {
        assert!(bom.rows.iter().any(|r| r[3] == part), "{part}");
    }
}

#[test]
fn press_links_fluid_and_electrical_devices() {
    let (prj, an) = checked("pneumatic_press");
    assert_eq!(openecraft_core::electrofluid::linked(&prj, "-QM1"), ["-MB1".to_string()]);
    assert_eq!(openecraft_core::electrofluid::linked(&prj, "-QM2"), ["-MB2".to_string()]);
    assert_eq!(prj.fluid.groups[0].members, ["-QM1", "-QM2"]);
    assert!(!an.report(&prj, ReportKind::HoseList).unwrap().rows.is_empty());
}

#[test]
fn pump_station_is_structured() {
    let (prj, an) = checked("pump_station");
    let idx = Index::build(&prj);
    for tag in ["=SUP+CAB1-T1", "=P1+CAB1-Q2", "=P1+FLD-M1", "=P2+CAB1-T1", "=PLC+CAB1-A3", "=SUP+FLD-X10"] {
        assert!(idx.devices.contains_key(tag), "{tag}");
    }
    assert_eq!(prj.sections.len(), 6);
    assert!(prj.pages.iter().all(|p| p.name.contains('.')), "page names carry the section numbers");
    let plc = an.report(&prj, ReportKind::PlcAssignment).unwrap();
    assert!(plc.rows.iter().any(|r| r.contains(&"IW64".to_string())), "{plc:?}");
    // Planned in the single-line diagram and engineered in the schematic.
    let devices = openecraft_core::singleline::devices(&prj, &idx);
    assert!(devices.iter().filter(|d| d.status == openecraft_core::singleline::Status::Engineered).count() >= 5);
}

#[test]
fn relay_holds_itself_through_the_strip() {
    let (prj, an) = checked("self_holding_relay");
    let idx = Index::build(&prj);
    assert_eq!((idx.devices["-K1"].mains.len(), idx.devices["-K1"].auxs.len()), (1, 3));
    let strip = an.report(&prj, ReportKind::TerminalDiagram).unwrap();
    assert_eq!(strip.rows.iter().filter(|r| r[0] == "-X1" && r[1].parse::<u32>().is_ok()).count(), 4);
    // Wire numbers after page and column.
    let numbers = openecraft_core::wirenum::wire_numbers(&prj, &an.open, Some(1));
    assert!(numbers.values().any(|n| n.starts_with("2.")), "page / column numbers");
}

#[test]
fn star_delta_cable_uses_all_cores() {
    let (prj, an) = checked("star_delta_starter");
    let mut cores: Vec<&str> = prj.pages.iter().flat_map(|p| &p.wires).filter(|w| w.cable == "-W1").map(|w| w.core.as_str()).collect();
    cores.sort();
    assert_eq!(cores, ["1", "2", "3", "4", "5", "6", "GNYE"]);
    let idx = Index::build(&prj);
    for k in ["-K1", "-K2", "-K3", "-K4"] {
        assert_eq!(idx.devices[k].mains.len(), 1, "{k}");
    }
    assert!(an.report(&prj, ReportKind::CableOverview).unwrap().rows.iter().any(|r| r.contains(&"-W1".to_string())));
}

#[test]
fn transformer_metering_builds_the_univers_cabinet() {
    let (prj, an) = checked("pv_transformer_metering");
    let hv = &prj.layout.enclosures[0];
    assert_eq!((hv.name.as_str(), hv.part.as_str()), ("+HV", "HAG.FR25S2"));
    assert!(hv.build.plinth_included && hv.build.plinth == 200.0, "the cabinet comes with its plinth");
    let eyes = hv.items.iter().filter(|i| i.part == "HAG.FZ831" && i.face == openecraft_core::panel::Face::Roof).count();
    assert_eq!(eyes, 2);
    // The NH1 fuse switch disconnectors and the transformers stand on their modules.
    for (tag, module) in [("=MS1+HV-F10", "HAG.UE31E1B"), ("=MS2+HV-F40", "HAG.UE31E1B"), ("=MS1+HV-T1", "HAG.UE31SS400")] {
        let a = openecraft_core::panel::assembly(&prj, tag).unwrap_or_else(|| panic!("{tag}"));
        assert_eq!(a.behind.iter().map(|b| b.part.number.as_str()).collect::<Vec<_>>(), [module], "{tag}");
        assert_eq!((a.w, a.h), (250.0, 450.0), "{tag}");
    }
    // The coupling switch: motor operator in front, release and auxiliary switch built in.
    let q = openecraft_core::panel::assembly(&prj, "=NA+HV-Q30").unwrap();
    assert_eq!(q.front.iter().map(|f| f.part.number.as_str()).collect::<Vec<_>>(), ["HAG.HXT041H"]);
    assert_eq!(q.inside.iter().map(|p| p.number.as_str()).collect::<Vec<_>>(), ["HAG.HXA011H", "HAG.HXA021H"]);
    let idx = Index::build(&prj);
    assert_eq!(idx.devices["=NA+HV-Q30"].mains.len(), 3, "breaker, release and motor operator");
    let bom = an.report(&prj, ReportKind::BillOfMaterials).unwrap();
    let qty = |part: &str| bom.rows.iter().find(|r| r[3] == part).map(|r| r[1].clone()).unwrap_or_default();
    // Fuse links before the consumption meter, solid links before the generation meter.
    assert_eq!((qty("HAG.LT153").as_str(), qty("GEN.NH1-GG-125A").as_str(), qty("GEN.NH1-SOLID-LINK").as_str(), qty("HAG.UE31E1B").as_str()), ("2", "3", "3", "2"));
    for part in ["HAG.FR25S2", "HAG.SPA811Z", "HAG.HA354", "HAG.EU400", "HAG.HTG911H", "HAG.EZM100", "HAG.L73M", "HAG.UD21APZ", "HAG.FP62ZG2"] {
        assert!(!qty(part).is_empty(), "{part} in the bill of materials");
    }
}

#[test]
fn the_coupling_switch_is_accepted_as_not_selective_to_the_meter_fuses() {
    let (prj, an) = checked("pv_transformer_metering");
    let found: Vec<&openecraft_core::issue::Issue> = an.issues.iter().filter(|i| i.message() == "=MS1+HV-F10 and =NA+HV-Q30 are not selective").collect();
    assert_eq!(found.len(), 1, "{found:#?}");
    assert!(found[0].accepted && found[0].severity == Severity::Warning, "{} {:?}", found[0].finding_key(), prj.check_settings.accepted);
    // A template: the acceptance holds in every language.
    assert!(matches!(found[0].text, openecraft_core::issue::IssueText::Template { .. }));
    assert_eq!(prj.check_settings.accepted.len(), 1);
    assert!(prj.check_settings.accepted[0].note.starts_with("Checked: the inverters"));
}

#[test]
fn every_accepted_message_of_the_examples_is_still_reported() {
    for e in EXAMPLES {
        let (prj, an) = checked(e.key);
        let stale: Vec<&str> = openecraft_core::checks::stale_accepted(&prj, &an.issues).iter().map(|a| a.message.as_str()).collect();
        assert!(stale.is_empty(), "{}: {stale:#?}", e.key);
    }
}

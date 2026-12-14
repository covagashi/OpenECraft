use super::*;
use crate::sample::demo_project;

fn nets(prj: &Project) -> (Netlist, Netlist) {
    (Netlist::build(prj, true), Netlist::build(prj, false))
}

fn table(prj: &Project, kind: TableKind) -> Vec<Row> {
    let (nl, open) = nets(prj);
    rows(prj, &nl, &open, kind)
}

#[test]
fn devices_are_renamed_described_and_get_parts() {
    let mut prj = demo_project();
    let rows = table(&prj, TableKind::Devices);
    let k1 = rows.iter().find(|r| r.key == "-K1").unwrap();
    assert_eq!(k1.cells[1], "Conveyor motor");
    let (_, open) = nets(&prj);
    assert!(set_cell(&mut prj, &open, TableKind::Devices, "-K1", 2, "Main contactor", &ViewUnits::new()).unwrap());
    assert!(!set_cell(&mut prj, &open, TableKind::Devices, "-K1", 2, "Main contactor", &ViewUnits::new()).unwrap());
    assert!(set_cell(&mut prj, &open, TableKind::Devices, "-K1", 3, "GEN.CT-18A-24DC", &ViewUnits::new()).unwrap());
    assert_eq!(prj.devices["-K1"].parts[0].number, "GEN.CT-18A-24DC");
    assert!(set_cell(&mut prj, &open, TableKind::Devices, "-K1", 1, "Pump\\nmotor", &ViewUnits::new()).unwrap());
    assert!(set_cell(&mut prj, &open, TableKind::Devices, "-K1", 0, "-K9", &ViewUnits::new()).unwrap());
    assert!(prj.pages.iter().flat_map(|p| &p.symbols).all(|s| s.tag != "-K1"));
    let k9 = table(&prj, TableKind::Devices).into_iter().find(|r| r.key == "-K9").unwrap();
    assert_eq!((k9.cells[1].as_str(), k9.cells[2].as_str()), ("Pump\nmotor", "Main contactor"));
    // Existing tags and read only columns are refused.
    assert!(set_cell(&mut prj, &open, TableKind::Devices, "-K9", 0, "-Q1", &ViewUnits::new()).unwrap_err().contains("already exists"));
    assert!(set_cell(&mut prj, &open, TableKind::Devices, "-K9", 4, "1", &ViewUnits::new()).is_err());
}

#[test]
fn every_kind_has_an_editable_column_and_a_key() {
    let prj = demo_project();
    for k in TableKind::ALL {
        assert!(k.columns().iter().any(|c| c.editable), "{k:?}");
        assert_eq!(TableKind::from_key(k.key()), Some(k));
        for r in table(&prj, k) {
            assert_eq!(r.cells.len(), k.columns().len(), "{k:?}");
        }
    }
}

#[test]
fn cables_pages_and_parts_are_changed_in_the_table() {
    let mut prj = demo_project();
    prj.cables.push(Cable { id: 900, tag: "-W90".into(), cores: "3G1.5".into(), ..Default::default() });
    let (_, open) = nets(&prj);
    assert!(set_cell(&mut prj, &open, TableKind::Cables, "900", 4, "12,5", &ViewUnits::new()).unwrap());
    assert_eq!(prj.cable("-W90").unwrap().length, 12.5);
    assert!(set_cell(&mut prj, &open, TableKind::Cables, "900", 4, "x", &ViewUnits::new()).unwrap_err().contains("Not a number"));
    assert!(set_cell(&mut prj, &open, TableKind::Cables, "900", 0, "-W91", &ViewUnits::new()).unwrap());
    assert!(prj.cable("-W91").is_some() && prj.cable("-W90").is_none());
    assert!(set_cell(&mut prj, &open, TableKind::Cables, "900", 7, "3", &ViewUnits::new()).is_err(), "the wire count is read only");

    let page = prj.pages[0].id.to_string();
    assert!(set_cell(&mut prj, &open, TableKind::Pages, &page, 1, "Cover", &ViewUnits::new()).unwrap());
    assert_eq!(prj.pages[0].description, "Cover");
    prj.pages[0].locked = true;
    assert!(set_cell(&mut prj, &open, TableKind::Pages, &page, 1, "Other", &ViewUnits::new()).is_err());

    if let Some(part) = prj.parts.first().map(|p| p.number.clone()) {
        assert!(set_cell(&mut prj, &open, TableKind::Parts, &part, 5, "19.90", &ViewUnits::new()).unwrap());
        assert!((prj.parts[0].price - 19.9).abs() < 1e-4);
        let row = table(&prj, TableKind::Parts).into_iter().find(|r| r.key == part).unwrap();
        assert_eq!(row.cells[5], "19.9");
    }
    assert!(set_cell(&mut prj, &open, TableKind::Parts, "NO-SUCH-PART", 1, "x", &ViewUnits::new()).is_err());
}

#[test]
fn plc_points_and_plug_pins_get_addresses_and_texts() {
    let mut prj = demo_project();
    let (_, open) = nets(&prj);
    if let Some(p) = table(&prj, TableKind::Plc).into_iter().next() {
        assert!(set_cell(&mut prj, &open, TableKind::Plc, &p.key, 3, "Conveyor running", &ViewUnits::new()).unwrap());
        let row = table(&prj, TableKind::Plc).into_iter().find(|r| r.key == p.key).unwrap();
        assert_eq!(row.cells[3], "Conveyor running");
        assert!(set_cell(&mut prj, &open, TableKind::Plc, &p.key, 2, "x", &ViewUnits::new()).is_err(), "the direction is read only");
    }
    for r in table(&prj, TableKind::Plugs) {
        assert!(!r.cells[0].is_empty() && r.target.is_some());
    }
}

#[test]
fn renaming_a_strip_keeps_its_data() {
    let mut prj = demo_project();
    prj.strips.entry("-X1".into()).or_default().spares = 3;
    let (_, open) = nets(&prj);
    set_cell(&mut prj, &open, TableKind::Devices, "-X1", 0, "-X5", &ViewUnits::new()).unwrap();
    assert_eq!(prj.strips["-X5"].spares, 3);
}

#[test]
fn connections_change_all_their_wires() {
    let mut prj = demo_project();
    let rows = table(&prj, TableKind::Connections);
    let r = rows.iter().find(|r| r.cells[0].starts_with("-K1:14") || r.cells[1].contains("-K1:14")).unwrap().clone();
    let (_, open) = nets(&prj);
    assert!(set_cell(&mut prj, &open, TableKind::Connections, &r.key, 4, "OG", &ViewUnits::new()).unwrap());
    assert!(set_cell(&mut prj, &open, TableKind::Connections, &r.key, 3, "W77", &ViewUnits::new()).unwrap());
    assert!(set_cell(&mut prj, &open, TableKind::Connections, &r.key, 9, "H07V-K", &ViewUnits::new()).unwrap());
    let net = &open.nets[open.wire_net[&r.key.parse::<u64>().unwrap()]];
    for w in crate::wirenum::wires_of(&prj, net) {
        assert_eq!((w.color.as_str(), w.wire_type.as_str()), ("OG", "H07V-K"));
    }
    let points = crate::conndef::Index::all(&prj);
    assert_eq!(crate::wirenum::number_in(&prj, &points, net), "W77", "on a definition point");
    assert!(crate::wirenum::fixed_in(&prj, &points, net));
    assert!(set_cell(&mut prj, &open, TableKind::Connections, &r.key, 6, "-W99", &ViewUnits::new()).unwrap_err().contains("Unknown cable"));
    let restored: Project = serde_json::from_str(&serde_json::to_string(&prj).unwrap()).unwrap();
    let row = table(&restored, TableKind::Connections).into_iter().find(|row| row.key == r.key).unwrap();
    assert_eq!(row.cells[9], "H07V-K");
    let (nl, open) = nets(&restored);
    let connections = crate::netlist::connections(&restored, &nl, &open);
    assert!(connections.iter().any(|c| c.wire_type == "H07V-K"));
}

#[test]
fn a_table_edit_writes_to_the_points_of_the_connection() {
    let mut prj = demo_project();
    let rows = table(&prj, TableKind::Connections);
    let r = rows.iter().find(|r| r.cells[0].starts_with("-K1:14") || r.cells[1].contains("-K1:14")).unwrap().clone();
    let (_, open) = nets(&prj);
    let net = open.nets[open.wire_net[&r.key.parse::<u64>().unwrap()]].clone();
    let on = |prj: &Project| -> Vec<ConnDef> { net.wires.iter().flat_map(|&(pi, line)| prj.pages[pi].conn_defs.iter().filter(move |c| c.line == line).cloned()).collect() };
    for &(pi, line) in &net.wires {
        prj.pages[pi].conn_defs.retain(|c| c.line != line);
    }
    assert!(set_cell(&mut prj, &open, TableKind::Connections, &r.key, 3, "W78", &ViewUnits::new()).unwrap());
    let placed = on(&prj);
    assert_eq!(placed.len(), 1, "a point placed for the number");
    let point = placed.iter().find(|c| c.number == "W78").unwrap();
    assert!(point.hidden && point.fixed && point.on_line(&prj.pages.iter().find(|pg| pg.wires.iter().any(|w| w.id == point.line)).unwrap().wires));
    // A point placed by hand that gives the colour gives the new one, beside the wires.
    let (pi, line) = net.wires[0];
    let w = prj.pages[pi].wires.iter().find(|w| w.id == line).unwrap().clone();
    let mut cd = ConnDef { id: prj.new_id(), pos: w.point_at(0.5), color: "BU".into(), ..Default::default() };
    cd.bind(&prj.pages[pi].wires);
    prj.pages[pi].conn_defs.push(cd);
    assert!(set_cell(&mut prj, &open, TableKind::Connections, &r.key, 4, "OG", &ViewUnits::new()).unwrap());
    assert!(on(&prj).iter().any(|c| !c.hidden && c.color == "OG"));
    assert!(crate::wirenum::wires_of(&prj, &net).iter().all(|w| w.color == "OG"));
    // So does one that gives the cable and core, and applying the points keeps the edit.
    let id = prj.new_id();
    prj.cables.push(Cable { id, tag: "-W99".into(), cores: "1 2 3".into(), ..Default::default() });
    let tags: Vec<String> = [&prj.cables[0], &prj.cables[prj.cables.len() - 1]].map(|c| c.tag.clone()).to_vec();
    let point = on(&prj).into_iter().find(|c| !c.hidden).unwrap().id;
    let cd = prj.pages[pi].conn_defs.iter_mut().find(|c| c.id == point).unwrap();
    (cd.cable, cd.core) = (tags[0].clone(), "1".into());
    // One that gives only a colour takes the cable too: applying it keeps the edit.
    let mut colour_only = ConnDef { id: prj.new_id(), pos: w.point_at(0.25), color: "OG".into(), ..Default::default() };
    colour_only.bind(&prj.pages[pi].wires);
    prj.pages[pi].conn_defs.push(colour_only);
    // A point whose line is gone does not belong to the connection any more.
    let stale = ConnDef { id: prj.new_id(), pos: w.point_at(0.5) + crate::geom::p(0.0, 997.0), line, color: "BU".into(), ..Default::default() };
    prj.pages[pi].conn_defs.push(stale.clone());
    assert!(set_cell(&mut prj, &open, TableKind::Connections, &r.key, 6, &tags[1], &ViewUnits::new()).unwrap());
    assert!(set_cell(&mut prj, &open, TableKind::Connections, &r.key, 7, "2", &ViewUnits::new()).unwrap());
    assert!(set_cell(&mut prj, &open, TableKind::Connections, &r.key, 4, "GN", &ViewUnits::new()).unwrap());
    crate::conndef::apply_all(&mut prj);
    let w = prj.pages[pi].wires.iter().find(|w| w.id == line).unwrap();
    assert_eq!((w.cable.as_str(), w.core.as_str(), w.color.as_str()), (tags[1].as_str(), "2", "GN"));
    assert_eq!(prj.pages[pi].conn_defs.iter().find(|c| c.id == stale.id), Some(&stale), "the stale point is left alone");
}

#[test]
fn released_pages_are_not_changed() {
    let mut prj = demo_project();
    let page = prj.pages.iter().position(|p| p.symbols.iter().any(|s| s.tag == "-K1")).unwrap();
    prj.pages[page].locked = true;
    let rows = table(&prj, TableKind::Devices);
    assert!(rows.iter().find(|r| r.key == "-K1").unwrap().locked);
    let (_, open) = nets(&prj);
    assert!(set_cell(&mut prj, &open, TableKind::Devices, "-K1", 2, "x", &ViewUnits::new()).is_err());
    let t = table(&prj, TableKind::Terminals).into_iter().find(|r| r.locked);
    if let Some(t) = t {
        assert!(set_cell(&mut prj, &open, TableKind::Terminals, &t.key, 2, "x", &ViewUnits::new()).is_err());
    }
}

#[test]
fn terminals_are_renumbered_and_moved() {
    let mut prj = demo_project();
    let rows = table(&prj, TableKind::Terminals);
    let t = rows.iter().find(|r| r.cells[0] == "-X1" && r.cells[1] == "1").unwrap();
    let (_, open) = nets(&prj);
    assert!(set_cell(&mut prj, &open, TableKind::Terminals, &t.key, 1, "11", &ViewUnits::new()).unwrap());
    assert!(set_cell(&mut prj, &open, TableKind::Terminals, &t.key, 0, "-X2", &ViewUnits::new()).unwrap());
    let moved = table(&prj, TableKind::Terminals).into_iter().find(|r| r.key == t.key).unwrap();
    assert_eq!((moved.cells[0].as_str(), moved.cells[1].as_str()), ("-X2", "11"));
}

#[test]
fn csv_round_trip_applies_only_changed_cells() {
    let mut prj = demo_project();
    let rows = table(&prj, TableKind::Devices);
    let csv = to_csv(&prj, TableKind::Devices, &rows);
    assert!(csv.starts_with("Key;Device tag;Function text;Description;Part;Pages\n"));
    let (nl, open) = nets(&prj);
    assert_eq!(apply_csv(&mut prj, &nl, &open, TableKind::Devices, &csv).unwrap(), (0, vec![]));
    // Changed in a spreadsheet: a description, a rename and a row that does not exist.
    let edited = csv.replacen("-K1;Conveyor motor;;", "-K1;Conveyor motor;Main contactor;", 1).replacen("\n-P1;", "\n-P1;-P7;", 1).replace("-P1;-P7;-P1;", "-P1;-P7;") + "-Z9;-Z9;;;;\n";
    let (n, problems) = apply_csv(&mut prj, &nl, &open, TableKind::Devices, &edited).unwrap();
    assert_eq!(problems, vec!["Row -Z9 not found".to_string()]);
    assert!(n >= 1);
    assert_eq!(prj.devices["-K1"].description, "Main contactor");
    assert!(apply_csv(&mut prj, &nl, &open, TableKind::Devices, "Tag;x\n").is_err());
}

#[test]
fn fill_and_find_replace_on_filtered_rows() {
    let mut prj = demo_project();
    let rows: Vec<Row> = table(&prj, TableKind::Devices).into_iter().filter(|r| matches(r, "-S")).collect();
    assert!(rows.len() >= 2 && rows.iter().all(|r| r.key.contains("-S") || r.cells.iter().any(|c| c.to_lowercase().contains("-s"))));
    let (_, open) = nets(&prj);
    let (n, problems, _) = replace(&mut prj, &open, TableKind::Devices, &rows, 2, "", "Door", &ViewUnits::new());
    assert_eq!((n, problems.len()), (rows.len(), 0));
    let rows = table(&prj, TableKind::Devices);
    let doors: Vec<&Row> = rows.iter().filter(|r| r.cells[2] == "Door").collect();
    let (n, _, _) = replace(&mut prj, &open, TableKind::Devices, &doors.into_iter().cloned().collect::<Vec<_>>(), 2, "Door", "Door device", &ViewUnits::new());
    assert!(n >= 2);
    assert!(prj.devices.values().any(|d| d.description == "Door device"));
}

/// The demo's breaker -F1 (C6) is a circuit of the mains: its results are entered in
/// the table, measurements must be numbers and other circuits are refused.
#[test]
fn inspection_results_are_entered_in_the_table() {
    let mut prj = demo_project();
    let col = |name: &str| TableKind::Inspection.column(name).unwrap();
    let rows = table(&prj, TableKind::Inspection);
    let f1 = rows.iter().find(|r| r.key == "-F1").unwrap();
    assert_eq!(f1.cells[2], "C 6 A");
    assert_eq!(f1.cells[col("Result")], crate::inspection::Verdict::NotTested.title());
    let (_, open) = nets(&prj);
    assert!(set_cell(&mut prj, &open, TableKind::Inspection, "-F1", col("Insulation L–PE (MΩ)"), "> 500", &ViewUnits::new()).unwrap());
    assert!(set_cell(&mut prj, &open, TableKind::Inspection, "-F1", col("Function test"), "OK", &ViewUnits::new()).unwrap());
    assert!(set_cell(&mut prj, &open, TableKind::Inspection, "-F1", col("Loop impedance Zs (Ω)"), "lots", &ViewUnits::new()).is_err());
    assert!(set_cell(&mut prj, &open, TableKind::Inspection, "-F1", col("Result"), "fine", &ViewUnits::new()).is_err());
    assert!(set_cell(&mut prj, &open, TableKind::Inspection, "-K1", col("Remark"), "x", &ViewUnits::new()).unwrap_err().contains("-K1"));
    let f1 = table(&prj, TableKind::Inspection).into_iter().find(|r| r.key == "-F1").unwrap();
    assert_eq!((f1.cells[col("Insulation L–PE (MΩ)")].as_str(), f1.cells[col("Function test")].as_str()), ("> 500", openecraft_i18n::tr("OK")));
    assert_eq!(f1.cells[col("Result")], crate::inspection::Verdict::Incomplete.title());
    // The CSV round trip.
    let csv = to_csv(&prj, TableKind::Inspection, &table(&prj, TableKind::Inspection)).replace("> 500", "320");
    let (nl, open) = nets(&prj);
    assert_eq!(apply_csv(&mut prj, &nl, &open, TableKind::Inspection, &csv).unwrap(), (1, vec![]));
    assert_eq!(prj.inspection.result("-F1").unwrap().insulation, "320");
}

/// The data of the report and the visual inspection: one editable value per row.
#[test]
fn inspection_data_is_entered_in_the_table() {
    let mut prj = demo_project();
    let (nl, open) = nets(&prj);
    let rows = rows(&prj, &nl, &open, TableKind::InspectionData);
    // The demo is a TN system: no IT tests; its power supply is a source of 4 values;
    // a row adds an own item; the limits.
    let expected = crate::inspection::HeaderField::ALL.len() - 2 + crate::inspection::CHECKS.len() + 1 + 4 * crate::inspection::sources(&prj).len() + crate::inspection::LIMITS.len();
    assert_eq!(rows.len(), expected);
    assert!(set_cell(&mut prj, &open, TableKind::InspectionData, "own.1.title", 1, "Emergency lighting", &ViewUnits::new()).unwrap());
    assert!(set_cell(&mut prj, &open, TableKind::InspectionData, "limit.loop_factor", 1, "0.8", &ViewUnits::new()).unwrap());
    let rows = table(&prj, TableKind::InspectionData);
    assert!(rows.iter().any(|r| r.key == "own.1" && r.cells[0] == "Emergency lighting"));
    assert!(rows.iter().any(|r| r.key == "own.2.title"));
    assert_eq!(rows.iter().find(|r| r.key == "limit.loop_factor").unwrap().cells[1], "0.8");
    let source = crate::inspection::sources(&prj)[0].device.clone();
    assert!(set_cell(&mut prj, &open, TableKind::InspectionData, &format!("source.{source}.measure"), 1, "PELV", &ViewUnits::new()).unwrap());
    assert_eq!(prj.inspection.source(&source).unwrap().measure, "pelv");
    assert!(set_cell(&mut prj, &open, TableKind::InspectionData, "source.-X9.measure", 1, "PELV", &ViewUnits::new()).is_err());
    assert!(set_cell(&mut prj, &open, TableKind::InspectionData, "client", 1, "ACME", &ViewUnits::new()).unwrap());
    assert!(set_cell(&mut prj, &open, TableKind::InspectionData, "check.fire", 1, "OK", &ViewUnits::new()).unwrap());
    assert!(set_cell(&mut prj, &open, TableKind::InspectionData, "check.fire", 2, "x", &ViewUnits::new()).is_err(), "the note is not editable");
    assert!(set_cell(&mut prj, &open, TableKind::InspectionData, "ze", 1, "low", &ViewUnits::new()).is_err());
    let rows = table(&prj, TableKind::InspectionData);
    let row = |key: &str| rows.iter().find(|r| r.key == key).unwrap().cells[1].clone();
    assert_eq!((row("client"), row("check.fire")), ("ACME".to_string(), openecraft_i18n::tr("OK").to_string()));
    // The CSV round trip.
    let csv = to_csv(&prj, TableKind::InspectionData, &rows).replace("ACME", "ACME Ltd");
    let (nl, open) = nets(&prj);
    assert_eq!(apply_csv(&mut prj, &nl, &open, TableKind::InspectionData, &csv).unwrap(), (1, vec![]));
    assert_eq!(prj.inspection.header.client, "ACME Ltd");
}

#[test]
fn the_rating_of_a_part_is_changed_in_the_table() {
    // A part from a portal without technical data (the EPLAN Data Portal) gets its rated
    // voltage and current here, as the sizing reads them.
    let mut prj = demo_project();
    prj.parts.push(crate::parts::Part { number: "PORTAL.MCB".into(), ..Default::default() });
    let (_, open) = nets(&prj);
    assert!(set_cell(&mut prj, &open, TableKind::Parts, "PORTAL.MCB", 6, "400 V AC", &ViewUnits::new()).unwrap());
    assert!(set_cell(&mut prj, &open, TableKind::Parts, "PORTAL.MCB", 7, "16 A", &ViewUnits::new()).unwrap());
    assert!(!set_cell(&mut prj, &open, TableKind::Parts, "PORTAL.MCB", 7, "16 A", &ViewUnits::new()).unwrap(), "unchanged");
    let part = prj.parts.iter().find(|p| p.number == "PORTAL.MCB").unwrap();
    assert_eq!((part.voltage.as_str(), part.current.as_str()), ("400 V AC", "16 A"));
    let row = table(&prj, TableKind::Parts).into_iter().find(|r| r.key == "PORTAL.MCB").unwrap();
    assert_eq!((row.cells[6].as_str(), row.cells[7].as_str()), ("400 V AC", "16 A"));
    assert!(!TableKind::Parts.columns()[8].editable, "the device count is read only");
}

#[test]
fn a_rating_the_sizing_cannot_read_is_refused() {
    let mut prj = demo_project();
    prj.parts.push(crate::parts::Part { number: "PORTAL.MCB".into(), ..Default::default() });
    let (_, open) = nets(&prj);
    assert!(set_cell(&mut prj, &open, TableKind::Parts, "PORTAL.MCB", 7, "16", &ViewUnits::new()).is_err(), "no unit");
    assert!(set_cell(&mut prj, &open, TableKind::Parts, "PORTAL.MCB", 7, "16 amps", &ViewUnits::new()).is_err());
    assert!(set_cell(&mut prj, &open, TableKind::Parts, "PORTAL.MCB", 6, "400", &ViewUnits::new()).is_err());
    assert!(set_cell(&mut prj, &open, TableKind::Parts, "PORTAL.MCB", 7, "2.5 - 4 A", &ViewUnits::new()).unwrap());
    assert!(set_cell(&mut prj, &open, TableKind::Parts, "PORTAL.MCB", 7, "", &ViewUnits::new()).unwrap(), "empty removes it");
    assert!(set_cell(&mut prj, &open, TableKind::Parts, "PORTAL.MCB", 5, "12.5", &ViewUnits::new()).unwrap(), "price");
    assert_eq!(prj.parts.iter().find(|p| p.number == "PORTAL.MCB").unwrap().price, 12.5);
    assert!(set_cell(&mut prj, &open, TableKind::Parts, "PORTAL.MCB", 9, "1", &ViewUnits::new()).is_err(), "no such column");
}

#[test]
fn the_rating_of_a_part_is_imported_from_a_csv() {
    // table_get / table_import find the columns by name, not by index
    let mut prj = demo_project();
    prj.parts.push(crate::parts::Part { number: "PORTAL.MCB".into(), voltage: "415 V AC".into(), current: "17 A".into(), ..Default::default() });
    let csv = to_csv(&prj, TableKind::Parts, &table(&prj, TableKind::Parts));
    let changed = csv.replace("415 V AC", "230 V AC").replace("17 A", "13 A");
    let (nl, open) = nets(&prj);
    assert_eq!(apply_csv(&mut prj, &nl, &open, TableKind::Parts, &changed).unwrap(), (2, vec![]));
    let part = prj.parts.iter().find(|p| p.number == "PORTAL.MCB").unwrap();
    assert_eq!((part.voltage.as_str(), part.current.as_str()), ("230 V AC", "13 A"));
    let bad = to_csv(&prj, TableKind::Parts, &table(&prj, TableKind::Parts)).replace("13 A", "13");
    let (changed, problems) = apply_csv(&mut prj, &nl, &open, TableKind::Parts, &bad).unwrap();
    assert_eq!(changed, 0);
    assert!(problems.len() == 1 && problems[0].starts_with("PORTAL.MCB: "), "{problems:?}");
}

#[test]
fn the_terminal_table_shows_and_edits_the_key() {
    let mut prj = demo_project();
    let t = crate::strips::terminals(&prj, "-X1")[0].clone();
    let mut upper = prj.pages[t.page].symbols[t.sym].clone();
    upper.id = prj.new_id();
    upper.level = Some(2);
    let id = upper.id;
    prj.pages[t.page].symbols.push(upper);
    prj.strips.entry("-X1".into()).or_default().jumpers.insert("1@2".into(), 3);
    let row = table(&prj, TableKind::Terminals).into_iter().find(|r| r.key == id.to_string()).unwrap();
    assert_eq!(row.cells[1], "1@2");
    // A new designation takes the jumper along; a key with a level sets the level.
    let (_, open) = nets(&prj);
    assert!(set_cell(&mut prj, &open, TableKind::Terminals, &id.to_string(), 1, "7@3", &ViewUnits::new()).unwrap());
    let s = prj.pages.iter().flat_map(|p| &p.symbols).find(|s| s.id == id).unwrap();
    assert_eq!((s.label.as_str(), s.level), ("7", Some(3)));
    assert_eq!(prj.strips["-X1"].jumpers.iter().map(|(k, j)| (k.as_str(), *j)).collect::<Vec<_>>(), [("7@3", 3)]);
    // A key with a level another terminal has is refused and changes nothing.
    let two = crate::strips::terminals(&prj, "-X1").into_iter().find(|t| t.label == "2").unwrap();
    let before = prj.clone();
    let err = set_cell(&mut prj, &open, TableKind::Terminals, &two.id.to_string(), 1, "7@3", &ViewUnits::new());
    assert!(err.is_err() && prj == before, "{err:?}");
}

#[test]
fn the_terminal_table_takes_other_labels_as_they_are_and_refits_after_a_level() {
    // 3@300 is no key: a label as it is.
    let mut prj = demo_project();
    let three = crate::strips::terminals(&prj, "-X1").into_iter().find(|t| t.label == "3").unwrap();
    let key = prj.pages[three.page].symbols[three.sym].id.to_string();
    let (_, open) = nets(&prj);
    assert!(set_cell(&mut prj, &open, TableKind::Terminals, &key, 1, "3@300", &ViewUnits::new()).unwrap());
    assert_eq!((prj.pages[three.page].symbols[three.sym].label.as_str(), prj.pages[three.page].symbols[three.sym].level), ("3@300", None));
    // Renamed to 2@2, terminal 3 joins block 2: one block less, the placed strip shorter.
    let mut prj = demo_project();
    let (ei, id) = prj.layout.find_device("-X1").map(|(e, it)| (e, it.id)).unwrap();
    let length = crate::strips::strip_length(&prj, "-X1");
    prj.layout.enclosures[ei].items.iter_mut().find(|i| i.id == id).unwrap().w = length;
    assert!(set_cell(&mut prj, &open, TableKind::Terminals, &key, 1, "2@2", &ViewUnits::new()).unwrap());
    let w = prj.layout.enclosures[ei].item(id).unwrap().w;
    assert!((length - w - crate::strips::TERMINAL_WIDTH).abs() < 0.01, "{w} {length}");
}

#[test]
fn a_new_key_in_the_table_takes_the_jumper_to_that_key() {
    // Terminal 2 with jumper 5 becomes 3@2 while 3 exists: the jumper is 3@2's, not 3's.
    let mut prj = demo_project();
    crate::strips::set_jumper(&mut prj, "-X1", "2", 5);
    let two = crate::strips::terminals(&prj, "-X1").into_iter().find(|t| t.label == "2").unwrap();
    let (_, open) = nets(&prj);
    assert!(set_cell(&mut prj, &open, TableKind::Terminals, &two.id.to_string(), 1, "3@2", &ViewUnits::new()).unwrap());
    assert_eq!(prj.strips["-X1"].jumpers.iter().map(|(k, j)| (k.as_str(), *j)).collect::<Vec<_>>(), [("3@2", 5)]);
}

#[test]
fn older_ways_of_renumbering_in_the_table_still_work() {
    let ids = |prj: &Project| -> Vec<(String, String)> {
        crate::strips::terminals(prj, "-X1").into_iter().map(|t| (t.id.to_string(), t.label)).collect()
    };
    let label_of = |prj: &Project, id: &str| prj.pages.iter().flat_map(|p| &p.symbols).find(|s| s.id.to_string() == id).unwrap().label.clone();
    // Swapping 1 and 2 through a CSV file.
    let mut prj = demo_project();
    let (nl, open) = nets(&prj);
    let list = ids(&prj);
    let (one, two) = (list[0].0.clone(), list[1].0.clone());
    let csv = format!("Key;Terminal\n{one};2\n{two};1\n");
    let (changed, problems) = apply_csv(&mut prj, &nl, &open, TableKind::Terminals, &csv).unwrap();
    assert_eq!((changed, problems.len()), (2, 0), "{problems:?}");
    assert_eq!((label_of(&prj, &one), label_of(&prj, &two)), ("2".to_string(), "1".to_string()));
    // Moving every terminal up by one, the first first.
    let mut prj = demo_project();
    let (_, open) = nets(&prj);
    for (id, label) in ids(&prj).into_iter().filter(|(_, l)| l != "PE") {
        let next = (label.parse::<u32>().unwrap() + 1).to_string();
        assert!(set_cell(&mut prj, &open, TableKind::Terminals, &id, 1, &next, &ViewUnits::new()).unwrap(), "{label} -> {next}");
    }
    assert_eq!(ids(&prj).into_iter().map(|(_, l)| l).collect::<Vec<_>>(), ["2", "3", "4", "PE"]);
    // Replacing in the column: 3 becomes 2, which exists.
    let mut prj = demo_project();
    let (nl, open) = nets(&prj);
    let rows = rows(&prj, &nl, &open, TableKind::Terminals);
    let (n, problems, _) = replace(&mut prj, &open, TableKind::Terminals, &rows, 1, "3", "2", &ViewUnits::new());
    assert_eq!((n, problems.len()), (1, 0), "{problems:?}");
    // An older project renamed from 20 to 12, which another terminal has.
    let mut prj = demo_project();
    for (old, new) in [("1", "20"), ("2", "12")] {
        let t = crate::strips::terminals(&prj, "-X1").into_iter().find(|t| t.label == old).unwrap();
        prj.pages[t.page].symbols[t.sym].label = new.into();
    }
    let (_, open) = nets(&prj);
    let twenty = crate::strips::terminals(&prj, "-X1").into_iter().find(|t| t.label == "20").unwrap();
    assert!(set_cell(&mut prj, &open, TableKind::Terminals, &twenty.id.to_string(), 1, "12", &ViewUnits::new()).unwrap());
}

#[test]
fn swapping_through_a_csv_file_is_as_before() {
    // p1: 1 (jumper 5) and 2 (level 2 by the strip) swap their numbers: the labels change,
    // the jumper and the level of the strip stay with their designations.
    let mut prj = demo_project();
    let list = crate::strips::terminals(&prj, "-X1");
    let (a, b) = (list[0].clone(), list[1].clone());
    let data = prj.strips.entry("-X1".into()).or_default();
    data.jumpers.insert("1".into(), 5);
    data.levels.insert("2".into(), 2);
    let before = prj.strips["-X1"].clone();
    let (nl, open) = nets(&prj);
    let csv = format!("Key;Terminal\n{};2\n{};1\n", a.id, b.id);
    let (changed, problems) = apply_csv(&mut prj, &nl, &open, TableKind::Terminals, &csv).unwrap();
    assert_eq!((changed, problems.len()), (2, 0), "{problems:?}");
    assert_eq!((prj.pages[a.page].symbols[a.sym].label.as_str(), prj.pages[b.page].symbols[b.sym].label.as_str()), ("2", "1"));
    assert_eq!(prj.strips["-X1"], before);
}

#[test]
fn a_key_with_level_one_removes_the_level_of_its_own() {
    // p4: terminal 3 on level 2 of its symbol: 3@1 and 3 (what the table shows is the key)
    // take it back to level 1; neither gives 3@1@2.
    let mut prj = demo_project();
    let t = crate::strips::terminals(&prj, "-X1").into_iter().find(|t| t.label == "3").unwrap();
    crate::strips::set_key(&mut prj, "-X1", t.id, "3@2").unwrap();
    for (typed, key) in [("3@1", "3"), ("3", "3")] {
        let mut p = prj.clone();
        let (_, open) = nets(&p);
        set_cell(&mut p, &open, TableKind::Terminals, &t.id.to_string(), 1, typed, &ViewUnits::new()).unwrap();
        assert_eq!(p.pages[t.page].symbols[t.sym].terminal_key(), key, "{typed}");
    }
}

#[test]
fn replacing_the_level_in_the_terminal_column() {
    // Replacing "@2" by nothing takes 3@2 back to 3.
    let mut prj = demo_project();
    let t = crate::strips::terminals(&prj, "-X1").into_iter().find(|t| t.label == "3").unwrap();
    crate::strips::set_key(&mut prj, "-X1", t.id, "3@2").unwrap();
    let (nl, open) = nets(&prj);
    let rows = rows(&prj, &nl, &open, TableKind::Terminals);
    let (n, problems, _) = replace(&mut prj, &open, TableKind::Terminals, &rows, 1, "@2", "", &ViewUnits::new());
    assert_eq!((n, problems.len()), (1, 0), "{problems:?}");
    assert_eq!(prj.pages[t.page].symbols[t.sym].terminal_key(), "3");
}

#[test]
fn the_terminal_table_moves_a_terminal_with_a_level_of_its_own_only_where_it_fits() {
    let mut prj = demo_project();
    let t = crate::strips::terminals(&prj, "-X1").into_iter().find(|t| t.label == "3").unwrap();
    crate::strips::set_key(&mut prj, "-X1", t.id, "3@2").unwrap();
    prj.strips.entry("-X2".into()).or_default().levels.insert("3".into(), 3);
    let (_, open) = nets(&prj);
    let before = prj.clone();
    assert!(set_cell(&mut prj, &open, TableKind::Terminals, &t.id.to_string(), 0, "-X2", &ViewUnits::new()).is_err());
    assert_eq!(prj, before);
}

/// The demo with a copy of terminal 1 of -X1 on level 2 of its symbol; returns its id.
fn upper_one(prj: &mut Project) -> u64 {
    let t = crate::strips::terminals(prj, "-X1").into_iter().find(|t| t.label == "1").unwrap();
    let mut s = prj.pages[t.page].symbols[t.sym].clone();
    s.id = prj.new_id();
    s.pos.x += 200.0;
    s.level = Some(2);
    let id = s.id;
    prj.pages[t.page].symbols.push(s);
    id
}

#[test]
fn the_terminal_number_is_shown_and_written_as_its_key() {
    let mut prj = crate::sample::demo_project();
    let t = crate::strips::terminals(&prj, "-X1")[0].clone();
    let obj = crate::properties::Object::Function(t.id);
    // A level goes through set_property; crate::properties::set alone takes only what it shows.
    assert!(crate::properties::set(&mut prj, &obj, "terminal.number", "7@2").is_err());
    set_property(&mut prj, &obj, "terminal.number", "7@2").unwrap();
    assert_eq!(crate::properties::get(&prj, &obj, "terminal.number"), "7@2");
    assert!(crate::properties::set(&mut prj, &obj, "terminal.number", "7@2").is_ok(), "the key it shows");
    // A bare number is what the field shows without a level: level 1.
    set_property(&mut prj, &obj, "terminal.number", "8").unwrap();
    assert_eq!(crate::properties::get(&prj, &obj, "terminal.number"), "8");
}

#[test]
fn the_designation_of_a_terminal_keeps_its_level() {
    // The label of 1@2 is 1: written back unchanged nothing happens; written as 5 it is
    // 5@2, as the terminal strip window renames it; a key with a level sets both.
    let mut prj = crate::sample::demo_project();
    let id = upper_one(&mut prj);
    let obj = crate::properties::Object::Function(id);
    let shown = crate::properties::get(&prj, &obj, "function.label");
    assert_eq!(shown, "1");
    let before = prj.clone();
    set_property(&mut prj, &obj, "function.label", &shown).unwrap();
    assert_eq!(prj, before);
    set_property(&mut prj, &obj, "function.label", "5").unwrap();
    assert_eq!(crate::properties::get(&prj, &obj, "terminal.number"), "5@2");
    let mut window = before.clone();
    let t = crate::strips::terminals(&window, "-X1").into_iter().find(|t| t.id == id).unwrap();
    crate::strips::relabel(&mut window, "-X1", t.page, t.sym, "5").unwrap();
    assert_eq!(window.pages[t.page].symbols[t.sym].terminal_key(), "5@2");
    // p7: function.label and terminal.number take 3@2 alike.
    for key in ["function.label", "terminal.number"] {
        let mut p = before.clone();
        set_property(&mut p, &obj, key, "3@2").unwrap();
        assert_eq!(crate::properties::get(&p, &obj, "terminal.number"), "3@2", "{key}");
    }
}

/// The strip of the demo with terminal 1 twice (levels 1 and 2), placed whole at the length
/// of its blocks; returns the layout position and id of the strip, and the id of the lower 1.
fn placed_with_stacked_one(prj: &mut Project) -> ((usize, u64), u64) {
    let t = crate::strips::terminals(prj, "-X1").into_iter().find(|t| t.label == "1").unwrap();
    let mut upper = prj.pages[t.page].symbols[t.sym].clone();
    upper.id = prj.new_id();
    upper.level = Some(2);
    prj.pages[t.page].symbols.push(upper);
    let (ei, id) = prj.layout.find_device("-X1").map(|(e, it)| (e, it.id)).unwrap();
    let length = crate::strips::strip_length(prj, "-X1");
    prj.layout.enclosures[ei].items.iter_mut().find(|i| i.id == id).unwrap().w = length;
    ((ei, id), prj.pages[t.page].symbols[t.sym].id)
}

fn order_of_blocks(prj: &Project) -> Vec<Vec<String>> {
    crate::strips::strip_layout(prj, "-X1")
        .iter()
        .filter(|e| matches!(e.kind, crate::strips::ElementKind::Terminal(_)))
        .map(|e| e.designations().into_iter().map(String::from).collect())
        .collect()
}

#[test]
fn renaming_the_lower_one_refits_the_placed_strip_in_table_properties_and_window() {
    // -X1 with 1 and 1@2 (one block), the lower 1 renamed to 77: a block more, and the
    // placed strip is as long as its blocks, whichever front end renames it; 1@2 stays
    // before 2 in all of them.
    type Rename = fn(&mut Project, u64);
    let renamed: [(&str, Rename); 4] = [
        ("table", |prj, id| {
            let (_, open) = nets(prj);
            assert!(set_cell(prj, &open, TableKind::Terminals, &id.to_string(), 1, "77", &ViewUnits::new()).unwrap());
        }),
        ("properties", |prj, id| {
            set_property(prj, &crate::properties::Object::Function(id), "terminal.number", "77").unwrap();
        }),
        ("window", |prj, id| {
            let t = crate::strips::terminals(prj, "-X1").into_iter().find(|t| t.id == id).unwrap();
            crate::panel::relabel_terminal(prj, "-X1", t.page, t.sym, "77").unwrap();
        }),
        ("symbol panel", |prj, id| {
            crate::panel::set_terminal_key(prj, "-X1", id, "77").unwrap();
        }),
    ];
    let mut outcomes = Vec::new();
    for (name, rename) in renamed {
        let mut prj = demo_project();
        let ((ei, item), id) = placed_with_stacked_one(&mut prj);
        let before = crate::strips::strip_length(&prj, "-X1");
        assert_eq!(order_of_blocks(&prj)[0], ["1", "1@2"], "{name}");
        rename(&mut prj, id);
        let after = crate::strips::strip_length(&prj, "-X1");
        assert!(after > before + 0.01, "{name}: {before} -> {after}");
        let w = prj.layout.enclosures[ei].item(item).unwrap().w;
        assert!((w - after).abs() < 0.01, "{name}: placed {w}, blocks {after}");
        assert_eq!(order_of_blocks(&prj)[0], ["1@2"], "{name}");
        outcomes.push((order_of_blocks(&prj), w));
    }
    assert!(outcomes.windows(2).all(|p| p[0] == p[1]), "{outcomes:?}");
}

#[test]
fn a_bare_rename_of_a_level_of_its_own_refits_the_placed_strip_too() {
    // 1@2 renamed to 3 (the key 3@2, no block of its own on level 2 of 3 yet): through the
    // window the number of blocks and the length change and the placed strip follows.
    let mut prj = demo_project();
    let ((ei, item), _) = placed_with_stacked_one(&mut prj);
    let up = crate::strips::terminals(&prj, "-X1").into_iter().find(|t| t.key == "1@2").unwrap();
    let before = order_of_blocks(&prj);
    crate::panel::relabel_terminal(&mut prj, "-X1", up.page, up.sym, "3").unwrap();
    let after = crate::strips::strip_length(&prj, "-X1");
    assert_ne!(order_of_blocks(&prj), before);
    let w = prj.layout.enclosures[ei].item(item).unwrap().w;
    assert!((w - after).abs() < 0.01, "placed {w}, blocks {after}");
}

fn with_power() -> Project {
    use crate::properties::{self, DataType, Group, Object, ObjectClass, PropDef};
    let mut prj = demo_project();
    let def = PropDef {
        key: "user.drive_power".into(),
        name: "Drive power".into(),
        class: ObjectClass::Device,
        kinds: vec![ObjectClass::Device, ObjectClass::Cable],
        group: Group::Drive,
        ty: DataType::Quantity,
        unit_group: "power".into(),
        unit: "kW".into(),
        ..Default::default()
    };
    properties::define(&mut prj, def).unwrap();
    properties::set(&mut prj, &Object::Device("-K1".into()), "user.drive_power", "5,5 kW").unwrap();
    prj
}

#[test]
fn table_has_a_column_per_defined_property_of_its_kind_in_the_unit_asked() {
    let prj = with_power();
    let (nl, open) = nets(&prj);
    let n = TableKind::Devices.columns().len();
    let cols = property_columns(&prj, TableKind::Devices, &ViewUnits::new());
    assert_eq!(cols.len(), 1);
    assert_eq!((cols[0].key.as_str(), cols[0].name.as_str(), cols[0].unit.as_str()), ("user.drive_power", "Drive power", "kW"));
    assert!(cols[0].units.contains(&"W") && cols[0].units.contains(&"hp"));
    assert_eq!(column_count(&prj, TableKind::Devices), n + 1);
    assert_eq!(column_index(&prj, TableKind::Devices, "drive power"), Some(n));
    assert_eq!(column_index(&prj, TableKind::Devices, "user.drive_power"), Some(n));
    assert_eq!(column_index(&prj, TableKind::Devices, "Description"), Some(2));
    // Cables take it as well (kinds), pages and the others have no such column.
    assert_eq!(property_columns(&prj, TableKind::Cables, &ViewUnits::new()).len(), 1);
    assert!(property_columns(&prj, TableKind::Pages, &ViewUnits::new()).is_empty());
    assert!(property_columns(&prj, TableKind::Parts, &ViewUnits::new()).is_empty());
    let cell = |units: &ViewUnits| rows_in(&prj, &nl, &open, TableKind::Devices, units).into_iter().find(|r| r.key == "-K1").unwrap();
    assert_eq!(cell(&ViewUnits::new()).cells[n], "5.5 kW");
    let w: ViewUnits = [("user.drive_power".to_string(), "W".to_string())].into();
    assert_eq!(cell(&w).cells[n], "5500 W");
    // A device without a value, a unit of another group and an unknown one.
    assert_eq!(rows_in(&prj, &nl, &open, TableKind::Devices, &w).into_iter().find(|r| r.key == "-M1").unwrap().cells[n], "");
    let m: ViewUnits = [("user.drive_power".to_string(), "m".to_string())].into();
    assert_eq!(cell(&m).cells[n], "5.5 kW");
    // Every row has a cell for every column; rows() alone stays the table's own.
    assert!(rows_in(&prj, &nl, &open, TableKind::Devices, &w).iter().all(|r| r.cells.len() == n + 1));
    assert!(rows(&prj, &nl, &open, TableKind::Devices).iter().all(|r| r.cells.len() == n));
}

#[test]
fn property_column_is_edited_filled_and_round_tripped_as_csv() {
    let mut prj = with_power();
    let (nl, open) = nets(&prj);
    let n = TableKind::Devices.columns().len();
    assert!(set_cell(&mut prj, &open, TableKind::Devices, "-Q1", n, "2 kW", &ViewUnits::new()).unwrap());
    assert!(!set_cell(&mut prj, &open, TableKind::Devices, "-Q1", n, "2000 W", &ViewUnits::new()).unwrap());
    assert_eq!(crate::properties::get(&prj, &crate::properties::Object::Device("-Q1".into()), "user.drive_power"), "2000");
    assert!(set_cell(&mut prj, &open, TableKind::Devices, "-Q1", n, "x", &ViewUnits::new()).is_err());
    assert!(set_cell(&mut prj, &open, TableKind::Devices, "-Q1", n + 1, "1", &ViewUnits::new()).unwrap_err().contains("Unknown column"));
    // Find and replace fills the column of the filtered rows.
    let rows = rows_in(&prj, &nl, &open, TableKind::Devices, &ViewUnits::new());
    let one: Vec<Row> = rows.iter().filter(|r| r.key == "-M1").cloned().collect();
    let (changed, problems, refused) = replace(&mut prj, &open, TableKind::Devices, &one, n, "", "750 W", &ViewUnits::new());
    assert_eq!((changed, problems), (1, vec![]));
    assert!(refused.is_empty());
    // CSV: header, cell in the unit of the view; a changed cell is applied, an equal one is not.
    let w: ViewUnits = [("user.drive_power".to_string(), "W".to_string())].into();
    let csv = to_csv(&prj, TableKind::Devices, &rows_in(&prj, &nl, &open, TableKind::Devices, &w));
    assert!(csv.lines().next().unwrap().ends_with(";user.drive_power"));
    assert!(csv.lines().any(|l| l.starts_with("-M1;") && l.ends_with(";750 W")));
    let edited = csv.replace(";5500 W", ";11 kW");
    let (changed, problems) = apply_csv(&mut prj, &nl, &open, TableKind::Devices, &edited).unwrap();
    assert_eq!((changed, problems), (1, vec![]));
    assert_eq!(crate::properties::get(&prj, &crate::properties::Object::Device("-K1".into()), "user.drive_power"), "11000");
    let (changed, _) = apply_csv(&mut prj, &nl, &open, TableKind::Devices, &csv.replace(";5500 W", ";11000 W")).unwrap();
    assert_eq!(changed, 0);
}

#[test]
fn property_column_refuses_rows_on_released_pages() {
    let mut prj = with_power();
    let (_, open) = nets(&prj);
    let n = TableKind::Devices.columns().len();
    for p in &mut prj.pages {
        p.locked = true;
    }
    assert!(set_cell(&mut prj, &open, TableKind::Devices, "-K1", n, "1 kW", &ViewUnits::new()).unwrap_err().contains("released"));
}

#[test]
fn bare_number_in_a_property_cell_is_read_in_the_unit_of_the_column() {
    let mut prj = with_power();
    let (nl, open) = nets(&prj);
    let n = TableKind::Devices.columns().len();
    let obj = crate::properties::Object::Device("-Q1".into());
    let w: ViewUnits = [("user.drive_power".to_string(), "W".to_string())].into();
    assert!(set_cell(&mut prj, &open, TableKind::Devices, "-Q1", n, "300", &w).unwrap());
    assert_eq!(crate::properties::get(&prj, &obj, "user.drive_power"), "300");
    // Without a view the display unit (kW) reads it; a unit of its own always wins.
    assert!(set_cell(&mut prj, &open, TableKind::Devices, "-Q1", n, "300", &ViewUnits::new()).unwrap());
    assert_eq!(crate::properties::get(&prj, &obj, "user.drive_power"), "300000");
    assert!(set_cell(&mut prj, &open, TableKind::Devices, "-Q1", n, "2 kW", &w).unwrap());
    // Fill reads the bare number in the column unit as well.
    let rows: Vec<Row> = rows_in(&prj, &nl, &open, TableKind::Devices, &w).into_iter().filter(|r| r.key == "-Q1").collect();
    let done = replace(&mut prj, &open, TableKind::Devices, &rows, n, "", "750", &w);
    assert_eq!((done.0, done.1), (1, vec![]));
    assert_eq!(crate::properties::get(&prj, &obj, "user.drive_power"), "750");
}

#[test]
fn csv_header_is_the_key_so_equal_names_do_not_collide() {
    use crate::properties::{self, DataType, Group, Object, ObjectClass, PropDef};
    let mut prj = with_power();
    let def = |key: &str| PropDef { key: key.into(), name: "Description".into(), class: ObjectClass::Device, group: Group::User, ty: DataType::Text, ..Default::default() };
    properties::define(&mut prj, def("user.note_a")).unwrap();
    properties::define(&mut prj, def("user.note_b")).unwrap();
    properties::set(&mut prj, &Object::Device("-K1".into()), "user.note_a", "a").unwrap();
    properties::set(&mut prj, &Object::Device("-K1".into()), "user.note_b", "b").unwrap();
    let (nl, open) = nets(&prj);
    let cell2 = |prj: &Project| rows(prj, &nl, &open, TableKind::Devices).into_iter().find(|r| r.key == "-K1").unwrap().cells[2].clone();
    let before = cell2(&prj);
    let n = TableKind::Devices.columns().len();
    assert_eq!(column_index(&prj, TableKind::Devices, "user.note_b"), Some(n + 2));
    assert_eq!(column_index(&prj, TableKind::Devices, "Description"), Some(2));
    let csv = to_csv(&prj, TableKind::Devices, &rows_in(&prj, &nl, &open, TableKind::Devices, &ViewUnits::new()));
    let (changed, problems) = apply_csv(&mut prj, &nl, &open, TableKind::Devices, &csv).unwrap();
    assert_eq!((changed, problems), (0, vec![]));
    let edited = csv.replace(";a;b", ";x;y");
    assert_eq!(apply_csv(&mut prj, &nl, &open, TableKind::Devices, &edited).unwrap().0, 2);
    assert_eq!(cell2(&prj), before);
    assert_eq!(properties::get(&prj, &Object::Device("-K1".into()), "user.note_a"), "x");
    assert_eq!(properties::get(&prj, &Object::Device("-K1".into()), "user.note_b"), "y");
}

#[test]
fn cable_rows_with_an_empty_or_shared_tag_have_no_property_cells() {
    let mut prj = with_power();
    for (id, tag) in [(901, "-W91"), (902, "-W92"), (903, "-W92"), (904, "")] {
        prj.cables.push(Cable { id, tag: tag.into(), ..Default::default() });
    }
    let (nl, open) = nets(&prj);
    let n = TableKind::Cables.columns().len();
    assert!(object_of(&prj, TableKind::Cables, "901").is_some());
    for id in ["902", "903", "904"] {
        assert!(object_of(&prj, TableKind::Cables, id).is_none(), "{id}");
        assert!(set_cell(&mut prj, &open, TableKind::Cables, id, n, "1 kW", &ViewUnits::new()).unwrap_err().contains("not found"));
    }
    let rows = rows_in(&prj, &nl, &open, TableKind::Cables, &ViewUnits::new());
    assert!(rows.iter().filter(|r| ["902", "903", "904"].contains(&r.key.as_str())).all(|r| r.cells[n].is_empty()));
    assert!(set_cell(&mut prj, &open, TableKind::Cables, "901", n, "1 kW", &ViewUnits::new()).unwrap());
}

#[test]
fn unchanged_property_value_is_not_a_change_even_on_a_released_page() {
    let mut prj = with_power();
    let (_, open) = nets(&prj);
    let n = TableKind::Devices.columns().len();
    for p in &mut prj.pages {
        p.locked = true;
    }
    assert!(!set_cell(&mut prj, &open, TableKind::Devices, "-K1", n, "5500 W", &ViewUnits::new()).unwrap());
    assert!(!set_cell(&mut prj, &open, TableKind::Devices, "-K1", n, "5.5 kW", &ViewUnits::new()).unwrap());
    assert!(set_cell(&mut prj, &open, TableKind::Devices, "-K1", n, "6 kW", &ViewUnits::new()).unwrap_err().contains("released"));
}

#[test]
fn filter_compares_a_defined_property_in_any_unit_by_key_or_name() {
    use crate::properties::{self, Object};
    let mut prj = with_power();
    properties::set(&mut prj, &Object::Device("-Q1".into()), "user.drive_power", "1800 W").unwrap();
    let (nl, open) = nets(&prj);
    let all = rows_in(&prj, &nl, &open, TableKind::Devices, &ViewUnits::new());
    let keys = |f: &str| filter_rows(&prj, TableKind::Devices, &all, f).unwrap().into_iter().map(|r| r.key.clone()).collect::<Vec<_>>();
    // 5.5 kW is 5500 W, 1800 W is 1.8 kW.
    assert_eq!(keys("user.drive_power > 2 kW"), ["-K1"]);
    assert_eq!(keys("user.drive_power < 2000 W"), ["-Q1"]);
    assert_eq!(keys("user.drive_power >= 1.8 kW").len(), 2);
    // The short name finds it too; a bare number is in the base unit (W).
    assert_eq!(keys("drive_power > 5000"), ["-K1"]);
    // Text filters stay as they were.
    assert_eq!(keys("-K1"), ["-K1"]);
    assert_eq!(keys("").len(), all.len());
}

#[test]
fn filter_refuses_an_unknown_property_and_a_wrong_unit() {
    let prj = with_power();
    let (nl, open) = nets(&prj);
    let all = rows_in(&prj, &nl, &open, TableKind::Devices, &ViewUnits::new());
    assert!(filter_rows(&prj, TableKind::Devices, &all, "no_such_property > 1").unwrap_err().contains("no_such_property"));
    assert!(filter_rows(&prj, TableKind::Devices, &all, "user.drive_power > 2 m").is_err());
    assert!(filter_rows(&prj, TableKind::Devices, &all, "user.drive_power >").unwrap().is_empty());
    // A name no definition has is refused whatever the rows are.
    assert!(filter_rows(&prj, TableKind::Devices, &[], "no_such_property > 1").is_err());
    assert!(filter_rows(&prj, TableKind::Pages, &[], "no_such_property > 1").is_err());
}

#[test]
fn text_filters_with_an_operator_character_stay_text() {
    let prj = with_power();
    let (nl, open) = nets(&prj);
    let row = |key: &str, cell: &str| Row { key: key.into(), cells: vec![cell.into()], target: None, locked: false };
    let rows = [row("1", "a=b"), row("2", "230V~"), row("3", "Q1!")];
    for kind in [TableKind::Connections, TableKind::Parts, TableKind::Terminals] {
        assert_eq!(filter_rows(&prj, kind, &rows, "a=b").unwrap().len(), 1, "{kind:?}");
        assert_eq!(filter_rows(&prj, kind, &rows, "230V~").unwrap().len(), 1);
        assert_eq!(filter_rows(&prj, kind, &rows, "Q1!").unwrap().len(), 1);
    }
    let all = rows_in(&prj, &nl, &open, TableKind::Devices, &ViewUnits::new());
    assert!(filter_rows(&prj, TableKind::Devices, &all, "230V~").unwrap().is_empty());
}

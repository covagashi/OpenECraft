use super::*;
use crate::builtin::testing::*;

#[test]
fn new_projects_start_with_the_iec_60204_preset() {
    let mut s = new_session();
    let v = run(&mut s, "list_potentials", json!({})).unwrap();
    let l2 = v["potentials"].as_array().unwrap().iter().find(|p| p["name"] == "L2").unwrap().clone();
    assert_eq!(l2["color"], "BK");
    assert_eq!(l2["kind"], "l");
    assert_eq!(v["wire_defaults"]["color"], "BU");
}

#[test]
fn potentials_are_set_renamed_and_deleted() {
    let mut s = new_session();
    let d = run(&mut s, "set_potential", json!({ "name": "+48V", "kind": "dc_plus", "color": "RD", "cross_section": "1 mm²" })).unwrap();
    assert_eq!((d["kind"].as_str(), d["color"].as_str()), (Some("dc_plus"), Some("RD")));
    assert!(run(&mut s, "set_potential", json!({ "name": "+48V", "kind": "hot" })).unwrap_err().contains("Unknown potential kind"));
    assert!(run(&mut s, "set_potential", json!({ "name": "+48V", "rename": "L1" })).unwrap_err().contains("already exists"));
    run(&mut s, "set_potential", json!({ "name": "+48V", "rename": "+48VDC" })).unwrap();
    assert!(s.project().unwrap().potential("+48VDC").is_some());
    run(&mut s, "delete_potential", json!({ "name": "+48VDC" })).unwrap();
    assert!(run(&mut s, "delete_potential", json!({ "name": "+48VDC" })).is_err());
}

#[test]
fn presets_and_defaults() {
    let mut s = new_session();
    run(&mut s, "load_potential_preset", json!({ "preset": "IEC 60445" })).unwrap();
    assert_eq!(s.project().unwrap().potential("L1").unwrap().color, "BN");
    assert!(run(&mut s, "load_potential_preset", json!({ "preset": "nec" })).is_err());
    let v = run(&mut s, "set_wire_defaults", json!({ "color": "", "cross_section": "1 mm²" })).unwrap();
    assert_eq!(v["wire_defaults"], json!({ "color": "", "cross_section": "1 mm²" }));
}

#[test]
fn wire_colors_are_switched_on_and_off() {
    let mut s = new_session();
    assert_eq!(run(&mut s, "list_potentials", json!({})).unwrap()["wire_colors"], false);
    assert_eq!(run(&mut s, "set_wire_colors", json!({ "enabled": true })).unwrap()["wire_colors"], true);
    assert!(s.project().unwrap().wire_colors);
    run(&mut s, "set_wire_colors", json!({ "enabled": false })).unwrap();
    assert!(!s.project().unwrap().wire_colors);
}

#[test]
fn pages_show_the_resulting_wire_properties() {
    let mut s = new_session();
    run(&mut s, "place_symbol", json!({ "page": "1", "symbol": "pot_n", "x": 100, "y": 96 })).unwrap();
    run(&mut s, "place_symbol", json!({ "page": "1", "symbol": "coil", "x": 100, "y": 120 })).unwrap();
    run(&mut s, "add_wire", json!({ "page": "1", "points": [[100, 100], [100, 116]] })).unwrap();
    let w = &run(&mut s, "get_page", json!({ "page": "1" })).unwrap()["wires"][0];
    assert_eq!(w["color"], "");
    assert_eq!(w["potential"], "N");
    assert_eq!(w["resulting_color"], "BU");
    assert_eq!(w["resulting_cross_section"], "2.5 mm²");
}

#[test]
fn a_wire_keeps_its_own_cross_section_beside_another_page_of_the_potential() {
    // Issue #825: L2 fed on two pages, 50 mm² on the wire of page 1, 6 mm² on page 2.
    let mut s = new_session();
    let prj = s.project_mut().unwrap();
    let id = prj.new_id();
    prj.pages.push(openecraft_core::model::Page::new(id, "2", "", openecraft_core::model::PageKind::Schematic));
    let mut ids = Vec::new();
    for (page, x) in [("1", 320), ("2", 120)] {
        run(&mut s, "place_symbol", json!({ "page": page, "symbol": "pot_l2", "x": x, "y": 40 })).unwrap();
        let added = run(&mut s, "add_wire", json!({ "page": page, "points": [[x, 44], [x, 100]] })).unwrap();
        ids.push(added["ids"][0].as_u64().unwrap());
    }
    run(&mut s, "update_wire", json!({ "page": "1", "id": ids[0], "cross_section": "50 mm2" })).unwrap();
    let w = |s: &mut Session, page: &str| run(s, "get_page", json!({ "page": page })).unwrap()["wires"][0].clone();
    assert_eq!(w(&mut s, "2")["resulting_cross_section"], "2.5 mm²", "the potential's, not page 1's");
    run(&mut s, "update_wire", json!({ "page": "2", "id": ids[1], "cross_section": "6 mm2" })).unwrap();
    let (w1, w2) = (w(&mut s, "1"), w(&mut s, "2"));
    assert_eq!((w1["potential"].as_str(), w1["resulting_cross_section"].as_str()), (Some("L2"), Some("50 mm2")));
    assert_eq!(w2["resulting_cross_section"], "6 mm2");
}

#[test]
fn colour_codes_of_the_project_are_accepted_wherever_a_wire_colour_is() {
    // Issue #889: light blue for the neutral, dark blue for DC control circuits.
    let mut s = new_session();
    assert!(run(&mut s, "set_potential", json!({ "name": "N", "color": "LBU" })).unwrap_err().starts_with("Unknown wire colour LBU (IEC 60757: BK"));
    assert!(run(&mut s, "set_wire_color_code", json!({ "code": "LBU" })).unwrap_err().contains("color"), "a new code needs its colour");
    assert!(run(&mut s, "set_wire_color_code", json!({ "code": "BU", "color": "#000000" })).unwrap_err().contains("IEC 60757"));
    assert!(run(&mut s, "set_wire_color_code", json!({ "code": "L-1", "color": "#000000" })).is_err());
    let c = run(&mut s, "set_wire_color_code", json!({ "code": "lbu", "name": "light blue", "color": "#78bef0" })).unwrap();
    assert_eq!(c, json!({ "code": "LBU", "name": "light blue", "color": "#78BEF0" }));
    run(&mut s, "set_wire_color_code", json!({ "code": "DBU", "name": "dark blue", "color": "142C8C" })).unwrap();
    assert_eq!(run(&mut s, "set_wire_color_code", json!({ "code": "DBU", "name": "navy" })).unwrap()["color"], "#142C8C", "a change keeps the colour");
    run(&mut s, "set_potential", json!({ "name": "N", "color": "LBU" })).unwrap();
    run(&mut s, "set_wire_defaults", json!({ "color": "DBU" })).unwrap();
    run(&mut s, "place_symbol", json!({ "page": "1", "symbol": "pot_n", "x": 100, "y": 96 })).unwrap();
    run(&mut s, "place_symbol", json!({ "page": "1", "symbol": "coil", "x": 100, "y": 120 })).unwrap();
    let added = run(&mut s, "add_wire", json!({ "page": "1", "points": [[100, 100], [100, 116]] })).unwrap();
    let id = added["ids"][0].clone();
    assert_eq!(run(&mut s, "get_page", json!({ "page": "1" })).unwrap()["wires"][0]["resulting_color"], "LBU");
    let e = run(&mut s, "update_wire", json!({ "page": "1", "id": id, "color": "MBU" })).unwrap_err();
    assert!(e.ends_with("; project: LBU, DBU)"), "{e}");
    assert_eq!(run(&mut s, "update_wire", json!({ "page": "1", "id": id, "color": "wh/lbu" })).unwrap()["color"], "wh/lbu");
    let codes = run(&mut s, "list_potentials", json!({})).unwrap()["color_codes"].clone();
    assert_eq!(codes, json!([{ "code": "LBU", "name": "light blue", "color": "#78BEF0" }, { "code": "DBU", "name": "navy", "color": "#142C8C" }]));
    // A code in use stays.
    assert!(run(&mut s, "delete_wire_color_code", json!({ "code": "LBU" })).unwrap_err().contains("used 2 times"));
    assert!(run(&mut s, "delete_wire_color_code", json!({ "code": "DBU" })).unwrap_err().contains("used 1 times"));
    assert!(run(&mut s, "delete_wire_color_code", json!({ "code": "XBU" })).is_err());
    run(&mut s, "set_wire_defaults", json!({ "color": "BU" })).unwrap();
    run(&mut s, "delete_wire_color_code", json!({ "code": "dbu" })).unwrap();
    assert_eq!(s.project().unwrap().wire_defaults.colors.len(), 1);
}

#[test]
fn the_potential_commands_make_typed_steps_that_undo() {
    use crate::builtin::step_testing::{setup, step};
    let (p, _) = setup();
    let s = new_session();
    let prj = s.project().unwrap().clone();
    let prj = step(&p, &prj, "set_potential", json!({ "name": "+48V", "kind": "dc_plus", "color": "RD" }), true, &[]);
    let prj = step(&p, &prj, "set_potential", json!({ "name": "+48V", "new_name": "+48VDC" }), true, &[]);
    let prj = step(&p, &prj, "set_wire_defaults", json!({ "color": "RD" }), true, &[]);
    let colors = !prj.wire_colors;
    let prj = step(&p, &prj, "set_wire_colors", json!({ "enabled": colors }), true, &[]);
    let prj = step(&p, &prj, "load_potential_preset", json!({ "preset": "iec60445" }), true, &[]);
    let prj = step(&p, &prj, "set_wire_color_code", json!({ "code": "LBU", "color": "#78BEF0" }), true, &[]);
    let prj = step(&p, &prj, "delete_wire_color_code", json!({ "code": "LBU" }), true, &[]);
    step(&p, &prj, "delete_potential", json!({ "name": "+48VDC" }), true, &[]);
}

#[test]
fn wires_crossed_by_a_cable_keep_their_resulting_properties() {
    let mut s = new_session();
    for (sym, x) in [("pot_l1", 40), ("pot_n", 56), ("pot_pe", 72), ("pot_l1", 200)] {
        run(&mut s, "place_symbol", json!({ "page": "1", "symbol": sym, "x": x, "y": 36 })).unwrap();
        run(&mut s, "add_wire", json!({ "page": "1", "points": [[x, 40], [x, 140]] })).unwrap();
    }
    run(&mut s, "add_cable_definition", json!({ "page": "1", "points": [[32, 100], [80, 100]], "cable": "-W1" })).unwrap();
    let page = run(&mut s, "get_page", json!({ "page": "1" })).unwrap();
    let wires = page["wires"].as_array().unwrap();
    let resulting: Vec<_> = wires.iter().map(|w| (w["cable"].as_str().unwrap(), w["resulting_color"].as_str().unwrap(), w["resulting_cross_section"].as_str().unwrap())).collect();
    // The cores take the colours of their potentials (the cable's cores are numbered)
    // and the cross-section of the new cable; the wire outside the cable keeps its own.
    assert_eq!(resulting, [("-W1", "BK", "1.5 mm²"), ("-W1", "BU", "1.5 mm²"), ("-W1", "GNYE", "1.5 mm²"), ("", "BK", "2.5 mm²")]);
}

/// Page 1 with two coils fed from N and two separate wires below them: (wire on the
/// potential, wire between the coils).
fn two_control_wires(s: &mut Session) -> (u64, u64) {
    run(s, "place_symbol", json!({ "page": "1", "symbol": "pot_n", "x": 100, "y": 36 })).unwrap();
    run(s, "place_symbol", json!({ "page": "1", "symbol": "coil", "x": 100, "y": 60 })).unwrap();
    run(s, "place_symbol", json!({ "page": "1", "symbol": "coil", "x": 100, "y": 100 })).unwrap();
    let a = run(s, "add_wire", json!({ "page": "1", "points": [[100, 40], [100, 56]] })).unwrap()["ids"][0].as_u64().unwrap();
    let b = run(s, "add_wire", json!({ "page": "1", "points": [[100, 64], [100, 96]] })).unwrap()["ids"][0].as_u64().unwrap();
    (a, b)
}

fn wire(s: &mut Session, id: u64) -> Value {
    let page = run(s, "get_page", json!({ "page": "1" })).unwrap();
    page["wires"].as_array().unwrap().iter().find(|w| w["id"] == id).unwrap().clone()
}

fn resulting(s: &mut Session, id: u64) -> (String, String) {
    let w = wire(s, id);
    (w["resulting_color"].as_str().unwrap().into(), w["resulting_cross_section"].as_str().unwrap().into())
}

#[test]
fn a_connection_class_sits_between_the_potential_and_the_definition_point() {
    let mut s = new_session();
    let (on_potential, between) = two_control_wires(&mut s);
    let potential = resulting(&mut s, on_potential);
    assert_eq!(resulting(&mut s, between), ("BU".into(), "0.75 mm²".into()), "the project default");
    run(&mut s, "set_connection_class", json!({ "name": "Safety", "color": "RD", "cross_section": "1 mm²", "wire_type": "H07V-K" })).unwrap();
    for id in [on_potential, between] {
        run(&mut s, "update_wire", json!({ "page": "1", "id": id, "class": "Safety" })).unwrap();
        assert_eq!(resulting(&mut s, id), ("RD".into(), "1 mm²".into()), "the class beats the potential and the default");
    }
    assert_eq!(wire(&mut s, between)["class"], "Safety");
    // A definition point's own value goes on the wires and beats the class.
    let v = run(&mut s, "add_connection_definition", json!({ "page": "1", "x": 100, "y": 80, "color": "OG" })).unwrap();
    assert_eq!(v["wires_changed"], 1);
    assert_eq!(resulting(&mut s, between), ("OG".into(), "1 mm²".into()));
    // Without the class the potential and the default take over again.
    run(&mut s, "update_wire", json!({ "page": "1", "id": on_potential, "class": "" })).unwrap();
    assert_eq!(resulting(&mut s, on_potential), potential);
    let prj = s.project().unwrap();
    let open = openecraft_core::netlist::Netlist::build(prj, false);
    let conns = openecraft_core::netlist::connections(prj, &openecraft_core::netlist::Netlist::build(prj, true), &open);
    assert!(conns.iter().any(|c| c.wire_type == "H07V-K" && c.color == "OG"), "the wire list takes the class's wire type: {conns:?}");
}

#[test]
fn a_class_edit_reaches_every_wire_of_the_class_and_overrides_stay() {
    let mut s = new_session();
    let (a, b) = two_control_wires(&mut s);
    run(&mut s, "set_connection_class", json!({ "name": "Control 24 V", "color": "BU", "cross_section": "0.75 mm²" })).unwrap();
    for id in [a, b] {
        run(&mut s, "update_wire", json!({ "page": "1", "id": id, "class": "Control 24 V" })).unwrap();
    }
    run(&mut s, "update_wire", json!({ "page": "1", "id": a, "cross_section": "2.5 mm²" })).unwrap();
    let v = run(&mut s, "set_connection_class", json!({ "name": "Control 24 V", "color": "WH", "cross_section": "1 mm²" })).unwrap();
    assert_eq!(v["wires"], 2);
    assert_eq!(resulting(&mut s, a), ("WH".into(), "2.5 mm²".into()), "the explicit cross-section wins");
    assert_eq!(resulting(&mut s, b), ("WH".into(), "1 mm²".into()));
    let list = run(&mut s, "list_connection_classes", json!({})).unwrap();
    assert_eq!(list["connection_classes"][0]["wires"], 2);
    // Two wires of one class stay two nets.
    let prj = s.project().unwrap();
    let open = openecraft_core::netlist::Netlist::build(prj, false);
    assert_ne!(open.wire_net[&a], open.wire_net[&b]);
    let nl = openecraft_core::netlist::Netlist::build(prj, true);
    assert_ne!(nl.wire_net[&a], nl.wire_net[&b]);
}

#[test]
fn a_renamed_class_keeps_its_wires_and_a_removed_one_releases_them() {
    let mut s = new_session();
    let (a, b) = two_control_wires(&mut s);
    run(&mut s, "set_connection_class", json!({ "name": "Safety", "color": "RD" })).unwrap();
    run(&mut s, "set_connection_class", json!({ "name": "Analog", "color": "WH" })).unwrap();
    assert!(run(&mut s, "update_wire", json!({ "page": "1", "id": a, "class": "Nope" })).unwrap_err().contains("No connection class"));
    run(&mut s, "update_wire", json!({ "page": "1", "id": a, "class": "Safety" })).unwrap();
    run(&mut s, "add_connection_definition", json!({ "page": "1", "x": 100, "y": 80, "class": "Safety" })).unwrap();
    assert_eq!(wire(&mut s, b)["class"], "Safety", "the definition point gives its wires the class");
    assert!(run(&mut s, "set_connection_class", json!({ "name": "Safety", "new_name": "Analog" })).unwrap_err().contains("already exists"));
    run(&mut s, "set_connection_class", json!({ "name": "Safety", "new_name": "Safety SIL2" })).unwrap();
    assert_eq!(wire(&mut s, a)["class"], "Safety SIL2");
    assert_eq!(s.project().unwrap().pages[0].conn_defs[0].class, "Safety SIL2");
    let v = run(&mut s, "remove_connection_class", json!({ "name": "Safety SIL2" })).unwrap();
    assert_eq!(v["wires_released"], 2);
    assert_eq!(v["connection_classes"].as_array().unwrap().len(), 1);
    assert_eq!(wire(&mut s, a)["class"], "");
    assert!(s.project().unwrap().pages[0].conn_defs[0].class.is_empty());
    assert_eq!(resulting(&mut s, b), ("BU".into(), "0.75 mm²".into()), "back to the project default");
    assert!(run(&mut s, "remove_connection_class", json!({ "name": "Safety SIL2" })).is_err());
}

#[test]
fn the_connection_class_commands_make_typed_steps_that_undo() {
    use crate::builtin::step_testing::step;
    let mut s = new_session();
    let (a, _) = two_control_wires(&mut s);
    run(&mut s, "set_connection_class", json!({ "name": "Safety", "color": "RD" })).unwrap();
    run(&mut s, "update_wire", json!({ "page": "1", "id": a, "class": "Safety" })).unwrap();
    let page = s.project().unwrap().pages[0].id;
    let p = &s.plugins;
    let prj = s.project().unwrap().clone();
    let prj = step(p, &prj, "set_connection_class", json!({ "name": "Safety", "color": "OG", "cross_section": "1 mm²" }), true, &[]);
    let prj = step(p, &prj, "set_connection_class", json!({ "name": "Safety", "new_name": "Safety SIL2" }), true, &[page]);
    step(p, &prj, "remove_connection_class", json!({ "name": "Safety SIL2" }), true, &[page]);
}

#[test]
fn a_class_on_released_pages_is_renamed_or_removed_only_in_the_next_revision() {
    use openecraft_core::engine::Origin;
    use openecraft_core::history::History;
    let mut s = new_session();
    let (a, _) = two_control_wires(&mut s);
    run(&mut s, "set_connection_class", json!({ "name": "Safety", "color": "RD" })).unwrap();
    run(&mut s, "set_connection_class", json!({ "name": "Unused", "color": "WH" })).unwrap();
    run(&mut s, "update_wire", json!({ "page": "1", "id": a, "class": "Safety" })).unwrap();
    openecraft_core::revision::create(s.project_mut().unwrap(), "A", "2026-12-01", "T. Tester", "First release", true);
    assert!(s.project().unwrap().pages[0].locked);
    let before = s.project().unwrap().clone();
    for (name, args) in [("set_connection_class", json!({ "name": "Safety", "new_name": "Safety SIL2" })), ("remove_connection_class", json!({ "name": "Safety" }))] {
        let e = run(&mut s, name, args).unwrap_err();
        assert!(e.contains("released pages 1") && e.contains("start_revision"), "{name}: {e}");
        assert_eq!(s.project().unwrap(), &before, "{name} changed nothing");
    }
    // A class no wire of a released page uses, and its values, change freely.
    run(&mut s, "set_connection_class", json!({ "name": "Safety", "color": "OG" })).unwrap();
    run(&mut s, "remove_connection_class", json!({ "name": "Unused" })).unwrap();
    // Yes: the next revision unlocks the page and the wire follows the class.
    let p = &s.plugins;
    let mut prj = s.project().unwrap().clone();
    let mut h = History::new(&prj);
    let args = json!({ "name": "Safety", "new_name": "Safety SIL2", "start_revision": true });
    p.run_txn(p.command("set_connection_class").unwrap(), &mut h, &mut prj, Origin::Mcp, true, args.as_object().unwrap()).unwrap();
    assert_eq!(prj.pages[0].wires.iter().find(|w| w.id == a).unwrap().class, "Safety SIL2");
    assert!(!prj.pages[0].locked);
}

#[test]
fn a_class_needs_a_name() {
    let mut s = new_session();
    run(&mut s, "set_connection_class", json!({ "name": "Safety" })).unwrap();
    assert_eq!(run(&mut s, "set_connection_class", json!({ "name": "Safety", "new_name": " " })).unwrap_err(), "A connection class needs a name");
}

#[test]
fn a_wire_type_set_on_a_wire_of_the_run_beats_the_class_of_another() {
    let mut s = new_session();
    run(&mut s, "place_symbol", json!({ "page": "1", "symbol": "coil", "x": 100, "y": 60 })).unwrap();
    run(&mut s, "place_symbol", json!({ "page": "1", "symbol": "coil", "x": 140, "y": 100 })).unwrap();
    // Not in line, so that the two wires stay two.
    let a = run(&mut s, "add_wire", json!({ "page": "1", "points": [[100, 64], [100, 80]] })).unwrap()["ids"][0].as_u64().unwrap();
    let b = run(&mut s, "add_wire", json!({ "page": "1", "points": [[100, 80], [140, 80], [140, 96]] })).unwrap()["ids"][0].as_u64().unwrap();
    run(&mut s, "set_connection_class", json!({ "name": "Safety", "wire_type": "H07V-K" })).unwrap();
    run(&mut s, "update_wire", json!({ "page": "1", "id": a, "class": "Safety" })).unwrap();
    let wire_types = |s: &Session| {
        let prj = s.project().unwrap();
        let open = openecraft_core::netlist::Netlist::build(prj, false);
        let conns = openecraft_core::netlist::connections(prj, &openecraft_core::netlist::Netlist::build(prj, true), &open);
        conns.iter().filter(|c| c.wires.iter().any(|w| w.1 == a)).map(|c| c.wire_type.clone()).collect::<Vec<_>>()
    };
    assert_eq!(wire_types(&s), ["H07V-K"], "the class's wire type");
    // As colour and cross-section: a value set on any wire of the run before a class.
    run(&mut s, "update_wire", json!({ "page": "1", "id": b, "wire_type": "LiYY" })).unwrap();
    assert_eq!(wire_types(&s), ["LiYY"]);
}

#[test]
fn the_connection_list_and_the_page_show_the_same_passed_potential() {
    let mut s = new_session();
    for (symbol, y, tag) in [("pot_l1", 96, ""), ("cb1", 120, "-F3"), ("coil", 144, "-K1")] {
        run(&mut s, "place_symbol", json!({ "page": "1", "symbol": symbol, "x": 100, "y": y, "tag": tag })).unwrap();
    }
    run(&mut s, "add_wire", json!({ "page": "1", "points": [[100, 100], [100, 116]] })).unwrap();
    let behind = run(&mut s, "add_wire", json!({ "page": "1", "points": [[100, 124], [100, 140]] })).unwrap()["ids"][0].clone();
    let page = run(&mut s, "get_page", json!({ "page": "1" })).unwrap();
    let wire = page["wires"].as_array().unwrap().iter().find(|w| w["id"] == behind).unwrap();
    let listed = run(&mut s, "list_connections", json!({})).unwrap();
    let c = listed.as_array().unwrap().iter().find(|c| c["wires"].as_array().unwrap().iter().any(|w| w["id"] == behind)).unwrap();
    assert_eq!((wire["potential"].as_str(), c["potential"].as_str()), (Some("L1"), Some("L1")));
}

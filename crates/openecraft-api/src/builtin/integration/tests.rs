use crate::builtin::testing::*;
use serde_json::json;

const NETLIST: &str = r#"(export (version "E")
  (design (source "io-board.kicad_sch") (tool "Eeschema 8.0.6"))
  (components
    (comp (ref "J1") (value "Conn_01x02") (footprint "TerminalBlock:TB_1x02") (libsource (lib "Connector") (part "Conn_01x02") (description "")))
    (comp (ref "R1") (value "10k") (footprint "Resistor_SMD:R_0603") (libsource (lib "Device") (part "R") (description "Resistor"))))
  (nets
    (net (code "1") (name "+24V") (node (ref "J1") (pin "1") (pintype "passive")) (node (ref "R1") (pin "1") (pintype "passive")))
    (net (code "2") (name "GND") (node (ref "J1") (pin "2") (pintype "passive")) (node (ref "R1") (pin "2") (pintype "passive")))))
"#;

const PCB: &str = "(kicad_pcb (version 20240108) (general (thickness 1.6)) (gr_rect (start 10 10) (end 60 40) (layer \"Edge.Cuts\")))";

const SYMBOLS: &str = r#"(kicad_symbol_lib (version 20231120) (generator "kicad_symbol_editor")
  (symbol "R" (in_bom yes) (on_board yes)
    (property "Reference" "R" (at 2.032 0 90) (effects (font (size 1.27 1.27))))
    (property "Value" "R" (at 0 0 90) (effects (font (size 1.27 1.27))))
    (symbol "R_0_1" (rectangle (start -1.016 -2.54) (end 1.016 2.54) (stroke (width 0.254) (type default)) (fill (type none))))
    (symbol "R_1_1"
      (pin passive line (at 0 3.81 270) (length 1.27) (name "~" (effects (font (size 1.27 1.27)))) (number "1" (effects (font (size 1.27 1.27)))))
      (pin passive line (at 0 -3.81 90) (length 1.27) (name "~" (effects (font (size 1.27 1.27)))) (number "2" (effects (font (size 1.27 1.27))))))))
"#;

#[test]
fn a_kicad_board_is_added_as_a_device() {
    let mut s = demo_session();
    let pages = s.project().unwrap().pages.len();
    let first = s.project().unwrap().pages[0].name.clone();
    let r = run(&mut s, "import_kicad_board", json!({ "netlist": NETLIST, "pcb": PCB, "tag": "-A50", "after": first })).unwrap();
    assert_eq!(r["connectors"], json!(["J1"]));
    assert_eq!(r["connection_points"], 2);
    assert!(r["tag"].as_str().unwrap().ends_with("-A50"));
    let prj = s.project().unwrap();
    assert_eq!(prj.pages.len(), pages + 1);
    // The page follows the one named.
    assert_eq!(r["pages"], json!([prj.pages[1].name]));
    let part = prj.parts.iter().find(|p| p.number == r["part"].as_str().unwrap()).unwrap();
    assert_eq!((part.width, part.height), (50.0, 30.0));
    // The components of the board are named instead.
    let r = run(&mut s, "import_kicad_board", json!({ "netlist": NETLIST, "connectors": "R" })).unwrap();
    assert_eq!(r["connectors"], json!(["R1"]));
    assert!(run(&mut s, "import_kicad_board", json!({ "netlist": "x" })).is_err());
    assert!(run(&mut s, "import_kicad_board", json!({ "netlist": NETLIST, "pcb": NETLIST })).is_err());
    assert!(run(&mut s, "import_kicad_board", json!({ "netlist": NETLIST, "after": "no such page" })).is_err());
}

#[test]
fn the_status_lists_page_links_by_page_and_older_links_apart() {
    use openecraft_integration::integration::DocLink;
    let mut s = new_session();
    let prj = s.project_mut().unwrap();
    let id = prj.new_id();
    let mut pg = openecraft_core::model::Page::new(id, &prj.pages[0].name.clone(), "", openecraft_core::model::PageKind::Schematic);
    pg.function = "A2".into();
    prj.pages.push(pg);
    let (first, name) = (prj.pages[0].id, prj.pages[0].name.clone());
    let doc = |n: &str| DocLink { number: n.into(), ..Default::default() };
    prj.integration.page_links.insert(first, doc("DOC-1"));
    prj.integration.page_links.insert(id, doc("DOC-2"));
    prj.integration.documents.insert(name.clone(), doc("OLD"));
    prj.integration.documents.insert("99".into(), doc("GONE"));
    let r = run(&mut s, "integration_status", json!({})).unwrap();
    assert_eq!(r["documents"], json!([
        {"page": name, "page_id": first, "number": "DOC-1", "revision": "", "state": ""},
        {"page": format!("=A2/{name}"), "page_id": id, "number": "DOC-2", "revision": "", "state": ""},
    ]));
    assert_eq!(r["unplaced_documents"], json!([
        {"name": name, "reason": "several_pages", "number": "OLD", "revision": "", "state": ""},
        {"name": "99", "reason": "no_page", "number": "GONE", "revision": "", "state": ""},
    ]));
}

#[test]
fn kicad_symbols_are_added_and_replaced() {
    let mut s = new_session();
    let r = run(&mut s, "import_kicad_symbols", json!({ "symbols": SYMBOLS, "library": "Device" })).unwrap();
    assert_eq!((r["added"].as_u64(), r["replaced"].as_u64()), (Some(1), Some(0)));
    let key = r["keys"][0].as_str().unwrap().to_string();
    let listed = run(&mut s, "list_symbols", json!({ "query": "kicad_device" })).unwrap();
    assert!(listed.to_string().contains(&key), "{listed}");
    let again = run(&mut s, "import_kicad_symbols", json!({ "symbols": SYMBOLS, "library": "Device" })).unwrap();
    assert_eq!((again["added"].as_u64(), again["replaced"].as_u64()), (Some(0), Some(1)));
    // It can be placed like any other symbol.
    let page = s.project().unwrap().pages[0].name.clone();
    run(&mut s, "place_symbol", json!({ "page": page, "symbol": key, "x": 100, "y": 100 })).unwrap();
    assert!(run(&mut s, "import_kicad_symbols", json!({ "symbols": NETLIST })).is_err());
}

#[test]
fn kicad_symbols_name_their_scale_and_the_line_styles_they_do_not_keep() {
    let mut s = new_session();
    let r = run(&mut s, "import_kicad_symbols", json!({ "symbols": SYMBOLS })).unwrap();
    assert_eq!((r["scale"].as_f64(), r["problems"].as_array().map(Vec::len)), (Some(3.1496), Some(0)), "{r}");
    let dotted = SYMBOLS.replace("(type default)", "(type dash_dot_dot)");
    let r = run(&mut s, "import_kicad_symbols", json!({ "symbols": dotted })).unwrap();
    let problems = r["problems"][0]["problems"].to_string();
    assert!(problems.contains("dash_dot_dot"), "{r}");
}

#[test]
fn an_integration_profile_is_a_typed_step_that_undoes() {
    use crate::builtin::step_testing::{setup, step};
    let (p, prj) = setup();
    let prj = step(&p, &prj, "set_integration_profile", json!({ "name": "SAP", "connector": "erp", "mapping": { "erp_number": "MATNR" } }), true, &[]);
    step(&p, &prj, "set_integration_profile", json!({ "name": "SAP", "remove": true }), true, &[]);
}

#[test]
fn the_kicad_imports_are_one_named_step_with_exact_undo_and_a_failure_changes_nothing() {
    use crate::builtin::step_testing::{refused, setup, step};
    let (p, prj) = setup();
    let board = step(&p, &prj, "import_kicad_board", json!({ "netlist": NETLIST, "pcb": PCB, "tag": "-A50" }), true, &[]);
    assert_eq!(board.pages.len(), prj.pages.len() + 1);
    let symbols = step(&p, &prj, "import_kicad_symbols", json!({ "symbols": SYMBOLS, "library": "Device" }), true, &[]);
    assert!(symbols.symbols.len() > prj.symbols.len());
    refused(&p, &prj, "import_kicad_board", json!({ "netlist": "x" }));
    refused(&p, &prj, "import_kicad_board", json!({ "netlist": NETLIST, "pcb": NETLIST }));
    refused(&p, &prj, "import_kicad_board", json!({ "netlist": NETLIST, "after": "no such page" }));
    refused(&p, &prj, "import_kicad_symbols", json!({ "symbols": NETLIST }));
}

#[test]
fn the_context_commands_of_the_area_are_typed() {
    let p = crate::Plugins::new(Vec::<String>::new());
    for name in ["import_kicad_board", "import_kicad_symbols", "list_foreign_keys", "set_foreign_key", "remove_foreign_key", "list_import_schemes", "set_import_scheme", "remove_import_scheme", "list_export_profiles", "set_export_profile", "remove_export_profile"] {
        assert!(crate::builtin::TYPED.contains(&name) && p.command(name).unwrap().ctx.is_some(), "{name}");
    }
}

#[test]
fn foreign_keys_are_typed_steps_that_undo() {
    use crate::builtin::step_testing::{setup, step};
    let (p, prj) = setup();
    let (a, b) = (prj.pages[0].id, prj.pages[1].id);
    let prj = step(&p, &prj, "set_foreign_key", json!({ "system": "eplan", "foreign": "P1", "object": a }), true, &[]);
    assert_eq!(prj.foreign_keys.object("eplan", "P1"), Some(a));
    // The key moves to another object; the object's own key of the system is replaced.
    let prj = step(&p, &prj, "set_foreign_key", json!({ "system": "eplan", "foreign": "P1", "object": b }), true, &[]);
    assert_eq!(prj.foreign_keys.foreign("eplan", b), Some("P1"));
    let prj = step(&p, &prj, "set_foreign_key", json!({ "system": "eplan", "foreign": "P2", "object": b }), true, &[]);
    assert_eq!((prj.foreign_keys.object("eplan", "P1"), prj.foreign_keys.object("eplan", "P2")), (None, Some(b)));
    let mut work = prj.clone();
    let list = p.command("list_foreign_keys").unwrap().clone();
    let keys = p.run(&list, &mut work, json!({ "system": "eplan" }).as_object().unwrap()).unwrap();
    assert_eq!(keys["keys"], json!([{ "system": "eplan", "foreign": "P2", "object": b }]));
    let set = p.command("set_foreign_key").unwrap().clone();
    assert!(p.run(&set, &mut work, json!({ "system": "eplan", "foreign": "P3", "object": 999_999_999 }).as_object().unwrap()).is_err(), "no such object");
    let prj = step(&p, &prj, "remove_foreign_key", json!({ "system": "eplan", "foreign": "P2" }), true, &[]);
    assert!(prj.foreign_keys.is_empty());
}

#[test]
fn import_schemes_are_typed_steps_that_undo() {
    use crate::builtin::step_testing::{setup, step};
    let (p, prj) = setup();
    let scheme = json!({ "name": "ERP", "system": "erp", "key": { "column": "Kennzeichen", "convert": "prefix:-" }, "fields": [{ "field": "part", "column": "Artikel" }], "missing": "mark" });
    let prj = step(&p, &prj, "set_import_scheme", json!({ "scheme": scheme }), true, &[]);
    let s = &prj.integration.import_schemes[0];
    assert_eq!((s.key.column.as_str(), s.fields[0].from.column.as_str()), ("Kennzeichen", "Artikel"));
    let mut work = prj.clone();
    let list = p.command("list_import_schemes").unwrap().clone();
    assert_eq!(p.run(&list, &mut work, json!({}).as_object().unwrap()).unwrap()["schemes"][0]["missing"], "mark");
    let set = p.command("set_import_scheme").unwrap().clone();
    for bad in [json!({ "name": "X" }), json!({ "name": "X", "key": { "column": "A", "convert": "reverse" } }), json!({ "name": "X", "key": { "column": "A" }, "fields": [{ "field": "colour", "column": "B" }] })] {
        assert!(p.run(&set, &mut work, json!({ "scheme": bad }).as_object().unwrap()).is_err(), "{bad}");
    }
    let prj = step(&p, &prj, "remove_import_scheme", json!({ "name": "ERP" }), true, &[]);
    assert!(prj.integration.import_schemes.is_empty());
}

#[test]
fn export_profiles_are_typed_steps_that_undo() {
    use crate::builtin::step_testing::{setup, step};
    let (p, prj) = setup();
    let profile = json!({ "name": "S7", "exporter": "plc_table", "options": { "x": " " }, "charset": { "extra": "_", "max_len": 8, "no_leading_digit": true } });
    let prj = step(&p, &prj, "set_export_profile", json!({ "profile": profile }), true, &[]);
    let pr = &prj.integration.export_profiles[0];
    assert_eq!((pr.exporter.as_str(), pr.options.len(), pr.charset.as_ref().and_then(|c| c.max_len)), ("plc_table", 0, Some(8)), "empty options are dropped");
    let mut work = prj.clone();
    let list = p.command("list_export_profiles").unwrap().clone();
    assert_eq!(p.run(&list, &mut work, json!({}).as_object().unwrap()).unwrap()["profiles"][0]["name"], "S7");
    let set = p.command("set_export_profile").unwrap().clone();
    for bad in [json!({ "name": "X" }), json!({ "exporter": "plc_table" }), json!({ "name": "X", "exporter": "plc_table", "charset": { "extra": "", "replacement": "-" } })] {
        assert!(p.run(&set, &mut work, json!({ "profile": bad }).as_object().unwrap()).is_err(), "{bad}");
    }
    let prj = step(&p, &prj, "remove_export_profile", json!({ "name": "S7" }), true, &[]);
    assert!(prj.integration.export_profiles.is_empty());
}

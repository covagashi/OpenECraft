use super::*;
use crate::testing::*;

#[test]
fn report_blocks_and_schemes() {
    let mut s = session();
    run(&mut s, "new_project", json!({ "demo": true })).unwrap();
    assert!(run(&mut s, "set_report_block", json!({ "name": "Strips" })).is_err(), "a new block needs a kind");
    let form = json!({ "rows": 2, "sort": [{ "column": "Core", "descending": true }] });
    run(&mut s, "set_report_scheme", json!({ "name": "Short", "kind": "cable_connections", "form": form })).unwrap();
    let schemes = run(&mut s, "list_report_schemes", json!({})).unwrap();
    assert_eq!(schemes[0]["form"]["rows"], 2);
    assert!(run(&mut s, "set_report_block", json!({ "name": "Cables", "kind": "cable_connections", "scheme": "Nope" })).is_err());
    let b = run(&mut s, "set_report_block", json!({ "name": "Cables", "kind": "cable_connections", "scheme": "Short", "function": "=A1" })).unwrap();
    assert_eq!((b["scheme"].as_str(), b["function"].as_str()), (Some("Short"), Some("A1")));
    let r = run(&mut s, "generate_report_blocks", json!({ "name": "Cables" })).unwrap();
    assert_eq!(r["pages"], 2, "four cores of -W1, two rows per page");
    let blocks = run(&mut s, "list_report_blocks", json!({})).unwrap();
    assert_eq!(blocks[0]["pages"].as_array().unwrap().len(), 2);
    run(&mut s, "set_report_block", json!({ "name": "Lineup", "kind": "terminal_lineup", "groups": "-X1" })).unwrap();
    assert_eq!(run(&mut s, "generate_report_blocks", json!({})).unwrap()["pages"], 3);
    run(&mut s, "remove_report_block", json!({ "name": "Lineup" })).unwrap();
    assert!(run(&mut s, "remove_report_block", json!({ "name": "Lineup" })).is_err());
}

#[test]
fn report_pages_are_output_into_another_project() {
    let dir = temp_dir("output-reports");
    let target = dir.join("plant.oec");
    let mut s = session();
    run(&mut s, "new_project", json!({})).unwrap();
    run(&mut s, "save_project", json!({ "path": target.to_str().unwrap() })).unwrap();
    run(&mut s, "new_project", json!({ "demo": true })).unwrap();
    run(&mut s, "set_report_block", json!({ "name": "Strips", "kind": "terminal_strip_overview", "per_group": false })).unwrap();
    run(&mut s, "generate_report_blocks", json!({})).unwrap();
    let path = target.to_str().unwrap();
    assert!(run(&mut s, "output_reports", json!({ "target": path, "block": "Other" })).is_err());
    let r = run(&mut s, "output_reports", json!({ "target": path, "block": "Strips" })).unwrap();
    assert_eq!(r["pages"], 1);
    let all = run(&mut s, "output_reports", json!({ "target": path })).unwrap();
    assert!(all["pages"].as_u64().unwrap() > 1);
    let prj = openecraft_core::model::Project::from_json(&std::fs::read_to_string(&target).unwrap()).unwrap();
    assert_eq!(prj.pages.len() as u64, 1 + all["pages"].as_u64().unwrap(), "replaced, not added");
}

#[test]
fn the_report_tools_are_named_steps() {
    let mut s = session();
    run(&mut s, "new_project", json!({ "demo": true })).unwrap();
    let form = json!({ "rows": 2 });
    one_step(&mut s, "set_report_scheme", json!({ "name": "Short", "kind": "cable_connections", "form": form }), "set_report_scheme");
    refused(&mut s, "set_report_scheme", json!({ "name": "Bad", "kind": "cable_connections", "form": { "rows": "many" } }));
    // A block that is rejected for its scheme is not left behind half made.
    refused(&mut s, "set_report_block", json!({ "name": "Cables", "kind": "cable_connections", "scheme": "Nope" }));
    refused(&mut s, "set_report_block", json!({ "name": "Cables" }));
    let b = one_step(&mut s, "set_report_block", json!({ "name": "Cables", "kind": "cable_connections", "scheme": "Short" }), "set_report_block");
    assert_eq!(b["scheme"], "Short");
    refused(&mut s, "generate_report_blocks", json!({ "name": "Nope" }));
    let r = one_step(&mut s, "generate_report_blocks", json!({ "name": "Cables" }), "generate_report_blocks");
    assert_eq!(r["pages"], 2);
}

/// The section of a report block: its pages are generated there, not in the last section
/// that has pages (#831).
#[test]
fn a_report_block_generates_its_pages_in_its_section() {
    let mut s = session();
    run(&mut s, "new_project", json!({ "demo": true })).unwrap();
    run(&mut s, "add_section", json!({ "number": "E" })).unwrap();
    run(&mut s, "set_page", json!({ "page": "1", "section": "E" })).unwrap();
    run(&mut s, "add_section", json!({ "number": "R" })).unwrap();
    assert!(run(&mut s, "set_report_block", json!({ "name": "Parts", "kind": "bill_of_materials", "section": "Q" })).is_err(), "no section Q");
    let b = run(&mut s, "set_report_block", json!({ "name": "Parts", "kind": "bill_of_materials", "per_group": false, "section": "R" })).unwrap();
    assert_eq!(b["section"], "R");
    run(&mut s, "generate_report_blocks", json!({ "name": "Parts" })).unwrap();
    let blocks = run(&mut s, "list_report_blocks", json!({})).unwrap();
    let pages = blocks[0]["pages"].as_array().unwrap();
    assert!(!pages.is_empty() && pages.iter().all(|p| p.as_str().unwrap().starts_with("R.")), "{pages:?}");
    // Empty: the section of the first page again.
    let b = run(&mut s, "set_report_block", json!({ "name": "Parts", "section": "" })).unwrap();
    assert_eq!(b["section"], "");
}

#[test]
fn a_bom_scheme_shows_part_data_and_warns_of_unknown_columns() {
    let mut s = session();
    run(&mut s, "new_project", json!({ "demo": true })).unwrap();
    // The steps of #845: the columns of a scheme with the identifier of the parts.
    let form = json!({ "columns": ["Artikelnummer", "identifier", "Bestellnummer", "Lieferant", "Lagerort"] });
    let set = run(&mut s, "set_report_scheme", json!({ "name": "ERP", "kind": "bill_of_materials", "form": form })).unwrap();
    assert_eq!(set["unknown_columns"], json!(["Lagerort"]));
    assert!(set["warnings"][0].as_str().unwrap().contains("Lagerort"));
    let bom = run(&mut s, "report", json!({ "kind": "bill_of_materials", "scheme": "ERP" })).unwrap();
    assert_eq!(bom["headers"], json!(["Part number", "Identifying letter", "Order number", "Supplier"]));
    assert_eq!(bom["unknown_columns"], json!(["Lagerort"]));
    // The bill of materials without a scheme keeps its own columns.
    let plain = run(&mut s, "report", json!({ "kind": "bill_of_materials" })).unwrap();
    assert!(!plain["headers"].as_array().unwrap().contains(&json!("Identifying letter")));
    let good = run(&mut s, "set_report_scheme", json!({ "name": "ERP", "kind": "bill_of_materials", "form": { "columns": ["Pos", "part.identifier"] } })).unwrap();
    assert!(good.get("warnings").is_none(), "{good}");
}

#[test]
fn a_bom_scheme_switches_the_sum_of_the_prices() {
    let mut s = session();
    run(&mut s, "new_project", json!({ "demo": true })).unwrap();
    let plain = run(&mut s, "report", json!({ "kind": "bill_of_materials" })).unwrap();
    let rows = plain["rows"].as_array().unwrap();
    let own = rows.last().unwrap()[9].clone();
    assert_eq!(rows.last().unwrap()[6], "Sum");
    // A scheme sums the prices in its total row, the report's own sum row gives way.
    run(&mut s, "set_report_scheme", json!({ "name": "Shop", "kind": "bill_of_materials", "form": { "totals": [] } })).unwrap();
    let shop = run(&mut s, "report", json!({ "kind": "bill_of_materials", "scheme": "Shop" })).unwrap();
    let last = shop["rows"].as_array().unwrap().last().unwrap().clone();
    assert_eq!((last[0].as_str(), &last[9]), (Some("Total"), &own));
    assert_eq!(shop["rows"].as_array().unwrap().len(), rows.len());
    // Issue #833: without the sum of the prices the parts list has no total row.
    run(&mut s, "set_report_scheme", json!({ "name": "Floor", "kind": "bill_of_materials", "form": { "hide_sums": true } })).unwrap();
    let schemes = run(&mut s, "list_report_schemes", json!({})).unwrap();
    assert!(schemes.as_array().unwrap().iter().any(|s| s["form"]["hide_sums"] == true));
    let floor = run(&mut s, "report", json!({ "kind": "bill_of_materials", "scheme": "Floor" })).unwrap();
    let floor = floor["rows"].as_array().unwrap();
    assert_eq!(floor.len(), rows.len() - 1);
    assert!(!floor.iter().any(|r| r[6] == "Sum" || r[0] == "Total"));
}

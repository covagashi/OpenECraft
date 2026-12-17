use super::*;
use crate::builtin::step_testing::{setup, step};

#[test]
fn removing_a_report_block_is_a_typed_step_that_undoes() {
    let (p, mut prj) = setup();
    prj.report_blocks.push(ReportBlock { name: "Lineup".into(), ..Default::default() });
    let after = step(&p, &prj, "remove_report_block", json!({ "name": "Lineup" }), true, &[]);
    assert!(after.report_blocks.is_empty());
    let mut p2 = prj.clone();
    assert!(p.run(p.command("remove_report_block").unwrap(), &mut p2, json!({ "name": "Nope" }).as_object().unwrap()).is_err());
}

/// The header keys of the device list of `prj`.
fn device_list_headers(prj: &Project) -> Vec<String> {
    let kind: openecraft_core::model::ReportId = openecraft_core::model::ReportKind::DeviceList.into();
    openecraft_analysis::builtin_analysis(prj).report(prj, kind).unwrap().header_keys().iter().map(|h| h.to_string()).collect()
}

#[test]
fn move_report_column_is_a_typed_step_of_the_report_form() {
    use openecraft_core::model::ReportKind;
    let (p, prj) = setup();
    let h = device_list_headers(&prj);
    let last = h.last().unwrap().clone();
    let moved = step(&p, &prj, "move_report_column", json!({ "kind": "device_list", "column": last, "before": h[0] }), true, &[]);
    let form = &moved.forms.reports[&ReportKind::DeviceList.into()];
    assert_eq!(form.columns[0], last);
    assert_eq!(form.columns.len(), h.len());
    // Back to the end: the header order again, so the form keeps no list (and no form).
    let back = step(&p, &moved, "move_report_column", json!({ "kind": "device_list", "column": last, "before": "" }), true, &[]);
    assert!(!back.forms.reports.contains_key(&ReportKind::DeviceList.into()));
}

#[test]
fn move_report_column_moves_in_a_named_scheme() {
    use openecraft_core::forms::{ReportForm, ReportScheme};
    use openecraft_core::model::ReportKind;
    let (p, mut prj) = setup();
    let h = device_list_headers(&prj);
    prj.forms.schemes.push(ReportScheme { name: "Workshop".into(), kind: ReportKind::DeviceList.into(), form: ReportForm { columns: vec![h[0].clone(), h[1].clone()], ..Default::default() } });
    let moved = step(&p, &prj, "move_report_column", json!({ "kind": "device_list", "scheme": "Workshop", "column": h[0] }), true, &[]);
    assert_eq!(moved.forms.schemes[0].form.columns, vec![h[1].clone(), h[0].clone()]);
    assert!(moved.forms.reports.is_empty());
}

#[test]
fn move_report_column_refuses_unknown_reports_schemes_and_columns() {
    let (p, prj) = setup();
    let h = device_list_headers(&prj);
    let refused = [
        (json!({ "kind": "nope", "column": h[0] }), "Unknown report: nope"),
        (json!({ "kind": "device_list", "scheme": "Nope", "column": h[0] }), "Unknown report scheme: Nope"),
        (json!({ "kind": "device_list", "column": "Colour" }), "Colour is not a column of the report"),
        (json!({ "kind": "device_list", "column": h[0], "before": "Colour" }), "Colour is not a column of the report"),
    ];
    for (args, error) in refused {
        let mut work = prj.clone();
        assert_eq!(p.run(p.command("move_report_column").unwrap(), &mut work, args.as_object().unwrap()).unwrap_err(), error, "{args}");
        assert_eq!(work, prj);
    }
}

/// The demo project with the report page K9 (a terminal diagram).
fn with_report_page() -> (crate::Plugins, Project) {
    use openecraft_core::model::{PageKind, ReportKind};
    let (p, mut prj) = setup();
    let at = prj.pages.len();
    openecraft_core::ops::add_page(&mut prj, PageKind::Report(ReportKind::TerminalDiagram.into()), at);
    prj.pages[at].name = "K9".into();
    (p, prj)
}

#[test]
fn the_report_page_commands_are_one_named_step_with_exact_undo() {
    use crate::builtin::step_testing::attempt;
    let (p, prj) = with_report_page();
    for name in ["set_report_page", "continue_report_page"] {
        assert!(p.command(name).unwrap().ctx.is_some(), "{name} has no context body");
    }
    let args = json!({ "page": "K9", "groups": "-X1", "hidden_columns": "Location, Function text", "tag_parts": "product", "graphic": "table", "colors": true, "direct": true });
    assert_eq!(attempt(&p, &prj, "set_report_page", args.clone()).2, 1);
    let set = step(&p, &prj, "set_report_page", args, true, &[]);
    let part = set.pages.iter().find(|pg| pg.name == "K9").unwrap().report.clone().unwrap();
    assert_eq!((part.groups.as_str(), part.view.hidden.len(), part.view.colors, part.view.potential), ("-X1", 2, true, false));
    // The page becomes a report block that follows the project: the block and its pages are one step.
    assert_eq!(attempt(&p, &set, "continue_report_page", json!({ "page": "K9" })).2, 1);
    let block = step(&p, &set, "continue_report_page", json!({ "page": "K9", "per_group": true }), true, &[]);
    assert_eq!(block.report_blocks.len(), 1);
    // The groups, the form and the pages of the block change together.
    let grouped = step(&p, &block, "set_report_page", json!({ "page": "K9", "per_group": false, "follow": false, "groups": "-X2" }), true, &[]);
    assert_eq!((grouped.report_blocks[0].per_group, grouped.report_blocks[0].auto, grouped.report_blocks[0].groups.as_str()), (false, false, "-X2"));
}

#[test]
fn a_failing_report_page_command_changes_nothing_and_makes_no_step() {
    use crate::builtin::step_testing::refused;
    let (p, prj) = with_report_page();
    assert!(refused(&p, &prj, "set_report_page", json!({ "page": "K9", "groups": "-X2", "hidden_columns": "Nope" })).contains("Nope"));
    assert!(refused(&p, &prj, "set_report_page", json!({ "page": "K9", "tree": true, "graphic": "maybe" })).contains("maybe"));
    assert!(refused(&p, &prj, "set_report_page", json!({ "page": "1", "tree": true })).contains("no report page"));
    assert!(refused(&p, &prj, "set_report_page", json!({ "page": "K9", "tree": true, "per_group": true })).contains("continue_report_page"));
    assert!(refused(&p, &prj, "set_report_page", json!({ "page": "No such page" })).contains("No such page"));
    assert!(refused(&p, &prj, "continue_report_page", json!({ "page": "1" })).contains("no report page"));
}

#[test]
fn the_context_commands_of_the_area_are_typed() {
    let p = crate::Plugins::new(Vec::<String>::new());
    for name in ["set_report_page", "continue_report_page", "list_report_tree", "update_report_level", "delete_report_level"] {
        assert!(crate::builtin::TYPED.contains(&name) && p.command(name).unwrap().ctx.is_some(), "{name}");
    }
}

#[test]
fn run_report_definition_lists_the_objects_a_definition_keeps_without_storing_it() {
    let (p, prj) = setup();
    let def = json!({ "root": "page", "filter": "page.symbols > 0", "columns": [{ "header": "Page", "format": "page.name" }] }).to_string();
    let mut after = prj.clone();
    let out = p.run(p.command("run_report_definition").unwrap(), &mut after, json!({ "definition": def }).as_object().unwrap()).unwrap();
    assert_eq!(out["headers"], json!(["Page"]));
    let names: Vec<&str> = out["rows"].as_array().unwrap().iter().map(|r| r[0].as_str().unwrap()).collect();
    let expected: Vec<&str> = prj.pages.iter().filter(|pg| !pg.symbols.is_empty()).map(|pg| pg.name.as_str()).collect();
    assert_eq!(names, expected);
    assert_eq!(after, prj);
    let def = json!({ "root": "page", "groups": ["page.type"], "columns": [{ "header": "Pages", "aggregate": "count" }], "total": true }).to_string();
    let out = p.run(p.command("run_report_definition").unwrap(), &mut after, json!({ "definition": def }).as_object().unwrap()).unwrap();
    assert_eq!(out["rows"].as_array().unwrap().last(), Some(&json!([prj.pages.len().to_string()])));
    let bad = json!({ "definition": "{\"root\": \"nothing\"}" });
    assert!(p.run(p.command("run_report_definition").unwrap(), &mut after, bad.as_object().unwrap()).is_err());
}

#[test]
fn run_report_definition_lists_the_nets_of_the_analysis() {
    let (p, prj) = setup();
    let def = json!({ "root": "net", "filter": "named", "columns": [{ "header": "Potential", "format": "name" }, { "header": "Pages", "format": "pages" }] }).to_string();
    let out = read_answer(&p, &prj, "run_report_definition", json!({ "definition": def }));
    let rows = out["rows"].as_array().unwrap();
    assert!(!rows.is_empty());
    assert!(rows.iter().all(|r| !r[0].as_str().unwrap().is_empty() && !r[1].as_str().unwrap().is_empty()), "{rows:?}");
}

#[test]
fn run_report_definition_lists_the_plc_channels_of_the_analysis() {
    let (p, prj) = setup();
    let def = json!({ "root": "plc_channel", "columns": [{ "header": "Address", "format": "address" }, { "header": "Type", "format": "plc.type" }] }).to_string();
    let out = read_answer(&p, &prj, "run_report_definition", json!({ "definition": def }));
    let rows = out["rows"].as_array().unwrap();
    assert!(!rows.is_empty());
    assert!(rows.iter().all(|r| ["DI", "DO", "AI", "AO", "IO"].contains(&r[1].as_str().unwrap())), "{rows:?}");
}

#[test]
fn run_report_definition_lists_the_hoses_and_the_tubing_of_the_analysis() {
    let (p, _) = setup();
    let prj = openecraft_core::sample::example("pneumatic_press").unwrap();
    let def = json!({ "root": "hose", "columns": [{ "header": "Hose no.", "format": "number" }, { "header": "Length", "format": "hose.length", "aggregate": "sum" }], "total": true }).to_string();
    let out = read_answer(&p, &prj, "run_report_definition", json!({ "definition": def }));
    let rows = out["rows"].as_array().unwrap();
    assert!(rows.len() > 1, "{rows:?}");
    assert!(rows[..rows.len() - 1].iter().all(|r| !r[0].as_str().unwrap().is_empty()), "{rows:?}");
    let def = json!({ "root": "tubing", "columns": [{ "header": "Pieces", "format": "pieces" }] }).to_string();
    let out = read_answer(&p, &prj, "run_report_definition", json!({ "definition": def }));
    let pieces: usize = out["rows"].as_array().unwrap().iter().map(|r| r[0].as_str().unwrap().parse::<usize>().unwrap()).sum();
    assert_eq!(pieces, rows.len() - 1, "every hose is a piece of tubing");
}

#[test]
fn run_report_definition_lists_the_pct_loops_of_the_analysis() {
    let (p, _) = setup();
    let prj = openecraft_core::sample::example("building_services").unwrap();
    let def = json!({ "root": "pct_loop", "columns": [{ "header": "Loop", "format": "loop.name" }, { "header": "Functions", "format": "functions" }] }).to_string();
    let out = read_answer(&p, &prj, "run_report_definition", json!({ "definition": def }));
    let rows = out["rows"].as_array().unwrap();
    assert!(!rows.is_empty(), "{rows:?}");
    assert!(rows.iter().all(|r| !r[0].as_str().unwrap().is_empty()), "{rows:?}");
    assert!(rows.iter().any(|r| r[1].as_str().unwrap().contains("TIC")), "{rows:?}");
}

#[test]
fn run_report_definition_lists_the_markers_of_the_analysis() {
    let (p, prj) = setup();
    let def = json!({ "root": "marker", "filter": "category_code = \"device\"", "columns": [{ "header": "Text", "format": "marker.text" }, { "header": "Count", "format": "count", "aggregate": "sum" }], "groups": ["category_code"] }).to_string();
    let out = read_answer(&p, &prj, "run_report_definition", json!({ "definition": def }));
    let rows = out["rows"].as_array().unwrap();
    assert_eq!(rows.len(), 1, "{rows:?}");
    assert!(rows[0][1].as_str().unwrap().parse::<u32>().unwrap() > 1, "{rows:?}");
}

#[test]
fn run_report_definition_lists_the_connections_of_the_analysis() {
    let (p, prj) = setup();
    let def = json!({ "root": "connection", "filter": "cable", "columns": [{ "header": "Key", "format": "connection.key" }, { "header": "Cable", "format": "cable" }] }).to_string();
    let out = read_answer(&p, &prj, "run_report_definition", json!({ "definition": def }));
    let rows = out["rows"].as_array().unwrap();
    assert!(!rows.is_empty(), "{rows:?}");
    assert!(rows.iter().all(|r| r[0].as_str().unwrap().contains('-') && !r[1].as_str().unwrap().is_empty()), "{rows:?}");
}

#[test]
fn run_report_definition_lists_the_reserve_cores_and_open_connection_points() {
    let (p, mut prj) = setup();
    // Terminal 3 without its wires is open, and its core a reserve.
    prj.pages[1].wires.retain(|w| w.a.x != 76.0 || w.a.y < 116.0);
    let run = |def: serde_json::Value| read_answer(&p, &prj, "run_report_definition", json!({ "definition": def.to_string() }))["rows"].as_array().unwrap().clone();
    let cores = run(json!({ "root": "cable_core", "columns": [{ "header": "Cable", "format": "cable_core.cable" }, { "header": "Core", "format": "core" }, { "header": "Reserve", "format": "reserve" }, { "header": "Source", "format": "source" }] }));
    assert!(!cores.is_empty() && cores.iter().all(|r| !r[0].as_str().unwrap().is_empty() && (r[2] == "true") == r[3].as_str().unwrap().is_empty()), "{cores:?}");
    assert!(cores.contains(&json!(["-W1", "GY", "true", ""])), "{cores:?}");
    let open = run(json!({ "root": "terminal", "filter": "if(terminal.target, \"\", \"open\")", "columns": [{ "header": "Strip", "format": "strip" }, { "header": "Terminal", "format": "terminal.terminal" }] }));
    let wired = run(json!({ "root": "terminal", "filter": "target", "columns": [{ "header": "Strip", "format": "strip" }, { "header": "Side", "format": "side" }] }));
    assert!(!wired.is_empty() && wired.iter().all(|r| ["External", "Internal"].contains(&r[1].as_str().unwrap())), "{wired:?}");
    assert_eq!(open, vec![json!(["-X1", "3"])]);
}

/// The demo project with terminal diagram blocks at =A1, =A1.P2, =A10 and =B1+CAB1, their pages
/// generated (one step, undone exactly).
fn blocks_at_levels() -> (crate::Plugins, Project) {
    use openecraft_core::model::ReportKind;
    let (p, mut prj) = setup();
    for (name, function, location) in [("A1", "A1", ""), ("A1.P2", "A1.P2", ""), ("A10", "A10", ""), ("B1", "B1", "CAB1")] {
        prj.report_blocks.push(ReportBlock { name: name.into(), kind: ReportKind::TerminalDiagram.into(), function: function.into(), location: location.into(), ..Default::default() });
    }
    let all = step(&p, &prj, "update_report_level", json!({}), true, &[]);
    for b in &all.report_blocks {
        assert!(!report_blocks::report_pages(&all, Some(&b.name)).is_empty(), "{} has no pages", b.name);
    }
    (p, all)
}

/// The pages of the block `name`.
fn pages_of(prj: &Project, name: &str) -> Vec<openecraft_core::model::Page> {
    report_blocks::report_pages(prj, Some(name)).into_iter().map(|i| prj.pages[i].clone()).collect()
}

#[test]
fn updating_a_level_generates_only_the_blocks_at_and_below_it() {
    let (p, prj) = blocks_at_levels();
    // The pages of all blocks but B1 gone: the update of =A1 brings back those of A1 and A1.P2 only.
    let mut stale = prj.clone();
    stale.pages.retain(|pg| pg.report.as_ref().is_none_or(|r| r.block == "B1" || r.block.is_empty()));
    let b1 = pages_of(&stale, "B1");
    let done = step(&p, &stale, "update_report_level", json!({ "function": "=A1" }), true, &[]);
    assert!(!pages_of(&done, "A1").is_empty() && !pages_of(&done, "A1.P2").is_empty());
    assert!(pages_of(&done, "A10").is_empty(), "=A10 is not below =A1");
    assert_eq!(pages_of(&done, "B1"), b1, "a block elsewhere keeps its pages");
    let r = read_answer(&p, &stale, "update_report_level", json!({ "function": "A1" }));
    let names: Vec<&str> = r["blocks"].as_array().unwrap().iter().map(|b| b["name"].as_str().unwrap()).collect();
    assert_eq!((r["level"].as_str(), names), (Some("=A1"), vec!["A1", "A1.P2"]));
    // A location narrows the level.
    let mut no_b1 = prj.clone();
    no_b1.pages.retain(|pg| pg.report.as_ref().is_none_or(|r| r.block != "B1"));
    let done = step(&p, &no_b1, "update_report_level", json!({ "function": "B1", "location": "+CAB1" }), true, &[]);
    assert!(!pages_of(&done, "B1").is_empty());
}

#[test]
fn updating_a_level_leaves_frozen_pages_alone() {
    let (p, mut prj) = blocks_at_levels();
    let frozen = frozen_page(&mut prj, "A1", "A1");
    let mut stale = prj.clone();
    stale.pages.retain(|pg| pg.report.as_ref().is_none_or(|r| r.block != "A1" || r.frozen.is_some()));
    let done = step(&p, &stale, "update_report_level", json!({ "function": "A1" }), true, &[]);
    assert_eq!(done.pages.iter().find(|pg| pg.id == frozen), prj.pages.iter().find(|pg| pg.id == frozen));
    assert_eq!(pages_of(&done, "A1").len(), pages_of(&prj, "A1").len());
}

#[test]
fn deleting_a_level_removes_its_blocks_with_their_pages() {
    let (p, mut prj) = blocks_at_levels();
    let frozen = frozen_page(&mut prj, "B1", "B1");
    let b1: Vec<u64> = pages_of(&prj, "B1").iter().filter(|pg| pg.report.as_ref().unwrap().frozen.is_none()).map(|pg| pg.id).collect();
    let done = step(&p, &prj, "delete_report_level", json!({ "function": "B1" }), true, &[]);
    assert!(done.report_blocks.iter().all(|b| b.name != "B1"));
    assert!(done.pages.iter().all(|pg| !b1.contains(&pg.id)), "the pages of B1 went");
    assert!(done.pages.iter().any(|pg| pg.id == frozen), "a frozen page stays");
    assert_eq!(done.report_blocks.len(), 3);
    // =A1 takes A1.P2 with it, not A10.
    let done = step(&p, &prj, "delete_report_level", json!({ "function": "A1" }), true, &[]);
    let left: Vec<&str> = done.report_blocks.iter().map(|b| b.name.as_str()).collect();
    assert_eq!(left, vec!["A10", "B1"]);
    assert!(pages_of(&done, "A1").is_empty() && pages_of(&done, "A1.P2").is_empty() && !pages_of(&done, "A10").is_empty());
}

#[test]
fn a_level_command_that_fails_changes_nothing() {
    use crate::builtin::step_testing::refused;
    let (p, mut prj) = blocks_at_levels();
    assert_eq!(refused(&p, &prj, "update_report_level", json!({ "function": "C9" })), "No report block at or below =C9");
    assert_eq!(refused(&p, &prj, "delete_report_level", json!({ "function": "B1", "location": "CAB2" })), "No report block at or below =B1+CAB2");
    let i = report_blocks::report_pages(&prj, Some("A1.P2"))[0];
    prj.pages[i].locked = true;
    assert!(refused(&p, &prj, "delete_report_level", json!({ "function": "A1" })).contains("locked"));
    let (p, empty) = setup();
    assert_eq!(refused(&p, &empty, "update_report_level", json!({})), "The project has no report blocks");
}

#[test]
fn the_report_tree_nests_the_levels_and_marks_frozen_pages() {
    use crate::builtin::step_testing::read;
    let (p, mut prj) = blocks_at_levels();
    frozen_page(&mut prj, "B1", "B1");
    frozen_page(&mut prj, "Elsewhere", "A10");
    let tree = read(&p, &prj, "list_report_tree", json!({})).unwrap();
    let designations = |v: &Value| v["children"].as_array().unwrap().iter().map(|c| c["designation"].as_str().unwrap().to_string()).collect::<Vec<_>>();
    assert_eq!(designations(&tree), vec!["=A1", "=A10", "=B1"]);
    let a1 = &tree["children"][0];
    assert_eq!((a1["blocks"][0]["name"].as_str(), designations(a1)), (Some("A1"), vec!["=A1.P2".to_string()]));
    let b1 = &tree["children"][2];
    assert!(b1["blocks"].as_array().unwrap().is_empty());
    assert_eq!(designations(b1), vec!["=B1+CAB1"]);
    let pages = b1["children"][0]["blocks"][0]["pages"].as_array().unwrap();
    assert!(pages.iter().any(|pg| pg["frozen"] == json!(true)) && pages.iter().any(|pg| pg["frozen"] == json!(false)));
    // A frozen page of a block this project does not have stands at the level of its page.
    assert_eq!(tree["children"][1]["frozen_pages"][0]["frozen"], json!(true));
    // A level shows its part of the tree only.
    let a = read(&p, &prj, "list_report_tree", json!({ "function": "A1" })).unwrap();
    assert_eq!(designations(&a), vec!["=A1"]);
}

/// The answer of `name` run once on a copy of `prj`.
fn read_answer(p: &crate::Plugins, prj: &Project, name: &str, args: Value) -> Value {
    crate::builtin::step_testing::attempt(p, prj, name, args).0.unwrap()
}

/// Adds a fixed report page output from another project, of the block `block` at the function
/// `function`; returns its id.
fn frozen_page(prj: &mut Project, block: &str, function: &str) -> u64 {
    use openecraft_core::model::{PageKind, ReportKind};
    use openecraft_core::report_blocks::{PageTable, ReportPart};
    let at = prj.pages.len();
    openecraft_core::ops::add_page(prj, PageKind::Report(ReportKind::TerminalDiagram.into()), at);
    let pg = &mut prj.pages[at];
    pg.function = function.into();
    pg.report = Some(ReportPart { block: block.into(), frozen: Some(PageTable { source: "Other".into(), ..Default::default() }), ..Default::default() });
    pg.id
}

/// A user-defined parts list: devices with a part, a row per part number with how many use it.
fn parts_by_number() -> Value {
    json!({
        "name": "parts_by_number",
        "title": "Parts by number",
        "root": "device",
        "filter": "device.parts != \"\"",
        "groups": ["device.parts"],
        "sorts": [{ "format": "device.parts" }],
        "columns": [{ "header": "Part", "format": "device.parts" }, { "header": "Qty", "format": "device.parts", "aggregate": "count" }],
        "total": true,
    })
}

#[test]
fn a_defined_report_is_stored_listed_by_every_front_end_and_placed_by_a_report_block() {
    use openecraft_core::model::ReportId;
    let (p, prj) = setup();
    let def = parts_by_number().to_string();
    let stored = step(&p, &prj, "define_report", json!({ "definition": def }), true, &[]);
    assert_eq!(stored.forms.report_defs.len(), 1);
    assert_eq!(read_answer(&p, &stored, "list_report_definitions", json!({}))[0]["name"], "parts_by_number");
    // The project's report is listed with the fixed ones and runs as its definition does.
    let reports = p.reports_of(&stored);
    let r = reports.iter().find(|r| r.name == "parts_by_number").expect("listed");
    assert_eq!(crate::params::text(&r.title), "Parts by number");
    assert!(p.reports_of(&prj).iter().all(|r| r.name != "parts_by_number"), "only in the project that defines it");
    let mut an = openecraft_core::analysis::Analysis::build(&stored);
    an.set_reports(reports.clone());
    let table = an.report(&stored, ReportId::new("parts_by_number")).expect("a table");
    let ran = read_answer(&p, &stored, "run_report_definition", json!({ "definition": def }));
    assert_eq!(json!(table.rows), ran["rows"]);
    assert!(table.rows.len() > 1 && table.sum_rows == 1, "{:?}", table.rows);
    let devices: usize = table.rows[..table.rows.len() - 1].iter().map(|r| r[1].parse::<usize>().unwrap()).sum();
    assert_eq!(table.rows.last().unwrap()[1], devices.to_string(), "the total counts every device of the rows");
    // A report block places it on report pages.
    let mut placed = stored.clone();
    placed.report_blocks.push(ReportBlock { name: "Parts".into(), kind: ReportId::new("parts_by_number"), ..Default::default() });
    let pages = report_blocks::generate_all_with(&mut placed, reports).unwrap();
    assert!(pages > 0);
    assert!(placed.pages.iter().any(|pg| pg.report.as_ref().is_some_and(|r| r.block == "Parts")));
}

#[test]
fn a_definition_that_a_report_block_or_page_uses_is_not_deleted() {
    use openecraft_core::model::{PageKind, ReportId};
    let (p, prj) = setup();
    let stored = step(&p, &prj, "define_report", json!({ "definition": parts_by_number().to_string() }), true, &[]);
    let id = ReportId::new("parts_by_number");
    let mut used = stored.clone();
    used.report_blocks.push(ReportBlock { name: "Parts".into(), kind: id, ..Default::default() });
    let page = used.new_id();
    used.pages.push(openecraft_core::model::Page::new(page, "S77", "Parts", PageKind::Report(id)));
    let delete = |prj: &Project| crate::builtin::step_testing::attempt(&p, prj, "delete_report", json!({ "name": "parts_by_number" })).0;
    let error = delete(&used).unwrap_err();
    assert!(error.contains("Parts") && error.contains("S77"), "{error}");
    assert!(delete(&stored).is_ok());
    // Nor does it get another name, which would leave the block and the page without it; a new title is no matter.
    let mut def = stored.forms.report_defs[0].clone();
    def.name = "parts".into();
    assert_eq!(store_definition(&mut used, "parts_by_number", def.clone()).unwrap_err(), error);
    store_definition(&mut stored.clone(), "parts_by_number", def.clone()).unwrap();
    (def.name, def.title) = ("parts_by_number".into(), "Other".into());
    store_definition(&mut used, "parts_by_number", def).unwrap();
    assert_eq!(used.forms.report_defs[0].title, "Other");
}

#[test]
fn a_definition_is_replaced_by_its_name_deleted_and_refused_when_it_cannot_run() {
    let (p, prj) = setup();
    let def = parts_by_number();
    let once = step(&p, &prj, "define_report", json!({ "definition": def.to_string() }), true, &[]);
    let mut renamed = def.clone();
    renamed["title"] = json!("Parts");
    let twice = step(&p, &once, "define_report", json!({ "definition": renamed.to_string() }), true, &[]);
    assert_eq!(twice.forms.report_defs.len(), 1);
    assert_eq!(twice.forms.report_defs[0].title, "Parts");
    let refused = |d: Value| crate::builtin::step_testing::attempt(&p, &once, "define_report", json!({ "definition": d.to_string() })).0.unwrap_err();
    let mut bad = def.clone();
    bad["filter"] = json!("device.parts &");
    refused(bad);
    let mut builtin = def.clone();
    builtin["name"] = json!("device_list");
    assert!(refused(builtin).contains("device_list"));
    let mut statistics = def.clone();
    statistics["name"] = json!("project_statistics");
    assert!(refused(statistics).contains("project_statistics"), "a report of another built-in plugin");
    let mut spaced = def.clone();
    spaced["name"] = json!("Parts List");
    refused(spaced);
    assert!(crate::builtin::step_testing::attempt(&p, &once, "define_report", json!({ "definition": "{" })).0.is_err());
    let gone = step(&p, &twice, "delete_report", json!({ "name": "parts_by_number" }), true, &[]);
    assert!(gone.forms.report_defs.is_empty());
    assert!(crate::builtin::step_testing::attempt(&p, &gone, "delete_report", json!({ "name": "parts_by_number" })).0.is_err());
}

/// A plugin with a code step that adds a row counting the rows of the table it gets.
struct Stepper;

impl crate::Plugin for Stepper {
    fn info(&self) -> crate::Info {
        crate::Info { id: "stepper".into(), name: crate::Text::Borrowed("Stepper"), version: "1".into(), description: crate::Text::Borrowed("") }
    }

    fn register(&self, reg: &mut crate::Registry) -> Result<(), String> {
        reg.report_step("count_rows", "Count rows", |_, _, mut t| {
            let n = t.rows.len();
            t.push(vec!["Rows".into(), n.to_string()], None);
            Ok(t)
        });
        Ok(())
    }
}

#[test]
fn a_code_step_of_a_plugin_changes_the_table_of_a_definition_everywhere_it_runs() {
    use openecraft_core::model::ReportId;
    let (mut p, prj) = setup();
    p.add(&Stepper, crate::Origin::BuiltIn).unwrap();
    let tool = crate::output::find("list_report_steps").unwrap();
    let listed = (tool.run)(&p, None, &crate::Args(&serde_json::Map::new()), &mut crate::output::NoFiles).unwrap();
    assert_eq!(listed, json!([{ "name": "count_rows", "title": "Count rows" }]));
    let mut def = parts_by_number();
    def["code"] = json!("count_rows");
    let stored = step(&p, &prj, "define_report", json!({ "definition": def.to_string() }), true, &[]);
    assert_eq!(stored.forms.report_defs[0].code, "count_rows");
    let plain = openecraft_analysis::report_def::run_alone(&stored, &stored.forms.report_defs[0]).unwrap();
    let mut an = openecraft_core::analysis::Analysis::build(&stored);
    an.set_reports(p.reports_of(&stored));
    let table = an.report(&stored, ReportId::new("parts_by_number")).expect("a table");
    assert_eq!(table.rows.len(), plain.rows.len() + 1);
    assert_eq!(table.rows.last().unwrap(), &vec!["Rows".to_string(), plain.rows.len().to_string()]);
    let r = p.report_of(&stored, "parts_by_number").unwrap();
    assert_eq!((r.run)(&stored, &an).unwrap().rows, table.rows);
    // Without the plugin, and in the analysis without plugins, the report names the missing step: never the table without it.
    let (bare, _) = setup();
    for reports in [bare.reports_of(&stored), openecraft_analysis::builtin_reports(&stored)] {
        let r = reports.iter().find(|r| r.name == "parts_by_number").expect("listed");
        let t = (r.run)(&stored, &an).unwrap();
        assert!(t.failed && t.rows.len() == 1 && t.rows[0][0].contains("count_rows"), "{:?}", t.rows);
    }
    let report = crate::output::find("report").unwrap();
    let asked = serde_json::Map::from_iter([("kind".to_string(), json!("parts_by_number"))]);
    let error = (report.run)(&bare, Some(&mut stored.clone()), &crate::Args(&asked), &mut crate::output::NoFiles).unwrap_err();
    assert!(error.contains("count_rows"), "{error}");
    def["code"] = json!("Not a name");
    assert!(crate::builtin::step_testing::attempt(&p, &prj, "define_report", json!({ "definition": def.to_string() })).0.is_err());
    // A command that generates report blocks without the plugins keeps the pages of such a block.
    let mut placed = stored.clone();
    placed.report_blocks.push(ReportBlock { name: "Parts".into(), kind: ReportId::new("parts_by_number"), ..Default::default() });
    let reports = p.reports_of(&placed);
    report_blocks::generate_all_with(&mut placed, reports).unwrap();
    let done = read_answer(&p, &placed, "update_report_level", json!({}));
    assert_eq!(done["skipped"], json!(["Parts"]), "{done}");
}

/// A plugin with a code step that declares it reads the printing area: it adds a row with the number of revisions.
struct Revisions;

impl crate::Plugin for Revisions {
    fn info(&self) -> crate::Info {
        crate::Info { id: "revisions".into(), name: crate::Text::Borrowed("Revisions"), version: "1".into(), description: crate::Text::Borrowed("") }
    }

    fn register(&self, reg: &mut crate::Registry) -> Result<(), String> {
        use openecraft_core::report_queries::Area;
        reg.report_step_reads("count_revisions", "Count revisions", &[Area::Printing], |rd, mut t| {
            let n = rd.view(&[Area::Printing]).revisions.len();
            t.push(vec!["Revisions".into(), n.to_string()], None);
            Ok(t)
        });
        Ok(())
    }
}

#[test]
fn a_definition_with_a_declared_step_is_kept_by_an_unrelated_edit_and_computed_again_by_a_read_one() {
    use openecraft_core::analysis::{Analysis, QueryDb};
    use openecraft_core::model::ReportId;
    let (mut p, prj) = setup();
    p.add(&Revisions, crate::Origin::BuiltIn).unwrap();
    p.add(&Stepper, crate::Origin::BuiltIn).unwrap();
    let tool = crate::output::find("list_report_steps").unwrap();
    let listed = (tool.run)(&p, None, &crate::Args(&serde_json::Map::new()), &mut crate::output::NoFiles).unwrap();
    assert_eq!(listed, json!([{ "name": "count_revisions", "title": "Count revisions", "reads": ["printing"] }, { "name": "count_rows", "title": "Count rows" }]));

    let mut declared = parts_by_number();
    declared["code"] = json!("count_revisions");
    let mut undeclared = parts_by_number();
    undeclared["name"] = json!("parts_counted");
    undeclared["code"] = json!("count_rows");
    let prj = step(&p, &prj, "define_report", json!({ "definition": declared.to_string() }), true, &[]);
    let mut prj = step(&p, &prj, "define_report", json!({ "definition": undeclared.to_string() }), true, &[]);
    let reports = p.reports_of(&prj);
    let of = |name: &str| reports.iter().find(|r| r.name == name).unwrap();
    assert!(of("parts_by_number").reads.is_some() && of("parts_by_number").areas.contains(&openecraft_core::report_queries::Area::Printing));
    assert!(of("parts_counted").reads.is_none() && of("parts_counted").key.is_none(), "an undeclared step keeps the definition reading everything");
    assert_eq!(p.reports_of(&prj).iter().map(|r| r.key).collect::<Vec<_>>(), reports.iter().map(|r| r.key).collect::<Vec<_>>());

    let analyse = |prj: &openecraft_core::model::Project, cache: &mut QueryDb| -> Analysis {
        let mut an = cache.analyse(prj);
        an.set_reports(p.reports_of(prj));
        an
    };
    let id = ReportId::new("parts_by_number");
    let mut cache = QueryDb::default();
    let first = analyse(&prj, &mut cache);
    let before = first.report(&prj, id).unwrap();
    assert_eq!(before.rows.last().unwrap(), &vec!["Revisions".to_string(), prj.revisions.len().to_string()]);
    assert_eq!(first.reports_computed(), 1);

    prj.report_blocks.push(Default::default());
    let an = analyse(&prj, &mut cache);
    assert!(std::sync::Arc::ptr_eq(&before, &an.report(&prj, id).unwrap()), "kept after an unrelated edit");
    assert_eq!(an.reports_computed(), 1);
    assert!(an.reports_undeclared().is_empty(), "{:?}", an.reports_undeclared());

    prj.revisions.push(Default::default());
    let an = analyse(&prj, &mut cache);
    let after = an.report(&prj, id).unwrap();
    assert_eq!(after.rows.last().unwrap(), &vec!["Revisions".to_string(), prj.revisions.len().to_string()], "computed again: the step reads the revisions");
    assert_eq!(an.reports_computed(), 2);
    assert!(an.reports_undeclared().is_empty(), "{:?}", an.reports_undeclared());
    assert_eq!(*after, (p.report_of(&prj, "parts_by_number").unwrap().run)(&prj, &an).unwrap(), "the same table as its run");
}

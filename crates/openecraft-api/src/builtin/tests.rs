use super::*;
use crate::{Args, Origin, Plugins};
use openecraft_core::sample::demo_project;
use serde_json::Map;

#[test]
fn a_title_block_taller_than_its_frame_keeps_is_reported_once() {
    let p = Plugins::new(Vec::<String>::new());
    let mut prj = openecraft_core::model::Project::default();
    let warned = |p: &Plugins, prj: &openecraft_core::model::Project| p.check(prj, &Analysis::build(prj)).into_iter().filter(|i| i.message().contains("keeps")).count();
    assert_eq!(warned(&p, &prj), 0);
    let run = |prj: &mut openecraft_core::model::Project, name: &str, args: serde_json::Value| p.run(p.command(name).unwrap(), prj, args.as_object().unwrap());
    run(&mut prj, "set_frame", serde_json::json!({ "name": "Low", "title_height": 16.0 })).unwrap();
    run(&mut prj, "set_default_frame", serde_json::json!({ "name": "Low" })).unwrap();
    prj.pages.push(openecraft_core::model::Page::new(99, "2", "", openecraft_core::model::PageKind::Schematic));
    // The standard title block is 32 mm high: one message for both pages.
    let issues: Vec<String> = p.check(&prj, &Analysis::build(&prj)).into_iter().map(|i| i.message()).filter(|m| m.contains("keeps")).collect();
    assert_eq!(issues.len(), 1, "{issues:?}");
    assert!(issues[0].contains("32 mm") && issues[0].contains("16 mm"));
    let list = run(&mut prj, "list_title_blocks", serde_json::json!({})).unwrap();
    assert_eq!(list["frame_title_heights"]["Low"].as_f64(), Some(16.0));
    assert_eq!(list["title_blocks"].as_array().unwrap().iter().find(|t| t["name"] == "Standard").unwrap()["height"].as_f64(), Some(32.0));
    // A one-row title block that fits the 16 mm is not reported.
    let row = serde_json::json!({ "items": [{ "type": "Line", "a": { "x": 0.0, "y": 16.0 }, "b": { "x": 400.0, "y": 16.0 }, "width": 0.35 }] });
    run(&mut prj, "set_title_block", serde_json::json!({ "name": "One row", "items": row })).unwrap();
    run(&mut prj, "set_frame", serde_json::json!({ "name": "Low", "title_block": "One row" })).unwrap();
    assert_eq!(warned(&p, &prj), 0);
}

#[test]
fn title_blocks_are_listed_created_chosen_and_deleted() {
    let p = Plugins::new(Vec::<String>::new());
    let mut prj = demo_project();
    let pages = prj.pages.len() as u64;
    let mut run = |name: &str, args: serde_json::Value| p.run(p.command(name).unwrap(), &mut prj, args.as_object().unwrap());
    let list = run("list_title_blocks", serde_json::json!({})).unwrap();
    assert_eq!(list["default"], "Standard");
    assert!(list["placeholders"].as_array().unwrap().iter().any(|v| v["placeholder"] == "{page.next}"));
    let standard = &list["title_blocks"][0];
    assert_eq!((standard["name"].as_str(), standard["builtin"].as_bool()), (Some("Standard"), Some(true)));

    assert!(run("set_title_block", serde_json::json!({ "name": "Compact", "items": { "items": [] } })).unwrap_err().contains("built-in"));
    assert!(run("set_title_block", serde_json::json!({ "name": "Mine", "based_on": "Nothing" })).unwrap_err().contains("No title block"));
    let items = serde_json::json!([
        { "type": "Text", "pos": { "x": 5.0, "y": 5.0 }, "text": "{project}", "size": 3.0, "anchor": "Left", "bold": true, "angle": 90.0 },
        { "type": "Image", "a": { "x": 300.0, "y": 2.0 }, "b": { "x": 390.0, "y": 28.0 } },
    ]);
    let t = run("set_title_block", serde_json::json!({ "name": "Mine", "items": { "items": items } })).unwrap();
    assert_eq!((t["builtin"].as_bool(), t["items"][1]["type"].as_str(), t["pages"].as_u64()), (Some(false), Some("Image"), Some(0)));
    assert!(run("set_title_block", serde_json::json!({ "name": "Mine", "items": { "items": [{ "type": "Circle" }] } })).unwrap_err().contains("Invalid"));
    // A copy of a built-in one keeps its elements.
    let copy = run("set_title_block", serde_json::json!({ "name": "Copy", "based_on": "Compact" })).unwrap();
    assert!(copy["items"].as_array().unwrap().len() > 5);

    run("set_page", serde_json::json!({ "page": "2", "title_block": "Copy" })).unwrap();
    assert!(run("set_page", serde_json::json!({ "page": "2", "title_block": "Nothing" })).unwrap_err().contains("No title block"));
    let d = run("set_default_title_block", serde_json::json!({ "name": "Mine" })).unwrap();
    assert_eq!(d["pages"].as_u64(), Some(pages - 1));
    let d = run("delete_title_block", serde_json::json!({ "name": "Copy" })).unwrap();
    assert_eq!(d["pages"], 1);
    assert!(run("delete_title_block", serde_json::json!({ "name": "Standard" })).is_err());
    run("set_default_title_block", serde_json::json!({ "name": "Standard" })).unwrap();
    assert_eq!(run("list_title_blocks", serde_json::json!({})).unwrap()["default"], "Standard");
    assert!(prj.forms.default_title_block.is_empty());
    assert!(prj.pages.iter().all(|pg| pg.title_block.is_empty()));
    assert!(matches!(&prj.forms.title_blocks[0].items[0], openecraft_core::forms::FormItem::Text { bold: true, angle: 90.0, .. }));
}

#[test]
fn title_blocks_are_read_from_dxf_drawings() {
    let p = Plugins::new(Vec::<String>::new());
    let mut prj = openecraft_core::model::Project::default();
    let mut run = |name: &str, args: serde_json::Value| p.run(p.command(name).unwrap(), &mut prj, args.as_object().unwrap());
    let content = "0\nSECTION\n2\nBLOCKS\n0\nBLOCK\n2\nSTRIP\n10\n0\n20\n0\n\
        0\nLINE\n10\n0\n20\n16\n11\n400\n21\n16\n\
        0\nATTDEF\n10\n50\n20\n4\n40\n3\n1\n-\n2\nJOBNO\n\
        0\nATTDEF\n10\n150\n20\n4\n40\n3\n1\n-\n2\nOTHER\n\
        0\nENDBLK\n0\nENDSEC\n0\nEOF\n";
    let args = serde_json::json!({ "name": "Company", "content": content, "block": "STRIP", "map": "JOBNO={project}", "area": "0,0,400,16" });
    let v = run("title_block_from_dxf", args.clone()).unwrap();
    assert_eq!((v["width"].as_f64(), v["height"].as_f64(), v["unmapped"].clone()), (Some(400.0), Some(16.0), serde_json::json!(["OTHER"])));
    // 16 mm high: at the bottom of the 32 mm title block area, its top line 16 mm down.
    assert_eq!(v["items"][0]["a"]["y"].as_f64(), Some(16.0));
    assert_eq!(v["items"][1]["text"], "{project}");
    // Through set_title_block: again it replaces the project's own, a built-in name is refused.
    run("title_block_from_dxf", args.clone()).unwrap();
    let mut standard = args.clone();
    standard["name"] = serde_json::json!("Standard");
    assert!(run("title_block_from_dxf", standard).unwrap_err().contains("built-in"));
    let mut missing = args;
    missing["block"] = serde_json::json!("NONE");
    assert!(run("title_block_from_dxf", missing).unwrap_err().contains("NONE"));
    assert_eq!(prj.forms.title_blocks.iter().filter(|t| t.name == "Company").count(), 1);
}

#[test]
fn the_cover_logo_is_placed_by_command() {
    let p = Plugins::new(Vec::<String>::new());
    let mut prj = demo_project();
    let mut run = |args: serde_json::Value| p.run(p.command("set_cover_logo").unwrap(), &mut prj, args.as_object().unwrap());
    let auto = run(serde_json::json!({})).unwrap();
    assert_eq!((auto["automatic"].as_bool(), auto["width"].as_f64()), (Some(true), Some(120.0)));
    let own = run(serde_json::json!({ "x": 20.0, "height": 30.0 })).unwrap();
    assert_eq!((own["automatic"].as_bool(), own["x"].as_f64(), own["y"].clone(), own["width"].as_f64(), own["height"].as_f64()), (Some(false), Some(20.0), auto["y"].clone(), Some(120.0), Some(30.0)));
    assert!(run(serde_json::json!({ "width": 0.0 })).is_err());
    assert_eq!(run(serde_json::json!({ "automatic": true })).unwrap()["automatic"], true);
    assert!(prj.info.cover_logo.is_none());
}

#[test]
fn stamp_and_title_blocks_by_page_type_and_frame() {
    let p = Plugins::new(Vec::<String>::new());
    let mut prj = demo_project();
    let mut run = |name: &str, args: serde_json::Value| p.run(p.command(name).unwrap(), &mut prj, args.as_object().unwrap());
    let s = run("set_stamp", serde_json::json!({})).unwrap();
    assert_eq!((s["draft"].as_str(), s["shown"].is_null()), (Some(""), true));
    let s = run("set_stamp", serde_json::json!({ "draft": "DRAFT", "released": "AS BUILT", "angle": 45.0, "color": "#FF8000" })).unwrap();
    assert_eq!((s["shown"].as_str(), s["angle"].as_f64(), s["color"].as_str()), (Some("DRAFT"), Some(45.0), Some("#FF8000")));
    assert!(run("set_stamp", serde_json::json!({ "color": "orange" })).unwrap_err().contains("#RRGGBB"));

    let t = run("set_default_title_block", serde_json::json!({ "name": "Compact", "page_type": "Report" })).unwrap();
    assert_eq!(t["page_type"], "report");
    assert!(run("set_default_title_block", serde_json::json!({ "name": "Compact", "page_type": "plan" })).unwrap_err().contains("Unknown page type"));
    assert_eq!(run("list_title_blocks", serde_json::json!({})).unwrap()["page_types"]["report"], "Compact");
    let f = run("set_frame", serde_json::json!({ "name": "Portrait", "based_on": "A4 portrait", "title_block": "None" })).unwrap();
    assert_eq!((f["title_block"].as_str(), f["title_height"].as_f64()), (Some("None"), Some(32.0)));
    assert!(run("set_frame", serde_json::json!({ "name": "Portrait", "title_block": "Nothing" })).unwrap_err().contains("No title block"));
    let low = run("set_frame", serde_json::json!({ "name": "Low", "title_height": 16.0 })).unwrap();
    assert_eq!(low["title_height"].as_f64(), Some(16.0));
    assert!(run("set_frame", serde_json::json!({ "name": "Low", "title_height": 120.0 })).is_err());
    run("set_page", serde_json::json!({ "page": "2", "frame": "Portrait" })).unwrap();
    let removed = run("set_default_title_block", serde_json::json!({ "name": "", "page_type": "report" })).unwrap();
    assert_eq!(removed["removed"], true);
    assert!(prj.forms.page_type_title_blocks.is_empty());
    let page = prj.pages.iter().position(|pg| pg.name == "2").unwrap();
    assert_eq!(openecraft_core::forms::title_block_name(&prj, page), "None");
    assert_eq!(prj.forms.stamp.color, [255, 128, 0]);
}

#[test]
fn a_page_gets_a_drawing_scale() {
    let p = Plugins::new(Vec::<String>::new());
    let mut prj = demo_project();
    let mut run = |name: &str, args: serde_json::Value| p.run(p.command(name).unwrap(), &mut prj, args.as_object().unwrap());
    assert_eq!(run("set_page", serde_json::json!({ "page": "2", "scale": 50.0 })).unwrap()["scale"], 50.0);
    assert!(run("set_page", serde_json::json!({ "page": "2", "scale": 0.0 })).is_err());
    assert_eq!(run("get_page", serde_json::json!({ "page": "2" })).unwrap()["scale"], 50.0);
    let page = prj.pages.iter().find(|pg| pg.name == "2").unwrap();
    assert_eq!(openecraft_core::graphics::scale_text(page.scale), "1 : 50");
}

#[test]
fn registered_frame_commands_round_trip_artwork_and_can_restore_generated_frames() {
    let plugins=Plugins::new(Vec::<String>::new());let mut project=Project::default();
    let artwork=serde_json::json!([{"Text":{"pos":{"x":10,"y":20},"text":"Company","size":3,"anchor":"Left"}}]);
    let args=serde_json::json!({"name":"Authored","artwork":{"items":artwork}});
    plugins.run(plugins.command("set_frame").unwrap(),&mut project,args.as_object().unwrap()).unwrap();
    let result=plugins.run(plugins.command("list_frames").unwrap(),&mut project,&Map::new()).unwrap();
    assert_eq!(result["frames"][0]["artwork"][0]["Text"]["text"],"Company");
    let reopened:Project=serde_json::from_str(&serde_json::to_string(&project).unwrap()).unwrap();
    assert_eq!(reopened.forms.frames[0].artwork,project.forms.frames[0].artwork);
    let args=serde_json::json!({"name":"Authored","artwork":{"items":[]}});
    plugins.run(plugins.command("set_frame").unwrap(),&mut project,args.as_object().unwrap()).unwrap();
    assert!(project.forms.frames[0].artwork.is_empty());
}

#[test]
fn registered_cable_rename_keeps_explicit_marker_and_shared_device_separate() {
    use openecraft_core::model::{Cable,ConnDef,SymbolInst};
    let p=Plugins::new(Vec::<String>::new());let mut prj=Project::default();
    prj.cables.push(Cable {id:10,tag:"-Shared".into(),..Default::default()});
    prj.pages[0].symbols=vec![SymbolInst {id:11,sym:"coil".into(),tag:"-Shared".into(),..Default::default()},
                            SymbolInst {id:12,sym:"coil".into(),tag:"-Shared".into(),..Default::default()}];
    prj.pages[0].conn_defs.push(ConnDef {id:13,cable:"-Shared".into(),core:"BN".into(),..Default::default()});
    for (command,args) in [("set_properties",serde_json::json!({"object":"function:11","values":{"function.cable":"-Shared"}})),
        ("table_set",serde_json::json!({"table":"cables","key":"10","column":"Cable","value":"-W20"}))] {
        p.run(p.command(command).unwrap(),&mut prj,args.as_object().unwrap()).unwrap();
    }
    assert_eq!(prj.pages[0].symbols[0].tag,"-W20");assert_eq!(prj.pages[0].symbols[0].values["function.cable"],"-W20");
    assert_eq!(prj.pages[0].symbols[1].tag,"-Shared");assert_eq!(prj.pages[0].conn_defs[0].cable,"-W20");
    let reopened:Project=serde_json::from_str(&serde_json::to_string(&prj).unwrap()).unwrap();
    assert_eq!(reopened.pages[0].symbols[0].values["function.cable"],"-W20");
    prj.cables.push(Cable {id:20,tag:"-W2".into(),..Default::default()});let before=prj.clone();
    for value in ["","-W2","without-prefix"] {
        let args=serde_json::json!({"table":"cables","key":"10","column":"Cable","value":value});
        assert!(p.run(p.command("table_set").unwrap(),&mut prj,args.as_object().unwrap()).is_err());assert_eq!(prj,before);
    }
}

#[test]
fn statistics_counts_the_demo_project() {
    let p = Plugins::new(Vec::<String>::new());
    let mut prj = demo_project();
    let out = p.run(p.command("project_statistics").unwrap(), &mut prj, &Map::new()).unwrap();
    assert_eq!(out["pages"], prj.pages.len());
    assert_eq!(out["errors"], 0);
    let table = (p.report("project_statistics").unwrap().run)(&prj, &openecraft_analysis::checked_analysis(&prj)).unwrap();
    assert_eq!(table.rows.len(), 8);
    let tags = (p.exporter("device_tags").unwrap().run)(&prj, &Analysis::build(&prj), &Args(&Map::new())).unwrap().text().unwrap();
    assert_eq!(tags.lines().count(), openecraft_core::structure::device_tags(&prj).len());
    assert!(p.exporter("pdf").is_some() && p.exporter("dwg").is_some_and(|e| e.binary), "built-in exports are offered");
    assert!(p.list().iter().any(|l| l.info.id == "statistics" && l.origin == Origin::BuiltIn));
}

#[test]
fn project_checks_are_a_built_in_plugin() {
    let p = Plugins::new(Vec::<String>::new());
    let prj = demo_project();
    let an = Analysis::build(&prj);
    assert!(an.issues.is_empty(), "build leaves the issues to the checks");
    let names: Vec<&str> = p.checks().map(|c| c.name.as_str()).collect();
    assert!(names.contains(&"devices") && names.contains(&"panel_layout"), "{names:?}");
    let issues = p.check(&prj, &an);
    assert!(issues.len() >= openecraft_analysis::checked_analysis(&prj).issues.len());
    assert!(p.list().iter().any(|l| l.info.id == "project_checks"));
}

#[test]
fn irregular_tags_are_a_check_of_the_plugins_that_follows_what_it_reads() {
    use openecraft_core::ext::CheckQueries;
    use openecraft_core::model::{harness::Harness, Cable};
    let p = Plugins::new(Vec::<String>::new());
    let mut prj = demo_project();
    prj.sync_device_ids();
    let found = |issues: Vec<openecraft_core::issue::Issue>| issues.into_iter().filter(|i| i.check == "irregular_tags").map(|i| i.message()).collect::<Vec<_>>();
    assert!(p.checks().any(|c| c.name == "irregular_tags"));
    assert!(found(p.check(&prj, &Analysis::build(&prj))).is_empty());
    prj.devices.insert("=A1=B2-K1".into(), Default::default());
    prj.cables.push(Cable { id: 7001, tag: "+L=F-W9".into(), ..Default::default() });
    prj.harnesses.push(Harness { id: 7002, tag: "=A1=B2-H1".into(), ..Default::default() });
    prj.sync_device_ids();
    let mut queries = CheckQueries::default();
    let issues = found(p.check_in(&mut queries, &prj, &Analysis::build(&prj)));
    assert_eq!(issues.len(), 3, "{issues:?}");
    assert_eq!(found(p.check(&prj, &Analysis::build(&prj))), issues, "the query gives what the function gives");
    // Only a cable tag changes: the query reads it.
    prj.cables.iter_mut().find(|c| c.id == 7001).unwrap().tag = "-W9".into();
    assert_eq!(found(p.check_in(&mut queries, &prj, &Analysis::build(&prj))).len(), 2);
    // Only a structure row changes: a tag that named a row now is regular or not as the rows say.
    let before = queries.recomputed();
    prj.structures.define(openecraft_core::model::structure::Aspect::Function, "ZZ", "Another");
    found(p.check_in(&mut queries, &prj, &Analysis::build(&prj)));
    assert!(queries.recomputed() > before, "a changed row recomputes");
}

#[test]
fn macro_boxes_are_listed() {
    let p = Plugins::new(Vec::<String>::new());
    let mut prj = demo_project();
    assert_eq!(p.run(p.command("list_macro_boxes").unwrap(), &mut prj, &Map::new()).unwrap(), serde_json::json!([]));
    let sel: std::collections::BTreeSet<u64> = [prj.pages[1].symbols[0].id].into();
    let m = openecraft_core::macros::from_selection(&prj.pages[1], &sel, "One");
    let values = [("NAME".to_string(), "X".to_string())].into();
    openecraft_core::macro_boxes::place(&mut prj, 1, &m, &values, openecraft_core::geom::p(200.0, 150.0));
    let list = p.run(p.command("list_macro_boxes").unwrap(), &mut prj, &Map::new()).unwrap();
    assert_eq!(list[0]["macro"], "One");
    assert_eq!(list[0]["items"], 1);
    assert_eq!(list[0]["values"]["NAME"], "X");
}

#[test]
fn a_failed_command_changes_nothing_and_old_parameter_names_work() {
    let p = Plugins::new(Vec::<String>::new());
    let mut prj = demo_project();
    let before = prj.clone();
    // set_potential checks the cross-section after creating the definition.
    let args = serde_json::json!({ "name": "+99V", "cross_section": "thick" });
    assert!(p.run(p.command("set_potential").unwrap(), &mut prj, args.as_object().unwrap()).is_err());
    assert_eq!(prj, before);
    // rename_device: tag / new_tag, also old / new.
    let args = serde_json::json!({ "old": "-S4", "new": "-S9" });
    assert_eq!(p.run(p.command("rename_device").unwrap(), &mut prj, args.as_object().unwrap()).unwrap()["new"], "-S9");
    let args = serde_json::json!({ "tag": "-S9", "new_tag": "-S4" });
    assert_eq!(p.run(p.command("rename_device").unwrap(), &mut prj, args.as_object().unwrap()).unwrap()["new"], "-S4");
    assert_eq!(renamed_param("replace_text", "with"), Some("replace"));
    assert_eq!(renamed_param("replace_text", "kinds"), None);
}

#[test]
fn accessories_are_listed_and_added() {
    let p = Plugins::new(Vec::<String>::new());
    let mut prj = demo_project();
    let mut run = |name: &str, args: serde_json::Value| p.run(p.command(name).unwrap(), &mut prj, args.as_object().unwrap());
    // The Hager signal contact fits two RCCBs of the bundled catalog.
    let cz = run("list_accessories", serde_json::json!({ "part": "HAG.CZ001" })).unwrap();
    assert_eq!((cz["accessory"].as_bool(), cz["mount"].as_str()), (Some(true), Some("left")));
    assert!(cz["fits"].as_array().unwrap().iter().any(|f| f["number"] == "HAG.CCA216D"));
    let cda = run("list_accessories", serde_json::json!({ "part": "HAG.CDA440D" })).unwrap();
    assert_eq!(cda["accessories"][0]["number"], "HAG.CZ001");
    // The contactor -K1 of the demo takes the auxiliary contact block it does not have yet.
    let k1 = run("list_accessories", serde_json::json!({ "tag": "-K1" })).unwrap();
    assert!(k1["accessories"].as_array().unwrap().iter().any(|a| a["accessory"]["number"] == "GEN.AUX-1NO1NC" && a["fits"] == "GEN.CT-9A-24DC"), "{k1}");
    let added = run("add_accessory", serde_json::json!({ "tag": "-K1", "part": "GEN.AUX-1NO1NC" })).unwrap();
    assert_eq!(added["fits"], "GEN.CT-9A-24DC");
    assert!(run("add_accessory", serde_json::json!({ "tag": "-K1", "part": "HAG.CZ001" })).unwrap_err().contains("fits none"));
    assert!(run("list_accessories", serde_json::json!({})).is_err());
    let devices = run("list_devices", serde_json::json!({})).unwrap();
    let k1 = devices.as_array().unwrap().iter().find(|d| d["tag"] == "-K1").unwrap();
    assert!(k1["parts"].as_array().unwrap().iter().any(|r| r["number"] == "GEN.AUX-1NO1NC" && r["accessory_of"] == "GEN.CT-9A-24DC"), "{k1}");
}

#[test]
fn values_out_of_range_are_refused_not_corrected() {
    let p = Plugins::new(Vec::<String>::new());
    let mut prj = demo_project();
    let mut run = |name: &str, args: serde_json::Value| p.run(p.command(name).unwrap(), &mut prj, args.as_object().unwrap());
    assert_eq!(run("set_frame", serde_json::json!({ "name": "Tiny", "columns": 0 })).unwrap_err(), "columns must be between 1 and 60");
    assert_eq!(run("set_wire_numbering", serde_json::json!({ "start": -5 })).unwrap_err(), "start must not be negative");
    assert_eq!(run("set_wire_numbering", serde_json::json!({ "step": 0 })).unwrap_err(), "step must be at least 1");
    assert!(run("set_wire_numbering", serde_json::json!({ "format": "{bogus}" })).unwrap_err().starts_with("Unknown placeholder {bogus}"));
    assert!(run("set_wire_numbering", serde_json::json!({ "format": "{page}.{n}" })).is_ok());
    assert!(run("renumber_devices", serde_json::json!({ "format": "{letter}{x}" })).is_err());
    assert!(run("renumber_pages", serde_json::json!({ "start": -5 })).is_err());
    assert!(run("renumber_pages", serde_json::json!({ "step": 0 })).is_err());
    assert!(run("set_terminal", serde_json::json!({ "strip": "-X1", "terminal": "1", "level": 99 })).is_err());
    assert!(run("add_enclosure", serde_json::json!({ "name": "+CAB9", "width": -5 })).is_err());
    assert!(run("add_room", serde_json::json!({ "name": "+R1", "width": 0 })).is_err());
    let room = run("add_room", serde_json::json!({ "name": "+R1", "width": 5000, "depth": 4000 })).unwrap();
    assert_eq!(room["name"], "+R1");
    assert_eq!(run("add_room", serde_json::json!({ "name": "+R1" })).unwrap_err(), "Room +R1 exists already");
    // A cabinet is placed in its room or not at all.
    let err = run("place_in_room", serde_json::json!({ "enclosure": "+CAB1", "room": "+R1", "x": 100000, "z": 0 })).unwrap_err();
    assert_eq!(err, "+CAB1 would stand outside the room +R1");
    assert!(run("place_in_room", serde_json::json!({ "enclosure": "+CAB1", "room": "+R1", "x": 100, "z": 100 })).is_ok());
}

#[test]
fn names_codes_and_identifiers_are_checked() {
    let p = Plugins::new(Vec::<String>::new());
    let mut prj = openecraft_core::sample::example("pump_station").unwrap();
    let mut run = |name: &str, args: serde_json::Value| p.run(p.command(name).unwrap(), &mut prj, args.as_object().unwrap());
    // Structure identifiers keep no blanks; renaming needs an identifier that exists.
    assert!(run("set_page", serde_json::json!({ "page": "2.1", "location": "has space" })).unwrap_err().contains("must not contain blanks"));
    assert!(run("define_structure", serde_json::json!({ "aspect": "location", "id": "BAD ID" })).is_err());
    assert_eq!(run("rename_structure", serde_json::json!({ "aspect": "location", "id": "NOSUCH", "new_id": "X" })).unwrap_err(), "No identifier +NOSUCH in the project");
    assert!(run("rename_structure", serde_json::json!({ "aspect": "location", "id": "CAB1", "new_id": "FLD" })).unwrap_err().contains("pass merge"));
    assert!(run("rename_structure", serde_json::json!({ "aspect": "location", "id": "CAB1", "new_id": "FLD", "merge": true })).is_ok());
    // Page names lose their blanks at the ends.
    assert_eq!(run("set_page", serde_json::json!({ "page": "2.1", "name": " 20 " })).unwrap()["name"], "20");
    // Check settings take what `check` and `list_checks` show.
    assert!(run("set_check", serde_json::json!({ "name": "devices", "enabled": false })).unwrap().get("note").is_none());
    assert!(run("set_check", serde_json::json!({ "name": "my_plugin_check", "enabled": false })).unwrap()["note"].is_string());
    assert!(run("set_check", serde_json::json!({ "name": "Not A Check", "enabled": false })).is_err());
    assert!(run("set_message_level", serde_json::json!({ "code": "bogus code", "level": "error" })).is_err());
    assert!(run("set_message_level", serde_json::json!({ "code": "devices.d5601b", "level": "error" })).is_ok());
    assert!(run("accept_message", serde_json::json!({ "fingerprint": "nosuch" })).is_err());
    assert!(run("accept_message", serde_json::json!({ "fingerprint": "devices.d5601b:45b990c0:2" })).is_ok());
    // Sections are numbered with letters and digits.
    for number in ["-1", "0", "a b"] {
        assert!(run("add_section", serde_json::json!({ "number": number })).is_err(), "{number}");
    }
    assert_eq!(run("add_section", serde_json::json!({ "number": "9" })).unwrap()["number"], "9");
    // Languages of ISO 639-1, the targets separated by commas or blanks.
    assert!(run("set_project_languages", serde_json::json!({ "source": "xx" })).is_err());
    let langs = run("set_project_languages", serde_json::json!({ "source": "en", "targets": "de, fr" })).unwrap();
    assert_eq!(langs["targets"].as_array().unwrap().len(), 2);
    // Potentials have known colours; conditions of rules are checked.
    assert!(run("set_potential", serde_json::json!({ "name": "L1", "color": "notacolor" })).is_err());
    assert_eq!(run("set_potential", serde_json::json!({ "name": "L1", "new_name": "L9" })).unwrap()["name"], "L9");
    run("set_option", serde_json::json!({ "name": "Opt", "choices": "a,b", "value": "a" })).unwrap();
    assert!(run("add_rule", serde_json::json!({ "macro": "M", "condition": "Opt == a" })).unwrap_err().contains("needs OPTION=value"));
    assert!(run("add_rule", serde_json::json!({ "macro": "M", "condition": "Nope=a" })).is_err());
    assert!(run("add_rule", serde_json::json!({ "macro": "M", "condition": "Opt=a" })).is_ok());
}

#[test]
fn structure_boxes_give_their_devices_a_structure() {
    let p = Plugins::new(Vec::<String>::new());
    let mut prj = openecraft_core::model::Project::default();
    prj.pages[0].function = "SYS".into();
    prj.pages[0].location = "CAB1".into();
    let mut run = |name: &str, args: serde_json::Value| p.run(p.command(name).unwrap(), &mut prj, args.as_object().unwrap());
    let coil = run("place_symbol", serde_json::json!({ "page": "1", "symbol": "coil", "x": 100, "y": 100 })).unwrap();
    assert_eq!(coil["tag"], "=SYS+CAB1-K1");
    let b = run("add_structure_box", serde_json::json!({ "page": "1", "x1": 160, "y1": 160, "x2": 80, "y2": 80, "location": "+FIELD", "description": "Field" })).unwrap();
    assert_eq!((b["identifiers"].as_str(), b["structure"].as_str()), (Some("+FIELD"), Some("=SYS+FIELD")));
    assert_eq!(b["from"], serde_json::json!([80.0, 80.0]));
    assert_eq!(b["devices"], serde_json::json!(["=SYS+FIELD-K1"]));
    // A new function in the box takes its structure.
    let other = run("place_symbol", serde_json::json!({ "page": "1", "symbol": "pb_no", "x": 120, "y": 120 })).unwrap();
    assert_eq!(other["tag"], "=SYS+FIELD-S1");
    // Made smaller: the device left outside goes back to the page structure.
    let id = b["id"].clone();
    let b = run("update_structure_box", serde_json::json!({ "page": "1", "id": id, "x2": 110, "y2": 110, "label": "bottom_right", "line": "solid" })).unwrap();
    assert_eq!(b["devices"], serde_json::json!(["=SYS+FIELD-K1"]));
    assert_eq!((b["label"].as_str(), b["line"].as_str()), (Some("bottom_right"), Some("solid")));
    assert_eq!(run("list_structure_boxes", serde_json::json!({})).unwrap().as_array().unwrap().len(), 1);
    assert!(run("add_structure_box", serde_json::json!({ "page": "1", "x1": 10, "y1": 10, "x2": 10, "y2": 50 })).unwrap_err().contains("width and a height"));
    assert!(run("update_structure_box", serde_json::json!({ "page": "1", "id": 999 })).is_err());
    assert!(run("update_structure_box", serde_json::json!({ "page": "1", "id": id, "label": "middle" })).is_err());
    assert!(run("update_structure_box", serde_json::json!({ "page": "1", "id": id, "location": "A B" })).is_err());
    let mut tags = prj.all_tags();
    tags.sort();
    assert_eq!(tags, vec!["=SYS+CAB1-S1".to_string(), "=SYS+FIELD-K1".to_string()]);
}

#[test]
fn commands_that_only_read_are_commands() {
    let p = Plugins::new(Vec::<String>::new());
    for name in READ {
        assert_eq!(p.command(name).map(|c| c.effect), Some(Effect::Read), "{name}");
    }
    assert_eq!(p.command("list_devices").map(|c| c.effect), Some(Effect::Read));
    for name in ["place_symbol", "delete_items", "panel_rules", "set_page"] {
        assert_eq!(p.command(name).map(|c| c.effect), Some(Effect::Change), "{name}");
    }
}

#[test]
fn commands_that_only_read_leave_the_project_as_it_is() {
    use crate::params::Kind;
    let p = Plugins::new(Vec::<String>::new());
    let demo = demo_project();
    let before = serde_json::to_value(&demo).unwrap();
    let mut ran = 0;
    for c in p.commands().filter(|c| c.effect == Effect::Read) {
        // Without arguments, and with a value for every parameter.
        let filled: Map<String, serde_json::Value> = c
            .params
            .iter()
            .map(|a| {
                let value = match a.kind {
                    Kind::Str => serde_json::json!("1"),
                    Kind::Int | Kind::Num => serde_json::json!(1),
                    Kind::Bool => serde_json::json!(true),
                    Kind::Ids => serde_json::json!([1]),
                    Kind::Points => serde_json::json!([[40, 40], [80, 80]]),
                    Kind::Object => serde_json::json!({}),
                    Kind::List => serde_json::json!([]),
                };
                (a.name.to_string(), value)
            })
            .collect();
        for args in [Map::new(), filled] {
            let mut prj = demo.clone();
            if p.run(c, &mut prj, &args).is_ok() {
                ran += 1;
                assert!(serde_json::to_value(&prj).unwrap() == before, "{} changes the project", c.name);
            }
        }
    }
    assert!(ran > 60, "{ran}");
}

#[test]
fn projects_of_other_programs_are_imported() {
    let p = Plugins::new(Vec::<String>::new());
    assert!(p.list().iter().any(|l| l.info.id == "project_imports"));
    let epr = p.importer_for("Haus.epr").unwrap();
    assert_eq!(epr.name, "epr");
    // The smallest file of the program: a project chunk and its end.
    let name = b"Garage";
    let mut payload = vec![0u8; 152];
    payload[..name.len()].copy_from_slice(name);
    let mut file = b"EP16\x99PRJ".to_vec();
    file.extend(152u16.to_le_bytes());
    file.extend((!152u16).to_le_bytes());
    file.extend(&payload);
    file.extend(payload.iter().map(|b| *b as i32).sum::<i32>().to_le_bytes());
    file.extend(b"\x99END");
    let none = serde_json::Map::new();
    let got = (epr.run)(&file, &crate::Args(&none)).unwrap();
    assert_eq!((got.project.info.name.as_str(), got.project.pages.len()), ("Garage", 1));
    assert!(got.left_out.is_empty(), "{:?}", got.left_out);
    assert!((epr.run)(b"{}", &crate::Args(&none)).is_err());
}

#[test]
fn report_pages_show_groups_columns_tags_and_continue() {
    let p = Plugins::new(Vec::<String>::new());
    let mut prj = demo_project();
    let run = |prj: &mut openecraft_core::model::Project, name: &str, args: serde_json::Value| p.run(p.command(name).unwrap(), prj, args.as_object().unwrap());
    let at = prj.pages.len();
    openecraft_core::ops::add_page(&mut prj, openecraft_core::model::PageKind::Report(openecraft_core::model::ReportKind::TerminalDiagram.into()), at);
    prj.pages[at].name = "K9".into();
    let v = run(&mut prj, "set_report_page", serde_json::json!({ "page": "K9", "groups": "-X1", "hidden_columns": "Location, Function text", "tag_parts": "product", "graphic": "table", "colors": true, "direct": true })).unwrap();
    assert_eq!(v["groups"], "-X1");
    assert_eq!((v["colors"].as_bool(), v["direct"].as_bool()), (Some(true), Some(true)));
    assert_eq!(v["hidden_columns"], serde_json::json!(["Location", "Function text"]));
    assert_eq!(v["tag_parts"], serde_json::json!(["product"]));
    assert_eq!(v["graphic"], false);
    // All or nothing: an unknown column changes nothing.
    assert!(run(&mut prj, "set_report_page", serde_json::json!({ "page": "K9", "groups": "-X2", "hidden_columns": "Nope" })).unwrap_err().contains("Nope"));
    let i = prj.pages.iter().position(|pg| pg.name == "K9").unwrap();
    assert_eq!(prj.pages[i].report.as_ref().unwrap().groups, "-X1");
    assert!(run(&mut prj, "set_report_page", serde_json::json!({ "page": "1", "tree": true })).unwrap_err().contains("no report page"));
    assert!(run(&mut prj, "set_report_page", serde_json::json!({ "page": "K9", "graphic": "maybe" })).is_err());
    let b = run(&mut prj, "continue_report_page", serde_json::json!({ "page": "K9" })).unwrap();
    assert_eq!((b["name"].as_str(), b["auto"].as_bool(), b["groups"].as_str()), (Some("K9"), Some(true), Some("-X1")));
    assert_eq!(b["pages"][0], "K9");
    let i = prj.pages.iter().position(|pg| pg.name == "K9").unwrap();
    assert_eq!(prj.pages[i].report.as_ref().unwrap().view.hidden.len(), 2, "the pages keep the view");
    // Every strip on pages of its own, and back; per_group needs a block page.
    let v = run(&mut prj, "set_report_page", serde_json::json!({ "page": "K9", "per_group": true, "follow": true })).unwrap();
    assert_eq!((v["per_group"].as_bool(), v["follow"].as_bool()), (Some(true), Some(true)));
    let v = run(&mut prj, "set_report_page", serde_json::json!({ "page": "K9", "per_group": false })).unwrap();
    assert_eq!(v["per_group"].as_bool(), Some(false));
    assert!(run(&mut prj, "set_report_page", serde_json::json!({ "page": "1", "per_group": true })).is_err());
    // The groups of a block page are the block's, kept by the next generate.
    run(&mut prj, "set_report_page", serde_json::json!({ "page": "K9", "groups": "-X2" })).unwrap();
    assert_eq!(prj.report_blocks.iter().find(|b| b.name == "K9").unwrap().groups, "-X2");
    let reports = openecraft_analysis::builtin_reports(&prj);
    openecraft_core::report_blocks::generate_all_with(&mut prj, reports).unwrap();
    let i = prj.pages.iter().position(|pg| pg.name == "K9").unwrap();
    assert_eq!(prj.pages[i].report.as_ref().unwrap().groups, "-X2");
    // A report of a plugin: its columns are not known here, their names are kept.
    let at = prj.pages.len();
    openecraft_core::ops::add_page(&mut prj, openecraft_core::model::PageKind::Report(openecraft_core::model::ReportId::new("plugin_report")), at);
    prj.pages[at].name = "P1".into();
    let v = run(&mut prj, "set_report_page", serde_json::json!({ "page": "P1", "hidden_columns": "Weight" })).unwrap();
    assert_eq!(v["hidden_columns"], serde_json::json!(["Weight"]));
}

#[test]
fn mounting_pages_show_one_face_alone_and_back_all() {
    use crate::builtin::testing::*;
    use openecraft_core::model::PageKind;
    use openecraft_core::panel::Face;
    let mut s = with_project(demo_project());
    let id = s.project().unwrap().layout.enclosures[0].id;
    let pid = s.project_mut().unwrap().new_id();
    s.project_mut().unwrap().pages.push(openecraft_core::model::Page::new(pid, "ML1", "", PageKind::Mounting(id)));
    run(&mut s, "set_page", serde_json::json!({ "page": "ML1", "mounting_face": "door" })).unwrap();
    let face = |s: &Session| s.project().unwrap().pages.iter().find(|p| p.name == "ML1").unwrap().mounting_face;
    assert_eq!(face(&s), Some(Face::Door));
    assert_eq!(run(&mut s, "get_page", serde_json::json!({ "page": "ML1" })).unwrap()["mounting_face"], "door");
    assert!(run(&mut s, "set_page", serde_json::json!({ "page": "ML1", "mounting_face": "sideways" })).is_err());
    let first = s.project().unwrap().pages[0].name.clone();
    assert!(run(&mut s, "set_page", serde_json::json!({ "page": first, "mounting_face": "door" })).is_err(), "no mounting layout");
    run(&mut s, "set_page", serde_json::json!({ "page": "ML1", "mounting_face": "all" })).unwrap();
    assert_eq!(face(&s), None);
}

#[test]
fn model_view_pages_take_view_section_explosion_and_dimensions() {
    use crate::builtin::testing::*;
    use openecraft_core::model::{Axis3, PageKind, ViewDir};
    let mut s = with_project(demo_project());
    let id = s.project().unwrap().layout.enclosures[0].id;
    let pid = s.project_mut().unwrap().new_id();
    s.project_mut().unwrap().pages.push(openecraft_core::model::Page::new(pid, "MV1", "", PageKind::Model(id)));
    run(&mut s, "set_page", serde_json::json!({ "page": "MV1", "view": "top", "section_axis": "y", "section_at": 300, "explode": 0.5, "explode_axis": "z", "dimension": "0,0,0,100,0,0" })).unwrap();
    let m = s.project().unwrap().pages.iter().find(|p| p.name == "MV1").unwrap().model.clone();
    assert_eq!((m.dir, m.explode, m.explode_axis, m.dimensions.len()), (ViewDir::Top, 0.5, Axis3::Z, 1));
    assert_eq!(m.section.map(|p| (p.axis, p.at)), Some((Axis3::Y, 300.0)));
    let v = run(&mut s, "get_page", serde_json::json!({ "page": "MV1" })).unwrap();
    assert_eq!(v["model"]["dir"], "top");
    assert_eq!(v["model"]["section"], serde_json::json!({ "axis": "y", "at": 300.0, "flip": false }));
    assert_eq!((v["model"]["explode"].as_f64(), v["model"]["explode_axis"].as_str(), v["model"]["dimensions"].as_array().map(Vec::len)), (Some(0.5), Some("z"), Some(1)));
    run(&mut s, "set_page", serde_json::json!({ "page": "MV1", "section_axis": "none", "dimension": "none" })).unwrap();
    let m = &s.project().unwrap().pages.iter().find(|p| p.name == "MV1").unwrap().model;
    assert!(m.section.is_none() && m.dimensions.is_empty());
    // A new section starts in the middle of the enclosure, not at its edge.
    run(&mut s, "set_page", serde_json::json!({ "page": "MV1", "section_axis": "z" })).unwrap();
    let e = &s.project().unwrap().layout.enclosures[0];
    let depth = e.depth;
    let m = &s.project().unwrap().pages.iter().find(|p| p.name == "MV1").unwrap().model;
    assert_eq!(m.section.map(|p| (p.axis, p.at)), Some((Axis3::Z, depth / 2.0)));
    // A wrong value leaves the page as it was; other pages are no model views.
    assert!(run(&mut s, "set_page", serde_json::json!({ "page": "MV1", "view": "sideways", "explode": 2 })).is_err());
    assert_eq!(s.project().unwrap().pages.iter().find(|p| p.name == "MV1").unwrap().model.explode, 0.5);
    assert!(run(&mut s, "set_page", serde_json::json!({ "page": "MV1", "dimension": "1,2,3" })).is_err());
    assert!(run(&mut s, "set_page", serde_json::json!({ "page": "1", "view": "top" })).is_err());
}

#[test]
fn model_view_pages_take_further_views_with_doors_dimensions_and_places() {
    use crate::builtin::testing::*;
    use openecraft_core::model::{PageKind, ViewDir, ViewPlace};
    let mut s = with_project(demo_project());
    let id = s.project().unwrap().layout.enclosures[0].id;
    let pid = s.project_mut().unwrap().new_id();
    s.project_mut().unwrap().pages.push(openecraft_core::model::Page::new(pid, "MV1", "", PageKind::Model(id)));
    let model = |s: &Session| s.project().unwrap().pages.iter().find(|p| p.name == "MV1").unwrap().model.clone();
    run(&mut s, "set_page", serde_json::json!({ "page": "MV1", "view": "back", "lineup": true })).unwrap();
    let v = run(&mut s, "set_model_view", serde_json::json!({ "page": "MV1", "view": 1, "overall_dimensions": true, "doors": true })).unwrap();
    assert_eq!(v["views"], serde_json::json!([{ "dir": "back", "doors": true, "overall_dimensions": true, "at": null }]));
    run(&mut s, "set_model_view", serde_json::json!({ "page": "MV1", "dir": "iso", "at": "300, 120" })).unwrap();
    let m = model(&s);
    assert!(m.lineup && m.doors && m.overall && m.dir == ViewDir::Back);
    assert_eq!(m.views, vec![ViewPlace { dir: ViewDir::Iso, at: Some([300.0, 120.0]), ..ViewPlace::default() }]);
    run(&mut s, "set_model_view", serde_json::json!({ "page": "MV1", "view": 2, "dir": "left", "at": "auto" })).unwrap();
    assert_eq!(model(&s).views, vec![ViewPlace { dir: ViewDir::Left, ..ViewPlace::default() }]);
    let v = run(&mut s, "get_page", serde_json::json!({ "page": "MV1" })).unwrap();
    assert_eq!(v["model"]["views"].as_array().map(Vec::len), Some(2));
    assert_eq!(v["model"]["lineup"], true);
    // Wrong values change nothing.
    for bad in [
        serde_json::json!({ "page": "MV1" }),
        serde_json::json!({ "page": "MV1", "dir": "sideways" }),
        serde_json::json!({ "page": "MV1", "view": 5, "dir": "top" }),
        serde_json::json!({ "page": "MV1", "view": 2, "at": "1,2,3" }),
        serde_json::json!({ "page": "MV1", "view": 1, "remove": true }),
        serde_json::json!({ "page": "MV1", "remove": true }),
        serde_json::json!({ "page": "1", "dir": "top" }),
    ] {
        assert!(run(&mut s, "set_model_view", bad.clone()).is_err(), "{bad}");
    }
    assert_eq!(model(&s).views.len(), 1);
    run(&mut s, "set_model_view", serde_json::json!({ "page": "MV1", "view": 2, "remove": true })).unwrap();
    assert!(model(&s).views.is_empty());
}

/// Runs `command` on the demo project as a transaction and checks the history: a failure
/// changes nothing, a change is one step named after the command that undo and redo take back.
/// Returns whether the command changed the project.
fn check_transaction(p: &Plugins, command: &crate::Command, args: &Map<String, serde_json::Value>) -> Result<bool, String> {
    use openecraft_core::engine::Origin as EngineOrigin;
    use openecraft_core::history::History;
    let mut prj = demo_project();
    let mut h = History::new(&prj);
    let (before, log) = (prj.clone(), h.log().clone());
    match p.run_txn(command, &mut h, &mut prj, EngineOrigin::Cli, false, args) {
        Err(e) => {
            assert_eq!((&prj, h.log()), (&before, &log), "{}: a failure changes nothing", command.name);
            Err(e)
        }
        Ok(_) if prj == before => {
            assert_eq!(h.undo_steps(), 0, "{}: no change, no step", command.name);
            Ok(false)
        }
        Ok(_) => {
            let after = prj.clone();
            assert_eq!(h.undo_steps(), 1, "{}", command.name);
            let entry = h.log().entries().last().unwrap();
            assert_eq!((entry.txn.command.as_str(), entry.txn.origin), (command.name.as_str(), EngineOrigin::Cli));
            h.undo(&mut prj);
            assert_eq!(prj, before, "{}: undo", command.name);
            h.redo(&mut prj);
            assert_eq!(prj, after, "{}: redo", command.name);
            Ok(true)
        }
    }
}

/// Every built-in command that changes the project and needs no argument, run as a
/// transaction.
#[test]
fn built_in_commands_run_as_undoable_transactions() {
    let p = Plugins::new(Vec::<String>::new());
    let (mut changed, mut failed) = (0, 0);
    for command in p.commands().filter(|c| c.effect == crate::Effect::Change && c.params.iter().all(|a| !a.required)) {
        match check_transaction(&p, command, &Map::new()) {
            Ok(true) => changed += 1,
            Ok(false) => {}
            Err(_) => failed += 1,
        }
    }
    assert!(changed >= 5, "only {changed} commands changed the project ({failed} failed)");
}

/// Editing commands with required parameters (devices, wiring, pages) with sample arguments
/// for the demo project: each must work and change the project.
#[test]
fn commands_with_required_parameters_run_as_undoable_transactions() {
    use serde_json::json;
    let p = Plugins::new(Vec::<String>::new());
    let table = [
        ("rename_device", json!({ "tag": "-S4", "new_tag": "-S9" })),
        ("set_page", json!({ "page": "2", "scale": 50.0 })),
        ("place_symbol", json!({ "page": "2", "symbol": "coil", "x": 380, "y": 240, "tag": "-K99" })),
        ("connect", json!({ "page": "3", "from": "-K1:A1", "to": "-K1:14" })),
        ("delete_page", json!({ "page": "2" })),
    ];
    for (name, args) in table {
        let command = p.command(name).unwrap_or_else(|| panic!("no command {name}"));
        let changed = check_transaction(&p, command, args.as_object().unwrap()).unwrap_or_else(|e| panic!("{name}: {e}"));
        assert!(changed, "{name} changed nothing");
    }
}

#[test]
fn frames_take_strips_on_all_sides_and_margins_of_their_own() {
    let p = Plugins::new(Vec::<String>::new());
    let mut prj = openecraft_core::model::Project::default();
    let mut run = |name: &str, args: serde_json::Value| p.run(p.command(name).unwrap(), &mut prj, args.as_object().unwrap());
    let f = run("set_frame", serde_json::json!({ "name": "Company", "margin": 10.0, "margin_y": 8.5, "right_strip": true, "bottom_strip": true })).unwrap();
    assert_eq!((f["margin"].as_f64(), f["margin_y"].as_f64()), (Some(10.0), Some(8.5)));
    assert_eq!((f["right_strip"].as_bool(), f["bottom_strip"].as_bool()), (Some(true), Some(true)));
    let f = run("set_frame", serde_json::json!({ "name": "Plain" })).unwrap();
    assert_eq!((f["margin_y"].is_null(), f["right_strip"].as_bool()), (true, Some(false)));
    assert!(run("set_frame", serde_json::json!({ "name": "Plain", "margin_y": 80.0 })).is_err());
    // Null or the value of margin makes the frame use one margin on all sides again.
    let f = run("set_frame", serde_json::json!({ "name": "Plain", "margin_y": 8.0 })).unwrap();
    assert_eq!(f["margin_y"].as_f64(), Some(8.0));
    let f = run("set_frame", serde_json::json!({ "name": "Plain", "margin_y": null, "margin": 12.0 })).unwrap();
    assert_eq!((f["margin"].as_f64(), f["margin_y"].is_null()), (Some(12.0), true));
    run("set_frame", serde_json::json!({ "name": "Plain", "margin_y": 8.0 })).unwrap();
    let f = run("set_frame", serde_json::json!({ "name": "Plain", "margin": 9.0, "margin_y": 9.0 })).unwrap();
    assert!(f["margin_y"].is_null());
    // A frame read and sent back unchanged keeps following its margin.
    let listed = run("set_frame", serde_json::json!({ "name": "Plain" })).unwrap();
    let f = run("set_frame", serde_json::json!({ "name": "Plain", "margin": 11.0, "margin_y": listed["margin_y"] })).unwrap();
    assert!(f["margin_y"].is_null());
    let frame = prj.forms.frames.iter().find(|f| f.name == "Company").unwrap();
    assert_eq!((frame.border().min.y, frame.area().max.x), (8.5, 405.0));
}

#[test]
fn the_statistics_run_through_a_context_and_change_nothing() {
    use crate::builtin::step_testing::attempt;
    let p = Plugins::new(Vec::<String>::new());
    let prj = demo_project();
    assert!(TYPED.contains(&"project_statistics") && p.command("project_statistics").unwrap().ctx.is_some());
    assert_eq!(effect("project_statistics"), crate::Effect::Read);
    let (out, work, steps) = attempt(&p, &prj, "project_statistics", serde_json::json!({}));
    assert_eq!((steps, &work), (0, &prj));
    let out = out.unwrap();
    let keys: Vec<&str> = out.as_object().unwrap().keys().map(String::as_str).collect();
    assert_eq!(keys.len(), 8, "{keys:?}");
    assert_eq!((out["pages"].as_u64(), out["errors"].as_u64()), (Some(prj.pages.len() as u64), Some(0)));
}

#[test]
fn bring_to_front_and_send_to_back_order_the_placements_and_keep_their_order() {
    let p = Plugins::new(Vec::<String>::new());
    let mut prj = demo_project();
    let page = prj.pages.iter().position(|pg| pg.symbols.len() >= 3).unwrap();
    let name = openecraft_core::structure::page_full_name(&prj.pages[page]);
    let ids = |prj: &openecraft_core::model::Project| prj.pages[page].symbols.iter().map(|s| s.id).collect::<Vec<u64>>();
    let report = |prj: &mut openecraft_core::model::Project| {
        let tool = crate::output::find("report").unwrap();
        let a = serde_json::json!({ "kind": "device_list" });
        (tool.run)(&p, Some(prj), &Args(a.as_object().unwrap()), &mut crate::output::NoFiles).unwrap()
    };
    let messages = |prj: &openecraft_core::model::Project| {
        let mut m: Vec<String> = p.check(prj, &Analysis::build(prj)).into_iter().map(|i| i.message()).collect();
        m.sort();
        m
    };
    let (first, last) = (ids(&prj)[0], *ids(&prj).last().unwrap());
    let (devices, issues) = (report(&mut prj), messages(&prj));
    let run = |prj: &mut openecraft_core::model::Project, cmd: &str, id: u64| p.run(p.command(cmd).unwrap(), prj, serde_json::json!({ "page": name, "ids": [id] }).as_object().unwrap());
    assert_eq!(run(&mut prj, "bring_to_front", first).unwrap()["moved"], 1);
    assert_eq!(ids(&prj).last(), Some(&first));
    assert_eq!(run(&mut prj, "bring_to_front", first).unwrap()["moved"], 0, "already in front");
    assert_eq!(run(&mut prj, "send_to_back", last).unwrap()["moved"], 1);
    assert_eq!(ids(&prj).first(), Some(&last));
    assert!(run(&mut prj, "send_to_back", 999_999).is_err(), "no such item");
    assert_eq!(p.command("bring_to_front").map(|c| c.effect), Some(Effect::Change));
    let saved = openecraft_core::model::Project::from_json(&prj.to_json()).unwrap();
    assert_eq!(ids(&saved), ids(&prj), "the order is saved");
    assert_eq!((report(&mut prj), messages(&prj)), (devices, issues), "the order of drawing changes no report and no check");
}

use super::*;
use crate::builtin::testing::*;
use openecraft_core::model::{Cable,SymbolInst};

#[test]
fn renaming_a_selected_cable_marker_does_not_rename_a_device_sharing_its_tag() {
    let mut s=new_session();let prj=s.project_mut().unwrap();
    prj.cables.push(Cable {id:10,tag:"-W1".into(),..Default::default()});
    prj.devices.entry("-W1".into()).or_default();
    prj.pages[0].symbols.push(SymbolInst {id:11,sym:"coil".into(),tag:"-W1".into(),values:[("function.cable".into(),"-W1".into())].into(),..Default::default()});
    prj.pages[0].symbols.push(SymbolInst {id:12,sym:"coil".into(),tag:"-W1".into(),..Default::default()});
    let renamed=run(&mut s,"rename_symbol_device",json!({"id":11,"new_tag":"-W2"})).unwrap();
    assert_eq!(renamed["changed"],true);let prj=s.project().unwrap();
    assert_eq!(prj.cables[0].tag,"-W2");assert_eq!(prj.pages[0].symbols[0].tag,"-W2");
    assert_eq!(prj.pages[0].symbols[1].tag,"-W1");assert!(prj.devices.contains_key("-W1"));
    let before=prj.to_json();assert!(run(&mut s,"rename_symbol_device",json!({"id":11,"new_tag":"bad tag"})).is_err());
    assert_eq!(s.project().unwrap().to_json(),before);
    run(&mut s,"rename_device",json!({"tag":"-W2","new_tag":"-W3"})).unwrap();
    assert_eq!(s.project().unwrap().cables[0].tag,"-W3");
}

#[test]
fn physical_devices_without_a_schematic_or_extras_remain_listed() {
    let mut s=demo_session();let prj=s.project_mut().unwrap();
    prj.devices.entry("-PhysicalOnly".into()).or_default().parts.push(parts::PartRef {number:"PRIMARY".into(),count:1,total:false});
    prj.layout.enclosures[0].items.push(openecraft_core::panel::PanelItem {id:999,tag:"-PhysicalOnly".into(),..Default::default()});
    let devices=run(&mut s,"list_devices",json!({})).unwrap();
    assert_eq!(devices.as_array().unwrap().iter().filter(|d|d["tag"]=="-PhysicalOnly").count(),1);
}

#[test]
fn material_owners_follow_rename_and_suppressed_unplaced_devices_remain_accessible() {
    let mut s=demo_session();
    let prj=s.project_mut().unwrap();
    let child=prj.devices.entry("-Owned".into()).or_default();
    child.values.insert("device.material_owner".into(),"-X1".into());
    child.values.insert("device.exclude_from_bom".into(),"true".into());
    prj.layout.enclosures[0].owner_device="-X1".into();prj.layout.enclosures[0].items[0].owner_device="-X1".into();
    run(&mut s,"rename_device",json!({"tag":"-X1","new_tag":"-X9"})).unwrap();
    let devices=run(&mut s,"list_devices",json!({})).unwrap();
    let child=devices.as_array().unwrap().iter().find(|d|d["tag"]=="-Owned").unwrap();
    assert_eq!(child["owner_device"],"-X9");assert_eq!(child["bom_excluded"],true);
    assert_eq!(s.project().unwrap().layout.enclosures[0].owner_device,"-X9");
    assert_eq!(s.project().unwrap().layout.enclosures[0].items[0].owner_device,"-X9");
    run(&mut s,"set_properties",json!({"object":"device:-Owned","values":{"device.material_owner":"-K1","device.exclude_from_bom":false}})).unwrap();
    let prj=s.project().unwrap();let reopened=Project::from_json(&prj.to_json()).unwrap();
    assert_eq!(reopened.devices["-Owned"].values["device.material_owner"],"-K1");
    assert_eq!(reopened.devices["-Owned"].values["device.exclude_from_bom"],"false");
}

#[test]
fn material_only_devices_and_body_bindings_survive_renaming_and_reserve_their_tags() {
    let mut s=demo_session();let number=s.project().unwrap().devices["-X1"].parts[0].number.clone();
    run(&mut s,"add_device_part",json!({"tag":"-U1","part":number,"count":3,"total":true})).unwrap();
    s.project_mut().unwrap().layout.enclosures.push(openecraft_core::panel::Enclosure {name:"Body".into(),device_tag:"-U1".into(),..Default::default()});
    run(&mut s,"rename_device",json!({"tag":"-U1","new_tag":"-U2"})).unwrap();
    assert_eq!(s.project().unwrap().layout.enclosures.last().unwrap().device_tag,"-U2");
    assert!(s.project().unwrap().devices["-U2"].parts[0].total);
    assert!(run(&mut s,"rename_device",json!({"tag":"-K1","new_tag":"-U2"})).is_err());
    assert_eq!(s.project().unwrap().next_tag("","U"),"-U3");
}

#[test]
fn literal_part_assignments_are_editable_and_keep_distinct_primary_and_extra_counts() {
    let mut s=demo_session();
    let number=s.project().unwrap().devices["-X1"].parts[0].number.clone();
    let added=run(&mut s,"add_device_part",json!({"tag":"-X1","part":number,"count":2,"total":true})).unwrap();
    let index=added["index"].as_u64().unwrap();assert_eq!(added["part"]["total"],true);
    assert!(index>1);assert!(!s.project().unwrap().devices["-X1"].parts[0].total);
    run(&mut s,"set_device_part_quantity",json!({"tag":"-X1","index":index,"count":0})).unwrap();
    assert_eq!(s.project().unwrap().devices["-X1"].parts[index as usize-1].quantity(),0);
    assert!(run(&mut s,"set_device_part_quantity",json!({"tag":"-X1","index":index,"total":false})).is_err());
    assert!(s.project().unwrap().devices["-X1"].parts[index as usize-1].total);
    let changed=run(&mut s,"set_device_part_quantity",json!({"tag":"-X1","index":index,"count":4,"total":false})).unwrap();
    assert_eq!(changed["part"]["count"],4);assert!(!s.project().unwrap().devices["-X1"].parts[index as usize-1].total);
    let added=run(&mut s,"add_device_part",json!({"tag":"-PhysicalOnly","part":number,"count":3,"total":true})).unwrap();
    assert_eq!(added["index"],1);
    let devices=run(&mut s,"list_devices",json!({})).unwrap();
    assert!(devices.as_array().unwrap().iter().any(|d|d["tag"]=="-PhysicalOnly" && d["parts"][0]["count"]==3));
}

#[test]
fn invalid_literal_counts_and_assignment_indices_do_not_change_the_selected_slot() {
    let mut s=demo_session();let number=s.project().unwrap().devices["-X1"].parts[0].number.clone();
    assert!(run(&mut s,"add_device_part",json!({"tag":"-X1","part":number,"count":0})).is_err());
    assert!(run(&mut s,"add_device_part",json!({"tag":"","part":number,"count":1})).is_err());
    assert!(run(&mut s,"set_device_part_quantity",json!({"tag":"-X1","index":100,"count":2})).is_err());
    run(&mut s,"add_device_part",json!({"tag":"-Maximum","part":number,"count":u32::MAX,"total":true})).unwrap();
    assert!(run(&mut s,"add_device_part",json!({"tag":"-Maximum","part":number,"count":1,"total":true})).is_err());
    assert_eq!(s.project().unwrap().devices["-Maximum"].parts[0].count,u32::MAX);
}

#[test]
fn a_deleted_device_leaves_the_pages_and_the_layout() {
    let mut s=demo_session();
    let prj=s.project().unwrap();
    let it=prj.layout.enclosures.iter().flat_map(|e|&e.items).find(|it|!it.tag.is_empty() && it.terminal.is_empty() && prj.pages.iter().any(|p|p.symbols.iter().any(|x|x.tag==it.tag))).unwrap();
    let tag=it.tag.clone();
    let done=run(&mut s,"delete_device",json!({"tag":tag})).unwrap();
    assert!(done["symbols"].as_u64().unwrap()>0 && done["items"].as_u64().unwrap()>0);
    let prj=s.project().unwrap();
    assert!(!prj.pages.iter().flat_map(|p|&p.symbols).any(|x|x.tag==tag));
    assert!(!prj.layout.enclosures.iter().flat_map(|e|&e.items).any(|it|it.tag==tag));
    assert!(!prj.devices.contains_key(&tag));
    assert!(run(&mut s,"delete_device",json!({"tag":tag})).unwrap_err().contains(&tag));
}

mod typed {
    use super::*;
    use crate::builtin::TYPED;
    use crate::Plugins;
    use openecraft_core::changes::{ChangeSet, Input};
    use openecraft_core::engine::{Op, Origin};
    use openecraft_core::history::History;
    use openecraft_core::model::Project;
    use openecraft_core::sample::demo_project;

    /// Runs `name` as a transaction: only typed ops, change set holds `area`, undo restores the
    /// project exactly (ids included), redo makes the change again.
    fn step(prj: &Project, name: &str, args: Value, area: &'static str) -> Project {
        let plugins = Plugins::new(Vec::<String>::new());
        let mut work = prj.clone();
        let mut h = History::new(&work);
        plugins.run_txn(plugins.command(name).unwrap(), &mut h, &mut work, Origin::Cli, true, args.as_object().unwrap()).unwrap();
        assert_ne!(&work, prj, "{name} changed nothing");
        let ops = &h.log().entries().last().unwrap().txn.ops;
        assert!(ops.iter().all(|o| matches!(o, Op::Typed(t) if !t.is_whole_objects())), "{name} set the objects whole: {ops:?}");
        assert!(ChangeSet::of_ops(ops).contains(Input::Area(area)), "{name}: no key for {area}");
        let after = work.clone();
        h.undo(&mut work);
        assert_eq!(&work, prj, "{name}: undo");
        assert_eq!(work.names, prj.names);
        h.redo(&mut work);
        assert_eq!(work, after, "{name}: redo");
        after
    }

    #[test]
    fn the_converted_commands_are_listed_and_have_a_context_body() {
        let p = Plugins::new(Vec::<String>::new());
        for n in ["add_device_part", "set_device_part_quantity", "add_accessory"] {
            assert!(TYPED.contains(&n) && p.command(n).unwrap().ctx.is_some(), "{n}");
        }
        for n in ["rename_device", "delete_device", "rename_symbol_device", "renumber_devices"] {
            assert!(TYPED.contains(&n) && p.command(n).unwrap().ctx.is_some(), "{n}");
        }
    }

    #[test]
    fn assigning_a_part_is_a_device_row_and_a_part_op() {
        let prj = demo_project();
        let number = openecraft_core::parts::catalog().iter().find(|p| !prj.parts.iter().any(|q| q.number == p.number)).unwrap().number.clone();
        let after = step(&prj, "add_device_part", json!({ "tag": "-K1", "part": number, "count": 2 }), "devices");
        assert!(after.parts.iter().any(|p| p.number == number));
        assert_eq!(after.devices["-K1"].parts.last().unwrap().count, 2);
        step(&prj, "add_device_part", json!({ "tag": "-K1", "part": number }), "parts");
    }

    #[test]
    fn changing_a_quantity_is_one_device_row_op() {
        let mut prj = demo_project();
        prj.devices.entry("-K1".into()).or_default().parts.push(openecraft_core::model::PartRef { number: "GEN.CT-9A-24DC".into(), count: 1, total: false });
        let after = step(&prj, "set_device_part_quantity", json!({ "tag": "-K1", "index": prj.devices["-K1"].parts.len(), "count": 5 }), "devices");
        assert_eq!(after.devices["-K1"].parts.last().unwrap().count, 5);
    }

    #[test]
    fn adding_an_accessory_is_typed() {
        let prj = demo_project();
        let after = step(&prj, "add_accessory", json!({ "tag": "-K1", "part": "GEN.AUX-1NO1NC" }), "devices");
        assert!(after.devices["-K1"].parts.iter().any(|r| r.number == "GEN.AUX-1NO1NC"));
    }
}

#[test]
fn the_device_commands_that_reach_the_whole_project_make_typed_steps_that_undo() {
    use crate::builtin::step_testing::{setup, step};
    let (p, prj) = setup();
    let tag = prj.layout.enclosures.iter().flat_map(|e| &e.items).find(|it| !it.tag.is_empty() && it.terminal.is_empty() && prj.pages.iter().any(|pg| pg.symbols.iter().any(|x| x.tag == it.tag))).unwrap().tag.clone();
    let renamed = step(&p, &prj, "rename_device", json!({ "tag": tag, "new_tag": "-Z9" }), true, &[]);
    let id = renamed.pages.iter().flat_map(|pg| &pg.symbols).find(|x| x.tag == "-Z9").unwrap().id;
    step(&p, &renamed, "rename_symbol_device", json!({ "id": id, "new_tag": "-Z8" }), true, &[]);
    step(&p, &prj, "delete_device", json!({ "tag": tag }), true, &[]);
    step(&p, &prj, "renumber_devices", json!({ "format": "{letter}{page}{column}" }), true, &[]);
}

#[test]
fn renaming_a_device_is_one_op_keyed_by_its_id_and_undo_restores_that_id() {
    use crate::builtin::step_testing::{assert_renames_by_id, setup, typed_ops};
    use openecraft_core::engine::TypedOp;
    let (p, mut prj) = setup();
    prj.normalize();
    let tag = prj.pages.iter().flat_map(|pg| &pg.symbols).find(|s| !s.tag.is_empty() && prj.names.contains_key(&s.tag)).unwrap().tag.clone();
    let id = prj.names[&tag];
    let (ops, after) = typed_ops(&p, &prj, "rename_device", json!({ "tag": tag, "new_tag": "-Z9" }));
    assert_eq!(after.names.get("-Z9"), Some(&id));
    assert!(!after.names.contains_key(&tag));
    let renames: Vec<_> = ops.iter().filter(|o| matches!(o, TypedOp::RenameDevice { .. })).collect();
    assert_eq!(renames, [&TypedOp::RenameDevice { id, before: tag.clone(), after: "-Z9".into() }]);
    assert!(!ops.iter().any(|o| matches!(o, TypedOp::DeviceId { .. })), "{ops:?}");
    assert_eq!(assert_renames_by_id(&p, &prj, "rename_device", json!({ "tag": tag, "new_tag": "-Z9" })), 1);
    let sym = after.pages.iter().flat_map(|pg| &pg.symbols).find(|s| s.tag == "-Z9").unwrap().id;
    assert_eq!(assert_renames_by_id(&p, &after, "rename_symbol_device", json!({ "id": sym, "new_tag": "-Z8" })), 1);
}

#[test]
fn the_rename_device_command_refuses_a_tag_that_exists() {
    use crate::builtin::step_testing::setup;
    use openecraft_core::engine::Origin;
    let (p, mut prj) = setup();
    prj.normalize();
    let tags: Vec<String> = prj.names.keys().filter(|t| prj.pages.iter().flat_map(|pg| &pg.symbols).any(|s| &s.tag == *t)).take(2).cloned().collect();
    let mut work = prj.clone();
    let mut h = openecraft_core::history::History::new(&work);
    let args = json!({ "tag": tags[0], "new_tag": tags[1] });
    let result = p.run_txn(p.command("rename_device").unwrap(), &mut h, &mut work, Origin::Cli, true, args.as_object().unwrap());
    assert!(result.is_err());
    assert!(work == prj);
}

#[test]
fn a_join_keeps_the_id_of_the_tag_that_existed_and_is_no_rename_op() {
    use openecraft_core::engine::{diff, TypedOp};
    let (_, mut prj) = crate::builtin::step_testing::setup();
    prj.normalize();
    let tags: Vec<String> = prj.names.keys().filter(|t| prj.pages.iter().flat_map(|pg| &pg.symbols).any(|s| &s.tag == *t)).take(2).cloned().collect();
    let (from, to) = (tags[0].clone(), tags[1].clone());
    let (kept, lost) = (prj.names[&to], prj.names[&from]);
    let mut after = prj.clone();
    openecraft_core::ops::rename_device(&mut after, &from, &to);
    assert_eq!(after.names.get(&to), Some(&kept));
    assert!(!after.names.values().any(|i| *i == lost));
    let ops = diff(&prj, &after);
    assert!(!ops.iter().any(|o| matches!(o, TypedOp::RenameDevice { .. })), "{ops:?}");
}

#[test]
fn renaming_a_cable_moves_its_id_with_one_rename_op() {
    use crate::builtin::step_testing::{assert_renames_by_id, setup};
    use openecraft_core::model::{Cable, SymbolInst};
    let (p, mut prj) = setup();
    let (cable, symbol) = (prj.new_id(), prj.new_id());
    prj.cables.push(Cable { id: cable, tag: "-W77".into(), ..Default::default() });
    prj.pages[0].symbols.push(SymbolInst { id: symbol, tag: "-W77".into(), values: [("function.cable".to_string(), "-W77".to_string())].into(), ..Default::default() });
    prj.normalize();
    assert!(prj.names.contains_key("-W77"));
    assert_eq!(assert_renames_by_id(&p, &prj, "rename_cable", json!({ "cable": "-W77", "tag": "-W78" })), 1);
    assert_eq!(assert_renames_by_id(&p, &prj, "rename_symbol_device", json!({ "id": symbol, "new_tag": "-W79" })), 1);
}

#[test]
fn list_placements_names_the_representation_type_of_every_place_of_a_device() {
    let mut s = demo_session();
    let out = run(&mut s, "list_placements", json!({ "tag": "-M1" })).unwrap();
    let rows = out.as_array().unwrap();
    assert!(!rows.is_empty());
    for r in rows {
        assert_eq!(r["type"], "multi_line");
        assert!(r["page"].is_string() && r["enclosure"].is_null());
        assert_eq!((&r["main_allowed"], &r["analysed"]), (&json!(true), &json!(true)));
        assert!(r["function"] == r["id"] && r["main"].is_boolean());
    }
    assert!(rows.iter().any(|r| r["main"] == true));
    // A planned device is one, placed nowhere; a symbol without a tag belongs to none.
    s.project_mut().unwrap().devices.entry("-M99".into()).or_default();
    assert_eq!(run(&mut s, "list_placements", json!({ "tag": " -M99 " })).unwrap(), json!([]));
    for unknown in ["-NOPE", ""] {
        assert!(run(&mut s, "list_placements", json!({ "tag": unknown })).unwrap_err().contains("No device"), "{unknown:?}");
    }
}

#[test]
fn new_devices_take_their_tags_by_the_format_of_the_project() {
    let mut s = new_session();
    let set = run(&mut s, "device_tags", json!({ "by_format": true, "format": "{letter}{page:2}.{column}{row}" })).unwrap();
    assert_eq!((set["by_format"].as_bool(), set["format"].as_str(), set["reuse"].as_str()), (Some(true), Some("{letter}{page:2}.{column}{row}"), Some("never")));
    // Settings that cannot be read change nothing.
    assert!(run(&mut s, "device_tags", json!({ "format": "{page}.{n}" })).is_err());
    assert!(run(&mut s, "device_tags", json!({ "letter": "Q" })).is_err());
    assert!(run(&mut s, "device_tags", json!({ "reuse": "sometimes" })).is_err());
    assert_eq!(s.project().unwrap().device_tags.format, "{letter}{page:2}.{column}{row}");
    run(&mut s, "device_tags", json!({ "letter": "Q", "letter_format": "{letter}{page}{n:2}" })).unwrap();
    let prj = s.project().unwrap();
    let page = prj.pages[0].name.clone();
    let f = openecraft_core::frame::of_page(prj, 0);
    let (x, y) = (f.area().min.x + f.column_width() * 1.5, f.area().min.y + f.row_height() * 1.5);
    let padded = format!("{page:0>2}");
    let next = run(&mut s, "next_device_tag", json!({ "letter": "K", "page": page, "x": x, "y": y })).unwrap();
    assert_eq!(next["tag"], format!("-K{padded}.2B"));
    assert_eq!(run(&mut s, "next_device_tag", json!({ "letter": "Q", "page": page, "x": x, "y": y })).unwrap()["tag"], format!("-Q{page}01"));
    assert_eq!(run(&mut s, "next_device_tag", json!({ "letter": "K" })).unwrap()["tag"], "-K1");
    run(&mut s, "place_symbol", json!({ "page": page, "symbol": "coil", "x": x, "y": y })).unwrap();
    run(&mut s, "place_symbol", json!({ "page": page, "symbol": "coil", "x": x, "y": y + 1.0 })).unwrap();
    let tags: Vec<String> = s.project().unwrap().pages[0].symbols.iter().map(|s| s.tag.clone()).collect();
    assert_eq!(tags[tags.len() - 2..], [format!("-K{padded}.2B"), format!("-K{padded}.2B.2")]);
    // The offline run takes the project's format when none is given, and widths in a format given.
    run(&mut s, "renumber_devices", json!({ "format": "{letter}{page:3}{n}", "dry_run": true })).unwrap();
    assert!(run(&mut s, "renumber_devices", json!({ "dry_run": true })).unwrap()["renamed"].as_array().unwrap().is_empty());
}

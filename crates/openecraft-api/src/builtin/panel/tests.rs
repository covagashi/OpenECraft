use super::*;
use crate::builtin::testing::*;

#[test]
fn panel_rotation_is_queryable_editable_and_validated_atomically_through_registry() {
    let mut s=demo();
    run(&mut s,"add_enclosure",json!({"name":"Rotations"})).unwrap();
    let created=run(&mut s,"place_mounting_plate",json!({"enclosure":"Rotations","width":20,"height":40})).unwrap();
    let id=created["id"].clone();
    let set=run(&mut s,"set_panel_item",json!({"enclosure":"Rotations","id":id,"rotation":-90})).unwrap();
    assert_eq!(set["rotation"],270);assert_eq!(set["w"],20.);assert_eq!(set["h"],40.);
    let before=s.project().unwrap().to_json();
    assert!(run(&mut s,"set_panel_item",json!({"enclosure":"Rotations","id":id,"x":900,"rotation":45})).is_err());
    assert_eq!(s.project().unwrap().to_json(),before);
    assert!(run(&mut s,"set_panel_item",json!({"enclosure":"Rotations","id":id,"rotation":0,"infer_rotation":true})).is_err());
    assert_eq!(s.project().unwrap().to_json(),before);
    let rotated=run(&mut s,"arrange_panel_items",json!({"enclosure":"Rotations","ids":[id],"action":"rotate"})).unwrap();
    assert_eq!(rotated["items"][0]["rotation"],0);
    assert_eq!(rotated["items"][0]["w"],40.);
    let inferred=run(&mut s,"set_panel_item",json!({"enclosure":"Rotations","id":id,"infer_rotation":true})).unwrap();
    assert!(inferred["rotation"].is_null());
}

#[test]
fn material_ownership_and_exclusion_are_editable_without_changing_mounts() {
    let mut s=demo();
    let e=run(&mut s,"add_enclosure",json!({"name":"Owned","owner_device":"-X1","bom_excluded":true})).unwrap();
    assert_eq!(e["owner_device"],"-X1");assert_eq!(e["bom_excluded"],true);
    let item=run(&mut s,"place_mounting_plate",json!({"enclosure":"Owned","width":100,"height":100,"thickness":2})).unwrap();
    let changed=run(&mut s,"set_panel_item",json!({"enclosure":"Owned","id":item["id"],"owner_device":"-X1","bom_excluded":true})).unwrap();
    assert_eq!(changed["owner_device"],"-X1");assert_eq!(changed["bom_excluded"],true);assert_eq!(changed["mounted_on"],0);
    let e=run(&mut s,"set_enclosure",json!({"enclosure":"Owned","owner_device":"","bom_excluded":false})).unwrap();
    assert_eq!(e["owner_device"],"");assert_eq!(e["bom_excluded"],false);
}

#[test]
fn physical_article_changes_update_primary_assignments_and_keep_literal_spares() {
    let mut s=demo();let prj=s.project_mut().unwrap();
    let old=prj.devices["-M1"].parts[0].number.clone();
    let mut replacement=prj.parts.iter().find(|p|p.number==old).unwrap().clone();replacement.number="REPLACEMENT".into();prj.parts.push(replacement.clone());
    replacement.number="NEXT.PART".into();prj.parts.push(replacement);
    prj.devices.get_mut("-M1").unwrap().parts.push(openecraft_core::parts::PartRef {number:old.clone(),count:2,total:true});
    for symbol in prj.pages.iter_mut().flat_map(|p|&mut p.symbols).filter(|s|s.tag=="-M1") {symbol.values.insert("function.part_number".into(),old.clone());}
    prj.layout.enclosures.push(Enclosure {name:"Bound".into(),part:old.clone(),device_tag:"-M1".into(),..Default::default()});
    run(&mut s,"set_enclosure",json!({"enclosure":"Bound","part":"REPLACEMENT"})).unwrap();
    let prj=s.project().unwrap();assert_eq!(prj.devices["-M1"].parts[0].number,"REPLACEMENT");
    assert_eq!(prj.devices["-M1"].parts.last().unwrap().number,old);
    assert!(prj.pages.iter().flat_map(|p|&p.symbols).filter(|s|s.tag=="-M1").all(|s|s.values["function.part_number"]=="REPLACEMENT"));
    let prj=s.project_mut().unwrap();let id=prj.new_id();
    prj.layout.enclosures.last_mut().unwrap().items.push(PanelItem {id,kind:panel::ItemKind::MountingPlate,tag:"-M1".into(),part:"REPLACEMENT".into(),w:100.,h:200.,d:2.,..Default::default()});
    run(&mut s,"set_panel_item",json!({"enclosure":"Bound","id":id,"part":"NEXT.PART"})).unwrap();
    assert_eq!(s.project().unwrap().devices["-M1"].parts[0].number,"NEXT.PART");
    assert_eq!(s.project().unwrap().devices["-M1"].parts.last().unwrap().number,old);
}

#[test]
fn explicit_physical_frames_and_unnumbered_parts_round_trip_through_the_api() {
    let mut s=demo();let part=s.project().unwrap().layout.find_device("-X1").unwrap().1.part.clone();
    let e=run(&mut s,"add_enclosure",json!({"name":"Source body","implicit_plate":false,"mounting_origin":{"x":0,"y":0,"z":0}})).unwrap();
    assert_eq!(e["mounting_frame"][0],json!([0.,0.,0.]));
    assert!(!e["components"].as_array().unwrap().iter().any(|c|c["role"]=="Mounting plate"));
    let item=run(&mut s,"place_panel_device",json!({"enclosure":"Source body","tag":"-X1","part":part,"single_part":true,"width":8,"height":50,"depth":30})).unwrap();
    assert_eq!(item["single_part"],true);assert_eq!(item["terminal"],"");
    let points=run(&mut s,"get_panel_points",json!({"id":item["id"]})).unwrap();
    assert_eq!(points[0]["points"].as_array().unwrap().len(),2);
    assert!(run(&mut s,"set_enclosure",json!({"enclosure":"Source body","mounting_origin":{"x":1}})).is_err());
    let e=run(&mut s,"set_enclosure",json!({"enclosure":"Source body","mounting_origin":{},"implicit_plate":true})).unwrap();
    assert!(e["mounting_origin"].is_null());assert_eq!(e["implicit_plate"],true);
    // A plate that is not centred.
    let e=run(&mut s,"set_enclosure",json!({"enclosure":"Source body","mounting_origin":{"x":25,"y":20,"z":20},"mounting_size":{"width":500,"height":700}})).unwrap();
    assert_eq!(e["mounting_size"],json!([500.,700.]));
    assert!(run(&mut s,"set_enclosure",json!({"enclosure":"Source body","mounting_size":{"width":0,"height":1}})).is_err());
    let e=run(&mut s,"set_enclosure",json!({"enclosure":"Source body","mounting_size":{}})).unwrap();
    assert!(e["mounting_size"].is_null());
    // The door hinged on the right.
    assert_eq!(e["door_hinge"],"left");
    let e=run(&mut s,"set_enclosure",json!({"enclosure":"Source body","door_hinge":"right"})).unwrap();
    assert_eq!(e["door_hinge"],"right");
    assert!(run(&mut s,"set_enclosure",json!({"enclosure":"Source body","door_hinge":"top"})).is_err());
    // A double door: its leaves follow a new width; one leaf again.
    let e=run(&mut s,"set_enclosure",json!({"enclosure":"Source body","door_leaves":"2"})).unwrap();
    let width=e["size"][0].as_f64().unwrap();
    assert_eq!((e["door_leaves"][0]["hinge"].as_str(),e["door_leaves"][1]["hinge"].as_str(),e["door_leaves"][1]["x"].as_f64()),(Some("left"),Some("right"),Some(width/2.0)));
    let e=run(&mut s,"set_enclosure",json!({"enclosure":"Source body","width":width*2.0})).unwrap();
    assert_eq!(e["door_leaves"][1]["x"].as_f64(),Some(width));
    assert!(run(&mut s,"set_enclosure",json!({"enclosure":"Source body","door_leaves":"wide"})).unwrap_err().contains("door leaves"));
    let e=run(&mut s,"set_enclosure",json!({"enclosure":"Source body","door_leaves":""})).unwrap();
    assert_eq!(e["door_leaves"],json!([]));
}

#[test]
fn individual_terminals_are_created_queried_and_edited_through_the_registry() {
    let mut s=demo();
    let part=s.project().unwrap().layout.find_device("-X1").unwrap().1.part.clone();
    run(&mut s,"add_enclosure",json!({"name":"Terminals","assembly":true})).unwrap();
    let item=run(&mut s,"place_panel_device",json!({"enclosure":"Terminals","tag":"-X1","terminal":"1","part":part,
        "width":8,"height":50,"depth":30,"x":120,"y":200})).unwrap();
    assert_eq!(item["terminal"],"1");let id=item["id"].as_u64().unwrap();
    let points=run(&mut s,"get_panel_points",json!({"enclosure":"Terminals","id":id})).unwrap();
    assert_eq!(points.as_array().unwrap().len(),1);
    let points=points[0]["points"].as_array().unwrap();assert!(!points.is_empty());
    assert!(points.iter().all(|p|p["terminal"]=="1"));
    let item=run(&mut s,"set_panel_item",json!({"enclosure":"Terminals","id":id,"terminal":"2"})).unwrap();
    assert_eq!(item["terminal"],"2");assert_eq!(item["x"],120.);
}

fn demo() -> Session {
    let mut s = demo_session();
    s.project_mut().unwrap().info.name = "Demo".into();
    s
}

#[test]
fn open_assemblies_expose_explicit_plates_and_move_their_mounted_items() {
    let mut s=with_project(Project::default());
    let e=run(&mut s,"add_enclosure",json!({"name":"Open","assembly":true,"width":800,"height":600,"depth":300})).unwrap();
    assert_eq!(e["kind"],"assembly");assert!(e["components"].as_array().unwrap().is_empty());
    let plate=run(&mut s,"place_mounting_plate",json!({"enclosure":"Open","width":750,"height":550,"thickness":2})).unwrap()["id"].as_u64().unwrap();
    let child=run(&mut s,"place_mounting_plate",json!({"enclosure":"Open","width":100,"height":50,"x":20,"y":30,"z":2})).unwrap()["id"].as_u64().unwrap();
    run(&mut s,"set_panel_item",json!({"enclosure":"Open","id":child,"mounted_on":plate})).unwrap();
    run(&mut s,"set_panel_item",json!({"enclosure":"Open","id":plate,"x":40,"depth":5})).unwrap();
    let project=s.project().unwrap();let item=project.layout.enclosures[0].item(child).unwrap();
    assert_eq!((item.x,item.z,item.mounted_on),(60.,5.,plate));
    assert!(run(&mut s,"set_panel_item",json!({"enclosure":"Open","id":plate,"mounted_on":child})).is_err());
    run(&mut s,"set_panel_item",json!({"enclosure":"Open","id":child,"mounted_on":0})).unwrap();
    run(&mut s,"set_panel_item",json!({"enclosure":"Open","id":plate,"x":80})).unwrap();
    assert_eq!(s.project().unwrap().layout.enclosures[0].item(child).unwrap().x,60.);
    let e=run(&mut s,"set_enclosure",json!({"enclosure":"Open","assembly":false})).unwrap();
    assert_eq!(e["kind"],"cabinet");
    assert!(!e["components"].as_array().unwrap().iter().any(|c|c["role"]=="Mounting plate"));
}

#[test]
fn enclosures_bayed_with_a_cable_passage() {
    let mut s = demo();
    run(&mut s, "add_enclosure", json!({ "name": "+CAB2" })).unwrap();
    assert!(run(&mut s, "add_cable_passage", json!({ "enclosure": "+CAB1" })).unwrap_err().contains("no enclosure bayed"));
    let r = run(&mut s, "bay_enclosure", json!({ "enclosure": "+CAB2", "right_of": "+CAB1" })).unwrap();
    assert_eq!(r["lineup"], json!(["+CAB1", "+CAB2"]));
    assert!(run(&mut s, "bay_enclosure", json!({ "enclosure": "+CAB2", "right_of": "+CAB2" })).unwrap_err().contains("itself"));
    let p = run(&mut s, "add_cable_passage", json!({ "enclosure": "+CAB1", "y": 200, "diameter": 50 })).unwrap();
    assert_eq!((p["cutouts"].as_array().unwrap().len(), p["to"].as_str()), (2, Some("+CAB2")));
    let e = &run(&mut s, "list_enclosures", json!({ "enclosure": "+CAB1" })).unwrap()[0];
    assert_eq!(e["lineup"]["left_of"], "+CAB2");
    let passages = e["lineup"]["passages_right"].as_array().unwrap();
    assert_eq!(passages.len(), 1);
    assert!((passages[0]["y"].as_f64().unwrap() - 200.0).abs() < 0.01);
    let e = &run(&mut s, "list_enclosures", json!({ "enclosure": "+CAB2" })).unwrap()[0];
    assert_eq!((e["lineup"]["right_of"].as_str(), e["lineup"]["position"][0].as_f64()), (Some("+CAB1"), Some(600.0)));
    let r = run(&mut s, "bay_enclosure", json!({ "enclosure": "+CAB2" })).unwrap();
    assert_eq!(r["lineup"], json!(["+CAB2"]));
    // Moved in the order of the tree.
    let r = run(&mut s, "move_enclosure", json!({ "enclosure": "+CAB2", "to": "+CAB1" })).unwrap();
    assert_eq!((r["index"].as_u64(), &r["order"][0]), (Some(0), &json!("+CAB2")));
    let r = run(&mut s, "move_enclosure", json!({ "enclosure": "+CAB2", "to": "+CAB1", "after": true })).unwrap();
    assert_eq!(r["index"].as_u64(), Some(1));
}

#[test]
fn the_places_an_accessory_fits() {
    let mut s = demo();
    // A Striebel & John cabinet of 3 fields and 7 rows: its distribution panel of one
    // field (FV17) fits each field, one dropped into the middle leaves two.
    let cabinet = openecraft_core::parts::bundled::load("striebel_john").unwrap().parts.into_iter().find(|p| p.number == "SJ.2CPX052032R9999").unwrap();
    s.project_mut().unwrap().parts.push(cabinet);
    run(&mut s, "add_enclosure", json!({ "name": "+Z1", "part": "SJ.2CPX052032R9999" })).unwrap();
    let places = run(&mut s, "fitting_places", json!({ "enclosure": "+Z1", "part": "SJ.2CPX054002R9999" })).unwrap();
    let xs: Vec<f64> = places.as_array().unwrap().iter().map(|p| p["x"].as_f64().unwrap()).collect();
    assert_eq!((places[0]["kind"].as_str(), places[0]["height"].as_f64(), xs), (Some("slot"), Some(1050.0), vec![0.0, 250.0, 500.0]));
    let panel = run(&mut s, "place_accessory", json!({ "enclosure": "+Z1", "part": "SJ.2CPX054002R9999", "face": "plate", "x": 250, "y": 0 })).unwrap();
    // With its seven mounting rails.
    assert_eq!(panel["kind"], "mounting_plate");
    let e = s.project().unwrap().layout.enclosures.iter().find(|e| e.name == "+Z1").unwrap();
    assert_eq!(e.items.iter().filter(|i| i.kind == panel::ItemKind::Rail && i.mounted_on == panel["id"].as_u64().unwrap()).count(), 7);
    let places = run(&mut s, "fitting_places", json!({ "enclosure": "+Z1", "part": "SJ.2CPX054002R9999" })).unwrap();
    assert_eq!(places.as_array().unwrap().len(), 2);
    // Its plastic cover taken off.
    let id = panel["id"].as_u64().unwrap();
    assert_eq!(panel["uncovered"], false);
    let item = run(&mut s, "set_panel_item", json!({ "enclosure": "+Z1", "id": id, "cover": false })).unwrap();
    assert_eq!(item["uncovered"], true);
    // The insulating frame CZ3 that joins cabinets: only into the openings of the side
    // walls, placed by hand into the nearest one.
    let frames = run(&mut s, "fitting_places", json!({ "enclosure": "+Z1", "part": "SJ.2CPX052461R9999" })).unwrap();
    let kinds: Vec<(&str, &str)> = frames.as_array().unwrap().iter().map(|p| (p["kind"].as_str().unwrap(), p["face"].as_str().unwrap())).collect();
    assert_eq!(kinds, [("opening", "left"), ("opening", "right"), ("opening", "left"), ("opening", "right")]);
    let frame = run(&mut s, "place_accessory", json!({ "enclosure": "+Z1", "part": "SJ.2CPX052461R9999", "face": "left", "x": 100, "y": 100 })).unwrap();
    assert_eq!((frame["x"].as_f64(), frame["y"].as_f64(), frame["h"].as_f64()), (Some(5.0), Some(71.0), Some(232.0)), "the upper one");
    // A cabinet attached there: a new one like it, left of it.
    let r = run(&mut s, "attach_enclosure", json!({ "enclosure": "+Z1", "id": frame["id"] })).unwrap();
    assert_eq!((r["attached"].as_str(), r["lineup"].clone()), (Some("+Z2"), json!(["+Z2", "+Z1"])));
    assert!(run(&mut s, "attach_enclosure", json!({ "enclosure": "+Z1", "id": id })).is_err(), "the panel is no frame");
    // All covers at once.
    let r = run(&mut s, "set_covers", json!({ "cover": true })).unwrap();
    assert_eq!((r["changed"].as_u64(), r["fitted"].as_u64(), r["off"].as_u64()), (Some(1), Some(1), Some(0)));
    let r = run(&mut s, "set_covers", json!({ "enclosure": "+Z1", "cover": false })).unwrap();
    assert_eq!((r["changed"].as_u64(), r["off"].as_u64()), (Some(1), Some(1)));
    // Fits nothing in the demo cabinet.
    assert_eq!(run(&mut s, "fitting_places", json!({ "enclosure": "+CAB1", "part": "SJ.2CPX054002R9999" })).unwrap(), json!([]));
    assert!(run(&mut s, "fitting_places", json!({ "enclosure": "+CAB1", "part": "NO.SUCH" })).unwrap_err().contains("Unknown part"));
}

#[test]
fn a_device_is_fitted_with_a_drilling_pattern_of_its_part() {
    use openecraft_core::parts::{DrillingPattern, Part};
    let mut s = demo();
    let prj = s.project_mut().unwrap();
    let mut part = Part { number: "X.CB".into(), width: 90.0, height: 150.0, ..Default::default() };
    part.mounting_data.patterns = vec![DrillingPattern { name: "REAR".into(), holes: vec![[15.0, 10.0]], ..Default::default() }];
    prj.parts.push(Part { number: "X.OTHER".into(), ..part.clone() });
    prj.parts.push(Part { number: "X.PLAIN".into(), mounting_data: Default::default(), ..part.clone() });
    prj.parts.push(part);
    let id = prj.new_id();
    let name = prj.layout.enclosures[0].name.clone();
    prj.layout.enclosures[0].items.push(PanelItem { id, kind: panel::ItemKind::Device, part: "X.CB".into(), x: 100.0, y: 100.0, w: 90.0, h: 150.0, d: 80.0, ..Default::default() });
    let it = run(&mut s, "set_panel_item", json!({ "enclosure": name, "id": id, "pattern": "REAR" })).unwrap();
    assert_eq!((it["pattern"].as_str(), &it["patterns"]), (Some("REAR"), &json!(["REAR"])));
    let before = s.project().unwrap().to_json();
    assert!(run(&mut s, "set_panel_item", json!({ "enclosure": name, "id": id, "pattern": "TURNED" })).unwrap_err().contains("no drilling pattern TURNED"));
    assert_eq!(s.project().unwrap().to_json(), before);
    // Another part with the pattern keeps it, one without drops it.
    let it = run(&mut s, "set_panel_item", json!({ "enclosure": name, "id": id, "part": "X.OTHER" })).unwrap();
    assert_eq!(it["pattern"], "REAR");
    let it = run(&mut s, "set_panel_item", json!({ "enclosure": name, "id": id, "part": "X.PLAIN" })).unwrap();
    assert_eq!((&it["pattern"], &it["patterns"]), (&json!(""), &json!([])));
    run(&mut s, "set_panel_item", json!({ "enclosure": name, "id": id, "part": "X.CB", "pattern": "REAR" })).unwrap();
    let it = run(&mut s, "set_panel_item", json!({ "enclosure": name, "id": id, "pattern": "" })).unwrap();
    assert_eq!(it["pattern"], "");
}

#[test]
fn accessories_items_and_arranging() {
    let mut s = demo();
    let g = run(&mut s, "place_accessory", json!({ "enclosure": "+CAB1", "part": "GEN.GLAND-M25", "face": "bottom", "anchor_x": "center:0", "y": 60 })).unwrap();
    assert_eq!((g["face"].as_str(), g["fastening"].as_str()), (Some("bottom"), Some("clip")));
    assert_eq!(g["x"], (600.0 - 36.0) / 2.0);
    assert!(run(&mut s, "place_accessory", json!({ "enclosure": "+CAB1", "part": "GEN.HANDLE-SWING", "face": "roof" })).unwrap_err().contains("cannot be mounted"));
    assert!(run(&mut s, "place_accessory", json!({ "enclosure": "+CAB1", "part": "GEN.GLAND-M25", "face": "lid" })).unwrap_err().contains("Unknown face"));
    let id = g["id"].as_u64().unwrap();
    let r = run(&mut s, "arrange_panel_items", json!({ "enclosure": "+CAB1", "ids": [id], "action": "pattern", "columns": 4, "pitch_x": 50 })).unwrap();
    assert_eq!(r["created"].as_array().unwrap().len(), 3);
    let m = run(&mut s, "set_panel_item", json!({ "enclosure": "+CAB1", "id": id, "fastening": "rivet_nut", "anchor_y": "end:40" })).unwrap();
    assert_eq!((m["fastening"].as_str(), m["anchor"][1].as_str()), (Some("rivet_nut"), Some("end:40")));
    assert!(run(&mut s, "arrange_panel_items", json!({ "enclosure": "+CAB1", "ids": [id], "action": "spin" })).unwrap_err().contains("Unknown action"));
}

#[test]
fn assemblies_and_macros() {
    let mut s = demo();
    let list = run(&mut s, "list_panel_macros", json!({})).unwrap();
    assert!(list.as_array().unwrap().iter().any(|m| m["name"] == "Filter fan with outlet filter" && m["faces"] == json!(["left", "right"])));
    let r = run(&mut s, "insert_panel_macro", json!({ "enclosure": "+CAB1", "macro": "Cable entry 5 x M25", "x": 100, "y": 60 })).unwrap();
    let ids: Vec<u64> = r["items"].as_array().unwrap().iter().map(|i| i["id"].as_u64().unwrap()).collect();
    assert_eq!(ids.len(), 5);
    let e = &run(&mut s, "list_enclosures", json!({ "enclosure": "+CAB1" })).unwrap()[0];
    assert_eq!(e["assemblies"][0]["items"].as_array().unwrap().len(), 5);
    run(&mut s, "save_panel_macro", json!({ "enclosure": "+CAB1", "ids": &ids[..2], "name": "Two glands" })).unwrap();
    let list = run(&mut s, "list_panel_macros", json!({})).unwrap();
    assert_eq!(list[0]["name"], "Two glands");
    assert_eq!(list[0]["built_in"], false);
    let g = run(&mut s, "group_panel_items", json!({ "enclosure": "+CAB1", "ids": ids })).unwrap();
    assert_eq!(g["group"], 0);
    let e = &run(&mut s, "list_enclosures", json!({ "enclosure": "+CAB1" })).unwrap()[0];
    assert!(e["assemblies"].as_array().unwrap().is_empty());
}

#[test]
fn copying_items() {
    let mut s = demo();
    let e = &s.project().unwrap().layout.enclosures[0];
    let rail = e.items.iter().find(|i| i.kind == panel::ItemKind::Rail).unwrap().id;
    let device = e.items.iter().find(|i| i.kind == panel::ItemKind::Device).unwrap().id;
    let before = e.items.len();
    let r = run(&mut s, "copy_panel_items", json!({ "enclosure": "+CAB1", "ids": [rail, device], "x": 10, "y": 20, "face": "door" })).unwrap();
    assert_eq!(r["devices_left_out"], 1);
    let items = r["items"].as_array().unwrap();
    assert!(items.iter().any(|i| i["kind"] == "rail") && items.iter().all(|i| i["face"] == "door" && i["kind"] != "device"));
    let min = |k: &str| items.iter().map(|i| i[k].as_f64().unwrap()).fold(f64::INFINITY, f64::min);
    assert_eq!((min("x"), min("y")), (10.0, 20.0));
    assert_eq!(s.project().unwrap().layout.enclosures[0].items.len(), before + items.len());
    assert!(run(&mut s, "copy_panel_items", json!({ "enclosure": "+CAB1", "ids": [device], "x": 0, "y": 0 })).unwrap_err().contains("Nothing to copy"));
    assert!(run(&mut s, "copy_panel_items", json!({ "enclosure": "+CAB1", "ids": [rail], "x": 0, "y": 0, "to": "+NONE" })).is_err());
}

#[test]
fn cable_glands_are_added_automatically_or_on_request() {
    let mut s = demo();
    assert_eq!(run(&mut s, "set_auto_glands", json!({ "on": false })).unwrap()["auto_glands"], false);
    assert!(!s.project().unwrap().layout.auto_glands);
    // Without its gland the demo's motor cable leaves +CAB1 through none: one is added.
    let prj = s.project_mut().unwrap();
    prj.layout.enclosures[0].items.retain(|i| !i.part.starts_with("GEN.GLAND"));
    let added = run(&mut s, "add_cable_glands", json!({})).unwrap();
    let list = added["added"].as_array().unwrap();
    assert_eq!(list.len(), 1, "{added}");
    assert_eq!(list[0]["enclosure"], "+CAB1");
    assert!(list[0]["part"].as_str().unwrap().starts_with("GEN.GLAND-M"));
    assert!(run(&mut s, "add_cable_glands", json!({})).unwrap()["added"].as_array().unwrap().is_empty());
    assert_eq!(run(&mut s, "set_auto_glands", json!({ "on": true })).unwrap()["auto_glands"], true);
}

#[test]
fn the_panel_commands_make_typed_steps_that_undo() {
    use crate::builtin::step_testing::Chain;
    let mut c = Chain::new(demo().project().unwrap().clone());
    let part = c.prj.layout.find_device("-X1").unwrap().1.part.clone();
    let cabinet = openecraft_core::parts::bundled::load("striebel_john").unwrap().parts.into_iter().find(|p| p.number == "SJ.2CPX052032R9999").unwrap();
    c.prj.parts.push(cabinet);
    let item_of = |c: &Chain, enclosure: &str, part: &str| c.prj.layout.enclosures.iter().find(|e| e.name == enclosure).unwrap().items.iter().rev().find(|i| i.part == part).unwrap().id;
    // A cabinet with its distribution panel, a cover and an attached cabinet.
    c.step("add_enclosure", json!({ "name": "+Z1", "part": "SJ.2CPX052032R9999" }));
    c.step("place_accessory", json!({ "enclosure": "+Z1", "part": "SJ.2CPX054002R9999", "face": "plate", "x": 250, "y": 0 }));
    let plate = item_of(&c, "+Z1", "SJ.2CPX054002R9999");
    c.step("set_panel_item", json!({ "enclosure": "+Z1", "id": plate, "cover": false }));
    c.step("place_accessory", json!({ "enclosure": "+Z1", "part": "SJ.2CPX052461R9999", "face": "left", "x": 100, "y": 100 }));
    let frame = item_of(&c, "+Z1", "SJ.2CPX052461R9999");
    c.step("attach_enclosure", json!({ "enclosure": "+Z1", "id": frame }));
    c.step("set_covers", json!({ "cover": true }));
    // Bayed enclosures with a passage, moved in the tree.
    c.step("add_enclosure", json!({ "name": "+CAB2" }));
    c.step("bay_enclosure", json!({ "enclosure": "+CAB2", "right_of": "+CAB1" }));
    c.step("add_cable_passage", json!({ "enclosure": "+CAB1", "y": 200, "diameter": 50 }));
    c.step("set_enclosure", json!({ "enclosure": "+CAB2", "door_hinge": "right" }));
    c.step("bay_enclosure", json!({ "enclosure": "+CAB2" }));
    c.step("move_enclosure", json!({ "enclosure": "+CAB2", "to": "+CAB1" }));
    // Items.
    c.step("place_mounting_plate", json!({ "enclosure": "+CAB2", "width": 20, "height": 40 }));
    let id = c.prj.layout.enclosures.iter().find(|e| e.name == "+CAB2").unwrap().items.last().unwrap().id;
    c.step("set_panel_item", json!({ "enclosure": "+CAB2", "id": id, "rotation": -90 }));
    c.step("arrange_panel_items", json!({ "enclosure": "+CAB2", "ids": [id], "action": "rotate" }));
    c.step("place_panel_device", json!({ "enclosure": "+CAB2", "tag": "-X1", "part": part, "single_part": true, "width": 8, "height": 50, "depth": 30 }));
    c.step("place_cabinet_device", json!({ "enclosure": "+CAB2", "tag": "-K1", "x": 50, "y": 50 }));
    let e = c.prj.layout.enclosures.iter().find(|e| e.name == "+CAB1").unwrap();
    let (rail, device) = (e.items.iter().find(|i| i.kind == panel::ItemKind::Rail).unwrap().id, e.items.iter().find(|i| i.kind == panel::ItemKind::Device).unwrap().id);
    c.step("copy_panel_items", json!({ "enclosure": "+CAB1", "ids": [rail, device], "x": 10, "y": 20, "face": "door" }));
    // Macros and groups.
    c.step("insert_panel_macro", json!({ "enclosure": "+CAB1", "macro": "Cable entry 5 x M25", "x": 100, "y": 60 }));
    let ids: Vec<u64> = c.prj.layout.enclosures.iter().find(|e| e.name == "+CAB1").unwrap().items.iter().rev().take(5).map(|i| i.id).collect();
    c.step("save_panel_macro", json!({ "enclosure": "+CAB1", "ids": &ids[..2], "name": "Two glands" }));
    c.step("group_panel_items", json!({ "enclosure": "+CAB1", "ids": ids }));
    // Cable glands.
    c.step("set_auto_glands", json!({ "on": false }));
    c.prj.layout.enclosures.iter_mut().for_each(|e| e.items.retain(|i| !i.part.starts_with("GEN.GLAND")));
    c.step("add_cable_glands", json!({}));
    // Mounting planes.
    c.step("add_mounting_plane", json!({ "enclosure": "+CAB2", "name": "Chain plane", "width": 200, "height": 200, "distance": 50 }));
    c.step("set_mounting_plane", json!({ "enclosure": "+CAB2", "plane": "Chain plane", "distance": 80 }));
    c.step("remove_mounting_plane", json!({ "enclosure": "+CAB2", "plane": "Chain plane" }));
    // The weight stored for the reports.
    c.step("enclosure_weight", json!({ "enclosure": "+CAB1", "write": true }));
    let reads = [
        ("get_panel_points", json!({ "enclosure": "+CAB1" })),
        ("list_enclosures", json!({})),
        ("list_compartments", json!({ "enclosure": "+CAB1" })),
        ("fitting_places", json!({ "enclosure": "+CAB1", "part": "GEN.GLAND-M25" })),
        ("list_panel_macros", json!({})),
        ("list_mounting_planes", json!({})),
    ];
    c.reads(CTX_COMMANDS, &reads);
    c.covers(CTX_COMMANDS);
}

#[test]
fn mounting_planes_are_added_changed_listed_and_removed() {
    let mut s = with_project(Project::default());
    run(&mut s, "add_enclosure", json!({ "name": "+C1", "width": 600, "height": 800, "depth": 300 })).unwrap();
    let plate = run(&mut s, "add_mounting_plane", json!({ "enclosure": "+C1", "x": 50, "y": 100, "width": 300, "height": 400, "distance": 60, "standoff_part": "P.STANDOFF" })).unwrap();
    assert_eq!((plate["name"].as_str(), plate["kind"].as_str(), plate["parallel_to"].as_str()), (Some("Plate 1"), Some("plate"), Some("plate")));
    assert_eq!(plate["standoffs"], 4);
    assert_eq!(plate["faces"][0]["face"], "plane1a");
    assert_eq!(plate["faces"][1]["title"], "Plate 1 from behind");
    let frame = run(&mut s, "add_mounting_plane", json!({ "enclosure": "+C1", "kind": "swing_frame", "parallel_to": "left", "hinge": "right", "name": "Frame" })).unwrap();
    assert_eq!((frame["parallel_to"].as_str(), frame["hinge"].as_str()), (Some("plate"), Some("right")));
    assert!(run(&mut s, "add_mounting_plane", json!({ "enclosure": "+C1", "name": "Frame" })).is_err());
    assert!(run(&mut s, "add_mounting_plane", json!({ "enclosure": "+C1", "parallel_to": "door" })).is_err());
    assert!(run(&mut s, "add_mounting_plane", json!({ "enclosure": "+C1", "kind": "shelf" })).is_err());
    // Items go onto its sides by their face keys and come back with them.
    let rear = run(&mut s, "place_panel_device", json!({ "enclosure": "+C1", "tag": "-K1", "face": "plane1b", "x": 10, "y": 20, "width": 40, "height": 50, "depth": 30 })).unwrap();
    assert_eq!(rear["face"], "plane1b");
    let id = rear["id"].as_u64().unwrap();
    let moved = run(&mut s, "set_panel_item", json!({ "enclosure": "+C1", "id": id, "face": "plane2a" })).unwrap();
    assert_eq!(moved["face"], "plane2a");
    run(&mut s, "set_panel_item", json!({ "enclosure": "+C1", "id": id, "face": "plane1b" })).unwrap();
    assert!(run(&mut s, "set_panel_item", json!({ "enclosure": "+C1", "id": id, "face": "plane3a" })).is_err());
    let e = &run(&mut s, "list_enclosures", json!({ "enclosure": "+C1" })).unwrap()[0];
    assert_eq!(e["planes"].as_array().unwrap().len(), 2);
    assert!(e["faces"].as_array().unwrap().iter().any(|f| f["face"] == "plane1b" && f["items"][0]["id"] == id));
    // Moving the plane moves what is on it: the item keeps its place on the sheet.
    let set = run(&mut s, "set_mounting_plane", json!({ "enclosure": "+C1", "plane": "Plate 1", "name": "Relays", "distance": 80 })).unwrap();
    assert_eq!((set["name"].as_str(), set["distance"].as_f64()), (Some("Relays"), Some(80.0)));
    {
        let prj = s.project().unwrap();
        let e = &prj.layout.enclosures[0];
        let it = e.item(id).unwrap();
        assert_eq!((it.x, it.y), (10.0, 20.0));
        assert_eq!(panel::item_box(e, it).1[2], panel::face_frame(e, Face::Plate)[0][2] + 80.0);
    }
    assert!(run(&mut s, "set_mounting_plane", json!({ "enclosure": "+C1", "plane": "2", "name": "Relays" })).is_err());
    assert_eq!(run(&mut s, "list_mounting_planes", json!({})).unwrap().as_array().unwrap().len(), 2);
    let gone = run(&mut s, "remove_mounting_plane", json!({ "enclosure": "+C1", "plane": "Relays" })).unwrap();
    assert_eq!((gone["removed"].as_str(), gone["items_removed"].as_u64()), (Some("Relays"), Some(1)));
    assert!(run(&mut s, "remove_mounting_plane", json!({ "enclosure": "+C1", "plane": "Relays" })).is_err());
    // A room has none.
    run(&mut s, "add_room", json!({ "name": "+R1", "width": 4000, "depth": 3000 })).unwrap();
    assert!(run(&mut s, "add_mounting_plane", json!({ "enclosure": "+R1" })).is_err());
}

#[test]
fn an_enclosure_says_when_the_model_of_its_part_is_not_used() {
    // A maker's enclosure of 400 × 500 × 200 mm whose 3D model is 600 mm high.
    let mut s = demo();
    let mut part = openecraft_core::parts::Part { number: "MAKER.BOX".into(), width: 400.0, height: 500.0, depth: 200.0, ..Default::default() };
    part.tech_data = "Enclosure system: compact".into();
    let mut mesh = openecraft_core::parts::Mesh3d::default();
    for tri in openecraft_core::parts::vec3::box_triangles([0.0; 3], [400.0, 600.0, 200.0]) {
        let base = mesh.vertices.len() as u32;
        mesh.vertices.extend(tri);
        mesh.triangles.push([base, base + 1, base + 2]);
    }
    part.model_3d = Some(mesh.into());
    s.project_mut().unwrap().parts.push(part);
    let e = run(&mut s, "add_enclosure", json!({ "name": "+BOX", "part": "MAKER.BOX" })).unwrap();
    assert_eq!(e["model_not_used"], "The 3D model of MAKER.BOX is 400 x 600 x 200 mm, the enclosure 400 x 500 x 200 mm: it is not used, the 3D view shows plain walls");
    let e = run(&mut s, "set_enclosure", json!({ "enclosure": "+BOX", "height": 600 })).unwrap();
    assert!(e["model_not_used"].is_null());
}

#[test]
fn the_form_of_separation_is_set_and_the_compartments_are_listed() {
    let mut s = with_project(Project::default());
    run(&mut s, "add_enclosure", json!({ "name": "+C1", "width": 600, "height": 800, "depth": 300 })).unwrap();
    let one = run(&mut s, "list_compartments", json!({ "enclosure": "+C1" })).unwrap();
    assert_eq!((one[0]["compartments"].as_array().unwrap().len(), &one[0]["separation"]), (1, &Value::Null));
    // A barrier across the whole inside, parallel to the roof: two compartments.
    let shelf = run(&mut s, "add_mounting_plane", json!({ "enclosure": "+C1", "kind": "barrier", "parallel_to": "roof", "x": -50, "y": -50, "width": 700, "height": 400, "distance": 200 })).unwrap();
    assert_eq!(shelf["kind"], "barrier");
    let set = run(&mut s, "set_enclosure", json!({ "enclosure": "+C1", "separation": "Form 2b" })).unwrap();
    assert_eq!(set["separation"], "2b");
    let two = run(&mut s, "list_compartments", json!({})).unwrap();
    assert_eq!((two[0]["compartments"].as_array().unwrap().len(), two[0]["separation"].as_str()), (2, Some("2b")));
    assert!(two[0]["problems"].as_array().unwrap().is_empty());
    assert!(run(&mut s, "set_enclosure", json!({ "enclosure": "+C1", "separation": "5" })).is_err());
    let cleared = run(&mut s, "set_enclosure", json!({ "enclosure": "+C1", "separation": "" })).unwrap();
    assert_eq!(cleared["separation"], Value::Null);
}

#[test]
fn the_panel_reads_answer_as_before_and_a_failing_one_changes_nothing() {
    use crate::builtin::step_testing::{attempt, refused, setup};
    let (p, prj) = setup();
    let read = |name: &str, args| attempt(&p, &prj, name, args).0.unwrap();
    let enclosures = read("list_enclosures", json!({}));
    assert_eq!(enclosures.as_array().unwrap().len(), prj.layout.enclosures.len());
    let one = read("list_enclosures", json!({ "enclosure": "+CAB1" }));
    assert_eq!((one.as_array().unwrap().len(), one[0]["name"].as_str()), (1, Some("+CAB1")));
    let points = read("get_panel_points", json!({ "enclosure": "+CAB1" }));
    let items = prj.layout.enclosures.iter().find(|e| e.name == "+CAB1").unwrap().items.len();
    assert_eq!(points.as_array().unwrap().len(), items);
    assert!(read("list_compartments", json!({ "enclosure": "+CAB1" }))[0]["compartments"].is_array());
    let macros = read("list_panel_macros", json!({}));
    assert!(macros.as_array().unwrap().iter().any(|m| m["name"] == "Cable entry 5 x M25" && m["built_in"] == true));
    assert!(read("list_mounting_planes", json!({})).is_array());
    assert!(read("fitting_places", json!({ "enclosure": "+CAB1", "part": "GEN.GLAND-M25" })).is_array());
    // A failing read changes nothing and makes no step.
    for name in ["list_enclosures", "get_panel_points", "list_compartments", "list_mounting_planes"] {
        assert!(refused(&p, &prj, name, json!({ "enclosure": "+NONE" })).contains("+NONE"), "{name}");
    }
    assert!(refused(&p, &prj, "fitting_places", json!({ "enclosure": "+NONE", "part": "GEN.GLAND-M25" })).contains("+NONE"));
    assert!(refused(&p, &prj, "fitting_places", json!({ "enclosure": "+CAB1", "part": "NO.SUCH.PART" })).contains("NO.SUCH.PART"));
}

#[test]
fn enclosure_weight_gives_the_figure_of_the_analysis_and_stores_it_when_asked() {
    let mut s = demo();
    let prj = s.project_mut().unwrap();
    prj.parts.push(openecraft_core::parts::Part { number: "WEIGHED".into(), weight: 3.25, ..Default::default() });
    let e = &mut prj.layout.enclosures[0];
    let name = e.name.clone();
    e.items.push(PanelItem { id: 900_001, kind: panel::ItemKind::Accessory, part: "WEIGHED".into(), w: 50.0, h: 50.0, ..Default::default() });
    let expected = openecraft_core::analysis::Analysis::build(s.project().unwrap()).weights[0].total();
    let kg = |v: f32| (v as f64 * 1000.0).round() / 1000.0;

    let read = run(&mut s, "enclosure_weight", json!({ "enclosure": name })).unwrap();
    assert_eq!(read[0]["unit"], "kg");
    assert_eq!(read[0]["total"], kg(expected));
    assert!(expected >= 3.25, "{expected} kg");
    assert!(read[0]["stored"].is_null());
    assert_eq!(s.project().unwrap().layout.enclosures[0].total_weight, None, "reading stores nothing");

    let written = run(&mut s, "enclosure_weight", json!({ "enclosure": name, "write": true })).unwrap();
    assert_eq!(written[0]["stored"], written[0]["total"]);
    assert_eq!(s.project().unwrap().layout.enclosures[0].total_weight, Some(expected));
    let unknown = run(&mut s, "enclosure_weight", json!({ "enclosure": "+NONE" })).unwrap_err();
    assert_eq!(crate::kind_of(&unknown), crate::ErrorKind::NotFound);
}

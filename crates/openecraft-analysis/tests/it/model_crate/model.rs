#![allow(unused_imports)]
use openecraft_core::model::*;
// uses of the module
use openecraft_i18n::{tr, tr_const, tr_fmt};
use openecraft_core::geom::{p, P};
use openecraft_core::symbols::{Anchor, SymbolRef};
use openecraft_core::model::panel::Layout;
use openecraft_parts::natural_cmp;
use openecraft_parts::{Part, PartRef};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, HashSet};
use std::fmt;
use std::sync::{Mutex, OnceLock};
use openecraft_core::model::by_device::ByDevice;
use openecraft_core::model::arrangement::*;
use openecraft_core::geom::R;

#[test]
fn explicitly_bound_markers_follow_current_cable_material_without_cached_part_selection() {
    let mut prj=Project::default();
    prj.devices.insert("-Shared".into(),DeviceData {parts:vec![PartRef {number:"MOTOR".into(),count:1,total:false}],..Default::default()});
    prj.cables.push(Cable {tag:"-Shared".into(),part:"CABLE".into(),..Default::default()});
    let mut marker=SymbolInst {tag:"Custom caption".into(),values:BTreeMap::from([
        ("function.cable".into(),"-Shared".into()),("function.part_number".into(),"OLD CACHE".into())]),..Default::default()};
    let device=SymbolInst {tag:"-Shared".into(),..Default::default()};
    assert_eq!(marker.selected_part_number(&prj),Some("CABLE"));assert_eq!(marker.assigned_part_number(&prj,1),Some("CABLE"));
    assert_eq!(marker.assigned_part_number(&prj,2),None);assert_eq!(device.selected_part_number(&prj),Some("MOTOR"));
    prj.cables[0].part="EDITED".into();assert_eq!(marker.selected_part_number(&prj),Some("EDITED"));
    assert_eq!(marker.values["function.part_number"],"OLD CACHE");assert_eq!(device.selected_part_number(&prj),Some("MOTOR"));
    prj.cables[0].part.clear();assert_eq!(marker.selected_part_number(&prj),None);
    marker.values.insert("function.cable".into(),"-Missing".into());marker.tag="-Shared".into();
    assert_eq!(marker.selected_part_number(&prj),None);assert_eq!(marker.assigned_part_number(&prj,1),None);
}

#[test]
fn explicit_function_articles_resolve_shared_device_and_cable_tags_without_bom_duplicates() {
    let mut prj=Project::default();
    prj.devices.insert("-Shared".into(),DeviceData {parts:vec![PartRef {number:"MOTOR".into(),count:1,total:false}],..Default::default()});
    prj.cables.push(Cable {tag:"-Shared".into(),part:"CABLE".into(),..Default::default()});
    let mut symbol=SymbolInst {tag:"-Shared".into(),..Default::default()};
    assert_eq!(symbol.selected_part_number(&prj),Some("MOTOR"));
    symbol.values.insert("function.part_number".into(),"CABLE".into());
    assert_eq!(symbol.selected_part_number(&prj),Some("CABLE"));
    symbol.values.insert("function.part_number".into(),"MOTOR".into());
    assert_eq!(symbol.selected_part_number(&prj),Some("MOTOR"));
    symbol.values.insert("function.part_number".into(),"MISSING".into());
    assert_eq!(symbol.selected_part_number(&prj),None);
    assert_eq!(prj.devices["-Shared"].parts.len(),1);
}

#[test]
#[allow(deprecated)]
fn files_without_structure_cables_and_numbers_still_load() {
    let old = r#"{"pages":[{"id":1,"name":"1","kind":"Schematic","wires":[{"id":2,"a":{"x":0,"y":0},"b":{"x":0,"y":8},"color":"","cross_section":""}]}],"next_id":3}"#;
    let prj: Project = serde_json::from_str(old).unwrap();
    assert!(prj.cables.is_empty());
    assert_eq!(prj.wire_numbering, WireNumbering::default());
    assert!(prj.pages[0].function.is_empty() && prj.pages[0].wires[0].number.is_empty());
    // Empty new wire fields are not written.
    let json = serde_json::to_string(&prj.pages[0].wires[0]).unwrap();
    assert!(!json.contains("number") && !json.contains("cable"), "{json}");
}

#[test]
fn next_tag_counts_per_structure_and_cables() {
    let mut prj = Project::default();
    prj.cables.push(Cable { tag: "=A1-W1".into(), ..Default::default() });
    assert_eq!(prj.next_tag("=A1", "W"), "=A1-W2");
    assert_eq!(prj.next_tag("", "W"), "-W1");
    assert_eq!(prj.cable("=A1-W1").map(|c| c.core_list().len()), Some(0));
}

#[test]
fn project_file_round_trip() {
    let prj = openecraft_core::sample::demo_project();
    let back = Project::from_json(&prj.to_json()).unwrap();
    assert_eq!(back, prj);
    assert!(Project::from_json("42").unwrap_err().starts_with("Not a valid project file"));
    // Ids are made unique again for hand edited files.
    let mut low = prj.clone();
    low.next_id = 1;
    assert!(Project::from_json(&low.to_json()).unwrap().next_id > 1);
}

#[test]
fn project_file_errors_name_the_place() {
    let mut v = serde_json::to_value(Project::new_default()).unwrap();
    v["pages"][0]["kind"] = "Report".into();
    let e = Project::from_json(&v.to_string()).unwrap_err();
    assert!(e.starts_with("Not a valid project file: pages[0].kind.Report: invalid type: unit variant"), "{e}");
    // Report pages are written with the name of their report.
    v["pages"][0]["kind"] = serde_json::json!({ "Report": "terminal_diagram" });
    assert_eq!(Project::from_json(&v.to_string()).unwrap().pages[0].kind, PageKind::Report(ReportKind::TerminalDiagram.into()));
}

#[test]
fn only_unreleased_schematic_pages_are_editable() {
    let mut pg = Page::new(1, "1", "", PageKind::Schematic);
    assert!(pg.is_editable());
    pg.locked = true;
    assert!(!pg.is_editable());
    assert!(!Page::new(2, "2", "", PageKind::Report(ReportKind::DeviceList.into())).is_editable());
    assert!(!Page::new(3, "3", "", PageKind::Cover).is_editable());
}

#[test]
fn next_tag_skips_unplaced_devices() {
    let mut prj = Project::default();
    prj.devices.insert("-K3".into(), DeviceData::default());
    prj.strips.insert("-X1".into(), Default::default());
    assert_eq!(prj.next_tag("", "K"), "-K4");
    assert_eq!(prj.next_tag("", "X"), "-X2");
}

#[test]
fn fuse_overview_pages_of_the_import_open_as_the_distribution_board_overview() {
    let mut page = Page::new(1, "S1", "", PageKind::Report(ReportKind::DeviceList.into()));
    page.kind = PageKind::Report(ReportId::new("fuse_overview"));
    let json = serde_json::to_string(&page).unwrap();
    let back: Page = serde_json::from_str(&json).unwrap();
    assert_eq!(back.kind, PageKind::Report(ReportKind::BoardOverview.into()));
    assert_eq!(ReportId::new("fuse_overview").builtin(), Some(ReportKind::BoardOverview));
}

#[test]
fn an_item_is_moved_before_another_or_to_the_end() {
    let mut v = vec!["a", "b", "c", "d"];
    assert!(move_in_list(&mut v, 3, Some(0)));
    assert_eq!(v, ["d", "a", "b", "c"]);
    assert!(move_in_list(&mut v, 0, None));
    assert_eq!(v, ["a", "b", "c", "d"]);
    assert!(move_in_list(&mut v, 0, Some(2)), "before a later item: one place less after the removal");
    assert_eq!(v, ["b", "a", "c", "d"]);
    for (i, before) in [(1, Some(1)), (1, Some(2)), (3, None), (9, None)] {
        assert!(!move_in_list(&mut v, i, before), "{i} {before:?}");
    }
    assert_eq!(v, ["b", "a", "c", "d"]);
}

#[test]
fn up_and_down_name_the_item_and_the_one_to_put_it_before() {
    let v = ["a", "b", "c"];
    assert_eq!(list_step(&v, 1, true), Some(("b", Some("a"))));
    assert_eq!(list_step(&v, 0, false), Some(("a", Some("c"))));
    assert_eq!(list_step(&v, 1, false), Some(("b", None)));
    assert_eq!(list_step(&v, 0, true), None);
    assert_eq!(list_step(&v, 2, false), None);
}

#[test]
fn move_before_by_finds_both_items_or_says_which_is_missing() {
    let mut v = vec!["a", "b", "c"];
    let at = |v: &[&str], k: &str| v.iter().position(|x| *x == k).ok_or(k.to_string());
    assert_eq!(move_before_by(&mut v, "c", Some("a"), at), Ok(true));
    assert_eq!(v, ["c", "a", "b"]);
    assert_eq!(move_before_by(&mut v, "b", None, at), Ok(false), "at the end already");
    assert_eq!(move_before_by(&mut v, "x", None, at), Err("x".to_string()));
    assert_eq!(move_before_by(&mut v, "a", Some("y"), at), Err("y".to_string()));
    assert_eq!(v, ["c", "a", "b"]);
}

/// F02.6: a page of a file written before pages kept a grid size has none of its own, and a
/// page without one is written as before.
#[test]
fn a_page_without_a_stored_grid_size_loads_and_saves_as_before() {
    let old: Page = serde_json::from_str(r#"{"id": 7, "name": "3", "scale": 2.0}"#).unwrap();
    assert_eq!((old.grid, old.own_grid(), old.scale), (0.0, None, 2.0));
    assert!(!serde_json::to_string(&old).unwrap().contains("grid"));
    let mut pg = old.clone();
    pg.grid = 8.0;
    let text = serde_json::to_string(&pg).unwrap();
    assert!(text.contains(r#""grid":8.0"#), "{text}");
    let back: Page = serde_json::from_str(&text).unwrap();
    assert_eq!(back.own_grid(), Some(8.0));
    assert_eq!(back, pg);
}

/// F02.6: a stored size is checked where it is read: one that is none of the sizes a
/// page can keep, not a number, or on a page that is no drawing gives the user's grid size.
#[test]
fn a_stored_grid_size_out_of_the_offered_sizes_gives_the_users() {
    for text in [r#"{"grid": 1000000.0}"#, r#"{"grid": 0.000001}"#, r#"{"grid": -4.0}"#, r#"{"grid": 3.7}"#] {
        let pg: Page = serde_json::from_str(text).unwrap();
        assert_eq!(pg.own_grid(), None, "{text}");
    }
    let mut pg = Page::default();
    pg.grid = f32::NAN;
    assert_eq!(pg.own_grid(), None);
    pg.grid = 8.0;
    assert_eq!(pg.own_grid(), Some(8.0));
    pg.kind = PageKind::Cover;
    assert_eq!(pg.own_grid(), None);
}

/// F02.6: a page that becomes no drawing drops its grid size, so it does not come back hidden
/// when the page is a drawing again.
#[test]
fn a_page_that_becomes_no_drawing_drops_its_grid_size() {
    let mut pg = Page::default();
    pg.grid = 8.0;
    pg.set_kind(PageKind::Graphic);
    assert_eq!(pg.own_grid(), Some(8.0));
    pg.set_kind(PageKind::Cover);
    assert_eq!((pg.kind, pg.grid), (PageKind::Cover, 0.0));
    pg.set_kind(PageKind::Schematic);
    assert_eq!(pg.own_grid(), None);
}

/// F02.6: a grid size no `f32` holds, `null` or an odd size is read as none, and a size the page
/// cannot keep is never written: the file always opens again (a non-finite size would be `null`).
#[test]
fn a_grid_size_out_of_range_never_reaches_the_next_save() {
    for text in [r#"{"grid": 1e39}"#, r#"{"grid": null}"#, r#"{"grid": 3.7}"#, r#"{"grid": -8.0}"#] {
        let pg: Page = serde_json::from_str(text).unwrap();
        assert_eq!(pg.grid, 0.0, "{text}");
        let again: Page = serde_json::from_str(&serde_json::to_string(&pg).unwrap()).unwrap();
        assert_eq!(again.grid, 0.0, "{text}");
    }
    for odd in [f32::INFINITY, f32::NAN, 3.7] {
        let mut pg = Page::default();
        pg.grid = odd;
        let text = serde_json::to_string(&pg).unwrap();
        assert!(!text.contains("grid"), "{text}");
        assert_eq!(serde_json::from_str::<Page>(&text).unwrap().grid, 0.0);
    }
}

/// Plan 2.20 PR 4: the numbers an older file keeps on its wires move onto points placed
/// for them, the wires keep none; a second save writes the same.
#[test]
fn wire_numbers_of_an_older_file_move_onto_points() {
    let mut prj = Project::default();
    prj.pages[0].wires.push(Wire { id: 10, a: p(0.0, 0.0), b: p(40.0, 0.0), ..Default::default() });
    prj.pages[0].wires.push(Wire { id: 11, a: p(40.0, 0.0), b: p(40.0, 20.0), ..Default::default() });
    prj.fix_next_id();
    let mut old: serde_json::Value = serde_json::from_str(&prj.to_json()).unwrap();
    let wires = old["pages"][0]["wires"].as_array_mut().unwrap();
    wires[0]["number"] = "5".into();
    (wires[1]["number"], wires[1]["number_fixed"]) = ("W7".into(), true.into());
    let loaded = Project::from_json(&old.to_string()).unwrap();
    let text = loaded.to_json();
    assert!(!text.contains("number_fixed"), "{text}");
    let points: Vec<(u64, f32, P, bool, bool, &str)> = loaded.pages[0].conn_defs.iter().map(|c| (c.line, c.t, c.pos, c.hidden, c.fixed, c.number.as_str())).collect();
    assert_eq!(points, [(10, 0.5, p(20.0, 0.0), true, false, "5"), (11, 0.5, p(40.0, 10.0), true, true, "W7")]);
    assert!(loaded.pages[0].conn_defs.iter().all(|c| loaded.pages[0].wires.iter().any(|w| w.id == c.line && c.lies_on(w))));
    assert_eq!(Project::from_json(&text).unwrap().to_json(), text, "the second save is the same");
}

/// A file that kept the point placed for a wire's number and wrote a number on the wire
/// gives that point the number: no second point to lose against the first.
#[test]
fn a_wire_number_beside_its_point_goes_onto_the_point() {
    let mut prj = Project::default();
    prj.pages[0].wires.push(Wire { id: 10, a: p(0.0, 0.0), b: p(40.0, 0.0), ..Default::default() });
    prj.pages[0].conn_defs.push(ConnDef { id: 20, pos: p(20.0, 0.0), line: 10, t: 0.5, hidden: true, number: "4".into(), ..Default::default() });
    prj.fix_next_id();
    let mut old: serde_json::Value = serde_json::from_str(&prj.to_json()).unwrap();
    (old["pages"][0]["wires"][0]["number"], old["pages"][0]["wires"][0]["number_fixed"]) = ("5".into(), true.into());
    let loaded = Project::from_json(&old.to_string()).unwrap();
    let points: Vec<(u64, bool, &str)> = loaded.pages[0].conn_defs.iter().map(|c| (c.id, c.fixed, c.number.as_str())).collect();
    assert_eq!(points, [(20, true, "5")]);
    assert!(loaded.pages[0].wires.iter().all(|w| !w.has_legacy_number()));
}

/// Regression: two computers (or two branches) that open the same older file place the same points,
/// and the ID of a new object does not follow theirs.
#[test]
fn the_points_of_an_older_file_are_the_same_on_every_computer() {
    let mut prj = Project::default();
    prj.pages[0].wires.push(Wire { id: 11, a: p(0.0, 0.0), b: p(40.0, 0.0), ..Default::default() });
    prj.pages[0].wires.push(Wire { id: 10, a: p(40.0, 0.0), b: p(40.0, 20.0), ..Default::default() });
    prj.fix_next_id();
    let mut old: serde_json::Value = serde_json::from_str(&prj.to_json()).unwrap();
    for (w, number) in old["pages"][0]["wires"].as_array_mut().unwrap().iter_mut().zip(["5", "6"]) {
        w["number"] = number.into();
    }
    let mut one = Project::from_json(&old.to_string()).unwrap();
    old["next_id"] = 900.into();
    let other = Project::from_json(&old.to_string()).unwrap();
    assert_eq!(one.pages[0].conn_defs, other.pages[0].conn_defs);
    let nets = openecraft_core::netlist::Netlist::build(&one, false);
    assert_eq!(openecraft_core::wirenum::number_of(&one, &nets.nets[nets.wire_net[&10]]), "6", "the number of the lowest wire, as before");
    assert!(one.next_id < 1 << 40, "{}", one.next_id);
    let id = one.new_id();
    assert!(!one.object_ids().contains(&id));
}

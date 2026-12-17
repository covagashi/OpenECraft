use super::*;
use crate::geom::p;
use crate::model::Project;
use crate::properties::{self, Object, Origin};
use crate::structure::{self, Aspect};

fn square(x: f32, y: f32, size: f32) -> Vec<P> {
    vec![p(x, y), p(x + size, y), p(x + size, y + size), p(x, y + size)]
}

fn region(id: u64, poly: Vec<P>, location: &str) -> Region {
    Region { id, polygon: poly, assigns: Dt { location: location.into(), ..Default::default() }, ..Default::default() }
}

#[test]
fn a_point_is_inside_an_outline_of_any_shape_edges_included() {
    // An L: the notch at the top right is outside.
    let l = vec![p(0.0, 0.0), p(10.0, 0.0), p(10.0, 5.0), p(5.0, 5.0), p(5.0, 10.0), p(0.0, 10.0)];
    assert!(contains(&l, p(2.0, 8.0)));
    assert!(!contains(&l, p(8.0, 8.0)));
    assert!(contains(&l, p(10.0, 2.0)));
    assert!(contains(&l, p(5.0, 7.0)));
    assert!(!contains(&l, p(11.0, 2.0)));
    assert_eq!(area(&l), 75.0);
}

#[test]
fn outlines_that_are_no_region_are_refused() {
    assert!(check_polygon(&square(0.0, 0.0, 10.0)).is_ok());
    assert!(check_polygon(&[p(0.0, 0.0), p(1.0, 1.0)]).is_err());
    assert!(check_polygon(&[p(0.0, 0.0), p(5.0, 5.0), p(10.0, 10.0)]).is_err());
    assert!(check_polygon(&[p(0.0, 0.0), p(10.0, 10.0), p(10.0, 0.0), p(0.0, 10.0)]).is_err());
    assert!(check_polygon(&[p(0.0, 0.0), p(f32::NAN, 1.0), p(1.0, 0.0)]).is_err());
}

#[test]
fn the_regions_at_a_point_are_listed_innermost_first_and_nesting_is_geometry() {
    let mut pg = Project::default().pages.remove(0);
    pg.regions = vec![region(2, square(20.0, 20.0, 20.0), "INNER"), region(1, square(0.0, 0.0, 100.0), "OUTER")];
    let ids = |q: P| pg.regions_at(q).iter().map(|r| r.id).collect::<Vec<_>>();
    assert_eq!(ids(p(30.0, 30.0)), [2, 1]);
    assert_eq!(ids(p(60.0, 60.0)), [1]);
    assert!(ids(p(200.0, 0.0)).is_empty());
    assert!(pg.regions[1].encloses(&pg.regions[0].polygon));
    assert!(!pg.regions[1].overlaps_without_nesting(&pg.regions[0].polygon));
    assert!(region(3, square(90.0, 90.0, 20.0), "").overlaps_without_nesting(&pg.regions[1].polygon));
}

#[test]
fn a_symbol_inside_a_region_takes_its_structure_and_outside_the_pages() {
    let mut pg = Project::default().pages.remove(0);
    pg.function = "SYS".into();
    pg.location = "CAB1".into();
    pg.regions.push(region(1, vec![p(0.0, 0.0), p(100.0, 0.0), p(0.0, 100.0)], "FIELD"));
    assert_eq!(structure::scope(&pg, p(10.0, 10.0)).structure(), "=SYS+FIELD");
    assert_eq!(structure::scope(&pg, p(90.0, 90.0)).structure(), "=SYS+CAB1");
    let here = structure::Here::at(&pg, p(10.0, 10.0));
    assert_eq!(here.giver_of(Aspect::Location), Some((structure::Giver::Region(1), "FIELD")));
    assert_eq!(here.giver_of(Aspect::Function), None);
}

#[test]
fn a_property_that_opts_in_takes_the_value_of_the_innermost_region_that_has_one() {
    let mut prj = Project::default();
    properties::define(&mut prj, crate::model::properties::PropDef { key: "user.zone".into(), name: "Zone".into(), class: crate::model::properties::ObjectClass::Function, inherit_from_region: true, ..Default::default() }).unwrap();
    properties::define(&mut prj, crate::model::properties::PropDef { key: "user.plain".into(), name: "Plain".into(), class: crate::model::properties::ObjectClass::Function, ..Default::default() }).unwrap();
    let id = prj.new_id();
    prj.pages[0].symbols.push(crate::model::SymbolInst { id, sym: "coil".into(), pos: p(30.0, 30.0), ..Default::default() });
    let mut outer = region(10, square(0.0, 0.0, 100.0), "");
    outer.values.insert("user.zone".into(), "Z1".into());
    outer.values.insert("user.plain".into(), "P".into());
    // The inner region has no value: the outer one gives it.
    prj.pages[0].regions = vec![outer, region(11, square(20.0, 20.0, 20.0), "")];
    let obj = Object::Function(id);
    assert_eq!(properties::get_origin(&prj, &obj, "user.zone"), ("Z1".to_string(), Origin::Region));
    assert_eq!(properties::get(&prj, &obj, "user.plain"), "");
    prj.pages[0].regions[1].values.insert("user.zone".into(), "Z2".into());
    assert_eq!(properties::get(&prj, &obj, "user.zone"), "Z2");
    // Its own value wins; moved out, nothing is inherited.
    properties::set(&mut prj, &obj, "user.zone", "OWN").unwrap();
    assert_eq!(properties::get(&prj, &obj, "user.zone"), "OWN");
    properties::set(&mut prj, &obj, "user.zone", "").unwrap();
    prj.pages[0].symbols[0].pos = p(500.0, 500.0);
    assert_eq!(properties::get(&prj, &obj, "user.zone"), "");
}

#[test]
fn a_project_saved_without_regions_loads_and_saves_without_them() {
    let prj = Project::default();
    let text = prj.to_json();
    assert!(!text.contains("\"regions\""));
    let back = Project::from_json(&text).unwrap();
    assert!(back.pages.iter().all(|pg| pg.regions.is_empty()));
}

#[test]
fn a_region_round_trips_with_its_identifiers_in_the_store_form() {
    let mut prj = Project::default();
    prj.structures.define(Aspect::Location, "FIELD", "Field");
    prj.pages[0].regions.push(Region { id: 5, name: "Field".into(), kind: "mounting_panel".into(), values: [("user.zone".to_string(), "Z1".to_string())].into(), ..region(5, square(0.0, 0.0, 50.0), "FIELD") });
    prj.sync_structure_ids();
    let back = Project::from_json(&prj.to_json()).unwrap();
    assert_eq!(back.pages[0].regions, prj.pages[0].regions);
    // A rename of the identifier reaches the region.
    let mut renamed = back.clone();
    let row = renamed.structures.segments.iter().find(|s| s.identifier == "FIELD").unwrap().id;
    renamed.rename_level(row, "FIELD", "YARD").unwrap();
    assert_eq!(renamed.pages[0].regions[0].assigns.location, "YARD");
}

fn rect(x0: f32, y0: f32, x1: f32, y1: f32) -> Vec<P> {
    vec![p(x0, y0), p(x1, y0), p(x1, y1), p(x0, y1)]
}

#[test]
fn outlines_that_overlap_along_shared_edge_lines_or_are_equal_overlap() {
    // Side by side at the same height, half on top of each other: no edge crosses another.
    assert!(overlaps(&rect(0.0, 0.0, 100.0, 80.0), &rect(50.0, 0.0, 150.0, 80.0)));
    assert!(overlaps(&rect(0.0, 0.0, 10.0, 10.0), &rect(5.0, 0.0, 15.0, 10.0)));
    // The same outline twice (a doubled command or a paste in place).
    assert!(overlaps(&rect(0.0, 0.0, 10.0, 10.0), &rect(0.0, 0.0, 10.0, 10.0)));
    // Touching on a common edge, or nested touching an edge: no overlap.
    assert!(!overlaps(&rect(0.0, 0.0, 100.0, 80.0), &rect(100.0, 0.0, 200.0, 80.0)));
    assert!(!overlaps(&rect(0.0, 0.0, 100.0, 80.0), &rect(0.0, 0.0, 50.0, 80.0)));
    assert!(!overlaps(&rect(0.0, 0.0, 10.0, 10.0), &rect(20.0, 0.0, 30.0, 10.0)));
}

#[test]
fn of_two_equal_regions_structure_and_values_come_from_the_same_one() {
    let mut prj = Project::default();
    properties::define(&mut prj, crate::model::properties::PropDef { key: "user.zone".into(), name: "Zone".into(), class: crate::model::properties::ObjectClass::Function, inherit_from_region: true, ..Default::default() }).unwrap();
    let id = prj.new_id();
    // On the common edge of two regions of the same size.
    prj.pages[0].symbols.push(crate::model::SymbolInst { id, sym: "coil".into(), pos: p(100.0, 40.0), ..Default::default() });
    let mut z1 = region(7, rect(0.0, 0.0, 100.0, 80.0), "Z1");
    z1.values.insert("user.zone".into(), "1".into());
    let mut z2 = region(3, rect(100.0, 0.0, 200.0, 80.0), "Z2");
    z2.values.insert("user.zone".into(), "2".into());
    for order in [vec![z1.clone(), z2.clone()], vec![z2, z1]] {
        prj.pages[0].regions = order;
        let pg = &prj.pages[0];
        // The lower id wins, whatever the order of the list.
        assert_eq!(pg.regions_at(p(100.0, 40.0))[0].id, 3);
        assert_eq!(structure::scope(pg, p(100.0, 40.0)).location, "Z2");
        assert_eq!(structure::innermost_giver(pg, p(100.0, 40.0)), Some(structure::Giver::Region(3)));
        assert_eq!(properties::get(&prj, &Object::Function(id), "user.zone"), "2");
    }
    // A region and a structure box of the same size: the region is the inner one.
    let mut pg = Project::default().pages.remove(0);
    pg.regions.push(region(9, rect(0.0, 0.0, 10.0, 10.0), "R"));
    pg.structure_boxes.push(structure::StructureBox { id: 1, a: p(0.0, 0.0), b: p(10.0, 10.0), structure: Dt { location: "B".into(), ..Default::default() }, ..Default::default() });
    assert_eq!(structure::scope(&pg, p(5.0, 5.0)).location, "R");
}

#[test]
fn the_source_of_an_aspect_given_by_a_region_is_the_region() {
    let mut pg = Project::default().pages.remove(0);
    pg.function = "SYS".into();
    pg.location = "CAB1".into();
    pg.structure_boxes.push(structure::StructureBox { id: 1, a: p(0.0, 0.0), b: p(200.0, 150.0), structure: Dt { location: "CAB2".into(), ..Default::default() }, ..Default::default() });
    pg.regions.push(region(2, rect(10.0, 10.0, 60.0, 60.0), "FIELD"));
    let sources = structure::sources(&pg, p(30.0, 30.0), "=SYS+FIELD-K1");
    assert_eq!(sources[1], (Aspect::Location, "FIELD".to_string(), structure::Source::Region(2)));
    assert_eq!(sources[0].2, structure::Source::Page);
    assert_eq!(structure::sources(&pg, p(100.0, 100.0), "=SYS+CAB2-K1")[1].2, structure::Source::Box(1));
    // The device belongs to the region nested in the box, not to the box.
    assert_eq!(structure::innermost_giver(&pg, p(30.0, 30.0)), Some(structure::Giver::Region(2)));
    assert_eq!(structure::innermost_giver(&pg, p(100.0, 100.0)), Some(structure::Giver::Box(1)));
}

#[test]
fn a_region_with_values_only_gives_no_structure() {
    let mut pg = Project::default().pages.remove(0);
    let mut r = region(1, rect(0.0, 0.0, 10.0, 10.0), "");
    r.values.insert("user.zone".into(), "Z1".into());
    pg.regions.push(r);
    assert!(!structure::has_givers(&pg));
    assert_eq!(structure::innermost_giver(&pg, p(5.0, 5.0)), None);
    pg.regions[0].assigns.location = "FIELD".into();
    assert!(structure::has_givers(&pg));
}

#[test]
fn renaming_and_removing_a_property_reaches_its_region_values() {
    use crate::model::properties::{DataType, ObjectClass, PropDef};
    let mut prj = Project::default();
    let zone = PropDef { key: "user.zone".into(), name: "Zone".into(), class: ObjectClass::Function, inherit_from_region: true, ..Default::default() };
    properties::define(&mut prj, zone.clone()).unwrap();
    let mut r = region(1, rect(0.0, 0.0, 100.0, 100.0), "");
    r.values.insert("user.zone".into(), "Z1".into());
    prj.pages[0].regions.push(r);
    // Values held by a region only still guard a change of the type.
    let quantity = PropDef { ty: DataType::Quantity, unit_group: "power".into(), ..zone.clone() };
    assert!(properties::define(&mut prj, quantity).unwrap_err().contains("has values"));
    let id = properties::def(&prj, "user.zone").unwrap().id;
    assert_eq!(crate::schema::rename(&mut prj, id, "user.area").unwrap(), 1);
    assert_eq!(prj.pages[0].regions[0].values.get("user.area").map(String::as_str), Some("Z1"));
    assert!(!prj.pages[0].regions[0].values.contains_key("user.zone"));
    // Undefined, the region keeps the value hidden; restored, the value is back.
    assert_eq!(properties::undefine(&mut prj, "user.area").unwrap(), 1);
    assert_eq!(prj.pages[0].regions[0].values.get("user.area").map(String::as_str), Some("Z1"));
}

#[test]
fn a_region_value_comes_back_with_its_restored_definition_and_only_if_it_fits() {
    use crate::model::properties::{DataType, ObjectClass, PropDef};
    let mut prj = Project::default();
    let zone = PropDef { key: "user.zone".into(), name: "Zone".into(), class: ObjectClass::Function, inherit_from_region: true, indices: 2, ..Default::default() };
    properties::define(&mut prj, zone.clone()).unwrap();
    let id = prj.new_id();
    prj.pages[0].symbols.push(crate::model::SymbolInst { id, sym: "coil".into(), pos: p(30.0, 30.0), ..Default::default() });
    let mut r = region(1, square(0.0, 0.0, 100.0), "");
    r.values.insert("user.zone[1]".into(), "Z1".into());
    r.values.insert("user.zone[2]".into(), "12".into());
    prj.pages[0].regions.push(r);
    let obj = Object::Function(id);
    assert_eq!(properties::get(&prj, &obj, "user.zone[1]"), "Z1");
    // Undefine hides the indexed values; the restored definition takes them again.
    assert_eq!(properties::undefine(&mut prj, "user.zone").unwrap(), 2);
    assert_eq!(properties::get(&prj, &obj, "user.zone[1]"), "");
    properties::define(&mut prj, zone.clone()).unwrap();
    assert_eq!(properties::get(&prj, &obj, "user.zone[1]"), "Z1");
    // A rename reaches them whatever their index.
    let pid = properties::def(&prj, "user.zone").unwrap().id;
    assert_eq!(crate::schema::rename(&mut prj, pid, "user.area").unwrap(), 2);
    assert_eq!(prj.pages[0].regions[0].values.keys().cloned().collect::<Vec<_>>(), ["user.area[1]", "user.area[2]"]);
    // A new definition of the key as a number keeps only the value that is one.
    properties::undefine(&mut prj, "user.area").unwrap();
    properties::define(&mut prj, PropDef { key: "user.area".into(), ty: DataType::Integer, ..zone }).unwrap();
    assert_eq!(prj.pages[0].regions[0].values.keys().cloned().collect::<Vec<_>>(), ["user.area[2]"]);
}

#[test]
fn of_two_equal_structure_boxes_the_later_one_wins_as_before_regions() {
    use crate::structure::StructureBox;
    let mut pg = Project::default().pages.remove(0);
    let b = |id: u64, location: &str| StructureBox { id, a: p(0.0, 0.0), b: p(50.0, 50.0), structure: Dt { location: location.into(), ..Default::default() }, ..Default::default() };
    pg.structure_boxes = vec![b(10, "A"), b(20, "B")];
    assert_eq!(structure::scope(&pg, p(25.0, 25.0)).location, "B");
    assert_eq!(structure::innermost_giver(&pg, p(25.0, 25.0)), Some(structure::Giver::Box(20)));
    // The order of the list decides, not the id.
    pg.structure_boxes.reverse();
    assert_eq!(structure::scope(&pg, p(25.0, 25.0)).location, "A");
    // A region of the same size comes before both.
    pg.regions.push(region(5, square(0.0, 0.0, 50.0), "R"));
    assert_eq!(structure::scope(&pg, p(25.0, 25.0)).location, "R");
}

#[test]
fn a_region_traced_over_a_box_gives_the_box_what_it_gives_its_devices() {
    use crate::structure::StructureBox;
    let mut pg = Project::default().pages.remove(0);
    let bx = StructureBox { id: 10, a: p(0.0, 0.0), b: p(100.0, 80.0), structure: Dt { function: "F1".into(), ..Default::default() }, ..Default::default() };
    pg.structure_boxes = vec![bx.clone()];
    pg.regions.push(region(5, vec![p(0.0, 0.0), p(100.0, 0.0), p(100.0, 80.0), p(0.0, 80.0)], "L1"));
    let at_centre = structure::scope(&pg, p(50.0, 40.0));
    assert_eq!((at_centre.function.as_str(), at_centre.location.as_str()), ("F1", "L1"));
    assert_eq!(structure::box_scope(&pg, &bx), at_centre);
}

#[test]
fn a_box_without_identifiers_lists_what_lies_in_it() {
    use crate::structure::StructureBox;
    let mut pg = Project::default().pages.remove(0);
    pg.structure_boxes = vec![StructureBox { id: 10, a: p(0.0, 0.0), b: p(100.0, 80.0), ..Default::default() }];
    assert_eq!(structure::innermost_giver(&pg, p(50.0, 40.0)), None);
    assert_eq!(structure::listed_under(&pg, p(50.0, 40.0)), Some(structure::Giver::Box(10)));
    // A region with values only lists nothing: the box stays.
    let mut r = region(5, square(40.0, 30.0, 20.0), "");
    r.values.insert("user.zone".into(), "Z".into());
    pg.regions.push(r);
    assert_eq!(structure::listed_under(&pg, p(50.0, 40.0)), Some(structure::Giver::Box(10)));
}

#[test]
fn a_point_just_outside_the_bounds_but_on_the_edge_is_in_the_region() {
    let mut pg = Project::default().pages.remove(0);
    pg.regions.push(region(1, rect(0.0, 0.0, 100.0, 80.0), "CAB1"));
    let q = p(100.005, 40.0);
    assert!(pg.regions[0].contains(q));
    assert_eq!(pg.regions_at(q).len(), 1);
}

#[test]
fn a_closing_corner_is_left_out_and_far_corners_are_refused() {
    let closed = vec![p(0.0, 0.0), p(100.0, 0.0), p(100.0, 80.0), p(0.0, 80.0), p(0.0, 0.0)];
    assert_eq!(check_polygon(&closed), Err(Fault::Crosses));
    let open = without_closing_corner(closed);
    assert_eq!(open.len(), 4);
    assert!(check_polygon(&open).is_ok());
    // A triangle keeps its corners: three are the least.
    assert_eq!(without_closing_corner(vec![p(0.0, 0.0), p(1.0, 0.0), p(0.0, 0.0)]).len(), 3);
    assert_eq!(check_polygon(&[p(0.0, 0.0), p(2.0e8, 0.0), p(2.0e8, 1000.0)]), Err(Fault::TooFar));
    assert!(Fault::TooFar.message().contains("1000000"));
}

#[test]
fn a_region_without_name_or_identifiers_has_an_empty_title() {
    let r = Region { id: 140_737_488_355_377, polygon: square(0.0, 0.0, 10.0), ..Default::default() };
    assert_eq!(r.title(), "");
    assert_eq!(region(1, square(0.0, 0.0, 10.0), "CAB1").title(), "+CAB1");
}


#[test]
fn only_properties_of_devices_and_functions_without_a_format_take_region_values() {
    use crate::model::properties::{FormatDef, ObjectClass, PropDef};
    let mut prj = Project::default();
    // The flag is dropped where it cannot apply, so that a definition carrying it still saves.
    let cable = PropDef { key: "user.route".into(), name: "Route".into(), class: ObjectClass::Cable, inherit_from_region: true, ..Default::default() };
    properties::define(&mut prj, cable).unwrap();
    assert!(!properties::def(&prj, "user.route").unwrap().inherit_from_region);
    let block = PropDef { key: "user.zone".into(), name: "Zone".into(), class: ObjectClass::Function, inherit_from_region: true, format: FormatDef { text: "\"A\"".into(), ..Default::default() }, ..Default::default() };
    properties::define(&mut prj, block).unwrap();
    assert!(!properties::def(&prj, "user.zone").unwrap().inherit_from_region);
    properties::undefine(&mut prj, "user.zone").unwrap();
    let device = PropDef { key: "user.zone".into(), name: "Zone".into(), class: ObjectClass::Device, inherit_from_region: true, ..Default::default() };
    properties::define(&mut prj, device).unwrap();
    assert!(properties::def(&prj, "user.zone").unwrap().inherit_from_region);
    // Editing the definition later (other name, flag carried along) never fails.
    let renamed = PropDef { name: "Area".into(), ..properties::def(&prj, "user.zone").unwrap().clone() };
    properties::define(&mut prj, renamed).unwrap();
    assert!(properties::def(&prj, "user.zone").unwrap().inherit_from_region);
}

#[test]
fn a_region_value_respects_the_override_levels_of_the_property() {
    use crate::model::properties::{ObjectClass, PropDef};
    let mut prj = Project::default();
    let id = prj.new_id();
    prj.pages[0].symbols.push(crate::model::SymbolInst { id, sym: "coil".into(), pos: p(30.0, 30.0), ..Default::default() });
    let mut r = region(1, square(0.0, 0.0, 100.0), "");
    r.values.insert("user.zone".into(), "REGION".into());
    prj.pages[0].regions.push(r);
    let obj = Object::Function(id);
    // A definition kept to the project: defining drops the flag, and one that still holds it (an
    // older file) takes no region value either, so the project value wins.
    let project_only = PropDef { key: "user.zone".into(), name: "Zone".into(), class: ObjectClass::Function, inherit_from_region: true, override_levels: vec!["project".into()], ..Default::default() };
    properties::define(&mut prj, project_only.clone()).unwrap();
    assert!(!properties::def(&prj, "user.zone").unwrap().inherit_from_region);
    prj.property_db.properties.iter_mut().find(|d| d.key == "user.zone").unwrap().inherit_from_region = true;
    properties::set_project_default(&mut prj, "user.zone", "PROJECT").unwrap();
    assert_eq!(properties::get(&prj, &obj, "user.zone"), "PROJECT");
    // Kept to the function definitions: no region value either.
    let function_only = PropDef { override_levels: vec!["function".into()], ..project_only };
    properties::define(&mut prj, function_only).unwrap();
    assert!(!properties::def(&prj, "user.zone").unwrap().inherit_from_region);
    prj.property_db.properties.iter_mut().find(|d| d.key == "user.zone").unwrap().inherit_from_region = true;
    assert_ne!(properties::get_origin(&prj, &obj, "user.zone").1, Origin::Region);
}

#[test]
fn an_outline_inside_another_must_not_leave_it_between_corners() {
    // A U whose notch is open at the top: a rectangle across the notch has all its corners in the
    // U and no crossing edge, yet its top edge runs through the notch.
    let u = vec![p(0.0, 0.0), p(30.0, 0.0), p(30.0, 30.0), p(20.0, 30.0), p(20.0, 10.0), p(10.0, 10.0), p(10.0, 30.0), p(0.0, 30.0)];
    let across = rect(5.0, 10.0, 25.0, 30.0);
    assert!(!encloses(&u, &across));
    assert!(overlaps(&u, &across));
    assert!(encloses(&u, &rect(0.0, 0.0, 30.0, 10.0)));
    assert!(encloses(&u, &rect(2.0, 12.0, 8.0, 28.0)));
}

#[test]
fn outlines_with_retraced_or_touching_edges_are_refused() {
    // A notch drawn back over its own edge.
    let retraced = vec![p(0.0, 0.0), p(30.0, 0.0), p(30.0, 20.0), p(10.0, 20.0), p(10.0, 10.0), p(20.0, 10.0), p(20.0, 20.0), p(0.0, 20.0)];
    assert!(check_polygon(&retraced).is_err());
    // The outline drawn twice, a corner given twice and a spike back along an edge.
    let mut twice = square(0.0, 0.0, 10.0);
    twice.extend(square(0.0, 0.0, 10.0));
    assert!(check_polygon(&twice).is_err());
    assert!(check_polygon(&[p(0.0, 0.0), p(10.0, 0.0), p(10.0, 0.0), p(10.0, 10.0)]).is_err());
    assert!(check_polygon(&[p(0.0, 0.0), p(10.0, 0.0), p(5.0, 0.0), p(5.0, 10.0)]).is_err());
    // An L stays valid.
    assert!(check_polygon(&[p(0.0, 0.0), p(10.0, 0.0), p(10.0, 5.0), p(5.0, 5.0), p(5.0, 10.0), p(0.0, 10.0)]).is_ok());
}

#[test]
fn an_outline_has_at_most_a_thousand_corners() {
    let circle = |n: usize| {
        (0..n)
            .map(|i| {
                let a = i as f32 / n as f32 * std::f32::consts::TAU;
                p(1000.0 + 900.0 * a.cos(), 1000.0 + 900.0 * a.sin())
            })
            .collect::<Vec<_>>()
    };
    assert!(check_polygon(&circle(MAX_CORNERS)).is_ok());
    assert_eq!(check_polygon(&circle(MAX_CORNERS + 1)), Err(Fault::TooManyCorners));
    assert!(Fault::TooManyCorners.message().contains("1000"));
}

#[test]
fn the_label_lies_inside_the_outline_whatever_corner_it_starts_with() {
    // An L whose first corner is the bottom right and whose top right is cut away.
    let l = Region { polygon: vec![p(10.0, 10.0), p(0.0, 10.0), p(0.0, 0.0), p(5.0, 0.0), p(5.0, 5.0), p(10.0, 5.0)], ..Default::default() };
    assert_eq!(l.label_pos(), p(1.0, 1.0));
    // A triangle without a corner at the top left of its bounds.
    let t = Region { polygon: vec![p(10.0, 0.0), p(10.0, 10.0), p(0.0, 10.0)], ..Default::default() };
    assert!(strictly_inside(&t.polygon, t.label_pos()));
}

#[test]
fn a_window_touches_a_region_only_at_its_outline_or_inside() {
    // An L with the bottom right cut away: a window in the notch touches the bounds only.
    let l = Region { polygon: vec![p(0.0, 0.0), p(10.0, 0.0), p(10.0, 5.0), p(5.0, 5.0), p(5.0, 10.0), p(0.0, 10.0)], ..Default::default() };
    let w = |x0: f32, y0: f32, x1: f32, y1: f32| R { min: p(x0, y0), max: p(x1, y1) };
    assert!(!l.touches(w(7.0, 7.0, 9.0, 9.0)));
    assert!(l.touches(w(4.0, 7.0, 6.0, 9.0)));
    assert!(l.touches(w(1.0, 1.0, 2.0, 2.0)));
    assert!(l.touches(w(-5.0, -5.0, 20.0, 20.0)));
}

#[test]
fn region_values_count_in_the_statistics() {
    use crate::model::properties::{ObjectClass, PropDef};
    let mut prj = Project::default();
    properties::define(&mut prj, PropDef { key: "user.zone".into(), name: "Zone".into(), class: ObjectClass::Function, inherit_from_region: true, ..Default::default() }).unwrap();
    let mut r = region(1, square(0.0, 0.0, 10.0), "");
    r.values.insert("user.zone".into(), "Z1".into());
    prj.pages[0].regions.push(r);
    assert_eq!(properties::statistics(&prj).get(&ObjectClass::Function), Some(&1));
}

#[test]
fn the_outline_distance_is_that_of_the_nearest_edge() {
    let l = Region { polygon: vec![p(0.0, 0.0), p(10.0, 0.0), p(10.0, 5.0), p(5.0, 5.0), p(5.0, 10.0), p(0.0, 10.0)], ..Default::default() };
    assert_eq!(l.outline_distance(p(3.0, 0.0)), 0.0);
    assert_eq!(l.outline_distance(p(7.0, 6.0)), 1.0);
    // Inside, the nearest edge counts too: the closing edge at x = 0.
    assert_eq!(l.outline_distance(p(1.0, 8.0)), 1.0);
    assert_eq!(Region::default().outline_distance(p(0.0, 0.0)), f32::INFINITY);
}

/// Regions review: the structure shown for a region was the one at its label, which a nested
/// region touching its top left corner covers.
#[test]
fn the_structure_of_a_region_is_not_the_one_of_a_region_nested_at_its_label() {
    use crate::structure::StructureBox;
    let mut pg = Project::default().pages.remove(0);
    let (outer, inner) = (region(1, square(0.0, 0.0, 100.0), "A"), region(2, square(0.0, 0.0, 50.0), "B"));
    pg.regions = vec![outer.clone(), inner.clone()];
    assert_eq!(structure::scope(&pg, outer.label_pos()).location, "B");
    assert_eq!(structure::region_scope(&pg, &outer).location, "A");
    assert_eq!(structure::region_scope(&pg, &inner).location, "B");
    // A box nested at the label is left out as well; a box around the region adds its aspects.
    pg.structure_boxes = vec![
        StructureBox { id: 10, a: p(0.0, 0.0), b: p(20.0, 20.0), structure: Dt { location: "C".into(), ..Default::default() }, ..Default::default() },
        StructureBox { id: 11, a: p(0.0, 0.0), b: p(200.0, 200.0), structure: Dt { function: "F".into(), location: "D".into(), ..Default::default() }, ..Default::default() },
    ];
    let s = structure::region_scope(&pg, &outer);
    assert_eq!((s.function.as_str(), s.location.as_str()), ("F", "A"));
}

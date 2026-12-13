use openecraft_analysis::verify;
use openecraft_core::issue::Severity;
use openecraft_core::model::*;
use openecraft_core::sample::demo_project;
use openecraft_core::verify::*;

#[test]
fn demo_project_passes() {
    let v = verify(&demo_project());
    assert!(v.passed(), "{:?}", v.findings);
    assert_eq!(v.count(Severity::Warning), 0, "{:?}", v.findings);
    assert_eq!(v.repairable(), 0);
}

#[test]
fn broken_data_is_found_and_repaired() {
    let mut prj = demo_project();
    let dup = prj.pages[1].symbols[0].id;
    prj.pages[2].texts.push(TextItem { id: dup, text: "dup".into(), ..Default::default() });
    prj.devices.insert("-Q99".into(), DeviceData { description: "gone".into(), ..Default::default() });
    prj.strips.insert("-X99".into(), Default::default());
    openecraft_core::options::define(&mut prj, "Opt", "", "").unwrap();
    let wire = prj.pages[1].wires[0].id;
    openecraft_core::options::assign(&mut prj, "Opt", &[wire]).unwrap();
    prj.pages[1].wires.retain(|w| w.id != wire);
    let name = prj.pages[1].name.clone();
    prj.pages[2].name = name;

    let v = verify(&prj);
    assert!(!v.passed());
    let has = |s: &str| v.findings.iter().any(|f| f.message.contains(s));
    assert!(has("more than once") && has("-Q99") && has("-X99") && has("Opt"));
    assert_eq!(v.repairable(), 4);

    let done = repair(&mut prj);
    assert_eq!(done.len(), 3, "{done:?}");
    let after = verify(&prj);
    assert_eq!(after.repairable(), 0, "{:?}", after.findings);
    assert!(!prj.devices.contains_key("-Q99"));
    // The page name is left to the user: the check `page_numbers` warns about it, the data check does not.
    assert_eq!(after.count(Severity::Warning), 0, "{:?}", after.findings);
    assert!(after.check_warnings > 0);
}

#[test]
fn reference_drawings_that_share_an_id_are_renumbered() {
    let mut prj = demo_project();
    let id = prj.new_id();
    for path in ["a.dxf", "b.dxf"] {
        prj.pages[1].graphics_mut().ref_drawings_mut().push(RefDrawing { id, path: path.into(), ..Default::default() });
    }
    assert!(verify(&prj).findings.iter().any(|f| f.message.contains("more than once")));
    assert_eq!(repair(&mut prj), ["1 duplicate ids renumbered"]);
    let ids: Vec<u64> = prj.pages[1].graphics().ref_drawings().iter().map(|r| r.id).collect();
    assert_ne!(ids[0], ids[1]);
    assert_eq!(verify(&prj).repairable(), 0);
}

#[test]
fn a_repeated_reference_drawing_id_is_renumbered() {
    let mut prj = demo_project();
    let dup = prj.pages[1].symbols[0].id;
    prj.pages[2].graphics_mut().ref_drawings_mut().push(RefDrawing { id: dup, name: "xref".into(), ..Default::default() });
    let twice = |prj: &Project| verify(prj).findings.iter().any(|f| f.message.contains("more than once"));
    assert!(twice(&prj));
    repair(&mut prj);
    assert_ne!(prj.pages[2].graphics().ref_drawings()[0].id, dup);
    assert!(!twice(&prj));
}

#[test]
fn missing_parts_and_unknown_symbols_are_errors() {
    let mut prj = demo_project();
    prj.parts.clear();
    prj.pages[1].symbols[0].sym = "no_such_symbol".into();
    let v = verify(&prj);
    assert!(v.findings.iter().any(|f| f.severity == Severity::Error && f.message.contains("no_such_symbol")));
    assert!(v.findings.iter().any(|f| f.severity == Severity::Error && f.message.contains("not in the project parts")));
    assert!(repair(&mut prj).is_empty());
}

#[test]
fn another_client_number_and_device_ids_are_checked_right() {
    let mut prj = demo_project();
    prj.join_as("Ben").unwrap();
    let id = prj.new_id();
    let pi = prj.pages.iter().position(|p| !p.symbols.is_empty()).unwrap();
    prj.pages[pi].symbols[0].id = id;
    prj.sync_device_ids();
    assert!(verify(&prj).findings.iter().all(|f| f.severity != Severity::Error), "{:?}", verify(&prj).findings);
    // A device id equal to an object id is reported.
    let dup = prj.pages[0].id;
    let tag = prj.names.keys().next().cloned().unwrap();
    prj.names.insert(tag, dup);
    assert!(verify(&prj).findings.iter().any(|f| f.message.contains("more than once")));
}

#[test]
fn a_device_row_under_another_id_than_its_name_is_found_and_repaired() {
    let mut prj = demo_project();
    let tag = prj.devices.keys().next().cloned().unwrap();
    let id = prj.names[tag.as_str()];
    assert!(prj.device_tables_agree() && verify(&prj).findings.iter().all(|f| !f.message.contains("device tables")));
    // A row put in again by its tag alone has an id of its own until something adopts it.
    let row = prj.devices.remove(&tag).unwrap();
    prj.devices.insert(tag.clone(), row);
    assert_ne!(prj.devices.id_of(&tag), Some(id));
    assert!(!prj.device_tables_agree());
    assert!(verify(&prj).findings.iter().any(|f| f.message.contains("device tables") && f.repairable));
    assert!(repair(&mut prj).iter().any(|m| m.contains("device tables")));
    assert!(prj.device_tables_agree());
    assert_eq!(prj.devices.id_of(&tag), Some(id));
}

#[test]
fn a_working_copy_without_objects_of_its_own_passes_and_repairs_above_its_floor() {
    use openecraft_core::objectid::{client_of, counter_of};
    let mut prj = demo_project();
    prj.work_as(&openecraft_core::working_copy::Computer::new(|| 1), "p", 4);
    // No object of its client yet: its counter is 0 and nothing uses it.
    assert_eq!(prj.next_id, 0);
    let v = verify(&prj);
    assert!(v.passed(), "{:?}", v.findings);
    // Ids up to 99 were given on another branch: a repair does not give them again.
    prj.id_floor.0 = 100;
    let dup = prj.pages[1].symbols[0].id;
    prj.pages[2].texts.push(TextItem { id: dup, text: "dup".into(), ..Default::default() });
    repair(&mut prj);
    let new = prj.pages[2].texts.last().unwrap().id;
    assert_eq!((client_of(new), counter_of(new)), (prj.client, 100));
}

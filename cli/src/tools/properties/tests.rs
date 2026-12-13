use super::*;
use crate::testing::*;

fn motor_session() -> (Session, u64) {
    let mut s = new_session();
    let m = run(&mut s, "place_symbol", json!({ "page": "1", "symbol": "motor3", "x": 100, "y": 100 })).unwrap();
    (s, m["id"].as_u64().unwrap())
}

#[test]
fn libraries_are_exported_and_imported() {
    let (mut s, _) = motor_session();
    run(&mut s, "define_property", json!({ "key": "user.zone", "name": "Zone", "class": "device" })).unwrap();
    run(&mut s, "define_function", json!({ "key": "user.coil", "from": "fn.coil" })).unwrap();
    let path = temp_dir("property_library").join("lib.json");
    let path = path.to_string_lossy().to_string();
    run(&mut s, "export_property_library", json!({ "path": path })).unwrap();
    let inline = run(&mut s, "export_property_library", json!({})).unwrap();
    assert_eq!(inline["properties"][0]["key"], "user.zone");

    let mut other = new_session();
    let r = run(&mut other, "import_property_library", json!({ "path": path })).unwrap();
    assert_eq!(r["imported"], 2);
    assert_eq!(run(&mut other, "list_function_definitions", json!({ "filter": "user.coil" })).unwrap().as_array().unwrap().len(), 1);
}

#[test]
fn a_property_library_import_is_one_named_step() {
    let (mut s, _) = motor_session();
    run(&mut s, "define_property", json!({ "key": "user.zone", "name": "Zone", "class": "device" })).unwrap();
    let path = temp_dir("property-library-step").join("lib.json");
    run(&mut s, "export_property_library", json!({ "path": path.to_str().unwrap() })).unwrap();
    let mut other = new_session();
    let r = one_step(&mut other, "import_property_library", json!({ "path": path.to_str().unwrap() }), "import_property_library");
    assert_eq!(r["imported"], 1);
    std::fs::write(&path, "{ not json").unwrap();
    refused(&mut other, "import_property_library", json!({ "path": path.to_str().unwrap() }));
}

#[test]
fn a_property_library_with_an_older_revision_keeps_the_projects_definition_in_a_folder() {
    use openecraft_core::store::{layout, ProjectFolder};
    let dir = temp_dir("property-library-older");
    ProjectFolder::create(&dir.join("plant"), &openecraft_core::sample::demo_project()).unwrap();
    let manifest = std::fs::read_dir(dir.join("plant")).unwrap().flatten().map(|e| e.path()).find(|p| layout::is_manifest(p)).unwrap();
    let mut s = session();
    s.open(manifest.to_str().unwrap()).unwrap();
    run(&mut s, "define_property", json!({ "key": "user.zone", "name": "Zone", "class": "device" })).unwrap();
    let first = dir.join("first.json");
    run(&mut s, "export_property_library", json!({ "path": first.to_str().unwrap() })).unwrap();
    s.edit("rename_property", |p| p.property_db.properties.iter_mut().find(|d| d.key == "user.zone").unwrap().name = "Zone 2".into()).unwrap();
    s.commit();
    // The first revision: left out and named, the project's kept.
    let r = run(&mut s, "import_property_library", json!({ "path": first.to_str().unwrap() })).unwrap();
    assert_eq!((r["imported"].as_u64(), r["older"].clone()), (Some(0), json!(["property:user.zone"])), "{r}");
    let name = |s: &mut Session| s.project().unwrap().property_db.properties.iter().find(|d| d.key == "user.zone").unwrap().name.clone();
    assert_eq!(name(&mut s), "Zone 2");
    // A revision the project does not know: taken as before.
    let text = std::fs::read_to_string(&first).unwrap().replace("\"Zone\"", "\"Zone 3\"");
    let third = dir.join("third.json");
    std::fs::write(&third, text).unwrap();
    let r = run(&mut s, "import_property_library", json!({ "path": third.to_str().unwrap() })).unwrap();
    assert_eq!((r["imported"].as_u64(), r["older"].clone()), (Some(1), json!([])), "{r}");
    assert_eq!(name(&mut s), "Zone 3");
}

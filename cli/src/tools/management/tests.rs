use super::*;
use std::collections::BTreeMap;
use openecraft_core::store::ProjectStore;
use crate::testing::*;
use openecraft_core::model::Project;

fn demo_session() -> Session {
    let mut s = session();
    run(&mut s, "new_project", json!({ "demo": true })).unwrap();
    s
}

fn save_project(dir: &Path, file: &str, name: &str, company: &str) -> String {
    let mut prj = Project::new_default();
    prj.info.name = name.into();
    prj.info.company = company.into();
    let path = dir.join(file);
    std::fs::write(&path, prj.to_json()).unwrap();
    path.display().to_string()
}

#[test]
fn projects_are_indexed_searched_and_changed_in_batch() {
    let dir = temp_dir("mgmt-index");
    std::fs::create_dir_all(dir.join("sub")).unwrap();
    let a = save_project(&dir, "a.oec", "Line A", "ACME");
    save_project(&dir.join("sub"), "b.oec", "Line B", "Other");
    std::fs::write(dir.join("notes.txt"), "x").unwrap();
    let mut s = session();
    let db = dir.join("db.json");
    let out = run(&mut s, "index_projects", json!({ "folder": dir.display().to_string(), "database": db.display().to_string(), "verify": true })).unwrap();
    assert_eq!(out["total"], 2);
    assert_eq!(out["projects"][0]["verified"], json!([0, 0]));

    let found = run(&mut s, "search_projects", json!({ "database": db.display().to_string(), "query": "company=acme" })).unwrap();
    assert_eq!(found.as_array().unwrap().len(), 1);
    assert_eq!(found[0]["path"], a);
    let found = run(&mut s, "search_projects", json!({ "folder": dir.display().to_string(), "query": "line" })).unwrap();
    assert_eq!(found.as_array().unwrap().len(), 2);
    // Without database or folder the current folder is searched.
    assert!(run(&mut s, "search_projects", json!({ "query": "nothing-matches-this" })).unwrap().as_array().unwrap().is_empty());

    let dry = run(&mut s, "batch_project_properties", json!({ "folder": dir.display().to_string(), "set": { "creator": "NS", "plant": "North" }, "dry_run": true })).unwrap();
    assert_eq!(dry.as_array().unwrap().len(), 2);
    assert_eq!(dry[0]["written"], false);
    let out = run(&mut s, "batch_project_properties", json!({ "folder": dir.display().to_string(), "query": "company=ACME", "set": { "creator": "NS" }, "replace": "name", "find": "Line", "with": "Conveyor" })).unwrap();
    assert_eq!(out.as_array().unwrap().len(), 1);
    assert_eq!(out[0]["written"], true);
    assert_eq!(out[0]["changes"].as_array().unwrap().len(), 2);
    let changed = Project::from_json(&std::fs::read_to_string(&a).unwrap()).unwrap();
    assert_eq!((changed.info.name.as_str(), changed.info.creator.as_str()), ("Conveyor A", "NS"));
    assert!(run(&mut s, "batch_project_properties", json!({ "folder": dir.display().to_string() })).is_err());
    assert!(run(&mut s, "batch_project_properties", json!({ "set": { "a": "b" } })).is_err());
}

#[test]
fn projects_are_archived_converted_and_verified() {
    let dir = temp_dir("mgmt-archive");
    let mut s = demo_session();
    let v = run(&mut s, "check_project_data", json!({})).unwrap();
    assert_eq!(v["passed"], true);
    s.edit("", |p| { p.devices.insert("-Q99".into(), Default::default()); }).unwrap();
    let v = run(&mut s, "check_project_data", json!({ "repair": true })).unwrap();
    assert_eq!(v["repaired"].as_array().unwrap().len(), 1);

    let path = dir.join("demo.oecz").display().to_string();
    let out = run(&mut s, "archive_project", json!({ "path": path, "comment": "Handover", "compact": true })).unwrap();
    assert_eq!(out["files"][0], "project.oecp");
    let info = run(&mut s, "archive_info", json!({ "path": path })).unwrap();
    assert_eq!((info["name"].as_str(), info["comment"].as_str()), (Some("Demo conveyor"), Some("Handover")));
    let opened = run(&mut s, "open_project", json!({ "path": path, "discard": true })).unwrap();
    assert_eq!(opened["file"], Value::Null);
    assert!(opened.get("conversion").is_none());

    let old = dir.join("old.oec");
    std::fs::write(&old, r#"{ "info": { "name": "Old" }, "pages": [], "next_id": 1 }"#).unwrap();
    let c = run(&mut s, "convert_project", json!({ "path": old.display().to_string() })).unwrap();
    assert_eq!((c["from"].as_u64(), c["to"].as_u64()), (Some(0), Some(u64::from(openecraft_core::model::FORMAT))));
    assert!(std::fs::read_to_string(&old).unwrap().contains(&format!("\"format\": {}", openecraft_core::model::FORMAT)));
    // The original is kept beside it.
    assert!(std::fs::read_to_string(dir.join("old.oec.format0.bak")).unwrap().contains("\"name\": \"Old\""));
    let c = run(&mut s, "convert_project", json!({ "path": path })).unwrap();
    assert!(c["output"].as_str().unwrap().ends_with("demo.oec"));
}

#[test]
fn projects_are_converted_between_file_folder_split_and_archive() {
    let dir = temp_dir("mgmt-split");
    let mut s = session();
    let demo = openecraft_core::sample::demo_project();
    let file = dir.join("demo.oec");
    std::fs::write(&file, demo.to_json()).unwrap();

    // A split project gets a folder of its own next to the file.
    let c = run(&mut s, "convert_project", json!({ "path": file.display().to_string(), "format": "oecp" })).unwrap();
    let index = dir.join("demo").join("demo.oecp");
    assert_eq!(c["output"], index.display().to_string());
    assert!(dir.join("demo/pages").is_dir());
    let opened = run(&mut s, "open_project", json!({ "path": index.display().to_string() })).unwrap();
    assert_eq!(opened["file"], index.display().to_string());
    assert!(s.project().unwrap() == &demo);

    // Back to a project file and into an archive: by format or by the extension.
    let c = run(&mut s, "convert_project", json!({ "path": index.display().to_string(), "format": "oec" })).unwrap();
    let back = dir.join("demo").join("demo.oec");
    assert_eq!(c["output"], back.display().to_string());
    assert!(Project::from_json(&std::fs::read_to_string(&back).unwrap()).unwrap() == demo);
    let archive = dir.join("demo.oecz").display().to_string();
    run(&mut s, "convert_project", json!({ "path": index.display().to_string(), "output": archive })).unwrap();
    assert_eq!(run(&mut s, "archive_info", json!({ "path": archive })).unwrap()["name"], demo.info.name.as_str());
    let other = dir.join("other").join("p.oecp").display().to_string();
    run(&mut s, "convert_project", json!({ "path": archive, "output": other })).unwrap();
    assert!(openecraft_core::store::FolderStore::open(Path::new(&other)).unwrap().load().unwrap().project == demo);
    // A project folder: a folder of its own next to the file, opened through its manifest.
    let manifest = dir.join("folder").join("demo.oecproj");
    let c = run(&mut s, "convert_project", json!({ "path": file.display().to_string(), "output": manifest.display().to_string() })).unwrap();
    assert_eq!(c["output"], manifest.display().to_string());
    run(&mut s, "open_project", json!({ "path": manifest.display().to_string() })).unwrap();
    assert!(s.project().unwrap() == &demo);
    assert!(run(&mut s, "convert_project", json!({ "path": file.display().to_string(), "format": "zip" })).unwrap_err().contains("zip"));

    // Split projects are found and changed like project files.
    std::fs::remove_file(&back).unwrap();
    let found = run(&mut s, "search_projects", json!({ "folder": dir.join("demo").display().to_string(), "query": "" })).unwrap();
    assert_eq!(found.as_array().unwrap().len(), 1);
    assert_eq!((found[0]["path"].as_str(), found[0]["pages"].as_u64()), (index.to_str(), Some(demo.pages.len() as u64)));
    let out = run(&mut s, "batch_project_properties", json!({ "files": index.display().to_string(), "set": { "creator": "NS" } })).unwrap();
    assert_eq!(out[0]["written"], true);
    assert_eq!(openecraft_core::store::FolderStore::open(&index).unwrap().load().unwrap().project.info.creator, "NS");
    let out = run(&mut s, "batch_project_properties", json!({ "files": index.display().to_string(), "set": { "creator": "NS" } })).unwrap();
    assert_eq!(out[0]["written"], false);

    // A template may be a split project.
    run(&mut s, "new_project", json!({ "template": index.display().to_string(), "discard": true })).unwrap();
    assert_eq!(s.project().unwrap().pages.len(), demo.pages.len());
}

#[test]
fn files_of_a_split_project_are_merged_for_git() {
    let dir = temp_dir("mgmt-merge");
    let file = |name: &str, content: &str| {
        let path = dir.join(name);
        std::fs::write(&path, content).unwrap();
        path.display().to_string()
    };
    let mut s = session();
    let base = file("base", r#"{"id":1,"name":"1","symbols":[{"id":2,"tag":"-K1"}]}"#);
    let ours = file("ours", r#"{"id":1,"name":"2","symbols":[{"id":2,"tag":"-K1"}]}"#);
    let theirs = file("theirs", r#"{"id":1,"name":"1","symbols":[{"id":2,"tag":"-Q1"}]}"#);
    let out = run(&mut s, "merge_project_file", json!({ "base": base, "ours": ours, "theirs": theirs, "name": "pages/1.json" })).unwrap();
    assert_eq!(out["conflicts"], json!([]));
    assert_eq!(std::fs::read_to_string(&ours).unwrap(), "{\n  \"id\": 1,\n  \"name\": \"2\",\n  \"symbols\": [\n    {\n      \"id\": 2,\n      \"tag\": \"-Q1\"\n    }\n  ]\n}\n");

    // A conflict fails the command (git then marks the file); the file keeps our value.
    let theirs = file("theirs", r#"{"id":1,"name":"3","symbols":[{"id":2,"tag":"-Q1"}]}"#);
    let err = run(&mut s, "merge_project_file", json!({ "base": base, "ours": ours, "theirs": theirs, "name": "pages/1.json" })).unwrap_err();
    assert!(err.contains("pages/1.json") && err.contains("name"), "{err}");
    assert!(std::fs::read_to_string(&ours).unwrap().contains("\"name\": \"2\""));

    // The name of the file says what it is: the id counter takes the larger value.
    let (base, ours, theirs) = (file("base", "10\n"), file("ours", "15\n"), file("theirs", "12\n"));
    run(&mut s, "merge_project_file", json!({ "base": base, "ours": ours, "theirs": theirs, "name": "data/next_id.json" })).unwrap();
    assert_eq!(std::fs::read_to_string(&ours).unwrap(), "15\n");
}

#[test]
fn the_merge_driver_refuses_a_client_file_of_two_computers() {
    let dir = temp_dir("mgmt-merge-client");
    let mut s = session();
    let file = |name: &str, text: &str| {
        let path = dir.join(name);
        std::fs::write(&path, text).unwrap();
        path.display().to_string()
    };
    let client = |computer: &str| format!("{{\n  \"number\": 12,\n  \"name\": \"working copy\",\n  \"computer\": \"{computer}\"\n}}\n");
    let (base, ours, theirs) = (file("base", ""), file("ours", &client("aaaa")), file("theirs", &client("bbbb")));
    let err = run(&mut s, "merge_project_file", json!({ "base": base, "ours": ours, "theirs": theirs, "name": "data/clients/12.json" })).unwrap_err();
    assert!(err.contains("resolve_client_clash") && err.contains("12") && err.contains("aaaa") && err.contains("bbbb"), "{err}");
    assert_eq!(std::fs::read_to_string(&ours).unwrap(), client("aaaa"), "ours stays as it was");
}

#[test]
fn only_the_files_the_project_reader_needs_are_read_from_git() {
    assert_eq!(project_paths("P.oecproj"), ["P.oecproj", "project.json", "pages", "data", "library", "documents", "models"]);
    assert_eq!(project_paths("plant.oecp"), ["plant.oecp", "pages", "data", "files"]);
    assert!(reads_content("P.oecproj", "p.OECPROJ") && reads_content("P.oecproj", "pages/1.json"));
    assert!(!reads_content("P.oecproj", "documents/sheet.pdf") && !reads_content("plant.oecp", "files/ab12.step"));
}

#[test]
fn the_manifest_is_found_in_a_revision_whatever_its_case() {
    let names = ["Plant.oecproj".to_string(), "pages".to_string()];
    assert_eq!(entry_in(&names, "plant.oecproj"), "Plant.oecproj");
    assert_eq!(entry_in(&names, "Plant.oecproj"), "Plant.oecproj");
    assert_eq!(entry_in(&names, "other.oecproj"), "other.oecproj", "missing: named as asked");
}

#[test]
fn subprojects_are_extracted_and_inserted() {
    let dir = temp_dir("mgmt-sub");
    let mut s = demo_session();
    let path = dir.join("power.oec").display().to_string();
    let out = run(&mut s, "extract_subproject", json!({ "name": "Power", "path": path, "pages": "2" })).unwrap();
    assert_eq!(out["pages"], json!(["2"]));
    let list = run(&mut s, "list_subprojects", json!({})).unwrap();
    assert_eq!(list["subprojects"][0]["out"], true);
    assert!(s.project().unwrap().pages[1].locked);

    let mut sub = session();
    run(&mut sub, "open_project", json!({ "path": path })).unwrap();
    assert_eq!(run(&mut sub, "list_subprojects", json!({})).unwrap()["parent"]["name"], "Power");
    run(&mut sub, "set_project_info", json!({ "description": "edited" })).unwrap();
    run(&mut sub, "save_project", json!({})).unwrap();

    let r = run(&mut s, "insert_subproject", json!({ "path": path })).unwrap();
    assert_eq!((r["pages_removed"].as_u64(), r["pages_inserted"].as_u64()), (Some(1), Some(1)));
    assert!(!s.project().unwrap().pages[1].locked);
    run(&mut s, "extract_subproject", json!({ "name": "Ctrl", "path": dir.join("c.oec").display().to_string(), "pages": "3" })).unwrap();
    let list = run(&mut s, "discard_subproject", json!({ "name": "Ctrl" })).unwrap();
    assert_eq!(list["subprojects"].as_array().unwrap().len(), 1);
    assert!(run(&mut s, "extract_subproject", json!({ "name": "X", "path": dir.join("x.oec").display().to_string() })).is_err());
}

#[test]
fn model_options_hide_and_show_content() {
    let mut s = demo_session();
    run(&mut s, "define_model_option", json!({ "name": "PLC", "description": "With PLC" })).unwrap();
    let pages = s.project().unwrap().pages.len();
    let out = run(&mut s, "assign_model_option", json!({ "name": "PLC", "pages": "4" })).unwrap();
    assert_eq!(out["options"][0]["pages"], 1);
    let out = run(&mut s, "set_model_option", json!({ "name": "PLC", "active": false })).unwrap();
    assert_eq!(out["moved"], 1);
    assert_eq!(s.project().unwrap().pages.len(), pages - 1);
    run(&mut s, "undo", json!({})).unwrap();
    assert_eq!(s.project().unwrap().pages.len(), pages);
    run(&mut s, "set_model_option", json!({ "name": "PLC", "active": false })).unwrap();
    let out = run(&mut s, "unassign_model_option", json!({ "pages": "4" })).unwrap();
    assert_eq!(out["unassigned"], 1);
    assert_eq!(s.project().unwrap().pages.len(), pages);

    run(&mut s, "define_model_option", json!({ "name": "PLC", "condition": "" })).unwrap();
    assert_eq!(run(&mut s, "list_model_options", json!({})).unwrap()[0]["description"], "With PLC");
    assert!(run(&mut s, "define_model_option", json!({ "name": "PLC", "condition": "NOPE=1" })).is_err());
    assert_eq!(run(&mut s, "apply_model_options", json!({})).unwrap()["switched"], json!([]));
    assert!(run(&mut s, "assign_model_option", json!({ "name": "PLC" })).is_err());
    run(&mut s, "remove_model_option", json!({ "name": "PLC" })).unwrap();
    assert_eq!(run(&mut s, "list_model_options", json!({})).unwrap(), json!([]));
}

#[test]
fn parked_pages_of_a_model_option_are_found_by_their_full_name() {
    let mut s = demo_session();
    run(&mut s, "set_page", json!({ "page": "4", "function": "A2" })).unwrap();
    run(&mut s, "define_model_option", json!({ "name": "PLC" })).unwrap();
    run(&mut s, "assign_model_option", json!({ "name": "PLC", "pages": "=A2/4" })).unwrap();
    run(&mut s, "set_model_option", json!({ "name": "PLC", "active": false })).unwrap();
    let out = run(&mut s, "unassign_model_option", json!({ "pages": "=A2/4" })).unwrap();
    assert_eq!(out["unassigned"], 1);
}

#[test]
fn accept_properties_setting_is_set_and_read() {
    let mut s = demo_session();
    let out = run(&mut s, "set_accept_properties_from_macros", json!({})).unwrap();
    assert_eq!(out["accept_properties_from_macros"], "ask");
    let out = run(&mut s, "set_accept_properties_from_macros", json!({ "value": "never" })).unwrap();
    assert_eq!(out["accept_properties_from_macros"], "never");
    assert!(run(&mut s, "set_accept_properties_from_macros", json!({ "value": "maybe" })).is_err());
    assert_eq!(s.project().unwrap().accept_properties_from_macros, openecraft_core::properties::AcceptProperties::Never);
}

#[test]
fn convert_project_upgrades_every_old_fixture_and_keeps_unknown_fields() {
    let dir = temp_dir("mgmt-fixtures");
    let mut s = session();
    let fixtures = [
        include_str!("../../../../crates/openecraft-core/src/archive/fixtures/format0.oec"),
        include_str!("../../../../crates/openecraft-core/src/archive/fixtures/format1.oec"),
        include_str!("../../../../crates/openecraft-core/src/archive/fixtures/format2.oec"),
        include_str!("../../../../crates/openecraft-core/src/archive/fixtures/format3.oec"),
    ];
    for (from, text) in fixtures.iter().enumerate() {
        let mut old: Value = serde_json::from_str(text).unwrap();
        old["x_future"] = json!({ "kept": [1, 2] });
        let file = dir.join(format!("old{from}.oec"));
        std::fs::write(&file, old.to_string()).unwrap();
        let c = run(&mut s, "convert_project", json!({ "path": file.display().to_string() })).unwrap();
        assert_eq!((c["from"].as_u64(), c["to"].as_u64()), (Some(from as u64), Some(u64::from(openecraft_core::model::FORMAT))));
        assert!(!c["steps"].as_array().unwrap().is_empty(), "format {from}");
        let written: Value = serde_json::from_str(&std::fs::read_to_string(&file).unwrap()).unwrap();
        assert_eq!(written["format"], openecraft_core::model::FORMAT);
        assert_eq!(written["x_future"], old["x_future"], "format {from}");
        assert!(dir.join(format!("old{from}.oec.format{from}.bak")).is_file(), "format {from}");
    }
}

#[test]
fn a_batch_writes_no_project_of_an_older_format() {
    let dir = temp_dir("mgmt-batch-older");
    let mut s = session();
    let file = dir.join("old.oec");
    std::fs::write(&file, OLD).unwrap();
    let folder = dir.display().to_string();
    // A dry run writes nothing: it lists the changes.
    let dry = run(&mut s, "batch_project_properties", json!({ "folder": folder, "set": { "creator": "NS" }, "dry_run": true })).unwrap();
    assert!(dry[0].get("error").is_none() && dry[0]["changes"].as_array().unwrap().len() == 1, "{dry}");
    let out = run(&mut s, "batch_project_properties", json!({ "folder": folder, "set": { "creator": "NS" } })).unwrap();
    assert_eq!(out.as_array().unwrap().len(), 1);
    assert!(out[0]["error"].as_str().unwrap().contains("older file format 0"), "{out}");
    // The answer names what upgrades it on the command line.
    assert!(out[0]["upgrade"].as_str().unwrap().contains("convert_project"), "{out}");
    assert_eq!(std::fs::read_to_string(&file).unwrap(), OLD);
    assert!(!dir.join("old.oec.format0.bak").exists());
    // Following it, the batch writes.
    run(&mut s, "convert_project", json!({ "path": file.display().to_string() })).unwrap();
    let out = run(&mut s, "batch_project_properties", json!({ "folder": folder, "set": { "creator": "NS" } })).unwrap();
    assert!(out.as_array().unwrap().iter().any(|o| o["written"] == true), "{out}");
}

#[test]
fn converting_a_split_project_keeps_its_whole_folder() {
    let dir = temp_dir("mgmt-convert-split");
    let mut s = session();
    let index = dir.join("plant").join("plant.oecp");
    run(&mut s, "new_project", json!({ "demo": true, "path": index.display().to_string() })).unwrap();
    make_older(&index);
    let before = relative_bytes(&dir.join("plant"));
    run(&mut s, "convert_project", json!({ "path": index.display().to_string() })).unwrap();
    let backup = dir.join(format!("plant.format{}.bak", openecraft_core::model::FORMAT - 1));
    assert_eq!(relative_bytes(&backup), before);
    assert!(before.iter().any(|(p, _)| p.starts_with("pages")));
}

#[test]
fn an_older_project_folder_is_converted_in_place_and_then_written() {
    let dir = temp_dir("mgmt-convert-folder");
    let manifest = dir.join("plant").join("plant.oecproj");
    let path = manifest.display().to_string();
    let mut s = session();
    run(&mut s, "new_project", json!({ "name": "Plant", "path": path })).unwrap();
    let id = openecraft_core::store::layout::project_key(&manifest);
    drop(s);
    make_older(&dir.join("plant").join("project.json"));
    // `--project` with a change: refused, the folder stays as it is.
    let edit = |expect_ok: bool| {
        let mut s = session();
        s.open(&path).unwrap();
        run(&mut s, "set_project_info", json!({ "company": "ACME" })).unwrap();
        assert_eq!(s.write_back().is_ok(), expect_ok);
    };
    let before = relative_bytes(&dir.join("plant"));
    edit(false);
    assert_eq!(relative_bytes(&dir.join("plant")), before);
    // convert_project upgrades the folder in place, keeping its project ID.
    let mut s = session();
    let c = run(&mut s, "convert_project", json!({ "path": path })).unwrap();
    assert_eq!(c["from"].as_u64(), Some(u64::from(openecraft_core::model::FORMAT - 1)));
    assert!(dir.join(format!("plant.format{}.bak", openecraft_core::model::FORMAT - 1)).join("project.json").is_file());
    edit(true);
    let mut s = session();
    s.open(&path).unwrap();
    assert_eq!(s.project().unwrap().info.company, "ACME");
    assert_eq!(openecraft_core::store::layout::project_key(&manifest), id);
}

#[test]
fn an_older_archive_converted_in_place_is_kept_first() {
    let dir = temp_dir("mgmt-convert-archive");
    let mut zip = openecraft_core::zip::ZipWriter::new("2024-01-01");
    zip.add("project.oec", OLD.as_bytes());
    let old = zip.finish();
    let file = dir.join("old.oecz");
    std::fs::write(&file, &old).unwrap();
    let mut s = session();
    let out = run(&mut s, "convert_project", json!({ "path": file.display().to_string(), "format": "oecz" })).unwrap();
    assert_eq!(out["from"].as_u64(), Some(0));
    assert_eq!(std::fs::read(dir.join("old.oecz.format0.bak")).unwrap(), old);
    assert_ne!(std::fs::read(&file).unwrap(), old);
    // Converted into a project file beside it, the archive stays as it is and needs no backup.
    let other = dir.join("other.oecz");
    std::fs::write(&other, &old).unwrap();
    run(&mut s, "convert_project", json!({ "path": other.display().to_string() })).unwrap();
    assert_eq!(std::fs::read(&other).unwrap(), old);
    assert!(dir.join("other.oec").is_file());
    assert!(!dir.join("other.oecz.format0.bak").exists());
}

#[test]
fn reorganize_project_keeps_a_backup_and_the_same_project() {
    let dir = temp_dir("mgmt-reorganize");
    let manifest = dir.join("plant").join("plant.oecproj");
    let path = manifest.display().to_string();
    let mut s = session();
    run(&mut s, "new_project", json!({ "demo": true, "path": path })).unwrap();
    let before = s.project().unwrap().clone();
    drop(s);
    make_older(&dir.join("plant").join("project.json"));
    let mut s = session();
    let r = run(&mut s, "reorganize_project", json!({ "path": path })).unwrap();
    assert_eq!(r["from"].as_u64(), Some(u64::from(openecraft_core::model::FORMAT - 1)));
    assert_eq!(r["check"]["passed"], json!(true), "{r}");
    let backup = std::path::PathBuf::from(r["backup"].as_str().unwrap());
    assert!(backup.join("project.json").is_file() && backup.join("plant.oecproj").is_file());
    s.open(&path).unwrap();
    assert_eq!(s.project().unwrap().pages.len(), before.pages.len());
    assert_eq!(s.project().unwrap().info.name, before.info.name);
    // A second run the same day keeps a copy of its own.
    let again = run(&mut s, "reorganize_project", json!({})).unwrap();
    assert_ne!(again["backup"], r["backup"]);
    assert!(run(&mut s, "reorganize_project", json!({ "path": dir.join("x.oec").display().to_string() })).is_err());
}

#[test]
fn projects_are_copied_by_scope_into_a_folder() {
    let dir = temp_dir("mgmt-copy");
    let a = save_project(&dir, "a.oec", "Line A", "ACME");
    let b = save_project(&dir, "b.oec", "Line B", "ACME");
    let to = dir.join("copies");
    let mut s = demo_session();

    // Several projects at once, each stored as its original.
    let out = run(&mut s, "copy_project", json!({ "folder": to.display().to_string(), "files": format!("{a};{b}"), "scope": "header" })).unwrap();
    assert_eq!(out.as_array().unwrap().len(), 2);
    assert!(to.join("a.oec").is_file() && to.join("b.oec").is_file());
    assert_eq!(out[1]["scope"], "header");
    // Nothing is written over.
    let again = run(&mut s, "copy_project", json!({ "folder": to.display().to_string(), "files": a })).unwrap();
    assert!(again[0]["error"].as_str().unwrap().contains("a.oec"));
    assert!(run(&mut s, "copy_project", json!({ "folder": to.display().to_string(), "files": format!("{a};{b}"), "name": "X" })).is_err());

    // The open project, unsaved changes included, under a new name.
    let out = run(&mut s, "copy_project", json!({ "folder": to.display().to_string(), "scope": "interactive", "name": "Line C" })).unwrap();
    let file = out[0]["file"].as_str().unwrap();
    assert!(file.ends_with("Line C.oecproj"), "{file}");
    let (copy, _, _) = openecraft_core::projects::read_path(Path::new(file)).unwrap();
    assert_eq!(copy.info.name, "Line C");
    assert!(copy.pages.iter().all(|p| openecraft_core::project_copy::is_interactive(p.kind)));

    // Names and scopes are checked.
    let bad = run(&mut s, "copy_project", json!({ "folder": to.display().to_string(), "name": "A|B?" })).unwrap_err();
    assert!(bad.contains("| ?"), "{bad}");
    assert!(run(&mut s, "copy_project", json!({ "folder": to.display().to_string(), "scope": "most" })).unwrap_err().contains("most"));
    // An empty folder is refused; an empty name or scope is none.
    assert!(run(&mut s, "copy_project", json!({ "folder": " " })).is_err());
    let out = run(&mut s, "copy_project", json!({ "folder": to.display().to_string(), "files": b, "name": "", "scope": "" }));
    assert!(out.unwrap()[0]["error"].as_str().unwrap_or_default().contains("b.oec"), "b.oec was copied before: refused by its own name");

    // A project folder is copied by the folder it is in.
    let folder = dir.join("Plant");
    openecraft_core::store::ProjectFolderStore::create(&folder.join("Plant.oecproj"), s.project().unwrap()).unwrap();
    let out = run(&mut s, "copy_project", json!({ "folder": to.display().to_string(), "files": folder.display().to_string() })).unwrap();
    assert!(out[0]["file"].as_str().unwrap_or_default().ends_with("Plant.oecproj"), "{out}");

    // Creator and date chosen at creation; a display name may hold any character, only a
    // file named after it is not.
    run(&mut s, "new_project", json!({ "name": "Line 1/2", "creator": "NS", "date": "2026-12-08", "discard": true })).unwrap();
    let info = &s.project().unwrap().info;
    assert_eq!((info.name.as_str(), info.creator.as_str(), info.date.as_str()), ("Line 1/2", "NS", "2026-12-08"));
    run(&mut s, "set_project_info", json!({ "name": "Plant: Hall <A>" })).unwrap();
    assert_eq!(s.project().unwrap().info.name, "Plant: Hall <A>");
    let out = run(&mut s, "copy_project", json!({ "folder": to.display().to_string() })).unwrap();
    assert!(out[0]["file"].as_str().unwrap().ends_with("Plant_ Hall _A_.oecproj"), "{out}");
    // The folder of a project folder holding files already is not written into.
    std::fs::create_dir_all(to.join("Line E")).unwrap();
    std::fs::write(to.join("Line E").join("notes.txt"), "x").unwrap();
    assert!(run(&mut s, "copy_project", json!({ "folder": to.display().to_string(), "name": "Line E" })).unwrap_err().contains("Line E"));
}

#[test]
fn the_copy_of_the_open_archive_is_an_archive_saying_whose_copy_it_is() {
    let dir = temp_dir("mgmt-copy-archive");
    let file = dir.join("plant.oecz");
    let opts = ArchiveOptions { comment: "As built".into(), date: "2026-03-01".into(), ..Default::default() };
    std::fs::write(&file, archive::archive_with(&Project::new_default(), &opts, Vec::new()).unwrap()).unwrap();
    let mut s = session();
    run(&mut s, "open_project", json!({ "path": file.display().to_string(), "discard": true })).unwrap();
    let out = run(&mut s, "copy_project", json!({ "folder": dir.join("copies").display().to_string() })).unwrap();
    let copy = std::fs::read(out[0]["file"].as_str().unwrap()).unwrap();
    let manifest = archive::manifest(&copy).unwrap();
    assert_eq!((manifest.comment.as_str(), manifest.archived.clone()), ("Copy (Entire project) of the archive of 2026-03-01: As built", today()));
}

#[test]
fn a_name_with_dots_or_a_separator_names_a_file_the_files_list_can_give() {
    let dir = temp_dir("mgmt-copy-names");
    let mut s = session();
    run(&mut s, "new_project", json!({ "name": "Line A; B", "creator": "", "date": "", "path": dir.join("Line 4.2").display().to_string(), "discard": true })).unwrap();
    // A path with a dot in its name is still a project folder.
    let manifest = dir.join("Line 4.2.oecproj");
    assert!(openecraft_core::store::layout::is_manifest(&manifest) && manifest.exists(), "{:?}", std::fs::read_dir(&dir).unwrap().flatten().map(|e| e.path()).collect::<Vec<_>>());
    let to = dir.join("copies");
    let out = run(&mut s, "copy_project", json!({ "folder": to.display().to_string(), "name": "Line C.oec" })).unwrap();
    let file = out[0]["file"].as_str().unwrap().to_string();
    assert!(file.ends_with("Line C.oecproj") && !file.contains(".oec."), "{file}");
    // A copy named after the project has no ';' that would split the list of files.
    run(&mut s, "new_project", json!({ "name": "Line A; B", "discard": true })).unwrap();
    let out = run(&mut s, "copy_project", json!({ "folder": to.display().to_string() })).unwrap();
    let file = out[0]["file"].as_str().unwrap().to_string();
    assert!(file.ends_with("Line A_ B.oecproj"), "{file}");
    let again = run(&mut s, "copy_project", json!({ "folder": dir.join("again").display().to_string(), "files": file })).unwrap();
    assert!(again[0]["error"].is_null(), "{again}");
}

#[test]
fn empty_creator_and_date_keep_those_of_the_template() {
    let mut s = session();
    run(&mut s, "new_project", json!({ "template": "Machine", "discard": true })).unwrap();
    let creator = s.project().unwrap().info.creator.clone();
    run(&mut s, "new_project", json!({ "template": "Machine", "creator": " ", "date": "", "discard": true })).unwrap();
    assert_eq!(s.project().unwrap().info.creator, creator);
    run(&mut s, "set_project_info", json!({ "date": "2026-01-02" })).unwrap();
    run(&mut s, "new_project", json!({ "creator": "NS", "date": "2026-12-08", "discard": true })).unwrap();
    assert_eq!((s.project().unwrap().info.creator.as_str(), s.project().unwrap().info.date.as_str()), ("NS", "2026-12-08"));
}

#[test]
fn pages_are_copied_from_another_project_file() {
    let dir = temp_dir("mgmt-copy-pages");
    std::fs::create_dir_all(&dir).unwrap();
    let path = dir.join("demo.oec");
    std::fs::write(&path, openecraft_core::sample::demo_project().to_json()).unwrap();
    let mut s = session();
    run(&mut s, "new_project", json!({})).unwrap();
    let out = run(&mut s, "copy_pages_from_project", json!({ "path": path.display().to_string(), "pages": "2", "after": "1" })).unwrap();
    assert_eq!(out["pages"].as_array().unwrap().len(), 1);
    assert!(out["objects"].as_u64().unwrap() > 0);
    assert!(!out["copied_definitions"]["parts"].as_array().unwrap().is_empty());
    let prj = s.project().unwrap();
    assert_eq!(prj.pages.len(), 2);
    assert!(!prj.pages[1].symbols.is_empty());
    assert_eq!(out["renamed"], json!([]));
    // Copied again, its devices are in the project already: the answer names the new tags.
    let again = run(&mut s, "copy_pages_from_project", json!({ "path": path.display().to_string(), "pages": "2" })).unwrap();
    let renamed = again["renamed"].as_array().unwrap();
    assert!(!renamed.is_empty(), "{again}");
    assert!(renamed.iter().all(|r| r["from"] != r["to"]));
    assert!(run(&mut s, "copy_pages_from_project", json!({ "path": path.display().to_string(), "pages": "99" })).is_err());
}

#[test]
fn pages_chosen_by_structure_skip_those_of_the_panel_layout() {
    let dir = temp_dir("mgmt-copy-structure");
    std::fs::create_dir_all(&dir).unwrap();
    let path = dir.join("demo.oec");
    let mut demo = openecraft_core::sample::demo_project();
    for pg in demo.pages.iter_mut() {
        pg.location = String::new();
        pg.function = String::new();
        pg.installation = String::new();
        pg.assignment = String::new();
        pg.other = String::new();
        pg.product = String::new();
    }
    let schematic = demo.pages.iter().position(|p| p.kind.is_drawing()).unwrap();
    let mounting = demo.pages.iter().position(|p| matches!(p.kind, openecraft_core::model::PageKind::Mounting(_))).unwrap();
    demo.pages[schematic].location = "XCOPY".into();
    demo.pages[mounting].location = "XCOPY".into();
    std::fs::write(&path, demo.to_json()).unwrap();
    let mut s = session();
    run(&mut s, "new_project", json!({})).unwrap();
    let out = run(&mut s, "copy_pages_from_project", json!({ "path": path.display().to_string(), "structure": "+XCOPY" })).unwrap();
    assert_eq!(out["pages"].as_array().unwrap().len(), 1, "{out}");
    assert_eq!(out["skipped"], json!([demo.pages[mounting].name]));
    // Named explicitly, the page of the panel layout is refused.
    let name = demo.pages[mounting].name.clone();
    assert!(run(&mut s, "copy_pages_from_project", json!({ "path": path.display().to_string(), "pages": name })).is_err());
}

#[test]
fn a_relative_path_of_the_source_rebases_its_reference_drawings_from_the_current_folder() {
    let dir = std::path::absolute(temp_dir("mgmt-copy-relative")).unwrap();
    std::fs::create_dir_all(dir.join("src")).unwrap();
    std::fs::create_dir_all(dir.join("dst")).unwrap();
    let mut src = openecraft_core::sample::demo_project();
    let i = src.pages.iter().position(|p| p.kind.is_drawing()).unwrap();
    let id = src.new_id();
    src.pages[i].graphics_mut().ref_drawings_mut().push(openecraft_core::model::RefDrawing { id, path: "refs/plan.dxf".into(), ..Default::default() });
    let name = src.pages[i].name.clone();
    let source = dir.join("src").join("src.oec");
    std::fs::write(&source, src.to_json()).unwrap();
    let target = dir.join("dst").join("main.oec");
    std::fs::write(&target, Project::new_default().to_json()).unwrap();
    // The source named relative to the current folder, the target by its absolute path.
    let cwd = std::env::current_dir().unwrap();
    let Some(relative) = relative_to(&cwd, &source) else { return };
    let mut s = session();
    run(&mut s, "open_project", json!({ "path": target.display().to_string() })).unwrap();
    let out = run(&mut s, "copy_pages_from_project", json!({ "path": relative.display().to_string(), "pages": name })).unwrap();
    assert_eq!(out["unlinked_reference_drawings"], json!([]), "{out}");
    let prj = s.project().unwrap();
    let pg = prj.pages.last().unwrap();
    assert_eq!(pg.graphics().ref_drawings()[0].path, "../src/refs/plan.dxf");
}

/// `to` as a path relative to the folder `from`, when both are on one drive.
fn relative_to(from: &Path, to: &Path) -> Option<std::path::PathBuf> {
    let (a, b): (Vec<_>, Vec<_>) = (from.components().collect(), to.components().collect());
    if a.first() != b.first() {
        return None;
    }
    let common = a.iter().zip(&b).take_while(|(x, y)| x == y).count();
    let mut out = std::path::PathBuf::new();
    for _ in common..a.len() {
        out.push("..");
    }
    b[common..].iter().for_each(|c| out.push(c));
    Some(out)
}

#[test]
fn a_project_folder_converted_to_another_file_keeps_no_open_cache() {
    let dir = temp_dir("mgmt-cache");
    let manifest = dir.join("plant").join("Plant.oecproj");
    ProjectFolderStore::create(&manifest, &openecraft_core::sample::demo_project()).unwrap();
    let cache = dir.join("plant").join(openecraft_core::store::cache::DIR);
    let mut s = session();
    let ctx = openecraft_core::store::cache::Context::new(b"the user's secret", "test build");
    openecraft_core::store::layout::with_open_cache(ctx, || {
        // Converted into a project file: the folder is only read.
        run(&mut s, "convert_project", json!({ "path": manifest.display().to_string(), "format": "oec" })).unwrap();
        assert!(dir.join("plant").join("Plant.oec").is_file());
        assert!(!cache.exists(), "a read for another file writes no open cache");
        // Converted in place: the save writes it.
        run(&mut s, "convert_project", json!({ "path": manifest.display().to_string() })).unwrap();
        assert!(cache.is_dir(), "the save over the folder writes the open cache");
    });
}

/// The files of a project folder after a merge of `ours` and `theirs` from `base` as git
/// merges them with the merge driver ([`merge::merge_files`]), and the conflicts, also the
/// client files the driver refuses ([`merge::client_clash`]).
fn merged_folder(base: &BTreeMap<String, Vec<u8>>, ours: &BTreeMap<String, Vec<u8>>, theirs: &BTreeMap<String, Vec<u8>>) -> (BTreeMap<String, Vec<u8>>, Vec<String>) {
    let (out, mut conflicts) = merge::merge_files(base, ours, theirs);
    conflicts.extend(ours.iter().filter(|(path, o)| theirs.get(*path).is_some_and(|t| merge::client_clash(path, o, t).is_some())).map(|(path, _)| path.clone()));
    (out, conflicts)
}

#[test]
fn a_clash_with_the_other_branch_is_resolved_before_the_merge() {
    let dir = std::env::temp_dir().join(format!("openecraft-cli-clash-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let sh = |args: &[&str]| git(&dir, args, None).map(|out| String::from_utf8_lossy(&out).trim().to_string());
    if let Err(e) = sh(&["init", "-q"]) {
        // CI always has git: there the test must run.
        assert!(std::env::var_os("CI").is_none(), "git is needed: {e}");
        eprintln!("skipped: no git on this computer ({e})");
        return;
    }
    for (key, value) in [("user.name", "test"), ("user.email", "test@example.com"), ("commit.gpgsign", "false"), ("core.autocrlf", "false")] {
        sh(&["config", key, value]).unwrap();
    }
    // The project folder in a folder of the repository.
    let manifest = dir.join("P").join("P.oecproj");
    ProjectFolderStore::create(&manifest, &openecraft_core::sample::demo_project()).unwrap();
    let commit = |message: &str| {
        sh(&["add", "-A"]).unwrap();
        sh(&["commit", "-q", "-m", message]).unwrap();
    };
    commit("base");
    let main = sh(&["rev-parse", "--abbrev-ref", "HEAD"]).unwrap();
    let key = layout::project_key(&manifest).unwrap();
    let (one, two) = (working_copy::Computer::new(|| 1), working_copy::Computer::new(|| 2));
    // Each side a working copy that took the same number, with a page of its own.
    let edit_as = |computer: &working_copy::Computer, page: &str| {
        let mut s = session();
        s.open(&manifest.display().to_string()).unwrap();
        s.edit("work", |prj| {
            prj.work_as(computer, &key, 100);
            let id = prj.new_id();
            prj.pages.push(openecraft_core::model::Page::new(id, page, page, openecraft_core::model::PageKind::Schematic));
        })
        .unwrap();
        s.save(None).unwrap();
        s
    };
    sh(&["checkout", "-q", "-b", "theirs"]).unwrap();
    let theirs_session = edit_as(&two, "T");
    let number = theirs_session.project().unwrap().client;
    commit("theirs");
    sh(&["checkout", "-q", &main]).unwrap();
    let mut s = edit_as(&one, "O");
    assert_eq!(s.project().unwrap().client, number, "the same number");
    commit("ours");
    let clients = |n: u16| dir.join("P").join("data").join("clients").join(format!("{n}.json"));
    assert!(clients(number).is_file());

    // A revision is never read as an option of git.
    for bad in ["--help", "-h", "no-such-branch"] {
        let err = resolve_clash_with(&mut s, bad, &one).unwrap_err();
        assert!(err.contains(bad), "{err}");
    }
    // A squash merge that stopped on the client file leaves no MERGE_HEAD, only files not merged.
    let _ = sh(&["merge", "--squash", "theirs"]);
    assert!(!sh(&["ls-files", "-u"]).unwrap().is_empty(), "the client file is not merged");
    let err = resolve_clash_with(&mut s, "theirs", &one).unwrap_err();
    assert!(err.contains("git reset --merge"), "{err}");
    sh(&["reset", "-q", "--merge"]).unwrap();
    // A merge under way (stopped or not) is aborted first.
    let _ = sh(&["merge", "--no-commit", "--no-ff", "theirs"]);
    assert!(sh(&["rev-parse", "-q", "--verify", "MERGE_HEAD"]).is_ok(), "a merge under way");
    let err = resolve_clash_with(&mut s, "theirs", &one).unwrap_err();
    assert!(err.contains("git merge --abort"), "{err}");
    sh(&["merge", "--abort"]).unwrap();
    let out = resolve_clash_with(&mut s, "theirs", &one).unwrap();
    assert_eq!(out["clash"], json!(true), "{out}");
    let to = out["to"].as_u64().unwrap() as u16;
    assert_eq!((out["from"].as_array().map(|a| a.iter().filter_map(|n| n.as_u64()).collect::<Vec<_>>()), out["renumbered"].as_u64()), (Some(vec![u64::from(number)]), Some(1)));
    s.write_back().unwrap();
    assert!(!clients(number).exists() && clients(to).is_file(), "the client file moved to the new number");
    commit("renumbered");
    // Run again: nothing left to resolve.
    assert_eq!(resolve_clash_with(&mut s, "theirs", &one).unwrap(), json!({ "clash": false }));
    // Opened under another case of its name (where the file system ignores it): found as git keeps it.
    let lower = dir.join("P").join("p.oecproj");
    if lower.is_file() {
        let mut other = session();
        other.open(&lower.display().to_string()).unwrap();
        assert_eq!(resolve_clash_with(&mut other, "theirs", &one).unwrap()["clash"], json!(false));
    }

    // The merge succeeds: no conflict, both pages, no id twice.
    let at = |rev: &str| git_files(&dir.join("P"), rev, &[".".to_string()], &|_| true).unwrap();
    let base = sh(&["merge-base", "HEAD", "theirs"]).unwrap();
    let (files, conflicts) = merged_folder(&at(&base), &at("HEAD"), &at("theirs"));
    assert!(conflicts.is_empty(), "{conflicts:?}");
    let merged = layout::read_files("P.oecproj", &files).unwrap();
    assert!(["T", "O"].iter().all(|name| merged.pages.iter().any(|p| p.name == *name)));
    let ids = merged.object_ids();
    assert_eq!(ids.iter().collect::<std::collections::BTreeSet<_>>().len(), ids.len());
    drop(theirs_session);
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn subprojects_and_copied_pages_are_one_named_step_each_also_where_page_ids_repeat() {
    let dir = temp_dir("subproject-steps");
    // Old files repeat page ids (0 in all of them): whatever worked there still works.
    for repeated in [false, true] {
        let mut prj = openecraft_core::sample::demo_project();
        if repeated {
            prj.pages.iter_mut().for_each(|pg| pg.id = 0);
        }
        let mut s = session();
        s.replace(prj.clone(), None);
        let sub = dir.join(format!("sub-{repeated}.oec")).display().to_string();
        one_step(&mut s, "extract_subproject", json!({ "name": "Power", "path": sub, "pages": "2" }), "extract_subproject");
        one_step(&mut s, "insert_subproject", json!({ "path": sub }), "insert_subproject");
        refused(&mut s, "insert_subproject", json!({ "path": dir.join("missing.oec").display().to_string() }));
        let from = dir.join(format!("from-{repeated}.oec"));
        std::fs::write(&from, prj.to_json()).unwrap();
        let from = from.display().to_string();
        one_step(&mut s, "copy_pages_from_project", json!({ "path": from, "pages": "2" }), "copy_pages_from_project");
        refused(&mut s, "copy_pages_from_project", json!({ "path": from, "pages": "99" }));
    }
}

#[test]
fn a_subproject_whose_step_is_refused_writes_no_file_and_changes_nothing() {
    let dir = temp_dir("subproject-refused");
    let mut prj = openecraft_core::sample::demo_project();
    let id = prj.pages[1].id;
    prj.protection.objects.insert(id, openecraft_core::model::protection::Source::Manual);
    let mut s = session();
    s.replace(prj, None);
    let path = dir.join("sub.oec");
    let e = refused(&mut s, "extract_subproject", json!({ "name": "Power", "path": path.display().to_string(), "pages": "2" }));
    assert!(e.contains("protected"), "{e}");
    assert!(!path.exists(), "no file written");
}

#[test]
fn a_subproject_that_cannot_be_written_takes_its_step_back() {
    let dir = temp_dir("subproject-unwritable");
    let mut s = session();
    s.replace(openecraft_core::sample::demo_project(), None);
    // A folder where the file should be: the write fails after the step was made.
    let path = dir.join("sub.oec");
    std::fs::create_dir_all(&path).unwrap();
    let before = s.project().unwrap().clone();
    assert!(run(&mut s, "extract_subproject", json!({ "name": "Power", "path": path.display().to_string(), "pages": "2" })).is_err());
    assert!(*s.project().unwrap() == before && !s.can_undo(), "the step is taken back");
}

use super::*;
use crate::testing::*;

fn path(p: &std::path::Path) -> &str {
    p.to_str().unwrap()
}

#[test]
fn workspaces_are_saved_copied_listed_and_deleted_in_a_file() {
    let dir = temp_dir("workspaces");
    let ws = dir.join("mine.json");
    let mut s = new_session();
    let saved = run(&mut s, "workspace_save", json!({ "path": path(&ws), "name": " PLC ", "builtin": "panel", "description": "PLC work" })).unwrap();
    assert_eq!(saved, json!({ "name": "PLC", "workspace": "panel", "description": "PLC work" }));
    run(&mut s, "copy_workspace", json!({ "path": path(&ws), "name": "PLC", "to": "Review", "description": "" })).unwrap();
    // Overwritten from another template: the description stays.
    run(&mut s, "workspace_save", json!({ "path": path(&ws), "name": "PLC", "builtin": "review" })).unwrap();
    assert!(run(&mut s, "workspace_save", json!({ "path": path(&ws), "name": "PLC", "builtin": "cockpit" })).is_err());
    let list = run(&mut s, "list_workspaces", json!({ "path": path(&ws) })).unwrap();
    assert_eq!(list["workspaces"], json!([{ "name": "PLC", "workspace": "review", "description": "PLC work" }, { "name": "Review", "workspace": "panel", "description": "" }]));
    assert!(run(&mut s, "copy_workspace", json!({ "path": path(&ws), "name": "PLC", "to": "Review" })).is_err());
    run(&mut s, "delete_workspace", json!({ "path": path(&ws), "name": "Review" })).unwrap();
    assert!(run(&mut s, "delete_workspace", json!({ "path": path(&ws), "name": "Review" })).is_err());
    assert_eq!(run(&mut s, "list_workspaces", json!({ "path": path(&ws) })).unwrap()["workspaces"].as_array().unwrap().len(), 1);
}

#[test]
fn an_exported_workspace_imports_with_what_the_editor_saved() {
    let dir = temp_dir("workspaces_import");
    let (editor, other, out) = (dir.join("editor.json"), dir.join("other.json"), dir.join("out.json"));
    // As the editor writes it: fields the command line does not know stay.
    std::fs::write(&editor, r#"{"kind":"openecraft_workspaces","workspaces":[{"name":"PLC","workspace":"panel","left_tab":"devices","dock":"{\"root\":1}"},{"name":"Wiring","workspace":"wiring"}]}"#).unwrap();
    let mut s = new_session();
    run(&mut s, "workspace_save", json!({ "path": path(&other), "name": "PLC", "builtin": "schematic" })).unwrap();
    let e = run(&mut s, "import_workspaces", json!({ "path": path(&other), "workspaces": path(&editor) })).unwrap_err();
    assert!(e.contains("PLC"), "{e}");
    let r = run(&mut s, "import_workspaces", json!({ "path": path(&other), "workspaces": path(&editor), "conflict": "rename" })).unwrap();
    assert_eq!(r["imported"], json!(["PLC (2)", "Wiring"]));
    run(&mut s, "export_workspaces", json!({ "path": path(&other), "output": path(&out), "names": "PLC (2)" })).unwrap();
    let back: Vec<Raw> = file::from_file(&std::fs::read_to_string(&out).unwrap()).unwrap();
    assert_eq!(back.len(), 1);
    assert_eq!(back[0].0.get("dock"), Some(&json!("{\"root\":1}")));
    assert_eq!(back[0].0.get("left_tab"), Some(&json!("devices")));
    assert!(run(&mut s, "export_workspaces", json!({ "path": path(&other), "output": path(&out), "names": "Gone" })).is_err());
    run(&mut s, "copy_workspace", json!({ "path": path(&other), "name": "Wiring", "to": "Panel, left" })).unwrap();
    let r = run(&mut s, "export_workspaces", json!({ "path": path(&other), "output": path(&out), "names": "Panel, left" })).unwrap();
    assert_eq!(r["exported"], json!(["Panel, left"]));
    assert!(std::fs::read_dir(&dir).unwrap().all(|e| !e.unwrap().file_name().to_string_lossy().ends_with(".tmp")), "no file is left behind");
    assert!(run(&mut s, "import_workspaces", json!({ "path": path(&other), "workspaces": path(&editor), "conflict": "merge" })).is_err());
}

#[test]
fn a_workspace_is_handed_to_the_editor_to_open() {
    let dir = temp_dir("workspaces_open");
    let (ws, open) = (dir.join("mine.json"), dir.join(file::OPEN_FILE));
    let mut s = new_session();
    run(&mut s, "workspace_save", json!({ "path": path(&ws), "name": "PLC", "builtin": "panel" })).unwrap();
    let args = json!({ "path": path(&ws), "name": "PLC" });
    let r = open_into(&Args(args.as_object().unwrap()), &open).unwrap();
    assert_eq!(r["workspace"]["name"], "PLC");
    let handed: Vec<Raw> = file::from_file(&std::fs::read_to_string(&open).unwrap()).unwrap();
    assert_eq!(handed[0].workspace(), "panel");
    let args = json!({ "path": path(&ws), "name": "Gone" });
    assert!(open_into(&Args(args.as_object().unwrap()), &open).is_err());
}

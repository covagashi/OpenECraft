use super::*;
use crate::testing::*;
use openecraft_core::store::{layout, ProjectFolder};
use serde_json::json;

fn folder_session(name: &str) -> (Session, std::path::PathBuf) {
    let dir = temp_dir(name);
    let mut prj = openecraft_core::sample::demo_project();
    prj.symbols.push(openecraft_core::model::symlib::UserSymbol { key: "user:x".into(), name: "X".into(), ..Default::default() });
    ProjectFolder::create(&dir.join("plant"), &prj).unwrap();
    let file = std::fs::read_dir(dir.join("plant")).unwrap().flatten().map(|e| e.path()).find(|p| layout::is_manifest(p)).unwrap();
    let mut s = session();
    s.open(file.to_str().unwrap()).unwrap();
    (s, dir.join("plant"))
}

#[test]
fn library_history_lists_the_revisions_of_an_item_with_the_author_given() {
    let (mut s, _) = folder_session("library-history");
    s.set_author(Some("Ann Smith".into()));
    for name in ["X 1", "X 2"] {
        s.edit("rename_symbol", |p| p.symbols.iter_mut().find(|u| u.key == "user:x").unwrap().name = name.into()).unwrap();
        s.commit();
    }
    let one = run(&mut s, "library_history", json!({ "kind": "symbol", "key": "user:x" })).unwrap();
    let revisions = one["revisions"].as_array().unwrap();
    assert_eq!(revisions.len(), 2, "{one}");
    assert!(revisions.iter().all(|r| r["author"] == "Ann Smith" && r["front_end"] == "cli" && r["command"] == "rename_symbol"));
    assert_eq!(one["changed"], revisions[1]["time"]);
    assert_eq!(one["hash"], revisions[1]["hash"]);
    assert_eq!(revisions[1]["prev"][0], revisions[0]["hash"]);
    assert_eq!((one["history"].as_bool(), one["outside_history"].as_bool()), (Some(true), Some(false)));
    let all = run(&mut s, "library_history", json!({ "kind": "symbol" })).unwrap();
    assert!(all["items"].as_array().unwrap().iter().all(|i| i["kind"] == "symbol"));
    assert_eq!(all["items"].as_array().unwrap().iter().find(|i| i["key"] == "user:x").unwrap()["revisions"], 2);
    assert!(run(&mut s, "library_history", json!({ "key": "user:x" })).is_err(), "a key needs its kind");
    assert!(run(&mut s, "library_history", json!({ "kind": "nothing" })).is_err());
}

#[test]
fn a_project_not_in_a_folder_has_no_history() {
    let mut s = session();
    run(&mut s, "new_project", json!({ "demo": true })).unwrap();
    let all = run(&mut s, "library_history", json!({})).unwrap();
    assert_eq!(all["history"], false);
    assert!(all["items"].as_array().unwrap().iter().all(|i| i["revisions"] == 0));
}

#[test]
fn the_check_of_a_project_folder_names_damaged_lines_of_its_history() {
    let (mut s, dir) = folder_session("library-history-check");
    let check = run(&mut s, "check", json!({})).unwrap();
    assert!(check.get("warning").is_none(), "{check}");
    std::fs::create_dir_all(dir.join("history/0")).unwrap();
    std::fs::write(dir.join("history/0/2026-12-07-aaaa0000-cli.jsonl"), "not a line\n").unwrap();
    let check = run(&mut s, "check", json!({})).unwrap();
    assert!(check["warning"].as_str().is_some_and(|w| w.contains("could not be read")), "{check}");
    assert_eq!(run(&mut s, "library_history", json!({})).unwrap()["skipped_lines"], 1);
}

#[test]
fn sync_library_keeps_the_newer_item_and_takes_it_the_other_way() {
    let (mut s, dir) = folder_session("library-sync");
    // A copy of the folder made by hand, edited twice by another session.
    let copy = dir.parent().unwrap().join("copy");
    for entry in walk(&dir) {
        let target = copy.join(entry.strip_prefix(&dir).unwrap());
        std::fs::create_dir_all(target.parent().unwrap()).unwrap();
        std::fs::copy(&entry, &target).unwrap();
    }
    let manifest = std::fs::read_dir(&copy).unwrap().flatten().map(|e| e.path()).find(|p| layout::is_manifest(p)).unwrap();
    let mut other = session();
    other.open(manifest.to_str().unwrap()).unwrap();
    for name in ["X 1", "X 2"] {
        other.edit("rename_symbol", |p| p.symbols.iter_mut().find(|u| u.key == "user:x").unwrap().name = name.into()).unwrap();
        other.commit();
    }
    // The copy from the original: the older revision is kept and reported.
    let kept = run(&mut other, "sync_library", json!({ "source": dir.to_str().unwrap() })).unwrap();
    let row = kept["items"].as_array().unwrap().iter().find(|r| r["key"] == "user:x").unwrap().clone();
    assert_eq!((row["case"].as_str(), row["taken"].as_bool()), (Some("older_in_source"), Some(false)), "{kept}");
    // The original from the copy: a dry run changes nothing, the sync takes it as one step.
    let dry = run(&mut s, "sync_library", json!({ "source": copy.to_str().unwrap(), "dry_run": true })).unwrap();
    assert_eq!(dry["taken"], 1, "{dry}");
    assert_eq!(s.project().unwrap().symbols.iter().find(|u| u.key == "user:x").unwrap().name, "X");
    run(&mut s, "sync_library", json!({ "source": copy.to_str().unwrap() })).unwrap();
    assert_eq!(s.project().unwrap().symbols.iter().find(|u| u.key == "user:x").unwrap().name, "X 2");
    let one = run(&mut s, "library_history", json!({ "kind": "symbol", "key": "user:x" })).unwrap();
    let revisions = one["revisions"].as_array().unwrap();
    assert_eq!(revisions.iter().filter(|r| r["command"] == "sync_library").count(), 1, "{one}");
    assert_eq!(revisions.last().unwrap()["command"], "sync_library");
    assert!(run(&mut s, "undo", json!({})).unwrap() != json!(null));
    let again = run(&mut s, "sync_library", json!({ "source": copy.to_str().unwrap(), "dry_run": true })).unwrap();
    assert_eq!(again["items"].as_array().unwrap().iter().find(|r| r["key"] == "user:x").unwrap()["case"], "older_in_source", "{again}");
}

fn walk(dir: &std::path::Path) -> Vec<std::path::PathBuf> {
    let mut found = Vec::new();
    for entry in std::fs::read_dir(dir).unwrap().flatten() {
        if entry.path().is_dir() {
            found.extend(walk(&entry.path()));
        } else {
            found.push(entry.path());
        }
    }
    found
}

#[test]
fn an_edit_the_folder_does_not_hold_yet_is_no_change_outside_the_history() {
    let (mut s, _) = folder_session("library-history-unsaved");
    let rename = |s: &mut Session, name: &str| {
        s.edit("rename_symbol", |p| p.symbols.iter_mut().find(|u| u.key == "user:x").unwrap().name = name.into()).unwrap();
        s.commit();
    };
    rename(&mut s, "X 1");
    s.dry_run = true;
    rename(&mut s, "X 2");
    let one = run(&mut s, "library_history", json!({ "kind": "symbol", "key": "user:x" })).unwrap();
    assert_eq!((one["revisions"].as_array().map(Vec::len), one["outside_history"].as_bool()), (Some(1), Some(false)), "{one}");
    assert!(s.history_check().is_empty());
}

use super::*;
use openecraft_core::store::ProjectFolder;
use crate::testing::{session, temp_dir};

#[test]
fn tools_need_an_open_project() {
    let mut s = session();
    assert!(s.project().is_err());
    assert!(s.save(None).is_err());
    assert!(s.undo().is_err());
    assert!(!s.unsaved());
}

#[test]
fn new_project_is_unsaved_until_written() {
    let dir = temp_dir("session-save");
    let mut s = session();
    s.replace(Project::default(), None);
    assert!(s.unsaved());
    assert!(s.save(None).is_err(), "no file yet");
    let file = dir.join("a.oec");
    s.save(Some(file.to_str().unwrap())).unwrap();
    assert!(!s.unsaved());
    assert_eq!(s.path.as_deref(), Some(file.as_path()));

    s.edit("", |p| p.info.name = "Changed".into()).unwrap();
    assert!(s.unsaved());
    s.save(None).unwrap();

    let mut other = session();
    other.open(file.to_str().unwrap()).unwrap();
    assert_eq!(other.project().unwrap().info.name, "Changed");
    assert!(!other.unsaved());
}

#[test]
fn split_projects_are_saved_in_place() {
    let dir = temp_dir("session-split");
    let mut s = session();
    s.replace(openecraft_core::sample::demo_project(), None);
    let index = dir.join("demo.oecp");
    s.save(Some(index.to_str().unwrap())).unwrap();
    assert!(!s.unsaved());
    let page = dir.join("pages").join(format!("{}.json", s.project().unwrap().pages[0].id));
    assert!(page.is_file());

    let mut other = session();
    other.open(index.to_str().unwrap()).unwrap();
    assert!(other.project().unwrap() == s.project().unwrap());
    assert_eq!((other.path.as_deref(), other.archive.as_deref()), (Some(index.as_path()), None));
    // The command line writes changes back: only the files that changed.
    let before = std::fs::read(&page).unwrap();
    other.edit("", |p| p.info.name = "Changed".into()).unwrap();
    other.write_back().unwrap();
    assert_eq!(std::fs::read(&page).unwrap(), before);
    assert!(std::fs::read_to_string(&index).unwrap().contains("Changed"));
    assert!(!other.unsaved());
}

#[test]
fn a_save_keeps_the_changes_another_program_made_to_a_split_project() {
    let dir = temp_dir("session-foreign");
    let index = dir.join("demo.oecp");
    let mut mine = session();
    mine.replace(openecraft_core::sample::demo_project(), None);
    mine.save(Some(index.to_str().unwrap())).unwrap();
    // A colleague's change arrives while the project is open (git pull).
    let mut theirs = session();
    theirs.open(index.to_str().unwrap()).unwrap();
    theirs.edit("", |p| p.pages[1].description = "Theirs".into()).unwrap();
    theirs.save(None).unwrap();

    mine.edit("", |p| p.pages[2].description = "Mine".into()).unwrap();
    mine.commit();
    mine.save(None).unwrap();
    // Both changes are in the folder and in the project.
    let pages = &mine.project().unwrap().pages;
    assert_eq!((pages[1].description.as_str(), pages[2].description.as_str()), ("Theirs", "Mine"));
    assert!(!mine.unsaved());
    // Undo takes back our change, not theirs.
    assert!(mine.can_undo());
    mine.undo().unwrap();
    let pages = &mine.project().unwrap().pages;
    assert_eq!((pages[1].description.as_str(), pages[2].description == "Mine"), ("Theirs", false));
    mine.redo().unwrap();
    assert!(!mine.unsaved());
    let mut check = session();
    check.open(index.to_str().unwrap()).unwrap();
    assert!(check.project().unwrap() == mine.project().unwrap());

    // The same page changed by both: nothing is overwritten.
    theirs.open(index.to_str().unwrap()).unwrap();
    theirs.edit("", |p| p.pages[1].description = "Theirs again".into()).unwrap();
    theirs.save(None).unwrap();
    mine.edit("", |p| p.pages[1].description = "Mine too".into()).unwrap();
    let err = mine.save(None).unwrap_err();
    assert!(err.contains("pages/"), "{err}");
    check.open(index.to_str().unwrap()).unwrap();
    assert_eq!(check.project().unwrap().pages[1].description, "Theirs again");
    // Under another name the project can still be saved.
    mine.save(Some(dir.join("mine").join("demo.oecp").to_str().unwrap())).unwrap();
}

#[test]
fn open_reports_unreadable_and_invalid_files() {
    let dir = temp_dir("session-open");
    let mut s = session();
    assert!(s.open(dir.join("missing.oec").to_str().unwrap()).unwrap_err().starts_with("Cannot read"));
    let bad = dir.join("bad.oec");
    std::fs::write(&bad, "not json").unwrap();
    assert!(s.open(bad.to_str().unwrap()).unwrap_err().starts_with("Not a valid project file"));
    assert!(s.open(dir.join("missing.oecp").to_str().unwrap()).unwrap_err().starts_with("Cannot read"));
}

#[test]
fn every_commit_is_one_undo_step() {
    let mut s = session();
    s.replace(Project::default(), None);
    assert!(!s.can_undo());
    s.edit("", |p| p.info.name = "A".into()).unwrap();
    s.commit();
    s.edit("", |p| p.info.name = "B".into()).unwrap();
    s.commit();
    assert!(s.undo().unwrap());
    assert_eq!(s.project().unwrap().info.name, "A");
    assert!(s.undo().unwrap());
    assert!(!s.undo().unwrap(), "nothing left to undo");
    assert!(s.redo().unwrap());
    assert_eq!(s.project().unwrap().info.name, "A");
}

#[test]
fn project_folders_open_and_save_through_their_manifest() {
    let dir = temp_dir("session-oecproj");
    let mut s = session();
    s.replace(openecraft_core::sample::demo_project(), None);
    ProjectFolder::create(&dir.join("plant"), s.project().unwrap()).unwrap();
    let file = std::fs::read_dir(dir.join("plant")).unwrap().flatten().map(|e| e.path()).find(|p| layout::is_manifest(p)).unwrap();
    s.open(file.to_str().unwrap()).unwrap();
    assert!(!s.unsaved());
    s.edit("", |p| p.info.name = "Changed".into()).unwrap();
    s.write_back().unwrap();
    assert!(!s.unsaved());
    let mut other = session();
    other.open(file.to_str().unwrap()).unwrap();
    assert_eq!(other.project().unwrap().info.name, "Changed");
    assert!(ProjectFolder::open(&file).is_ok(), "the manifest is still a manifest");
}

#[test]
fn saving_to_a_new_manifest_makes_a_project_folder() {
    let dir = temp_dir("session-new-oecproj");
    let mut s = session();
    s.replace(openecraft_core::sample::demo_project(), None);
    let path = s.save(Some(dir.join("plant.oecproj").to_str().unwrap())).unwrap();
    assert!(path.is_file() && dir.join("project.json").is_file() && dir.join("pages").is_dir());
    assert!(!s.unsaved());
    let mut other = session();
    other.open(path.to_str().unwrap()).unwrap();
    assert_eq!(other.project().unwrap().pages.len(), s.project().unwrap().pages.len());
}

#[test]
fn edit_commits_one_named_undo_step() {
    let mut s = session();
    s.replace(Project::default(), None);
    s.edit("rename_project", |p| p.info.name = "Renamed".into()).unwrap();
    assert_eq!(s.project().unwrap().info.name, "Renamed");
    assert!(s.can_undo());
    s.undo().unwrap();
    assert_eq!(s.project().unwrap().info.name, Project::default().info.name);
}

#[test]
fn a_project_folder_takes_every_command_without_a_save() {
    let dir = temp_dir("session-per-operation");
    let mut s = session();
    s.replace(openecraft_core::sample::demo_project(), None);
    ProjectFolder::create(&dir.join("plant"), s.project().unwrap()).unwrap();
    let file = std::fs::read_dir(dir.join("plant")).unwrap().flatten().map(|e| e.path()).find(|p| layout::is_manifest(p)).unwrap();
    s.open(file.to_str().unwrap()).unwrap();
    let name = |file: &Path| {
        let mut other = session();
        other.open(file.to_str().unwrap()).unwrap();
        other.project().unwrap().info.name.clone()
    };
    s.edit("", |p| p.info.name = "Changed".into()).unwrap();
    s.commit();
    assert!(!s.unsaved(), "written by the commit, no save_project");
    assert_eq!(name(&file), "Changed");
    assert!(s.undo().unwrap());
    assert!(!s.unsaved());
    assert_ne!(name(&file), "Changed", "undo writes the inverse change");
    assert!(s.redo().unwrap());
    assert_eq!(name(&file), "Changed");
}

#[test]
fn a_file_project_stays_unsaved_after_a_commit() {
    let dir = temp_dir("session-per-operation-file");
    let mut s = session();
    s.replace(Project::default(), None);
    let file = dir.join("a.oec");
    s.save(Some(file.to_str().unwrap())).unwrap();
    s.edit("", |p| p.info.name = "Changed".into()).unwrap();
    s.commit();
    assert!(s.unsaved());
}

#[test]
fn a_save_over_a_project_file_another_version_rewrote_is_refused() {
    let dir = temp_dir("session-save-newer");
    let file = dir.join("plant.oec");
    let mut s = session();
    s.replace(Project::default(), None);
    s.save(Some(file.to_str().unwrap())).unwrap();
    // A pull brings the file upgraded by a newer version.
    let mut value: serde_json::Value = serde_json::from_str(&std::fs::read_to_string(&file).unwrap()).unwrap();
    value["format"] = serde_json::json!(openecraft_core::model::NEWEST_FORMAT + 1);
    let text = value.to_string();
    std::fs::write(&file, &text).unwrap();
    s.edit("", |p| p.info.name = "Changed".into()).unwrap();
    let err = s.save(None).unwrap_err();
    assert!(err.contains("newer version"), "{err}");
    assert_eq!(std::fs::read_to_string(&file).unwrap(), text);
}

#[test]
fn a_project_of_a_newer_format_is_not_opened() {
    use serde_json::json;
    let dir = temp_dir("session-newer");
    let newer = openecraft_core::model::NEWEST_FORMAT + 1;
    let refused = |err: String| assert!(err.contains("newer version") && err.contains(&format!("format {newer}")), "{err}");
    let mut value: serde_json::Value = serde_json::from_str(&Project::default().to_json()).unwrap();
    value["format"] = json!(newer);
    let file = dir.join("newer.oec");
    let text = value.to_string();
    std::fs::write(&file, &text).unwrap();
    // A project folder whose index names the newer format.
    let manifest = dir.join("folder").join("newer.oecproj");
    ProjectFolderStore::create(&manifest, &Project::default()).unwrap();
    let index = dir.join("folder").join("project.json");
    let mut file_index: serde_json::Value = serde_json::from_slice(&std::fs::read(&index).unwrap()).unwrap();
    file_index["project"]["format"] = json!(newer);
    let index_text = serde_json::to_string(&file_index).unwrap();
    std::fs::write(&index, &index_text).unwrap();
    let mut s = session();
    let mut before = Project::default();
    before.info.name = "Before".into();
    s.replace(before, None);
    for path in [&file, &manifest] {
        refused(s.open(path.to_str().unwrap()).unwrap_err());
        // The project opened before stays open.
        assert_eq!(s.project().unwrap().info.name, "Before");
    }
    assert_eq!(std::fs::read_to_string(&file).unwrap(), text);
    assert_eq!(std::fs::read_to_string(&index).unwrap(), index_text);
    // The MCP and command line tools refuse too.
    let path = file.display().to_string();
    for (tool, args) in [("open_project", json!({ "path": path, "discard": true })), ("convert_project", json!({ "path": path, "output": dir.join("out.oec").display().to_string() })), ("insert_subproject", json!({ "path": path }))] {
        refused(crate::testing::run(&mut s, tool, args).unwrap_err());
    }
    assert!(!dir.join("out.oec").exists());
    // The merge driver, with the other side of a newer format.
    let current = serde_json::to_string(&json!({ "layout": openecraft_core::storage::LAYOUT, "pages": [], "project": { "format": openecraft_core::model::FORMAT } })).unwrap();
    let (base, ours, theirs) = (dir.join("base.json"), dir.join("ours.json"), dir.join("theirs.json"));
    std::fs::write(&base, &current).unwrap();
    std::fs::write(&ours, &current).unwrap();
    std::fs::write(&theirs, &index_text).unwrap();
    let args = json!({ "base": base.display().to_string(), "ours": ours.display().to_string(), "theirs": theirs.display().to_string(), "name": "project.json" });
    refused(crate::testing::run(&mut s, "merge_project_file", args).unwrap_err());
    assert_eq!(std::fs::read_to_string(&ours).unwrap(), current);
}

#[test]
fn analysis_after_edits_equals_a_fresh_one() {
    use crate::testing::{new_session, run};
    use openecraft_core::analysis::{Analysis, Issue};
    let messages = |v: &[Issue]| v.iter().map(|i| i.message()).collect::<Vec<_>>();
    let mut s = new_session();
    for (i, tag) in ["-K1", "-K2", "-K3"].iter().enumerate() {
        run(&mut s, "place_symbol", serde_json::json!({ "page": "1", "symbol": "coil", "x": 100 + 40 * i, "y": 100, "tag": tag })).unwrap();
        let kept = s.checked().unwrap();
        let an = Analysis::build(s.project().unwrap());
        let mut fresh = s.plugins.check(s.project().unwrap(), &an);
        fresh.sort_by_key(|i| i.severity);
        assert_eq!(messages(&kept.issues), messages(&fresh), "issues after {tag}");
        assert_eq!((kept.connections.len(), kept.wiring.len()), (an.connections.len(), an.wiring.len()));
    }
    run(&mut s, "undo", serde_json::json!({})).unwrap();
    assert_eq!(s.checked().unwrap().connections.len(), Analysis::build(s.project().unwrap()).connections.len());
}

#[test]
fn the_project_option_reads_an_older_format_but_does_not_write_it() {
    let dir = temp_dir("session-older");
    let file = dir.join("old.oec");
    let old = r#"{ "info": { "name": "Old" }, "pages": [], "next_id": 1 }"#;
    std::fs::write(&file, old).unwrap();
    let mut s = session();
    assert_eq!(s.open(file.to_str().unwrap()).unwrap().from, 0);
    assert_eq!(s.project().unwrap().info.name, "Old");
    // A command that only reads writes nothing back.
    s.write_back().unwrap();
    s.edit("", |p| p.info.company = "ACME".into()).unwrap();
    let e = s.write_back().unwrap_err();
    assert!(e.contains("convert_project") && !e.contains("with upgrade"), "{e}");
    assert_eq!(std::fs::read_to_string(&file).unwrap(), old);
    assert!(!dir.join("old.oec.format0.bak").exists());
}

#[test]
fn a_tool_that_changes_a_protected_page_is_refused_and_changes_nothing() {
    let mut s = session();
    let mut prj = openecraft_core::sample::demo_project();
    let id = prj.pages[0].id;
    prj.protection.objects.insert(id, openecraft_core::model::protection::Source::Manual);
    s.replace(prj, None);
    let before = s.project().unwrap().clone();
    assert!(s.edit("insert_subproject", |p| { p.pages.remove(0); }).unwrap_err().contains("protected"));
    assert_eq!(s.project().unwrap(), &before);
    assert!(!s.can_undo());
    assert!(s.edit("rename", |p| p.pages[0].name.push('!')).is_err());
    assert_eq!(s.project().unwrap(), &before);
}

#[test]
fn the_ids_a_save_gives_devices_are_one_named_step_and_a_failed_save_records_none() {
    use crate::testing::{new_session, one_step, refused, run};
    use serde_json::json;
    let dir = temp_dir("session-save-ids");
    let mut s = new_session();
    run(&mut s, "place_symbol", json!({ "page": "1", "symbol": "coil", "x": 100, "y": 100 })).unwrap();
    let mut synced = s.project().unwrap().clone();
    synced.sync_device_ids();
    assert!(synced != *s.project().unwrap(), "the new device has no id yet");
    refused(&mut s, "save_project", json!({ "path": dir.join("missing").join("plant.oec").to_str().unwrap() }));
    let file = dir.join("plant.oec");
    let r = one_step(&mut s, "save_project", json!({ "path": file.to_str().unwrap() }), "sync_device_ids");
    assert_eq!(r, json!({ "path": file.display().to_string() }));
    assert!(*s.project().unwrap() == synced, "the project is the one written");
    assert!(!s.unsaved());
    let steps = s.steps().len();
    run(&mut s, "save_project", json!({})).unwrap();
    assert_eq!(s.steps().len(), steps, "nothing left to give an id: no step");
}

/// The demo project with a part whose price is no number: `==` never finds it equal to itself.
fn with_nan_part() -> Project {
    let mut prj = openecraft_core::sample::demo_project();
    prj.parts.push(openecraft_core::model::Part { number: "ACME.NAN".into(), price: f32::NAN, ..Default::default() });
    prj
}

#[test]
fn a_save_of_a_project_with_a_value_that_is_no_number_stands() {
    use crate::testing::run;
    use serde_json::json;
    let dir = temp_dir("session-save-nan");
    let mut s = session();
    s.replace(with_nan_part(), None);
    assert!(s.project().unwrap().device_ids_current());
    let file = dir.join("plant.oec");
    let r = run(&mut s, "save_project", json!({ "path": file.to_str().unwrap() })).unwrap();
    assert_eq!(r, json!({ "path": file.display().to_string() }), "ids as they were: no step, no warning");
    // A device without its id: the step of the ids cannot be recorded, the file is written all the same.
    // (A project with a value that is no number takes no step: the id is taken away behind the history's back.)
    let tag = s.project().unwrap().device_tags().into_iter().next().unwrap().to_string();
    s.project.as_mut().unwrap().names.remove(&tag);
    assert!(!s.project().unwrap().device_ids_current());
    let before = s.project().unwrap().clone();
    let other = dir.join("other.oec");
    let r = run(&mut s, "save_project", json!({ "path": other.to_str().unwrap() })).unwrap();
    assert_eq!(r["path"], other.display().to_string());
    assert!(r["warning"].is_string(), "{r}");
    assert_eq!(s.path.as_deref(), Some(other.as_path()));
    assert!(other.is_file());
    let written = s.saved.as_ref().unwrap();
    assert!(written.device_ids_current() && written.names.contains_key(&tag), "kept as saved: the project with the ids, as written");
    assert!(s.project().unwrap().names == before.names, "the project as it was");
}

#[test]
fn a_run_replays_the_journal_the_folder_lacks_and_writes_it_with_its_next_change() {
    use openecraft_core::engine::{journal::Line, ClientId, Op, Origin, PropRef, Txn, TypedOp, Value, PROJECT};
    let dir = temp_dir("session-replay");
    ProjectFolder::create(&dir.join("plant"), &openecraft_core::sample::demo_project()).unwrap();
    let file = std::fs::read_dir(dir.join("plant")).unwrap().flatten().map(|e| e.path()).find(|p| layout::is_manifest(p)).unwrap();
    let page = ProjectFolder::open(&file).unwrap().load().unwrap().project.pages[0].clone();
    // An editor ended before its fold left a rename in the journal.
    let op = TypedOp::SetProp { object: page.id, page: PROJECT, prop: PropRef::PageName, before: Value::Text(page.name.clone()), after: Value::Text("Replayed".into()) };
    let line = Line::at(1, 0, "a1b2", &Txn::new(ClientId(0), Origin::Editor, "rename_page", 0, vec![Op::Typed(op)]), 0);
    let journal = dir.join("plant").join(journal::DIR);
    std::fs::create_dir_all(&journal).unwrap();
    std::fs::write(journal.join("0-2026-12-03-a1b2.jsonl"), line.to_json()).unwrap();
    let mut s = session();
    s.open(file.to_str().unwrap()).unwrap();
    assert_eq!(s.project().unwrap().pages[0].name, "Replayed");
    assert_eq!(s.take_warnings().len(), 1, "the replay is told");
    assert!(s.unsaved(), "the folder lacks it");
    s.edit("rename", |prj| prj.info.name = "Changed".into()).unwrap();
    s.write_back().unwrap();
    // The replayed line in the history of its session, the run's change in the run's segment after it.
    let history = openecraft_core::store::history::read(&openecraft_core::fsys::Native, &dir.join("plant"));
    let kept: Vec<(String, u64, String)> = history.iter().flat_map(|s| s.lines.iter().map(|l| (l.session.clone(), l.seq, l.command.clone()))).collect();
    assert_eq!(kept, [("a1b2".to_string(), 1, "rename_page".to_string()), ("cli".to_string(), 2, "rename".to_string())]);
    let stored = ProjectFolder::open(&file).unwrap().load().unwrap().project;
    assert_eq!((stored.pages[0].name.as_str(), stored.info.name.as_str()), ("Replayed", "Changed"));
    assert!(!journal.join("0-2026-12-03-a1b2.jsonl").exists(), "the replayed segment goes");
    assert_eq!(journal::folded_seq(&openecraft_core::fsys::Native, &dir.join("plant")).unwrap(), 2, "the run's line is folded too");
    // Opened again: nothing to replay.
    let mut again = session();
    again.open(file.to_str().unwrap()).unwrap();
    assert!(again.take_warnings().is_empty());
}

#[test]
fn a_run_leaves_the_journal_of_a_running_editor_to_it() {
    use openecraft_core::engine::{ClientId, Op, Origin, PropRef, Txn, TypedOp, Value, PROJECT};
    let dir = temp_dir("session-live");
    ProjectFolder::create(&dir.join("plant"), &openecraft_core::sample::demo_project()).unwrap();
    let file = std::fs::read_dir(dir.join("plant")).unwrap().flatten().map(|e| e.path()).find(|p| layout::is_manifest(p)).unwrap();
    let page = ProjectFolder::open(&file).unwrap().load().unwrap().project.pages[0].clone();
    // An editor has the folder open and has a rename in its journal, not folded yet.
    let mut editor = journal::Journal::open(openecraft_core::fsys::native(), &dir.join("plant"), 0).unwrap();
    let op = TypedOp::SetProp { object: page.id, page: PROJECT, prop: PropRef::PageName, before: Value::Text(page.name.clone()), after: Value::Text("Running".into()) };
    editor.record(&Txn::new(ClientId(0), Origin::Editor, "rename_page", 0, vec![Op::Typed(op)])).unwrap();
    editor.flush().unwrap();
    // A run that only reads.
    let mut s = session();
    s.open(file.to_str().unwrap()).unwrap();
    assert_eq!(s.project().unwrap().pages[0].name, page.name, "not replayed: the editor folds it");
    assert_eq!(s.take_warnings().len(), 1, "told that the editor has changes not in the files");
    assert!(!s.unsaved());
    s.write_back().unwrap();
    let plant = dir.join("plant");
    assert_eq!(ProjectFolder::open(&file).unwrap().load().unwrap().project.pages[0].name, page.name, "nothing written");
    assert_eq!(journal::folded_seq(&openecraft_core::fsys::Native, &plant).unwrap(), 0);
    assert_eq!(journal::segments(&openecraft_core::fsys::Native, &plant).unwrap().segments.len(), 1, "the editor's segment stays");
    // The editor ended without its fold: its lines are replayed now.
    drop(editor);
    let mut again = session();
    again.open(file.to_str().unwrap()).unwrap();
    assert_eq!(again.project().unwrap().pages[0].name, "Running");
}

/// The project folder of the demo project in `dir`/plant and its manifest.
fn demo_folder(dir: &Path) -> PathBuf {
    ProjectFolder::create(&dir.join("plant"), &openecraft_core::sample::demo_project()).unwrap();
    std::fs::read_dir(dir.join("plant")).unwrap().flatten().map(|e| e.path()).find(|p| layout::is_manifest(p)).unwrap()
}

/// The sessions and commands of the history of the project folder `plant`.
fn kept_history(plant: &Path) -> Vec<(String, String)> {
    let history = openecraft_core::store::history::read(&openecraft_core::fsys::Native, plant);
    history.iter().flat_map(|s| s.lines.iter().map(|l| (l.session.clone(), l.command.clone()))).collect()
}

#[test]
fn a_save_that_keeps_files_another_program_changed_keeps_the_runs_steps_in_the_history() {
    let dir = temp_dir("session-history-foreign");
    let file = demo_folder(&dir);
    let plant = dir.join("plant");
    let mut s = session();
    s.open(file.to_str().unwrap()).unwrap();
    // Another program (git) changes a page file while the run has the folder open.
    let page = std::fs::read_dir(plant.join("pages")).unwrap().flatten().map(|e| e.path()).find(|p| p.extension().is_some_and(|e| e == "json")).unwrap();
    let theirs = format!("{}\n", std::fs::read_to_string(&page).unwrap());
    std::fs::write(&page, &theirs).unwrap();
    s.edit("rename", |prj| prj.info.name = "Mine".into()).unwrap();
    s.write_back().unwrap();
    assert_eq!(std::fs::read_to_string(&page).unwrap(), theirs, "kept");
    assert_eq!(ProjectFolder::open(&file).unwrap().load().unwrap().project.info.name, "Mine");
    assert_eq!(kept_history(&plant), [("cli".to_string(), "rename".to_string())]);
}

#[test]
fn steps_the_history_could_not_keep_are_kept_with_the_next_write() {
    let dir = temp_dir("session-history-retry");
    let file = demo_folder(&dir);
    let plant = dir.join("plant");
    let mut s = session();
    s.open(file.to_str().unwrap()).unwrap();
    // The folded number cannot be read for a while.
    let seq = plant.join(journal::DIR).join(journal::SEQ_FILE);
    std::fs::create_dir_all(seq.parent().unwrap()).unwrap();
    std::fs::write(&seq, "not json").unwrap();
    s.edit("first", |prj| prj.info.name = "First".into()).unwrap();
    s.write_back().unwrap();
    assert_eq!(s.take_warnings().len(), 1, "the history cannot be written");
    assert!(kept_history(&plant).is_empty());
    std::fs::remove_file(&seq).unwrap();
    s.edit("second", |prj| prj.info.name = "Second".into()).unwrap();
    s.write_back().unwrap();
    assert!(s.take_warnings().is_empty());
    let commands: Vec<String> = kept_history(&plant).into_iter().map(|(_, c)| c).collect();
    assert_eq!(commands, ["first", "second"]);
}

/// Renames the project in a run as a tool does: one typed step, then the commit that writes it.
fn rename_in_run(s: &mut Session, name: &str) -> Result<(), String> {
    s.edit_typed("rename", |prj| {
        let mut next = prj.clone();
        next.info.name = name.into();
        Ok((next, ()))
    })?;
    s.commit();
    s.host_refused()
}

#[test]
fn a_run_on_a_folder_the_editor_has_open_joins_it_and_its_steps_appear_in_the_editor() {
    use openecraft_core::engine::Origin;
    use std::sync::mpsc::channel;
    let dir = temp_dir("session-join");
    let file = demo_folder(&dir);
    let plant = dir.join("plant");
    // The editor has the folder open; its edit waits in its journal for a fold.
    let mut editor = openecraft_session::session::Session::new(Project::default(), None);
    editor.replace(ProjectFolder::open(&file).unwrap().load().unwrap().project, Some(file.display().to_string()), None);
    let long = std::time::Duration::from_secs(3600);
    editor.set_fold_times(openecraft_session::session::FoldTimes { idle: long, longest: long });
    assert!(editor.is_host());
    editor.edit(Origin::Editor, "rename_page", |p| p.pages[0].name = "From the editor".into());
    let (said, heard) = channel::<String>();
    let (go, wait) = channel::<()>();
    let manifest = file.clone();
    let run = std::thread::spawn(move || {
        let mut s = session();
        s.open(manifest.to_str().unwrap()).unwrap();
        said.send(s.project().unwrap().pages[0].name.clone()).unwrap();
        rename_in_run(&mut s, "From the run").unwrap();
        assert!(!s.unsaved(), "the editor took the step");
        said.send(String::new()).unwrap();
        wait.recv().unwrap();
        // The editor changed the name meanwhile: the step is refused and the run reads the project again.
        let refused = rename_in_run(&mut s, "Too late").unwrap_err();
        said.send(refused).unwrap();
        said.send(s.project().unwrap().info.name.clone()).unwrap();
    });
    let mut answers = Vec::new();
    let serve_until = |editor: &mut openecraft_session::session::Session, n: usize, answers: &mut Vec<String>| {
        while answers.len() < n {
            editor.serve_clients(true);
            answers.extend(heard.try_iter());
            std::thread::sleep(std::time::Duration::from_millis(5));
        }
    };
    serve_until(&mut editor, 2, &mut answers);
    assert_eq!(answers[0], "From the editor", "the run reads the files after the editor's fold");
    assert_eq!(editor.prj.info.name, "From the run", "the run's step appears in the editor");
    editor.edit(Origin::Editor, "rename", |p| p.info.name = "Editor again".into());
    go.send(()).unwrap();
    serve_until(&mut editor, 4, &mut answers);
    run.join().unwrap();
    assert!(answers[2].contains("read again"), "{}", answers[2]);
    assert_eq!(answers[3], "Editor again");
    assert_eq!(editor.prj.info.name, "Editor again");
    // One journal: the editor's, with the run's step as its line (in the history after the fold the run's second
    // open asked for); the run wrote no history of its own.
    let segments = journal::segments(&openecraft_core::fsys::Native, &plant).unwrap();
    let history = openecraft_core::store::history::read(&openecraft_core::fsys::Native, &plant);
    let lines: Vec<_> = segments.segments.iter().flat_map(|s| &s.lines).chain(history.iter().flat_map(|s| &s.lines)).collect();
    let sessions: std::collections::BTreeSet<&str> = lines.iter().map(|l| l.session.as_str()).collect();
    assert_eq!(sessions.len(), 1, "{sessions:?}");
    let from_run: Vec<String> = lines.iter().filter(|l| l.front_end == Origin::Cli).map(|l| l.command.clone()).collect();
    assert_eq!(from_run, ["rename"], "the refused step is no line");
    drop(editor);
    assert_eq!(ProjectFolder::open(&file).unwrap().load().unwrap().project.info.name, "Editor again", "folded by the editor on close");
}

#[test]
fn a_run_writes_nothing_while_the_editor_that_has_the_folder_open_does_not_answer() {
    let dir = temp_dir("session-unanswered");
    let file = demo_folder(&dir);
    let plant = dir.join("plant");
    // A host that never answers: its requests are dropped.
    let host = local::Host::start(openecraft_core::fsys::native(), &plant, 0, "mute", 0, "editor", std::sync::Arc::new(|| {})).unwrap().unwrap();
    let stop = std::sync::Arc::new(std::sync::atomic::AtomicBool::new(false));
    let dropping = std::thread::spawn({
        let stop = std::sync::Arc::clone(&stop);
        move || {
            let start = std::time::Instant::now();
            while !stop.load(std::sync::atomic::Ordering::SeqCst) && start.elapsed() < std::time::Duration::from_secs(5) {
                drop(host.poll());
                std::thread::sleep(std::time::Duration::from_millis(5));
            }
            host
        }
    });
    let mut s = session();
    s.open(file.to_str().unwrap()).unwrap();
    assert_eq!(s.take_warnings().len(), 1, "told why it writes nothing");
    let name = s.project().unwrap().info.name.clone();
    assert!(rename_in_run(&mut s, "Not written").is_err());
    assert!(s.unsaved() && s.write_back().is_err());
    assert_eq!(ProjectFolder::open(&file).unwrap().load().unwrap().project.info.name, name);
    stop.store(true, std::sync::atomic::Ordering::SeqCst);
    drop(dropping.join().unwrap());
}

#[test]
fn a_run_that_joined_an_editor_joins_the_one_that_opens_the_folder_again_and_writes_alone_once_none_has_it() {
    use std::sync::mpsc::channel;
    let dir = temp_dir("session-rejoin");
    let file = demo_folder(&dir);
    let open_editor = || {
        let mut editor = openecraft_session::session::Session::new(Project::default(), None);
        editor.replace(ProjectFolder::open(&file).unwrap().load().unwrap().project, Some(file.display().to_string()), None);
        assert!(editor.is_host());
        editor
    };
    // Serves the editor until the run says it is done.
    let serve = |editor: &mut openecraft_session::session::Session, heard: &std::sync::mpsc::Receiver<()>| {
        while heard.try_recv().is_err() {
            editor.serve_clients(true);
            std::thread::sleep(std::time::Duration::from_millis(5));
        }
    };
    let mut editor = open_editor();
    let (said, heard) = channel::<()>();
    let (go, wait) = channel::<()>();
    let manifest = file.clone();
    let run = std::thread::spawn(move || {
        let mut s = session();
        s.open(manifest.to_str().unwrap()).unwrap();
        rename_in_run(&mut s, "To the editor").unwrap();
        said.send(()).unwrap();
        // The editor closed and opened the folder again (another port and key): the run joins it.
        wait.recv().unwrap();
        rename_in_run(&mut s, "To the editor again").unwrap();
        assert!(!s.unsaved());
        said.send(()).unwrap();
        // The editor closed: the run writes the folder alone.
        wait.recv().unwrap();
        rename_in_run(&mut s, "Alone").unwrap();
        assert!(!s.unsaved());
        said.send(()).unwrap();
    });
    serve(&mut editor, &heard);
    assert_eq!(editor.prj.info.name, "To the editor");
    drop(editor);
    let mut editor = open_editor();
    go.send(()).unwrap();
    serve(&mut editor, &heard);
    assert_eq!(editor.prj.info.name, "To the editor again", "the step went to the editor that opened the folder again");
    drop(editor);
    go.send(()).unwrap();
    heard.recv().unwrap();
    run.join().unwrap();
    assert_eq!(ProjectFolder::open(&file).unwrap().load().unwrap().project.info.name, "Alone", "written by the run");
    // Every step once in the history of the folder: the run kept only the one it wrote alone.
    let plant = dir.join("plant");
    let segments = journal::segments(&openecraft_core::fsys::Native, &plant).unwrap();
    let history = openecraft_core::store::history::read(&openecraft_core::fsys::Native, &plant);
    let from_run: Vec<String> = segments
        .segments
        .iter()
        .flat_map(|s| &s.lines)
        .chain(history.iter().flat_map(|s| &s.lines))
        .filter(|l| l.front_end == openecraft_core::engine::Origin::Cli)
        .map(|l| l.command.clone())
        .collect();
    assert_eq!(from_run, ["rename", "rename", "rename"], "each step once");
}

#[test]
fn a_run_whose_host_was_killed_replays_what_the_host_left_in_its_journal_and_writes_alone() {
    use openecraft_core::engine::object::{PropRef, Value};
    use openecraft_core::engine::{ClientId, Op, Origin, Txn, TypedOp, PROJECT};
    let dir = temp_dir("session-killed-host");
    let file = demo_folder(&dir);
    let plant = dir.join("plant");
    let page = ProjectFolder::open(&file).unwrap().load().unwrap().project.pages[0].clone();
    // The editor's own change waits in its journal when it is killed: no fold, no lock of its session.
    let op = TypedOp::SetProp { object: page.id, page: PROJECT, prop: PropRef::PageName, before: Value::Text(page.name.clone()), after: Value::Text("From the killed editor".into()) };
    let txn = Txn::new(ClientId(1), Origin::Editor, "rename_page", 0, vec![Op::Typed(op)]);
    std::fs::create_dir_all(plant.join(journal::DIR)).unwrap();
    std::fs::write(plant.join(journal::DIR).join("1-2026-12-03-dead.jsonl"), openecraft_core::engine::journal::Line::at(1, 1, "dead", &txn, 0).to_json()).unwrap();
    let host = local::Host::start(openecraft_core::fsys::native(), &plant, 1, "dead", 1, "editor", std::sync::Arc::new(|| {})).unwrap().unwrap();
    let stop = std::sync::Arc::new(std::sync::atomic::AtomicBool::new(false));
    let answering = std::thread::spawn({
        let stop = std::sync::Arc::clone(&stop);
        move || {
            while !stop.load(std::sync::atomic::Ordering::SeqCst) {
                for incoming in host.poll() {
                    let answer = match incoming.request {
                        local::Request::Fold => local::Answer::Folded { seq: 0 },
                        _ => local::Answer::Applied { seq: 2 },
                    };
                    incoming.answer(answer);
                }
                std::thread::sleep(std::time::Duration::from_millis(5));
            }
        }
    });
    let mut s = session();
    s.open(file.to_str().unwrap()).unwrap();
    rename_in_run(&mut s, "To the host").unwrap();
    assert_eq!(s.project().unwrap().pages[0].name, page.name, "the host's change is not in the files the run read");
    // The editor is killed.
    stop.store(true, std::sync::atomic::Ordering::SeqCst);
    answering.join().unwrap();
    rename_in_run(&mut s, "Alone").unwrap();
    assert!(!s.unsaved());
    assert!(s.take_warnings().iter().any(|w| w.contains("replayed")));
    let stored = ProjectFolder::open(&file).unwrap().load().unwrap().project;
    assert_eq!((stored.pages[0].name.as_str(), stored.info.name.as_str()), ("From the killed editor", "Alone"), "the host's change and the run's");
    let left = journal::segments(&openecraft_core::fsys::Native, &plant).unwrap();
    assert!(left.segments.is_empty(), "the replayed segment goes once the files hold it");
}

#[test]
fn a_failed_tool_takes_back_the_steps_it_made() {
    let mut s = session();
    s.replace(Project::default(), None);
    let (state, before) = (s.state(), s.project().unwrap().clone());
    s.edit("a", |p| p.info.name = "A".into()).unwrap();
    s.edit("b", |p| p.info.name = "B".into()).unwrap();
    s.take_back(state, before.clone());
    assert!(*s.project().unwrap() == before && s.state() == state && !s.can_undo());
    // A tool that replaced the whole project: the one before comes back the same way.
    s.replace(openecraft_core::sample::demo_project(), None);
    s.take_back(state, before.clone());
    assert!(*s.project().unwrap() == before && s.history.as_ref().unwrap().committed() == &before);
}

#[test]
fn a_failed_tool_keeps_the_undo_steps_of_a_project_with_a_value_that_is_no_number() {
    use crate::testing::run;
    use serde_json::json;
    let mut s = session();
    run(&mut s, "new_project", json!({ "demo": true })).unwrap();
    run(&mut s, "store_harness_topology", json!({ "harness": "-WH1" })).unwrap();
    run(&mut s, "set_harness_node", json!({ "harness": "-WH1", "id": "NX", "x": 10.0, "y": 20.0, "z": 30.0 })).unwrap();
    // A point that is no number: the project never equals itself again.
    run(&mut s, "set_harness_segment", json!({ "harness": "-WH1", "id": "SX", "start": "NX", "end": "NX", "points": "nan,0,0; 10,0,0" })).unwrap();
    assert!(s.project().unwrap() != s.project().unwrap() && s.can_undo());
    let steps = s.steps();
    let missing = temp_dir("session-nan-failed-tool").join("missing.oec");
    assert!(run(&mut s, "copy_pages_from_project", json!({ "path": missing.to_str().unwrap(), "pages": "1" })).is_err());
    assert!(s.can_undo(), "the undo steps are kept");
    assert_eq!(s.steps(), steps, "no step, no replacement");
}

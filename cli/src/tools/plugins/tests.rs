use crate::testing::*;
use crate::tools::{lookup, Entry};
use serde_json::json;

#[test]
fn plugins_are_listed_and_can_be_disabled() {
    let mut s = new_session();
    let out = run(&mut s, "plugins", json!({})).unwrap();
    let stats = out["plugins"].as_array().unwrap().iter().find(|p| p["id"] == "statistics").unwrap();
    assert_eq!(stats["enabled"], true);
    assert_eq!(stats["commands"], json!(["project_statistics"]));
    assert!(matches!(lookup(&s, "project_statistics"), Some(Entry::Plugin(_))));

    run(&mut s, "plugins", json!({ "disable": "statistics" })).unwrap();
    assert!(lookup(&s, "project_statistics").is_none());
    assert!(run(&mut s, "plugins", json!({ "enable": "nothing" })).is_err());
}

#[test]
fn plugin_commands_reports_and_exports_are_tools() {
    let mut s = new_session();
    run(&mut s, "new_project", json!({ "demo": true, "discard": true })).unwrap();
    let cmd = lookup(&s, "project_statistics").unwrap();
    let stats = crate::tools::call(&mut s, cmd, &Default::default()).unwrap();
    assert!(stats["pages"].as_u64().unwrap() > 0);
    let report = run(&mut s, "report", json!({ "kind": "project_statistics" })).unwrap();
    assert_eq!(report["headers"], json!(["Figure", "Count"]));
    let tags = run(&mut s, "export", json!({ "format": "device_tags" })).unwrap();
    assert!(tags.as_str().unwrap().lines().count() > 1);
}

struct PagePane;

impl openecraft_api::Plugin for PagePane {
    fn info(&self) -> openecraft_api::Info {
        openecraft_api::Info { id: "page_pane".into(), name: openecraft_api::Text::Borrowed("Page pane"), version: "1".into(), description: openecraft_api::Text::Borrowed("") }
    }

    fn register(&self, reg: &mut openecraft_api::Registry) -> Result<(), String> {
        reg.pane("page_count", "Pages", "How many pages", |prj| {
            let mut t = openecraft_api::Table::new(["Pages"]);
            t.push(vec![prj.pages.len().to_string()], None);
            Ok(t)
        });
        Ok(())
    }
}

#[test]
fn the_panes_of_plugins_are_listed_and_read_by_plugin_pane() {
    let mut s = new_session();
    s.plugins.add(&PagePane, openecraft_api::Origin::BuiltIn).unwrap();
    let out = run(&mut s, "plugins", json!({})).unwrap();
    let p = out["plugins"].as_array().unwrap().iter().find(|p| p["id"] == "page_pane").unwrap();
    assert_eq!(p["panes"], json!([{ "name": "page_count", "title": "Pages", "help": "How many pages" }]));
    assert_eq!(p["symbols"], json!([]));
    run(&mut s, "new_project", json!({ "demo": true, "discard": true })).unwrap();
    let pages = s.project().unwrap().pages.len().to_string();
    let t = run(&mut s, "plugin_pane", json!({ "name": "page_count" })).unwrap();
    assert_eq!((t["headers"].clone(), t["rows"].clone()), (json!(["Pages"]), json!([[pages]])));
    assert!(run(&mut s, "plugin_pane", json!({ "name": "nothing" })).is_err());
}

struct Recorder(std::sync::Arc<std::sync::Mutex<Vec<openecraft_api::ProjectEvent>>>);

impl openecraft_api::Plugin for Recorder {
    fn info(&self) -> openecraft_api::Info {
        openecraft_api::Info { id: "recorder".into(), name: openecraft_api::Text::Borrowed("Recorder"), version: "1".into(), description: openecraft_api::Text::Borrowed("") }
    }

    fn register(&self, reg: &mut openecraft_api::Registry) -> Result<(), String> {
        let seen = self.0.clone();
        reg.on_change("record", move |_, e| {
            seen.lock().unwrap().push(e.clone());
            Ok(())
        });
        Ok(())
    }
}

#[test]
fn a_change_and_its_undo_are_one_event_each_and_a_read_is_none() {
    let seen = std::sync::Arc::new(std::sync::Mutex::new(Vec::new()));
    let mut s = new_session();
    run(&mut s, "new_project", json!({ "demo": true, "discard": true })).unwrap();
    s.plugins.add(&Recorder(seen.clone()), openecraft_api::Origin::BuiltIn).unwrap();
    let out = run(&mut s, "plugins", json!({})).unwrap();
    assert_eq!(out["plugins"].as_array().unwrap().iter().find(|p| p["id"] == "recorder").unwrap()["events"], json!(["record"]));
    let opened = seen.lock().unwrap().len();
    run(&mut s, "new_project", json!({ "demo": true, "discard": true })).unwrap();
    assert_eq!(seen.lock().unwrap().len(), opened, "another project is no change");
    run(&mut s, "set_project_info", json!({ "company": "ACME" })).unwrap();
    assert_eq!(seen.lock().unwrap().len(), opened + 1);
    run(&mut s, "project_info", json!({})).unwrap();
    assert_eq!(seen.lock().unwrap().len(), opened + 1, "a read changes nothing");
    run(&mut s, "undo", json!({})).unwrap();
    assert_eq!(seen.lock().unwrap().len(), opened + 2);
    // What a failed tool did is taken back: no change, also when it replaced the project.
    let (state, before) = (s.state(), s.project().unwrap().clone());
    s.edit("a", |p| p.info.name = "A".into()).unwrap();
    s.take_back(state, before.clone());
    s.commit();
    s.replace(openecraft_core::model::Project::default(), None);
    s.take_back(state, before);
    s.commit();
    assert_eq!(seen.lock().unwrap().len(), opened + 2);
}

/// A plugin with a code step that declares it reads the parts and one that does not declare.
struct Steps;

impl openecraft_api::Plugin for Steps {
    fn info(&self) -> openecraft_api::Info {
        openecraft_api::Info { id: "steps".into(), name: openecraft_api::Text::Borrowed("Steps"), version: "1".into(), description: openecraft_api::Text::Borrowed("") }
    }

    fn register(&self, reg: &mut openecraft_api::Registry) -> Result<(), String> {
        reg.report_step_reads("with_parts", "With parts", &[openecraft_core::report_queries::Area::Parts], |_, t| Ok(t));
        reg.report_step("as_is", "As is", |_, _, t| Ok(t));
        Ok(())
    }
}

#[test]
fn the_plugins_list_the_areas_their_code_steps_declare() {
    let mut s = new_session();
    s.plugins.add(&Steps, openecraft_api::Origin::BuiltIn).unwrap();
    let out = run(&mut s, "plugins", json!({})).unwrap();
    let steps = out["plugins"].as_array().unwrap().iter().find(|p| p["id"] == "steps").unwrap();
    assert_eq!(steps["report_steps"], json!(["with_parts", "as_is"]));
    assert_eq!(steps["report_step_reads"], json!({ "with_parts": ["parts"] }));
    assert_eq!(run(&mut s, "list_report_steps", json!({})).unwrap(), json!([{ "name": "with_parts", "title": "With parts", "reads": ["parts"] }, { "name": "as_is", "title": "As is" }]));
}

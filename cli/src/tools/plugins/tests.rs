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

use super::*;
use crate::builtin::testing::*;
use openecraft_core::analysis::Analysis;
use openecraft_core::issue::{Issue, Severity};

fn issues(s: &Session) -> Vec<Issue> {
    let prj = s.project().unwrap();
    s.plugins.check(prj, &Analysis::build(prj))
}

/// The demo with a coil without part, which the check `devices` reports.
fn with_findings() -> Session {
    let mut s = demo_session();
    run(&mut s, "place_symbol", json!({ "page": "2", "symbol": "coil", "x": 380, "y": 240, "tag": "-K99" })).unwrap();
    assert!(issues(&s).iter().any(|i| i.check == "devices"));
    s
}

#[test]
fn a_scheme_switches_a_check_off_and_changes_a_severity_in_a_run() {
    let mut s = with_findings();
    run(&mut s, "define_check_scheme", json!({ "name": "strict", "description": "For the release" })).unwrap();
    run(&mut s, "use_check_scheme", json!({ "name": "strict" })).unwrap();
    run(&mut s, "set_check", json!({ "name": "devices", "severity": "error", "category": "Devices" })).unwrap();
    let found = issues(&s);
    assert!(found.iter().filter(|i| i.check == "devices").all(|i| i.severity == Severity::Error));
    let listed = run(&mut s, "list_check_schemes", json!({})).unwrap();
    assert_eq!(listed["scheme"], "strict");
    assert_eq!(listed["schemes"][0]["checks"]["devices"], json!({ "enabled": true, "severity": "error", "category": "Devices" }));
    assert_eq!(s.project().unwrap().check_settings.category("devices"), "Devices");

    run(&mut s, "set_check", json!({ "name": "devices", "enabled": false })).unwrap();
    assert!(!issues(&s).iter().any(|i| i.check == "devices"));
    // Another scheme, or none, runs the check again.
    run(&mut s, "define_check_scheme", json!({ "name": "loose" })).unwrap();
    run(&mut s, "use_check_scheme", json!({ "name": "loose" })).unwrap();
    assert!(issues(&s).iter().any(|i| i.check == "devices"));
    run(&mut s, "use_check_scheme", json!({ "name": "strict" })).unwrap();
    assert!(!issues(&s).iter().any(|i| i.check == "devices"));
    run(&mut s, "use_check_scheme", json!({ "name": "" })).unwrap();
    assert!(issues(&s).iter().any(|i| i.check == "devices"));
    assert!(run(&mut s, "use_check_scheme", json!({ "name": "missing" })).is_err());
}

#[test]
fn the_scheme_the_project_names_stays_after_a_save_and_reload() {
    let mut s = with_findings();
    run(&mut s, "define_check_scheme", json!({ "name": "strict" })).unwrap();
    run(&mut s, "use_check_scheme", json!({ "name": "strict" })).unwrap();
    run(&mut s, "set_check", json!({ "name": "devices", "enabled": false })).unwrap();
    let reloaded = Project::from_json(&s.project().unwrap().to_json()).unwrap();
    assert_eq!(reloaded.check_settings, s.project().unwrap().check_settings);
    assert_eq!(reloaded.check_settings.active().map(|a| a.name.as_str()), Some("strict"));
    assert!(!s.plugins.check(&reloaded, &Analysis::build(&reloaded)).iter().any(|i| i.check == "devices"));
}

#[test]
fn a_scheme_file_of_an_earlier_version_imports_into_a_scheme() {
    let mut s = with_findings();
    let code = issues(&s).into_iter().find(|i| i.check == "devices").unwrap().code();
    let old = json!({ "disabled": ["cables"], "levels": { code.clone(): "Info" } }).to_string();
    openecraft_core::checks::import_scheme(s.project_mut().unwrap(), "from file", &old).unwrap();
    let cs = &s.project().unwrap().check_settings;
    assert_eq!(cs.scheme, "from file");
    let scheme = cs.active().unwrap();
    assert_eq!(scheme.disabled(), ["cables"]);
    assert_eq!(scheme.levels.get(&code), Some(&openecraft_core::model::checks::Level::Info));
    assert!(issues(&s).iter().filter(|i| i.code() == code).all(|i| i.severity == Severity::Info));
    // Exported again in the form every version reads.
    let back: Value = serde_json::from_str(&openecraft_core::checks::scheme_json(s.project().unwrap())).unwrap();
    assert_eq!(back, json!({ "disabled": ["cables"], "levels": { code: "Info" } }));
}

#[test]
fn copies_deletes_and_refuses() {
    let mut s = demo_session();
    run(&mut s, "set_check", json!({ "name": "cables", "enabled": false })).unwrap();
    // A change without a scheme makes the project's own.
    assert_eq!(run(&mut s, "list_check_schemes", json!({})).unwrap()["scheme"], openecraft_core::model::checks::OWN);
    let copy = run(&mut s, "define_check_scheme", json!({ "name": "copy", "copy_of": openecraft_core::model::checks::OWN })).unwrap();
    assert_eq!(copy["checks"]["cables"]["enabled"], false);
    assert!(run(&mut s, "define_check_scheme", json!({ "name": "copy", "copy_of": "project" })).is_err(), "the name is taken");
    assert!(run(&mut s, "define_check_scheme", json!({ "name": "other", "copy_of": "missing" })).is_err());
    assert!(run(&mut s, "define_check_scheme", json!({ "name": " " })).is_err());
    let left = run(&mut s, "delete_check_scheme", json!({ "name": openecraft_core::model::checks::OWN })).unwrap();
    assert_eq!(left["scheme"], "", "the project uses none");
    assert_eq!(left["schemes"].as_array().unwrap().len(), 1);
    assert!(run(&mut s, "delete_check_scheme", json!({ "name": "missing" })).is_err());
}

#[test]
fn the_scheme_commands_make_typed_steps_that_undo() {
    use crate::builtin::step_testing::{setup, step};
    let (p, prj) = setup();
    let prj = step(&p, &prj, "define_check_scheme", json!({ "name": "strict" }), true, &[]);
    let prj = step(&p, &prj, "use_check_scheme", json!({ "name": "strict" }), true, &[]);
    let prj = step(&p, &prj, "set_check", json!({ "name": "wires", "severity": "warning" }), true, &[]);
    step(&p, &prj, "delete_check_scheme", json!({ "name": "strict" }), true, &[]);
}

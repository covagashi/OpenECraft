use super::*;

#[test]
fn the_settings_of_an_earlier_version_become_the_scheme_of_the_project() {
    let old = r#"{"disabled": ["cables"], "levels": {"devices.3f9a1c": "Info"}, "accepted": [{"id": "wires.1:2:3", "message": "m"}]}"#;
    let mut s: CheckSettings = serde_json::from_str(old).unwrap();
    s.upgrade();
    assert!(s.disabled.is_empty() && s.levels.is_empty());
    assert_eq!(s.scheme, OWN);
    let scheme = s.active().unwrap();
    assert_eq!(scheme.disabled(), ["cables"]);
    assert_eq!(scheme.levels.get("devices.3f9a1c"), Some(&Level::Info));
    assert_eq!(s.accepted.len(), 1, "accepted messages stay with the project");
    assert!(!s.is_enabled("cables") && s.is_enabled("devices"));
    // A second upgrade changes nothing.
    let once = s.clone();
    s.upgrade();
    assert_eq!(s, once);
}

#[test]
fn a_message_level_comes_before_the_severity_of_its_check() {
    let mut scheme = CheckScheme { name: "strict".into(), ..Default::default() };
    scheme.change("devices", |e| e.severity = Some(Level::Error));
    scheme.levels.insert("devices.abc".into(), Level::Info);
    let s = CheckSettings { scheme: "strict".into(), schemes: vec![scheme], ..Default::default() };
    assert_eq!(s.level("devices.abc"), Some(Level::Info));
    assert_eq!(s.level("devices.def"), Some(Level::Error));
    assert_eq!(s.level("wires.abc"), None);
}

#[test]
fn a_scheme_the_project_does_not_name_changes_nothing() {
    let mut scheme = CheckScheme { name: "strict".into(), ..Default::default() };
    scheme.change("devices", |e| e.enabled = false);
    let mut s = CheckSettings { schemes: vec![scheme], ..Default::default() };
    assert!(s.is_enabled("devices"));
    s.scheme = "missing".into();
    assert!(s.is_enabled("devices"));
    s.scheme = "strict".into();
    assert!(!s.is_enabled("devices"));
}

#[test]
fn an_entry_that_says_nothing_goes() {
    let mut s = CheckSettings::default();
    s.set_enabled("cables", false);
    assert_eq!(s.disabled_checks(), ["cables"]);
    s.set_enabled("cables", true);
    assert!(s.active().unwrap().checks.is_empty());
    assert_eq!(serde_json::to_string(&s.active().unwrap()).unwrap(), r#"{"name":"project"}"#);
}

#![allow(unused_imports)]
use openecraft_core::settings_scheme::*;
// uses of the module
use openecraft_core::model::checks::Level;
use openecraft_core::model::graphics::{DefaultLayers, Layer};
use openecraft_core::model::potentials::{PotentialDef, WireDefaults};
use openecraft_core::model::{CrossRefs, Project, WireNumbering, WireSettings};
use openecraft_i18n::{tr_const, tr_fmt};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use openecraft_core::sample::demo_project;

#[test]
fn settings_go_from_one_project_to_another() {
    let mut a = demo_project();
    a.wire_colors = true;
    a.wire_settings.jump = openecraft_core::model::JumpStyle::Bridge;
    a.wire_settings.reroute = true;
    a.marking.wire_material = "SHOP.WIRE".into();
    a.check_settings.disabled.push("cables".into());
    openecraft_core::settings::set(&mut a, openecraft_core::settings::WARN_MOVED, "true").unwrap();
    let json = export(&a);
    let mut b = openecraft_core::model::Project::default();
    let taken = apply(&mut b, &json).unwrap();
    assert_eq!(taken.len(), 12);
    assert_eq!(openecraft_core::settings::project_values(&b), openecraft_core::settings::project_values(&a));
    assert!(openecraft_core::settings::get_bool(&b, openecraft_core::settings::WARN_MOVED));
    assert_eq!(b.potentials, a.potentials);
    assert_eq!(b.wire_numbering, a.wire_numbering);
    assert!(b.wire_colors);
    assert_eq!(b.wire_settings, a.wire_settings);
    assert_eq!(b.marking.wire_material, "SHOP.WIRE");
    assert_eq!(b.check_settings.disabled_checks(), vec!["cables".to_string()]);
}

#[test]
fn partial_schemes_change_only_their_parts() {
    let mut b = demo_project();
    let potentials = b.potentials.clone();
    let taken = apply(&mut b, r#"{ "wire_colors": true }"#).unwrap();
    assert_eq!(taken, vec!["Wire colours"]);
    assert!(b.wire_colors);
    assert_eq!(b.potentials, potentials);
    assert!(apply(&mut b, "[]").is_err());
}

#[test]
fn layers_go_to_another_project_with_their_settings() {
    let a = Project {
        layers: vec![
            Layer { name: "Background".into(), visible: true, locked: true, print: false, color: Some([128, 128, 128]), ..Default::default() },
            Layer { name: "Texts".into(), visible: false, locked: false, print: true, color: None, ..Default::default() },
        ],
        ..Default::default()
    };
    let json = export_layers(&a);
    assert!(!json.contains("wire_numbering"));
    let mut b = Project {
        layers: vec![
            Layer { name: "Texts".into(), visible: true, locked: true, print: false, color: None, ..Default::default() },
            Layer { name: "Own".into(), visible: true, locked: false, print: true, color: None, ..Default::default() },
        ],
        ..Default::default()
    };
    assert_eq!(apply(&mut b, &json).unwrap(), vec!["Layers"]);
    // Layers of the file take its settings, the project's own stay.
    let names: Vec<&str> = b.layers.iter().map(|l| l.name.as_str()).collect();
    assert_eq!(names, ["Texts", "Own", "Background"]);
    assert_eq!(b.layers[0], a.layers[1]);
    assert_eq!(b.layers[2], a.layers[0]);
    // The whole scheme carries them too.
    let mut c = Project::default();
    apply(&mut c, &export(&a)).unwrap();
    assert_eq!(c.layers, a.layers);
}

#[test]
fn the_warning_of_an_older_scheme_file_becomes_the_setting() {
    let mut b = demo_project();
    apply(&mut b, r#"{ "wire_settings": { "warn_moved": true } }"#).unwrap();
    assert!(!b.wire_settings.warn_moved);
    assert_eq!(openecraft_core::settings::project_values(&b).get(openecraft_core::settings::WARN_MOVED).map(String::as_str), Some("true"));
}

#[test]
fn a_scheme_with_an_unknown_or_refused_setting_is_taken_whole_or_not_at_all() {
    use openecraft_core::settings::{get_bool, project_values, WARN_MOVED};
    let mut b = Project::default();
    // A newer version's further setting is left out; a JSON yes / no is read as level files read it.
    let taken = apply(&mut b, r#"{ "wire_colors": true, "settings": { "project.newer": "x", "project.warn_moved": true } }"#).unwrap();
    assert!(taken.contains(&"Settings") && b.wire_colors && get_bool(&b, WARN_MOVED));
    let before = b.clone();
    assert!(apply(&mut b, r#"{ "wire_colors": false, "settings": { "warn_moved": "maybe" } }"#).is_err());
    assert_eq!(b, before, "nothing taken from a scheme with a refused value");
    assert_eq!(project_values(&b).get(WARN_MOVED).map(String::as_str), Some("true"));
}

#[test]
fn a_scheme_with_a_setting_of_this_computer_changes_nothing() {
    let mut b = Project::default();
    let before = b.clone();
    let e = apply(&mut b, r#"{ "wire_colors": true, "settings": { "reopen_last_project": true } }"#).unwrap_err();
    assert!(e.contains("set_setting_level"), "{e}");
    assert_eq!(b, before, "nothing taken before the refusal");
}

#[test]
fn an_older_scheme_with_warn_moved_off_turns_it_off() {
    let mut b = Project::default();
    openecraft_core::settings::set(&mut b, openecraft_core::settings::WARN_MOVED, "true").unwrap();
    apply(&mut b, r#"{ "wire_settings": { "warn_moved": false } }"#).unwrap();
    assert!(!openecraft_core::settings::get_bool(&b, openecraft_core::settings::WARN_MOVED));
}

#[test]
fn a_scheme_of_this_version_leaves_the_older_field_of_the_project_as_its_value() {
    use openecraft_core::settings::{get_bool, project_values, WARN_MOVED};
    // The exporter has no project value; the project took its value from an older version.
    let json = export(&Project::default());
    let mut b = Project::default();
    b.wire_settings.warn_moved = true;
    apply(&mut b, &json).unwrap();
    assert_eq!(project_values(&b).get(WARN_MOVED).map(String::as_str), Some("true"));
    assert!(get_bool(&b, WARN_MOVED));
}

#[test]
fn a_scheme_with_undo_steps_out_of_range_leaves_the_project_as_it_was() {
    let mut a = demo_project();
    a.wire_numbering.prefix = "W".into();
    let mut json: serde_json::Value = serde_json::from_str(&export(&a)).unwrap();
    for bad in [serde_json::json!(0), serde_json::json!(20000), serde_json::json!(-5)] {
        json["settings"] = serde_json::json!({ "project.undo_steps": bad });
        let mut b = Project::default();
        let before = b.clone();
        assert!(apply(&mut b, &json.to_string()).is_err(), "{bad}");
        assert_eq!((&b.wire_numbering, &b.layers), (&before.wire_numbering, &before.layers));
    }
    // JSON null: no value, also for a setting of this computer.
    json["settings"] = serde_json::json!({ "project.identity": null, "project.undo_steps": 50 });
    let mut b = Project::default();
    apply(&mut b, &json.to_string()).unwrap();
    assert_eq!(openecraft_core::settings::undo_steps(&b), 50);
}

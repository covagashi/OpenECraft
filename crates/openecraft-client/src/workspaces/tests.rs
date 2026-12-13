use super::*;
use serde_json::json;

fn raw(value: Value) -> Raw {
    serde_json::from_value(value).unwrap()
}

fn names(list: &[Raw]) -> Vec<&str> {
    list.iter().map(Definition::name).collect()
}

#[test]
fn a_file_keeps_the_fields_it_does_not_know() {
    let list = vec![raw(json!({"name": "PLC", "description": "PLC work", "workspace": "schematic", "dock": "{\"tiles\":1}", "future": [1, 2]}))];
    let text = to_file(&list);
    let back: Vec<Raw> = from_file(&text).unwrap();
    assert_eq!(back, list);
    assert_eq!(back[0].description(), "PLC work");
    assert_eq!(back[0].workspace(), "schematic");
    assert!(from_file::<Raw>(r#"{"kind":"openecraft_ribbon","workspaces":[]}"#).is_err());
    assert!(from_file::<Raw>("[1]").is_err());
}

#[test]
fn import_refuses_or_renames_on_a_name_conflict() {
    let mut list = vec![raw(json!({"name": "PLC"}))];
    let incoming = || vec![raw(json!({"name": "PLC", "workspace": "panel"})), raw(json!({"name": "Review"}))];
    let e = import(&mut list, incoming(), Conflict::Refuse).unwrap_err();
    assert!(e.contains("PLC"), "{e}");
    assert_eq!(list.len(), 1, "nothing is imported");
    assert_eq!(import(&mut list, incoming(), Conflict::Rename).unwrap(), ["PLC (2)", "Review"]);
    assert_eq!(names(&list), ["PLC", "PLC (2)", "Review"]);
    assert_eq!(list[1].workspace(), "panel");
    // Twice the same name in one file is a conflict too.
    let twice = vec![raw(json!({"name": "A"})), raw(json!({"name": "A"}))];
    assert!(import(&mut list, twice.clone(), Conflict::Refuse).is_err());
    assert_eq!(import(&mut list, twice, Conflict::Rename).unwrap(), ["A", "A (2)"]);
    assert!(import(&mut list, vec![raw(json!({"name": " "}))], Conflict::Rename).is_err());
    assert_eq!(Conflict::parse("rename"), Ok(Conflict::Rename));
    assert_eq!(Conflict::parse(""), Ok(Conflict::Refuse));
    assert!(Conflict::parse("replace").is_err());
}

#[test]
fn copy_takes_a_free_name() {
    let mut list = vec![raw(json!({"name": "PLC", "description": "d", "dock": "x"}))];
    assert_eq!(copy(&mut list, "PLC", " Mine ").unwrap(), "Mine");
    assert_eq!(list[1].0.get("dock"), Some(&json!("x")));
    assert_eq!(list[1].description(), "d");
    assert!(copy(&mut list, "PLC", "Mine").is_err());
    assert!(copy(&mut list, "PLC", "").is_err());
    assert!(copy(&mut list, "gone", "other").is_err());
    assert_eq!(free_name(&list, "PLC"), "PLC (2)");
    assert_eq!(free_name(&list, "New"), "New");
}

#[test]
fn a_template_overwrites_the_arrangement_and_keeps_name_and_description() {
    let mut list = vec![raw(json!({"name": "PLC", "description": "For PLC work", "workspace": "schematic", "dock": "x", "ribbon": "y"}))];
    overwrite(&mut list, "PLC", "panel").unwrap();
    assert_eq!(list[0], raw(json!({"name": "PLC", "description": "For PLC work", "workspace": "panel"})));
    assert!(overwrite(&mut list, "PLC", "cockpit").is_err());
    assert!(overwrite(&mut list, "gone", "panel").is_err());
}

#[test]
fn pick_takes_the_named_or_all() {
    let list = vec![raw(json!({"name": "A"})), raw(json!({"name": "B"}))];
    assert_eq!(pick(&list, &[]).unwrap().len(), 2);
    assert_eq!(names(&pick(&list, &["B".into()]).unwrap()), ["B"]);
    assert!(pick(&list, &["C".into()]).is_err());
}

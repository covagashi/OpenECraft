use super::*;
use serde_json::json;

#[test]
fn a_level_is_written_as_its_name_or_its_format() {
    for (by, written) in [
        (LevelKey::Structure, json!({"by": "structure"})),
        (LevelKey::Type, json!({"by": "type"})),
        (LevelKey::Format("device.location".into()), json!({"by": {"format": "device.location"}})),
    ] {
        let level = ViewLevel { by };
        assert_eq!(serde_json::to_value(&level).unwrap(), written);
        assert_eq!(serde_json::from_value::<ViewLevel>(written).unwrap(), level);
    }
    assert!(serde_json::from_value::<ViewLevel>(json!({"by": "unknown"})).is_err());
}

#[test]
fn forms_without_views_are_written_as_before() {
    let mut forms = Forms::default();
    let written = serde_json::to_value(&forms).unwrap();
    assert!(written.get("view_defs").is_none(), "{written}");
    assert_eq!(serde_json::from_value::<Forms>(written).unwrap(), forms);
    let def: ViewDef = serde_json::from_value(json!({"name": "by_place", "title": "By place", "root": "device", "levels": [{"by": {"format": "device.location"}}]})).unwrap();
    assert_eq!((def.title.as_ref(), &def.root), ("By place", &ReportRoot::Device));
    forms.view_defs.push(def);
    assert_eq!(serde_json::from_value::<Forms>(serde_json::to_value(&forms).unwrap()).unwrap(), forms);
}

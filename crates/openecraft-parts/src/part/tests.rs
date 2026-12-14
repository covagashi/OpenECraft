use super::*;

#[test]
fn literal_part_counts_preserve_zero_and_default_legacy_counts() {
    let old:PartRef=serde_json::from_str(r#"{"number":"LEGACY","count":0}"#).unwrap();
    assert_eq!(old.quantity(),1);assert!(!old.total);
    let literal=PartRef {number:"ZERO".into(),count:0,total:true};
    assert_eq!(literal.quantity(),0);
    assert_eq!(serde_json::from_str::<PartRef>(&serde_json::to_string(&literal).unwrap()).unwrap(),literal);
    assert!(!serde_json::to_string(&old).unwrap().contains("total"));
}

#[test]
fn merge_adds_and_updates() {
    let mut db = PartsDb { parts: vec![Part { number: "A".into(), description: "old".into(), ..Default::default() }] };
    let incoming = vec![
        Part { number: "A".into(), description: "new".into(), ..Default::default() },
        Part { number: "B".into(), ..Default::default() },
    ];
    assert_eq!(db.merge(incoming.clone()), (1, 1));
    assert_eq!(db.get("A").unwrap().description, "new");
    // Same data again: nothing changes.
    assert_eq!(db.merge(incoming), (0, 0));
}

#[test]
fn reset_and_bulk_delete_of_an_overfilled_database() {
    let mut db = PartsDb::default();
    let catalog = db.parts.len();
    db.merge((0..1000).map(|i| Part { number: format!("IMPORTED.{i}"), ..Default::default() }).collect());
    assert_eq!(db.parts.len(), catalog + 1000);
    // Bulk delete takes exactly the named parts, unknown numbers are ignored.
    let checked: std::collections::BTreeSet<String> = ["IMPORTED.1".into(), "IMPORTED.999".into(), "NOPE".into()].into();
    assert_eq!(db.remove_parts(&checked), 2);
    assert!(db.get("IMPORTED.1").is_none() && db.get("IMPORTED.2").is_some());
    // Reset drops the import and restores the example catalog a fresh database holds.
    assert_eq!(db.reset(), catalog + 998);
    assert_eq!(db, PartsDb::default());
}

#[test]
fn unique_numbers() {
    let list = vec![Part { number: "X".into(), ..Default::default() }, Part { number: "X_1".into(), ..Default::default() }];
    assert_eq!(unique_number(&list, "Y"), "Y");
    assert_eq!(unique_number(&list, "X"), "X_2");
}

#[test]
fn technical_data_values() {
    let p = crate::default_catalog().into_iter().find(|p| p.number == "GEN.CBL-4G1.5").unwrap();
    assert_eq!(p.tech_value("cores"), Some("BN BK GY GNYE"));
    assert_eq!(p.tech_value("Cross-section"), Some("1.5 mm²"));
    assert_eq!(p.tech_value("Voltage"), None);
    assert_eq!(p.quantity_unit, "m");
    let mut q = Part { tech_data: "IP: 55
Mounting size: 1 x 2
Colour: RAL 7035".into(), ..Default::default() };
    q.set_tech_value("mounting size", Some("700 x 1896"));
    assert_eq!(q.tech_data, "IP: 55
mounting size: 700 x 1896
Colour: RAL 7035");
    q.set_tech_value("Door hinge", Some("right"));
    q.set_tech_value("IP", None);
    assert_eq!(q.tech_data, "mounting size: 700 x 1896
Colour: RAL 7035
Door hinge: right");
}

#[test]
fn function_kinds_have_unique_titles_and_short_names() {
    let titles: std::collections::BTreeSet<_> = FnKind::ALL.iter().map(|k| k.title()).collect();
    assert_eq!(titles.len(), FnKind::ALL.len());
    for k in FnKind::ALL {
        assert_eq!(FnKind::from_short(k.short()), Some(k), "{}", k.title());
    }
}

#[test]
fn catalog_uses_the_function_kinds() {
    // Every kind except the generic one appears in a part of the example catalog.
    let parts = crate::default_catalog();
    for k in FnKind::ALL.into_iter().filter(|k| *k != FnKind::Generic) {
        assert!(parts.iter().any(|p| p.functions.iter().any(|f| f.kind == k)), "no part with {}", k.title());
    }
}

#[test]
fn the_stored_database_is_read_back() {
    let db = PartsDb { parts: vec![Part { number: "A.1".to_string(), ..Default::default() }] };
    assert_eq!(PartsDb::from_json(&db.to_json()), Some(db));
    assert_eq!(PartsDb::from_json(""), None);
    assert_eq!(PartsDb::from_json("(parts:[])"), None, "not JSON");
}

#[test]
fn eplan_representations_are_told_from_diagnostics() {
    let mut part = Part::default();
    assert!(!part.has_eplan_representations());
    part.eplan_variants.push(serde_json::json!({"source": "x_3D.ema", "error": "Missing EMA x_3D.ema"}).into());
    assert!(!part.has_eplan_representations(), "a note alone is no representation");
    part.eplan_variants.push(serde_json::json!({"symbol": {"key": "user:ema:x:1:0"}}).into());
    assert!(part.has_eplan_representations());
}

#[test]
fn the_text_fields_are_those_their_names_give_in_order() {
    // Changing the fields of the search changes their names, which rebuilds every index of them.
    let mut p = Part::default();
    let json = serde_json::to_value(&p).unwrap();
    let mut v = json.as_object().unwrap().clone();
    for name in TEXT_FIELDS {
        v.insert(name.to_string(), serde_json::Value::String(format!("<{name}>")));
    }
    p = serde_json::from_value(serde_json::Value::Object(v)).unwrap();
    assert_eq!(p.text_fields().map(String::from), TEXT_FIELDS.map(|n| format!("<{n}>")));
}

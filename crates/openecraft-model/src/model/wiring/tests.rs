use super::*;

#[test]
fn wire_labels_read_live_attributes_and_keep_their_position_when_rebased() {
    let mut wire = Wire {a:p(10.,20.),b:p(50.,20.),core:"BN".into(),..Default::default()};
    let mut label = WireLabel {along:0.25,offset:p(-0.5,-0.25),..Default::default()};
    assert_eq!(label.text(&wire),"BN");
    wire.core="BU".into();
    assert_eq!(label.text(&wire),"BU");
    let position = label.position(&wire);
    label.rebase(&wire,p(80.,20.),p(10.,20.));
    wire.a=p(80.,20.);wire.b=p(10.,20.);
    assert_eq!(label.position(&wire),position);
    assert!(label.is_valid());
    label.along=f32::NAN;
    assert!(!label.is_valid());
}

#[test]
fn labels_of_older_files_load_and_save_unchanged() {
    let old = serde_json::json!([
        {"kind":"Core","along":0.25,"offset":{"x":-0.5,"y":-0.25},"size":2.0,"anchor":"Left","angle":-90.0,"color":null},
        {"kind":"Color","along":0.5,"offset":{"x":1.0,"y":0.0},"size":3.5,"anchor":"Left","angle":0.0,"color":[255,0,0]},
        {"along":0.75}
    ]);
    let labels: Vec<WireLabel> = serde_json::from_value(old.clone()).unwrap();
    assert_eq!(labels.iter().map(|l| l.kind).collect::<Vec<_>>(), [WireLabelKind::Core, WireLabelKind::Color, WireLabelKind::Core]);
    let saved = serde_json::to_value(&labels).unwrap();
    assert_eq!(saved[0], old[0]);
    assert_eq!(saved[1], old[1]);
}

#[test]
fn cross_section_labels_round_trip_and_read_the_wire() {
    let wire = Wire {cross_section:"1.5 mm²".into(),..Default::default()};
    let label = WireLabel {kind:WireLabelKind::CrossSection,..Default::default()};
    assert_eq!(label.text(&wire),"1.5 mm²");
    assert!(label.is_resulting());
    let saved = serde_json::to_string(&label).unwrap();
    assert!(saved.contains("\"kind\":\"CrossSection\""));
    assert_eq!(serde_json::from_str::<WireLabel>(&saved).unwrap(), label);
    assert_eq!(WireLabelKind::ALL.len(), 5);
}

#[test]
fn labels_of_unknown_kinds_load_as_unknown_and_show_nothing() {
    let label: WireLabel = serde_json::from_value(serde_json::json!({"kind":"PartNumber","along":0.5})).unwrap();
    assert_eq!(label.kind, WireLabelKind::Unknown);
    assert_eq!(label.text(&Wire {core:"BN".into(),..Default::default()}), "");
    assert!(!label.is_resulting());
    assert!(!WireLabelKind::ALL.contains(&WireLabelKind::Unknown));
    assert_eq!(WireLabelKind::default(), WireLabelKind::Core);
}

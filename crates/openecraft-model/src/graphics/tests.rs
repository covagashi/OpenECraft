use super::*;

#[test]
fn the_built_in_line_types_keep_the_names_layers_stored_before_the_table() {
    for t in LineType::ALL {
        assert_eq!(find_line_type(&[], t.name()).map(|d| d.name.as_str()), Some(t.name()));
    }
    let dash_dot = find_line_type(&[], "dash_dot").unwrap().dashes(0.0, 0.25).unwrap();
    let close = |a: f64, b: f64| (a - b).abs() < 1e-5;
    assert!(close(dash_dot.period, 8.8) && dash_dot.marks.len() == 2, "{dash_dot:?}");
    assert!(close(dash_dot.marks[0].1, 6.0) && close(dash_dot.marks[1].0, 7.2) && close(dash_dot.marks[1].1, 0.4), "{dash_dot:?}");
    assert!(find_line_type(&[], "solid").unwrap().is_solid());
    // A table entry with a built-in name is not used.
    let own = [LineTypeDef { name: "dashed".into(), pattern: vec![9.0, -1.0], ..Default::default() }];
    assert_eq!(find_line_type(&own, "dashed").unwrap().pattern, [1.5, -1.0]);
}

#[test]
fn a_pattern_is_stretched_to_its_length_and_dots_are_as_long_as_the_line_is_wide() {
    let t = LineTypeDef { name: "Centre".into(), pattern: vec![4.0, -1.0, 0.0, -1.0], ..Default::default() };
    assert_eq!(t.drawn_length(0.0), 6.0);
    let d = t.dashes(12.0, 0.5).unwrap();
    assert_eq!(d.period, 12.0);
    assert_eq!(d.marks, [(0.0, 8.0), (10.0, 0.5)]);
    // The length of the line type, then the one of the object.
    let t = LineTypeDef { length: 3.0, ..t };
    assert_eq!(t.dashes(0.0, 0.5).unwrap().period, 3.0);
    assert_eq!(t.dashes(9.0, 0.5).unwrap().period, 9.0);
    // Without a gap, of gaps alone (it would draw nothing), too short or not numbers: solid.
    assert!(LineTypeDef { pattern: vec![-2.0], ..Default::default() }.is_solid());
    assert!(LineTypeDef { pattern: vec![2.0, 1.0], ..Default::default() }.is_solid());
    assert!(LineTypeDef { pattern: vec![0.05, -0.05], ..Default::default() }.is_solid());
    assert!(LineTypeDef { pattern: vec![f32::NAN, -1.0], ..Default::default() }.is_solid());
}

#[test]
fn patterns_are_read_and_written_as_text() {
    assert_eq!(parse_pattern("6 -1.2, 0.4;-1.2"), Some(vec![6.0, -1.2, 0.4, -1.2]));
    assert_eq!(parse_pattern("6 x"), None);
    assert_eq!(parse_pattern("inf -1"), None);
    assert_eq!(pattern_text(&[6.0, -1.2, 0.0]), "6 -1.2 0");
}

#[test]
fn old_layers_and_shapes_read_unchanged_and_new_ones_keep_a_look_for_older_versions() {
    let old: Layer = serde_json::from_str(r#"{"name":"Hidden","line_type":"dash_dot"}"#).unwrap();
    assert_eq!((old.line_type, old.line_type_key()), (LineType::DashDot, "dash_dot"));
    let shape: Shape = serde_json::from_str(r#"{"id":1,"dashed":true}"#).unwrap();
    assert_eq!(shape_line_type_key(&shape), "dashed");
    let table = [LineTypeDef { name: "Phantom".into(), pattern: vec![10.0, -2.0], ..Default::default() }];
    let mut layer = Layer::new("Hidden");
    layer.set_line_type("Phantom", &table);
    let json = serde_json::to_value(&layer).unwrap();
    assert_eq!((json["line_type"].as_str(), json["line_type_name"].as_str()), (Some("dashed"), Some("Phantom")));
    // Back to a built-in one: stored as before.
    layer.set_line_type("dash_dot", &table);
    assert_eq!(serde_json::to_value(&layer).unwrap(), serde_json::json!({ "name": "Hidden", "visible": true, "locked": false, "print": true, "line_type": "dash_dot" }));
    let mut s = Shape::default();
    set_shape_line_type(&mut s, "Phantom", &table);
    assert!(s.dashed && s.line_type == "Phantom");
    set_shape_line_type(&mut s, "dashed", &table);
    assert!(s.dashed && s.line_type.is_empty());
    set_shape_line_type(&mut s, "", &table);
    assert!(!s.dashed && shape_line_type_key(&s).is_empty());
}

#[test]
fn the_table_is_defined_and_removed_with_its_users() {
    let mut prj = Project::default();
    assert!(define_line_type(&mut prj, LineTypeDef { name: "dotted".into(), ..Default::default() }).is_err());
    assert!(define_line_type(&mut prj, LineTypeDef { name: " ".into(), ..Default::default() }).is_err());
    assert!(define_line_type(&mut prj, LineTypeDef { name: "Long".into(), length: -1.0, ..Default::default() }).is_err());
    define_line_type(&mut prj, LineTypeDef { name: " Long ".into(), pattern: vec![2.0], ..Default::default() }).unwrap();
    assert_eq!(prj.line_types[0].name, "Long");
    let mut layer = Layer::new("A");
    layer.set_line_type("Long", &prj.line_types);
    assert_eq!(layer.line_type, LineType::Solid);
    prj.layers.push(layer);
    prj.pages[0].graphics_mut().shapes_mut().push(Shape { id: 1, line_type: "Long".into(), ..Default::default() });
    // A gap now: the look for older versions follows.
    define_line_type(&mut prj, LineTypeDef { name: "Long".into(), pattern: vec![2.0, -1.0], ..Default::default() }).unwrap();
    assert_eq!(prj.line_types.len(), 1);
    assert_eq!(prj.layers[0].line_type, LineType::Dashed);
    assert!(prj.pages[0].graphics().shapes()[0].dashed);
    assert_eq!(line_type_names(&prj.line_types).last().map(String::as_str), Some("Long"));
    assert!(remove_line_type(&mut prj, "dashed").is_err());
    assert_eq!(remove_line_type(&mut prj, "Long"), Ok(2));
    assert!(prj.line_types.is_empty() && prj.layers[0].line_type_name.is_empty() && prj.pages[0].graphics().shapes()[0].line_type.is_empty());
    assert!(prj.pages[0].graphics().shapes()[0].dashed, "drawn dashed as older versions do");
    assert!(remove_line_type(&mut prj, "Long").is_err());
}

#[test]
fn the_look_resolves_the_line_type_of_a_shape() {
    let mut prj = Project::default();
    prj.line_types.push(LineTypeDef { name: "Long".into(), pattern: vec![2.0, -1.0], ..Default::default() });
    let mut layer = Layer::new("A");
    layer.set_line_type("Long", &prj.line_types);
    prj.layers.push(layer);
    prj.layers.push(Layer { line_type: LineType::DashDot, line_type_name: "Gone".into(), ..Layer::new("B") });
    let on = |layer: &str, s: &Shape| Look::of(&prj, layer).shape_line_type(s).name.clone();
    assert_eq!(on("A", &Shape::default()), "Long");
    assert_eq!(on("A", &Shape { dashed: true, ..Default::default() }), "dashed");
    assert_eq!(on("A", &Shape { line_type: "dotted".into(), ..Default::default() }), "dotted");
    assert_eq!(on("B", &Shape::default()), "dash_dot", "a name the table lacks: the stored line type");
    assert_eq!(on("", &Shape { line_type: "Gone".into(), ..Default::default() }), "solid");
    assert_eq!(Look::NONE.line_type().name, "solid");
}

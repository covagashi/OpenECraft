#![allow(unused_imports)]
use openecraft_core::graphics::*;
// uses of the module
use openecraft_core::geom::{dist_to_segment, p, P, R};
use openecraft_core::model::*;
use openecraft_core::model::graphics::{DefaultLayers, Layer, LineType};

#[test]
fn circle_outline_and_bounds() {
    let s = Shape { kind: ShapeKind::Circle, a: p(10.0, 10.0), b: p(15.0, 10.0), ..Default::default() };
    let r = shape_bounds(&s);
    assert!((r.min.x - 5.0).abs() < 0.01 && (r.max.y - 15.0).abs() < 0.01);
    assert!(shape_hit(&s, p(10.0, 5.0), 0.2));
    assert!(!shape_hit(&s, p(10.0, 10.0), 0.2));
    let filled = Shape { fill: true, ..s };
    assert!(shape_hit(&filled, p(10.0, 10.0), 0.2));
}

#[test]
fn arc_runs_counter_clockwise() {
    let s = Shape { kind: ShapeKind::Arc, a: p(0.0, 0.0), b: p(10.0, 0.0), sweep: 90.0, ..Default::default() };
    let (pts, closed) = outline(&s);
    assert!(!closed);
    let last = *pts.last().unwrap();
    // y points down: a quarter turn counter-clockwise ends above the centre.
    assert!(last.dist(p(0.0, -10.0)) < 0.01, "{last:?}");
}

#[test]
fn a_sector_is_its_arc_closed_by_the_two_radii() {
    let s = Shape { kind: ShapeKind::Arc, a: p(0.0, 0.0), b: p(10.0, 0.0), sweep: 90.0, pie: true, fill: true, ..Default::default() };
    let (pts, closed) = outline(&s);
    assert!(closed && is_sector(&s) && shape_closed(&s));
    assert!(!shape_closed(&Shape { pie: false, ..s.clone() }), "a plain arc is open");
    assert!(pts[0].dist(p(0.0, 0.0)) < 0.01, "{pts:?}");
    assert!(pts[1].dist(p(10.0, 0.0)) < 0.01, "{pts:?}");
    assert!(pts.last().unwrap().dist(p(0.0, -10.0)) < 0.01, "{pts:?}");
    // Filled: a point inside the pie hits, one beside it in the same circle does not.
    assert!(shape_hit(&s, p(3.0, -3.0), 0.1));
    assert!(!shape_hit(&s, p(-3.0, 3.0), 0.1));
    // The outline runs along both radii and the quarter of the circle.
    let (_, len) = shape_size(&s);
    assert!((len - (20.0 + std::f32::consts::FRAC_PI_2 * 10.0)).abs() < 0.1, "{len}");
}

#[test]
fn a_sector_is_stored_as_an_arc_that_older_versions_read() {
    let page: Page = serde_json::from_str(r#"{"shapes":[{"id":1,"kind":"Arc","b":{"x":10.0,"y":0.0},"sweep":90.0,"pie":true},{"id":2,"kind":"Arc","b":{"x":10.0,"y":0.0},"sweep":90.0}]}"#).unwrap();
    let shapes = page.graphics().shapes();
    assert!(is_sector(&shapes[0]));
    assert!(!shapes[1].pie && !is_sector(&shapes[1]), "without pie: a plain arc");
    let text = serde_json::to_string(&shapes[0]).unwrap();
    assert!(text.contains(r#""kind":"Arc""#) && text.contains(r#""pie":true"#), "{text}");
    assert!(!serde_json::to_string(&shapes[1]).unwrap().contains("pie"));
}

#[test]
fn unknown_fields_of_a_shape_survive_a_round_trip() {
    let text = r#"{"id":1,"kind":"Arc","b":{"x":10.0,"y":0.0},"sweep":90.0,"pie":true,"arrow":"end"}"#;
    let s: Shape = serde_json::from_str(text).unwrap();
    assert!(is_sector(&s));
    assert_eq!(s.extra.get("arrow"), Some(&serde_json::json!("end")));
    let again = serde_json::to_string(&s).unwrap();
    assert!(again.contains(r#""arrow":"end""#), "{again}");
    assert_eq!(serde_json::from_str::<Shape>(&again).unwrap(), s);
}

#[test]
fn a_plain_line_is_written_as_before() {
    let line = Shape { id: 1, b: p(10.0, 0.0), ..Default::default() };
    assert_eq!(serde_json::to_string(&line).unwrap(), r#"{"id":1,"kind":"Line","a":{"x":0.0,"y":0.0},"b":{"x":10.0,"y":0.0},"dashed":false}"#);
    assert_eq!(split_form(|| serde_json::to_string(&line).unwrap()), r#"{"id":1,"b":{"x":10.0,"y":0.0}}"#);
}

#[test]
fn a_typed_radius_keeps_the_centre_the_start_angle_and_the_sweep() {
    for pie in [false, true] {
        let mut s = Shape { kind: ShapeKind::Arc, a: p(5.0, 5.0), b: p(8.0, 9.0), sweep: 120.0, pie, ..Default::default() };
        // 500 mm at 1 : 50 is 10 mm on the page.
        set_radius(&mut s, 500.0 / 50.0);
        assert_eq!((s.a, s.sweep, s.pie), (p(5.0, 5.0), 120.0, pie));
        assert!((s.a.dist(s.b) - 10.0).abs() < 1e-4, "{:?}", s.b);
        assert!(s.b.dist(p(11.0, 13.0)) < 1e-4, "the start keeps its direction: {:?}", s.b);
    }
    let mut degenerate = Shape { kind: ShapeKind::Arc, a: p(5.0, 5.0), b: p(5.0, 5.0), sweep: 90.0, ..Default::default() };
    set_radius(&mut degenerate, 10.0);
    assert_eq!(degenerate.b, p(5.0, 5.0));
}

#[test]
fn a_mirrored_clip_turns_its_sectors_the_other_way() {
    let mut clip = openecraft_core::model::ops::Clip::default();
    clip.shapes.push(Shape { kind: ShapeKind::Arc, a: p(0.0, 0.0), b: p(10.0, 0.0), sweep: 90.0, pie: true, ..Default::default() });
    clip.transform(0, true);
    // The upper right quarter (y down) becomes the upper left one.
    let (pts, _) = outline(&clip.shapes[0]);
    assert!(pts[1].dist(p(-10.0, 0.0)) < 0.01, "{pts:?}");
    assert!(pts.last().unwrap().dist(p(0.0, -10.0)) < 0.01, "{pts:?}");
    assert!(pts.iter().all(|q| q.x <= 0.01 && q.y <= 0.01), "{pts:?}");
}

#[test]
fn polygon_hit_inside() {
    let s = Shape { kind: ShapeKind::Polygon, pts: vec![p(0.0, 0.0), p(10.0, 0.0), p(0.0, 10.0)], fill: true, ..Default::default() };
    assert!(shape_hit(&s, p(2.0, 2.0), 0.1));
    assert!(!shape_hit(&s, p(8.0, 8.0), 0.1));
}

#[test]
fn horizontal_dimension() {
    let d = Dimension { kind: DimKind::Horizontal, a: p(10.0, 50.0), b: p(40.0, 60.0), offset: 10.0, ..Default::default() };
    assert_eq!(dim_text(&d), "30");
    let g = dim_geom(&d);
    // Dimension line 10 mm above `a`, from x 10 to x 40.
    assert_eq!(g.line, (p(10.0, 40.0), p(40.0, 40.0)));
    // The second extension line runs vertically from `b`.
    assert_eq!(g.ext[1].0.x, 40.0);
    assert_eq!(g.ext[1].1.x, 40.0);
    assert!((dim_offset_through(&d, p(25.0, 30.0)) - 20.0).abs() < 1e-4);
}

#[test]
fn dimension_scale_unit_and_text() {
    let mut d = Dimension { a: p(0.0, 0.0), b: p(0.0, 25.0), scale: 10.0, decimals: 1, unit: "mm".into(), ..Default::default() };
    assert_eq!(dim_text(&d), "250.0 mm");
    d.text = "approx. 250".into();
    assert_eq!(dim_text(&d), "approx. 250");
}

#[test]
fn layers_hide_rename_remove() {
    let mut prj = Project::default();
    prj.layers.push(Layer { print: false, ..Layer::new("Notes") });
    prj.pages[0].texts.push(TextItem { id: 5, layer: "Notes".into(), ..Default::default() });
    assert!(shown(&prj, "Notes", false));
    assert!(!shown(&prj, "Notes", true));
    assert!(shown(&prj, "", true));
    assert_eq!(item_layer(&prj.pages[0], 5), Some("Notes"));
    rename_layer(&mut prj, "Notes", "Hints");
    assert_eq!(prj.pages[0].texts[0].layer, "Hints");
    assert_eq!(layer_count(&prj, "Hints"), 1);
    remove_layer(&mut prj, "Hints");
    assert!(prj.layers.is_empty());
    assert_eq!(prj.pages[0].texts[0].layer, "");
}

#[test]
fn layer_names_include_used_ones() {
    let mut prj = Project::default();
    prj.layers.push(Layer::new("A"));
    prj.pages[0].graphics_mut().shapes_mut().push(Shape { layer: "B".into(), ..Default::default() });
    assert_eq!(layer_names(&prj), vec!["A".to_string(), "B".to_string()]);
}

#[test]
fn image_pixel_size_from_headers() {
    let mut png = b"\x89PNG\r\n\x1a\n\0\0\0\rIHDR".to_vec();
    png.extend_from_slice(&200u32.to_be_bytes());
    png.extend_from_slice(&100u32.to_be_bytes());
    assert_eq!(image_pixels(&png), Some([200, 100]));
    let jpeg = [0xFF, 0xD8, 0xFF, 0xE0, 0, 4, 0, 0, 0xFF, 0xC0, 0, 11, 8, 0, 50, 0, 80, 3, 0, 0, 0];
    assert_eq!(image_pixels(&jpeg), Some([80, 50]));
    assert_eq!(image_pixels(b"GIF89a"), None);
}

#[test]
fn image_keeps_aspect_ratio() {
    let mut prj = Project::default();
    let mut png = b"\x89PNG\r\n\x1a\n\0\0\0\rIHDR".to_vec();
    png.extend_from_slice(&200u32.to_be_bytes());
    png.extend_from_slice(&100u32.to_be_bytes());
    let id = add_image(&mut prj, 0, p(10.0, 10.0), "logo.png", &png, 60.0, "");
    let img = prj.pages[0].graphics().images().iter().find(|i| i.id == id).unwrap();
    assert_eq!(img.b, p(70.0, 40.0));
    assert_eq!(img.file.bytes().unwrap(), png);
}

#[test]
fn layer_names_stay_unique_and_not_empty() {
    let names = vec!["Notes".to_string(), "Frame".to_string()];
    assert_eq!(layer_rename_problem(&names, "Notes", "Notes"), None);
    assert_eq!(layer_rename_problem(&names, "Notes", "Notes 2"), None);
    assert_eq!(layer_rename_problem(&names, "Notes", "Frame"), Some("Name already used"));
    assert_eq!(layer_rename_problem(&names, "Notes", " "), Some("A layer needs a name"));
}

#[test]
fn drawing_scales_are_written_as_ratios() {
    assert_eq!(scale_text(1.0), "1 : 1");
    assert_eq!(scale_text(50.0), "1 : 50");
    assert_eq!(scale_text(0.5), "2 : 1");
    assert_eq!(scale_text(12.5), "1 : 12.5");
    assert_eq!(scale_text(0.0), "1 : 1");
    let mut page = Page::default();
    assert_eq!(page_scale(&page), 1.0);
    page.scale = -3.0;
    assert_eq!(page_scale(&page), 1.0);
    page.scale = 100.0;
    assert_eq!(page_scale(&page), 100.0);
    // A page at 1 : 1 keeps no scale in the file.
    assert!(!serde_json::to_string(&Page::default()).unwrap().contains("scale"));
    let back: Page = serde_json::from_str(&serde_json::to_string(&page).unwrap()).unwrap();
    assert_eq!(back.scale, 100.0);
}

#[test]
fn shapes_have_a_size_and_a_length() {
    let rect = Shape { kind: ShapeKind::Rect, a: p(0.0, 0.0), b: p(30.0, 20.0), ..Default::default() };
    assert_eq!(shape_size(&rect), (p(30.0, 20.0), 100.0));
    let line = Shape { kind: ShapeKind::Line, a: p(0.0, 0.0), b: p(3.0, 4.0), ..Default::default() };
    assert_eq!(shape_size(&line).1, 5.0);
    let circle = Shape { kind: ShapeKind::Circle, a: p(0.0, 0.0), b: p(10.0, 0.0), ..Default::default() };
    assert!((shape_size(&circle).1 - 62.83).abs() < 0.01);
    let poly = Shape { kind: ShapeKind::Polyline, pts: vec![p(0.0, 0.0), p(10.0, 0.0), p(10.0, 5.0)], ..Default::default() };
    assert_eq!(shape_size(&poly), (p(10.0, 5.0), 15.0));
}

fn styled_layer() -> Layer {
    Layer {
        line_type: LineType::Dashed,
        weight: 0.77,
        text_size: 4.5,
        text_bold: true,
        text_italic: true,
        transparency: 50,
        color: Some([200, 0, 0]),
        plot_style: "Monochrome".into(),
        ..Layer::new("Styled")
    }
}

fn project_with_styled_items(layer: &str) -> Project {
    let mut prj = Project::default();
    prj.layers.push(styled_layer());
    let pg = &mut prj.pages[0];
    pg.graphics_mut().shapes_mut().push(Shape { id: 90, kind: ShapeKind::Line, a: p(20.0, 50.0), b: p(60.0, 50.0), layer: layer.into(), ..Default::default() });
    pg.texts.push(TextItem { id: 91, pos: p(20.0, 70.0), text: "Note".into(), size: 3.0, layer: layer.into(), ..Default::default() });
    pg.graphics_mut().dimensions_mut().push(Dimension { id: 92, a: p(20.0, 100.0), b: p(60.0, 100.0), layer: layer.into(), ..Default::default() });
    prj
}

#[test]
fn layer_settings_change_the_drawing_and_the_exports() {
    let plain = openecraft_core::svg::page_svg_with(&project_with_styled_items(""), &openecraft_core::analysis::Analysis::build(&project_with_styled_items("")), 0);
    let svg = openecraft_core::svg::page_svg_with(&project_with_styled_items("Styled"), &openecraft_core::analysis::Analysis::build(&project_with_styled_items("Styled")), 0);
    assert!(!plain.contains("stroke-width=\"0.77\"") && !plain.contains("font-weight=\"bold\"") && !plain.contains("#e37f7f"));
    // Weight, line type, colour mixed with the paper (50 %: 200 -> 227, 0 -> 127), text style.
    assert!(svg.contains("stroke=\"#e37f7f\" stroke-width=\"0.77\" stroke-linecap=\"round\" stroke-dasharray"), "{svg}");
    assert!(svg.contains("font-weight=\"bold\"") && svg.contains("font-style=\"italic\""));
    assert!(svg.contains("font-size=\"5.62\""), "text height 4.5 mm");
    // Dimensions follow weight and line type too.
    assert!(svg.matches("stroke-width=\"0.77\"").count() >= 3);
    // Items with their own weight and dashes keep them.
    let mut prj = project_with_styled_items("Styled");
    prj.pages[0].graphics_mut().shapes_mut()[0].width = 1.9;
    assert!(openecraft_core::svg::page_svg_with(&prj, &openecraft_core::analysis::Analysis::build(&prj), 0).contains("stroke-width=\"1.90\""));

    let dxf = openecraft_core::dxf::pages_dxf_with(&project_with_styled_items("Styled"), &openecraft_core::analysis::Analysis::build(&project_with_styled_items("Styled")), &[0], true);
    let table = &dxf[dxf.find("USER_STYLED").unwrap()..];
    let record = &table[..table.find("\n0\nENDTAB").unwrap()];
    assert_eq!(record.replace('\n', " "), "USER_STYLED 70 0 62 7 6 DASHED 420 13107200 370 80 440 33554559");
    assert!(dxf.contains("DASHDOT"));
}

#[test]
fn dash_dot_layers_draw_strokes() {
    let mut prj = project_with_styled_items("Styled");
    prj.layers[0].line_type = LineType::DashDot;
    let svg = openecraft_core::svg::page_svg_with(&prj, &openecraft_core::analysis::Analysis::build(&prj), 0);
    assert!(svg.matches("stroke-width=\"0.77\"").count() > 6, "the line is cut into strokes");
    assert!(!svg.contains("stroke-width=\"0.77\" stroke-linecap=\"round\" stroke-dasharray"));
}

#[test]
fn new_items_land_on_the_default_layer_of_their_kind() {
    let mut prj = Project::default();
    prj.layers.push(Layer::new("Notes"));
    prj.layers.push(Layer { locked: true, ..Layer::new("Frozen") });
    prj.default_layers = DefaultLayers { text: "Notes".into(), shape: "Frozen".into(), ..Default::default() };
    assert_eq!(new_item_layer(&prj, "", GraphicKind::Text), "Notes");
    assert_eq!(new_item_layer(&prj, "", GraphicKind::Dimension), "");
    assert_eq!(new_item_layer(&prj, "", GraphicKind::Shape), "", "a locked layer takes nothing");
    assert_eq!(new_item_layer(&prj, "Frozen", GraphicKind::Text), "Frozen", "the active layer wins");
}

#[test]
fn old_files_load_with_default_layer_settings() {
    let l: Layer = serde_json::from_str(r#"{"name":"A","visible":true,"locked":false,"print":true}"#).unwrap();
    assert_eq!(l, Layer::new("A"));
    let json = serde_json::to_string(&Layer::new("A")).unwrap();
    assert!(!json.contains("weight") && !json.contains("line_type") && !json.contains("transparency"));
    let back: Layer = serde_json::from_str(&serde_json::to_string(&styled_layer()).unwrap()).unwrap();
    assert_eq!(back, styled_layer());
    let prj = Project::default();
    assert!(!serde_json::to_string(&prj).unwrap().contains("default_layers"));
    let mut prj = prj;
    prj.default_layers.text = "Notes".into();
    let back: Project = serde_json::from_str(&serde_json::to_string(&prj).unwrap()).unwrap();
    assert_eq!(back.default_layers.text, "Notes");
}

#[test]
fn renaming_or_removing_a_layer_follows_the_default_layers() {
    let mut prj = Project::default();
    prj.layers.push(Layer::new("Notes"));
    prj.default_layers.text = "Notes".into();
    rename_layer(&mut prj, "Notes", "Notes2");
    assert_eq!(prj.default_layers.text, "Notes2");
    assert_eq!(new_item_layer(&prj, "", GraphicKind::Text), "Notes2");
    remove_layer(&mut prj, "Notes2");
    assert_eq!(prj.default_layers.text, "");
    prj.default_layers.shape = "Gone".into();
    assert_eq!(new_item_layer(&prj, "", GraphicKind::Shape), "", "an unknown layer takes nothing");
}

#[test]
fn text_bounds_follow_the_text_style_of_the_layer() {
    let mut prj = project_with_styled_items("Styled");
    let t = prj.pages[0].texts[0].clone();
    let styled = openecraft_core::render::text_bounds(&prj, 0, &t);
    prj.layers[0].text_size = 0.0;
    assert!(styled.width() > openecraft_core::render::text_bounds(&prj, 0, &t).width());
}

#[test]
fn layers_are_moved_by_name() {
    let mut prj = Project::default();
    for name in ["A", "B", "C"] {
        prj.layers.push(Layer::new(name));
    }
    let names = |prj: &Project| prj.layers.iter().map(|l| l.name.clone()).collect::<Vec<_>>();
    move_layer(&mut prj, "C", Some("A")).unwrap();
    assert_eq!(names(&prj), ["C", "A", "B"]);
    move_layer(&mut prj, "C", None).unwrap();
    assert_eq!(names(&prj), ["A", "B", "C"]);
    move_layer(&mut prj, "B", Some("B")).unwrap();
    assert_eq!(names(&prj), ["A", "B", "C"]);
    assert_eq!(move_layer(&mut prj, "X", None).unwrap_err(), "No layer X");
    assert_eq!(move_layer(&mut prj, "A", Some("X")).unwrap_err(), "No layer X");
    assert!(move_layer(&mut prj, "", None).is_err(), "the default layer is not in the list");
    assert_eq!(names(&prj), ["A", "B", "C"]);
}

#[test]
fn only_layers_with_a_name_can_be_renamed_or_removed() {
    let mut prj = Project::default();
    prj.layers.push(Layer::new("A"));
    prj.pages[0].texts.push(TextItem { id: 5, layer: "Used".into(), ..Default::default() });
    assert_eq!(layer_problem(&prj, "A"), None);
    assert_eq!(layer_problem(&prj, "Used"), None, "a layer only used by items");
    assert!(layer_problem(&prj, "").is_some());
    assert!(layer_problem(&prj, "X").is_some());
}

/// #577 review: rename and remove took a layer only items use, the move refused it.
#[test]
fn a_layer_only_items_use_is_defined_and_moved() {
    let mut prj = Project::default();
    prj.layers.push(Layer::new("A"));
    prj.pages[0].texts.push(TextItem { id: 5, layer: "Used".into(), ..Default::default() });
    move_layer(&mut prj, "Used", Some("A")).unwrap();
    let names: Vec<_> = prj.layers.iter().map(|l| l.name.as_str()).collect();
    assert_eq!(names, ["Used", "A"]);
}

#[test]
fn a_spline_runs_through_its_points_and_a_closed_one_encloses_an_area() {
    let pts = vec![p(0.0, 0.0), p(10.0, -10.0), p(20.0, 0.0), p(10.0, 10.0)];
    let open = Shape { kind: ShapeKind::Polyline, pts: pts.clone(), spline: true, ..Default::default() };
    let (curve, closed) = outline(&open);
    assert!(is_spline(&open) && !closed && !shape_closed(&open));
    for q in &pts {
        assert!(curve.iter().any(|c| c.dist(*q) < 1e-3), "through {q:?}");
    }
    assert!(curve[0].dist(pts[0]) < 1e-3 && curve.last().unwrap().dist(pts[3]) < 1e-3);
    // Round, not the straight corner line: the middle of the first piece lies outside it.
    assert!(curve.iter().any(|q| dist_to_segment(*q, pts[0], pts[1]) > 0.5));
    let ring = Shape { kind: ShapeKind::Polygon, fill: true, ..open.clone() };
    let (curve, closed) = outline(&ring);
    assert!(closed && shape_closed(&ring));
    assert!(curve.last().unwrap().dist(curve[0]) > 1e-3, "the closing point is not repeated");
    assert!(shape_hit(&ring, p(10.0, 0.0), 0.1), "filled: hit inside");
    assert!(!shape_hit(&Shape { fill: false, ..ring.clone() }, p(10.0, 0.0), 0.1));
    assert!(shape_hit(&ring, p(20.0, 0.0), 0.1), "on a point it runs through");
    // A circle-like ring through four points of a circle of radius 10 is about as long as the circle.
    let (size, len) = shape_size(&ring);
    assert!((size.x - 20.0).abs() < 1.0 && (size.y - 20.0).abs() < 1.0, "{size:?}");
    let corners = 4.0 * 200f32.sqrt();
    assert!(len > corners + 1.0 && len < 2.0 * std::f32::consts::PI * 10.0, "{len}");
    // Without the flag the same points are the polygon through them.
    assert_eq!(outline(&Shape { spline: false, ..ring }).0, pts);
}

#[test]
fn a_spline_is_stored_as_a_polyline_or_polygon_that_older_versions_read() {
    let open = Shape { id: 1, kind: ShapeKind::Polyline, pts: vec![p(0.0, 0.0), p(10.0, 5.0)], spline: true, ..Default::default() };
    let text = serde_json::to_string(&open).unwrap();
    assert_eq!(text, r#"{"id":1,"kind":"Polyline","a":{"x":0.0,"y":0.0},"b":{"x":0.0,"y":0.0},"dashed":false,"pts":[{"x":0.0,"y":0.0},{"x":10.0,"y":5.0}],"spline":true}"#);
    assert_eq!(serde_json::from_str::<Shape>(&text).unwrap(), open);
    let closed = Shape { kind: ShapeKind::Polygon, ..open.clone() };
    assert!(serde_json::to_string(&closed).unwrap().contains(r#""kind":"Polygon""#));
    // Without the field: the straight polyline of before.
    assert!(!serde_json::to_string(&Shape { spline: false, ..open }).unwrap().contains("spline"));
}

#[test]
fn a_shape_kind_of_a_later_version_is_kept_through_a_save() {
    let text = r#"{"id":7,"kind":"Hatch","pts":[{"x":1.0,"y":2.0},{"x":3.0,"y":4.0}],"pattern":"ANSI31"}"#;
    let s: Shape = serde_json::from_str(text).unwrap();
    assert_eq!(s.kind, ShapeKind::Other("Hatch"));
    assert_eq!(s.kind, ShapeKind::named("Hatch"), "one name, one kind");
    assert_eq!(s.kind.name(), "Hatch");
    assert_eq!(serde_json::to_string(&s).unwrap(), r#"{"id":7,"kind":"Hatch","a":{"x":0.0,"y":0.0},"b":{"x":0.0,"y":0.0},"dashed":false,"pts":[{"x":1.0,"y":2.0},{"x":3.0,"y":4.0}],"pattern":"ANSI31"}"#);
    // Drawn as the line through its points, so it can be seen, picked and deleted.
    assert_eq!(outline(&s), (vec![p(1.0, 2.0), p(3.0, 4.0)], false));
    for k in ["Line", "Rect", "Circle", "Ellipse", "Arc", "Polyline", "Polygon"] {
        assert_eq!(ShapeKind::named(k).name(), k);
        assert!(!matches!(ShapeKind::named(k), ShapeKind::Other(_)), "{k}");
    }
}

/// A project as the version before splines writes it, with every kind of shape.
const SHAPES_BEFORE_SPLINES: &str = r#"{"pages":[{"shapes":[{"id":1,"kind":"Line","b":{"x":10.0,"y":0.0}},{"id":2,"kind":"Rect","b":{"x":10.0,"y":5.0},"fill":true},{"id":3,"kind":"Circle","b":{"x":3.0,"y":0.0}},{"id":4,"kind":"Ellipse","b":{"x":8.0,"y":4.0},"angle":30.0},{"id":5,"kind":"Arc","b":{"x":10.0,"y":0.0},"sweep":90.0,"pie":true},{"id":6,"kind":"Polyline","pts":[{"x":0.0,"y":0.0},{"x":5.0,"y":5.0},{"x":10.0,"y":0.0}],"dashed":true},{"id":7,"kind":"Polygon","pts":[{"x":0.0,"y":0.0},{"x":5.0,"y":5.0},{"x":10.0,"y":0.0}],"color":[200,0,0]}]}]}"#;

#[test]
fn a_project_of_the_version_before_splines_loads_and_saves_unchanged() {
    let read = |text: &str| Project::from_json(text).unwrap_or_else(|e| panic!("{e}"));
    let before = read(SHAPES_BEFORE_SPLINES);
    let shapes = before.pages[0].graphics().shapes();
    assert_eq!(shapes.len(), 7);
    assert!(shapes.iter().all(|s| !s.spline && !matches!(s.kind, ShapeKind::Other(_))));
    let saved = before.to_json();
    assert_eq!(read(&saved).to_json(), saved, "a second save writes the same");
    assert!(!saved.contains("spline"));
    // The demo project too.
    let demo = openecraft_core::sample::demo_project().to_json();
    assert_eq!(read(&demo).to_json(), demo);
}

#[test]
fn a_project_with_splines_round_trips_byte_for_byte() {
    let mut prj = Project::from_json(SHAPES_BEFORE_SPLINES).unwrap();
    let format = prj.file_format();
    let pts = vec![p(0.0, 0.0), p(5.0, 5.0), p(10.0, 0.0)];
    let ids = [prj.new_id(), prj.new_id(), prj.new_id()];
    let shapes = prj.pages[0].graphics_mut().shapes_mut();
    shapes.push(Shape { id: ids[0], kind: ShapeKind::Polyline, pts: pts.clone(), spline: true, ..Default::default() });
    shapes.push(Shape { id: ids[1], kind: ShapeKind::Polygon, pts, spline: true, fill: true, ..Default::default() });
    shapes.push(Shape { id: ids[2], ..serde_json::from_str::<Shape>(r#"{"kind":"Hatch","pattern":"ANSI31"}"#).unwrap() });
    let saved = prj.to_json();
    let again = Project::from_json(&saved).unwrap();
    let resaved = again.to_json();
    let diff = saved.lines().zip(resaved.lines()).enumerate().find(|(_, (a, b))| a != b);
    assert!(diff.is_none(), "{diff:?}");
    assert_eq!(resaved, saved);
    assert_eq!(again.pages[0].graphics().shapes()[7..], prj.pages[0].graphics().shapes()[7..]);
    assert_eq!(again.file_format(), format, "a spline needs no newer file format");
}

#[test]
fn arrow_ends_are_stored_only_when_set_and_an_end_of_a_later_version_is_kept() {
    let line = Shape { id: 1, b: p(10.0, 0.0), ..Default::default() };
    assert!(!serde_json::to_string(&line).unwrap().contains("arrow"));
    let arrows = Shape { start_arrow: LineEnd::Open, end_arrow: LineEnd::Filled, ..line.clone() };
    let text = serde_json::to_string(&arrows).unwrap();
    assert!(text.ends_with(r#""start_arrow":"open","end_arrow":"filled"}"#), "{text}");
    assert_eq!(serde_json::from_str::<Shape>(&text).unwrap(), arrows);
    let later: Shape = serde_json::from_str(r#"{"id":1,"b":{"x":10.0,"y":0.0},"end_arrow":"dot"}"#).unwrap();
    assert_eq!(later.end_arrow, LineEnd::Other("dot"));
    assert!(arrows_of(&later).is_empty(), "drawn without a head");
    assert!(serde_json::to_string(&later).unwrap().contains(r#""end_arrow":"dot""#));
    for e in LineEnd::KNOWN {
        assert_eq!(LineEnd::named(e.name()), e);
    }
    // The project of the version before arrows saves as before.
    let before = Project::from_json(SHAPES_BEFORE_SPLINES).unwrap();
    assert!(!before.to_json().contains("arrow"));
}

fn arrows_of(s: &Shape) -> Vec<ArrowHead> {
    arrows(s, 0.25)
}

#[test]
fn arrow_heads_sit_on_the_ends_of_open_shapes_only() {
    let line = Shape { b: p(10.0, 0.0), start_arrow: LineEnd::Closed, end_arrow: LineEnd::Open, ..Default::default() };
    let heads = arrows_of(&line);
    assert_eq!(heads.len(), 2);
    assert_eq!((heads[0].end, heads[0].tip, heads[0].base), (LineEnd::Closed, p(0.0, 0.0), p(2.5, 0.0)));
    assert_eq!((heads[1].end, heads[1].tip, heads[1].base), (LineEnd::Open, p(10.0, 0.0), p(7.5, 0.0)));
    assert!((heads[0].left.dist(heads[0].right) - 2.5 * 2.0 / 3.0).abs() < 1e-4);
    // Wider lines, longer heads.
    assert_eq!(arrows(&line, 0.5)[0].base, p(5.0, 0.0));
    // Closed shapes and sectors take none.
    for kind in [ShapeKind::Rect, ShapeKind::Circle, ShapeKind::Ellipse, ShapeKind::Polygon] {
        let s = Shape { kind, pts: vec![p(0.0, 0.0), p(10.0, 0.0), p(10.0, 10.0)], ..line.clone() };
        assert!(!takes_arrows(&s) && arrows_of(&s).is_empty(), "{kind:?}");
    }
    let sector = Shape { kind: ShapeKind::Arc, sweep: 90.0, pie: true, ..line.clone() };
    assert!(arrows_of(&sector).is_empty());
    // The area drawn covers the heads.
    let r = drawn_bounds(&line, 0.25);
    assert!(r.min.y < -0.8 && r.max.y > 0.8, "{r:?}");
    assert_eq!(shape_bounds(&line).min.y, 0.0);
}

#[test]
fn an_arrow_head_on_a_curve_has_its_base_on_the_curve() {
    // A quarter circle of radius 10 from (10, 0) counter-clockwise to (0, -10).
    let arc = Shape { kind: ShapeKind::Arc, b: p(10.0, 0.0), sweep: 90.0, end_arrow: LineEnd::Filled, ..Default::default() };
    let head = arrows_of(&arc)[0];
    assert!(head.tip.dist(p(0.0, -10.0)) < 1e-3, "{head:?}");
    assert!((head.tip.dist(head.base) - 2.5).abs() < 1e-3);
    assert!((head.base.len() - 10.0).abs() < 0.05, "the base lies on the arc: {head:?}");
    // The arc drawn beside it stops at the base.
    let cut = arrow_cut(&arc, 0.25).unwrap();
    assert_eq!(cut[0], outline(&arc).0[0]);
    assert!(cut.last().unwrap().dist(head.base) < 1e-4);
}

#[test]
fn a_line_too_short_for_its_heads_is_drawn_whole() {
    let line = Shape { b: p(4.0, 0.0), start_arrow: LineEnd::Filled, end_arrow: LineEnd::Filled, ..Default::default() };
    assert_eq!(arrow_cut(&line, 0.25), None);
    let heads = arrows_of(&line);
    assert_eq!(heads.len(), 2);
    assert_eq!(heads[1].base, p(1.5, 0.0));
    // One head on a line shorter than it points along the line.
    let short = Shape { b: p(1.0, 0.0), end_arrow: LineEnd::Open, ..Default::default() };
    assert_eq!(arrows_of(&short)[0].base, p(-1.5, 0.0));
    // A line of one point has none.
    assert!(arrows_of(&Shape { end_arrow: LineEnd::Open, ..Default::default() }).is_empty());
    // Long enough, both ends are cut.
    let long = Shape { b: p(10.0, 0.0), ..line };
    assert_eq!(arrow_cut(&long, 0.25), Some(vec![p(2.5, 0.0), p(7.5, 0.0)]));
}

/// Review of #849: a closed spline of equal points had no outline, so it could not be picked.
#[test]
fn a_spline_of_equal_points_keeps_a_place_on_the_page() {
    for kind in [ShapeKind::Polyline, ShapeKind::Polygon] {
        let s = Shape { kind, pts: vec![p(5.0, 5.0); 3], spline: true, ..Default::default() };
        assert_eq!(outline(&s).0, vec![p(5.0, 5.0)], "{kind:?}");
        assert!(shape_bounds(&s).width() == 0.0 && shape_bounds(&s).min == p(5.0, 5.0));
    }
    let ring = Shape { kind: ShapeKind::Polygon, pts: vec![p(5.0, 5.0); 3], spline: true, ..Default::default() };
    assert!(shape_hit(&ring, p(5.2, 5.0), 0.5));
}

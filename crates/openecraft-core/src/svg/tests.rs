use super::*;
use crate::geom::p;
use crate::model::*;

#[test]
fn symbol_bitmap_preserves_affine_corners_in_svg() {
    let image = ImageItem {
        file: crate::document::Document { name: "sample.png".into(), data: "AA==".to_string().into() },
        ..Default::default()
    };
    let corners = [p(12., 20.), p(12., 26.), p(8., 26.), p(8., 20.)];
    let svg = drawing_svg(30., 30., |draw| draw.image_quad(&image, &corners));
    assert!(svg.contains("matrix(0.000000 6.000000 -4.000000 0.000000 12.000000 20.000000)"));
    assert!(svg.contains("data:image/png;base64,AA=="));
}

#[test]
fn a_spline_is_written_as_cubic_curves() {
    let mut prj = Project::default();
    let id = prj.new_id();
    let pts = vec![p(20.0, 20.0), p(40.0, 30.0), p(60.0, 20.0)];
    prj.pages[0].graphics_mut().shapes_mut().push(Shape { id, kind: ShapeKind::Polyline, pts, spline: true, ..Default::default() });
    let svg = page_svg_with(&prj, &crate::analysis::Analysis::build(&prj), 0);
    let path = svg.lines().find(|l| l.starts_with("<path d=\"M20.00,20.00 C")).unwrap_or_else(|| panic!("{svg}"));
    // One curve per pair of neighbouring points, ending at the points.
    assert_eq!(path.matches(" C").count(), 2, "{path}");
    assert!(path.contains(" 40.00,30.00 C") && path.contains(" 60.00,20.00\""), "{path}");
    assert!(path.contains("fill=\"none\""), "{path}");
    // Closed and filled: a closed path, filled.
    let s = &mut prj.pages[0].graphics_mut().shapes_mut()[0];
    (s.kind, s.fill) = (ShapeKind::Polygon, true);
    let svg = page_svg_with(&prj, &crate::analysis::Analysis::build(&prj), 0);
    let paths: Vec<&str> = svg.lines().filter(|l| l.starts_with("<path d=\"M20.00,20.00 C")).collect();
    assert_eq!(paths.len(), 2, "the fill and the outline: {paths:?}");
    assert!(paths.iter().all(|l| l.contains(" Z\"") && l.matches(" C").count() == 3), "{paths:?}");
    assert!(!paths[0].contains("fill=\"none\""), "{paths:?}");
}

#[test]
fn arrow_heads_are_written_as_polygons_beside_the_line() {
    let mut prj = Project::default();
    let id = prj.new_id();
    prj.pages[0].graphics_mut().shapes_mut().push(Shape { id, a: p(20.0, 20.0), b: p(60.0, 20.0), start_arrow: LineEnd::Open, end_arrow: LineEnd::Filled, ..Default::default() });
    let svg = page_svg_with(&prj, &crate::analysis::Analysis::build(&prj), 0);
    assert!(svg.contains("<polyline points=\"22.50,19.17 20.00,20.00 22.50,20.83\" fill=\"none\""), "{svg}");
    let filled: Vec<&str> = svg.lines().filter(|l| l.starts_with("<polygon points=\"57.50,20.83 60.00,20.00 57.50,19.17\"")).collect();
    assert_eq!(filled.len(), 2, "the fill and the outline: {svg}");
    assert!(svg.contains("<line x1=\"20.00\" y1=\"20.00\" x2=\"57.50\" y2=\"20.00\""), "{svg}");
}

#[test]
fn a_line_type_of_the_table_is_written_as_its_strokes() {
    let mut prj = Project::default();
    prj.line_types.push(crate::graphics::LineTypeDef { name: "Long".into(), pattern: vec![3.0, -1.0], ..Default::default() });
    let id = prj.new_id();
    prj.pages[0].graphics_mut().shapes_mut().push(Shape { id, a: p(20.0, 20.0), b: p(60.0, 20.0), line_type: "Long".into(), dashed: true, ..Default::default() });
    let svg = page_svg_with(&prj, &crate::analysis::Analysis::build(&prj), 0);
    assert!(svg.contains("<polyline points=\"20.00,20.00 23.00,20.00\""), "{svg}");
    assert!(svg.contains("<polyline points=\"56.00,20.00 59.00,20.00\""), "{svg}");
}

/// The demo with a note on a layer that is not printed on the page of the main function
/// of a device whose contacts are on other pages, that page and the symbol of the main function.
fn page_with_cross_references() -> (Project, usize, u64) {
    let mut prj = crate::sample::demo_project();
    let index = crate::index::Index::build(&prj);
    let (page, id) = index.devices.values().find_map(|d| d.mains.first().filter(|_| !d.auxs.is_empty()).map(|m| (m.page, m.sym_id))).expect("a device with contacts");
    prj.layers.push(crate::model::graphics::Layer { print: false, ..crate::model::graphics::Layer::new("Notes") });
    let note = prj.new_id();
    prj.pages[page].texts.push(TextItem { id: note, pos: p(40., 40.), text: "hidden note".into(), layer: "Notes".into(), ..Default::default() });
    (prj, page, id)
}

#[test]
fn a_preview_shows_each_option() {
    let (prj, page, id) = page_with_cross_references();
    let an = crate::analysis::Analysis::build(&prj);
    let base = Preview { cross_references: true, selected: vec![id], ..Preview::default() };
    let shown = |change: fn(&mut Preview)| {
        let mut preview = base.clone();
        change(&mut preview);
        page_preview(&prj, &an, page, &preview)
    };
    let plain = shown(|_| {});
    assert!(plain.contains("viewBox=\"0 0 420 297\"") && plain.contains("#1a3d8f") && !plain.contains("hidden note"), "the whole page with its cross references");
    let black = shown(|p| p.black_white = true);
    assert!(black != plain && !black.contains("#1a3d8f"), "black and white");
    let centred = shown(|p| p.centre_view = true);
    assert!(!centred.contains("viewBox=\"0 0 420 297\"") && centred.contains("viewBox="), "the area around the selection");
    let invisible = shown(|p| p.invisible_objects = true);
    assert!(invisible.contains("hidden note"), "the items of a layer that is not printed");
    let no_refs = shown(|p| p.cross_references = false);
    assert!(no_refs != plain && !no_refs.contains("#1a3d8f"), "without cross references");
    let both = shown(|p| {
        p.black_white = true;
        p.cross_references = false;
    });
    assert!(both.matches("<text").count() < black.matches("<text").count(), "without cross references in black and white too (a plot style changes their ink)");
    let nothing = page_preview(&prj, &an, page, &Preview { centre_view: true, ..Preview::default() });
    assert!(nothing.contains("viewBox=\"0 0 420 297\""), "nothing selected: the whole page");
}

#[test]
fn a_preview_without_cross_references_keeps_cable_data_and_centres_within_the_page() {
    let (mut prj, page, _) = page_with_cross_references();
    let wire = prj.pages[page].wires.iter_mut().find(|w| w.cable.is_empty()).expect("a wire");
    wire.cable = "-W9".into();
    wire.hide_labels = false;
    let corner = prj.new_id();
    prj.pages[page].texts.push(TextItem { id: corner, pos: p(2., 2.), text: "corner".into(), ..Default::default() });
    let an = crate::analysis::Analysis::build(&prj);
    let no_refs = page_preview(&prj, &an, page, &Preview { selected: vec![corner], ..Preview::default() });
    assert!(no_refs.contains("-W9"), "the cable data stays");
    let centred = page_preview(&prj, &an, page, &Preview { centre_view: true, cross_references: true, selected: vec![corner], ..Preview::default() });
    let view = centred.split("viewBox=\"").nth(1).and_then(|v| v.split('"').next()).unwrap();
    let [x, y, w, h]: [f32; 4] = view.split(' ').map(|n| n.parse().unwrap()).collect::<Vec<_>>().try_into().unwrap();
    assert!(x >= 0.0 && y >= 0.0 && w > 0.0 && h > 0.0 && x + w <= 420.0 && y + h <= 297.0, "within the page: {view}");
}

#[test]
fn designations_on_the_preferred_side_are_written_where_the_editor_draws_them() {
    use crate::symbols::{LabelSide, Prim};
    use crate::symlib::{UserPin, UserSymbol};
    let mut prj = Project::default();
    let x = [0.0, 5.0, 10.0, 15.0];
    prj.symbols.push(UserSymbol {
        key: "user:four_pole".into(),
        prims: x.iter().map(|x| Prim::Line { a: p(*x, 0.0), b: p(*x, 5.0), dashed: false }).collect(),
        pins: x.iter().enumerate().map(|(k, x)| UserPin { pos: p(*x, 0.0), label: (2 * k + 1).to_string(), internal: false }).collect(),
        pin_label_sides: (0..4).map(|i| (i, LabelSide::Right)).collect(),
        ..Default::default()
    });
    prj.pages[0].symbols.push(SymbolInst { id: 1, sym: "user:four_pole".into(), pos: p(100.0, 100.0), rot: 1, pins: ["1", "3", "5", "7"].map(String::from).to_vec(), ..Default::default() });
    let an = crate::analysis::Analysis::build(&prj);
    let def = prj.symbol("user:four_pole").unwrap();
    let places = crate::render::pin_label_places(&prj, &an.index, 0, &def, &prj.pages[0].symbols[0]);
    assert_eq!(places.len(), 4);
    let svg = page_svg_with(&prj, &an, 0);
    for l in places {
        assert_eq!(l.side, LabelSide::Right);
        let at = format!("<text x=\"{:.2}\" y=\"{:.2}\"", l.pos.x, l.pos.y + crate::render::SMALL_SIZE * crate::render::baseline(l.v));
        assert!(svg.lines().any(|line| line.starts_with(&at) && line.ends_with(&format!(">{}</text>", l.text))), "{at} {}", l.text);
    }
}

use super::*;
use openecraft_core::geom::p;

/// Shows the segment table and the arc angles of `s` in two frames.
fn shown(s: &mut Shape, origin: openecraft_core::geom::P) {
    let ctx = egui::Context::default();
    for _ in 0..2 {
        ctx.run_ui(egui::RawInput { screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(800., 900.))), ..Default::default() }, |ui| {
            egui::Grid::new("g").show(ui, |ui| arc_angle_rows(ui, s));
            segment_table(ui, s, origin, 2.0);
        })
        .drop_without_applying_deltas();
    }
}

#[test]
fn the_segment_table_of_every_kind_shows_without_changing_the_shape() {
    let kinds = [
        Shape { kind: ShapeKind::Line, b: p(30.0, 10.0), ..Default::default() },
        Shape { kind: ShapeKind::Rect, b: p(30.0, 10.0), angle: 15.0, ..Default::default() },
        Shape { kind: ShapeKind::Circle, a: p(5.0, 5.0), b: p(10.0, 5.0), ..Default::default() },
        Shape { kind: ShapeKind::Ellipse, b: p(30.0, 10.0), ..Default::default() },
        Shape { kind: ShapeKind::Arc, b: p(10.0, 0.0), sweep: 90.0, ..Default::default() },
        Shape { kind: ShapeKind::Arc, b: p(10.0, 0.0), sweep: -45.0, pie: true, ..Default::default() },
        Shape { kind: ShapeKind::Polyline, pts: vec![p(0.0, 0.0), p(10.0, 0.0), p(10.0, 10.0)], ..Default::default() },
        Shape { kind: ShapeKind::Polygon, spline: true, pts: vec![p(0.0, 0.0), p(10.0, 0.0), p(10.0, 10.0)], ..Default::default() },
        Shape { kind: ShapeKind::Other("cloud"), ..Default::default() },
    ];
    for before in kinds {
        let mut s = before.clone();
        shown(&mut s, p(4.0, 8.0));
        assert_eq!(s, before);
    }
}

#[test]
fn the_points_of_the_table_are_named_by_their_role() {
    use graphics::segments::Role;
    let rect = Shape { kind: ShapeKind::Rect, ..Default::default() };
    let line = Shape::default();
    assert_eq!(point_title(&rect, Role::Corner(0)), "Corner 1");
    assert_eq!(point_title(&line, Role::Corner(2)), "Point 3");
    assert_eq!(point_title(&line, Role::ArcEnd), "End of the arc");
}

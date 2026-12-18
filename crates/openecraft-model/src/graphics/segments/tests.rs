use super::*;

fn near(a: P, b: P) -> bool {
    a.dist(b) < 1e-3
}

fn shape(kind: ShapeKind) -> Shape {
    Shape { id: 1, kind, ..Default::default() }
}

#[test]
fn angles_count_counter_clockwise_on_the_page() {
    assert_eq!(direction(p(0.0, 0.0), p(10.0, 0.0)), 0.0);
    assert!((direction(p(0.0, 0.0), p(0.0, -10.0)) - 90.0).abs() < 1e-4);
    assert!((direction(p(0.0, 0.0), p(-10.0, 0.0)) - 180.0).abs() < 1e-4);
    assert!((direction(p(0.0, 0.0), p(0.0, 10.0)) - 270.0).abs() < 1e-4);
    assert!(near(polar(10.0, 90.0), p(0.0, -10.0)));
}

#[test]
fn a_line_has_two_points_and_one_segment() {
    let mut s = Shape { a: p(10.0, 10.0), b: p(40.0, 10.0), ..shape(ShapeKind::Line) };
    assert_eq!(points(&s), vec![(Role::Start, p(10.0, 10.0)), (Role::End, p(40.0, 10.0))]);
    let seg = segments(&s);
    assert_eq!(seg.len(), 1);
    assert!((seg[0].length - 30.0).abs() < 1e-4 && seg[0].angle == 0.0 && seg[0].editable);
    // Typed length and angle move the end, the start stays.
    assert!(set_segment(&mut s, 0, Some(20.0), Some(90.0)));
    assert!(near(s.a, p(10.0, 10.0)) && near(s.b, p(10.0, -10.0)));
    assert!(set_segment(&mut s, 0, None, Some(180.0)));
    assert!(near(s.b, p(-10.0, 10.0)));
    assert!(set_point(&mut s, 0, p(0.0, 0.0)));
    assert!(near(s.a, p(0.0, 0.0)) && near(s.b, p(-10.0, 10.0)));
    assert!(!set_segment(&mut s, 0, Some(-1.0), None));
    assert!(!set_segment(&mut s, 1, Some(5.0), None));
    assert!(!set_point(&mut s, 2, p(0.0, 0.0)));
    assert!(!set_point(&mut s, 0, p(f32::NAN, 0.0)));
}

#[test]
fn a_polygon_closes_with_a_segment_that_follows_its_points() {
    let mut s = Shape { pts: vec![p(0.0, 0.0), p(10.0, 0.0), p(10.0, 10.0)], ..shape(ShapeKind::Polygon) };
    let seg = segments(&s);
    assert_eq!(seg.len(), 3);
    assert!(seg[0].editable && seg[1].editable && !seg[2].editable);
    assert_eq!((seg[2].from, seg[2].to), (2, 0));
    assert!(!set_segment(&mut s, 2, Some(5.0), None));
    // A segment moves its end point alone.
    assert!(set_segment(&mut s, 0, Some(20.0), None));
    assert_eq!(s.pts, vec![p(0.0, 0.0), p(20.0, 0.0), p(10.0, 10.0)]);
    // Three points stay; a new one splits a segment at its middle.
    assert!(!removable(&s, 0) && !remove_point(&mut s, 0));
    assert_eq!(insert_point(&mut s, 2), Some(3));
    assert!(near(s.pts[3], p(5.0, 5.0)));
    assert!(removable(&s, 1) && remove_point(&mut s, 1));
    assert_eq!(s.pts.len(), 3);
}

#[test]
fn a_spline_lists_the_points_it_runs_through() {
    let mut s = Shape { spline: true, pts: vec![p(0.0, 0.0), p(10.0, 5.0)], ..shape(ShapeKind::Polyline) };
    assert_eq!(points(&s).len(), 2);
    assert!(!remove_point(&mut s, 0));
    assert_eq!(insert_point(&mut s, 0), Some(1));
    assert!(set_point(&mut s, 1, p(5.0, -5.0)));
    assert_eq!(s.pts[1], p(5.0, -5.0));
    assert!(remove_point(&mut s, 2));
    assert_eq!(s.pts.len(), 2);
}

#[test]
fn a_rectangle_moves_by_its_centre_and_keeps_the_opposite_corner() {
    let mut s = Shape { a: p(0.0, 0.0), b: p(20.0, 10.0), ..shape(ShapeKind::Rect) };
    let pts = points(&s);
    assert_eq!(pts[0], (Role::Centre, p(10.0, 5.0)));
    assert_eq!(pts[3], (Role::Corner(2), p(20.0, 10.0)));
    let seg = segments(&s);
    assert_eq!(seg.len(), 4);
    assert!(seg.iter().all(|g| !g.editable));
    assert!((seg[0].length - 20.0).abs() < 1e-4 && (seg[1].length - 10.0).abs() < 1e-4);
    assert!(set_point(&mut s, 0, p(20.0, 20.0)));
    assert!(near(s.a, p(10.0, 15.0)) && near(s.b, p(30.0, 25.0)));
    // The bottom right corner dragged out: the top left one stays.
    assert!(set_point(&mut s, 3, p(40.0, 35.0)));
    assert!(near(s.a, p(10.0, 15.0)) && near(s.b, p(40.0, 35.0)));
}

#[test]
fn a_turned_rectangle_keeps_its_angle_and_the_opposite_corner() {
    let mut s = Shape { a: p(0.0, 0.0), b: p(20.0, 10.0), angle: 30.0, ..shape(ShapeKind::Rect) };
    let before = points(&s);
    let target = before[3].1 + polar(5.0, 30.0);
    assert!(set_point(&mut s, 3, target));
    let after = points(&s);
    assert!(near(after[1].1, before[1].1), "{:?} {:?}", after[1], before[1]);
    assert!(near(after[3].1, target));
    assert_eq!(s.angle, 30.0);
    assert!((R::from_points(s.a, s.b).width() - 25.0).abs() < 1e-3);
}

#[test]
fn circles_and_ellipses_move_by_their_centre() {
    let mut c = Shape { a: p(5.0, 5.0), b: p(10.0, 5.0), ..shape(ShapeKind::Circle) };
    assert_eq!(points(&c), vec![(Role::Centre, p(5.0, 5.0))]);
    assert!(segments(&c).is_empty());
    assert!(set_point(&mut c, 0, p(0.0, 0.0)));
    assert!(near(c.a, p(0.0, 0.0)) && near(c.b, p(5.0, 0.0)));
    let mut e = Shape { a: p(0.0, 0.0), b: p(20.0, 10.0), ..shape(ShapeKind::Ellipse) };
    assert!(set_point(&mut e, 0, p(0.0, 0.0)));
    assert!(near(e.a, p(-10.0, -5.0)) && near(e.b, p(10.0, 5.0)));
}

#[test]
fn an_arc_takes_typed_start_and_end_angles() {
    let mut s = Shape { a: p(0.0, 0.0), b: p(10.0, 0.0), sweep: 90.0, ..shape(ShapeKind::Arc) };
    assert_eq!(arc_angles(&s), Some((0.0, 90.0)));
    let pts = points(&s);
    assert_eq!(pts.iter().map(|(r, _)| *r).collect::<Vec<_>>(), vec![Role::Centre, Role::ArcStart, Role::ArcEnd]);
    assert!(near(pts[2].1, p(0.0, -10.0)));
    // The start moves, the end stays.
    assert!(set_arc_angles(&mut s, Some(45.0), None));
    assert!((s.sweep - 45.0).abs() < 1e-3);
    assert!(near(s.b, polar(10.0, 45.0)));
    // An end before the start: the arc keeps turning counter-clockwise, over 0.
    assert!(set_arc_angles(&mut s, None, Some(10.0)));
    assert!((s.sweep - 325.0).abs() < 1e-3);
    // A clockwise arc stays clockwise.
    let mut cw = Shape { a: p(0.0, 0.0), b: p(10.0, 0.0), sweep: -90.0, ..shape(ShapeKind::Arc) };
    assert_eq!(arc_angles(&cw), Some((0.0, 270.0)));
    assert!(set_arc_angles(&mut cw, None, Some(300.0)));
    assert!((cw.sweep + 60.0).abs() < 1e-3);
    assert!(!set_arc_angles(&mut cw, Some(f32::NAN), None));
    assert!(!set_arc_angles(&mut shape(ShapeKind::Line), Some(1.0), None));
}

#[test]
fn a_sector_moves_its_arc_ends_by_points() {
    let mut s = Shape { a: p(0.0, 0.0), b: p(10.0, 0.0), sweep: 90.0, pie: true, ..shape(ShapeKind::Arc) };
    // The start point sets the radius and the start angle; the sweep stays.
    assert!(set_point(&mut s, 1, p(0.0, -20.0)));
    assert!((s.a.dist(s.b) - 20.0).abs() < 1e-3 && s.sweep == 90.0);
    // The end point sets the end angle; the radius stays.
    assert!(set_point(&mut s, 2, p(5.0, 0.0)));
    assert!((s.sweep - 270.0).abs() < 1e-3);
    assert!((s.a.dist(s.b) - 20.0).abs() < 1e-3);
    assert!(set_point(&mut s, 0, p(1.0, 1.0)));
    assert!(near(s.a, p(1.0, 1.0)) && near(s.b, p(1.0, -19.0)));
}

#[test]
fn shapes_of_a_later_version_have_no_table() {
    let s = shape(ShapeKind::Other("cloud"));
    assert!(points(&s).is_empty() && segments(&s).is_empty());
}

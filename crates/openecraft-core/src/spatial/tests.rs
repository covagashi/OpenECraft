use super::*;
use crate::model::{Shape, Wire};
use std::time::Instant;

fn page_with(wires: &[(P, P)], shapes: Vec<Shape>) -> PageIndex {
    let mut prj = Project::default();
    prj.pages[0].wires = wires.iter().enumerate().map(|(i, (a, b))| Wire { id: i as u64 + 1, a: *a, b: *b, ..Default::default() }).collect();
    *prj.pages[0].graphics_mut().shapes_mut() = shapes;
    PageIndex::of_page(&prj, 0)
}

fn only(kind: SnapKind) -> SnapKinds {
    SnapKinds::default().toggled(kind)
}

fn circle(c: P, r: f32) -> Shape {
    Shape { id: 100, kind: ShapeKind::Circle, a: c, b: p(c.x + r, c.y), ..Default::default() }
}

fn near(a: P, b: P) -> bool {
    a.dist(b) < 0.01
}

#[test]
fn endpoint_snaps_to_the_end_of_a_wire() {
    let ix = page_with(&[(p(0.0, 0.0), p(10.0, 0.0))], vec![]);
    let s = ix.snap(p(0.5, 0.3), 2.0, None, only(SnapKind::Endpoint)).unwrap();
    assert_eq!((s.kind, s.point), (SnapKind::Endpoint, p(0.0, 0.0)));
    assert_eq!(ix.snap(p(5.0, 0.3), 2.0, None, only(SnapKind::Endpoint)), None, "the middle is no end");
}

#[test]
fn midpoint_snaps_to_the_middle_of_a_wire() {
    let ix = page_with(&[(p(0.0, 0.0), p(10.0, 0.0))], vec![]);
    let s = ix.snap(p(5.3, 0.4), 2.0, None, only(SnapKind::Midpoint)).unwrap();
    assert_eq!((s.kind, s.point), (SnapKind::Midpoint, p(5.0, 0.0)));
}

#[test]
fn intersection_snaps_to_the_crossing_of_two_wires() {
    let ix = page_with(&[(p(0.0, 0.0), p(10.0, 10.0)), (p(0.0, 10.0), p(10.0, 0.0))], vec![]);
    let s = ix.snap(p(5.4, 4.7), 2.0, None, only(SnapKind::Intersection)).unwrap();
    assert_eq!(s.kind, SnapKind::Intersection);
    assert!(near(s.point, p(5.0, 5.0)));
    let apart = page_with(&[(p(0.0, 0.0), p(4.0, 4.0)), (p(0.0, 10.0), p(10.0, 0.0))], vec![]);
    assert_eq!(apart.snap(p(5.0, 5.0), 2.0, None, only(SnapKind::Intersection)), None, "the segments do not meet");
}

#[test]
fn intersection_of_a_wire_and_a_circle() {
    let ix = page_with(&[(p(-10.0, 0.0), p(10.0, 0.0))], vec![circle(p(0.0, 0.0), 5.0)]);
    let s = ix.snap(p(5.2, 0.3), 2.0, None, only(SnapKind::Intersection)).unwrap();
    assert!(near(s.point, p(5.0, 0.0)));
}

#[test]
fn perpendicular_snaps_to_the_foot_from_the_last_point() {
    let ix = page_with(&[(p(0.0, 0.0), p(10.0, 0.0))], vec![]);
    let s = ix.snap(p(4.5, 0.5), 2.0, Some(p(4.0, 5.0)), only(SnapKind::Perpendicular)).unwrap();
    assert_eq!((s.kind, s.point), (SnapKind::Perpendicular, p(4.0, 0.0)));
    assert_eq!(ix.snap(p(4.5, 0.5), 2.0, None, only(SnapKind::Perpendicular)), None, "needs a last point");
    assert_eq!(ix.snap(p(4.5, 0.5), 2.0, Some(p(40.0, 5.0)), only(SnapKind::Perpendicular)), None, "the foot is beyond the end");
}

#[test]
fn tangent_snaps_to_where_a_line_touches_the_circle() {
    let ix = page_with(&[], vec![circle(p(0.0, 0.0), 5.0)]);
    let from = Some(p(10.0, 0.0));
    let h = (25.0f32 - 6.25).sqrt();
    for (q, want) in [(p(2.8, -4.0), p(2.5, -h)), (p(2.8, 4.0), p(2.5, h))] {
        let s = ix.snap(q, 2.0, from, only(SnapKind::Tangent)).unwrap();
        assert_eq!(s.kind, SnapKind::Tangent);
        assert!(near(s.point, want), "{:?} for {:?}", s.point, want);
    }
    assert_eq!(ix.snap(p(2.8, 4.0), 2.0, Some(p(1.0, 0.0)), only(SnapKind::Tangent)), None, "inside the circle");
}

#[test]
fn centre_snaps_to_the_middle_of_circles_arcs_and_ellipses() {
    let arc = Shape { id: 101, kind: ShapeKind::Arc, a: p(50.0, 50.0), b: p(55.0, 50.0), sweep: 90.0, ..Default::default() };
    let ellipse = Shape { id: 102, kind: ShapeKind::Ellipse, a: p(80.0, 80.0), b: p(90.0, 86.0), ..Default::default() };
    let ix = page_with(&[], vec![circle(p(20.0, 20.0), 5.0), arc, ellipse]);
    let on = only(SnapKind::Centre);
    assert!(near(ix.snap(p(20.4, 19.7), 2.0, None, on).unwrap().point, p(20.0, 20.0)));
    assert!(near(ix.snap(p(50.4, 49.7), 2.0, None, on).unwrap().point, p(50.0, 50.0)));
    assert!(near(ix.snap(p(85.4, 82.7), 2.0, None, on).unwrap().point, p(85.0, 83.0)));
    assert_eq!(ix.snap(p(25.0, 20.0), 1.0, None, on), None, "the circle itself is no centre");
}

#[test]
fn arc_has_its_ends_and_only_its_own_sweep() {
    // Counter-clockwise on the page from the right: the end is above the centre (y down).
    let arc = Shape { id: 101, kind: ShapeKind::Arc, a: p(0.0, 0.0), b: p(5.0, 0.0), sweep: 90.0, ..Default::default() };
    let ix = page_with(&[], vec![arc]);
    let end = only(SnapKind::Endpoint);
    assert!(near(ix.snap(p(5.2, 0.2), 1.0, None, end).unwrap().point, p(5.0, 0.0)));
    assert!(near(ix.snap(p(0.2, -5.2), 1.0, None, end).unwrap().point, p(0.0, -5.0)));
    // The perpendicular from below the centre would hit the far side of the circle, not the arc.
    assert_eq!(ix.snap(p(0.0, 5.0), 1.0, Some(p(0.0, 20.0)), only(SnapKind::Perpendicular)), None);
}

#[test]
fn a_sector_snaps_to_its_centre_its_ends_and_the_middles_of_its_radii() {
    let sector = Shape { id: 101, kind: ShapeKind::Arc, a: p(0.0, 0.0), b: p(10.0, 0.0), sweep: 90.0, pie: true, ..Default::default() };
    let ix = page_with(&[], vec![sector]);
    let end = only(SnapKind::Endpoint);
    assert!(near(ix.snap(p(10.2, 0.2), 1.0, None, end).unwrap().point, p(10.0, 0.0)));
    assert!(near(ix.snap(p(0.2, -10.2), 1.0, None, end).unwrap().point, p(0.0, -10.0)));
    assert!(near(ix.snap(p(0.2, 0.2), 1.0, None, end).unwrap().point, p(0.0, 0.0)));
    assert!(near(ix.snap(p(5.2, 0.2), 1.0, None, only(SnapKind::Midpoint)).unwrap().point, p(5.0, 0.0)));
    assert!(near(ix.snap(p(0.2, -5.2), 1.0, None, only(SnapKind::Midpoint)).unwrap().point, p(0.0, -5.0)));
}

#[test]
fn points_win_over_perpendicular_and_kinds_off_find_nothing() {
    let ix = page_with(&[(p(0.0, 0.0), p(10.0, 0.0))], vec![]);
    let both = only(SnapKind::Endpoint).toggled(SnapKind::Perpendicular);
    assert_eq!(ix.snap(p(0.3, 0.3), 2.0, Some(p(0.0, 5.0)), both).unwrap().kind, SnapKind::Endpoint);
    assert_eq!(ix.snap(p(0.3, 0.3), 2.0, Some(p(0.0, 5.0)), SnapKinds::default()), None);
    assert_eq!(ix.snap(p(50.0, 50.0), 2.0, None, both), None);
}

#[test]
fn near_lists_the_items_by_kind_on_top_first() {
    let mut prj = Project::default();
    prj.pages[0].wires = (1..=3).map(|i| Wire { id: i, a: p(0.0, 0.0), b: p(10.0, 0.0), ..Default::default() }).collect();
    prj.pages[0].wires.push(Wire { id: 9, a: p(100.0, 100.0), b: p(110.0, 100.0), ..Default::default() });
    let ix = PageIndex::of_page(&prj, 0);
    let near = ix.near(p(5.0, 0.5), 1.0);
    assert_eq!(near.of(Kind::Wire), &[2, 1, 0]);
    assert!(near.of(Kind::Symbol).is_empty());
}

#[test]
fn hit_tests_and_snaps_on_a_page_of_50000_objects_stay_under_1_ms() {
    let mut seed = 12345u32;
    let mut rnd = move || {
        seed = seed.wrapping_mul(1664525).wrapping_add(1013904223);
        (seed >> 8) as f32 / (1u32 << 24) as f32
    };
    let mut prj = Project::default();
    let page = &mut prj.pages[0];
    for i in 0..40_000u64 {
        let a = p(rnd() * 2000.0, rnd() * 2000.0);
        page.wires.push(Wire { id: i + 1, a, b: a + p(rnd() * 8.0, rnd() * 8.0), ..Default::default() });
    }
    for i in 0..10_000u64 {
        let a = p(rnd() * 2000.0, rnd() * 2000.0);
        let kind = if i % 2 == 0 { ShapeKind::Circle } else { ShapeKind::Line };
        page.graphics_mut().shapes_mut().push(Shape { id: 50_000 + i, kind, a, b: a + p(rnd() * 4.0 + 1.0, 0.0), ..Default::default() });
    }
    let ix = PageIndex::of_page(&prj, 0);
    let on = SnapKinds::default().toggled(SnapKind::Endpoint).toggled(SnapKind::Midpoint).toggled(SnapKind::Intersection).toggled(SnapKind::Centre).toggled(SnapKind::Perpendicular).toggled(SnapKind::Tangent);
    let queries: Vec<P> = (0..2000).map(|_| p(rnd() * 2000.0, rnd() * 2000.0)).collect();
    let started = Instant::now();
    let mut found = 0;
    for q in &queries {
        found += ix.near(*q, 2.0).of(Kind::Wire).len();
        found += ix.snap(*q, 2.0, Some(p(1000.0, 1000.0)), on).is_some() as usize;
    }
    let each = started.elapsed().as_secs_f64() * 1000.0 / queries.len() as f64;
    assert!(found > 0);
    // the 1 ms claim holds for release builds; debug builds get slack for loaded CI
    let limit = if cfg!(debug_assertions) { 25.0 } else { 1.0 };
    assert!(each < limit, "{each} ms per hit test and snap");
}

#[test]
fn shapes_on_a_hidden_layer_give_no_snaps() {
    let mut prj = Project::default();
    prj.layers.push(crate::graphics::Layer { visible: false, ..crate::graphics::Layer::new("Hidden") });
    *prj.pages[0].graphics_mut().shapes_mut() = vec![Shape { layer: "Hidden".into(), ..circle(p(20.0, 20.0), 5.0) }];
    let ix = PageIndex::of_page(&prj, 0);
    assert_eq!(ix.snap(p(20.4, 19.7), 2.0, None, only(SnapKind::Centre)), None);
    prj.layers[0].visible = true;
    let ix = PageIndex::of_page(&prj, 0);
    assert!(ix.snap(p(20.4, 19.7), 2.0, None, only(SnapKind::Centre)).is_some());
}

#[test]
fn a_spline_snaps_to_the_points_it_runs_through() {
    let pts = vec![p(0.0, 0.0), p(10.0, 5.0), p(20.0, 0.0)];
    let spline = Shape { id: 101, kind: ShapeKind::Polyline, pts, spline: true, ..Default::default() };
    let ix = page_with(&[], vec![spline]);
    let end = only(SnapKind::Endpoint);
    for q in [p(0.0, 0.0), p(10.0, 5.0), p(20.0, 0.0)] {
        assert!(near(ix.snap(q + p(0.2, 0.2), 1.0, None, end).unwrap().point, q), "{q:?}");
    }
    // No middles of the short pieces the curve is drawn with.
    assert_eq!(ix.snap(p(5.0, 3.4), 1.0, None, only(SnapKind::Midpoint)), None);
}

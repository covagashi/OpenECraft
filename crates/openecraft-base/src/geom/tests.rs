use super::*;

#[test]
fn rotate_quarter_turns() {
    let top = p(0.0, -4.0);
    assert!(top.transform(1, false).same(p(4.0, 0.0)));
    assert!(top.transform(2, false).same(p(0.0, 4.0)));
    assert!(top.transform(3, false).same(p(-4.0, 0.0)));
    assert!(top.transform(4, false).same(top));
    assert!(p(2.0, 1.0).transform(0, true).same(p(-2.0, 1.0)));
}

#[test]
fn segment_interior() {
    assert!(on_segment_interior(p(4.0, 0.0), p(0.0, 0.0), p(8.0, 0.0)));
    assert!(!on_segment_interior(p(8.0, 0.0), p(0.0, 0.0), p(8.0, 0.0)));
    assert!(!on_segment_interior(p(4.0, 1.0), p(0.0, 0.0), p(8.0, 0.0)));
}

#[test]
fn untransform_undoes_transform() {
    let q = p(2.0, -3.0);
    for rot in 0..4 {
        for mirror in [false, true] {
            assert!(q.transform(rot, mirror).untransform(rot, mirror).same(q), "rot {rot} mirror {mirror}");
        }
    }
}

#[test]
fn rectangles_overlap_and_are_crossed_by_segments() {
    let r = R::from_points(p(0.0, 0.0), p(2.0, 1.0));
    assert!(r.overlaps(&R::from_points(p(1.0, 0.5), p(3.0, 3.0))));
    assert!(!r.overlaps(&R::from_points(p(2.0, 0.0), p(3.0, 1.0))), "sharing an edge");
    assert!(r.crosses(p(-1.0, 0.5), p(3.0, 0.5)));
    assert!(r.crosses(p(1.0, -1.0), p(1.0, 0.2)), "ending inside");
    assert!(!r.crosses(p(-1.0, -1.0), p(-1.0, 3.0)));
    assert!(!r.crosses(p(3.0, -1.0), p(0.5, -0.1)));
    // The part inside: cut at both edges, at one, or the whole segment.
    assert_eq!(r.clip(p(-1.0, 0.5), p(3.0, 0.5)), Some((p(0.0, 0.5), p(2.0, 0.5))));
    assert_eq!(r.clip(p(1.0, -1.0), p(1.0, 0.5)), Some((p(1.0, 0.0), p(1.0, 0.5))));
    assert_eq!(r.clip(p(0.5, 0.5), p(1.5, 0.5)), Some((p(0.5, 0.5), p(1.5, 0.5))));
    assert_eq!(r.clip(p(-1.0, -1.0), p(-1.0, 3.0)), None);
}

#[test]
fn a_spline_passes_through_every_point() {
    let pts = [p(0.0, 0.0), p(10.0, 5.0), p(12.0, 20.0), p(30.0, 21.0), p(31.0, 0.0)];
    for closed in [false, true] {
        let pieces = catmull_rom(&pts, closed);
        assert_eq!(pieces.len(), if closed { 5 } else { 4 });
        for (i, c) in pieces.iter().enumerate() {
            assert!(c[0].same(pts[i]) && c[3].same(pts[(i + 1) % pts.len()]), "{closed} {i} {c:?}");
            assert!(cubic_at(c, 0.0).same(pts[i]) && cubic_at(c, 1.0).same(pts[(i + 1) % pts.len()]));
        }
    }
}

#[test]
fn a_spline_is_smooth_at_its_points_and_a_closed_one_at_its_start_too() {
    let pts = [p(0.0, 0.0), p(10.0, 5.0), p(12.0, 20.0), p(-5.0, 15.0)];
    let dir = |v: P| v * (1.0 / v.len());
    for closed in [false, true] {
        let pieces = catmull_rom(&pts, closed);
        let joints = if closed { pieces.len() } else { pieces.len() - 1 };
        for i in 0..joints {
            let (a, b) = (&pieces[i], &pieces[(i + 1) % pieces.len()]);
            // The tangents on both sides of the point have the same direction.
            let (out, into) = (dir(a[3] - a[2]), dir(b[1] - b[0]));
            assert!(out.dist(into) < 1e-3, "{closed} {i}: {out:?} {into:?}");
        }
    }
}

#[test]
fn points_in_a_line_give_a_straight_spline_and_equal_points_no_loop() {
    let pieces = catmull_rom(&[p(0.0, 0.0), p(10.0, 0.0), p(30.0, 0.0)], false);
    assert!(cubic_points(&pieces).iter().all(|q| q.y.abs() < 1e-4 && (-1e-4..=30.0001).contains(&q.x)));
    let twice = catmull_rom(&[p(0.0, 0.0), p(10.0, 0.0), p(10.0, 0.0), p(10.0, 10.0)], false);
    assert!(twice.iter().flatten().all(|q| q.x.is_finite() && q.y.is_finite()));
    assert!(catmull_rom(&[p(1.0, 1.0)], true).is_empty());
}

#[test]
fn points_along_a_spline_start_at_its_start_and_end_at_its_end() {
    let pieces = catmull_rom(&[p(0.0, 0.0), p(10.0, 5.0), p(20.0, 0.0)], false);
    let pts = cubic_points(&pieces);
    assert!(pts[0].same(p(0.0, 0.0)) && pts.last().unwrap().same(p(20.0, 0.0)));
    assert!(pts.contains(&p(10.0, 5.0)), "the middle point is on it");
    assert!(pts.windows(2).all(|w| w[0].dist(w[1]) < 1.0), "dense enough");
}

#[test]
fn points_within_a_tolerance_stay_on_the_curve_and_get_fewer() {
    let pieces = catmull_rom(&[p(0.0, 0.0), p(10.0, 5.0), p(12.0, 20.0), p(-5.0, 15.0)], true);
    let fine = cubic_points(&pieces);
    let mut last = usize::MAX;
    for tol in [0.0025, 0.025, 0.1] {
        let pts = cubic_points_within(&pieces, tol);
        assert!(pts.len() < last, "{tol}: {} points", pts.len());
        last = pts.len();
        for q in &fine {
            let off = pts.windows(2).map(|w| dist_to_segment(*q, w[0], w[1])).fold(f32::INFINITY, f32::min);
            assert!(off <= tol + 1e-3, "{tol}: {off} at {q:?}");
        }
    }
    assert!(last * 2 < fine.len(), "{last} of {}", fine.len());
    // A straight piece needs its ends only, whatever the tolerance.
    let straight = catmull_rom(&[p(0.0, 0.0), p(10.0, 0.0)], false);
    assert_eq!(cubic_points_within(&straight, 0.1).len(), 2);
    assert_eq!(cubic_points_within(&straight, 0.0).last(), Some(&p(10.0, 0.0)));
}

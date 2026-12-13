use super::*;

/// A result of `nx` × `nz` points one metre apart from (0, 0) with the values given row by row.
fn result(nx: usize, nz: usize, values: &[f32]) -> Calculation {
    let grid = Grid { origin: [0.0, 0.0], step: [1.0, 1.0], nx, nz, inside: vec![true; nx * nz] };
    let (lo, hi) = values.iter().fold((f64::INFINITY, 0.0f64), |(lo, hi), v| (lo.min(f64::from(*v)), hi.max(f64::from(*v))));
    Calculation { grid, values: values.to_vec(), average: 0.0, minimum: lo, maximum: hi, uniformity: 0.0, reflected: 0.0, surfaces: [0.0; 3], patches: Vec::new(), bands: Vec::new(), flux: 0.0, power: 0.0, area: 0.0, lights: 0, dark: 0, estimated: false, tasks: Vec::new(), glare: None, window_glare: None, sunlit: Vec::new(), blinds: Vec::new(), median: 0.0, kind: Default::default() }
}

fn near(a: V2, b: V2) -> bool {
    (a[0] - b[0]).abs() < 1e-9 && (a[1] - b[1]).abs() < 1e-9
}

#[test]
fn the_bands_have_a_colour_each() {
    assert_eq!(COLOURS.len(), LEVELS.len() + 1);
    assert!(LEVELS.windows(2).all(|w| w[0] < w[1]));
    assert_eq!((band(0.0), band(19.9), band(20.0), band(499.0), band(500.0), band(1e6)), (0, 0, 1, 7, 8, 12));
    assert_eq!(colour(10.0), COLOURS[0]);
    assert_eq!(colour(5000.0), COLOURS[12]);
    // Brighter bands are brighter colours, in a grey print too.
    let grey = |c: [u8; 3]| 0.299 * f64::from(c[0]) + 0.587 * f64::from(c[1]) + 0.114 * f64::from(c[2]);
    assert!(COLOURS.windows(2).all(|w| grey(w[0]) < grey(w[1])));
}

#[test]
fn the_lines_of_a_map_are_the_limits_it_crosses() {
    let c = result(2, 2, &[80.0, 120.0, 260.0, 310.0]);
    assert_eq!(levels(&c), vec![100.0, 150.0, 200.0, 300.0]);
    assert!(levels(&result(2, 2, &[310.0; 4])).is_empty());
}

#[test]
fn a_line_runs_where_the_value_is_reached() {
    // Rising along x from 0 to 200 lx over two metres: 100 lx at x = 1, 50 lx at x = 0.5.
    let c = result(3, 2, &[0.0, 100.0, 200.0, 0.0, 100.0, 200.0]);
    let l = lines(&c, 50.0);
    assert_eq!(l.len(), 1);
    assert!(near(l[0][0], [0.5, 0.0]) && near(l[0][1], [0.5, 1.0]) || near(l[0][1], [0.5, 0.0]) && near(l[0][0], [0.5, 1.0]), "{l:?}");
    let l = lines(&c, 150.0);
    assert_eq!(l.len(), 1);
    assert!(l[0].iter().all(|q| (q[0] - 1.5).abs() < 1e-9));
    assert!(lines(&c, 250.0).is_empty());
    // One bright corner: the line cuts it off.
    let c = result(2, 2, &[0.0, 0.0, 0.0, 400.0]);
    let l = lines(&c, 100.0);
    assert_eq!(l.len(), 1);
    assert!(l[0].iter().any(|q| near(*q, [1.0, 0.25])) && l[0].iter().any(|q| near(*q, [0.25, 1.0])), "{l:?}");
}

#[test]
fn a_saddle_gives_two_lines_that_do_not_cross() {
    // Bright corners across, a dark middle: each bright corner is cut off.
    let c = result(2, 2, &[300.0, 0.0, 0.0, 300.0]);
    let l = lines(&c, 200.0);
    assert_eq!(l.len(), 2);
    let cuts = |corner: V2| l.iter().any(|s| s.iter().all(|q| (q[0] - corner[0]).abs() + (q[1] - corner[1]).abs() < 0.5));
    assert!(cuts([0.0, 0.0]) && cuts([1.0, 1.0]), "{l:?}");
    // A bright middle: the dark corners are cut off.
    let l = lines(&c, 100.0);
    assert_eq!(l.len(), 2);
    let cuts = |corner: V2| l.iter().any(|s| s.iter().all(|q| (q[0] - corner[0]).abs() + (q[1] - corner[1]).abs() < 0.5));
    assert!(cuts([1.0, 0.0]) && cuts([0.0, 1.0]), "{l:?}");
}

#[test]
fn squares_with_a_point_off_the_working_plane_have_no_lines() {
    let mut c = result(3, 2, &[0.0, 100.0, 200.0, 0.0, 100.0, 200.0]);
    c.grid.inside[5] = false;
    assert_eq!(lines(&c, 50.0).len(), 1);
    assert!(lines(&c, 150.0).is_empty());
    assert!(lines(&result(1, 3, &[0.0, 100.0, 200.0]), 50.0).is_empty());
}

#[test]
fn the_value_at_a_point_lies_between_the_points_around_it() {
    let mut c = result(3, 2, &[0.0, 100.0, 200.0, 100.0, 200.0, 300.0]);
    assert_eq!(value_at(&c, [1.0, 0.0]), Some(100.0));
    assert!((value_at(&c, [0.5, 0.5]).unwrap() - 100.0).abs() < 1e-9);
    assert!((value_at(&c, [1.75, 1.0]).unwrap() - 275.0).abs() < 1e-9);
    // Beyond the outer points: the value of the point whose cell it is, up to its edge.
    assert_eq!(value_at(&c, [-0.4, -0.4]), Some(0.0));
    assert_eq!(value_at(&c, [2.4, 1.4]), Some(300.0));
    assert_eq!(value_at(&c, [2.6, 1.0]), None);
    assert_eq!(value_at(&c, [1.0, -0.6]), None);
    // Beside a point off the working plane: the nearest point that is on it.
    c.grid.inside[5] = false;
    assert_eq!(value_at(&c, [1.2, 0.2]), Some(100.0));
    assert_eq!(value_at(&c, [1.9, 0.9]), None);
    assert_eq!(c.grid.cell(4), [[0.5, 0.5], [1.5, 1.5]]);
}

#[test]
fn the_plane_is_cut_into_runs_of_a_band() {
    assert_eq!((fineness(6), fineness(35), fineness(4000), fineness(40_000)), (6, 6, 2, 1));
    // Rising along x from 3 to 203 lx over two metres: no middle of a box lies on a limit.
    let mut c = result(3, 2, &[3.0, 103.0, 203.0, 3.0, 103.0, 203.0]);
    let all = runs(&c);
    // They cover the parts of the plane of the points once: 3 × 2 m.
    let area = |of: &[Run]| of.iter().map(|r| (r.hi[0] - r.lo[0]) * (r.hi[1] - r.lo[1])).sum::<f64>();
    assert!((area(&all) - 6.0).abs() < 1e-9);
    // A run has the band of the value at the middle of its first and of its last box.
    let small = 1.0 / 6.0;
    for r in &all {
        let z = (r.lo[1] + r.hi[1]) / 2.0;
        assert!((r.hi[1] - r.lo[1] - small).abs() < 1e-9);
        for x in [r.lo[0] + small / 2.0, r.hi[0] - small / 2.0] {
            assert_eq!(band(value_at(&c, [x, z]).unwrap()), usize::from(r.band), "{r:?}");
        }
    }
    // 100 lx is reached at x = 0.97: a band ends at the next edge of a box, x = 1, not at
    // the edge of the square of a point (0.5 or 1.5).
    assert!(all.iter().any(|r| (r.hi[0] - 1.0).abs() < 1e-9) && all.iter().any(|r| (r.lo[0] - 1.0).abs() < 1e-9));
    // Neighbours of a band are one run: far fewer runs than boxes.
    assert!(all.len() < 12 * 12, "{}", all.len());
    // A point outside the room has no part of the plane.
    c.grid.inside[0] = false;
    assert!((area(&runs(&c)) - 5.0).abs() < 1e-9);
}

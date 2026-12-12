use super::*;
use crate::lighting::RoomLighting;

fn room(w: f64, d: f64) -> Scene {
    Scene::new("R", vec![[0.0, 0.0], [w, 0.0], [w, d], [0.0, d]], 2.8, &RoomLighting::default())
}

#[test]
fn the_spacing_grows_slower_than_the_room() {
    assert!((spacing(1.0) - 0.2).abs() < 1e-9);
    assert!((spacing(10.0) - 1.0).abs() < 1e-9);
    assert!((spacing(100.0) - 5.0).abs() < 1e-9);
    assert!(spacing(4.0) > 0.5 && spacing(4.0) < 0.55);
    assert!(spacing(0.0) > 0.0);
}

#[test]
fn a_room_gets_points_inside_its_wall_zone() {
    // 4 × 3 m with 0.5 m along the walls: 3 × 2 m, points every 0.43 m at most.
    let g = grid(&room(4.0, 3.0));
    assert_eq!((g.nx, g.nz), (7, 5));
    assert!((g.step[0] - 3.0 / 7.0).abs() < 1e-9 && (g.step[1] - 0.4).abs() < 1e-9);
    assert!((g.origin[0] - (0.5 + 1.5 / 7.0)).abs() < 1e-9 && (g.origin[1] - 0.7).abs() < 1e-9);
    assert!(g.inside.iter().all(|i| *i));
    assert_eq!(g.points().len(), 35);
    let last = g.point(34);
    assert!((last[0] - (3.5 - 1.5 / 7.0)).abs() < 1e-9 && (last[1] - 2.3).abs() < 1e-9);
    // The cells of the points cover the working plane exactly.
    assert!((g.step[0] * g.step[1] * 35.0 - 6.0).abs() < 1e-9);
}

#[test]
fn a_set_distance_is_kept_and_a_hall_stays_small() {
    let mut scene = room(4.0, 3.0);
    scene.spacing = 0.5;
    let g = grid(&scene);
    assert_eq!((g.nx, g.nz), (6, 4));
    scene.spacing = 0.001;
    let g = grid(&scene);
    assert_eq!((g.nx, g.nz), (200, 200));
}

#[test]
fn points_outside_the_floor_plan_and_in_walls_are_left_out() {
    // An L: the quarter with larger x and z is cut away.
    let mut scene = room(4.0, 4.0);
    scene.outline = vec![[0.0, 0.0], [4.0, 0.0], [4.0, 2.0], [2.0, 2.0], [2.0, 4.0], [0.0, 4.0]];
    scene.wall_zone = 0.0;
    scene.spacing = 0.5;
    let g = grid(&scene);
    assert_eq!((g.nx, g.nz), (8, 8));
    assert_eq!(g.points().len(), 48);
    assert!(g.points().iter().all(|&i| g.point(i)[0] < 2.0 || g.point(i)[1] < 2.0));
    // With the wall zone the strip along the walls of the inner corner goes too.
    scene.wall_zone = 0.5;
    let g = grid(&scene);
    assert_eq!((g.nx, g.nz), (6, 6));
    let pts: Vec<V2> = g.points().iter().map(|&i| g.point(i)).collect();
    assert!(!pts.is_empty());
    for q in &pts {
        assert!(q[0] >= 0.5 && q[1] >= 0.5 && (q[0] <= 1.5 || q[1] <= 1.5), "{q:?}");
    }
    assert!(g.inside.iter().any(|i| !*i));
    // An inner wall has no points.
    let mut scene = room(4.0, 3.0);
    scene.spacing = 0.25;
    let free = grid(&scene).points().len();
    scene.blockers.push([[1.8, 0.0], [2.2, 0.0], [2.2, 3.0], [1.8, 3.0]]);
    let g = grid(&scene);
    assert_eq!(g.points().len(), free - 16);
    assert!(g.points().iter().all(|&i| (g.point(i)[0] - 2.0).abs() > 0.2));
}

#[test]
fn a_room_smaller_than_its_wall_zone_is_calculated_to_its_walls() {
    let g = grid(&room(0.8, 0.8));
    assert!(!g.points().is_empty());
    assert!(g.points().iter().all(|&i| g.point(i).iter().all(|v| *v > 0.0 && *v < 0.8)));
    // Just as large as the zones: the one point in its middle.
    let g = grid(&room(1.0, 1.0));
    assert_eq!((g.nx, g.nz, g.points().len()), (1, 1, 1));
    assert!((g.point(0)[0] - 0.5).abs() < 1e-9 && (g.point(0)[1] - 0.5).abs() < 1e-9);
}

#[test]
fn the_point_tests_of_the_floor_plan() {
    let square = [[0.0, 0.0], [2.0, 0.0], [2.0, 2.0], [0.0, 2.0]];
    assert!(inside(&square, [1.0, 1.0]));
    assert!(!inside(&square, [3.0, 1.0]) && !inside(&square, [1.0, -0.1]));
    assert!((distance([0.0, 0.0], [2.0, 0.0], [1.0, 1.5]) - 1.5).abs() < 1e-12);
    assert!((distance([0.0, 0.0], [2.0, 0.0], [5.0, 4.0]) - 5.0).abs() < 1e-12);
    assert!((distance([1.0, 1.0], [1.0, 1.0], [1.0, 3.0]) - 2.0).abs() < 1e-12);
}

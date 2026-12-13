use super::*;
use crate::lighting::RoomLighting;

/// A desk of 2 × 1 m, 0.75 m high, its corner at (1, 1).
fn desk() -> Solid {
    Solid::over([[1.0, 1.0], [3.0, 1.0], [3.0, 2.0], [1.0, 2.0]], 0.0, 0.75, 0.5)
}

#[test]
fn a_line_goes_over_a_box_or_through_it() {
    let s = desk();
    // Straight through, from side to side and from above to the floor under it.
    assert!(through(&s, [0.0, 1.5, 0.4], [4.0, 1.5, 0.4]));
    assert!(through(&s, [2.0, 1.5, 2.0], [2.0, 1.5, 0.0]));
    assert!(through(&s, [0.0, 0.0, 0.1], [4.0, 3.0, 0.1]));
    // Over it, beside it, and short of it.
    assert!(!through(&s, [0.0, 1.5, 0.8], [4.0, 1.5, 0.8]));
    assert!(!through(&s, [0.0, 2.5, 0.4], [4.0, 2.5, 0.4]));
    assert!(!through(&s, [0.0, 1.5, 0.4], [0.9, 1.5, 0.4]));
    // From above down to its top, and along its top and its side: touching is not through.
    assert!(!through(&s, [2.0, 1.5, 2.0], [2.0, 1.5, 0.75]));
    assert!(!through(&s, [0.0, 1.5, 0.75], [4.0, 1.5, 0.75]));
    assert!(!through(&s, [1.0, 0.0, 0.4], [1.0, 3.0, 0.4]));
    // A line that starts inside it goes through it.
    assert!(through(&s, [2.0, 1.5, 0.4], [2.0, 1.5, 2.0]));
    // Steeply over its edge: clear on one side of the edge, stopped on the other.
    assert!(!through(&s, [0.0, 1.5, 1.5], [1.4, 1.5, 0.75]));
    assert!(through(&s, [0.0, 1.5, 1.4], [1.6, 1.5, 0.0]));
}

#[test]
fn a_shelf_on_the_wall_lets_the_light_pass_under_it() {
    let shelf = Solid::over([[1.0, 1.0], [3.0, 1.0], [3.0, 1.3], [1.0, 1.3]], 1.5, 1.8, 0.5);
    assert!(!through(&shelf, [0.0, 1.15, 0.75], [4.0, 1.15, 0.75]));
    assert!(through(&shelf, [0.0, 1.15, 1.6], [4.0, 1.15, 1.6]));
    assert!(through(&shelf, [2.0, 1.15, 2.5], [2.0, 1.15, 0.75]));
    assert!(!through(&shelf, [2.0, 1.15, 1.4], [2.0, 1.15, 0.0]));
}

#[test]
fn a_turned_box_is_met_where_it_stands() {
    // A partition of 2 m by 10 cm, turned by 45 degrees about (2, 2).
    let d = std::f64::consts::FRAC_1_SQRT_2;
    let s = Solid::at([2.0, 2.0], [d, d], [2.0, 0.1], 0.0, 1.6, 0.5);
    let c = s.corners();
    assert!(c.iter().all(|q| ((q[0] - 2.0).hypot(q[1] - 2.0) - (1.0f64 + 0.0025).sqrt()).abs() < 1e-9), "{c:?}");
    assert!(s.covers([2.5, 2.5]) && !s.covers([2.5, 1.5]) && s.crosses(1.0) && !s.crosses(1.6) && !s.crosses(0.0));
    // Across it and along it.
    assert!(through(&s, [1.5, 2.5, 1.0], [2.5, 1.5, 1.0]));
    assert!(!through(&s, [1.0, 1.5, 1.0], [2.5, 3.0, 1.0]));
    assert!(!through(&s, [1.5, 2.5, 1.7], [2.5, 1.5, 1.7]));
}

#[test]
fn places_see_each_other_past_walls_and_boxes() {
    let mut scene = Scene::new("R", vec![[0.0, 0.0], [4.0, 0.0], [4.0, 3.0], [0.0, 3.0]], 2.8, &RoomLighting::default());
    let (a, b) = ([0.5, 1.5, 0.4], [3.5, 1.5, 0.4]);
    assert!(sees(&scene, a, b));
    scene.solids.push(desk());
    assert!(!sees(&scene, a, b) && sees(&scene, [0.5, 1.5, 1.0], [3.5, 1.5, 1.0]) && sees(&scene, [0.5, 2.5, 0.4], [3.5, 2.5, 0.4]));
    // An inner wall stops the line over the desk too.
    scene.blockers.push([[1.9, 0.0], [2.1, 0.0], [2.1, 2.9], [1.9, 2.9]]);
    assert!(!sees(&scene, [0.5, 1.5, 1.0], [3.5, 1.5, 1.0]) && !visible(&scene, [0.5, 1.5], [3.5, 1.5]));
    assert!(sees(&scene, [0.5, 2.95, 1.0], [3.5, 2.95, 1.0]));
}

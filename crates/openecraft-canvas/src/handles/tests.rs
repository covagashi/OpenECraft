use super::*;

fn handles() -> Handles {
    let grips = vec![(Grip::Frame(-1, -1), p(0.0, 0.0)), (Grip::Frame(1, 1), p(10.0, 10.0))];
    Handles::new(grips, Some((p(5.0, 5.0), p(5.0, 0.0))), 0.0, |q| Pos2::new(q.x * 10.0, q.y * 10.0))
}

#[test]
fn the_turning_handle_comes_before_the_grips() {
    let h = handles();
    // The handle grows 24 px upwards from the top middle.
    assert_eq!(h.hit(Pos2::new(50.0, -24.0)), Some(Handle::Turn));
    assert_eq!(h.hit(Pos2::new(101.0, 99.0)), Some(Handle::Grip(Grip::Frame(1, 1))));
    assert_eq!(h.hit(Pos2::new(50.0, 50.0)), None);
    assert_eq!(Handles::default().hit(Pos2::ZERO), None);
}

#[test]
fn resize_arrows_follow_the_angle() {
    assert_eq!(grip_cursor(Grip::Frame(1, 0), 0.0, false), CursorIcon::ResizeHorizontal);
    assert_eq!(grip_cursor(Grip::Frame(1, 0), 90.0, false), CursorIcon::ResizeVertical);
    assert_eq!(grip_cursor(Grip::Frame(1, -1), 0.0, false), CursorIcon::ResizeNeSw);
    assert_eq!(grip_cursor(Grip::Point(2), 0.0, true), CursorIcon::Grabbing);
}

#[test]
fn a_turn_goes_in_steps_and_stays_within_half_a_turn() {
    let c = p(0.0, 0.0);
    let mut t = Turn::new(c, p(-10.0, 1.0));
    // From just below the left to just above it: a small turn, not almost a whole one.
    assert_eq!(t.to(false, c, p(-10.0, 0.5)), None);
    assert_eq!(t.to(false, c, p(-10.0, -3.0)), Some(-15.0));
    assert_eq!(t.to(true, c, p(-10.0, -3.0)), Some(-22.0));
    assert_eq!(t.to(false, c, p(0.0, 10.0)), Some(90.0));
}

#[test]
fn the_grips_take_the_handle_size_of_the_user() {
    use openecraft_core::settings::{with_levels, Levels, HANDLE_SIZE};
    let h = handles();
    // 8 px beside a grip: out of reach of the default grips, within that of grips of 15 px.
    let beside = Pos2::new(108.0, 100.0);
    assert_eq!(h.hit(beside), None);
    let levels = Levels { user: [(HANDLE_SIZE.to_string(), "15".to_string())].into(), ..Default::default() };
    with_levels(levels, || assert_eq!(h.hit(beside), Some(Handle::Grip(Grip::Frame(1, 1)))));
}

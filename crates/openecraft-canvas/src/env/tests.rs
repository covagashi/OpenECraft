use super::*;
use openecraft_core::settings::{with_levels, Levels, HANDLE_SIZE, HIDE_AXIS_TRIAD};

fn user(pairs: &[(&str, &str)]) -> Levels {
    Levels { user: pairs.iter().map(|(k, v)| (k.to_string(), v.to_string())).collect(), ..Default::default() }
}

#[test]
fn the_colours_of_the_user_replace_those_of_the_theme() {
    let normal = Color32::from_rgba_unmultiplied(0, 110, 230, 170);
    assert_eq!((selection(normal), highlight(normal), new_object(normal)), (normal, normal, normal));
    with_levels(user(&[(SELECTION_COLOR, "#00ff00"), (HIGHLIGHT_COLOR, "#0000ff"), (NEW_OBJECT_COLOR, "#ff0000")]), || {
        assert_eq!(selection(normal), Color32::from_rgb(0, 255, 0));
        assert_eq!(highlight(normal), Color32::from_rgb(0, 0, 255));
        assert_eq!(new_object(normal), Color32::from_rgba_unmultiplied(255, 0, 0, 170), "the preview stays see-through");
    });
}

#[test]
fn the_grips_grow_with_the_handle_size() {
    assert_eq!((grip_size(), grip_hit()), (7.0, 5.0));
    with_levels(user(&[(HANDLE_SIZE, "15")]), || assert_eq!((grip_size(), grip_hit()), (15.0, 9.0)));
}

#[test]
fn a_key_point_stays_marked_for_the_display_time() {
    let mut held = None;
    assert_eq!(held_key_point(Some(1), &mut held, 10.0, 0.5), Some(1));
    assert_eq!(held_key_point(None, &mut held, 10.3, 0.5), Some(1), "still shown");
    assert_eq!(held_key_point(None, &mut held, 10.6, 0.5), None, "gone after the display time");
    assert_eq!(held, None);
    // No display time: the marker goes with the key point.
    assert_eq!(held_key_point(Some(2), &mut held, 11.0, 0.0), Some(2));
    assert_eq!(held_key_point(None, &mut held, 11.0, 0.0), None);
}

#[test]
fn the_axis_triad_can_be_hidden() {
    assert!(axis_triad());
    with_levels(user(&[(HIDE_AXIS_TRIAD, "true")]), || assert!(!axis_triad()));
}

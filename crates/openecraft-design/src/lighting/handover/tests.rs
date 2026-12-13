use super::*;
use crate::lighting::luminaires;
use crate::lighting::tests::{lamp, place, room};
use crate::model::panel::SitePlace;

#[test]
fn the_plan_has_y_to_the_rear_and_angles_counter_clockwise() {
    let (mut prj, ri) = room();
    let pose = panel::site_poses(&prj)[ri];
    // A point 1 m to the right and 2 m to the front of the rear left corner.
    assert_eq!(plan(&pose, [1000.0, 2000.0]), [1000.0, -2000.0]);
    // To the right is 0 degrees, to the rear (against z) 90.
    assert_eq!([angle(&pose, [1.0, 0.0]), angle(&pose, [0.0, -1.0]), angle(&pose, [-1.0, 0.0]), angle(&pose, [0.0, 1.0])], [0.0, 90.0, 180.0, 270.0]);
    let pts = corners(&prj.layout.enclosures[ri], &pose);
    let area: f32 = (0..pts.len()).map(|i| pts[i][0] * pts[(i + 1) % pts.len()][1] - pts[(i + 1) % pts.len()][0] * pts[i][1]).sum::<f32>() / 2.0;
    assert_eq!(area, 4000.0 * 3000.0, "counter-clockwise: {pts:?}");
    // A room moved and turned on the site takes its plan with it.
    prj.layout.enclosures[ri].site = Some(SitePlace { x: 5000.0, z: 1000.0, angle: 90.0 });
    let turned = panel::site_poses(&prj)[ri];
    assert_eq!(plan(&turned, [0.0, 0.0]), [5000.0, -1000.0]);
    assert!((angle(&turned, [1.0, 0.0]) - angle(&pose, [1.0, 0.0])).rem_euclid(180.0) == 90.0);
}

#[test]
fn doors_and_windows_are_found_on_their_walls() {
    let (mut prj, ri) = room();
    panel::add_opening(&mut prj, ri, Opening::Door, Face::Wall(0), Some(500.0), Some((1000.0, 2000.0)), None).unwrap();
    panel::add_opening(&mut prj, ri, Opening::Window, Face::Wall(1), Some(1000.0), Some((1200.0, 1300.0)), Some(900.0)).unwrap();
    panel::add_opening(&mut prj, ri, Opening::Penetration, Face::Wall(2), None, None, None).unwrap();
    let pose = panel::site_poses(&prj)[ri];
    let found = gaps(&prj.layout.enclosures[ri], &pose);
    assert_eq!(found.len(), 2, "a penetration is no door or window");
    let (door, window) = (&found[0], &found[1]);
    assert!(door.door && door.sill == 0.0 && door.size == [1000.0, 2000.0] && door.at[1] == 0.0 && (0.0..=4000.0).contains(&door.at[0]), "{door:?}");
    assert!(!window.door && window.sill == 900.0 && window.size == [1200.0, 1300.0] && window.at[1] < 0.0 && window.at[1] > -3000.0, "{window:?}");
    assert_eq!(((door.along - window.along).abs() / 90.0).round() as i32 % 2, 1, "the walls stand across each other");
}

#[test]
fn a_kind_of_luminaire_says_what_its_part_says() {
    let (mut prj, ri) = room();
    lamp(&mut prj, "X.PANEL", |p| {
        p.manufacturer = "Lumen AG".into();
        p.order_number = "4711".into();
        p.description = "LED panel 30 W, 3600 lm".into();
        (p.width, p.height, p.depth) = (600.0, 600.0, 40.0);
    });
    lamp(&mut prj, "X.BARE", |p| {
        p.order_number.clear();
        p.type_number.clear();
        p.photometry = None;
        p.tech_data = "Ceiling mounting: yes\nLuminous flux: 1500 lm".into();
    });
    place(&mut prj, ri, "X.PANEL", [1000.0, 1000.0]);
    place(&mut prj, ri, "X.BARE", [3000.0, 1000.0]);
    let lights = luminaires(&prj, ri);
    let f = fixture(&prj, &lights[0]);
    assert_eq!((f.part.as_str(), f.manufacturer.as_str(), f.order.as_str(), f.body, f.lamps), ("X.PANEL", "Lumen AG", "4711", [600.0, 600.0, 40.0], 1));
    assert!(f.flux > 0.0 && f.power > 0.0 && !f.name.is_empty());
    // Without a light distribution the description names it, without numbers the part.
    let bare = fixture(&prj, &lights[1]);
    assert_eq!((bare.name.as_str(), bare.order.as_str(), bare.flux), ("Ceiling light LED 18 W", "X.BARE", 1500.0));
    // The plane C0 of a luminaire on the ceiling follows its turn.
    let pose = panel::site_poses(&prj)[ri];
    assert_eq!(heading(&pose, &lights[0]), 0.0);
}

use super::*;
use crate::lighting::tests::room;
use openecraft_i18n::{with_lang, Lang};

#[test]
fn the_kinds_of_furniture_have_keys_and_sizes() {
    for (i, p) in PRESETS.iter().enumerate() {
        assert!(PRESETS[i + 1..].iter().all(|o| o.key != p.key), "{} twice", p.key);
        assert!(p.size.iter().all(|s| *s >= 50.0) && (0.0..=1.0).contains(&p.reflectance), "{}", p.key);
    }
    assert_eq!(preset(" Desk ").map(|p| p.size), Some([1600.0, 800.0, 750.0]));
    assert!(preset("throne").is_none());
}

#[test]
fn the_band_around_a_task_area_asks_for_the_next_lower_step() {
    assert_eq!([1000.0, 750.0, 500.0, 300.0, 200.0, 150.0, 100.0, 50.0].map(surround), [500.0, 500.0, 300.0, 200.0, 150.0, 150.0, 100.0, 50.0]);
}

#[test]
fn a_task_area_asks_for_its_own_values_its_use_or_those_of_its_room() {
    let mut room = RoomLighting::default();
    let mut t = TaskArea::default();
    assert_eq!(task_target(&room, &t), None);
    room.usage = "corridor".into();
    assert_eq!(task_target(&room, &t), Some(Target { lux: 100.0, uniformity: 0.4, ugr: 0.0 }));
    t.usage = "office".into();
    assert_eq!(task_target(&room, &t), Some(Target { lux: 500.0, uniformity: 0.6, ugr: 0.0 }));
    t.required = 750.0;
    assert_eq!(task_target(&room, &t), Some(Target { lux: 750.0, uniformity: 0.6, ugr: 0.0 }));
    t.uniformity = 0.7;
    assert_eq!(task_target(&room, &t).map(|g| g.uniformity), Some(0.7));
    with_lang(Lang::En, || {
        assert_eq!(task_name(&t, 2), "Task area 3");
        t.name = " Bench ".into();
        assert_eq!(task_name(&t, 2), "Bench");
    });
}

#[test]
fn furniture_is_added_changed_and_removed() {
    let (mut prj, ri) = room();
    let desk = with_lang(Lang::En, || add_obstruction(&mut prj, ri, "desk", Some([1000.0, 1000.0])).unwrap());
    // Without a place the shelf goes as near to the middle as it stands beside the desk.
    let shelf = add_obstruction(&mut prj, ri, "shelf", None).unwrap();
    assert!(desk != shelf && desk > 0);
    let e = &prj.layout.enclosures[ri];
    assert_eq!((e.obstructions.len(), e.obstructions[0].name.as_str(), e.obstructions[0].height, [e.obstructions[1].x, e.obstructions[1].z]), (2, "Desk", 750.0, [2000.0, 1750.0]));
    assert_eq!(free_place(e, [5000.0, 5000.0]), [2000.0, 1500.0], "nothing that large stands in the room whole");
    assert!(prj.ids_off_pages().contains(&desk) && room_of(&prj, shelf) == Some(ri) && room_of(&prj, 999_999).is_none());
    assert!(add_obstruction(&mut prj, ri, "throne", None).is_err());
    assert!(add_obstruction(&mut prj, ri, "desk", Some([9000.0, 1000.0])).is_err(), "outside the room");
    assert!(add_obstruction(&mut prj, 7, "desk", None).is_err());

    set_obstruction(&mut prj, ri, shelf, |o| {
        o.lift = 1500.0;
        o.height = 300.0;
        o.angle = 90.0;
    })
    .unwrap();
    assert_eq!(prj.layout.enclosures[ri].obstructions[1].lift, 1500.0);
    // What does not fit is not kept.
    for change in [(|o: &mut Obstruction| o.height = 5000.0) as fn(&mut Obstruction), |o| o.width = 0.0, |o| o.reflectance = 1.5, |o| o.x = -100.0, |o| o.lift = -1.0] {
        assert!(set_obstruction(&mut prj, ri, shelf, change).is_err());
    }
    assert_eq!(prj.layout.enclosures[ri].obstructions[1].height, 300.0);
    assert!(set_obstruction(&mut prj, ri, 999_999, |_| {}).is_err());

    remove(&mut prj, ri, desk).unwrap();
    assert!(remove(&mut prj, ri, desk).is_err());
    assert_eq!(prj.layout.enclosures[ri].obstructions.len(), 1);
}

#[test]
fn a_task_area_lies_on_a_desk_or_on_the_working_plane() {
    let (mut prj, ri) = room();
    let desk = add_obstruction(&mut prj, ri, "desk", Some([1000.0, 1000.0])).unwrap();
    set_obstruction(&mut prj, ri, desk, |o| {
        o.name = "Desk A".into();
        o.angle = 90.0;
    })
    .unwrap();
    let on = add_task_area(&mut prj, ri, None, Some(desk)).unwrap();
    let free = add_task_area(&mut prj, ri, Some([3000.0, 2000.0]), None).unwrap();
    let e = &prj.layout.enclosures[ri];
    let (a, b) = (&e.task_areas[0], &e.task_areas[1]);
    assert_eq!((a.id, a.name.as_str(), [a.x, a.z], a.angle, [a.width, a.depth], a.height), (on, "Desk A", [1000.0, 1000.0], 90.0, [1600.0, 800.0], 750.0));
    assert_eq!((b.id, b.name.as_str(), [b.x, b.z], b.height), (free, "", [3000.0, 2000.0], e.lighting.plane));
    assert!(add_task_area(&mut prj, ri, None, Some(999_999)).is_err());

    set_task_area(&mut prj, ri, free, |t| {
        t.usage = "office".into();
        t.height = 900.0;
    })
    .unwrap();
    for change in [(|t: &mut TaskArea| t.usage = "ballroom".into()) as fn(&mut TaskArea), |t| t.height = 2800.0, |t| t.width = 50.0, |t| t.uniformity = 2.0, |t| t.z = 9000.0] {
        assert!(set_task_area(&mut prj, ri, free, change).is_err());
    }
    assert_eq!(prj.layout.enclosures[ri].task_areas[1].height, 900.0);
    remove(&mut prj, ri, on).unwrap();
    assert_eq!(prj.layout.enclosures[ri].task_areas.len(), 1);
    // Stored with the room, and a room without any is stored as before.
    let text = serde_json::to_string(&prj.layout.enclosures[ri]).unwrap();
    assert!(text.contains("\"obstructions\"") && text.contains("\"task_areas\""));
    let back: Enclosure = serde_json::from_str(&text).unwrap();
    assert_eq!(back.task_areas, prj.layout.enclosures[ri].task_areas);
    let (plain, pi) = room();
    assert!(!serde_json::to_string(&plain.layout.enclosures[pi]).unwrap().contains("task_areas"));
}

#[test]
fn a_rectangle_has_its_corners_around_its_middle_and_knows_what_lies_in_it() {
    let close = |a: [f32; 2], b: [f32; 2]| (a[0] - b[0]).abs() < 1e-3 && (a[1] - b[1]).abs() < 1e-3;
    let r = rectangle([1000.0, 500.0], 0.0, [400.0, 200.0]);
    assert!(close(r[0], [800.0, 400.0]) && close(r[1], [1200.0, 400.0]) && close(r[2], [1200.0, 600.0]) && close(r[3], [800.0, 600.0]), "{r:?}");
    // Turned a quarter from x towards z: the width lies along z.
    let r = rectangle([1000.0, 500.0], 90.0, [400.0, 200.0]);
    assert!(close(r[0], [1100.0, 300.0]) && close(r[1], [1100.0, 700.0]) && close(r[2], [900.0, 700.0]), "{r:?}");
    assert!(within([1000.0, 500.0], 90.0, [400.0, 200.0], [1050.0, 690.0]) && !within([1000.0, 500.0], 90.0, [400.0, 200.0], [1190.0, 500.0]));
    assert!(within([1000.0, 500.0], 0.0, [400.0, 200.0], [1190.0, 500.0]) && !within([1000.0, 500.0], 0.0, [400.0, 200.0], [1050.0, 690.0]));
    let o = Obstruction { x: 1000.0, z: 500.0, angle: 90.0, width: 400.0, depth: 200.0, ..Obstruction::default() };
    let t = TaskArea { x: 1000.0, z: 500.0, angle: 90.0, width: 400.0, depth: 200.0, ..TaskArea::default() };
    assert_eq!(footprint(&o), outline(&t));
}

#[test]
fn a_task_area_on_a_desk_moves_turns_and_rises_with_it() {
    let (mut prj, ri) = room();
    let desk = add_obstruction(&mut prj, ri, "desk", Some([1000.0, 1000.0])).unwrap();
    let on = add_task_area(&mut prj, ri, None, Some(desk)).unwrap();
    // A second one on its right half, and one beside the desk at the same height.
    let half = add_task_area(&mut prj, ri, Some([1400.0, 1000.0]), None).unwrap();
    set_task_area(&mut prj, ri, half, |t| (t.width, t.depth) = (600.0, 600.0)).unwrap();
    let beside = add_task_area(&mut prj, ri, Some([3000.0, 2000.0]), None).unwrap();
    let e = &prj.layout.enclosures[ri];
    assert!(lies_on(&e.obstructions[0], &e.task_areas[0]) && lies_on(&e.obstructions[0], &e.task_areas[1]) && !lies_on(&e.obstructions[0], &e.task_areas[2]));

    set_obstruction(&mut prj, ri, desk, |o| {
        (o.x, o.z) = (2000.0, 1500.0);
        o.angle = 90.0;
        o.height = 900.0;
    })
    .unwrap();
    let task = |prj: &Project, id: u64| prj.layout.enclosures[ri].task_areas.iter().find(|t| t.id == id).cloned().unwrap();
    let (a, b, c) = (task(&prj, on), task(&prj, half), task(&prj, beside));
    assert_eq!(([a.x, a.z], a.angle, a.height), ([2000.0, 1500.0], 90.0, 900.0));
    assert!((b.x - 2000.0).abs() < 1e-2 && (b.z - 1900.0).abs() < 1e-2 && b.angle == 90.0 && b.height == 900.0, "{b:?}");
    assert_eq!(([c.x, c.z], c.angle, c.height), ([3000.0, 2000.0], 0.0, 750.0));
    // A task area lifted off the desk stays where it is.
    set_task_area(&mut prj, ri, on, |t| t.height = 1100.0).unwrap();
    set_obstruction(&mut prj, ri, desk, |o| o.x = 1500.0).unwrap();
    assert_eq!((task(&prj, on).x, task(&prj, half).x.round()), (2000.0, 1500.0));
    // Nothing moves when a task area would leave the room with its desk.
    assert!(set_obstruction(&mut prj, ri, desk, |o| (o.x, o.z) = (3900.0, 2800.0)).is_err());
    assert_eq!((prj.layout.enclosures[ri].obstructions[0].x, task(&prj, half).x.round()), (1500.0, 1500.0));
}

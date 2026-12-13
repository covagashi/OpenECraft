use super::*;
use openecraft_i18n::{with_lang, Lang};

const CEILING: &str = "GEN.LAMP-CEILING-LED";
const WALL: &str = "GEN.LAMP-WALL-LED";

/// A project with one room of 4 × 3 m, 2.8 m high.
pub(super) fn room() -> (Project, usize) {
    let mut prj = Project::default();
    let room = panel::new_room(&mut prj, "+R1", 4000.0, 3000.0, 2800.0);
    prj.layout.enclosures.push(room);
    let ri = prj.layout.enclosures.len() - 1;
    (prj, ri)
}

/// Puts part `part` at point `at` of the floor plan of room `ri`.
pub(super) fn place(prj: &mut Project, ri: usize, part: &str, at: [f32; 2]) -> u64 {
    let q = panel::site_poses(prj)[ri].apply([at[0], 0.0, at[1]]);
    installation::place(prj, ri, part, [q[0], q[2]]).unwrap()
}

/// A copy of the generic ceiling light under another number, changed by `change`.
pub(super) fn lamp(prj: &mut Project, number: &str, change: impl FnOnce(&mut Part)) {
    let mut part = crate::parts::catalog().iter().find(|p| p.number == CEILING).unwrap().clone();
    part.number = number.into();
    change(&mut part);
    prj.parts.push(part);
}

fn messages(prj: &Project) -> Vec<(Severity, String)> {
    with_lang(Lang::En, || problems(prj).iter().map(|i| (i.severity, i.message())).collect())
}

#[test]
fn the_uses_have_keys_of_their_own_and_values_that_make_sense() {
    for (i, u) in USES.iter().enumerate() {
        assert!(USES[i + 1..].iter().all(|o| o.key != u.key), "{} twice", u.key);
        assert!(u.key.chars().all(|c| c.is_ascii_lowercase() || c == '_'), "{}", u.key);
        assert!(u.lux >= 50.0 && u.uniformity > 0.0 && u.uniformity <= 1.0 && (u.ugr == 0.0 || (16.0..=28.0).contains(&u.ugr)), "{}", u.key);
        assert!(u.daylight == 0.0 || (1.0..=5.0).contains(&u.daylight), "{}", u.key);
    }
    assert_eq!(use_of(" Office ").map(|u| (u.lux, u.uniformity, u.ugr)), Some((500.0, 0.6, 19.0)));
    assert!(use_of("ballroom").is_none());
}

#[test]
fn a_typed_value_of_the_room_goes_before_its_use() {
    let mut l = RoomLighting::default();
    assert_eq!(target(&l), None);
    l.usage = "corridor".into();
    assert_eq!(target(&l), Some(Target { lux: 100.0, uniformity: 0.4, ugr: 28.0 }));
    l.required = 150.0;
    l.uniformity = 0.5;
    assert_eq!(target(&l), Some(Target { lux: 150.0, uniformity: 0.5, ugr: 28.0 }));
    // Without a use the typed illuminance is enough.
    let typed = RoomLighting { required: 300.0, ..Default::default() };
    assert_eq!(target(&typed), Some(Target { lux: 300.0, uniformity: 0.0, ugr: 0.0 }));
}

#[test]
fn a_room_without_lighting_data_is_stored_as_before() {
    let (mut prj, ri) = room();
    let plain = serde_json::to_string(&prj.layout.enclosures[ri]).unwrap();
    assert!(!plain.contains("lighting"));
    prj.layout.enclosures[ri].lighting = RoomLighting { usage: "office".into(), walls: 0.3, ..Default::default() };
    let json = serde_json::to_string(&prj.layout.enclosures[ri]).unwrap();
    let back: Enclosure = serde_json::from_str(&json).unwrap();
    assert_eq!(back.lighting, prj.layout.enclosures[ri].lighting);
    assert_eq!((back.lighting.plane, back.lighting.maintenance), (750.0, 0.8));
    assert_eq!(serde_json::from_str::<Enclosure>(&plain).unwrap().lighting, RoomLighting::default());
}

#[test]
fn values_of_a_room_that_make_no_sense_are_refused() {
    let (prj, ri) = room();
    let e = &prj.layout.enclosures[ri];
    let ok = RoomLighting { usage: "office".into(), ..Default::default() };
    assert_eq!(check_room(e, &ok), Ok(()));
    assert_eq!(check_room(e, &RoomLighting::default()), Ok(()));
    for bad in [
        RoomLighting { usage: "ballroom".into(), ..ok.clone() },
        RoomLighting { required: -1.0, ..ok.clone() },
        RoomLighting { uniformity: 1.5, ..ok.clone() },
        RoomLighting { walls: 1.2, ..ok.clone() },
        RoomLighting { floor: -0.1, ..ok.clone() },
        RoomLighting { maintenance: 0.0, ..ok.clone() },
        RoomLighting { maintenance: f32::NAN, ..ok.clone() },
        RoomLighting { plane: 2800.0, ..ok.clone() },
        RoomLighting { wall_zone: -1.0, ..ok.clone() },
    ] {
        assert!(check_room(e, &bad).is_err(), "{bad:?}");
    }
}

#[test]
fn the_light_of_a_part_is_its_file_or_a_matt_surface_with_its_flux() {
    let generic = crate::parts::catalog().iter().find(|p| p.number == CEILING).unwrap();
    let (light, source) = light_of(generic);
    assert_eq!(source, Source::File);
    assert!((light.unwrap().flux() - 2000.0).abs() < 20.0);
    let only_flux = Part { tech_data: "Ceiling mounting: yes\nLuminous flux: 960 lm".into(), ..Default::default() };
    assert_eq!(flux_of(&only_flux), Some(960.0));
    let (light, source) = light_of(&only_flux);
    let light = light.unwrap();
    assert_eq!(source, Source::Flux);
    assert!((light.flux() - 960.0).abs() < 1.0 && light.flux_between(90.0, 180.0) == 0.0);
    assert_eq!(flux_of(&Part { tech_data: "Luminous flux: 1440,5 lm".into(), ..Default::default() }), Some(1440.5));
    for dark in ["", "Luminous flux: unknown", "Luminous flux: 0 lm"] {
        assert_eq!(light_of(&Part { tech_data: dark.into(), ..Default::default() }), (None, Source::Unknown), "{dark}");
    }
}

#[test]
fn the_luminaires_of_a_room_have_their_place_height_and_light() {
    let (mut prj, ri) = room();
    let ceiling = place(&mut prj, ri, CEILING, [2000.0, 1500.0]);
    let wall = place(&mut prj, ri, WALL, [2000.0, 20.0]);
    place(&mut prj, ri, "GEN.SOCKET-F-2X-UP", [1000.0, 20.0]);
    let lights = luminaires(&prj, ri);
    assert_eq!(lights.iter().map(|l| l.item).collect::<Vec<_>>(), [ceiling, wall], "a socket outlet is no luminaire");
    let c = &lights[0];
    assert!((c.at[0] - 2000.0).abs() < 0.5 && (c.at[1] - 1500.0).abs() < 0.5, "{:?}", c.at);
    // On the ceiling: its underside, 80 mm below it.
    assert_eq!((c.height, c.suspension, c.turn, c.source, c.power), (2720.0, Some(0.0), 0.0, Source::File, 18.0));
    assert!((c.flux - 2000.0).abs() < 20.0 && c.name() == CEILING);
    let w = &lights[1];
    assert_eq!((w.height, w.suspension, w.power), (2000.0, None, 10.0));
    assert!(w.at[1] < 100.0, "on the rear wall: {:?}", w.at);
    assert_eq!((room_of_luminaire(&prj, ceiling), room_of_luminaire(&prj, 999_999)), (Some(ri), None));
    assert!(luminaires(&prj, ri + 1).is_empty());
}

#[test]
fn a_luminaire_on_the_ceiling_hangs_below_it_and_turns_in_quarters() {
    let (mut prj, ri) = room();
    let ceiling = place(&mut prj, ri, CEILING, [2000.0, 1500.0]);
    let wall = place(&mut prj, ri, WALL, [2000.0, 20.0]);
    set_suspension(&mut prj, ri, ceiling, 600.0).unwrap();
    let c = luminaires(&prj, ri).remove(0);
    assert_eq!((c.height, c.suspension), (2120.0, Some(600.0)));
    assert!((c.at[0] - 2000.0).abs() < 0.5 && (c.at[1] - 1500.0).abs() < 0.5, "it stays where it is on the plan");
    for bad in [-1.0, 2800.0, f32::NAN] {
        assert!(set_suspension(&mut prj, ri, ceiling, bad).is_err(), "{bad}");
    }
    assert!(set_suspension(&mut prj, ri, wall, 100.0).is_err(), "a wall light does not hang");
    assert!(set_suspension(&mut prj, ri, 999_999, 100.0).is_err());
    assert_eq!(luminaires(&prj, ri)[0].suspension, Some(600.0));

    for degrees in [90.0, 270.0, 0.0] {
        set_turn(&mut prj, ri, ceiling, degrees).unwrap();
        let c = luminaires(&prj, ri).remove(0);
        assert_eq!(c.turn, degrees);
        assert!((c.at[0] - 2000.0).abs() < 0.5 && (c.at[1] - 1500.0).abs() < 0.5, "turned about its middle: {:?}", c.at);
    }
    assert!(set_turn(&mut prj, ri, ceiling, 45.0).is_err());
    assert!(set_turn(&mut prj, ri, 999_999, 90.0).is_err());
}

#[test]
fn nothing_is_reported_while_no_room_is_set_up_for_the_calculation() {
    let (mut prj, ri) = room();
    lamp(&mut prj, "X.DARK", |p| {
        p.photometry = None;
        p.tech_data = "Ceiling mounting: yes".into();
    });
    place(&mut prj, ri, "X.DARK", [2000.0, 1500.0]);
    assert_eq!(messages(&prj), []);
    prj.layout.enclosures[ri].lighting.usage = "office".into();
    assert_eq!(messages(&prj).len(), 1);
}

#[test]
fn the_inputs_of_the_calculation_are_checked_room_by_room() {
    let (mut prj, ri) = room();
    lamp(&mut prj, "X.FLUX", |p| p.photometry = None);
    lamp(&mut prj, "X.DARK", |p| {
        p.photometry = None;
        p.tech_data = "Ceiling mounting: yes".into();
    });
    place(&mut prj, ri, CEILING, [1000.0, 1500.0]);
    place(&mut prj, ri, "X.FLUX", [2000.0, 1000.0]);
    place(&mut prj, ri, "X.FLUX", [2000.0, 2000.0]);
    place(&mut prj, ri, "X.DARK", [3000.0, 1500.0]);
    prj.layout.enclosures[ri].lighting.usage = "office".into();
    assert_eq!(
        messages(&prj),
        [
            (Severity::Info, "Room +R1: X.FLUX has no light distribution and is calculated from its luminous flux, shining evenly downwards".to_string()),
            (Severity::Warning, "Room +R1: X.DARK has neither a light distribution nor a luminous flux and stays dark in the lighting calculation".to_string()),
        ]
    );

    // A second room with a luminaire and no use, a third with a use and no luminaire.
    for name in ["+R2", "+R3"] {
        let r = panel::new_room(&mut prj, name, 3000.0, 3000.0, 2500.0);
        prj.layout.enclosures.push(r);
    }
    place(&mut prj, ri + 1, CEILING, [1500.0, 1500.0]);
    prj.layout.enclosures[ri + 2].lighting.required = 200.0;
    let more = messages(&prj);
    assert_eq!(more.len(), 4);
    assert_eq!(more[2], (Severity::Info, "Room +R2 has luminaires but no use or required illuminance for the lighting calculation".to_string()));
    assert_eq!(more[3], (Severity::Info, "Room +R3 has a use for the lighting calculation but no luminaires".to_string()));
}

#[test]
fn a_luminaire_outside_the_floor_plan_and_values_out_of_range_are_reported() {
    let (mut prj, ri) = room();
    let id = place(&mut prj, ri, CEILING, [3500.0, 2500.0]);
    prj.layout.enclosures[ri].lighting = RoomLighting { usage: "ballroom".into(), required: 300.0, plane: 3000.0, ..Default::default() };
    // The room becomes an L: the corner with the luminaire is cut off.
    let e = &mut prj.layout.enclosures[ri];
    panel::set_outline(e, &[[0.0, 0.0], [4000.0, 0.0], [4000.0, 1500.0], [2000.0, 1500.0], [2000.0, 3000.0], [0.0, 3000.0]]).unwrap();
    let at = luminaires(&prj, ri)[0].at;
    assert!(at[0] > 2000.0 && at[1] > 1500.0, "the item {id} stayed in the cut corner: {at:?}");
    let got = messages(&prj);
    assert_eq!(got.iter().map(|m| m.0).collect::<Vec<_>>(), [Severity::Warning; 3]);
    assert!(got[0].1.contains("the use ballroom is not in the table"), "{}", got[0].1);
    assert!(got[1].1.contains("working plane at 3000 mm"), "{}", got[1].1);
    assert_eq!(got[2].1, format!("Room +R1: luminaire {CEILING} lies outside the floor plan of the room"));
}

#[test]
fn a_luminaire_on_the_ceiling_is_moved_on_the_floor_plan() {
    let (mut prj, ri) = room();
    let a = place(&mut prj, ri, CEILING, [1000.0, 1500.0]);
    move_to(&mut prj, ri, a, [2500.0, 800.0]).unwrap();
    assert_eq!(luminaires(&prj, ri)[0].at, [2500.0, 800.0]);
    // Turned and hung lower it stays where it is put.
    set_turn(&mut prj, ri, a, 90.0).unwrap();
    set_suspension(&mut prj, ri, a, 400.0).unwrap();
    move_to(&mut prj, ri, a, [1000.0, 2000.0]).unwrap();
    let l = &luminaires(&prj, ri)[0];
    assert_eq!((l.at, l.suspension, l.turn), ([1000.0, 2000.0], Some(400.0), 90.0));
    // Not beyond the ceiling: its 300 mm stay inside the 4 × 3 m.
    move_to(&mut prj, ri, a, [9000.0, -500.0]).unwrap();
    assert_eq!(luminaires(&prj, ri)[0].at, [3850.0, 150.0]);
    // A luminaire on a wall is not moved this way, an unknown item not at all.
    let wall = place(&mut prj, ri, WALL, [2000.0, 20.0]);
    let before = prj.clone();
    with_lang(Lang::En, || {
        assert_eq!(move_to(&mut prj, ri, wall, [1000.0, 1000.0]).unwrap_err(), "Only a luminaire on the ceiling is moved on the floor plan");
        assert_eq!(move_to(&mut prj, ri, 999, [1000.0, 1000.0]).unwrap_err(), "No item 999");
    });
    assert!(prj == before);
}

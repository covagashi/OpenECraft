use super::*;
use crate::lighting::tests::{lamp, place};
use crate::lighting::scene::Kind;
use crate::lighting::{isolines, Source};
use crate::model::panel::SitePlace;
use crate::panel::buildings as bld;
use crate::panel::EnclosureExt;
use openecraft_i18n::{with_lang, Lang};

const CEILING: &str = "GEN.LAMP-CEILING-LED";
/// An emergency luminaire for the ceiling: 2000 lm, of which 400 lm in emergency operation.
const EM: &str = "T.EMERGENCY-LED";
const EM_FLUX: f64 = 400.0;

/// A building with one level and rooms of the sizes given (mm) behind each other along
/// z, wall to wall: the project, the level and the rooms.
fn floor(sizes: &[(f32, f32)]) -> (Project, u64, Vec<usize>) {
    let mut prj = Project::default();
    let b = bld::add_building(&mut prj, "+B1").unwrap();
    let level = prj.layout.buildings[b].levels[0].id;
    let (mut z, mut rooms) = (0.0, Vec::new());
    for (i, size) in sizes.iter().enumerate() {
        let ri = bld::add_room(&mut prj, &format!("+R{}", i + 1), Some(level)).unwrap();
        let e = &mut prj.layout.enclosures[ri];
        (e.width, e.depth) = *size;
        e.site = Some(SitePlace { x: 0.0, z, angle: 0.0 });
        z += size.1 + 2.0 * e.wall();
        rooms.push(ri);
    }
    lamp(&mut prj, EM, |p| {
        p.description = "Emergency luminaire LED".into();
        p.photometry = None;
        p.tech_data = "Ceiling mounting: yes\nLuminous flux: 2000 lm\nEmergency luminous flux: 400 lm".into();
    });
    (prj, level, rooms)
}

/// Point `q` of the floor plan of room `ri` in the floor plan of its building.
fn in_building(prj: &Project, ri: usize, q: [f32; 2]) -> [f32; 2] {
    let plant = panel::site_poses(prj)[ri].apply([q[0], 0.0, q[1]]);
    let b = &prj.layout.buildings[bld::building_of(&prj.layout, ri).unwrap()];
    let v = bld::building_pose(b).local(plant);
    [v[0], v[2]]
}

fn messages(prj: &Project) -> Vec<String> {
    with_lang(Lang::En, || problems(prj).iter().map(|i| i.message()).collect())
}

/// What a matt surface of [`EM_FLUX`] gives on the floor `d` metres beside the point
/// below it, `h` metres above the points, maintained with the factor 0.8.
fn below(h: f64, d: f64) -> f64 {
    EM_FLUX / std::f64::consts::PI * h * h / (h * h + d * d).powi(2) * 0.8
}

#[test]
fn the_requirements_have_keys_of_their_own() {
    for (i, r) in REQUIREMENTS.iter().enumerate() {
        assert!(REQUIREMENTS[i + 1..].iter().all(|o| o.key != r.key), "{} twice", r.key);
        assert!(r.lux > 0.0 && (r.ratio > 1.0 || r.uniformity > 0.0), "{}", r.key);
    }
    assert_eq!((ROUTE.lux, OPEN.lux, RISK.lux), (1.0, 0.5, 15.0));
}

#[test]
fn a_part_says_what_it_gives_in_emergency_operation() {
    let (mut prj, _, rooms) = floor(&[(6000.0, 4000.0)]);
    let ri = rooms[0];
    lamp(&mut prj, "T.SHARE", |p| p.tech_data = "Ceiling mounting: yes\nLuminous flux: 2000 lm\nEmergency luminous flux: 10 %".into());
    lamp(&mut prj, "T.EMERGENCY-ONLY", |p| {
        p.photometry = None;
        p.tech_data = "Ceiling mounting: yes\nEmergency luminous flux: 250,5 lm".into();
    });
    let plain = place(&mut prj, ri, CEILING, [1000.0, 1000.0]);
    place(&mut prj, ri, "T.SHARE", [2000.0, 1000.0]);
    place(&mut prj, ri, EM, [3000.0, 1000.0]);
    place(&mut prj, ri, "T.EMERGENCY-ONLY", [4000.0, 1000.0]);
    let of = |prj: &Project| luminaires(prj, ri).iter().map(|l| (l.emergency.round(), l.standby)).collect::<Vec<_>>();
    assert_eq!(of(&prj), [(0.0, false), (200.0, false), (400.0, true), (251.0, true)]);
    let only = &luminaires(&prj, ri)[3];
    assert_eq!((only.source, only.flux.round()), (Source::Flux, 251.0), "its light in emergency operation is all it has");
    assert_eq!(lumens(prj.parts.iter().find(|p| p.number == "T.SHARE").unwrap()), None, "a share is no flux");

    // An emergency unit of its own goes before the part.
    set_unit(&mut prj, ri, plain, 300.0).unwrap();
    assert_eq!((of(&prj)[0], unit(&prj.layout.enclosures[ri], plain)), ((300.0, false), Some(300.0)));
    assert!(with_lang(Lang::En, || set_unit(&mut prj, ri, plain, 5000.0)).unwrap_err().contains("0 to 2000 lm"));
    assert!(set_unit(&mut prj, ri, 999_999, 100.0).is_err());
    set_unit(&mut prj, ri, plain, 0.0).unwrap();
    assert!(of(&prj)[0] == (0.0, false) && prj.layout.enclosures[ri].emergency_units.is_empty());
}

#[test]
fn an_emergency_luminaire_is_dark_while_the_mains_are_there() {
    let (mut prj, _, rooms) = floor(&[(6000.0, 4000.0)]);
    let ri = rooms[0];
    let usual = place(&mut prj, ri, CEILING, [2000.0, 2000.0]);
    let standby = place(&mut prj, ri, EM, [4000.0, 2000.0]);
    let (normal, failed) = (scene::scene(&prj, ri).unwrap(), scene::emergency(&prj, ri).unwrap());
    assert_eq!(normal.lights.iter().map(|l| l.item).collect::<Vec<_>>(), [usual]);
    assert_eq!(failed.lights.iter().map(|l| l.item).collect::<Vec<_>>(), [standby]);
    assert!((f64::from(failed.lights[0].light.flux()) - EM_FLUX).abs() < 1.0, "{}", failed.lights[0].light.flux());
    assert!(!normal.direct_only && failed.direct_only && normal.key() != failed.key());
    assert_eq!((failed.plane, failed.wall_zone, failed.reflectances, failed.glare_limit), (0.02, 0.5, [0.0; 3], 0.0));
    assert_eq!((normal.dark, failed.dark), (0, 0));
}

#[test]
fn the_points_of_a_route_under_a_luminaire_follow_the_closed_form() {
    let (mut prj, level, rooms) = floor(&[(6000.0, 2000.0)]);
    let ri = rooms[0];
    place(&mut prj, ri, EM, [3000.0, 1000.0]);
    let light = luminaires(&prj, ri).remove(0);
    assert_eq!(light.at, [3000.0, 1000.0]);
    let h = f64::from(light.height - FLOOR) / 1000.0;
    let line = vec![in_building(&prj, ri, [500.0, 1000.0]), in_building(&prj, ri, [5500.0, 1000.0])];
    let id = add_route(&mut prj, level, line, None).unwrap();
    let found = routes(&prj);
    let r = &found[0];
    assert_eq!((r.id, r.level, r.width, r.length, r.samples.len(), &r.rooms), (id, level, 1000.0, 5.0, 21, &vec![ri]));
    for (i, s) in r.samples.iter().enumerate() {
        let expected = below(h, (i as f64 * 0.25 - 2.5).abs());
        let lux = s.lux.unwrap();
        assert!((lux / expected - 1.0).abs() < 0.01, "point {i}: {lux} lx, {expected} lx by the closed form");
    }
    assert!((r.maximum / below(h, 0.0) - 1.0).abs() < 0.01 && (r.minimum / below(h, 2.5) - 1.0).abs() < 0.01);
    // The edges of the middle band lie a quarter of the width beside the centre line.
    assert!((r.band / below(h, 2.5f64.hypot(0.25)) - 1.0).abs() < 0.01, "{}", r.band);
    assert!(r.darkest == Some(r.samples[0].at) || r.darkest == Some(r.samples[20].at));
    assert_eq!(r.ratio(), Some(r.maximum / r.minimum));
    assert!(r.gap == 0.0 && r.meets(), "{} lx, {:?}", r.minimum, r.ratio());
    assert_eq!(r.places.iter().map(|p| (p.kind, p.lit)).collect::<Vec<_>>(), [(PlaceKind::Exit, false)], "the luminaire hangs 2.5 m from the exit");
}

#[test]
fn a_luminaire_of_the_usual_lighting_does_not_count() {
    let (mut prj, level, rooms) = floor(&[(6000.0, 2000.0)]);
    let ri = rooms[0];
    place(&mut prj, ri, CEILING, [3000.0, 1000.0]);
    let line = vec![in_building(&prj, ri, [500.0, 1000.0]), in_building(&prj, ri, [5500.0, 1000.0])];
    add_route(&mut prj, level, line, None).unwrap();
    let r = routes(&prj).remove(0);
    assert_eq!((r.minimum, r.maximum, r.band, r.ratio(), r.meets()), (0.0, 0.0, 0.0, None, false));
    assert!(r.samples.iter().all(|s| s.lux == Some(0.0)));
    let said = messages(&prj);
    assert!(said.iter().any(|m| m == "Escape route Escape route 1: 0.00 lx at the darkest point of its centre line in emergency operation, 1 lx are asked for"), "{said:?}");
    assert!(said.iter().any(|m| m.contains("no emergency luminaire within 2 m of its exit")) && !said.iter().any(|m| m.contains("times")), "{said:?}");
}

#[test]
fn a_route_through_two_rooms_is_calculated_room_by_room() {
    let (mut prj, level, rooms) = floor(&[(4000.0, 3000.0), (4000.0, 3000.0)]);
    place(&mut prj, rooms[0], EM, [2000.0, 1500.0]);
    let second = place(&mut prj, rooms[1], EM, [2000.0, 1500.0]);
    let (from, to) = (in_building(&prj, rooms[0], [2000.0, 500.0]), in_building(&prj, rooms[1], [2000.0, 2500.0]));
    add_route(&mut prj, level, vec![from, to], Some(1200.0)).unwrap();
    let both = routes(&prj).remove(0);
    assert_eq!(both.rooms, rooms);
    let wall = f64::from(prj.layout.enclosures[rooms[0]].wall()) / 1000.0;
    let in_wall = both.samples.iter().filter(|s| s.lux.is_none()).count();
    assert!(in_wall <= 2 && both.gap <= 2.0 * wall + 0.5, "{in_wall} points, {} m", both.gap);
    // The door between the rooms: a luminaire hangs near it on either side.
    let doors: Vec<&Place> = both.places.iter().filter(|p| p.kind == PlaceKind::Door).collect();
    assert!(doors.len() == 1 && doors[0].lit && doors[0].at[1] > from[1] + 2500.0 && doors[0].at[1] < to[1] - 2500.0, "{doors:?}");
    assert!(both.meets() && messages(&prj).iter().all(|m| m.contains("exit")), "{:?}", messages(&prj));

    // Without the luminaire of the second room the first keeps its light to the last
    // digit – nothing came through the door – and the second is dark.
    panel::remove_items(&mut prj.layout.enclosures[rooms[1]], &[second]);
    let one = routes(&prj).remove(0);
    let first = |r: &RouteResult| r.samples.iter().filter(|s| s.at[1] < from[1] + 2500.0).map(|s| s.lux).collect::<Vec<_>>();
    assert_eq!(first(&one), first(&both));
    assert!(one.minimum == 0.0 && one.samples.last().unwrap().lux == Some(0.0) && !one.meets());
}

#[test]
fn a_luminaire_has_to_hang_where_a_route_bends_and_where_it_ends() {
    let (mut prj, level, rooms) = floor(&[(8000.0, 6000.0)]);
    let ri = rooms[0];
    place(&mut prj, ri, EM, [7000.0, 1000.0]);
    let at = |prj: &Project, q: [f32; 2]| in_building(prj, ri, q);
    let line = vec![at(&prj, [500.0, 500.0]), at(&prj, [4000.0, 700.0]), at(&prj, [7500.0, 500.0]), at(&prj, [7500.0, 5500.0])];
    let id = add_route(&mut prj, level, line.clone(), None).unwrap();
    let r = routes(&prj).remove(0);
    // The turn of a few degrees at the second point is no bend.
    assert_eq!(r.places.iter().map(|p| (p.kind, p.at, p.lit)).collect::<Vec<_>>(), [(PlaceKind::Bend, line[2], true), (PlaceKind::Exit, line[3], false)]);
    let said = messages(&prj);
    assert!(said.iter().any(|m| m.contains("no emergency luminaire within 2 m of its exit")) && !said.iter().any(|m| m.contains("bend")), "{said:?}");
    // Turned round, the route ends below the luminaire and bends far from it.
    set_route(&mut prj, id, |r| r.points = vec![line[3], [line[3][0], line[3][1] - 2500.0], line[0]]).unwrap();
    let said = messages(&prj);
    assert!(said.iter().any(|m| m.contains("of a bend (1 of its bends)")) && said.iter().any(|m| m.contains("exit")), "{said:?}");
}

#[test]
fn a_route_outside_the_rooms_is_not_calculated() {
    let (mut prj, level, rooms) = floor(&[(4000.0, 3000.0)]);
    let ri = rooms[0];
    place(&mut prj, ri, EM, [2000.0, 1500.0]);
    let (from, to) = (in_building(&prj, ri, [2000.0, 1500.0]), in_building(&prj, ri, [9000.0, 1500.0]));
    add_route(&mut prj, level, vec![from, to], None).unwrap();
    let r = routes(&prj).remove(0);
    assert!(r.gap > 4.9 && r.gap < 5.1 && r.rooms == [ri], "{}", r.gap);
    assert!(messages(&prj).iter().any(|m| m.starts_with("Escape route Escape route 1: 5.0 m of it lie outside the rooms")), "{:?}", messages(&prj));
    // A desk across it takes its points out as well.
    set_route(&mut prj, r.id, |r| r.points[1] = [from[0] + 1800.0, from[1]]).unwrap();
    let free = routes(&prj).remove(0);
    furniture::add_obstruction(&mut prj, ri, "desk", Some([3000.0, 1500.0])).unwrap();
    let blocked = routes(&prj).remove(0);
    assert!(free.samples.iter().all(|s| s.lux.is_some()) && blocked.samples.iter().any(|s| s.lux.is_none()) && blocked.gap > 0.0);
}

#[test]
fn an_open_area_is_its_floor_less_a_border() {
    let (mut prj, _, rooms) = floor(&[(6000.0, 4000.0)]);
    let ri = rooms[0];
    place(&mut prj, ri, CEILING, [3000.0, 2000.0]);
    assert!(!planned(&prj) && problems(&prj).is_empty(), "nothing is asked for yet");
    prj.layout.enclosures[ri].lighting.open_area = true;
    assert!(planned(&prj) && super::rooms(&prj) == [ri]);
    let dark = calculate(&prj, ri).unwrap();
    assert!(dark.emergency() && dark.lights == 0 && dark.maximum == 0.0 && !open_meets(&dark));
    assert_eq!(messages(&prj), ["Room +R1: 0.00 lx at the darkest point of the open area in emergency operation, 0.5 lx are asked for"]);

    let lights = [place(&mut prj, ri, EM, [1500.0, 2000.0]), place(&mut prj, ri, EM, [4500.0, 2000.0])];
    let c = calculate(&prj, ri).unwrap();
    assert!(c.emergency() && c.lights == 2 && c.glare.is_none() && c.reflected == 0.0 && (c.flux - 2.0 * EM_FLUX).abs() < 2.0, "{} lm", c.flux);
    // The points keep 500 mm from the walls.
    let g = &c.grid;
    assert!((g.origin[0] - g.step[0] / 2.0 - 0.5).abs() < 1e-9 && (g.origin[1] - g.step[1] / 2.0 - 0.5).abs() < 1e-9);
    assert!(((g.nx as f64) * g.step[0] - 5.0).abs() < 1e-9 && ((g.nz as f64) * g.step[1] - 3.0).abs() < 1e-9);
    // Straight from the luminaires: the point below one has the light of both by the closed form.
    let h = f64::from(luminaires(&prj, ri)[1].height - FLOOR) / 1000.0;
    let under = isolines::value_at(&c, [1.5, 2.0]).unwrap();
    assert!((under / (below(h, 0.0) + below(h, 3.0)) - 1.0).abs() < 0.03, "{under} lx");
    assert!(c.minimum > OPEN.lux && open_meets(&c) && problems(&prj).is_empty(), "{} lx, {:?}", c.minimum, messages(&prj));
    // Its map has the limits of the emergency lighting.
    assert!(isolines::levels(&c).iter().all(|l| isolines::EMERGENCY.contains(l)) && !isolines::levels(&c).is_empty());
    assert_eq!((isolines::band_in(Kind::Emergency, 0.7), isolines::band_in(Kind::Normal, 0.7), isolines::band_in(Kind::Emergency, 16.0), isolines::band_in(Kind::Normal, 16.0)), (2, 0, 8, 0));

    // A luminaire far too bright beside a dark corner: too uneven.
    for l in lights {
        set_unit(&mut prj, ri, l, 40.0).unwrap();
    }
    lamp(&mut prj, "T.EMERGENCY-SPOT", |p| {
        p.photometry = Some(Photometry::beam(20_000.0, 60.0).into());
        p.tech_data = "Ceiling mounting: yes\nLuminous flux: 20000 lm".into();
    });
    place(&mut prj, ri, "T.EMERGENCY-SPOT", [3000.0, 2000.0]);
    let uneven = calculate(&prj, ri).unwrap();
    assert!(uneven.minimum >= OPEN.lux && !open_meets(&uneven), "{} to {} lx", uneven.minimum, uneven.maximum);
    assert!(messages(&prj).iter().any(|m| m.starts_with("Room +R1: the brightest point of the open area has") && m.ends_with("at most 40 times is allowed")), "{:?}", messages(&prj));
}

#[test]
fn a_high_risk_task_area_keeps_a_share_of_its_light() {
    let mut room = RoomLighting::default();
    let t = TaskArea { high_risk: true, ..TaskArea::default() };
    assert_eq!(task_target(&room, &t), Some(Target { lux: 15.0, uniformity: 0.1, ugr: 0.0 }), "at least 15 lx");
    room.usage = "workshop_fine".into();
    assert_eq!(task_target(&room, &t).map(|g| g.lux), Some(50.0), "a tenth of 500 lx");

    let (mut prj, _, rooms) = floor(&[(6000.0, 4000.0)]);
    let ri = rooms[0];
    prj.layout.enclosures[ri].lighting.usage = "workshop_fine".into();
    let usual = furniture::add_task_area(&mut prj, ri, Some([1500.0, 2000.0]), None).unwrap();
    let risky = furniture::add_task_area(&mut prj, ri, Some([4500.0, 2000.0]), None).unwrap();
    assert!(!asked(&prj.layout.enclosures[ri]));
    furniture::set_task_area(&mut prj, ri, risky, |t| {
        t.high_risk = true;
        t.name = "Saw".into();
    })
    .unwrap();
    assert!(asked(&prj.layout.enclosures[ri]) && planned(&prj));
    let failed = scene::emergency(&prj, ri).unwrap();
    assert_eq!(failed.tasks.iter().map(|t| (t.id, t.target.map(|g| g.lux))).collect::<Vec<_>>(), [(risky, Some(50.0))]);
    assert_eq!(scene::scene(&prj, ri).unwrap().tasks.iter().map(|t| t.id).collect::<Vec<_>>(), [usual, risky]);
    assert_eq!(messages(&prj), ["Room +R1: the high-risk task area Saw keeps 0.00 lx in emergency operation, 50 lx are asked for"]);

    // A luminaire above it that keeps all its light is enough.
    lamp(&mut prj, "T.FULL", |p| p.tech_data = "Ceiling mounting: yes\nLuminous flux: 2000 lm\nEmergency luminous flux: 100 %".into());
    place(&mut prj, ri, "T.FULL", [4500.0, 2000.0]);
    let c = calculate(&prj, ri).unwrap();
    let on = &c.tasks[0];
    assert!(c.tasks.len() == 1 && on.around.is_none() && on.average >= 50.0 && on.meets() == Some(true), "{} lx, {:?}", on.average, on.around);
    assert!(problems(&prj).is_empty(), "{:?}", messages(&prj));
}

#[test]
fn routes_are_checked_added_changed_and_removed() {
    let (mut prj, level, _) = floor(&[(6000.0, 4000.0)]);
    let line = vec![[500.0, 500.0], [5000.0, 500.0]];
    with_lang(Lang::En, || {
        assert!(add_route(&mut prj, level, vec![[500.0, 500.0]], None).unwrap_err().contains("two points"));
        assert!(add_route(&mut prj, level, vec![[500.0, 500.0], [500.0, 500.5]], None).unwrap_err().contains("on each other"));
        assert!(add_route(&mut prj, level, line.clone(), Some(300.0)).unwrap_err().contains("500 to 2000 mm"));
        assert!(add_route(&mut prj, level, line.clone(), Some(2500.0)).unwrap_err().contains("500 to 2000 mm"));
        assert!(add_route(&mut prj, 999_999, line.clone(), None).unwrap_err().contains("No level"));
        let id = add_route(&mut prj, level, line.clone(), None).unwrap();
        let other = add_route(&mut prj, level, line.clone(), Some(1500.0)).unwrap();
        assert!(id != other && id != 0 && find_route(&prj, other) == Some((0, 0, 1)));
        assert_eq!((route_name(route(&prj, id).unwrap(), 0), route(&prj, id).unwrap().width, length(route(&prj, id).unwrap())), ("Escape route 1".to_string(), 1000.0, 4500.0));
        set_route(&mut prj, id, |r| {
            r.name = " Rear exit ".into();
            r.width = 1200.0;
        })
        .unwrap();
        assert_eq!((route_name(route(&prj, id).unwrap(), 0), route(&prj, id).unwrap().width), ("Rear exit".to_string(), 1200.0));
        assert!(set_route(&mut prj, id, |r| r.points.truncate(1)).is_err() && route(&prj, id).unwrap().points == line, "a wrong change keeps nothing");
        assert!(set_route(&mut prj, 999_999, |_| {}).unwrap_err().contains("No escape route"));
        assert!(prj.ids_off_pages().contains(&id));
        remove_route(&mut prj, id).unwrap();
        assert!(remove_route(&mut prj, id).is_err() && find_route(&prj, other) == Some((0, 0, 0)));
    });
}

#[test]
fn small_illuminances_are_written_with_the_digits_that_count() {
    assert_eq!([0.0, 0.42, 0.996, 3.12, 9.96, 25.4].map(written), ["0.00", "0.42", "1.0", "3.1", "10", "25"]);
    with_lang(Lang::En, || assert_eq!([Some(3.12), Some(12.3), None].map(written_ratio), ["3.1 : 1", "12 : 1", "unlimited"]));
    assert_eq!((ratio(0.0, 5.0), ratio(0.5, 5.0)), (None, Some(10.0)));
}

#[test]
fn a_route_begins_at_the_door_of_its_room() {
    let (mut prj, _, rooms) = floor(&[(6000.0, 4000.0), (3000.0, 5000.0)]);
    let line = |prj: &Project, ri: usize| first_line(&prj.layout.enclosures[ri]);
    // Without a door: through the middle, along the longer side.
    assert_eq!(line(&prj, rooms[0]), [[1500.0, 2000.0], [4500.0, 2000.0]]);
    assert_eq!(line(&prj, rooms[1]), [[1500.0, 1250.0], [1500.0, 3750.0]]);
    // With a door: from the middle to it, in the wall it is in.
    panel::add_opening(&mut prj, rooms[0], panel::Opening::Door, panel::Face::Wall(2), Some(1500.0), None, None).unwrap();
    let to_door = line(&prj, rooms[0]);
    assert_eq!(to_door[0], [3000.0, 2000.0]);
    assert!(to_door.len() == 2 && (to_door[1][1] - 4000.0).abs() < 1.0 && (0.0..=6000.0).contains(&to_door[1][0]), "{to_door:?}");
    // In the floor plan of the building the second room lies behind the first and their walls.
    let wall = prj.layout.enclosures[rooms[0]].wall();
    let (a, b) = (super::in_building(&prj, rooms[0], [100.0, 200.0]).unwrap(), super::in_building(&prj, rooms[1], [100.0, 200.0]).unwrap());
    assert_eq!(a, in_building(&prj, rooms[0], [100.0, 200.0]));
    assert!((b[0] - a[0]).abs() < 0.01 && (b[1] - a[1] - 4000.0 - 2.0 * wall).abs() < 0.01, "{a:?} {b:?}");
    // A room on no level has no floor plan of a building.
    let alone = panel::new_room(&mut prj, "+R9", 4000.0, 3000.0, 2800.0);
    prj.layout.enclosures.push(alone);
    assert_eq!(super::in_building(&prj, prj.layout.enclosures.len() - 1, [0.0, 0.0]), None);
}

#[test]
fn the_report_lists_the_routes_and_the_rooms_in_emergency_operation() {
    use crate::lighting::report::{self, Verdict};
    let (mut prj, level, rooms) = floor(&[(6000.0, 4000.0)]);
    let ri = rooms[0];
    assert!(report::emergency_rows(&prj).is_empty() && report::emergency_notes(&prj, ri).is_empty());
    prj.layout.enclosures[ri].lighting.open_area = true;
    let line = vec![in_building(&prj, ri, [1000.0, 2000.0]), in_building(&prj, ri, [5000.0, 2000.0])];
    add_route(&mut prj, level, line, None).unwrap();
    with_lang(Lang::En, || {
        // No light yet.
        let rows = report::emergency_rows(&prj);
        let said: Vec<_> = rows.iter().map(|r| (r.name.as_str(), r.kind.as_str(), r.required.as_str(), r.verdict)).collect();
        assert_eq!(said, [("Escape route 1", "Escape route", "1 lx, at most 40 : 1", Verdict::NoLight), ("+R1", "Open area", "0.5 lx, at most 40 : 1", Verdict::NoLight)]);
        assert!(rows.iter().all(|r| r.evenness.is_empty()) && rows[0].average.is_empty() && rows[0].smallest == "0.00", "{rows:?}");
    });
    place(&mut prj, ri, EM, [1500.0, 2000.0]);
    place(&mut prj, ri, EM, [4500.0, 2000.0]);
    with_lang(Lang::En, || {
        let rows = report::emergency_rows(&prj);
        assert!(rows.iter().all(|r| r.verdict == Verdict::Reached && r.evenness.ends_with(" : 1")), "{rows:?}");
        assert!(rows[0].average.is_empty() && !rows[1].average.is_empty());
        // The table of the report has them below its rooms.
        let table = report::table(&prj);
        let last: Vec<(&str, &str, &str)> = table.rows.iter().rev().take(2).rev().map(|r| (r[0].as_str(), r[1].as_str(), r[11].as_str())).collect();
        assert_eq!(last, [("Escape route 1", "Escape route", "Reached"), ("+R1", "Open area", "Reached")]);
        assert!(table.rows.iter().all(|r| r.len() == table.headers.len()));
        // The sheet of the room says it of its open area.
        let notes = report::emergency_notes(&prj, ri);
        assert_eq!(notes.len(), 1);
        assert!(notes[0].starts_with("Emergency lighting, Open area (+R1): ") && notes[0].ends_with(" lx at the darkest point, asked for 0.5 lx, at most 40 : 1: Reached"), "{notes:?}");
    });
    // A high-risk task area is a row of its own.
    let saw = furniture::add_task_area(&mut prj, ri, Some([3000.0, 2000.0]), None).unwrap();
    furniture::set_task_area(&mut prj, ri, saw, |t| {
        t.high_risk = true;
        t.name = "Saw".into();
    })
    .unwrap();
    with_lang(Lang::En, || {
        let rows = report::emergency_rows(&prj);
        assert_eq!(rows.iter().map(|r| (r.name.as_str(), r.kind.as_str())).collect::<Vec<_>>(), [("Escape route 1", "Escape route"), ("+R1", "Open area"), ("+R1: Saw", "High-risk task area")]);
        assert_eq!(report::emergency_notes(&prj, ri).len(), 2);
    });
}

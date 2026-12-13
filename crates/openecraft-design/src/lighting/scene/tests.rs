use super::*;
use crate::lighting::tests::{lamp, place, room};
use crate::lighting::{calculate, set_suspension, set_turn};
use crate::panel::Enclosure;

const CEILING: &str = "GEN.LAMP-CEILING-LED";
const WALL: &str = "GEN.LAMP-WALL-LED";

fn near(a: f64, b: f64) -> bool {
    (a - b).abs() < 1e-6
}

#[test]
fn a_room_becomes_a_scene_in_metres() {
    let (mut prj, ri) = room();
    let e = &mut prj.layout.enclosures[ri];
    e.lighting.plane = 850.0;
    e.lighting.wall_zone = 300.0;
    e.lighting.grid = 250.0;
    e.lighting.maintenance = 0.67;
    let s = scene(&prj, ri).unwrap();
    assert_eq!(s.name, "+R1");
    assert_eq!(s.outline, vec![[0.0, 0.0], [4.0, 0.0], [4.0, 3.0], [0.0, 3.0]]);
    assert!(near(s.height, 2.8) && near(s.plane, 0.85) && near(s.wall_zone, 0.3) && near(s.spacing, 0.25) && near(s.maintenance, 0.67));
    assert!(near(s.reflectances[0], 0.7) && near(s.reflectances[1], 0.5) && near(s.reflectances[2], 0.2));
    assert!(near(s.area(), 12.0) && near(s.perimeter(), 14.0));
    assert!(s.lights.is_empty() && s.blockers.is_empty() && s.dark == 0);
    // An enclosure that is no room has no scene.
    prj.layout.enclosures.push(Enclosure::default());
    assert!(scene(&prj, ri + 1).is_none() && scene(&prj, 9).is_none());
    assert!(calculate(&prj, ri + 1).is_none());
}

#[test]
fn luminaires_keep_their_place_height_and_turn() {
    let (mut prj, ri) = room();
    let a = place(&mut prj, ri, CEILING, [1000.0, 1500.0]);
    let s = scene(&prj, ri).unwrap();
    let l = &s.lights[0];
    assert_eq!(l.item, a);
    // 80 mm deep on the ceiling of 2.8 m: it shines from 2.72 m.
    assert!(near(l.at[0], 1.0) && near(l.at[1], 1.5) && near(l.at[2], 2.72), "{:?}", l.at);
    assert!(near(l.c0[0], 1.0) && near(l.c0[1], 0.0));
    // The generic ceiling light is a disc of 300 mm.
    assert!(near(l.size[0], 0.3) && near(l.size[1], 0.3) && l.round);
    assert!(!l.estimated && near(l.power, 18.0) && (l.light.flux() - 2000.0).abs() < 1.0);
    set_suspension(&mut prj, ri, a, 500.0).unwrap();
    set_turn(&mut prj, ri, a, 90.0).unwrap();
    let s = scene(&prj, ri).unwrap();
    let l = &s.lights[0];
    assert!(near(l.at[2], 2.22) && near(l.at[0], 1.0) && near(l.at[1], 1.5), "{:?}", l.at);
    assert!(l.c0[0].abs() < 1e-6 && near(l.c0[1], 1.0), "{:?}", l.c0);
    // Known by its luminous flux only: a matt surface of its footprint.
    lamp(&mut prj, "ACME.FLUX", |p| {
        (p.width, p.height) = (600.0, 200.0);
        p.photometry = None;
    });
    let b = place(&mut prj, ri, "ACME.FLUX", [3000.0, 1500.0]);
    let s = scene(&prj, ri).unwrap();
    let l = &s.lights[1];
    assert!(l.estimated && !l.round && (l.light.flux() - 2000.0).abs() < 1.0);
    assert!(near(l.size[0], 0.6) && near(l.size[1], 0.2), "{:?}", l.size);
    set_turn(&mut prj, ri, b, 90.0).unwrap();
    let s = scene(&prj, ri).unwrap();
    assert!(near(s.lights[1].size[0], 0.6) && near(s.lights[1].size[1], 0.2) && near(s.lights[1].c0[1], 1.0), "{:?}", s.lights[1].size);
}

#[test]
fn the_luminous_area_of_the_file_turns_with_the_luminaire() {
    let (mut prj, ri) = room();
    lamp(&mut prj, "ACME.BATTEN", |p| {
        (p.width, p.height) = (1200.0, 100.0);
        let mut light = Photometry::diffuse(4000.0);
        light.luminous.c0 = 80.0;
        light.luminous.c90 = 1150.0;
        p.photometry = Some(Shared::new(light));
    });
    lamp(&mut prj, "ACME.DISC", |p| {
        let mut light = Photometry::diffuse(1000.0);
        light.luminous.c0 = 250.0;
        light.luminous.round = true;
        p.photometry = Some(Shared::new(light));
    });
    let batten = place(&mut prj, ri, "ACME.BATTEN", [2000.0, 1500.0]);
    place(&mut prj, ri, "ACME.DISC", [3000.0, 1500.0]);
    let s = scene(&prj, ri).unwrap();
    // The sizes are those along C0 and C90, whichever way the luminaire is turned.
    assert!(near(s.lights[0].size[0], 0.08) && near(s.lights[0].size[1], 1.15));
    assert!(s.lights[1].round && near(s.lights[1].size[0], 0.25) && near(s.lights[1].size[1], 0.25));
    set_turn(&mut prj, ri, batten, 90.0).unwrap();
    let s = scene(&prj, ri).unwrap();
    assert!(near(s.lights[0].size[0], 0.08) && near(s.lights[0].size[1], 1.15) && near(s.lights[0].c0[1], 1.0));
}

#[test]
fn wall_lights_inner_walls_and_parts_without_light() {
    let (mut prj, ri) = room();
    let wall = place(&mut prj, ri, WALL, [2000.0, 20.0]);
    lamp(&mut prj, "ACME.UNKNOWN", |p| {
        p.photometry = None;
        p.tech_data.clear();
    });
    place(&mut prj, ri, "ACME.UNKNOWN", [3000.0, 2000.0]);
    crate::panel::add_inner_wall(&mut prj, ri, [1000.0, 0.0], [1000.0, 2000.0], 100.0).unwrap();
    let s = scene(&prj, ri).unwrap();
    assert_eq!((s.lights.len(), s.dark), (1, 1));
    let l = &s.lights[0];
    // On the wall z = 0: it looks into the room and is a point on the plan.
    assert_eq!(l.item, wall);
    assert!(l.c0[0].abs() < 1e-6 && near(l.c0[1], 1.0), "{:?}", l.c0);
    assert!(l.size == [0.0; 2] && !l.round && !l.estimated && near(l.power, 10.0));
    assert!(near(l.at[0], 2.0) && l.at[1] < 0.1 && l.at[2] > 0.5 && l.at[2] < 2.8, "{:?}", l.at);
    assert_eq!(s.blockers.len(), 1);
    let xs: Vec<f64> = s.blockers[0].iter().map(|q| q[0]).collect();
    assert!(xs.iter().all(|x| near(*x, 0.95) || near(*x, 1.05)), "{xs:?}");
    assert!(s.blockers[0].iter().all(|q| q[1] > -1e-6 && q[1] < 2.0 + 1e-6));
}

#[test]
fn a_room_of_a_project_is_calculated() {
    let (mut prj, ri) = room();
    assert_eq!(calculate(&prj, ri).unwrap().average, 0.0);
    for at in [[1000.0, 750.0], [3000.0, 750.0], [1000.0, 2250.0], [3000.0, 2250.0]] {
        place(&mut prj, ri, CEILING, at);
    }
    let c = calculate(&prj, ri).unwrap();
    assert_eq!((c.lights, c.dark, c.estimated), (4, 0, false));
    assert!((c.flux - 8000.0).abs() < 2.0 && near(c.power, 72.0) && near(c.area, 12.0));
    // 8000 lm in 12 m² with the maintenance factor 0.8: 533 lx at the very best.
    assert!(c.average > 250.0 && c.average < 533.0, "{}", c.average);
    assert!(c.uniformity > 0.5 && c.uniformity < 1.0, "{}", c.uniformity);
    // A wall between the luminaires and half the room takes light away there.
    crate::panel::add_inner_wall(&mut prj, ri, [2000.0, 0.0], [2000.0, 3000.0], 100.0).unwrap();
    let parted = calculate(&prj, ri).unwrap();
    assert!(parted.average < c.average && parted.grid.points().len() <= c.grid.points().len());
}

#[test]
fn the_key_of_a_scene_follows_what_the_calculation_reads() {
    let (mut prj, ri) = room();
    let a = place(&mut prj, ri, CEILING, [1000.0, 1500.0]);
    let key = |prj: &crate::model::Project| scene(prj, ri).unwrap().key();
    let first = key(&prj);
    assert_eq!(first, key(&prj.clone()));
    // The name of the room and the tag of the luminaire are not read.
    prj.layout.enclosures[ri].name = "+R2".into();
    assert_eq!(first, key(&prj));
    let mut keys = vec![first];
    crate::lighting::move_to(&mut prj, ri, a, [1200.0, 1500.0]).unwrap();
    keys.push(key(&prj));
    set_suspension(&mut prj, ri, a, 300.0).unwrap();
    keys.push(key(&prj));
    prj.layout.enclosures[ri].lighting.walls = 0.3;
    keys.push(key(&prj));
    prj.layout.enclosures[ri].lighting.plane = 0.0;
    keys.push(key(&prj));
    crate::panel::add_inner_wall(&mut prj, ri, [3000.0, 0.0], [3000.0, 2000.0], 100.0).unwrap();
    keys.push(key(&prj));
    place(&mut prj, ri, WALL, [2000.0, 20.0]);
    keys.push(key(&prj));
    crate::lighting::set_part_light(&mut prj, CEILING, Some(Photometry::beam(2000.0, 3.0))).unwrap();
    keys.push(key(&prj));
    for (i, k) in keys.iter().enumerate() {
        assert!(keys[i + 1..].iter().all(|o| o != k), "{i}");
    }
}

#[test]
fn furniture_cabinets_and_task_areas_become_part_of_the_scene() {
    use crate::lighting::furniture::{add_obstruction, add_task_area, set_obstruction, set_task_area, CABINET};
    use crate::model::panel::SitePlace;
    let (mut prj, ri) = room();
    let plain = scene(&prj, ri).unwrap();
    assert!(plain.solids.is_empty() && plain.tasks.is_empty());
    let desk = add_obstruction(&mut prj, ri, "desk", Some([1000.0, 1000.0])).unwrap();
    set_obstruction(&mut prj, ri, desk, |o| {
        o.angle = 90.0;
        o.lift = 100.0;
        o.reflectance = 0.3;
    })
    .unwrap();
    let on = add_task_area(&mut prj, ri, None, Some(desk)).unwrap();
    set_task_area(&mut prj, ri, on, |t| t.usage = "office".into()).unwrap();
    // A cabinet standing in the room is a box as well, once.
    let cabinet = panel::new_enclosure(&mut prj, "", "+CAB");
    prj.layout.enclosures.push(cabinet);
    let ci = prj.layout.enclosures.len() - 1;
    panel::set_room(&mut prj, ci, Some(ri), Some(SitePlace { x: 2500.0, z: 0.0, angle: 0.0 })).unwrap();
    let s = scene(&prj, ri).unwrap();
    assert_eq!((s.solids.len(), s.tasks.len()), (2, 1));
    // The desk, turned a quarter: 0.8 m along x and 1.6 m along z about (1, 1).
    let d = &s.solids[0];
    let c = d.corners();
    let (lo, hi) = ([c.iter().map(|q| q[0]).fold(f64::INFINITY, f64::min), c.iter().map(|q| q[1]).fold(f64::INFINITY, f64::min)], [c.iter().map(|q| q[0]).fold(0.0, f64::max), c.iter().map(|q| q[1]).fold(0.0, f64::max)]);
    assert!(near(lo[0], 0.6) && near(hi[0], 1.4) && near(lo[1], 0.2) && near(hi[1], 1.8), "{c:?}");
    assert!(near(d.low, 0.1) && near(d.high, 0.85) && near(d.reflectance, 0.3));
    let (c, e) = (&s.solids[1], &prj.layout.enclosures[ci]);
    assert!(near(c.low, 0.0) && near(c.high, f64::from(e.height) / 1000.0) && c.reflectance == CABINET);
    let foot = panel::footprint(&prj, ri, ci);
    assert!(c.corners().iter().zip(&foot).all(|(a, b)| near(a[0], f64::from(b[0]) / 1000.0) && near(a[1], f64::from(b[1]) / 1000.0)), "{:?} {foot:?}", c.corners());
    // The task area on the desk, with what an office asks for.
    let t = &s.tasks[0];
    assert!(t.id == on && near(t.centre[0], 1.0) && near(t.centre[1], 1.0) && near(t.along[1], 1.0) && near(t.size[0], 1.6) && near(t.height, 0.85));
    assert_eq!(t.target.map(|g| g.lux), Some(500.0));
    // All of it is part of what the result depends on.
    assert_ne!(s.key(), plain.key());
    let mut moved = s.clone();
    moved.tasks[0].height = 0.9;
    assert_ne!(moved.key(), s.key());
    let mut other = s.clone();
    other.solids[0].reflectance = 0.4;
    assert_ne!(other.key(), s.key());
}

#[test]
fn the_kinds_of_scenes_have_keys_units_and_their_way_to_write_a_value() {
    for kind in Kind::ALL {
        assert_eq!(Kind::from_key(kind.key()), Some(kind));
        assert_eq!(Kind::from_key(&format!(" {} ", kind.key().to_uppercase())), Some(kind));
    }
    assert!(Kind::from_key("night").is_none() && Kind::default() == Kind::Normal);
    assert_eq!(Kind::ALL.map(Kind::unit), ["lx", "lx", "%", "lx", "lx", "%", "h"]);
    assert_eq!(Kind::ALL.map(|k| k.written(2.449)), ["2", "2.4", "2.4", "2", "2", "2", "2"]);
    assert_eq!(Kind::ALL.map(|k| k.written(0.42)), ["0", "0.42", "0.4", "0", "0", "0", "0"]);
    assert_eq!(Kind::ALL.map(|k| k.written(512.4)), ["512", "512", "512", "512", "512", "512", "512"]);
}

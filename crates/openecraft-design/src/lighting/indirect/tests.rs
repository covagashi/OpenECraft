use super::*;
use crate::lighting::grid::grid;
use crate::lighting::RoomLighting;
use crate::parts::{Photometry, Shared};

const NOBODY: &(dyn Fn() -> bool + Sync) = &|| false;
const UP: V3 = [0.0, 0.0, 1.0];

/// A room of `w` × `d` m, `h` m high, every surface of the reflectance given.
fn room(w: f64, d: f64, h: f64, reflectance: f64) -> Scene {
    let mut scene = Scene::new("R", vec![[0.0, 0.0], [w, 0.0], [w, d], [0.0, d]], h, &RoomLighting::default());
    scene.reflectances = [reflectance; 3];
    scene
}

fn light(at: V3, p: Photometry) -> Light {
    Light { item: 1, at, c0: [1.0, 0.0], size: [0.0; 2], round: false, light: Shared::new(p), estimated: false, power: 10.0 }
}

fn close(got: f64, want: f64, share: f64) -> bool {
    (got - want).abs() <= share * want.abs()
}

/// The flux on all patches, lm.
fn landed(r: &Radiosity) -> f64 {
    r.patches.iter().zip(&r.received).map(|(p, e)| p.area * e).sum()
}

fn solved(scene: &Scene, limit: f64) -> Radiosity {
    let mut r = Radiosity::new(scene);
    assert!(r.prepare(scene, NOBODY) && r.shoot(limit, NOBODY));
    r
}

#[test]
fn a_rectangle_is_seen_as_its_closed_forms_say() {
    let (a, b, c) = (1.5f64, 0.8f64, 0.6f64);
    // Parallel, the point under a corner, at the distance c.
    let over = [[0.0, 0.0, c], [a, 0.0, c], [a, b, c], [0.0, b, c]];
    let (ra, rb) = (a.hypot(c), b.hypot(c));
    let want = (a / ra * (b / ra).atan() + b / rb * (a / rb).atan()) / (2.0 * PI);
    assert!(close(factor([0.0; 3], UP, &over), want, 1e-12), "{}", factor([0.0; 3], UP, &over));
    // The order of the corners does not matter.
    assert!(close(factor([0.0; 3], UP, &[over[3], over[2], over[1], over[0]]), want, 1e-12));
    // Upright, a lower corner at the distance c before the point, a high and b wide.
    let upright = [[c, 0.0, 0.0], [c, b, 0.0], [c, b, a], [c, 0.0, a]];
    let want = ((b / c).atan() - c / ra * (b / ra).atan()) / (2.0 * PI);
    assert!(close(factor([0.0; 3], UP, &upright), want, 1e-12));
    // What reaches below the point's own plane is cut off.
    let through = [[c, 0.0, -a], [c, b, -a], [c, b, a], [c, 0.0, a]];
    assert!(close(factor([0.0; 3], UP, &through), want, 1e-12));
    // Nothing from below, nothing of a rectangle seen end on.
    assert_eq!(factor([0.0; 3], UP, &over.map(|q| [q[0], q[1], -c])), 0.0);
    assert_eq!(factor([0.0; 3], UP, &[[1.0, 0.0, 0.0], [2.0, 0.0, 0.0], [2.0, 1.0, 0.0], [1.0, 1.0, 0.0]]), 0.0);
    // A plane without end fills the half of the sky it stands in.
    let sky = [[-1e6, -1e6, 1.0], [1e6, -1e6, 1.0], [1e6, 1e6, 1.0], [-1e6, 1e6, 1.0]];
    assert!(close(factor([0.0; 3], UP, &sky), 1.0, 1e-5));
}

#[test]
fn a_room_is_cut_into_patches_that_face_inwards() {
    let scene = room(4.0, 3.0, 2.8, 0.5);
    let all = patches(&scene);
    let area = |s: Surface| all.iter().filter(|p| p.surface == s).map(|p| p.area).sum::<f64>();
    assert!(close(area(Surface::Floor), 12.0, 1e-9) && close(area(Surface::Ceiling), 12.0, 1e-9) && close(area(Surface::Wall), 14.0 * 2.8, 1e-9));
    for p in &all {
        let q = [0, 1, 2].map(|k| p.centre[k] + 0.05 * p.normal[k]);
        assert!(q[0] > 0.0 && q[0] < 4.0 && q[1] > 0.0 && q[1] < 3.0 && q[2] > 0.0 && q[2] < 2.8, "{p:?}");
        assert!(close(len(p.normal), 1.0, 1e-12) && p.reflectance == 0.5);
        // About half a metre at most, and no patch of a wall crosses the working plane.
        assert!(p.area <= 0.5 * 0.5 + 1e-9);
        let heights = p.corners.map(|c| c[2]);
        assert!(heights.iter().all(|h| *h <= 0.75 + 1e-9) || heights.iter().all(|h| *h >= 0.75 - 1e-9));
    }
    // The same room wound the other way faces inwards too.
    let mut other = scene.clone();
    other.outline.reverse();
    assert!(patches(&other).iter().all(|p| p.surface != Surface::Wall || (p.centre[0] + 0.05 * p.normal[0] > 0.0 && p.centre[0] + 0.05 * p.normal[0] < 4.0)));
    // A hall keeps to the limit with larger patches; no room, no patches.
    let hall = patches(&room(50.0, 40.0, 6.0, 0.5));
    assert!(hall.len() <= MAX_PATCHES && hall.len() > MAX_PATCHES / 2, "{}", hall.len());
    assert!(patches(&Scene::new("R", Vec::new(), 2.8, &RoomLighting::default())).is_empty());
    // A mirror would never end: the reflectance stays below 1.
    assert!(patches(&room(4.0, 3.0, 2.8, 1.0)).iter().all(|p| p.reflectance < 1.0));
}

#[test]
fn an_inner_wall_shines_from_both_sides_and_takes_its_floor() {
    let mut scene = room(6.0, 4.0, 2.8, 0.5);
    let plain = patches(&scene);
    scene.blockers.push([[2.9, 0.0], [3.1, 0.0], [3.1, 3.0], [2.9, 3.0]]);
    let all = patches(&scene);
    let faces: Vec<&Patch> = all.iter().filter(|p| p.surface == Surface::Wall && p.centre[0] > 2.8 && p.centre[0] < 3.2 && p.centre[1] > 0.1 && p.centre[1] < 2.9).collect();
    assert!(faces.iter().any(|p| p.normal[0] < -0.9 && close(p.centre[0], 2.9, 1e-9)));
    assert!(faces.iter().any(|p| p.normal[0] > 0.9 && close(p.centre[0], 3.1, 1e-9)));
    assert!(faces.iter().all(|p| p.normal[0].abs() > 0.9));
    // No floor and no ceiling inside the wall.
    let count = |all: &[Patch]| all.iter().filter(|p| p.surface == Surface::Floor).count();
    assert!(all.iter().filter(|p| p.surface != Surface::Wall).all(|p| !inside(&scene.blockers[0], [p.centre[0], p.centre[1]])));
    assert!(count(&all) <= count(&plain));
}

#[test]
fn a_point_in_a_closed_room_sees_nothing_but_the_room() {
    let scene = room(4.0, 3.0, 2.8, 0.5);
    let all = patches(&scene);
    for p in [[2.0, 1.5, 0.75], [0.3, 0.2, 0.75], [3.9, 2.9, 2.0], [1.0, 2.0, 0.0]] {
        let whole: f64 = all.iter().map(|patch| seen(p, UP, patch)).sum();
        assert!(close(whole, 1.0, 0.005), "{p:?}: {whole}");
    }
    // From behind a patch nothing is seen of it.
    let ceiling = all.iter().find(|p| p.surface == Surface::Ceiling).unwrap();
    assert_eq!(seen([ceiling.centre[0], ceiling.centre[1], 3.5], [0.0, 0.0, -1.0], ceiling), 0.0);
}

#[test]
fn the_luminous_flux_of_a_luminaire_lands_on_the_patches() {
    let mut scene = room(4.0, 3.0, 2.8, 0.5);
    for (at, p, flux) in [
        ([2.0, 1.5, 2.7], Photometry::diffuse(2000.0), 2000.0),
        // A narrow beam in a corner, a luminaire that shines up and down.
        ([0.4, 0.3, 2.7], Photometry::beam(900.0, 40.0), 900.0),
        ([2.0, 1.5, 1.4], Photometry::even(3000.0), 3000.0),
        // Flat on the ceiling: what it sends up stays on the ceiling above it.
        ([2.0, 1.5, 2.8], Photometry::even(3000.0), 3000.0),
    ] {
        scene.lights = vec![light(at, p)];
        let r = Radiosity::new(&scene);
        assert!(close(landed(&r), flux, 1e-6), "{at:?}: {}", landed(&r));
        assert!(r.received.iter().all(|e| *e >= 0.0 && e.is_finite()));
    }
    let r = Radiosity::new(&scene);
    let on = |s: Surface| r.patches.iter().zip(&r.received).filter(|(p, _)| p.surface == s).map(|(p, e)| p.area * e).sum::<f64>();
    assert!(close(on(Surface::Ceiling), 1500.0, 1e-6), "{}", on(Surface::Ceiling));
    // Under a downlight the floor is brightest below it.
    scene.lights = vec![light([1.0, 1.0, 2.7], Photometry::beam(1000.0, 4.0))];
    let r = Radiosity::new(&scene);
    let brightest = (0..r.patches.len()).max_by(|a, b| r.received[*a].total_cmp(&r.received[*b])).unwrap();
    let p = &r.patches[brightest];
    assert!(p.surface == Surface::Floor && (p.centre[0] - 1.0).abs() < 0.3 && (p.centre[1] - 1.0).abs() < 0.3, "{p:?}");
}

#[test]
fn no_light_is_lost_or_made_and_the_average_is_the_closed_form() {
    // Every surface reflects ρ: the flux Φ becomes Φ / (1 − ρ) on the surfaces A, of
    // which Φ · ρ / (1 − ρ) is reflected light.
    for (reflectance, at, p) in [(0.5, [2.0, 1.5, 2.7], Photometry::diffuse(2000.0)), (0.8, [0.5, 0.5, 1.4], Photometry::even(2000.0)), (0.2, [3.0, 2.0, 2.7], Photometry::beam(2000.0, 8.0))] {
        let mut scene = room(4.0, 3.0, 2.8, reflectance);
        scene.lights = vec![light(at, p)];
        let area = 2.0 * 12.0 + 14.0 * 2.8;
        let all = 2000.0 / (1.0 - reflectance);
        let mut r = Radiosity::new(&scene);
        // Before the first shot: the reflected light is all spread evenly.
        assert!(close(r.left(), 1.0, 1e-12) && close(r.ambient(), 2000.0 * reflectance / (area * (1.0 - reflectance)), 1e-6));
        assert!(!r.shoot(0.5, NOBODY), "no shot before the patches know each other");
        assert!(r.prepare(&scene, NOBODY));
        // Round by round less is left, and what landed and what is to come stay Φ / (1 − ρ).
        for limit in [0.5, 0.1, 0.01, 1e-6] {
            assert!(r.shoot(limit, NOBODY));
            assert!(r.left() <= limit);
            assert!(close(landed(&r) + r.ambient() * area, all, 1e-5), "{reflectance} {limit}: {}", landed(&r) + r.ambient() * area);
        }
        assert!(close(landed(&r), all, 1e-5));
        let mean = [Surface::Ceiling, Surface::Wall, Surface::Floor].map(|s| r.average(s));
        let weighed = (mean[0] * 12.0 + mean[1] * 14.0 * 2.8 + mean[2] * 12.0) / area;
        assert!(close(weighed, all / area, 1e-5));
    }
}

#[test]
fn a_room_lit_evenly_reflects_evenly() {
    // A cube with a luminaire in its middle that shines the same every way: on the
    // working plane the reflected light is near its mean of the whole room.
    let mut scene = room(4.0, 4.0, 4.0, 0.5);
    scene.plane = 1.0;
    scene.wall_zone = 0.5;
    scene.lights = vec![light([2.0, 2.0, 2.0], Photometry::even(6000.0))];
    let r = solved(&scene, 1e-4);
    let mean = 6000.0 * 0.5 / (96.0 * 0.5);
    let g = grid(&scene);
    let values = r.at_points(&scene, &g, NOBODY);
    for i in g.points() {
        assert!(close(values[i], mean, 0.15), "{:?}: {} of {mean}", g.point(i), values[i]);
    }
    // Two ways to the reflected light on the floor agree: what its patches received
    // less the light of the luminaire, and what the points on it see of the room.
    let before = Radiosity::new(&scene);
    let floor = |r: &Radiosity| r.patches.iter().zip(&r.received).filter(|(p, _)| p.surface == Surface::Floor).map(|(p, e)| p.area * e).sum::<f64>() / 16.0;
    let mut on_floor = scene.clone();
    (on_floor.plane, on_floor.wall_zone, on_floor.spacing) = (0.0, 0.0, 0.25);
    let g = grid(&on_floor);
    let values = r.at_points(&on_floor, &g, NOBODY);
    let average = g.points().iter().map(|&i| values[i]).sum::<f64>() / g.points().len() as f64;
    assert!(close(average, floor(&r) - floor(&before), 0.02), "{average} of {}", floor(&r) - floor(&before));
    // Seen from the middle of the floor, a room of one brightness gives that brightness.
    let mut even = r.clone();
    even.shot.iter_mut().for_each(|b| *b = 100.0);
    even.unshot.iter_mut().for_each(|b| *b = 0.0);
    scene.plane = 0.0;
    let floor = even.at_points(&scene, &grid(&scene), NOBODY);
    assert!(grid(&scene).points().iter().all(|&i| close(floor[i], 100.0, 0.01)));
    // And so it does to eyes anywhere in it, whichever way they look.
    let ways = [[1.0, 0.0, 0.0], [0.0, -1.0, 0.0], [0.6, 0.8, 0.0], [0.0, 0.0, 1.0], [0.0, 0.6, -0.8]];
    for p in [[2.0, 2.0, 1.2], [0.5, 3.4, 1.7], [3.0, 1.0, 3.5]] {
        let seen = even.facing(&scene, p, &ways);
        assert!(seen.len() == 5 && seen.iter().all(|e| close(*e, 100.0, 0.01)), "{p:?}: {seen:?}");
    }
    // Up is what a point of a plane gets there.
    let at = [1.3, 2.2, 1.0];
    assert!(close(r.facing(&scene, at, &[UP])[0], r.at(&scene, &[at], NOBODY)[0], 1e-9));
    assert!(r.facing(&scene, at, &[]).is_empty());
}

#[test]
fn a_wall_keeps_the_reflected_light_on_its_side() {
    // A wall across the whole room: the half without luminaire stays dark.
    let mut scene = room(8.0, 4.0, 2.8, 0.6);
    scene.wall_zone = 0.3;
    scene.lights = vec![light([2.0, 2.0, 2.7], Photometry::diffuse(4000.0))];
    scene.blockers.push([[3.95, 0.0], [4.05, 0.0], [4.05, 4.0], [3.95, 4.0]]);
    let g = grid(&scene);
    let side = |values: &[f64], left: bool| {
        let of: Vec<f64> = g.points().into_iter().filter(|&i| (g.point(i)[0] < 4.0) == left).map(|i| values[i]).collect();
        of.iter().sum::<f64>() / of.len() as f64
    };
    let closed = solved(&scene, 1e-4);
    let values = closed.at_points(&scene, &g, NOBODY);
    assert!(side(&values, true) > 20.0 && side(&values, false) < 0.01 * side(&values, true), "{} {}", side(&values, true), side(&values, false));
    // With a door in it some light gets through, less than stays.
    scene.blockers[0] = [[3.95, 0.0], [4.05, 0.0], [4.05, 3.0], [3.95, 3.0]];
    let door = solved(&scene, 1e-4);
    let values = door.at_points(&scene, &g, NOBODY);
    assert!(side(&values, false) > 0.02 * side(&values, true) && side(&values, false) < 0.5 * side(&values, true), "{} {}", side(&values, true), side(&values, false));
    // An L-shaped room: its far leg gets reflected light around the corner.
    let mut bent = Scene::new("L", vec![[0.0, 0.0], [6.0, 0.0], [6.0, 2.0], [2.0, 2.0], [2.0, 6.0], [0.0, 6.0]], 2.8, &RoomLighting::default());
    bent.lights = vec![light([5.0, 1.0, 2.7], Photometry::diffuse(4000.0))];
    let r = solved(&bent, 1e-4);
    assert!(!r.open);
    let g = grid(&bent);
    let values = r.at_points(&bent, &g, NOBODY);
    let far = g.points().into_iter().filter(|&i| g.point(i)[1] > 4.0).map(|i| values[i]).fold(f64::INFINITY, f64::min);
    let near = g.points().into_iter().filter(|&i| g.point(i)[0] > 4.0).map(|i| values[i]).fold(0.0, f64::max);
    assert!(far > 0.0 && far < 0.3 * near, "{far} {near}");
}

#[test]
fn the_work_stops_when_it_is_cancelled() {
    let mut scene = room(4.0, 3.0, 2.8, 0.5);
    scene.lights = vec![light([2.0, 1.5, 2.7], Photometry::diffuse(2000.0))];
    let mut r = Radiosity::new(&scene);
    assert!(!r.prepare(&scene, &|| true));
    assert!(r.rows.is_empty());
    assert!(r.prepare(&scene, NOBODY));
    assert!(!r.shoot(1e-6, &|| true));
    assert!(close(r.left(), 1.0, 1e-12));
    // Cancelled in the middle of a round: it stops there, with less left than before.
    let asked = std::sync::atomic::AtomicUsize::new(0);
    assert!(!r.shoot(1e-9, &|| asked.fetch_add(1, std::sync::atomic::Ordering::Relaxed) >= 3));
    assert!(r.left() < 1.0 && r.left() > 1e-9);
    // No luminaire, or nothing that reflects: nothing to do.
    scene.reflectances = [0.0; 3];
    let mut dark = Radiosity::new(&scene);
    assert!(dark.left() == 0.0 && dark.prepare(&scene, &|| true) && dark.shoot(0.0, &|| true) && dark.ambient() == 0.0);
    assert!(dark.at_points(&scene, &grid(&scene), NOBODY).iter().all(|e| *e == 0.0));
}

#[test]
fn the_same_room_gives_the_same_numbers() {
    let mut scene = room(5.0, 4.0, 2.8, 0.5);
    scene.reflectances = [0.7, 0.5, 0.2];
    scene.lights = vec![light([1.5, 2.0, 2.7], Photometry::diffuse(2000.0)), light([3.5, 2.0, 2.7], Photometry::beam(1500.0, 3.0))];
    scene.blockers.push([[2.45, 0.0], [2.55, 0.0], [2.55, 1.5], [2.45, 1.5]]);
    let g = grid(&scene);
    let (a, b) = (solved(&scene, 0.002), solved(&scene, 0.002));
    assert_eq!(a.received, b.received);
    assert_eq!(a.at_points(&scene, &g, NOBODY), b.at_points(&scene, &g, NOBODY));
}

/// How long rooms of 20, 200 and 2,000 m² take: `cargo test --release -p openecraft-design
/// lighting::indirect::tests::how_long -- --ignored --nocapture`.
#[test]
#[ignore]
fn how_long_rooms_take() {
    for (w, d, h, lights) in [(5.0, 4.0, 2.8, 2), (20.0, 10.0, 3.0, 6), (50.0, 40.0, 6.0, 20)] {
        let mut scene = room(w, d, h, 0.5);
        scene.reflectances = [0.7, 0.5, 0.2];
        for i in 0..lights * lights / 2 {
            let (col, row) = (i % lights, i / lights);
            scene.lights.push(light([w * (col as f64 + 0.5) / lights as f64, d * (row as f64 + 0.5) / (lights as f64 / 2.0), h - 0.1], Photometry::diffuse(4000.0)));
        }
        for (name, blocked) in [("open", false), ("with inner walls", true)] {
            if blocked {
                scene.blockers = (1..6).map(|k| [[w * k as f64 / 6.0, 0.0], [w * k as f64 / 6.0 + 0.1, 0.0], [w * k as f64 / 6.0 + 0.1, d * 0.7], [w * k as f64 / 6.0, d * 0.7]]).collect();
            }
            let start = std::time::Instant::now();
            let mut partials = Vec::new();
            let c = crate::lighting::result::calculate_with(&scene, NOBODY, &mut |p| partials.push((start.elapsed(), p.average))).unwrap();
            println!("{} m² {name}: {} patches, {} points, {} luminaires, {:?}; partial results {partials:?}, average {:.1} lx", w * d, patches(&scene).len(), c.grid.points().len(), scene.lights.len(), start.elapsed(), c.average);
        }
    }
}

#[test]
fn furniture_is_cut_into_patches_that_face_outwards() {
    use crate::lighting::scene::Solid;
    let mut scene = room(4.0, 3.0, 2.8, 0.5);
    let plain = patches(&scene);
    scene.solids.push(Solid::over([[1.0, 1.0], [2.5, 1.0], [2.5, 2.0], [1.0, 2.0]], 0.0, 0.75, 0.3));
    let all = patches(&scene);
    let of: Vec<&Patch> = all.iter().filter(|p| p.surface == Surface::Furniture).collect();
    let area = |up: f64| of.iter().filter(|p| p.normal[2] == up).map(|p| p.area).sum::<f64>();
    assert!(close(area(1.0), 1.5, 1e-9) && area(-1.0) == 0.0 && close(area(0.0), 5.0 * 0.75, 1e-9), "{} {}", area(1.0), area(0.0));
    for p in &of {
        // A step along the normal leaves the box.
        let q = [0, 1, 2].map(|k| p.centre[k] + 0.05 * p.normal[k]);
        assert!(!(q[0] > 1.0 && q[0] < 2.5 && q[1] > 1.0 && q[1] < 2.0 && q[2] < 0.75), "{p:?}");
        assert!(p.reflectance == 0.3 && close(len(p.normal), 1.0, 1e-12));
    }
    let floor = |all: &[Patch]| all.iter().filter(|p| p.surface == Surface::Floor).map(|p| p.area).sum::<f64>();
    // The floor under it is gone, patch by patch: about its 1.5 m².
    assert!(floor(&all) < floor(&plain) - 1.0 && floor(&all) > floor(&plain) - 2.5, "{} {}", floor(&all), floor(&plain));
    assert!(all.iter().filter(|p| p.surface == Surface::Ceiling).count() == plain.iter().filter(|p| p.surface == Surface::Ceiling).count());
    // A shelf has an underside; a cabinet up to the ceiling has no top and takes its ceiling.
    scene.solids[0] = Solid::over([[1.0, 1.0], [2.5, 1.0], [2.5, 2.0], [1.0, 2.0]], 1.5, 2.8, 0.3);
    let all = patches(&scene);
    let of: Vec<&Patch> = all.iter().filter(|p| p.surface == Surface::Furniture).collect();
    assert!(of.iter().any(|p| p.normal[2] == -1.0 && close(p.centre[2], 1.5, 1e-9)) && of.iter().all(|p| p.normal[2] != 1.0));
    assert!(close(floor(&all), floor(&plain), 1e-9) && all.iter().filter(|p| p.surface == Surface::Ceiling).count() < plain.iter().filter(|p| p.surface == Surface::Ceiling).count());
}

#[test]
fn no_light_is_lost_or_made_in_a_room_with_a_box() {
    use crate::lighting::scene::Solid;
    // Everything reflects ρ: whatever stands in the room, the flux Φ becomes Φ / (1 − ρ)
    // on its surfaces.
    let reflectance = 0.5;
    let mut scene = room(4.0, 3.0, 2.8, reflectance);
    scene.lights = vec![light([2.0, 1.5, 2.7], Photometry::diffuse(2000.0))];
    scene.solids.push(Solid::over([[0.6, 0.5], [2.2, 0.5], [2.2, 1.3], [0.6, 1.3]], 0.0, 0.75, reflectance));
    // A box hangs under the luminaire, turned.
    scene.solids.push(Solid::at([2.0, 1.5], [0.6, 0.8], [0.8, 0.4], 1.2, 2.0, reflectance));
    let r = solved(&scene, 1e-6);
    assert!(close(landed(&r), 2000.0 / (1.0 - reflectance), 1e-4), "{}", landed(&r));
    // The top of the desk is lit; the floor under the hanging box gets reflected light
    // only, much less than the floor beside it.
    let mean = |pick: &dyn Fn(&Patch) -> bool| {
        let of: Vec<(&Patch, &f64)> = r.patches.iter().zip(&r.received).filter(|(p, _)| pick(p)).collect();
        of.iter().map(|(p, e)| p.area * **e).sum::<f64>() / of.iter().map(|(p, _)| p.area).sum::<f64>()
    };
    let top = mean(&|p| p.surface == Surface::Furniture && p.normal[2] == 1.0 && close(p.centre[2], 0.75, 1e-9));
    let under = mean(&|p| p.surface == Surface::Floor && scene.solids[1].covers([p.centre[0], p.centre[1]]));
    let beside = mean(&|p| p.surface == Surface::Floor && !scene.solids[1].covers([p.centre[0], p.centre[1]]));
    assert!(top > 0.5 * beside && under > 0.0 && under < 0.6 * beside, "{top} {beside} {under}");
    // The same room gives the same numbers again.
    assert_eq!(solved(&scene, 1e-6).received, r.received);
}

/// How long a room of 200 m² with 50 desks takes: `cargo test --release -p openecraft-design
/// lighting::indirect::tests::how_long_a_furnished -- --ignored --nocapture`.
#[test]
#[ignore]
fn how_long_a_furnished_room_takes() {
    use crate::lighting::scene::{Solid, Task};
    let (w, d, h) = (20.0, 10.0, 3.0);
    let mut scene = room(w, d, h, 0.5);
    scene.reflectances = [0.7, 0.5, 0.2];
    for i in 0..18 {
        scene.lights.push(light([w * ((i % 6) as f64 + 0.5) / 6.0, d * ((i / 6) as f64 + 0.5) / 3.0, h - 0.1], Photometry::diffuse(4000.0)));
    }
    for boxes in [0usize, 50] {
        scene.solids = (0..boxes).map(|i| Solid::at([1.5 + 1.9 * (i % 10) as f64, 1.0 + 2.0 * (i / 10) as f64], [1.0, 0.0], [1.6, 0.8], 0.0, 0.75, 0.5)).collect();
        scene.tasks = scene.solids.iter().enumerate().map(|(i, s)| Task { id: i as u64 + 1, name: String::new(), centre: [s.origin[0] + 0.8, s.origin[1] + 0.4], along: [1.0, 0.0], size: [1.6, 0.8], height: 0.75, target: None }).collect();
        // Points of light are not rated for glare; panels of 0.6 m are, at the assumed seats.
        for size in [0.0, 0.6] {
            scene.lights.iter_mut().for_each(|l| l.size = [size; 2]);
            let start = std::time::Instant::now();
            let mut partials = Vec::new();
            let c = crate::lighting::result::calculate_with(&scene, NOBODY, &mut |p| partials.push((start.elapsed(), p.average))).unwrap();
            let glare = c.glare.as_ref().map(|g| (g.seats.len(), g.ugr(), g.unrated));
            println!("{} m² with {boxes} desks, luminaires of {size} m: {} patches, {} points, {} task areas, {:?}; glare {glare:?}; partial results {partials:?}, average {:.1} lx", w * d, patches(&scene).len(), c.grid.points().len(), c.tasks.len(), start.elapsed(), c.average);
        }
    }
}

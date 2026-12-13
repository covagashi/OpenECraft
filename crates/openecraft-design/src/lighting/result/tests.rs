use super::*;
use crate::lighting::scene::Light;
use crate::lighting::RoomLighting;
use crate::parts::{Photometry, Shared};

/// A room of 4 × 3 m, 2.8 m high, with the values a room starts with.
fn room() -> Scene {
    Scene::new("R", vec![[0.0, 0.0], [4.0, 0.0], [4.0, 3.0], [0.0, 3.0]], 2.8, &RoomLighting::default())
}

fn light(at: [f64; 2], flux: f32, power: f64) -> Light {
    Light { item: 1, at: [at[0], at[1], 2.7], c0: [1.0, 0.0], size: [0.0; 2], round: false, light: Shared::new(Photometry::diffuse(flux)), estimated: false, power }
}

#[test]
fn the_surfaces_of_the_room_get_the_flux_and_what_they_reflect() {
    let mut scene = room();
    scene.lights.push(light([2.0, 1.5], 2000.0, 18.0));
    // Every surface reflects half: the flux Φ becomes Φ / (1 − ρ) = 2 Φ on the surfaces.
    scene.reflectances = [0.5; 3];
    scene.maintenance = 1.0;
    let c = calculate(&scene);
    let on_surfaces = c.surfaces[0] * 12.0 + c.surfaces[1] * 14.0 * 2.8 + c.surfaces[2] * 12.0;
    assert!((on_surfaces - 4000.0).abs() < 1.0, "{on_surfaces}");
    // The luminaire shines down: the floor is the brightest, the ceiling has reflected light only.
    assert!(c.surfaces[2] > c.surfaces[1] && c.surfaces[1] > c.surfaces[0] && c.surfaces[0] > 0.0, "{:?}", c.surfaces);
    // The reflected light on the working plane is near its mean of the room, Φ / A.
    let mean = 2000.0 / (2.0 * 12.0 + 14.0 * 2.8);
    assert!(c.reflected > 0.6 * mean && c.reflected < 1.4 * mean, "{} of {mean}", c.reflected);
    // Piece by piece the surfaces carry the same light: the ceiling, the floor, the walls.
    assert_eq!(c.patches.len(), crate::lighting::indirect::patches(&scene).len());
    let area = |p: &Lit| {
        let side = |a: usize, b: usize| (0..3).map(|k| f64::from(p.corners[b][k] - p.corners[a][k]).powi(2)).sum::<f64>().sqrt();
        side(0, 1) * side(0, 3)
    };
    let on = |facing: fn(&Lit) -> bool| {
        let of: Vec<&Lit> = c.patches.iter().filter(|p| facing(p)).collect();
        of.iter().map(|p| area(p) * f64::from(p.lux)).sum::<f64>() / of.iter().map(|p| area(p)).sum::<f64>()
    };
    assert!((on(|p| p.normal[2] < -0.5) - c.surfaces[0]).abs() < 0.01 * c.surfaces[0]);
    assert!((on(|p| p.normal[2].abs() < 0.5) - c.surfaces[1]).abs() < 0.01 * c.surfaces[1]);
    assert!((on(|p| p.normal[2] > 0.5) - c.surfaces[2]).abs() < 0.01 * c.surfaces[2]);
    // Black surfaces give nothing back.
    scene.reflectances = [0.0; 3];
    let dark = calculate(&scene);
    assert!(dark.reflected == 0.0 && dark.surfaces[0] == 0.0 && (dark.surfaces[2] * 12.0 + dark.surfaces[1] * 39.2 - 2000.0).abs() < 1.0);
}

#[test]
fn the_result_is_given_out_round_by_round() {
    let mut scene = room();
    scene.lights = vec![light([1.0, 1.5], 2000.0, 18.0), light([3.0, 1.5], 2000.0, 18.0)];
    let mut partials = Vec::new();
    let done = calculate_with(&scene, &|| false, &mut |c| partials.push(c)).unwrap();
    assert_eq!(done, calculate(&scene));
    // One before each round; the first has the reflected light spread evenly.
    assert_eq!(partials.len(), ROUNDS.len());
    let first = &partials[0];
    let spread: Vec<f64> = first.grid.points().iter().map(|&i| f64::from(first.values[i])).collect();
    assert!(first.reflected > 0.0 && first.minimum < done.minimum + first.reflected);
    assert!(spread.iter().all(|v| *v >= first.reflected - 1e-3));
    // Every one is near the end, the later ones nearer.
    let off = |c: &Calculation| (c.average - done.average).abs() / done.average;
    assert!(off(first) < 0.2 && off(&partials[2]) < 0.02 && off(&partials[2]) <= off(first), "{} {} {}", off(first), off(&partials[1]), off(&partials[2]));
    assert!(partials.iter().all(|c| c.grid == done.grid && c.flux == done.flux && c.lights == 2));
    // Cancelled at the first question, or after some: no result, and the partial ones end.
    assert!(calculate_with(&scene, &|| true, &mut |_| panic!("a partial result of a cancelled calculation")).is_none());
    let asked = std::sync::atomic::AtomicUsize::new(0);
    let mut seen = 0;
    assert!(calculate_with(&scene, &|| asked.fetch_add(1, std::sync::atomic::Ordering::Relaxed) > 400, &mut |_| seen += 1).is_none());
    assert!(seen < ROUNDS.len());
    // A room without light has nothing to refine.
    scene.lights.clear();
    assert!(calculate_with(&scene, &|| false, &mut |_| panic!("nothing to refine")).is_some());
}

#[test]
fn a_room_is_summed_up_from_its_points() {
    let mut scene = room();
    scene.lights = vec![light([1.0, 1.5], 2000.0, 18.0), light([3.0, 1.5], 2000.0, 18.0)];
    let c = calculate(&scene);
    assert_eq!((c.lights, c.dark, c.estimated), (2, 0, false));
    assert_eq!(c.values.len(), c.grid.inside.len());
    let on_plane: Vec<f64> = c.grid.points().iter().map(|&i| f64::from(c.values[i])).collect();
    assert_eq!(on_plane.len(), 35);
    let average = on_plane.iter().sum::<f64>() / 35.0;
    assert!((c.average - average).abs() < 1e-3);
    assert!((c.minimum - on_plane.iter().copied().fold(f64::INFINITY, f64::min)).abs() < 1e-3);
    assert!((c.maximum - on_plane.iter().copied().fold(0.0, f64::max)).abs() < 1e-3);
    assert!(c.minimum < c.average && c.average < c.maximum);
    assert!((c.uniformity - c.minimum / c.average).abs() < 1e-12);
    // Every point has reflected light, less than it has in all.
    assert!(c.reflected > 0.0 && c.minimum > c.reflected * 0.5 && c.average > c.reflected);
    assert!(c.direct_share() > 0.5 && c.direct_share() < 1.0);
    // 4000 lm in 12 m² could give 333 lx at best; 8 of 10 lm are maintained.
    assert!(c.average > 100.0 && c.average < 0.8 * 4000.0 / 12.0, "{}", c.average);
    assert!((c.flux - 4000.0).abs() < 1.0 && c.power == 36.0 && (c.area - 12.0).abs() < 1e-9);
    assert!((c.power_density() - 3.0).abs() < 1e-9);
    // Mirrored luminaires: mirrored light.
    for i in 0..c.values.len() {
        let mirror = (i / c.grid.nx) * c.grid.nx + (c.grid.nx - 1 - i % c.grid.nx);
        assert!((c.values[i] - c.values[mirror]).abs() < 1e-3, "{i}");
    }
}

#[test]
fn the_maintenance_factor_scales_everything() {
    let mut scene = room();
    scene.lights.push(light([2.0, 1.5], 2000.0, 18.0));
    let kept = calculate(&scene);
    scene.maintenance = 1.0;
    let new = calculate(&scene);
    assert!((kept.average - 0.8 * new.average).abs() < 1e-4);
    assert!((kept.minimum - 0.8 * new.minimum).abs() < 1e-4);
    assert!((kept.uniformity - new.uniformity).abs() < 1e-9);
    // Dark surfaces: only the direct light is left.
    scene.reflectances = [0.0; 3];
    let dark = calculate(&scene);
    assert!(dark.reflected == 0.0 && dark.average < new.average && dark.direct_share() == 1.0);
}

#[test]
fn a_result_is_held_against_what_the_room_asks_for() {
    let mut scene = room();
    scene.lights = vec![light([1.0, 0.9], 2000.0, 18.0), light([3.0, 0.9], 2000.0, 18.0), light([1.0, 2.1], 2000.0, 18.0), light([3.0, 2.1], 2000.0, 18.0)];
    let c = calculate(&scene);
    let target = |lux: f32, uniformity: f32| Target { lux, uniformity, ugr: 0.0 };
    assert!(c.meets(&target(c.average as f32 - 1.0, c.uniformity as f32 - 0.01)));
    assert!(!c.meets(&target(c.average as f32 + 1.0, 0.1)));
    assert!(!c.meets(&target(100.0, c.uniformity as f32 + 0.01)));
}

#[test]
fn a_room_without_light_or_without_points_has_zeros() {
    let mut scene = room();
    scene.dark = 2;
    let c = calculate(&scene);
    assert_eq!((c.average, c.minimum, c.maximum, c.uniformity, c.reflected, c.lights, c.dark), (0.0, 0.0, 0.0, 0.0, 0.0, 0, 2));
    assert_eq!((c.power_density(), c.direct_share()), (0.0, 0.0));
    // The sums of no luminaires are 0 and print as such, not as "-0".
    assert!(c.flux.is_sign_positive() && c.power.is_sign_positive());
    assert_eq!((format!("{:.0}", c.flux), format!("{:.0}", c.power)), ("0".to_string(), "0".to_string()));
    // An inner wall over the whole room leaves no point.
    scene.blockers.push([[0.0, 0.0], [4.0, 0.0], [4.0, 3.0], [0.0, 3.0]]);
    scene.lights.push(light([2.0, 1.5], 2000.0, 18.0));
    scene.lights[0].estimated = true;
    let c = calculate(&scene);
    assert!(c.grid.points().is_empty() && c.estimated);
    assert_eq!((c.average, c.minimum, c.uniformity), (0.0, 0.0, 0.0));
}

#[test]
fn a_task_area_has_its_own_values_and_a_shelf_over_it_takes_its_light() {
    use crate::lighting::scene::{Solid, Task};
    use crate::lighting::Target;
    let mut scene = room();
    scene.lights.push(light([2.0, 1.5], 4000.0, 36.0));
    let desk = Solid::over([[1.2, 0.2], [2.8, 0.2], [2.8, 1.0], [1.2, 1.0]], 0.0, 0.75, 0.5);
    scene.solids.push(desk.clone());
    scene.tasks.push(Task { id: 7, name: "Desk".into(), centre: [2.0, 0.6], along: [1.0, 0.0], size: [1.6, 0.8], height: 0.75, target: Some(Target { lux: 300.0, uniformity: 0.6, ugr: 0.0 }) });
    let c = calculate(&scene);
    let t = &c.tasks[0];
    assert_eq!((c.tasks.len(), t.id, t.name.as_str(), t.height), (1, 7, "Desk", 0.75));
    assert!(t.corners.iter().zip([[1.2, 0.2], [2.8, 0.2], [2.8, 1.0], [1.2, 1.0]]).all(|(a, b)| (a[0] - b[0]).abs() < 1e-9 && (a[1] - b[1]).abs() < 1e-9), "{:?}", t.corners);
    // 1.6 m: points 0.28 m apart, six by three.
    assert_eq!(t.points, 18);
    assert!(t.minimum > 0.0 && t.minimum <= t.average && t.average <= t.maximum && (t.uniformity - t.minimum / t.average).abs() < 1e-12);
    // The desk stands at the wall: the band is cut there, and beside the desk it is
    // lit like the desk.
    let [around, even] = t.around.unwrap();
    assert!(around > 0.5 * t.average && around < 1.5 * t.average && even > 0.0 && even <= 1.0, "{around} {}", t.average);
    assert_eq!(t.around_target(), Some(200.0));
    assert_eq!(t.meets(), Some(t.average >= 300.0 && t.uniformity >= 0.6 && around >= 200.0 && even >= 0.4));
    // The values of the room's working plane do not change with the task area.
    let mut plain = scene.clone();
    plain.tasks.clear();
    let p = calculate(&plain);
    assert_eq!((p.average, p.minimum, p.tasks.len()), (c.average, c.minimum, 0));

    // A shelf between the luminaire and the desk: only reflected light is left on it.
    scene.solids.push(Solid::over([[1.0, 0.0], [3.0, 0.0], [3.0, 1.3], [1.0, 1.3]], 1.6, 1.7, 0.5));
    let shaded = calculate(&scene);
    let s = &shaded.tasks[0];
    assert!(s.average > 0.0 && s.average < 0.5 * t.average, "{} of {}", s.average, t.average);
    // Nothing asked: no verdict. A hard target: not reached.
    scene.tasks[0].target = None;
    assert_eq!(calculate(&scene).tasks[0].meets(), None);
    scene.tasks[0].target = Some(Target { lux: 5000.0, uniformity: 0.0, ugr: 0.0 });
    assert_eq!(calculate(&scene).tasks[0].meets(), Some(false));
}

#[test]
fn what_stands_through_the_working_plane_is_no_part_of_it() {
    use crate::lighting::scene::Solid;
    let mut scene = room();
    scene.wall_zone = 0.0;
    scene.lights.push(light([2.0, 1.5], 4000.0, 36.0));
    let plain = calculate(&scene);
    // A desk as high as the plane keeps its points, a cabinet through it takes them.
    scene.solids.push(Solid::over([[0.0, 0.0], [1.6, 0.0], [1.6, 0.8], [0.0, 0.8]], 0.0, 0.75, 0.5));
    let desk = calculate(&scene);
    assert_eq!(desk.grid.points().len(), plain.grid.points().len());
    scene.solids.push(Solid::over([[3.0, 2.0], [4.0, 2.0], [4.0, 3.0], [3.0, 3.0]], 0.0, 2.0, 0.5));
    let cabinet = calculate(&scene);
    let gone = plain.grid.points().len() - cabinet.grid.points().len();
    assert!(gone > 0 && (0..cabinet.grid.inside.len()).all(|i| cabinet.grid.inside[i] != scene.solids[1].covers(cabinet.grid.point(i))), "{gone}");
    assert!(cabinet.values.iter().zip(&cabinet.grid.inside).all(|(v, on)| *on || *v == 0.0));
    // Its faces are lit and shown with the surfaces of the room.
    assert!(cabinet.patches.len() > plain.patches.len());
}

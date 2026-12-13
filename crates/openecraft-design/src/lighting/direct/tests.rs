use super::*;
use crate::lighting::visibility::visible;
use crate::lighting::RoomLighting;
use crate::parts::photometry::Symmetry;
use crate::parts::{Photometry, Shared};
use std::f64::consts::PI;

/// A hall of 20 × 20 m, 4 m high.
fn hall() -> Scene {
    Scene::new("Hall", vec![[0.0, 0.0], [20.0, 0.0], [20.0, 20.0], [0.0, 20.0]], 4.0, &RoomLighting::default())
}

/// A luminaire without a size at `at`, its plane C0 along x.
fn light(at: [f64; 3], p: Photometry) -> Light {
    Light { item: 1, at, c0: [1.0, 0.0], size: [0.0; 2], round: false, light: Shared::new(p), estimated: false, power: 0.0 }
}

fn close(got: f64, want: f64, share: f64) -> bool {
    (got - want).abs() <= want.abs() * share
}

#[test]
fn a_point_source_follows_the_inverse_square_and_the_cosine() {
    let scene = hall();
    // The same 1000 lm in every direction: I = Φ / 4π.
    let l = light([10.0, 10.0, 3.0], Photometry::even(1000.0));
    let i = 1000.0 / (4.0 * PI);
    let below = illuminance(&scene, &l, [10.0, 10.0, 1.0]);
    assert!(close(below, i / 4.0, 1e-3), "{below}");
    // Twice as far: a quarter.
    assert!(close(illuminance(&scene, &l, [10.0, 10.0, -1.0]), i / 16.0, 1e-3));
    // 3 m to the side at 2 m below: E = I · h / d³.
    let d = 13f64.sqrt();
    for p in [[13.0, 10.0, 1.0], [10.0, 7.0, 1.0], [7.0, 10.0, 1.0]] {
        assert!(close(illuminance(&scene, &l, p), i * 2.0 / (d * d * d), 1e-3), "{p:?}");
    }
    // Nothing at its own height or above.
    assert_eq!(illuminance(&scene, &l, [12.0, 10.0, 3.0]), 0.0);
    assert_eq!(illuminance(&scene, &l, [12.0, 10.0, 3.5]), 0.0);
}

#[test]
fn a_matt_surface_gives_the_cosine_twice() {
    let scene = hall();
    // I(γ) = Φ / π · cos γ, so E = Φ / π · h² / d⁴.
    let l = light([10.0, 10.0, 3.0], Photometry::diffuse(2000.0));
    let i0 = 2000.0 / PI;
    for r in [0.0f64, 1.0, 2.5, 6.0] {
        let d2 = r * r + 4.0;
        let got = illuminance(&scene, &l, [10.0 + r, 10.0, 1.0]);
        assert!(close(got, i0 * 4.0 / (d2 * d2), 5e-3), "{r}: {got}");
    }
}

#[test]
fn a_near_luminaire_is_calculated_piece_by_piece() {
    let scene = hall();
    // A matt disc of radius R gives E = I₀ / (R² + h²) on its axis, not I₀ / h².
    let mut l = light([10.0, 10.0, 1.5], Photometry::diffuse(2000.0));
    (l.size, l.round) = ([0.6, 0.6], true);
    let i0 = 2000.0 / PI;
    let got = illuminance(&scene, &l, [10.0, 10.0, 1.0]);
    assert!(close(got, i0 / (0.09 + 0.25), 0.01), "{got}");
    assert!(got < 0.8 * i0 / 0.25);
    // A matt square of side a, seen from the middle at the distance h:
    // E = 4 L · b/√(b²+h²) · atan(b/√(b²+h²)) with b = a/2 and L = I₀ / a².
    l.round = false;
    let (b, h) = (0.3f64, 0.5f64);
    let k = b / b.hypot(h);
    let want = 4.0 * i0 / 0.36 * k * k.atan();
    let got = illuminance(&scene, &l, [10.0, 10.0, 1.0]);
    assert!(close(got, want, 0.01), "{got} {want}");
    // Far away it is a point again.
    let far = illuminance(&scene, &l, [10.0, 10.0, -2.5]);
    assert!(close(far, i0 / 16.0, 5e-3), "{far}");
}

#[test]
fn the_pieces_follow_the_shape_and_the_distance() {
    let mut l = light([0.0, 0.0, 3.0], Photometry::diffuse(1000.0));
    assert_eq!(pieces(&l, 0.1), vec![[0.0; 2]]);
    l.size = [1.2, 0.1];
    // From five times its length on it is one point.
    assert_eq!(pieces(&l, 6.0).len(), 1);
    // A batten is split along its length only.
    let near = pieces(&l, 1.0);
    assert_eq!(near.len(), 6);
    assert!(near.iter().all(|o| o[1] == 0.0 && o[0].abs() < 0.6));
    assert!(near.iter().map(|o| o[0]).sum::<f64>().abs() < 1e-9);
    // The pieces are limited however near the point is.
    assert_eq!(pieces(&l, 0.001).len(), 12);
    l.size = [0.6, 0.6];
    assert_eq!(pieces(&l, 1.0).len(), 9);
    l.round = true;
    let disc = pieces(&l, 1.0);
    assert_eq!(disc.len(), 24);
    assert!(disc.iter().all(|o| o[0].hypot(o[1]) < 0.3));
}

/// 100 cd towards C0, 40 towards C90, 10 towards C180 and 20 towards C270.
fn one_sided() -> Photometry {
    Photometry {
        symmetry: Symmetry::None,
        c: vec![0.0, 90.0, 180.0, 270.0],
        gamma: vec![0.0, 45.0, 90.0],
        cd: [100.0f32, 40.0, 10.0, 20.0].iter().flat_map(|v| [*v; 3]).collect(),
        lamp_flux: 1000.0,
        absolute: true,
        lamps: 1,
        ..Photometry::default()
    }
}

#[test]
fn the_plane_c0_turns_with_the_luminaire() {
    let scene = hall();
    let mut l = light([10.0, 10.0, 3.0], one_sided());
    // 2 m below and 2 m to the side: γ = 45°, d² = 8.
    let at = |l: &Light, dx: f64, dz: f64| illuminance(&scene, l, [10.0 + dx, 10.0 + dz, 1.0]) * 8.0 * 2f64.sqrt();
    // C0 along x; C90 a quarter turn counter-clockwise on the plan, towards smaller z.
    assert!(close(at(&l, 2.0, 0.0), 100.0, 1e-3));
    assert!(close(at(&l, 0.0, -2.0), 40.0, 1e-3));
    assert!(close(at(&l, -2.0, 0.0), 10.0, 1e-3));
    assert!(close(at(&l, 0.0, 2.0), 20.0, 1e-3));
    // Turned a quarter clockwise on the plan: C0 towards larger z.
    l.c0 = [0.0, 1.0];
    assert!(close(at(&l, 0.0, 2.0), 100.0, 1e-3));
    assert!(close(at(&l, 2.0, 0.0), 40.0, 1e-3));
    assert!(close(at(&l, 0.0, -2.0), 10.0, 1e-3));
    assert!(close(at(&l, -2.0, 0.0), 20.0, 1e-3));
}

#[test]
fn walls_stop_the_light() {
    let mut scene = hall();
    let l = light([5.0, 10.0, 3.0], Photometry::even(1000.0));
    let open = illuminance(&scene, &l, [9.0, 10.0, 1.0]);
    assert!(open > 0.0);
    // An inner wall across the hall at x = 7 m, from z = 5 m to z = 12 m.
    scene.blockers.push([[6.9, 5.0], [7.1, 5.0], [7.1, 12.0], [6.9, 12.0]]);
    assert_eq!(illuminance(&scene, &l, [9.0, 10.0, 1.0]), 0.0);
    assert!(!visible(&scene, [5.0, 10.0], [9.0, 10.0]));
    // On its own side and past its end the light arrives as before.
    assert!(illuminance(&scene, &l, [6.0, 12.0, 1.0]) > 0.0);
    assert!(visible(&scene, [5.0, 10.0], [9.0, 19.0]));
    // Not through it from corner to corner either.
    assert!(!visible(&scene, [6.7, 4.0], [7.3, 13.0]));
    // Around the corner of an L-shaped room.
    let mut bent = hall();
    bent.outline = vec![[0.0, 0.0], [20.0, 0.0], [20.0, 8.0], [8.0, 8.0], [8.0, 20.0], [0.0, 20.0]];
    let l = light([4.0, 18.0, 3.0], Photometry::even(1000.0));
    assert_eq!(illuminance(&bent, &l, [18.0, 4.0, 1.0]), 0.0);
    assert!(illuminance(&bent, &l, [4.0, 4.0, 1.0]) > 0.0);
    // A luminaire on a wall shines into its room.
    let on_wall = light([0.0, 10.0, 2.0], Photometry::even(1000.0));
    assert!(illuminance(&bent, &on_wall, [3.0, 10.0, 1.0]) > 0.0);
}

#[test]
fn the_light_of_every_luminaire_adds_up_at_the_points_of_the_grid() {
    let mut scene = hall();
    scene.spacing = 2.0;
    scene.wall_zone = 0.0;
    scene.lights = vec![light([5.0, 5.0, 3.0], Photometry::diffuse(2000.0)), light([15.0, 15.0, 3.0], Photometry::diffuse(2000.0))];
    let grid = crate::lighting::grid::grid(&scene);
    let all = direct(&scene, &grid);
    assert_eq!(all.len(), 100);
    for i in [0, 22, 55, 99] {
        let q = grid.point(i);
        let each: f64 = scene.lights.iter().map(|l| illuminance(&scene, l, [q[0], q[1], scene.plane])).sum();
        assert_eq!(all[i], each);
    }
    // Two equal luminaires mirrored at the middle: the same light at mirrored points.
    for i in 0..100 {
        assert!(close(all[i], all[99 - i], 1e-9), "{i}");
    }
    // The light that lands on the plane is the light the luminaires send down, less
    // what passes the walls.
    scene.spacing = 0.1;
    scene.lights.truncate(1);
    scene.lights[0].at = [10.0, 10.0, 1.75];
    let grid = crate::lighting::grid::grid(&scene);
    let landed: f64 = direct(&scene, &grid).iter().sum::<f64>() * grid.step[0] * grid.step[1];
    assert!(landed > 0.985 * 2000.0 && landed < 0.999 * 2000.0, "{landed}");
}

#[test]
fn a_box_throws_the_shadow_its_edges_say() {
    use crate::lighting::scene::Solid;
    let mut scene = hall();
    let l = light([10.0, 10.0, 3.0], Photometry::even(1000.0));
    let open = |p: [f64; 3]| illuminance(&hall(), &l, p);
    // A box of 1 m by 2 m, 1 m high, 1 m beside the point under the source.
    scene.solids.push(Solid::over([[11.0, 9.0], [12.0, 9.0], [12.0, 11.0], [11.0, 11.0]], 0.0, 1.0, 0.5));
    // The ray over its far upper edge meets the floor at 10 + 2 · 3 / (3 − 1) = 13 m.
    assert_eq!(illuminance(&scene, &l, [12.99, 10.0, 0.0]), 0.0);
    assert_eq!(illuminance(&scene, &l, [13.01, 10.0, 0.0]), open([13.01, 10.0, 0.0]));
    assert_eq!(illuminance(&scene, &l, [12.01, 10.0, 0.0]), 0.0);
    // Beside it the shadow ends where the ray past its upper corner at 11.67 m lands:
    // 1.5 m off the axis at 12.5 m.
    assert_eq!(illuminance(&scene, &l, [12.5, 11.49, 0.0]), 0.0);
    assert_eq!(illuminance(&scene, &l, [12.5, 11.51, 0.0]), open([12.5, 11.51, 0.0]));
    // Before it and on its top the light arrives as without it.
    for p in [[10.5, 10.0, 0.0], [11.5, 10.0, 1.0], [10.0, 14.0, 0.0]] {
        assert!(illuminance(&scene, &l, p) > 0.0 && illuminance(&scene, &l, p) == open(p), "{p:?}");
    }
    // The same box as a shelf at 1.5 m: light under it, its shadow further out.
    scene.solids[0] = Solid::over([[11.0, 9.0], [12.0, 9.0], [12.0, 11.0], [11.0, 11.0]], 1.5, 1.6, 0.5);
    assert_eq!(illuminance(&scene, &l, [11.5, 10.0, 0.0]), open([11.5, 10.0, 0.0]));
    assert_eq!(illuminance(&scene, &l, [13.1, 10.0, 0.0]), 0.0);
    // At many points at once.
    scene.lights.push(l.clone());
    let at = direct_at(&scene, &[[11.5, 10.0, 0.0], [13.1, 10.0, 0.0]]);
    assert!(at[0] > 0.0 && at[1] == 0.0);
}

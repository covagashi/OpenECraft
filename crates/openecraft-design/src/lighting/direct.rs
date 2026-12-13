//! Direct light, point by point: the illuminance a luminaire gives at a point of a
//! horizontal plane is E = I(C, γ) · cos γ / d², with I its luminous intensity towards
//! the point, γ the angle from straight down and d the distance.
//!
//! That law holds for a source that is small against its distance. A luminaire nearer
//! than [`FAR`] times its size is split into pieces that each send their share of the
//! same distribution ([`pieces`]). A point sees a luminaire while nothing stands on the
//! line between them ([`super::visibility`]): no wall and no piece of furniture.
//! [`illuminance_on`] gives the same for a surface that faces any way, which is how the
//! light reaches walls, floor and ceiling before they reflect it ([`super::indirect`]).

use super::grid::Grid;
use super::scene::{Light, Scene, V2};
use super::visibility::{sees, V3};

/// A luminaire counts as a point from this many times its size away.
pub const FAR: f64 = 5.0;
/// Most pieces along one side of a luminaire.
const MAX_PIECES: usize = 12;

/// Where the pieces of a luminaire sit for a point `distance` metres away: offsets from
/// its middle along C0 and C90, each piece with the same share of the light.
pub fn pieces(light: &Light, distance: f64) -> Vec<V2> {
    let size = light.size[0].max(light.size[1]);
    if size <= 0.0 || distance >= FAR * size {
        return vec![[0.0; 2]];
    }
    let n = ((FAR * size / distance.max(1e-6)).ceil() as usize).clamp(2, MAX_PIECES);
    if light.round {
        // Rings of equal area, eight pieces each, half a piece turned from ring to ring.
        let radius = light.size[0] / 2.0;
        return (0..n)
            .flat_map(|ring| {
                let r = radius * ((ring as f64 + 0.5) / n as f64).sqrt();
                (0..8).map(move |k| {
                    let a = (k as f64 + 0.5 * (ring % 2) as f64) * std::f64::consts::FRAC_PI_4;
                    [r * a.cos(), r * a.sin()]
                })
            })
            .collect();
    }
    let along = |len: f64, count: usize, i: usize| len * ((i as f64 + 0.5) / count as f64 - 0.5);
    // Fewer pieces across a narrow luminaire.
    let across = |len: f64| if len > 0.0 { ((n as f64 * len / size - 1e-9).ceil() as usize).clamp(1, n) } else { 1 };
    let (n0, n90) = (across(light.size[0]), across(light.size[1]));
    (0..n0).flat_map(|i| (0..n90).map(move |j| [along(light.size[0], n0, i), along(light.size[1], n90, j)])).collect()
}

/// Illuminance in lux that `light` gives at point `p` (x, z, height above the floor, m)
/// of a horizontal plane seen from above, as new (without the maintenance factor).
pub fn illuminance(scene: &Scene, light: &Light, p: [f64; 3]) -> f64 {
    illuminance_on(scene, light, p, [0.0, 0.0, 1.0])
}

/// Illuminance in lux that `light` gives at point `p` of a surface that faces `normal`
/// (both x, z, height; the normal of length 1), as new: a wall, the ceiling above a
/// luminaire that also shines upwards.
pub fn illuminance_on(scene: &Scene, light: &Light, p: [f64; 3], normal: [f64; 3]) -> f64 {
    let c90 = [light.c0[1], -light.c0[0]];
    let middle = ((p[0] - light.at[0]).hypot(p[1] - light.at[1])).hypot(light.at[2] - p[2]);
    let parts = pieces(light, middle);
    let share = 1.0 / parts.len() as f64;
    parts
        .iter()
        .map(|o| {
            let at = [light.at[0] + o[0] * light.c0[0] + o[1] * c90[0], light.at[1] + o[0] * light.c0[1] + o[1] * c90[1]];
            let (dx, dz, down) = (p[0] - at[0], p[1] - at[1], light.at[2] - p[2]);
            let d2 = dx * dx + dz * dz + down * down;
            // How steeply the light falls on the surface.
            let toward = normal[2] * down - normal[0] * dx - normal[1] * dz;
            if toward <= 0.0 || d2 <= 0.0 || !sees(scene, [at[0], at[1], light.at[2]], p) {
                return 0.0;
            }
            let d = d2.sqrt();
            let gamma = (down / d).clamp(-1.0, 1.0).acos().to_degrees();
            let c = (dx * c90[0] + dz * c90[1]).atan2(dx * light.c0[0] + dz * light.c0[1]).to_degrees().rem_euclid(360.0);
            share * f64::from(light.light.intensity(c as f32, gamma as f32)) * (toward / d) / d2
        })
        .sum()
}

/// Direct illuminance of every luminaire at the points of the grid, lux as new; 0 at
/// the points that are no part of the working plane.
pub fn direct(scene: &Scene, grid: &Grid) -> Vec<f64> {
    let points: Vec<usize> = (0..grid.inside.len()).collect();
    crate::parallel::par_map(&points, |&i| {
        if !grid.inside[i] {
            return 0.0;
        }
        let q = grid.point(i);
        scene.lights.iter().map(|l| illuminance(scene, l, [q[0], q[1], scene.plane])).sum()
    })
}

/// Direct illuminance of every luminaire at `points` of horizontal planes seen from
/// above, lux as new.
pub fn direct_at(scene: &Scene, points: &[V3]) -> Vec<f64> {
    crate::parallel::par_map(points, |p| scene.lights.iter().map(|l| illuminance(scene, l, *p)).sum())
}

#[cfg(test)]
mod tests;

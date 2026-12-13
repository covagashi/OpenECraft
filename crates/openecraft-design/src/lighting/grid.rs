//! The points of the working plane the illuminance is calculated at: a regular grid over
//! the floor plan of a room, less the strip along its walls, the inner walls and what
//! stands through the plane (a cabinet, a shelf).
//!
//! The distance of the points follows the usual rule for such grids (as EN 12464-1
//! gives it): p = 0.2 · 5^log10(d) with d the longer side of the area in metres, so
//! 0.2 m in a room of 1 m, 1 m in one of 10 m.

use super::scene::{Scene, V2};

/// Most points along one side: a hall of any size stays quick to calculate.
const MAX_POINTS: usize = 200;

/// A grid of points on the working plane.
#[derive(Clone, Debug, PartialEq)]
pub struct Grid {
    /// The first point (smallest x and z), m.
    pub origin: V2,
    /// Distance of the points along x and along z, m.
    pub step: V2,
    /// Number of points along x and along z.
    pub nx: usize,
    pub nz: usize,
    /// For each point, row by row along x: it is part of the working plane.
    pub inside: Vec<bool>,
}

impl Grid {
    /// Point `i` of the grid (row by row along x).
    pub fn point(&self, i: usize) -> V2 {
        [self.origin[0] + (i % self.nx) as f64 * self.step[0], self.origin[1] + (i / self.nx) as f64 * self.step[1]]
    }

    /// The numbers of the points of the working plane.
    pub fn points(&self) -> Vec<usize> {
        (0..self.inside.len()).filter(|&i| self.inside[i]).collect()
    }
}

/// Distance of the points for an area whose longer side is `longer` metres.
pub fn spacing(longer: f64) -> f64 {
    0.2 * 5f64.powf(longer.max(0.1).log10())
}

/// The point lies inside the polygon (even-odd rule).
pub fn inside(poly: &[V2], q: V2) -> bool {
    let mut odd = false;
    for i in 0..poly.len() {
        let (a, b) = (poly[i], poly[(i + 1) % poly.len()]);
        if (a[1] > q[1]) != (b[1] > q[1]) && q[0] < a[0] + (q[1] - a[1]) / (b[1] - a[1]) * (b[0] - a[0]) {
            odd = !odd;
        }
    }
    odd
}

/// Distance of point `q` to the segment from `a` to `b`.
pub fn distance(a: V2, b: V2, q: V2) -> f64 {
    let (d, v) = ([b[0] - a[0], b[1] - a[1]], [q[0] - a[0], q[1] - a[1]]);
    let len = d[0] * d[0] + d[1] * d[1];
    let t = if len > 0.0 { ((v[0] * d[0] + v[1] * d[1]) / len).clamp(0.0, 1.0) } else { 0.0 };
    (v[0] - t * d[0]).hypot(v[1] - t * d[1])
}

fn edges(poly: &[V2]) -> impl Iterator<Item = (V2, V2)> + '_ {
    (0..poly.len()).map(move |i| (poly[i], poly[(i + 1) % poly.len()]))
}

fn grid_with(scene: &Scene, zone: f64) -> Grid {
    let (mut lo, mut hi) = ([f64::INFINITY; 2], [f64::NEG_INFINITY; 2]);
    for q in &scene.outline {
        for k in 0..2 {
            lo[k] = lo[k].min(q[k]);
            hi[k] = hi[k].max(q[k]);
        }
    }
    let span = [(hi[0] - lo[0] - 2.0 * zone).max(0.0), (hi[1] - lo[1] - 2.0 * zone).max(0.0)];
    let wanted = if scene.spacing > 0.0 { scene.spacing } else { spacing(span[0].max(span[1])) };
    let count = |len: f64| ((len / wanted).ceil() as usize).clamp(1, MAX_POINTS);
    let (nx, nz) = (count(span[0]), count(span[1]));
    let step = [span[0] / nx as f64, span[1] / nz as f64];
    let mut grid = Grid { origin: [lo[0] + zone + step[0] / 2.0, lo[1] + zone + step[1] / 2.0], step, nx, nz, inside: Vec::new() };
    // A point on the edge of the zone counts: rounding must not drop the outer rows.
    let reach = zone - 1e-9;
    grid.inside = (0..nx * nz)
        .map(|i| {
            let q = grid.point(i);
            inside(&scene.outline, q) && edges(&scene.outline).all(|(a, b)| distance(a, b, q) >= reach) && !scene.blockers.iter().any(|b| inside(b, q)) && free(scene, q, scene.plane)
        })
        .collect();
    grid
}

/// No box of the scene stands through the height `h` at point `q` of the floor plan.
pub fn free(scene: &Scene, q: V2, h: f64) -> bool {
    !scene.solids.iter().any(|s| s.crosses(h) && s.covers(q))
}

/// The grid of a scene. A room too small for its wall zone is calculated up to its walls.
pub fn grid(scene: &Scene) -> Grid {
    let grid = grid_with(scene, scene.wall_zone.max(0.0));
    if grid.inside.iter().any(|&i| i) || scene.wall_zone <= 0.0 {
        return grid;
    }
    grid_with(scene, 0.0)
}

#[cfg(test)]
mod tests;

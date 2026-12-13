//! Does one place of a room see another? The one test every part of the calculation
//! asks: the light of a luminaire on its way to a point, a patch shooting at another, a
//! point of the working plane looking at the patches above it.
//!
//! Walls stand from the floor to the ceiling, so they are met on the floor plan: the
//! walls of the room itself around a corner, and its inner walls ([`visible`]). Furniture
//! and cabinets are boxes of their own height: a line of sight passes over a desk and
//! under a shelf, and is stopped by going through one ([`through`]).

use super::scene::{Scene, Solid, V2};

/// A point in the room: x and z of the floor plan and the height, m.
pub type V3 = [f64; 3];

/// A line that only touches a box does not go through it: this much of its skin is no
/// part of it, m.
const SKIN: f64 = 1e-6;

fn crosses(a: V2, b: V2, c: V2, d: V2) -> bool {
    let side = |p: V2, q: V2, r: V2| (q[0] - p[0]) * (r[1] - p[1]) - (q[1] - p[1]) * (r[0] - p[0]);
    let (s1, s2, s3, s4) = (side(a, b, c), side(a, b, d), side(c, d, a), side(c, d, b));
    // Touching an end is no crossing: a luminaire on a wall still shines into its room.
    const EPS: f64 = 1e-9;
    ((s1 > EPS && s2 < -EPS) || (s1 < -EPS && s2 > EPS)) && ((s3 > EPS && s4 < -EPS) || (s3 < -EPS && s4 > EPS))
}

/// No wall stands between the points `a` and `b` of the floor plan.
pub fn visible(scene: &Scene, a: V2, b: V2) -> bool {
    let ring = |poly: &[V2]| (0..poly.len()).any(|i| crosses(a, b, poly[i], poly[(i + 1) % poly.len()]));
    // The diagonals too: a line through two opposite corners of a wall crosses no side of it.
    !ring(&scene.outline) && !scene.blockers.iter().any(|w| ring(w) || crosses(a, b, w[0], w[2]) || crosses(a, b, w[1], w[3]))
}

/// The line from `a` to `b` goes through the inside of the box.
pub fn through(s: &Solid, a: V3, b: V3) -> bool {
    // Most lines stay above or below it.
    if (a[2] >= s.high - SKIN && b[2] >= s.high - SKIN) || (a[2] <= s.low + SKIN && b[2] <= s.low + SKIN) {
        return false;
    }
    let (pa, pb) = (s.local([a[0], a[1]]), s.local([b[0], b[1]]));
    let (p, q) = ([pa[0], pa[1], a[2]], [pb[0], pb[1], b[2]]);
    let (lo, hi) = ([SKIN, SKIN, s.low + SKIN], [s.size[0] - SKIN, s.size[1] - SKIN, s.high - SKIN]);
    // The part of the line between the two faces of each pair, as shares of its length.
    let (mut enter, mut leave) = (0.0f64, 1.0f64);
    for k in 0..3 {
        let d = q[k] - p[k];
        if d.abs() < 1e-12 {
            if p[k] <= lo[k] || p[k] >= hi[k] {
                return false;
            }
            continue;
        }
        let (near, far) = ((lo[k] - p[k]) / d, (hi[k] - p[k]) / d);
        enter = enter.max(near.min(far));
        leave = leave.min(near.max(far));
        if enter >= leave {
            return false;
        }
    }
    true
}

/// Nothing stands between the places `a` and `b` of the room: no wall and no box.
pub fn sees(scene: &Scene, a: V3, b: V3) -> bool {
    !scene.solids.iter().any(|s| through(s, a, b)) && visible(scene, [a[0], a[1]], [b[0], b[1]])
}

#[cfg(test)]
mod tests;

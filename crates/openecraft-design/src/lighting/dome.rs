//! The sky cut into patches: the 145 of the division daylight is measured and
//! calculated in (P. R. Tregenza, "Subdivision of the sky hemisphere for luminance
//! measurements", Lighting Research and Technology 19, 1987). Seven bands of 12° from
//! the horizon up, with 30, 30, 24, 24, 18, 12 and 6 patches, and a cap of 6° around
//! the zenith. A direction is told as everywhere in the lighting: its third number is
//! up, and the turn of a patch is counted from the first axis towards the second.

use super::visibility::V3;
use std::f64::consts::PI;

/// How many patches each band has, from the horizon up.
pub const BANDS: [usize; 7] = [30, 30, 24, 24, 18, 12, 6];

/// How many patches the sky has.
pub const PATCHES: usize = 145;

/// The height of a band, radians.
const STEP: f64 = 12.0 * PI / 180.0;

/// The band of patch `k`, the first patch of that band and how many it has; the cap
/// around the zenith is band 7 with its one patch.
fn band(k: usize) -> (usize, usize, usize) {
    let mut first = 0;
    for (band, count) in BANDS.into_iter().enumerate() {
        if k < first + count {
            return (band, first, count);
        }
        first += count;
    }
    (7, PATCHES - 1, 1)
}

/// From where to where patch `k` reaches: its heights above the horizon and its turns,
/// radians.
pub fn bounds(k: usize) -> [[f64; 2]; 2] {
    let (band, first, count) = band(k);
    if band == 7 {
        return [[7.0 * STEP, PI / 2.0], [0.0, 2.0 * PI]];
    }
    let wide = 2.0 * PI / count as f64;
    [[band as f64 * STEP, (band + 1) as f64 * STEP], [(k - first) as f64 * wide, (k - first + 1) as f64 * wide]]
}

/// The patch the direction `dir` (length 1, above the horizon) lies in.
pub fn patch(dir: V3) -> usize {
    let height = dir[2].clamp(0.0, 1.0).asin();
    let band = (height / STEP) as usize;
    if band >= 7 {
        return PATCHES - 1;
    }
    let count = BANDS[band];
    let turn = dir[1].atan2(dir[0]).rem_euclid(2.0 * PI);
    BANDS[..band].iter().sum::<usize>() + ((turn / (2.0 * PI) * count as f64) as usize).min(count - 1)
}

/// The direction to the middle of patch `k`.
pub fn centre(k: usize) -> V3 {
    let [[low, high], [from, to]] = bounds(k);
    if k == PATCHES - 1 {
        return [0.0, 0.0, 1.0];
    }
    let (height, turn) = ((low + high) / 2.0, (from + to) / 2.0);
    [height.cos() * turn.cos(), height.cos() * turn.sin(), height.sin()]
}

/// Four directions that stand for patch `k`: the middles of its quarters.
pub fn places(k: usize) -> [V3; 4] {
    let [[low, high], [from, to]] = bounds(k);
    [(0.25, 0.25), (0.25, 0.75), (0.75, 0.25), (0.75, 0.75)].map(|(h, t)| {
        let (height, turn) = (low + (high - low) * h, from + (to - from) * t);
        [height.cos() * turn.cos(), height.cos() * turn.sin(), height.sin()]
    })
}

/// How much of the sphere patch `k` takes, sr.
pub fn solid_angle(k: usize) -> f64 {
    let [[low, high], [from, to]] = bounds(k);
    (to - from) * (high.sin() - low.sin())
}

/// What a sky that is as bright as an even sky in patch `k` and dark elsewhere gives a
/// plane under it, in shares of what the even sky gives.
pub fn share(k: usize) -> f64 {
    let [[low, high], [from, to]] = bounds(k);
    (to - from) * (high.sin().powi(2) - low.sin().powi(2)) / (2.0 * PI)
}

#[cfg(test)]
mod tests;

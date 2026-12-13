//! What the map of a result shows: bands of illuminance, each with its colour, the lines
//! between them and the value at a point.
//!
//! The limits of the bands are the steps of the illuminances lighting is planned in (20,
//! 50, 75, 100, 150, 200, 300, 500, 750, 1000, 1500, 2000 lx), so a line on the map is a
//! value a room is asked for. The colours run from dark violet (little light) over green
//! to yellow (much light): they stay apart for readers who do not see every colour and
//! in a print in grey. A result of the emergency lighting has limits of its own
//! ([`EMERGENCY`]): its light is a hundredth of that.

use super::grid::Grid;
use super::result::Calculation;
use super::scene::Kind;
use super::scene::V2;

/// The limits between the bands, lx.
pub const LEVELS: [f64; 12] = [20.0, 50.0, 75.0, 100.0, 150.0, 200.0, 300.0, 500.0, 750.0, 1000.0, 1500.0, 2000.0];

/// The colours of the bands, from below the first limit to above the last one.
pub const COLOURS: [[u8; 3]; 13] = [
    [68, 1, 84],
    [72, 31, 112],
    [68, 57, 131],
    [59, 82, 139],
    [49, 104, 142],
    [40, 124, 142],
    [33, 145, 140],
    [32, 164, 134],
    [53, 183, 121],
    [94, 201, 98],
    [144, 215, 67],
    [200, 224, 32],
    [253, 231, 37],
];

/// The limits between the bands of a result of the emergency lighting, lx: around what
/// escape routes (1 lx), open areas (0.5 lx) and high-risk task areas (15 lx) ask for.
pub const EMERGENCY: [f64; 12] = [0.2, 0.5, 1.0, 2.0, 3.0, 5.0, 10.0, 15.0, 20.0, 30.0, 50.0, 100.0];

/// The limits between the bands of a map of daylight factors, percent: around the 1 to
/// 2 % rooms are asked to have, up to the 20 % right behind a window.
pub const DAYLIGHT: [f64; 12] = [0.2, 0.5, 1.0, 1.5, 2.0, 3.0, 4.0, 5.0, 7.5, 10.0, 15.0, 20.0];

/// The limits between the bands of a map of the daylight of a moment, lx: from the back
/// of a room to a patch of sunlight.
pub const MOMENT: [f64; 12] = [50.0, 100.0, 200.0, 300.0, 500.0, 750.0, 1000.0, 2000.0, 5000.0, 10_000.0, 20_000.0, 50_000.0];

/// The limits between the bands of a map of the daylight autonomy, percent of the
/// hours of use.
pub const AUTONOMY: [f64; 12] = [5.0, 10.0, 20.0, 30.0, 40.0, 50.0, 60.0, 70.0, 80.0, 90.0, 95.0, 99.0];

/// The limits between the bands of a map of the hours of sun in a year.
pub const SUN_HOURS: [f64; 12] = [1.0, 10.0, 25.0, 50.0, 100.0, 200.0, 300.0, 500.0, 750.0, 1000.0, 1500.0, 2000.0];

/// The limits between the bands of the map of a scene.
pub fn limits(kind: Kind) -> &'static [f64; 12] {
    match kind {
        Kind::Normal | Kind::WithDaylight => &LEVELS,
        Kind::Emergency => &EMERGENCY,
        Kind::Daylight => &DAYLIGHT,
        Kind::Moment => &MOMENT,
        Kind::Autonomy => &AUTONOMY,
        Kind::SunHours => &SUN_HOURS,
    }
}

/// The band an illuminance lies in: 0 below the first limit, up to [`LEVELS`]`.len()`.
pub fn band(lux: f64) -> usize {
    band_in(Kind::Normal, lux)
}

/// The band a value lies in on the scale of a scene.
pub fn band_in(kind: Kind, lux: f64) -> usize {
    limits(kind).iter().filter(|l| lux >= **l).count()
}

/// The colour of an illuminance on the map.
pub fn colour(lux: f64) -> [u8; 3] {
    COLOURS[band(lux)]
}

/// The colour of a value on the scale of a scene.
pub fn colour_in(kind: Kind, lux: f64) -> [u8; 3] {
    COLOURS[band_in(kind, lux)]
}

/// The limits worth a line on the map of `c`: those between its darkest and its brightest point.
pub fn levels(c: &Calculation) -> Vec<f64> {
    limits(c.kind).iter().copied().filter(|l| *l > c.minimum && *l < c.maximum).collect()
}

impl Grid {
    /// The part of the working plane point `i` stands for: its corners with the smallest
    /// and the largest x and z, m.
    pub fn cell(&self, i: usize) -> [V2; 2] {
        let q = self.point(i);
        [[q[0] - self.step[0] / 2.0, q[1] - self.step[1] / 2.0], [q[0] + self.step[0] / 2.0, q[1] + self.step[1] / 2.0]]
    }

    /// The four points around `q` (the one with the smallest x and z first, then along
    /// x, then the next row) and how far `q` lies from the first to the last, 0 to 1
    /// along x and z; `None` outside the points of the grid.
    fn around(&self, q: V2) -> Option<([usize; 4], V2)> {
        if self.nx < 2 || self.nz < 2 || self.step[0] <= 0.0 || self.step[1] <= 0.0 {
            return None;
        }
        let (u, v) = ((q[0] - self.origin[0]) / self.step[0], (q[1] - self.origin[1]) / self.step[1]);
        if u < 0.0 || v < 0.0 || u > (self.nx - 1) as f64 || v > (self.nz - 1) as f64 {
            return None;
        }
        let (i, j) = ((u.floor() as usize).min(self.nx - 2), (v.floor() as usize).min(self.nz - 2));
        let first = j * self.nx + i;
        Some(([first, first + 1, first + self.nx, first + self.nx + 1], [u - i as f64, v - j as f64]))
    }

    /// The point whose cell holds `q`.
    fn nearest(&self, q: V2) -> Option<usize> {
        let index = |k: usize, n: usize| {
            let at = if self.step[k] > 0.0 { ((q[k] - self.origin[k]) / self.step[k] + 0.5).floor() } else { 0.0 };
            (at >= 0.0 && at < n as f64).then_some(at as usize)
        };
        Some(index(1, self.nz)? * self.nx + index(0, self.nx)?)
    }
}

/// The illuminance at point `q` of the floor plan (m), between the points of the grid;
/// `None` where the working plane is not.
pub fn value_at(c: &Calculation, q: V2) -> Option<f64> {
    let g = &c.grid;
    if let Some((corners, [u, v])) = g.around(q).filter(|(k, _)| k.iter().all(|i| g.inside[*i])) {
        let e = corners.map(|i| f64::from(c.values[i]));
        return Some((e[0] * (1.0 - u) + e[1] * u) * (1.0 - v) + (e[2] * (1.0 - u) + e[3] * u) * v);
    }
    let i = g.nearest(q).filter(|i| g.inside[*i])?;
    let [lo, hi] = g.cell(i);
    (q[0] >= lo[0] && q[0] <= hi[0] && q[1] >= lo[1] && q[1] <= hi[1]).then(|| f64::from(c.values[i]))
}

/// The lines along which the illuminance of `c` is `level`: pieces between the points of
/// the grid, found square by square (where all four points are on the working plane),
/// each from one side of its square to another.
pub fn lines(c: &Calculation, level: f64) -> Vec<[V2; 2]> {
    let g = &c.grid;
    let mut out = Vec::new();
    if g.nx < 2 || g.nz < 2 {
        return out;
    }
    for j in 0..g.nz - 1 {
        for i in 0..g.nx - 1 {
            let first = j * g.nx + i;
            // Around the square: smallest x and z, along x, the far corner, along z.
            let corners = [first, first + 1, first + g.nx + 1, first + g.nx];
            if corners.iter().any(|k| !g.inside[*k]) {
                continue;
            }
            let at = corners.map(|k| g.point(k));
            let e = corners.map(|k| f64::from(c.values[k]));
            let above = e.map(|v| v >= level);
            // Where the level is crossed on the side from corner `k` to the next one.
            let cut = |k: usize| {
                let n = (k + 1) % 4;
                let t = ((level - e[k]) / (e[n] - e[k])).clamp(0.0, 1.0);
                [at[k][0] + (at[n][0] - at[k][0]) * t, at[k][1] + (at[n][1] - at[k][1]) * t]
            };
            let sides: Vec<usize> = (0..4).filter(|&k| above[k] != above[(k + 1) % 4]).collect();
            match sides[..] {
                [a, b] => out.push([cut(a), cut(b)]),
                [a, b, d, f] => {
                    // A saddle: the middle of the square says which corners belong together.
                    let middle = e.iter().sum::<f64>() / 4.0 >= level;
                    if middle == above[(a + 1) % 4] {
                        out.push([cut(a), cut(f)]);
                        out.push([cut(b), cut(d)]);
                    } else {
                        out.push([cut(a), cut(b)]);
                        out.push([cut(d), cut(f)]);
                    }
                }
                _ => {}
            }
        }
    }
    out
}

/// About how many boxes the bands of a room are cut into at most, before neighbours of
/// a band are joined.
const BOXES: usize = 24_000;
/// Most boxes along a side of the part of the plane a point stands for.
const FINEST: usize = 6;

/// A stretch of the working plane in one band, from `lo` to `hi` (x, z; m).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Run {
    pub band: u8,
    pub lo: V2,
    pub hi: V2,
}

/// Into how many boxes along a side the part of the plane of a point is cut for the
/// bands of a room with `points` points: finer in a small room.
pub fn fineness(points: usize) -> usize {
    ((BOXES as f64 / points.max(1) as f64).sqrt() as usize).clamp(1, FINEST)
}

/// The working plane as bands of colour: the part of the plane of each point in smaller
/// boxes, each in the band of the value between the points at its middle, and the boxes
/// of a row that follow in the same band as one. The bands follow the light, not the grid.
pub fn runs(c: &Calculation) -> Vec<Run> {
    let g = &c.grid;
    let fine = fineness(g.points().len());
    let (lo, small) = ([g.origin[0] - g.step[0] / 2.0, g.origin[1] - g.step[1] / 2.0], [g.step[0] / fine as f64, g.step[1] / fine as f64]);
    let mut out = Vec::new();
    for row in 0..g.nz * fine {
        let (z0, z1) = (lo[1] + row as f64 * small[1], lo[1] + (row + 1) as f64 * small[1]);
        let band_at = |col: usize| {
            let middle = [lo[0] + (col as f64 + 0.5) * small[0], (z0 + z1) / 2.0];
            g.inside[row / fine * g.nx + col / fine].then(|| value_at(c, middle)).flatten().map(|lux| band_in(c.kind, lux))
        };
        let mut k = 0;
        while k < g.nx * fine {
            let Some(band) = band_at(k) else {
                k += 1;
                continue;
            };
            let first = k;
            k += 1;
            while k < g.nx * fine && band_at(k) == Some(band) {
                k += 1;
            }
            out.push(Run { band: band as u8, lo: [lo[0] + first as f64 * small[0], z0], hi: [lo[0] + k as f64 * small[0], z1] });
        }
    }
    out
}

#[cfg(test)]
mod tests;

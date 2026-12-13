//! Reflected light of a room by radiosity: floor, ceiling, walls and the faces of its
//! furniture are cut into patches ([`patches`]), each a matt surface that sends back its share of the light
//! that falls on it. The light of the luminaires lands on the patches first
//! ([`Radiosity::new`]); then, again and again, the patch with the most light it has
//! not passed on yet shoots it at all the others ([`Radiosity::shoot`]), until what is
//! left is a small share of what there was. The illuminance of a point of the working
//! plane is what the patches above it send down ([`Radiosity::at_points`]).
//!
//! **Every state is a result.** Light not passed on yet is spread evenly over the room
//! ([`Radiosity::ambient`]), as the closed form of a room of one reflectance has it:
//! E = Φ / (A · (1 − ρ)). So the values are right on average from the first moment and
//! find their places as the rounds go on, and no light is lost or made: a shot lands
//! whole on the patches that see the shooter.
//!
//! **How much a patch sees of another** is the configuration factor of a rectangle from
//! a point ([`factor`]), exact for any distance, taken at the middle of the receiving
//! patch. Two patches see each other when nothing stands on the line between them
//! ([`super::visibility`]): no wall, and no box of the furniture, which shades the
//! floor under a desk and is lit itself.
//!
//! The order of the work is fixed and all sums are `f64` in the order of the patches,
//! so the same room gives the same values on every thread count.

use super::direct::illuminance_on;
use super::grid::{inside, Grid};
use super::scene::{Light, Scene, V2};
use super::visibility::sees;
use std::f64::consts::PI;

/// A point or a direction in the room: x and z of the floor plan and the height, m.
pub type V3 = [f64; 3];

/// Most patches of a room: the time and the memory grow with their square.
pub const MAX_PATCHES: usize = 2400;
/// A patch counts as a point from this many times its area away, squared distance.
const FAR: f64 = 36.0;
/// How far the middle of a wall patch is taken into the room for the lines of sight, m.
const NUDGE: f64 = 1e-4;
/// The largest reflectance: a room of mirrors never ends.
const BRIGHTEST: f64 = 0.98;
/// Less than this is no size and no distance, m.
const EDGE: f64 = 1e-6;

/// The kind of surface a patch is part of, in the order of [`Scene::reflectances`].
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Surface {
    Ceiling,
    Wall,
    Floor,
    /// A face of a piece of furniture or of a cabinet.
    Furniture,
}

/// A rectangle of a surface of the room.
#[derive(Clone, Debug, PartialEq)]
pub struct Patch {
    pub surface: Surface,
    pub corners: [V3; 4],
    pub centre: V3,
    /// Into the room, length 1.
    pub normal: V3,
    /// m².
    pub area: f64,
    pub reflectance: f64,
}

impl Patch {
    fn new(surface: Surface, corners: [V3; 4], normal: V3, reflectance: f64) -> Patch {
        let centre = [0, 1, 2].map(|k| corners.iter().map(|c| c[k]).sum::<f64>() / 4.0);
        let area = len(cross(sub(corners[1], corners[0]), sub(corners[3], corners[0])));
        Patch { surface, corners, centre, normal, area, reflectance: reflectance.clamp(0.0, BRIGHTEST) }
    }

    /// Where a line of sight to the patch ends: its middle, a hair in front of it.
    fn eye(&self) -> V3 {
        [0, 1, 2].map(|k| self.centre[k] + self.normal[k] * NUDGE)
    }
}

pub(super) fn sub(a: V3, b: V3) -> V3 {
    [a[0] - b[0], a[1] - b[1], a[2] - b[2]]
}

pub(super) fn dot(a: V3, b: V3) -> f64 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}

pub(super) fn cross(a: V3, b: V3) -> V3 {
    [a[1] * b[2] - a[2] * b[1], a[2] * b[0] - a[0] * b[2], a[0] * b[1] - a[1] * b[0]]
}

pub(super) fn len(a: V3) -> f64 {
    dot(a, a).sqrt()
}

/// Twice the area of a polygon of the plan, positive counter-clockwise.
fn turn(poly: &[V2]) -> f64 {
    (0..poly.len()).map(|i| (poly[i], poly[(i + 1) % poly.len()])).map(|(a, b)| a[0] * b[1] - b[0] * a[1]).sum()
}

/// The share of the light of a matt surface that reaches a small area at `p` facing
/// `n` (length 1) when the surface fills the rectangle `quad` and shines evenly: its
/// configuration factor, the sum over its sides of the angle a side is seen under times
/// how much the plane through that side and `p` leans towards `n`. The part of the
/// rectangle behind the area is cut off first.
pub fn factor(p: V3, n: V3, quad: &[V3; 4]) -> f64 {
    let above = quad.map(|q| dot(n, sub(q, p)));
    let mut poly = [[0.0; 3]; 8];
    let mut count = 0;
    for k in 0..4 {
        let (a, b, ha, hb) = (quad[k], quad[(k + 1) % 4], above[k], above[(k + 1) % 4]);
        if ha >= 0.0 {
            poly[count] = sub(a, p);
            count += 1;
        }
        if (ha > 0.0 && hb < 0.0) || (ha < 0.0 && hb > 0.0) {
            let t = ha / (ha - hb);
            poly[count] = sub([a[0] + t * (b[0] - a[0]), a[1] + t * (b[1] - a[1]), a[2] + t * (b[2] - a[2])], p);
            count += 1;
        }
    }
    if count < 3 {
        return 0.0;
    }
    let mut sum = 0.0;
    for k in 0..count {
        let (u, v) = (poly[k], poly[(k + 1) % count]);
        let c = cross(u, v);
        let size = len(c);
        // A side seen end on, or `p` on it: it adds nothing.
        if size <= 1e-12 * (dot(u, u) * dot(v, v)).sqrt() {
            continue;
        }
        sum += size.atan2(dot(u, v)) * dot(n, c) / size;
    }
    (sum / (2.0 * PI)).abs()
}

/// The configuration factor of `patch` from a small area at `p` facing `n`; 0 from
/// behind the patch.
fn seen(p: V3, n: V3, patch: &Patch) -> f64 {
    let d = sub(patch.centre, p);
    let front = -dot(patch.normal, d);
    if front <= 1e-9 {
        return 0.0;
    }
    let d2 = dot(d, d);
    if d2 > FAR * patch.area {
        let toward = dot(n, d);
        return if toward > 0.0 { toward * front * patch.area / (PI * d2 * d2) } else { 0.0 };
    }
    factor(p, n, &patch.corners)
}

/// The rows a wall is cut into: below and above the working plane, so that a patch
/// either shines on that plane or does not.
fn bands(scene: &Scene, size: f64) -> Vec<[f64; 2]> {
    let split = if scene.plane > 0.01 && scene.plane < scene.height - 0.01 { vec![0.0, scene.plane, scene.height] } else { vec![0.0, scene.height] };
    let mut out = Vec::new();
    for pair in split.windows(2) {
        let rows = (((pair[1] - pair[0]) / size).ceil() as usize).max(1);
        let step = (pair[1] - pair[0]) / rows as f64;
        out.extend((0..rows).map(|k| [pair[0] + k as f64 * step, pair[0] + (k + 1) as f64 * step]));
    }
    out
}

/// The patches of the wall from `a` to `b` that faces `normal` on the plan.
fn wall(out: &mut Vec<Patch>, surface: Surface, [a, b]: [V2; 2], normal: V2, bands: &[[f64; 2]], size: f64, reflectance: f64) {
    let length = (b[0] - a[0]).hypot(b[1] - a[1]);
    if length < 1e-6 {
        return;
    }
    let count = ((length / size).ceil() as usize).max(1);
    let at = |k: usize| [a[0] + (b[0] - a[0]) * k as f64 / count as f64, a[1] + (b[1] - a[1]) * k as f64 / count as f64];
    for k in 0..count {
        let (p, q) = (at(k), at(k + 1));
        for [low, high] in bands {
            out.push(Patch::new(surface, [[p[0], p[1], *low], [q[0], q[1], *low], [q[0], q[1], *high], [p[0], p[1], *high]], [normal[0], normal[1], 0.0], reflectance));
        }
    }
}

fn mesh(scene: &Scene, size: f64) -> Vec<Patch> {
    let around = turn(&scene.outline);
    if scene.outline.len() < 3 || scene.height <= 0.0 || around.abs() < 1e-9 {
        return Vec::new();
    }
    let [ceiling, walls, floor] = scene.reflectances;
    let (mut lo, mut hi) = ([f64::INFINITY; 2], [f64::NEG_INFINITY; 2]);
    for q in &scene.outline {
        for k in 0..2 {
            lo[k] = lo[k].min(q[k]);
            hi[k] = hi[k].max(q[k]);
        }
    }
    let count = |k: usize| (((hi[k] - lo[k]) / size).ceil() as usize).max(1);
    let (nx, nz) = (count(0), count(1));
    let step = [(hi[0] - lo[0]) / nx as f64, (hi[1] - lo[1]) / nz as f64];
    let mut out = Vec::new();
    for (surface, height, up, reflectance) in [(Surface::Ceiling, scene.height, -1.0, ceiling), (Surface::Floor, 0.0, 1.0, floor)] {
        for i in 0..nx * nz {
            let (x, z) = (lo[0] + (i % nx) as f64 * step[0], lo[1] + (i / nx) as f64 * step[1]);
            let middle = [x + step[0] / 2.0, z + step[1] / 2.0];
            // No floor under a box that stands on it, no ceiling over one that reaches it.
            let taken = scene.solids.iter().any(|s| s.covers(middle) && if surface == Surface::Floor { s.low <= EDGE } else { s.high >= scene.height - EDGE });
            if inside(&scene.outline, middle) && !scene.blockers.iter().any(|b| inside(b, middle)) && !taken {
                out.push(Patch::new(surface, [[x, z, height], [x + step[0], z, height], [x + step[0], z + step[1], height], [x, z + step[1], height]], [0.0, 0.0, up], reflectance));
            }
        }
    }
    let bands = bands(scene, size);
    // The side of a line the inside of a ring lies on, by the way the ring turns.
    let left = |a: V2, b: V2, sign: f64| {
        let length = (b[0] - a[0]).hypot(b[1] - a[1]).max(1e-12);
        [-(b[1] - a[1]) / length * sign, (b[0] - a[0]) / length * sign]
    };
    let n = scene.outline.len();
    for i in 0..n {
        let (a, b) = (scene.outline[i], scene.outline[(i + 1) % n]);
        wall(&mut out, Surface::Wall, [a, b], left(a, b, around.signum()), &bands, size, walls);
    }
    // An inner wall shines from each of its sides, away from its inside.
    for ring in &scene.blockers {
        let sign = -turn(ring).signum();
        for i in 0..4 {
            let (a, b) = (ring[i], ring[(i + 1) % 4]);
            wall(&mut out, Surface::Wall, [a, b], left(a, b, sign), &bands, size, walls);
        }
    }
    // A box shines from its sides, from its top below the ceiling and from its
    // underside above the floor.
    for s in &scene.solids {
        let ring = s.corners();
        if s.size[0] < EDGE || s.size[1] < EDGE || s.high - s.low < EDGE {
            continue;
        }
        let rows = (((s.high - s.low) / size).ceil() as usize).max(1);
        let step = (s.high - s.low) / rows as f64;
        let rows: Vec<[f64; 2]> = (0..rows).map(|k| [s.low + k as f64 * step, s.low + (k + 1) as f64 * step]).collect();
        let sign = -turn(&ring).signum();
        for i in 0..4 {
            let (a, b) = (ring[i], ring[(i + 1) % 4]);
            wall(&mut out, Surface::Furniture, [a, b], left(a, b, sign), &rows, size, s.reflectance);
        }
        let (n0, n1) = (((s.size[0] / size).ceil() as usize).max(1), ((s.size[1] / size).ceil() as usize).max(1));
        let at = |i: usize, j: usize, h: f64| {
            let (u, v) = (s.size[0] * i as f64 / n0 as f64, s.size[1] * j as f64 / n1 as f64);
            [s.origin[0] + s.axes[0][0] * u + s.axes[1][0] * v, s.origin[1] + s.axes[0][1] * u + s.axes[1][1] * v, h]
        };
        for (h, up, there) in [(s.high, 1.0, s.high < scene.height - EDGE), (s.low, -1.0, s.low > EDGE)] {
            if !there {
                continue;
            }
            for i in 0..n0 {
                for j in 0..n1 {
                    out.push(Patch::new(Surface::Furniture, [at(i, j, h), at(i + 1, j, h), at(i + 1, j + 1, h), at(i, j + 1, h)], [0.0, 0.0, up], s.reflectance));
                }
            }
        }
    }
    out
}

/// The patches of a scene: about half a metre wide, smaller in a small room, larger
/// in a hall so that they stay [`MAX_PATCHES`] at most.
pub fn patches(scene: &Scene) -> Vec<Patch> {
    let (mut lo, mut hi) = ([f64::INFINITY; 2], [f64::NEG_INFINITY; 2]);
    for q in &scene.outline {
        for k in 0..2 {
            lo[k] = lo[k].min(q[k]);
            hi[k] = hi[k].max(q[k]);
        }
    }
    let shorter = (hi[0] - lo[0]).min(hi[1] - lo[1]).min(scene.height);
    if !shorter.is_finite() {
        return Vec::new();
    }
    let surfaces = 2.0 * scene.area() + scene.perimeter() * scene.height;
    let mut size = (shorter / 6.0).clamp(0.25, 0.5).max((surfaces / MAX_PATCHES as f64).sqrt());
    loop {
        let mut out = mesh(scene, size);
        if out.len() <= MAX_PATCHES {
            glass(scene, &mut out);
            return out;
        }
        size *= 1.2;
    }
}

/// Glass sends back little light: a patch of a wall, or of the ceiling under a roof
/// window, loses its reflectance where a window lies in it.
fn glass(scene: &Scene, patches: &mut [Patch]) {
    for w in &scene.windows {
        let (u, v) = (sub(w.corners[1], w.corners[0]), sub(w.corners[3], w.corners[0]));
        let (lu, lv) = (len(u), len(v));
        if lu <= EDGE || lv <= EDGE {
            continue;
        }
        let (u, v) = (u.map(|k| k / lu), v.map(|k| k / lv));
        for p in patches.iter_mut().filter(|p| matches!(p.surface, Surface::Wall | Surface::Ceiling)) {
            // A window lies in its wall; a roof window may lie a little above the ceiling.
            let off = dot(w.normal, sub(p.centre, w.corners[0])).abs();
            if dot(p.normal, w.normal) < 0.99 || off > if p.surface == Surface::Ceiling { 0.5 } else { 0.01 } {
                continue;
            }
            let span = |axis: V3| {
                let at = p.corners.map(|c| dot(axis, sub(c, w.corners[0])));
                (at.iter().copied().fold(f64::INFINITY, f64::min), at.iter().copied().fold(f64::NEG_INFINITY, f64::max))
            };
            let ((u0, u1), (v0, v1)) = (span(u), span(v));
            let covered = (u1.min(lu) - u0.max(0.0)).max(0.0) * (v1.min(lv) - v0.max(0.0)).max(0.0);
            let share = if p.area > 0.0 { (covered / p.area).clamp(0.0, 1.0) } else { 0.0 };
            // Glass sends back less than its wall, never more: a black wall stays black.
            p.reflectance = p.reflectance * (1.0 - share) + super::daylight::PANE.min(p.reflectance) * share;
        }
    }
}

/// The outline has no corner that points into the room.
fn convex(outline: &[V2]) -> bool {
    let n = outline.len();
    let bend = |i: usize| {
        let (a, b, c) = (outline[i], outline[(i + 1) % n], outline[(i + 2) % n]);
        (b[0] - a[0]) * (c[1] - b[1]) - (b[1] - a[1]) * (c[0] - b[0])
    };
    (0..n).all(|i| bend(i) >= -1e-9) || (0..n).all(|i| bend(i) <= 1e-9)
}

/// The reflected light of a scene while it is worked out.
#[derive(Clone, Debug)]
pub struct Radiosity {
    pub patches: Vec<Patch>,
    /// Illuminance on each patch so far, lx as new: from the luminaires and from the
    /// patches that have shot.
    pub received: Vec<f64>,
    /// What each patch has sent on, and what it still holds back, lm/m².
    shot: Vec<f64>,
    unshot: Vec<f64>,
    /// For each patch, the illuminance a patch gets from one lm/m² it shoots.
    rows: Vec<Box<[f32]>>,
    /// Every patch sees all that lie in front of it: no wall stands between.
    open: bool,
    /// The reflected flux before the first shot, lm.
    first: f64,
}

impl Radiosity {
    /// The patches of the scene with the light of its luminaires on them.
    pub fn new(scene: &Scene) -> Radiosity {
        let patches = patches(scene);
        let mut received = vec![0.0; patches.len()];
        // A few luminaires at a time beside each other, summed in their order.
        for some in scene.lights.chunks(64) {
            for of_one in crate::parallel::par_map(some, |light| first_light(scene, light, &patches)) {
                received.iter_mut().zip(of_one).for_each(|(sum, e)| *sum += e);
            }
        }
        // By day the sky shines through the windows.
        if let Some(sky) = scene.sky {
            received.iter_mut().zip(super::daylight::first_light(scene, sky, &patches)).for_each(|(sum, e)| *sum += e);
        }
        let unshot: Vec<f64> = patches.iter().zip(&received).map(|(p, e)| p.reflectance * e).collect();
        let first = patches.iter().zip(&unshot).map(|(p, b)| p.area * b).sum();
        let open = scene.blockers.is_empty() && scene.solids.is_empty() && convex(&scene.outline);
        Radiosity { shot: vec![0.0; patches.len()], received, unshot, rows: Vec::new(), open, first, patches }
    }

    /// The patches of the scene with no light on them: what shines on them is given
    /// with [`Radiosity::relight`], again and again.
    pub fn unlit(scene: &Scene) -> Radiosity {
        let patches = patches(scene);
        let open = scene.blockers.is_empty() && scene.solids.is_empty() && convex(&scene.outline);
        Radiosity { shot: vec![0.0; patches.len()], received: vec![0.0; patches.len()], unshot: vec![0.0; patches.len()], rows: Vec::new(), open, first: 0.0, patches }
    }

    /// Starts anew with the illuminance `received` on the patches, lx as new: what the
    /// patches see of each other stays as it was worked out.
    pub fn relight(&mut self, received: Vec<f64>) {
        self.unshot = self.patches.iter().zip(&received).map(|(p, e)| p.reflectance * e).collect();
        self.first = self.patches.iter().zip(&self.unshot).map(|(p, b)| p.area * b).sum();
        self.shot = vec![0.0; self.patches.len()];
        self.received = received;
    }

    /// For each of `points` of horizontal planes seen from above, what it gets from one
    /// lm/m² that each patch sends on: for [`Radiosity::gathered`]. Empty rows once
    /// cancelled.
    pub fn gather(&self, scene: &Scene, points: &[V3], cancelled: &(dyn Fn() -> bool + Sync)) -> Vec<Box<[f32]>> {
        let places: Vec<(V3, V3)> = points.iter().map(|p| (*p, [0.0, 0.0, 1.0])).collect();
        self.gather_at(scene, &places, cancelled)
    }

    /// [`Radiosity::gather`] for small areas at `places` that face their normals
    /// (length 1).
    pub fn gather_at(&self, scene: &Scene, places: &[(V3, V3)], cancelled: &(dyn Fn() -> bool + Sync)) -> Vec<Box<[f32]>> {
        crate::parallel::par_map(places, |&(p, n)| {
            if cancelled() {
                return Box::default();
            }
            self.patches
                .iter()
                .map(|patch| {
                    if !patch.corners.iter().any(|c| dot(sub(*c, p), n) > 1e-9) {
                        return 0.0;
                    }
                    let share = seen(p, n, patch);
                    if share > 0.0 && (self.open || sees(scene, p, patch.eye())) { share as f32 } else { 0.0 }
                })
                .collect()
        })
    }

    /// The reflected illuminance at the points `gather` was worked out for
    /// ([`Radiosity::gather`]), lx as new: as [`Radiosity::at`].
    pub fn gathered(&self, gather: &[Box<[f32]>]) -> Vec<f64> {
        let ambient = self.ambient();
        gather.iter().map(|row| ambient + row.iter().zip(&self.shot).map(|(share, sent)| f64::from(*share) * sent).sum::<f64>()).collect()
    }

    /// Works out how much every patch sees of every other. `false` once cancelled.
    pub fn prepare(&mut self, scene: &Scene, cancelled: &(dyn Fn() -> bool + Sync)) -> bool {
        if self.first <= 0.0 {
            return true;
        }
        self.connect(scene, cancelled)
    }

    /// As [`Radiosity::prepare`], before any light is on the patches too.
    pub fn connect(&mut self, scene: &Scene, cancelled: &(dyn Fn() -> bool + Sync)) -> bool {
        if !self.rows.is_empty() {
            return true;
        }
        let all: Vec<usize> = (0..self.patches.len()).collect();
        let rows = crate::parallel::par_map(&all, |&i| if cancelled() { Box::default() } else { self.row(scene, i) });
        if cancelled() {
            return false;
        }
        self.rows = rows;
        true
    }

    fn row(&self, scene: &Scene, i: usize) -> Box<[f32]> {
        let shooter = &self.patches[i];
        let from = shooter.eye();
        let seen: Vec<f64> = self
            .patches
            .iter()
            .enumerate()
            .map(|(j, p)| {
                let share = if j == i { 0.0 } else { seen(p.centre, p.normal, shooter) };
                if share > 0.0 && (self.open || sees(scene, p.eye(), from)) { share } else { 0.0 }
            })
            .collect();
        // All the light of a shot lands: the shares are scaled to the area of the shooter.
        let sum: f64 = seen.iter().zip(&self.patches).map(|(share, p)| share * p.area).sum();
        let scale = if sum > 0.0 { shooter.area / sum } else { 0.0 };
        seen.iter().map(|share| (share * scale) as f32).collect()
    }

    /// The share of the reflected flux that no patch has sent on yet: 1 at the start.
    pub fn left(&self) -> f64 {
        if self.first > 0.0 { self.patches.iter().zip(&self.unshot).map(|(p, b)| p.area * b).sum::<f64>() / self.first } else { 0.0 }
    }

    /// Lets patch after patch shoot, the one with the most flux first, until the share
    /// `limit` is left. `false` once cancelled, or before [`Radiosity::prepare`].
    pub fn shoot(&mut self, limit: f64, cancelled: &(dyn Fn() -> bool + Sync)) -> bool {
        if self.first <= 0.0 {
            return true;
        }
        if self.rows.len() != self.patches.len() {
            return false;
        }
        let mut steps = 0usize;
        loop {
            let (mut next, mut most, mut left) = (0, 0.0, 0.0);
            for (j, p) in self.patches.iter().enumerate() {
                let flux = self.unshot[j] * p.area;
                left += flux;
                if flux > most {
                    (next, most) = (j, flux);
                }
            }
            if left <= limit * self.first || most <= 0.0 {
                return true;
            }
            if steps.is_multiple_of(64) && cancelled() {
                return false;
            }
            steps += 1;
            let sent = std::mem::take(&mut self.unshot[next]);
            self.shot[next] += sent;
            for (j, share) in self.rows[next].iter().enumerate() {
                let e = sent * f64::from(*share);
                self.received[j] += e;
                self.unshot[j] += self.patches[j].reflectance * e;
            }
        }
    }

    /// What the light not sent on yet adds everywhere in the end, lx as new: its flux
    /// over the surfaces of the room, reflected on by their mean reflectance.
    pub fn ambient(&self) -> f64 {
        let area: f64 = self.patches.iter().map(|p| p.area).sum();
        if area <= 0.0 {
            return 0.0;
        }
        let mean = self.patches.iter().map(|p| p.area * p.reflectance).sum::<f64>() / area;
        self.left() * self.first / (area * (1.0 - mean))
    }

    /// The reflected illuminance at the points of the grid, on a plane seen from above,
    /// lx as new; 0 at the points that are no part of the working plane.
    pub fn at_points(&self, scene: &Scene, grid: &Grid, cancelled: &(dyn Fn() -> bool + Sync)) -> Vec<f64> {
        let on = grid.points();
        let places: Vec<V3> = on.iter().map(|&i| grid.point(i)).map(|q| [q[0], q[1], scene.plane]).collect();
        let mut out = vec![0.0; grid.inside.len()];
        on.iter().zip(self.at(scene, &places, cancelled)).for_each(|(&i, e)| out[i] = e);
        out
    }

    /// The reflected illuminance at `points` of horizontal planes seen from above, lx
    /// as new: what the patches above each point send down, and the light still to come.
    pub fn at(&self, scene: &Scene, points: &[V3], cancelled: &(dyn Fn() -> bool + Sync)) -> Vec<f64> {
        let ambient = self.ambient();
        let shining: Vec<usize> = (0..self.patches.len()).filter(|&j| self.shot[j] > 0.0).collect();
        crate::parallel::par_map(points, |&p| {
            if cancelled() {
                return 0.0;
            }
            let from: f64 = shining
                .iter()
                .map(|&j| {
                    let patch = &self.patches[j];
                    if !patch.corners.iter().any(|c| c[2] > p[2] + 1e-9) {
                        return 0.0;
                    }
                    let share = seen(p, [0.0, 0.0, 1.0], patch);
                    if share > 0.0 && (self.open || sees(scene, p, patch.eye())) { self.shot[j] * share } else { 0.0 }
                })
                .sum();
            ambient + from
        })
    }

    /// The reflected illuminance at place `p` on small areas that face `normals` (length
    /// 1), lx as new: what the patches in front of each send there, and the light still
    /// to come. This is what the eyes of someone at `p` get from the surfaces.
    pub fn facing(&self, scene: &Scene, p: V3, normals: &[V3]) -> Vec<f64> {
        let mut out = vec![self.ambient(); normals.len()];
        for (j, patch) in self.patches.iter().enumerate().filter(|(j, _)| self.shot[*j] > 0.0) {
            let shares: Vec<f64> = normals.iter().map(|n| seen(p, *n, patch)).collect();
            if shares.iter().any(|s| *s > 0.0) && (self.open || sees(scene, p, patch.eye())) {
                out.iter_mut().zip(shares).for_each(|(sum, share)| *sum += self.shot[j] * share);
            }
        }
        out
    }

    /// The patches with their illuminance so far times `maintenance`, the light still
    /// to come spread over all of them.
    pub fn lit(&self, maintenance: f64) -> Vec<super::result::Lit> {
        let ambient = self.ambient();
        let narrow = |v: V3| v.map(|k| k as f32);
        self.patches.iter().zip(&self.received).map(|(p, e)| super::result::Lit { corners: p.corners.map(narrow), normal: narrow(p.normal), lux: ((e + ambient) * maintenance) as f32, reflectance: p.reflectance as f32 }).collect()
    }

    /// The illuminance of a kind of surface on average, lx as new: what its patches
    /// received and the light still to come.
    pub fn average(&self, surface: Surface) -> f64 {
        let of = || self.patches.iter().zip(&self.received).filter(|(p, _)| p.surface == surface);
        let area: f64 = of().map(|(p, _)| p.area).sum();
        if area > 0.0 { of().map(|(p, e)| p.area * e).sum::<f64>() / area + self.ambient() } else { 0.0 }
    }
}

/// The illuminance `light` gives on each patch, lx as new: the mean of four places of
/// the patch, scaled so that the patches get the luminous flux of the luminaire, what
/// it sends up and what it sends down each for itself. A few places of a patch are no
/// measure of a beam that is narrow or starts close by; the flux is.
fn first_light(scene: &Scene, light: &Light, patches: &[Patch]) -> Vec<f64> {
    // For each patch the light from below the luminaire and from above it.
    let mut parts: Vec<[f64; 2]> = patches
        .iter()
        .map(|p| {
            let (along, up) = (sub(p.corners[1], p.corners[0]), sub(p.corners[3], p.corners[0]));
            let mut sum = [0.0; 2];
            for (s, t) in [(-0.25, -0.25), (0.25, -0.25), (0.25, 0.25), (-0.25, 0.25)] {
                let at = [0, 1, 2].map(|k| p.centre[k] + s * along[k] + t * up[k] + p.normal[k] * NUDGE);
                sum[usize::from(at[2] > light.at[2])] += illuminance_on(scene, light, at, p.normal) / 4.0;
            }
            sum
        })
        .collect();
    let sent = [f64::from(light.light.flux_between(0.0, 90.0)), f64::from(light.light.flux_between(90.0, 180.0))];
    for (half, flux) in sent.into_iter().enumerate() {
        let landed: f64 = parts.iter().zip(patches).map(|(e, p)| e[half] * p.area).sum();
        if landed > 0.0 {
            parts.iter_mut().for_each(|e| e[half] *= flux / landed);
        } else if flux > 0.0 {
            // No place of a patch catches it (a luminaire flat on the ceiling that also
            // shines up): the nearest patch on that side takes it all.
            let surface = if half == 1 { Surface::Ceiling } else { Surface::Floor };
            let distance = |p: &Patch| (p.centre[0] - light.at[0]).hypot(p.centre[1] - light.at[1]);
            let nearest = (0..patches.len()).filter(|&j| patches[j].surface == surface).min_by(|a, b| distance(&patches[*a]).total_cmp(&distance(&patches[*b])));
            if let Some(j) = nearest.filter(|&j| sees(scene, light.at, patches[j].eye())) {
                parts[j][half] = flux / patches[j].area;
            }
        }
    }
    parts.iter().map(|e| e[0] + e[1]).collect()
}

#[cfg(test)]
mod tests;

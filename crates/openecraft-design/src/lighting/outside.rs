//! What stands outside a room and takes part in its daylight: the walls and roofs of the
//! buildings of the plot, its own among them, and the ground.
//!
//! **What is built** ([`surroundings`]) are flat faces ([`Shade`]): the outer walls of
//! every room up to its ceiling or to the roof that cuts it, the top of the highest
//! rooms, and the roofs with their overhangs. A face hides the sky behind it and sends
//! back [`BUILT`] of the light it gets.
//!
//! **What a line of sight ends at** ([`Outside::beyond`]) once it has left a window: a
//! face, the sky, or the ground. The light of a face is worked out once, at its middle:
//! the sky it sees, the ground below and the faces opposite, those as if nothing shaded
//! them; at a moment the sun where it reaches that middle. The ground is a map of cells of [`CELL`] around the room ([`REACH`]), each with
//! the sky the buildings leave it and the sun where it reaches it; further out and without buildings it is the open
//! ground of [`super::daylight::GROUND`].

use super::daylight::{self, Sky, GROUND};
use super::indirect::{dot, len, sub};
use super::scene::{Scene, Shade, V2};
use super::visibility::V3;
use crate::model::panel::Layout;
use crate::model::Project;
use crate::panel::roofs::{self, RoofFaceKind};
use crate::panel::{self, buildings, EnclosureExt, SitePose};
use std::f64::consts::PI;

/// The share of the light on a wall or a roof outside that it sends back.
pub const BUILT: f64 = 0.3;
/// How far around a room the ground is looked at, and the size of its cells, m.
pub const REACH: f64 = 20.0;
pub const CELL: f64 = 2.0;
/// How far beyond a wall another room is looked for, mm: the two share that wall.
pub const BEHIND: f32 = 200.0;
/// Bands of height the sky is cut into for the light of a cell of the ground and for
/// that of a face; twice as many directions around.
const GROUND_BANDS: usize = 12;
const FACE_BANDS: usize = 18;
/// What lies less than this before a plane lies in it, m.
const TOUCH: f64 = 1e-3;
const MM: f64 = 0.001;

/// What a line of sight ends at outside.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Seen {
    Sky,
    Ground,
    /// A face of the scene, by its place among them.
    Face(usize),
    /// Nothing of the outside: something in the room stands in the way.
    Nothing,
}

/// Every direction a small area facing `normal` looks in, band by band of height, with
/// the share of an even light from there that lands on it: the shares sum up to 1.
pub fn dome(normal: V3, bands: usize, mut each: impl FnMut(V3, f64)) {
    let turns = bands * 2;
    let (rise, turn) = (PI / bands as f64, 2.0 * PI / turns as f64);
    for band in 0..bands {
        let elevation = -PI / 2.0 + (band as f64 + 0.5) * rise;
        let (up, flat) = elevation.sin_cos();
        for k in 0..turns {
            let around = (k as f64 + 0.5) * turn;
            let d = [flat * around.cos(), flat * around.sin(), up];
            let toward = dot(normal, d);
            if toward > 0.0 {
                each(d, toward * flat * rise * turn / PI);
            }
        }
    }
}

/// The cells of the ground around a room with their light.
struct Ground {
    /// Its height above the floor of the room, m.
    level: Option<f64>,
    /// The corner of the first cell and the number of cells along x and z.
    origin: V2,
    count: [usize; 2],
    /// What each cell sends back, as [`Sky::radiance`]; none: open ground everywhere.
    cells: Vec<f64>,
    /// What open ground sends back.
    open: f64,
}

impl Ground {
    /// What the ground sends back at point `q` of the floor plan.
    fn at(&self, q: V2) -> f64 {
        let cell = [0, 1].map(|k| ((q[k] - self.origin[k]) / CELL).floor());
        if self.cells.is_empty() || cell[0] < 0.0 || cell[1] < 0.0 || cell[0] >= self.count[0] as f64 || cell[1] >= self.count[1] as f64 {
            return self.open;
        }
        self.cells[cell[1] as usize * self.count[0] + cell[0] as usize]
    }

    /// What the ground sends back where the line from `from` down along `dir` meets it.
    fn toward(&self, from: V3, dir: V3) -> f64 {
        match self.level {
            Some(level) if dir[2] < -1e-9 && from[2] > level => {
                let far = (from[2] - level) / -dir[2];
                self.at([from[0] + dir[0] * far, from[1] + dir[1] * far])
            }
            _ => self.open,
        }
    }
}

/// The outside of a scene under a sky: its faces and its ground with their light.
pub struct Outside<'a> {
    pub scene: &'a Scene,
    pub sky: Sky,
    /// What each face of the scene sends back, as [`Sky::radiance`].
    faces: Vec<f64>,
    ground: Ground,
    /// The faces a line of sight through a window of the scene can end at.
    seen: Vec<usize>,
    /// The sky itself counts as dark where it is seen: what is left is the light of
    /// the ground and of what stands outside.
    pub dark_sky: bool,
}

/// The nearest of the faces `among` that the line from `from` along `dir` meets.
fn nearest(shades: &[Shade], among: impl Iterator<Item = usize>, from: V3, dir: V3) -> Option<usize> {
    among.filter_map(|i| shades[i].met(from, dir).map(|far| (i, far))).min_by(|a, b| a.1.total_cmp(&b.1)).map(|(i, _)| i)
}

/// One of the faces stands on the line from `from` along `dir`.
pub fn shaded(shades: &[Shade], from: V3, dir: V3) -> bool {
    shades.iter().any(|s| s.met(from, dir).is_some())
}

impl<'a> Outside<'a> {
    /// The outside of `scene` under `sky`.
    pub fn new(scene: &'a Scene, sky: Sky) -> Outside<'a> {
        let shades = &scene.outside;
        let all: Vec<usize> = (0..shades.len()).collect();
        // What each face sends back when nothing shades it: by its direction.
        let mut known: Vec<(V3, f64)> = Vec::new();
        let open: Vec<f64> = shades
            .iter()
            .map(|s| {
                let light = match known.iter().find(|(n, _)| len(sub(*n, s.normal)) < 1e-6) {
                    Some((_, light)) => *light,
                    None => {
                        known.push((s.normal, daylight::outside(sky, s.normal)));
                        known[known.len() - 1].1
                    }
                };
                s.reflectance * light
            })
            .collect();
        // The same with the sun on them, which those that look at them see.
        let sunlit: Vec<f64> = shades.iter().zip(&open).map(|(s, light)| light + s.reflectance * daylight::sun_on(sky, s.normal)).collect();
        // The sun where it reaches a place: its light on a plane that faces `normal`.
        let sun = |from: V3, normal: V3| match sky.sun() {
            Some((towards, _)) if !shaded(shades, from, towards) => daylight::sun_on(sky, normal),
            _ => 0.0,
        };
        let mut ground = Ground { level: scene.ground, origin: [0.0; 2], count: [0; 2], cells: Vec::new(), open: sky.ground() };
        if let (Some(level), false) = (scene.ground, shades.is_empty()) {
            let (mut lo, mut hi) = ([f64::INFINITY; 2], [f64::NEG_INFINITY; 2]);
            for q in &scene.outline {
                (lo, hi) = ([lo[0].min(q[0]), lo[1].min(q[1])], [hi[0].max(q[0]), hi[1].max(q[1])]);
            }
            ground.origin = [lo[0] - REACH, lo[1] - REACH];
            ground.count = [0, 1].map(|k| ((hi[k] - lo[k] + 2.0 * REACH) / CELL).ceil() as usize);
            let cells: Vec<usize> = (0..ground.count[0] * ground.count[1]).collect();
            let (origin, across) = (ground.origin, ground.count[0]);
            ground.cells = crate::parallel::par_map(&cells, |&i| {
                let at = [origin[0] + ((i % across) as f64 + 0.5) * CELL, origin[1] + ((i / across) as f64 + 0.5) * CELL, level + TOUCH];
                let (mut got, mut free) = (0.0, 0.0);
                dome([0.0, 0.0, 1.0], GROUND_BANDS, |d, share| {
                    free += share * sky.radiance(d);
                    got += share * nearest(shades, all.iter().copied(), at, d).map_or_else(|| sky.radiance(d), |j| sunlit[j]);
                });
                GROUND * (sun(at, [0.0, 0.0, 1.0]) + if free > 0.0 { sky.diffuse() * got / free } else { 0.0 })
            });
        }
        // The light of a face at its middle: the sky, the ground and the faces it sees.
        let faces = crate::parallel::par_map(&all, |&i| {
            let s = &shades[i];
            let middle = s.middle();
            let at = [0, 1, 2].map(|k| middle[k] + s.normal[k] * 10.0 * TOUCH);
            let (mut got, mut free) = (0.0, 0.0);
            dome(s.normal, FACE_BANDS, |d, share| {
                free += share * sky.radiance(d);
                got += share * match nearest(shades, all.iter().copied(), at, d) {
                    Some(j) => sunlit[j],
                    None if d[2] > 0.0 => sky.radiance(d),
                    None => ground.toward(at, d),
                };
            });
            s.reflectance * sun(at, s.normal) + if free > 0.0 { open[i] * got / free } else { 0.0 }
        });
        // A face can be met through a window that it lies in front of and that lies in
        // front of it: the wall around a window is neither.
        let seen = all
            .iter()
            .copied()
            .filter(|&i| {
                let s = &shades[i];
                scene.windows.iter().filter(|w| w.open).any(|w| {
                    let out = w.corners.map(|c| [0, 1, 2].map(|k| c[k] - w.normal[k] * w.depth));
                    s.corners.iter().any(|c| dot(w.normal, sub(*c, out[0])) < -TOUCH) && out.iter().any(|c| dot(s.normal, sub(*c, s.corners[0])) > TOUCH)
                })
            })
            .collect();
        Outside { scene, sky, faces, ground, seen, dark_sky: false }
    }

    /// Nothing stands before the windows: every line of sight ends at the sky or on
    /// the ground.
    pub fn free(&self) -> bool {
        self.seen.is_empty()
    }

    /// What the line from `from`, a place outside a window, along `dir` (length 1) ends
    /// at, and what comes back along it, as [`Sky::radiance`].
    pub fn beyond(&self, from: V3, dir: V3) -> (Seen, f64) {
        match nearest(&self.scene.outside, self.seen.iter().copied(), from, dir) {
            Some(i) => (Seen::Face(i), self.faces[i]),
            None if dir[2] > 0.0 => (Seen::Sky, self.sky.radiance(dir)),
            None => (Seen::Ground, self.ground.toward(from, dir)),
        }
    }

    /// What face `i` of the scene sends back, as [`Sky::radiance`].
    pub fn face(&self, i: usize) -> f64 {
        self.faces[i]
    }

    /// What the ground sends back at point `q` of the floor plan, as [`Sky::radiance`].
    pub fn ground(&self, q: V2) -> f64 {
        self.ground.at(q)
    }
}

/// Another room of the level of room `ri` lies at point `q` of the plant.
pub fn room_at(layout: &Layout, poses: &[SitePose], ri: usize, q: [f32; 3]) -> bool {
    let level = layout.enclosures[ri].level;
    layout.enclosures.iter().enumerate().any(|(k, o)| {
        k != ri && o.is_room() && o.level == level && poses.get(k).is_some_and(|p| {
            let l = p.local(q);
            let outline: Vec<V2> = panel::outline(o).into_iter().map(|c| [f64::from(c[0]), f64::from(c[1])]).collect();
            super::grid::inside(&outline, [f64::from(l[0]), f64::from(l[2])])
        })
    })
}

/// What stands outside room `ri` in the floor plan of the room (x, z and the height
/// above its floor, m), and the height of the ground there: the outer walls and the
/// tops of the rooms of the plot, its own among them, and the roofs of the buildings.
pub fn surroundings(prj: &Project, ri: usize) -> (Vec<Shade>, Option<f64>) {
    let layout = &prj.layout;
    let poses = panel::site_poses(prj);
    let Some(own) = poses.get(ri).copied() else { return (Vec::new(), None) };
    let here = |q: [f32; 3]| {
        let l = own.local(q);
        [f64::from(l[0]) * MM, f64::from(l[2]) * MM, f64::from(l[1]) * MM]
    };
    let facing = |n: [f32; 3]| {
        let l = own.unturn(n);
        let v = [f64::from(l[0]), f64::from(l[2]), f64::from(l[1])];
        let size = len(v).max(1e-12);
        v.map(|k| k / size)
    };
    let mut out = Vec::new();
    for k in panel::rooms(layout) {
        let (e, pose) = (&layout.enclosures[k], poses[k]);
        let ceiling = roofs::ceiling_with(prj, &poses, k);
        let level = buildings::find_level(layout, e.level);
        // Up to the floor above: no gap where the slab lies.
        let top = level.map_or(e.height + buildings::SLAB, |(bi, li)| layout.buildings[bi].levels[li].height.max(e.height));
        let thick = e.wall();
        for w in panel::walls(e) {
            let (dx, dz) = (w.b[0] - w.a[0], w.b[1] - w.a[1]);
            let length = dx.hypot(dz);
            if length < 1.0 {
                continue;
            }
            let along = [dx / length, dz / length];
            // A point of the wall's outside, `by` along it from `q` and `off` further out.
            let outer = |q: [f32; 2], by: f32, off: f32| [q[0] - w.normal[0] * (thick + off) + along[0] * by, q[1] - w.normal[1] * (thick + off) + along[1] * by];
            let other = |q: [f32; 2]| room_at(layout, &poses, k, pose.apply([q[0], 0.0, q[1]]));
            // A wall another room lies behind is no outer wall.
            if other(outer([(w.a[0] + w.b[0]) / 2.0, (w.a[1] + w.b[1]) / 2.0], 0.0, BEHIND)) {
                continue;
            }
            // Where the next room of the row begins behind its end, the wall between
            // the two is part of the front.
            let reach = |end: [f32; 2], sign: f32| if other(outer(end, sign * BEHIND, -thick - BEHIND / 2.0)) { sign * BEHIND } else { sign * thick };
            let (a, b) = (outer(w.a, reach(w.a, -1.0), 0.0), outer(w.b, reach(w.b, 1.0), 0.0));
            let profile = ceiling.as_ref().map_or_else(|| vec![(0.0, top), (1.0, top)], |c| c.profile(w.a, w.b));
            let at = |s: f32, h: f32| here(pose.apply([a[0] + (b[0] - a[0]) * s, h, a[1] + (b[1] - a[1]) * s]));
            let mut corners = vec![at(0.0, 0.0), at(1.0, 0.0)];
            corners.extend(profile.iter().rev().map(|&(s, h)| at(s, h)));
            out.push(Shade { corners, normal: facing(pose.turn([-w.normal[0], 0.0, -w.normal[1]])), reflectance: BUILT });
        }
        // The top of a room nothing stands on: a flat roof.
        let covered = level.is_some_and(|(bi, li)| layout.buildings[bi].levels[li + 1..].iter().any(|l| !buildings::rooms_on(layout, l.id).is_empty()));
        if ceiling.is_none() && !covered {
            let corners = panel::outline(e).into_iter().map(|q| here(pose.apply([q[0], top, q[1]]))).collect();
            out.push(Shade { corners, normal: [0.0, 0.0, 1.0], reflectance: BUILT });
        }
    }
    let home = buildings::building_of(layout, ri);
    for (bi, b) in layout.buildings.iter().enumerate() {
        for f in b.roofs.iter().flat_map(|r| roofs::roof_faces(b, r)) {
            let counts = match f.kind {
                RoofFaceKind::Top | RoofFaceKind::Underside | RoofFaceKind::Edge => true,
                // The gables of the own building are the walls of its rooms, with their windows.
                RoofFaceKind::Gable => Some(bi) != home && f.normal == f.outward,
                _ => false,
            };
            if counts && f.pts.len() >= 3 {
                out.push(Shade { corners: f.pts.iter().map(|&q| here(q)).collect(), normal: facing(f.normal), reflectance: BUILT });
            }
        }
    }
    (out, Some(f64::from(-own.at[1]) * MM))
}

#[cfg(test)]
mod tests;

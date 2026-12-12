//! Daylight in a room: the light of the sky that comes through its windows and roof
//! windows, as a share of the light under the open sky. With the overcast sky of the
//! CIE that share is the **daylight factor**: it needs no place, no north and no time.
//!
//! **The sky** ([`Sky`]) has a luminance for every direction; the overcast one is three
//! times as bright at the zenith as at the horizon. Below the horizon lies the ground,
//! which sends back [`GROUND`] of the light under the open sky. The luminances are
//! scaled so that a plane under the open sky gets 100: every value of a scene with a sky
//! is percent ([`outside`]).
//!
//! **A window** ([`Window`]) is an opening the sky is seen through. It is cut into
//! cells, finer the nearer a point is; a cell gives a point the share of the sky it
//! stands for – its configuration factor from there ([`super::indirect::factor`]),
//! exact at any distance – times the luminance of the sky behind its middle
//! ([`from_sky`]). The glass, the frame and the
//! dirt on the glass take their shares ([`Pane::passes`]): the light transmittance and
//! the frame share of the window, typed ([`set_glazing`]), else from its part
//! (`Light transmittance: 70 %`, `Frame share: 30 %`), else the usual values. Its
//! opening is as deep as the wall or the roof it is in ([`Window::depth`]): from a
//! point beside it less of it is seen through. A window in a wall another room of the
//! level lies behind sees no sky.
//!
//! **Outside** ([`super::outside`]) the buildings of the plot hide the sky and send
//! back some light themselves, and the ground is darker where they shade it. Where
//! something stands before a window, its cells are cut finer along the edges of it.
//!
//! **Reflected light** is that of the luminaires' calculation: the light of the sky
//! lands on the surfaces of the room ([`first_light`], scaled so that what lands is what
//! comes in through each window) and is passed on by [`super::indirect`].
//!
//! **At a moment** ([`Sky::At`]) the sky is one of the standard skies of a day and an
//! hour ([`super::sky`]) and the values are lux. Its luminance changes around the sun:
//! the cells of a window are cut finer where it does ([`UNEVEN`]). The sun itself is a
//! beam ([`super::sun::shines`]): a point has it or has it not, and the glass lets less
//! of it through the flatter it comes ([`at_angle`]). Outside it lights the walls and
//! the ground it reaches.
//!
//! **A blind** ([`super::blind`]) covers the upper part of a window at a moment. Of the
//! sky and of the sun behind it a point gets what goes straight through; what the
//! blind scatters makes the part it covers a source of its own, brighter upwards or
//! downwards as the blind sends it ([`glow`]).
//!
//! **What is asked for** ([`target`]): a typed daylight factor, else that of the use of
//! the room – [`LEVEL`] at the illuminance outside that half of the daylight hours
//! reach, where the plot states it – reached where at least [`SHARE`] of the working
//! plane has it ([`meets`]).

use super::grid::Grid;
use super::indirect::{dot, factor, len, sub, Patch};
use super::outside::{dome, room_at, Outside, Seen, BEHIND};
use super::result::Calculation;
use super::scene::{Scene, Window};
use super::perez::Perez;
use super::sky::Standard;
use super::visibility::{sees, V3};
use super::{use_of, RoomLighting};
use crate::issue::{Issue, Severity};
use crate::model::lighting::{Blind, Daylight, Glazing, Weather};
use crate::model::Project;
use crate::panel::{self, roofs, EnclosureExt, Face, Opening};
use crate::parts::Part;
use openecraft_i18n::{tr, tr_fmt};
use std::f64::consts::PI;

/// Light transmittance of a glazing nothing is known of: double glazing.
pub const TRANSMITTANCE: f32 = 0.7;
/// Share of a window that is frame and bars when nothing is known of it.
pub const FRAME: f32 = 0.3;
/// Reflectance of the ground outside.
pub const GROUND: f64 = 0.2;
/// Reflectance of a pane seen from inside.
pub const PANE: f64 = 0.1;
/// The share of the working plane that has to reach the daylight factor asked for.
pub const SHARE: f64 = 0.5;
/// The illuminance that share of the working plane is to have from daylight alone in
/// half of the daylight hours of a year, lx.
pub const LEVEL: f32 = 300.0;
/// Largest side of a cell of a window, m: small enough for the shadow of a desk.
const COARSE: f64 = 0.5;
/// A cell is cut on while its side is more than this share of its distance, so that
/// the sky behind it is of one brightness; down to this side, m, and this often.
const NEAR: f64 = 0.35;
const FINE: f64 = 0.02;
const DEPTH: usize = 6;
/// How often a cell is cut on where its parts see different things outside.
const EDGES: usize = 4;
/// Under a sky that changes around the sun a cell is cut on where the sky behind a
/// corner is this share brighter or darker than behind its middle.
const UNEVEN: f64 = 0.25;
/// For the patches of the sky a point sees, a cell of a window is cut on while its
/// side is more than this share of its distance: a fourth of a patch.
const SEEN: f64 = 0.05;
/// Refractive index of window glass.
const GLASS: f64 = 1.52;
/// The places of a point of the grid and of a patch the sun is looked for from, along
/// each side: a patch of sunlight has an edge, a point alone is in it or not.
pub(super) const SUN_PLACES: usize = 4;
/// How far a line of sight to a window ends in front of it, m.
const NUDGE: f64 = 1e-4;
/// Bands of height the outside is cut into for what comes in through a window, and the
/// places along each side of the window it is looked at from.
const ENTERING: usize = 36;
const PLACES: usize = 3;
/// A roof window lies this far below the underside of its roof, mm.
const RECESS: f32 = 5.0;
const MM: f64 = 0.001;

/// A sky: how bright it is in every direction, as a share of what it gives a plane
/// under it, or, at a moment, in lux.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Sky {
    /// The overcast sky of the CIE: three times as bright at the zenith as at the horizon.
    Overcast,
    /// The same luminance everywhere.
    Even,
    /// The sky and the sun of a moment: the values are lux.
    At(Standard),
    /// The sky and the sun of an hour of weather: the values are lux.
    Hour(Perez),
    /// One patch of the sky ([`super::dome`]) as bright as the even sky, the rest
    /// dark: what it gives is the share of the room's light that comes from there.
    Patch(u8),
}

impl Sky {
    /// The luminance towards the direction `dir` (length 1), times π and so that a
    /// plane under the open sky gets 100, or, at a moment, its lux: a surface that
    /// fills the share F of what a small area sees gives it F times this. Below the
    /// horizon it is the ground.
    pub fn radiance(self, dir: V3) -> f64 {
        if dir[2] <= 0.0 {
            return self.ground();
        }
        match self {
            Sky::Even => 100.0,
            Sky::Overcast => 100.0 * 9.0 / 7.0 * (1.0 + 2.0 * dir[2]) / 3.0,
            Sky::At(sky) => sky.radiance(dir),
            Sky::Hour(sky) => sky.radiance(dir),
            Sky::Patch(k) => {
                if super::dome::patch(dir) == usize::from(k) {
                    1.0
                } else {
                    0.0
                }
            }
        }
    }

    /// What the sky alone gives a plane under it: 100, or its lux at a moment.
    pub fn diffuse(self) -> f64 {
        match self {
            Sky::At(sky) => sky.diffuse,
            Sky::Hour(sky) => sky.diffuse,
            Sky::Patch(k) => super::dome::share(usize::from(k)),
            _ => 100.0,
        }
    }

    /// What the open ground sends back, as [`Sky::radiance`]: [`GROUND`] of the light
    /// of the sky and the sun on it.
    pub fn ground(self) -> f64 {
        GROUND * match self {
            Sky::At(sky) => sky.global(),
            Sky::Hour(sky) => sky.global(),
            Sky::Patch(k) => super::dome::share(usize::from(k)),
            _ => 100.0,
        }
    }

    /// The sun of the sky: the direction towards it and its illuminance on a plane
    /// that faces it, lx; `None`: no sun shines.
    pub fn sun(self) -> Option<(V3, f64)> {
        match self {
            Sky::At(sky) if sky.beam > 0.0 && sky.sun[2] > 0.0 => Some((sky.sun, sky.beam)),
            Sky::Hour(sky) if sky.beam > 0.0 && sky.sun[2] > 0.0 => Some((sky.sun, sky.beam)),
            _ => None,
        }
    }

    /// Its luminance changes around the sun.
    pub fn uneven(self) -> bool {
        matches!(self, Sky::At(sky) if sky.weather != Weather::Overcast) || matches!(self, Sky::Hour(_))
    }

    /// Numbers that change with the sky, for the key of a scene.
    pub fn key(self) -> [f64; 7] {
        match self {
            Sky::Overcast => [1.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0],
            Sky::Even => [2.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0],
            Sky::At(sky) => [3.0 + f64::from(sky.weather as u8), sky.sun[0], sky.sun[1], sky.sun[2], sky.beam, sky.diffuse, 0.0],
            Sky::Hour(sky) => [9.0, sky.sun[0], sky.sun[1], sky.sun[2], sky.beam, sky.diffuse, sky.shape.iter().enumerate().map(|(i, v)| (i + 1) as f64 * v).sum()],
            Sky::Patch(k) => [10.0, f64::from(k), 0.0, 0.0, 0.0, 0.0, 0.0],
        }
    }
}

/// The share of the light a pane of glass lets through at normal incidence that it
/// lets through where the light meets it at the angle whose cosine is `cos`: what its
/// two faces reflect grows with the angle (Fresnel, light of both polarisations,
/// reflected to and fro between the faces).
pub fn at_angle(cos: f64) -> f64 {
    let cos = cos.clamp(0.0, 1.0);
    let inner = (1.0 - (1.0 - cos * cos) / (GLASS * GLASS)).sqrt();
    let passes = |r: f64| (1.0 - r) / (1.0 + r);
    let across = ((cos - GLASS * inner) / (cos + GLASS * inner)).powi(2);
    let along = ((GLASS * cos - inner) / (GLASS * cos + inner)).powi(2);
    let straight = ((GLASS - 1.0) / (GLASS + 1.0)).powi(2);
    (passes(across) + passes(along)) / 2.0 / passes(straight)
}

/// What a plane outside that faces `normal` (length 1) gets from the sky and the ground,
/// in percent of a plane under the open sky: 100 facing up. At a moment it is lux, and
/// the sun is not in it.
pub fn outside(sky: Sky, normal: V3) -> f64 {
    const BANDS: usize = 180;
    const TURNS: usize = 360;
    if let Sky::Patch(k) = sky {
        // Only its patch shines, and the ground with what it gets of that.
        const CUTS: usize = 6;
        let [[low, high], [from, to]] = super::dome::bounds(usize::from(k));
        let (rise, turn) = ((high - low) / CUTS as f64, (to - from) / CUTS as f64);
        let mut sum = 0.0;
        for i in 0..CUTS * CUTS {
            let (height, around) = (low + ((i / CUTS) as f64 + 0.5) * rise, from + ((i % CUTS) as f64 + 0.5) * turn);
            let (up, flat) = height.sin_cos();
            sum += dot(normal, [flat * around.cos(), flat * around.sin(), up]).max(0.0) * flat;
        }
        return sum * rise * turn / PI + sky.ground() * (1.0 - normal[2]) / 2.0;
    }
    let (rise, turn) = (PI / BANDS as f64, 2.0 * PI / TURNS as f64);
    let mut sum = 0.0;
    for band in 0..BANDS {
        let elevation = -PI / 2.0 + (band as f64 + 0.5) * rise;
        let (up, flat) = (elevation.sin(), elevation.cos());
        let band: f64 = (0..TURNS)
            .map(|k| {
                let around = (k as f64 + 0.5) * turn;
                let d = [flat * around.cos(), flat * around.sin(), up];
                let toward = dot(normal, d);
                if toward > 0.0 { toward * sky.radiance(d) } else { 0.0 }
            })
            .sum();
        sum += band / PI * flat * rise * turn;
    }
    sum
}

/// What the sun of a sky gives a plane that faces `normal` (length 1) and that nothing
/// shades, lx.
pub fn sun_on(sky: Sky, normal: V3) -> f64 {
    sky.sun().map_or(0.0, |(sun, beam)| beam * dot(normal, sun).max(0.0))
}

/// Cuts the rows of a window at `at` where that lies inside one of them.
fn cut(rows: &mut Vec<f64>, at: f64) {
    if let Some(j) = rows.iter().position(|t| *t > at + 1e-6).filter(|&j| j > 0 && at > rows[j - 1] + 1e-6) {
        rows.insert(j, at);
    }
}

/// What the part `quad` of the blind of window `w` gives a small area at `p` that faces
/// `n`: of the light it scatters upwards (`glow[0]`) to a place above it, of the light
/// it scatters downwards (`glow[1]`) to one below.
fn lobes(w: &Window, p: V3, n: V3, quad: [V3; 4], glow: [f64; 2], depth: usize) -> f64 {
    let at = middle(&quad);
    let far = len(sub(at, p));
    let side = len(sub(quad[1], quad[0])).max(len(sub(quad[3], quad[0])));
    if depth < DEPTH && side > FINE && side > NEAR * far {
        return quarters(quad).into_iter().map(|q| lobes(w, p, n, q, glow, depth + 1)).sum();
    }
    // Half of the directions into the room carry each share: twice as bright there.
    let above = dot(sub(p, at), sub(w.corners[3], w.corners[0])) > 0.0;
    2.0 * factor(p, n, &quad).max(0.0) * if above { glow[0] } else { glow[1] }
}

/// What window `w` gives a small area at `p` that faces `n` (length 1), percent – at a
/// moment, lux. `glow` is what its blind scatters into the room ([`glow`]).
pub(super) fn through(around: &Outside, w: &Window, p: V3, n: V3, glow: [f64; 2]) -> f64 {
    // From behind the glass, or in its plane, nothing is seen of it.
    let before = dot(w.normal, sub(p, w.corners[0]));
    if !w.open || w.passes <= 0.0 || before <= 1e-6 {
        return 0.0;
    }
    let (u, v) = (sub(w.corners[1], w.corners[0]), sub(w.corners[3], w.corners[0]));
    let at = |s: f64, t: f64| [0, 1, 2].map(|k| w.corners[0][k] + u[k] * s + v[k] * t);
    // A window in a wall has the height of the point as a line across it.
    let level = (u[2].abs() < 1e-9 && v[2].abs() > 1e-9).then(|| (p[2] - w.corners[0][2]) / v[2]);
    // The blind hangs before the inner end of the opening: all of what it covers is
    // seen, and what it scatters comes from there.
    let edge = w.screen.map_or(1.0, |s| s.edge());
    let mut scattered = 0.0;
    if edge < 1.0 && (glow[0] > 0.0 || glow[1] > 0.0) {
        let mut rows = vec![edge, 1.0];
        level.into_iter().for_each(|l| cut(&mut rows, l));
        scattered = rows.windows(2).map(|t| lobes(w, p, n, [at(0.0, t[0]), at(1.0, t[0]), at(1.0, t[1]), at(0.0, t[1])], glow, 0)).sum();
    }
    let mut sum = 0.0;
    pieces(w, p, |quad, covered| sum += cell(around, w, p, n, quad, [0, EDGES], covered));
    sum * w.passes + scattered
}

/// The pieces of window `w` that a point at `p` in front of it looks out through, each
/// with whether the blind of the window covers it.
fn pieces(w: &Window, p: V3, mut each: impl FnMut([V3; 4], bool)) {
    let before = dot(w.normal, sub(p, w.corners[0]));
    let (u, v) = (sub(w.corners[1], w.corners[0]), sub(w.corners[3], w.corners[0]));
    let at = |s: f64, t: f64| [0, 1, 2].map(|k| w.corners[0][k] + u[k] * s + v[k] * t);
    let level = (u[2].abs() < 1e-9 && v[2].abs() > 1e-9).then(|| (p[2] - w.corners[0][2]) / v[2]);
    let edge = w.screen.map_or(1.0, |s| s.edge());
    // Through a deep opening the point sees the part of the window that lies before
    // the outer end of the opening: that end, drawn towards the foot of the point.
    let (mut us, mut vs) = ([0.0, 1.0], [0.0, 1.0]);
    if w.depth > 0.0 {
        let near = before / (before + w.depth);
        let foot = [dot(sub(p, w.corners[0]), u) / dot(u, u), dot(sub(p, w.corners[0]), v) / dot(v, v)];
        let part = |f: f64| [(f * (1.0 - near)).max(0.0), (f + (1.0 - f) * near).min(1.0)];
        (us, vs) = (part(foot[0]), part(foot[1]));
        if us[1] - us[0] <= 1e-9 || vs[1] - vs[0] <= 1e-9 {
            return;
        }
    }
    let cells = |side: V3, part: [f64; 2]| ((len(side) * (part[1] - part[0]) / COARSE).ceil() as usize).max(1);
    let (nu, nv) = (cells(u, us), cells(v, vs));
    let mut rows: Vec<f64> = (0..=nv).map(|j| vs[0] + (vs[1] - vs[0]) * j as f64 / nv as f64).collect();
    // The sky ends at the height of the point, the ground begins: no cell of a window
    // in a wall lies across that line, and none across the lower edge of its blind.
    level.into_iter().for_each(|l| cut(&mut rows, l));
    cut(&mut rows, edge);
    for i in 0..nu {
        let (s0, s1) = (us[0] + (us[1] - us[0]) * i as f64 / nu as f64, us[0] + (us[1] - us[0]) * (i + 1) as f64 / nu as f64);
        for t in rows.windows(2) {
            each([at(s0, t[0]), at(s1, t[0]), at(s1, t[1]), at(s0, t[1])], (t[0] + t[1]) / 2.0 > edge);
        }
    }
}

/// Adds to `into`, for every patch of the sky ([`super::dome`]), what the piece `quad`
/// of window `w` shows of it to a small area at `p` that faces `n`: the share of the
/// light of that patch that arrives straight, through the glass and the blind.
fn patches_seen(around: &Outside, w: &Window, at: (V3, V3), quad: [V3; 4], covered: bool, depth: usize, into: &mut [f32]) {
    let (p, n) = at;
    let middle = middle(&quad);
    let far = len(sub(middle, p));
    let side = len(sub(quad[1], quad[0])).max(len(sub(quad[3], quad[0])));
    if depth < DEPTH && side > FINE && side > SEEN * far {
        return quarters(quad).into_iter().for_each(|q| patches_seen(around, w, at, q, covered, depth + 1, into));
    }
    let share = factor(p, n, &quad);
    if share <= 0.0 || far <= 0.0 {
        return;
    }
    let toward = sub(middle, p).map(|k| k / far);
    let share = match w.screen.filter(|_| covered) {
        Some(screen) => share * screen.straight(w, toward.map(|k| -k)),
        None => share,
    };
    if share > 0.0 && seen_along(around, w, p, middle).0 == Seen::Sky {
        into[super::dome::patch(toward)] += (share * w.passes) as f32;
    }
}

/// For each point of the working plane (in the order of [`Grid::points`]), what it gets
/// straight from each patch of the sky ([`super::dome`]) through the windows of the
/// scene when that patch is as bright as [`Sky::Patch`]: the sky cut finer than the
/// patches are, so the edge of a window or of a house outside falls where it is.
pub fn sky_seen(scene: &Scene, grid: &Grid) -> Vec<Vec<f32>> {
    let places: Vec<(V3, V3)> = grid.points().into_iter().map(|i| grid.point(i)).map(|q| ([q[0], q[1], scene.plane], [0.0, 0.0, 1.0])).collect();
    sky_seen_at(scene, &places)
}

/// [`sky_seen`] for small areas at `places` that face their normals (length 1): the
/// eyes of someone who looks one way.
pub fn sky_seen_at(scene: &Scene, places: &[(V3, V3)]) -> Vec<Vec<f32>> {
    let around = Outside::new(scene, Sky::Even);
    crate::parallel::par_map(places, |&at| {
        let mut seen = vec![0.0; super::dome::PATCHES];
        for w in scene.windows.iter().filter(|w| w.open && w.passes > 0.0 && dot(w.normal, sub(at.0, w.corners[0])) > 1e-6) {
            pieces(w, at.0, |quad, covered| patches_seen(&around, w, at, quad, covered, 0, &mut seen));
        }
        seen
    })
}

/// What the points of the working plane (in the order of [`Grid::points`]) get under
/// `sky` from all but the sky they see: from the ground, from what stands outside and
/// from the blinds, which scatter what lands on them.
pub fn beside_the_sky(scene: &Scene, sky: Sky, grid: &Grid) -> Vec<f64> {
    beside_the_sky_in(&mut Outside::new(scene, sky), grid)
}

/// [`beside_the_sky`] with the outside of the scene under its sky at hand.
pub fn beside_the_sky_in(around: &mut Outside, grid: &Grid) -> Vec<f64> {
    let plane = around.scene.plane;
    let places: Vec<(V3, V3)> = grid.points().into_iter().map(|i| grid.point(i)).map(|q| ([q[0], q[1], plane], [0.0, 0.0, 1.0])).collect();
    beside_the_sky_at(around, &places)
}

/// [`beside_the_sky_in`] for small areas at `places` that face their normals (length 1).
pub fn beside_the_sky_at(around: &mut Outside, places: &[(V3, V3)]) -> Vec<f64> {
    let scene = around.scene;
    let glows: Vec<[f64; 2]> = scene.windows.iter().map(|w| glow(around, w)).collect();
    around.dark_sky = true;
    let around = &*around;
    crate::parallel::par_map(places, |&(p, n)| scene.windows.iter().zip(&glows).map(|(w, glow)| through(around, w, p, n, *glow)).sum())
}

/// What the line of sight from `p` through point `on` of window `w` ends at, and what
/// comes back along it, as [`Sky::radiance`].
/// The pieces of window `w` someone at `p` sees, none larger than the solid angle
/// `largest`: `each` gets the direction towards each (length 1), the solid angle it is
/// seen under, sr, and what it sends to `p`, as [`Sky::radiance`] – the sky, the ground
/// or what stands outside behind it, less what the glass and the blind take, and what
/// the blind scatters (`glow`, [`glow`]).
pub(super) fn window_pieces(around: &Outside, w: &Window, p: V3, glow: [f64; 2], largest: f64, each: &mut dyn FnMut(V3, f64, f64)) {
    if !w.open || w.passes <= 0.0 || dot(w.normal, sub(p, w.corners[0])) <= 1e-6 {
        return;
    }
    pieces(w, p, |quad, covered| window_piece(around, w, (p, glow), quad, covered, (largest, 0), each));
}

fn window_piece(around: &Outside, w: &Window, at: (V3, [f64; 2]), quad: [V3; 4], covered: bool, cuts: (f64, usize), each: &mut dyn FnMut(V3, f64, f64)) {
    let (p, glow) = at;
    let (largest, depth) = cuts;
    let corners = quad.map(|c| sub(c, p));
    let angle = solid_angle(corners[0], corners[1], corners[2]) + solid_angle(corners[0], corners[2], corners[3]);
    if angle <= 0.0 {
        return;
    }
    if angle > largest && depth < DEPTH {
        return quarters(quad).into_iter().for_each(|q| window_piece(around, w, at, q, covered, (largest, depth + 1), each));
    }
    let middle = middle(&quad);
    let far = len(sub(middle, p));
    if far <= 0.0 {
        return;
    }
    let toward = sub(middle, p).map(|k| k / far);
    // The blind hangs before the inner end of the opening: what it scatters is seen
    // even where the opening hides what lies behind it.
    let (what, shine) = along(around, w, p, middle);
    let shine = if what == Seen::Nothing { 0.0 } else { shine };
    let (straight, scattered) = match w.screen.filter(|_| covered) {
        // Half of the directions into the room carry each share of what the blind
        // scatters: twice as bright there ([`lobes`]).
        Some(screen) => (screen.straight(w, toward.map(|k| -k)), 2.0 * if dot(sub(p, middle), sub(w.corners[3], w.corners[0])) > 0.0 { glow[0] } else { glow[1] }),
        None => (1.0, 0.0),
    };
    let sent = shine * straight * w.passes + scattered;
    if sent > 0.0 {
        each(toward, angle, sent);
    }
}

/// The solid angle of the triangle with the corners `a`, `b` and `c` seen from where
/// they are measured from, sr (Van Oosterom and Strackee).
pub fn solid_angle(a: V3, b: V3, c: V3) -> f64 {
    let (la, lb, lc) = (len(a), len(b), len(c));
    let triple = dot(a, super::indirect::cross(b, c)).abs();
    let below = la * lb * lc + dot(a, b) * lc + dot(a, c) * lb + dot(b, c) * la;
    2.0 * triple.atan2(below)
}

fn along(around: &Outside, w: &Window, p: V3, on: V3) -> (Seen, f64) {
    match seen_along(around, w, p, on) {
        (Seen::Sky, _) if around.dark_sky => (Seen::Sky, 0.0),
        seen => seen,
    }
}

fn seen_along(around: &Outside, w: &Window, p: V3, on: V3) -> (Seen, f64) {
    let toward = sub(on, p);
    let far = len(toward);
    if far <= 0.0 {
        return (Seen::Nothing, 0.0);
    }
    let inside = [0, 1, 2].map(|k| on[k] + w.normal[k] * NUDGE);
    let dir = toward.map(|k| k / far);
    let beyond = || {
        if around.free() {
            return if dir[2] > 0.0 { (Seen::Sky, around.sky.radiance(dir)) } else { around.beyond(on, dir) };
        }
        // On from the outer end of the opening.
        let out = w.depth / -dot(dir, w.normal).min(-1e-9);
        around.beyond([0, 1, 2].map(|k| on[k] + dir[k] * out), dir)
    };
    // Where one patch of the sky shines, most lines end in the dark: those need no
    // look through the room.
    if matches!(around.sky, Sky::Patch(_)) {
        let seen = beyond();
        return if seen.1 > 0.0 && !(around.dark_sky && seen.0 == Seen::Sky) && !sees(around.scene, p, inside) { (Seen::Nothing, 0.0) } else { seen };
    }
    if !sees(around.scene, p, inside) {
        return (Seen::Nothing, 0.0);
    }
    beyond()
}

fn quarters(quad: [V3; 4]) -> [[V3; 4]; 4] {
    let between = |a: V3, b: V3| [0, 1, 2].map(|k| (a[k] + b[k]) / 2.0);
    let [a, b, c, d] = quad;
    let (ab, bc, cd, da) = (between(a, b), between(b, c), between(c, d), between(d, a));
    let middle = between(ab, cd);
    [[a, ab, middle, da], [ab, b, bc, middle], [middle, bc, c, cd], [da, middle, cd, d]]
}

fn middle(quad: &[V3; 4]) -> V3 {
    [0, 1, 2].map(|k| (quad[0][k] + quad[1][k] + quad[2][k] + quad[3][k]) / 4.0)
}

/// What the piece `quad` of window `w` gives a small area at `p` facing `n`, before
/// the glass takes its share. `cuts` says how often it was quartered for its size and
/// how often it may still be where its parts see different things outside. Behind the
/// blind of the window (`covered`) it is what goes straight through that.
fn cell(around: &Outside, w: &Window, p: V3, n: V3, quad: [V3; 4], cuts: [usize; 2], covered: bool) -> f64 {
    let [depth, edges] = cuts;
    let at = middle(&quad);
    let far = len(sub(at, p));
    let side = len(sub(quad[1], quad[0])).max(len(sub(quad[3], quad[0])));
    if depth < DEPTH && side > FINE && side > NEAR * far {
        return quarters(quad).into_iter().map(|q| cell(around, w, p, n, q, [depth + 1, edges], covered)).sum();
    }
    let share = factor(p, n, &quad);
    if share <= 0.0 {
        return 0.0;
    }
    let share = match w.screen.filter(|_| covered) {
        Some(screen) => share * screen.straight(w, sub(p, at).map(|k| k / far.max(1e-12))),
        None => share,
    };
    if share <= 0.0 {
        return 0.0;
    }
    let (what, shine) = along(around, w, p, at);
    let uneven = around.sky.uneven();
    if around.free() && !uneven {
        return share * shine;
    }
    // Something stands outside: where a corner of the cell sees something else than
    // its middle, an edge crosses it. The sky and the ground part at the horizon,
    // which the rows of the window follow. Around the sun the sky itself changes.
    let kind = |s: Seen| if s == Seen::Ground { Seen::Sky } else { s };
    let corners = quad.map(|c| along(around, w, p, c));
    if corners.iter().all(|c| kind(c.0) == kind(what) && !(uneven && c.0 == what && (c.1 - shine).abs() > UNEVEN * c.1.max(shine))) {
        share * shine
    } else if edges == 0 {
        share * (shine + corners.iter().map(|c| c.1).sum::<f64>()) / 5.0
    } else {
        quarters(quad).into_iter().map(|q| cell(around, w, p, n, q, [depth, edges - 1], covered)).sum()
    }
}

/// What the sky gives a small area at `p` that faces `n` (length 1) through the windows
/// of the scene, in percent of a plane under the open sky.
pub fn from_sky(scene: &Scene, sky: Sky, p: V3, n: V3) -> f64 {
    let around = Outside::new(scene, sky);
    scene.windows.iter().map(|w| through(&around, w, p, n, glow(&around, w))).sum()
}

/// What comes in through window `w`: the light on its opening from outside, less what
/// the walls of the opening stop and what the glass takes, in percent of a plane under
/// the open sky times its area, m².
pub fn entering(around: &Outside, w: &Window) -> f64 {
    entering_parts(around, w)[0]
}

/// [`entering`], and the part of it that comes straight from the sky: the rest is sent
/// on by the ground and by what stands outside.
pub fn entering_parts(around: &Outside, w: &Window) -> [f64; 2] {
    if !w.open || w.passes <= 0.0 {
        return [0.0; 2];
    }
    let area = len(super::indirect::cross(sub(w.corners[1], w.corners[0]), sub(w.corners[3], w.corners[0])));
    let all = |_: V3| [1.0, 0.0, 0.0];
    let both = |got: [f64; 4], share: f64| [got[0] * share * area * w.passes, got[3] * share * area * w.passes];
    let Some(screen) = w.screen else { return both(incoming(around, w, [0.0, 1.0], all), 1.0) };
    // Below the blind all of it, behind the blind what that lets on.
    let edge = screen.edge();
    let below = if edge > 0.0 { both(incoming(around, w, [0.0, edge], all), edge) } else { [0.0; 2] };
    let behind = both(incoming(around, w, [edge, 1.0], |d| [screen.passed(super::blind::slope(w, d)).all(), 0.0, 0.0]), screen.lowered);
    [below[0] + behind[0], below[1] + behind[1]]
}

/// The light on the opening of window `w` between the shares `rows` of its height, from
/// outside and less what the walls of the opening stop, before the glass: per area, as
/// the sky is scaled. `weigh` says what counts of the light that travels along a
/// direction into the room, three times: so one pass gives all of it and what a blind
/// sends on upwards and downwards. The fourth number is the part of the first that
/// comes straight from the sky.
fn incoming(around: &Outside, w: &Window, rows: [f64; 2], weigh: impl Fn(V3) -> [f64; 3]) -> [f64; 4] {
    let (u, v) = (sub(w.corners[1], w.corners[0]), sub(w.corners[3], w.corners[0]));
    let out = w.normal.map(|k| -k);
    let (mut got, mut free) = ([0.0; 4], 0.0);
    for i in 0..PLACES * PLACES {
        let (s, t) = (((i % PLACES) as f64 + 0.5) / PLACES as f64, rows[0] + (rows[1] - rows[0]) * ((i / PLACES) as f64 + 0.5) / PLACES as f64);
        let from = [0, 1, 2].map(|k| w.corners[0][k] + u[k] * s + v[k] * t);
        dome(out, ENTERING, |d, share| {
            free += share * around.sky.radiance(d);
            // The line leaves the opening at its outer end, or ends at its wall.
            let far = w.depth / dot(d, out).max(1e-9);
            let end = [0, 1, 2].map(|k| from[k] + d[k] * far);
            let on = sub(end, w.corners[0]);
            let (a, b) = (dot(on, u) / dot(u, u), dot(on, v) / dot(v, v));
            if (0.0..=1.0).contains(&a) && (0.0..=1.0).contains(&b) {
                let (what, back) = around.beyond(end, d);
                let (shine, counts) = (share * back, weigh(d.map(|k| -k)));
                (0..3).for_each(|k| got[k] += shine * counts[k]);
                if what == Seen::Sky {
                    got[3] += shine * counts[0];
                }
            }
        });
    }
    // Where nothing hides the sky and the opening has no depth it is all of it.
    if free > 0.0 { got.map(|g| outside(around.sky, out) * g / free) } else { [0.0; 4] }
}

/// What the blind of window `w` scatters into the room, per area of the part it covers
/// and as the sky is scaled: upwards and downwards. It is the light of the sky and of
/// the sun that comes through the glass and lands on it.
pub fn glow(around: &Outside, w: &Window) -> [f64; 2] {
    const PLACES: usize = 6;
    let Some(screen) = w.screen.filter(|_| w.open && w.passes > 0.0) else { return [0.0; 2] };
    let edge = screen.edge();
    let sky = incoming(around, w, [edge, 1.0], |d| {
        let passed = screen.passed(super::blind::slope(w, d));
        [0.0, passed.up, passed.down]
    });
    let mut out = [sky[1] * w.passes, sky[2] * w.passes];
    let Some((sun, beam)) = around.sky.sun().filter(|(sun, _)| -dot(*sun, w.normal) > 1e-6) else { return out };
    let (u, v) = (sub(w.corners[1], w.corners[0]), sub(w.corners[3], w.corners[0]));
    let lit: f64 = (0..PLACES * PLACES)
        .map(|i| {
            let (s, t) = (((i % PLACES) as f64 + 0.5) / PLACES as f64, edge + screen.lowered * ((i / PLACES) as f64 + 0.5) / PLACES as f64);
            super::sun::arrives(around.scene, w, [0, 1, 2].map(|k| w.corners[0][k] + u[k] * s + v[k] * t), sun)
        })
        .sum();
    let (on_it, passed) = (beam * -dot(sun, w.normal) * lit / (PLACES * PLACES) as f64, screen.passed(super::blind::slope(w, sun.map(|k| -k))));
    out[0] += on_it * passed.up;
    out[1] += on_it * passed.down;
    out
}

/// What the sun of a sky gives a small area that faces `n` (length 1) and reaches from
/// `p` half of `along` and half of `up` to each side, through window `w`, lx: the mean
/// of [`SUN_PLACES`] places along each side.
fn sun_through(scene: &Scene, sky: Sky, w: &Window, p: V3, along: V3, up: V3, n: V3) -> f64 {
    sky.sun().map_or(0.0, |(sun, beam)| beam * sun_share(scene, sun, w, (p, n), [along, up], SUN_PLACES))
}

/// The share of the illuminance of a sun towards `sun` (on a plane that faces it) that
/// a small area gets through window `w`: the area lies at `at.0`, faces `at.1` (of
/// length 1) and reaches half of each of `sides` to each side; the mean of `places`
/// places along each side.
pub fn sun_share(scene: &Scene, sun: V3, w: &Window, at: (V3, V3), sides: [V3; 2], places: usize) -> f64 {
    let (p, n) = at;
    let facing = dot(n, sun);
    if facing <= 0.0 || -dot(sun, w.normal) <= 1e-6 {
        return 0.0;
    }
    let lit: f64 = (0..places * places)
        .map(|i| {
            let (s, t) = (((i % places) as f64 + 0.5) / places as f64 - 0.5, ((i / places) as f64 + 0.5) / places as f64 - 0.5);
            super::sun::shines(scene, w, [0, 1, 2].map(|k| p[k] + sides[0][k] * s + sides[1][k] * t), sun)
        })
        .sum();
    facing * lit / (places * places) as f64
}

/// What the glass of the windows of a scene lets through of a sun towards `sun` at the
/// angle it meets them, in shares of what it lets through of light that comes straight
/// at it: over the windows the sun faces, each with the light that lands on it. 1: the
/// sun faces none.
pub fn glass_for_sun(scene: &Scene, sun: V3) -> f64 {
    let (mut all, mut passed) = (0.0, 0.0);
    for w in scene.windows.iter().filter(|w| w.open && w.passes > 0.0) {
        let toward = -dot(sun, w.normal);
        if toward > 1e-6 {
            let lands = toward * w.passes * len(super::indirect::cross(sub(w.corners[1], w.corners[0]), sub(w.corners[3], w.corners[0])));
            all += lands;
            passed += lands * at_angle(toward);
        }
    }
    if all > 0.0 { passed / all } else { 1.0 }
}

/// What the sun of a sky sends in through window `w`: its illuminance on the opening,
/// less what the walls of the opening, what stands outside, the glass and the blind
/// stop, times its area, lx·m².
pub fn sun_entering(scene: &Scene, sky: Sky, w: &Window) -> f64 {
    const PLACES: usize = 12;
    let Some((sun, beam)) = sky.sun() else { return 0.0 };
    let (u, v) = (sub(w.corners[1], w.corners[0]), sub(w.corners[3], w.corners[0]));
    // Behind the blind what that lets on: straight and scattered.
    let behind = w.screen.map(|screen| (screen, screen.passed(super::blind::slope(w, sun.map(|k| -k))).all()));
    let lit: f64 = (0..PLACES * PLACES)
        .map(|i| {
            let (s, t) = (((i % PLACES) as f64 + 0.5) / PLACES as f64, ((i / PLACES) as f64 + 0.5) / PLACES as f64);
            let on = behind.filter(|(screen, _)| screen.covers(t)).map_or(1.0, |(_, all)| all);
            super::sun::arrives(scene, w, [0, 1, 2].map(|k| w.corners[0][k] + u[k] * s + v[k] * t), sun) * on
        })
        .sum();
    beam * -dot(sun, w.normal) * lit / (PLACES * PLACES) as f64 * len(super::indirect::cross(u, v))
}

/// The light of the sky – and of its sun – at the points of the grid, on a plane seen
/// from above, percent or, at a moment, lux; 0 at the points that are no part of the
/// working plane.
pub fn direct(scene: &Scene, sky: Sky, grid: &Grid) -> Vec<f64> {
    let around = Outside::new(scene, sky);
    let points: Vec<usize> = (0..grid.inside.len()).collect();
    let (along, up) = ([grid.step[0], 0.0, 0.0], [0.0, grid.step[1], 0.0]);
    let glows: Vec<[f64; 2]> = scene.windows.iter().map(|w| glow(&around, w)).collect();
    crate::parallel::par_map(&points, |&i| {
        if !grid.inside[i] {
            return 0.0;
        }
        let q = grid.point(i);
        let (p, n) = ([q[0], q[1], scene.plane], [0.0, 0.0, 1.0]);
        scene.windows.iter().zip(&glows).map(|(w, glow)| through(&around, w, p, n, *glow) + sun_through(scene, sky, w, p, along, up, n)).sum()
    })
}

/// The light of the sky on each patch, percent or, at a moment, lux: window by window
/// the mean of four places of the patch, scaled so that the patches get what comes in
/// through that window. All of it lands: the room is closed. The light of the sun is
/// added the same way, from more places of each patch.
pub fn first_light(scene: &Scene, sky: Sky, patches: &[Patch]) -> Vec<f64> {
    first_light_parts(scene, sky, patches).0
}

/// [`first_light`], and the share of the light of the sky that comes in which comes
/// straight from it: the rest is sent on by the ground and by what stands outside. 0
/// where nothing comes in.
pub fn first_light_parts(scene: &Scene, sky: Sky, patches: &[Patch]) -> (Vec<f64>, f64) {
    first_light_in(&Outside::new(scene, sky), patches)
}

/// [`first_light_parts`] with the outside of the scene under its sky at hand.
pub fn first_light_in(around: &Outside, patches: &[Patch]) -> (Vec<f64>, f64) {
    let (scene, sky) = (around.scene, around.sky);
    let all: Vec<usize> = (0..patches.len()).collect();
    let mut received = vec![0.0; patches.len()];
    let mut came = [0.0; 2];
    for w in scene.windows.iter().filter(|w| w.open && w.passes > 0.0) {
        let scattered = glow(around, w);
        let mut of_one = crate::parallel::par_map(&all, |&j| {
            let p = &patches[j];
            let (along, up) = (sub(p.corners[1], p.corners[0]), sub(p.corners[3], p.corners[0]));
            [(-0.25, -0.25), (0.25, -0.25), (0.25, 0.25), (-0.25, 0.25)]
                .into_iter()
                .map(|(s, t)| {
                    let at = [0, 1, 2].map(|k| p.centre[k] + s * along[k] + t * up[k] + p.normal[k] * NUDGE);
                    through(around, w, at, p.normal, scattered) / 4.0
                })
                .sum::<f64>()
        });
        let [entering, straight] = entering_parts(around, w);
        came = [came[0] + entering, came[1] + straight];
        let landed: f64 = of_one.iter().zip(patches).map(|(e, p)| e * p.area).sum();
        if landed > 0.0 {
            of_one.iter_mut().for_each(|e| *e *= entering / landed);
        }
        received.iter_mut().zip(of_one).for_each(|(sum, e)| *sum += e);
        if sky.sun().is_none() {
            continue;
        }
        let mut of_sun = crate::parallel::par_map(&all, |&j| {
            let p = &patches[j];
            let at = [0, 1, 2].map(|k| p.centre[k] + p.normal[k] * NUDGE);
            sun_through(scene, sky, w, at, sub(p.corners[1], p.corners[0]), sub(p.corners[3], p.corners[0]), p.normal)
        });
        let landed: f64 = of_sun.iter().zip(patches).map(|(e, p)| e * p.area).sum();
        if landed > 0.0 {
            let entering = sun_entering(scene, sky, w);
            of_sun.iter_mut().for_each(|e| *e *= entering / landed);
        }
        received.iter_mut().zip(of_sun).for_each(|(sum, e)| *sum += e);
    }
    (received, if came[0] > 0.0 { (came[1] / came[0]).clamp(0.0, 1.0) } else { 0.0 })
}

/// A window of a room as the daylight calculation takes it.
#[derive(Clone, Debug, PartialEq)]
pub struct Pane {
    /// The item of a window in a wall, or the roof window.
    pub id: u64,
    /// The wall it is in, counted from 1; 0: a roof window.
    pub wall: usize,
    /// Its width and its height (a roof window: its length up the slope), mm.
    pub size: [f32; 2],
    /// Light transmittance of its glass and the share of its opening that is frame.
    pub transmittance: f32,
    pub frame: f32,
    /// The transmittance and the frame share are typed for this window.
    pub typed: [bool; 2],
    /// The sky is seen through it: no other room of the level lies behind its wall.
    pub open: bool,
    /// The corners of its opening (x and z of the floor plan and the height, m) and the
    /// direction into the room.
    pub corners: [V3; 4],
    pub normal: V3,
    /// How deep its opening is: the thickness of the outer walls of the room, or of
    /// the roof it is in, mm.
    pub depth: f32,
    /// Its blind.
    pub blind: Option<Blind>,
}

impl Pane {
    /// The share of the daylight on its opening that comes through, with `dirt` the
    /// share dirt on the glass leaves.
    pub fn passes(&self, dirt: f32) -> f64 {
        f64::from(self.transmittance * (1.0 - self.frame) * dirt)
    }
}

/// A share a part states: `0.7`, `0,7` or `70 %`.
fn share(text: &str) -> Option<f32> {
    let text = text.trim().replace(',', ".");
    let end = text.find(|c: char| !(c.is_ascii_digit() || c == '.')).unwrap_or(text.len());
    let value: f32 = text[..end].parse().ok()?;
    let value = if text[end..].trim_start().starts_with('%') { value / 100.0 } else { value };
    (0.0..=1.0).contains(&value).then_some(value)
}

/// The light transmittance and the frame share part `part` states in its technical
/// data (`Light transmittance: 70 %`, `Frame share: 30 %`).
pub fn stated(part: &Part) -> [Option<f32>; 2] {
    [part.tech_value("Light transmittance").and_then(share).filter(|v| *v > 0.0), part.tech_value("Frame share").and_then(share).filter(|v| *v < 1.0)]
}

/// The transmittance and the frame share of a window: typed, else of its part, else
/// the usual values; and which of them are typed.
fn glazing(prj: &Project, typed: [Option<f32>; 2], part: &str) -> (f32, f32, [bool; 2]) {
    let of_part = if part.is_empty() { [None; 2] } else { panel::part_by_number(prj, part).map_or([None; 2], stated) };
    (typed[0].or(of_part[0]).unwrap_or(TRANSMITTANCE), typed[1].or(of_part[1]).unwrap_or(FRAME), typed.map(|v| v.is_some()))
}

/// The windows of room `ri`: those in its walls in the order of its items, then the
/// roof windows over it. Windows in inner walls look into the room itself and are none.
pub fn panes(prj: &Project, ri: usize) -> Vec<Pane> {
    let Some(e) = prj.layout.enclosures.get(ri).filter(|e| e.is_room()) else { return Vec::new() };
    let poses = panel::site_poses(prj);
    let Some(pose) = poses.get(ri) else { return Vec::new() };
    let mut out = Vec::new();
    for it in e.items.iter().filter(|i| i.opening == Opening::Window) {
        let Face::Wall(n) = it.face else { continue };
        let Some(wall) = panel::side(e, it.face) else { continue };
        let (s, r, sill) = (wall.start(), wall.right(), e.height - it.y - it.h);
        let at = |along: f32, height: f32| [f64::from(s[0] + r[0] * along) * MM, f64::from(s[1] + r[1] * along) * MM, f64::from(height) * MM];
        // Another room of the level behind the wall: a window into it, not to the sky.
        let middle = it.x + it.w / 2.0;
        let behind = [s[0] + r[0] * middle - wall.normal[0] * (e.wall() + BEHIND), s[1] + r[1] * middle - wall.normal[1] * (e.wall() + BEHIND)];
        let open = !room_at(&prj.layout, &poses, ri, pose.apply([behind[0], 0.0, behind[1]]));
        let typed = e.glazings.iter().find(|g| g.item == it.id).map_or([None; 2], |g| [g.transmittance, g.frame]);
        let (transmittance, frame, typed) = glazing(prj, typed, &it.part);
        out.push(Pane {
            id: it.id,
            wall: usize::from(n) + 1,
            size: [it.w, it.h],
            transmittance,
            frame,
            typed,
            open,
            corners: [at(it.x, sill), at(it.x + it.w, sill), at(it.x + it.w, sill + it.h), at(it.x, sill + it.h)],
            normal: [f64::from(wall.normal[0]), f64::from(wall.normal[1]), 0.0],
            depth: e.lighting.reveal.max(0.0),
            blind: e.blinds.iter().find(|b| b.item == it.id).copied(),
        });
    }
    let roofs_of = panel::buildings::building_of(&prj.layout, ri).map(|bi| &prj.layout.buildings[bi].roofs);
    for (roof, window, quad) in roofs::room_windows(prj, &poses, ri) {
        let Some(over) = roofs_of.and_then(|r| r.get(roof)) else { continue };
        let Some(w) = over.windows.get(window) else { continue };
        let corners = quad.map(|q| [f64::from(q[0]) * MM, f64::from(q[2]) * MM, f64::from(q[1]) * MM]);
        let across = super::indirect::cross(sub(corners[1], corners[0]), sub(corners[3], corners[0]));
        let size = len(across);
        if size <= 0.0 {
            continue;
        }
        // Into the room is down.
        let normal = across.map(|k| if across[2] > 0.0 { -k / size } else { k / size });
        let (transmittance, frame, typed) = glazing(prj, [w.transmittance, w.frame], &w.part);
        out.push(Pane { id: w.id, wall: 0, size: [w.width, w.length], transmittance, frame, typed, open: true, corners, normal, depth: over.thickness.max(0.0) + RECESS, blind: w.blind });
    }
    out
}

/// The windows of room `ri` for a scene, with their blinds as they are lowered where
/// the scene has them (`blinds`).
pub fn windows(prj: &Project, ri: usize, blinds: bool) -> Vec<Window> {
    let dirt = prj.layout.enclosures.get(ri).map_or(1.0, |e| e.lighting.glass_dirt);
    let screen = |p: &Pane| p.blind.filter(|_| blinds).and_then(|b| super::blind::Screen::of(&b));
    panes(prj, ri).into_iter().map(|p| Window { id: p.id, corners: p.corners, normal: p.normal, passes: p.passes(dirt), open: p.open, depth: f64::from(p.depth) * MM, screen: screen(&p) }).collect()
}

/// Types the light transmittance of the glass (above 0 to 1) and the share that is
/// frame (0 to less than 1) of window `id` – a window in a wall of a room or a roof
/// window; `None` keeps a value, `reset` takes both back to what its part or the usual
/// values say first.
pub fn set_glazing(prj: &mut Project, id: u64, transmittance: Option<f32>, frame: Option<f32>, reset: bool) -> Result<(), String> {
    if transmittance.is_some_and(|v| !(v > 0.0 && v <= 1.0)) {
        return Err(tr("The light transmittance of a glass is above 0 and at most 1").to_string());
    }
    if frame.is_some_and(|v| !(0.0..1.0).contains(&v)) {
        return Err(tr("The frame takes 0 to less than 1 of a window").to_string());
    }
    let change = |now: [Option<f32>; 2]| {
        let now = if reset { [None; 2] } else { now };
        [transmittance.or(now[0]), frame.or(now[1])]
    };
    if let Some(w) = prj.layout.buildings.iter_mut().flat_map(|b| b.roofs.iter_mut()).flat_map(|r| r.windows.iter_mut()).find(|w| w.id == id) {
        [w.transmittance, w.frame] = change([w.transmittance, w.frame]);
        return Ok(());
    }
    let is_window = |i: &panel::PanelItem| i.id == id && i.opening == Opening::Window;
    let e = prj.layout.enclosures.iter_mut().find(|e| e.is_room() && e.items.iter().any(is_window)).ok_or_else(|| tr_fmt!("No window {}", id))?;
    let [transmittance, frame] = change(e.glazings.iter().find(|g| g.item == id).map_or([None; 2], |g| [g.transmittance, g.frame]));
    // The glass of windows that are gone goes with it.
    let items: Vec<u64> = e.items.iter().map(|i| i.id).collect();
    e.glazings.retain(|g| g.item != id && items.contains(&g.item));
    if transmittance.is_some() || frame.is_some() {
        e.glazings.push(Glazing { item: id, transmittance, frame });
    }
    Ok(())
}

/// The daylight factor that gives [`LEVEL`] at the illuminance outside that half of
/// the daylight hours of a year reach on the plot, percent; `None`: the plot does not
/// state it.
pub fn of_place(day: &Daylight) -> Option<f32> {
    (day.median > 0.0).then(|| (100.0 * LEVEL / day.median).min(100.0))
}

/// The daylight factor half of the working plane of a room has to reach, percent: its
/// typed one, else, where its use asks for daylight, that of the place ([`of_place`])
/// or that of the use; 0: none is asked for.
pub fn target(day: &Daylight, l: &RoomLighting) -> f32 {
    if l.daylight > 0.0 {
        return l.daylight;
    }
    let of_use = use_of(&l.usage).map_or(0.0, |u| u.daylight);
    if of_use > 0.0 { of_place(day).unwrap_or(of_use) } else { 0.0 }
}

/// The rooms a daylight factor is asked of.
pub fn rooms(prj: &Project) -> Vec<usize> {
    prj.layout.enclosures.iter().enumerate().filter(|(_, e)| e.is_room() && target(&prj.layout.daylight, &e.lighting) > 0.0).map(|(ri, _)| ri).collect()
}

/// Types the illuminance outside the rooms are shown at beside their luminaires
/// (above 0) and the illuminance half of the daylight hours of a year reach on the
/// plot (0: not known), lx; `None` keeps a value.
pub fn set_daylight(prj: &mut Project, outside: Option<f32>, median: Option<f32>) -> Result<(), String> {
    if outside.is_some_and(|v| !(v > 0.0 && v.is_finite())) {
        return Err(tr("The illuminance outside is above 0").to_string());
    }
    if median.is_some_and(|v| !(v >= 0.0 && v.is_finite())) {
        return Err(tr("The median illuminance outside is 0 or above").to_string());
    }
    let day = &mut prj.layout.daylight;
    (day.outside, day.median) = (outside.unwrap_or(day.outside), median.unwrap_or(day.median));
    Ok(())
}

/// The daylight factors of room `ri` under the overcast sky; `None` if it is no room.
pub fn calculate(prj: &Project, ri: usize) -> Option<Calculation> {
    super::scene::daylight(prj, ri).map(|s| super::result::calculate(&s))
}

/// The daylight of room `ri` at the moment of the plot, lx; `None` if it is no room or
/// the plot has no place for its sun.
pub fn calculate_at_moment(prj: &Project, ri: usize) -> Option<Calculation> {
    super::scene::moment(prj, ri).map(|s| super::result::calculate(&s))
}

/// The share of the working plane of `c` that has at least `value`.
pub fn share_above(c: &Calculation, value: f64) -> f64 {
    let on = c.grid.points();
    if on.is_empty() { 0.0 } else { on.iter().filter(|&&i| f64::from(c.values[i]) >= value).count() as f64 / on.len() as f64 }
}

/// Whether the daylight of `c` reaches the daylight factor `target` (percent): at least
/// [`SHARE`] of the working plane has it.
pub fn meets(c: &Calculation, target: f32) -> bool {
    share_above(c, f64::from(target)) >= SHARE
}

/// A plot that is shown at a moment and has no place for its sun, and rooms that ask
/// for a daylight factor of their own and do not have it: a room without a window to
/// the sky, and one whose working plane stays below it. What a use alone
/// asks for is a guide value: the report says whether it is reached, no warning does.
pub fn problems(prj: &Project) -> Vec<Issue> {
    let mut out = super::sun::problems(prj);
    for ri in panel::rooms(&prj.layout) {
        let e = &prj.layout.enclosures[ri];
        let asked = e.lighting.daylight;
        if asked <= 0.0 {
            continue;
        }
        if !panes(prj, ri).iter().any(|p| p.open) {
            out.push(crate::issue!(Severity::Warning, None, "Room {} asks for a daylight factor of {} % and has no window to the sky", e.name, written(f64::from(asked))));
        } else if let Some(c) = calculate(prj, ri).filter(|c| !meets(c, asked)) {
            out.push(crate::issue!(Severity::Warning, None, "Room {} asks for a daylight factor of {} %: half of its working plane reaches {} %", e.name, written(f64::from(asked)), written(c.median)));
        }
    }
    out
}

/// A daylight factor as it is written, without its sign: a decimal below ten.
pub fn written(percent: f64) -> String {
    if percent >= 9.95 { format!("{percent:.0}") } else { format!("{percent:.1}") }
}

#[cfg(test)]
mod tests;

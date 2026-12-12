//! Glare from the windows: the daylight glare probability of Wienold and Christoffersen
//! for someone at a seat who looks one way,
//!
//! DGP = 5.87·10⁻⁵ · Ev + 0.092 · log10(1 + Σ L² · ω / (Ev^1.87 · P²)) + 0.159
//!
//! with Ev the illuminance at the eyes, lx, and for every glare source L its luminance,
//! cd/m², ω the solid angle it is seen under, sr, and P its position index: Guth's above
//! the line of sight ([`super::glare::position_index`]), Iwata's below it, at most 16.
//! The constants are those of `evalglare` (version 3.06), the program of Radiance their
//! author keeps; a probability above 1 is 1. The program's correction for little light
//! at the eyes is an option there and is left out here, as it is by default there.
//!
//! The glare sources are the pieces of the windows a seat sees – the sky, the ground and
//! what stands outside behind them, and the blinds that cover them – and the sun where
//! it is seen. The surfaces of the room count only in Ev. As in the rating of the
//! luminaires the windows are as new: the dirt on the glass is left out. Of the
//! directions of view of a seat the worst counts ([`super::glare::seats`]).
//!
//! The classes are those Wienold (2009, "Dynamic daylight glare evaluation") draws from
//! the ratings of people in test rooms: up to [`IMPERCEPTIBLE`] the glare is not
//! noticed, up to [`PERCEPTIBLE`] noticed, up to [`DISTURBING`] disturbing, above it
//! intolerable.
//!
//! Over a year the simplified form from the illuminance at the eyes alone of the same
//! paper, DGPs = 6.22·10⁻⁵ · Ev + 0.184 ([`simplified`]), which holds only while no sun
//! is seen: an hour in which the sun is seen from a seat counts as glare there. The year
//! gives each seat the share of its hours of use with glare that disturbs, above
//! [`PERCEPTIBLE`] ([`super::year::Year::glare`]).

use super::daylight::{self, Sky};
use super::glare::{self, Seat};
use super::indirect::{cross, dot, Radiosity};
use super::outside::Outside;
use super::scene::Scene;
use super::visibility::V3;
use openecraft_i18n::tr_const;
use std::f64::consts::PI;

/// The largest daylight glare probability of glare that is not noticed.
pub const IMPERCEPTIBLE: f64 = 0.35;
/// The largest daylight glare probability of glare that is noticed but does not disturb.
pub const PERCEPTIBLE: f64 = 0.40;
/// The largest daylight glare probability of glare that disturbs but can be borne.
pub const DISTURBING: f64 = 0.45;
/// The largest position index.
const MOST: f64 = 16.0;
/// The largest piece of a window taken as one glare source, sr.
const LARGEST: f64 = 0.005;
/// The radius of the sun as it is seen, degrees.
const SUN_RADIUS: f64 = 0.2666;

/// How a daylight glare probability is felt.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Class {
    Imperceptible,
    Perceptible,
    Disturbing,
    Intolerable,
}

impl Class {
    /// The class of the daylight glare probability `dgp`.
    pub fn of(dgp: f64) -> Class {
        if dgp <= IMPERCEPTIBLE {
            Class::Imperceptible
        } else if dgp <= PERCEPTIBLE {
            Class::Perceptible
        } else if dgp <= DISTURBING {
            Class::Disturbing
        } else {
            Class::Intolerable
        }
    }

    /// Machine readable name.
    pub fn key(self) -> &'static str {
        match self {
            Class::Imperceptible => "imperceptible",
            Class::Perceptible => "perceptible",
            Class::Disturbing => "disturbing",
            Class::Intolerable => "intolerable",
        }
    }

    /// Its name in English; translate with `tr` where it is shown.
    pub fn name(self) -> &'static str {
        match self {
            Class::Imperceptible => tr_const!("imperceptible"),
            Class::Perceptible => tr_const!("perceptible"),
            Class::Disturbing => tr_const!("disturbing"),
            Class::Intolerable => tr_const!("intolerable"),
        }
    }
}

/// The daylight glare probability at an illuminance `eye` at the eyes, lx, with the
/// glare sources summed up in `sources` (Σ L² · ω / P²).
pub fn probability(eye: f64, sources: f64) -> f64 {
    if eye <= 0.0 {
        return 0.0;
    }
    let dgp = 5.87e-5 * eye + 0.159 + if sources > 0.0 { 0.092 * (1.0 + sources / eye.powf(1.87)).log10() } else { 0.0 };
    dgp.min(1.0)
}

/// The simplified daylight glare probability from the illuminance `eye` at the eyes
/// alone, lx; only where no sun is seen.
pub fn simplified(eye: f64) -> f64 {
    if eye <= 0.0 { 0.0 } else { (6.22e-5 * eye + 0.184).min(1.0) }
}

/// The position index of a glare source that lies `ahead` along the line of sight,
/// `side` beside it and `above` it (any unit, `ahead` above 0): Guth's above the line
/// of sight, Iwata's below it, with the angle σ between the line of sight and the
/// source and its angle τ from straight above the line of sight, at most 16.
pub fn position_index(ahead: f64, side: f64, above: f64) -> f64 {
    if above >= 0.0 {
        return glare::position_index(ahead, side, above).min(MOST);
    }
    let r = (ahead * ahead + side * side + above * above).sqrt();
    let sigma = (ahead / r).clamp(-1.0, 1.0).acos();
    let tau = side.abs().atan2(above);
    let beta = (sigma.tan() * (1.0 + 0.3225 * tau.cos().powi(2)).sqrt()).atan().to_degrees();
    (6.49e-3 * beta + 21.0e-5 * beta * beta).exp().min(MOST)
}

/// The solid angle of the sun as it is seen, sr.
pub fn sun_angle() -> f64 {
    2.0 * PI * (1.0 - SUN_RADIUS.to_radians().cos())
}

/// The sun as a glare source, L² · ω / P², where it gives eyes that look along `view`
/// (a normal and a direction to the side) `lux` on a plane that faces it from
/// `towards`; 0 behind the eyes.
pub fn sun_source(towards: V3, view: (V3, V3), lux: f64) -> f64 {
    let ahead = dot(towards, view.0);
    if ahead <= 0.0 || lux <= 0.0 {
        return 0.0;
    }
    let p = position_index(ahead, dot(towards, view.1), towards[2]);
    lux * lux / sun_angle() / (p * p)
}

/// The daylight glare probability of an hour of the year from the illuminance `eye` at
/// the eyes, lx, and the sun as a glare source ([`sun_source`], 0 where it is not
/// seen): the simplified one, or where the sun is seen the full one with the sun as its
/// only source, whichever is larger.
pub fn of_hour(eye: f64, sun: f64) -> f64 {
    if sun > 0.0 { probability(eye, sun).max(simplified(eye)) } else { simplified(eye) }
}

/// The glare at a seat: its worst direction of view.
#[derive(Clone, Debug, PartialEq)]
pub struct SeatGlare {
    /// The observer it stands for; 0: an assumed one.
    pub id: u64,
    pub name: String,
    /// The eyes: x and z of the floor plan and their height, m.
    pub at: [f32; 3],
    /// The direction of view of the probability.
    pub view: [f32; 2],
    /// The daylight glare probability, 0 to 1.
    pub dgp: f64,
    /// The illuminance at the eyes, lx.
    pub eye: f64,
    /// The sun is seen.
    pub sun: bool,
}

impl SeatGlare {
    pub fn class(&self) -> Class {
        Class::of(self.dgp)
    }
}

/// The glare from the windows of a room at a moment.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct WindowGlare {
    pub seats: Vec<SeatGlare>,
    /// The seats are assumed ones: the room has no observers.
    pub assumed: bool,
}

/// The glare from the windows at a seat over a year.
#[derive(Clone, Debug, PartialEq)]
pub struct SeatShare {
    /// The observer it stands for; 0: an assumed one.
    pub id: u64,
    pub name: String,
    /// The eyes: x and z of the floor plan and their height, m.
    pub at: [f32; 3],
    /// The share of the hours of use with glare that disturbs, above [`PERCEPTIBLE`]
    /// in its worst direction of view, 0 to 1.
    pub share: f64,
}

/// The glare from the windows of a room over a year.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct GlareYear {
    pub seats: Vec<SeatShare>,
    /// The seats are assumed ones: the room has no observers.
    pub assumed: bool,
}

impl GlareYear {
    /// The seat with the most hours of glare.
    pub fn worst(&self) -> Option<&SeatShare> {
        self.seats.iter().max_by(|a, b| a.share.total_cmp(&b.share))
    }
}

impl WindowGlare {
    /// The seat with the most glare.
    pub fn worst(&self) -> Option<&SeatGlare> {
        self.seats.iter().max_by(|a, b| a.dgp.total_cmp(&b.dgp))
    }

    /// The glare of observer `id`.
    pub fn of(&self, id: u64) -> Option<&SeatGlare> {
        self.seats.iter().find(|s| s.id == id && id != 0)
    }
}

/// The directions of view of a seat as normals of the eyes, and a direction to the
/// side of each.
pub fn views(seat: &Seat) -> Vec<(V3, V3)> {
    seat.views.iter().map(|v| ([v[0], v[1], 0.0], cross([v[0], v[1], 0.0], [0.0, 0.0, 1.0]))).collect()
}

/// The share of the light of a sun towards `sun` (on a plane that faces it) that eyes
/// at `eye` that look along `view` get straight through the windows of `scene`: what
/// the glass and the blinds let through; 0 where it is not seen or behind the eyes.
pub fn sun_at_eye(scene: &Scene, sun: V3, eye: V3, view: V3) -> f64 {
    let facing = dot(view, sun);
    if facing <= 0.0 {
        return 0.0;
    }
    scene.windows.iter().map(|w| super::sun::shines(scene, w, eye, sun)).sum::<f64>()
}

/// The glare sources seen from `eye` along `view` (a normal and a direction to the
/// side), summed up as Σ L² · ω / P²: the pieces of the windows and the sun – its
/// direction, its illuminance on a plane that faces it, lx, and the share of that the
/// eyes get ([`sun_at_eye`]).
fn sources(around: &Outside, glows: &[[f64; 2]], eye: V3, view: (V3, V3), sun: Option<(V3, f64, f64)>) -> f64 {
    let (n, side) = view;
    let mut sum = 0.0;
    let mut add = |toward: V3, angle: f64, luminance: f64| {
        let ahead = dot(toward, n);
        if ahead > 0.0 && luminance > 0.0 {
            let p = position_index(ahead, dot(toward, side), toward[2]);
            sum += luminance * luminance * angle / (p * p);
        }
    };
    for (w, glow) in around.scene.windows.iter().zip(glows) {
        daylight::window_pieces(around, w, eye, *glow, LARGEST, &mut |toward, angle, shine| add(toward, angle, shine / PI));
    }
    sum + sun.map_or(0.0, |(towards, beam, share)| sun_source(towards, view, beam * share))
}

/// The glare at one seat at a moment: its worst view.
fn seat_glare(scene: &Scene, around: &Outside, glows: &[[f64; 2]], room: &Radiosity, seat: &Seat) -> Option<SeatGlare> {
    let views = views(seat);
    let normals: Vec<V3> = views.iter().map(|v| v.0).collect();
    let reflected = room.facing(scene, seat.at, &normals);
    let sky = around.sky;
    let mut worst: Option<SeatGlare> = None;
    for ((view, plane), reflected) in seat.views.iter().zip(&views).zip(reflected) {
        let n = plane.0;
        let from_windows: f64 = scene.windows.iter().zip(glows).map(|(w, glow)| daylight::through(around, w, seat.at, n, *glow)).sum();
        let sun = sky.sun().map(|(towards, beam)| (towards, beam, sun_at_eye(scene, towards, seat.at, n)));
        let from_sun = sun.map_or(0.0, |(towards, beam, share)| beam * share * dot(n, towards).max(0.0));
        let eye = from_windows + from_sun + reflected;
        let dgp = probability(eye, sources(around, glows, seat.at, *plane, sun));
        if worst.as_ref().is_none_or(|w| dgp > w.dgp) {
            let seen = sun.is_some_and(|s| s.2 > 0.0);
            worst = Some(SeatGlare { id: seat.id, name: seat.name.clone(), at: seat.at.map(|v| v as f32), view: view.map(|v| v as f32), dgp, eye, sun: seen });
        }
    }
    worst
}

/// The glare from the windows of a scene at a moment, whose reflected light `room`
/// holds. `None` once `cancelled` says so; an empty one where the scene has no sky.
pub fn rate(scene: &Scene, room: &Radiosity, cancelled: &(dyn Fn() -> bool + Sync)) -> Option<WindowGlare> {
    let Some(sky) = scene.sky.filter(|s| matches!(s, Sky::At(_) | Sky::Hour(_))) else { return Some(WindowGlare::default()) };
    let around = Outside::new(scene, sky);
    let glows: Vec<[f64; 2]> = scene.windows.iter().map(|w| daylight::glow(&around, w)).collect();
    let (places, assumed) = glare::seats(scene);
    let rated = crate::parallel::par_map(&places, |seat| if cancelled() { None } else { seat_glare(scene, &around, &glows, room, seat) });
    if cancelled() {
        return None;
    }
    Some(WindowGlare { seats: rated.into_iter().flatten().collect(), assumed })
}

#[cfg(test)]
mod tests;

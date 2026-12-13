//! Glare of the luminaires of a room: the unified glare rating (as CIE 117 gives it) for
//! someone at a place who looks one way,
//!
//! UGR = 8 · log10(0.25 / Lb · Σ L² · ω / p²)
//!
//! with Lb the luminance of the background (the reflected light at the eye over π) and,
//! for every luminous part in the field of view, L its luminance towards the eye, ω the
//! solid angle it is seen under and p its position index after Guth
//! ([`position_index`]): 1 on the line of sight, larger the further a part lies from it.
//! A luminaire is taken part by part ([`super::direct::pieces`]), and a part nothing
//! stands in front of counts ([`super::visibility`]). The values are those of the new
//! installation: glare is at its worst then.
//!
//! The rating of a room is the worst of its observers ([`Observer`]: a place, the
//! height of the eyes and a direction of view). A room without any gets seats on a grid
//! that look along both axes of the room, both ways ([`seats`]).
//!
//! The rating is made for luminaires that shine down from a luminous area of
//! [`SMALLEST`] to [`LARGEST`] m² (the range CIE 147 names). Outside it a room is not
//! rated ([`Unrated`]) rather than given a wrong number.

use super::direct::pieces;
use super::grid::{distance, free, inside};
use super::indirect::Radiosity;
use super::scene::{Light, Scene, V2};
use super::visibility::{sees, V3};
use crate::model::Project;
use crate::panel::{self, Enclosure};
use openecraft_i18n::{tr, tr_const, tr_fmt};
use std::f64::consts::PI;

pub use crate::model::lighting::Observer;

/// Height of the eyes of someone seated and of someone standing, mm.
pub const SEATED: f32 = 1200.0;
pub const STANDING: f32 = 1700.0;
/// The luminous areas the rating is made for, m².
pub const SMALLEST: f64 = 0.005;
pub const LARGEST: f64 = 1.5;
/// A luminaire that sends less than this share of its light downwards is an indirect
/// one: its glare is the bright ceiling, which the rating does not see.
pub const INDIRECT: f64 = 0.1;
/// The field of view the position index is known for: a part up to this many times as
/// high above the eye, and as far to the side, as it lies ahead.
pub const HIGH: f64 = 1.9;
pub const WIDE: f64 = 3.0;
/// Assumed seats: their distance at least, m, how far they keep from the walls and how
/// many there are at most.
const SEAT_STEP: f64 = 1.5;
const SEAT_MARGIN: f64 = 0.4;
const MAX_SEATS: usize = 64;

/// Why a room has no glare rating.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Unrated {
    /// No luminaire shines in the room.
    NoLight,
    /// The light distribution or the luminous area of a luminaire is not known.
    Unknown,
    /// A luminaire is smaller than the rating is made for.
    Small,
    /// A luminaire is larger than the rating is made for.
    Large,
    /// A luminaire lights the room by way of the ceiling.
    Indirect,
    /// No light is reflected to the eyes: there is no background to compare with.
    Dark,
    /// There is no place for a seat in the room.
    NoSeat,
}

impl Unrated {
    pub fn key(self) -> &'static str {
        match self {
            Unrated::NoLight => "no_light",
            Unrated::Unknown => "unknown",
            Unrated::Small => "small",
            Unrated::Large => "large",
            Unrated::Indirect => "indirect",
            Unrated::Dark => "dark",
            Unrated::NoSeat => "no_seat",
        }
    }

    /// English sentence, a catalog entry.
    pub fn text(self) -> &'static str {
        match self {
            Unrated::NoLight => tr_const!("Glare is not rated: no luminaire shines in the room"),
            Unrated::Unknown => tr_const!("Glare is not rated: the light distribution or the luminous area of a luminaire is not known"),
            Unrated::Small => tr_const!("Glare is not rated: a luminaire has a luminous area below 0.005 m², smaller than the rating is made for"),
            Unrated::Large => tr_const!("Glare is not rated: a luminaire has a luminous area above 1.5 m², larger than the rating is made for"),
            Unrated::Indirect => tr_const!("Glare is not rated: a luminaire lights the room by way of the ceiling"),
            Unrated::Dark => tr_const!("Glare is not rated: no light is reflected to the eyes"),
            Unrated::NoSeat => tr_const!("Glare is not rated: there is no place for a seat in the room"),
        }
    }
}

/// A place the glare is rated at and the ways someone looks there.
#[derive(Clone, Debug, PartialEq)]
pub struct Seat {
    /// The observer it stands for; 0: an assumed one.
    pub id: u64,
    pub name: String,
    /// The eyes: x and z of the floor plan and their height, m.
    pub at: V3,
    /// Directions of view in the floor plan, length 1.
    pub views: Vec<V2>,
}

/// The glare at a seat: its worst direction of view.
#[derive(Clone, Debug, PartialEq)]
pub struct SeatGlare {
    pub id: u64,
    pub name: String,
    /// The eyes: x and z of the floor plan and their height, m.
    pub at: [f32; 3],
    /// The direction of view the rating is for.
    pub view: [f32; 2],
    /// The rating; 0 with no luminaire in the field of view.
    pub ugr: f64,
    /// Luminance of the background, cd/m².
    pub background: f64,
}

/// The glare in a room.
#[derive(Clone, Debug, PartialEq)]
pub struct Glare {
    /// The seats with a rating.
    pub seats: Vec<SeatGlare>,
    /// The seats are assumed ones: the room has no observers.
    pub assumed: bool,
    pub unrated: Option<Unrated>,
    /// The largest rating the use of the room allows; 0: none.
    pub limit: f64,
}

impl Glare {
    /// The seat with the worst rating.
    pub fn worst(&self) -> Option<&SeatGlare> {
        self.seats.iter().max_by(|a, b| a.ugr.total_cmp(&b.ugr))
    }

    /// The rating of the room: that of its worst seat.
    pub fn ugr(&self) -> Option<f64> {
        self.worst().map(|s| s.ugr)
    }

    /// The rating of observer `id`.
    pub fn of(&self, id: u64) -> Option<&SeatGlare> {
        self.seats.iter().find(|s| s.id == id && id != 0)
    }

    /// Whether the room keeps to its limit; `None` without a rating or without a limit.
    pub fn meets(&self) -> Option<bool> {
        self.ugr().filter(|_| self.limit > 0.0).map(|u| within(u, self.limit))
    }
}

/// A rating keeps to a limit: both are compared as they are written, to one decimal.
pub fn within(ugr: f64, limit: f64) -> bool {
    (ugr * 10.0).round() <= (limit * 10.0).round()
}

/// The position index of a part that lies `ahead` along the line of sight, `side` beside
/// it and `above` it (any unit): Guth's index as a formula of the angle σ between the
/// line of sight and the part and the angle τ of the part from straight above the line
/// of sight, both in degrees.
pub fn position_index(ahead: f64, side: f64, above: f64) -> f64 {
    let r = (ahead * ahead + side * side + above * above).sqrt();
    if r <= 0.0 {
        return 1.0;
    }
    let sigma = (ahead / r).clamp(-1.0, 1.0).acos().to_degrees();
    let tau = side.abs().atan2(above).to_degrees();
    ((35.2 - 0.31889 * tau - 1.22 * (-2.0 * tau / 9.0).exp()) * 1e-3 * sigma + (21.0 + 0.26667 * tau - 0.002963 * tau * tau) * 1e-5 * sigma * sigma).exp()
}

/// The luminous area of a luminaire, m².
pub fn area(light: &Light) -> f64 {
    if light.round { PI / 4.0 * light.size[0] * light.size[0] } else { light.size[0] * light.size[1] }
}

/// What the luminaires of a scene say against a rating, before anyone looks at them.
pub fn unrated(scene: &Scene) -> Option<Unrated> {
    if scene.lights.is_empty() && scene.dark == 0 {
        return Some(Unrated::NoLight);
    }
    if scene.dark > 0 || scene.lights.iter().any(|l| l.estimated || area(l) <= 0.0) {
        return Some(Unrated::Unknown);
    }
    if scene.lights.iter().any(|l| area(l) < SMALLEST) {
        return Some(Unrated::Small);
    }
    if scene.lights.iter().any(|l| area(l) > LARGEST) {
        return Some(Unrated::Large);
    }
    let indirect = |l: &Light| f64::from(l.light.flux_between(0.0, 90.0)) < INDIRECT * f64::from(l.light.flux());
    scene.lights.iter().any(indirect).then_some(Unrated::Indirect)
}

/// What `light` adds to the sum of someone whose eyes are at `eye` and who looks along
/// `view`: L² · ω / p² of its parts in the field of view that are not hidden.
pub fn source(scene: &Scene, light: &Light, eye: V3, view: V2) -> f64 {
    let whole = area(light);
    if whole <= 0.0 {
        return 0.0;
    }
    let c90 = [light.c0[1], -light.c0[0]];
    let middle = ((light.at[0] - eye[0]).hypot(light.at[1] - eye[1])).hypot(light.at[2] - eye[2]);
    let parts = pieces(light, middle);
    let share = 1.0 / parts.len() as f64;
    parts
        .iter()
        .map(|o| {
            let at = [light.at[0] + o[0] * light.c0[0] + o[1] * c90[0], light.at[1] + o[0] * light.c0[1] + o[1] * c90[1], light.at[2]];
            let d = [at[0] - eye[0], at[1] - eye[1], at[2] - eye[2]];
            let (ahead, side, above) = (d[0] * view[0] + d[1] * view[1], d[0] * view[1] - d[1] * view[0], d[2]);
            if ahead <= 0.0 || above <= 0.0 || above > HIGH * ahead || side.abs() > WIDE * ahead || !sees(scene, eye, at) {
                return 0.0;
            }
            let r2 = d[0] * d[0] + d[1] * d[1] + d[2] * d[2];
            let r = r2.sqrt();
            // Towards the eye: the angle from straight down and the C plane, as the
            // light leaves the luminaire.
            let gamma = (above / r).clamp(-1.0, 1.0).acos().to_degrees();
            let c = (-d[0] * c90[0] - d[1] * c90[1]).atan2(-d[0] * light.c0[0] - d[1] * light.c0[1]).to_degrees().rem_euclid(360.0);
            let intensity = share * f64::from(light.light.intensity(c as f32, gamma as f32));
            // The luminous area faces down: from the eye it is seen foreshortened, a
            // luminaire seen almost edge on as the smallest area the rating knows.
            let seen = (share * whole * above / r).max(share * SMALLEST);
            let p = position_index(ahead, side, above);
            intensity * intensity / (seen * r2 * p * p)
        })
        .sum()
}

/// The rating from the sum of the luminaires and the luminance of the background; 0
/// with nothing in the field of view.
pub fn rating(sum: f64, background: f64) -> f64 {
    if sum <= 0.0 || background <= 0.0 { 0.0 } else { 8.0 * (0.25 * sum / background).log10() }
}

/// What observer number `index` of its room is called: its name, else its number.
pub fn observer_name(o: &Observer, index: usize) -> String {
    if o.name.trim().is_empty() { tr_fmt!("Observer {}", index + 1) } else { o.name.trim().to_string() }
}

/// The seats of a scene and whether they are assumed: its observers, each looking its
/// way; without any, seats on a grid at the height of seated eyes that look along both
/// axes of the room, both ways.
pub fn seats(scene: &Scene) -> (Vec<Seat>, bool) {
    if !scene.eyes.is_empty() {
        return (scene.eyes.iter().map(|e| Seat { id: e.id, name: e.name.clone(), at: e.at, views: vec![e.view] }).collect(), false);
    }
    let eye = f64::from(SEATED) / 1000.0;
    if scene.outline.len() < 3 || scene.height <= eye {
        return (Vec::new(), true);
    }
    let (mut lo, mut hi) = ([f64::INFINITY; 2], [f64::NEG_INFINITY; 2]);
    for q in &scene.outline {
        for k in 0..2 {
            lo[k] = lo[k].min(q[k]);
            hi[k] = hi[k].max(q[k]);
        }
    }
    let span = [hi[0] - lo[0], hi[1] - lo[1]];
    // Further apart in a large room, so that there are never too many.
    let mut step = SEAT_STEP.max((span[0] * span[1] / MAX_SEATS as f64).sqrt());
    let count = |len: f64, step: f64| ((len / step).round() as usize).max(1);
    while count(span[0], step) * count(span[1], step) > MAX_SEATS {
        step *= 1.05;
    }
    let (nx, nz) = (count(span[0], step), count(span[1], step));
    let places = |margin: f64| -> Vec<V2> {
        let n = scene.outline.len();
        (0..nx * nz)
            .map(|i| [lo[0] + ((i % nx) as f64 + 0.5) * span[0] / nx as f64, lo[1] + ((i / nx) as f64 + 0.5) * span[1] / nz as f64])
            .filter(|q| inside(&scene.outline, *q) && (0..n).all(|k| distance(scene.outline[k], scene.outline[(k + 1) % n], *q) >= margin))
            .filter(|q| !scene.blockers.iter().any(|b| inside(b, *q)) && free(scene, *q, eye))
            .collect()
    };
    // A narrow room has its seats nearer to the walls.
    let mut at = places(SEAT_MARGIN);
    if at.is_empty() {
        at = places(0.0);
    }
    let views = vec![[1.0, 0.0], [0.0, 1.0], [-1.0, 0.0], [0.0, -1.0]];
    (at.into_iter().map(|q| Seat { id: 0, name: String::new(), at: [q[0], q[1], eye], views: views.clone() }).collect(), true)
}

/// The glare at one seat: its worst view. `None` where no light is reflected to the eyes.
fn seat_glare(scene: &Scene, room: &Radiosity, seat: &Seat) -> Option<SeatGlare> {
    let normals: Vec<V3> = seat.views.iter().map(|v| [v[0], v[1], 0.0]).collect();
    let reflected = room.facing(scene, seat.at, &normals);
    let mut worst: Option<SeatGlare> = None;
    for (view, lux) in seat.views.iter().zip(reflected) {
        let background = lux / PI;
        if background <= 0.0 {
            continue;
        }
        let sum: f64 = scene.lights.iter().map(|l| source(scene, l, seat.at, *view)).sum();
        let ugr = rating(sum, background);
        if worst.as_ref().is_none_or(|w| ugr > w.ugr) {
            worst = Some(SeatGlare { id: seat.id, name: seat.name.clone(), at: seat.at.map(|v| v as f32), view: view.map(|v| v as f32), ugr, background });
        }
    }
    worst
}

/// Rates the glare of a scene whose reflected light `room` holds. `None` once
/// `cancelled` says so.
pub fn rate(scene: &Scene, room: &Radiosity, cancelled: &(dyn Fn() -> bool + Sync)) -> Option<Glare> {
    let limit = scene.glare_limit;
    if let Some(why) = unrated(scene) {
        return Some(Glare { seats: Vec::new(), assumed: scene.eyes.is_empty(), unrated: Some(why), limit });
    }
    let (places, assumed) = seats(scene);
    let rated = crate::parallel::par_map(&places, |seat| if cancelled() { None } else { seat_glare(scene, room, seat) });
    if cancelled() {
        return None;
    }
    let seats: Vec<SeatGlare> = rated.into_iter().flatten().collect();
    let unrated = seats.is_empty().then_some(if places.is_empty() { Unrated::NoSeat } else { Unrated::Dark });
    Some(Glare { seats, assumed, unrated, limit })
}

fn room(prj: &Project, ri: usize) -> Result<&Enclosure, String> {
    let e = prj.layout.enclosures.get(ri).ok_or_else(|| tr_fmt!("No enclosure {}", ri))?;
    if e.is_room() { Ok(e) } else { Err(tr_fmt!("{} is not a room", e.name)) }
}

/// Checks an observer of room `e` before it is kept.
pub fn check_observer(e: &Enclosure, o: &Observer) -> Result<(), String> {
    if !(o.eye >= 300.0 && o.eye < e.height) {
        return Err(tr_fmt!("The eyes of an observer are at least 300 mm above the floor and below the ceiling at {} mm", e.height));
    }
    if !o.angle.is_finite() || !panel::inside_outline(&panel::outline(e), [o.x, o.z]) {
        return Err(tr_fmt!("An observer has to stand in the floor plan of {}", e.name));
    }
    Ok(())
}

/// Puts an observer into room `ri` at `at` of the floor plan (`None`: the middle of the
/// room), seated and looking along x. Its id.
pub fn add_observer(prj: &mut Project, ri: usize, at: Option<[f32; 2]>) -> Result<u64, String> {
    let e = room(prj, ri)?;
    let [x, z] = at.unwrap_or_else(|| {
        let (lo, hi) = panel::bounds(&panel::outline(e));
        [(lo[0] + hi[0]) / 2.0, (lo[1] + hi[1]) / 2.0]
    });
    let o = Observer { x, z, eye: SEATED.min(e.height - 100.0), ..Observer::default() };
    check_observer(e, &o)?;
    let id = prj.new_id().max(1);
    prj.layout.enclosures[ri].observers.push(Observer { id, ..o });
    Ok(id)
}

/// The room (index) that has observer `id`.
pub fn room_of_observer(prj: &Project, id: u64) -> Option<usize> {
    panel::rooms(&prj.layout).into_iter().find(|&ri| prj.layout.enclosures[ri].observers.iter().any(|o| o.id == id))
}

/// Changes observer `id` of room `ri` by `change`; nothing is kept if the result does
/// not pass [`check_observer`].
pub fn set_observer(prj: &mut Project, ri: usize, id: u64, change: impl FnOnce(&mut Observer)) -> Result<(), String> {
    let e = room(prj, ri)?;
    let mut o = e.observers.iter().find(|o| o.id == id).cloned().ok_or_else(|| tr_fmt!("No observer {}", id))?;
    change(&mut o);
    o.id = id;
    o.angle = o.angle.rem_euclid(360.0);
    check_observer(e, &o)?;
    if let Some(slot) = prj.layout.enclosures[ri].observers.iter_mut().find(|o| o.id == id) {
        *slot = o;
    }
    Ok(())
}

/// Takes observer `id` out of room `ri`.
pub fn remove_observer(prj: &mut Project, ri: usize, id: u64) -> Result<(), String> {
    room(prj, ri)?;
    let e = &mut prj.layout.enclosures[ri];
    let before = e.observers.len();
    e.observers.retain(|o| o.id != id);
    if e.observers.len() == before { Err(tr_fmt!("No observer {}", id)) } else { Ok(()) }
}

/// How a rating is written: to one decimal, below 10 as "< 10" (no glare worth a number).
pub fn written(ugr: f64) -> String {
    if ugr < 10.0 { tr("< 10").to_string() } else { format!("{ugr:.1}") }
}

#[cfg(test)]
mod tests;

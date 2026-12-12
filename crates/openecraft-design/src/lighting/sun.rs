//! Where the sun stands over a plot at a moment, and where it shines into a room.
//!
//! **The place** ([`Place`]) is the latitude and the longitude of the reference point of
//! the plot and the direction of north there; the clocks run in the time zone typed
//! with the moment, else in that of the longitude ([`zone_of`]).
//!
//! **The position** ([`position`]) follows the solar position calculations of the NOAA
//! Global Monitoring Division: the equation of time and the declination as series of
//! the day of the year (Spencer), the hour angle from the clock, the longitude and the
//! zone. Sunrise and sunset ([`rise_and_set`]) are the moments the middle of the sun
//! stands 0.833° below the horizon, which is what the air bends its light by there plus
//! half its width. The series are good to a few tenths of a degree, the leap day is
//! left out.
//!
//! **In a room** the sun is a direction ([`in_room`]). It shines on a place where the
//! line from there towards it passes the opening of a window from its inner to its
//! outer end and nothing of the plot stands behind ([`shines`]). Where it lands on the
//! floor and the walls is drawn as patches ([`patches`]): what the opening of a window
//! lets through, carried on to the surfaces of a room without corners that point
//! inwards and without what stands in it; the values of the calculation know both. A
//! room has sun while it shines on the middle of the inner side of one of its windows
//! ([`hours`]), whatever its blinds do. A blind takes its share of the beam where the
//! line to the sun meets it ([`super::blind`]), and one that lets no sun straight
//! through ends the patch at its lower edge.

use super::daylight::Sky;
use super::indirect::{dot, sub};
use super::outside;
use super::scene::{Scene, Window, V2};
use super::visibility::{sees, V3};
use crate::issue::{Issue, Severity};
use crate::model::lighting::{Moment, Weather};
use crate::model::Project;
use crate::panel::{self, plot};
use openecraft_i18n::tr;
use std::f64::consts::PI;

/// The days of the months of a year without a leap day.
pub const DAYS: [u8; 12] = [31, 28, 31, 30, 31, 30, 31, 31, 30, 31, 30, 31];
/// How far the middle of the sun stands from the zenith when it rises or sets, degrees.
pub const RISING: f64 = 90.833;
/// The steps the hours of sun of a day are counted in, hours.
const STEP: f64 = 1.0 / 12.0;
/// How far a line of sight to a window ends in front of it, m.
const NUDGE: f64 = 1e-4;

/// The day of the year (1 to 365) of a day of a month; `None`: there is no such day.
pub fn day_of_year(month: u8, day: u8) -> Option<u32> {
    let days = *DAYS.get(usize::from(month).checked_sub(1)?)?;
    (1..=days).contains(&day).then(|| DAYS[..usize::from(month) - 1].iter().map(|d| u32::from(*d)).sum::<u32>() + u32::from(day))
}

/// Where a plot lies on the earth.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Place {
    /// Degrees north of the equator and east of Greenwich.
    pub latitude: f64,
    pub longitude: f64,
    /// What its clocks are ahead of UTC, hours.
    pub zone: f64,
}

/// The time zone a longitude lies in, hours ahead of UTC: 15° to the hour.
pub fn zone_of(longitude: f64) -> f64 {
    (longitude / 15.0).round()
}

/// The place of the plot of a project with the zone of its moment; `None`: its
/// reference point states no latitude and longitude.
pub fn place(prj: &Project) -> Option<Place> {
    let r = prj.layout.plot.reference.as_ref()?;
    let (latitude, longitude) = (r.latitude?, r.longitude?);
    Some(Place { latitude, longitude, zone: prj.layout.daylight.moment.zone.map_or_else(|| zone_of(longitude), f64::from) })
}

/// Where the sun stands in the sky.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Position {
    /// Degrees above the horizon; below it: negative.
    pub altitude: f64,
    /// Degrees clockwise from north: 90 in the east, 180 in the south.
    pub azimuth: f64,
}

impl Position {
    /// Towards the sun: east, north and up, length 1.
    pub fn direction(&self) -> V3 {
        let ((up, flat), (east, north)) = (self.altitude.to_radians().sin_cos(), self.azimuth.to_radians().sin_cos());
        [flat * east, flat * north, up]
    }
}

/// How far the year has come at an hour of a day, as an angle: a full turn in a year.
fn year(day: u32, hour: f64) -> f64 {
    2.0 * PI / 365.0 * (f64::from(day) - 1.0 + (hour - 12.0) / 24.0)
}

/// What a sundial is ahead of a clock that runs evenly, minutes.
pub fn equation_of_time(year: f64) -> f64 {
    229.18 * (0.000075 + 0.001868 * year.cos() - 0.032077 * year.sin() - 0.014615 * (2.0 * year).cos() - 0.040849 * (2.0 * year).sin())
}

/// How far north of the equator the sun stands, radians.
pub fn declination(year: f64) -> f64 {
    0.006918 - 0.399912 * year.cos() + 0.070257 * year.sin() - 0.006758 * (2.0 * year).cos() + 0.000907 * (2.0 * year).sin() - 0.002697 * (3.0 * year).cos() + 0.00148 * (3.0 * year).sin()
}

/// Where the sun stands over `place` on day `day` of the year at `hour` on its clocks.
pub fn position(place: &Place, day: u32, hour: f64) -> Position {
    let year = year(day, hour);
    // The time by the sun, minutes from its midnight, and the angle since its noon.
    let solar = hour * 60.0 + equation_of_time(year) + 4.0 * place.longitude - 60.0 * place.zone;
    let (angle, decl, lat) = ((solar / 4.0 - 180.0).to_radians(), declination(year), place.latitude.to_radians());
    let east = -decl.cos() * angle.sin();
    let north = lat.cos() * decl.sin() - lat.sin() * decl.cos() * angle.cos();
    let up = lat.sin() * decl.sin() + lat.cos() * decl.cos() * angle.cos();
    Position { altitude: up.clamp(-1.0, 1.0).asin().to_degrees(), azimuth: east.atan2(north).to_degrees().rem_euclid(360.0) }
}

/// When the sun rises and sets over `place` on day `day` of the year, hours on its
/// clocks; `None`: it stays up or down all day.
pub fn rise_and_set(place: &Place, day: u32) -> Option<[f64; 2]> {
    let year = year(day, 12.0);
    let (decl, lat) = (declination(year), place.latitude.to_radians());
    let cos = RISING.to_radians().cos() / (lat.cos() * decl.cos()) - lat.tan() * decl.tan();
    if !(-1.0..=1.0).contains(&cos) {
        return None;
    }
    let angle = cos.acos().to_degrees();
    let noon = 720.0 - 4.0 * place.longitude - equation_of_time(year) + 60.0 * place.zone;
    Some([(noon - 4.0 * angle) / 60.0, (noon + 4.0 * angle) / 60.0])
}

/// The direction `towards` (east, north, up) in the floor plan of room `ri`: x, z and
/// up; `None` if it is no room.
pub fn in_room(prj: &Project, ri: usize, towards: V3) -> Option<V3> {
    prj.layout.enclosures.get(ri).filter(|e| e.is_room())?;
    let pose = panel::site_poses(prj).get(ri).copied()?;
    let (east, north) = plot::axes(&plot::reference(&prj.layout));
    let plant = [towards[0] * east[0] + towards[1] * north[0], towards[2], towards[0] * east[1] + towards[1] * north[1]];
    let l = pose.unturn(plant.map(|v| v as f32));
    let v = [f64::from(l[0]), f64::from(l[2]), f64::from(l[1])];
    let size = dot(v, v).sqrt().max(1e-12);
    Some(v.map(|k| k / size))
}

/// The day of the year of a moment, or what is wrong with it.
pub fn checked(m: &Moment) -> Result<u32, String> {
    let day = day_of_year(m.month, m.day).ok_or_else(|| tr("The month is 1 to 12 and the day one of that month").to_string())?;
    if !(0.0..=24.0).contains(&m.hour) {
        return Err(tr("The time of day is 0 to 24 hours").to_string());
    }
    if m.zone.is_some_and(|z| !(-12.0..=14.0).contains(&z)) {
        return Err(tr("The time zone is -12 to 14 hours from UTC").to_string());
    }
    Ok(day)
}

/// Sets the moment the daylight of the plot is shown at; `None` keeps a value, a zone
/// of `Some(None)` is that of the longitude again.
pub fn set_moment(prj: &mut Project, date: Option<[u8; 2]>, hour: Option<f32>, zone: Option<Option<f32>>, sky: Option<Weather>) -> Result<(), String> {
    let mut m = prj.layout.daylight.moment;
    if let Some([month, day]) = date {
        (m.month, m.day) = (month, day);
    }
    (m.hour, m.zone, m.sky) = (hour.unwrap_or(m.hour), zone.unwrap_or(m.zone), sky.unwrap_or(m.sky));
    checked(&m)?;
    prj.layout.daylight.moment = m;
    Ok(())
}

/// A moment as it is written: its month and day ("06-21") and its time ("14:30").
pub fn written(m: &Moment) -> [String; 2] {
    [format!("{:02}-{:02}", m.month, m.day), clock(f64::from(m.hour))]
}

/// An hour of the day as a clock shows it ("06:05").
pub fn clock(hour: f64) -> String {
    let minutes = (hour.clamp(0.0, 24.0) * 60.0).round() as u32;
    format!("{:02}:{:02}", minutes / 60, minutes % 60)
}

/// Where the sun stands over the plot at its moment; `None`: the plot has no place.
pub fn of_moment(prj: &Project) -> Option<Position> {
    let m = &prj.layout.daylight.moment;
    Some(position(&place(prj)?, checked(m).ok()?, f64::from(m.hour)))
}

/// The plot is shown at a moment of its own and has no place on the earth for it.
pub fn problems(prj: &Project) -> Vec<Issue> {
    if prj.layout.daylight.moment.is_default() || place(prj).is_some() {
        return Vec::new();
    }
    vec![crate::issue!(Severity::Warning, None, "The daylight of the plot is set to a moment, and its reference point has no latitude and longitude: the sun cannot be placed")]
}

/// The share of the sun that window `w` lets through to place `p` when the sun stands
/// towards `sun` (length 1): what its glass passes at that angle and, where the line to
/// the sun meets its blind, what goes straight through that; 0 where the sun does not
/// shine on `p` through it.
pub fn shines(scene: &Scene, w: &Window, p: V3, sun: V3) -> f64 {
    let got = arrives(scene, w, p, sun);
    let Some(screen) = w.screen.filter(|_| got > 0.0) else { return got };
    let (toward, before) = (-dot(sun, w.normal), dot(w.normal, sub(p, w.corners[0])));
    let on = [0, 1, 2].map(|k| p[k] + sun[k] * before / toward);
    let v = sub(w.corners[3], w.corners[0]);
    if screen.covers(dot(sub(on, w.corners[0]), v) / dot(v, v)) { got * screen.straight(w, sun.map(|k| -k)) } else { got }
}

/// As [`shines`], before the blind of the window: what reaches its inner side.
pub fn arrives(scene: &Scene, w: &Window, p: V3, sun: V3) -> f64 {
    let toward = -dot(sun, w.normal);
    let before = dot(w.normal, sub(p, w.corners[0]));
    if !w.open || w.passes <= 0.0 || toward <= 1e-6 || before < -1e-9 {
        return 0.0;
    }
    let (u, v) = (sub(w.corners[1], w.corners[0]), sub(w.corners[3], w.corners[0]));
    let within = |q: V3| {
        let on = sub(q, w.corners[0]);
        (0.0..=1.0).contains(&(dot(on, u) / dot(u, u))) && (0.0..=1.0).contains(&(dot(on, v) / dot(v, v)))
    };
    // Where the line to the sun passes the inner and the outer end of the opening.
    let on = [0, 1, 2].map(|k| p[k] + sun[k] * before / toward);
    let outer = [0, 1, 2].map(|k| on[k] + sun[k] * w.depth / toward);
    if !within(on) || !within(outer) {
        return 0.0;
    }
    if before > NUDGE && !sees(scene, p, [0, 1, 2].map(|k| on[k] + w.normal[k] * NUDGE)) {
        return 0.0;
    }
    if outside::shaded(&scene.outside, outer, sun) { 0.0 } else { w.passes * super::daylight::at_angle(toward) }
}

/// The sun of a scene: the direction towards it and its illuminance on a plane that
/// faces it, lx; `None`: no sun shines in it.
pub fn of_scene(scene: &Scene) -> Option<(V3, f64)> {
    scene.sky.and_then(Sky::sun)
}

/// The part of the polygon `subject` that lies inside the polygon `by`, which has no
/// corner that points inwards.
fn clip(subject: &[V2], by: &[V2]) -> Vec<V2> {
    let turn: f64 = (0..by.len()).map(|i| (by[i], by[(i + 1) % by.len()])).map(|(a, b)| a[0] * b[1] - b[0] * a[1]).sum();
    let mut out = subject.to_vec();
    for i in 0..by.len() {
        let (a, b) = (by[i], by[(i + 1) % by.len()]);
        let side = |q: V2| ((b[0] - a[0]) * (q[1] - a[1]) - (b[1] - a[1]) * (q[0] - a[0])) * turn.signum();
        let from = std::mem::take(&mut out);
        for k in 0..from.len() {
            let (p, q) = (from[k], from[(k + 1) % from.len()]);
            let (sp, sq) = (side(p), side(q));
            if sp >= 0.0 {
                out.push(p);
            }
            if (sp >= 0.0) != (sq >= 0.0) {
                let t = sp / (sp - sq);
                out.push([p[0] + (q[0] - p[0]) * t, p[1] + (q[1] - p[1]) * t]);
            }
        }
    }
    out
}

fn area(poly: &[V2]) -> f64 {
    ((0..poly.len()).map(|i| (poly[i], poly[(i + 1) % poly.len()])).map(|(a, b)| a[0] * b[1] - b[0] * a[1]).sum::<f64>() / 2.0).abs()
}

/// Smallest patch of sunlight worth drawing, m².
const SMALLEST: f64 = 1e-4;

/// The part of the opening of window `w` the sun shines through, on its inner side;
/// `None`: none, or something outside stands before its middle.
fn lit(scene: &Scene, w: &Window, sun: V3) -> Option<[V3; 4]> {
    let toward = -dot(sun, w.normal);
    if !w.open || w.passes <= 0.0 || toward <= 1e-6 {
        return None;
    }
    let (u, v) = (sub(w.corners[1], w.corners[0]), sub(w.corners[3], w.corners[0]));
    // The outer end of the opening as the sun throws it on the inner one.
    let shift = [0, 1, 2].map(|k| (-sun[k] / toward - w.normal[k]) * w.depth);
    let part = |side: V3| {
        let by = dot(shift, side) / dot(side, side);
        [by.max(0.0), (1.0 + by).min(1.0)]
    };
    let (a, mut b) = (part(u), part(v));
    // A blind that lets no sun straight through ends the patch at its lower edge.
    if let Some(screen) = w.screen.filter(|s| s.straight(w, sun.map(|k| -k)) < 1e-3) {
        b[1] = b[1].min(screen.edge());
    }
    if a[1] - a[0] <= 1e-9 || b[1] - b[0] <= 1e-9 {
        return None;
    }
    let at = |s: f64, t: f64| [0, 1, 2].map(|k| w.corners[0][k] + u[k] * s + v[k] * t);
    let middle = at((a[0] + a[1]) / 2.0, (b[0] + b[1]) / 2.0);
    let outer = [0, 1, 2].map(|k| middle[k] + sun[k] * w.depth / toward);
    (!outside::shaded(&scene.outside, outer, sun)).then(|| [at(a[0], b[0]), at(a[1], b[0]), at(a[1], b[1]), at(a[0], b[1])])
}

/// Where the sun of a scene lands on the floor and on the walls of its room: the
/// outlines of the patches, x and z of the floor plan and the height, m.
pub fn patches(scene: &Scene) -> Vec<Vec<V3>> {
    let Some((sun, _)) = of_scene(scene).filter(|(s, beam)| s[2] > 1e-6 && *beam > 0.0) else { return Vec::new() };
    let mut out = Vec::new();
    for through in scene.windows.iter().filter_map(|w| lit(scene, w, sun)) {
        // On the floor.
        let thrown: Vec<V2> = through.iter().map(|c| [c[0] - sun[0] * c[2] / sun[2], c[1] - sun[1] * c[2] / sun[2]]).collect();
        let floor = clip(&scene.outline, &thrown);
        if area(&floor) > SMALLEST {
            out.push(floor.into_iter().map(|q| [q[0], q[1], 0.0]).collect());
        }
        // On each wall the light goes towards.
        for i in 0..scene.outline.len() {
            let (a, b) = (scene.outline[i], scene.outline[(i + 1) % scene.outline.len()]);
            let length = (b[0] - a[0]).hypot(b[1] - a[1]);
            if length < 1e-6 {
                continue;
            }
            let along = [(b[0] - a[0]) / length, (b[1] - a[1]) / length];
            let across = [-along[1], along[0]];
            let nears = -(across[0] * sun[0] + across[1] * sun[1]);
            if nears.abs() < 1e-9 {
                continue;
            }
            let far: Vec<f64> = through.iter().map(|c| (across[0] * (a[0] - c[0]) + across[1] * (a[1] - c[1])) / nears).collect();
            if far.iter().any(|t| *t <= 1e-6) {
                continue;
            }
            let thrown: Vec<V2> = through.iter().zip(&far).map(|(c, t)| [(c[0] - sun[0] * t - a[0]) * along[0] + (c[1] - sun[1] * t - a[1]) * along[1], c[2] - sun[2] * t]).collect();
            let wall = clip(&[[0.0, 0.0], [length, 0.0], [length, scene.height], [0.0, scene.height]], &thrown);
            if area(&wall) > SMALLEST {
                out.push(wall.into_iter().map(|q| [a[0] + along[0] * q[0], a[1] + along[1] * q[0], q[1]]).collect());
            }
        }
    }
    out
}

/// The sun shines into the room of `scene` when it stands towards `sun`: on the middle
/// of the inner side of one of its windows.
pub fn reaches(scene: &Scene, sun: V3) -> bool {
    sun[2] > 0.0 && scene.windows.iter().any(|w| shines(scene, w, [0, 1, 2].map(|k| (w.corners[0][k] + w.corners[1][k] + w.corners[2][k] + w.corners[3][k]) / 4.0), sun) > 0.0)
}

/// How long the sun shines into room `ri` on a day of a month when no cloud hides it,
/// hours; `None`: the plot has no place, there is no such day or it is no room.
pub fn hours(prj: &Project, ri: usize, month: u8, day: u8) -> Option<f64> {
    let (place, day) = (place(prj)?, day_of_year(month, day)?);
    let scene = super::scene::daylight(prj, ri)?;
    let [rise, set] = rise_and_set(&place, day).unwrap_or([0.0, 24.0]);
    let steps = ((set - rise) / STEP).ceil().max(0.0) as usize;
    let lit = (0..steps).filter(|i| in_room(prj, ri, position(&place, day, rise + (*i as f64 + 0.5) * STEP).direction()).is_some_and(|sun| reaches(&scene, sun))).count();
    Some(lit as f64 * STEP)
}

#[cfg(test)]
mod tests;

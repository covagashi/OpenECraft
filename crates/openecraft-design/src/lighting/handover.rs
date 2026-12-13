//! What the files for other lighting programs ([`super::stf`], the IFC of the formats
//! crate) share: the plan they are written on and what they say of a luminaire.
//!
//! The plan is the site plan seen from above with y to the rear: x to the right, y
//! against the z of the floor plans (which grows to the front), angles counter-clockwise
//! from x. A room keeps the place and the turn it has on the site.

use super::Luminaire;
use crate::installation;
use crate::model::Project;
use crate::panel::{self, Enclosure, Face, Opening, PanelItem, SitePose};

/// A point of the floor plan of a room (x, z in mm) on the plan, mm.
pub fn plan(pose: &SitePose, q: [f32; 2]) -> [f32; 2] {
    let s = pose.apply([q[0], 0.0, q[1]]);
    [s[0], -s[2]]
}

/// The angle of a direction of the floor plan of a room on the plan, degrees
/// counter-clockwise from x, 0 up to 360.
pub fn angle(pose: &SitePose, d: [f32; 2]) -> f64 {
    let s = pose.turn([d[0], 0.0, d[1]]);
    let a = f64::from(-s[2]).atan2(f64::from(s[0])).to_degrees();
    let a = (a.rem_euclid(360.0) * 1000.0).round() / 1000.0;
    if a >= 360.0 { 0.0 } else { a }
}

/// The corners of a room on the plan, counter-clockwise.
pub fn corners(e: &Enclosure, pose: &SitePose) -> Vec<[f32; 2]> {
    let mut pts: Vec<[f32; 2]> = panel::outline(e).into_iter().map(|q| plan(pose, q)).collect();
    let area: f64 = (0..pts.len()).map(|i| (pts[i], pts[(i + 1) % pts.len()])).map(|(a, b)| f64::from(a[0]) * f64::from(b[1]) - f64::from(b[0]) * f64::from(a[1])).sum();
    if area < 0.0 {
        pts.reverse();
    }
    pts
}

/// The direction the plane C0 of a luminaire points to on the plan, degrees: on the
/// ceiling it follows the turn of the item, on a wall it looks into the room.
pub fn heading(pose: &SitePose, l: &Luminaire) -> f64 {
    let turn = f64::from(l.turn).to_radians();
    angle(pose, l.facing.unwrap_or([turn.cos() as f32, turn.sin() as f32]))
}

/// A door or a window in a wall of a room.
#[derive(Clone, Debug, PartialEq)]
pub struct Gap {
    pub door: bool,
    /// The middle of its foot on the inside of the wall, on the plan, mm.
    pub at: [f32; 2],
    /// Its foot above the floor, mm (0 for a door).
    pub sill: f32,
    /// The direction of its wall on the plan, to the right seen from inside, degrees.
    pub along: f64,
    /// Width and height, mm.
    pub size: [f32; 2],
}

/// The doors and windows of the walls of a room, in the order of its items.
pub fn gaps(e: &Enclosure, pose: &SitePose) -> Vec<Gap> {
    let walls = panel::walls(e);
    let gap = |it: &PanelItem| -> Option<Gap> {
        let Face::Wall(n) = it.face else { return None };
        let w = walls.get(usize::from(n))?;
        let (s, r) = (w.start(), w.right());
        let u = it.x + it.w / 2.0;
        Some(Gap { door: it.opening == Opening::Door, at: plan(pose, [s[0] + r[0] * u, s[1] + r[1] * u]), sill: panel::opening_sill(e, it).max(0.0), along: angle(pose, r), size: [it.w, it.h] })
    };
    e.items.iter().filter(|it| matches!(it.opening, Opening::Door | Opening::Window)).filter_map(gap).collect()
}

/// What a hand-over says of a kind of luminaire.
#[derive(Clone, Debug, PartialEq)]
pub struct Fixture {
    /// Part number.
    pub part: String,
    pub manufacturer: String,
    /// What it is called: the name of its light distribution, else the first clause of
    /// the description of its part.
    pub name: String,
    pub description: String,
    /// What it is ordered by: order number, else type number, else part number.
    pub order: String,
    /// Its body: length and width of its footprint and how thick it is, mm.
    pub body: [f32; 3],
    /// Electrical power, W, and luminous flux, lm; 0: unknown.
    pub power: f32,
    pub flux: f32,
    /// Number of lamps, at least one.
    pub lamps: u32,
}

/// The kind of luminaire `l` is.
pub fn fixture(prj: &Project, l: &Luminaire) -> Fixture {
    let part = installation::find_part(prj, &l.part);
    let text = |f: fn(&crate::parts::Part) -> &str| part.map(f).map(|t| t.trim().to_string()).unwrap_or_default();
    let clause = text(|p| p.description.split(',').next().unwrap_or_default());
    let name = l.light.as_ref().map(|p| p.name.trim().to_string()).filter(|n| !n.is_empty()).unwrap_or(clause);
    let order = [text(|p| &p.order_number), text(|p| &p.type_number), l.part.trim().to_string()].into_iter().find(|t| !t.is_empty()).unwrap_or_default();
    let body = part.map_or([l.size[0], l.size[1], 0.0], |p| [p.width, p.height, p.depth]);
    Fixture { part: l.part.clone(), manufacturer: text(|p| &p.manufacturer), name, description: text(|p| &p.description), order, body, power: l.power, flux: l.flux, lamps: l.light.as_ref().map_or(1, |p| p.lamps.max(1)) }
}

#[cfg(test)]
mod tests;

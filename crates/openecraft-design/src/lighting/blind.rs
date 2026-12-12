//! Blinds at the windows of a room: what they do to the daylight that comes in.
//!
//! A blind hangs on the inner side of a window and covers it from its upper edge down
//! as far as it is lowered ([`Screen::edge`]). The light that meets it goes three ways
//! ([`Passed`]): **straight** on through its openings, as if nothing hung there; and
//! scattered into the room, **up** towards the ceiling and **down** towards the floor.
//! The rest is sent back or kept.
//!
//! **A fabric** lets the share of its openness straight through, whatever the
//! direction, and scatters the rest of its transmittance evenly, half of it up and half
//! of it down.
//!
//! **Slats** are flat strips as long as the window is wide, one above the other at a
//! distance, all tilted alike. Light passes straight between two of them where neither
//! stands in its way: the share that does depends on how steeply it comes in, seen from
//! the side ([`slope`]), and none passes above the cut-off angle. What lands on a slat
//! is reflected diffusely. Two neighbours and the two openings between them, to the
//! outside and to the room, see each other by the rule of the crossed strings
//! ([`views`]), the light goes to and fro between the two slats, and what leaves the
//! top of the lower one for the room goes up, what leaves the underside of the upper
//! one goes down.
//!
//! The daylight calculation takes the covered part of a window as a source of its own
//! for the scattered light and lets the straight share of the sky and of the sun
//! through ([`super::daylight`]). The daylight factor is defined without blinds: only
//! the scenes of a moment have them ([`hang`]).

use super::indirect::{dot, len, sub};
use super::scene::Window;
use super::visibility::V3;
use crate::model::lighting::{Blind, BlindKind};
use crate::model::Project;
use crate::panel::Opening;
use openecraft_i18n::{tr, tr_const, tr_fmt};

/// What a blind is made of, as the calculation takes it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Stuff {
    /// The share of the light that goes straight through the openings of a fabric and
    /// the share it scatters into the room.
    Fabric { open: f64, scattered: f64 },
    /// Width and distance of the slats in the same unit, their tilt in radians (0: flat,
    /// above: the outer edge lower) and what they reflect.
    Slats { width: f64, spacing: f64, tilt: f64, reflectance: f64 },
}

/// A blind before a window of a scene.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Screen {
    /// The share of the window it covers from its upper edge down, above 0 to 1.
    pub lowered: f64,
    pub stuff: Stuff,
}

/// What becomes of the light that meets a blind, as shares of it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Passed {
    /// On in its direction, through the openings.
    pub straight: f64,
    /// Scattered into the room, towards the upper edge of the window and above.
    pub up: f64,
    /// Scattered into the room, towards its lower edge and below.
    pub down: f64,
}

impl Passed {
    /// All that comes into the room.
    pub fn all(&self) -> f64 {
        self.straight + self.up + self.down
    }
}

/// How two neighbouring slats and the openings between them see each other: the share
/// of what leaves one slat that lands on the other, of what leaves the top of the lower
/// one that goes into the room, and of what leaves the underside of the upper one that
/// does. The slats are `width` wide, `spacing` apart and tilted by `tilt` (radians, the
/// outer edge lower), and much longer than wide.
pub fn views(width: f64, spacing: f64, tilt: f64) -> [f64; 3] {
    // Seen from the side: the lower slat from its outer to its inner edge, the upper
    // one `spacing` above. Their diagonals close the strings.
    let (across, rise) = (width * tilt.cos(), width * tilt.sin());
    let (long, short) = (across.hypot(spacing + rise), across.hypot(spacing - rise));
    let share = |strings: f64| (strings / (2.0 * width)).clamp(0.0, 1.0);
    [share(long + short - 2.0 * spacing), share(width + spacing - long), share(width + spacing - short)]
}

impl Screen {
    /// The blind as the calculation takes it; `None` while it is all the way up.
    pub fn of(b: &Blind) -> Option<Screen> {
        let stuff = match b.kind {
            BlindKind::Fabric => {
                let open = f64::from(b.openness.clamp(0.0, 1.0));
                Stuff::Fabric { open, scattered: (f64::from(b.transmittance.clamp(0.0, 1.0)) - open).max(0.0) }
            }
            BlindKind::Slats => Stuff::Slats { width: f64::from(b.width), spacing: f64::from(b.spacing), tilt: f64::from(b.angle).to_radians(), reflectance: f64::from(b.reflectance.clamp(0.0, 1.0)) },
        };
        (b.lowered > 0.0).then(|| Screen { lowered: f64::from(b.lowered.min(1.0)), stuff })
    }

    /// Where its lower edge hangs: the share of the height of the window below it.
    pub fn edge(&self) -> f64 {
        1.0 - self.lowered
    }

    /// It covers the window at share `t` of its height.
    pub fn covers(&self, t: f64) -> bool {
        t >= self.edge()
    }

    /// What becomes of light that comes in from `slope` above the level of the slats:
    /// the tangent of that angle, seen from the side ([`slope`]).
    pub fn passed(&self, slope: f64) -> Passed {
        match self.stuff {
            Stuff::Fabric { open, scattered } => Passed { straight: open, up: scattered / 2.0, down: scattered / 2.0 },
            Stuff::Slats { width, spacing, tilt, reflectance } => {
                if width <= 0.0 || spacing <= 0.0 {
                    return Passed { straight: 1.0, up: 0.0, down: 0.0 };
                }
                // Closed: the slats lie on each other and leave no way between them.
                if width >= spacing && tilt.cos().abs() < 1e-6 {
                    return Passed { straight: 0.0, up: 0.0, down: 0.0 };
                }
                // A slat stops the light between the lines through its two edges.
                let meets = tilt.sin() + tilt.cos() * slope;
                let stopped = (width * meets.abs() / spacing).min(1.0);
                let [between, top, under] = views(width, spacing, tilt);
                // It lands on the tops of the slats or on their undersides, and goes to
                // and fro between them.
                let (on_top, on_under) = if meets > 0.0 { (stopped, 0.0) } else { (0.0, stopped) };
                let rest = 1.0 - (reflectance * between).powi(2);
                let leaves = |own: f64, other: f64| reflectance * (own + reflectance * between * other) / rest;
                Passed { straight: 1.0 - stopped, up: leaves(on_top, on_under) * top, down: leaves(on_under, on_top) * under }
            }
        }
    }

    /// The share of the light that travels along `dir` into the room that goes straight
    /// through the blind of window `w`.
    pub fn straight(&self, w: &Window, dir: V3) -> f64 {
        self.passed(slope(w, dir)).straight
    }

    /// The numbers the calculation reads of it.
    pub fn key(&self) -> [f64; 6] {
        match self.stuff {
            Stuff::Fabric { open, scattered } => [1.0, self.lowered, open, scattered, 0.0, 0.0],
            Stuff::Slats { width, spacing, tilt, reflectance } => [2.0, self.lowered, width, spacing, tilt, reflectance],
        }
    }
}

/// How steeply light that travels along `dir` into the room comes down on window `w`,
/// seen along its slats: the tangent of the angle above the level, negative for light
/// from below.
pub fn slope(w: &Window, dir: V3) -> f64 {
    let up = sub(w.corners[3], w.corners[0]);
    -dot(dir, up) / len(up).max(1e-12) / dot(dir, w.normal).max(1e-9)
}

/// The part of window `w` its blind covers: its corners around it; `None` without one.
pub fn covered(w: &Window) -> Option<[V3; 4]> {
    let edge = w.screen?.edge();
    let at = |from: V3, to: V3| [0, 1, 2].map(|k| from[k] + (to[k] - from[k]) * edge);
    Some([at(w.corners[0], w.corners[3]), at(w.corners[1], w.corners[2]), w.corners[2], w.corners[3]])
}

/// The kinds of blinds with their keys and names.
pub const KINDS: [(BlindKind, &str, &str); 2] = [(BlindKind::Fabric, "fabric", tr_const!("Fabric")), (BlindKind::Slats, "slats", tr_const!("Slats"))];

/// The key of a kind of blind.
pub fn key(kind: BlindKind) -> &'static str {
    KINDS.iter().find(|k| k.0 == kind).map_or("", |k| k.1)
}

/// The name of a kind of blind (English; translate where it is shown).
pub fn name(kind: BlindKind) -> &'static str {
    KINDS.iter().find(|k| k.0 == kind).map_or("", |k| k.2)
}

/// The kind of blind with a key.
pub fn from_key(key: &str) -> Option<BlindKind> {
    KINDS.iter().find(|k| k.1.eq_ignore_ascii_case(key.trim())).map(|k| k.0)
}

/// Common blinds with their keys and names: what they are made of. How far one is
/// lowered is no part of it.
pub const PRESETS: [(&str, &str, Blind); 5] = [
    ("screen", tr_const!("Screen fabric, 5 % open"), Blind { kind: BlindKind::Fabric, transmittance: 0.1, openness: 0.05, ..Blind::USUAL }),
    ("roller_blind", tr_const!("Translucent roller blind"), Blind { kind: BlindKind::Fabric, transmittance: 0.3, openness: 0.0, ..Blind::USUAL }),
    ("blackout", tr_const!("Blackout blind"), Blind { kind: BlindKind::Fabric, transmittance: 0.0, openness: 0.0, ..Blind::USUAL }),
    ("venetian_25", tr_const!("Venetian blind, 25 mm slats"), Blind { kind: BlindKind::Slats, width: 25.0, spacing: 20.0, angle: 45.0, reflectance: 0.7, ..Blind::USUAL }),
    ("louvres_80", tr_const!("Louvre blind, 80 mm slats"), Blind { kind: BlindKind::Slats, width: 80.0, spacing: 70.0, angle: 45.0, reflectance: 0.5, ..Blind::USUAL }),
];

/// What is to change of the blind of a window; `None` keeps a value.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Change {
    pub kind: Option<BlindKind>,
    pub lowered: Option<f32>,
    pub transmittance: Option<f32>,
    pub openness: Option<f32>,
    pub width: Option<f32>,
    pub spacing: Option<f32>,
    pub angle: Option<f32>,
    pub reflectance: Option<f32>,
}

impl Change {
    /// All of blind `b`.
    pub fn to(b: &Blind) -> Change {
        Change { kind: Some(b.kind), lowered: Some(b.lowered), transmittance: Some(b.transmittance), openness: Some(b.openness), width: Some(b.width), spacing: Some(b.spacing), angle: Some(b.angle), reflectance: Some(b.reflectance) }
    }
}

/// Whether a blind can be what `b` says.
pub fn checked(b: &Blind) -> Result<(), String> {
    if !(0.0..=1.0).contains(&b.lowered) {
        return Err(tr("A blind is lowered by 0 to 1 of its window").to_string());
    }
    if !(0.0..=1.0).contains(&b.transmittance) || !(0.0..=b.transmittance).contains(&b.openness) {
        return Err(tr("A fabric lets 0 to 1 of the light through, and its openings are at most that").to_string());
    }
    if !(b.width > 0.0 && b.width <= 500.0 && b.spacing > 0.0 && b.spacing <= 500.0) {
        return Err(tr("Slats are above 0 and at most 500 mm wide and apart").to_string());
    }
    if !(-90.0..=90.0).contains(&b.angle) {
        return Err(tr("Slats are tilted by -90 to 90 degrees").to_string());
    }
    if !(0.0..1.0).contains(&b.reflectance) {
        return Err(tr("Slats reflect 0 to less than 1 of the light").to_string());
    }
    Ok(())
}

/// The blind of window `id`, a window in a wall of a room or a roof window.
pub fn of_window(prj: &Project, id: u64) -> Option<Blind> {
    let roofs = prj.layout.buildings.iter().flat_map(|b| &b.roofs).flat_map(|r| &r.windows);
    roofs.filter(|w| w.id == id).find_map(|w| w.blind).or_else(|| prj.layout.enclosures.iter().flat_map(|e| &e.blinds).find(|b| b.item == id).copied())
}

/// Gives window `id` – a window in a wall of a room or a roof window – a blind, or
/// changes the one it has: first to the common blind `preset`, then by `change`. A new
/// blind is all the way down unless `change` says how far.
pub fn set(prj: &mut Project, id: u64, preset: Option<&str>, change: &Change) -> Result<(), String> {
    let had = of_window(prj, id);
    let mut b = had.unwrap_or(Blind { item: id, ..Blind::USUAL });
    if let Some(key) = preset {
        let of = PRESETS.iter().find(|p| p.0.eq_ignore_ascii_case(key.trim())).ok_or_else(|| tr_fmt!("No blind is \"{}\": {}", key, PRESETS.map(|p| p.0).join(", ")))?;
        b = Blind { item: id, lowered: b.lowered, ..of.2 };
    }
    b.kind = change.kind.unwrap_or(b.kind);
    for (to, from) in [(&mut b.lowered, change.lowered), (&mut b.transmittance, change.transmittance), (&mut b.openness, change.openness), (&mut b.width, change.width), (&mut b.spacing, change.spacing), (&mut b.angle, change.angle), (&mut b.reflectance, change.reflectance)] {
        *to = from.unwrap_or(*to);
    }
    checked(&b)?;
    put(prj, id, Some(b))
}

/// Takes the blind of window `id` away.
pub fn remove(prj: &mut Project, id: u64) -> Result<(), String> {
    put(prj, id, None)
}

fn put(prj: &mut Project, id: u64, blind: Option<Blind>) -> Result<(), String> {
    if let Some(w) = prj.layout.buildings.iter_mut().flat_map(|b| b.roofs.iter_mut()).flat_map(|r| r.windows.iter_mut()).find(|w| w.id == id) {
        w.blind = blind;
        return Ok(());
    }
    let is_window = |i: &crate::panel::PanelItem| i.id == id && i.opening == Opening::Window;
    let e = prj.layout.enclosures.iter_mut().find(|e| e.is_room() && e.items.iter().any(is_window)).ok_or_else(|| tr_fmt!("No window {}", id))?;
    // The blinds of windows that are gone go with it.
    let items: Vec<u64> = e.items.iter().map(|i| i.id).collect();
    e.blinds.retain(|b| b.item != id && items.contains(&b.item));
    e.blinds.extend(blind);
    Ok(())
}

#[cfg(test)]
mod tests;

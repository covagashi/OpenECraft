//! Rooms and luminaires handed over to lighting programs as an STF file: the text file
//! CAD programs write for DIALux and Relux (version 1.0.5), so that a room is not drawn
//! and its luminaires are not placed a second time there.
//!
//! The format has no public description. What is written here is what open exporters
//! of it write and nothing more (keys nobody was seen to write are left out):
//!
//! - `[VERSION]`: `STFF`, `Progname`, `Progvers`.
//! - `[PROJECT]`: `Name`, `Date`, `Operator`, `NrRooms`, `Room1=ROOM.R1` …
//! - `[ROOM.Rn]`: `Name`, `Description`, `Height`, `WorkingPlane`, `NrPoints`,
//!   `Point1=x y` …, `R_Ceiling`, the luminaires (`Lum1=<section of its type>`,
//!   `Lum1.Pos=x y z`, `Lum1.Rot=rx ry rz`), `NrLums`, `NrStruct`, `NrFurns` and the
//!   doors and windows (`Furn1=door` or `win`, `Furn1.Ref`, `Furn1.Rot`, `Furn1.Pos`:
//!   the middle of its foot on the wall, `Furn1.Size=width height depth`).
//! - A section per kind of luminaire: `Manufacturer`, `Name`, `OrderNr`,
//!   `Box=length width height`, `Shape`, `Load` (W), `Flux` (lm), `NrLamps`,
//!   `MountingType`.
//!
//! Lengths are metres, angles degrees. The plan is that of [`super::handover`] (the site
//! plan with y to the rear, counter-clockwise angles), heights are above the floor of
//! the room.
//! The file names no light distribution: the other program finds the luminaire by its
//! manufacturer and order number.

use super::handover::{corners, fixture, gaps, heading, plan};
use super::{luminaires, Luminaire};
use crate::model::Project;
use crate::panel::{self, SitePose};
use openecraft_i18n::tr_fmt;
use std::fmt::Write;

/// The version of the format written.
pub const VERSION: &str = "1.0.5";

/// A number with at most three decimals and no zeros at its end.
fn num(v: f64) -> String {
    let s = format!("{v:.3}");
    match s.trim_end_matches('0').trim_end_matches('.') {
        "" | "-0" => "0".to_string(),
        s => s.to_string(),
    }
}

/// Millimetres as metres.
fn m(mm: f32) -> String {
    num(f64::from(mm) / 1000.0)
}

/// A text as the value of a key: one line.
fn value(text: &str) -> String {
    text.split_whitespace().collect::<Vec<_>>().join(" ")
}

/// The name of the section of a kind of luminaire: its part number in the characters
/// a section name takes.
fn section(part: &str) -> String {
    let name: String = part.trim().chars().map(|c| if c.is_ascii_alphanumeric() || matches!(c, '.' | '-' | '_') { c } else { '_' }).collect();
    if name.is_empty() { "LUMINAIRE".to_string() } else { name }
}

/// The kinds of luminaires of a file: each part once, with the name of its section.
struct Kinds {
    of: Vec<(String, String, Luminaire)>,
}

impl Kinds {
    /// The section of the kind of `l`, entered when it is new.
    fn name(&mut self, l: &Luminaire) -> String {
        if let Some((_, name, _)) = self.of.iter().find(|(part, _, _)| *part == l.part) {
            return name.clone();
        }
        let base = section(&l.part);
        let mut name = base.clone();
        let mut n = 2;
        while self.of.iter().any(|(_, taken, _)| taken.eq_ignore_ascii_case(&name)) {
            name = format!("{base}_{n}");
            n += 1;
        }
        self.of.push((l.part.clone(), name.clone(), l.clone()));
        name
    }
}

fn room(out: &mut String, prj: &Project, ri: usize, n: usize, pose: &SitePose, description: &str, kinds: &mut Kinds) {
    let e = &prj.layout.enclosures[ri];
    let _ = writeln!(out, "[ROOM.R{n}]");
    let _ = writeln!(out, "Name={}", value(&e.name));
    let _ = writeln!(out, "Description={}", value(description));
    let _ = writeln!(out, "Height={}", m(e.height));
    let _ = writeln!(out, "WorkingPlane={}", m(e.lighting.plane));
    let pts = corners(e, pose);
    let _ = writeln!(out, "NrPoints={}", pts.len());
    for (i, q) in pts.iter().enumerate() {
        let _ = writeln!(out, "Point{}={} {}", i + 1, m(q[0]), m(q[1]));
    }
    let _ = writeln!(out, "R_Ceiling={}", num(f64::from(e.lighting.ceiling)));

    let lights = luminaires(prj, ri);
    for (i, l) in lights.iter().enumerate() {
        let k = i + 1;
        let q = plan(pose, l.at);
        let _ = writeln!(out, "Lum{k}={}", kinds.name(l));
        let _ = writeln!(out, "Lum{k}.Pos={} {} {}", m(q[0]), m(q[1]), m(l.height));
        let _ = writeln!(out, "Lum{k}.Rot=0 0 {}", num(heading(pose, l)));
    }
    let _ = writeln!(out, "NrLums={}", lights.len());
    let _ = writeln!(out, "NrStruct=0");

    let openings = gaps(e, pose);
    let _ = writeln!(out, "NrFurns={}", openings.len());
    for (i, g) in openings.iter().enumerate() {
        let k = i + 1;
        let _ = writeln!(out, "Furn{k}={}", if g.door { "door" } else { "win" });
        let _ = writeln!(out, "Furn{k}.Ref=ROOM.R{n}.F{k}");
        let _ = writeln!(out, "Furn{k}.Rot=0 0 {}", num(g.along));
        let _ = writeln!(out, "Furn{k}.Pos={} {} {}", m(g.at[0]), m(g.at[1]), m(g.sill));
        let _ = writeln!(out, "Furn{k}.Size={} {} 0", m(g.size[0]), m(g.size[1]));
    }
}

fn kind(out: &mut String, prj: &Project, name: &str, l: &Luminaire) {
    let f = fixture(prj, l);
    let _ = writeln!(out, "[{name}]");
    let _ = writeln!(out, "Manufacturer={}", value(&f.manufacturer));
    let _ = writeln!(out, "Name={}", value(&f.name));
    let _ = writeln!(out, "OrderNr={}", value(&f.order));
    let _ = writeln!(out, "Box={} {} {}", m(f.body[0]), m(f.body[1]), m(f.body[2]));
    let _ = writeln!(out, "Shape=0");
    let _ = writeln!(out, "Load={}", num(f64::from(f.power)));
    let _ = writeln!(out, "Flux={}", num(f64::from(f.flux)));
    let _ = writeln!(out, "NrLamps={}", f.lamps);
    let _ = writeln!(out, "MountingType=1");
}

/// The STF file of the rooms `rooms` of the project (indices of its enclosures; what is
/// no room is left out), each with its doors, windows and luminaires. `describe` gives
/// the description of a room.
pub fn file(prj: &Project, rooms: &[usize], describe: &dyn Fn(usize) -> String) -> String {
    let rooms: Vec<usize> = rooms.iter().copied().filter(|&ri| prj.layout.enclosures.get(ri).is_some_and(|e| e.is_room())).collect();
    let poses = panel::site_poses(prj);
    let mut out = String::new();
    let _ = writeln!(out, "[VERSION]");
    let _ = writeln!(out, "STFF={VERSION}");
    let _ = writeln!(out, "Progname=OpenECraft");
    let _ = writeln!(out, "Progvers={}", env!("CARGO_PKG_VERSION"));
    let _ = writeln!(out, "[PROJECT]");
    let _ = writeln!(out, "Name={}", value(&prj.info.name));
    let _ = writeln!(out, "Date={}", value(&prj.info.date));
    let _ = writeln!(out, "Operator={}", value(&prj.info.creator));
    let _ = writeln!(out, "NrRooms={}", rooms.len());
    for n in 1..=rooms.len() {
        let _ = writeln!(out, "Room{n}=ROOM.R{n}");
    }
    let mut kinds = Kinds { of: Vec::new() };
    for (i, &ri) in rooms.iter().enumerate() {
        room(&mut out, prj, ri, i + 1, &poses[ri], &describe(ri), &mut kinds);
    }
    for (_, name, l) in &kinds.of {
        kind(&mut out, prj, name, l);
    }
    out
}

/// The STF file of the room named `room`, otherwise of all rooms of the project.
pub fn of(prj: &Project, room: Option<&str>, describe: &dyn Fn(usize) -> String) -> Result<String, String> {
    let all = panel::rooms(&prj.layout);
    let rooms = match room.map(str::trim).filter(|r| !r.is_empty()) {
        Some(name) => vec![all.into_iter().find(|&ri| prj.layout.enclosures[ri].name == name).ok_or_else(|| tr_fmt!("No room named {}", name))?],
        None => all,
    };
    Ok(file(prj, &rooms, describe))
}

#[cfg(test)]
mod tests;

//! A regular field of luminaires for a room: how many luminaires of a part the room needs
//! to reach the illuminance asked for, where they go on the ceiling ([`field`]), and the
//! items of that field written into the room ([`apply`]). The number is not taken from a
//! table of utilisation factors: fields of rows and columns are tried with the
//! calculation itself, from a first guess upwards or downwards, and the smallest one that
//! is bright enough is given.

use super::result::{self, Calculation};
use super::scene::{self, Light, Scene};
use super::{luminaires, target, Target};
use crate::installation::{self, Kind};
use crate::model::Project;
use crate::panel::{self, Enclosure};
use openecraft_i18n::tr_fmt;

/// The most luminaires a field is tried with.
pub const MOST: usize = 400;
/// Fields tried beyond the first that is bright enough, for the uniformity asked for.
const FURTHER: usize = 3;
/// The share of the luminous flux that reaches the working plane, for the first guess.
const GUESS: f64 = 0.5;
const MM: f64 = 0.001;

/// A field of luminaires of one part on the ceiling of a room, and what it gives.
#[derive(Clone, Debug, PartialEq)]
pub struct Field {
    pub part: String,
    /// Luminous flux (lm) and electrical power (W) of one luminaire.
    pub flux: f64,
    pub each: f64,
    /// Only the luminous flux of the part is known, not its light distribution.
    pub estimated: bool,
    /// What was asked for: illuminance (lx) and uniformity (0: none).
    pub required: f64,
    pub required_uniformity: f64,
    pub columns: usize,
    pub rows: usize,
    /// The middles of the luminaires in the floor plan of the room (x, z; mm): the
    /// places of the rows and columns that lie in the room.
    pub places: Vec<[f32; 2]>,
    /// From luminaire to luminaire along x and along z, mm.
    pub spacing: [f32; 2],
    /// The luminaires of the room that stay and shine with the field.
    pub kept: usize,
    /// Maintained illuminance on the working plane with the field: on average and at the
    /// darkest point (lx), and the uniformity.
    pub average: f64,
    pub minimum: f64,
    pub uniformity: f64,
    /// Illuminance and uniformity asked for are reached.
    pub reached: bool,
    /// Share of the luminous flux of all luminaires that is on the working plane.
    pub utilisation: f64,
    /// Electrical power of all luminaires (W), and per area of the room (W/m²).
    pub power: f64,
    pub power_density: f64,
}

/// The luminaires a field can be made of: the parts of the project, the generic catalog
/// and the bundled manufacturer catalogs that are lights for the ceiling with a light
/// distribution or a luminous flux; number and description, those of the project first.
pub fn parts(prj: &Project) -> Vec<(String, String)> {
    let mut out: Vec<(String, String)> = Vec::new();
    let known = prj.parts.iter().chain(crate::parts::catalog()).chain(installation::bundled_parts());
    for p in known.filter(|p| installation::kind_of(p) == Some(Kind::Light) && installation::on_ceiling(p) && super::light_of(p).0.is_some()) {
        if !out.iter().any(|o| o.0 == p.number) {
            out.push((p.number.clone(), p.description.clone()));
        }
    }
    out
}

/// A field that can be tried: its columns and rows and the places that lie in the room.
#[derive(Clone, Debug, PartialEq)]
struct Candidate {
    columns: usize,
    rows: usize,
    places: Vec<[f32; 2]>,
}

/// The places of `columns` × `rows` luminaires spread evenly over the box around the
/// room, half a spacing from its sides: those on the floor plan and not in an inner wall.
pub fn places(e: &Enclosure, columns: usize, rows: usize) -> Vec<[f32; 2]> {
    let outline = panel::outline(e);
    let (lo, hi) = panel::bounds(&outline);
    let walls: Vec<[[f32; 2]; 4]> = e.inner_walls.iter().map(panel::inner_footprint).collect();
    let step = [(hi[0] - lo[0]) / columns as f32, (hi[1] - lo[1]) / rows as f32];
    let all = (0..rows).flat_map(|j| (0..columns).map(move |i| [lo[0] + (i as f32 + 0.5) * step[0], lo[1] + (j as f32 + 0.5) * step[1]]));
    all.filter(|q| panel::inside_outline(&outline, *q) && !walls.iter().any(|w| panel::inside_outline(w, *q))).collect()
}

/// The fields a room is tried with, fewest luminaires first: for every number the rows
/// and columns that come nearest to squares.
fn candidates(e: &Enclosure) -> Vec<Candidate> {
    let (lo, hi) = panel::bounds(&panel::outline(e));
    let (w, d) = ((hi[0] - lo[0]).max(1.0), (hi[1] - lo[1]).max(1.0));
    let mut shapes: Vec<(usize, usize)> = Vec::new();
    for n in 1..=MOST {
        let columns = ((n as f32 * w / d).sqrt().round() as usize).max(1);
        let shape = (columns, n.div_ceil(columns));
        if !shapes.contains(&shape) {
            shapes.push(shape);
        }
    }
    let mut out: Vec<Candidate> = shapes.into_iter().map(|(columns, rows)| Candidate { columns, rows, places: places(e, columns, rows) }).filter(|c| !c.places.is_empty() && c.places.len() <= MOST).collect();
    out.sort_by_key(|c| (c.places.len(), c.columns * c.rows));
    out.dedup_by_key(|c| c.places.len());
    out
}

/// A luminaire of part `part` as it hangs on the ceiling of room `ri`: placed in a room
/// of its own to try in, so that it is what placing it in the project makes of it.
fn template(prj: &Project, ri: usize, part: &str) -> Result<Light, String> {
    let e = &prj.layout.enclosures[ri];
    let pd = installation::find_part(prj, part).ok_or_else(|| tr_fmt!("Unknown part: {}", part))?;
    if installation::kind_of(pd) != Some(Kind::Light) || !installation::on_ceiling(pd) {
        return Err(tr_fmt!("{} is no luminaire for the ceiling", part));
    }
    let mut trial = Project { parts: vec![pd.clone()], ..Project::default() };
    let mut room = e.clone();
    room.items.clear();
    room.level = 0;
    trial.layout.enclosures.push(room);
    let (lo, hi) = panel::bounds(&panel::outline(e));
    let middle = panel::site_poses(&trial)[0].apply([(lo[0] + hi[0]) / 2.0, 0.0, (lo[1] + hi[1]) / 2.0]);
    installation::place(&mut trial, 0, part, [middle[0], middle[2]])?;
    let lights = scene::scene(&trial, 0).map(|s| s.lights).unwrap_or_default();
    lights.into_iter().next().ok_or_else(|| tr_fmt!("{} has neither a light distribution nor a luminous flux", part))
}

/// The room with the luminaires that stay.
fn base(prj: &Project, ri: usize, keep: bool) -> Option<Scene> {
    let mut s = scene::scene(prj, ri)?;
    if !keep {
        let going: Vec<u64> = luminaires(prj, ri).iter().filter(|l| l.suspension.is_some() && !l.standby).map(|l| l.item).collect();
        s.lights.retain(|l| !going.contains(&l.item));
    }
    Some(s)
}

/// The room calculated with luminaires like `template` at `places`.
fn tried(base: &Scene, template: &Light, places: &[[f32; 2]]) -> Calculation {
    let mut s = base.clone();
    s.lights.extend(places.iter().map(|q| Light { item: 0, at: [f64::from(q[0]) * MM, f64::from(q[1]) * MM, template.at[2]], ..template.clone() }));
    result::calculate(&s)
}

/// The smallest regular field of luminaires of part `part` on the ceiling of room `ri`
/// that gives the illuminance `required` (lx; `None` or 0: what the room asks for) on
/// its working plane, calculated. The luminaires on the ceiling of the room make way for
/// it, unless `keep` says they stay and shine with it; those on the walls always stay.
/// When the room also asks for a uniformity the field alone does not reach, a few
/// larger ones are tried for it.
pub fn field(prj: &Project, ri: usize, part: &str, required: Option<f32>, keep: bool) -> Result<Field, String> {
    let e = prj.layout.enclosures.get(ri).filter(|e| e.is_room()).ok_or_else(|| tr_fmt!("No enclosure {}", ri))?;
    let of_room = target(&e.lighting);
    let goal = match required.filter(|lux| *lux > 0.0) {
        Some(lux) => Target { lux, uniformity: of_room.map_or(0.0, |t| t.uniformity), ugr: 0.0 },
        None => of_room.ok_or_else(|| tr_fmt!("Room {} has no use and no required illuminance: give the illuminance the field is to reach", e.name))?,
    };
    let template = template(prj, ri, part)?;
    let base = base(prj, ri, keep).ok_or_else(|| tr_fmt!("{} is not a room", e.name))?;
    let fields = candidates(e);
    let too_many = || tr_fmt!("Room {} would need more than {} luminaires {} for {} lx", e.name, MOST, part, goal.lux);
    if fields.is_empty() {
        return Err(too_many());
    }
    let flux = f64::from(template.light.flux());
    let bright = |c: &Calculation| c.average >= f64::from(goal.lux);
    let at_least = |n: f64| fields.iter().position(|f| f.places.len() as f64 >= n).unwrap_or(fields.len() - 1);
    // A first guess, then the number by what the guess gave: the light grows with it.
    let mut i = at_least(f64::from(goal.lux) * base.area() / (flux * base.maintenance * GUESS).max(1.0));
    let mut c = tried(&base, &template, &fields[i].places);
    if c.average > 0.0 {
        let better = at_least((fields[i].places.len() as f64 * f64::from(goal.lux) / c.average).ceil());
        if better != i {
            i = better;
            c = tried(&base, &template, &fields[i].places);
        }
    }
    // Then field by field to the smallest one that is bright enough.
    if bright(&c) {
        while i > 0 {
            let smaller = tried(&base, &template, &fields[i - 1].places);
            if !bright(&smaller) {
                break;
            }
            (i, c) = (i - 1, smaller);
        }
    } else {
        while !bright(&c) {
            if i + 1 >= fields.len() {
                return Err(too_many());
            }
            i += 1;
            c = tried(&base, &template, &fields[i].places);
        }
    }
    if !c.meets(&goal) {
        let even = (i + 1..fields.len().min(i + 1 + FURTHER)).map(|j| (j, tried(&base, &template, &fields[j].places))).find(|(_, c)| c.meets(&goal));
        if let Some(found) = even {
            (i, c) = found;
        }
    }
    let f = &fields[i];
    let (lo, hi) = panel::bounds(&panel::outline(e));
    Ok(Field {
        part: part.to_string(),
        flux,
        each: template.power,
        estimated: template.estimated,
        required: f64::from(goal.lux),
        required_uniformity: f64::from(goal.uniformity),
        columns: f.columns,
        rows: f.rows,
        places: f.places.clone(),
        spacing: [(hi[0] - lo[0]) / f.columns as f32, (hi[1] - lo[1]) / f.rows as f32],
        kept: base.lights.len(),
        average: c.average,
        minimum: c.minimum,
        uniformity: c.uniformity,
        reached: c.meets(&goal),
        utilisation: if c.flux > 0.0 { c.average * c.area / (c.flux * base.maintenance) } else { 0.0 },
        power: c.power,
        power_density: c.power_density(),
    })
}

/// Writes `field` into room `ri`: its luminaires as items on the ceiling, in place of
/// those that hang there unless `keep` says they stay. Gives the new items.
pub fn apply(prj: &mut Project, ri: usize, field: &Field, keep: bool) -> Result<Vec<u64>, String> {
    if !prj.layout.enclosures.get(ri).is_some_and(|e| e.is_room()) {
        return Err(tr_fmt!("No enclosure {}", ri));
    }
    if !keep {
        // The emergency luminaires stay: they are no part of the field.
        let going: Vec<u64> = luminaires(prj, ri).iter().filter(|l| l.suspension.is_some() && !l.standby).map(|l| l.item).collect();
        panel::remove_items(&mut prj.layout.enclosures[ri], &going);
    }
    put(prj, ri, &field.part, &field.places)
}

/// Hangs a luminaire of `part` at each of `places` (floor plan of room `ri`, mm) on its
/// ceiling. Gives the new items.
pub fn put(prj: &mut Project, ri: usize, part: &str, places: &[[f32; 2]]) -> Result<Vec<u64>, String> {
    let pose = *panel::site_poses(prj).get(ri).ok_or_else(|| tr_fmt!("No enclosure {}", ri))?;
    let mut items = Vec::with_capacity(places.len());
    for q in places {
        let at = pose.apply([q[0], 0.0, q[1]]);
        let id = installation::place(prj, ri, part, [at[0], at[2]])?;
        // Placing snaps to the grid of the ceiling: the field has its own places.
        super::move_to(prj, ri, id, *q)?;
        items.push(id);
    }
    Ok(items)
}

#[cfg(test)]
mod tests;

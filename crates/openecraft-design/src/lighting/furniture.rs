//! What stands in a room beside its luminaires, for the lighting calculation: furniture
//! (boxes that shade and reflect: [`Obstruction`]) and task areas (rectangles at a
//! height where the light has to reach values of their own: [`TaskArea`]).
//!
//! **Task areas** follow the usual rule for workplaces (as EN 12464-1 gives it): the
//! area itself has to reach the illuminance of its use, a band of [`BAND`] mm around it
//! the next lower step ([`surround`]) and the room's working plane stays the background.

use super::{target, use_of, RoomLighting, Target};
use crate::model::Project;
use crate::panel::{self, Enclosure};
use openecraft_i18n::{tr, tr_const, tr_fmt};

pub use crate::model::lighting::{Obstruction, TaskArea};

/// Reflectance of the cabinets that stand in a room (light grey paint, used).
pub const CABINET: f64 = 0.5;
/// Width of the band around a task area that counts as its surroundings, mm.
pub const BAND: f32 = 500.0;
/// Uniformity the surroundings of a task area have to reach.
pub const BAND_UNIFORMITY: f32 = 0.4;

/// A kind of furniture to start from.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Preset {
    pub key: &'static str,
    /// English name, a catalog entry.
    pub name: &'static str,
    /// Width, depth and height, mm.
    pub size: [f32; 3],
    pub reflectance: f32,
}

/// The kinds of furniture on offer.
pub const PRESETS: &[Preset] = &[
    Preset { key: "desk", name: tr_const!("Desk"), size: [1600.0, 800.0, 750.0], reflectance: 0.5 },
    Preset { key: "shelf", name: tr_const!("Shelf"), size: [1000.0, 400.0, 2000.0], reflectance: 0.5 },
    Preset { key: "partition", name: tr_const!("Partition"), size: [1600.0, 60.0, 1600.0], reflectance: 0.5 },
    Preset { key: "machine", name: tr_const!("Machine"), size: [2000.0, 1000.0, 1800.0], reflectance: 0.3 },
];

/// The kind of furniture with this key.
pub fn preset(key: &str) -> Option<&'static Preset> {
    PRESETS.iter().find(|p| p.key.eq_ignore_ascii_case(key.trim()))
}

/// The illuminance the band around a task area has to reach when the area asks for
/// `lux`: the next lower step of the scale, down to the task's own value for dim tasks.
pub fn surround(lux: f32) -> f32 {
    match lux {
        l if l >= 750.0 => 500.0,
        l if l >= 500.0 => 300.0,
        l if l >= 300.0 => 200.0,
        l if l >= 200.0 => 150.0,
        l => l,
    }
}

/// What the light on a task area has to reach: its typed values, else those of its use,
/// else those of its room.
pub fn task_target(room: &RoomLighting, t: &TaskArea) -> Option<Target> {
    let (of_use, of_room) = (use_of(&t.usage), target(room));
    let pick = |typed: f32, of: fn(&Target) -> f32, used: Option<f32>| if typed > 0.0 { typed } else { used.or(of_room.as_ref().map(of)).unwrap_or(0.0) };
    let lux = pick(t.required, |r| r.lux, of_use.map(|u| u.lux));
    (lux > 0.0).then(|| Target { lux, uniformity: pick(t.uniformity, |r| r.uniformity, of_use.map(|u| u.uniformity)), ugr: 0.0 })
}

/// What task area number `index` of its room is called: its name, else its number.
pub fn task_name(t: &TaskArea, index: usize) -> String {
    if t.name.trim().is_empty() { tr_fmt!("Task area {}", index + 1) } else { t.name.trim().to_string() }
}

/// The corners of the rectangle of the floor plan with its middle at `at`, turned by
/// `angle` degrees (from x towards z) and `size` wide and deep: mm, around it.
pub fn rectangle(at: [f32; 2], angle: f32, size: [f32; 2]) -> [[f32; 2]; 4] {
    let (s, c) = angle.to_radians().sin_cos();
    let corner = |u: f32, v: f32| [at[0] + (c * u * size[0] - s * v * size[1]) / 2.0, at[1] + (s * u * size[0] + c * v * size[1]) / 2.0];
    [corner(-1.0, -1.0), corner(1.0, -1.0), corner(1.0, 1.0), corner(-1.0, 1.0)]
}

/// Point `q` of the floor plan lies in that rectangle.
pub fn within(at: [f32; 2], angle: f32, size: [f32; 2], q: [f32; 2]) -> bool {
    let (s, c) = angle.to_radians().sin_cos();
    let d = [q[0] - at[0], q[1] - at[1]];
    (d[0] * c + d[1] * s).abs() <= size[0] / 2.0 && (d[1] * c - d[0] * s).abs() <= size[1] / 2.0
}

/// The corners of a piece of furniture on the floor plan, mm.
pub fn footprint(o: &Obstruction) -> [[f32; 2]; 4] {
    rectangle([o.x, o.z], o.angle, [o.width, o.depth])
}

/// The corners of a task area on the floor plan, mm.
pub fn outline(t: &TaskArea) -> [[f32; 2]; 4] {
    rectangle([t.x, t.z], t.angle, [t.width, t.depth])
}

/// The piece of furniture of room `e` that holds point `q` (x, height, z of the room, mm).
pub fn holding(e: &Enclosure, q: [f32; 3]) -> Option<u64> {
    e.obstructions.iter().find(|o| q[1] >= o.lift && q[1] <= o.lift + o.height && within([o.x, o.z], o.angle, [o.width, o.depth], [q[0], q[2]])).map(|o| o.id)
}

/// Task area `t` lies on top of the piece of furniture `o`: it moves with it.
pub fn lies_on(o: &Obstruction, t: &TaskArea) -> bool {
    (t.height - (o.lift + o.height)).abs() <= 1.0 && within([o.x, o.z], o.angle, [o.width, o.depth], [t.x, t.z])
}

fn room(prj: &Project, ri: usize) -> Result<&Enclosure, String> {
    let e = prj.layout.enclosures.get(ri).ok_or_else(|| tr_fmt!("No enclosure {}", ri))?;
    if e.is_room() { Ok(e) } else { Err(tr_fmt!("{} is not a room", e.name)) }
}

fn in_room(e: &Enclosure, at: [f32; 2]) -> bool {
    panel::inside_outline(&panel::outline(e), at)
}

/// Checks a piece of furniture of room `e` before it is kept.
pub fn check_obstruction(e: &Enclosure, o: &Obstruction) -> Result<(), String> {
    if !(o.width >= 10.0 && o.depth >= 10.0 && o.height >= 10.0) {
        return Err(tr("Furniture is at least 10 mm wide, deep and high").to_string());
    }
    if !(o.lift >= 0.0 && o.lift + o.height <= e.height + 0.5) {
        return Err(tr_fmt!("Furniture stands between the floor and the ceiling at {} mm", e.height));
    }
    if !(0.0..=1.0).contains(&o.reflectance) {
        return Err(tr("A reflectance lies between 0 and 1").to_string());
    }
    if !o.angle.is_finite() || !in_room(e, [o.x, o.z]) {
        return Err(tr_fmt!("The middle of the furniture has to lie in the floor plan of {}", e.name));
    }
    Ok(())
}

/// Checks a task area of room `e` before it is kept.
pub fn check_task_area(e: &Enclosure, t: &TaskArea) -> Result<(), String> {
    if !(t.width >= 100.0 && t.depth >= 100.0) {
        return Err(tr("A task area is at least 100 mm wide and deep").to_string());
    }
    if !(t.height >= 0.0 && t.height < e.height) {
        return Err(tr_fmt!("A task area lies between the floor and the ceiling at {} mm", e.height));
    }
    if !t.usage.trim().is_empty() && use_of(&t.usage).is_none() {
        return Err(tr_fmt!("Unknown use of a room: {}", t.usage.trim()));
    }
    if t.required < 0.0 || !(0.0..=1.0).contains(&t.uniformity) {
        return Err(tr("The required illuminance cannot be negative, the uniformity lies between 0 and 1").to_string());
    }
    if !t.angle.is_finite() || !in_room(e, [t.x, t.z]) {
        return Err(tr_fmt!("The middle of the task area has to lie in the floor plan of {}", e.name));
    }
    Ok(())
}

/// The middle of the floor plan of a room.
fn middle(e: &Enclosure) -> [f32; 2] {
    let (lo, hi) = panel::bounds(&panel::outline(e));
    [(lo[0] + hi[0]) / 2.0, (lo[1] + hi[1]) / 2.0]
}

/// Where a new piece of furniture `size` wide and deep goes in room `e`: as near to the
/// middle of the room as it stands in the room whole and on no other furniture; the
/// middle of the room when there is no such place.
pub fn free_place(e: &Enclosure, size: [f32; 2]) -> [f32; 2] {
    const STEP: f32 = 250.0;
    let outline = panel::outline(e);
    let (lo, hi) = panel::bounds(&outline);
    let centre = middle(e);
    let taken: Vec<([f32; 2], [f32; 2])> = e.obstructions.iter().map(|o| panel::bounds(&footprint(o))).collect();
    let free = |at: [f32; 2]| {
        let (a, b) = ([at[0] - size[0] / 2.0, at[1] - size[1] / 2.0], [at[0] + size[0] / 2.0, at[1] + size[1] / 2.0]);
        [a, [b[0], a[1]], b, [a[0], b[1]], at].iter().all(|q| panel::inside_outline(&outline, *q)) && taken.iter().all(|(l, h)| a[0] >= h[0] || b[0] <= l[0] || a[1] >= h[1] || b[1] <= l[1])
    };
    let steps = |k: usize| (((hi[k] - lo[k]) / STEP).ceil() as i32).clamp(0, 400);
    let mut places: Vec<[f32; 2]> = (-steps(0)..=steps(0)).flat_map(|i| (-steps(1)..=steps(1)).map(move |j| [centre[0] + i as f32 * STEP, centre[1] + j as f32 * STEP])).collect();
    let far = |q: &[f32; 2]| (q[0] - centre[0]).hypot(q[1] - centre[1]);
    places.sort_by(|a, b| far(a).total_cmp(&far(b)));
    places.into_iter().find(|q| free(*q)).unwrap_or(centre)
}

/// Puts a piece of furniture of kind `kind` ([`PRESETS`]) into room `ri`, its middle at
/// `at` of the floor plan (`None`: a free place near the middle of the room,
/// [`free_place`]). Its id.
pub fn add_obstruction(prj: &mut Project, ri: usize, kind: &str, at: Option<[f32; 2]>) -> Result<u64, String> {
    let p = preset(kind).ok_or_else(|| tr_fmt!("Unknown kind of furniture: {}", kind.trim()))?;
    let e = room(prj, ri)?;
    let [x, z] = at.unwrap_or_else(|| free_place(e, [p.size[0], p.size[1]]));
    let o = Obstruction { id: 0, name: tr(p.name).to_string(), x, z, angle: 0.0, width: p.size[0], depth: p.size[1], height: p.size[2].min(e.height), lift: 0.0, reflectance: p.reflectance };
    check_obstruction(e, &o)?;
    let id = prj.new_id().max(1);
    prj.layout.enclosures[ri].obstructions.push(Obstruction { id, ..o });
    Ok(id)
}

/// Puts a task area into room `ri`: on top of the piece of furniture `on`, as large as
/// it, or at `at` of the floor plan (`None`: the middle of the room) at the height of
/// the working plane. Its id.
pub fn add_task_area(prj: &mut Project, ri: usize, at: Option<[f32; 2]>, on: Option<u64>) -> Result<u64, String> {
    let e = room(prj, ri)?;
    let t = match on {
        Some(id) => {
            let o = e.obstructions.iter().find(|o| o.id == id).ok_or_else(|| tr_fmt!("No furniture {}", id))?;
            TaskArea { name: o.name.clone(), x: o.x, z: o.z, angle: o.angle, width: o.width, depth: o.depth, height: o.lift + o.height, ..TaskArea::default() }
        }
        None => {
            let [x, z] = at.unwrap_or_else(|| middle(e));
            TaskArea { x, z, height: e.lighting.plane, ..TaskArea::default() }
        }
    };
    check_task_area(e, &t)?;
    let id = prj.new_id().max(1);
    prj.layout.enclosures[ri].task_areas.push(TaskArea { id, ..t });
    Ok(id)
}

/// The room (index) that has the piece of furniture or the task area `id`.
pub fn room_of(prj: &Project, id: u64) -> Option<usize> {
    panel::rooms(&prj.layout).into_iter().find(|&ri| {
        let e = &prj.layout.enclosures[ri];
        e.obstructions.iter().any(|o| o.id == id) || e.task_areas.iter().any(|t| t.id == id)
    })
}

/// Changes the piece of furniture `id` of room `ri` by `change`; the task areas that lie
/// on it move, turn and rise with it. Nothing is kept if the result does not pass
/// [`check_obstruction`] or a task area leaves the room with it.
pub fn set_obstruction(prj: &mut Project, ri: usize, id: u64, change: impl FnOnce(&mut Obstruction)) -> Result<(), String> {
    let e = room(prj, ri)?;
    let old = e.obstructions.iter().find(|o| o.id == id).cloned().ok_or_else(|| tr_fmt!("No furniture {}", id))?;
    let mut o = old.clone();
    change(&mut o);
    o.id = id;
    check_obstruction(e, &o)?;
    let (s, c) = (o.angle - old.angle).to_radians().sin_cos();
    let mut carried = Vec::new();
    for t in e.task_areas.iter().filter(|t| lies_on(&old, t)) {
        let d = [t.x - old.x, t.z - old.z];
        let moved = TaskArea { x: o.x + d[0] * c - d[1] * s, z: o.z + d[0] * s + d[1] * c, angle: (t.angle + o.angle - old.angle).rem_euclid(360.0), height: o.lift + o.height, ..t.clone() };
        check_task_area(e, &moved)?;
        carried.push(moved);
    }
    let e = &mut prj.layout.enclosures[ri];
    for moved in carried {
        if let Some(slot) = e.task_areas.iter_mut().find(|t| t.id == moved.id) {
            *slot = moved;
        }
    }
    if let Some(slot) = e.obstructions.iter_mut().find(|o| o.id == id) {
        *slot = o;
    }
    Ok(())
}

/// Changes the task area `id` of room `ri` by `change`; nothing is kept if the result
/// does not pass [`check_task_area`].
pub fn set_task_area(prj: &mut Project, ri: usize, id: u64, change: impl FnOnce(&mut TaskArea)) -> Result<(), String> {
    let e = room(prj, ri)?;
    let mut t = e.task_areas.iter().find(|t| t.id == id).cloned().ok_or_else(|| tr_fmt!("No task area {}", id))?;
    change(&mut t);
    t.id = id;
    check_task_area(e, &t)?;
    if let Some(slot) = prj.layout.enclosures[ri].task_areas.iter_mut().find(|t| t.id == id) {
        *slot = t;
    }
    Ok(())
}

/// Takes the piece of furniture or the task area `id` out of room `ri`.
pub fn remove(prj: &mut Project, ri: usize, id: u64) -> Result<(), String> {
    room(prj, ri)?;
    let e = &mut prj.layout.enclosures[ri];
    let before = e.obstructions.len() + e.task_areas.len();
    e.obstructions.retain(|o| o.id != id);
    e.task_areas.retain(|t| t.id != id);
    if e.obstructions.len() + e.task_areas.len() == before {
        return Err(tr_fmt!("No furniture and no task area {}", id));
    }
    Ok(())
}

#[cfg(test)]
mod tests;

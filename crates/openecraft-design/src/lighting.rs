//! Lighting of rooms (roadmap 6.5). The inputs of the calculation: what a room is used
//! for and the light that use asks for ([`USES`], [`target`]), the luminaires of a room
//! with their place and the light they send ([`luminaires`]), and what is missing or
//! wrong in them ([`problems`]). The calculation ([`calculate`]): a room becomes a
//! [`scene::Scene`], its working plane a [`grid::Grid`] of points, the light of the
//! luminaires reaches them directly ([`direct`]) and reflected by the surfaces of the
//! room ([`indirect`]), summed up as a [`Calculation`] ([`result`]). A regular field of
//! luminaires that gives a room its illuminance is found by trying ([`arrange`]).
//! Furniture shades and reflects, and a task area has values of its own ([`furniture`]).
//! The light that is left when the mains fail – on escape routes, in open areas and on
//! high-risk task areas – is [`emergency`]. The light of the overcast sky through the
//! windows, as a share of the light outside, is [`daylight`]; at a moment of a day it
//! is the light of the sun where it stands then ([`sun`]) and of the sky of that hour
//! ([`sky`]), in lux. What a
//! report says of the rooms is in [`report`]; rooms and luminaires go to other lighting
//! programs as a file ([`stf`]).
//!
//! **Requirements** ([`USES`]): for workplaces the values commonly published from
//! EN 12464-1 (maintained illuminance on the working plane, uniformity, limit of the
//! glare rating), for dwellings, which that standard leaves out, usual guide values.
//! They are a planning aid; a typed value of the room goes before them. The daylight
//! factor of a use is the one commonly asked of rooms people stay in by day: 2 % at
//! workplaces, in dwellings 2 % in kitchens, 1.5 % in living rooms and 1 % in bedrooms;
//! rooms people only pass through ask for none.
//!
//! **Luminaires**: the items of a room whose part is a light of the installation
//! ([`crate::installation::Kind::Light`]). One on the ceiling hangs below it by the
//! height of its base above that face ([`set_suspension`]); its C0 plane follows the
//! turn of the item. Its light is the distribution of its part, or, when the part only
//! states a luminous flux, that of a matt surface shining downwards ([`light_of`]).

use crate::installation::{self, Kind};
use crate::issue::{Issue, Severity};
use crate::model::Project;
use crate::panel::{self, Enclosure, Face, ItemKind, PanelItem, PanelRotation};
use crate::parts::{Part, Photometry, Shared};
use openecraft_i18n::{tr, tr_const, tr_fmt};

pub use crate::model::lighting::RoomLighting;

pub mod arrange;
pub mod blind;
pub mod dome;
pub mod perez;
pub mod weather;
pub mod window_glare;
pub mod year;
pub mod daylight;
pub mod direct;
pub mod emergency;
pub mod furniture;
pub mod glare;
pub mod grid;
pub mod handover;
pub mod indirect;
pub mod isolines;
pub mod outside;
pub mod report;
pub mod result;
pub mod scene;
pub mod sky;
pub mod stf;
pub mod sun;
pub mod visibility;

pub use result::Calculation;
pub use scene::Kind as SceneKind;

/// Calculates the light of room `ri`; `None` if it is no room.
pub fn calculate(prj: &Project, ri: usize) -> Option<Calculation> {
    scene::scene(prj, ri).map(|s| result::calculate(&s))
}

/// A use of a room and the light it asks for.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Use {
    pub key: &'static str,
    /// English name, a catalog entry.
    pub name: &'static str,
    /// Maintained illuminance on the working plane, lx.
    pub lux: f32,
    /// Uniformity: smallest over average illuminance.
    pub uniformity: f32,
    /// Limit of the glare rating UGR; 0: none.
    pub ugr: f32,
    /// Daylight factor half of the working plane has to reach, percent; 0: none.
    pub daylight: f32,
}

const fn usage(key: &'static str, name: &'static str, lux: f32, uniformity: f32, ugr: f32, daylight: f32) -> Use {
    Use { key, name, lux, uniformity, ugr, daylight }
}

/// The uses a room can have, workplaces first, then the rooms of dwellings.
pub const USES: &[Use] = &[
    usage("office", tr_const!("Office"), 500.0, 0.6, 19.0, 2.0),
    usage("meeting", tr_const!("Meeting room"), 500.0, 0.6, 19.0, 2.0),
    usage("reception", tr_const!("Reception"), 300.0, 0.6, 22.0, 2.0),
    usage("classroom", tr_const!("Classroom"), 500.0, 0.6, 19.0, 2.0),
    usage("corridor", tr_const!("Corridor"), 100.0, 0.4, 28.0, 0.0),
    usage("stairs", tr_const!("Stairs"), 100.0, 0.4, 25.0, 0.0),
    usage("storeroom", tr_const!("Storeroom"), 100.0, 0.4, 25.0, 0.0),
    usage("archive", tr_const!("Archive"), 200.0, 0.4, 25.0, 0.0),
    usage("plant_room", tr_const!("Plant room, switchgear room"), 200.0, 0.4, 25.0, 0.0),
    usage("workshop_rough", tr_const!("Workshop, rough work"), 200.0, 0.4, 25.0, 2.0),
    usage("workshop", tr_const!("Workshop, medium work"), 300.0, 0.6, 25.0, 2.0),
    usage("workshop_fine", tr_const!("Workshop, fine work"), 500.0, 0.6, 22.0, 2.0),
    usage("commercial_kitchen", tr_const!("Commercial kitchen"), 500.0, 0.6, 22.0, 2.0),
    usage("canteen", tr_const!("Canteen, break room"), 200.0, 0.4, 22.0, 2.0),
    usage("washroom", tr_const!("Washroom, toilet"), 200.0, 0.4, 25.0, 0.0),
    usage("sales", tr_const!("Sales area"), 300.0, 0.4, 22.0, 0.0),
    usage("parking", tr_const!("Parking garage"), 75.0, 0.4, 25.0, 0.0),
    usage("living", tr_const!("Living room"), 100.0, 0.4, 0.0, 1.5),
    usage("kitchen", tr_const!("Kitchen"), 300.0, 0.4, 0.0, 2.0),
    usage("bathroom", tr_const!("Bathroom"), 200.0, 0.4, 0.0, 0.0),
    usage("bedroom", tr_const!("Bedroom"), 100.0, 0.4, 0.0, 1.0),
    usage("hallway", tr_const!("Hallway"), 100.0, 0.4, 0.0, 0.0),
];

/// The use with this key.
pub fn use_of(key: &str) -> Option<&'static Use> {
    let key = key.trim();
    USES.iter().find(|u| u.key.eq_ignore_ascii_case(key))
}

/// What the light of a room has to reach.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Target {
    /// Maintained illuminance on the working plane, lx.
    pub lux: f32,
    /// Uniformity; 0: none asked for.
    pub uniformity: f32,
    /// Limit of the glare rating UGR; 0: none.
    pub ugr: f32,
}

/// What the light of a room has to reach: its typed values, else those of its use;
/// `None` while neither says an illuminance (the room is not set up for the calculation).
pub fn target(l: &RoomLighting) -> Option<Target> {
    let of_use = use_of(&l.usage);
    let lux = if l.required > 0.0 { l.required } else { of_use.map_or(0.0, |u| u.lux) };
    let uniformity = if l.uniformity > 0.0 { l.uniformity } else { of_use.map_or(0.0, |u| u.uniformity) };
    (lux > 0.0).then_some(Target { lux, uniformity, ugr: glare_limit(l) })
}

/// The largest glare rating (UGR) a room allows: its typed limit, else that of its use;
/// 0: none.
pub fn glare_limit(l: &RoomLighting) -> f32 {
    if l.glare > 0.0 { l.glare } else { use_of(&l.usage).map_or(0.0, |u| u.ugr) }
}

/// Checks the values of a room's lighting before they are kept.
pub fn check_room(e: &Enclosure, l: &RoomLighting) -> Result<(), String> {
    if !l.usage.trim().is_empty() && use_of(&l.usage).is_none() {
        return Err(tr_fmt!("Unknown use of a room: {}", l.usage.trim()));
    }
    if l.required < 0.0 || !(0.0..=1.0).contains(&l.uniformity) {
        return Err(tr("The required illuminance cannot be negative, the uniformity lies between 0 and 1").to_string());
    }
    if l.glare != 0.0 && !(10.0..=40.0).contains(&l.glare) {
        return Err(tr("A limit of the glare rating lies between 10 and 40; 0 takes that of the use").to_string());
    }
    if [l.ceiling, l.walls, l.floor].iter().any(|r| !(0.0..=1.0).contains(r)) {
        return Err(tr("A reflectance lies between 0 and 1").to_string());
    }
    if !(l.maintenance > 0.0 && l.maintenance <= 1.0) {
        return Err(tr("The maintenance factor is above 0 and at most 1").to_string());
    }
    if !(l.plane >= 0.0 && l.plane < e.height) {
        return Err(tr_fmt!("The working plane has to lie between the floor and the ceiling at {} mm", e.height));
    }
    if l.wall_zone < 0.0 || l.grid < 0.0 {
        return Err(tr("The wall zone and the distance of the points cannot be negative").to_string());
    }
    if !(0.0..=100.0).contains(&l.daylight) {
        return Err(tr("A daylight factor lies between 0 and 100 %; 0 takes that of the use").to_string());
    }
    if !(l.glass_dirt > 0.0 && l.glass_dirt <= 1.0) {
        return Err(tr("What dirt leaves of the daylight on the glass is above 0 and at most 1").to_string());
    }
    if !(0.0..=2000.0).contains(&l.reveal) {
        return Err(tr("The outer walls of a room are 0 to 2000 mm thick").to_string());
    }
    Ok(())
}

/// Where the light distribution of a luminaire comes from.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Source {
    /// Its part has one: the file of its manufacturer.
    File,
    /// Its part only states a luminous flux: a matt surface shining downwards.
    Flux,
    /// Its part says nothing: it stays dark.
    Unknown,
}

impl Source {
    /// Machine readable name.
    pub fn key(self) -> &'static str {
        match self {
            Source::File => "file",
            Source::Flux => "flux",
            Source::Unknown => "none",
        }
    }
}

/// The luminous flux a part states in its technical data (`Luminous flux: 2000 lm`), lm.
pub fn flux_of(part: &Part) -> Option<f32> {
    let text = part.tech_value("Luminous flux")?.trim().replace(',', ".");
    let end = text.find(|c: char| !(c.is_ascii_digit() || c == '.')).unwrap_or(text.len());
    text[..end].parse().ok().filter(|f: &f32| *f > 0.0)
}

/// The light a part sends: its light distribution, else that of a matt surface with its
/// luminous flux, else none.
pub fn light_of(part: &Part) -> (Option<Shared<Photometry>>, Source) {
    if let Some(light) = &part.photometry {
        return (Some(light.clone()), Source::File);
    }
    // An emergency luminaire may only say what it gives in emergency operation.
    match flux_of(part).or_else(|| emergency::lumens(part)) {
        Some(flux) => (Some(Photometry::diffuse(flux).into()), Source::Flux),
        None => (None, Source::Unknown),
    }
}

/// Gives part `number` the light distribution `light`, or takes its one away. A part of
/// a bundled catalog goes into the project first.
pub fn set_part_light(prj: &mut Project, number: &str, light: Option<Photometry>) -> Result<(), String> {
    installation::take_part(prj, number).ok_or_else(|| tr_fmt!("Unknown part: {}", number))?;
    if !prj.parts.iter().any(|p| p.number == number) {
        // A part of the generic catalog: the project gets its own copy to change.
        let part = panel::part_by_number(prj, number).cloned().ok_or_else(|| tr_fmt!("Unknown part: {}", number))?;
        prj.parts.push(part);
    }
    let part = prj.parts.iter_mut().find(|p| p.number == number).ok_or_else(|| tr_fmt!("Unknown part: {}", number))?;
    part.photometry = light.map(Into::into);
    Ok(())
}

/// A luminaire in a room.
#[derive(Clone, Debug, PartialEq)]
pub struct Luminaire {
    pub item: u64,
    /// Its device tag (empty: not in the schematic).
    pub tag: String,
    pub part: String,
    /// Its middle in the floor plan of the room (x, z, mm).
    pub at: [f32; 2],
    /// Height above the floor, mm: of its underside on the ceiling, of its middle elsewhere.
    pub height: f32,
    /// How far it hangs below the ceiling, mm; `None`: it is not on the ceiling.
    pub suspension: Option<f32>,
    /// Turn of its C0 plane about the vertical, degrees.
    pub turn: f32,
    /// Into the room from the wall it is on (x, z of the floor plan); `None` on the ceiling.
    pub facing: Option<[f32; 2]>,
    /// Its footprint in the floor plan along x and z, mm.
    pub size: [f32; 2],
    pub light: Option<Shared<Photometry>>,
    pub source: Source,
    /// Luminous flux of its light, lm; 0: unknown.
    pub flux: f32,
    /// Electrical power, W; 0: unknown.
    pub power: f32,
    /// Luminous flux in emergency operation, lm; 0: it is dark then.
    pub emergency: f32,
    /// An emergency luminaire: it shines in emergency operation only.
    pub standby: bool,
}

impl Luminaire {
    /// What messages call it: its device tag, else its part.
    pub fn name(&self) -> &str {
        if self.tag.is_empty() { &self.part } else { &self.tag }
    }
}

fn luminaire(prj: &Project, e: &Enclosure, it: &PanelItem) -> Option<Luminaire> {
    if !matches!(it.kind, ItemKind::Device | ItemKind::Accessory) {
        return None;
    }
    let part = installation::find_part(prj, &it.part).filter(|p| installation::kind_of(p) == Some(Kind::Light))?;
    let (lo, hi) = panel::item_box(e, it);
    let on_ceiling = it.face == Face::Roof;
    // Room coordinates: y down from the ceiling.
    let below = if on_ceiling { hi[1] } else { (lo[1] + hi[1]) / 2.0 };
    let (light, source) = light_of(part);
    let power = light.as_ref().map(|l| l.power).filter(|w| *w > 0.0).or_else(|| crate::loads::parse_power(&part.power)).unwrap_or(0.0);
    let (emergency, standby) = emergency::operation(e, it, part, light.as_ref().map_or(0.0, |l| l.flux()));
    Some(Luminaire {
        item: it.id,
        tag: it.tag.clone(),
        part: it.part.clone(),
        at: [(lo[0] + hi[0]) / 2.0, (lo[2] + hi[2]) / 2.0],
        height: (e.height - below).clamp(0.0, e.height),
        suspension: on_ceiling.then_some(it.z.max(0.0)),
        turn: panel::device_rotation(prj, it).degrees() as f32,
        facing: panel::side(e, it.face).map(|w| w.normal),
        size: [hi[0] - lo[0], hi[2] - lo[2]],
        flux: light.as_ref().map_or(0.0, |l| l.flux()),
        light,
        source,
        power,
        emergency,
        standby,
    })
}

/// The luminaires of room `ri`, in the order of its items.
pub fn luminaires(prj: &Project, ri: usize) -> Vec<Luminaire> {
    let Some(e) = prj.layout.enclosures.get(ri).filter(|e| e.is_room()) else { return Vec::new() };
    e.items.iter().filter_map(|it| luminaire(prj, e, it)).collect()
}

/// The room (index) of luminaire `item`.
pub fn room_of_luminaire(prj: &Project, item: u64) -> Option<usize> {
    panel::rooms(&prj.layout).into_iter().find(|&ri| {
        let e = &prj.layout.enclosures[ri];
        e.item(item).is_some_and(|it| luminaire(prj, e, it).is_some())
    })
}

/// Hangs luminaire `item` on the ceiling of room `ri` `drop` mm below it (0: on it).
pub fn set_suspension(prj: &mut Project, ri: usize, item: u64, drop: f32) -> Result<(), String> {
    let e = prj.layout.enclosures.get_mut(ri).ok_or_else(|| tr_fmt!("No enclosure {}", ri))?;
    let height = e.height;
    let it = e.items.iter_mut().find(|i| i.id == item).ok_or_else(|| tr_fmt!("No item {}", item))?;
    if it.face != Face::Roof {
        return Err(tr("Only a luminaire on the ceiling hangs below it").to_string());
    }
    let most = (height - it.d).max(0.0);
    if !(drop >= 0.0 && drop <= most) {
        return Err(tr_fmt!("The luminaire can hang 0 to {} mm below the ceiling", most));
    }
    it.z = drop;
    Ok(())
}

/// Moves luminaire `item` on the ceiling of room `ri` so that its middle is at `at` (x and
/// z of the floor plan of the room, mm), as far as the ceiling reaches.
pub fn move_to(prj: &mut Project, ri: usize, item: u64, at: [f32; 2]) -> Result<(), String> {
    let e = prj.layout.enclosures.get(ri).ok_or_else(|| tr_fmt!("No enclosure {}", ri))?;
    let it = e.item(item).ok_or_else(|| tr_fmt!("No item {}", item))?;
    if it.face != Face::Roof {
        return Err(tr("Only a luminaire on the ceiling is moved on the floor plan").to_string());
    }
    let (lo, hi) = panel::item_box(e, it);
    let (from, to) = panel::bounds(&panel::outline(e));
    let (lo, size) = ([lo[0], lo[2]], [hi[0] - lo[0], hi[2] - lo[2]]);
    let by = [0, 1].map(|k| (at[k] - size[k] / 2.0).clamp(from[k], (to[k] - size[k]).max(from[k])) - lo[k]);
    let Some(it) = prj.layout.enclosures[ri].items.iter_mut().find(|i| i.id == item) else { return Ok(()) };
    it.x += by[0];
    it.y += by[1];
    Ok(())
}

/// Turns luminaire `item` of room `ri` to `degrees` (steps of 90°), about its middle.
/// (Not [`panel::rotate_items`], which is for devices that sit on rails.)
pub fn set_turn(prj: &mut Project, ri: usize, item: u64, degrees: f32) -> Result<(), String> {
    let wanted = Some(degrees).filter(|d| d.fract() == 0.0).and_then(|d| PanelRotation::from_degrees(d as i32)).ok_or_else(|| tr("A luminaire turns in steps of 90°").to_string())?;
    let e = prj.layout.enclosures.get(ri).ok_or_else(|| tr_fmt!("No enclosure {}", ri))?;
    let now = panel::device_rotation(prj, e.item(item).ok_or_else(|| tr_fmt!("No item {}", item))?);
    let Some(it) = prj.layout.enclosures[ri].items.iter_mut().find(|i| i.id == item) else { return Ok(()) };
    // Said outright from here on: a round or square luminaire shows no turn by its size.
    it.rotation = Some(now);
    while it.rotation != Some(wanted) {
        it.rotate();
    }
    Ok(())
}

/// What is missing or wrong in the inputs of the lighting calculation. A room counts once
/// it says what its light has to reach ([`target`]); while no room of the project does,
/// nothing is reported: the project is not lit by calculation.
pub fn problems(prj: &Project) -> Vec<Issue> {
    let rooms: Vec<(usize, Vec<Luminaire>)> = panel::rooms(&prj.layout).into_iter().map(|ri| (ri, luminaires(prj, ri))).collect();
    let set_up = |ri: usize| target(&prj.layout.enclosures[ri].lighting).is_some();
    if !rooms.iter().any(|(ri, _)| set_up(*ri)) {
        return Vec::new();
    }
    let mut out = Vec::new();
    for (ri, lights) in &rooms {
        let e = &prj.layout.enclosures[*ri];
        if !set_up(*ri) {
            if !lights.is_empty() {
                out.push(crate::issue!(Severity::Info, None, "Room {} has luminaires but no use or required illuminance for the lighting calculation", e.name));
            }
            continue;
        }
        let l = &e.lighting;
        if !l.usage.trim().is_empty() && use_of(&l.usage).is_none() {
            out.push(crate::issue!(Severity::Warning, None, "Room {}: the use {} is not in the table of the lighting requirements", e.name, l.usage.trim()));
        }
        if l.plane >= e.height {
            out.push(crate::issue!(Severity::Warning, None, "Room {}: the working plane at {} mm is not below the ceiling", e.name, l.plane));
        }
        if lights.is_empty() {
            out.push(crate::issue!(Severity::Info, None, "Room {} has a use for the lighting calculation but no luminaires", e.name));
        }
        let outline = panel::outline(e);
        for o in e.obstructions.iter().filter(|o| !panel::inside_outline(&outline, [o.x, o.z])) {
            out.push(crate::issue!(Severity::Warning, None, "Room {}: the furniture {} lies outside the floor plan of the room", e.name, o.name));
        }
        for (i, t) in e.task_areas.iter().enumerate().filter(|(_, t)| !panel::inside_outline(&outline, [t.x, t.z])) {
            out.push(crate::issue!(Severity::Warning, None, "Room {}: the task area {} lies outside the floor plan of the room", e.name, furniture::task_name(t, i)));
        }
        for (i, o) in e.observers.iter().enumerate().filter(|(_, o)| !panel::inside_outline(&outline, [o.x, o.z])) {
            out.push(crate::issue!(Severity::Warning, None, "Room {}: the observer {} stands outside the floor plan of the room", e.name, glare::observer_name(o, i)));
        }
        let mut named: Vec<&str> = Vec::new();
        for light in lights {
            if !panel::inside_outline(&outline, light.at) {
                out.push(crate::issue!(Severity::Warning, None, "Room {}: luminaire {} lies outside the floor plan of the room", e.name, light.name()));
            }
            // Once per part of the room.
            if light.source == Source::File || named.contains(&light.part.as_str()) {
                continue;
            }
            named.push(&light.part);
            if light.source == Source::Flux {
                out.push(crate::issue!(Severity::Info, None, "Room {}: {} has no light distribution and is calculated from its luminous flux, shining evenly downwards", e.name, light.part));
            } else {
                out.push(crate::issue!(Severity::Warning, None, "Room {}: {} has neither a light distribution nor a luminous flux and stays dark in the lighting calculation", e.name, light.part));
            }
        }
    }
    out
}

#[cfg(test)]
mod tests;

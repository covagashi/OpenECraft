//! Emergency lighting: the light that is left when the mains fail. Three kinds of places
//! ask for it ([`REQUIREMENTS`]): an escape route ([`EscapeRoute`], a line through the
//! rooms of a level), an open area (a room people cross without a marked route) and a
//! high-risk task area. Only the luminaires that shine in emergency operation count
//! ([`operation`]), with the light they give then, and only the light that reaches a
//! point straight from them: the usual rule, since nobody knows the surfaces when it
//! matters. A room in emergency operation is a scene of its own
//! ([`super::scene::emergency`]): its floor less a border, calculated like any room. A
//! route is calculated room by room at points along its centre line and along the edges
//! of its middle band ([`routes`]); light through doors does not count. Where luminaires
//! have to hang – at the exit, at bends, at doors – is checked by distance.
//!
//! **Requirements**: the values commonly published from EN 1838 – 1 lx on the centre
//! line of an escape route up to 2 m wide and half of it in its middle band, 0.5 lx in
//! an open area, largest to smallest illuminance at most 40 : 1, a tenth of its
//! illuminance but at least 15 lx on a high-risk task area. They are a planning aid and
//! replace neither the standard nor the rules of the place.
//!
//! **Luminaires**: a part says what it gives in emergency operation in its technical
//! data, as a flux or as a share of its flux (`Emergency luminous flux: 250 lm`,
//! `Emergency luminous flux: 10 %`). An emergency luminaire – a light whose subgroup,
//! number or description says so – shines then only, with all its light unless its part
//! says less. A luminaire placed in a room can be fitted with an emergency unit of its
//! own ([`set_unit`]), whatever its part says.

use super::scene::{self, Scene};
use super::{direct, furniture, grid, luminaires, Calculation, RoomLighting, Target};
use crate::installation::{self, Kind};
use crate::issue::{Issue, Severity};
use crate::model::lighting::TaskArea;
use crate::model::Project;
use crate::panel::{self, buildings, Enclosure, PanelItem, SitePose};
use crate::parts::{Part, Photometry, Shared};
use openecraft_i18n::{tr, tr_const, tr_fmt};

pub use crate::model::lighting::{EmergencyUnit, EscapeRoute};

/// What the emergency lighting of a kind of place has to reach.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Requirement {
    pub key: &'static str,
    /// English name, a catalog entry.
    pub name: &'static str,
    /// Smallest illuminance, lx.
    pub lux: f64,
    /// Largest over smallest illuminance allowed; 0: none.
    pub ratio: f64,
    /// Smallest over average illuminance asked for; 0: none.
    pub uniformity: f64,
}

/// An escape route up to [`WIDEST`] wide: on its centre line.
pub const ROUTE: Requirement = Requirement { key: "escape_route", name: tr_const!("Escape route"), lux: 1.0, ratio: 40.0, uniformity: 0.0 };
/// An open area: on its floor less a border of [`BORDER`].
pub const OPEN: Requirement = Requirement { key: "open_area", name: tr_const!("Open area"), lux: 0.5, ratio: 40.0, uniformity: 0.0 };
/// A high-risk task area: at least this, and [`RISK_SHARE`] of what it asks for.
pub const RISK: Requirement = Requirement { key: "high_risk", name: tr_const!("High-risk task area"), lux: 15.0, ratio: 0.0, uniformity: 0.1 };
/// What the places of the emergency lighting ask for.
pub const REQUIREMENTS: [Requirement; 3] = [ROUTE, OPEN, RISK];

/// The middle band of an escape route – half its width – reaches this share of what
/// its centre line asks for.
pub const BAND_SHARE: f64 = 0.5;
/// The share of its illuminance a high-risk task area keeps in emergency operation.
pub const RISK_SHARE: f32 = 0.1;
/// Height of the points above the floor, mm: on it, but not in it.
pub const FLOOR: f32 = 20.0;
/// The strip along the walls that is no part of an open area, mm.
pub const BORDER: f32 = 500.0;
/// An escape route is this wide at least and at most, mm; a wider one is an open area
/// or several routes.
pub const NARROWEST: f32 = 500.0;
pub const WIDEST: f32 = 2000.0;
/// Distance of the points along an escape route, mm.
pub const STEP: f32 = 250.0;
/// An emergency luminaire hangs within this distance of the exit, a bend and a door of
/// an escape route, mm.
pub const NEAR: f32 = 2000.0;
/// A turn of the route by more than this is a bend, degrees.
const BEND: f32 = 20.0;
/// A stretch of a route outside the rooms that is longer than this is reported, m (a
/// door is shorter).
const GAP: f64 = 1.0;
const MM: f64 = 0.001;

/// What a part says of its light in emergency operation: the number and whether it is
/// a share of its flux in percent.
fn stated(part: &Part) -> Option<(f32, bool)> {
    let text = part.tech_value("Emergency luminous flux")?.trim().replace(',', ".");
    let end = text.find(|c: char| !(c.is_ascii_digit() || c == '.')).unwrap_or(text.len());
    let value: f32 = text[..end].parse().ok().filter(|v: &f32| *v > 0.0)?;
    Some((value, text[end..].trim_start().starts_with('%')))
}

/// The luminous flux a part states for emergency operation, lm (not a share of its flux).
pub fn lumens(part: &Part) -> Option<f32> {
    stated(part).filter(|s| !s.1).map(|s| s.0)
}

/// The part is an emergency luminaire: a light that shines in emergency operation only.
pub fn standby(part: &Part) -> bool {
    installation::default_plan_symbol(Kind::Light, Some(part)) == "inst_emergency"
}

/// What luminaire `it` of room `e` gives in emergency operation, lm (0: it is dark
/// then), and whether it is an emergency luminaire. `flux` is the luminous flux of its
/// light.
pub fn operation(e: &Enclosure, it: &PanelItem, part: &Part, flux: f32) -> (f32, bool) {
    let standby = standby(part);
    if let Some(unit) = e.emergency_units.iter().find(|u| u.item == it.id && u.flux > 0.0) {
        return (unit.flux.min(flux), standby);
    }
    let of_part = match stated(part) {
        Some((share, true)) => flux * share.min(100.0) / 100.0,
        Some((lm, false)) => lm.min(flux),
        None if standby => flux,
        None => 0.0,
    };
    (of_part, standby)
}

/// A light distribution with `share` of its light.
pub fn dimmed(light: &Shared<Photometry>, share: f32) -> Shared<Photometry> {
    let mut dim = light.clone();
    if (share - 1.0).abs() > 1e-6 {
        let p = dim.make_mut();
        p.cd.iter_mut().for_each(|v| *v *= share);
        p.lamp_flux *= share;
    }
    dim
}

/// What a high-risk task area has to keep in emergency operation.
pub fn task_target(room: &RoomLighting, t: &TaskArea) -> Option<Target> {
    let usual = furniture::task_target(room, t).map_or(0.0, |g| g.lux);
    Some(Target { lux: (usual * RISK_SHARE).max(RISK.lux as f32), uniformity: RISK.uniformity as f32, ugr: 0.0 })
}

/// Largest over smallest illuminance; `None` where a point is dark.
pub fn ratio(minimum: f64, maximum: f64) -> Option<f64> {
    (minimum > 0.0).then(|| maximum / minimum)
}

/// How a small illuminance is written: two digits that count below 10 lx.
pub fn written(lux: f64) -> String {
    if lux < 0.995 {
        format!("{lux:.2}")
    } else if lux < 9.95 {
        format!("{lux:.1}")
    } else {
        format!("{lux:.0}")
    }
}

/// How the largest over the smallest illuminance is written: "12 : 1".
pub fn written_ratio(ratio: Option<f64>) -> String {
    match ratio {
        Some(r) if r < 9.95 => format!("{r:.1} : 1"),
        Some(r) if r < 9999.0 => format!("{r:.0} : 1"),
        _ => tr("unlimited").to_string(),
    }
}

/// The floor of an open area in emergency operation reaches what [`OPEN`] asks for.
pub fn open_meets(c: &Calculation) -> bool {
    c.minimum >= OPEN.lux && ratio(c.minimum, c.maximum).is_some_and(|r| r <= OPEN.ratio)
}

/// Room `ri` in emergency operation; `None` if it is no room.
pub fn calculate(prj: &Project, ri: usize) -> Option<Calculation> {
    scene::emergency(prj, ri).map(|s| super::result::calculate(&s))
}

/// What an escape route is called: its name, else its number on its level.
pub fn route_name(r: &EscapeRoute, index: usize) -> String {
    if r.name.trim().is_empty() { tr_fmt!("Escape route {}", index + 1) } else { r.name.trim().to_string() }
}

/// Escape route `id`: its building, its level and its place among the routes of that level.
pub fn find_route(prj: &Project, id: u64) -> Option<(usize, usize, usize)> {
    prj.layout.buildings.iter().enumerate().find_map(|(bi, b)| b.levels.iter().enumerate().find_map(|(li, l)| l.escape_routes.iter().position(|r| r.id == id).map(|i| (bi, li, i))))
}

/// Escape route `id`.
pub fn route(prj: &Project, id: u64) -> Option<&EscapeRoute> {
    find_route(prj, id).map(|(bi, li, i)| &prj.layout.buildings[bi].levels[li].escape_routes[i])
}

/// Length of the centre line of a route, mm.
pub fn length(r: &EscapeRoute) -> f32 {
    r.points.windows(2).map(|w| (w[1][0] - w[0][0]).hypot(w[1][1] - w[0][1])).sum()
}

/// Checks an escape route before it is kept.
pub fn check_route(r: &EscapeRoute) -> Result<(), String> {
    if r.points.len() < 2 || r.points.iter().flatten().any(|v| !v.is_finite()) {
        return Err(tr("An escape route has at least two points").to_string());
    }
    if r.points.windows(2).any(|w| (w[1][0] - w[0][0]).hypot(w[1][1] - w[0][1]) < 1.0) {
        return Err(tr("Two points of an escape route lie on each other").to_string());
    }
    if !(NARROWEST..=WIDEST).contains(&r.width) {
        return Err(tr_fmt!("An escape route is {} to {} mm wide; a wider one is an open area or several routes", NARROWEST, WIDEST));
    }
    Ok(())
}

/// Adds an escape route to level `level` (its id): the centre line through `points` of
/// the floor plan of the building, mm, from its start to the exit, `width` mm wide
/// (`None`: 1000). Its id.
pub fn add_route(prj: &mut Project, level: u64, points: Vec<[f32; 2]>, width: Option<f32>) -> Result<u64, String> {
    let (bi, li) = buildings::find_level(&prj.layout, level).ok_or_else(|| tr_fmt!("No level {}", level))?;
    let r = EscapeRoute { points, width: width.unwrap_or(EscapeRoute::default().width), ..EscapeRoute::default() };
    check_route(&r)?;
    let id = prj.new_id().max(1);
    prj.layout.buildings[bi].levels[li].escape_routes.push(EscapeRoute { id, ..r });
    Ok(id)
}

/// Changes escape route `id` by `change`; nothing is kept if the result does not pass
/// [`check_route`].
pub fn set_route(prj: &mut Project, id: u64, change: impl FnOnce(&mut EscapeRoute)) -> Result<(), String> {
    let (bi, li, i) = find_route(prj, id).ok_or_else(|| tr_fmt!("No escape route {}", id))?;
    let slot = &mut prj.layout.buildings[bi].levels[li].escape_routes[i];
    let mut r = slot.clone();
    change(&mut r);
    r.id = id;
    check_route(&r)?;
    *slot = r;
    Ok(())
}

/// Takes escape route `id` off its level.
pub fn remove_route(prj: &mut Project, id: u64) -> Result<(), String> {
    let (bi, li, i) = find_route(prj, id).ok_or_else(|| tr_fmt!("No escape route {}", id))?;
    prj.layout.buildings[bi].levels[li].escape_routes.remove(i);
    Ok(())
}

/// Fits luminaire `item` of room `ri` with an emergency unit that gives `flux` lm in
/// emergency operation, or takes its one away (`flux` 0): it then does what its part says.
pub fn set_unit(prj: &mut Project, ri: usize, item: u64, flux: f32) -> Result<(), String> {
    let light = luminaires(prj, ri).into_iter().find(|l| l.item == item).ok_or_else(|| tr_fmt!("No luminaire {}", item))?;
    if flux.is_nan() || flux < 0.0 || flux > light.flux {
        return Err(tr_fmt!("In emergency operation luminaire {} gives 0 to {} lm, the luminous flux of its light", light.name(), light.flux));
    }
    let e = &mut prj.layout.enclosures[ri];
    // Units of luminaires that are gone go with it.
    let items: Vec<u64> = e.items.iter().map(|i| i.id).collect();
    e.emergency_units.retain(|u| u.item != item && items.contains(&u.item));
    if flux > 0.0 {
        e.emergency_units.push(EmergencyUnit { item, flux });
    }
    Ok(())
}

/// Point `q` of the floor plan of room `ri` in the floor plan of its building; `None`
/// for a room that stands on no level.
pub fn in_building(prj: &Project, ri: usize, q: [f32; 2]) -> Option<[f32; 2]> {
    let b = &prj.layout.buildings[buildings::building_of(&prj.layout, ri)?];
    let plant = panel::site_poses(prj).get(ri)?.apply([q[0], 0.0, q[1]]);
    let v = buildings::building_pose(b).local(plant);
    Some([v[0], v[2]])
}

/// A line to begin an escape route of room `ri` with, in the floor plan of the room:
/// from its middle to its first door, without a door along its longer side.
pub fn first_line(e: &Enclosure) -> Vec<[f32; 2]> {
    let (lo, hi) = panel::bounds(&panel::outline(e));
    let middle = [(lo[0] + hi[0]) / 2.0, (lo[1] + hi[1]) / 2.0];
    let door = e.items.iter().filter(|i| i.opening == panel::Opening::Door).find_map(|i| {
        let w = panel::side(e, i.face)?;
        let (s, r) = (w.start(), w.right());
        Some([s[0] + r[0] * (i.x + i.w / 2.0), s[1] + r[1] * (i.x + i.w / 2.0)])
    });
    match door {
        Some(door) if (door[0] - middle[0]).hypot(door[1] - middle[1]) >= 1.0 => vec![middle, door],
        _ if hi[0] - lo[0] >= hi[1] - lo[1] => vec![[lo[0] + (hi[0] - lo[0]) * 0.25, middle[1]], [lo[0] + (hi[0] - lo[0]) * 0.75, middle[1]]],
        _ => vec![[middle[0], lo[1] + (hi[1] - lo[1]) * 0.25], [middle[0], lo[1] + (hi[1] - lo[1]) * 0.75]],
    }
}

/// The emergency unit luminaire `item` of room `e` is fitted with: its flux, lm.
pub fn unit(e: &Enclosure, item: u64) -> Option<f32> {
    e.emergency_units.iter().find(|u| u.item == item && u.flux > 0.0).map(|u| u.flux)
}

/// Where an emergency luminaire has to hang near an escape route.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PlaceKind {
    /// The route turns.
    Bend,
    /// The route passes from one room into the next.
    Door,
    /// The end of the route.
    Exit,
}

impl PlaceKind {
    /// Machine readable name.
    pub fn key(self) -> &'static str {
        match self {
            PlaceKind::Bend => "bend",
            PlaceKind::Door => "door",
            PlaceKind::Exit => "exit",
        }
    }
}

/// A place of an escape route where an emergency luminaire has to hang.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Place {
    pub kind: PlaceKind,
    /// In the floor plan of the building, mm.
    pub at: [f32; 2],
    /// An emergency luminaire hangs within [`NEAR`] of it.
    pub lit: bool,
}

/// A point of the centre line of an escape route.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Sample {
    /// In the floor plan of the building, mm.
    pub at: [f32; 2],
    /// Maintained illuminance on the floor, lx; `None`: the point lies in no room or in
    /// a piece of furniture.
    pub lux: Option<f64>,
}

/// What the calculation found on an escape route.
#[derive(Clone, Debug, PartialEq)]
pub struct RouteResult {
    /// The id of its level and its own.
    pub level: u64,
    pub id: u64,
    pub name: String,
    /// Width, mm, and length of its centre line, m.
    pub width: f32,
    pub length: f64,
    /// The points of its centre line from its start to the exit.
    pub samples: Vec<Sample>,
    /// Smallest and largest maintained illuminance on the centre line, lx.
    pub minimum: f64,
    pub maximum: f64,
    /// Smallest maintained illuminance on the edges of the middle band, lx.
    pub band: f64,
    /// The darkest point of the centre line.
    pub darkest: Option<[f32; 2]>,
    /// The longest stretch of the centre line that was not calculated, m.
    pub gap: f64,
    /// Where emergency luminaires have to hang.
    pub places: Vec<Place>,
    /// The rooms it runs through.
    pub rooms: Vec<usize>,
}

impl RouteResult {
    /// Largest over smallest illuminance on the centre line.
    pub fn ratio(&self) -> Option<f64> {
        ratio(self.minimum, self.maximum)
    }

    /// The centre line is bright enough.
    pub fn bright(&self) -> bool {
        self.minimum >= ROUTE.lux
    }

    /// The middle band is bright enough.
    pub fn band_bright(&self) -> bool {
        self.band >= ROUTE.lux * BAND_SHARE
    }

    /// The light along the centre line is even enough.
    pub fn even(&self) -> bool {
        self.ratio().is_some_and(|r| r <= ROUTE.ratio)
    }

    /// The route reaches what [`ROUTE`] asks for (where luminaires hang is not part of it).
    pub fn meets(&self) -> bool {
        self.bright() && self.band_bright() && self.even()
    }
}

/// The rooms of a level in emergency operation.
struct Floor {
    /// Where the building stands in the plant.
    pose: SitePose,
    /// The rooms: index, scene and where they stand in the plant.
    rooms: Vec<(usize, Scene, SitePose)>,
    /// The luminaires that shine in emergency operation, in the plant (x, z), mm.
    lamps: Vec<[f32; 2]>,
}

impl Floor {
    fn of(prj: &Project, poses: &[SitePose], bi: usize, level: u64) -> Floor {
        let rooms: Vec<(usize, Scene, SitePose)> = buildings::rooms_on(&prj.layout, level).into_iter().filter_map(|ri| Some((ri, scene::emergency(prj, ri)?, *poses.get(ri)?))).collect();
        let lamps = rooms
            .iter()
            .flat_map(|(_, s, pose)| {
                s.lights.iter().map(move |l| {
                    let q = pose.apply([(l.at[0] / MM) as f32, 0.0, (l.at[1] / MM) as f32]);
                    [q[0], q[2]]
                })
            })
            .collect();
        Floor { pose: buildings::building_pose(&prj.layout.buildings[bi]), rooms, lamps }
    }

    fn plant(&self, q: [f32; 2]) -> [f32; 2] {
        let v = self.pose.apply([q[0], 0.0, q[1]]);
        [v[0], v[2]]
    }

    /// The room point `q` of the floor plan of the building lies in (its place in
    /// `rooms`) and the light on its floor there, lx; `None` in no room, the light
    /// `None` in a piece of furniture.
    fn light(&self, q: [f32; 2]) -> Option<(usize, Option<f64>)> {
        let plant = self.pose.apply([q[0], 0.0, q[1]]);
        self.rooms.iter().enumerate().find_map(|(k, (_, s, pose))| {
            let local = pose.local(plant);
            let v = [f64::from(local[0]) * MM, f64::from(local[2]) * MM];
            if !grid::inside(&s.outline, v) {
                return None;
            }
            let open = !s.blockers.iter().any(|b| grid::inside(b, v)) && grid::free(s, v, s.plane);
            // An empty sum is -0.
            Some((k, open.then(|| s.lights.iter().map(|l| direct::illuminance(s, l, [v[0], v[1], s.plane])).sum::<f64>() * s.maintenance + 0.0)))
        })
    }

    fn near(&self, q: [f32; 2]) -> bool {
        let at = self.plant(q);
        self.lamps.iter().any(|l| (l[0] - at[0]).hypot(l[1] - at[1]) <= NEAR)
    }
}

fn route_result(floor: &Floor, level: u64, r: &EscapeRoute, index: usize) -> RouteResult {
    let mut out = RouteResult {
        level,
        id: r.id,
        name: route_name(r, index),
        width: r.width,
        length: f64::from(length(r)) * MM,
        samples: Vec::new(),
        minimum: 0.0,
        maximum: 0.0,
        band: 0.0,
        darkest: None,
        gap: 0.0,
        places: Vec::new(),
        rooms: Vec::new(),
    };
    let (mut least, mut band) = (f64::INFINITY, f64::INFINITY);
    // The last point that was calculated and its room; the stretch without one since.
    let mut last: Option<([f32; 2], usize)> = None;
    let mut dark = 0.0;
    let mut sample = |out: &mut RouteResult, at: [f32; 2], across: [f32; 2], step: f64| {
        let found = floor.light(at);
        let lux = found.and_then(|f| f.1);
        out.samples.push(Sample { at, lux });
        let Some((room, Some(lux))) = found else {
            dark += step;
            out.gap = out.gap.max(dark);
            return;
        };
        dark = 0.0;
        if lux < least {
            (least, out.darkest) = (lux, Some(at));
        }
        out.maximum = out.maximum.max(lux);
        let ri = floor.rooms[room].0;
        if !out.rooms.contains(&ri) {
            out.rooms.push(ri);
        }
        if let Some((before, _)) = last.filter(|l| l.1 != room) {
            let at = [(before[0] + at[0]) / 2.0, (before[1] + at[1]) / 2.0];
            out.places.push(Place { kind: PlaceKind::Door, at, lit: floor.near(at) });
        }
        last = Some((at, room));
        // The edges of the middle band, as far as they lie in the room.
        for side in [-0.25, 0.25] {
            let edge = [at[0] + across[0] * r.width * side, at[1] + across[1] * r.width * side];
            if let Some((_, Some(lux))) = floor.light(edge) {
                band = band.min(lux);
            }
        }
    };
    let mut before: Option<[f32; 2]> = None;
    for (k, w) in r.points.windows(2).enumerate() {
        let d = [w[1][0] - w[0][0], w[1][1] - w[0][1]];
        let len = d[0].hypot(d[1]);
        let along = [d[0] / len, d[1] / len];
        if before.is_some_and(|b: [f32; 2]| (b[0] * along[0] + b[1] * along[1]).clamp(-1.0, 1.0).acos().to_degrees() > BEND) {
            out.places.push(Place { kind: PlaceKind::Bend, at: w[0], lit: floor.near(w[0]) });
        }
        before = Some(along);
        let n = (len / STEP).ceil().max(1.0) as usize;
        for i in 0..n {
            let t = i as f32 / n as f32;
            sample(&mut out, [w[0][0] + d[0] * t, w[0][1] + d[1] * t], [-along[1], along[0]], f64::from(len) * MM / n as f64);
        }
        if k + 2 == r.points.len() {
            sample(&mut out, w[1], [-along[1], along[0]], 0.0);
        }
    }
    if let Some(end) = r.points.last() {
        out.places.push(Place { kind: PlaceKind::Exit, at: *end, lit: floor.near(*end) });
    }
    out.minimum = if least.is_finite() { least } else { 0.0 };
    out.band = if band.is_finite() { band } else { out.minimum };
    out
}

/// The escape routes of the project with their light in emergency operation, level by
/// level.
pub fn routes(prj: &Project) -> Vec<RouteResult> {
    let poses = panel::site_poses(prj);
    let mut out = Vec::new();
    for (bi, b) in prj.layout.buildings.iter().enumerate() {
        for level in b.levels.iter().filter(|l| !l.escape_routes.is_empty()) {
            let floor = Floor::of(prj, &poses, bi, level.id);
            out.extend(level.escape_routes.iter().enumerate().map(|(i, r)| route_result(&floor, level.id, r, i)));
        }
    }
    out
}

/// The rooms whose emergency lighting is asked for: open areas and rooms with a
/// high-risk task area.
pub fn rooms(prj: &Project) -> Vec<usize> {
    panel::rooms(&prj.layout).into_iter().filter(|&ri| asked(&prj.layout.enclosures[ri])).collect()
}

/// The room is an open area or has a high-risk task area.
pub fn asked(e: &Enclosure) -> bool {
    e.lighting.open_area || e.task_areas.iter().any(|t| t.high_risk)
}

/// The project has an escape route, an open area or a high-risk task area: its
/// emergency lighting is planned.
pub fn planned(prj: &Project) -> bool {
    prj.layout.buildings.iter().any(|b| b.levels.iter().any(|l| !l.escape_routes.is_empty())) || !rooms(prj).is_empty()
}

/// Where the emergency lighting does not reach what it has to: an escape route that is
/// too dark or too uneven or has no luminaire at its exit, a bend or a door, an open
/// area or a high-risk task area with too little light.
pub fn problems(prj: &Project) -> Vec<Issue> {
    let mut out = Vec::new();
    for r in routes(prj) {
        if r.gap > GAP {
            out.push(crate::issue!(Severity::Warning, None, "Escape route {}: {} m of it lie outside the rooms of its level or in furniture and are not calculated", r.name, format!("{:.1}", r.gap)));
        }
        if r.rooms.is_empty() {
            continue;
        }
        if !r.bright() {
            out.push(crate::issue!(Severity::Warning, None, "Escape route {}: {} lx at the darkest point of its centre line in emergency operation, {} lx are asked for", r.name, written(r.minimum), ROUTE.lux));
        } else if !r.band_bright() {
            out.push(crate::issue!(Severity::Warning, None, "Escape route {}: {} lx at the darkest point of its middle band in emergency operation, {} lx are asked for", r.name, written(r.band), ROUTE.lux * BAND_SHARE));
        }
        if r.minimum > 0.0 && !r.even() {
            out.push(crate::issue!(Severity::Warning, None, "Escape route {}: its brightest point has {} times the light of its darkest in emergency operation, at most {} times is allowed", r.name, format!("{:.0}", r.ratio().unwrap_or(0.0)), ROUTE.ratio));
        }
        let unlit = |kind: PlaceKind| r.places.iter().filter(|p| p.kind == kind && !p.lit).count();
        let within = f64::from(NEAR) * MM;
        if unlit(PlaceKind::Exit) > 0 {
            out.push(crate::issue!(Severity::Warning, None, "Escape route {}: no emergency luminaire within {} m of its exit", r.name, within));
        }
        if unlit(PlaceKind::Bend) > 0 {
            out.push(crate::issue!(Severity::Warning, None, "Escape route {}: no emergency luminaire within {} m of a bend ({} of its bends)", r.name, within, unlit(PlaceKind::Bend)));
        }
        if unlit(PlaceKind::Door) > 0 {
            out.push(crate::issue!(Severity::Warning, None, "Escape route {}: no emergency luminaire within {} m of a door it passes ({} of its doors)", r.name, within, unlit(PlaceKind::Door)));
        }
    }
    for ri in rooms(prj) {
        let e = &prj.layout.enclosures[ri];
        let Some(c) = calculate(prj, ri) else { continue };
        if e.lighting.open_area {
            if c.minimum < OPEN.lux {
                out.push(crate::issue!(Severity::Warning, None, "Room {}: {} lx at the darkest point of the open area in emergency operation, {} lx are asked for", e.name, written(c.minimum), OPEN.lux));
            } else if !open_meets(&c) {
                out.push(crate::issue!(Severity::Warning, None, "Room {}: the brightest point of the open area has {} times the light of its darkest in emergency operation, at most {} times is allowed", e.name, format!("{:.0}", ratio(c.minimum, c.maximum).unwrap_or(0.0)), OPEN.ratio));
            }
        }
        for t in c.tasks.iter().filter(|t| t.meets() == Some(false)) {
            let asked = t.target.map_or(0.0, |g| g.lux);
            if t.average < f64::from(asked) {
                out.push(crate::issue!(Severity::Warning, None, "Room {}: the high-risk task area {} keeps {} lx in emergency operation, {} lx are asked for", e.name, t.name, written(t.average), asked));
            } else {
                out.push(crate::issue!(Severity::Warning, None, "Room {}: the high-risk task area {} has a uniformity of {} in emergency operation, {} is asked for", e.name, t.name, format!("{:.2}", t.uniformity), RISK.uniformity));
            }
        }
    }
    out
}

#[cfg(test)]
mod tests;

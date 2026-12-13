//! The lighting plan: the rooms of a level in the plant with the calculated light under
//! them as a map – bands of illuminance in colours, the lines between the bands, the
//! values at the points –, the furniture, the task areas and the observers of the rooms
//! and the luminaires as their plan symbols; over them the escape routes of the level
//! ([`draw_routes`]). Drawn through
//! [`Draw`], so the view of the editor and a printed report show the same picture.
//! `Draw` has no transparency: the map lies under the walls, not over them.

use super::installation_plan::{draw_room, plant, symbol_sized, Map};
use super::*;
use crate::installation::{self, Kind};
use crate::lighting::emergency::{self, PlaceKind, RouteResult};
use crate::lighting::isolines::{self, COLOURS};
use crate::lighting::{daylight, furniture, glare, SceneKind};
use crate::lighting::Calculation;
use crate::panel::EnclosureExt;

const THIN: f32 = 0.18;
/// Height of the names of the rooms and of the values at the points, mm on the plan.
const NAME: f32 = 2.4;
const VALUE: f32 = 1.5;
/// Radius of the symbols of the luminaires, mm on the plan.
pub const SYMBOL: f32 = 2.4;
/// Radius of the mark of an observer on the plan, mm of paper.
pub const OBSERVER: f32 = 1.3;
/// Half the side of the mark of a point of an escape route, mm of paper.
pub const ROUTE_POINT: f32 = 0.9;
/// The colour of an escape route, and of what is missing on it.
const ROUTE: [u8; 3] = [0, 140, 70];
const MISSING: [u8; 3] = [200, 40, 40];

/// What of a result the plan shows.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Show {
    /// The bands of illuminance in their colours.
    pub colours: bool,
    /// The lines between the bands.
    pub isolines: bool,
    /// The illuminance at the points of the calculation.
    pub values: bool,
    /// The glare rating at the assumed seats of a room without observers.
    pub glare: bool,
    /// The scene the rooms are shown in: the results are those of that scene.
    pub scene: SceneKind,
}

impl Default for Show {
    fn default() -> Self {
        Show { colours: true, isolines: true, values: false, glare: false, scene: SceneKind::Normal }
    }
}

/// The result of a room for the plan.
pub struct RoomMap<'a> {
    /// Index of the room.
    pub room: usize,
    pub result: &'a Calculation,
    /// The result is of the room as it is; an earlier one is drawn without its numbers.
    pub current: bool,
}

/// The levels with rooms: their id and name, building by building from the lowest
/// level up, and last the rooms that stand on no level (id 0).
pub fn levels(prj: &Project) -> Vec<(u64, String)> {
    let layout = &prj.layout;
    let mut out: Vec<(u64, String)> = layout
        .buildings
        .iter()
        .flat_map(|b| b.levels.iter().map(move |l| (l.id, format!("{} {}", b.name, l.name).trim().to_string())))
        .filter(|(id, _)| !panel::buildings::rooms_on(layout, *id).is_empty())
        .collect();
    if !rooms_of(prj, 0).is_empty() {
        out.push((0, tr("Rooms without a level").to_string()));
    }
    out
}

/// The rooms (indices) of level `level`; 0: the rooms that stand on no level.
pub fn rooms_of(prj: &Project, level: u64) -> Vec<usize> {
    let layout = &prj.layout;
    if level != 0 {
        return panel::buildings::rooms_on(layout, level);
    }
    panel::rooms(layout).into_iter().filter(|&r| panel::buildings::level_by_id(layout, layout.enclosures[r].level).is_none()).collect()
}

/// The extent of `rooms` in the plant with their walls (x, z, mm); `None` without rooms.
pub fn extent(prj: &Project, rooms: &[usize]) -> Option<([f32; 2], [f32; 2])> {
    let poses = panel::site_poses(prj);
    let mut pts: Vec<[f32; 2]> = Vec::new();
    for &ri in rooms {
        let e = prj.layout.enclosures.get(ri)?;
        let t = e.wall();
        for w in panel::walls(e) {
            for q in [w.a, w.b] {
                pts.push(plant(&poses[ri], [q[0] - w.normal[0] * t, q[1] - w.normal[1] * t]));
            }
        }
    }
    (!pts.is_empty()).then(|| panel::bounds(&pts))
}

/// The colour of a blind that is lowered.
pub const BLIND: [u8; 3] = [150, 60, 200];

/// The colour of the outline of a patch of sunlight.
pub const SUN: [u8; 3] = [255, 150, 0];

/// A point of the floor plan of a room (m, as the calculation has it) on the plan.
fn on_plan(pose: &panel::SitePose, map: &Map, q: [f64; 2]) -> P {
    map.at(plant(pose, [(q[0] * 1000.0) as f32, (q[1] * 1000.0) as f32]))
}

/// The ink of a text on the band of `lux` of result `c`: light on the dark bands, dark
/// on the bright ones.
fn ink_on(c: &Calculation, lux: f64) -> Ink {
    Ink::Color(if isolines::band_in(c.kind, lux) < 7 { [255; 3] } else { [0; 3] })
}

/// A value of result `c` as its number: whole lux, in emergency operation with the
/// digits that count, a daylight factor with a decimal.
pub fn number(c: &Calculation, lux: f64) -> String {
    c.kind.written(lux)
}

/// A limit between two bands as its number ("0.5", "500").
fn limit(lux: f64) -> String {
    if lux.fract() != 0.0 { format!("{lux}") } else { format!("{lux:.0}") }
}

fn draw_map(d: &mut dyn Draw, pose: &panel::SitePose, map: &Map, c: &Calculation, show: Show) {
    let g = &c.grid;
    let value = |i: usize| f64::from(c.values[i]);
    if show.colours {
        // Cut finer than the grid when the room was calculated: the bands follow the light.
        for run in &c.bands {
            let ([x0, z0], [x1, z1]) = (run.lo, run.hi);
            let corners = [[x0, z0], [x1, z0], [x1, z1], [x0, z1]].map(|q| on_plan(pose, map, q));
            // With an outline in its colour: no gaps between the boxes.
            d.poly(&corners, true, THIN / 2.0, Ink::Color(COLOURS[usize::from(run.band)]), true);
        }
    }
    if show.isolines {
        for level in isolines::levels(c) {
            // On the colours a line in the ink of the drawing, alone in the colour of its band.
            let ink = if show.colours { Ink::Line } else { Ink::Color(isolines::colour_in(c.kind, level)) };
            let lines = isolines::lines(c, level);
            for [a, b] in &lines {
                d.line(on_plan(pose, map, *a), on_plan(pose, map, *b), if show.colours { THIN } else { THIN * 2.0 }, ink, false);
            }
            // Its value at its longest piece.
            let longest = lines.iter().max_by(|a, b| length(a).total_cmp(&length(b)));
            if let Some([a, b]) = longest.filter(|_| !show.values) {
                let at = on_plan(pose, map, [(a[0] + b[0]) / 2.0, (a[1] + b[1]) / 2.0]);
                d.text(at, &limit(level), VALUE, Anchor::Center, VAnchor::Middle, if show.colours { ink_on(c, level) } else { Ink::Text });
            }
        }
    }
    // Where the sun lands on the floor, and along the walls it lands on.
    for patch in &c.sunlit {
        let outline: Vec<P> = patch.iter().map(|q| on_plan(pose, map, [q[0], q[1]])).collect();
        d.poly(&outline, true, THIN * 3.0, Ink::Color(SUN), false);
    }
    // The blinds that are lowered, along their windows.
    for quad in &c.blinds {
        d.line(on_plan(pose, map, [quad[0][0], quad[0][1]]), on_plan(pose, map, [quad[1][0], quad[1][1]]), THIN * 5.0, Ink::Color(BLIND), false);
    }
    if show.values {
        // As many points as have room for their number on the plan.
        let apart = |k: usize| {
            let (a, b) = (on_plan(pose, map, [0.0, 0.0]), on_plan(pose, map, if k == 0 { [g.step[0], 0.0] } else { [0.0, g.step[1]] }));
            (b.x - a.x).hypot(b.y - a.y).max(1e-3)
        };
        let every = [(VALUE * 3.2 / apart(0)).ceil().max(1.0) as usize, (VALUE * 1.6 / apart(1)).ceil().max(1.0) as usize];
        for i in g.points().into_iter().filter(|i| (i % g.nx).is_multiple_of(every[0]) && (i / g.nx).is_multiple_of(every[1])) {
            let ink = if show.colours { ink_on(c, value(i)) } else { Ink::Text };
            d.text(on_plan(pose, map, g.point(i)), &number(c, value(i)), VALUE, Anchor::Center, VAnchor::Middle, ink);
        }
    }
}

/// Draws the furniture of room `ri` as its outlines – crossed out where it stands
/// through the working plane and takes its place – and the task areas dashed, each with
/// its average illuminance when `result` is of the room as it is.
fn draw_furniture(d: &mut dyn Draw, prj: &Project, ri: usize, pose: &panel::SitePose, map: &Map, result: Option<&Calculation>, picked: Option<u64>) {
    let e = &prj.layout.enclosures[ri];
    let on = |q: [f32; 2]| map.at(plant(pose, q));
    let ink = |id: u64| if picked == Some(id) { Ink::Selected } else { Ink::Line };
    for o in &e.obstructions {
        let pts = furniture::footprint(o).map(on);
        d.poly(&pts, true, THIN * 1.6, ink(o.id), false);
        if o.lift < e.lighting.plane && o.lift + o.height > e.lighting.plane {
            d.line(pts[0], pts[2], THIN, ink(o.id), false);
            d.line(pts[1], pts[3], THIN, ink(o.id), false);
        }
    }
    for t in &e.task_areas {
        let pts = furniture::outline(t).map(on);
        for k in 0..4 {
            d.line(pts[k], pts[(k + 1) % 4], THIN * 1.6, ink(t.id), true);
        }
        if let Some((c, r)) = result.and_then(|c| c.tasks.iter().find(|r| r.id == t.id).map(|r| (c, r))) {
            let text = tr_fmt!("{} lx", number(c, r.average));
            let (at, wide) = (on([t.x, t.z]), text.chars().count() as f32 * VALUE * 0.6);
            d.rect(at - p(wide / 2.0 + 0.3, VALUE * 0.7), at + p(wide / 2.0 + 0.3, VALUE * 0.7), 0.0, Ink::Paper, true);
            d.text(at, &text, VALUE, Anchor::Center, VAnchor::Middle, Ink::Text);
        }
    }
}

/// Draws someone at `at` of the plan who looks towards `toward`: a circle with a tip,
/// and `text` below it on paper.
fn draw_seat(d: &mut dyn Draw, at: P, toward: P, text: Option<String>, ink: Ink) {
    let (dx, dy) = (toward.x - at.x, toward.y - at.y);
    let len = dx.hypot(dy).max(1e-6);
    let (ux, uy) = (dx / len, dy / len);
    let along = |k: f32, side: f32| p(at.x + ux * k - uy * side, at.y + uy * k + ux * side);
    d.poly(&[along(OBSERVER * 0.9, OBSERVER * 0.8), along(OBSERVER * 2.4, 0.0), along(OBSERVER * 0.9, -OBSERVER * 0.8)], true, THIN, ink, true);
    d.circle(at, OBSERVER, 0.0, Ink::Paper, true);
    d.circle(at, OBSERVER, THIN * 1.6, ink, false);
    if let Some(text) = text {
        let (below, wide) = (at + p(0.0, OBSERVER + VALUE * 1.1), text.chars().count() as f32 * VALUE * 0.6);
        d.rect(below - p(wide / 2.0 + 0.3, VALUE * 0.7), below + p(wide / 2.0 + 0.3, VALUE * 0.7), 0.0, Ink::Paper, true);
        d.text(below, &text, VALUE, Anchor::Center, VAnchor::Middle, Ink::Text);
    }
}

/// The observers of a room with their glare rating once `result` has one, and with
/// `assumed` the seats a room without observers is rated at, each looking its worst way.
fn draw_observers(d: &mut dyn Draw, e: &panel::Enclosure, on: &dyn Fn([f32; 2]) -> P, result: Option<&Calculation>, assumed: bool, picked: Option<u64>) {
    let glare = result.and_then(|c| c.glare.as_ref());
    let windows = result.and_then(|c| c.window_glare.as_ref());
    for o in &e.observers {
        let (s, c) = o.angle.to_radians().sin_cos();
        let of_windows = || windows.and_then(|g| g.of(o.id)).map(|s| tr_fmt!("DGP {}", format!("{:.2}", s.dgp)));
        let text = glare.and_then(|g| g.of(o.id)).map(|s| tr_fmt!("UGR {}", glare::written(s.ugr))).or_else(of_windows);
        draw_seat(d, on([o.x, o.z]), on([o.x + 1000.0 * c, o.z + 1000.0 * s]), text, if picked == Some(o.id) { Ink::Selected } else { Ink::Line });
    }
    for s in glare.filter(|g| assumed && g.assumed).map_or(&[][..], |g| &g.seats) {
        let at = [s.at[0] * 1000.0, s.at[1] * 1000.0];
        draw_seat(d, on(at), on([at[0] + 1000.0 * s.view[0], at[1] + 1000.0 * s.view[1]]), Some(glare::written(s.ugr)), Ink::Line);
    }
    for s in windows.filter(|g| assumed && g.assumed).map_or(&[][..], |g| &g.seats) {
        let at = [s.at[0] * 1000.0, s.at[1] * 1000.0];
        draw_seat(d, on(at), on([at[0] + 1000.0 * s.view[0], at[1] + 1000.0 * s.view[1]]), Some(format!("{:.2}", s.dgp)), Ink::Line);
    }
}

/// A lit piece of a surface of a room in the plant, for a view in 3D.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Face {
    /// Its corners in the plant (x, height, z), mm.
    pub corners: [[f32; 3]; 4],
    /// Into the room, length 1: the side the piece is seen from.
    pub normal: [f32; 3],
    /// The colour of its illuminance, as on the map and in the legend.
    pub colour: [u8; 3],
    /// Maintained illuminance, lx.
    pub lux: f32,
}

/// The surfaces of a room piece by piece in the colours of their illuminance, the room
/// standing in the plant by `pose`.
pub fn faces(pose: &panel::SitePose, c: &Calculation) -> Vec<Face> {
    // The calculation has x, z and the height in m; the plant x, the height and z in mm.
    let at = |q: [f32; 3]| pose.apply([q[0] * 1000.0, q[2] * 1000.0, q[1] * 1000.0]);
    let zero = at([0.0; 3]);
    c.patches
        .iter()
        .map(|patch| {
            let toward = at(patch.normal);
            Face { corners: patch.corners.map(at), normal: [0, 1, 2].map(|k| (toward[k] - zero[k]) / 1000.0), colour: isolines::colour_in(c.kind, f64::from(patch.lux)), lux: patch.lux }
        })
        .collect()
}

fn length(s: &[[f64; 2]; 2]) -> f64 {
    (s[1][0] - s[0][0]).hypot(s[1][1] - s[0][1])
}

/// What a room says of its light below its name.
pub fn summary(c: &Calculation) -> String {
    if c.kind == SceneKind::Daylight {
        return if c.maximum > 0.0 {
            tr_fmt!("Daylight factor {} %, {} % on half of the working plane", daylight::written(c.average), daylight::written(c.median))
        } else {
            tr("Daylight: no window to the sky").to_string()
        };
    }
    if c.emergency() {
        return match emergency::ratio(c.minimum, c.maximum) {
            _ if c.lights == 0 => tr("Emergency operation: no light").to_string(),
            ratio => tr_fmt!("Emergency operation: {} lx at the darkest point, {}", emergency::written(c.minimum), emergency::written_ratio(ratio)),
        };
    }
    if c.kind == SceneKind::Autonomy {
        return tr_fmt!("Daylight autonomy {} %, {} % on half of the working plane", format!("{:.0}", c.average), format!("{:.0}", c.median));
    }
    if c.kind == SceneKind::SunHours {
        return tr_fmt!("Sun {} h a year, {} h where it shines longest", format!("{:.0}", c.average), format!("{:.0}", c.maximum));
    }
    if c.kind == SceneKind::WithDaylight {
        return tr_fmt!("{} lx with daylight, uniformity {}", format!("{:.0}", c.average), format!("{:.2}", c.uniformity));
    }
    if c.kind == SceneKind::Moment {
        return if c.sunlit.is_empty() {
            tr_fmt!("Daylight {} lx, {} lx at the darkest point", format!("{:.0}", c.average), format!("{:.0}", c.minimum))
        } else {
            tr_fmt!("Daylight {} lx with sun, {} lx at the darkest point", format!("{:.0}", c.average), format!("{:.0}", c.minimum))
        };
    }
    match c.glare.as_ref().and_then(|g| g.ugr()) {
        Some(ugr) => tr_fmt!("{} lx, uniformity {}, UGR {}", format!("{:.0}", c.average), format!("{:.2}", c.uniformity), glare::written(ugr)),
        None => tr_fmt!("{} lx, uniformity {}", format!("{:.0}", c.average), format!("{:.2}", c.uniformity)),
    }
}

/// Draws `rooms` with the map of each result of `maps`, their walls, furniture, task
/// areas, luminaires (what has the item or id `picked` marked) and names, `map` laying
/// the plant out on the plan.
pub fn draw(d: &mut dyn Draw, prj: &Project, rooms: &[usize], maps: &[RoomMap], map: &Map, show: Show, picked: Option<u64>) {
    let poses = panel::site_poses(prj);
    for m in maps.iter().filter(|m| rooms.contains(&m.room)) {
        draw_map(d, &poses[m.room], map, m.result, show);
    }
    for &ri in rooms {
        draw_room(d, prj, ri, &poses[ri], map);
        let result = maps.iter().find(|m| m.room == ri && m.current).map(|m| m.result);
        draw_furniture(d, prj, ri, &poses[ri], map, result, picked);
    }
    for i in installation::items(prj, &poses).iter().filter(|i| i.kind == Kind::Light && rooms.contains(&i.room)) {
        let c = map.at(i.at);
        let ink = if picked == Some(i.item) { Ink::Selected } else { Ink::Line };
        // On the colours the symbol stands on paper.
        d.circle(c, SYMBOL * 1.15, 0.0, Ink::Paper, true);
        symbol_sized(d, prj, &i.symbol, c, i.facing.map(|f| p(-f[0], -f[1])), ink, SYMBOL);
    }
    for &ri in rooms {
        let result = maps.iter().find(|m| m.room == ri && m.current).map(|m| m.result);
        draw_observers(d, &prj.layout.enclosures[ri], &|q| map.at(plant(&poses[ri], q)), result, show.glare, picked);
    }
    for &ri in rooms {
        let e = &prj.layout.enclosures[ri];
        let outline = panel::outline(e);
        if outline.is_empty() {
            continue;
        }
        let (lo, _) = panel::bounds(&outline);
        // In the corner with the smallest x and z, clear of the wall.
        let at = map.at(plant(&poses[ri], lo)) + p(1.5, 1.5);
        let mut lines = vec![e.name.clone()];
        match maps.iter().find(|m| m.room == ri) {
            Some(m) if m.current => lines.push(summary(m.result)),
            Some(_) => lines.push(tr("Calculating …").to_string()),
            None => {}
        }
        let wide = lines.iter().map(|l| l.chars().count()).max().unwrap_or(0) as f32 * NAME * 0.6;
        d.rect(at - p(0.5, 0.5), at + p(wide + 0.5, lines.len() as f32 * NAME * 1.3 + 0.3), 0.0, Ink::Paper, true);
        for (k, text) in lines.iter().enumerate() {
            d.text(at + p(0.0, k as f32 * NAME * 1.3), text, NAME, Anchor::Left, VAnchor::Top, Ink::Text);
        }
    }
}

/// Draws the escape routes of level `level` over its rooms: the centre line dashed with
/// an arrow at the exit, the name at the start and, with a result of `results`, the
/// illuminance at the darkest point there and the places where a luminaire is missing.
/// The route `picked` is marked and shows its points.
pub fn draw_routes(d: &mut dyn Draw, prj: &Project, level: u64, map: &Map, results: &[RouteResult], picked: Option<u64>) {
    let Some((bi, li)) = panel::buildings::find_level(&prj.layout, level) else { return };
    let b = &prj.layout.buildings[bi];
    let pose = panel::buildings::building_pose(b);
    let on = |q: [f32; 2]| map.at(plant(&pose, q));
    for (i, r) in b.levels[li].escape_routes.iter().enumerate() {
        let pts: Vec<P> = r.points.iter().map(|q| on(*q)).collect();
        let (Some(&first), Some(&last)) = (pts.first(), pts.last()) else { continue };
        let chosen = picked == Some(r.id);
        let ink = if chosen { Ink::Selected } else { Ink::Color(ROUTE) };
        for w in pts.windows(2) {
            d.line(w[0], w[1], THIN * 2.5, ink, true);
        }
        // The arrow at the exit, along the last piece.
        if let Some(&before) = pts.iter().rev().nth(1) {
            let (dx, dy) = (last.x - before.x, last.y - before.y);
            let len = dx.hypot(dy).max(1e-6);
            let (ux, uy) = (dx / len, dy / len);
            let back = |along: f32, side: f32| p(last.x - ux * along - uy * side, last.y - uy * along + ux * side);
            d.poly(&[last, back(2.4, 0.9), back(2.4, -0.9)], true, THIN, ink, true);
        }
        if chosen {
            for q in &pts {
                d.rect(*q - p(ROUTE_POINT, ROUTE_POINT), *q + p(ROUTE_POINT, ROUTE_POINT), 0.0, Ink::Paper, true);
                d.rect(*q - p(ROUTE_POINT, ROUTE_POINT), *q + p(ROUTE_POINT, ROUTE_POINT), THIN * 1.6, ink, false);
            }
        }
        let result = results.iter().find(|x| x.id == r.id);
        let mut text = emergency::route_name(r, i);
        if let Some(found) = result.filter(|x| !x.rooms.is_empty()) {
            text = if found.maximum > 0.0 { tr_fmt!("{}: {} lx, {}", text, emergency::written(found.minimum), emergency::written_ratio(found.ratio())) } else { tr_fmt!("{}: no light", text) };
            // Where it is darkest, and where a luminaire is missing.
            if let Some(at) = found.darkest.filter(|_| !found.meets()) {
                d.circle(on(at), 1.1, THIN * 2.0, Ink::Color(MISSING), false);
            }
            for place in found.places.iter().filter(|x| !x.lit) {
                let at = on(place.at);
                let k = if place.kind == PlaceKind::Exit { 2.2 } else { 1.6 };
                d.line(at - p(k, k), at + p(k, k), THIN * 2.0, Ink::Color(MISSING), false);
                d.line(at - p(k, -k), at + p(k, -k), THIN * 2.0, Ink::Color(MISSING), false);
            }
        }
        let (at, wide) = (first + p(0.0, -(ROUTE_POINT + VALUE)), text.chars().count() as f32 * VALUE * 0.6);
        d.rect(at - p(wide / 2.0 + 0.3, VALUE * 0.7), at + p(wide / 2.0 + 0.3, VALUE * 0.7), 0.0, Ink::Paper, true);
        d.text(at, &text, VALUE, Anchor::Center, VAnchor::Middle, ink);
    }
}

/// Size of the legend drawn by [`legend`] with rows `row` high: width and height.
pub fn legend_size(row: f32) -> (f32, f32) {
    (row * 5.2, row * (COLOURS.len() as f32 + 1.6))
}

/// The legend of the colours: the bands from the brightest down with the limits between
/// them, in the unit of the scene `kind`. `at` is its corner with the smallest x and y,
/// `row` the height of a band.
pub fn legend(d: &mut dyn Draw, at: P, row: f32, kind: SceneKind) {
    let limits = isolines::limits(kind);
    let (w, h) = legend_size(row);
    d.rect(at, at + p(w, h), THIN, Ink::Paper, true);
    d.rect(at, at + p(w, h), THIN, Ink::Line, false);
    let text = row * 0.62;
    d.text(at + p(row * 0.4, row * 0.65), kind.unit(), text, Anchor::Left, VAnchor::Middle, Ink::Text);
    let top = at.y + row * 1.3;
    for (k, colour) in COLOURS.iter().rev().enumerate() {
        let y = top + k as f32 * row;
        d.rect(p(at.x + row * 0.4, y), p(at.x + row * 2.0, y + row), 0.0, Ink::Color(*colour), true);
        // The limit below the band.
        if let Some(lux) = limits.len().checked_sub(k + 1).map(|i| limits[i]) {
            d.text(p(at.x + row * 2.4, y + row), &limit(lux), text, Anchor::Left, VAnchor::Middle, Ink::Text);
        }
    }
}

#[cfg(test)]
mod tests;

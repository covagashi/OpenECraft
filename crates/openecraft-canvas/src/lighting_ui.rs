//! The lighting view: the rooms of a level from above with the calculated light as a map
//! (`render::lighting_plan`, drawn through `Draw`), all levels beside each other when
//! asked for, or the rooms in 3D with the light of their surfaces as colours
//! ([`crate::panel_ui::faces3d`]: the camera and the renderers of the layout space). From
//! above it pans and zooms like the layout space, picks a room, a luminaire, a piece of
//! furniture, a task area or an observer, moves a luminaire on the ceiling, furniture,
//! task areas and observers on the floor plan and tells the illuminance under the pointer; in 3D it orbits, picks
//! and tells the illuminance of the surface under the pointer. The escape routes of a
//! level lie over its rooms from above: a click on one picks it, its points are dragged
//! and a double click on it adds a point. The view writes
//! nothing: it reports what was asked for ([`Action`]); who shows it owns the project and
//! the results.

use crate::editor::{EguiDraw, Palette};
use crate::gestures::MouseAction;
use crate::panel_ui::faces3d::{Face, Faces, Seen, Space};
use egui::{vec2, Align2, Color32, FontId, PointerButton, Pos2, Rect, Sense, Stroke, Vec2};
use openecraft_core::geom::{p, P};
use openecraft_core::lighting::emergency::{self, RouteResult};
use openecraft_core::lighting::{self, furniture, isolines, SceneKind};
use openecraft_core::model::Project;
use openecraft_core::panel;
use openecraft_core::render::installation_plan::Map;
use openecraft_core::render::lighting_plan::{self as plan, RoomMap, Show};
use openecraft_core::render::{Draw, Ink, VAnchor};
use openecraft_core::symbols::Anchor;
use openecraft_i18n::{tr, tr_fmt};

/// The plan is laid out 1 : 50; the view zooms on top of it.
const SCALE: f32 = 50.0;
/// Height of a band of the legend, pixels.
const LEGEND_ROW: f32 = 16.0;
/// Between two levels shown beside each other, and the height of their names, mm on the plan.
const BETWEEN: f32 = 16.0;
const CAPTION: f32 = 3.2;
/// How near the pointer has to be to a luminaire in 3D to pick it, pixels.
const NEAR: f32 = 10.0;
/// How near the pointer has to be to the outline of furniture or of a task area to pick
/// it from outside (a partition is thin), pixels.
const EDGE: f32 = 4.0;
/// How near the pointer has to be to an escape route to pick it and to one of its
/// points to take it, pixels.
const ON_ROUTE: f32 = 5.0;
const ON_POINT: f32 = 8.0;

/// What is picked in the view.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Picked {
    /// A room, by its id.
    Room(u64),
    /// A luminaire: the id of its room and its item.
    Luminaire(u64, u64),
    /// A piece of furniture: the id of its room and its own.
    Furniture(u64, u64),
    /// A task area: the id of its room and its own.
    TaskArea(u64, u64),
    /// An observer: the id of its room and its own.
    Observer(u64, u64),
    /// An escape route: the id of its level and its own.
    Route(u64, u64),
}

impl Picked {
    /// The id of the room picked, or of the room of what is picked; none for an escape
    /// route.
    pub fn room(self) -> Option<u64> {
        match self {
            Picked::Room(room) | Picked::Luminaire(room, _) | Picked::Furniture(room, _) | Picked::TaskArea(room, _) | Picked::Observer(room, _) => Some(room),
            Picked::Route(..) => None,
        }
    }

    /// The item or the id of what is picked in a room or on a level; none for a room.
    pub fn thing(self) -> Option<u64> {
        match self {
            Picked::Room(_) => None,
            Picked::Luminaire(_, id) | Picked::Furniture(_, id) | Picked::TaskArea(_, id) | Picked::Observer(_, id) | Picked::Route(_, id) => Some(id),
        }
    }
}

/// What the user asked for in the view.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Action {
    /// Luminaire `item` was dragged: its middle goes to `x`, `z` of the floor plan of its
    /// room, mm.
    Move { item: u64, x: f32, z: f32 },
    /// The piece of furniture `id` was dragged: its middle goes to `x`, `z`.
    MoveFurniture { id: u64, x: f32, z: f32 },
    /// The task area `id` was dragged: its middle goes to `x`, `z`.
    MoveTaskArea { id: u64, x: f32, z: f32 },
    /// The observer `id` was dragged: it goes to `x`, `z`.
    MoveObserver { id: u64, x: f32, z: f32 },
    /// Point `index` of escape route `id` was dragged: it goes to `x`, `z` of the floor
    /// plan of its building, mm.
    MoveRoutePoint { id: u64, index: usize, x: f32, z: f32 },
    /// Escape route `id` was double-clicked between its points `after` and the next: a
    /// point is added there, at `x`, `z` of the floor plan of its building.
    AddRoutePoint { id: u64, after: usize, x: f32, z: f32 },
    /// The key of Delete was pressed with a piece of furniture, a task area, an
    /// observer or an escape route picked.
    Delete,
}

/// A point of an escape route being dragged.
#[derive(Clone, Copy, Debug)]
struct RouteDrag {
    id: u64,
    index: usize,
    map: Map,
    /// Where the building of the route stands in the plant.
    pose: panel::SitePose,
    /// Where the point is now, in the plant.
    at: [f32; 2],
    moved: bool,
}

/// An escape route as the view shows it.
struct Line {
    level: u64,
    id: u64,
    map: Map,
    pose: panel::SitePose,
    /// Its points in the plant.
    points: Vec<[f32; 2]>,
}

/// What stands in a room and is picked and moved on the plan.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Kind {
    Luminaire,
    Observer,
    TaskArea,
    Furniture,
}

/// A luminaire, a piece of furniture or a task area being dragged.
#[derive(Clone, Copy, Debug)]
struct Drag {
    /// Index of its room and the map of its level.
    room: usize,
    map: Map,
    kind: Kind,
    item: u64,
    /// Its middle less the point pressed, in the plant.
    grab: [f32; 2],
    /// Where its middle is now, in the plant.
    at: [f32; 2],
    moved: bool,
    /// The corners of furniture and of a task area less its middle, in the plant.
    shape: Option<[[f32; 2]; 4]>,
}

/// A luminaire, a piece of furniture or a task area as the view shows it.
struct Spot {
    room: usize,
    kind: Kind,
    item: u64,
    /// Its middle in the plant and on the plan.
    at: [f32; 2],
    on_plan: P,
    map: Map,
    /// It is moved on the plan: all but the luminaires on a wall.
    movable: bool,
    /// The corners of furniture and of a task area in the plant.
    shape: Option<[[f32; 2]; 4]>,
}

impl Spot {
    fn picked(&self, prj: &Project) -> Picked {
        let room = prj.layout.enclosures[self.room].id;
        match self.kind {
            Kind::Luminaire => Picked::Luminaire(room, self.item),
            Kind::Observer => Picked::Observer(room, self.item),
            Kind::TaskArea => Picked::TaskArea(room, self.item),
            Kind::Furniture => Picked::Furniture(room, self.item),
        }
    }
}

/// A level as the view lays it out.
struct Sheet {
    level: u64,
    name: String,
    rooms: Vec<usize>,
    map: Map,
    /// Where its plan begins along x, mm on the plan.
    x: f32,
}

/// The surfaces of the rooms shown, ready for the 3D view.
struct Lit {
    /// What they were made from.
    key: u64,
    faces: Faces,
    /// For each face the index of its room, its illuminance, lx, and the id of the piece
    /// of furniture it is a side of (0: a surface of the room).
    of: Vec<(usize, f32, u64)>,
}

pub struct LightingUi {
    /// The level shown (0: the rooms on no level).
    pub level: u64,
    /// All levels beside each other; in 3D: all of them as they stand.
    pub all: bool,
    /// The rooms in 3D with the light of their surfaces.
    pub space: bool,
    /// The 3D view is drawn by the graphics card where it can.
    pub gpu_3d: bool,
    pub show: Show,
    pub picked: Option<Picked>,
    /// Pixels per mm of the plan.
    pub zoom: f32,
    pub offset: Vec2,
    /// The next frame shows all rooms of the level.
    pub fit_pending: bool,
    /// The keys of the view act: it is the document in use (plain keys such as Delete
    /// belong to the page otherwise).
    pub keys_active: bool,
    drag: Option<Drag>,
    route_drag: Option<RouteDrag>,
    /// For the status bar: the illuminance under the pointer, the place of a dragged luminaire.
    pub status: String,
    camera: Space,
    lit: Option<Lit>,
}

impl Default for LightingUi {
    fn default() -> Self {
        LightingUi {
            level: 0,
            all: false,
            space: false,
            gpu_3d: false,
            show: Show::default(),
            picked: None,
            zoom: 4.0,
            offset: Vec2::ZERO,
            fit_pending: true,
            keys_active: true,
            drag: None,
            route_drag: None,
            status: String::new(),
            camera: Space::default(),
            lit: None,
        }
    }
}

/// The level a room is shown on: its level, 0 without one.
pub fn level_of(prj: &Project, ri: usize) -> u64 {
    let layout = &prj.layout;
    layout.enclosures.get(ri).map(|e| e.level).filter(|l| panel::buildings::level_by_id(layout, *l).is_some()).unwrap_or(0)
}

impl LightingUi {
    /// Shows level `level` whole, and that level alone.
    pub fn set_level(&mut self, level: u64) {
        if self.level != level || self.all {
            self.level = level;
            self.all = false;
            self.picked = None;
            self.drag = None;
            self.route_drag = None;
            self.fit_pending = true;
        }
    }

    /// Shows all levels: beside each other from above, as they stand in 3D.
    pub fn set_all(&mut self) {
        if !self.all {
            self.all = true;
            self.drag = None;
            self.fit_pending = true;
        }
    }

    /// From above (`false`) or in 3D.
    pub fn set_space(&mut self, space: bool) {
        if self.space != space {
            self.space = space;
            self.drag = None;
            self.fit_pending = true;
        }
    }

    /// Shows the level of escape route `id` and picks the route.
    pub fn show_route(&mut self, prj: &Project, id: u64) {
        let Some((bi, li, _)) = emergency::find_route(prj, id) else { return };
        let level = prj.layout.buildings[bi].levels[li].id;
        if !self.all {
            self.set_level(level);
        }
        self.picked = Some(Picked::Route(level, id));
    }

    /// The level shown, when it is one of a building and the only one shown: an escape
    /// route can be added to it.
    pub fn one_level(&self, prj: &Project) -> Option<u64> {
        (!self.all && panel::buildings::level_by_id(&prj.layout, self.level).is_some()).then_some(self.level)
    }

    /// Shows room `ri` and picks it: its level, unless all levels are shown.
    pub fn show_room(&mut self, prj: &Project, ri: usize) {
        let Some(e) = prj.layout.enclosures.get(ri) else { return };
        if !self.all {
            self.set_level(level_of(prj, ri));
        }
        self.picked = Some(Picked::Room(e.id));
    }

    /// A level that has rooms, and nothing picked that is gone.
    pub fn settle(&mut self, prj: &Project) {
        let levels = plan::levels(prj);
        if !levels.iter().any(|l| l.0 == self.level) {
            let all = self.all;
            self.set_level(levels.first().map_or(0, |l| l.0));
            self.all = all;
        }
        let room = |id: u64| prj.layout.enclosures.iter().position(|e| e.id == id && e.is_room());
        let there = match self.picked {
            None => true,
            Some(Picked::Room(id)) => room(id).is_some(),
            Some(Picked::Luminaire(id, item)) => room(id).is_some_and(|ri| lighting::luminaires(prj, ri).iter().any(|l| l.item == item)),
            Some(Picked::Furniture(id, own)) => room(id).is_some_and(|ri| prj.layout.enclosures[ri].obstructions.iter().any(|o| o.id == own)),
            Some(Picked::TaskArea(id, own)) => room(id).is_some_and(|ri| prj.layout.enclosures[ri].task_areas.iter().any(|t| t.id == own)),
            Some(Picked::Observer(id, own)) => room(id).is_some_and(|ri| prj.layout.enclosures[ri].observers.iter().any(|o| o.id == own)),
            Some(Picked::Route(_, id)) => emergency::find_route(prj, id).is_some(),
        };
        if !there {
            self.picked = None;
        }
    }

    /// The rooms the view shows: those of its level, or of all levels.
    pub fn rooms(&self, prj: &Project) -> Vec<usize> {
        plan::levels(prj).into_iter().filter(|l| self.all || l.0 == self.level).flat_map(|l| plan::rooms_of(prj, l.0)).collect()
    }

    /// A luminaire, a piece of furniture, a task area or a point of an escape route is
    /// being dragged.
    pub fn dragging(&self) -> bool {
        self.drag.is_some() || self.route_drag.is_some()
    }

    /// The point of the plan (mm) at `s` of the screen.
    fn plan_at(&self, rect: Rect, s: Pos2) -> P {
        p((s.x - rect.min.x - self.offset.x) / self.zoom, (s.y - rect.min.y - self.offset.y) / self.zoom)
    }

    /// Where a point of the plan (mm) is on the screen.
    pub fn on_screen(&self, rect: Rect, q: P) -> Pos2 {
        rect.min + self.offset + vec2(q.x, q.y) * self.zoom
    }

    /// Shows the part of the plan from `lo` to `hi` (mm) whole, beside the legend where
    /// there is one.
    fn fit(&mut self, rect: Rect, lo: P, hi: P) {
        let (w, h) = ((hi.x - lo.x).max(1.0), (hi.y - lo.y).max(1.0));
        let legend = if self.show.colours { plan::legend_size(LEGEND_ROW).0 + 10.0 } else { 0.0 };
        let wide = (rect.width() - legend).max(100.0);
        self.zoom = ((wide - 60.0) / w).min((rect.height() - 60.0) / h).clamp(0.2, 200.0);
        self.offset = vec2((wide - w * self.zoom) / 2.0 - lo.x * self.zoom, (rect.height() - h * self.zoom) / 2.0 - lo.y * self.zoom);
    }

    /// The levels shown, each with its place on the plan: the one of the view at the
    /// corner of the plan, or all of them from the left to the right.
    fn sheets(&self, prj: &Project) -> Vec<Sheet> {
        let mut out = Vec::new();
        let mut x = 0.0;
        for (level, name) in plan::levels(prj).into_iter().filter(|l| self.all || l.0 == self.level) {
            let rooms = plan::rooms_of(prj, level);
            let Some((lo, hi)) = plan::extent(prj, &rooms) else { continue };
            out.push(Sheet { level, name, rooms, map: Map::new(lo, p(x, 0.0), SCALE), x });
            x += (hi[0] - lo[0]) / SCALE + BETWEEN;
        }
        out
    }

    /// The escape routes of the levels of `sheets`.
    fn lines(&self, prj: &Project, sheets: &[Sheet]) -> Vec<Line> {
        let mut out = Vec::new();
        for sheet in sheets {
            let Some((bi, li)) = panel::buildings::find_level(&prj.layout, sheet.level) else { continue };
            let b = &prj.layout.buildings[bi];
            let pose = panel::buildings::building_pose(b);
            out.extend(b.levels[li].escape_routes.iter().map(|r| Line { level: sheet.level, id: r.id, map: sheet.map, pose, points: r.points.iter().map(|q| plant(&pose, *q)).collect() }));
        }
        out
    }

    /// The point of `line` at `s` of the screen.
    fn route_point_at(&self, rect: Rect, line: &Line, s: Pos2) -> Option<usize> {
        let far = |q: &[f32; 2]| self.on_screen(rect, line.map.at(*q)).distance(s);
        line.points.iter().enumerate().filter(|(_, q)| far(q) <= ON_POINT).min_by(|a, b| far(a.1).total_cmp(&far(b.1))).map(|(k, _)| k)
    }

    /// The piece of `line` at `s` of the screen: the number of the point it begins at.
    fn route_piece_at(&self, rect: Rect, line: &Line, s: Pos2) -> Option<usize> {
        let at = |q: [f32; 2]| self.on_screen(rect, line.map.at(q));
        line.points.windows(2).position(|w| to_piece(at(w[0]), at(w[1]), s) <= ON_ROUTE)
    }

    /// The key of Delete was pressed for the furniture, the task area, the observer or
    /// the escape route picked.
    fn delete_pressed(&self, ui: &egui::Ui) -> bool {
        let deletable = matches!(self.picked, Some(Picked::Furniture(..) | Picked::TaskArea(..) | Picked::Observer(..) | Picked::Route(..)));
        deletable && self.keys_active && !ui.ctx().egui_wants_keyboard_input() && {
            let keys = crate::shortcuts::get(ui.ctx());
            ui.input(|i| keys.cmd_pressed(i, crate::commands::Cmd::Delete))
        }
    }

    /// Draws the rooms shown with `maps`, the results of the rooms, and the escape routes
    /// with `routes`, their results, and handles the pointer.
    pub fn show(&mut self, ui: &mut egui::Ui, prj: &Project, maps: &[RoomMap], routes: &[RouteResult]) -> Option<Action> {
        let pal = Palette::new(ui.visuals().dark_mode);
        let (resp, painter) = ui.allocate_painter(ui.available_size(), Sense::click_and_drag());
        let rect = resp.rect;
        painter.rect_filled(rect, 0.0, pal.canvas);
        self.status.clear();
        self.settle(prj);
        let sheets = self.sheets(prj);
        if sheets.is_empty() {
            self.drag = None;
            self.route_drag = None;
            let text = tr("No rooms: draw the rooms in the layout space and place luminaires on their ceilings");
            painter.text(rect.center(), Align2::CENTER_CENTER, text, FontId::proportional(14.0), pal.text);
            return None;
        }
        if self.delete_pressed(ui) {
            self.drag = None;
            self.route_drag = None;
            return Some(Action::Delete);
        }
        if self.space {
            self.show_space(ui, &resp, &painter, &pal, prj, &sheets, maps);
            return None;
        }
        if self.fit_pending && rect.width() > 100.0 && rect.height() > 100.0 {
            // With their names above when there are several.
            let top = if self.all { -CAPTION * 2.0 } else { 0.0 };
            let far = sheets.iter().filter_map(|s| plan::extent(prj, &s.rooms).map(|(_, hi)| s.map.at(hi))).fold(p(0.0, 0.0), |a, b| p(a.x.max(b.x), a.y.max(b.y)));
            self.fit(rect, p(0.0, top), far);
            self.fit_pending = false;
        }
        let action = self.navigate(ui, &resp, prj, &sheets);

        let origin = rect.min + self.offset;
        let picked = self.picked.and_then(Picked::thing);
        let mut d = EguiDraw { painter: &painter, origin, zoom: self.zoom, pal: &pal, force: None, mirror: None, textures: None, links: Vec::new() };
        for sheet in &sheets {
            plan::draw(&mut d, prj, &sheet.rooms, maps, &sheet.map, self.show, picked);
            plan::draw_routes(&mut d, prj, sheet.level, &sheet.map, routes, picked);
            if self.all {
                d.text(p(sheet.x, -CAPTION * 0.6), &sheet.name, CAPTION, Anchor::Left, VAnchor::Bottom, Ink::Text);
            }
        }
        let poses = panel::site_poses(prj);
        if let Some(Picked::Room(id)) = self.picked {
            let found = sheets.iter().find_map(|s| s.rooms.iter().copied().find(|&ri| prj.layout.enclosures[ri].id == id).map(|ri| (s, ri)));
            if let Some((sheet, ri)) = found {
                let pts: Vec<Pos2> = panel::outline(&prj.layout.enclosures[ri]).iter().map(|q| self.on_screen(rect, sheet.map.at(plant(&poses[ri], *q)))).collect();
                painter.add(egui::Shape::closed_line(pts, Stroke::new(2.0, pal.selected)));
            }
        }
        if let Some(drag) = self.route_drag.filter(|d| d.moved) {
            // The point where it goes, with the pieces to its neighbours.
            let mut ghost = EguiDraw { painter: &painter, origin, zoom: self.zoom, pal: &pal, force: Some(Ink::Ghost), mirror: None, textures: None, links: Vec::new() };
            let c = drag.map.at(drag.at);
            let neighbours = emergency::route(prj, drag.id).map_or(Vec::new(), |r| [drag.index.checked_sub(1), Some(drag.index + 1)].into_iter().flatten().filter_map(|k| r.points.get(k).copied()).collect());
            for q in neighbours {
                ghost.line(drag.map.at(plant(&drag.pose, q)), c, 0.4, Ink::Ghost, true);
            }
            ghost.rect(c - p(plan::ROUTE_POINT, plan::ROUTE_POINT), c + p(plan::ROUTE_POINT, plan::ROUTE_POINT), 0.3, Ink::Ghost, false);
            let local = drag.pose.local([drag.at[0], 0.0, drag.at[1]]);
            self.status = tr_fmt!("x {} mm, z {} mm", format!("{:.0}", local[0]), format!("{:.0}", local[2]));
        } else if let Some(drag) = self.drag.filter(|d| d.moved) {
            let mut ghost = EguiDraw { painter: &painter, origin, zoom: self.zoom, pal: &pal, force: Some(Ink::Ghost), mirror: None, textures: None, links: Vec::new() };
            let c = drag.map.at(drag.at);
            match drag.shape {
                Some(shape) => ghost.poly(&shape.map(|q| drag.map.at([drag.at[0] + q[0], drag.at[1] + q[1]])), true, 0.3, Ink::Ghost, false),
                None if drag.kind == Kind::Observer => ghost.circle(c, plan::OBSERVER, 0.3, Ink::Ghost, false),
                None => {
                    ghost.circle(c, plan::SYMBOL, 0.3, Ink::Ghost, false);
                    ghost.line(c - p(plan::SYMBOL, 0.0), c + p(plan::SYMBOL, 0.0), 0.3, Ink::Ghost, false);
                    ghost.line(c - p(0.0, plan::SYMBOL), c + p(0.0, plan::SYMBOL), 0.3, Ink::Ghost, false);
                }
            }
            let local = poses[drag.room].local([drag.at[0], 0.0, drag.at[1]]);
            self.status = tr_fmt!("x {} mm, z {} mm", format!("{:.0}", local[0]), format!("{:.0}", local[2]));
        } else if let Some(at) = resp.hover_pos() {
            self.value_under(&painter, &pal, prj, &sheets, maps, rect, at);
        }
        if self.show.colours && !maps.is_empty() {
            legend(&painter, &pal, rect, self.show.scene);
        }
        action
    }

    /// The room of the sheets whose floor is at point `q` of the plan, and the point of
    /// the plant there.
    fn room_on(&self, prj: &Project, sheets: &[Sheet], poses: &[panel::SitePose], q: P) -> Option<(usize, [f32; 2])> {
        sheets.iter().find_map(|s| {
            let at = s.map.plant(q);
            room_at(prj, &s.rooms, poses, at).map(|ri| (ri, at))
        })
    }

    /// What can be picked in the rooms of `sheets`: luminaires, observers, task areas,
    /// furniture.
    fn spots(&self, prj: &Project, sheets: &[Sheet], poses: &[panel::SitePose]) -> Vec<Spot> {
        let mut spots: Vec<Spot> = Vec::new();
        for sheet in sheets {
            for &ri in &sheet.rooms {
                let (e, pose, map) = (&prj.layout.enclosures[ri], &poses[ri], sheet.map);
                for l in lighting::luminaires(prj, ri) {
                    let at = plant(pose, l.at);
                    spots.push(Spot { room: ri, kind: Kind::Luminaire, item: l.item, at, on_plan: map.at(at), map, movable: l.suspension.is_some(), shape: None });
                }
                for o in &e.observers {
                    let at = plant(pose, [o.x, o.z]);
                    spots.push(Spot { room: ri, kind: Kind::Observer, item: o.id, at, on_plan: map.at(at), map, movable: true, shape: None });
                }
                let mut boxed = |kind: Kind, id: u64, middle: [f32; 2], corners: [[f32; 2]; 4]| {
                    let at = plant(pose, middle);
                    spots.push(Spot { room: ri, kind, item: id, at, on_plan: map.at(at), map, movable: true, shape: Some(corners.map(|q| plant(pose, q))) });
                };
                for t in &e.task_areas {
                    boxed(Kind::TaskArea, t.id, [t.x, t.z], furniture::outline(t));
                }
                for o in &e.obstructions {
                    boxed(Kind::Furniture, o.id, [o.x, o.z], furniture::footprint(o));
                }
            }
        }
        spots
    }

    /// What of `spots` lies at `s` of the screen, what lies on top first: the nearest
    /// luminaire, the nearest observer, the task areas, the furniture.
    fn hits(&self, rect: Rect, spots: &[Spot], s: Pos2) -> Vec<usize> {
        let far = |spot: &Spot| self.on_screen(rect, spot.on_plan).distance(s);
        let mut out: Vec<usize> = Vec::new();
        for (kind, size) in [(Kind::Luminaire, plan::SYMBOL), (Kind::Observer, plan::OBSERVER)] {
            let reach = (size * 1.3 * self.zoom).max(9.0);
            let near = spots.iter().enumerate().filter(|(_, spot)| spot.kind == kind && far(spot) <= reach);
            out.extend(near.min_by(|a, b| far(a.1).total_cmp(&far(b.1))).map(|(i, _)| i));
        }
        for kind in [Kind::TaskArea, Kind::Furniture] {
            let on = |spot: &Spot| spot.shape.is_some_and(|c| away(&c.map(|q| self.on_screen(rect, spot.map.at(q))), s) <= EDGE);
            out.extend(spots.iter().enumerate().filter(|(_, spot)| spot.kind == kind && on(spot)).map(|(i, _)| i));
        }
        out
    }

    /// Pans, zooms, picks and drags.
    fn navigate(&mut self, ui: &egui::Ui, resp: &egui::Response, prj: &Project, sheets: &[Sheet]) -> Option<Action> {
        let rect = resp.rect;
        let gesture = openecraft_ui::nav::read(ui, resp);
        self.offset += gesture.pan;
        if let (true, Some(at)) = (gesture.zooms(), gesture.at) {
            let before = self.plan_at(rect, at);
            self.zoom = (self.zoom * gesture.zoom).clamp(0.2, 200.0);
            self.offset = at - rect.min - vec2(before.x, before.y) * self.zoom;
        }
        // While a luminaire is moved only the middle button pans.
        let mods = ui.input(|i| i.modifiers);
        let gestures = crate::gestures::get(ui.ctx());
        if gestures.dragged(MouseAction::PanView, resp, mods) && (!self.dragging() || resp.dragged_by(PointerButton::Middle)) {
            self.offset += resp.drag_delta();
        }
        let poses = panel::site_poses(prj);
        let spots = self.spots(prj, sheets, &poses);
        let lines = self.lines(prj, sheets);
        let id_of = |ri: usize| prj.layout.enclosures[ri].id;
        // The escape route picked, as the view shows it.
        let chosen = |picked: Option<Picked>| match picked {
            Some(Picked::Route(_, id)) => lines.iter().find(|l| l.id == id),
            _ => None,
        };

        // Fingers navigating and Esc end a move where it began.
        if gesture.touch || (self.dragging() && ui.input(|i| i.key_pressed(egui::Key::Escape))) {
            self.drag = None;
            self.route_drag = None;
        }
        if resp.drag_started_by(PointerButton::Primary) {
            let pressed = ui.input(|i| i.pointer.press_origin());
            // A point of the escape route picked goes before what lies under it.
            self.route_drag = pressed.and_then(|s| {
                let line = chosen(self.picked)?;
                self.route_point_at(rect, line, s).map(|k| RouteDrag { id: line.id, index: k, map: line.map, pose: line.pose, at: line.points[k], moved: false })
            });
            // What is picked is taken where it lies under the pointer, else what lies on top.
            let taken = pressed.filter(|_| self.route_drag.is_none()).and_then(|s| {
                let hits = self.hits(rect, &spots, s);
                let spot = hits.iter().find(|&&i| Some(spots[i].picked(prj)) == self.picked).or(hits.first()).map(|&i| &spots[i]);
                spot.map(|spot| (spot, s))
            });
            if let Some((spot, s)) = taken {
                self.picked = Some(spot.picked(prj));
                if spot.movable {
                    let q = spot.map.plant(self.plan_at(rect, s));
                    let shape = spot.shape.map(|c| c.map(|q| [q[0] - spot.at[0], q[1] - spot.at[1]]));
                    self.drag = Some(Drag { room: spot.room, map: spot.map, kind: spot.kind, item: spot.item, grab: [spot.at[0] - q[0], spot.at[1] - q[1]], at: spot.at, moved: false, shape });
                }
            }
        }
        let pointer = resp.interact_pointer_pos();
        if let (Some(drag), Some(s)) = (&mut self.drag, pointer.filter(|_| resp.dragged_by(PointerButton::Primary))) {
            let q = drag.map.plant(p((s.x - rect.min.x - self.offset.x) / self.zoom, (s.y - rect.min.y - self.offset.y) / self.zoom));
            let at = [q[0] + drag.grab[0], q[1] + drag.grab[1]];
            drag.moved |= at != drag.at;
            drag.at = at;
            ui.ctx().set_cursor_icon(egui::CursorIcon::Grabbing);
        }
        if let (Some(drag), Some(s)) = (&mut self.route_drag, pointer.filter(|_| resp.dragged_by(PointerButton::Primary))) {
            let at = drag.map.plant(p((s.x - rect.min.x - self.offset.x) / self.zoom, (s.y - rect.min.y - self.offset.y) / self.zoom));
            drag.moved |= at != drag.at;
            drag.at = at;
            ui.ctx().set_cursor_icon(egui::CursorIcon::Grabbing);
        }
        let mut action = None;
        if resp.drag_stopped() {
            if let Some(drag) = self.route_drag.take().filter(|d| d.moved) {
                let local = drag.pose.local([drag.at[0], 0.0, drag.at[1]]);
                action = Some(Action::MoveRoutePoint { id: drag.id, index: drag.index, x: local[0], z: local[2] });
            }
            if let Some(drag) = self.drag.take().filter(|d| d.moved) {
                let local = poses[drag.room].local([drag.at[0], 0.0, drag.at[1]]);
                let (id, x, z) = (drag.item, local[0], local[2]);
                action = Some(match drag.kind {
                    Kind::Luminaire => Action::Move { item: id, x, z },
                    Kind::Observer => Action::MoveObserver { id, x, z },
                    Kind::Furniture => Action::MoveFurniture { id, x, z },
                    Kind::TaskArea => Action::MoveTaskArea { id, x, z },
                });
            }
        }
        if resp.clicked() {
            self.picked = pointer.and_then(|s| {
                let hits: Vec<Picked> = self.hits(rect, &spots, s).into_iter().map(|i| spots[i].picked(prj)).collect();
                match hits.iter().position(|h| Some(*h) == self.picked) {
                    // A click on what is picked picks what lies below it: the desk under its task area.
                    Some(i) => Some(hits[(i + 1) % hits.len()]),
                    // An escape route lies over the floor of its rooms.
                    None => {
                        let route = || lines.iter().find(|l| self.route_piece_at(rect, l, s).is_some()).map(|l| Picked::Route(l.level, l.id));
                        hits.first().copied().or_else(route).or_else(|| self.room_on(prj, sheets, &poses, self.plan_at(rect, s)).map(|(ri, _)| Picked::Room(id_of(ri))))
                    }
                }
            });
        }
        // A double click on the escape route picked adds a point where it was pressed.
        if let (true, Some(s), Some(line)) = (resp.double_clicked(), pointer, chosen(self.picked)) {
            if let Some(after) = self.route_piece_at(rect, line, s).filter(|_| self.route_point_at(rect, line, s).is_none()) {
                let q = line.map.plant(self.plan_at(rect, s));
                let local = line.pose.local([q[0], 0.0, q[1]]);
                action = Some(Action::AddRoutePoint { id: line.id, after, x: local[0], z: local[2] });
            }
        }
        let under = resp.hover_pos().and_then(|s| {
            let handle = chosen(self.picked).and_then(|l| self.route_point_at(rect, l, s)).map(|_| true);
            handle.or_else(|| self.hits(rect, &spots, s).first().map(|&i| spots[i].movable))
        });
        if !self.dragging() && under == Some(true) {
            ui.ctx().set_cursor_icon(egui::CursorIcon::Grab);
        }
        action
    }

    /// The illuminance under the pointer: beside it and in the status.
    #[allow(clippy::too_many_arguments)]
    fn value_under(&mut self, painter: &egui::Painter, pal: &Palette, prj: &Project, sheets: &[Sheet], maps: &[RoomMap], rect: Rect, at: Pos2) {
        let poses = panel::site_poses(prj);
        let Some((ri, q)) = self.room_on(prj, sheets, &poses, self.plan_at(rect, at)) else { return };
        let Some(m) = maps.iter().find(|m| m.room == ri) else { return };
        let local = poses[ri].local([q[0], 0.0, q[1]]);
        let Some(lux) = isolines::value_at(m.result, [f64::from(local[0]) / 1000.0, f64::from(local[2]) / 1000.0]) else { return };
        self.tell(painter, pal, prj, ri, m.result.kind, plan::number(m.result, lux), at);
    }

    /// Says the illuminance `lux` (its number) of room `ri` beside the pointer at `at`
    /// and in the status.
    #[allow(clippy::too_many_arguments)]
    fn tell(&mut self, painter: &egui::Painter, pal: &Palette, prj: &Project, ri: usize, scene: SceneKind, lux: String, at: Pos2) {
        let text = match scene.unit() {
            "%" => tr_fmt!("{} %", lux),
            "h" => tr_fmt!("{} h", lux),
            _ => tr_fmt!("{} lx", lux),
        };
        self.status = tr_fmt!("{}: {}", prj.layout.enclosures[ri].name, text);
        let galley = painter.layout_no_wrap(text, FontId::proportional(12.0), pal.text);
        let corner = at + vec2(14.0, -8.0 - galley.size().y);
        painter.rect_filled(Rect::from_min_size(corner, galley.size()).expand(3.0), 3.0, pal.canvas.gamma_multiply(0.85));
        painter.galley(corner, galley, pal.text);
    }

    /// The surfaces of the rooms of `sheets` with a result, made again when a room, its
    /// place or its result is another.
    fn lit(&mut self, prj: &Project, sheets: &[Sheet], maps: &[RoomMap]) -> &Lit {
        use std::hash::{Hash, Hasher};
        let poses = panel::site_poses(prj);
        let shown: Vec<&RoomMap> = sheets.iter().flat_map(|s| &s.rooms).filter_map(|ri| maps.iter().find(|m| m.room == *ri)).collect();
        let mut h = std::collections::hash_map::DefaultHasher::new();
        for m in &shown {
            (m.room, m.result.patches.len(), m.result.kind).hash(&mut h);
            prj.layout.enclosures[m.room].obstructions.iter().for_each(|o| o.id.hash(&mut h));
            m.result.patches.iter().for_each(|patch| patch.lux.to_bits().hash(&mut h));
            let pose = &poses[m.room];
            [[0.0; 3], [1000.0, 0.0, 0.0], [0.0, 0.0, 1000.0]].iter().flat_map(|q| pose.apply(*q)).for_each(|v| v.to_bits().hash(&mut h));
        }
        let key = h.finish();
        if self.lit.as_ref().is_none_or(|l| l.key != key) {
            let mut faces = Vec::new();
            let mut of = Vec::new();
            for m in &shown {
                let e = &prj.layout.enclosures[m.room];
                for (f, patch) in plan::faces(&poses[m.room], m.result).into_iter().zip(&m.result.patches) {
                    faces.push(Face { corners: f.corners, normal: f.normal, colour: Color32::from_rgb(f.colour[0], f.colour[1], f.colour[2]) });
                    // A little behind a side of furniture lies the furniture; the patch has x, z and the height in m.
                    let [x, z, up] = [0, 1, 2].map(|k| (patch.corners.iter().map(|c| c[k]).sum::<f32>() / 4.0 - patch.normal[k] * 0.002) * 1000.0);
                    of.push((m.room, f.lux, furniture::holding(e, [x, up, z]).unwrap_or(0)));
                }
            }
            self.lit = Some(Lit { key, faces: Faces::new(&faces), of });
        }
        self.lit.as_ref().expect("made above")
    }

    /// The rooms in 3D: their surfaces in the colours of their light, the luminaires as
    /// dots, the same legend as from above. A click picks, the pointer tells the
    /// illuminance of the surface under it.
    #[allow(clippy::too_many_arguments)]
    fn show_space(&mut self, ui: &egui::Ui, resp: &egui::Response, painter: &egui::Painter, pal: &Palette, prj: &Project, sheets: &[Sheet], maps: &[RoomMap]) {
        self.drag = None;
        self.route_drag = None;
        let faces = self.lit(prj, sheets, maps).faces.clone();
        if faces.len() == 0 {
            painter.text(resp.rect.center(), Align2::CENTER_CENTER, tr("Calculating …"), FontId::proportional(14.0), pal.text);
            return;
        }
        if self.fit_pending {
            self.camera.fit(&faces);
            self.fit_pending = false;
        }
        let seen = self.camera.show(ui, resp, painter, &faces, self.gpu_3d);
        let poses = panel::site_poses(prj);
        let id_of = |ri: usize| prj.layout.enclosures[ri].id;
        // The luminaires where they hang, the picked one marked.
        let mut dots: Vec<(Pos2, usize, u64)> = Vec::new();
        for &ri in sheets.iter().flat_map(|s| &s.rooms) {
            for l in lighting::luminaires(prj, ri) {
                if let Some(s) = seen.at(poses[ri].apply([l.at[0], l.height, l.at[1]])) {
                    dots.push((s, ri, l.item));
                }
            }
        }
        for (s, ri, item) in &dots {
            let picked = self.picked == Some(Picked::Luminaire(id_of(*ri), *item));
            painter.circle(*s, 4.5, pal.paper, Stroke::new(if picked { 2.5 } else { 1.2 }, if picked { pal.selected } else { pal.line }));
        }
        // Where the sun lands on the floors and the walls: the outlines of its patches.
        for m in maps.iter().filter(|m| sheets.iter().any(|s| s.rooms.contains(&m.room))) {
            for patch in &m.result.sunlit {
                let outline: Option<Vec<Pos2>> = patch.iter().map(|q| seen.at(poses[m.room].apply([q[0] as f32 * 1000.0, q[2] as f32 * 1000.0, q[1] as f32 * 1000.0]))).collect();
                if let Some(outline) = outline {
                    painter.add(egui::Shape::closed_line(outline, Stroke::new(2.0, Color32::from_rgb(plan::SUN[0], plan::SUN[1], plan::SUN[2]))));
                }
            }
        }
        // The blinds that are lowered: the part of the window each covers, with lines
        // across it.
        for m in maps.iter().filter(|m| sheets.iter().any(|s| s.rooms.contains(&m.room))) {
            let stroke = Stroke::new(1.5, Color32::from_rgb(plan::BLIND[0], plan::BLIND[1], plan::BLIND[2]));
            for quad in &m.result.blinds {
                let on = |q: [f64; 3]| seen.at(poses[m.room].apply([q[0] as f32 * 1000.0, q[2] as f32 * 1000.0, q[1] as f32 * 1000.0]));
                let between = |a: [f64; 3], b: [f64; 3], t: f64| [0, 1, 2].map(|k| a[k] + (b[k] - a[k]) * t);
                if let Some(outline) = quad.iter().map(|q| on(*q)).collect::<Option<Vec<Pos2>>>() {
                    painter.add(egui::Shape::closed_line(outline, stroke));
                }
                for k in 1..4 {
                    let t = f64::from(k) / 4.0;
                    if let (Some(a), Some(b)) = (on(between(quad[0], quad[3], t)), on(between(quad[1], quad[2], t))) {
                        painter.line_segment([a, b], stroke);
                    }
                }
            }
        }
        // The task areas as dashed outlines at their height.
        let mut areas: Vec<([Pos2; 4], usize, u64)> = Vec::new();
        for &ri in sheets.iter().flat_map(|s| &s.rooms) {
            for t in &prj.layout.enclosures[ri].task_areas {
                let corners = furniture::outline(t).map(|q| seen.at(poses[ri].apply([q[0], t.height, q[1]])));
                if let [Some(a), Some(b), Some(c), Some(d)] = corners {
                    areas.push(([a, b, c, d], ri, t.id));
                }
            }
        }
        for (c, ri, id) in &areas {
            let picked = self.picked == Some(Picked::TaskArea(id_of(*ri), *id));
            let stroke = Stroke::new(if picked { 2.5 } else { 1.4 }, if picked { pal.selected } else { pal.line });
            painter.extend(egui::Shape::dashed_line(&[c[0], c[1], c[2], c[3], c[0]], stroke, 6.0, 4.0));
        }
        // The observers: a line from the floor to their eyes and one the way they look.
        let mut eyes: Vec<(Pos2, usize, u64)> = Vec::new();
        for &ri in sheets.iter().flat_map(|s| &s.rooms) {
            for o in &prj.layout.enclosures[ri].observers {
                let (sin, cos) = o.angle.to_radians().sin_cos();
                let at = |q: [f32; 3]| seen.at(poses[ri].apply(q));
                let (Some(foot), Some(eye)) = (at([o.x, 0.0, o.z]), at([o.x, o.eye, o.z])) else { continue };
                let picked = self.picked == Some(Picked::Observer(id_of(ri), o.id));
                let stroke = Stroke::new(if picked { 2.5 } else { 1.4 }, if picked { pal.selected } else { pal.line });
                painter.line_segment([foot, eye], stroke);
                if let Some(ahead) = at([o.x + 400.0 * cos, o.eye, o.z + 400.0 * sin]) {
                    painter.line_segment([eye, ahead], stroke);
                }
                painter.circle(eye, 3.5, pal.paper, stroke);
                eyes.push((eye, ri, o.id));
            }
        }
        let eye_at = |s: Pos2| eyes.iter().filter(|d| d.0.distance(s) <= NEAR).min_by(|a, b| a.0.distance(s).total_cmp(&b.0.distance(s)));
        let dot_at = |s: Pos2| dots.iter().filter(|d| d.0.distance(s) <= NEAR).min_by(|a, b| a.0.distance(s).total_cmp(&b.0.distance(s)));
        let surface = |seen: &Seen, s: Pos2| seen.face_at(&faces, s).and_then(|(i, _)| self.lit.as_ref().and_then(|l| l.of.get(i).copied()));
        if resp.clicked() {
            let at = resp.interact_pointer_pos();
            self.picked = at.and_then(|s| {
                if let Some((_, ri, item)) = dot_at(s) {
                    return Some(Picked::Luminaire(id_of(*ri), *item));
                }
                if let Some((_, ri, id)) = eye_at(s) {
                    return Some(Picked::Observer(id_of(*ri), *id));
                }
                // A click on the task area picked picks what lies under it.
                let area = areas.iter().find(|a| away(&a.0, s) <= 0.0).map(|(_, ri, id)| Picked::TaskArea(id_of(*ri), *id)).filter(|a| Some(*a) != self.picked);
                area.or_else(|| surface(&seen, s).map(|(ri, _, own)| if own == 0 { Picked::Room(id_of(ri)) } else { Picked::Furniture(id_of(ri), own) }))
            });
        }
        if let Some((ri, lux, _)) = resp.hover_pos().filter(|_| !resp.dragged()).and_then(|s| surface(&seen, s)) {
            let at = resp.hover_pos().unwrap_or_default();
            self.tell(painter, pal, prj, ri, self.show.scene, self.show.scene.written(f64::from(lux)), at);
        }
        legend(painter, pal, resp.rect, self.show.scene);
    }
}

/// The legend of the colours in the lower right corner of the view: the same from above
/// and in 3D.
fn legend(painter: &egui::Painter, pal: &Palette, rect: Rect, scene: SceneKind) {
    let (w, h) = plan::legend_size(LEGEND_ROW);
    let mut l = EguiDraw { painter, origin: rect.right_bottom() - vec2(w + 10.0, h + 10.0), zoom: 1.0, pal, force: None, mirror: None, textures: None, links: Vec::new() };
    plan::legend(&mut l, p(0.0, 0.0), LEGEND_ROW, scene);
}

/// How far point `s` is from the four-sided shape `c` on the screen: 0 inside it.
fn away(c: &[Pos2; 4], s: Pos2) -> f32 {
    let (mut side, mut inside, mut far) = (0.0f32, true, f32::MAX);
    for k in 0..4 {
        let (edge, to) = (c[(k + 1) % 4] - c[k], s - c[k]);
        let cross = edge.x * to.y - edge.y * to.x;
        if cross != 0.0 {
            inside &= side == 0.0 || side == cross.signum();
            side = cross.signum();
        }
        let along = if edge.length_sq() > 0.0 { (to.dot(edge) / edge.length_sq()).clamp(0.0, 1.0) } else { 0.0 };
        far = far.min((to - edge * along).length());
    }
    if inside { 0.0 } else { far }
}

/// How far point `s` is from the piece from `a` to `b` on the screen.
fn to_piece(a: Pos2, b: Pos2, s: Pos2) -> f32 {
    let (edge, to) = (b - a, s - a);
    let along = if edge.length_sq() > 0.0 { (to.dot(edge) / edge.length_sq()).clamp(0.0, 1.0) } else { 0.0 };
    (to - edge * along).length()
}

/// A point of the floor plan of a room or of a building (x, z, mm) in the plant.
fn plant(pose: &panel::SitePose, q: [f32; 2]) -> [f32; 2] {
    let w = pose.apply([q[0], 0.0, q[1]]);
    [w[0], w[2]]
}

/// The room of `rooms` whose floor holds point `q` of the plant.
fn room_at(prj: &Project, rooms: &[usize], poses: &[panel::SitePose], q: [f32; 2]) -> Option<usize> {
    rooms.iter().copied().find(|&ri| {
        let local = poses[ri].local([q[0], 0.0, q[1]]);
        panel::inside_outline(&panel::outline(&prj.layout.enclosures[ri]), [local[0], local[2]])
    })
}

#[cfg(test)]
mod tests;

//! One room as the lighting calculation sees it: the floor plan, what stops light inside
//! it, the luminaires with their place, direction and light, and the values of the room.
//! Lengths are metres here, so that candela over a distance squared is lux. This is the
//! only reader of the room model: the modules of the calculation know a [`Scene`] only.

use super::daylight::{self, Sky};
use super::sky::Standard;
use super::{emergency, furniture, glare, glare_limit, luminaires, outside, sun, RoomLighting, Source, Target};
use crate::model::Project;
use crate::panel;
use crate::parts::{Photometry, Shared};

/// A point or a direction in the floor plan (x, z).
pub type V2 = [f64; 2];

/// A luminaire of a scene.
#[derive(Clone, Debug, PartialEq)]
pub struct Light {
    pub item: u64,
    /// Middle of its light opening: x and z in the floor plan, height above the floor, m.
    pub at: [f64; 3],
    /// Direction of its plane C0 in the floor plan (length 1). C90 lies a quarter turn
    /// counter-clockwise of it on the plan (x to the right, z towards the viewer).
    pub c0: V2,
    /// Size of its luminous area along C0 and along C90, m; 0: a point.
    pub size: V2,
    /// The luminous area is round (its diameter is `size[0]`).
    pub round: bool,
    pub light: Shared<Photometry>,
    /// Only the luminous flux of its part is known.
    pub estimated: bool,
    /// Electrical power, W.
    pub power: f64,
}

/// A box in a room that stops and reflects light: a piece of furniture, a cabinet.
#[derive(Clone, Debug, PartialEq)]
pub struct Solid {
    /// A corner of its footprint, the directions of its two sides from there (length 1)
    /// and how long they are, m.
    pub origin: V2,
    pub axes: [V2; 2],
    pub size: V2,
    /// Its lower and its upper edge above the floor, m.
    pub low: f64,
    pub high: f64,
    pub reflectance: f64,
}

impl Solid {
    /// The box over the rectangle `corners` (in their order around it).
    pub fn over(corners: [V2; 4], low: f64, high: f64, reflectance: f64) -> Solid {
        let side = |to: V2| {
            let d = [to[0] - corners[0][0], to[1] - corners[0][1]];
            let len = d[0].hypot(d[1]);
            (if len > 0.0 { [d[0] / len, d[1] / len] } else { [1.0, 0.0] }, len)
        };
        let ((u, w), (v, d)) = (side(corners[1]), side(corners[3]));
        Solid { origin: corners[0], axes: [u, v], size: [w, d], low: low.min(high), high: high.max(low), reflectance }
    }

    /// The box whose footprint has its middle at `centre`, its width along `along`
    /// (length 1) and the size `size` (width, depth).
    pub fn at(centre: V2, along: V2, size: V2, low: f64, high: f64, reflectance: f64) -> Solid {
        let across = [-along[1], along[0]];
        let origin = [centre[0] - along[0] * size[0] / 2.0 - across[0] * size[1] / 2.0, centre[1] - along[1] * size[0] / 2.0 - across[1] * size[1] / 2.0];
        Solid { origin, axes: [along, across], size, low: low.min(high), high: high.max(low), reflectance }
    }

    /// The corners of its footprint, around it.
    pub fn corners(&self) -> [V2; 4] {
        let [u, v] = self.axes;
        let at = |s: f64, t: f64| [self.origin[0] + u[0] * s + v[0] * t, self.origin[1] + u[1] * s + v[1] * t];
        [at(0.0, 0.0), at(self.size[0], 0.0), at(self.size[0], self.size[1]), at(0.0, self.size[1])]
    }

    /// Point `q` of the floor plan along its two sides, from its corner.
    pub fn local(&self, q: V2) -> V2 {
        let d = [q[0] - self.origin[0], q[1] - self.origin[1]];
        [d[0] * self.axes[0][0] + d[1] * self.axes[0][1], d[0] * self.axes[1][0] + d[1] * self.axes[1][1]]
    }

    /// Point `q` of the floor plan lies in its footprint.
    pub fn covers(&self, q: V2) -> bool {
        let l = self.local(q);
        l[0] > 0.0 && l[0] < self.size[0] && l[1] > 0.0 && l[1] < self.size[1]
    }

    /// It reaches through the height `h`: a point of its footprint there is inside it.
    pub fn crosses(&self, h: f64) -> bool {
        self.low < h - 1e-6 && self.high > h + 1e-6
    }
}

/// An area of a room where the light is asked for on its own.
#[derive(Clone, Debug, PartialEq)]
pub struct Task {
    pub id: u64,
    pub name: String,
    /// Its middle, the direction of its width (length 1) and its size, m.
    pub centre: V2,
    pub along: V2,
    pub size: V2,
    /// Height above the floor, m.
    pub height: f64,
    /// What its light has to reach.
    pub target: Option<Target>,
}

/// Someone in a room whose glare is rated.
#[derive(Clone, Debug, PartialEq)]
pub struct Eye {
    pub id: u64,
    pub name: String,
    /// The eyes: x and z of the floor plan and their height, m.
    pub at: [f64; 3],
    /// The direction of view in the floor plan, length 1.
    pub view: V2,
}

/// A window of a room: an opening in a wall or in the roof that daylight comes through.
#[derive(Clone, Debug, PartialEq)]
pub struct Window {
    pub id: u64,
    /// The corners of its opening in their order around it: x and z of the floor plan
    /// and the height, m.
    pub corners: [[f64; 3]; 4],
    /// Into the room, length 1.
    pub normal: [f64; 3],
    /// The share of the daylight on its opening that comes through: what the glass, the
    /// frame and the dirt leave.
    pub passes: f64,
    /// The sky is seen through it: it is no window to another room.
    pub open: bool,
    /// How thick the wall or the roof around it is, m: its opening is as deep, and a
    /// point beside the window sees less of the sky through it.
    pub depth: f64,
    /// The blind before it on its inner side; `None`: none, or all the way up.
    pub screen: Option<super::blind::Screen>,
}

/// A flat face that stands outside a room and hides the sky: a wall or a roof of a
/// building of the plot. It is seen from the side its normal points to.
#[derive(Clone, Debug, PartialEq)]
pub struct Shade {
    /// Its corners around it: x and z of the floor plan of the room and the height
    /// above its floor, m.
    pub corners: Vec<[f64; 3]>,
    /// Away from what it belongs to, length 1.
    pub normal: [f64; 3],
    /// The share of the light on it that it sends back.
    pub reflectance: f64,
}

impl Shade {
    /// How far along the line from `from` in the direction `dir` its front is met;
    /// `None`: not at all, or from behind.
    pub fn met(&self, from: [f64; 3], dir: [f64; 3]) -> Option<f64> {
        let dot = |a: [f64; 3], b: [f64; 3]| a[0] * b[0] + a[1] * b[1] + a[2] * b[2];
        let facing = dot(self.normal, dir);
        let first = *self.corners.first()?;
        if facing >= -1e-12 {
            return None;
        }
        let far = dot(self.normal, [first[0] - from[0], first[1] - from[1], first[2] - from[2]]) / facing;
        if far <= 1e-9 {
            return None;
        }
        // On the two axes the face is widest in: is the point inside its corners?
        let flat = (0..3).max_by(|a, b| self.normal[*a].abs().total_cmp(&self.normal[*b].abs())).unwrap_or(2);
        let (i, j) = ((flat + 1) % 3, (flat + 2) % 3);
        let q = [from[i] + dir[i] * far, from[j] + dir[j] * far];
        let mut odd = false;
        for k in 0..self.corners.len() {
            let (a, b) = (self.corners[k], self.corners[(k + 1) % self.corners.len()]);
            if (a[j] > q[1]) != (b[j] > q[1]) && q[0] < a[i] + (q[1] - a[j]) / (b[j] - a[j]) * (b[i] - a[i]) {
                odd = !odd;
            }
        }
        odd.then_some(far)
    }

    /// The middle of its corners.
    pub fn middle(&self) -> [f64; 3] {
        let n = self.corners.len().max(1) as f64;
        [0, 1, 2].map(|k| self.corners.iter().map(|c| c[k]).sum::<f64>() / n)
    }
}

/// What shines in a scene, and so what its values are.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum Kind {
    /// The luminaires of the room: maintained illuminance, lx.
    #[default]
    Normal,
    /// The luminaires that shine when the mains fail, straight on the floor, lx.
    Emergency,
    /// The overcast sky through the windows: the daylight factor, the light inside in
    /// percent of the light under the open sky.
    Daylight,
    /// The luminaires and the overcast sky together, at an illuminance outside that is
    /// typed for the plot, lx: the sum of the two scenes.
    WithDaylight,
    /// The sun and the sky of a moment of the plot through the windows, lx.
    Moment,
    /// The daylight over a year of weather: the daylight autonomy, percent of the hours
    /// of use in which daylight alone gives the light the room asks for.
    Autonomy,
    /// The daylight over a year of weather: the hours in which the sun shines on a
    /// place through the bare windows.
    SunHours,
}

impl Kind {
    pub const ALL: [Kind; 7] = [Kind::Normal, Kind::Emergency, Kind::Daylight, Kind::WithDaylight, Kind::Moment, Kind::Autonomy, Kind::SunHours];

    /// Machine readable name.
    pub fn key(self) -> &'static str {
        match self {
            Kind::Normal => "normal",
            Kind::Emergency => "emergency",
            Kind::Daylight => "daylight_factor",
            Kind::WithDaylight => "with_daylight",
            Kind::Moment => "daylight_at_moment",
            Kind::Autonomy => "daylight_autonomy",
            Kind::SunHours => "hours_of_sun",
        }
    }

    /// The scene with this key.
    pub fn from_key(key: &str) -> Option<Kind> {
        Kind::ALL.into_iter().find(|k| k.key().eq_ignore_ascii_case(key.trim()))
    }

    /// The unit of its values.
    pub fn unit(self) -> &'static str {
        match self {
            Kind::Daylight | Kind::Autonomy => "%",
            Kind::SunHours => "h",
            _ => "lx",
        }
    }

    /// A value of the scene as it is written, without its unit: as fine as the scene
    /// needs it.
    pub fn written(self, value: f64) -> String {
        match self {
            Kind::Normal | Kind::WithDaylight | Kind::Moment | Kind::Autonomy | Kind::SunHours => format!("{value:.0}"),
            Kind::Emergency => emergency::written(value),
            Kind::Daylight => daylight::written(value),
        }
    }
}

/// A room for the lighting calculation.
#[derive(Clone, Debug, PartialEq)]
pub struct Scene {
    pub name: String,
    /// Corners of the floor plan, m.
    pub outline: Vec<V2>,
    /// Height of the room, m.
    pub height: f64,
    /// Footprints of the inner walls, m: they stand from the floor to the ceiling and
    /// no light passes them.
    pub blockers: Vec<[V2; 4]>,
    /// Furniture and cabinets: boxes that stop light and send it back.
    pub solids: Vec<Solid>,
    /// The task areas.
    pub tasks: Vec<Task>,
    /// The observers; none: the glare is rated at assumed seats.
    pub eyes: Vec<Eye>,
    /// The largest glare rating the room allows; 0: none.
    pub glare_limit: f64,
    pub lights: Vec<Light>,
    /// Luminaires that are left out because nothing is known of their light.
    pub dark: usize,
    /// Height of the working plane above the floor, m.
    pub plane: f64,
    /// Strip along the walls that is no part of the working plane, m.
    pub wall_zone: f64,
    /// Reflectances of the ceiling, the walls and the floor.
    pub reflectances: [f64; 3],
    pub maintenance: f64,
    /// Distance of the points, m; 0: by the size of the room.
    pub spacing: f64,
    /// Only the light that comes straight from the luminaires counts, and the glare is
    /// not rated: the room in emergency operation.
    pub direct_only: bool,
    /// The windows of the room: glass reflects little, and daylight comes through them.
    pub windows: Vec<Window>,
    /// The sky that shines through the windows; `None`: it is night. With a sky the
    /// values are percent of the light under the open sky, with that of a moment lux.
    pub sky: Option<Sky>,
    /// What stands outside and hides the sky from the windows: the walls and roofs of
    /// the buildings of the plot.
    pub outside: Vec<Shade>,
    /// The height of the ground outside above the floor of the room, m; `None`: the
    /// room stands alone, on ground that nothing shades.
    pub ground: Option<f64>,
}

const MM: f64 = 0.001;

fn m(q: [f32; 2]) -> V2 {
    [f64::from(q[0]) * MM, f64::from(q[1]) * MM]
}

impl Scene {
    /// An empty room of the outline and height given (m) with the values of `l`.
    pub fn new(name: &str, outline: Vec<V2>, height: f64, l: &RoomLighting) -> Scene {
        Scene {
            name: name.into(),
            outline,
            height,
            blockers: Vec::new(),
            solids: Vec::new(),
            tasks: Vec::new(),
            eyes: Vec::new(),
            glare_limit: f64::from(glare_limit(l)),
            lights: Vec::new(),
            dark: 0,
            plane: f64::from(l.plane) * MM,
            wall_zone: f64::from(l.wall_zone) * MM,
            reflectances: [l.ceiling, l.walls, l.floor].map(f64::from),
            maintenance: f64::from(l.maintenance),
            spacing: f64::from(l.grid) * MM,
            direct_only: false,
            windows: Vec::new(),
            sky: None,
            outside: Vec::new(),
            ground: None,
        }
    }

    /// What shines in the scene.
    pub fn kind(&self) -> Kind {
        match (self.sky, self.direct_only) {
            (Some(Sky::At(_) | Sky::Hour(_)), _) => Kind::Moment,
            (Some(_), _) => Kind::Daylight,
            (None, true) => Kind::Emergency,
            (None, false) => Kind::Normal,
        }
    }

    /// Area of the floor, m².
    pub fn area(&self) -> f64 {
        let n = self.outline.len();
        (0..n).map(|i| (self.outline[i], self.outline[(i + 1) % n])).map(|(a, b)| a[0] * b[1] - b[0] * a[1]).sum::<f64>().abs() / 2.0
    }

    /// A number that changes with anything the calculation reads: the same scene, the
    /// same result.
    pub fn key(&self) -> u64 {
        use std::hash::{Hash, Hasher};
        let mut h = std::collections::hash_map::DefaultHasher::new();
        let mut put = |v: f64| v.to_bits().hash(&mut h);
        self.outline.iter().chain(self.blockers.iter().flatten()).flatten().for_each(|v| put(*v));
        [self.height, self.plane, self.wall_zone, self.maintenance, self.spacing, self.glare_limit].into_iter().chain(self.reflectances).for_each(&mut put);
        [self.outline.len(), self.blockers.len(), self.lights.len(), self.dark, self.solids.len(), self.tasks.len(), usize::from(self.direct_only)].into_iter().for_each(|n| put(n as f64));
        for s in &self.solids {
            s.origin.iter().chain(s.axes.iter().flatten()).chain(&s.size).chain(&[s.low, s.high, s.reflectance]).for_each(|v| put(*v));
        }
        for t in &self.tasks {
            t.centre.iter().chain(&t.along).chain(&t.size).chain(&[t.height, t.id as f64]).for_each(|v| put(*v));
            let of = t.target.map_or([-1.0; 2], |g| [f64::from(g.lux), f64::from(g.uniformity)]);
            of.into_iter().for_each(&mut put);
        }
        for e in &self.eyes {
            e.at.iter().chain(&e.view).chain(&[e.id as f64]).for_each(|v| put(*v));
            e.name.bytes().for_each(|b| put(f64::from(b)));
        }
        put(self.windows.len() as f64);
        self.sky.map_or([0.0; 7], Sky::key).into_iter().for_each(&mut put);
        for w in &self.windows {
            w.corners.iter().flatten().chain(&w.normal).chain(&[w.passes, w.id as f64, f64::from(u8::from(w.open)), w.depth]).for_each(|v| put(*v));
            w.screen.map_or([0.0; 6], |s| s.key()).into_iter().for_each(&mut put);
        }
        // What stands outside counts where the sky shines.
        if self.sky.is_some() {
            put(self.outside.len() as f64);
            put(self.ground.unwrap_or(f64::NAN));
            for s in &self.outside {
                s.corners.iter().flatten().chain(&s.normal).chain(&[s.reflectance, s.corners.len() as f64]).for_each(|v| put(*v));
            }
        }
        for l in &self.lights {
            l.at.iter().chain(&l.c0).chain(&l.size).for_each(|v| put(*v));
            put(l.power + if l.round { 0.5 } else { 0.0 });
            let p = &l.light;
            put(f64::from(p.symmetry as u8) + (p.c.len() * 1000 + p.gamma.len()) as f64 * 8.0);
            p.c.iter().chain(&p.gamma).chain(&p.cd).for_each(|v| put(f64::from(*v)));
        }
        h.finish()
    }

    /// Length of the walls around the room, m.
    pub fn perimeter(&self) -> f64 {
        let n = self.outline.len();
        (0..n).map(|i| (self.outline[i], self.outline[(i + 1) % n])).map(|(a, b)| (b[0] - a[0]).hypot(b[1] - a[1])).sum()
    }
}

/// Room `ri` of the project as a scene; `None` if it is no room.
pub fn scene(prj: &Project, ri: usize) -> Option<Scene> {
    build(prj, ri, Kind::Normal)
}

/// Room `ri` by day with its luminaires off: the overcast sky shines through its
/// windows, and the values are daylight factors, percent of the light under the open
/// sky. Dirt counts on the glass, not on the lamps. `None` if it is no room.
pub fn daylight(prj: &Project, ri: usize) -> Option<Scene> {
    build(prj, ri, Kind::Daylight)
}

/// Room `ri` by day at the moment of the plot with its luminaires off: the sun and the
/// sky of that hour shine through its windows, and the values are lux. `None` if it is
/// no room or the plot has no place for its sun.
pub fn moment(prj: &Project, ri: usize) -> Option<Scene> {
    build(prj, ri, Kind::Moment)
}

/// The sky and the sun over room `ri` at the moment of the plot; `None`: the plot has
/// no place, or it is no room.
pub fn sky_of_moment(prj: &Project, ri: usize) -> Option<Standard> {
    let m = &prj.layout.daylight.moment;
    let towards = sun::in_room(prj, ri, sun::of_moment(prj)?.direction())?;
    Some(Standard::new(m.sky, towards, sun::checked(m).ok()?))
}

/// Room `ri` in the scene `kind`; the luminaires and the daylight together are no scene
/// of their own but the sum of two ([`super::result::with_daylight`]).
pub fn of_kind(prj: &Project, ri: usize, kind: Kind) -> Option<Scene> {
    (!matches!(kind, Kind::WithDaylight | Kind::Autonomy | Kind::SunHours)).then(|| build(prj, ri, kind)).flatten()
}

/// Room `ri` for its daylight over a year ([`super::year`]): by day with its luminaires
/// off, under the first of the patches of the sky the year is put together from; the
/// values are lux. With the blinds of its windows as they are set (`blinds`) or with
/// the windows bare. `None` if it is no room.
pub fn year(prj: &Project, ri: usize, blinds: bool) -> Option<Scene> {
    let mut scene = build(prj, ri, Kind::Daylight)?;
    if blinds {
        scene.windows = daylight::windows(prj, ri, true);
    }
    scene.sky = Some(Sky::Patch(0));
    // The year rates the glare of its windows at the observers.
    scene.eyes = eyes(prj.layout.enclosures.get(ri)?);
    Some(scene)
}

/// The observers of a room as eyes.
fn eyes(e: &crate::model::panel::Enclosure) -> Vec<Eye> {
    let eye = |(i, o): (usize, &crate::model::lighting::Observer)| {
        let [x, z] = m([o.x, o.z]);
        let a = f64::from(o.angle).to_radians();
        Eye { id: o.id, name: glare::observer_name(o, i), at: [x, z, f64::from(o.eye) * MM], view: [a.cos(), a.sin()] }
    };
    e.observers.iter().enumerate().map(eye).collect()
}

/// Room `ri` in emergency operation: the luminaires that shine then, with the light
/// they give then, straight on the floor less its border; of the task areas those of
/// high risk. `None` if it is no room.
pub fn emergency(prj: &Project, ri: usize) -> Option<Scene> {
    build(prj, ri, Kind::Emergency)
}

fn build(prj: &Project, ri: usize, kind: Kind) -> Option<Scene> {
    let failed = kind == Kind::Emergency;
    let e = prj.layout.enclosures.get(ri).filter(|e| e.is_room())?;
    let mut scene = Scene::new(&e.name, panel::outline(e).into_iter().map(m).collect(), f64::from(e.height) * MM, &e.lighting);
    if failed {
        scene.direct_only = true;
        scene.plane = f64::from(emergency::FLOOR) * MM;
        scene.wall_zone = f64::from(emergency::BORDER) * MM;
        scene.reflectances = [0.0; 3];
        scene.glare_limit = 0.0;
    }
    scene.blockers = e.inner_walls.iter().map(|w| panel::inner_footprint(w).map(m)).collect();
    let turned = |degrees: f32| {
        let a = f64::from(degrees).to_radians();
        [a.cos(), a.sin()]
    };
    for o in &e.obstructions {
        let (low, high) = (f64::from(o.lift.max(0.0)) * MM, f64::from((o.lift.max(0.0) + o.height).min(e.height)) * MM);
        scene.solids.push(Solid::at(m([o.x, o.z]), turned(o.angle), m([o.width, o.depth]), low, high, f64::from(o.reflectance)));
    }
    // The cabinets that stand in the room are boxes too: nobody draws them a second time.
    for ci in panel::cabinets_in(&prj.layout, ri) {
        let c = &prj.layout.enclosures[ci];
        scene.solids.push(Solid::over(panel::footprint(prj, ri, ci).map(m), 0.0, f64::from(c.height.min(e.height)) * MM, furniture::CABINET));
    }
    for (i, t) in e.task_areas.iter().enumerate().filter(|(_, t)| !failed || t.high_risk) {
        let target = if failed { emergency::task_target(&e.lighting, t) } else { furniture::task_target(&e.lighting, t) };
        scene.tasks.push(Task { id: t.id, name: furniture::task_name(t, i), centre: m([t.x, t.z]), along: turned(t.angle), size: m([t.width, t.depth]), height: f64::from(t.height) * MM, target });
    }
    if !failed {
        scene.eyes = eyes(e);
    }
    for l in luminaires(prj, ri) {
        // An emergency luminaire is dark while the mains are there, the others when they fail.
        if if failed { l.emergency <= 0.0 } else { l.standby } {
            continue;
        }
        let Some(light) = l.light.filter(|_| !failed || l.flux > 0.0) else {
            scene.dark += 1;
            continue;
        };
        let light = if failed { emergency::dimmed(&light, l.emergency / l.flux) } else { light };
        let turn = f64::from(l.turn).to_radians();
        // On the ceiling C0 follows the turn of the item, clockwise on the plan; on a
        // wall it points into the room.
        let c0 = l.facing.map_or([turn.cos(), turn.sin()], |n| [f64::from(n[0]), f64::from(n[1])]);
        let area = &light.luminous;
        let size = if l.suspension.is_none() {
            // On a wall the luminous area stands upright: a point on the plan.
            [0.0; 2]
        } else if area.c0 > 0.0 {
            [area.c0, if area.c90 > 0.0 { area.c90 } else { area.c0 }]
        } else if (l.turn / 90.0).round() as i32 % 2 == 0 {
            // No luminous area in its data: the footprint of the item, as it is turned.
            l.size
        } else {
            [l.size[1], l.size[0]]
        };
        scene.lights.push(Light {
            item: l.item,
            at: [f64::from(l.at[0]) * MM, f64::from(l.at[1]) * MM, f64::from(l.height) * MM],
            c0,
            size: m(size),
            round: area.round && l.suspension.is_some(),
            light,
            estimated: l.source == Source::Flux,
            power: f64::from(l.power),
        });
    }
    // The daylight factor is defined without blinds: only a moment has them.
    scene.windows = daylight::windows(prj, ri, kind == Kind::Moment);
    if matches!(kind, Kind::Daylight | Kind::Moment) {
        (scene.outside, scene.ground) = outside::surroundings(prj, ri);
        scene.sky = Some(if kind == Kind::Moment { Sky::At(sky_of_moment(prj, ri)?) } else { Sky::Overcast });
        scene.maintenance = 1.0;
        scene.glare_limit = 0.0;
        scene.tasks.clear();
        // A moment rates the glare of its windows at the observers.
        if kind != Kind::Moment {
            scene.eyes.clear();
        }
        scene.lights.clear();
        scene.dark = 0;
    }
    Some(scene)
}

#[cfg(test)]
mod tests;

//! The result of a lighting calculation of a room: the maintained illuminance at the
//! points of its working plane and the figures that sum it up.
//!
//! The light that reaches a point straight from the luminaires ([`super::direct`]) and
//! the light the surfaces of the room send on ([`super::indirect`]) are summed. The
//! reflected light is worked out in rounds ([`ROUNDS`]), and after each the result so
//! far is given out ([`calculate_with`]): right on average from the first, the values
//! finding their places with every round.
//!
//! The luminaires and the daylight together are the sum of two results
//! ([`with_daylight`]): light adds up.

use super::direct::{direct, direct_at};
use super::furniture::{surround, BAND, BAND_UNIFORMITY};
use super::glare::{self, Glare};
use super::grid::{free, grid, inside, spacing, Grid};
use super::indirect::{Radiosity, Surface};
use super::scene::{Kind, Scene, Task};
use super::visibility::V3;
use super::Target;

/// The share of the reflected light that is still spread evenly over the room after
/// each round; the last one ends the calculation.
pub const ROUNDS: [f64; 3] = [0.25, 0.05, 0.002];

/// A piece of a surface of the room with its light.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Lit {
    /// Its corners: x and z of the floor plan and the height, m.
    pub corners: [[f32; 3]; 4],
    /// Into the room, length 1.
    pub normal: [f32; 3],
    /// Maintained illuminance, lx.
    pub lux: f32,
    /// The share of that light the piece sends back: that of its surface, less where
    /// glass lies in it.
    pub reflectance: f32,
}

/// What a calculation found on a task area of a room.
#[derive(Clone, Debug, PartialEq)]
pub struct TaskResult {
    pub id: u64,
    pub name: String,
    /// Average, smallest and largest maintained illuminance on the area, lx.
    pub average: f64,
    pub minimum: f64,
    pub maximum: f64,
    /// Smallest over average illuminance.
    pub uniformity: f64,
    /// Average illuminance and uniformity of the band around the area; `None`: the
    /// band has no place in the room.
    pub around: Option<[f64; 2]>,
    /// What its light has to reach.
    pub target: Option<Target>,
    /// The corners of the area on the floor plan, m, and its height.
    pub corners: [[f64; 2]; 4],
    pub height: f64,
    /// Number of points it was calculated at.
    pub points: usize,
}

impl TaskResult {
    /// What the band around the area has to reach on average, lx; `None`: nothing asked.
    pub fn around_target(&self) -> Option<f64> {
        self.target.map(|t| f64::from(surround(t.lux)))
    }

    /// Whether the area reaches what it asks for, with the band around it; `None`:
    /// nothing asked.
    pub fn meets(&self) -> Option<bool> {
        let t = self.target?;
        let here = self.average >= f64::from(t.lux) && self.uniformity >= f64::from(t.uniformity);
        let band = self.around.is_none_or(|[average, uniformity]| average >= f64::from(surround(t.lux)) && uniformity >= f64::from(BAND_UNIFORMITY));
        Some(here && band)
    }
}

/// What a calculation of a room found.
#[derive(Clone, Debug, PartialEq)]
pub struct Calculation {
    pub grid: Grid,
    /// Maintained illuminance at the points of the grid, lx (0 at the points that are
    /// no part of the working plane).
    pub values: Vec<f32>,
    /// Average, smallest and largest maintained illuminance on the working plane, lx.
    pub average: f64,
    pub minimum: f64,
    pub maximum: f64,
    /// Smallest over average illuminance.
    pub uniformity: f64,
    /// The value half of the working plane reaches.
    pub median: f64,
    /// The reflected light in the values on average, lx.
    pub reflected: f64,
    /// Maintained illuminance of the ceiling, the walls and the floor on average, lx.
    pub surfaces: [f64; 3],
    /// The surfaces of the room piece by piece: ceiling, floor, walls and inner walls.
    pub patches: Vec<Lit>,
    /// The working plane as bands of colour (see [`super::isolines::runs`]).
    pub bands: Vec<super::isolines::Run>,
    /// Luminous flux of the luminaires, lm, and their power, W.
    pub flux: f64,
    pub power: f64,
    /// Area of the floor, m².
    pub area: f64,
    /// Luminaires that shine in the calculation, and those left out for lack of data.
    pub lights: usize,
    pub dark: usize,
    /// A luminaire was calculated from its luminous flux alone.
    pub estimated: bool,
    /// The task areas of the room.
    pub tasks: Vec<TaskResult>,
    /// The glare of the luminaires; `None` in a result that is not the last one of
    /// its calculation, and in emergency operation.
    pub glare: Option<Glare>,
    /// The glare of the windows at the seats at a moment ([`super::window_glare`]);
    /// `None` in a result that is not the last one of its calculation, and without the
    /// sky of a moment.
    pub window_glare: Option<super::window_glare::WindowGlare>,
    /// Where the sun of a moment lands on the floor and the walls: the outlines of the
    /// patches, x and z of the floor plan and the height, m.
    pub sunlit: Vec<Vec<V3>>,
    /// The parts of the windows their blinds cover at that moment: the corners around
    /// each, x and z of the floor plan and the height, m.
    pub blinds: Vec<[V3; 4]>,
    /// What shone: the luminaires (lx), those of emergency operation straight on the
    /// floor (lx), the overcast sky through the windows (all values are daylight
    /// factors then, percent), or the luminaires and that sky together (lx).
    pub kind: Kind,
}

impl Calculation {
    /// The room in emergency operation.
    pub fn emergency(&self) -> bool {
        self.kind == Kind::Emergency
    }

    /// Power per area of the floor, W/m².
    pub fn power_density(&self) -> f64 {
        if self.area > 0.0 { self.power / self.area } else { 0.0 }
    }

    /// Share of the average illuminance that comes straight from the luminaires.
    pub fn direct_share(&self) -> f64 {
        if self.average > 0.0 { (1.0 - self.reflected / self.average).clamp(0.0, 1.0) } else { 0.0 }
    }

    /// Whether the room reaches `target`: the illuminance on average and the uniformity.
    pub fn meets(&self, target: &Target) -> bool {
        self.average >= f64::from(target.lux) && self.uniformity >= f64::from(target.uniformity)
    }

    /// Whether the glare keeps to the limit of the room; `None` where it is not rated
    /// or the room has no limit.
    pub fn meets_glare(&self) -> Option<bool> {
        self.glare.as_ref().and_then(Glare::meets)
    }
}

/// Calculates a scene: direct light point by point and the light its surfaces reflect.
pub fn calculate(scene: &Scene) -> Calculation {
    calculate_with(scene, &|| false, &mut |_| {}).expect("nobody cancels")
}

/// Calculates a scene like [`calculate`] and gives the result so far to `partial`
/// before every round of the reflected light. `None` once `cancelled` says so; it is
/// asked many times in a round.
pub fn calculate_with(scene: &Scene, cancelled: &(dyn Fn() -> bool + Sync), partial: &mut dyn FnMut(Calculation)) -> Option<Calculation> {
    let grid = grid(scene);
    let direct = match scene.sky {
        Some(sky) => super::daylight::direct(scene, sky, &grid),
        None => direct(scene, &grid),
    };
    // The points of the task areas, all in one row: each area first, then its band.
    let places: Vec<Places> = scene.tasks.iter().map(|t| places(scene, t)).collect();
    let all: Vec<V3> = places.iter().flat_map(|p| p.on.iter().chain(&p.around).copied()).collect();
    let direct_tasks = direct_at(scene, &all);
    let mut room = Radiosity::new(scene);
    let result = |room: &Radiosity| {
        let (reflected, reflected_tasks) = if scene.direct_only { (vec![0.0; grid.inside.len()], vec![0.0; all.len()]) } else { (room.at_points(scene, &grid, cancelled), room.at(scene, &all, cancelled)) };
        (!cancelled()).then(|| {
            let mut c = sum_up(scene, &grid, &direct, &reflected, room);
            let lux: Vec<f64> = direct_tasks.iter().zip(&reflected_tasks).map(|(d, r)| (d + r) * scene.maintenance).collect();
            let mut from = 0;
            for (t, p) in scene.tasks.iter().zip(&places) {
                let (on, around) = lux[from..from + p.on.len() + p.around.len()].split_at(p.on.len());
                from += p.on.len() + p.around.len();
                c.tasks.push(task_result(t, on, around));
            }
            c
        })
    };
    if scene.direct_only {
        return result(&room);
    }
    if room.left() > 0.0 {
        partial(result(&room)?);
        if !room.prepare(scene, cancelled) {
            return None;
        }
        for (round, limit) in ROUNDS.into_iter().enumerate() {
            if !room.shoot(limit, cancelled) {
                return None;
            }
            if round + 1 < ROUNDS.len() {
                partial(result(&room)?);
            }
        }
    }
    let mut done = result(&room)?;
    if scene.sky.is_none() {
        done.glare = Some(glare::rate(scene, &room, cancelled)?);
    } else if scene.kind() == Kind::Moment {
        done.window_glare = Some(super::window_glare::rate(scene, &room, cancelled)?);
    }
    Some(done)
}

/// The average, the smallest, the largest and the median of the values at the points
/// of the working plane.
fn figures(on_plane: &[usize], values: &[f64]) -> [f64; 4] {
    let mut sorted: Vec<f64> = on_plane.iter().map(|&i| values[i]).collect();
    sorted.sort_by(f64::total_cmp);
    let median = match sorted.len() {
        0 => return [0.0; 4],
        n if n % 2 == 1 => sorted[n / 2],
        n => (sorted[n / 2 - 1] + sorted[n / 2]) / 2.0,
    };
    [sorted.iter().sum::<f64>() / sorted.len() as f64, sorted[0], sorted[sorted.len() - 1].max(0.0), median]
}

/// The luminaires of a room and its daylight together: `normal`, the result of its
/// luminaires, and `day`, its daylight factors, at the illuminance `outside` under the
/// open sky, lx. The task areas and the glare are those of the luminaires alone and
/// are left out. `None` if the two are not results of the same points of one room.
pub fn with_daylight(normal: &Calculation, day: &Calculation, outside: f64) -> Option<Calculation> {
    if normal.kind != Kind::Normal || day.kind != Kind::Daylight || normal.grid != day.grid || normal.patches.len() != day.patches.len() {
        return None;
    }
    let share = outside.max(0.0) / 100.0;
    let values: Vec<f64> = normal.values.iter().zip(&day.values).map(|(n, d)| f64::from(*n) + f64::from(*d) * share).collect();
    let [average, minimum, maximum, median] = figures(&normal.grid.points(), &values);
    let mut c = Calculation {
        values: values.iter().map(|v| *v as f32).collect(),
        average,
        minimum,
        maximum,
        uniformity: if average > 0.0 { minimum / average } else { 0.0 },
        median,
        reflected: normal.reflected + day.reflected * share,
        surfaces: [0, 1, 2].map(|k| normal.surfaces[k] + day.surfaces[k] * share),
        patches: normal.patches.iter().zip(&day.patches).map(|(n, d)| Lit { lux: n.lux + d.lux * share as f32, ..*n }).collect(),
        bands: Vec::new(),
        tasks: Vec::new(),
        glare: None,
        window_glare: None,
        sunlit: Vec::new(),
        blinds: Vec::new(),
        kind: Kind::WithDaylight,
        grid: normal.grid.clone(),
        ..*normal
    };
    c.bands = super::isolines::runs(&c);
    Some(c)
}

/// The figures of a room from the direct and the reflected light at its points, lx as new.
fn sum_up(scene: &Scene, grid: &Grid, direct: &[f64], reflected: &[f64], room: &Radiosity) -> Calculation {
    let values: Vec<f64> = (0..grid.inside.len()).map(|i| if grid.inside[i] { (direct[i] + reflected[i]) * scene.maintenance } else { 0.0 }).collect();
    let on_plane = grid.points();
    let mean = |of: &dyn Fn(usize) -> f64| if on_plane.is_empty() { 0.0 } else { on_plane.iter().map(|&i| of(i)).sum::<f64>() / on_plane.len() as f64 };
    let [average, minimum, maximum, median] = figures(&on_plane, &values);
    let mut c = Calculation {
        values: values.iter().map(|v| *v as f32).collect(),
        average,
        minimum,
        maximum,
        uniformity: if average > 0.0 { minimum / average } else { 0.0 },
        median,
        reflected: mean(&|i| reflected[i]) * scene.maintenance,
        surfaces: [Surface::Ceiling, Surface::Wall, Surface::Floor].map(|s| room.average(s) * scene.maintenance),
        patches: room.lit(scene.maintenance),
        bands: Vec::new(),
        // An empty sum is -0.
        flux: scene.lights.iter().map(|l| f64::from(l.light.flux())).sum::<f64>() + 0.0,
        power: scene.lights.iter().map(|l| l.power).sum::<f64>() + 0.0,
        area: scene.area(),
        lights: scene.lights.len(),
        dark: scene.dark,
        estimated: scene.lights.iter().any(|l| l.estimated),
        tasks: Vec::new(),
        glare: None,
        window_glare: None,
        sunlit: super::sun::patches(scene),
        blinds: scene.windows.iter().filter_map(super::blind::covered).collect(),
        kind: scene.kind(),
        grid: grid.clone(),
    };
    c.bands = super::isolines::runs(&c);
    c
}

/// A map of other values than illuminances over the working plane of a scene – of its
/// daylight over a year: `values` at the points of the plane in the order of
/// [`Grid::points`], of the kind `kind`, with the surfaces of the room as `patches`.
pub fn map(scene: &Scene, grid: &Grid, values: &[f64], kind: Kind, patches: Vec<Lit>) -> Calculation {
    let on_plane = grid.points();
    let mut all = vec![0.0; grid.inside.len()];
    on_plane.iter().zip(values).for_each(|(&i, v)| all[i] = *v);
    let [average, minimum, maximum, median] = figures(&on_plane, &all);
    let mut c = Calculation {
        values: all.iter().map(|v| *v as f32).collect(),
        average,
        minimum,
        maximum,
        uniformity: if average > 0.0 { minimum / average } else { 0.0 },
        median,
        reflected: 0.0,
        surfaces: [0.0; 3],
        patches,
        bands: Vec::new(),
        flux: 0.0,
        power: 0.0,
        area: scene.area(),
        lights: 0,
        dark: 0,
        estimated: false,
        tasks: Vec::new(),
        glare: None,
        window_glare: None,
        sunlit: Vec::new(),
        blinds: scene.windows.iter().filter_map(super::blind::covered).collect(),
        kind,
        grid: grid.clone(),
    };
    c.bands = super::isolines::runs(&c);
    c
}

/// The points a task area is calculated at: on it and in the band around it.
struct Places {
    on: Vec<V3>,
    around: Vec<V3>,
}

/// Most points along one side of a task area.
const TASK_POINTS: usize = 40;

fn corners(t: &Task, grow: f64) -> [[f64; 2]; 4] {
    let across = [-t.along[1], t.along[0]];
    let (w, d) = (t.size[0] / 2.0 + grow, t.size[1] / 2.0 + grow);
    [(-w, -d), (w, -d), (w, d), (-w, d)].map(|(s, u)| [t.centre[0] + t.along[0] * s + across[0] * u, t.centre[1] + t.along[1] * s + across[1] * u])
}

/// The points of a task area and of its band: a grid by the rule of [`spacing`] over the
/// area grown by the band, those on the area and those beside it. What lies outside the
/// room, in a wall or inside a box is left out.
fn places(scene: &Scene, t: &Task) -> Places {
    // In emergency operation the area alone is asked for.
    let band = if scene.direct_only { 0.0 } else { f64::from(BAND) / 1000.0 };
    let step = spacing(t.size[0].max(t.size[1]));
    let count = |len: f64| ((len / step).ceil() as usize).clamp(1, TASK_POINTS);
    let (n0, n1) = (count(t.size[0]), count(t.size[1]));
    let (s0, s1) = (t.size[0] / n0 as f64, t.size[1] / n1 as f64);
    // As many rows of the same distance again as the band is wide.
    let (b0, b1) = ((band / s0).ceil() as i64, (band / s1).ceil() as i64);
    let across = [-t.along[1], t.along[0]];
    let mut out = Places { on: Vec::new(), around: Vec::new() };
    for j in -b1..n1 as i64 + b1 {
        for i in -b0..n0 as i64 + b0 {
            let (s, u) = ((i as f64 + 0.5) * s0 - t.size[0] / 2.0, (j as f64 + 0.5) * s1 - t.size[1] / 2.0);
            let on = i >= 0 && j >= 0 && i < n0 as i64 && j < n1 as i64;
            if !on && (s.abs() > t.size[0] / 2.0 + band || u.abs() > t.size[1] / 2.0 + band) {
                continue;
            }
            let q = [t.centre[0] + t.along[0] * s + across[0] * u, t.centre[1] + t.along[1] * s + across[1] * u];
            if !inside(&scene.outline, q) || scene.blockers.iter().any(|b| inside(b, q)) || !free(scene, q, t.height) {
                continue;
            }
            if on { &mut out.on } else { &mut out.around }.push([q[0], q[1], t.height]);
        }
    }
    out
}

/// The figures of a task area from the maintained illuminance at its points and at
/// those of its band, lx.
fn task_result(t: &Task, on: &[f64], around: &[f64]) -> TaskResult {
    let figures = |lux: &[f64]| {
        let average = lux.iter().sum::<f64>() / lux.len().max(1) as f64;
        let minimum = lux.iter().copied().fold(f64::INFINITY, f64::min);
        let minimum = if minimum.is_finite() { minimum } else { 0.0 };
        (average, minimum, if average > 0.0 { minimum / average } else { 0.0 })
    };
    let (average, minimum, uniformity) = figures(on);
    TaskResult {
        id: t.id,
        name: t.name.clone(),
        average,
        minimum,
        maximum: on.iter().copied().fold(0.0, f64::max),
        uniformity,
        around: (!around.is_empty()).then(|| figures(around)).map(|(average, _, uniformity)| [average, uniformity]),
        target: t.target,
        corners: corners(t, 0.0),
        height: t.height,
        points: on.len(),
    }
}

#[cfg(test)]
mod tests;

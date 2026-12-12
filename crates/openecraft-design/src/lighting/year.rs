//! The daylight of a room over a year of weather ([`super::weather`]): how often its
//! working plane has the light its use asks for without a luminaire (the daylight
//! autonomy), how often it is too dark or too bright, and how many hours the sun
//! shines on each place.
//!
//! The room is not calculated 8760 times. The sky is cut into 145 patches
//! ([`super::dome`]), and the room is calculated once under each: what one patch gives
//! every point of the working plane, straight through the windows ([`Basis::seen`],
//! with the sky cut finer than the patches) and by way of the ground, of what stands
//! outside, of the blinds and of the surfaces of the room ([`Basis::rest`]). The light
//! of an hour is then a sum: each patch as bright as the sky of that hour is there
//! ([`super::perez`]), and the sun. The sun is looked for from every point as at a
//! moment ([`super::sun::shines`]), so a patch of sunlight has its edge; what the room
//! and the ground send on of it is taken as that of the patch of the sky the sun stands
//! in, as bright as the sun spread over it, less what the glass takes of the sun at the
//! angle it meets the windows ([`daylight::glass_for_sun`]).
//!
//! Blinds: a room is calculated with its windows bare and with its blinds as they are
//! set. Either the blinds stay so all year, or they are lowered in the hours in which
//! the sun shines on the working plane ([`super::weather::SUNSHINE`]) and raised in the
//! others (`RoomLighting::blinds_fixed`).
//!
//! Glare from the windows: the eyes of the seats ([`super::glare::seats`]) are
//! calculated under the patches as the points of the working plane are, each way they
//! look, and the glare of each hour is the simplified daylight glare probability from
//! the light at the eyes, or with the sun as a glare source where it is seen
//! ([`super::window_glare::of_hour`]).
//!
//! The work comes in steps ([`Run`]): one for each patch of the sky, so that it shows
//! how far it is and can be stopped, also where no second thread does it.

use super::daylight::{self, Sky};
use super::dome::{self, PATCHES};
use super::grid::{self, Grid};
use super::indirect::Radiosity;
use super::perez::Perez;
use super::result::{self, Calculation, ROUNDS};
use super::scene::{self, Kind, Scene};
use super::sun::{self, Place};
use super::visibility::V3;
use super::weather::{self, Hour, HOURS, SUNSHINE};
use super::window_glare::{self, GlareYear, SeatShare, PERCEPTIBLE};
use crate::model::Project;
use std::f64::consts::PI;

/// Below this illuminance the daylight is of little use, lx.
pub const DARK: f64 = 100.0;
/// Above this illuminance the daylight is more than is wanted, lx: glare and heat.
pub const BRIGHT: f64 = 3000.0;

/// When a room is in use.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct Times {
    /// From this hour of the day to before that one.
    pub from: u8,
    pub to: u8,
    /// On so many days of seven.
    pub days: u8,
}

impl Times {
    /// The room is in use in hour `hour` (from 0) of day `day` of the year (from 1).
    /// The year begins with the first of the days of a week the room is used on.
    pub fn holds(self, day: u32, hour: usize) -> bool {
        (day - 1) % 7 < u32::from(self.days) && (usize::from(self.from)..usize::from(self.to)).contains(&hour)
    }

    /// The hours of a year the room is in use.
    pub fn hours(self) -> u32 {
        (0..HOURS).filter(|h| self.holds((h / 24) as u32 + 1, h % 24)).count() as u32
    }
}

/// When the rooms of a use are in use: workplaces on five days from 8 to 18 o'clock,
/// what is open longer or every day by its key, the rooms of dwellings every day.
pub fn times(usage: &str) -> Times {
    let (from, to, days) = match usage {
        "classroom" => (8, 16, 5),
        "workshop_rough" | "workshop" | "workshop_fine" => (6, 16, 5),
        "commercial_kitchen" => (8, 20, 7),
        "sales" => (9, 20, 6),
        "parking" => (6, 22, 7),
        "living" | "kitchen" | "bathroom" | "bedroom" | "hallway" => (8, 18, 7),
        _ => (8, 18, 5),
    };
    Times { from, to, days }
}

/// What the year of a room is calculated from beside the room itself.
#[derive(Clone, Debug, PartialEq)]
pub struct Input {
    /// Where the weather is of.
    pub place: Place,
    /// The hours of the year.
    pub hours: Vec<Hour>,
    /// East, north and up in the axes of the room.
    pub axes: [V3; 3],
    /// The illuminance the room asks for, lx.
    pub target: f64,
    pub times: Times,
    /// The blinds stay as they are set all year.
    pub fixed: bool,
}

/// The sky of an hour as the year is summed up from it.
#[derive(Clone, Debug, PartialEq)]
pub struct Light {
    /// How bright each patch of the sky is on average, as [`Sky::radiance`]: together
    /// they give a plane under them the light of the sky of that hour.
    pub patches: Vec<f64>,
    /// The direction towards the sun in the axes of the room, and its illuminance on a
    /// plane that faces it, lx.
    pub sun: V3,
    pub beam: f64,
    /// The patch the sun stands in, and how bright that patch is with the sun spread
    /// over it.
    pub patch: usize,
    pub spread: f64,
}

/// The sky and the sun of hour `h` of the year; `None`: the sun is down.
pub fn light(input: &Input, h: usize) -> Option<Light> {
    let hour = input.hours.get(h)?;
    let towards = weather::sun_at(&input.place, h).direction();
    let sun = [0, 1, 2].map(|k| towards[0] * input.axes[0][k] + towards[1] * input.axes[1][k] + towards[2] * input.axes[2][k]);
    let sky = Perez::new(sun, weather::day_and_hour(h).0, f64::from(hour.direct), f64::from(hour.diffuse), f64::from(hour.dew))?;
    let mut patches: Vec<f64> = (0..PATCHES).map(|k| dome::places(k).iter().map(|d| sky.radiance(*d)).sum::<f64>() / 4.0).collect();
    let sum: f64 = patches.iter().enumerate().map(|(k, r)| r * dome::share(k)).sum();
    if sum <= 0.0 {
        return None;
    }
    patches.iter_mut().for_each(|r| *r *= sky.diffuse / sum);
    let patch = dome::patch(sun);
    Some(Light { patches, sun, beam: sky.beam, patch, spread: PI * sky.beam / dome::solid_angle(patch) })
}

/// What the patches of the sky give the points of the working plane of a room and the
/// eyes of its seats ([`Eyes`]), for each point (in the order of [`Grid::points`], then
/// the eyes) and each patch as bright as [`Sky::Patch`], lx.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Basis {
    /// Straight through the windows.
    pub seen: Vec<Vec<f32>>,
    /// By way of the ground, of what stands outside, of the blinds and of the room.
    pub rest: Vec<Vec<f32>>,
    /// For each patch, the share of the light it sends into the room that comes
    /// straight from it ([`daylight::first_light_in`]).
    pub straight: Vec<f32>,
}

impl Basis {
    /// The illuminance at point `i` under the sky and the sun of an hour, lx; the sun
    /// gives the point the share `sun` of its light straight, and the glass lets the
    /// share `glass` of what it would of an even light into the room, for the surfaces
    /// to send on.
    pub fn at(&self, i: usize, light: &Light, sun: f64, glass: f64) -> f64 {
        let (seen, rest) = (&self.seen[i], &self.rest[i]);
        let of_sky: f64 = light.patches.iter().zip(seen.iter().zip(rest)).map(|(r, (s, o))| r * f64::from(s + o)).sum();
        // The ground sends its part of the sun through the glass as any light.
        let passes = 1.0 - f64::from(self.straight[light.patch]) * (1.0 - glass);
        of_sky + light.spread * passes * f64::from(rest[light.patch]) + light.beam * sun
    }
}

/// The sun of an hour in a room.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Sunlight {
    /// For each point of the working plane and each eye, the share of the light of the
    /// sun (on a plane that faces it) that reaches it straight.
    pub at: Vec<f64>,
    /// For each eye, the share of the light of the sun that reaches it straight through
    /// the windows: the sun is seen ([`window_glare::sun_at_eye`]).
    pub seen: Vec<f64>,
    /// What the glass lets through of the sun at its angle ([`daylight::glass_for_sun`]).
    pub glass: f64,
}

/// The hours of a year counted at the points of a working plane.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Sums {
    /// For each point, the hours of use in which it has the light asked for.
    pub reached: Vec<u32>,
    /// For each point, the hours of the year in which the sun shines on it through the
    /// bare windows.
    pub sun: Vec<u32>,
    /// Hours of use at the points, summed over them: too dark, of use, too bright.
    pub bands: [u64; 3],
    /// The hours of use.
    pub used: u32,
    /// The hours of use with the blinds as they are set.
    pub lowered: u32,
    /// The illuminance on average over the points in each hour of the year, lx.
    pub table: Vec<f32>,
    /// For each seat, the hours of use with glare from the windows above
    /// [`PERCEPTIBLE`].
    pub glare: Vec<u32>,
}

/// The eyes of the seats of a room, each way they look: where they are, the normal of
/// the eyes and a direction to the side, and the seat they belong to.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Eyes {
    pub views: Vec<(V3, V3, V3)>,
    pub seat: Vec<usize>,
    pub seats: usize,
}

impl Eyes {
    /// The eyes of `seats`.
    pub fn of(seats: &[super::glare::Seat]) -> Eyes {
        let mut eyes = Eyes { seats: seats.len(), ..Eyes::default() };
        for (k, s) in seats.iter().enumerate() {
            for (n, side) in window_glare::views(s) {
                eyes.views.push((s.at, n, side));
                eyes.seat.push(k);
            }
        }
        eyes
    }
}

/// The hours of one day.
struct Day {
    reached: Vec<u16>,
    sun: Vec<u16>,
    bands: [u32; 3],
    used: u32,
    lowered: u32,
    mean: [f32; 24],
    glare: Vec<u16>,
}

/// Sums up the year at `points` points of the working plane and at `eyes` from what the
/// patches of the sky give them: `bases` of the room with its windows bare and, if it
/// has blinds, with them as they are set. `sun(state, towards)` gives the light of a sun
/// towards `towards` (in the axes of the room) in the room with its windows bare (0) or
/// with the blinds (1). `None` once cancelled.
pub fn sums(input: &Input, bases: &[Basis], points: usize, eyes: &Eyes, sun: &(dyn Fn(usize, V3) -> Sunlight + Sync), cancelled: &(dyn Fn() -> bool + Sync)) -> Option<Sums> {
    let days: Vec<u32> = (1..=(HOURS / 24) as u32).collect();
    let all = points + eyes.views.len();
    let of_days = crate::parallel::par_map(&days, |&day| {
        let mut out = Day { reached: vec![0; points], sun: vec![0; points], bands: [0; 3], used: 0, lowered: 0, mean: [0.0; 24], glare: vec![0; eyes.seats] };
        for hour in 0..24 {
            if cancelled() {
                break;
            }
            let h = (day as usize - 1) * 24 + hour;
            let used = input.times.holds(day, hour);
            out.used += u32::from(used);
            let Some(light) = light(input, h) else {
                out.bands[0] += if used { points as u32 } else { 0 };
                out.lowered += u32::from(used && bases.len() > 1 && input.fixed);
                continue;
            };
            let dark = || Sunlight { at: vec![0.0; all], seen: vec![0.0; eyes.views.len()], glass: 1.0 };
            let bare = if light.beam > 0.0 { sun(0, light.sun) } else { dark() };
            let shining = light.beam > 0.0 && input.hours[h].direct >= SUNSHINE;
            // The blinds: as they are set, or lowered against the sun on the working plane.
            let state = usize::from(bases.len() > 1 && (input.fixed || (shining && bare.at[..points].iter().any(|s| *s > 0.0))));
            let behind = if state == 1 && light.beam > 0.0 { sun(1, light.sun) } else { dark() };
            let shines = if state == 1 { &behind } else { &bare };
            let mut sum = 0.0;
            for i in 0..points {
                let lux = bases[state].at(i, &light, shines.at[i], shines.glass);
                sum += lux;
                out.sun[i] += u16::from(shining && bare.at[i] > 0.0);
                if used {
                    out.reached[i] += u16::from(lux >= input.target);
                    out.bands[if lux < DARK { 0 } else if lux <= BRIGHT { 1 } else { 2 }] += 1;
                }
            }
            out.mean[hour] = if points > 0 { (sum / points as f64) as f32 } else { 0.0 };
            out.lowered += u32::from(used && state == 1);
            if used {
                let mut worst = vec![0.0f64; eyes.seats];
                for (v, view) in eyes.views.iter().enumerate() {
                    let lux = bases[state].at(points + v, &light, shines.at[points + v], shines.glass);
                    let sun = window_glare::sun_source(light.sun, (view.1, view.2), light.beam * shines.seen[v]);
                    let seat = eyes.seat[v];
                    worst[seat] = worst[seat].max(window_glare::of_hour(lux, sun));
                }
                out.glare.iter_mut().zip(worst).for_each(|(n, dgp)| *n += u16::from(dgp > PERCEPTIBLE));
            }
        }
        out
    });
    if cancelled() {
        return None;
    }
    let mut all = Sums { reached: vec![0; points], sun: vec![0; points], table: Vec::with_capacity(HOURS), glare: vec![0; eyes.seats], ..Sums::default() };
    for day in of_days {
        all.glare.iter_mut().zip(&day.glare).for_each(|(sum, n)| *sum += u32::from(*n));
        all.reached.iter_mut().zip(&day.reached).for_each(|(sum, n)| *sum += u32::from(*n));
        all.sun.iter_mut().zip(&day.sun).for_each(|(sum, n)| *sum += u32::from(*n));
        (0..3).for_each(|k| all.bands[k] += u64::from(day.bands[k]));
        all.used += day.used;
        all.lowered += day.lowered;
        all.table.extend(day.mean);
    }
    Some(all)
}

/// The daylight of a room over a year.
#[derive(Clone, Debug, PartialEq)]
pub struct Year {
    /// The illuminance the room asks for, lx.
    pub target: f64,
    pub times: Times,
    /// The hours of a year the room is in use.
    pub used: u32,
    /// The daylight autonomy on average over the working plane, percent of the hours
    /// of use: daylight alone gives the light asked for.
    pub autonomy: f64,
    /// The share of the working plane with a daylight autonomy of at least half the
    /// hours of use, 0 to 1.
    pub half: f64,
    /// The shares of the hours of use in which the working plane is too dark (below
    /// [`DARK`]), lit of use and too bright (above [`BRIGHT`]), over all its points.
    pub bands: [f64; 3],
    /// The hours of a year the sun shines on the working plane through the bare
    /// windows: on average over its points and at the point with the most.
    pub sun: [f64; 2],
    /// The hours of use with the blinds as they are set; `None`: the room has no blinds.
    pub lowered: Option<u32>,
    /// The illuminance on average over the working plane in each hour of the year, lx.
    pub table: Vec<f32>,
    /// The maps: the daylight autonomy of each point, percent, and its hours of sun.
    pub maps: [Calculation; 2],
    /// The glare from the windows at the seats.
    pub glare: GlareYear,
}

impl Year {
    /// The illuminance on average over the working plane in hour `hour` (from 0) of
    /// day `day` (from 1), lx.
    pub fn at(&self, day: u32, hour: usize) -> f32 {
        self.table.get((day as usize - 1) * 24 + hour).copied().unwrap_or(0.0)
    }

    /// The illuminance on average over the working plane in the hours of use of each
    /// month, lx.
    pub fn months(&self) -> [f64; 12] {
        let (mut out, mut day) = ([0.0; 12], 1);
        for (month, days) in sun::DAYS.into_iter().enumerate() {
            let hours: Vec<f64> = (day..day + u32::from(days)).flat_map(|d| (0..24).map(move |h| (d, h))).filter(|(d, h)| self.times.holds(*d, *h)).map(|(d, h)| f64::from(self.at(d, h))).collect();
            out[month] = if hours.is_empty() { 0.0 } else { hours.iter().sum::<f64>() / hours.len() as f64 };
            day += u32::from(days);
        }
        out
    }

    /// The largest value of the table, lx.
    pub fn most(&self) -> f32 {
        self.table.iter().copied().fold(0.0, f32::max)
    }
}

/// The calculation of the year of a room, step by step.
#[derive(Clone, Debug)]
pub struct Run {
    input: Input,
    /// The room with its windows bare and, if it has blinds, with them as they are set.
    scenes: Vec<Scene>,
    grid: Grid,
    /// The seats and their eyes.
    seats: (Vec<super::glare::Seat>, bool),
    eyes: Eyes,
    /// The points of the working plane, then the eyes: where they are and their normals.
    places: Vec<(V3, V3)>,
    room: Radiosity,
    /// What each point of the working plane gets of what each patch of the room sends on.
    gather: Vec<Box<[f32]>>,
    bases: Vec<Basis>,
    done: usize,
    year: Option<Year>,
}

impl Run {
    /// The year of room `ri`; `None`: it is no room, or the plot has no year of weather.
    pub fn new(prj: &Project, ri: usize) -> Option<Run> {
        let w = prj.layout.weather.as_ref()?;
        let e = prj.layout.enclosures.get(ri)?;
        let (bare, set) = (scene::year(prj, ri, false)?, scene::year(prj, ri, true)?);
        let scenes = if set.windows.iter().any(|w| w.screen.is_some()) { vec![bare, set] } else { vec![bare] };
        let axes = [sun::in_room(prj, ri, [1.0, 0.0, 0.0])?, sun::in_room(prj, ri, [0.0, 1.0, 0.0])?, sun::in_room(prj, ri, [0.0, 0.0, 1.0])?];
        let target = super::target(&e.lighting).map_or(f64::from(daylight::LEVEL), |t| f64::from(t.lux));
        Some(Run::of(scenes, Input { place: weather::place(w), hours: weather::hours(w)?, axes, target, times: times(&e.lighting.usage), fixed: e.lighting.blinds_fixed }))
    }

    /// The year of a room from its scenes – with its windows bare and, if it has
    /// blinds, with them as they are set – and what else it is calculated from.
    pub fn of(scenes: Vec<Scene>, input: Input) -> Run {
        let (grid, room) = (grid::grid(&scenes[0]), Radiosity::unlit(&scenes[0]));
        let seats = super::glare::seats(&scenes[0]);
        let eyes = Eyes::of(&seats.0);
        let plane = scenes[0].plane;
        let mut places: Vec<(V3, V3)> = grid.points().into_iter().map(|i| grid.point(i)).map(|q| ([q[0], q[1], plane], [0.0, 0.0, 1.0])).collect();
        places.extend(eyes.views.iter().map(|v| (v.0, v.1)));
        Run { input, scenes, grid, seats, eyes, places, room, gather: Vec::new(), bases: Vec::new(), done: 0, year: None }
    }

    /// A number that changes with all the year is calculated from: the room by day,
    /// its blinds, the weather, the hours of use and the light asked for.
    pub fn key(&self) -> u64 {
        use std::hash::{Hash, Hasher};
        let mut h = std::collections::hash_map::DefaultHasher::new();
        self.scenes.iter().for_each(|s| s.key().hash(&mut h));
        let i = &self.input;
        [i.place.latitude, i.place.longitude, i.place.zone, i.target].into_iter().chain(i.axes.into_iter().flatten()).for_each(|v| v.to_bits().hash(&mut h));
        i.hours.iter().for_each(|hour| [hour.direct, hour.diffuse, hour.dew].map(f32::to_bits).hash(&mut h));
        (i.times, i.fixed).hash(&mut h);
        h.finish()
    }

    /// How many steps the calculation has, and how many of them are done.
    pub fn steps(&self) -> usize {
        self.scenes.len() * PATCHES + 2
    }

    pub fn done(&self) -> usize {
        self.done
    }

    /// The calculation has come to its end: [`Run::year`] gives its result.
    pub fn finished(&self) -> bool {
        self.year.is_some()
    }

    /// Does the next step. `false` once `cancelled` says so; it is asked many times
    /// in a step.
    pub fn advance(&mut self, cancelled: &(dyn Fn() -> bool + Sync)) -> bool {
        let (points, all) = (self.grid.points().len(), self.places.len());
        if self.done == 0 {
            // What the room is to itself, whatever shines: once for all patches of the
            // sky. A room without a window to the outside stays dark without it.
            if self.scenes[0].windows.iter().any(|w| w.open && w.passes > 0.0) {
                if !self.room.connect(&self.scenes[0], cancelled) {
                    return false;
                }
                self.gather = self.room.gather_at(&self.scenes[0], &self.places, cancelled);
            }
            self.bases = self.scenes.iter().map(|s| Basis { seen: daylight::sky_seen_at(s, &self.places), rest: vec![vec![0.0; PATCHES]; all], straight: vec![0.0; PATCHES] }).collect();
        } else if self.done <= self.scenes.len() * PATCHES {
            let (state, patch) = ((self.done - 1) / PATCHES, (self.done - 1) % PATCHES);
            let sky = Sky::Patch(patch as u8);
            self.scenes[state].sky = Some(sky);
            let scene = &self.scenes[state];
            // The outside of the room under this patch, once for both.
            let mut around = super::outside::Outside::new(scene, sky);
            let direct = daylight::beside_the_sky_at(&mut around, &self.places);
            around.dark_sky = false;
            let (first, straight) = daylight::first_light_in(&around, &self.room.patches);
            self.room.relight(first);
            // What is left after the second round goes to all surfaces alike.
            if !self.room.shoot(ROUNDS[1], cancelled) {
                return false;
            }
            let reflected = self.room.gathered(&self.gather);
            self.bases[state].straight[patch] = straight as f32;
            for (i, (d, r)) in direct.iter().zip(&reflected).enumerate() {
                self.bases[state].rest[i][patch] = ((d + r) * scene.maintenance) as f32;
            }
        } else if self.year.is_none() {
            let sun = |state: usize, towards: V3| self.sunlight(&self.scenes[state.min(self.scenes.len() - 1)], towards);
            let Some(sums) = sums(&self.input, &self.bases, points, &self.eyes, &sun, cancelled) else { return false };
            self.year = Some(self.sum_up(&sums));
        }
        if cancelled() {
            return false;
        }
        self.done += 1;
        true
    }

    /// The illuminance at the points of the working plane (in the order of
    /// [`Grid::points`]) in hour `h` of the year, lx, with the windows bare (`state` 0)
    /// or with the blinds as they are set (1); `None`: the sun is down, or the patches
    /// of the sky are not all calculated yet.
    pub fn at_hour(&self, h: usize, state: usize) -> Option<Vec<f64>> {
        let (light, scene, basis) = (light(&self.input, h)?, self.scenes.get(state)?, self.bases.get(state)?);
        if self.done <= self.scenes.len() * PATCHES {
            return None;
        }
        let shines = if light.beam > 0.0 { self.sunlight(scene, light.sun) } else { Sunlight { at: vec![0.0; basis.rest.len()], seen: Vec::new(), glass: 1.0 } };
        Some((0..self.grid.points().len()).map(|n| basis.at(n, &light, shines.at[n], shines.glass)).collect())
    }

    /// The light of a sun towards `towards` at the points of the working plane of `scene`
    /// and at the eyes of its seats.
    fn sunlight(&self, scene: &Scene, towards: V3) -> Sunlight {
        let sides = [[self.grid.step[0], 0.0, 0.0], [0.0, self.grid.step[1], 0.0]];
        let at = |i: usize| {
            let q = self.grid.point(i);
            scene.windows.iter().map(|w| daylight::sun_share(scene, towards, w, ([q[0], q[1], scene.plane], [0.0, 0.0, 1.0]), sides, daylight::SUN_PLACES)).sum::<f64>()
        };
        let mut out: Vec<f64> = self.grid.points().into_iter().map(at).collect();
        let seen: Vec<f64> = self.eyes.views.iter().map(|v| window_glare::sun_at_eye(scene, towards, v.0, v.1)).collect();
        out.extend(self.eyes.views.iter().zip(&seen).map(|(v, s)| s * super::indirect::dot(v.1, towards).max(0.0)));
        Sunlight { at: out, seen, glass: daylight::glass_for_sun(scene, towards) }
    }

    /// The result, once the calculation has come to its end.
    pub fn year(self) -> Option<Year> {
        self.year
    }

    fn sum_up(&self, sums: &Sums) -> Year {
        let points = sums.reached.len().max(1) as f64;
        let used = f64::from(sums.used.max(1));
        let autonomy: Vec<f64> = sums.reached.iter().map(|n| 100.0 * f64::from(*n) / used).collect();
        let hours: Vec<f64> = sums.sun.iter().map(|n| f64::from(*n)).collect();
        let all = sums.bands.iter().sum::<u64>().max(1) as f64;
        // The surfaces of the room carry no value of the year.
        let surfaces = || self.room.lit(0.0);
        let shown = self.scenes.last().expect("a room has a scene");
        Year {
            target: self.input.target,
            times: self.input.times,
            used: sums.used,
            autonomy: autonomy.iter().sum::<f64>() / points,
            half: autonomy.iter().filter(|a| **a >= 50.0).count() as f64 / points,
            bands: sums.bands.map(|n| n as f64 / all),
            sun: [hours.iter().sum::<f64>() / points, hours.iter().copied().fold(0.0, f64::max)],
            lowered: (self.scenes.len() > 1).then_some(sums.lowered),
            table: sums.table.clone(),
            maps: [result::map(shown, &self.grid, &autonomy, Kind::Autonomy, surfaces()), result::map(shown, &self.grid, &hours, Kind::SunHours, surfaces())],
            glare: GlareYear {
                seats: self.seats.0.iter().zip(&sums.glare).map(|(s, n)| SeatShare { id: s.id, name: s.name.clone(), at: s.at.map(|v| v as f32), share: f64::from(*n) / used }).collect(),
                assumed: self.seats.1,
            },
        }
    }
}

/// The year of room `ri`, step by step: `progress` hears after each step how many of
/// how many are done. `None`: it is no room, the plot has no year of weather, or
/// `cancelled` said so.
pub fn calculate_with(prj: &Project, ri: usize, cancelled: &(dyn Fn() -> bool + Sync), progress: &mut dyn FnMut(usize, usize)) -> Option<Year> {
    let mut run = Run::new(prj, ri)?;
    while !run.finished() {
        if !run.advance(cancelled) {
            return None;
        }
        progress(run.done(), run.steps());
    }
    run.year()
}

/// The daylight of room `ri` over the year of weather of the plot; `None`: it is no
/// room, or the plot has no year of weather.
pub fn calculate(prj: &Project, ri: usize) -> Option<Year> {
    calculate_with(prj, ri, &|| false, &mut |_, _| {})
}

#[cfg(test)]
mod tests;

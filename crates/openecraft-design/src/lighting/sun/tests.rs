use super::*;
use crate::lighting::daylight::{at_angle, direct, from_sky, sun_entering};
use crate::lighting::grid::Grid;
use crate::lighting::result;
use crate::lighting::scene::{self, Kind};
use crate::lighting::sky::Standard;
use crate::lighting::RoomLighting;
use crate::model::panel::{GeoReference, SitePlace};
use crate::panel::buildings as bld;
use crate::panel::{Face, Opening};

const BERLIN: Place = Place { latitude: 52.5, longitude: 13.4, zone: 1.0 };
const EQUATOR: Place = Place { latitude: 0.0, longitude: 0.0, zone: 0.0 };

/// The hour of the clocks at which the sun stands highest.
fn noon(place: &Place, day: u32) -> f64 {
    let [rise, set] = rise_and_set(place, day).unwrap();
    (rise + set) / 2.0
}

/// A room of 4 × 4 × 3 m with a window in the wall along x at z = 0, 1 m wide from x = 1
/// and from 1 m to 2 m above the floor, under the clear sky of day 80 with the sun
/// towards `sun`.
fn room(sun: V3, depth: f64) -> Scene {
    let mut s = Scene::new("R", vec![[0.0, 0.0], [4.0, 0.0], [4.0, 4.0], [0.0, 4.0]], 3.0, &RoomLighting::default());
    s.maintenance = 1.0;
    s.windows.push(Window { id: 1, corners: [[1.0, 0.0, 1.0], [2.0, 0.0, 1.0], [2.0, 0.0, 2.0], [1.0, 0.0, 2.0]], normal: [0.0, 1.0, 0.0], passes: 0.5, open: true, depth, screen: None });
    s.sky = Some(Sky::At(Standard::new(Weather::Clear, sun, 80)));
    s
}

/// Towards a sun that stands `height` degrees high straight before the window of [`room`].
fn before(height: f64) -> V3 {
    let (up, flat) = height.to_radians().sin_cos();
    [0.0, -flat, up]
}

/// The smallest and the largest x, z and height of a patch.
fn extent(patch: &[V3]) -> [[f64; 2]; 3] {
    [0, 1, 2].map(|k| [patch.iter().map(|c| c[k]).fold(f64::INFINITY, f64::min), patch.iter().map(|c| c[k]).fold(f64::NEG_INFINITY, f64::max)])
}

fn near(got: [[f64; 2]; 3], want: [[f64; 2]; 3]) -> bool {
    got.iter().flatten().zip(want.iter().flatten()).all(|(g, w)| (g - w).abs() < 1e-6)
}

/// A building with one room of 6 × 4 m and a window in its first wall, on a plot at the
/// place of [`BERLIN`] with north towards `north`.
fn house(north: f32) -> (Project, usize) {
    let mut prj = Project::default();
    let b = bld::add_building(&mut prj, "+B1").unwrap();
    let level = prj.layout.buildings[b].levels[0].id;
    let ri = bld::add_room(&mut prj, "+R1", Some(level)).unwrap();
    let e = &mut prj.layout.enclosures[ri];
    (e.width, e.depth) = (6000.0, 4000.0);
    e.site = Some(SitePlace { x: 0.0, z: 0.0, angle: 0.0 });
    panel::add_opening(&mut prj, ri, Opening::Window, Face::Wall(0), None, Some((2400.0, 1400.0)), None).unwrap();
    plot::set_reference(&mut prj, Some(GeoReference { north, latitude: Some(BERLIN.latitude), longitude: Some(BERLIN.longitude), ..GeoReference::default() })).unwrap();
    (prj, ri)
}

#[test]
fn the_days_of_a_year_are_counted_without_a_leap_day() {
    assert_eq!([day_of_year(1, 1), day_of_year(3, 21), day_of_year(6, 21), day_of_year(12, 31)], [Some(1), Some(80), Some(172), Some(365)]);
    assert_eq!([day_of_year(2, 29), day_of_year(0, 1), day_of_year(13, 1), day_of_year(4, 31), day_of_year(5, 0)], [None; 5]);
}

#[test]
fn the_sun_stands_overhead_at_noon_on_the_equator_at_an_equinox() {
    let at = position(&EQUATOR, 80, noon(&EQUATOR, 80));
    assert!(at.altitude > 89.4, "{at:?}");
    // It rises due east and sets due west, twelve hours and what the air adds apart.
    let [rise, set] = rise_and_set(&EQUATOR, 80).unwrap();
    let (east, west) = (position(&EQUATOR, 80, rise), position(&EQUATOR, 80, set));
    assert!((east.azimuth - 90.0).abs() < 0.6 && (west.azimuth - 270.0).abs() < 0.6, "{east:?} {west:?}");
    assert!((east.altitude + 0.833).abs() < 0.05 && (west.altitude + 0.833).abs() < 0.05, "{east:?} {west:?}");
    assert!(set - rise > 12.0 && set - rise < 12.2, "{}", set - rise);
}

#[test]
fn the_sun_is_as_high_at_the_solstices_as_the_latitude_says() {
    for (day, height) in [(172, 90.0 - 52.5 + 23.44), (355, 90.0 - 52.5 - 23.44)] {
        let at = position(&BERLIN, day, noon(&BERLIN, day));
        assert!((at.altitude - height).abs() < 0.2 && (at.azimuth - 180.0).abs() < 0.5, "{day}: {at:?} for {height}");
    }
    // Summer days are long and winter days short; in the far north the sun stays up or down.
    let hours = |place: &Place, day| rise_and_set(place, day).map(|[rise, set]| set - rise);
    assert!(hours(&BERLIN, 172).unwrap() > 16.5 && hours(&BERLIN, 355).unwrap() < 8.0);
    let north = Place { latitude: 78.0, longitude: 15.0, zone: 1.0 };
    assert!(hours(&north, 172).is_none() && hours(&north, 355).is_none() && hours(&north, 80).is_some());
    assert!(position(&north, 172, 0.0).altitude > 0.0 && position(&north, 355, 12.0).altitude < 0.0);
    // South of the equator the sun stands in the north at noon.
    let south = Place { latitude: -33.9, longitude: 18.4, zone: 2.0 };
    let at = position(&south, 355, noon(&south, 355));
    assert!(at.azimuth.min(360.0 - at.azimuth) < 0.5 && (at.altitude - (90.0 - 33.9 + 23.44)).abs() < 0.2, "{at:?}");
}

#[test]
fn the_clock_runs_before_and_behind_the_sun() {
    // In the middle of February a sundial is about 14 minutes late, at the start of
    // November about 16 minutes early.
    let of = |day: u32| equation_of_time(2.0 * PI / 365.0 * (f64::from(day) - 1.0));
    assert!((of(42) + 14.2).abs() < 0.4 && (of(307) - 16.4).abs() < 0.4, "{} {}", of(42), of(307));
    assert!((declination(2.0 * PI / 365.0 * 171.0).to_degrees() - 23.44).abs() < 0.05);
    // Noon by the sun comes four minutes later for each degree to the west, and an
    // hour later on clocks that are an hour ahead.
    let at = |longitude: f64, zone: f64| noon(&Place { latitude: 50.0, longitude, zone }, 100);
    assert!((at(0.0, 0.0) - at(15.0, 1.0)).abs() < 1e-9 && (at(14.0, 1.0) - at(15.0, 1.0) - 4.0 / 60.0).abs() < 1e-9 && (at(15.0, 2.0) - at(15.0, 1.0) - 1.0).abs() < 1e-9);
    assert_eq!([zone_of(13.4), zone_of(-74.0), zone_of(0.0), zone_of(139.7)], [1.0, -5.0, 0.0, 9.0]);
    // Before noon the sun stands in the east, after it in the west.
    assert!(position(&BERLIN, 80, 9.0).azimuth < 180.0 && position(&BERLIN, 80, 15.0).azimuth > 180.0);
    let towards = Position { altitude: 30.0, azimuth: 90.0 }.direction();
    assert!((towards[0] - 30f64.to_radians().cos()).abs() < 1e-12 && towards[1].abs() < 1e-12 && (towards[2] - 0.5).abs() < 1e-12);
}

#[test]
fn north_of_the_plot_turns_the_sun_in_the_room() {
    let (mut prj, ri) = house(0.0);
    let north = [0.0, 1.0, 0.0];
    let close = |a: V3, b: V3| (0..3).all(|k| (a[k] - b[k]).abs() < 1e-6);
    // North is towards the rear of the plant (-z), east towards +x.
    assert!(close(in_room(&prj, ri, north).unwrap(), [0.0, -1.0, 0.0]) && close(in_room(&prj, ri, [1.0, 0.0, 0.0]).unwrap(), [1.0, 0.0, 0.0]));
    assert!(close(in_room(&prj, ri, [0.0, 0.0, 1.0]).unwrap(), [0.0, 0.0, 1.0]));
    let turned = |prj: &mut Project, by: f32| {
        let r = GeoReference { north: by, ..prj.layout.plot.reference.clone().unwrap() };
        plot::set_reference(prj, Some(r)).unwrap();
    };
    turned(&mut prj, 90.0);
    assert!(close(in_room(&prj, ri, north).unwrap(), [-1.0, 0.0, 0.0]));
    // A room that is turned on the plot sees the sun turned back.
    turned(&mut prj, 0.0);
    prj.layout.enclosures[ri].site = Some(SitePlace { x: 0.0, z: 0.0, angle: 90.0 });
    let seen = in_room(&prj, ri, north).unwrap();
    assert!(seen[2].abs() < 1e-6 && seen[1].abs() < 1e-6 && (seen[0].abs() - 1.0).abs() < 1e-6, "{seen:?}");
    assert!(in_room(&prj, 99, north).is_none());
    // The patches of sunlight turn with it: the same sun lands elsewhere.
    turned(&mut prj, 0.0);
    prj.layout.enclosures[ri].site = Some(SitePlace { x: 0.0, z: 0.0, angle: 0.0 });
    let m = &mut prj.layout.daylight.moment;
    (m.month, m.day, m.hour) = (6, 21, 12.0);
    let south = scene::moment(&prj, ri).unwrap();
    turned(&mut prj, 180.0);
    let other = scene::moment(&prj, ri).unwrap();
    assert!(south.kind() == Kind::Moment && south.key() != other.key());
    assert!(patches(&south).is_empty() != patches(&other).is_empty(), "{} and {}", patches(&south).len(), patches(&other).len());
}

#[test]
fn a_patch_of_sunlight_lies_where_window_and_sun_put_it() {
    // The sun 45° high straight before the window: the patch is as far from the wall
    // as the window is high above the floor.
    let s = room(before(45.0), 0.0);
    let all = patches(&s);
    assert_eq!(all.len(), 1);
    assert!(near(extent(&all[0]), [[1.0, 2.0], [1.0, 2.0], [0.0, 0.0]]), "{:?}", all[0]);
    // A deep opening cuts the top of it off: its outer end shades the upper 0.3 m.
    let deep = patches(&room(before(45.0), 0.3));
    assert!(deep.len() == 1 && near(extent(&deep[0]), [[1.0, 2.0], [1.0, 1.7], [0.0, 0.0]]), "{deep:?}");
    // From the side the patch moves along the wall, and the reveal cuts its side.
    let aside = [-0.5, -0.5, 0.5f64.sqrt()];
    let moved = patches(&room(aside, 0.0));
    let (dx, dz) = (0.5 / 0.5f64.sqrt(), 0.5 / 0.5f64.sqrt());
    assert!(moved.len() == 1 && near(extent(&moved[0]), [[1.0 + dx, 2.0 + 2.0 * dx], [dz, 2.0 * dz], [0.0, 0.0]]), "{moved:?}");
    // A low sun reaches the wall opposite: 4 m further its light is 4·tan 10° lower.
    let drop = 4.0 * 10f64.to_radians().tan();
    let low = patches(&room(before(10.0), 0.0));
    assert!(low.len() == 1 && near(extent(&low[0]), [[1.0, 2.0], [4.0, 4.0], [1.0 - drop, 2.0 - drop]]), "{low:?}");
    // In between it lies on the floor and climbs the wall.
    let both = patches(&room(before(20.0), 0.0));
    assert!(both.len() == 2 && near(extent(&both[0]), [[1.0, 2.0], [1.0 / 20f64.to_radians().tan(), 4.0], [0.0, 0.0]]), "{both:?}");
    assert!(near(extent(&both[1]), [[1.0, 2.0], [4.0, 4.0], [0.0, 2.0 - 4.0 * 20f64.to_radians().tan()]]), "{both:?}");
    // No sun behind the wall, below the horizon, under clouds or at night.
    assert!(patches(&room([0.0, 0.6, 0.8], 0.0)).is_empty() && patches(&room([0.0, -0.8, -0.6], 0.0)).is_empty());
    let mut grey = room(before(45.0), 0.0);
    grey.sky = Some(Sky::At(Standard::new(Weather::Overcast, before(45.0), 80)));
    assert!(patches(&grey).is_empty());
    grey.sky = Some(Sky::Overcast);
    assert!(patches(&grey).is_empty() && of_scene(&grey).is_none());
    // A wall of the plot before the window takes the sun away.
    let mut shaded = room(before(45.0), 0.0);
    shaded.outside.push(crate::lighting::scene::Shade { corners: vec![[-5.0, -2.0, 0.0], [9.0, -2.0, 0.0], [9.0, -2.0, 9.0], [-5.0, -2.0, 9.0]], normal: [0.0, 1.0, 0.0], reflectance: 0.3 });
    assert!(patches(&shaded).is_empty());
}

#[test]
fn the_sun_gives_a_point_in_its_patch_what_the_glass_lets_through() {
    let towards = before(45.0);
    let s = room(towards, 0.0);
    let Some(Sky::At(sky)) = s.sky else { panic!() };
    let w = &s.windows[0];
    let through = 0.5 * at_angle(45f64.to_radians().cos());
    assert!((shines(&s, w, [1.5, 1.5, 0.0], towards) - through).abs() < 1e-12);
    // Beside the patch, behind the head of the window and above its light there is none.
    for p in [[0.9, 1.5, 0.0], [1.5, 2.1, 0.0], [1.5, 0.9, 0.0], [1.5, 1.5, 1.2]] {
        assert_eq!(shines(&s, w, p, towards), 0.0, "{p:?}");
    }
    assert!((shines(&s, w, [1.5, 1.0, 0.75], towards) - through).abs() < 1e-12);
    // A cabinet in the way takes it.
    let mut blocked = s.clone();
    blocked.solids.push(crate::lighting::scene::Solid { origin: [1.0, 0.4], axes: [[1.0, 0.0], [0.0, 1.0]], size: [1.0, 0.3], low: 0.0, high: 2.5, reflectance: 0.5 });
    assert_eq!(shines(&blocked, w, [1.5, 1.5, 0.0], towards), 0.0);
    // On the grid: a point whose whole cell lies in the patch has the sun and the sky,
    // one far from it the sky alone.
    let grid = Grid { origin: [1.5, 0.25], step: [0.25, 0.25], nx: 1, nz: 12, inside: vec![true; 12] };
    let mut on_floor = s.clone();
    on_floor.plane = 0.0;
    let lit = direct(&on_floor, Sky::At(sky), &grid);
    let from_the_sky = |z: f64| from_sky(&on_floor, Sky::At(sky), [1.5, z, 0.0], [0.0, 0.0, 1.0]);
    let sun = sky.beam * towards[2] * through;
    assert!(sky.beam > 50_000.0 && sun > 10_000.0, "{}", sky.beam);
    assert!((lit[5] - from_the_sky(1.5) - sun).abs() < 1e-6 * sun, "{} for {}", lit[5], from_the_sky(1.5) + sun);
    assert!((lit[10] - from_the_sky(2.75)).abs() < 1e-9 && lit[10] > 0.0);
    // A cell across the edge of the patch has a part of it.
    assert!(lit[3] > from_the_sky(1.0) + 0.2 * sun && lit[3] < from_the_sky(1.0) + 0.8 * sun, "{}", (lit[3] - from_the_sky(1.0)) / sun);
    // What comes in is the beam on the opening times its area.
    let entering = sun_entering(&s, Sky::At(sky), w);
    assert!((entering - sky.beam * 45f64.to_radians().cos() * through).abs() < 1e-6 * entering, "{entering}");
    // The room gets it: the floor is lit by the sun, the ceiling by what the floor sends back.
    let c = result::calculate(&s);
    assert!(c.kind == Kind::Moment && c.sunlit.len() == 1 && c.surfaces[2] > c.surfaces[0] && c.surfaces[0] > 0.0, "{:?}", c.surfaces);
    // What lands on the floor at first is all of the sun and some of the sky.
    let floor: Vec<_> = crate::lighting::indirect::patches(&s).into_iter().filter(|p| p.surface == crate::lighting::indirect::Surface::Floor).collect();
    let landed: f64 = crate::lighting::daylight::first_light(&s, Sky::At(sky), &floor).iter().zip(&floor).map(|(e, p)| e * p.area).sum();
    assert!(landed > entering && landed < 1.5 * entering, "{landed} of {entering}");
}

#[test]
fn glass_lets_less_through_the_flatter_the_light_comes() {
    assert!((at_angle(1.0) - 1.0).abs() < 1e-12 && at_angle(0.0).abs() < 1e-12);
    let shares: Vec<f64> = [0.0f64, 30.0, 45.0, 60.0, 70.0, 80.0, 85.0].iter().map(|a| at_angle(a.to_radians().cos())).collect();
    assert!(shares.windows(2).all(|p| p[1] < p[0]), "{shares:?}");
    // Up to 45° next to nothing is lost, at 60° a tenth, at 80° more than half.
    assert!(shares[2] > 0.98 && (shares[3] - 0.91).abs() < 0.03 && shares[5] < 0.6 && shares[5] > 0.4, "{shares:?}");
}

#[test]
fn a_room_has_sun_while_it_shines_through_a_window() {
    let (mut prj, ri) = house(0.0);
    let w = &scene::daylight(&prj, ri).unwrap().windows[0];
    // The side the window looks to: against its direction into the room.
    let south = in_room(&prj, ri, [0.0, -1.0, 0.0]).unwrap();
    let looks_south = dot(w.normal, south) < 0.0;
    let (first, turned) = (hours(&prj, ri, 3, 21).unwrap(), {
        let r = GeoReference { north: 180.0, ..prj.layout.plot.reference.clone().unwrap() };
        plot::set_reference(&mut prj, Some(r)).unwrap();
        hours(&prj, ri, 3, 21).unwrap()
    });
    let (to_south, to_north) = if looks_south { (first, turned) } else { (turned, first) };
    assert!(to_south > 5.0 && to_south < 12.0 && to_north == 0.0, "{to_south} h and {to_north} h");
    // In summer the sun gets round to the north side in the morning and the evening.
    let (summer, winter) = (hours(&prj, ri, 6, 21).unwrap(), hours(&prj, ri, 12, 21).unwrap());
    if looks_south {
        assert!(summer > 2.0 && winter == 0.0, "{summer} h and {winter} h");
    } else {
        assert!(summer > 5.0 && winter > 4.0 && winter < 8.0, "{summer} h and {winter} h");
    }
    assert!(hours(&prj, ri, 2, 30).is_none() && hours(&prj, 99, 3, 21).is_none());
    plot::set_reference(&mut prj, None).unwrap();
    assert!(hours(&prj, ri, 3, 21).is_none() && scene::moment(&prj, ri).is_none() && crate::lighting::daylight::calculate_at_moment(&prj, ri).is_none());
}

#[test]
fn a_moment_is_set_checked_and_needs_a_place() {
    let (mut prj, ri) = house(0.0);
    assert!(prj.layout.daylight.moment.is_default() && problems(&prj).is_empty());
    assert_eq!(place(&prj), Some(BERLIN));
    set_moment(&mut prj, Some([6, 21]), Some(15.5), Some(Some(2.0)), Some(Weather::PartlyCloudy)).unwrap();
    assert_eq!(prj.layout.daylight.moment, Moment { month: 6, day: 21, hour: 15.5, zone: Some(2.0), sky: Weather::PartlyCloudy });
    assert_eq!(place(&prj).unwrap().zone, 2.0);
    // On summer time the sun stands where it stood an hour earlier on the clock.
    let summer = of_moment(&prj).unwrap();
    set_moment(&mut prj, None, Some(14.5), Some(None), None).unwrap();
    let standard = of_moment(&prj).unwrap();
    assert!((summer.altitude - standard.altitude).abs() < 0.02 && (summer.azimuth - standard.azimuth).abs() < 0.02 && prj.layout.daylight.moment.zone.is_none());
    for (date, hour, zone) in [(Some([2, 30]), None, None), (Some([0, 1]), None, None), (None, Some(24.5), None), (None, Some(-1.0), None), (None, Some(f32::NAN), None), (None, None, Some(Some(15.0)))] {
        assert!(set_moment(&mut prj, date, hour, zone, None).is_err(), "{date:?} {hour:?} {zone:?}");
    }
    assert_eq!(prj.layout.daylight.moment, Moment { month: 6, day: 21, hour: 14.5, zone: None, sky: Weather::PartlyCloudy });
    // The moment is kept in the file, the usual one is not written.
    let json = serde_json::to_string(&prj.layout.daylight).unwrap();
    assert!(json.contains("\"partly_cloudy\"") && serde_json::from_str::<crate::model::lighting::Daylight>(&json).unwrap() == prj.layout.daylight, "{json}");
    assert!(!serde_json::to_string(&crate::model::lighting::Daylight::default()).unwrap().contains("moment"));
    // The scene of the moment is lux; without a place there is none, and a check says so.
    let c = crate::lighting::daylight::calculate_at_moment(&prj, ri).unwrap();
    assert!(c.kind == Kind::Moment && c.kind.unit() == "lx" && c.average > 100.0 && c.glare.is_none(), "{}", c.average);
    assert!(scene::of_kind(&prj, ri, Kind::Moment).is_some());
    plot::set_reference(&mut prj, Some(GeoReference::default())).unwrap();
    let found = problems(&prj);
    assert!(found.len() == 1 && found[0].message().contains("latitude") && of_moment(&prj).is_none() && scene::of_kind(&prj, ri, Kind::Moment).is_none(), "{found:?}");
    assert_eq!(crate::lighting::daylight::problems(&prj).len(), 1);
    prj.layout.daylight.moment = Moment::default();
    assert!(problems(&prj).is_empty());
}

#[test]
fn a_point_under_an_open_roof_has_the_light_of_sun_and_sky() {
    // A hall whose whole roof is open, without glass: all of the sky but its rim.
    let towards = [0.3, -0.4, 0.75f64.sqrt()];
    let mut hall = Scene::new("H", vec![[0.0, 0.0], [60.0, 0.0], [60.0, 60.0], [0.0, 60.0]], 3.0, &RoomLighting::default());
    hall.windows.push(Window { id: 2, corners: [[0.0, 0.0, 3.0], [60.0, 0.0, 3.0], [60.0, 60.0, 3.0], [0.0, 60.0, 3.0]], normal: [0.0, 0.0, -1.0], passes: 1.0, open: true, depth: 0.0, screen: None });
    let grid = Grid { origin: [30.0, 30.0], step: [0.5, 0.5], nx: 1, nz: 1, inside: vec![true] };
    for weather in [Weather::Clear, Weather::PartlyCloudy, Weather::Overcast] {
        let sky = Standard::new(weather, towards, 172);
        let got = direct(&hall, Sky::At(sky), &grid)[0];
        let want = sky.diffuse + sky.beam * towards[2] * at_angle(towards[2]);
        assert!((got - want).abs() < 0.015 * want && (sky.beam > 0.0) == (weather != Weather::Overcast), "{weather:?}: {got} for {want}");
    }
}

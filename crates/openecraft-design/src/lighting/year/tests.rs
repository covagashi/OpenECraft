use super::*;
use crate::lighting::blind::Screen;
use crate::lighting::perez;
use crate::lighting::outside::Outside;
use crate::lighting::scene::{Eye, Window};
use crate::lighting::RoomLighting;
use crate::model::lighting::{Blind, BlindKind};
use crate::panel::buildings as bld;

const AXES: [V3; 3] = [[1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, 1.0]];

/// A year without a file at 48° north, in use around the clock.
fn input(target: f64) -> Input {
    let year = weather::synthetic("Nowhere", 48.0, 11.0);
    Input { place: weather::place(&year), hours: weather::hours(&year).unwrap(), axes: AXES, target, times: Times { from: 0, to: 24, days: 7 }, fixed: false }
}

/// A room of 4 × 4 × 3 m with a window to the south (the wall along x at z = 0), 2 m
/// wide and from 1 m to 2.2 m above the floor, with the blind `blind`.
fn room(blind: Option<Blind>) -> Scene {
    let mut s = Scene::new("R", vec![[0.0, 0.0], [4.0, 0.0], [4.0, 4.0], [0.0, 4.0]], 3.0, &RoomLighting::default());
    s.maintenance = 1.0;
    s.sky = Some(Sky::Patch(0));
    s.windows = vec![Window { id: 1, corners: [[1.0, 0.0, 1.0], [3.0, 0.0, 1.0], [3.0, 0.0, 2.2], [1.0, 0.0, 2.2]], normal: [0.0, 1.0, 0.0], passes: 0.6, open: true, depth: 0.0, screen: blind.and_then(|b| Screen::of(&b)) }];
    s
}

/// The noon of the first day from `from` on with a sun of at least `direct` W/m², or,
/// with none asked for, of the first day without one.
fn noon(input: &Input, from: usize, direct: f32) -> usize {
    (from..365).map(|d| d * 24 + 12).find(|&h| if direct > 0.0 { input.hours[h].direct >= direct } else { input.hours[h].direct == 0.0 }).unwrap()
}

#[test]
fn the_hours_of_use_follow_the_use_of_a_room() {
    let office = times("office");
    assert_eq!((office, times(""), times("no such use")), (Times { from: 8, to: 18, days: 5 }, office, office));
    assert!(office.holds(1, 8) && office.holds(5, 17) && !office.holds(1, 7) && !office.holds(1, 18) && !office.holds(6, 12) && !office.holds(7, 12) && office.holds(8, 12));
    // 52 weeks of five days and the first day of the next, ten hours each.
    assert_eq!((office.hours(), times("living").hours(), times("sales").hours(), times("classroom").hours()), (2610, 3650, (52 * 6 + 1) * 11, 261 * 8));
    assert_eq!(Times { from: 0, to: 24, days: 7 }.hours() as usize, HOURS);
    // Every use of the table has hours.
    assert!(crate::lighting::USES.iter().all(|u| times(u.key).hours() >= 2000));
}

#[test]
fn the_sky_of_an_hour_is_summed_from_its_patches() {
    let input = input(300.0);
    for h in [noon(&input, 80, 600.0), noon(&input, 80, 0.0), noon(&input, 172, 700.0) - 4, noon(&input, 350, 200.0) + 2] {
        let l = light(&input, h).unwrap();
        let (hour, (day, _)) = (input.hours[h], weather::day_and_hour(h));
        let sky = Perez::new(l.sun, day, f64::from(hour.direct), f64::from(hour.diffuse), f64::from(hour.dew)).unwrap();
        // Together the patches give the plane under them the light of the sky.
        let sum: f64 = l.patches.iter().enumerate().map(|(k, r)| r * dome::share(k)).sum();
        assert!((sum - sky.diffuse).abs() < 1e-9 * sky.diffuse && l.patches.len() == PATCHES && l.patches.iter().all(|r| *r > 0.0), "{h}: {sum} of {}", sky.diffuse);
        // The sun stands where the place has it at the middle of the hour, in its patch;
        // spread over that it gives a plane that faces it what the sun gives.
        let towards = weather::sun_at(&input.place, h).direction();
        assert!(l.sun == towards && dome::patch(l.sun) == l.patch && l.beam == sky.beam);
        assert!((l.spread * dome::solid_angle(l.patch) / PI - l.beam).abs() <= 1e-9 * l.beam);
        // Each patch is as bright as the sky is in it: around the sun brightest.
        if hour.direct > 0.0 {
            let brightest = (0..PATCHES).max_by(|a, b| l.patches[*a].total_cmp(&l.patches[*b])).unwrap();
            assert!(dome::centre(brightest).iter().zip(l.sun).map(|(a, b)| a * b).sum::<f64>() > 0.9, "{h}: {brightest}");
        }
    }
    // At night there is none, and none beyond the year.
    assert!(light(&input, 0).is_none() && light(&input, 8759).is_none() && light(&input, HOURS).is_none());
    // The room may be turned: the sun turns with its axes.
    let turned = Input { axes: [[0.0, -1.0, 0.0], [1.0, 0.0, 0.0], [0.0, 0.0, 1.0]], ..input.clone() };
    let (h, was) = (noon(&input, 80, 600.0), light(&input, noon(&input, 80, 600.0)).unwrap());
    let now = light(&turned, h).unwrap();
    assert!((now.sun[0] - was.sun[1]).abs() < 1e-12 && (now.sun[1] + was.sun[0]).abs() < 1e-12 && now.sun[2] == was.sun[2] && (now.beam - was.beam).abs() < 1e-9);
}

#[test]
fn a_point_in_the_open_reaches_the_hours_the_weather_gives() {
    // A point that sees all of the sky gets from each patch its share, and all of the sun.
    let open = Basis { seen: vec![(0..PATCHES).map(|k| dome::share(k) as f32).collect()], rest: vec![vec![0.0; PATCHES]], straight: vec![1.0; PATCHES] };
    let input = input(20_000.0);
    let sun = |_: usize, towards: V3| Sunlight { at: vec![towards[2]], seen: Vec::new(), glass: 1.0 };
    let sums = sums(&input, std::slice::from_ref(&open), 1, &Eyes::default(), &sun, &|| false).unwrap();
    // By hand from the hours of the weather: the light of the sky and of the sun on the ground.
    let (mut reached, mut sunny, mut bands) = (0, 0, [0u64; 3]);
    for (h, hour) in input.hours.iter().enumerate() {
        let up = weather::sun_at(&input.place, h).altitude.to_radians().sin();
        let lux = if up > 0.0 && hour.diffuse > 0.0 {
            let [beam, sky] = perez::light(f64::from(hour.direct), f64::from(hour.diffuse), up.acos(), weather::day_and_hour(h).0, f64::from(hour.dew));
            sunny += u32::from(hour.direct >= SUNSHINE && beam > 0.0);
            sky + beam * up
        } else {
            0.0
        };
        reached += u32::from(lux >= 20_000.0);
        bands[if lux < DARK { 0 } else if lux <= BRIGHT { 1 } else { 2 }] += 1;
        assert!((f64::from(sums.table[h]) - lux).abs() <= 1e-3 * lux.max(1.0), "hour {h}: {} for {lux}", sums.table[h]);
    }
    assert_eq!((sums.reached[0], sums.sun[0], sums.bands, sums.used, sums.lowered), (reached, sunny, bands, 8760, 0));
    assert!(reached > 1500 && reached < 3500 && sunny > 1200, "{reached} {sunny}");
    // Cancelled, there is no sum.
    assert!(super::sums(&input, &[open], 1, &Eyes::default(), &sun, &|| true).is_none());
}

#[test]
fn an_hour_through_the_patches_is_the_hour_calculated_directly() {
    let input = input(300.0);
    let mut run = Run::of(vec![room(None)], input.clone());
    assert_eq!((run.steps(), run.done(), run.finished()), (PATCHES + 2, 0, false));
    assert!(run.at_hour(noon(&input, 80, 0.0), 0).is_none());
    while run.done() <= PATCHES {
        assert!(run.advance(&|| false));
    }
    let on = run.grid.points();
    // An overcast noon, a sunny one in March, a morning in June with the sun along the
    // window and an afternoon in December with the sun low and deep in the room: there
    // what the room sends on of the sun is furthest from that of its patch of the sky.
    for (h, within, at_a_point) in [(noon(&input, 80, 0.0), 0.02, 0.03), (noon(&input, 80, 600.0), 0.02, 0.05), (noon(&input, 172, 700.0) - 3, 0.05, 0.1), (noon(&input, 350, 200.0) + 2, 0.05, 0.2)] {
        let l = light(&input, h).unwrap();
        let (hour, (day, _)) = (input.hours[h], weather::day_and_hour(h));
        let mut scene = room(None);
        scene.sky = Some(Sky::Hour(Perez::new(l.sun, day, f64::from(hour.direct), f64::from(hour.diffuse), f64::from(hour.dew)).unwrap()));
        let direct = result::calculate(&scene);
        let through = run.at_hour(h, 0).unwrap();
        let mean = through.iter().sum::<f64>() / through.len() as f64;
        assert!((mean - direct.average).abs() < within * direct.average, "hour {h}: {mean} for {}", direct.average);
        // Point by point too: the patch of sunlight has its edge where it has it at a moment.
        let worst = on.iter().zip(&through).map(|(i, lux)| (lux / f64::from(direct.values[*i]) - 1.0).abs()).fold(0.0, f64::max);
        assert!(worst < at_a_point, "hour {h}: a point is {worst} apart");
    }
    // A step can be stopped, and the year comes with the last one.
    assert!(!run.clone().advance(&|| true));
    assert!(run.advance(&|| false) && run.finished() && run.done() == run.steps());
    let year = run.year().unwrap();
    assert_eq!((year.used, year.lowered, year.table.len(), year.target), (8760, None, HOURS, 300.0));
    assert!(year.autonomy > 5.0 && year.autonomy < 50.0 && year.sun[1] >= year.sun[0] && year.sun[1] > 100.0, "{} {:?}", year.autonomy, year.sun);
    assert!((year.bands.iter().sum::<f64>() - 1.0).abs() < 1e-12 && year.bands[0] > 0.5 && year.bands[1] > 0.1, "{:?}", year.bands);
    assert!(year.at(1, 0) == 0.0 && year.at(172, 12) > 300.0 && year.most() >= year.at(172, 12));
    // Month by month, day and night: behind a window to the south the low sun of March
    // gives more than the high one of June; the mean of January is that of its 744 hours.
    let months = year.months();
    assert!(months[2] > 1.5 * months[5] && months.iter().all(|m| *m > 300.0), "{months:?}");
    assert!((months[0] - year.table[..744].iter().map(|v| f64::from(*v)).sum::<f64>() / 744.0).abs() < 1e-6);
    // The maps: the autonomy falls from the window into the room, the sun reaches the
    // places before the window most.
    let [autonomy, sun] = &year.maps;
    assert_eq!((autonomy.kind, sun.kind, autonomy.grid == sun.grid), (Kind::Autonomy, Kind::SunHours, true));
    let at = |c: &Calculation, x: f64, z: f64| f64::from(c.values[on.iter().copied().min_by(|a, b| dist(c.grid.point(*a), [x, z]).total_cmp(&dist(c.grid.point(*b), [x, z]))).unwrap()]);
    assert!(at(autonomy, 2.0, 0.7) > at(autonomy, 2.0, 3.3) + 5.0 && at(sun, 2.0, 1.0) > at(sun, 0.3, 3.5) + 50.0, "{} {} {} {}", at(autonomy, 2.0, 0.7), at(autonomy, 2.0, 3.3), at(sun, 2.0, 1.0), at(sun, 0.3, 3.5));
    assert!((autonomy.average - year.autonomy).abs() < 1e-3 && (sun.average - year.sun[0]).abs() < 1e-3 && autonomy.maximum <= 100.0);
}

fn dist(a: [f64; 2], b: [f64; 2]) -> f64 {
    (a[0] - b[0]).hypot(a[1] - b[1])
}

#[test]
fn the_blinds_come_down_against_the_sun() {
    // A fabric that lets little through, all the way down.
    let blind = Blind { kind: BlindKind::Fabric, transmittance: 0.1, openness: 0.03, lowered: 1.0, ..Blind::USUAL };
    let mut run = Run::of(vec![room(None), room(Some(blind))], input(300.0));
    assert_eq!(run.steps(), 2 * PATCHES + 2);
    while run.done() <= 2 * PATCHES {
        assert!(run.advance(&|| false));
    }
    // In a sunny hour the blind takes the patch of sunlight from the working plane.
    let h = noon(&run.input, 80, 600.0);
    let (open, behind) = (run.at_hour(h, 0).unwrap(), run.at_hour(h, 1).unwrap());
    let most = |lux: &[f64]| lux.iter().copied().fold(0.0, f64::max);
    assert!(most(&open) > 20_000.0 && most(&behind) < 0.2 * most(&open) && most(&behind) > 100.0, "{} {}", most(&open), most(&behind));
    let (mut bare, mut fixed) = (Run { scenes: vec![room(None)], bases: vec![run.bases[0].clone()], ..run.clone() }, run.clone());
    fixed.input.fixed = true;
    [&mut run, &mut bare, &mut fixed].into_iter().for_each(|r| assert!(r.advance(&|| false)));
    let (ruled, bare, fixed) = (run.year().unwrap(), bare.year().unwrap(), fixed.year().unwrap());
    // Lowered only in the hours with the sun on the working plane; always when fixed.
    let lowered = ruled.lowered.unwrap();
    assert!(lowered > 300 && lowered < 3000 && fixed.lowered == Some(8760) && bare.lowered.is_none(), "{lowered}");
    // The hours too bright go with the sun; the hours of sun are those of the bare windows.
    assert!(ruled.bands[2] < 0.3 * bare.bands[2] && bare.bands[2] > 0.01, "{:?} {:?}", ruled.bands, bare.bands);
    assert_eq!((ruled.sun, fixed.sun), (bare.sun, bare.sun));
    // Behind blinds that never go up the room is darker all year.
    assert!(fixed.autonomy < 0.5 * ruled.autonomy && ruled.autonomy <= bare.autonomy && ruled.autonomy > 0.6 * bare.autonomy, "{} {} {}", fixed.autonomy, ruled.autonomy, bare.autonomy);
}

#[test]
fn the_year_of_a_room_is_that_of_its_plot() {
    let mut prj = Project::default();
    let b = bld::add_building(&mut prj, "+B1").unwrap();
    let level = prj.layout.buildings[b].levels[0].id;
    let ri = bld::add_room(&mut prj, "+R1", Some(level)).unwrap();
    (prj.layout.enclosures[ri].width, prj.layout.enclosures[ri].depth) = (3000.0, 3000.0);
    prj.layout.enclosures[ri].site = Some(crate::model::panel::SitePlace { x: 0.0, z: 0.0, angle: 0.0 });
    prj.layout.enclosures[ri].lighting.usage = "office".into();
    // Without a year of weather there is no year of the room.
    assert!(Run::new(&prj, ri).is_none() && calculate(&prj, ri).is_none());
    weather::set_weather(&mut prj, Some(weather::synthetic("Nowhere", 48.0, 11.0))).unwrap();
    let run = Run::new(&prj, ri).unwrap();
    assert_eq!((run.input.target, run.input.times, run.input.fixed, run.scenes.len(), run.steps()), (500.0, times("office"), false, 1, PATCHES + 2));
    assert!(run.input.place == Place { latitude: 48.0, longitude: 11.0, zone: 1.0 } && Run::new(&prj, ri + 1).is_none());
    // The key follows the weather, the use and the rule of the blinds, not the luminaires.
    let key = run.key();
    assert_eq!(Run::new(&prj, ri).unwrap().key(), key);
    let changed = |change: &dyn Fn(&mut Project)| {
        let mut other = prj.clone();
        change(&mut other);
        Run::new(&other, ri).unwrap().key()
    };
    assert_ne!(changed(&|p| p.layout.enclosures[ri].lighting.blinds_fixed = true), key);
    assert_ne!(changed(&|p| p.layout.enclosures[ri].lighting.usage = "classroom".into()), key);
    assert_ne!(changed(&|p| p.layout.enclosures[ri].lighting.required = 300.0), key);
    assert_ne!(changed(&|p| weather::set_weather(p, Some(weather::synthetic("Nowhere", 52.0, 11.0))).unwrap()), key);
    assert_ne!(changed(&|p| p.layout.enclosures[ri].height += 100.0), key);
    assert_eq!(changed(&|p| p.layout.enclosures[ri].lighting.maintenance = 0.7), key);
    // A room without a window stays dark all year: no step of a patch has to shoot.
    let year = calculate(&prj, ri).unwrap();
    assert_eq!((year.autonomy, year.half, year.bands, year.sun, year.used), (0.0, 0.0, [1.0, 0.0, 0.0], [0.0; 2], 2610));
    let mut steps = Vec::new();
    assert!(calculate_with(&prj, ri, &|| false, &mut |done, of| steps.push((done, of))).is_some());
    assert_eq!((steps.len(), steps[0], steps[steps.len() - 1]), (PATCHES + 2, (1, PATCHES + 2), (PATCHES + 2, PATCHES + 2)));
    assert!(calculate_with(&prj, ri, &|| true, &mut |_, _| {}).is_none());
}

/// The glare at the desk of [`desk`] in hour `h`, calculated at that hour: from the sky
/// of the hour through the window and the sun.
fn glare_at_hour(scene: &Scene, input: &Input, h: usize) -> f64 {
    let Some(l) = light(input, h) else { return 0.0 };
    let (hour, (day, _)) = (input.hours[h], weather::day_and_hour(h));
    let sky = Sky::Hour(Perez::new(l.sun, day, f64::from(hour.direct), f64::from(hour.diffuse), f64::from(hour.dew)).unwrap());
    let mut scene = scene.clone();
    scene.sky = Some(sky);
    let around = Outside::new(&scene, sky);
    let e = &scene.eyes[0];
    let (n, side) = ([e.view[0], e.view[1], 0.0], [-e.view[1], e.view[0], 0.0]);
    let sky_lux: f64 = scene.windows.iter().map(|w| daylight::through(&around, w, e.at, n, daylight::glow(&around, w))).sum();
    let seen = window_glare::sun_at_eye(&scene, l.sun, e.at, n);
    let lux = sky_lux + l.beam * seen * super::super::indirect::dot(n, l.sun).max(0.0);
    window_glare::of_hour(lux, window_glare::sun_source(l.sun, (n, side), l.beam * seen))
}

/// The room of [`room`], black, with a desk 1.5 m from the window that looks at it.
fn desk(blind: Option<Blind>) -> Scene {
    let mut s = room(blind);
    s.reflectances = [0.0; 3];
    s.eyes.push(Eye { id: 3, name: "Desk".into(), at: [2.0, 1.5, 1.2], view: [0.0, -1.0] });
    s
}

#[test]
fn the_hours_of_glare_at_a_seat_are_those_counted_hour_by_hour() {
    // In use at noon every day: 365 hours.
    let input = Input { times: Times { from: 12, to: 13, days: 7 }, ..input(300.0) };
    let fabric = Blind { kind: BlindKind::Fabric, transmittance: 0.05, openness: 0.0, lowered: 1.0, ..Blind::USUAL };
    let mut run = Run::of(vec![desk(None), desk(Some(fabric))], Input { fixed: true, ..input.clone() });
    let mut bare = Run::of(vec![desk(None)], input.clone());
    for r in [&mut run, &mut bare] {
        while !r.finished() {
            assert!(r.advance(&|| false));
        }
    }
    let (behind, open) = (run.year().unwrap().glare, bare.year().unwrap().glare);
    assert!(!open.assumed && open.seats.len() == 1 && open.seats[0].id == 3 && open.seats[0].name == "Desk" && open.seats[0].at == [2.0, 1.5, 1.2]);
    let counted = (0..HOURS).filter(|h| input.times.holds((h / 24 + 1) as u32, h % 24)).filter(|h| glare_at_hour(&desk(None), &input, *h) > PERCEPTIBLE).count();
    let got = open.seats[0].share * 365.0;
    // The low sun of the winter is seen from the desk.
    assert!(counted > 30 && (got - counted as f64).abs() <= (0.1 * counted as f64).max(5.0), "{got} hours for {counted}");
    // A blind that lets the sun through nowhere and is never raised takes the glare.
    assert!(behind.worst().unwrap().share < 0.2 * open.worst().unwrap().share, "{:?} {:?}", behind.worst(), open.worst());
}

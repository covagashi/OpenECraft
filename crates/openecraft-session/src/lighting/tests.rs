use super::*;
use openecraft_core::{installation, panel};
use openecraft_jobs::Work;
use std::sync::Mutex;

const LAMP: &str = "GEN.LAMP-CEILING-LED";

/// A project with two rooms of 4 × 3 m, a ceiling light in each; gives the rooms and the lights.
fn project() -> (Project, [usize; 2], [u64; 2]) {
    let mut prj = Project::default();
    let mut rooms = [0; 2];
    let mut lights = [0; 2];
    for (k, name) in ["+R1", "+R2"].into_iter().enumerate() {
        let room = panel::new_room(&mut prj, name, 4000.0, 3000.0, 2800.0);
        prj.layout.enclosures.push(room);
        rooms[k] = prj.layout.enclosures.len() - 1;
        let q = panel::site_poses(&prj)[rooms[k]].apply([2000.0, 0.0, 1500.0]);
        lights[k] = installation::place(&mut prj, rooms[k], LAMP, [q[0], q[2]]).unwrap();
    }
    (prj, rooms, lights)
}

/// A runner that keeps its work until `run` is called.
fn held() -> (Runner, impl Fn()) {
    let queue: Arc<Mutex<Vec<Work>>> = Arc::default();
    let q = queue.clone();
    let run = move || {
        let work: Vec<Work> = std::mem::take(&mut *queue.lock().unwrap());
        work.into_iter().for_each(|w| w());
    };
    (Runner::new(move |w| q.lock().unwrap().push(w), || {}), run)
}

fn id(prj: &Project, ri: usize) -> u64 {
    prj.layout.enclosures[ri].id
}

#[test]
fn without_a_runner_the_rooms_are_calculated_at_once() {
    let (prj, rooms, _) = project();
    let mut r = Results::default();
    assert!(r.get(id(&prj, rooms[0])).is_none());
    r.update(None, &prj, &rooms[..1]);
    let shown = r.get(id(&prj, rooms[0])).unwrap();
    assert!(shown.current && shown.result.average > 0.0 && r.running() == 0);
    // Only the rooms asked for.
    assert!(r.get(id(&prj, rooms[1])).is_none());
    // The same room again: the same result, not a new one.
    r.update(None, &prj, &rooms);
    assert!(Arc::ptr_eq(&r.get(id(&prj, rooms[0])).unwrap().result, &shown.result));
    assert!(r.get(id(&prj, rooms[1])).is_some());
}

#[test]
fn a_changed_room_shows_its_earlier_result_until_the_new_one_is_there() {
    let (mut prj, rooms, lights) = project();
    let (runner, run) = held();
    let mut r = Results::default();
    r.update(Some(&runner), &prj, &rooms);
    assert_eq!(r.running(), 2);
    assert!(r.label().is_some() && r.get(id(&prj, rooms[0])).is_none());
    // Asked again while it runs: no second job.
    r.update(Some(&runner), &prj, &rooms);
    assert_eq!(r.running(), 2);
    run();
    r.update(Some(&runner), &prj, &rooms);
    assert_eq!(r.running(), 0);
    let first = r.get(id(&prj, rooms[0])).unwrap();
    let other = r.get(id(&prj, rooms[1])).unwrap();
    assert!(first.current && other.current);
    // The luminaire of the first room moves: only that room is calculated again.
    openecraft_core::lighting::move_to(&mut prj, rooms[0], lights[0], [1000.0, 1000.0]).unwrap();
    r.update(Some(&runner), &prj, &rooms);
    assert_eq!(r.running(), 1);
    let earlier = r.get(id(&prj, rooms[0])).unwrap();
    assert!(!earlier.current && Arc::ptr_eq(&earlier.result, &first.result));
    assert!(r.get(id(&prj, rooms[1])).unwrap().current);
    run();
    r.update(Some(&runner), &prj, &rooms);
    let new = r.get(id(&prj, rooms[0])).unwrap();
    assert!(new.current && !Arc::ptr_eq(&new.result, &first.result) && new.result.minimum != first.result.minimum);
    assert!(Arc::ptr_eq(&r.get(id(&prj, rooms[1])).unwrap().result, &other.result));
}

#[test]
fn a_room_that_changes_again_is_calculated_for_its_last_state_only() {
    let (mut prj, rooms, lights) = project();
    let (runner, run) = held();
    let mut r = Results::default();
    r.update(Some(&runner), &prj, &rooms[..1]);
    openecraft_core::lighting::move_to(&mut prj, rooms[0], lights[0], [1000.0, 1000.0]).unwrap();
    r.update(Some(&runner), &prj, &rooms[..1]);
    assert_eq!(r.running(), 1);
    run();
    r.update(Some(&runner), &prj, &rooms[..1]);
    let shown = r.get(id(&prj, rooms[0])).unwrap();
    assert!(shown.current && r.running() == 0 && !r.stopped());
    let direct = openecraft_core::lighting::calculate(&prj, rooms[0]).unwrap();
    assert_eq!(shown.result.values, direct.values);
}

#[test]
fn a_stopped_calculation_waits_to_be_started_again() {
    let (mut prj, rooms, lights) = project();
    let (runner, run) = held();
    let mut r = Results::default();
    r.update(Some(&runner), &prj, &rooms);
    run();
    r.update(Some(&runner), &prj, &rooms);
    openecraft_core::lighting::move_to(&mut prj, rooms[0], lights[0], [1000.0, 1000.0]).unwrap();
    r.update(Some(&runner), &prj, &rooms);
    r.stop();
    assert!(r.running() == 0 && r.stopped() && r.label().is_none());
    run();
    // Not by itself: the result of before stays, marked as old.
    r.update(Some(&runner), &prj, &rooms);
    assert!(r.running() == 0 && !r.get(id(&prj, rooms[0])).unwrap().current);
    r.restart();
    assert!(!r.stopped());
    r.update(Some(&runner), &prj, &rooms);
    assert_eq!(r.running(), 1);
    run();
    r.update(Some(&runner), &prj, &rooms);
    assert!(r.get(id(&prj, rooms[0])).unwrap().current);
    // A change after a stop is calculated without being asked.
    r.update(Some(&runner), &prj, &rooms);
    r.stop();
    openecraft_core::lighting::move_to(&mut prj, rooms[1], lights[1], [1000.0, 1000.0]).unwrap();
    r.update(Some(&runner), &prj, &rooms);
    assert_eq!(r.running(), 1);
    r.clear();
    assert!(r.running() == 0 && r.get(id(&prj, rooms[0])).is_none());
}

#[test]
fn a_runner_without_threads_gives_the_result_with_the_update() {
    let (prj, rooms, _) = project();
    let mut r = Results::default();
    r.update(Some(&Runner::inline()), &prj, &rooms);
    assert!(r.running() == 0 && rooms.iter().all(|ri| r.get(id(&prj, *ri)).is_some_and(|s| s.current)));
    // What is no room has no result and stops nothing.
    r.update(Some(&Runner::inline()), &prj, &[99]);
    assert_eq!(r.running(), 0);
}

#[test]
fn rooms_that_are_gone_are_forgotten() {
    let (prj, rooms, _) = project();
    let (a, b) = (id(&prj, rooms[0]), id(&prj, rooms[1]));
    let (runner, run) = held();
    let mut r = Results::default();
    r.update(None, &prj, &rooms[..1]);
    r.update(Some(&runner), &prj, &rooms[1..]);
    assert_eq!(r.running(), 1);
    // The second room is gone while it is calculated: its job ends without a result.
    r.keep(&HashSet::from([a]));
    assert_eq!(r.running(), 0);
    run();
    r.poll();
    assert!(r.get(a).is_some_and(|s| s.current) && r.get(b).is_none() && !r.stopped());
    // Another project: nothing of this one is left.
    r.keep(&HashSet::new());
    assert!(r.get(a).is_none());
}

type Watched = Arc<Mutex<Results>>;
type Seen = Arc<Mutex<Vec<Shown>>>;

/// A runner that keeps its work until the closure given is called, and results that
/// look at their jobs whenever one reports, as a window does: what they show of room
/// `room` after each look is kept, and `then` runs after the first.
fn watched(room: u64, then: impl Fn(&mut Results) + Send + Sync + 'static) -> (Runner, impl Fn(), Watched, Seen) {
    let results: Watched = Arc::default();
    let seen: Seen = Arc::default();
    let queue: Arc<Mutex<Vec<Work>>> = Arc::default();
    let (q, r, s) = (queue.clone(), results.clone(), seen.clone());
    let runner = Runner::new(
        move |w| q.lock().unwrap().push(w),
        move || {
            let mut r = r.lock().unwrap();
            r.poll();
            let mut seen = s.lock().unwrap();
            seen.extend(r.get(room));
            if seen.len() == 1 {
                then(&mut r);
            }
        },
    );
    let run = move || {
        let work: Vec<Work> = std::mem::take(&mut *queue.lock().unwrap());
        work.into_iter().for_each(|w| w());
    };
    (runner, run, results, seen)
}

#[test]
fn the_rounds_of_a_calculation_are_shown_while_it_runs() {
    let (prj, rooms, _) = project();
    let room = id(&prj, rooms[0]);
    let (runner, run, results, seen) = watched(room, |_| {});
    results.lock().unwrap().update(Some(&runner), &prj, &rooms[..1]);
    run();
    let seen = seen.lock().unwrap();
    let rounds = lighting::result::ROUNDS.len();
    // A result before every round, each of the room as it is but not the last word,
    // then the finished one.
    assert_eq!(seen.len(), rounds + 1);
    assert!(seen[..rounds].iter().all(|s| s.partial && !s.current && s.result.average > 0.0));
    let last = &seen[rounds];
    assert!(last.current && !last.partial);
    assert!(seen[..rounds].iter().all(|s| !Arc::ptr_eq(&s.result, &last.result)));
    let off = |s: &Shown| (s.result.average - last.result.average).abs();
    assert!(off(&seen[rounds - 1]) <= off(&seen[0]));
    assert_eq!(results.lock().unwrap().running(), 0);
}

#[test]
fn a_calculation_stopped_between_its_rounds_keeps_what_it_had() {
    let (mut prj, rooms, lights) = project();
    let room = id(&prj, rooms[0]);
    let (runner, run, results, seen) = watched(room, |r| r.stop());
    results.lock().unwrap().update(Some(&runner), &prj, &rooms[..1]);
    run();
    {
        let mut r = results.lock().unwrap();
        // The first round was shown, then the work ended without another.
        assert_eq!(seen.lock().unwrap().len(), 2);
        let shown = r.get(room).unwrap();
        assert!(shown.partial && !shown.current && r.stopped() && r.running() == 0);
        r.update(Some(&runner), &prj, &rooms[..1]);
        assert_eq!(r.running(), 0);
        r.restart();
        r.update(Some(&runner), &prj, &rooms[..1]);
        assert_eq!(r.running(), 1);
    }
    run();
    assert!(results.lock().unwrap().get(room).unwrap().current);
    // A room changed and changed back while it is calculated needs no new result.
    let mut r = results.lock().unwrap();
    let before = r.get(room).unwrap();
    openecraft_core::lighting::move_to(&mut prj, rooms[0], lights[0], [1000.0, 1000.0]).unwrap();
    r.update(Some(&runner), &prj, &rooms[..1]);
    assert_eq!(r.running(), 1);
    openecraft_core::lighting::move_to(&mut prj, rooms[0], lights[0], [2000.0, 1500.0]).unwrap();
    r.update(Some(&runner), &prj, &rooms[..1]);
    let after = r.get(room).unwrap();
    assert!(r.running() == 0 && after.current && Arc::ptr_eq(&after.result, &before.result));
}

#[test]
fn the_rooms_in_emergency_operation_are_results_of_their_own() {
    let (mut prj, rooms, lights) = project();
    let (mut usual, mut failed) = (Results::default(), Results::default());
    usual.update(None, &prj, &rooms);
    failed.update_emergency(None, &prj, &rooms);
    let room = id(&prj, rooms[0]);
    let (a, b) = (usual.get(room).unwrap(), failed.get(room).unwrap());
    assert!(!a.result.emergency() && a.result.lights == 1 && a.result.average > 0.0);
    assert!(b.current && b.result.emergency() && b.result.lights == 0 && b.result.maximum == 0.0);
    // An emergency unit in the luminaire of the first room: only that room has light.
    lighting::emergency::set_unit(&mut prj, rooms[0], lights[0], 200.0).unwrap();
    failed.update_emergency(None, &prj, &rooms);
    let lit = failed.get(room).unwrap();
    assert!(lit.current && lit.result.lights == 1 && (lit.result.flux - 200.0).abs() < 0.5 && lit.result.maximum > 0.0 && lit.result.reflected == 0.0);
    assert_eq!(failed.get(id(&prj, rooms[1])).unwrap().result.maximum, 0.0);
    // With a runner the rooms are calculated beside the window, as the usual ones are.
    let (runner, run) = held();
    lighting::emergency::set_unit(&mut prj, rooms[1], lights[1], 100.0).unwrap();
    failed.update_emergency(Some(&runner), &prj, &rooms);
    assert!(failed.running() > 0);
    run();
    failed.poll();
    assert!(failed.running() == 0 && failed.get(id(&prj, rooms[1])).is_some_and(|s| s.current && s.result.maximum > 0.0));
}

#[test]
fn the_rooms_by_day_are_results_of_their_own() {
    use openecraft_core::lighting::SceneKind;
    use openecraft_core::panel::{self, Face, Opening};
    let (mut prj, rooms, _) = project();
    let (mut usual, mut day) = (Results::default(), Results::default());
    usual.update(None, &prj, &rooms);
    day.update_daylight(None, &prj, &rooms);
    let room = id(&prj, rooms[0]);
    let dark = day.get(room).unwrap();
    assert!(dark.current && dark.result.kind == SceneKind::Daylight && dark.result.maximum == 0.0 && usual.get(room).unwrap().result.kind == SceneKind::Normal);
    // A window in the first room: daylight there, and a new result only for that room.
    panel::add_opening(&mut prj, rooms[0], Opening::Window, Face::Wall(0), None, None, None).unwrap();
    let other = day.get(id(&prj, rooms[1])).unwrap();
    day.update_daylight(None, &prj, &rooms);
    let lit = day.get(room).unwrap();
    assert!(lit.current && lit.result.maximum > 0.5 && lit.result.lights == 0 && lit.result.glare.is_none(), "{} %", lit.result.maximum);
    assert!(Arc::ptr_eq(&day.get(id(&prj, rooms[1])).unwrap().result, &other.result));
}

#[test]
fn both_lights_of_a_room_are_the_sum_of_its_two_results() {
    use openecraft_core::lighting::SceneKind;
    use openecraft_core::model::panel::{Face, Opening};
    let (mut prj, rooms, lights) = project();
    panel::add_opening(&mut prj, rooms[0], Opening::Window, Face::Wall(0), None, Some((1600.0, 1200.0)), None).unwrap();
    let room = id(&prj, rooms[0]);
    let (mut night, mut day, mut both) = (Results::default(), Results::default(), Both::default());
    both.update(&night, &day, 10_000.0);
    assert!(both.get(room).is_none());
    night.update(None, &prj, &rooms);
    both.update(&night, &day, 10_000.0);
    assert!(both.get(room).is_none());
    day.update_daylight(None, &prj, &rooms);
    both.update(&night, &day, 10_000.0);
    let sum = both.get(room).unwrap();
    let (a, b) = (night.get(room).unwrap().result, day.get(room).unwrap().result);
    assert!(sum.current && !sum.partial && sum.result.kind == SceneKind::WithDaylight);
    assert!((sum.result.average - (a.average + 100.0 * b.average)).abs() < 1e-6 * sum.result.average && b.average > 0.0, "{} lx", sum.result.average);
    // The room without a window has its luminaires alone.
    let alone = both.get(id(&prj, rooms[1])).unwrap();
    assert_eq!(alone.result.values, night.get(id(&prj, rooms[1])).unwrap().result.values);
    // Nothing changed: the same sum; another light outside: a new one.
    both.update(&night, &day, 10_000.0);
    assert!(Arc::ptr_eq(&both.get(room).unwrap().result, &sum.result));
    both.update(&night, &day, 5000.0);
    let dimmer = both.get(room).unwrap();
    assert!(dimmer.current && (dimmer.result.average - (a.average + 50.0 * b.average)).abs() < 1e-6 * dimmer.result.average);
    // While the room is calculated again, the sum of before is shown as of an earlier state.
    let (runner, run) = held();
    openecraft_core::lighting::move_to(&mut prj, rooms[0], lights[0], [1000.0, 1000.0]).unwrap();
    night.update(Some(&runner), &prj, &rooms);
    day.update_daylight(Some(&runner), &prj, &rooms);
    both.update(&night, &day, 5000.0);
    let old = both.get(room).unwrap();
    assert!(!old.current && !old.partial && Arc::ptr_eq(&old.result, &dimmer.result));
    run();
    night.poll();
    day.poll();
    both.update(&night, &day, 5000.0);
    let new = both.get(room).unwrap();
    assert!(new.current && !Arc::ptr_eq(&new.result, &dimmer.result));
    // A room that is gone leaves no sum.
    night.keep(&HashSet::from([id(&prj, rooms[1])]));
    both.update(&night, &day, 5000.0);
    assert!(both.get(room).is_none() && both.get(id(&prj, rooms[1])).is_some());
    both.clear();
    assert!(both.get(id(&prj, rooms[1])).is_none());
}

#[test]
fn the_rooms_at_a_moment_need_a_place_for_the_sun() {
    use openecraft_core::lighting::{sun, SceneKind};
    use openecraft_core::model::panel::GeoReference;
    use openecraft_core::panel::{self, plot, Face, Opening};
    let (mut prj, rooms, _) = project();
    panel::add_opening(&mut prj, rooms[0], Opening::Window, Face::Wall(0), None, None, None).unwrap();
    let room = id(&prj, rooms[0]);
    let mut at = Results::default();
    // The plot has no latitude and longitude: no room has a result.
    at.update_moment(None, &prj, &rooms);
    assert!(at.get(room).is_none() && at.running() == 0);
    plot::set_reference(&mut prj, Some(GeoReference { latitude: Some(48.1), longitude: Some(11.6), ..GeoReference::default() })).unwrap();
    at.update_moment(None, &prj, &rooms);
    let noon = at.get(room).unwrap();
    assert!(noon.current && noon.result.kind == SceneKind::Moment && noon.result.maximum > 100.0 && noon.result.lights == 0, "{} lx", noon.result.maximum);
    // Another hour, another result; the same hour again, the same.
    sun::set_moment(&mut prj, None, Some(17.0), None, None).unwrap();
    at.update_moment(None, &prj, &rooms);
    let evening = at.get(room).unwrap();
    assert!(evening.current && !Arc::ptr_eq(&evening.result, &noon.result) && evening.result.average != noon.result.average);
    at.update_moment(None, &prj, &rooms);
    assert!(Arc::ptr_eq(&at.get(room).unwrap().result, &evening.result));
    // Without the place the results are gone.
    plot::set_reference(&mut prj, None).unwrap();
    at.update_moment(None, &prj, &rooms);
    assert!(at.get(room).is_none());
}

/// The project with a window in the first room and a year of weather.
fn with_weather() -> (Project, [usize; 2]) {
    use openecraft_core::lighting::weather;
    let (mut prj, rooms, _) = project();
    let b = panel::buildings::add_building(&mut prj, "+B1").unwrap();
    let level = prj.layout.buildings[b].levels[0].id;
    panel::buildings::set_room_level(&mut prj, rooms[0], Some(level), Some(openecraft_core::model::panel::SitePlace { x: 0.0, z: 0.0, angle: 0.0 })).unwrap();
    panel::add_opening(&mut prj, rooms[0], panel::Opening::Window, panel::Face::Wall(0), None, None, None).unwrap();
    weather::set_weather(&mut prj, Some(weather::synthetic("", 48.0, 11.0))).unwrap();
    (prj, rooms)
}

#[test]
fn the_year_of_a_room_is_calculated_at_once_beside_the_window_or_in_steps() {
    let (mut prj, rooms) = with_weather();
    let room = id(&prj, rooms[0]);
    // At once.
    let mut now = Years::default();
    now.update(How::Now, &prj, &rooms[..1]);
    let shown = now.get(room).unwrap();
    assert!(shown.current && shown.year.autonomy > 0.0 && now.running() == 0 && now.progress(room).is_none());
    let (autonomy, sun) = (now.map(room, Kind::Autonomy).unwrap(), now.map(room, Kind::SunHours).unwrap());
    assert!(autonomy.current && autonomy.result.kind == Kind::Autonomy && sun.result.kind == Kind::SunHours && now.map(room, Kind::Normal).is_none());
    assert!((autonomy.result.average - shown.year.autonomy).abs() < 1e-3);
    // Again: the same year, not a new one. The luminaires do not change it.
    now.update(How::Now, &prj, &rooms[..1]);
    assert!(Arc::ptr_eq(&now.get(room).unwrap().year, &shown.year));
    prj.layout.enclosures[rooms[0]].items.retain(|i| i.opening == panel::Opening::Window);
    now.update(How::Now, &prj, &rooms[..1]);
    assert!(Arc::ptr_eq(&now.get(room).unwrap().year, &shown.year));
    // Beside the window: nothing until the work ran, then the same year.
    let (runner, run) = held();
    let mut beside = Years::default();
    beside.update(How::Beside(&runner), &prj, &rooms[..1]);
    assert!(beside.get(room).is_none() && beside.running() == 1 && beside.progress(room) == Some(0.0) && beside.progress_of_all() == Some(0.0));
    run();
    beside.poll();
    assert!(beside.running() == 0 && beside.get(room).unwrap().year.autonomy == shown.year.autonomy);
    // In steps: each poll does one, and the year is there after the last.
    let mut steps = Years::default();
    steps.update(How::Steps, &prj, &rooms[..1]);
    let all = Run::new(&prj, rooms[0]).unwrap().steps();
    assert!(steps.get(room).is_none() && steps.progress(room) == Some(0.0));
    steps.poll();
    assert_eq!(steps.progress(room), Some(1.0 / all as f32));
    (1..all).for_each(|_| steps.poll());
    assert!(steps.running() == 1 && steps.get(room).is_none());
    steps.poll();
    assert!(steps.running() == 0 && steps.get(room).unwrap().year.autonomy == shown.year.autonomy);
    // A changed room keeps its year of before, marked as such, until the new one is there.
    prj.layout.enclosures[rooms[0]].lighting.required = 2000.0;
    steps.update(How::Steps, &prj, &rooms[..1]);
    assert!(!steps.get(room).unwrap().current && !steps.map(room, Kind::Autonomy).unwrap().current && steps.running() == 1);
    // Stopped, it waits to be started again.
    steps.stop();
    assert!(steps.running() == 0 && steps.stopped());
    steps.update(How::Steps, &prj, &rooms[..1]);
    assert_eq!(steps.running(), 0);
    steps.restart();
    steps.update(How::Steps, &prj, &rooms[..1]);
    assert!(steps.running() == 1 && !steps.stopped());
    (0..=all).for_each(|_| steps.poll());
    let harder = steps.get(room).unwrap();
    assert!(harder.current && harder.year.autonomy < shown.year.autonomy && harder.year.target == 2000.0);
    // Without the weather there is no year; rooms that are gone are forgotten.
    prj.layout.weather = None;
    steps.update(How::Steps, &prj, &rooms[..1]);
    assert!(steps.get(room).is_none() && steps.map(room, Kind::Autonomy).is_none());
    now.keep(&HashSet::new());
    assert!(now.get(room).is_none());
    beside.clear();
    assert!(beside.get(room).is_none());
}

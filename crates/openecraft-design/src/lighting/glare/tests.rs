use super::*;
use crate::lighting::result::calculate;
use crate::lighting::scene::{Eye, Solid};
use crate::lighting::tests::room as project;
use crate::lighting::{scene, RoomLighting};
use crate::parts::photometry::Symmetry;
use crate::parts::{Photometry, Shared};
use openecraft_i18n::{with_lang, Lang};

const NOBODY: &(dyn Fn() -> bool + Sync) = &|| false;

/// A hall of 20 × 20 m, 4 m high, with the values a room starts with.
fn hall() -> Scene {
    Scene::new("Hall", vec![[0.0, 0.0], [20.0, 0.0], [20.0, 20.0], [0.0, 20.0]], 4.0, &RoomLighting::default())
}

/// A matt panel of 0.6 × 0.6 m at `at`: the same luminance from every side.
fn panel(at: [f64; 3], flux: f32) -> Light {
    Light { item: 1, at, c0: [1.0, 0.0], size: [0.6, 0.6], round: false, light: Shared::new(Photometry::diffuse(flux)), estimated: false, power: 30.0 }
}

fn eye(at: [f64; 3], view: V2) -> Eye {
    Eye { id: 7, name: "Desk".into(), at, view }
}

fn close(got: f64, want: f64, share: f64) -> bool {
    (got - want).abs() <= share * want.abs()
}

#[test]
fn the_position_index_is_one_on_the_line_of_sight_and_grows_away_from_it() {
    assert_eq!(position_index(5.0, 0.0, 0.0), 1.0);
    // Half as high above the line of sight as ahead, and as high as ahead: the formula
    // by hand, σ = 26.565° and 45° at τ = 0.
    assert!(close(position_index(2.0, 0.0, 1.0), (0.03398f64 * 26.565 + 21e-5 * 26.565 * 26.565).exp(), 1e-3));
    assert!(close(position_index(2.0, 0.0, 1.0), 2.86, 0.005) && close(position_index(3.0, 0.0, 3.0), 7.06, 0.005));
    // Beside the line of sight a part disturbs more than as far above it.
    assert!(close(position_index(1.0, 1.0, 0.0), ((35.2f64 - 0.31889 * 90.0) * 0.045 + (21.0 + 0.26667 * 90.0 - 0.002963 * 8100.0) * 1e-5 * 2025.0).exp(), 1e-3));
    assert!(position_index(1.0, 1.0, 0.0) < position_index(1.0, 0.0, 1.0));
    assert_eq!(position_index(1.0, 1.0, 0.5), position_index(1.0, -1.0, 0.5));
    // Further from the line of sight, a larger index; the unit does not matter.
    let rising: Vec<f64> = (0..8).map(|k| position_index(4.0, 0.5, k as f64 * 0.8)).collect();
    assert!(rising.windows(2).all(|w| w[1] > w[0]), "{rising:?}");
    assert!(close(position_index(4000.0, 500.0, 1600.0), position_index(4.0, 0.5, 1.6), 1e-12));
}

#[test]
fn one_luminaire_and_one_observer_by_hand() {
    let mut scene = hall();
    // 6 m ahead and 2 m above the eyes: far enough to count as one part.
    scene.lights = vec![panel([8.0, 10.0, 3.2], 3600.0)];
    let at = [2.0, 10.0, 1.2];
    // L = Φ / (π · A), ω = A · cos γ / r² with cos γ = 2 / r, p for σ = 18.435° above.
    let luminance = 3600.0 / (PI * 0.36);
    let (r2, r) = (40.0, 40f64.sqrt());
    let omega = 0.36 * (2.0 / r) / r2;
    let p = (0.03398f64 * 18.4349 + 21e-5 * 18.4349 * 18.4349).exp();
    assert!(close(p, 2.0093, 1e-4), "{p}");
    let by_hand = luminance * luminance * omega / (p * p);
    let got = source(&scene, &scene.lights[0], at, [1.0, 0.0]);
    assert!(close(got, by_hand, 2e-3), "{got} of {by_hand}");
    // The rating from that sum and a background of 20 cd/m².
    assert!(close(rating(by_hand, 20.0), 8.0 * (0.25 * by_hand / 20.0).log10(), 1e-12));
    assert!(close(rating(by_hand, 20.0), 15.6, 0.01), "{}", rating(by_hand, 20.0));
    assert_eq!((rating(0.0, 20.0), rating(by_hand, 0.0)), (0.0, 0.0));
    // The whole calculation: the background is what the surfaces reflect to the eyes,
    // no brighter than the brightest of them.
    scene.eyes = vec![eye(at, [1.0, 0.0])];
    scene.maintenance = 0.8;
    let c = calculate(&scene);
    let glare = c.glare.as_ref().unwrap();
    assert_eq!((glare.seats.len(), glare.assumed, glare.unrated), (1, false, None));
    let seat = &glare.seats[0];
    assert_eq!((seat.id, seat.name.as_str(), seat.at, seat.view), (7, "Desk", [2.0, 10.0, 1.2], [1.0, 0.0]));
    // The patches hold maintained values, the rating those of the new installation.
    let brightest = c.patches.iter().map(|l| f64::from(l.lux)).fold(0.0, f64::max) / 0.8 * 0.7 / PI;
    assert!(seat.background > 0.0 && seat.background < brightest, "{} of {brightest}", seat.background);
    assert!(close(seat.ugr, rating(by_hand, seat.background), 1e-3), "{} {}", seat.ugr, seat.background);
    assert_eq!(glare.ugr(), Some(seat.ugr));
    assert_eq!(glare.of(7).map(|s| s.ugr), Some(seat.ugr));
    assert!(glare.of(0).is_none() && glare.of(8).is_none());
    // Twice the light: the sum four times, the background twice, the rating 8 · log 2 more.
    scene.lights = vec![panel([8.0, 10.0, 3.2], 7200.0)];
    let twice = calculate(&scene).glare.unwrap().ugr().unwrap();
    assert!((twice - seat.ugr - 8.0 * 2f64.log10()).abs() < 0.01, "{twice} {}", seat.ugr);
}

#[test]
fn only_what_lies_in_the_field_of_view_glares() {
    let mut scene = hall();
    scene.lights = vec![panel([8.0, 10.0, 3.2], 3600.0)];
    let l = &scene.lights[0];
    let at = [2.0, 10.0, 1.2];
    assert!(source(&scene, l, at, [1.0, 0.0]) > 0.0);
    // Someone who turns away or looks along the wall does not see it.
    assert_eq!(source(&scene, l, at, [-1.0, 0.0]), 0.0);
    assert_eq!(source(&scene, l, at, [0.0, 1.0]), 0.0);
    // Looking a little past it, it still counts, but less.
    let past = source(&scene, l, at, [0.8, 0.6]);
    assert!(past > 0.0 && past < source(&scene, l, at, [1.0, 0.0]));
    // Almost overhead it is out of sight: more than 1.9 times as high as ahead.
    assert!(source(&scene, l, [6.9, 10.0, 1.2], [1.0, 0.0]) > 0.0);
    assert_eq!(source(&scene, l, [7.1, 10.0, 1.2], [1.0, 0.0]), 0.0);
    // Far to the side: more than 3 times as far beside as ahead.
    assert!(source(&scene, l, [6.0, 4.6, 1.2], [1.0, 0.0]) > 0.0);
    assert_eq!(source(&scene, l, [6.0, 3.4, 1.2], [1.0, 0.0]), 0.0);
    // A luminaire below the eyes is no part of the rating.
    assert_eq!(source(&scene, l, [2.0, 10.0, 3.5], [1.0, 0.0]), 0.0);
    // The room: an observer who looks away has no glare, written as below 10.
    scene.eyes = vec![eye(at, [-1.0, 0.0])];
    let glare = calculate(&scene).glare.unwrap();
    assert_eq!((glare.ugr(), glare.unrated), (Some(0.0), None));
    with_lang(Lang::En, || assert_eq!((written(0.0), written(9.96), written(10.0), written(18.96)), ("< 10".to_string(), "< 10".to_string(), "10.0".to_string(), "19.0".to_string())));
}

#[test]
fn a_luminaire_hidden_by_a_shelf_does_not_glare() {
    let mut scene = hall();
    scene.lights = vec![panel([8.0, 10.0, 3.2], 3600.0)];
    scene.eyes = vec![eye([2.0, 10.0, 1.2], [1.0, 0.0])];
    let open = calculate(&scene).glare.unwrap().ugr().unwrap();
    assert!(open > 10.0, "{open}");
    // A shelf of 2.4 m across the line of sight, 1 m in front of the eyes.
    scene.solids = vec![Solid::at([3.0, 10.0], [0.0, 1.0], [3.0, 0.4], 0.0, 2.4, 0.5)];
    assert_eq!(source(&scene, &scene.lights[0], [2.0, 10.0, 1.2], [1.0, 0.0]), 0.0);
    assert_eq!(calculate(&scene).glare.unwrap().ugr(), Some(0.0));
    // A desk in the same place hides nothing.
    scene.solids = vec![Solid::at([3.0, 10.0], [0.0, 1.0], [3.0, 0.4], 0.0, 0.75, 0.5)];
    assert!(source(&scene, &scene.lights[0], [2.0, 10.0, 1.2], [1.0, 0.0]) > 0.0);
}

#[test]
fn a_near_luminaire_is_rated_part_by_part() {
    let scene = hall();
    // A panel of 1.2 × 0.6 m, and the same as two of 0.6 × 0.6 m side by side.
    let mut long = panel([4.0, 10.0, 2.8], 4000.0);
    long.size = [1.2, 0.6];
    let halves = [panel([3.7, 10.0, 2.8], 2000.0), panel([4.3, 10.0, 2.8], 2000.0)];
    for (at, view) in [([2.0, 10.0, 1.2], [1.0, 0.0]), ([2.5, 9.0, 1.2], [1.0, 0.0]), ([4.0, 7.5, 1.7], [0.0, 1.0])] {
        let whole = source(&scene, &long, at, view);
        let parts: f64 = halves.iter().map(|l| source(&scene, l, at, view)).sum();
        assert!(whole > 0.0 && close(whole, parts, 0.03), "{at:?}: {whole} {parts}");
    }
    // Seen almost edge on, the luminous area counts as the smallest the rating knows:
    // the sum stays a number.
    let mut flat = hall();
    flat.lights = vec![panel([12.0, 10.0, 1.21], 3600.0)];
    let edge_on = source(&flat, &flat.lights[0], [2.0, 10.0, 1.2], [1.0, 0.0]);
    assert!(edge_on.is_finite() && edge_on >= 0.0, "{edge_on}");
}

#[test]
fn luminaires_outside_the_range_are_not_rated() {
    let mut scene = hall();
    let why = |scene: &Scene| {
        let glare = calculate(scene).glare.unwrap();
        assert!(glare.unrated.is_none() || (glare.seats.is_empty() && glare.ugr().is_none() && glare.meets().is_none()));
        glare.unrated
    };
    assert_eq!(why(&scene), Some(Unrated::NoLight));
    scene.lights = vec![panel([8.0, 10.0, 3.2], 3600.0)];
    assert_eq!(why(&scene), None);
    // Nothing known of one luminaire, or only its luminous flux, or no luminous area.
    scene.dark = 1;
    assert_eq!(why(&scene), Some(Unrated::Unknown));
    scene.dark = 0;
    scene.lights[0].estimated = true;
    assert_eq!(why(&scene), Some(Unrated::Unknown));
    scene.lights[0].estimated = false;
    scene.lights[0].size = [0.0; 2];
    assert_eq!(why(&scene), Some(Unrated::Unknown));
    // A spot of 60 mm and a luminous ceiling of 1.5 × 1.2 m.
    scene.lights[0].size = [0.06, 0.06];
    assert_eq!(why(&scene), Some(Unrated::Small));
    (scene.lights[0].size, scene.lights[0].round) = ([0.08, 0.08], true);
    assert_eq!(why(&scene), None);
    (scene.lights[0].size, scene.lights[0].round) = ([1.5, 1.2], false);
    assert_eq!(why(&scene), Some(Unrated::Large));
    scene.lights[0].size = [1.5, 1.0];
    assert_eq!(why(&scene), None);
    // One good luminaire beside a bad one does not make a rating.
    scene.lights.push(panel([8.0, 12.0, 3.2], 3600.0));
    scene.lights[0].size = [0.02, 0.02];
    assert_eq!(why(&scene), Some(Unrated::Small));
    scene.lights.truncate(1);
    // A luminaire that shines at the ceiling.
    scene.lights[0].size = [0.6, 0.6];
    let up = Photometry { symmetry: Symmetry::Axial, c: vec![0.0], gamma: vec![0.0, 85.0, 95.0, 180.0], cd: vec![0.0, 0.0, 300.0, 800.0], lamp_flux: 3000.0, absolute: true, lamps: 1, ..Photometry::default() };
    scene.lights[0].light = Shared::new(up);
    assert_eq!(why(&scene), Some(Unrated::Indirect));
    // Black surfaces: nothing to compare the luminaires with.
    scene.lights = vec![panel([8.0, 10.0, 3.2], 3600.0)];
    scene.reflectances = [0.0; 3];
    assert_eq!(why(&scene), Some(Unrated::Dark));
    // Every reason has a key and a sentence of its own.
    let all = [Unrated::NoLight, Unrated::Unknown, Unrated::Small, Unrated::Large, Unrated::Indirect, Unrated::Dark, Unrated::NoSeat];
    for (i, u) in all.iter().enumerate() {
        assert!(all[i + 1..].iter().all(|o| o.key() != u.key() && o.text() != u.text()) && u.text().starts_with("Glare is not rated: "));
    }
}

#[test]
fn a_room_without_observers_gets_seats_on_a_grid() {
    let mut scene = Scene::new("R", vec![[0.0, 0.0], [4.0, 0.0], [4.0, 3.0], [0.0, 3.0]], 2.8, &RoomLighting::default());
    let (places, assumed) = seats(&scene);
    assert!(assumed);
    // 4 × 3 m: three by two seats, seated, each looking four ways.
    let at: Vec<V3> = places.iter().map(|s| s.at).collect();
    assert_eq!(at.len(), 6);
    assert!(close(at[0][0], 4.0 / 6.0, 1e-9) && close(at[0][1], 0.75, 1e-9) && at.iter().all(|q| q[2] == 1.2), "{at:?}");
    assert!(places.iter().all(|s| s.id == 0 && s.views == vec![[1.0, 0.0], [0.0, 1.0], [-1.0, 0.0], [0.0, -1.0]]));
    // No seat inside a cabinet; a desk is no obstacle to the eyes above it.
    scene.solids = vec![Solid::at([4.0 / 6.0, 0.75], [1.0, 0.0], [0.8, 0.8], 0.0, 2.0, 0.5)];
    assert_eq!(seats(&scene).0.len(), 5);
    scene.solids = vec![Solid::at([4.0 / 6.0, 0.75], [1.0, 0.0], [0.8, 0.8], 0.0, 0.75, 0.5)];
    assert_eq!(seats(&scene).0.len(), 6);
    scene.solids.clear();
    // None behind an inner wall's footprint.
    scene.blockers = vec![[[1.9, 0.0], [2.1, 0.0], [2.1, 1.6], [1.9, 1.6]]];
    assert_eq!(seats(&scene).0.len(), 5);
    scene.blockers.clear();
    // A narrow room has its seats in the middle, however near the walls are.
    let narrow = Scene::new("N", vec![[0.0, 0.0], [0.6, 0.0], [0.6, 5.0], [0.0, 5.0]], 2.8, &RoomLighting::default());
    let (places, _) = seats(&narrow);
    assert_eq!(places.len(), 3);
    assert!(places.iter().all(|s| close(s.at[0], 0.3, 1e-9)));
    // A large hall has no more than 64, a room lower than seated eyes none.
    let large = Scene::new("L", vec![[0.0, 0.0], [60.0, 0.0], [60.0, 40.0], [0.0, 40.0]], 6.0, &RoomLighting::default());
    let count = seats(&large).0.len();
    assert!((40..=64).contains(&count), "{count}");
    let low = Scene::new("Low", vec![[0.0, 0.0], [4.0, 0.0], [4.0, 3.0], [0.0, 3.0]], 1.1, &RoomLighting::default());
    assert!(seats(&low).0.is_empty());
    let mut lit = low.clone();
    lit.lights = vec![panel([2.0, 1.5, 1.1], 1000.0)];
    assert_eq!(rate(&lit, &Radiosity::new(&lit), NOBODY).unwrap().unrated, Some(Unrated::NoSeat));
    // Observers replace the assumed seats: each looks one way.
    scene.eyes = vec![eye([1.0, 1.0, 1.7], [0.0, -1.0])];
    let (places, assumed) = seats(&scene);
    assert!(!assumed);
    assert_eq!(places, vec![Seat { id: 7, name: "Desk".into(), at: [1.0, 1.0, 1.7], views: vec![[0.0, -1.0]] }]);
}

#[test]
fn the_worst_seat_is_the_rating_of_the_room() {
    let mut scene = hall();
    scene.lights = (0..4).flat_map(|i| (0..4).map(move |j| panel([2.5 + i as f64 * 5.0, 2.5 + j as f64 * 5.0, 4.0], 4000.0))).collect();
    let glare = calculate(&scene).glare.unwrap();
    assert!(glare.assumed && glare.unrated.is_none() && glare.seats.len() > 40, "{}", glare.seats.len());
    let worst = glare.worst().unwrap();
    assert!(glare.seats.iter().all(|s| s.ugr <= worst.ugr));
    assert_eq!(glare.ugr(), Some(worst.ugr));
    // Matt panels without any shielding glare: well above what an office allows.
    assert!(worst.ugr > 19.0 && worst.ugr < 32.0, "{}", worst.ugr);
    // The room is symmetric: so are its seats.
    let mirrored = glare.seats.iter().find(|s| close(f64::from(s.at[0]), 20.0 - f64::from(glare.seats[0].at[0]), 1e-6) && s.at[1] == glare.seats[0].at[1]).unwrap();
    assert!((mirrored.ugr - glare.seats[0].ugr).abs() < 0.05, "{} {}", mirrored.ugr, glare.seats[0].ugr);
    // No limit, no verdict; with one, the rating is compared as it is written.
    assert_eq!((glare.limit, glare.meets()), (0.0, None));
    let with = |limit: f64| Glare { limit, ..glare.clone() }.meets();
    assert_eq!((with(worst.ugr + 0.04), with(worst.ugr + 1.0), with(worst.ugr - 0.11), with(worst.ugr - 3.0)), (Some(true), Some(true), Some(false), Some(false)));
    assert!(within(19.04, 19.0) && !within(19.06, 19.0) && within(18.0, 19.0));
    // The limit comes from the use of the room, or is typed.
    let office = RoomLighting { usage: "office".into(), ..Default::default() };
    assert_eq!(Scene::new("O", scene.outline.clone(), 4.0, &office).glare_limit, 19.0);
    assert_eq!(Scene::new("O", scene.outline.clone(), 4.0, &RoomLighting { glare: 22.0, ..office }).glare_limit, 22.0);
    // Cancelled: no rating.
    assert!(rate(&scene, &Radiosity::new(&scene), &|| true).is_none());
}

#[test]
fn observers_are_added_changed_and_removed() {
    let (mut prj, ri) = project();
    with_lang(Lang::En, || {
        // In the middle of the room, seated, looking along x.
        let id = add_observer(&mut prj, ri, None).unwrap();
        assert_eq!(prj.layout.enclosures[ri].observers, vec![Observer { id, name: String::new(), x: 2000.0, z: 1500.0, eye: 1200.0, angle: 0.0 }]);
        let second = add_observer(&mut prj, ri, Some([500.0, 2500.0])).unwrap();
        assert!(second != id && prj.ids_off_pages().contains(&id) && prj.ids_off_pages().contains(&second));
        assert_eq!((room_of_observer(&prj, second), room_of_observer(&prj, 99)), (Some(ri), None));
        assert_eq!(add_observer(&mut prj, ri, Some([5000.0, 1000.0])).unwrap_err(), "An observer has to stand in the floor plan of +R1");
        assert!(add_observer(&mut prj, 9, None).is_err());
        // Changed: standing, turned, named; a turn is kept below a full one.
        set_observer(&mut prj, ri, id, |o| (o.eye, o.angle, o.name) = (STANDING, 450.0, " Door ".into())).unwrap();
        let o = prj.layout.enclosures[ri].observers[0].clone();
        assert_eq!((o.eye, o.angle, observer_name(&o, 0), observer_name(&prj.layout.enclosures[ri].observers[1], 1)), (1700.0, 90.0, "Door".to_string(), "Observer 2".to_string()));
        // What does not pass is not kept.
        assert_eq!(set_observer(&mut prj, ri, id, |o| o.eye = 2800.0).unwrap_err(), "The eyes of an observer are at least 300 mm above the floor and below the ceiling at 2800 mm");
        assert!(set_observer(&mut prj, ri, id, |o| o.eye = 100.0).is_err() && set_observer(&mut prj, ri, id, |o| o.x = -10.0).is_err());
        assert!(set_observer(&mut prj, ri, id, |o| o.angle = f32::NAN).is_err());
        assert_eq!(prj.layout.enclosures[ri].observers[0], o);
        assert_eq!(set_observer(&mut prj, ri, 99, |_| {}).unwrap_err(), "No observer 99");
        // The scene has them as eyes: metres, the direction of view clockwise on the plan.
        let s = scene::scene(&prj, ri).unwrap();
        assert_eq!(s.eyes.len(), 2);
        assert_eq!((s.eyes[0].id, s.eyes[0].name.as_str(), s.eyes[0].at), (id, "Door", [2.0, 1.5, 1.7]));
        assert!(s.eyes[0].view[0].abs() < 1e-6 && close(s.eyes[0].view[1], 1.0, 1e-6));
        assert_eq!((s.eyes[1].name.as_str(), s.eyes[1].view), ("Observer 2", [1.0, 0.0]));
        // Anything of an observer makes another scene.
        let key = s.key();
        set_observer(&mut prj, ri, second, |o| o.angle = 10.0).unwrap();
        assert_ne!(scene::scene(&prj, ri).unwrap().key(), key);
        prj.layout.enclosures[ri].lighting.glare = 22.0;
        let limited = scene::scene(&prj, ri).unwrap();
        prj.layout.enclosures[ri].lighting.glare = 0.0;
        assert_ne!(limited.key(), scene::scene(&prj, ri).unwrap().key());
        // Removed.
        remove_observer(&mut prj, ri, id).unwrap();
        assert_eq!(remove_observer(&mut prj, ri, id).unwrap_err(), format!("No observer {id}"));
        assert_eq!(prj.layout.enclosures[ri].observers.len(), 1);
    });
}

#[test]
fn observers_are_kept_in_the_project_file() {
    let (mut prj, ri) = project();
    assert!(!serde_json::to_string(&prj.layout.enclosures[ri]).unwrap().contains("observers"));
    let id = add_observer(&mut prj, ri, Some([1000.0, 1000.0])).unwrap();
    set_observer(&mut prj, ri, id, |o| (o.angle, o.name) = (180.0, "Desk".into())).unwrap();
    prj.layout.enclosures[ri].lighting.glare = 22.0;
    let text = serde_json::to_string(&prj.layout.enclosures[ri]).unwrap();
    let back: Enclosure = serde_json::from_str(&text).unwrap();
    assert_eq!((&back.observers, back.lighting.glare), (&prj.layout.enclosures[ri].observers, 22.0));
}

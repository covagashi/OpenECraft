use super::*;
use crate::lighting::daylight::{self, direct, entering, first_light, from_sky, glow, sun_entering, Sky};
use crate::lighting::grid::Grid;
use crate::lighting::indirect::{self, Surface};
use crate::lighting::outside::Outside;
use crate::lighting::scene::{self, Scene};
use crate::lighting::sky::Standard;
use crate::lighting::{result, sun, RoomLighting};
use crate::model::lighting::Weather;
use crate::model::panel::{GeoReference, SitePlace};
use crate::panel::buildings as bld;
use crate::panel::{self, plot, Face};

fn fabric(transmittance: f32, openness: f32, lowered: f32) -> Blind {
    Blind { kind: BlindKind::Fabric, transmittance, openness, lowered, ..Blind::USUAL }
}

fn slats(width: f32, spacing: f32, angle: f32, reflectance: f32) -> Blind {
    Blind { kind: BlindKind::Slats, width, spacing, angle, reflectance, ..Blind::USUAL }
}

fn screen(b: Blind) -> Screen {
    Screen::of(&b).unwrap()
}

/// A room of 4 × 4 × 3 m with a window in the wall along x at z = 0, 1 m wide from x = 1
/// and from 1 m to 2 m above the floor, with the blind `blind`, under the sky of day 80
/// with the sun towards `sun`.
fn room(sun: V3, weather: Weather, blind: Option<Blind>) -> Scene {
    let mut s = Scene::new("R", vec![[0.0, 0.0], [4.0, 0.0], [4.0, 4.0], [0.0, 4.0]], 3.0, &RoomLighting::default());
    s.maintenance = 1.0;
    s.windows.push(Window { id: 1, corners: [[1.0, 0.0, 1.0], [2.0, 0.0, 1.0], [2.0, 0.0, 2.0], [1.0, 0.0, 2.0]], normal: [0.0, 1.0, 0.0], passes: 0.5, open: true, depth: 0.0, screen: blind.and_then(|b| Screen::of(&b)) });
    s.sky = Some(Sky::At(Standard::new(weather, sun, 80)));
    s
}

/// Towards a sun that stands `height` degrees high straight before the window of [`room`].
fn before(height: f64) -> V3 {
    let (up, flat) = height.to_radians().sin_cos();
    [0.0, -flat, up]
}

fn sky_of(s: &Scene) -> Sky {
    s.sky.unwrap()
}

#[test]
fn two_flat_slats_see_each_other_as_two_parallel_strips() {
    for (width, spacing) in [(25.0, 20.0), (80.0, 70.0), (10.0, 30.0), (50.0, 5.0)] {
        let ratio: f64 = spacing / width;
        let [between, top, under] = views(width, spacing, 0.0);
        assert!((between - ((1.0 + ratio * ratio).sqrt() - ratio)).abs() < 1e-12, "{width} / {spacing}: {between}");
        // What does not land on the other slat leaves to both sides alike.
        assert!((top - under).abs() < 1e-12 && (between + top + under - 1.0).abs() < 1e-12);
    }
    // Tilted with the outer edge down, a top sees more of the outside and less of the
    // room; all of what leaves it still goes somewhere.
    for tilt in [10.0f64, 30.0, 45.0, 60.0, 80.0] {
        let [between, top, under] = views(25.0, 20.0, tilt.to_radians());
        assert!(top < under && (between + top + under - 1.0).abs() < 1e-12 && top >= 0.0, "{tilt}: {between} {top} {under}");
        // Tilted the other way it is the other way round.
        let [other, down, up] = views(25.0, 20.0, -tilt.to_radians());
        assert!((other - between).abs() < 1e-12 && (down - under).abs() < 1e-12 && (up - top).abs() < 1e-12);
    }
    // By hand for 25 mm slats 20 mm apart at 45°: the diagonals are 41.62 and 17.83 mm.
    let [between, top, under] = views(25.0, 20.0, 45f64.to_radians());
    assert!((between - 0.389).abs() < 1e-3 && (top - 0.0676).abs() < 1e-3 && (under - 0.5434).abs() < 1e-3, "{between} {top} {under}");
}

#[test]
fn slats_pass_the_sun_below_their_cut_off_angle_and_none_above() {
    // Flat slats 25 mm wide and 20 mm apart: the sun passes below atan 0.8 = 38.7°.
    let flat = screen(slats(25.0, 20.0, 0.0, 0.7));
    for (slope, straight) in [(0.0, 1.0), (0.4, 0.5), (-0.4, 0.5), (0.8, 0.0), (1.0, 0.0), (5.0, 0.0)] {
        assert!((flat.passed(slope).straight - straight).abs() < 1e-12, "{slope}");
    }
    // Tilted by 45° the light along the slats passes whole, from below; from above
    // the cut-off is at 7.5°.
    let tilted = screen(slats(25.0, 20.0, 45.0, 0.7));
    assert!((tilted.passed(-1.0).straight - 1.0).abs() < 1e-12);
    let cut_off = 20.0 / (25.0 * 0.5f64.sqrt()) - 1.0;
    assert!((cut_off.atan().to_degrees() - 7.5).abs() < 0.1);
    assert!(tilted.passed(cut_off - 0.01).straight > 0.0 && tilted.passed(cut_off + 1e-9).straight == 0.0 && tilted.passed(1.0).straight == 0.0);
    // In a window: the direction of the light, seen along the slats.
    let w = &room(before(45.0), Weather::Clear, None).windows[0];
    assert!((slope(w, before(45.0).map(|k| -k)) - 1.0).abs() < 1e-12 && (slope(w, before(20.0).map(|k| -k)) - 20f64.to_radians().tan()).abs() < 1e-12);
    // From the side the sun stands steeper between the slats than it stands high.
    let aside = [-0.5, -0.5, 0.5f64.sqrt()];
    assert!((slope(w, aside.map(|k| -k)) - 2f64.sqrt()).abs() < 1e-12);
    assert!((slope(w, [0.0, 0.6, 0.8]) + 0.8 / 0.6).abs() < 1e-12);
    assert!((flat.straight(w, before(20.0).map(|k| -k)) - (1.0 - 1.25 * 20f64.to_radians().tan())).abs() < 1e-12);
}

#[test]
fn what_slats_stop_they_scatter_up_and_down() {
    // Black slats scatter nothing.
    let black = screen(slats(25.0, 20.0, 45.0, 0.0)).passed(1.0);
    assert_eq!((black.straight, black.up, black.down), (0.0, 0.0, 0.0));
    // By hand at 45° and a reflectance of 0.7, the sun from above on the tops: of what
    // leaves a top 0.068 goes up into the room, 0.389 to the slat above, whose
    // underside sends 0.543 of it down.
    let got = screen(slats(25.0, 20.0, 45.0, 0.7)).passed(1.0);
    assert!(got.straight == 0.0 && (got.up - 0.051).abs() < 2e-3 && (got.down - 0.112).abs() < 2e-3, "{got:?}");
    // Flat slats send the sun from above up to the ceiling, the light of the ground
    // down, each as the other mirrored.
    let flat = screen(slats(25.0, 20.0, 0.0, 0.7));
    let (above, below) = (flat.passed(1.0), flat.passed(-1.0));
    assert!(above.up > 2.0 * above.down && above.down > 0.0 && (above.up - below.down).abs() < 1e-12 && (above.down - below.up).abs() < 1e-12, "{above:?}");
    // Never more comes in than came.
    for tilt in [-80.0, -45.0, 0.0, 30.0, 45.0, 89.0] {
        for k in -40..=40 {
            let got = screen(slats(25.0, 20.0, tilt, 0.99)).passed(f64::from(k) / 4.0);
            assert!(got.straight >= 0.0 && got.up >= 0.0 && got.down >= 0.0 && got.all() <= 1.0 + 1e-12, "{tilt} {k}: {got:?}");
        }
    }
}

#[test]
fn closed_slats_let_nothing_through() {
    for (width, spacing) in [(20.0, 20.0), (25.0, 20.0)] {
        let closed = screen(slats(width, spacing, 90.0, 0.7));
        for k in -12..=12 {
            assert_eq!(closed.passed(f64::from(k) / 3.0).all(), 0.0, "{width} {k}");
        }
    }
    // Slats narrower than their distance leave a gap even when they stand upright.
    let gap = screen(slats(15.0, 20.0, 90.0, 0.7)).passed(0.0);
    assert!((gap.straight - 0.25).abs() < 1e-9, "{gap:?}");
}

#[test]
fn a_fabric_passes_the_share_of_its_openings_and_scatters_the_rest() {
    let got = screen(fabric(0.3, 0.1, 1.0));
    for slope in [-2.0, 0.0, 0.5, 7.0] {
        let p = got.passed(slope);
        assert!((p.straight - 0.1).abs() < 1e-7 && (p.up - 0.1).abs() < 1e-7 && (p.down - 0.1).abs() < 1e-7 && (p.all() - 0.3).abs() < 1e-7, "{p:?}");
    }
    // Up, a blind is none; lowered it covers the upper part of its window.
    assert!(Screen::of(&fabric(0.3, 0.1, 0.0)).is_none());
    let half = screen(fabric(0.3, 0.1, 0.25));
    assert!(half.edge() == 0.75 && half.covers(0.8) && half.covers(0.75) && !half.covers(0.7));
    assert!(half.key() != got.key() && got.key() != screen(slats(25.0, 20.0, 45.0, 0.7)).key());
}

#[test]
fn a_fabric_that_is_all_openings_lowers_every_value_by_what_it_passes() {
    let towards = before(45.0);
    let (open, sieve) = (room(towards, Weather::Clear, None), room(towards, Weather::Clear, Some(fabric(0.2, 0.2, 1.0))));
    let grid = Grid { origin: [0.25, 0.25], step: [0.5, 0.5], nx: 8, nz: 8, inside: vec![true; 64] };
    let (free, behind) = (direct(&open, sky_of(&open), &grid), direct(&sieve, sky_of(&sieve), &grid));
    let share = f64::from(0.2f32);
    assert!(free.iter().all(|v| *v > 0.0) && free.iter().cloned().fold(0.0, f64::max) > 10_000.0);
    for (a, b) in free.iter().zip(&behind) {
        assert!((b - share * a).abs() < 1e-9 * a, "{b} behind the fabric, {a} without");
    }
    // The sunbeam still passes its openings, the patch stays, and the reflected light
    // is lower by the same share.
    let w = &sieve.windows[0];
    assert!((sun::shines(&sieve, w, [1.5, 1.5, 0.0], towards) - share * sun::shines(&open, &open.windows[0], [1.5, 1.5, 0.0], towards)).abs() < 1e-12);
    assert_eq!(sun::patches(&sieve), sun::patches(&open));
    let (c_open, c_sieve) = (result::calculate(&open), result::calculate(&sieve));
    assert!((c_sieve.average - share * c_open.average).abs() < 1e-6 * c_open.average && (c_sieve.surfaces[0] - share * c_open.surfaces[0]).abs() < 1e-6 * c_open.surfaces[0], "{} of {}", c_sieve.average, c_open.average);
}

#[test]
fn a_fabric_without_openings_takes_the_sun_and_shines_itself() {
    let towards = before(45.0);
    let (open, shut) = (room(towards, Weather::Clear, None), room(towards, Weather::Clear, Some(fabric(0.3, 0.0, 1.0))));
    let (w, sky) = (&shut.windows[0], sky_of(&shut));
    // No beam and no patch.
    assert_eq!(sun::shines(&shut, w, [1.5, 1.5, 0.0], towards), 0.0);
    assert!(sun::patches(&shut).is_empty() && sun::arrives(&shut, w, [1.5, 1.5, 0.0], towards) > 0.0);
    // What comes in is 0.3 of what came without it, of the sky and of the sun.
    let (around, free) = (Outside::new(&shut, sky), Outside::new(&open, sky));
    let share = f64::from(0.3f32);
    assert!((entering(&around, w) - share * entering(&free, &open.windows[0])).abs() < 1e-9 * entering(&around, w));
    assert!((sun_entering(&shut, sky, w) - share * sun_entering(&open, sky, &open.windows[0])).abs() < 1e-9 * sun_entering(&shut, sky, w));
    // The fabric glows alike up and down: half of what lands on it and comes through.
    let [up, down] = glow(&around, w);
    let on_it = entering(&free, &open.windows[0]) + sun_entering(&open, sky, &open.windows[0]);
    assert!((up - down).abs() < 1e-9 * up && (up + down - share * on_it).abs() < 1e-6 * on_it, "{up} and {down} of {on_it}");
    // The floor before the window is lit by it, without the sharp edge of a patch.
    let grid = Grid { origin: [1.5, 0.25], step: [0.25, 0.25], nx: 1, nz: 12, inside: vec![true; 12] };
    let mut on_floor = shut.clone();
    on_floor.plane = 0.0;
    let lit = direct(&on_floor, sky, &grid);
    assert!(lit.iter().all(|v| *v > 0.0) && lit[5] < 2.0 * lit[3] && lit[5] < 2000.0, "{lit:?}");
    // The places of the room alone come close to what comes in.
    let all = indirect::patches(&shut);
    let raw: f64 = all.iter().map(|p| from_sky(&shut, sky, [0, 1, 2].map(|k| p.centre[k] + p.normal[k] * 1e-4), p.normal) * p.area).sum();
    assert!((raw - (up + down)).abs() < 0.1 * (up + down), "{raw} of {}", up + down);
}

#[test]
fn a_blind_half_lowered_shades_the_upper_half_of_its_window() {
    let towards = before(45.0);
    let (open, half) = (room(towards, Weather::Clear, None), room(towards, Weather::Clear, Some(fabric(0.0, 0.0, 0.5))));
    let (w, sky) = (&half.windows[0], sky_of(&half));
    // The patch is that of the lower half: 0.5 m of the 1 m the window throws.
    let all = sun::patches(&half);
    assert_eq!(all.len(), 1);
    let z: Vec<f64> = all[0].iter().map(|c| c[1]).collect();
    assert!((z.iter().cloned().fold(f64::INFINITY, f64::min) - 1.0).abs() < 1e-9 && (z.iter().cloned().fold(0.0, f64::max) - 1.5).abs() < 1e-9, "{all:?}");
    let through = sun::arrives(&half, w, [1.5, 1.25, 0.0], towards);
    assert!(through > 0.0 && sun::shines(&half, w, [1.5, 1.25, 0.0], towards) == through && sun::shines(&half, w, [1.5, 1.75, 0.0], towards) == 0.0);
    // Half of the light comes in, of the sky and of the sun, and nothing glows.
    let (around, free) = (Outside::new(&half, sky), Outside::new(&open, sky));
    assert!((entering(&around, w) - 0.5 * entering(&free, &open.windows[0])).abs() < 1e-9 * entering(&around, w));
    assert!((sun_entering(&half, sky, w) - 0.5 * sun_entering(&open, sky, &open.windows[0])).abs() < 1e-9 * sun_entering(&half, sky, w));
    assert_eq!(glow(&around, w), [0.0; 2]);
    assert_eq!(covered(w), Some([[1.0, 0.0, 1.5], [2.0, 0.0, 1.5], [2.0, 0.0, 2.0], [1.0, 0.0, 2.0]]));
    assert!(covered(&open.windows[0]).is_none() && result::calculate(&half).blinds.len() == 1 && result::calculate(&open).blinds.is_empty());
    // A point sees the sky through the lower half only.
    let (p, n) = ([1.5, 2.0, 0.8], [0.0, 0.0, 1.0]);
    let mut lower = open.clone();
    lower.windows[0].corners[2][2] = 1.5;
    lower.windows[0].corners[3][2] = 1.5;
    assert!((from_sky(&half, sky, p, n) - from_sky(&lower, sky, p, n)).abs() < 1e-9 * from_sky(&half, sky, p, n));
}

#[test]
fn slats_send_the_sun_to_the_ceiling() {
    let towards = before(45.0);
    let open = room(towards, Weather::Clear, None);
    // Flat slats below the sun's cut-off: no beam, no patch, and what they stop goes up
    // more than down.
    let flat = room(towards, Weather::Clear, Some(slats(25.0, 20.0, 0.0, 0.7)));
    let (w, sky) = (&flat.windows[0], sky_of(&flat));
    assert!(sun::patches(&flat).is_empty() && sun::shines(&flat, w, [1.5, 1.5, 0.0], towards) == 0.0);
    let [up, down] = glow(&Outside::new(&flat, sky), w);
    assert!(up > 1.5 * down && down > 0.0, "{up} up, {down} down");
    // Of the first light the ceiling gets more than the floor, which has nearly all
    // of it through the open window.
    let all = indirect::patches(&flat);
    let on = |s: &Scene, surface: Surface| first_light(s, sky, &all).iter().zip(&all).filter(|(_, p)| p.surface == surface).map(|(e, p)| e * p.area).sum::<f64>();
    assert!(on(&flat, Surface::Ceiling) > 1.5 * on(&flat, Surface::Floor) && on(&open, Surface::Floor) > 5.0 * on(&open, Surface::Ceiling), "{} and {}", on(&flat, Surface::Ceiling), on(&open, Surface::Ceiling));
    assert!(on(&flat, Surface::Floor) < 0.2 * on(&open, Surface::Floor), "{} of {}", on(&flat, Surface::Floor), on(&open, Surface::Floor));
    // A low sun passes between them: its patch is back, dimmer by what they stop.
    let low = before(10.0);
    let (bare, passing) = (room(low, Weather::Clear, None), room(low, Weather::Clear, Some(slats(25.0, 20.0, 0.0, 0.7))));
    let share = 1.0 - 1.25 * 10f64.to_radians().tan();
    let at = [1.5, 3.9, 1.0];
    assert!(sun::patches(&passing) == sun::patches(&bare) && (sun::shines(&passing, &passing.windows[0], at, low) - share * sun::shines(&bare, &bare.windows[0], at, low)).abs() < 1e-12);
    // Under an overcast sky the room is darker with them than without.
    let (grey, grey_flat) = (room(towards, Weather::Overcast, None), room(towards, Weather::Overcast, Some(slats(25.0, 20.0, 45.0, 0.7))));
    let (a, b) = (result::calculate(&grey), result::calculate(&grey_flat));
    assert!(b.average > 0.02 * a.average && b.average < 0.6 * a.average && b.sunlit.is_empty(), "{} of {}", b.average, a.average);
}

/// A house in Berlin with the room +R1 of 6 × 4 m and a window in its rear wall, which
/// looks south; gives the room and the item of the window.
fn house() -> (Project, usize, u64) {
    let mut prj = Project::default();
    let b = bld::add_building(&mut prj, "+B1").unwrap();
    let level = prj.layout.buildings[b].levels[0].id;
    let ri = bld::add_room(&mut prj, "+R1", Some(level)).unwrap();
    let e = &mut prj.layout.enclosures[ri];
    (e.width, e.depth) = (6000.0, 4000.0);
    e.site = Some(SitePlace { x: 0.0, z: 0.0, angle: 0.0 });
    panel::add_opening(&mut prj, ri, Opening::Window, Face::Wall(0), None, Some((2400.0, 1400.0)), None).unwrap();
    plot::set_reference(&mut prj, Some(GeoReference { north: 180.0, latitude: Some(52.5), longitude: Some(13.4), ..GeoReference::default() })).unwrap();
    let id = daylight::panes(&prj, ri)[0].id;
    (prj, ri, id)
}

#[test]
fn a_window_gets_a_blind_that_is_changed_checked_and_taken_away() {
    let (mut prj, ri, id) = house();
    assert!(of_window(&prj, id).is_none() && daylight::panes(&prj, ri)[0].blind.is_none());
    // A new blind is all the way down; a common one says what it is made of.
    set(&mut prj, id, None, &Change::default()).unwrap();
    assert_eq!(of_window(&prj, id), Some(Blind { item: id, ..Blind::USUAL }));
    set(&mut prj, id, Some("Venetian_25"), &Change { lowered: Some(0.5), angle: Some(30.0), ..Change::default() }).unwrap();
    let b = of_window(&prj, id).unwrap();
    assert_eq!((b.kind, b.lowered, b.width, b.spacing, b.angle, b.reflectance), (BlindKind::Slats, 0.5, 25.0, 20.0, 30.0, 0.7));
    assert_eq!(daylight::panes(&prj, ri)[0].blind, Some(b));
    // Another common blind keeps how far it is lowered.
    set(&mut prj, id, Some("blackout"), &Change::default()).unwrap();
    let b = of_window(&prj, id).unwrap();
    assert_eq!((b.kind, b.lowered, b.transmittance, b.openness), (BlindKind::Fabric, 0.5, 0.0, 0.0));
    assert_eq!(prj.layout.enclosures[ri].blinds.len(), 1);
    // What cannot be is refused and changes nothing.
    for bad in [
        Change { lowered: Some(1.5), ..Change::default() },
        Change { lowered: Some(-0.1), ..Change::default() },
        Change { transmittance: Some(1.2), ..Change::default() },
        Change { transmittance: Some(0.2), openness: Some(0.3), ..Change::default() },
        Change { width: Some(0.0), ..Change::default() },
        Change { spacing: Some(900.0), ..Change::default() },
        Change { angle: Some(120.0), ..Change::default() },
        Change { reflectance: Some(1.0), ..Change::default() },
    ] {
        assert!(set(&mut prj, id, None, &bad).is_err(), "{bad:?}");
    }
    assert!(set(&mut prj, id, Some("curtain"), &Change::default()).is_err() && set(&mut prj, id + 999, None, &Change::default()).is_err());
    assert_eq!(of_window(&prj, id), Some(b));
    // It is kept with the project.
    let text = serde_json::to_string(&prj.layout.enclosures[ri].blinds).unwrap();
    assert!(text.contains("\"kind\":\"fabric\"") && serde_json::from_str::<Vec<Blind>>(&text).unwrap() == vec![b], "{text}");
    assert_eq!(serde_json::from_str::<Blind>("{\"item\":7,\"kind\":\"slats\"}").unwrap(), Blind { item: 7, kind: BlindKind::Slats, ..Blind::USUAL });
    // The names and keys of kinds and common blinds.
    assert_eq!((key(BlindKind::Slats), name(BlindKind::Fabric), from_key(" SLATS "), from_key("glass")), ("slats", "Fabric", Some(BlindKind::Slats), None));
    assert!(PRESETS.iter().all(|p| checked(&p.2).is_ok() && p.2.lowered == 1.0) && PRESETS.iter().map(|p| p.0).collect::<std::collections::BTreeSet<_>>().len() == PRESETS.len());
    assert_eq!(Change::to(&b).lowered, Some(0.5));
    remove(&mut prj, id).unwrap();
    assert!(of_window(&prj, id).is_none() && prj.layout.enclosures[ri].blinds.is_empty() && remove(&mut prj, id + 999).is_err());
}

#[test]
fn only_a_moment_has_the_blinds_of_a_room() {
    let (mut prj, ri, id) = house();
    sun::set_moment(&mut prj, Some([3, 21]), Some(12.0), None, Some(Weather::Clear)).unwrap();
    let bare = daylight::calculate_at_moment(&prj, ri).unwrap();
    let factor = daylight::calculate(&prj, ri).unwrap();
    let key = scene::moment(&prj, ri).unwrap().key();
    assert!(!bare.sunlit.is_empty() && bare.maximum > 10_000.0, "{} lx", bare.maximum);
    // A blackout blind all the way down: the room is dark at the moment.
    set(&mut prj, id, Some("blackout"), &Change::default()).unwrap();
    let scene = scene::moment(&prj, ri).unwrap();
    assert!(scene.windows[0].screen == Screen::of(&of_window(&prj, id).unwrap()) && scene.key() != key);
    let dark = daylight::calculate_at_moment(&prj, ri).unwrap();
    assert!(dark.maximum == 0.0 && dark.sunlit.is_empty());
    // The daylight factor is that of the window without it, and so are the hours of sun.
    assert!(scene::daylight(&prj, ri).unwrap().windows[0].screen.is_none() && daylight::windows(&prj, ri, false)[0].screen.is_none() && daylight::windows(&prj, ri, true)[0].screen.is_some());
    assert_eq!(daylight::calculate(&prj, ri).unwrap().values, factor.values);
    assert!(sun::hours(&prj, ri, 3, 21).unwrap() > 6.0);
    // Half lowered, a venetian blind takes the sun off the upper half and brightens the
    // ceiling with it; pulled up it is as if there were none.
    set(&mut prj, id, Some("venetian_25"), &Change { lowered: Some(0.5), ..Change::default() }).unwrap();
    let half = daylight::calculate_at_moment(&prj, ri).unwrap();
    assert!(half.average < bare.average && half.average > 0.3 * bare.average && !half.sunlit.is_empty(), "{} of {} lx", half.average, bare.average);
    set(&mut prj, id, None, &Change { lowered: Some(0.0), ..Change::default() }).unwrap();
    assert!(scene::moment(&prj, ri).unwrap().key() == key && daylight::calculate_at_moment(&prj, ri).unwrap().values == bare.values);
}

#[test]
fn a_roof_window_keeps_its_blind_itself() {
    let (mut prj, _, _) = house();
    let b = 0;
    prj.layout.buildings[b].roofs.push(crate::model::panel::Roof::default());
    prj.layout.buildings[b].roofs[0].windows.push(crate::model::panel::RoofWindow { id: 900, x: 3000.0, z: 2000.0, width: 780.0, length: 1180.0, ..Default::default() });
    set(&mut prj, 900, Some("screen"), &Change { lowered: Some(0.75), ..Change::default() }).unwrap();
    let kept = prj.layout.buildings[b].roofs[0].windows[0].blind.unwrap();
    assert_eq!((kept.item, kept.kind, kept.lowered, kept.openness), (900, BlindKind::Fabric, 0.75, 0.05));
    assert!(of_window(&prj, 900) == Some(kept) && prj.layout.enclosures.iter().all(|e| e.blinds.is_empty()));
    remove(&mut prj, 900).unwrap();
    assert!(prj.layout.buildings[b].roofs[0].windows[0].blind.is_none());
}

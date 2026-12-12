use super::*;
use crate::lighting::blind::Screen;
use crate::lighting::indirect::{len, sub};
use crate::lighting::scene::{Eye, Window};
use crate::lighting::sky::Standard;
use crate::lighting::RoomLighting;
use crate::model::lighting::{Blind, BlindKind, Weather};

/// A black room of 4 × 4 × 3 m with a window 2 m wide in the wall along x at z = 0,
/// from 1.2 m to 2.7 m above the floor, under the clear sky of day 80 with the sun
/// towards `sun`, and with `blind` at the window.
fn room(sun: V3, blind: Option<Blind>) -> Scene {
    let mut s = Scene::new("R", vec![[0.0, 0.0], [4.0, 0.0], [4.0, 4.0], [0.0, 4.0]], 3.0, &RoomLighting::default());
    s.reflectances = [0.0; 3];
    s.maintenance = 1.0;
    let screen = blind.and_then(|b| Screen::of(&b));
    s.windows.push(Window { id: 1, corners: [[1.0, 0.0, 1.2], [3.0, 0.0, 1.2], [3.0, 0.0, 2.7], [1.0, 0.0, 2.7]], normal: [0.0, 1.0, 0.0], passes: 0.6, open: true, depth: 0.0, screen });
    s.sky = Some(Sky::At(Standard::new(Weather::Clear, sun, 80)));
    s
}

/// Towards a sun `height` degrees high, straight before the window or straight behind
/// the room.
fn sun(height: f64, before: bool) -> V3 {
    let (up, flat) = height.to_radians().sin_cos();
    [0.0, if before { -flat } else { flat }, up]
}

/// Someone 1 m from the window, the eyes at the height of its sill, who looks `view`.
fn seat(view: [f64; 2]) -> Seat {
    Seat { id: 0, name: String::new(), at: [2.0, 1.0, 1.2], views: vec![view] }
}

fn glare_at(s: &Scene, seat: &Seat) -> SeatGlare {
    let around = Outside::new(s, s.sky.unwrap());
    let glows: Vec<[f64; 2]> = s.windows.iter().map(|w| daylight::glow(&around, w)).collect();
    seat_glare(s, &around, &glows, &Radiosity::unlit(s), seat).unwrap()
}

#[test]
fn the_probability_has_the_constants_of_evalglare_and_its_classes_those_of_wienold() {
    // 5.87e-5 · 2000 + 0.159 without a glare source; with Σ L²ω/P² = 1e7 at 1000 lx
    // 0.0587 + 0.159 + 0.092 · log10(1 + 1e7 / 1000^1.87).
    assert!((probability(2000.0, 0.0) - 0.2764).abs() < 1e-9);
    assert!((probability(1000.0, 1e7) - 0.347_175).abs() < 1e-5);
    assert_eq!((probability(0.0, 1e9), probability(1e5, 1e12)), (0.0, 1.0));
    assert!((simplified(3000.0) - 0.3706).abs() < 1e-9 && simplified(0.0) == 0.0);
    let classes = [0.2, 0.35, 0.36, 0.40, 0.44, 0.45, 0.46, 1.0].map(Class::of);
    use Class::*;
    assert_eq!(classes, [Imperceptible, Imperceptible, Perceptible, Perceptible, Disturbing, Disturbing, Intolerable, Intolerable]);
    assert!((sun_angle() - 6.8018e-5).abs() < 1e-8);
}

#[test]
fn the_position_index_is_guths_above_the_line_of_sight_and_iwatas_below() {
    assert!((position_index(1.0, 0.0, 0.0) - 1.0).abs() < 1e-9);
    // 30° to the side in the height of the eyes: Guth with τ = 90°.
    let (sin, cos) = 30f64.to_radians().sin_cos();
    assert!((position_index(cos, sin, 0.0) - 1.468_14).abs() < 1e-4);
    // 30° straight below the line of sight: β = atan(tan 30° · √1.3225) = 33.58°.
    assert!((position_index(cos, 0.0, -sin) - 1.575_83).abs() < 1e-4);
    // Below the line of sight a source disturbs less than as far above it.
    assert!(position_index(cos, 0.0, -sin) < position_index(cos, 0.0, sin));
    // Nearly straight above: at most 16.
    assert_eq!(position_index(0.01, 0.0, 1.0), 16.0);
}

#[test]
fn one_window_and_one_seat_against_a_sum_over_the_window() {
    // The sun stands behind the room: only the sky is seen, every piece of it above the
    // eyes. A sum over 600 × 450 pieces of the window, independent of its cells.
    let s = room(sun(40.0, false), None);
    let sky = s.sky.unwrap();
    let eye = [2.0, 1.0, 1.2];
    let n = [0.0, -1.0, 0.0];
    let guth = |sigma: f64, tau: f64| ((35.2 - 0.31889 * tau - 1.22 * (-2.0 * tau / 9.0).exp()) * 1e-3 * sigma + (21.0 + 0.26667 * tau - 0.002963 * tau * tau) * 1e-5 * sigma * sigma).exp().min(16.0);
    let (across, up) = (600, 450);
    let (mut lux, mut sum) = (0.0, 0.0);
    for i in 0..across {
        for j in 0..up {
            let at = [1.0 + 2.0 * (i as f64 + 0.5) / across as f64, 0.0, 1.2 + 1.5 * (j as f64 + 0.5) / up as f64];
            let d = sub(at, eye);
            let r = len(d);
            let dir = d.map(|k| k / r);
            let angle = (2.0 / across as f64) * (1.5 / up as f64) * dir[1].abs() / (r * r);
            let luminance = 0.6 * sky.radiance(dir) / PI;
            let cos = dot(dir, n);
            lux += luminance * cos * angle;
            let (sigma, tau) = (cos.acos().to_degrees(), dir[0].abs().atan2(dir[2]).to_degrees());
            sum += luminance * luminance * angle / guth(sigma, tau).powi(2);
        }
    }
    let got = glare_at(&s, &seat([0.0, -1.0]));
    assert!(!got.sun && (got.eye - lux).abs() < 0.01 * lux, "{} lx for {lux}", got.eye);
    let dgp = 5.87e-5 * lux + 0.092 * (1.0 + sum / lux.powf(1.87)).log10() + 0.159;
    assert!((got.dgp - dgp).abs() < 0.005, "{} for {dgp}", got.dgp);
    assert!(got.dgp > 0.2 && got.class() <= Class::Disturbing, "{}", got.dgp);
}

#[test]
fn a_seat_that_turns_its_back_to_the_window_sees_no_glare_source() {
    let s = room(sun(40.0, false), None);
    let (facing, back) = (glare_at(&s, &seat([0.0, -1.0])), glare_at(&s, &seat([0.0, 1.0])));
    // In a black room nothing reaches eyes turned away from the window.
    assert_eq!((back.eye, back.dgp, back.class()), (0.0, 0.0, Class::Imperceptible));
    assert!(facing.dgp > back.dgp + 0.1);
    // Looking along the wall the window lies beside the line of sight: less glare.
    let side = glare_at(&s, &seat([1.0, 0.0]));
    assert!(side.eye > 0.0 && side.dgp < facing.dgp, "{} {}", side.dgp, facing.dgp);
}

#[test]
fn the_sun_in_the_field_of_view_is_intolerable() {
    // The sun 20° high straight before the window reaches the eyes 1 m behind it.
    let s = room(sun(20.0, true), None);
    let facing = glare_at(&s, &seat([0.0, -1.0]));
    assert!(facing.sun && facing.dgp == 1.0 && facing.class() == Class::Intolerable, "{facing:?}");
    // Turned to the side the sun is beside the eyes: not seen, and less glare.
    let side = glare_at(&s, &seat([1.0, 0.0]));
    assert!(!side.sun && side.dgp < facing.dgp, "{side:?}");
}

#[test]
fn a_lowered_blind_takes_the_class_down() {
    let fabric = Blind { kind: BlindKind::Fabric, transmittance: 0.05, openness: 0.0, lowered: 1.0, ..Blind::USUAL };
    let (bare, behind) = (room(sun(20.0, true), None), room(sun(20.0, true), Some(fabric)));
    let (open, shaded) = (glare_at(&bare, &seat([0.0, -1.0])), glare_at(&behind, &seat([0.0, -1.0])));
    assert!(!shaded.sun && shaded.eye < 0.2 * open.eye && shaded.class() < open.class(), "{shaded:?}");
}

#[test]
fn the_glare_of_a_moment_is_rated_at_the_observers_and_else_at_assumed_seats() {
    let mut s = room(sun(20.0, true), None);
    let assumed = rate(&s, &Radiosity::unlit(&s), &|| false).unwrap();
    assert!(assumed.assumed && !assumed.seats.is_empty() && assumed.worst().unwrap().class() == Class::Intolerable);
    s.eyes.push(Eye { id: 7, name: "Desk".into(), at: [2.0, 3.0, 1.2], view: [1.0, 0.0] });
    let rated = rate(&s, &Radiosity::unlit(&s), &|| false).unwrap();
    assert!(!rated.assumed && rated.seats.len() == 1 && rated.of(7).is_some_and(|g| g.name == "Desk" && g.view == [1.0, 0.0]));
    // Without the sky of a moment nothing is rated; a cancelled rating gives nothing.
    s.sky = Some(Sky::Overcast);
    assert_eq!(rate(&s, &Radiosity::unlit(&s), &|| false), Some(WindowGlare::default()));
    s.sky = Some(Sky::At(Standard::new(Weather::Clear, sun(20.0, true), 80)));
    assert_eq!(rate(&s, &Radiosity::unlit(&s), &|| true), None);
}

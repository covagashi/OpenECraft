use super::*;

fn part(number: &str, description: &str, current: &str, tech: &str) -> Part {
    Part { number: number.into(), description: description.into(), current: current.into(), tech_data: tech.into(), ..Default::default() }
}

fn mcb(letter: &str, rated: f32) -> Protection {
    Protection::of_part(&part("X.MCB", "", &format!("{rated} A"), &format!("Characteristic: {letter}")), FnKind::Breaker1).unwrap()
}

#[test]
fn data_from_the_parts() {
    let p = Protection::of_part(&part("GEN.MCB-1P-B10", "Miniature circuit breaker 1P B10", "10 A", ""), FnKind::Breaker1).unwrap();
    assert_eq!((p.characteristic, p.rated, p.breaking, p.instantaneous), (Characteristic::B, 10.0, None, (3.0, 5.0)));
    let p = Protection::of_part(&part("X.Y", "Breaker D16", "16 A", "Characteristic: K\nBreaking capacity: 6 kA"), FnKind::Breaker1).unwrap();
    assert_eq!((p.characteristic, p.breaking), (Characteristic::K, Some(6.0)));
    let p = Protection::of_part(&part("X.Y", "", "16 A", "Icu: 25 kA"), FnKind::Breaker3).unwrap();
    assert_eq!((p.characteristic, p.breaking), (Characteristic::C, Some(25.0)));
    // Several stated: the smallest, as the wizard reads it.
    let p = Protection::of_part(&part("X.Y", "", "16 A", "Icu: 50 kA (230 V), 25 kA (400 V)"), FnKind::Breaker3).unwrap();
    assert_eq!(p.breaking, Some(25.0));
    let p = Protection::of_part(&part("X.F", "Fuse", "2 A", ""), FnKind::Fuse).unwrap();
    assert_eq!(p.characteristic, Characteristic::Gg);
    let p = Protection::of_part(&part("X.F", "Fuse 63 A aM", "63 A", ""), FnKind::Fuse3).unwrap();
    assert_eq!(p.characteristic, Characteristic::Am);
    let p = Protection::of_part(&part("X.M", "", "2.5 - 4 A", "Instantaneous trip: 13 x In\nLet-through energy: 2.5e4 A²s"), FnKind::MotorProtection).unwrap();
    assert_eq!((p.characteristic, p.rated, p.let_through), (Characteristic::Motor, 4.0, Some(25000.0)));
    assert!((p.instantaneous.0 - 10.4).abs() < 1e-4 && (p.instantaneous.1 - 15.6).abs() < 1e-4);
    assert!(Protection::of_part(&part("X.Y", "", "", ""), FnKind::Breaker1).is_none());
}

#[test]
fn circuit_breaker_curve() {
    let c16 = mcb("C", 16.0);
    assert_eq!(c16.trip_time(1.1 * 16.0), (NO_TRIP, NO_TRIP));
    // Conventional non-tripping 1.13 In, tripping 1.45 In within an hour.
    assert_eq!(c16.trip_time(1.4 * 16.0).1, NO_TRIP);
    assert!(c16.trip_time(1.5 * 16.0).1 <= 3600.0);
    // 2.55 In: between 1 and 60 s (the lower band at 5 s).
    let (lo, hi) = c16.trip_time(2.55 * 16.0);
    assert!((lo - 5.0).abs() < 1e-3 && (hi - 60.0).abs() < 1e-3);
    // Instantaneous between 5 and 10 In.
    assert_eq!(c16.trip_time(6.0 * 16.0).0, 0.0);
    assert!(c16.trip_time(6.0 * 16.0).1 > 0.4);
    assert_eq!(c16.trip_time(10.0 * 16.0).1, 0.1);
    assert!((c16.current_for(0.4) - 160.0).abs() < 0.5);
    assert!((mcb("B", 16.0).current_for(5.0) - 80.0).abs() < 0.5);
}

#[test]
fn fuse_and_motor_protection_curves() {
    let f = Protection::of_part(&part("X.F", "", "16 A", ""), FnKind::Fuse).unwrap();
    assert_eq!(f.trip_time(1.2 * 16.0), (NO_TRIP, NO_TRIP));
    assert!((f.trip_time(4.06 * 16.0).1 - 5.0).abs() < 1e-3);
    assert!((f.trip_time(2.06 * 16.0).0 - 10.0).abs() < 1e-3);
    assert!(f.trip_time(100.0).0 < f.trip_time(100.0).1);
    let m = Protection::of_part(&part("X.M", "", "4 A", ""), FnKind::MotorProtection).unwrap();
    let (lo, hi) = m.trip_time(7.2 * 4.0);
    assert!((lo - 4.0).abs() < 1e-3 && (hi - 10.0).abs() < 1e-3);
    assert_eq!(m.trip_time(15.0 * 4.0).1, 0.1);
}

#[test]
fn energy_let_through() {
    let c16 = mcb("C", 16.0);
    let (_, t) = c16.trip_time(50.0);
    assert_eq!(c16.energy(50.0), Some(50.0 * 50.0 * t));
    assert_eq!(c16.energy(1000.0), None);
    let mut limited = c16.clone();
    limited.let_through = Some(30000.0);
    assert_eq!(limited.energy(1000.0), Some(30000.0));
    let f = Protection::of_part(&part("X.F", "", "16 A", ""), FnKind::Fuse).unwrap();
    assert!(f.energy(1000.0).is_some());
    assert_eq!(f.energy(10.0), None);
}

#[test]
fn curves_of_the_manufacturer() {
    let tech = "Characteristic: C\nTrip curve max: 1.45: 3600; 3: 20; 10: 0.01\nTrip curve min: 1.13: 3600; 5: 0.005\nLet-through energy: 1 kA: 8000; 6 kA: 25000\nMaking capacity: 10.5 kA";
    let p = Protection::of_part(&part("X.Y", "", "10 A", tech), FnKind::Breaker1).unwrap();
    assert_eq!((p.curve_max.len(), p.curve_min.len(), p.making), (3, 2, Some(10.5)));
    // Log-log between the points, no tripping below the first.
    let (lo, hi) = p.trip_time(12.0);
    let f = (1.2f32 / 1.13).ln() / (5.0f32 / 1.13).ln();
    assert!((lo - (3600.0f32.ln() + f * (0.005f32 / 3600.0).ln()).exp()).abs() < 1e-3 * lo, "{lo}");
    assert_eq!(hi, NO_TRIP);
    let t = p.trip_time(55.0).1;
    let f = (5.5f32 / 3.0).ln() / (10.0f32 / 3.0).ln();
    assert!((t - (20.0f32.ln() + f * (0.01f32 / 20.0).ln()).exp()).abs() < 1e-3 * t, "{t}");
    // The last value beyond the last point.
    assert_eq!(p.trip_time(1000.0).1, 0.01);
    assert_eq!(p.let_through, None);
    assert!((p.energy(3000.0).unwrap() - (8000.0f32.ln() + 3f32.ln() / 6f32.ln() * (25000.0f32 / 8000.0).ln()).exp()).abs() < 1.0);
    // Beyond the curve the manufacturer gives nothing.
    assert_eq!(p.energy(10000.0), None);
}

#[test]
fn electronic_trip_unit() {
    let tech = "Characteristic: LSI\nLong-time delay: 10 s\nShort-time pickup: 6\nShort-time delay: 0.2 s\nInstantaneous trip: 15";
    let p = Protection::of_part(&part("X.ACB", "", "400 A", tech), FnKind::Breaker3).unwrap();
    assert_eq!(p.characteristic, Characteristic::Electronic);
    assert_eq!(p.trip_unit, Some(TripUnit { long_delay: 10.0, short_pickup: Some(6.0), short_delay: 0.2 }));
    // Long time: 10 s at 6 × Ir (±20 %), I²t = constant.
    let (lo, hi) = p.trip_time(3.0 * 400.0);
    assert!((lo - 32.0).abs() < 1e-3 && (hi - 48.0).abs() < 1e-3, "{lo} {hi}");
    assert_eq!(p.trip_time(1.1 * 400.0).1, NO_TRIP);
    // Short time at the set delay, cleared within 0.1 s more.
    let (lo, hi) = p.trip_time(8.0 * 400.0);
    assert!((lo - 0.2).abs() < 1e-6 && (hi - 0.3).abs() < 1e-6, "{lo} {hi}");
    // Instantaneous from 15 × In (±10 %).
    assert_eq!(p.trip_time(17.0 * 400.0), (0.0, 0.05));
    // Recognised by its settings, too.
    let p = Protection::of_part(&part("X.MCCB", "", "250 A", "Short-time pickup: 8"), FnKind::Breaker3).unwrap();
    assert_eq!((p.characteristic, p.trip_unit.map(|u| u.long_delay)), (Characteristic::Electronic, Some(10.0)));
}

#[test]
fn fuse_times_stay_within_their_curves() {
    // Far beyond the band a gG fuse gives the shortest time of the band as its longest
    // time, not an extrapolated nanosecond value; its shortest time is unknown there.
    let f = Protection::of_part(&part("X.F", "", "10 A", ""), FnKind::Fuse).unwrap();
    assert_eq!(f.trip_time(3958.9), (0.0, FUSE_MIN_TIME));
    assert!(f.beyond_curve(3958.9) && !f.beyond_curve(100.0));
    assert!(f.trip_time(100.0).1 > FUSE_MIN_TIME);
    assert_eq!(f.shortest_time(), Some(FUSE_MIN_TIME));
    assert_eq!(f.energy(3958.9), Some(3958.9 * 3958.9 * FUSE_MIN_TIME));
    let am = Protection::of_part(&part("X.F", "Fuse 63 A aM", "63 A", ""), FnKind::Fuse3).unwrap();
    assert_eq!(am.trip_time(63.0 * 500.0), (0.0, FUSE_MIN_TIME));
    // Within the band the shortest time is the band's.
    let (lo, hi) = f.trip_time(100.0);
    assert!(lo > FUSE_MIN_TIME && lo < hi, "{lo} {hi}");
    // A fault current beyond the band still disconnects within the limits.
    assert!(f.current_for(0.4) < 3958.9 && f.current_for(5.0) < f.current_for(0.4));
    // The manufacturer's curve ends at its last time.
    let v = Protection::of_part(&part("X.F", "", "10 A", "Trip curve max: 2: 100; 10: 0.5; 50: 0.01"), FnKind::Fuse).unwrap();
    assert_eq!((v.shortest_time(), v.trip_time(5000.0).1), (Some(0.01), 0.01));
    assert!(v.beyond_curve(5000.0) && !v.beyond_curve(200.0));
    // Circuit breakers have no such end.
    assert_eq!(mcb("C", 16.0).shortest_time(), None);
    assert!(!mcb("C", 16.0).beyond_curve(10000.0));
}

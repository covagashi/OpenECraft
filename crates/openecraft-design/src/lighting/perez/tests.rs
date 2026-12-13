use super::*;

fn towards(height: f64) -> V3 {
    let (up, flat) = height.to_radians().sin_cos();
    [0.0, -flat, up]
}

#[test]
fn the_tables_are_those_of_the_sources() {
    // Sums of the numbers as two programs carry them, taken from the second while the
    // tables were typed from the first; the weighted one finds two that changed places.
    let all: Vec<f64> = DISTRIBUTION.iter().flatten().copied().collect();
    let weighted: f64 = all.iter().enumerate().map(|(i, x)| (i + 1) as f64 * x).sum();
    assert!((all.iter().sum::<f64>() - 68.5262).abs() < 1e-9 && (weighted - 7750.4226).abs() < 1e-9, "{} {weighted}", all.iter().sum::<f64>());
    assert!((DIFFUSE.iter().flatten().sum::<f64>() - 659.91).abs() < 1e-9 && (DIRECT.iter().flatten().sum::<f64>() - 802.22).abs() < 1e-9);
    // The rows of clearness: overcast first, clear last.
    assert_eq!((row(1.0), row(1.064), row(1.065), row(1.3), row(2.0), row(4.5), row(6.2), row(11.9), row(20.0)), (0, 0, 1, 2, 4, 6, 7, 7, 7));
}

#[test]
fn clearness_and_brightness_tell_the_skies_apart() {
    let zenith = 40f64.to_radians();
    // All light diffuse: clearness 1; a clear sky with much sun and little sky: far above 6.
    assert!((clearness(0.0, 200.0, zenith) - 1.0).abs() < 1e-12);
    let clear = clearness(850.0, 100.0, zenith);
    assert!(clear > 6.2 && clear < 11.9 && clearness(850.0, 0.0, zenith) == 11.9, "{clear}");
    assert!(clearness(300.0, 250.0, zenith) > 1.5 && clearness(300.0, 250.0, zenith) < 2.8);
    // The air: once from the zenith, twice at 60°, about 36 times at the horizon.
    assert!((air_mass(0.0) - 1.0).abs() < 1e-3 && (air_mass(60f64.to_radians()) - 2.0).abs() < 0.01 && (air_mass(90f64.to_radians()) - 36.5).abs() < 0.1, "{}", air_mass(90f64.to_radians()));
    // The brightness: the radiation of the sky through the air over what comes from above it.
    let delta = brightness(200.0, zenith, 80);
    assert!((delta - 200.0 * air_mass(zenith) / (SOLAR * sky::above_the_air(80) / sky::SOLAR)).abs() < 1e-12 && delta > 0.15 && delta < 0.25, "{delta}");
    assert_eq!((brightness(0.1, zenith, 80), brightness(2000.0, zenith, 80)), (0.01, 0.6));
    assert!((water(10.0) - (0.625f64).exp()).abs() < 1e-12);
}

#[test]
fn radiation_becomes_light_at_the_efficacy_of_its_sky() {
    let zenith = 40f64.to_radians();
    // A clear hour: the sun around 100 lm/W, the blue sky more than that.
    let [beam, of_sky] = light(850.0, 100.0, zenith, 172, 12.0);
    assert!(beam / 850.0 > 90.0 && beam / 850.0 < 115.0 && of_sky / 100.0 > 120.0 && of_sky / 100.0 < 170.0, "{} and {} lm/W", beam / 850.0, of_sky / 100.0);
    // By hand for the last row: 101.18 + 1.58 W − 1.10 e^(5.73 Z − 5) − 8.29 Δ.
    let (w, delta) = (water(12.0), brightness(100.0, zenith, 172));
    assert_eq!(row(clearness(850.0, 100.0, zenith)), 7);
    assert!((beam / 850.0 - (101.18 + 1.58 * w - 1.10 * (5.73 * zenith - 5.0).exp() - 8.29 * delta)).abs() < 1e-9);
    assert!((of_sky / 100.0 - (152.23 + 0.35 * w - 45.27 * zenith.cos() - 7.98 * delta.ln())).abs() < 1e-9);
    // An overcast hour: no sun, the sky at 105 to 125 lm/W.
    let [beam, of_sky] = light(0.0, 180.0, zenith, 172, 12.0);
    assert!(beam == 0.0 && of_sky / 180.0 > 105.0 && of_sky / 180.0 < 125.0, "{} lm/W", of_sky / 180.0);
    assert_eq!(light(500.0, 0.0, zenith, 172, 12.0), [0.0; 2]);
}

#[test]
fn the_sky_of_an_hour_gives_the_plane_under_it_its_diffuse_light() {
    for (direct, diffuse, height) in [(0.0, 180.0, 50.0), (850.0, 100.0, 50.0), (300.0, 250.0, 30.0), (600.0, 150.0, 12.0), (0.0, 40.0, 5.0), (700.0, 120.0, 89.0)] {
        let s = Perez::new(towards(height), 172, direct, diffuse, 10.0).unwrap();
        // Summed over the dome another way than the sky was scaled.
        let (rows, columns) = (90, 180);
        let mut sum = 0.0;
        for i in 0..rows {
            let up = (i as f64 + 0.5) / rows as f64;
            for j in 0..columns {
                let turn = (j as f64 + 0.5) * 2.0 * PI / columns as f64;
                let flat = (1.0 - up * up).sqrt();
                sum += s.radiance([flat * turn.cos(), flat * turn.sin(), up]) * up;
            }
        }
        sum *= 2.0 / (rows * columns) as f64;
        assert!((sum - s.diffuse).abs() < 0.01 * s.diffuse, "{direct} {diffuse} {height}: {sum} of {}", s.diffuse);
        assert!((s.global() - s.diffuse - s.beam * height.to_radians().sin()).abs() < 1e-9);
    }
    // Overcast: brighter at the zenith than at the horizon, and nearly the same all around.
    let grey = Perez::new(towards(40.0), 172, 0.0, 180.0, 10.0).unwrap();
    let low = |turn: f64| grey.radiance([10f64.to_radians().cos() * turn.cos(), 10f64.to_radians().cos() * turn.sin(), 10f64.to_radians().sin()]);
    assert!(grey.beam == 0.0 && grey.radiance([0.0, 0.0, 1.0]) > 1.5 * low(1.0) && (low(-PI / 2.0) / low(PI / 2.0)) < 1.5, "{} {} {}", grey.radiance([0.0, 0.0, 1.0]), low(-PI / 2.0), low(PI / 2.0));
    // Clear: brightest around the sun, darkest a right angle from it, brighter again at the horizon.
    let clear = Perez::new(towards(40.0), 172, 850.0, 100.0, 10.0).unwrap();
    let at = |height: f64, turn: f64| clear.radiance([height.to_radians().cos() * turn.to_radians().cos(), height.to_radians().cos() * turn.to_radians().sin(), height.to_radians().sin()]);
    assert!(at(42.0, -90.0) > 5.0 * at(50.0, 90.0) && at(3.0, 90.0) > at(50.0, 90.0) && clear.beam > 80_000.0, "{} {} {}", at(42.0, -90.0), at(50.0, 90.0), at(3.0, 90.0));
    // No sky at night or without light of the sky.
    assert!(Perez::new([0.0, -1.0, 0.0], 172, 0.0, 50.0, 10.0).is_none() && Perez::new(towards(40.0), 172, 800.0, 0.0, 10.0).is_none());
}

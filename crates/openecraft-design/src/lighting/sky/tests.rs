use super::*;
use crate::lighting::outside::dome as around;

const UP: V3 = [0.0, 0.0, 1.0];

/// Towards a point `height` degrees above the horizon, `azimuth` degrees round from +z.
fn towards(height: f64, azimuth: f64) -> V3 {
    let ((up, flat), (x, z)) = (height.to_radians().sin_cos(), azimuth.to_radians().sin_cos());
    [flat * x, flat * z, up]
}

/// What a sky gives a plane under it, summed another way than it was made.
fn on_a_plane(sky: &Standard) -> f64 {
    let mut sum = 0.0;
    around(UP, 240, |d, share| sum += share * sky.radiance(d));
    sum
}

#[test]
fn the_overcast_sky_of_a_moment_is_that_of_the_daylight_factor() {
    let sky = Standard::new(Weather::Overcast, towards(40.0, 10.0), 100);
    // Three times as bright overhead as at the horizon, and 9/7 of the mean overhead.
    assert!((sky.radiance(UP) / sky.radiance(towards(0.001, 0.0)) - 3.0).abs() < 1e-3);
    for height in [5.0f64, 30.0, 60.0, 90.0] {
        let closed = sky.diffuse * 9.0 / 7.0 * (1.0 + 2.0 * height.to_radians().sin()) / 3.0;
        assert!((sky.radiance(towards(height, 77.0)) - closed).abs() < 1e-4 * closed, "{height}");
    }
    assert!(sky.beam == 0.0 && sky.global() == sky.diffuse);
}

#[test]
fn every_sky_gives_a_plane_the_light_it_was_made_for() {
    for (weather, _, _) in WEATHERS {
        for height in [8.0, 25.0, 50.0, 80.0] {
            let sky = Standard::new(weather, towards(height, 200.0), 172);
            let sum = on_a_plane(&sky);
            assert!((sum - sky.diffuse).abs() < 0.005 * sky.diffuse, "{weather:?} at {height}: {sum} for {}", sky.diffuse);
        }
    }
}

#[test]
fn the_light_of_sun_and_sky_follows_the_weather() {
    // The sun overhead on the day the earth is at its mean distance.
    let day = 91;
    assert!((above_the_air(day) - SOLAR).abs() < 0.001 * SOLAR && (above_the_air(365) - 1.033 * SOLAR).abs() < 1.0 && (above_the_air(183) - 0.967 * SOLAR).abs() < 30.0);
    let [clear, partly, overcast] = [Weather::Clear, Weather::PartlyCloudy, Weather::Overcast].map(|w| Standard::new(w, UP, day));
    assert!((clear.beam - above_the_air(day) * (-0.21f64).exp()).abs() < 1e-6 && (partly.beam - above_the_air(day) * (-0.8f64).exp()).abs() < 1e-6 && overcast.beam == 0.0);
    assert_eq!([clear.diffuse, partly.diffuse, overcast.diffuse], [16_300.0, 45_300.0, 21_300.0]);
    assert!((clear.global() - clear.diffuse - clear.beam).abs() < 1e-9 && clear.global() > 115_000.0);
    // A low sun crosses more air: at 30° twice as much.
    assert!((beam(Weather::Clear, day, 0.5) - above_the_air(day) * (-0.42f64).exp()).abs() < 1e-6);
    assert!((diffuse(Weather::Clear, 0.25) - (800.0 + 15_500.0 * 0.5)).abs() < 1e-9 && (diffuse(Weather::PartlyCloudy, 0.5) - 22_800.0).abs() < 1e-9);
    // With the sun below the horizon all is dark.
    for (weather, _, _) in WEATHERS {
        let night = Standard::new(weather, towards(-5.0, 0.0), day);
        assert!(night.beam == 0.0 && night.diffuse == 0.0 && night.global() == 0.0 && night.radiance(UP) == 0.0, "{weather:?}");
    }
}

#[test]
fn a_clear_sky_is_brightest_around_the_sun() {
    // The standard clear sky of the CIE (type 12) with the sun 30° from the zenith: a
    // point 45° from the zenith on the other side has 0.4544524 of the zenith's luminance.
    let sky = Standard::new(Weather::Clear, towards(60.0, 0.0), 80);
    let share = sky.radiance(towards(45.0, 180.0)) / sky.radiance(UP);
    assert!((share - 0.454_452_4).abs() < 1e-6, "{share}");
    let (at_sun, opposite) = (sky.radiance(towards(59.0, 0.0)), sky.radiance(towards(60.0, 180.0)));
    assert!(at_sun > 5.0 * opposite && at_sun > 2.0 * sky.radiance(UP), "{at_sun} and {opposite}");
    // The partly cloudy one (type 7) has no gradation: with the sun overhead a ring of
    // the sky is of one brightness, and less of it gathers around the sun.
    let partly = Standard::new(Weather::PartlyCloudy, UP, 80);
    assert!((partly.radiance(towards(30.0, 0.0)) - partly.radiance(towards(30.0, 140.0))).abs() < 1e-9);
    let cloudy = Standard::new(Weather::PartlyCloudy, towards(60.0, 0.0), 80);
    assert!(cloudy.radiance(towards(59.0, 0.0)) / cloudy.radiance(towards(60.0, 180.0)) < at_sun / opposite);
    assert!(cloudy.radiance(towards(59.0, 0.0)) > cloudy.radiance(towards(60.0, 180.0)));
}

#[test]
fn the_kinds_of_weather_have_names() {
    for (weather, key, name) in WEATHERS {
        assert!(from_key(key) == Some(weather) && super::key(weather) == key && super::name(weather) == name && !name.is_empty());
    }
    assert!(from_key(" Clear ") == Some(Weather::Clear) && from_key("rain").is_none());
}

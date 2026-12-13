//! The sky of a moment: how bright it is in every direction and how much light it and
//! the sun give, for a clear, a partly cloudy and an overcast day ([`Weather`]).
//!
//! **How the light is spread** over the sky is that of the standard general skies of
//! the CIE (ISO 15469 / CIE S 011): the luminance of a point relative to the zenith is
//! f(χ)·φ(Z) / (f(Zs)·φ(0)) with the gradation φ(Z) = 1 + a·exp(b / cos Z) from the
//! zenith down and the indicatrix f(χ) = 1 + c·(exp(d·χ) − exp(d·π/2)) + e·cos²χ around
//! the sun, Z and χ the angles from the zenith and from the sun. The clear day is its
//! type 12 (the standard clear sky of low turbidity), the partly cloudy one its type 7
//! (no gradation, a brighter region around the sun), the overcast one the overcast sky
//! of the daylight factor, (1 + 2·sin γ) / 3.
//!
//! **How much light there is** follows the daylight availability of the IES (Gillette
//! and others, 1984): the sun gives a plane that faces it E₀·exp(−a·m), E₀ the
//! illuminance above the air (127.5 klx, 3.3 % more or less with the distance of the
//! sun over the year), m = 1 / sin h the air its light crosses at the height h and a
//! its extinction; the sky gives a plane under it A + B·sin^C h. The spread is scaled
//! so that it gives a plane just that ([`Standard::new`]). With the sun below the
//! horizon all is dark: there is no twilight.

use super::visibility::V3;
use crate::model::lighting::Weather;
use openecraft_i18n::tr_const;
use std::f64::consts::PI;

/// The illuminance of the sun above the air on a plane that faces it, in the mean of a
/// year, lx.
pub const SOLAR: f64 = 127_500.0;
/// The parameters a, b, c, d and e of the standard general skies of the CIE of types 12
/// and 7.
const CLEAR: [f64; 5] = [-1.0, -0.32, 10.0, -3.0, 0.45];
const PARTLY: [f64; 5] = [0.0, -1.0, 5.0, -2.5, 0.30];
/// Bands of height the sky is cut into to sum its light up.
const BANDS: usize = 180;

/// What the IES gives for a kind of weather: the extinction of the air for the light
/// of the sun (none: no sun shines) and the A (lx), B (lx) and C of the light of the sky.
struct Available {
    extinction: Option<f64>,
    sky: [f64; 3],
}

fn available(weather: Weather) -> Available {
    match weather {
        Weather::Clear => Available { extinction: Some(0.21), sky: [800.0, 15_500.0, 0.5] },
        Weather::PartlyCloudy => Available { extinction: Some(0.80), sky: [300.0, 45_000.0, 1.0] },
        Weather::Overcast => Available { extinction: None, sky: [300.0, 21_000.0, 1.0] },
    }
}

/// The kinds of weather with their machine readable names and their names.
pub const WEATHERS: [(Weather, &str, &str); 3] =
    [(Weather::Clear, "clear", tr_const!("Clear sky")), (Weather::PartlyCloudy, "partly_cloudy", tr_const!("Partly cloudy sky")), (Weather::Overcast, "overcast", tr_const!("Overcast sky"))];

/// Machine readable name of a kind of weather.
pub fn key(weather: Weather) -> &'static str {
    WEATHERS.iter().find(|w| w.0 == weather).map_or("", |w| w.1)
}

/// Name of a kind of weather (English: translate where it is shown).
pub fn name(weather: Weather) -> &'static str {
    WEATHERS.iter().find(|w| w.0 == weather).map_or("", |w| w.2)
}

/// The kind of weather with a machine readable name.
pub fn from_key(key: &str) -> Option<Weather> {
    WEATHERS.iter().find(|w| w.1.eq_ignore_ascii_case(key.trim())).map(|w| w.0)
}

/// The illuminance of the sun above the air on day `day` of the year, lx.
pub fn above_the_air(day: u32) -> f64 {
    SOLAR * (1.0 + 0.033 * (2.0 * PI * f64::from(day) / 365.0).cos())
}

/// The illuminance of the sun on a plane that faces it, lx, on day `day` of the year
/// when it stands at the height whose sine is `up`.
pub fn beam(weather: Weather, day: u32, up: f64) -> f64 {
    match available(weather).extinction {
        Some(a) if up > 0.0 => above_the_air(day) * (-a / up).exp(),
        _ => 0.0,
    }
}

/// The illuminance of the sky alone on a plane under it, lx, when the sun stands at
/// the height whose sine is `up`.
pub fn diffuse(weather: Weather, up: f64) -> f64 {
    let [a, b, c] = available(weather).sky;
    if up > 0.0 { a + b * up.powf(c) } else { 0.0 }
}

/// The sky and the sun of a moment over a room.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Standard {
    pub weather: Weather,
    /// Towards the sun: x and z of the floor plan of the room and up, length 1.
    pub sun: V3,
    /// The illuminance of the sun on a plane that faces it, lx; 0: none shines.
    pub beam: f64,
    /// The illuminance of the sky alone on a plane under it, lx.
    pub diffuse: f64,
    /// What the spread of the light is multiplied with to give that illuminance.
    scale: f64,
}

/// Every direction of the sky in bands of height, with the share of an even sky's
/// light on a plane under it that comes from there.
fn dome(mut each: impl FnMut(V3, f64)) {
    let turns = BANDS * 4;
    let (rise, turn) = (PI / 2.0 / BANDS as f64, 2.0 * PI / turns as f64);
    for band in 0..BANDS {
        let (up, flat) = ((band as f64 + 0.5) * rise).sin_cos();
        for k in 0..turns {
            let around = (k as f64 + 0.5) * turn;
            each([flat * around.cos(), flat * around.sin(), up], up * flat * rise * turn / PI);
        }
    }
}

impl Standard {
    /// The sky of a kind of weather on day `day` of the year with the sun towards `sun`.
    pub fn new(weather: Weather, sun: V3, day: u32) -> Standard {
        let mut sky = Standard { weather, sun, beam: beam(weather, day, sun[2]), diffuse: diffuse(weather, sun[2]), scale: 0.0 };
        let mut sum = 0.0;
        dome(|d, share| sum += share * sky.spread(d));
        sky.scale = if sum > 0.0 { sky.diffuse / sum } else { 0.0 };
        sky
    }

    /// How bright the sky is towards `dir` (length 1, above the horizon), in a measure
    /// of its own.
    fn spread(&self, dir: V3) -> f64 {
        let [a, b, c, d, e] = match self.weather {
            Weather::Clear => CLEAR,
            Weather::PartlyCloudy => PARTLY,
            Weather::Overcast => return (1.0 + 2.0 * dir[2]) / 3.0,
        };
        let from_sun = (dir[0] * self.sun[0] + dir[1] * self.sun[1] + dir[2] * self.sun[2]).clamp(-1.0, 1.0);
        let around = 1.0 + c * ((d * from_sun.acos()).exp() - (d * PI / 2.0).exp()) + e * from_sun * from_sun;
        let down = if dir[2] > 1e-9 { 1.0 + a * (b / dir[2]).exp() } else { 1.0 };
        around * down
    }

    /// The luminance of the sky towards `dir` (length 1, above the horizon) times π, lx:
    /// a surface that fills the share F of what a small area sees gives it F times this.
    pub fn radiance(&self, dir: V3) -> f64 {
        self.scale * self.spread(dir)
    }

    /// The illuminance of the sky and the sun together on a plane under them, lx.
    pub fn global(&self) -> f64 {
        self.diffuse + self.beam * self.sun[2].max(0.0)
    }
}

#[cfg(test)]
mod tests;

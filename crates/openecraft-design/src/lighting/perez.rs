//! The sky of an hour of weather: from the radiation a weather file gives for the hour
//! – what the sun sends to a plane that faces it and what the sky sends to a plane under
//! it, W/m² – the light of both in lux and how bright the sky is in every direction.
//!
//! Both are the models of R. Perez and others that the common daylight tools use: the
//! luminous efficacy of the direct and the diffuse radiation (Perez, Ineichen, Seals,
//! Michalsky, Stewart: "Modeling daylight availability and irradiance components from
//! direct and global irradiance", Solar Energy 44, 1990) and the all-weather model of
//! the distribution of the luminance of the sky (Perez, Seals, Michalsky: "All-weather
//! model for sky luminance distribution", Solar Energy 50, 1993). An hour is told by
//! two numbers: how clear the sky is ([`clearness`]: 1 overcast, above 6 clear) and how
//! bright ([`brightness`]); the tables have eight rows for the clearness. The numbers
//! of the tables are typed from the sources of the Radiance programs `gendaymtx` and
//! `gendaylit`, which carry them, and the limits those programs keep the two numbers
//! in are kept here too.

use super::indirect::dot;
use super::visibility::V3;
use super::sky;
use std::f64::consts::PI;

/// What the sun sends to a plane that faces it above the air, W/m², on average over
/// the year.
pub const SOLAR: f64 = 1367.0;

/// The upper limits of the eight rows of clearness.
pub const LIMITS: [f64; 8] = [1.065, 1.230, 1.500, 1.950, 2.800, 4.500, 6.200, 12.01];

/// The distribution of the luminance: for each row of clearness, four numbers for
/// each of the five parameters a to e.
pub const DISTRIBUTION: [[f64; 20]; 8] = [
    [1.3525, -0.2576, -0.2690, -1.4366, -0.7670, 0.0007, 1.2734, -0.1233, 2.8000, 0.6004, 1.2375, 1.0000, 1.8734, 0.6297, 0.9738, 0.2809, 0.0356, -0.1246, -0.5718, 0.9938],
    [-1.2219, -0.7730, 1.4148, 1.1016, -0.2054, 0.0367, -3.9128, 0.9156, 6.9750, 0.1774, 6.4477, -0.1239, -1.5798, -0.5081, -1.7812, 0.1080, 0.2624, 0.0672, -0.2190, -0.4285],
    [-1.1000, -0.2515, 0.8952, 0.0156, 0.2782, -0.1812, -4.5000, 1.1766, 24.7219, -13.0812, -37.7000, 34.8438, -5.0000, 1.5218, 3.9229, -2.6204, -0.0156, 0.1597, 0.4199, -0.5562],
    [-0.5484, -0.6654, -0.2672, 0.7117, 0.7234, -0.6219, -5.6812, 2.6297, 33.3389, -18.3000, -62.2500, 52.0781, -3.5000, 0.0016, 1.1477, 0.1062, 0.4659, -0.3296, -0.0876, -0.0329],
    [-0.6000, -0.3566, -2.5000, 2.3250, 0.2937, 0.0496, -5.6812, 1.8415, 21.0000, -4.7656, -21.5906, 7.2492, -3.5000, -0.1554, 1.4062, 0.3988, 0.0032, 0.0766, -0.0656, -0.1294],
    [-1.0156, -0.3670, 1.0078, 1.4051, 0.2875, -0.5328, -3.8500, 3.3750, 14.0000, -0.9999, -7.1406, 7.5469, -3.4000, -0.1078, -1.0750, 1.5702, -0.0672, 0.4016, 0.3017, -0.4844],
    [-1.0000, 0.0211, 0.5025, -0.5119, -0.3000, 0.1922, 0.7023, -1.6317, 19.0000, -5.0000, 1.2438, -1.9094, -4.0000, 0.0250, 0.3844, 0.2656, 1.0468, -0.3788, -2.4517, 1.4656],
    [-1.0500, 0.0289, 0.4260, 0.3590, -0.3250, 0.1156, 0.7781, 0.0025, 31.0625, -14.5000, -46.1148, 55.3750, -7.2312, 0.4050, 13.3500, 0.6234, 1.5000, -0.6426, 1.8564, 0.5636],
];

/// The luminous efficacy of the diffuse radiation, lm/W: for each row of clearness the
/// constant and what the water in the air, the height of the sun and the brightness add.
pub const DIFFUSE: [[f64; 4]; 8] = [
    [97.24, -0.46, 12.00, -8.91],
    [107.22, 1.15, 0.59, -3.95],
    [104.97, 2.96, -5.53, -8.77],
    [102.39, 5.59, -13.95, -13.90],
    [100.71, 5.94, -22.75, -23.74],
    [106.42, 3.83, -36.15, -28.83],
    [141.88, 1.90, -53.24, -14.03],
    [152.23, 0.35, -45.27, -7.98],
];

/// The luminous efficacy of the direct radiation, lm/W, as [`DIFFUSE`].
pub const DIRECT: [[f64; 4]; 8] = [
    [57.20, -4.55, -2.98, 117.12],
    [98.99, -3.46, -1.21, 12.38],
    [109.83, -4.90, -1.71, -8.81],
    [110.34, -5.84, -1.99, -4.56],
    [106.36, -3.97, -1.75, -6.16],
    [107.19, -1.25, -1.51, -26.73],
    [105.75, 0.77, -1.26, -34.44],
    [101.18, 1.58, -1.10, -8.29],
];

/// The dew point taken where a weather file has none, °C.
pub const DEW: f64 = 11.0;

/// How much air the light of the sun crosses, in heights of the air: 1 from the
/// zenith. `zenith`: the angle of the sun from it, radians.
pub fn air_mass(zenith: f64) -> f64 {
    let zenith = zenith.clamp(0.0, PI / 2.0);
    1.0 / (zenith.cos() + 0.15 * (93.885 - zenith.to_degrees()).powf(-1.253))
}

/// How clear the sky is: 1 when all the light is diffuse, above 6 under a clear sky.
/// `direct`: the radiation of the sun on a plane that faces it, `diffuse`: that of the
/// sky on a plane under it, W/m².
pub fn clearness(direct: f64, diffuse: f64, zenith: f64) -> f64 {
    if diffuse <= 0.0 {
        return 11.9;
    }
    let cubed = 1.041 * zenith.powi(3);
    (((diffuse + direct.max(0.0)) / diffuse + cubed) / (1.0 + cubed)).clamp(1.0, 11.9)
}

/// How bright the sky is: its radiation through the air of that height of the sun, in
/// shares of what the sun sends above the air on day `day` of the year.
pub fn brightness(diffuse: f64, zenith: f64, day: u32) -> f64 {
    let above = SOLAR * sky::above_the_air(day) / sky::SOLAR;
    (diffuse * air_mass(zenith) / above).clamp(0.01, 0.6)
}

/// The row of the tables for a clearness.
pub fn row(clearness: f64) -> usize {
    LIMITS.iter().position(|l| clearness < *l).unwrap_or(7)
}

/// The water in the air above the place, cm, from the dew point, °C.
pub fn water(dew: f64) -> f64 {
    (0.07 * dew - 0.075).exp()
}

/// The light of an hour from its radiation: the illuminance the sun gives a plane that
/// faces it and the sky a plane under it, lx.
pub fn light(direct: f64, diffuse: f64, zenith: f64, day: u32, dew: f64) -> [f64; 2] {
    let (direct, diffuse) = (direct.max(0.0), diffuse.max(0.0));
    if diffuse <= 0.0 {
        return [0.0; 2];
    }
    let (k, delta, water) = (row(clearness(direct, diffuse, zenith)), brightness(diffuse, zenith, day), water(dew));
    let (of_sun, of_sky) = (DIRECT[k], DIFFUSE[k]);
    let beam = direct * (of_sun[0] + of_sun[1] * water + of_sun[2] * (5.73 * zenith - 5.0).exp() + of_sun[3] * delta).max(0.0);
    let sky = diffuse * (of_sky[0] + of_sky[1] * water + of_sky[2] * zenith.cos() + of_sky[3] * delta.ln()).max(0.0);
    [beam, sky]
}

/// The five parameters a to e of the distribution of the luminance for a clearness, a
/// brightness and a height of the sun.
pub fn shape(clearness: f64, brightness: f64, zenith: f64) -> [f64; 5] {
    let k = row(clearness);
    // Between overcast and clear the model is not made for skies as dark as these.
    let delta = if clearness > 1.065 && clearness < 2.8 { brightness.max(0.2) } else { brightness };
    let x = |i: usize, j: usize| DISTRIBUTION[k][4 * i + j];
    let usual = |i: usize| x(i, 0) + x(i, 1) * zenith + delta * (x(i, 2) + x(i, 3) * zenith);
    if k > 0 {
        return [0, 1, 2, 3, 4].map(usual);
    }
    // Under an overcast sky the light around the sun has forms of its own.
    let c = (delta * (x(2, 0) + x(2, 1) * zenith)).powf(x(2, 2)).exp() - x(2, 3);
    let d = -(delta * (x(3, 0) + x(3, 1) * zenith)).exp() + x(3, 2) + delta * x(3, 3);
    [usual(0), usual(1), c, d, usual(4)]
}

/// How bright the sky of `shape` is where the direction rises by the sine `up` above
/// the horizon and lies the angle `from_sun` (radians) from the sun, in shares of an
/// arbitrary luminance.
pub fn relative(shape: &[f64; 5], up: f64, from_sun: f64) -> f64 {
    let [a, b, c, d, e] = *shape;
    let value = (1.0 + a * (b / up.max(0.01)).exp()) * (1.0 + c * (d * from_sun).exp() + e * from_sun.cos().powi(2));
    if value.is_finite() { value.max(0.0) } else { 0.0 }
}

/// The sky and the sun of an hour of weather.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Perez {
    /// The direction towards the sun, length 1 (the third number is up).
    pub sun: V3,
    /// The illuminance of the sun on a plane that faces it, lx.
    pub beam: f64,
    /// The illuminance of the sky alone on a plane under it, lx.
    pub diffuse: f64,
    /// The parameters of the distribution.
    pub shape: [f64; 5],
    /// What turns [`relative`] into the radiance of the sky.
    scale: f64,
}

impl Perez {
    /// The sky of an hour with the sun towards `sun` on day `day` of the year, from the
    /// radiation of the sun (`direct`) and the sky (`diffuse`), W/m², and the dew point,
    /// °C. `None` while the sun is down or the sky gives no light.
    pub fn new(sun: V3, day: u32, direct: f64, diffuse: f64, dew: f64) -> Option<Perez> {
        if sun[2] <= 0.0 || diffuse <= 0.0 {
            return None;
        }
        // The model is made for a sun at least three degrees from the zenith.
        let zenith = sun[2].min(1.0).acos().max(3f64.to_radians());
        let [beam, sky] = light(direct, diffuse, zenith, day, dew);
        let shape = shape(clearness(direct, diffuse, zenith), brightness(diffuse, zenith, day), zenith);
        let mut out = Perez { sun, beam, diffuse: sky, shape, scale: 1.0 };
        // What the distribution gives a plane under it, summed over the dome.
        let (rows, columns) = (30, 120);
        let mut sum = 0.0;
        for i in 0..rows {
            let height = (i as f64 + 0.5) * PI / 2.0 / rows as f64;
            for j in 0..columns {
                let turn = (j as f64 + 0.5) * 2.0 * PI / columns as f64;
                let dir = [height.cos() * turn.cos(), height.cos() * turn.sin(), height.sin()];
                sum += out.radiance(dir) * height.sin() * height.cos();
            }
        }
        sum *= (PI / 2.0 / rows as f64) * (2.0 * PI / columns as f64);
        if sum <= 0.0 {
            return None;
        }
        out.scale = PI * sky / sum;
        Some(out)
    }

    /// The luminance of the sky towards `dir` (length 1, above the horizon), times π:
    /// lux, as [`super::daylight::Sky::radiance`].
    pub fn radiance(&self, dir: V3) -> f64 {
        self.scale * relative(&self.shape, dir[2], dot(dir, self.sun).clamp(-1.0, 1.0).acos())
    }

    /// What the sky and the sun give a plane in the open, lx.
    pub fn global(&self) -> f64 {
        self.diffuse + self.beam * self.sun[2].max(0.0)
    }
}

#[cfg(test)]
mod tests;
